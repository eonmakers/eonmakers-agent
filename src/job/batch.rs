//! Project-local, resumable collection. Only this coordinator changes the
//! admission window. Network transfers run separately from status polling.
use super::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    process::Stdio,
    sync::mpsc,
    thread,
};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Submit the plan and collect its outputs. Repeat to resume safely.
    Run {
        plan: PathBuf,
        #[arg(long)]
        background: bool,
    },
    /// Read the latest local summary without contacting the service.
    Status { plan: PathBuf },
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Plan {
    jobs: Vec<Cue>,
    downloads: usize,
    window_seconds: u64,
    max_pending: usize,
    poll_seconds: u64,
    wait_minutes: u64,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            jobs: vec![],
            downloads: 4,
            window_seconds: 1440,
            // A local account allows four active jobs across processes. Leave
            // one for a separate render while the narration batch is running.
            max_pending: if std::env::var_os("NTENSE_BUILDER_SOCKET").is_some() { 96 } else { 3 },
            poll_seconds: 3,
            wait_minutes: 120,
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cue {
    id: String,
    model: String,
    input: Map<String, Value>,
    #[serde(default)]
    files: HashMap<String, PathBuf>,
    #[serde(default)]
    retry_silent: bool,
    #[serde(default)]
    priority: i32,
    estimate_seconds: Option<u64>,
}
struct Entry {
    id: String,
    path: PathBuf,
    amount: u64,
    video: bool,
    retry: bool,
    attempt: u8,
    // Only a plan can submit. Multi-file fetch never generates new work.
    spec: Option<(String, Map<String, Value>)>,
}
struct Pending {
    entry: Entry,
    job: Job,
    address: String,
    started: Instant,
}
fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn reserved(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.contains_key("file") || o.values().any(reserved),
        Value::Array(a) => a.iter().any(reserved),
        _ => false,
    }
}
fn entries(plan: &mut Plan, folder: &Path, root: &Path) -> Result<Vec<Entry>> {
    if plan.jobs.is_empty()
        || !(1..=16).contains(&plan.downloads)
        || !(1..=512).contains(&plan.max_pending)
        || !(1..=60).contains(&plan.poll_seconds)
        || !(1..=86400).contains(&plan.window_seconds)
        || !(1..=1440).contains(&plan.wait_minutes)
    {
        return Err("empty batch or invalid batch limits".into());
    }
    let mut ids = HashSet::new();
    plan.jobs
        .sort_by_key(|j| (std::cmp::Reverse(j.priority), !j.model.contains("video")));
    let mut out = vec![];
    for mut j in plan.jobs.drain(..) {
        if j.id.is_empty()
            || j.id.len() > 80
            || !j
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
            || !ids.insert(j.id.to_ascii_lowercase())
        {
            return Err("unique cue IDs must use letters, digits, hyphen or underscore".into());
        }
        if !(2..=3).contains(&j.model.split('/').count())
            || j.model.split('/').any(|part| {
                part.is_empty()
                    || !part.as_bytes()[0].is_ascii_alphanumeric()
                    || !part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            })
            || j.input.values().any(reserved)
        {
            return Err(format!(
                "{}: invalid model or embedded file, use files",
                j.id
            ));
        }
        for (key, path) in j.files {
            let file = root.join(path).canonicalize().map_err(io)?;
            if !file.starts_with(root) || !file.is_file() || j.input.contains_key(&key) {
                return Err(format!("{}: invalid local file", j.id));
            }
            j.input.insert(key, file_input(&file)?);
        }
        let video =
            j.model.contains("video") || j.model.contains("blender") || j.model == "motion/render";
        let sound = matches!(j.model.as_str(), "ntense/sound" | "moss/soundeffect-v2");
        let retry = j.retry_silent && sound && !j.input.contains_key("seed");
        let amount = j
            .estimate_seconds
            .unwrap_or(if video {
                377
            } else if sound {
                39
            } else if j.model.contains("music") {
                216
            } else {
                14
            })
            .clamp(1, 86400);
        j.input.sort_keys();
        let path = folder.join(format!("{}-{}{}", j.id, name(&j.model, &j.input), RECORD));
        out.push(Entry {
            id: j.id,
            path,
            amount,
            video,
            retry,
            attempt: 1,
            spec: Some((j.model, j.input)),
        });
    }
    Ok(out)
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    let tmp = path.with_extension("json.part");
    let mut f = fs::File::create(&tmp).map_err(io)?;
    f.write_all(value.to_string().as_bytes()).map_err(io)?;
    f.sync_all().map_err(io)?;
    drop(f);
    fs::rename(tmp, path).map_err(io)
}

pub fn run(cmd: Command) -> Result<()> {
    let (path, background, read) = match cmd {
        Command::Run { plan, background } => (plan, background, false),
        Command::Status { plan } => (plan, false, true),
    };
    let folder = path.with_extension("media");
    let summary = folder.join("summary.json");
    if read {
        println!("{}", fs::read_to_string(summary).map_err(io)?);
        return Ok(());
    }
    let mut plan: Plan =
        serde_json::from_slice(&fs::read(&path).map_err(io)?).map_err(|e| e.to_string())?;
    let root = path
        .canonicalize()
        .map_err(io)?
        .parent()
        .ok_or("missing project folder")?
        .to_owned();
    let list = entries(&mut plan, &folder, &root)?;
    let api = Api::new(config::service()?);
    fs::create_dir_all(&folder).map_err(io)?;
    if !folder.canonicalize().map_err(io)?.starts_with(&root) {
        return Err("batch folder must stay in the project".into());
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("run.lock"))
        .map_err(io)?;
    lock.try_lock()
        .map_err(|_| "this batch is already running")?;
    if background {
        if std::env::var_os("NTENSE_BUILDER_SOCKET").is_some() {
            return Err("Run in the foreground with the cloud builder".into());
        }
        let mut child = std::process::Command::new(std::env::current_exe().map_err(io)?);
        child
            .args(["media", "batch", "run"])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(folder.join("batch.log")).map_err(io)?);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            child.process_group(0);
        }
        write_json(&summary, &json!({"state":"starting","total":list.len()}))?;
        drop(lock);
        let pid = child.spawn().map_err(io)?.id();
        println!("{}", json!({"pid":pid,"summary":summary}));
        return Ok(());
    }
    let result = drive(&api, list, &plan, Some(&folder));
    drop(lock);
    result
}

pub fn collect(api: &Api, paths: Vec<PathBuf>, minutes: u64) -> Result<()> {
    let mut unique = HashSet::new();
    let mut items = vec![];
    for out in paths {
        let path = record_path(&out)?;
        if !unique.insert(path.canonicalize().unwrap_or_else(|_| path.clone())) {
            continue;
        }
        items.push(Entry {
            id: path.display().to_string(),
            path,
            amount: 1,
            video: false,
            retry: false,
            attempt: 1,
            spec: None,
        });
    }
    drive(
        api,
        items,
        &Plan {
            wait_minutes: minutes,
            poll_seconds: 2,
            max_pending: 512,
            ..Plan::default()
        },
        None,
    )
}
fn status_many(api: &Api, jobs: &[Pending], batch: &mut bool) -> Vec<Result<Value>> {
    if *batch {
        let ids: Vec<_> = jobs
            .iter()
            .map(|p| p.address.rsplit('/').next().unwrap_or(""))
            .collect();
        if ids
            .iter()
            .all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        {
            let path = format!("queue?status_ids={}", ids.join(","));
            if let Ok(v) = api.get(&path)
                && let Some(rows) = v["items"].as_array()
                && rows.len() == ids.len()
                && rows.iter().zip(&ids).all(|(r, id)| r["request_id"] == **id)
            {
                return rows.iter().map(|r| Ok(r.clone())).collect();
            }
        }
        *batch = false;
    }
    jobs.iter()
        .map(|p| api.get(&format!("{}/status", p.address)))
        .collect()
}

fn next_attempt(mut item: Entry) -> Entry {
    item.retry = false;
    item.attempt = 2;
    if let Some((_, input)) = item.spec.as_mut() {
        let seed = sha256(item.path.file_name().unwrap().as_encoded_bytes());
        input.insert(
            "seed".into(),
            json!(u32::from_str_radix(&seed[..7], 16).unwrap()),
        );
    }
    let name = item
        .path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .replace(RECORD, "-retry.job.json");
    item.path.set_file_name(name);
    item
}

enum Response {
    Accepted(Entry, Box<Result<Job>>),
    Saved(Entry, Result<PathBuf>),
}
fn admit(api: &Api, e: &Entry) -> Result<Job> {
    if let Some((model, input)) = &e.spec {
        if e.path.exists() {
            let old = load(&e.path)?;
            if old.model != *model || !same_input(&old.input, input) {
                return Err("request no longer matches local record".into());
            }
            if old.request.is_some() || old.ended.is_some() {
                return Ok(old);
            }
        }
        return start(api, model, input.clone(), &e.path, false).map(|r| r.1);
    }
    load(&e.path)
}

// Film and motion workflows still own their quality checks. Start independent
// takes here and let their usual per-take logic handle any outstanding errors.
pub fn prefetch<'a>(
    maker: &Maker,
    requests: impl IntoIterator<Item = &'a Request>,
    limit: Duration,
) -> Result<()> {
    let mut seen = HashSet::new();
    let mut list = Vec::new();
    for r in requests {
        if made(&r.out).is_some() || !seen.insert(r.out.clone()) {
            continue;
        }
        let video = r.model.contains("video");
        let amount = if video {
            377
        } else if r.model.contains("music") {
            216
        } else {
            14
        };
        list.push(Entry {
            id: r.out.display().to_string(),
            path: record_path(&r.out)?,
            amount,
            video,
            retry: false,
            attempt: 1,
            spec: Some((r.model.to_string(), r.input.clone())),
        });
    }
    if list.is_empty() {
        return Ok(());
    }
    let plan = Plan {
        wait_minutes: limit.as_secs().div_ceil(60),
        ..Plan::default()
    };
    drive(maker.api()?, list, &plan, None)
}
fn drive(api: &Api, list: Vec<Entry>, plan: &Plan, folder: Option<&Path>) -> Result<()> {
    let total = list.len();
    let mut queue = VecDeque::from(list);
    // On resume, collect admitted work before competing for the same slots.
    // A rejected attempt can also have a record, but has no request yet.
    if std::env::var_os("NTENSE_BUILDER_SOCKET").is_none() && total > plan.max_pending {
        queue.make_contiguous().sort_by_cached_key(|e| {
            !(e.spec.is_some() && e.path.is_file() && load(&e.path).is_ok_and(|job|
                job.request.is_some() && job.output.is_none() && job.ended.is_none()))
        });
    }
    let mut pending: Vec<Pending> = vec![];
    let mut ready: VecDeque<(Entry, Job)> = VecDeque::new();
    let (tx, rx) = mpsc::channel();
    let mut uploading = 0usize;
    let mut reserved = 0u64;
    let mut running = 0usize;
    let mut large = 0usize;
    let mut completed = 0;
    let mut failures = 0;
    let mut retried = 0;
    let mut batch = std::env::var_os("NTENSE_BUILDER_SOCKET").is_none();
    let mut results = Map::new();
    let mut last = Instant::now();
    let mut poll = Instant::now();
    let mut dirty = true;
    let finish = |e: Entry, result: Result<PathBuf>| {
        let outcome = match result {
            Ok(file) => {
                if folder.is_none() && e.spec.is_none() {
                    println!("{}: saved as {}", e.id, file.display());
                }
                json!({"file":file})
            }
            Err(err) => {
                if folder.is_none() {
                    eprintln!("{}: {err}", e.id);
                }
                json!({"error":"needs_attention","category":if err.contains("checksum"){"checksum"}else if err.contains("inaudible"){"inaudible"}else if err.contains("timed out"){"timeout"}else{"request"}})
            }
        };
        (
            e.id,
            json!({"record":e.path,"attempt":e.attempt,"result":outcome}),
        )
    };
    thread::scope(|scope| -> Result<()> {
        loop {
            if dirty
                && (last.elapsed() >= Duration::from_secs(2)
                    || completed + failures == 0
                    || completed + failures == total)
            {
                let done = completed + failures == total;
                if let Some(folder) = folder {
                    let manifest = folder.join("results.json");
                    let status = json!({"total":total,"completed":completed,"needs_attention":failures,"retried":retried,
 "state":if done{if failures>0{"needs_attention"}else{"complete"}}else{"running"},"manifest":manifest});
                    if done {
                        write_json(&manifest, &Value::Object(std::mem::take(&mut results)))?;
                    }
                    write_json(&folder.join("summary.json"), &status)?;
                    if done {
                        println!("{status}");
                    }
                }
                last = Instant::now();
                dirty = false;
            }
            if completed + failures == total {
                break;
            }
            while running < plan.downloads {
                let Some(i) = ready.iter().position(|(e, _)| !e.video || large < 2) else {
                    break;
                };
                let (e, job) = ready.remove(i).unwrap();
                running += 1;
                large += usize::from(e.video);
                let tx = tx.clone();
                scope.spawn(move || {
                    let result = if job.output.is_some() {
                        fetch(api, &e.path, Duration::ZERO, false)
                    } else {
                        download_ready(api, &e.path, job)
                    };
                    let _ = tx.send(Response::Saved(e, result));
                });
            }
            // Keep requests bounded even if the desktop or connection is saturated.
            let cost: u64 = pending.iter().map(|p| p.entry.amount).sum();
            while uploading < 2
                && pending.len() + uploading + ready.len() + running < plan.max_pending
                && cost + reserved < plan.window_seconds
                && let Some(e) = queue.pop_front()
            {
                let tx = tx.clone();
                reserved += e.amount;
                uploading += 1;
                scope.spawn(move || {
                    let r = admit(api, &e);
                    let _ = tx.send(Response::Accepted(e, Box::new(r)));
                });
            }
            if !pending.is_empty() && Instant::now() >= poll {
                let mut states = vec![];
                for part in pending.chunks(48) {
                    states.extend(status_many(api, part, &mut batch))
                }
                let mut keep = vec![];
                for (mut p, state) in pending.drain(..).zip(states) {
                    let result = match state {
                        Ok(v) if v["error"].is_string() => {
                            let reason = v["error"].as_str().unwrap();
                            p.job.error_type = v["error_type"].as_str().map(str::to_owned);
                            end(&p.entry.path, &mut p.job, reason)?;
                            if p.entry.retry && v["error_type"] == "moss_silent" {
                                retried += 1;
                                queue.push_front(next_attempt(p.entry));
                                continue;
                            }
                            Err(reason.to_string())
                        }
                        Ok(v) if v["status"] == "COMPLETED" => {
                            ready.push_back((p.entry, p.job));
                            continue;
                        }
                        Ok(v)
                            if matches!(v["status"].as_str(), Some("IN_QUEUE" | "IN_PROGRESS")) =>
                        {
                            if v["status"] == "IN_QUEUE" {
                                p.started = Instant::now();
                                if let Some(t) = v["estimate_seconds"].as_u64() {
                                    p.entry.amount = t.clamp(1, 86400)
                                }
                            } else {
                                // Reserve seconds cover the waiting window, not active renders.
                                p.entry.amount = 0;
                            }
                            if p.started.elapsed()
                                < Duration::from_secs(plan.wait_minutes.saturating_mul(60))
                            {
                                keep.push(p);
                                continue;
                            }
                            Err("timed out, resume this plan to collect it".into())
                        }
                        Ok(_) => Err("unknown request status, check the original ID".into()),
                        Err(e) => Err(e),
                    };
                    failures += 1;
                    let (k, v) = finish(p.entry, result);
                    results.insert(k, v);
                    dirty = true;
                }
                pending = keep;
                poll = Instant::now() + Duration::from_secs(plan.poll_seconds);
                continue;
            }
            let wait = if pending.is_empty() {
                Duration::from_secs(1)
            } else {
                poll.saturating_duration_since(Instant::now())
            };
            let Ok(event) = rx.recv_timeout(wait) else {
                continue;
            };
            let (entry, result) = match event {
                Response::Accepted(e, r) => {
                    uploading -= 1;
                    reserved -= e.amount;
                    match *r {
                        Ok(job) if job.output.is_some() => {
                            ready.push_back((e, job));
                            continue;
                        }
                        Ok(job) if job.ended.is_some() => {
                            if e.retry && job.error_type.as_deref() == Some("moss_silent") {
                                retried += 1;
                                queue.push_front(next_attempt(e));
                                continue;
                            }
                            (e, Err(job.ended.unwrap()))
                        }
                        Ok(job) => match request(&e.path, &job) {
                            Ok(address) => {
                                pending.push(Pending {
                                    entry: e,
                                    job,
                                    address,
                                    started: Instant::now(),
                                });
                                continue;
                            }
                            Err(err) => (e, Err(err)),
                        },
                        Err(err) => (e, Err(err)),
                    }
                }
                Response::Saved(e, r) => {
                    running -= 1;
                    large -= usize::from(e.video);
                    (e, r)
                }
            };
            if result.is_ok() {
                completed += 1
            } else {
                failures += 1
            }
            let (k, v) = finish(entry, result);
            results.insert(k, v);
            dirty = true;
        }
        Ok(())
    })?;
    if failures > 0 {
        if folder.is_none() {
            return Err(format!("{failures} of {total} did not succeed"));
        }
        Err(format!("{failures} of {total} need attention"))
    } else {
        Ok(())
    }
}
