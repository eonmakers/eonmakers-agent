//! One request and its result. Each has a record beside its output, `NAME.job.json`, saved before the
//! request is sent. Running the same command again continues from the record, so nothing is made twice.
use crate::{Result, config};
use crate::api::{Api, Failure, random_hex, text};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub mod batch;
const RECORD: &str = ".job.json";

#[derive(Serialize, Deserialize)]
pub struct Job {
    pub model: String,
    /// What was asked for. Files are `{"file", "sha256"}`.
    pub input: Map<String, Value>,
    key: String,
    /// The request's address, once the service has accepted it.
    #[serde(skip_serializing_if = "Option::is_none")]
    request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<Value>,
    /// Why there is no result, when the request ended without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    ended: Option<String>,
    #[serde(default,skip_serializing_if = "Option::is_none")]
    error_type: Option<String>,
    #[serde(default,skip_serializing_if = "Option::is_none")]
    digest: Option<String>,
    #[serde(default,skip_serializing_if = "Option::is_none")]
    pending_receipt: Option<(String,u64)>,
}

/// A local file as an input value.
pub fn file_input(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json!({ "file": path, "sha256": sha256(&bytes) }))
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The record for an output such as `lines/line-01`. A record's own path or a result's path also works.
pub fn record_path(out: &Path) -> Result<PathBuf> {
    let name = out.file_name().ok_or("give a name for the output, such as lines/line-01")?.to_string_lossy().into_owned();
    if name.ends_with(RECORD) {
        return Ok(out.to_path_buf());
    }
    let exact = out.with_file_name(format!("{name}{RECORD}"));
    if !exact.exists() && let Some((stem, _)) = name.rsplit_once('.') {
        let without = out.with_file_name(format!("{stem}{RECORD}"));
        if without.exists() {
            return Ok(without);
        }
    }
    Ok(exact)
}

/// Start a request, or continue the one already recorded for this output.
pub fn start(api: &Api, model: &str, input: Map<String, Value>, out: &Path, replace: bool) -> Result<(PathBuf, Job)> {
    let path = record_path(out)?;
    let mut job = Job { model: model.into(), input, key: format!("eon-{}", random_hex(16)?), request: None, output: None, seed: None, ended: None, error_type: None, digest: None, pending_receipt: None };
    if path.exists() && !replace {
        let old = load(&path)?;
        if old.model != job.model || !same_input(&old.input, &job.input) {
            return Err(format!("{} already holds a different request. Choose another --out, or add --replace", path.display()));
        }
        if let Some(reason) = &old.ended {
            return Err(format!("this request ended without a result: {reason}. Add --replace to make a new one"));
        }
        // Files are read from where they are now.
        job = Job { input: job.input, ..old };
    } else if !replace && let Some(taken) = taken(&path) {
        return Err(format!("{} already exists. Choose another --out, or add --replace", taken.display()));
    }
    if job.request.is_none() {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        send(api, &path, &mut job)?;
    }
    Ok((path, job))
}

/// A media file that this output would replace.
fn taken(record: &Path) -> Option<PathBuf> {
    let name = record.file_name()?.to_string_lossy().into_owned();
    let stem = name.strip_suffix(RECORD)?;
    ["mp4", "flac", "mp3", "wav", "png", "jpg", "webp"].iter().map(|e| record.with_file_name(format!("{stem}.{e}"))).find(|p| p.exists())
}

/// An input value with each file as its hash.
fn plain(value: &Value) -> Value {
    match value {
        Value::Object(file) if file.contains_key("sha256") && file.contains_key("file") => file["sha256"].clone(),
        Value::Array(list) => list.iter().map(plain).collect(),
        other => other.clone(),
    }
}
/// The same value, wherever its files are now.
pub fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    a.map(plain) == b.map(plain)
}
fn same_input(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    a.len() == b.len() && a.iter().all(|(k, v)| same(Some(v), b.get(k)))
}

/// A short name for a request, the same whenever it is the same.
pub fn name(model: &str, input: &Map<String, Value>) -> String {
    let plain: Vec<_> = input.iter().map(|(k, v)| json!([k, plain(v)])).collect();
    sha256(json!([model, plain]).to_string().as_bytes())[..12].to_string()
}

/// Something to make, kept under a name that is the same whenever the request is the same.
pub struct Request {
    pub model: &'static str,
    pub input: Map<String, Value>,
    pub out: PathBuf,
}
/// Makes things once and keeps them in a folder, usually `made` beside a plan.
pub struct Maker {
    pub made: PathBuf,
    api: OnceCell<Api>,
}
impl Maker {
    pub fn new(made: PathBuf) -> Self {
        Maker { made, api: OnceCell::new() }
    }
    pub fn api(&self) -> Result<&Api> {
        if self.api.get().is_none() {
            let _ = self.api.set(Api::new(config::service()?));
        }
        self.api.get().ok_or_else(|| "the media service is not set up".into())
    }
    pub fn request(&self, model: &'static str, folder: &str, id: &str, input: Value) -> Result<Request> {
        let Value::Object(input) = input else { return Err("a request needs named values".into()) };
        let out = self.made.join(folder).join(format!("{id}-{}", name(model, &input)));
        Ok(Request { model, input, out })
    }
    /// Ask for something, without waiting. What is here already is not asked for.
    pub fn ask(&self, r: &Request) -> Result<()> {
        if made(&r.out).is_none() {
            start(self.api()?, r.model, r.input.clone(), &r.out, lost(&r.out))?;
        }
        Ok(())
    }
    pub fn get(&self, r: &Request, limit: Duration) -> Result<PathBuf> {
        match made(&r.out) {
            Some(file) => Ok(file),
            None => {
                self.ask(r)?;
                fetch(self.api()?, &record_path(&r.out)?, limit, false)
            }
        }
    }
}

/// The result of a request that is finished and still here.
pub fn made(out: &Path) -> Option<PathBuf> {
    let path = record_path(out).ok()?;
    Some(path.with_file_name(load(&path).ok()?.output?)).filter(|p| p.is_file())
}
/// Whether a request ended without a result, or its result has been deleted.
pub fn lost(out: &Path) -> bool {
    record_path(out).and_then(|p| load(&p)).is_ok_and(|job| job.ended.is_some() || (job.output.is_some() && made(out).is_none()))
}

fn send(api: &Api, path: &Path, job: &mut Job) -> Result<()> {
    fn uploaded(api: &Api, value: &Value) -> Result<Value> {
        Ok(match value {
            Value::Object(file) if file.contains_key("sha256") && file.contains_key("file") => {
                let from = PathBuf::from(file["file"].as_str().unwrap_or_default());
                let bytes = fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?;
                if file["sha256"] != sha256(&bytes).as_str() {
                    return Err(format!("{} changed after this request was made. Add --replace to use the new file", from.display()));
                }
                api.upload(&from, &bytes)?.into()
            }
            Value::Array(list) => Value::Array(list.iter().map(|v| uploaded(api, v)).collect::<Result<_>>()?),
            other => other.clone(),
        })
    }
    let body: Map<_, _> = job.input.iter().map(|(k, v)| Ok((k.clone(), if job.model=="motion/render" {v.clone()} else {uploaded(api, v)?}))).collect::<Result<_>>()?;
    let before = fs::read(path).ok();
    save(path, job)?;
    let answer = api.submit(&job.model, &Value::Object(body), &job.key).map_err(|failure| {
        if matches!(failure, Failure::Final(_)) {
            // Nothing was started, so a corrected request can use this name.
            let _ = before.map_or_else(|| fs::remove_file(path), |old| fs::write(path, old));
        }
        String::from(failure)
    })?;
    job.request = Some(text(&answer, "response_url")?);
    save(path, job)
}

pub fn load(path: &Path) -> Result<Job> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("{} is not a job record: {e}", path.display()))
}

fn save(path: &Path, job: &Job) -> Result<()> {
    let part = path.with_extension("json.part");
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&part)?;
        file.write_all(serde_json::to_string_pretty(job)?.as_bytes())?;
        file.sync_all()?;
        fs::rename(&part, path)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

fn request(path: &Path, job: &Job) -> Result<String> {
    job.request.clone().ok_or_else(|| format!("{}: the service has not accepted this request yet. Run the same command again", path.display()))
}

/// One line about a request, without waiting.
pub fn status(api: &Api, path: &Path) -> Result<String> {
    let mut job = load(path)?;
    if let Some(output) = &job.output {
        return Ok(format!("saved as {output}"));
    }
    if let Some(reason) = &job.ended {
        return Ok(format!("ended without a result: {reason}"));
    }
    let state = api.get(&format!("{}/status", request(path, &job)?))?;
    if let Some(error) = state["error"].as_str() {
        job.error_type=state["error_type"].as_str().map(str::to_owned);
        return end(path, &mut job, error).map(|()| format!("ended without a result: {error}"));
    }
    Ok(describe(&state))
}

fn describe(state: &Value) -> String {
    match state["status"].as_str() {
        Some("IN_QUEUE") => match state["queue_position"].as_u64() {
            Some(n) if n > 0 => format!("waiting, {n} ahead"),
            _ => "waiting to start".into(),
        },
        Some("COMPLETED") => "ready to download".into(),
        _ => "being made".into(),
    }
}

fn end(path: &Path, job: &mut Job, reason: &str) -> Result<()> {
    job.ended = Some(reason.trim_end_matches('.').to_string());
    save(path, job)
}

/// Wait for the result and save it beside the record. Time in the queue does not count against `limit`.
/// `tell` says how it is going from the start. Otherwise it is said only after a minute.
pub fn fetch(api: &Api, path: &Path, limit: Duration, tell: bool) -> Result<PathBuf> {
    let mut job = load(path)?;
    let folder = path.parent().unwrap_or(Path::new(""));
    if let Some(output) = &job.output {
        let file = folder.join(output);
        if !file.is_file() {return Err(format!("{} was saved before and is gone now", file.display()));}
        if let Some(expected)=&job.digest && digest_file(&file)? != *expected {return Err("saved media failed its checksum".into());}
        receipt(api,path,&mut job)?;
        return Ok(file);
    }
    if let Some(reason) = &job.ended {
        return Err(format!("the request ended without a result: {reason}"));
    }
    let address = request(path, &job)?;
    let begun = Instant::now();
    let (mut started, mut shown, mut pause) = (begun, String::new(), 1);
    loop {
        let state = api.get(&format!("{address}/status"))?;
        if let Some(error) = state["error"].as_str() {
            job.error_type=state["error_type"].as_str().map(str::to_owned);
            end(path, &mut job, error)?;
            return Err(format!("the request ended without a result: {error}"));
        }
        if state["status"] == "COMPLETED" {
            break;
        }
        let now = describe(&state);
        if now != shown && (tell || begun.elapsed() > Duration::from_secs(60)) {
            eprintln!("{}: {now}", path.display());
            shown = now;
        }
        if state["status"] == "IN_QUEUE" {
            started = Instant::now();
        } else if started.elapsed() > limit {
            return Err(format!("still being made after {} minutes. It has not been stopped: run eon media fetch {} later", limit.as_secs().div_ceil(60), path.display()));
        }
        sleep(Duration::from_secs(pause));
        pause = (pause + 1).min(5);
    }
    download_ready(api,path,job)
}

fn digest_file(path:&Path)->Result<String> {
    let mut hash=Sha256::new();
    std::io::copy(&mut fs::File::open(path).map_err(|e|e.to_string())?,&mut hash).map_err(|e|e.to_string())?;
    Ok(format!("{:x}",hash.finalize()))
}

fn receipt(api:&Api,path:&Path,job:&mut Job)->Result<()> {
    if let Some((url,size))=&job.pending_receipt {
        if let Err(error)=api.received(&request(path,job)?,url,*size) {
            eprintln!("eon: the file is saved, but the service was not told: {error}");
        } else {
            job.pending_receipt=None;
            save(path,job)?;
        }
    }
    Ok(())
}

fn download_ready(api:&Api,path:&Path,mut job:Job)->Result<PathBuf> {
    let folder=path.parent().unwrap_or(Path::new(""));
    let address=request(path,&job)?;
    let result = api.result(&address)?;
    let file = ["video", "audio", "image"].iter().map(|k| &result[*k]).find(|v| v.is_object()).ok_or("the result holds no file")?;
    let (url, size) = (text(file, "url")?, file["file_size"].as_u64().filter(|n| *n > 0).ok_or("the result has no file size")?);
    let extension: String = text(file, "file_name")?.rsplit_once('.').map(|(_, e)| e.chars().filter(char::is_ascii_alphanumeric).collect()).unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let output = format!("{}.{}", name.strip_suffix(RECORD).unwrap_or(&name), if extension.is_empty() { "bin" } else { &extension });
    let target=folder.join(&output);
    let staged=target.with_extension(format!("{extension}.receiving"));
    api.download(&url, size, &staged)?;
    let digest=digest_file(&staged)?;
    if let Some(want)=file["sha256"].as_str() && !digest.eq_ignore_ascii_case(want) {
        let _=fs::remove_file(staged);
        return Err("download checksum mismatch".into());
    }
    fs::rename(staged,&target).map_err(|e|e.to_string())?;
    job.digest=Some(digest);
    job.pending_receipt=Some((url,size));
    job.output = Some(output.clone());
    job.seed = result.get("seed").cloned();
    save(path, &job)?;
    receipt(api,path,&mut job)?;
    Ok(folder.join(output))
}

pub fn cancel(api: &Api, path: &Path) -> Result<String> {
    let mut job = load(path)?;
    if job.output.is_some() || job.ended.is_some() {
        return Ok("already finished".into());
    }
    let answer = api.put(&format!("{}/cancel", request(path, &job)?), &Value::Object(Map::new()));
    Ok(match answer {
        Ok(answer) if answer["status"] == "CANCELLED" => {
            end(path, &mut job, "it was cancelled")?;
            "cancelled".into()
        }
        Ok(_) => "asked to stop. Check its status".into(),
        Err(error) if error.contains("[400") => "already finished".into(),
        Err(error) if error.contains("[409") => "cannot be stopped. It may still finish".into(),
        Err(error) => return Err(error),
    })
}
