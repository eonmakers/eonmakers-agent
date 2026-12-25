//! A small stand-in for the media service, and a clean folder to run `eon` in.
#![allow(dead_code)]
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::{env, fs, thread};

pub const KEY: &str = "sp-test-key";
pub const RESULT: &[u8] = b"fLaC made by the test";

#[derive(Clone)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}
impl Seen {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

/// What to answer: status, extra headers, body. `None` closes the connection without an answer.
pub type Answer = Option<(u16, Vec<(&'static str, String)>, Vec<u8>)>;

pub struct Service {
    pub url: String,
    pub seen: Arc<Mutex<Vec<Seen>>>,
}
impl Service {
    /// `special` answers first; returning `Err(())` leaves it to the ordinary service.
    pub fn new(special: impl Fn(&Seen, usize) -> Result<Answer, ()> + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (seen, special, polls) = (Arc::new(Mutex::new(vec![])), Arc::new(special), Arc::new(AtomicU32::new(0)));
        let log = seen.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, special, polls) = (log.clone(), special.clone(), polls.clone());
                thread::spawn(move || serve(stream, &log, &*special, &polls));
            }
        });
        Service { url, seen }
    }
    pub fn plain() -> Self {
        Service::new(|_, _| Err(()))
    }
    pub fn count(&self, method: &str, part: &str) -> usize {
        self.seen.lock().unwrap().iter().filter(|s| s.method == method && s.path.contains(part)).count()
    }
    pub fn all(&self, method: &str, part: &str) -> Vec<Seen> {
        self.seen.lock().unwrap().iter().filter(|s| s.method == method && s.path.contains(part)).cloned().collect()
    }
}

pub fn answer(status: u16, body: Value) -> Answer {
    Some((status, vec![], body.to_string().into_bytes()))
}

type Special = dyn Fn(&Seen, usize) -> Result<Answer, ()> + Send + Sync;
fn serve(stream: TcpStream, log: &Mutex<Vec<Seen>>, special: &Special, polls: &AtomicU32) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut first = line.split_whitespace().map(str::to_string);
    let (method, path) = (first.next().unwrap(), first.next().unwrap());
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let Some((name, value)) = line.trim().split_once(':') else { break };
        headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
    }
    let mut body = vec![0; headers.get("content-length").map_or(0, |n| n.parse().unwrap())];
    reader.read_exact(&mut body).unwrap();
    let seen = Seen { method, path, headers, body };
    let nth = {
        let mut log = log.lock().unwrap();
        log.push(seen.clone());
        log.iter().filter(|s| s.method == seen.method && s.path == seen.path).count()
    };
    let answer = special(&seen, nth).unwrap_or_else(|()| ordinary(&seen, polls));
    let Some((status, extra, body)) = answer else { return };
    let mut head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n", body.len());
    for (name, value) in extra {
        head += &format!("{name}: {value}\r\n");
    }
    let mut stream = stream;
    let _ = stream.write_all((head + "\r\n").as_bytes()).and_then(|()| stream.write_all(&body)).and_then(|()| stream.flush());
}

fn ordinary(seen: &Seen, polls: &AtomicU32) -> Answer {
    // Addresses name another host on purpose: the key must go only to the configured one.
    let base = "https://elsewhere.invalid/v1/queue/qwen/qwen3-tts/requests/r1";
    let path = seen.path.as_str();
    if seen.headers.get("authorization").map(String::as_str) != Some("Bearer sp-test-key") {
        return answer(401, json!({ "detail": "A valid API key is required.", "type": "unauthorized" }));
    }
    match seen.method.as_str() {
        "POST" if path == "/v1/files" => answer(200, json!({ "url": "https://elsewhere.invalid/v1/files/f1/voice.flac" })),
        "POST" => answer(200, json!({ "request_id": "r1", "status": "IN_QUEUE", "response_url": base })),
        "PUT" if path.ends_with("/received") => answer(200, json!({ "status": "OK" })),
        "PUT" => answer(200, json!({ "status": "CANCELLED" })),
        _ if path.ends_with("/status") => match polls.fetch_add(1, Ordering::SeqCst) {
            0 => answer(200, json!({ "status": "IN_QUEUE", "queue_position": 2 })),
            1 => answer(200, json!({ "status": "IN_PROGRESS" })),
            _ => answer(200, json!({ "status": "COMPLETED" })),
        },
        _ if path.contains("/files/") => Some((200, vec![], RESULT.to_vec())),
        _ if path.contains("/requests/") => answer(200, json!({ "audio": { "url": "https://elsewhere.invalid/v1/files/o1/audio.flac", "file_name": "audio.flac", "file_size": RESULT.len() }, "seed": 0 })),
        _ => answer(404, json!({ "detail": "Not found.", "type": "not_found" })),
    }
}

/// A folder that is removed afterwards. It is also the home folder for the commands run in it.
pub struct Place(pub PathBuf);
impl Place {
    pub fn new(name: &str) -> Self {
        // Tests run at the same time, and two may choose the same name.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = env::temp_dir().join(format!("eon-test-{}-{}-{name}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Place(path)
    }
    pub fn path(&self, name: &str) -> PathBuf {
        name.split('/').fold(self.0.clone(), |p, part| p.join(part))
    }
    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_eon"));
        command.args(args).current_dir(&self.0).env("HOME", &self.0).env("USERPROFILE", &self.0);
        for name in ["NTENSE_MEDIA_BASE_URL", "NTENSE_API_KEY", "CLAUDE_CONFIG_DIR"] {
            command.env_remove(name);
        }
        command
    }
    pub fn eon(&self, args: &[&str]) -> Ran {
        self.command(args).output().unwrap().into()
    }
    pub fn with(&self, service: &Service, args: &[&str]) -> Ran {
        self.command(args).env("NTENSE_MEDIA_BASE_URL", &service.url).env("NTENSE_API_KEY", KEY).output().unwrap().into()
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Ran {
    pub ok: bool,
    pub out: String,
    pub err: String,
}
impl From<Output> for Ran {
    fn from(o: Output) -> Self {
        Ran { ok: o.status.success(), out: String::from_utf8(o.stdout).unwrap(), err: String::from_utf8(o.stderr).unwrap() }
    }
}
impl Ran {
    #[track_caller]
    pub fn good(self) -> String {
        assert!(self.ok, "failed: {}{}", self.out, self.err);
        self.out
    }
    #[track_caller]
    pub fn bad(self, expected: &str) {
        assert!(!self.ok, "should have failed: {}", self.out);
        assert!(self.err.contains(expected), "expected {expected:?} in: {}", self.err);
        assert!(!self.err.contains(KEY), "the key was printed");
    }
}

pub fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// Whether ffmpeg is here. The tests that need it are skipped without it, except in CI.
pub fn has_ffmpeg() -> bool {
    let here = Command::new("ffmpeg").arg("-version").output().is_ok();
    if !here {
        assert!(env::var_os("CI").is_none(), "ffmpeg is missing");
        eprintln!("skipped: no ffmpeg");
    }
    here
}

/// Stops the pages of a place when the test ends, even if it fails.
pub struct Pages<'a>(pub &'a Place);
impl Drop for Pages<'_> {
    fn drop(&mut self) {
        let _ = self.0.eon(&["web", "stop", "--force"]);
    }
}
impl Pages<'_> {
    /// The addresses of the running pages.
    pub fn running(&self) -> Vec<String> {
        self.0.eon(&["web", "status"]).good().lines().filter_map(|l| l.split_whitespace().find(|w| w.starts_with("http"))).map(str::to_string).collect()
    }
}

pub struct Got(pub u16, pub ureq::http::HeaderMap, pub Vec<u8>);
impl Got {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.2).unwrap()
    }
}
pub fn ask(url: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> Got {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut request = ureq::http::Request::builder().uri(format!("{}{path}", url.trim_end_matches('/'))).method(if body.is_some() { "POST" } else { "GET" });
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = match body {
        Some(body) => agent.run(request.body(body.to_string().into_bytes()).unwrap()).unwrap(),
        None => agent.run(request.body(()).unwrap()).unwrap(),
    };
    Got(response.status().as_u16(), response.headers().clone(), response.body_mut().read_to_vec().unwrap())
}
pub fn get(url: &str, path: &str) -> Value {
    ask(url, path, &[], None).json()
}
pub fn post(url: &str, path: &str, body: Value) -> Got {
    ask(url, path, &[], Some(body))
}
