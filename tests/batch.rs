mod common;
use common::*;
use serde_json::{Value, json};
const RUN: &[&str] = &["media", "batch", "run", "test.json"];
#[test]
fn collects_in_completion_order_and_reuses_files() {
    let place = Place::new("async");
    let delivered = std::sync::atomic::AtomicBool::new(false);
    let service = Service::new(move |s, _| {
        if s.path.ends_with("fast/received") {
            delivered.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if s.method == "POST" {
            let id = if s.path.contains("video") {
                "slow"
            } else {
                "fast"
            };
            return Ok(answer(
                200,
                json!({"response_url":format!("queue/ntense/media/requests/{id}")}),
            ));
        }
        if s.path.contains("status_ids=") {
            let waiting = !delivered.load(std::sync::atomic::Ordering::SeqCst);
            let items:Vec<_>=s.path.split('=').next_back().unwrap().split(',').map(|id|json!({"request_id":id,"status":if waiting&&id=="slow"{"IN_QUEUE"}else{"COMPLETED"}})).collect();
            return Ok(answer(200, json!({"items":items})));
        }
        Err(())
    });
    place.write("test.json",r#"{"poll_seconds":1,"jobs":[{"id":"film","model":"ntense/video","input":{"prompt":"example"}},{"id":"line","model":"ntense/speech/voice-design","input":{"text":"hello"}}]}"#);
    place.with(&service, RUN).good();
    let list = service.all("PUT", "/received");
    assert_eq!(list.len(), 2);
    assert!(list[0].path.contains("fast"));
    assert!(service.count("GET", "status_ids=") >= 2);
    let summary: Value = serde_json::from_str(&place.read("test.media/summary.json")).unwrap();
    assert_eq!(summary["completed"], 2);
    place.with(&service, RUN).good();
    assert_eq!(service.count("POST", "/queue/"), 2);
    assert_eq!(service.count("PUT", "/received"), 2);
}
#[test]
fn one_new_seed_only_on_confirmed_silence_and_only_when_allowed() {
    for pinned in [true, false] {
        let place = Place::new("quiet");
        let service = Service::new(|s, n| {
            if s.method == "POST" {
                return Ok(answer(
                    200,
                    json!({"response_url":format!("queue/moss/sound/requests/id{n}")}),
                ));
            }
            if s.path.contains("status_ids=") {
                return Ok(answer(
                    200,
                    json!({"items":[{"request_id":s.path.split('=').next_back(),"status":"COMPLETED","error_type":"moss_silent","error":"silent"}]}),
                ));
            }
            Err(())
        });
        let input = if pinned {
            json!({"prompt":"a","seed":9})
        } else {
            json!({"prompt":"a"})
        };
        place.write("test.json",json!({"poll_seconds":1,"jobs":[{"id":"fx","model":"ntense/sound","retry_silent":true,"input":input}]}).to_string());
        place.with(&service, RUN).bad("need attention");
        place.with(&service, RUN).bad("need attention");
        let sent = service.all("POST", "/queue/");
        assert_eq!(sent.len(), if pinned { 1 } else { 2 });
        if !pinned {
            assert!(sent[1].json()["seed"].is_number())
        }
    }
}
#[test]
fn refuses_invalid_plans_before_submission() {
    let place = Place::new("invalid");
    let service = Service::plain();
    place.write(
        "test.json",
        r#"{"jobs":[{"id":"../escape","model":"ntense/video","input":{}}]}"#,
    );
    place.with(&service, RUN).bad("unique cue");
    assert_eq!(service.count("POST", "/queue/"), 0);
}
#[test]
fn older_server_and_modified_cache() {
    let place = Place::new("fallback");
    let service = Service::new(|s, _| {
        if s.path.ends_with("/status") {
            return Ok(answer(200, json!({"status":"COMPLETED"})));
        }
        Err(())
    });
    place.write(
        "test.json",
        r#"{"jobs":[{"id":"a","model":"ntense/sound","input":{"prompt":"rain"}}]}"#,
    );
    place.with(&service, RUN).good();
    let manifest: Value = serde_json::from_str(&place.read("test.media/results.json")).unwrap();
    let file = manifest["a"]["result"]["file"].as_str().unwrap();
    place.write(file, "damaged");
    place.with(&service, RUN).bad("need attention");
    assert_eq!(service.count("POST", "/queue/"), 1);
}
#[test]
fn bad_server_checksum_is_never_acknowledged() {
    let place = Place::new("corrupt");
    let service = Service::new(|s, _| {
        if s.path.ends_with("/status") {
            return Ok(answer(200, json!({"status":"COMPLETED"})));
        }
        if s.path.ends_with("/requests/r1") {
            return Ok(answer(
                200,
                json!({"audio":{"url":"files/o1/audio.flac","file_name":"test.flac","file_size":RESULT.len(),"sha256":"0".repeat(64)}}),
            ));
        }
        Err(())
    });
    place.write(
        "test.json",
        r#"{"jobs":[{"id":"a","model":"ntense/sound","input":{"prompt":"rain"}}]}"#,
    );
    place.with(&service, RUN).bad("need attention");
    assert_eq!(service.count("PUT", "/received"), 0);
}

#[test]
fn local_narration_leaves_room_for_a_separate_render_and_resumes() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    let place = Place::new("narration-room");
    let active = AtomicUsize::new(0);
    let service = Service::new(move |s, n| {
        if s.method == "POST" && s.path.contains("/queue/") {
            if active.fetch_add(1, SeqCst) >= 3 {
                return Ok(answer(429, json!({"type":"rate_limited","detail":"All four slots filled"})));
            }
            return Ok(answer(200, json!({"response_url":format!("queue/ntense/media/requests/line{n}")})));
        }
        if s.path.contains("status_ids=") {
            let ids = s.path.split('=').next_back().unwrap();
            let items: Vec<_> = ids.split(',').map(|id| json!({"request_id":id,"status":"COMPLETED"})).collect();
            return Ok(answer(200, json!({"items":items})));
        }
        if s.path.ends_with("/received") {
            active.fetch_sub(1, SeqCst);
        }
        Err(())
    });
    let jobs: Vec<_> = (0..7).map(|n| json!({"id":format!("line{n}"),"model":"ntense/speech/voice-clone","input":{"text":format!("Line {n}")}})).collect();
    place.write("test.json", json!({"poll_seconds":1,"jobs":jobs}).to_string());
    place.with(&service, RUN).good();
    place.with(&service, RUN).good();
    assert_eq!(service.count("POST", "/queue/"), 7);
    assert_eq!(service.count("PUT", "/received"), 7);
}
