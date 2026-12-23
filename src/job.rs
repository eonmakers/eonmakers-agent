//! One request and its result. Each has a record beside its output, `NAME.job.json`, saved before the
//! request is sent. Running the same command again continues from the record, so nothing is made twice.
use crate::Result;
use crate::api::{Api, Failure, random_hex, text};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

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
}

/// A local file as an input value.
pub fn file_input(path: &Path) -> Result<Value> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::json!({ "file": path, "sha256": sha256(&bytes) }))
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
    let mut job = Job { model: model.into(), input, key: format!("eon-{}", random_hex(16)?), request: None, output: None, seed: None, ended: None };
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

/// The same request, wherever its files are now.
fn same_input(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    fn plain(value: &Value) -> Value {
        match value {
            Value::Object(file) => file["sha256"].clone(),
            Value::Array(list) => list.iter().map(plain).collect(),
            other => other.clone(),
        }
    }
    a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| plain(v) == plain(w)))
}

fn send(api: &Api, path: &Path, job: &mut Job) -> Result<()> {
    fn uploaded(api: &Api, value: &Value) -> Result<Value> {
        Ok(match value {
            Value::Object(file) => {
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
    let body: Map<_, _> = job.input.iter().map(|(k, v)| Ok((k.clone(), uploaded(api, v)?))).collect::<Result<_>>()?;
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
pub fn fetch(api: &Api, path: &Path, limit: Duration) -> Result<PathBuf> {
    let mut job = load(path)?;
    let folder = path.parent().unwrap_or(Path::new(""));
    if let Some(output) = &job.output {
        let file = folder.join(output);
        return if file.exists() { Ok(file) } else { Err(format!("{} was saved before and is gone now", file.display())) };
    }
    if let Some(reason) = &job.ended {
        return Err(format!("the request ended without a result: {reason}"));
    }
    let address = request(path, &job)?;
    let (mut started, mut shown, mut pause) = (Instant::now(), String::new(), 1);
    loop {
        let state = api.get(&format!("{address}/status"))?;
        if let Some(error) = state["error"].as_str() {
            end(path, &mut job, error)?;
            return Err(format!("the request ended without a result: {error}"));
        }
        if state["status"] == "COMPLETED" {
            break;
        }
        let now = describe(&state);
        if now != shown {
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
    let result = api.get(&address)?;
    let file = ["video", "audio", "image"].iter().map(|k| &result[*k]).find(|v| v.is_object()).ok_or("the result holds no file")?;
    let (url, size) = (text(file, "url")?, file["file_size"].as_u64().filter(|n| *n > 0).ok_or("the result has no file size")?);
    let extension: String = text(file, "file_name")?.rsplit_once('.').map(|(_, e)| e.chars().filter(char::is_ascii_alphanumeric).collect()).unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let output = format!("{}.{}", name.strip_suffix(RECORD).unwrap_or(&name), if extension.is_empty() { "bin" } else { &extension });
    api.download(&url, size, &folder.join(&output))?;
    job.output = Some(output.clone());
    job.seed = result.get("seed").cloned();
    save(path, &job)?;
    // The file is safe here. The service deletes its copy later if this fails.
    if let Err(error) = api.received(&address, &url, size) {
        eprintln!("eon: the file is saved, but the service was not told: {error}");
    }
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
