//! Pages drawn by the user's own Chrome or Edge, out of sight, for pictures and videos made from HTML.
use crate::Result;
use base64::Engine;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

/// How long the browser may take over one step, such as reading a large video.
const PATIENCE: Duration = Duration::from_secs(300);

/// The browser's program and its folder of temporary files. Both go away with it.
struct Running {
    process: Child,
    folder: PathBuf,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        // Its helpers may still hold a file for a moment.
        for _ in 0..20 {
            if fs::remove_dir_all(&self.folder).is_ok() || !self.folder.exists() {
                break;
            }
            sleep(Duration::from_millis(100));
        }
    }
}

/// The screen that a page is shown on.
pub struct View {
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    pub touch: bool,
}
pub struct Page {
    socket: WebSocket<TcpStream>,
    session: Option<String>,
    sent: u64,
    loaded: bool,
    /// Every address that was asked for.
    pub asked: HashMap<String, String>,
    /// What went wrong on the page, and what it wrote as errors itself.
    pub problems: Vec<String>,
    pub complaints: Vec<String>,
    _running: Running,
}

fn program() -> Result<PathBuf> {
    if let Some(chosen) = env::var_os("EON_BROWSER") {
        return Ok(chosen.into());
    }
    let mut places: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        for root in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"].iter().filter_map(env::var_os).map(PathBuf::from) {
            places.extend(["Google/Chrome/Application/chrome.exe", "Microsoft/Edge/Application/msedge.exe", "Chromium/Application/chrome.exe"].map(|p| root.join(p)));
        }
    } else if cfg!(target_os = "macos") {
        for root in [Some(PathBuf::from("/Applications")), env::home_dir().map(|h| h.join("Applications"))].into_iter().flatten() {
            places.extend(["Google Chrome", "Microsoft Edge", "Chromium", "Brave Browser"].map(|n| root.join(format!("{n}.app/Contents/MacOS/{n}"))));
        }
    } else {
        let names = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"];
        places.extend(names.iter().flat_map(|n| env::split_paths(&env::var_os("PATH").unwrap_or_default()).map(|p| p.join(n)).collect::<Vec<_>>()));
    }
    places.into_iter().find(|p| p.is_file()).ok_or_else(|| "this needs Google Chrome, Microsoft Edge or Chromium. Install one, or set EON_BROWSER to its program".into())
}

fn start() -> Result<(Running, String)> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let program = program()?;
    let folder = env::temp_dir().join(format!("eon-browser-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut command = Command::new(&program);
    command.args(["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--hide-scrollbars", "--mute-audio", "--force-color-profile=srgb",
        // Its profile is thrown away, so it never needs the user's saved passwords.
        "--autoplay-policy=no-user-gesture-required", "--use-mock-keychain", "--password-store=basic",
        "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--disable-renderer-backgrounding", "--disable-background-timer-throttling"]);
    // As the system's own user, such as in a container, it only starts this way.
    if cfg!(target_os = "linux") && env::var("USER").map_or(true, |u| u == "root") {
        command.args(["--no-sandbox", "--disable-dev-shm-usage"]);
    }
    let process = command.arg(format!("--user-data-dir={}", folder.display())).arg("about:blank").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let mut running = Running { process, folder };
    let since = Instant::now();
    loop {
        // The browser writes its port and address here when it is ready.
        if let Some((port, path)) = fs::read_to_string(running.folder.join("DevToolsActivePort")).ok().as_deref().and_then(|t| t.split_once('\n')) {
            let address = format!("127.0.0.1:{port}{}", path.trim());
            return Ok((running, address));
        }
        if let Ok(Some(status)) = running.process.try_wait() {
            return Err(format!("the browser stopped at once ({status}): {}", program.display()));
        }
        if since.elapsed() > Duration::from_secs(60) {
            return Err(format!("the browser did not start in a minute: {}", program.display()));
        }
        sleep(Duration::from_millis(30));
    }
}

impl Page {
    /// Open a local HTML file, and wait for its pictures and fonts.
    pub fn open(file: &Path, (width, height): (u32, u32), scale: u32, scripts: &[&str]) -> Result<Page> {
        let file = crate::web::real(file)?;
        let mut page = Page::start(View { width, height, scale, touch: false }, scripts)?;
        // Browsers load modules, such as three.js, and what they fetch, only from a server.
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let address = match file.parent().filter(|_| ["\"", "'", ""].iter().any(|q| text.contains(&format!("type={q}module")))) {
            Some(folder) => format!("{}/{}", crate::lab::serve(folder)?.trim_end_matches('/'), address_of(Path::new(&file.file_name().unwrap_or_default())).trim_start_matches("file:///")),
            None => address_of(&file),
        };
        page.go(&address)?;
        page.run("(async () => { await document.fonts.ready; await window.sceneReady; const broken = [...document.images].filter(i => !i.complete || !i.naturalWidth).map(i => i.src); if (broken.length) throw Error('pictures did not load: ' + broken.join(', ')); })()")?;
        page.sound()?;
        Ok(page)
    }

    /// An empty page. The scripts run before those of each page it goes to.
    pub fn start(view: View, scripts: &[&str]) -> Result<Page> {
        let (running, address) = start()?;
        let gone = |e: &dyn std::fmt::Display| format!("the browser cannot be reached: {e}");
        let stream = TcpStream::connect(address.split('/').next().unwrap_or_default()).map_err(|e| gone(&e))?;
        stream.set_read_timeout(Some(PATIENCE)).and_then(|()| stream.set_nodelay(true)).map_err(|e| gone(&e))?;
        let limits = tungstenite::protocol::WebSocketConfig::default().max_message_size(None).max_frame_size(None);
        let (socket, _) = tungstenite::client::client_with_config(format!("ws://{address}"), stream, Some(limits)).map_err(|e| gone(&e))?;
        let mut page = Page { socket, session: None, sent: 0, loaded: false, asked: HashMap::new(), problems: vec![], complaints: vec![], _running: running };
        let target = page.call("Target.createTarget", json!({ "url": "about:blank" }))?["targetId"].clone();
        let session = page.call("Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
        page.session = session["sessionId"].as_str().map(Into::into);
        for part in ["Page", "Runtime", "Network"] {
            page.call(&format!("{part}.enable"), json!({}))?;
        }
        page.call("Emulation.setDeviceMetricsOverride", json!({ "width": view.width, "height": view.height, "deviceScaleFactor": view.scale, "mobile": false }))?;
        if view.touch {
            page.call("Emulation.setTouchEmulationEnabled", json!({ "enabled": true, "maxTouchPoints": 1 }))?;
        }
        for script in scripts {
            page.call("Page.addScriptToEvaluateOnNewDocument", json!({ "source": script }))?;
        }
        Ok(page)
    }
    /// Go to an address, and wait until it has loaded.
    pub fn go(&mut self, address: &str) -> Result<()> {
        self.loaded = false;
        let went = self.call("Page.navigate", json!({ "url": address }))?;
        if let Some(error) = went["errorText"].as_str() {
            return Err(format!("{address}: {error}"));
        }
        while !self.loaded {
            let message = self.read()?;
            self.note(&message);
        }
        Ok(())
    }
    /// Let the page live for a while.
    pub fn pause(&mut self, milliseconds: u32) -> Result<()> {
        self.run(&format!("new Promise(r => setTimeout(r, {milliseconds}))")).map(|_| ())
    }
    /// Touch or click a point.
    pub fn touch(&mut self, x: f64, y: f64, finger: bool) -> Result<()> {
        if finger {
            self.call("Input.dispatchTouchEvent", json!({ "type": "touchStart", "touchPoints": [{ "x": x, "y": y }] }))?;
            self.call("Input.dispatchTouchEvent", json!({ "type": "touchEnd", "touchPoints": [] }))?;
            return Ok(());
        }
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            self.call("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y, "button": if kind == "mouseMoved" { "none" } else { "left" }, "clickCount": 1 }))?;
        }
        Ok(())
    }

    fn read(&mut self) -> Result<Value> {
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => return serde_json::from_str(&text).map_err(|e| e.to_string()),
                Ok(_) => {}
                Err(e) => return Err(match self.problems.first() {
                    Some(problem) => format!("the page stopped: {problem}"),
                    None => format!("the browser stopped answering: {e}"),
                }),
            }
        }
    }
    /// Keep what goes wrong on the page.
    fn note(&mut self, message: &Value) {
        let p = &message["params"];
        let id = p["requestId"].as_str().unwrap_or_default();
        match message["method"].as_str().unwrap_or_default() {
            "Page.loadEventFired" => self.loaded = true,
            "Network.requestWillBeSent" => drop(self.asked.insert(id.into(), p["request"]["url"].as_str().unwrap_or_default().into())),
            // The browser itself cancels parts of a video while it moves through it.
            "Network.loadingFailed" if p["canceled"] != true && p["errorText"] != "net::ERR_ABORTED" => {
                let url = self.asked.get(id).cloned().unwrap_or_default();
                self.problems.push(format!("{url} did not load ({})", p["errorText"].as_str().unwrap_or("unknown reason")));
            }
            "Network.responseReceived" if p["response"]["status"].as_u64() >= Some(400) && matches!(p["type"].as_str(), Some("Script" | "Stylesheet")) => self.problems.push(format!("{} is missing", p["response"]["url"].as_str().unwrap_or_default())),
            "Runtime.consoleAPICalled" if p["type"] == "error" => {
                let words: Vec<_> = p["args"].as_array().into_iter().flatten().filter_map(|a| a["value"].as_str().or(a["description"].as_str())).collect();
                self.complaints.push(words.join(" ").lines().next().unwrap_or_default().into());
            }
            "Runtime.exceptionThrown" => self.problems.push(reason(&p["exceptionDetails"])),
            _ => {}
        }
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.sent += 1;
        let id = self.sent;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = &self.session {
            message["sessionId"] = session.as_str().into();
        }
        self.socket.send(Message::text(message.to_string())).map_err(|e| format!("the browser stopped: {e}"))?;
        loop {
            let mut answer = self.read()?;
            if answer["id"] == id {
                return match answer["error"]["message"].as_str() {
                    Some(error) => Err(format!("the browser could not do {method}: {error}")),
                    None => Ok(answer["result"].take()),
                };
            }
            self.note(&answer);
        }
    }

    /// Run a script on the page and wait for its value.
    pub fn run(&mut self, script: &str) -> Result<Value> {
        let mut done = self.call("Runtime.evaluate", json!({ "expression": script, "awaitPromise": true, "returnByValue": true }))?;
        if done["exceptionDetails"].is_object() {
            return Err(format!("the page failed: {}", reason(&done["exceptionDetails"])));
        }
        Ok(done["result"]["value"].take())
    }
    /// What the page looks like now, as a PNG file.
    pub fn picture(&mut self) -> Result<Vec<u8>> {
        let shot = self.call("Page.captureScreenshot", json!({ "format": "png", "optimizeForSpeed": true }))?;
        base64::engine::general_purpose::STANDARD.decode(shot["data"].as_str().unwrap_or_default()).map_err(|e| e.to_string())
    }
    /// An error if anything has gone wrong on the page.
    pub fn sound(&self) -> Result<()> {
        if self.problems.is_empty() { Ok(()) } else { Err(format!("the page has errors:\n{}", self.problems.join("\n"))) }
    }
}

fn reason(details: &Value) -> String {
    let said = details["exception"]["description"].as_str().or(details["exception"]["value"].as_str()).or(details["text"].as_str()).unwrap_or("unknown error");
    said.lines().take(3).collect::<Vec<_>>().join(" ")
}

/// A file as an address for the browser.
fn address_of(file: &Path) -> String {
    use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
    const UNSAFE: &AsciiSet = &CONTROLS.add(b' ').add(b'"').add(b'#').add(b'%').add(b'?').add(b'<').add(b'>').add(b'`').add(b'{').add(b'}');
    let path = file.to_string_lossy().replace('\\', "/");
    format!("file://{}{}", if path.starts_with('/') { "" } else { "/" }, utf8_percent_encode(&path, UNSAFE))
}

#[cfg(test)]
#[test]
fn files_become_addresses() {
    assert_eq!(address_of(Path::new("/a b/50%#1.html")), "file:///a%20b/50%25%231.html");
    assert_eq!(address_of(Path::new("C:\\x\\y.html")), "file:///C:/x/y.html");
}
