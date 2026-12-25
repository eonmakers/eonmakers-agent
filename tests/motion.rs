//! `eon motion`: plans, sound, pictures of pages and videos. What needs ffmpeg or a browser is skipped without it, except in CI.
mod common;
use common::*;
use serde_json::{Value, json};
use std::process::Command;

/// A tone between two short silences, 16-bit mono at 48,000 samples a second.
fn tone(seconds: f64) -> Vec<u8> {
    let quiet = std::iter::repeat_n(0i16, 9600);
    let samples: Vec<i16> = quiet.clone().chain((0..(seconds * 48000.0) as usize).map(|i| ((i as f64 * 0.06).sin() * 9000.0) as i16)).chain(quiet).collect();
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0data".to_vec();
    wav.extend((samples.len() as u32 * 2).to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    wav
}
/// A service whose every answer is one tone, long for a song.
fn studio() -> Service {
    Service::new(|seen, _| {
        let place = |kind: &str| format!("https://elsewhere.invalid/v1/queue/a/b/requests/{kind}");
        let sound = |path: &str| tone(if path.ends_with("song") { 12.0 } else { 1.5 });
        match seen.method.as_str() {
            "POST" if seen.path.starts_with("/v1/queue/") => Ok(answer(200, json!({ "request_id": "r", "status": "IN_QUEUE", "response_url": place(if seen.path.ends_with("music") { "song" } else { "line" }) }))),
            "GET" if seen.path.ends_with("/status") => Ok(answer(200, json!({ "status": "COMPLETED" }))),
            "GET" if seen.path.contains("/requests/") => {
                let kind = seen.path.rsplit('/').next().unwrap();
                Ok(answer(200, json!({ "audio": { "url": format!("https://elsewhere.invalid/v1/files/{kind}"), "file_name": "a.wav", "file_size": sound(kind).len() }, "seed": 1 })))
            }
            "GET" if seen.path.starts_with("/v1/files/") => Ok(Some((200, vec![], sound(&seen.path)))),
            _ => Err(()),
        }
    })
}
fn plan() -> Value {
    json!({
        "title": "Two servers", "language": "EN", "width": 640, "height": 360, "music": {"style": "acoustic"},
        "speakers": [{"id": "host", "voice": "voice.wav", "voice_text": "Good morning."}],
        "scenes": [
            {"id": "a", "title": "One", "purpose": "One box.", "tail": 0.2, "lines": [{"id": "a1", "speaker": "host", "text": "One server is too few."}], "sfx": [{"sound": "pop", "line": "a1", "phrase": "too few"}]},
            {"id": "b", "title": "Two", "purpose": "Two boxes.", "seconds": 1.5, "sfx": [{"sound": "whoosh", "at": 0}]}
        ],
    })
}
fn write(place: &Place, plan: &Value) {
    place.write("plan.json", plan.to_string());
}
fn change(change: impl Fn(&mut Value)) -> Value {
    let mut plan = plan();
    change(&mut plan);
    plan
}
const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><style>body{margin:0;background:#103;color:#fff;font:60px sans-serif}div{position:absolute;left:0;top:40px;width:200px;height:200px;background:#e33}</style>
<div id="box"></div><p style="position:absolute;left:60px;top:240px;margin:0">Hello</p>
<script>window.renderFrame = t => { document.getElementById('box').style.left = t * 100 + 'px'; };</script>"#;

fn has_browser(place: &Place) -> bool {
    place.write("probe.html", "<p>hello");
    let ran = place.eon(&["motion", "page", "probe.html", "--out", "probe.png"]);
    if !ran.ok {
        assert!(std::env::var_os("CI").is_none() && ran.err.contains("Chrome"), "{}", ran.err);
        eprintln!("skipped: no browser");
    }
    ran.ok
}

#[test]
fn a_new_folder_holds_a_plan_that_is_good() {
    let place = Place::new("motion-new");
    for kind in [&["motion", "new", "one"][..], &["motion", "new", "two", "--board"]] {
        place.eon(kind).good();
        let said = place.eon(&["motion", "check", &format!("{}/plan.json", kind[2])]).good();
        assert!(said.lines().count() == 2 && said.ends_with("still to make: voice.wav\n"), "{said}");
        place.eon(kind).bad("already exists");
    }
    assert!(place.path("one/scene.html").is_file() && !place.path("two/scene.html").exists());
    place.eon(&["motion", "fields", "scenes.sfx"]).good();
}

#[test]
fn mistakes_in_a_plan_are_named() {
    let place = Place::new("motion-check");
    let board = |visual: Value| change(|p| {
        p["width"] = 1920.into();
        p["height"] = 1080.into();
        for s in p["scenes"].as_array_mut().unwrap() {
            s["template"] = "concept_grid".into();
            s["lines"] = json!([{"id": format!("{}1", s["id"].as_str().unwrap()), "speaker": "host", "text": "One server is too few."}]);
            s["visual"] = visual.clone();
        }
    });
    for (plan, expected) in [
        (change(|p| p["scenes"][0]["lines"][0]["speaker"] = "guest".into()), "line a1: there is no speaker guest"),
        (change(|p| p["scenes"][0]["sfx"][0]["phrase"] = "too many".into()), "line a1 does not say \"too many\""),
        (change(|p| p["scenes"][0]["sfx"][0]["sound"] = "bang".into()), "must be one of whoosh"),
        (change(|p| { p["scenes"][1].as_object_mut().unwrap().remove("seconds"); }), "nobody speaks, so give it seconds"),
        (change(|p| p["speakers"][0]["voice"] = "../voice.wav".into()), "a path inside the plan's folder"),
        (change(|p| p["sfx"] = json!({"mode": "none"})), "sfx.mode is none"),
        (change(|p| p["song"] = json!({"file": "song.mp3"})), "no speakers, lines or music"),
        (change(|p| p["scenes"][0]["visual"] = json!({})), "for whiteboard scenes"),
        (board(json!({"cards": [{"title": "One"}]})), "concept_grid needs visual.cards, two to six"),
        (board(json!({"cards": [{"title": "One", "line_id": "z9"}, {"title": "Two"}]})), "there is no line in this scene called z9"),
    ] {
        write(&place, &plan);
        place.eon(&["motion", "check", "plan.json"]).bad(expected);
    }
    write(&place, &board(json!({"cards": [{"title": "One"}, {"title": "Two"}]})));
    place.eon(&["motion", "check", "plan.json"]).good();
}

#[test]
fn the_voice_decides_the_time_and_only_changes_are_made_again() {
    if !has_ffmpeg() {
        return;
    }
    let (place, service) = (Place::new("motion-sound"), studio());
    write(&place, &plan());
    let sound = ["motion", "sound", "plan.json"];
    place.with(&service, &sound).bad("voice.wav");
    place.write("voice.wav", tone(3.0));
    let said = place.with(&service, &sound).good();
    assert!(said.contains("LUFS"), "{said}");
    let asked = service.all("POST", "/v1/queue/");
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].json()["language"].clone(), asked[0].json()["reference_text"].clone()), ("English".into(), "Good morning.".into()));
    let times: Value = serde_json::from_str(&place.read("made/timeline.json")).unwrap();
    let at = |scene: usize, what: &str| times["scenes"][scene][what].as_f64().unwrap();
    let line = &times["scenes"][0]["lines"][0];
    assert_eq!(line["start"], 0.6);
    assert!((line["end"].as_f64().unwrap() - 2.2).abs() < 0.15, "{line}");
    assert!((at(1, "end") - at(1, "start") - 1.5).abs() < 0.05 && at(0, "end") == at(1, "start"));

    // Nothing is recorded again for another effect, and the pictures wait for the new sound.
    write(&place, &change(|p| p["scenes"][1]["sfx"][0]["sound"] = "thud".into()));
    place.write("scene.html", PAGE);
    place.eon(&["motion", "stills", "plan.json"]).bad("Run eon motion sound again");
    place.with(&service, &sound).good();
    assert_eq!(service.count("POST", "/v1/queue/"), 1);
}

#[test]
fn a_song_carries_its_scenes() {
    if !has_ffmpeg() {
        return;
    }
    let (place, service) = (Place::new("motion-song"), studio());
    write(&place, &json!({
        "title": "Song", "language": "EN", "song": {"caption": "A bright tune.", "lyrics": "[Verse]\nOne\nTwo", "seconds": 12},
        "scenes": [{"id": "a", "title": "A", "purpose": "A", "weight": 2, "lyrics": ["One", "Two"]}, {"id": "b", "title": "B", "purpose": "B", "sfx": [{"sound": "ding", "at": 0.5}]}],
    }));
    place.with(&service, &["motion", "sound", "plan.json"]).good();
    let times: Value = serde_json::from_str(&place.read("made/timeline.json")).unwrap();
    let (a, b) = (&times["scenes"][0], &times["scenes"][1]);
    assert!((a["end"].as_f64().unwrap() / b["end"].as_f64().unwrap() - 2.0 / 3.0).abs() < 0.01);
    assert_eq!(a["lines"][1]["id"], "a-lyric-1");
}

#[test]
fn a_page_becomes_stills_and_a_video() {
    let place = Place::new("motion-render");
    if !has_ffmpeg() || !has_browser(&place) {
        return;
    }
    let service = studio();
    place.write("voice.wav", tone(3.0));
    place.write("scene.html", PAGE);
    write(&place, &plan());
    place.with(&service, &["motion", "sound", "plan.json"]).good();
    let said = place.eon(&["motion", "stills", "plan.json", "--at", "0.5,2"]).good();
    assert!(place.path("stills.jpg").is_file() && said.contains("of the stage"), "{said}");
    let said = place.eon(&["motion", "render", "plan.json", "--out", "out/final.mp4", "--max-size", "3"]).good();
    assert!(said.contains("640 × 360") && !said.contains("were planned") && !said.contains("silence"), "{said}");
    assert!(place.read("out/final.vtt").contains("00:00:00.600 --> ") && place.path("out/final.jpg").is_file());

    // The red box is where the time puts it, one second in.
    let raw = Command::new("ffmpeg").args(["-v", "error", "-ss", "1", "-i"]).arg(place.path("out/final.mp4")).args(["-frames:v", "1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]).output().unwrap().stdout;
    let red = |x: usize| raw[(100 * 640 + x) * 3] > 150;
    assert!(!red(90) && red(110) && red(290) && !red(310));

    // A page with a mistake stops the video.
    place.write("scene.html", "<script>window.renderFrame = () => { MOTION_TIME.phrase('a1', 'nothing like it'); };</script>");
    place.eon(&["motion", "render", "plan.json", "--out", "bad.mp4"]).bad("nothing like it");
    assert!(!place.path("bad.mp4").exists());
}

#[test]
fn a_lesson_has_music_by_act_clips_that_speak_and_scenes_drawn_alone() {
    let place = Place::new("motion-lesson");
    if !has_ffmpeg() || !has_browser(&place) {
        return;
    }
    let service = studio();
    place.write("voice.wav", tone(3.0));
    place.write("scene.html", PAGE);
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=green:s=320x180:r=24:d=2", "-f", "lavfi", "-i", "sine=f=300:d=2", "-pix_fmt", "yuv420p"]).arg(place.path("talk.mp4")).status().unwrap();
    assert!(made.success());
    let lesson = |to: &str| change(|p| {
        p["music"] = json!({"parts": [{"from": "a", "to": "a", "style": "lofi"}, {"from": "b", "to": to, "file": "voice.wav", "loop": true}]});
        p["ambience"] = json!([{"file": "voice.wav", "from": "a", "to": "b", "loop": true}]);
        p["scenes"][1]["seconds"] = 2.5.into();
        p["scenes"][1]["clips"] = json!([{"file": "talk.mp4", "duration": 1.5, "in": 0.25, "start": 0.5, "purpose": "A guest.", "sound": "voice", "said": [{"text": "I sank.", "start": 0.5, "end": 1.0}]}]);
    });
    write(&place, &lesson("z"));
    place.eon(&["motion", "check", "plan.json"]).bad("music from b to z: name two scenes, in order");
    write(&place, &lesson("b"));
    place.with(&service, &["motion", "sound", "plan.json"]).good();
    let said = place.eon(&["motion", "when", "plan.json", "a1", "too few"]).good();
    assert!(said.contains("into scene a"), "{said}");
    let draw = |only: &[&str]| place.eon(&[&["motion", "render", "plan.json", "--out", "final.mp4"], only].concat());
    draw(&["--only", "b"]).bad("scene a has not been drawn");
    let said = draw(&[]).good();
    assert!(!said.contains("were planned"), "{said}");
    let times: Value = serde_json::from_str(&place.read("made/timeline.json")).unwrap();
    let start = times["scenes"][1]["start"].as_f64().unwrap() + 0.75;
    assert!(place.read("final.vtt").contains(&format!("00:00:{start:06.3} --> ")) && place.read("final.vtt").contains("I sank."), "{}", place.read("final.vtt"));

    // Only the second scene is drawn again: the first keeps its file.
    let old = std::fs::metadata(place.path("made/scenes/a.mp4")).unwrap().modified().unwrap();
    let said = draw(&["--only", "b"]).good();
    assert!(!said.contains("were planned"), "{said}");
    assert_eq!(std::fs::metadata(place.path("made/scenes/a.mp4")).unwrap().modified().unwrap(), old);
}

/// Browsers refuse modules, and files that a page fetches, on a page opened from the disk. three.js needs both.
#[test]
fn a_page_with_modules_is_drawn() {
    let place = Place::new("modules");
    if !has_browser(&place) {
        return;
    }
    place.write("kit/colour.js", "export const colour = '#ff0000';");
    place.write("shape.txt", "100%");
    place.write("a page.html", r#"<style>html,body{margin:0;height:100%}</style><div id="d" style="height:100%"></div><script type="module">
        import { colour } from "./kit/colour.js";
        window.sceneReady = fetch("shape.txt").then(r => r.text()).then(w => { d.style.width = w; d.style.background = colour; });
        window.renderFrame = () => window.sceneReady;</script>"#);
    place.eon(&["motion", "page", "a page.html", "--width", "64", "--height", "64", "--out", "red.png"]).good();
    // A plain red picture is far smaller than anything drawn on it, so look at the points themselves.
    if has_ffmpeg() {
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(place.path("red.png")).args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap().stdout;
        assert!(raw.len() == 64 * 64 * 3 && raw.chunks(3).all(|p| p == [255, 0, 0]), "{:?}", &raw[..3]);
    }
    place.write("a page.html", r#"<script type="module" src="./gone.js"></script>"#);
    place.eon(&["motion", "page", "a page.html", "--out", "gone.png"]).bad("gone.js");
}
