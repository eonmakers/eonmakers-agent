//! Sign in on the website. Only the browser can request a new personal key.
use crate::{Result, config};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SITE: &str = "https://eonmakers.com";
const PAGE: &str = "https://eonmakers.com/ai-agent/";
const RETRY: &str = "Run eon login --paste in a private terminal.";
const TTL: Duration = Duration::from_secs(300);

#[derive(clap::Args)]
pub struct Options {
    /// Paste an existing key without echoing it. Automatic over SSH.
    #[arg(long, conflicts_with = "no_browser")]
    paste: bool,
    /// Print the pairing link instead of launching a browser on this computer.
    #[arg(long)]
    no_browser: bool,
}

fn path() -> Result<PathBuf> {
    let home = env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or("No home directory")?;
    Ok(home.join(".eon").join("auth").join("key"))
}

fn valid(key: &str) -> bool {
    key.len() == 47
        && key.starts_with("eon-")
        && key
            .bytes()
            .skip(4)
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn saved() -> Result<Option<String>> {
    let file = path()?;
    match file.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(meta) if meta.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o077 != 0 {
                    return Err(
                        "Saved key is accessible to other users. Run eon login again.".into(),
                    );
                }
            }
        }
        _ => return Err("Cannot access saved key. Check ~/.eon/auth/key.".into()),
    }
    let key = fs::read_to_string(file).map_err(|_| "Cannot read saved key")?;
    if !valid(&key) {
        return Err("Invalid saved key. Run eon login again.".into());
    }
    Ok(Some(key))
}

fn store(file: &Path, key: &str) -> Result<()> {
    if !valid(key) {
        return Err("Expected an EonMakers API key. Nothing was saved.".into());
    }
    let dir = file.parent().ok_or("Missing credential folder")?;
    let write = || -> io::Result<()> {
        let mut mkdir = fs::DirBuilder::new();
        let mut opts = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            mkdir.mode(0o700);
            opts.mode(0o600);
        }
        mkdir.recursive(true).create(dir)?;
        for parent in dir.ancestors().take(2) {
            if !parent.symlink_metadata()?.is_dir() {
                return Err(io::Error::other("Unsafe credential directory"));
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let tmp = dir.join(format!(".key-{}", std::process::id()));
        let mut out = opts.write(true).create_new(true).open(&tmp)?;
        let result = out.write_all(key.as_bytes()).and_then(|_| out.sync_all());
        drop(out);
        result
            .and_then(|_| fs::rename(&tmp, file))
            .inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
    };
    write().map_err(|_| "Could not save the key under ~/.eon/auth. Check permissions.".into())
}

pub fn logout() -> Result<()> {
    match fs::remove_file(path()?) {
        Ok(()) => println!(
            "Removed the saved key. Revoke it on {PAGE} to disable it. Manual settings are unchanged."
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            println!("No saved key. Manual settings are unchanged.")
        }
        Err(_) => return Err("Could not remove the saved key.".into()),
    }
    Ok(())
}

pub fn login(opt: Options) -> Result<()> {
    let file = path()?;
    if config::manual()?.is_some() {
        eprintln!("Your environment or .env takes priority over this login.");
    }
    let ssh = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
        .iter()
        .any(|name| env::var_os(name).is_some());
    let headless = cfg!(target_os = "linux")
        && env::var_os("DISPLAY").is_none()
        && env::var_os("WAYLAND_DISPLAY").is_none();
    if opt.paste || (!opt.no_browser && (ssh || headless)) {
        if !io::stdin().is_terminal() {
            return Err(format!("A terminal is required. {RETRY}"));
        }
        eprintln!("Open {PAGE} on a trusted device. Sign in, click Create key and copy it.");
        let raw = rpassword::prompt_password("Paste API key (hidden): ")
            .map_err(|_| "Could not read the key from the terminal.")?;
        store(&file, raw.trim())?;
    } else {
        browser(&file, opt.no_browser)?;
    }
    println!(
        "Saved the EonMakers key for {}. Run eon auth-status to check which settings are active.",
        config::DEFAULT
    );
    Ok(())
}

fn browser(file: &Path, print_only: bool) -> Result<()> {
    let server = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| format!("Cannot open a loopback port. {RETRY}"))?;
    server.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = server.local_addr().map_err(|e| e.to_string())?.port();
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "Could not start a secure login")?;
    let id = format!("{:x}", Sha256::digest(bytes));
    let link = format!("{PAGE}#eon={port}.{id}");
    println!(
        "Match code {} on this computer, then click Create key and connect. Expires in five minutes.",
        &id[..8]
    );
    if print_only {
        println!("{link}");
    } else {
        crate::web::open_browser(&link);
    }
    println!("If the page cannot connect, cancel with Ctrl+C. {RETRY}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let end = Instant::now() + TTL;
    while Instant::now() < end {
        match server.accept() {
            Ok((mut stream, _)) => {
                let result = receive(&mut stream, port, &id, &bytes, end);
                match result {
                    Ok(Some(key)) => {
                        store(file, &key)?;
                        let _ = respond(&mut stream, "saved");
                        return Ok(());
                    }
                    Ok(None) => (),
                    Err(_) => {
                        let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => return Err(format!("Browser login interrupted. {RETRY}")),
        }
    }
    Err(format!("Login expired. {RETRY}"))
}

fn respond(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: {SITE}\r\nAccess-Control-Allow-Methods: GET, POST\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

// Only a hash of the one-time AES key travels in the browser link. The site verifies
// the listener before requesting a personal key, then sends an encrypted envelope.
fn receive(
    stream: &mut TcpStream,
    port: u16,
    id: &str,
    secret: &[u8; 32],
    end: Instant,
) -> std::result::Result<Option<String>, ()> {
    let until = end.min(Instant::now() + Duration::from_secs(4));
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .map_err(|_| ())?;
    let mut buf = [0; 8192];
    let mut used = 0;
    loop {
        stream
            .set_read_timeout(Some(until.saturating_duration_since(Instant::now())))
            .map_err(|_| ())?;
        let count = stream.read(&mut buf[used..]).map_err(|_| ())?;
        if count == 0 || Instant::now() >= until {
            return Err(());
        }
        used += count;
        let mut headers = [httparse::EMPTY_HEADER; 48];
        let mut req = httparse::Request::new(&mut headers);
        let httparse::Status::Complete(start) = req.parse(&buf[..used]).map_err(|_| ())? else {
            continue;
        };
        let header = |name: &str| {
            let mut found = req
                .headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case(name));
            let first = found.next()?;
            if found.next().is_some() {
                return None;
            }
            std::str::from_utf8(first.value).ok()
        };
        if req.path != Some(format!("/login/{id}").as_str())
            || header("origin") != Some(SITE)
            || header("host") != Some(format!("127.0.0.1:{port}").as_str())
            || req
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
        {
            return Err(());
        }
        match req.method {
            Some("OPTIONS") => respond(stream, "").map_err(|_| ())?,
            Some("GET") => respond(stream, &STANDARD.encode(secret)).map_err(|_| ())?,
            Some("POST") => {
                let len = header("content-length")
                    .ok_or(())?
                    .parse::<usize>()
                    .map_err(|_| ())?;
                if len != 75 {
                    return Err(());
                }
                if used < start + len {
                    continue;
                }
                if used != start + len {
                    return Err(());
                }
                let (iv, body) = buf[start..used].split_at_mut(12);
                let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, secret).map_err(|_| ())?);
                let clear = key
                    .open_in_place(
                        Nonce::try_assume_unique_for_key(iv).map_err(|_| ())?,
                        Aad::empty(),
                        body,
                    )
                    .map_err(|_| ())?;
                let value = std::str::from_utf8(clear).map_err(|_| ())?;
                if !valid(value) {
                    return Err(());
                }
                return Ok(Some(value.to_owned()));
            }
            _ => return Err(()),
        }
        return Ok(None);
    }
}
