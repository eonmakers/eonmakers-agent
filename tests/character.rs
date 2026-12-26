mod common;
use common::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
fn one_request_and_verified_download() {
    let service = Service::new(|req, _| {
        assert_eq!(req.path, "/v1/assets/characters/builds");
        let bytes = b"glTF\x02\0\0\0\x14\0\0\0\0\0\0\0JSON".to_vec();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        Ok(Some((200, vec![("x-character-sha256", digest)], bytes)))
    });
    let p = Place::new("character-agent");
    let args = [
        "character",
        "make",
        "--preset",
        "p006",
        "--age",
        "33",
        "--out",
        "first",
    ];
    p.with(&service, &args).good();
    assert_eq!(service.count("POST", "/builds"), 1);
    p.with(&service, &args).bad("new output folder");
    p.with(
        &service,
        &[
            "character",
            "refine",
            "first/character.json",
            "--out",
            "second",
            "--clothing",
            "suit",
        ],
    )
    .good();
    let r: Value = serde_json::from_str(&p.read("second/character.json")).unwrap();
    assert_eq!(r["preset"], "p006");
    assert_eq!(r["age"], 33);
    assert_eq!(r["clothing"], "suit");
    assert!(p.read("second/LICENSE-GNM").contains("Salvador Medina"));
    assert!(p.read("second/LICENSE-MAKEHUMAN.md").contains("CC0"));
    assert_eq!(service.count("POST", "/builds"), 2);
    assert_eq!(service.count("GET", "/"), 0);
}
#[test]
fn refuse_invalid_input_and_corrupt_results() {
    let service = Service::new(|_, _| {
        Ok(Some((
            200,
            vec![("x-character-sha256", "wrong".into())],
            vec![0; 20],
        )))
    });
    let p = Place::new("character-corrupt");
    p.with(
        &service,
        &["character", "make", "--preset", "p012", "--out", "bad"],
    )
    .bad("p010");
    p.with(
        &service,
        &["character", "make", "--preset", "p001", "--out", "bad"],
    )
    .bad("checksum");
    assert!(!p.path("bad").exists());
    assert_eq!(service.count("POST", "/builds"), 1);
}
