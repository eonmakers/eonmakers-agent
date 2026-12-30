//! The service: named models, files, requests and results, the shared library and contributions.
use crate::Result;
use crate::config::Service;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;
use ureq::http::{Method, Request, Response};
use ureq::{Agent, Body};

const TRIES: u64 = 3;
const UPLOAD_LIMIT: u64 = 64 * 1024 * 1024;

pub struct Api {
    agent: Agent,
    service: Service,
}

pub enum Failure {
    /// Trying again may work. Holds the wait the service asked for.
    Again(String, Option<u64>),
    /// The service refused, so nothing was started.
    Final(String),
}
impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        match failure {
            Failure::Again(message, _) | Failure::Final(message) => message,
        }
    }
}

impl Api {
    pub fn new(service: Service) -> Self {
        // Redirects are refused: following one could send the key somewhere else.
        let config = Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(300)))
            .timeout_recv_body(Some(Duration::from_secs(900)))
            .user_agent(concat!("eon/", env!("CARGO_PKG_VERSION")))
            .build();
        Api { agent: config.into(), service }
    }

    /// An address from the service, moved onto the configured one. The key is only ever sent there.
    fn address(&self, route: &str) -> String {
        let route = route.split_once("/v1/").map_or(route, |(_, rest)| rest);
        format!("{}/{route}", self.service.base)
    }

    pub fn get(&self, route: &str) -> Result<Value> {
        Ok(self.json(Method::GET, route, None, None)?)
    }
    pub fn result(&self, route: &str) -> Result<Value> {
        if std::env::var_os("NTENSE_BUILDER_SOCKET").is_some() {return self.get(route)}
        Ok(retry(||read_json(self.send(&Method::GET,route,&[("x-ntense-checksum","sha256")],&[])?))?)
    }
    pub fn put(&self, route: &str, body: &Value) -> Result<Value> {
        Ok(self.json(Method::PUT, route, Some(body), None)?)
    }
    pub fn post(&self, route: &str, body: &Value) -> Result<Value> {
        Ok(self.json(Method::POST, route, Some(body), None)?)
    }
    pub fn delete(&self, route: &str) -> Result<Value> {
        Ok(self.json(Method::DELETE, route, None, None)?)
    }
    /// One file as it is, without a form around it.
    pub fn put_file(&self, route: &str, bytes: &[u8]) -> Result<Value> {
        Ok(retry(|| read_json(self.send(&Method::PUT, route, &[("content-type", "application/octet-stream")], bytes)?))?)
    }
    /// Safe to repeat with the same `key`: the service returns the first request again.
    pub fn submit(&self, model: &str, input: &Value, key: &str) -> std::result::Result<Value, Failure> {
        self.json(Method::POST, &format!("queue/{model}"), Some(input), Some(key))
    }

    pub fn cpu(&self, preview:bool, input:&Value) -> Result<Vec<u8>> {
        let route=if preview {"cpu/preview"} else {"cpu/media"};
        let key=random_hex(16)?;
        let submitted=self.json(Method::POST,route,Some(input),Some(&key))?;
        let id=text(&submitted,"id")?;
        if id.len()!=36 || !id.bytes().all(|c| c.is_ascii_hexdigit() || c==b'-') {
            return Err("Invalid CPU task id".into());
        }
        let path=format!("cpu/{id}");
        let result=(|| {
            let deadline=std::time::Instant::now()+Duration::from_secs(540);
            while std::time::Instant::now()<deadline {
                let mut reply=retry(|| self.send(&Method::GET,&path,&[],&[]))?;
                match reply.status().as_u16() {
                    202 => sleep(Duration::from_millis(1500)),
                    200 => return reply.body_mut().with_config().limit(UPLOAD_LIMIT).read_to_vec().map_err(|e|e.to_string()),
                    _ => return Err("Unexpected CPU response".to_string()),
                }
            }
            Err("CPU task timed out".to_string())
        })();
        let _=self.delete(&path);
        result
    }

    pub fn build_scene(&self, input: &Value, key:&str) -> Result<Value> {
        Ok(self.json(Method::POST, "blender/build", Some(input), Some(key))?)
    }

    fn json(&self, method: Method, route: &str, body: Option<&Value>, key: Option<&str>) -> std::result::Result<Value, Failure> {
        let bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        let mut headers = vec![];
        if body.is_some() {
            headers.push(("content-type", "application/json"));
        }
        if let Some(key) = key {
            headers.push(("idempotency-key", key));
        }
        retry(|| read_json(self.send(&method, route, &headers, &bytes)?))
    }

    fn send(&self, method: &Method, route: &str, headers: &[(&str, &str)], body: &[u8]) -> std::result::Result<Response<Body>, Failure> {
        let mut response = if let Some(socket) = std::env::var_os("NTENSE_BUILDER_SOCKET") {
            crate::builder::send(Path::new(&socket),method,route,headers,body).map_err(Failure::Final)?
        } else {
            let mut request = Request::builder().method(method).uri(self.address(route)).header("authorization", format!("Bearer {}", self.service.key));
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
            let sent = if *method == Method::GET {
                self.agent.run(request.body(()).map_err(|e| Failure::Final(e.to_string()))?)
            } else {
                self.agent.run(request.body(body).map_err(|e| Failure::Final(e.to_string()))?)
            };
            sent.map_err(|e| Failure::Again(format!("could not reach the media service: {e}"), None))?
        };
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(response);
        }
        if route.starts_with("cpu/") && status==404 {
            return Err(Failure::Final("CPU task unavailable or expired. Submit again to retry.".into()));
        }
        if route.starts_with("cpu/") && status==403 {
            return Err(Failure::Final("Remote CPU requires an active builder or render admin. Use local FFmpeg or browser tools.".into()));
        }
        let wait = response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok());
        let answer: Value = response.body_mut().with_config().limit(64 * 1024).read_to_vec().ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        let kind = answer["type"].as_str().unwrap_or("");
        let detail = answer["detail"].as_str().unwrap_or("the media service gave no reason");
        let mut message = format!("{detail} [{status}{}{kind}]", if kind.is_empty() { "" } else { " " });
        for problem in answer["problems"].as_array().into_iter().flatten() {
            message += &format!("\n  {}: {}", problem["at"].as_str().unwrap_or(""), problem["message"].as_str().unwrap_or(""));
        }
        Err(match status {
            408 | 425 | 429 | 500 | 502 | 503 | 504 => Failure::Again(message, wait),
            409 if kind == "conflict" => Failure::Again(message, wait),
            _ => Failure::Final(message),
        })
    }

    /// Send a file to use as an input. Returns its address.
    pub fn upload(&self, path: &Path, bytes: &[u8]) -> Result<String> {
        if bytes.len() as u64 > UPLOAD_LIMIT {
            return Err(format!("{} is over 64 MB", path.display()));
        }
        let name: String = path.file_name().unwrap_or_default().to_string_lossy().chars()
            .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
        let mark = format!("eon-{}", random_hex(16)?);
        let mut body = format!("--{mark}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{mark}--\r\n").as_bytes());
        let kind = format!("multipart/form-data; boundary={mark}");
        let answer = retry(|| read_json(self.send(&Method::POST, "files", &[("content-type", &kind)], &body)?))
            .map_err(|e| format!("{}: {}", path.display(), String::from(e)))?;
        text(&answer, "url")
    }

    /// The character service sends a single GLB, never the operator's kit library.
    pub fn character(&self, recipe: &Value) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(recipe).map_err(|e| e.to_string())?;
        let mut response = self.send(&Method::POST, "assets/characters/builds", &[("content-type", "application/json")], &bytes)?;
        let hash = response.headers().get("x-character-sha256").and_then(|v| v.to_str().ok()).ok_or("missing character checksum")?.to_string();
        let data = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())?;
        if data.len() < 20 || !data.starts_with(b"glTF\x02\0\0\0") || u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize != data.len() || crate::job::sha256(&data) != hash {
            return Err("invalid character file or checksum mismatch".into());
        }
        Ok(data)
    }

    /// Save a result at `to`. A partial file never appears under that name.
    pub fn download(&self, url: &str, size: u64, to: &Path) -> Result<()> {
        self.save(size, to, || self.send(&Method::GET, url, &[], &[]))
    }

    /// Save a file from a public address. The key is not sent there.
    pub fn download_public(&self, url: &str, size: u64, to: &Path) -> Result<()> {
        let local = |u: &str| u.starts_with("http://127.0.0.1:");
        if !(url.starts_with("https://") || local(url) && local(&self.service.base)) {
            return Err(format!("the service sent an address that is not safe: {url}"));
        }
        self.save(size, to, || {
            let response = self.agent.get(url).call().map_err(|e| Failure::Again(format!("could not reach {url}: {e}"), None))?;
            if response.status().as_u16() == 200 { Ok(response) } else { Err(Failure::Again(format!("{url} answered {}", response.status().as_u16()), None)) }
        })
    }

    fn save(&self, size: u64, to: &Path, get: impl Fn() -> std::result::Result<Response<Body>, Failure>) -> Result<()> {
        let part = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
        let saved = retry(|| {
            let mut response = get()?;
            let local = |e: std::io::Error| Failure::Final(format!("{}: {e}", part.display()));
            let mut file = File::create(&part).map_err(local)?;
            let mut reader = response.body_mut().as_reader();
            let (mut buffer, mut got) = (vec![0; 256 * 1024], 0u64);
            loop {
                let n = reader.read(&mut buffer).map_err(|e| Failure::Again(format!("the download stopped: {e}"), None))?;
                if n == 0 {
                    break;
                }
                file.write_all(&buffer[..n]).map_err(local)?;
                got += n as u64;
            }
            if got != size {
                return Err(Failure::Again(format!("the download is incomplete: {got} of {size} bytes"), None));
            }
            file.sync_all().map_err(local)
        });
        let saved = saved.map_err(String::from).and_then(|()| std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display())));
        if saved.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        saved
    }

    /// Tell the service the file is saved, so that it can delete its copy.
    pub fn received(&self, request: &str, url: &str, size: u64) -> Result<()> {
        self.put(&format!("{request}/received"), &json!({ "files": [{ "url": url, "file_size": size }] })).map(|_| ())
    }
}

pub fn text(value: &Value, field: &str) -> Result<String> {
    value[field].as_str().map(str::to_string).ok_or_else(|| format!("the media service's answer has no {field}"))
}

pub fn random_hex(bytes: usize) -> Result<String> {
    let mut raw = vec![0; bytes];
    getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
    Ok(raw.iter().map(|b| format!("{b:02x}")).collect())
}

fn read_json(mut response: Response<Body>) -> std::result::Result<Value, Failure> {
    let raw = response.body_mut().with_config().limit(10 * 1024 * 1024).read_to_vec().map_err(|e| Failure::Again(format!("the media service's answer stopped: {e}"), None))?;
    serde_json::from_slice(&raw).map_err(|_| Failure::Again("the media service's answer is not valid".into(), None))
}

fn retry<T>(mut call: impl FnMut() -> std::result::Result<T, Failure>) -> std::result::Result<T, Failure> {
    let mut attempt = 1;
    loop {
        let (message, wait) = match call() {
            Ok(value) => return Ok(value),
            Err(refused @ Failure::Final(_)) => return Err(refused),
            Err(Failure::Again(message, wait)) => (message, wait),
        };
        // A long wait, such as a daily limit, is the caller's decision.
        if let Some(wait) = wait.filter(|w| *w > 900) {
            return Err(Failure::Again(format!("{message}. Try again in {} minutes", wait.div_ceil(60)), None));
        }
        if attempt == TRIES {
            return Err(Failure::Again(format!("{message} (tried {TRIES} times)"), None));
        }
        sleep(Duration::from_secs(wait.unwrap_or(0).max(2 * attempt)));
        attempt += 1;
    }
}
