//! Pages that a tool shows in the user's browser. Each tool has one page running at a time: starting it
//! again reuses that page, unless a new one is asked for. A page runs in the background, so the command
//! that starts it returns at once.
use crate::Result;
use crate::api::random_hex;
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, thread};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// An open page asks for news every few seconds. One that nobody has looked at for this long stops.
const IDLE: Duration = Duration::from_secs(8 * 60 * 60);
const BODY_LIMIT: u64 = 4 * 1024 * 1024;

// ---------------------------------------------------------------- commands

#[derive(Subcommand)]
pub enum Command {
    /// Show the pages that are running
    Status,
    /// Stop a tool's page, or every page
    Stop {
        /// Such as cut
        tool: Option<String>,
        /// Stop even if there is unsaved work
        #[arg(long)]
        force: bool,
    },
}

#[derive(Args)]
#[group(id = "web_options")]
pub struct Options {
    /// Start another page beside the one that is running
    #[arg(long)]
    new: bool,
    /// Do not open the browser
    #[arg(long)]
    no_open: bool,
    /// Port to use. Usually 8765
    #[arg(long)]
    port: Option<u16>,
    /// Address to listen on. Anyone who can reach it can use the page and see your files
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// Used by eon itself: run the page in this process, under this name
    #[arg(long, hide = true)]
    serve: Option<String>,
}

pub fn run(command: Command) -> Result<()> {
    let pages = running()?;
    match command {
        Command::Status => {
            for (page, state) in &pages {
                println!("{}: {} {}", page.tool, page.url, state["summary"].as_str().unwrap_or(""));
            }
            if pages.is_empty() {
                println!("no pages are running");
            }
        }
        Command::Stop { tool, force } => {
            let chosen: Vec<_> = pages.iter().filter(|(p, _)| tool.as_ref().is_none_or(|t| *t == p.tool)).collect();
            if chosen.is_empty() {
                println!("not running");
            }
            for (page, state) in chosen {
                stop(page, state, force)?;
                println!("{}: stopped", page.tool);
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- paths

/// The full path, with links followed.
pub fn real(path: &Path) -> Result<PathBuf> {
    let path = match (path.strip_prefix("~"), env::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    };
    let full = fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Windows gives \\?\C:\..., which other programs do not all accept.
    Ok(match full.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| s.as_bytes().get(1) == Some(&b':')) {
        Some(plain) => PathBuf::from(plain),
        None => full,
    })
}

/// A path as text, to pass to another process.
pub fn text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| format!("{}: this name cannot be used", path.display()))
}

// ---------------------------------------------------------------- one page for each tool

/// A running page, as recorded for later commands.
#[derive(Serialize, Deserialize)]
struct Page {
    tool: String,
    id: String,
    url: String,
    #[serde(skip)]
    record: PathBuf,
}

fn folder() -> Result<PathBuf> {
    let home = env::home_dir().filter(|h| h.is_absolute()).ok_or("your home folder could not be found")?;
    let folder = home.join(".eon").join("web");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(folder)
}

/// Every page that answers, with its state. Records left by pages that have gone are cleared.
fn running() -> Result<Vec<(Page, Value)>> {
    let folder = folder()?;
    let mut pages = vec![];
    for entry in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
        let record = entry.path();
        if record.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Some(page) = fs::read(&record).ok().and_then(|raw| serde_json::from_slice::<Page>(&raw).ok()) else { continue };
        let page = Page { record, ..page };
        // The id shows that this is our page, and not another program that now has its port.
        match call(&page, "GET", "/api/state", None) {
            Ok(state) if state["id"] == page.id.as_str() => pages.push((page, state)),
            _ => drop(fs::remove_file(&page.record)),
        }
    }
    pages.sort_by(|a, b| a.0.record.cmp(&b.0.record));
    Ok(pages)
}

fn call(page: &Page, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let config = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).proxy(None).timeout_global(Some(Duration::from_secs(if body.is_some() { 60 } else { 5 }))).build();
    let request = ureq::http::Request::builder().method(method).uri(format!("{}{path}", page.url.trim_end_matches('/')));
    let bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
    let agent: ureq::Agent = config.into();
    let sent = if method == "GET" { agent.run(request.body(()).map_err(|e| e.to_string())?) } else { agent.run(request.body(&bytes[..]).map_err(|e| e.to_string())?) };
    let mut response = sent.map_err(|e| e.to_string())?;
    let good = response.status().is_success();
    let answer: Value = serde_json::from_slice(&response.body_mut().read_to_vec().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if good { Ok(answer) } else { Err(answer["error"].as_str().unwrap_or("the page refused").to_string()) }
}

fn stop(page: &Page, state: &Value, force: bool) -> Result<()> {
    if state["unsaved"] == true && !force {
        return Err(format!("{} has unsaved work at {}. Ask the user to save it. If they do not want it: eon web stop {} --force", page.tool, page.url, page.tool));
    }
    // The page may be gone before its answer arrives. What counts is that it stops and frees its port.
    let _ = call(page, "POST", "/api/quit", Some(&json!({})));
    for _ in 0..100 {
        if call(page, "GET", "/api/state", None).is_err() {
            let _ = fs::remove_file(&page.record);
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(format!("{} at {} does not stop", page.tool, page.url))
}

/// Show `tool` in the browser, showing what `open` names. `args` start the same tool in a new process.
/// Returns after the page is ready.
pub fn show(tool: &str, options: &Options, args: &[String], open: Option<&Value>) -> Result<()> {
    let folder = folder()?;
    let lock = File::create(folder.join(format!("{tool}.lock"))).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let mut found = None;
    if !options.new {
        let main = folder.join(format!("{tool}.json"));
        found = running()?.into_iter().find(|(page, _)| page.record == main);
    }
    if let Some((page, state)) = &found {
        let address = url(&options.host, options.port.unwrap_or(0));
        let elsewhere = match options.port {
            Some(_) => page.url != address,
            None => page.url.rsplit_once(':').map(|p| p.0) != address.rsplit_once(':').map(|p| p.0),
        };
        if state["program"] != VERSION || elsewhere {
            stop(page, state, false)?;
            found = None;
        }
    }
    let page = match found {
        Some((page, _)) => {
            if let Some(open) = open {
                call(&page, "POST", "/api/open", Some(open))?;
            }
            println!("{tool} is already running: {}", page.url);
            page
        }
        None => {
            let page = start(&folder, tool, options, args)?;
            println!("{tool}: {}", page.url);
            page
        }
    };
    if !options.no_open {
        open_browser(&page.url);
    }
    println!("Stop it with: eon web stop {tool}");
    Ok(())
}

fn start(folder: &Path, tool: &str, options: &Options, args: &[String]) -> Result<Page> {
    let id = random_hex(8)?;
    let name = if options.new { format!("{tool}-{id}") } else { tool.to_string() };
    let (record, log) = (folder.join(format!("{name}.json")), folder.join(format!("{name}.log")));
    let output = File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let mut process = Process::new(env::current_exe().map_err(|e| e.to_string())?);
    process.args(args).args(["--host", &options.host, "--serve", &format!("{name}:{id}")]);
    if let Some(port) = options.port {
        process.args(["--port", &port.to_string()]);
    }
    process.stdin(Stdio::null()).stdout(output.try_clone().map_err(|e| e.to_string())?).stderr(output);
    detach(&mut process);
    let mut child = process.spawn().map_err(|e| e.to_string())?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        if let Some(page) = fs::read(&record).ok().and_then(|raw| serde_json::from_slice::<Page>(&raw).ok()).filter(|p| p.id == id) {
            return Ok(Page { record, ..page });
        }
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            let said = fs::read_to_string(&log).unwrap_or_default();
            return Err(said.trim().trim_start_matches("eon: ").to_string());
        }
        thread::sleep(Duration::from_millis(30));
    }
    let _ = child.kill();
    Err(format!("{tool} did not start. See {}", log.display()))
}

/// Let the page outlive the command, the terminal and the agent that started it.
#[cfg(unix)]
fn detach(process: &mut Process) {
    use std::os::unix::process::CommandExt;
    process.process_group(0);
}
#[cfg(windows)]
fn detach(process: &mut Process) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    process.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    keep_output();
}
/// Windows gives a new program every open handle that may be passed on. A page would then hold the output of this
/// command open, and an agent that reads it would wait until the page stops.
#[cfg(windows)]
fn keep_output() {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetHandleInformation(handle: RawHandle, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for handle in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
        // SAFETY: these are this program's own handles, which stay open. A missing one is refused without harm.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
}
#[cfg(not(windows))]
fn keep_output() {}

pub(crate) fn open_browser(url: &str) {
    keep_output();
    let mut process = if cfg!(windows) {
        let mut p = Process::new("rundll32");
        p.arg("url.dll,FileProtocolHandler");
        p
    } else {
        Process::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    if process.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_err() {
        println!("Open this address in a browser on this computer: {url}");
    }
}

fn url(host: &str, port: u16) -> String {
    if host.contains(':') { format!("http://[{host}]:{port}/") } else { format!("http://{host}:{port}/") }
}

// ---------------------------------------------------------------- serving

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub body: Value,
    range: Option<String>,
}

pub enum Reply {
    Json(u16, Value),
    Bytes(&'static str, Arc<Vec<u8>>),
    File(&'static str, PathBuf),
    /// A file of someone's page, as EonMakers serves it: no cookies, and nothing outside the addresses that start like this.
    Sealed(&'static str, PathBuf, String),
    Missing,
}

/// A tool's page.
pub trait Tool: Send + Sync + 'static {
    fn reply(&self, request: &Request) -> Result<Reply>;
    /// A line about what it is doing, and whether there is unsaved work.
    fn state(&self) -> (String, bool);
}

impl Options {
    /// Set when this process is the page itself.
    pub fn serving(&self) -> bool {
        self.serve.is_some()
    }

    /// Run the page until it is told to stop.
    pub fn serve(&self, tool: impl Tool) -> Result<()> {
        let (name, id) = self.serve.as_deref().and_then(|s| s.split_once(':')).ok_or("--serve is for eon itself")?;
        let wanted = self.port.unwrap_or(8765);
        // Another program may have the usual port. A port that was asked for is not swapped.
        let listener = TcpListener::bind((self.host.as_str(), wanted))
            .or_else(|e| if self.port.is_none() { TcpListener::bind((self.host.as_str(), 0)) } else { Err(e) })
            .map_err(|e| format!("port {wanted} on {}: {e}", self.host))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let record = folder()?.join(format!("{name}.json"));
        let page = Page { tool: name.split('-').next().unwrap_or(name).into(), id: id.into(), url: url(&self.host, port), record: PathBuf::new() };
        let part = record.with_extension("part");
        fs::write(&part, serde_json::to_vec(&page).map_err(|e| e.to_string())?).and_then(|()| fs::rename(&part, &record)).map_err(|e| format!("{}: {e}", record.display()))?;
        println!("{}", page.url);
        listen(listener, &self.host, id, Arc::new(tool));
        // A page started since then has its own record.
        if fs::read(&record).ok().and_then(|raw| serde_json::from_slice::<Page>(&raw).ok()).is_some_and(|p| p.id == id) {
            let _ = fs::remove_file(&record);
        }
        if name != page.tool {
            let _ = fs::remove_file(record.with_extension("log"));
        }
        Ok(())
    }
}

/// Serve a page for as long as this process runs, for its own use. Returns its address.
pub fn quietly(tool: impl Tool) -> Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    thread::spawn(move || listen(listener, "127.0.0.1", "", Arc::new(tool)));
    Ok(url("127.0.0.1", port))
}

struct Server<T> {
    tool: Arc<T>,
    host: String,
    id: String,
    stopping: AtomicBool,
    started: Instant,
    /// Seconds after `started`.
    last_seen: AtomicU64,
}

fn listen(listener: TcpListener, host: &str, id: &str, tool: Arc<impl Tool>) {
    let server = Arc::new(Server { tool, host: host.into(), id: id.into(), stopping: AtomicBool::new(false), started: Instant::now(), last_seen: AtomicU64::new(0) });
    let own = listener.local_addr().ok();
    let wake = move || {
        if let Some(mut own) = own {
            if own.ip().is_unspecified() {
                own.set_ip(if own.is_ipv4() { IpAddr::from([127, 0, 0, 1]) } else { IpAddr::from([0, 0, 0, 0, 0, 0, 0, 1]) });
            }
            let _ = TcpStream::connect_timeout(&own, Duration::from_secs(1));
        }
    };
    let watched = server.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(60));
        if watched.started.elapsed().as_secs().saturating_sub(watched.last_seen.load(Ordering::Relaxed)) > IDLE.as_secs() {
            watched.stopping.store(true, Ordering::SeqCst);
            wake();
        }
    });
    for stream in listener.incoming() {
        if server.stopping.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let server = server.clone();
        thread::spawn(move || {
            // An error here means that the browser went away.
            let _ = server.answer(stream);
            if server.stopping.load(Ordering::SeqCst) {
                wake();
            }
        });
    }
}

impl<T: Tool> Server<T> {
    fn answer(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        let mut head = BufReader::new(stream.try_clone()?).take(64 * 1024);
        let mut line = String::new();
        head.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (Some(method), Some(target)) = (words.next(), words.next()) else { return Ok(()) };
        let mut headers = HashMap::new();
        loop {
            let mut line = String::new();
            head.read_line(&mut line)?;
            let Some((name, value)) = line.trim_end().split_once(':') else { break };
            headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
        }
        let quiet = method == "HEAD";
        // Read the body even if the answer is no. Closing with some of it unread can lose the answer.
        let length = headers.get("content-length").and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        let mut raw = vec![];
        head.set_limit(length.min(BODY_LIMIT));
        head.read_to_end(&mut raw)?;
        if length > BODY_LIMIT {
            return send(&mut stream, quiet, 413, "application/json", &[], br#"{"error":"the request is too large"}"#);
        }
        if !self.trusted(method, &headers) {
            return send(&mut stream, quiet, 403, "application/json", &[], br#"{"error":"this request came from another site"}"#);
        }
        self.last_seen.store(self.started.elapsed().as_secs(), Ordering::Relaxed);
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let request = Request {
            method: if quiet { "GET".into() } else { method.into() },
            path: path.into(),
            query: query.split('&').filter_map(|pair| pair.split_once('=')).map(|(k, v)| (k.into(), percent_encoding::percent_decode_str(v).decode_utf8_lossy().into_owned())).collect(),
            body: if raw.is_empty() { json!({}) } else { serde_json::from_slice(&raw).unwrap_or(Value::Null) },
            range: headers.get("range").cloned(),
        };
        let reply = match (request.method.as_str(), path) {
            ("GET", "/api/state") => {
                let (summary, unsaved) = self.tool.state();
                Reply::Json(200, json!({ "id": self.id, "program": VERSION, "summary": summary, "unsaved": unsaved }))
            }
            ("POST", "/api/quit") => {
                self.stopping.store(true, Ordering::SeqCst);
                Reply::Json(200, json!({ "ok": true }))
            }
            _ => self.tool.reply(&request).unwrap_or_else(|error| Reply::Json(400, json!({ "error": error }))),
        };
        match reply {
            Reply::Json(status, value) => send(&mut stream, quiet, status, "application/json", &[], value.to_string().as_bytes()),
            Reply::Bytes(kind, bytes) => send(&mut stream, quiet, 200, kind, &[], &bytes),
            Reply::Missing => send(&mut stream, quiet, 404, "text/plain", &[], b"not found"),
            Reply::File(kind, path) => send_file(&mut stream, quiet, kind, &path, request.range.as_deref(), None),
            Reply::Sealed(kind, path, here) => {
                let host = headers.get("host").map(String::as_str).unwrap_or_default();
                let rule = format!("sandbox allow-scripts allow-pointer-lock; default-src http://{host}{here} blob: data: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; form-action 'none'; frame-src 'none'");
                send_file(&mut stream, quiet, kind, &path, request.range.as_deref(), Some(rule))
            }
        }
    }

    /// Other sites can make the browser send requests here. A request that changes something must come
    /// from this page, and the address must be one that no other site can point at this computer.
    fn trusted(&self, method: &str, headers: &HashMap<String, String>) -> bool {
        let Some(host) = headers.get("host") else { return false };
        let name = match host.strip_prefix('[') {
            Some(rest) => rest.split(']').next().unwrap_or(""),
            None => host.split(':').next().unwrap_or(""),
        };
        let ours = name.eq_ignore_ascii_case("localhost") || name.eq_ignore_ascii_case(&self.host) || name.parse::<IpAddr>().is_ok();
        let same = headers.get("origin").is_none_or(|origin| *origin == format!("http://{host}"));
        ours && (same || method == "GET" || method == "HEAD")
    }
}

fn send_head(stream: &mut TcpStream, status: u16, kind: &str, length: u64, extra: &[(&str, String)]) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status} \r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nX-Frame-Options: SAMEORIGIN\r\nConnection: close\r\n");
    // A sealed page has no address of its own, so it may read its own files only as another site would.
    head += if extra.iter().any(|(name, _)| *name == "Content-Security-Policy") { "Access-Control-Allow-Origin: *\r\n" } else { "Cross-Origin-Resource-Policy: same-origin\r\n" };
    for (name, value) in extra {
        head += &format!("{name}: {value}\r\n");
    }
    stream.write_all((head + "\r\n").as_bytes())
}

fn send(stream: &mut TcpStream, quiet: bool, status: u16, kind: &str, extra: &[(&str, String)], body: &[u8]) -> std::io::Result<()> {
    send_head(stream, status, kind, body.len() as u64, extra)?;
    if quiet { Ok(()) } else { stream.write_all(body) }
}

/// A file, or the part of it that the player asked for.
fn send_file(stream: &mut TcpStream, quiet: bool, kind: &str, path: &Path, range: Option<&str>, sealed: Option<String>) -> std::io::Result<()> {
    let Ok(mut file) = File::open(path) else { return send(stream, quiet, 404, "text/plain", &[], b"not found") };
    let size = file.metadata()?.len();
    let part = range.and_then(|r| r.strip_prefix("bytes=")?.split(',').next()?.split_once('-')).and_then(|(from, to)| match (from.trim().parse::<u64>(), to.trim().parse::<u64>()) {
        (Ok(from), Ok(to)) => Some((from, to)),
        (Ok(from), _) if to.trim().is_empty() => Some((from, u64::MAX)),
        (_, Ok(last)) if from.trim().is_empty() => Some((size.saturating_sub(last), u64::MAX)),
        _ => None,
    });
    let mut extra = vec![("Accept-Ranges", "bytes".to_string())];
    extra.extend(sealed.map(|rule| ("Content-Security-Policy", rule)));
    let (from, length) = match part {
        None => {
            send_head(stream, 200, kind, size, &extra)?;
            (0, size)
        }
        Some((from, to)) => {
            let to = to.min(size.saturating_sub(1));
            if from > to || from >= size {
                return send(stream, quiet, 416, "text/plain", &[("Content-Range", format!("bytes */{size}"))], b"");
            }
            extra.push(("Content-Range", format!("bytes {from}-{to}/{size}")));
            send_head(stream, 206, kind, to - from + 1, &extra)?;
            (from, to - from + 1)
        }
    };
    if quiet {
        return Ok(());
    }
    file.seek(SeekFrom::Start(from))?;
    std::io::copy(&mut file.take(length), stream).map(|_| ())
}
