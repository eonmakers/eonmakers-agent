mod common;
use common::*;
use serde_json::{Value, json};

const LINE: &[&str] = &["media", "speech", "--text", "Hello.", "--voice-description", "Calm", "--out", "lines/one"];
fn line(extra: &[&'static str]) -> Vec<&'static str> {
    [LINE, extra].concat()
}

#[test]
fn a_request_is_followed_saved_and_confirmed_and_never_made_twice() {
    let (place, service) = (Place::new("flow"), Service::plain());
    let first = place.with(&service, LINE);
    assert!(first.err.contains("waiting, 2 ahead") && first.err.contains("being made"), "{}", first.err);
    assert_eq!(first.good().trim().replace('\\', "/"), "lines/one.flac");
    assert_eq!(place.read("lines/one.flac").as_bytes(), RESULT);
    assert_eq!(names(&place.path("lines")), ["one.flac", "one.job.json"]);

    let sent = &service.all("POST", "/queue/")[0];
    assert_eq!(sent.path, "/v1/queue/ntense/speech/voice-design");
    assert_eq!(sent.json(), json!({ "text": "Hello.", "voice_description": "Calm" }), "only what was given is sent");
    assert!(sent.headers["idempotency-key"].len() >= 8);
    assert_eq!(service.all("PUT", "/received")[0].json()["files"][0]["file_size"], RESULT.len());

    place.with(&service, LINE).good();
    assert_eq!(service.count("POST", "/queue/"), 1);
    place.with(&service, &line(&["--seed", "4"])).bad("already holds a different request");
    assert!(place.with(&service, &["media", "status", "lines/one", "lines/one.flac"]).good().matches("saved as one.flac").count() == 2);
    place.with(&service, &line(&["--seed", "4", "--replace"])).good();
    assert_eq!(service.count("POST", "/queue/"), 2);
    assert!(!place.read("lines/one.job.json").contains(KEY));
}

#[test]
fn a_lost_answer_repeats_the_same_request() {
    let place = Place::new("lost");
    let service = Service::new(|seen, nth| if seen.method == "POST" && nth == 1 { Ok(None) } else { Err(()) });
    place.with(&service, LINE).good();
    let sent = service.all("POST", "/queue/");
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].headers["idempotency-key"], sent[1].headers["idempotency-key"]);
}

#[test]
fn an_interrupted_request_continues_with_the_same_key() {
    let place = Place::new("resume");
    let down = Service::new(|seen, _| if seen.method == "POST" { Ok(None) } else { Err(()) });
    place.with(&down, LINE).bad("could not reach the media service");
    place.with(&down, &["media", "fetch", "lines/one"]).bad("has not accepted this request yet");
    let up = Service::plain();
    place.with(&up, &line(&["--no-wait"])).good();
    assert_eq!(down.all("POST", "/queue/")[0].headers["idempotency-key"], up.all("POST", "/queue/")[0].headers["idempotency-key"]);
    place.with(&up, &["media", "fetch", "lines/one"]).good();
    assert_eq!(up.count("POST", "/queue/"), 1);
}

#[test]
fn a_refused_request_can_be_corrected_under_the_same_name() {
    let place = Place::new("refused");
    let service = Service::new(|seen, nth| if seen.method == "POST" && nth == 1 { Ok(answer(422, json!({ "detail": "seed: must be smaller.", "type": "invalid_input" }))) } else { Err(()) });
    place.with(&service, &line(&["--seed", "9"])).bad("seed: must be smaller. [422 invalid_input]");
    assert!(names(&place.path("lines")).is_empty());
    place.with(&service, &line(&["--seed", "4"])).good();
    // A refused replacement keeps the earlier record.
    let refuse = Service::new(|seen, _| if seen.method == "POST" { Ok(answer(402, json!({ "detail": "There is not enough credit.", "type": "insufficient_credit" }))) } else { Err(()) });
    place.with(&refuse, &line(&["--seed", "5", "--replace"])).bad("There is not enough credit.");
    place.with(&refuse, &line(&["--seed", "4"])).good();
}

#[test]
fn files_are_sent_first_and_recognised_by_content() {
    let (place, service) = (Place::new("files"), Service::plain());
    place.write("mara voice.flac", "fLaC voice");
    place.write("said.txt", "\u{feff}Said before.\r\n");
    let clone = ["media", "speech", "--text", "Hi", "--voice", "mara voice.flac", "--voice-text-file", "said.txt", "--out", "two"];
    place.with(&service, &clone).good();
    let upload = &service.all("POST", "/files")[0];
    let body = String::from_utf8_lossy(&upload.body).into_owned();
    assert!(body.contains("name=\"file\"; filename=\"mara_voice.flac\"") && body.contains("fLaC voice"));
    let sent = &service.all("POST", "/queue/")[0];
    assert!(sent.path.ends_with("/ntense/speech/voice-clone"));
    assert_eq!(sent.json(), json!({ "text": "Hi", "audio_url": "https://elsewhere.invalid/v1/files/f1/voice.flac", "reference_text": "Said before." }));
    place.write("moved/copy.flac", "fLaC voice");
    let mut moved = clone;
    moved[5] = "moved/copy.flac";
    place.with(&service, &moved).good();
    assert_eq!(service.count("POST", "/queue/"), 1);
    assert!(!place.read("two.job.json").contains(place.0.to_str().unwrap()), "a record holds a private path");
    place.write("moved/copy.flac", "fLaC another voice");
    place.with(&service, &moved).bad("already holds a different request");
    moved[5] = "missing.flac";
    place.with(&service, &moved).bad("missing.flac");
}

#[test]
fn picture_fallback_is_standalone_and_checks_edits_before_upload() {
    let place = Place::new("picture-limits");
    let args = ["media", "image", "--prompt", "A boat", "--out", "boat", "--dry-run"];
    let cloud: Ran = place.command(&args).env("NTENSE_BUILDER_SOCKET", "unavailable").output().unwrap().into();
    cloud.bad("only in the standalone agent");
    let mut edit = args.to_vec();
    for _ in 0..5 { edit.extend(["--image", "missing.png"]); }
    place.eon(&edit).bad("at most four");
    for size in ["128x512", "1000x512", "2048x2048", "18446744073709551615x512"] {
        place.eon(&[&args[..], &["--size", size]].concat()).bad("steps of 16");
    }
    place.eon(&[&args[..], &["--size", "2048x1024"]].concat()).good();
}

#[test]
fn a_picture_is_made_or_edited_and_saved_as_png() {
    let place = Place::new("picture");
    let png: &[u8] = b"\x89PNG\r\n\x1a\nmade by the test";
    let service = Service::new(move |seen, _| match seen.method.as_str() {
        "GET" if seen.path.contains("/files/") => Ok(Some((200, vec![], png.to_vec()))),
        "GET" if seen.path.contains("/requests/") && !seen.path.ends_with("/status") => {
            Ok(answer(200, json!({ "image": { "url": "https://elsewhere.invalid/v1/files/o1/image.png", "file_name": "image.png", "file_size": png.len() }, "seed": 7 })))
        }
        _ => Err(()),
    });
    let new = place.with(&service, &["media", "image", "--prompt", "A boat", "--size", "1280x720", "--out", "art/boat"]);
    assert_eq!(new.good().trim().replace('\\', "/"), "art/boat.png");
    let sent = &service.all("POST", "/queue/")[0];
    assert_eq!(sent.path, "/v1/queue/ntense/image");
    assert_eq!(sent.json(), json!({ "prompt": "A boat", "width": 1280, "height": 720 }));

    let mut edit = vec!["media", "image", "--prompt", "The hat from image 2 on the cat in image 1", "--out", "art/cat"];
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        place.write(name, [png, name.as_bytes()].concat());
        edit.extend(["--image", name]);
    }
    place.with(&service, &edit).good();
    assert_eq!(service.count("POST", "/files"), 4);
    let sent = service.all("POST", "/queue/")[1].json();
    assert_eq!(sent["image_urls"].as_array().unwrap().len(), 4);
    assert!(sent.get("width").is_none(), "the service follows the first picture");
}

#[test]
fn a_broken_download_leaves_no_file() {
    let place = Place::new("partial");
    let service = Service::new(|seen, _| if seen.method == "GET" && seen.path.contains("/files/") { Ok(Some((200, vec![], b"fLaC".to_vec()))) } else { Err(()) });
    place.with(&service, LINE).bad("the download is incomplete: 4 of 21 bytes");
    assert_eq!(names(&place.path("lines")), ["one.job.json"]);
    assert_eq!(service.count("PUT", "/received"), 0);
    // The result is still there to fetch.
    let whole = Service::plain();
    place.with(&whole, &["media", "fetch", "lines/one"]).good();
    assert_eq!(place.read("lines/one.flac").as_bytes(), RESULT);
}

#[test]
fn a_failed_request_says_why_and_waits_for_a_decision() {
    let place = Place::new("ended");
    let service = Service::new(|seen, _| if seen.path.ends_with("/status") { Ok(answer(200, json!({ "status": "COMPLETED", "error": "The model could not complete this request.", "error_type": "generation_failed" }))) } else { Err(()) });
    place.with(&service, LINE).bad("The model could not complete this request");
    place.with(&service, LINE).bad("Add --replace to make a new one");
    assert_eq!(service.count("POST", "/queue/"), 1);
    let up = Service::plain();
    place.with(&up, &line(&["--replace"])).good();
}

#[test]
fn someone_elses_file_is_not_replaced() {
    let (place, service) = (Place::new("taken"), Service::plain());
    place.write("lines/one.flac", "mine");
    place.with(&service, LINE).bad("already exists");
    assert_eq!(place.read("lines/one.flac"), "mine");
    assert_eq!(service.count("POST", ""), 0);
}

#[test]
fn the_key_goes_only_to_its_own_service() {
    let other = Service::plain();
    let target = other.url.clone();
    let service = Service::new(move |_, _| Ok(Some((302, vec![("location", format!("{target}/v1/models"))], vec![]))));
    let place = Place::new("key");
    assert!(!place.with(&service, &["media", "models"]).ok);
    assert!(other.seen.lock().unwrap().is_empty(), "a redirect was followed");
    // A project's .env cannot pair its address with a key from the environment.
    place.write(".env", format!("NTENSE_MEDIA_BASE_URL={}\n", other.url));
    let ran: Ran = place.command(&["media", "models"]).env("NTENSE_API_KEY", KEY).output().unwrap().into();
    ran.bad("Set both in the same place");
    assert!(other.seen.lock().unwrap().is_empty());
    place.eon(&["media", "models"]).bad("Set both in the same place");
    place.write(".env", format!("NTENSE_MEDIA_BASE_URL={}\nNTENSE_API_KEY=\"wrong\"\n", other.url));
    place.write("deep/er/x", "");
    let ran: Ran = place.command(&["media", "models"]).current_dir(place.path("deep/er")).output().unwrap().into();
    ran.bad("A valid API key is required.");
    Place::new("nokey").eon(&["media", "models"]).bad("set NTENSE_MEDIA_BASE_URL and NTENSE_API_KEY");
}

#[test]
fn cancel_and_several_requests() {
    let (place, service) = (Place::new("cancel"), Service::plain());
    place.with(&service, &line(&["--no-wait"])).good();
    assert!(place.with(&service, &["media", "cancel", "lines/one"]).good().contains("cancelled"));
    place.with(&service, &["media", "fetch", "lines/one"]).bad("1 of 1 did not succeed");
    place.with(&service, &line(&["--no-wait", "--replace"])).good();
    let ran = place.with(&service, &["media", "fetch", "lines/missing", "lines/one"]);
    assert!(ran.out.contains("saved as"), "one failure does not stop the others: {}", ran.err);
    ran.bad("1 of 2 did not succeed");
}

fn described() -> Service {
    Service::new(|seen, _| {
        if seen.path != "/v1/models/new/thing" {
            return Err(());
        }
        Ok(answer(200, json!({ "id": "new/thing", "title": "Thing", "version": "2", "endpoints": [{ "path": "new/thing/big", "description": "Makes it.", "input": { "required": ["words"], "properties": {
            "words": { "type": "string", "maxLength": 9 }, "size": { "type": "integer", "minimum": 1, "maximum": 5, "default": 2 },
            "look": { "type": "string", "format": "uri", "media": "image" }, "more": { "type": "array", "maxItems": 3, "items": { "type": "string", "format": "uri", "media": "image" } } } } }] })))
    })
}

#[test]
fn a_model_this_version_has_never_heard_of() {
    let (place, service) = (Place::new("run"), described());
    let shown = place.with(&service, &["media", "models", "new/thing/big"]).good();
    assert!(shown.contains("words: string, required, up to 9 characters") && shown.contains("size: integer, 1 to 5, usually 2") && shown.contains("more: up to 3 image files"), "{shown}");
    place.write("a.png", "a");
    let run = |args: &[&'static str]| place.with(&service, &[&["media", "run", "new/thing/big", "--out", "x"], args].concat());
    run(&["--set", "words=5", "--set", "size=3", "--file", "more=a.png", "--file", "more=a.png", "--file", "look=a.png"]).good();
    let file = "https://elsewhere.invalid/v1/files/f1/voice.flac";
    assert_eq!(service.all("POST", "/queue/new/thing/big")[0].json(), json!({ "words": "5", "size": 3, "more": [file, file], "look": file }));
    run(&["--set", "size=big"]).bad("is not a number");
    run(&["--set", "colour=red"]).bad("no input called colour");
    run(&["--set", "look=a.png"]).bad("Use --file look=path");
    place.with(&service, &["media", "run", "new/thing", "--out", "y"]).bad("use one of: new/thing/big");
}

#[test]
fn a_dry_run_sends_nothing() {
    let place = Place::new("dry");
    let shown: Value = serde_json::from_str(&place.eon(&line(&["--dry-run"])).good()).unwrap();
    assert_eq!(shown["input"]["text"], "Hello.");
    assert!(!place.path("lines").exists());
}

#[test]
fn cpu_uses_scoped_routes_and_releases_the_task() {
    let place=Place::new("cpu");
    place.write("in.mp4","test");
    let service=Service::new(|seen,_| match seen.method.as_str(){
        "POST"=>Ok(answer(202,json!({"id":"00000000-0000-4000-8000-000000000001"}))),
        "GET"=>Ok(answer(200,json!({"test":true}))),
        "DELETE"=>Ok(answer(200,json!({"released":true}))),
        _=>Err(())
    });
    place.with(&service,&["media","cpu","thumbnail","in.mp4","--out","new.jpg"]).good();
    let sent=&service.all("POST","/cpu/media")[0];
    assert_eq!(sent.json(),json!({"op":"thumbnail","files":["dGVzdA=="]}));
    assert!(sent.headers.contains_key("idempotency-key"));
    assert_eq!(service.count("DELETE","/cpu/"),1);
    let denied=Service::new(|_,_|Ok(answer(403,json!({}))));
    place.with(&denied,&["media","cpu","thumbnail","in.mp4","--out","other.jpg"]).bad("local FFmpeg");
    assert!(!place.path("other.jpg").exists());
}
