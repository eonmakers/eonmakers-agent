//! The shared library, and contribution folders.
mod common;
use common::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

fn sha(text: &str) -> String {
    Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect()
}

fn library() -> Service {
    Service::new(|seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("POST", "/v1/assets/search") => Ok(answer(200, json!({ "results": [
            { "need": "rowing boat", "matches": [{ "id": "row-boat", "kind": "model", "bytes": 1048576, "summary": "A wooden boat." }] }, { "need": "cannon", "matches": [] },
            { "need": "chant | song", "matches": [], "nearly": { "id": "sea-song", "kind": "music", "misses": ["loops", "maxSeconds"] } }] }))),
        ("GET", "/v1/assets/row-boat") => Ok(answer(200, json!({ "id": "row-boat", "version": 2, "files": [{ "name": "model.glb", "bytes": 4, "sha256": "x", "url": "assets/row-boat/2/model.glb" }] }))),
        ("GET", "/v1/assets/bad-one") => Ok(answer(200, json!({ "id": "bad-one", "version": 1, "files": [{ "name": "../../out.glb", "bytes": 4, "url": "assets/bad-one/1/x" }] }))),
        ("GET", "/v1/assets/row-boat/2/model.glb") => Ok(Some((200, vec![], b"glTF".to_vec()))),
        _ => gold(seen),
    })
}

/// A published work, with its files.
fn gold(seen: &Seen) -> Result<Answer, ()> {
    match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", "/v1/works/event/gold") => Ok(answer(200, json!({ "item": "event/gold", "version": 3, "data": { "format": 1, "kind": "event", "id": "gold", "cover": "media/gold/thumb.webp", "gallery": ["media/gold/map.webp"] },
            "words": { "en": { "title": "Gold" }, "es": { "title": "Oro" } }, "notes": ["1 file is not shared"],
            "files": [{ "path": "media/gold/thumb.webp", "sha256": sha("cover"), "bytes": 5, "role": "finished", "maker": "EonMakers", "source": "generated", "licence": "EonMakers library", "share": true, "url": format!("http://{}/open/thumb.webp", seen.headers["host"]) },
                { "path": "media/gold/map.webp", "sha256": sha("map"), "bytes": 3, "role": "finished", "maker": "A museum", "source": "third-party", "licence": "Not confirmed", "share": false }],
            "sources": [{ "files": [{ "path": "project/plan.md", "sha256": sha("new"), "bytes": 3, "role": "project" }] }, { "files": [{ "path": "project/plan.md", "sha256": sha("old"), "bytes": 3 }] }] }))),
        ("GET", "/open/thumb.webp") => Ok(Some((200, vec![], b"cover".to_vec()))),
        ("GET", path) if path == format!("/v1/works/event/gold/files/{}", sha("new")) => Ok(Some((200, vec![], b"new".to_vec()))),
        _ => Err(()),
    }
}

#[test]
fn finding_and_saving_things_to_use_again() {
    let (place, service) = (Place::new("library"), library());
    let said = place.with(&service, &["library", "find", "rowing boat", "cannon", "--kind", "model"]).good();
    assert!(said.contains("row-boat (model, 1.0 MB): A wooden boat.") && said.contains("cannon:\n  nothing"), "{said}");
    assert_eq!(service.all("POST", "/search")[0].json(), json!({ "needs": ["rowing boat", "cannon"], "kind": "model" }));
    let said = place.with(&service, &["library", "find", "chant | song", "--loops", "--year", "-500", "--max-seconds", "30", "--max-mb", "2"]).good();
    assert!(said.contains("Nearest: sea-song (music), which does not meet: loops, maxSeconds"), "{said}");
    assert_eq!(service.all("POST", "/search")[1].json(), json!({ "needs": ["chant | song"], "loops": true, "year": -500, "maxSeconds": 30.0, "maxBytes": 2097152.0 }));
    place.with(&service, &["library", "find", "bark", "--kind", "texture"]).bad("picture");
    let said = place.with(&service, &["library", "get", "row-boat"]).good();
    assert_eq!(place.read("from-library/row-boat/model.glb"), "glTF");
    assert!(said.contains(r#"{"source":"library","library":"row-boat@2"}"#), "{said}");
    place.with(&service, &["library", "get", "bad-one"]).bad("not safe");
    place.with(&service, &["library", "get", "../keys"]).bad("not an asset's id");
    let said = place.with(&service, &["work", "show", "event/gold"]).good();
    assert!(said.contains("event/gold, version 3: Gold") && said.contains("Languages: en, es") && said.contains("finished: 1 files"), "{said}");
}

#[test]
fn a_published_work_is_saved_ready_to_change() {
    let (place, service) = (Place::new("change"), library());
    place.with(&service, &["work", "show", "event/gold", "--out", "better"]).good();
    let item = "better/items/event/gold";
    assert_eq!((place.read(&format!("{item}/project/plan.md")), place.read(&format!("{item}/media/gold/thumb.webp"))), ("new".into(), "cover".into()), "the newest file of a name");
    assert!(!service.all("GET", "/open/")[0].headers.contains_key("authorization"), "the key goes only to the service");
    let mut list: Value = serde_json::from_str(&place.read("better/contribution.json")).unwrap();
    assert_eq!(list["items"], json!([{ "item": "event/gold", "change": "update", "base": 3 }]));
    place.with(&service, &["work", "show", "event/gold", "--out", "better"]).bad("already there");

    // The map is not shared, so it is only named. The folder is whole without it.
    list["buildSteps"]=json!(["editing","test-review"]);
    place.write("better/contribution.json", list.to_string().replace("\"summary\":\"\"", "\"summary\":\"A clearer title.\""));
    place.write(&format!("{item}/words/en.json"), r#"{"title": "The gold rush"}"#);
    let said = place.with(&service, &["work", "submit", "better", "--dry-run"]).good();
    assert!(!said.contains("map.webp") && said.contains("2 files"), "{said}");
    let (seen, kept) = (Arc::new(Mutex::new(Value::Null)), Arc::new(Mutex::new(json!([]))));
    let (body, missing) = (seen.clone(), kept.clone());
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("POST", "/v1/contributions") => { *body.lock().unwrap() = seen.json(); Ok(answer(201, json!({ "missing": *missing.lock().unwrap() }))) }
        ("POST", path) if path.ends_with("/submit") => Ok(answer(200, json!({ "status": "in_review" }))),
        _ => Err(()),
    });
    place.with(&service, &["work", "submit", "better"]).good();
    let files = seen.lock().unwrap()["items"][0]["files"]["files"].clone();
    let map = files.as_array().unwrap().iter().find(|f| f["path"] == "media/gold/map.webp").unwrap();
    assert_eq!((&map["sha256"], &map["share"], &map["role"]), (&json!(sha("map")), &json!(false), &json!("finished")));
    *kept.lock().unwrap() = json!([sha("map")]);
    place.with(&service, &["work", "submit", "better"]).bad("not in the folder");
}

#[test]
fn a_big_game_is_improved_one_feature_at_a_time() {
    let place = Place::new("big");
    let service = Service::new(|seen, _| match seen.path.as_str() {
        "/v1/works/game/big-harbour" => Ok(answer(200, json!({ "item": "game/big-harbour", "version": 2, "feature": { "files": 20, "bytes": 52_428_800 }, "words": { "en": { "title": "Big harbour" } }, "notes": [], "assets": [], "sources": [],
            "data": { "format": 1, "kind": "game", "id": "big-harbour", "run": { "site": "big-harbour" } },
            "files": [{ "path": "project/index.ts", "sha256": "a".repeat(64), "bytes": 9, "role": "project", "share": false }] }))),
        _ => Err(()),
    });
    for args in [vec!["work", "show", "game/big-harbour"], vec!["work", "show", "game/big-harbour", "--out", "better"]] {
        let said = place.with(&service, &args).good();
        assert!(said.contains("improve one feature") && said.contains("20 new files, 50.0 MB"), "{said}");
    }
    assert!(!place.read("better/items/game/big-harbour/rights.json").contains("index.ts"), "a part that is not given is not listed");
}

#[test]
fn a_folder_is_shown_as_visitors_will_see_it() {
    let place = Place::new("preview");
    let pages = Pages(&place);
    place.eon(&["work", "preview", "nothing", "--no-open"]).bad("nothing");
    lab(&place);
    place.write("tides/items/lab/tide-clock/words/es.json", r#"{"title": "Reloj de mareas"}"#);
    place.eon(&["work", "preview", "tides", "--no-open"]).good();
    let url = pages.running().remove(0);
    let look = get(&url, "/api/look");
    assert_eq!((&look["problems"], &look["items"][0]["item"], &look["items"][0]["words"]["es"]["title"]), (&json!([]), &json!("lab/tide-clock"), &json!("Reloj de mareas")));
    assert!(look["buildNotes"].as_str().unwrap().contains("HTML"));
    let play = look["play"].as_str().unwrap();
    let page = ask(&url, &format!("{play}lab/tide-clock/page/index.html"), &[("origin", "null")], None);
    let rule = page.1["content-security-policy"].to_str().unwrap();
    assert!(page.0 == 200 && rule.starts_with("sandbox allow-scripts") && rule.contains(play) && !rule.contains("allow-same-origin"), "{rule}");
    // Only what is in an item's folder, and only by an address that cannot be guessed.
    for path in ["/play/x/lab/tide-clock/page/index.html".to_string(), format!("{play}lab/tide-clock/../../../contribution.json"), format!("{play}lab/tide-clock/%2e%2e/%2e%2e/%2e%2e/contribution.json"), format!("{play}lab/tide-clock"), format!("{play}other/tide-clock/item.json")] {
        assert_eq!(ask(&url, &path, &[], None).0, 404, "{path}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/hosts", place.path("tides/items/lab/tide-clock/page/hosts.txt")).unwrap();
        assert_eq!(ask(&url, &format!("{play}lab/tide-clock/page/hosts.txt"), &[], None).0, 404);
        std::fs::remove_file(place.path("tides/items/lab/tide-clock/page/hosts.txt")).unwrap();
    }
    // It follows the folder, also when something in it is wrong.
    place.write("tides/items/lab/tide-clock/words/en.json", r#"{"title": ""}"#);
    assert_ne!(get(&url, "/api/stamp")["stamp"], look["stamp"]);
    let look = get(&url, "/api/look");
    assert!(look["problems"].to_string().contains("the title is empty"), "{look}");
    assert_eq!(look["items"][0]["item"], "lab/tide-clock");
}

fn lab(place: &Place) {
    place.eon(&["work", "new", "tides", "lab", "tide-clock"]).good();
    let item = "tides/items/lab/tide-clock";
    let mut data: Value = serde_json::from_str(&place.read(&format!("{item}/item.json"))).unwrap();
    data["about"]["terms"] = json!(["tides"]);
    place.write(&format!("{item}/item.json"), data.to_string());
    place.write(&format!("{item}/words/en.json"), r#"{"title": "Tide clock", "blurb": "Move the Moon."}"#);
    for lang in ["es","pt-BR","id","hi","zh-Hans","zh-Hant"] {
        place.write(&format!("{item}/words/{lang}.json"), r#"{"title":"Tide clock"}"#);
    }
    place.write(&format!("{item}/page/index.html"), "<!doctype html>");
    place.write(&format!("{item}/page/boat.glb"), "glTF");
    place.write(&format!("{item}/media/cover.webp"), "cover");
    place.write(&format!("{item}/originals/boat.blend"), "big");
    place.write(&format!("{item}/rights.json"), r#"{"page/boat.glb": {"source": "library", "library": "row-boat@2", "from": "originals/boat.blend"}}"#);
    let mut list: Value = serde_json::from_str(&place.read("tides/contribution.json")).unwrap();
    list["summary"] = json!("A clock that shows the tide.");
    list["buildSteps"] = json!(["html","test-browser"]);
    place.write("tides/contribution.json", list.to_string());
}

#[test]
fn a_folder_is_checked_and_sent() {
    let place = Place::new("submit");
    lab(&place);
    assert!(place.eon(&["work", "check", "tides"]).good().contains("4 files"));
    let lists = Arc::new(Mutex::new(Value::Null));
    let kept = lists.clone();
    let service = Service::new(move |seen, nth| match (seen.method.as_str(), seen.path.as_str()) {
        ("POST", "/v1/contributions") => {
            let body = seen.json();
            let all: Vec<Value> = body["items"][0]["files"]["files"].as_array().unwrap().iter().map(|f| f["sha256"].clone()).collect();
            *kept.lock().unwrap() = body;
            // The first file is there from an earlier try.
            Ok(answer(201, json!({ "missing": all[1..] })))
        }
        ("PUT", path) if path.contains("/files/") => Ok(answer(if nth == 1 { 503 } else { 200 }, json!({ "ok": true }))),
        ("POST", path) if path.ends_with("/submit") => Ok(answer(200, json!({ "status": "in_review" }))),
        _ => Err(()),
    });
    let said = place.with(&service, &["work", "submit", "tides", "--dry-run"]).good();
    assert!(said.contains("items/lab/tide-clock/page/index.html") && said.ends_with("Nothing was sent.\n"), "{said}");
    assert!(service.seen.lock().unwrap().is_empty());

    place.write("tides/usage.json",r#"{"models":[{"provider":"sample","model":"one","input":3,"output":5,"prompt":"private"}]}"#);
    let preview = place.with(&service, &["work", "submit", "tides", "--dry-run"]).good();
    assert!(!preview.contains("sample") && !preview.contains("Reference usage") && !preview.contains("models"));
    let output = place.with(&service, &["work", "submit", "tides", "--no-share"]).good();
    assert!(!output.contains("sample") && !output.contains("tokens"));
    let body = lists.lock().unwrap().clone();
    let paths: Vec<_> = body["items"][0]["files"]["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_string()).collect();
    assert_eq!((body["contribution"]["share"].clone(), paths), (json!(false), vec!["media/cover.webp".into(), "page/boat.glb".into(), "page/index.html".into()]), "originals stay here");
    let boat = &body["items"][0]["files"]["files"][1];
    assert_eq!((&boat["library"], &boat["from"], &boat["share"]), (&json!("row-boat@2"), &Value::Null, &json!(false)));
    assert_eq!(service.count("PUT", "/files/"), 4, "two files, each sent again after a failure");
    assert_eq!(service.all("PUT", "/files/")[0].headers["content-type"], "application/octet-stream");
    let id = body["contribution"]["id"].as_str().unwrap();
    assert_eq!(service.count("POST", &format!("/contributions/{id}/submit")), 1);
    let sent=service.all("POST",&format!("/v1/contributions/{id}/submit"))[0].json();
    assert_eq!(sent["usage"]["models"][0]["input"],3);
    assert!(!sent.to_string().contains("private"));
    assert!(place.read("tides/contribution.json").contains(id), "the id stays for the next try");
    let mut c: Value = serde_json::from_str(&place.read("tides/contribution.json")).unwrap();
    c["context"]=json!({"eventId":null,"videoId":null,"gameId":null,"labId":null});
    place.write("tides/brief.json",json!({"context":c["context"]}).to_string());
    c["assignment"]=json!("12345678-aaaa-4bbb-8000-123456789abc");
    place.write("tides/contribution.json", c.to_string());
    place.with(&service, &["work","submit","tides","--private-source"]).good();
    let sent=lists.lock().unwrap().clone();
    assert_eq!(sent["assignment"],c["assignment"]);
    assert!(sent["contribution"]["assignment"].is_null());
    assert_eq!(sent["privateSource"],true);
    let files=sent["items"][0]["files"]["files"].as_array().unwrap();
    assert_eq!(files.len(),4);
    assert!(files.iter().all(|file|file["share"]==false));
}

#[test]
fn what_would_be_refused_is_found_first() {
    let place = Place::new("wrong");
    lab(&place);
    let item = "tides/items/lab/tide-clock";
    place.write(&format!("{item}/item.json"), r#"{"kind": "lab", "id": "other", "about": {}, "cover": "media/none.webp"}"#);
    place.write(&format!("{item}/page/a b.js"), "x");
    place.write(&format!("{item}/page/keys.js"), format!("const key = '{KEY}'"));
    place.write(&format!("{item}/rights.json"), r#"{"page/gone.glb": {"source": "made"}}"#);
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", place.path(&format!("{item}/page/hosts.txt"))).unwrap();
    let ran = place.with(&Service::plain(), &["work", "check", "tides"]);
    assert!(!ran.ok);
    for expected in ["must be lab and tide-clock", "at least one event or term", "names media/none.webp", "only letters, digits", "your API key is in this file", "there is no page/gone.glb"] {
        assert!(ran.err.contains(expected), "expected {expected:?} in: {}", ran.err);
    }
    #[cfg(unix)]
    assert!(ran.err.contains("hosts.txt: is a link"));
    ran.bad("needs changes");
    place.eon(&["work", "new", "tides", "lab", "Tide Clock"]).bad("small letters");
    place.eon(&["work", "new", "tides", "lab", "tide-clock"]).bad("already there");
}

#[test]
fn the_answer_of_a_review_and_the_reasons_of_a_refusal() {
    let id = "0199aaaa-0000-4000-a000-000000000001";
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", "/v1/contributions") => Ok(answer(200, json!({ "contributions": [{ "id": id, "status": "in_review", "summary": "A clock.\nMore." }] }))),
        ("GET", _) => Ok(answer(200, json!({ "id": id, "status": "needs_changes", "messages": [{ "author": "you", "body": "A clock." }, { "author": "agent", "body": "The label is cut off." }] }))),
        ("DELETE", _) => Ok(answer(200, json!({ "ok": true }))),
        ("POST", "/v1/contributions") => Ok(answer(422, json!({ "type": "invalid_contribution", "detail": "The draft needs changes.", "problems": [{ "at": "draft", "message": "needs more words" }] }))),
        _ => Err(()),
    });
    let place = Place::new("status");
    assert_eq!(place.with(&service, &["work", "status"]).good(), format!("{id}  in review  A clock.\n"));
    let said = place.with(&service, &["work", "status", id]).good();
    assert!(said.contains("needs changes") && said.contains("Review: The label is cut off."), "{said}");
    place.with(&service, &["work", "withdraw", id]).good();
    place.write("idea.md", "short");
    place.with(&service, &["work", "draft", "--text-file", "idea.md"]).bad("draft: needs more words");
}

#[test]
fn checkout_requires_a_bound_link_and_preserves_inputs() {
    let (place, id) = (Place::new("assignment"), "12345678-aaaa-4bbb-8000-123456789abc");
    let service = Service::new(move |seen, _| {
        if seen.path==format!("/v1/co-builds/{id}") {
            Ok(answer(200,json!({"kind":"game","title":"Solar System Lab","context":{"eventId":"solar-system","videoId":null,"gameId":null,"labId":null},"prompt":"Build it","files":[{"path":"ref/readme.txt","bytes":4,"sha256":sha("data")}]})))
        } else if seen.path==format!("/v1/co-builds/{id}/files/{}",sha("data")) {
            Ok(Some((200,vec![],b"data".to_vec())))
        } else { Ok(answer(404,json!({}))) }
    });
    let link=format!("https://eonmakers.com/co-build/{id}");
    place.with(&service,&["work","checkout","https://example.org/foo"]).bad("Expected");
    place.with(&service,&["work","checkout",&link]).good();
    let auto:Value=serde_json::from_str(&place.read("eonmakers-contributions/solar-system-lab/contribution.json")).unwrap();
    assert_eq!(auto["context"]["eventId"],"solar-system");
    place.with(&service,&["work","checkout",&link,"--out","job"]).good();
    let c:Value=serde_json::from_str(&place.read("job/contribution.json")).unwrap();
    assert_eq!(c["assignment"],id);
    assert_eq!(place.read("job/inputs/ref/readme.txt"),"data");
    place.with(&service,&["work","sync","job"]).good();
    place.with(&service,&["work","checkout",&link,"--out","job"]).bad("new folder");
}

#[test]
fn a_project_from_the_dashboard_is_told_about_and_given_up() {
    let (place, id) = (Place::new("project"), "12345678-aaaa-4bbb-8000-123456789abc");
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", path) if path == format!("/v1/contributions/projects/{id}") => Ok(answer(200, json!({ "id": id, "title": "潮汐", "brief": "A tide pool at night.", "kind": null }))),
        ("PUT" | "DELETE", path) if path.starts_with("/v1/contributions/projects/") => Ok(answer(200, json!({ "ok": true }))),
        _ => Err(()),
    });
    place.with(&service, &["work", "checkout", &format!("https://example.org/contribute/{id}")]).bad("dashboard");
    place.with(&service, &["work", "checkout", "https://eonmakers.com/contribute/../keys"]).bad("not a contribution's id");
    place.with(&service, &["work", "checkout", &format!("https://eonmakers.com/contribute/{id}")]).good();
    let folder = "eonmakers-contributions/new-project";
    let c: Value = serde_json::from_str(&place.read(&format!("{folder}/contribution.json"))).unwrap();
    assert_eq!((&c["project"], &c["items"]), (&json!(id), &json!([])));
    assert!(place.read(&format!("{folder}/brief.json")).contains("tide pool"));
    place.eon(&["work", "new", folder, "lab", "tide-pool"]).good();
    place.with(&service, &["work", "progress", folder, "The water moves. Next is the sound."]).good();
    let put = service.all("PUT", id)[0].json();
    assert_eq!(put, json!({ "title": "潮汐", "kind": "lab", "note": "The water moves. Next is the sound." }));
    place.with(&service, &["work", "progress", folder, &"x".repeat(301)]).bad("300");
    assert!(place.with(&service, &["work", "give-up", folder]).good().contains("still there"));
    assert_eq!(service.count("DELETE", id), 1);
    assert!(place.read(&format!("{folder}/brief.json")).contains("tide pool"));

    // One that began in the AI app gets its place on the dashboard the first time, and keeps it.
    lab(&place);
    place.with(&service, &["work", "give-up", "tides"]).bad("only on this computer");
    for _ in 0..2 { place.with(&service, &["work", "progress", "tides", "The dial turns."]).good(); }
    let c: Value = serde_json::from_str(&place.read("tides/contribution.json")).unwrap();
    let own = c["project"].as_str().unwrap().to_string();
    assert_eq!(service.count("PUT", &own), 2);
    assert_eq!(service.all("PUT", &own)[0].json()["title"], "Tide clock");
    let seen = Arc::new(Mutex::new(Value::Null));
    let body = seen.clone();
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("POST", "/v1/contributions") => { *body.lock().unwrap() = seen.json(); Ok(answer(201, json!({ "missing": [] }))) }
        ("POST", _) => Ok(answer(200, json!({ "status": "in_review" }))),
        _ => Err(()),
    });
    place.with(&service, &["work", "submit", "tides"]).good();
    let sent = seen.lock().unwrap().clone();
    assert_eq!((&sent["project"], &sent["contribution"]["project"]), (&json!(own), &Value::Null));
}

#[test]
fn a_build_plan_starts_from_the_published_work_and_is_gone_through_before_sending() {
    let (place, id) = (Place::new("plan"), "12345678-aaaa-4bbb-8000-123456789abd");
    let (fix, idea, like) = ("11111111-aaaa-4bbb-8000-000000000001", "11111111-aaaa-4bbb-8000-000000000002", "11111111-aaaa-4bbb-8000-000000000003");
    let (seen, version) = (Arc::new(Mutex::new(Value::Null)), Arc::new(Mutex::new(3)));
    let (body, now) = (seen.clone(), version.clone());
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", path) if path == format!("/v1/contributions/projects/{id}") => Ok(answer(200, json!({ "plan": id, "item": "event/gold", "version": *now.lock().unwrap(), "title": "Gold, version 4", "kind": "event", "note": "", "expires": "2027-01-02T10:00:00Z",
            "contribution": null, "change": [{ "id": fix, "text": "Make the map larger." }, { "id": idea, "text": "Show a pan." }], "keep": [{ "id": like, "text": "The short title." }], "alsoLiked": [] }))),
        ("POST", "/v1/contributions") => { *body.lock().unwrap() = seen.json(); Ok(answer(201, json!({ "missing": [] }))) }
        ("POST", path) if path.ends_with("/submit") => Ok(answer(200, json!({ "status": "in_review" }))),
        ("DELETE", path) if path == format!("/v1/contributions/projects/{id}") => Ok(answer(200, json!({ "ok": true, "draft": true }))),
        _ => gold(seen),
    });
    let said = place.with(&service, &["work", "checkout", &format!("https://eonmakers.com/contribute/{id}"), "--out", "next"]).good();
    assert!(said.contains("Nobody else can build this work until 2027-01-02"), "{said}");
    let list = || serde_json::from_str::<Value>(&place.read("next/contribution.json")).unwrap();
    let mut c = list();
    assert_eq!((&c["project"], &c["plan"], &c["items"]), (&json!(id), &json!({ "done": [], "kept": [] }), &json!([{ "item": "event/gold", "change": "update", "base": 3 }])));
    assert_eq!(place.read("next/items/event/gold/project/plan.md"), "new", "the work as it is now");
    c["summary"] = json!("The map is larger.");
    c["buildSteps"] = json!(["editing", "test-review"]);
    for lang in ["pt-BR", "id", "hi", "zh-Hans", "zh-Hant"] { place.write(&format!("next/items/event/gold/words/{lang}.json"), r#"{"title":"Gold"}"#); }
    let mut with = |plan: Value| { c["plan"] = plan; place.write("next/contribution.json", c.to_string()); };
    with(json!({ "done": [], "kept": [] }));
    place.with(&service, &["work", "submit", "next"]).bad("go through the changes");
    with(json!({ "done": [fix], "kept": [] }));
    place.with(&service, &["work", "submit", "next"]).bad("The short title.");
    with(json!({ "done": [like], "kept": [like] }));
    place.with(&service, &["work", "submit", "next"]).bad("not in brief.json");
    with(json!({ "done": [fix], "kept": [like] }));
    place.with(&service, &["work", "submit", "next"]).good();
    let sent = seen.lock().unwrap().clone();
    assert_eq!((&sent["project"], &sent["plan"], &sent["contribution"]["plan"]), (&json!(id), &json!({ "done": [fix], "kept": [like] }), &Value::Null));
    // After a review: the same folder, for another 24 hours. A newer version needs a new one.
    assert!(place.with(&service, &["work", "sync", "next"]).good().contains("until 2027-01-02"));
    *version.lock().unwrap() = 4;
    place.with(&service, &["work", "sync", "next"]).bad("new folder");
    assert!(place.with(&service, &["work", "give-up", "next"]).good().contains("draft again"));
}

#[test]
fn a_cloud_agent_project_goes_on_here() {
    let (place, id) = (Place::new("cloud"), "12345678-aaaa-4bbb-8000-123456789abc");
    let service = Service::new(move |seen, _| match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", path) if path == format!("/v1/contributions/cloud/{id}") => Ok(answer(200, json!({
            "id": id, "title": "Shadow clock", "kind": "lab", "language": "en", "context": { "eventId": null, "videoId": null, "gameId": null, "labId": null },
            "instructions": ["Make a shadow clock."], "summary": "A clock that shows the shadow.", "buildSteps": ["html", "test-browser"],
            "changes": [{ "item": "lab/shadow-clock", "change": "new" }],
            "items": [{ "item": "lab/shadow-clock", "data": { "format": 1, "kind": "lab", "id": "shadow-clock", "about": { "terms": ["time"] }, "run": { "page": "page/index.html" }, "cover": "media/cover.webp" },
                "words": { "en": { "title": "Shadow clock" }, "es": { "title": "Reloj" }, "pt-BR": { "title": "R" }, "id": { "title": "J" }, "hi": { "title": "G" }, "zh-Hans": { "title": "S" }, "zh-Hant": { "title": "S" } },
                "files": { "files": [
                    { "path": "page/index.html", "role": "finished", "sha256": sha("page"), "bytes": 4, "maker": "me", "source": "made", "licence": "own", "share": true },
                    { "path": "media/cover.webp", "role": "finished", "sha256": sha("cover"), "bytes": 5, "maker": "me", "source": "made", "licence": "own", "share": true }] } }] }))),
        ("GET", path) if path.ends_with(&sha("page")) => Ok(Some((200, vec![], b"page".to_vec()))),
        ("GET", path) if path.ends_with(&sha("cover")) => Ok(Some((200, vec![], b"cover".to_vec()))),
        ("PUT", path) if path.starts_with("/v1/contributions/projects/") => Ok(answer(200, json!({ "ok": true }))),
        _ => Err(()),
    });
    place.with(&service, &["work", "checkout", &format!("https://eonmakers.com/ai-agent/?thread={id}")]).good();
    let folder = "eonmakers-contributions/shadow-clock";
    assert_eq!(place.read(&format!("{folder}/items/lab/shadow-clock/page/index.html")), "page");
    place.eon(&["work", "check", folder]).good();
    let c: Value = serde_json::from_str(&place.read(&format!("{folder}/contribution.json"))).unwrap();
    assert_ne!(c["project"], id, "a project of its own, so the Cloud Agent one stays as it is");
    let put = service.all("PUT", c["project"].as_str().unwrap());
    assert_eq!((put.len(), put[0].json()), (1, json!({ "title": "Shadow clock", "kind": "lab" })));
}
