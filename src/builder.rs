//! Keyless transport inside the cloud builder. The parent process owns authorization.
use crate::Result;
use crate::api::random_hex;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
use ureq::{
    Body,
    http::{Method, Response},
};

pub fn send(
    socket: &Path,
    method: &Method,
    route: &str,
    headers: &[(&str, &str)],
    data: &[u8],
) -> Result<Response<Body>> {
    let folder = socket.with_file_name("media.sock");
    let id = random_hex(16)?;
    let path = route.split_once("/v1/").map_or(route, |(_, s)| s);
    if path.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Invalid builder path".into());
    }
    let part = folder.join("in").join(format!("{id}.part"));
    let mut file = fs::File::create_new(&part).map_err(|e| e.to_string())?;
    let mut head = format!(
        "{method} /{path} HTTP/1.0\r\nHost: box\r\nConnection: close\r\nContent-Length: {}\r\n",
        data.len()
    );
    for (k, v) in headers {
        if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
            return Err("Invalid builder header".into());
        }
        head += &format!("{k}: {v}\r\n");
    }
    head += "\r\n";
    file.write_all(head.as_bytes())
        .and_then(|_| file.write_all(data))
        .map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(&part, part.with_extension("req")).map_err(|e| e.to_string())?;
    let answer = folder.join("out").join(format!("{id}.res"));
    let start = Instant::now();
    while !answer.exists() {
        if start.elapsed() > Duration::from_secs(600) {
            return Err("Builder timed out".into());
        }
        sleep(Duration::from_millis(60));
    }
    let mut file = fs::File::open(answer).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let mut byte = [0];
    while !buf.ends_with(b"\r\n\r\n") {
        if buf.len() > 65536 {
            return Err("Builder headers too long".into());
        }
        file.read_exact(&mut byte).map_err(|e| e.to_string())?;
        buf.push(byte[0]);
    }
    let mut lines = std::str::from_utf8(&buf)
        .map_err(|e| e.to_string())?
        .lines();
    let code = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("Invalid builder response")?;
    let mut response = Response::builder().status(code);
    for line in lines.filter(|l| !l.is_empty()) {
        let (k, v) = line.split_once(':').ok_or("Invalid builder headers")?;
        if k.eq_ignore_ascii_case("transfer-encoding") {
            return Err("Unexpected encoding from builder".into());
        }
        response = response.header(k, v.trim());
    }
    response
        .body(Body::builder().reader(file))
        .map_err(|e| e.to_string())
}
