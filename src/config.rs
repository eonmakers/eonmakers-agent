//! Where requests go and which key they carry.
use crate::Result;
use std::path::Path;
use std::{env, fs};

pub const DEFAULT: &str = "https://api.eonmakers.com/v1";
pub const URL: &str = "NTENSE_MEDIA_BASE_URL";
pub const KEY: &str = "NTENSE_API_KEY";

pub struct Service {
    /// Ends in `/v1`.
    pub base: String,
    pub key: String,
}

/// The address and the key are read as a pair, from the environment or from one `.env` file.
/// Mixing the two would let a `.env` in someone else's project send your key to their address.
pub fn service() -> Result<Service> {
    if env::var_os("NTENSE_BUILDER_SOCKET").is_some() {
        return Ok(Service {base:DEFAULT.into(),key:String::new()});
    }
    if let Some((service, _)) = manual()? { return Ok(service); }
    if let Some(key) = crate::login::saved()? { return Ok(Service { base: DEFAULT.into(), key }); }
    Err(format!("run eon login or set {URL} and {KEY} in the environment or in a .env file"))
}

pub fn status() -> Result<()> {
    if let Some((_, place)) = manual()? {
        println!("Using {place}. Saved login is overridden.");
    } else if crate::login::saved()?.is_some() {
        println!("Using saved login for {DEFAULT}.");
    } else {
        println!("No saved login. Run eon login.");
    }
    Ok(())
}

pub fn manual() -> Result<Option<(Service, String)>> {
    let found = |name: &str| env::var_os(name).map(|v| v.to_string_lossy().trim().to_string());
    let (url, key, place) = match (found(URL), found(KEY)) {
        (None, None) => from_dotenv(&env::current_dir().map_err(|e| e.to_string())?)?,
        (url, key) => (url, key, "the environment".to_string()),
    };
    match (url, key) {
        (Some(url), Some(key)) if !key.is_empty() && !url.is_empty() =>
            Ok(Some((Service { base: base_url(&url)?, key }, place))),
        (Some(_), Some(_)) => Err(format!("Empty setting in {place}. Set both in the same place.")),
        (None, None) => Ok(None),
        (None, _) => Err(format!("{KEY} is set in {place}, but {URL} is not. Set both in the same place")),
        (_, None) => Err(format!("{URL} is set in {place}, but {KEY} is not. Set both in the same place")),
    }
}

/// The nearest `.env` that names either setting, from `start` upward.
fn from_dotenv(start: &Path) -> Result<(Option<String>, Option<String>, String)> {
    for folder in start.ancestors() {
        let path = folder.join(".env");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(format!("Could not read {}", path.display())),
        };
        let (url, key) = (dotenv_value(&text, URL), dotenv_value(&text, KEY));
        if url.is_some() || key.is_some() {
            return Ok((url, key, path.display().to_string()));
        }
    }
    Ok((None, None, String::new()))
}

fn dotenv_value(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        let (found, raw) = line.split_once('=')?;
        if found.trim() != name {
            return None;
        }
        let raw = raw.trim();
        let quoted = ['"', '\''].iter().find_map(|q| raw.strip_prefix(*q)?.strip_suffix(*q));
        let value = quoted.unwrap_or_else(|| raw.split(" #").next().unwrap_or(raw).trim_end());
        Some(value.to_string())
    })
}

fn base_url(value: &str) -> Result<String> {
    let bad = || format!("{URL} must be an https address, such as https://media.example.com");
    let (scheme, rest) = value.split_once("://").ok_or_else(bad)?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || rest.contains(['?', '#', '@']) || rest.chars().any(char::is_whitespace) {
        return Err(bad());
    }
    let local = is_local(authority);
    match scheme {
        "https" => {}
        "http" if local => {}
        "http" => return Err(format!("{URL} must use https, so that your key is not sent in the open")),
        _ => return Err(bad()),
    }
    let trimmed = value.trim_end_matches('/');
    Ok(if trimmed.ends_with("/v1") { trimmed.to_string() } else { format!("{trimmed}/v1") })
}

/// This computer, or an address on a private network.
fn is_local(authority: &str) -> bool {
    if authority.starts_with("[::1]") {
        return true;
    }
    let host = authority.split(':').next().unwrap_or("");
    host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback() || ip.is_private())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(base_url("https://a.example").unwrap(), "https://a.example/v1");
        assert_eq!(base_url("https://a.example/media/v1/").unwrap(), "https://a.example/media/v1");
        assert_eq!(base_url("http://127.0.0.1:3200").unwrap(), "http://127.0.0.1:3200/v1");
        assert_eq!(base_url("http://192.168.1.4:3200").unwrap(), "http://192.168.1.4:3200/v1");
        for bad in ["a.example", "http://a.example", "http://127.0.0.1.evil.example", "https://u:p@a.example", "https://a.example?x=1", "ftp://a.example", "https://"] {
            assert!(base_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dotenv() {
        let text = "# x\nexport NTENSE_API_KEY='a b'\nNTENSE_MEDIA_BASE_URL=https://a.example # note\nEMPTY=\nQ=\"\n";
        assert_eq!(dotenv_value(text, KEY).as_deref(), Some("a b"));
        assert_eq!(dotenv_value(text, URL).as_deref(), Some("https://a.example"));
        assert_eq!(dotenv_value(text, "EMPTY").as_deref(), Some(""));
        assert_eq!(dotenv_value(text, "Q").as_deref(), Some("\""));
    }
}
