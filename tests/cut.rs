//! `eon cut` and the page it runs. The tests that need ffmpeg are skipped without it, except in CI.
mod common;
use common::*;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::fs;

fn ffmpeg(args: &[&str], out: &Path) -> Vec<u8> {
    let done = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(out).output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    done.stdout
}

/// 12 s at 24 frames a second with B-frames, a keyframe every second, and sound.
fn film(place: &Place, name: &str) -> bool {
    if !has_ffmpeg() {
        return false;
    }
    ffmpeg(&["-f", "lavfi", "-i", "testsrc2=size=320x180:rate=24:duration=12", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=12",
        "-c:v", "libx264", "-g", "24", "-keyint_min", "24", "-sc_threshold", "0", "-bf", "2", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"], &place.path(name));
    true
}

/// A checksum for each decoded frame.
fn frames(path: &Path) -> Vec<String> {
    let raw = ffmpeg(&["-i", path.to_str().unwrap(), "-map", "0:v:0", "-fps_mode", "passthrough", "-f", "framemd5"], Path::new("-"));
    String::from_utf8(raw).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect()
}

fn cut(pages: &Pages, args: &[&str]) -> Ran {
    pages.0.eon(&[&["cut", "--no-open"], args].concat())
}

fn mark(url: &str) {
    let info = get(url, "/api/info?tab=t1");
    post(url, "/api/marks", json!({ "version": info["version"], "tab": "t1", "marks": { "cuts": [{ "s": 1, "e": 2 }], "draft": null } }));
}

#[test]
fn a_running_page_is_used_again() {
    let place = Place::new("cut-one");
    if !film(&place, "a.mp4") {
        return;
    }
    fs::copy(place.path("a.mp4"), place.path("b.mp4")).unwrap();
    let pages = Pages(&place);
    cut(&pages, &["a.mp4"]).good();
    let first = pages.running();
    assert_eq!(first.len(), 1);
    let id = get(&first[0], "/api/state")["id"].clone();

    // The same page shows the next video.
    assert!(cut(&pages, &["b.mp4", "--mode", "reencode"]).good().contains("already running"));
    assert_eq!(pages.running(), first);
    let info = get(&first[0], "/api/info?tab=t1");
    assert_eq!((&info["name"], &info["mode"], &get(&first[0], "/api/state")["id"]), (&json!("b.mp4"), &json!("reencode"), &id));

    // Unsaved cuts survive a new tab on the same video, and stop any other change.
    mark(&first[0]);
    cut(&pages, &["b.mp4"]).good();
    assert_eq!(get(&first[0], "/api/info?tab=t2")["marks"]["cuts"][0]["e"], 2);
    cut(&pages, &["a.mp4"]).bad("b.mp4 has cuts that are not saved");
    place.eon(&["web", "stop", "cut"]).bad("unsaved work");
    assert_eq!(pages.running(), first);

    // Only --new makes a second one.
    cut(&pages, &["a.mp4", "--new"]).good();
    assert_eq!(pages.running().len(), 2);
    place.eon(&["web", "stop", "cut", "--force"]).good();
    assert!(pages.running().is_empty());
    assert_eq!(names(&place.path(".eon/web")), ["cut.lock", "cut.log"]);
}

#[test]
fn a_page_moves_only_when_it_must() {
    let place = Place::new("cut-move");
    if !film(&place, "a.mp4") {
        return;
    }
    let pages = Pages(&place);
    cut(&pages, &[]).good();
    let first = pages.running();
    assert_eq!(get(&first[0], "/api/info")["loaded"], false);
    // A free port for the page to move to.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string();
    cut(&pages, &["a.mp4", "--port", &port]).good();
    assert_eq!(pages.running(), [format!("http://127.0.0.1:{port}/")], "the old page is stopped first");
    // The page that is gone leaves a record. It must not be mistaken for a running one.
    let record = place.read(".eon/web/cut.json");
    post(&pages.running()[0], "/api/quit", json!({}));
    std::thread::sleep(std::time::Duration::from_millis(300));
    place.write(".eon/web/cut.json", record);
    assert!(pages.running().is_empty());
    cut(&pages, &["missing.mp4"]).bad("missing.mp4");
    place.write("notes.mp4", "not a video");
    cut(&pages, &["notes.mp4"]).bad("ffprobe failed");
    assert!(pages.running().is_empty());
}

#[test]
fn other_sites_cannot_use_the_page() {
    let place = Place::new("cut-sites");
    if !film(&place, "a.mp4") {
        return;
    }
    let pages = Pages(&place);
    cut(&pages, &["a.mp4"]).good();
    let url = &pages.running()[0];
    for (name, value) in [("origin", "https://evil.example"), ("origin", "null"), ("host", "evil.example")] {
        assert_eq!(ask(url, "/api/quit", &[(name, value)], Some(json!({}))).0, 403, "{name}: {value}");
    }
    assert_eq!(ask(url, "/api/browse", &[("host", "evil.example:8765")], None).0, 403);
    assert_eq!(ask(url, "/api/marks", &[("origin", url.trim_end_matches('/'))], Some(json!({}))).0, 200);
}

#[test]
fn the_page_serves_the_video_and_saves_it() {
    let place = Place::new("cut-save");
    if !film(&place, "it's a film.mp4") {
        return;
    }
    let source = place.path("it's a film.mp4");
    let original = fs::read(&source).unwrap();
    let before = frames(&source);
    let pages = Pages(&place);
    cut(&pages, &["it's a film.mp4"]).good();
    let url = &pages.running()[0];
    assert!(String::from_utf8(ask(url, "/", &[], None).2).unwrap().contains("Cut a video"));

    let part = ask(url, "/video", &[("range", "bytes=10-29")], None);
    assert_eq!((part.0, &part.2[..]), (206, &original[10..30]));
    assert_eq!(part.1["content-range"], format!("bytes 10-29/{}", original.len()));
    assert_eq!(ask(url, "/video", &[("range", "bytes=-5")], None).2, original[original.len() - 5..]);
    assert_eq!(ask(url, "/video", &[("range", "bytes=99999999-")], None).0, 416);
    assert_eq!(ask(url, "/video", &[], None).2, original);
    let picture = ask(url, "/frame?t=3.5&h=60", &[], None).2;
    assert!(picture.starts_with(&[0xff, 0xd8]));
    // The picture is the frame at that time, even when the time is rounded or past the end.
    for (at, frame) in [("0.0417", 1), ("3.4583", 83), ("11.9583", 287), ("99", 287)] {
        let shown = ask(url, &format!("/frame?t={at}&h=180"), &[], None).2;
        let raw = ffmpeg(&["-i", source.to_str().unwrap(), "-vf", &format!("select=eq(n\\,{frame}),scale=-2:180"), "-frames:v", "1", "-q:v", "4", "-f", "image2pipe", "-c:v", "mjpeg"], Path::new("-"));
        assert!(shown == raw, "{at} s is not frame {frame}");
    }
    let wave = get(url, "/wave");
    assert_eq!(wave["rate"], 400.0);
    assert!((4700..4900).contains(&wave["bins"].as_u64().unwrap()));

    // A lossless save under a new name keeps exactly the original frames and leaves the original alone.
    let version = get(url, "/api/info")["version"].clone();
    let cuts = json!([{ "start": 2.2, "end": 4.9 }, { "start": 8, "end": 9 }, { "start": 11.4, "end": 99 }]);
    let save = |more: Value| {
        let mut body = json!({ "version": get(url, "/api/info")["version"], "mode": "copy", "cuts": cuts });
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        post(url, "/api/save", body)
    };
    let saved = save(json!({ "name": "short" })).json();
    assert_eq!(saved["cuts"], json!([[2.0, 5.0], [8.0, 9.0], [11.0, 12.0]]), "{saved}");
    let kept: Vec<_> = before.iter().enumerate().filter(|(i, _)| ![2, 3, 4, 8, 11].contains(&(i / 24))).map(|(_, f)| f.clone()).collect();
    assert_eq!(frames(&place.path("short.mp4")), kept);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(get(url, "/api/info")["name"], "short.mp4", "the page goes on with the new file");
    assert!(place.eon(&["web", "status"]).good().contains("short.mp4, saved"));

    // Cuts marked on an earlier video are never made in this one.
    assert_eq!(save(json!({ "version": version })).0, 400);
    // An existing file is replaced only on purpose.
    assert_eq!(save(json!({ "name": "it's a film.mp4" })).json()["exists"], true);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(save(json!({ "name": "../out" })).0, 400);
    assert_eq!(save(json!({ "cuts": [{ "start": 0, "end": 99 }] })).0, 400);
    // On any frame, over the same file.
    let exact = save(json!({ "mode": "reencode", "cuts": [{ "start": 1.5, "end": 2.25 }] })).json();
    assert_eq!(exact["cuts"], json!([[1.5, 2.25]]));
    assert_eq!(frames(&place.path("short.mp4")).len(), kept.len() - 18);
    let mut left = names(&place.0);
    left.retain(|n| n != ".cache");
    assert_eq!(left, [".eon", "it's a film.mp4", "short.mp4"], "nothing temporary is left");

    let listed = get(url, "/api/browse");
    assert_eq!(listed["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect::<Vec<_>>(), ["it's a film.mp4", "short.mp4"]);
}
