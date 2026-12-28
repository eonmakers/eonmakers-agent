mod common;
use common::{Place, Service};

#[test]
fn login_is_never_automatic_or_available_to_the_builder() {
    let p = Place::new("auth");
    assert!(p.eon(&["auth-status"]).good().contains("No saved"));
    p.eon(&["login", "--paste"]).bad("terminal");
    for command in ["login", "logout", "auth-status"] {
        assert!(
            !p.command(&[command])
                .env("NTENSE_BUILDER_SOCKET", "test")
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    assert!(!p.path(".eon/auth/key").exists());
}

#[test]
fn manual_overrides_win_as_a_pair_and_logout_keeps_them() {
    let p = Place::new("override");
    let key = format!("eon-{}", "A".repeat(43));
    p.write(".eon/auth/key", &key);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            p.path(".eon/auth/key"),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
    }
    let desc = p.eon(&["auth-status"]).good();
    assert!(desc.contains("https://api.eonmakers.com/v1") && !desc.contains(&key));
    let other = Service::new(|request, _| {
        if request.path == "/v1/models"
            && request.headers.get("authorization").map(String::as_str)
                == Some("Bearer sp-test-key")
        {
            return Ok(common::answer(200, serde_json::json!({"models":[]})));
        }
        Err(())
    });
    p.write(".env", format!("NTENSE_MEDIA_BASE_URL={}\n", other.url));
    p.eon(&["media", "models"]).bad("Set both");
    assert!(other.seen.lock().unwrap().is_empty());
    p.write(
        ".env",
        format!(
            "NTENSE_MEDIA_BASE_URL={}\nNTENSE_API_KEY=sp-test-key\n",
            other.url
        ),
    );
    assert!(p.eon(&["auth-status"]).good().contains(".env"));
    p.eon(&["media", "models"]).good();
    p.eon(&["logout"]).good();
    assert!(!p.path(".eon/auth/key").exists());
    assert!(p.path(".env").exists());
}

#[test]
fn browser_login_checks_origin_and_only_stores_authenticated_data() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
    use sha2::{Digest, Sha256};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;
    let place = Place::new("browser-login");
    let mut cli = place
        .command(&["login", "--no-browser"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(cli.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let mut link = String::new();
    stdout.read_line(&mut link).unwrap();
    let (port, id) = link
        .trim()
        .strip_prefix("https://eonmakers.com/ai-agent/#eon=")
        .unwrap()
        .split_once('.')
        .unwrap();
    assert!(first.contains(&id[..8]));
    let site = "https://eonmakers.com";
    let send = |origin: &str, request: &str, data: &[u8]| {
        let mut conn = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
        let header = format!(
            "{request} /login/{id} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {origin}\r\nContent-Length: {}\r\n\r\n",
            data.len()
        );
        conn.write_all(&[header.as_bytes(), data].concat()).unwrap();
        let mut result = String::new();
        conn.read_to_string(&mut result).unwrap();
        result
    };
    assert!(send("https://example.org", "GET", &[]).starts_with("HTTP/1.1 403"));
    let proof = send(site, "GET", &[]);
    let secret = STANDARD
        .decode(proof.split_once("\r\n\r\n").unwrap().1)
        .unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&secret)), id);
    assert!(send(site, "POST", &[0; 75]).starts_with("HTTP/1.1 403"));
    assert!(!place.path(".eon/auth/key").exists());
    let value = format!("eon-{}", "x".repeat(43));
    let mut encrypted = value.as_bytes().to_vec();
    let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &secret).unwrap());
    let mut iv = [0; 12];
    getrandom::fill(&mut iv).unwrap();
    cipher
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(iv),
            Aad::empty(),
            &mut encrypted,
        )
        .unwrap();
    assert!(send(site, "POST", &[&iv[..], &encrypted].concat()).ends_with("saved"));
    assert!(cli.wait().unwrap().success());
    let mut text = String::new();
    stdout.read_to_string(&mut text).unwrap();
    assert!(!text.contains(&value));
    assert!(std::fs::read_to_string(place.path(".eon/auth/key")).unwrap() == value);
}
