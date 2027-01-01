//! `eon film`: plans, storyboards and mockups. The tests that need ffmpeg are skipped without it, except in CI.
mod common;
use common::*;
use serde_json::{Value, json};
use std::fs;

/// Two clips with a line each, a score, and a sound that plays over both.
fn plan() -> Value {
    let clip = |n: i64, words: &str| json!({
        "id": format!("c{n}"), "scene_id": "store", "frames": 73, "reference_asset_ids": ["face", "room"], "summary": "Nin counts.",
        "shots": [{"id": format!("s{n}"), "end_frame": 73, "kind": "speaker", "focus_character_id": "nin", "visible_character_ids": ["nin"], "camera": "Medium.", "action": "She looks up. The sign reads \"Grain\"."}],
        "dialogue": [{"id": format!("l{n}"), "character_id": "nin", "text": words, "start_frame": 12, "end_frame": 48, "delivery": "Calm."}],
    });
    json!({
        "schema_version": 2, "project_id": "clay", "title": "Clay",
        "assets": [{"id": "face", "type": "image", "filename": "face.png"}, {"id": "room", "type": "image", "filename": "room.png"},
            {"id": "voice", "type": "audio", "filename": "voice.wav"}, {"id": "rain", "type": "audio", "filename": "rain.wav"}],
        "characters": [{"id": "nin", "name": "Nin", "description": "A woman of 40.", "image_asset_ids": ["face"], "voice_asset_id": "voice", "voice_text": "The last train leaves at nine."}],
        "scenes": [{"id": "store", "description": "A store room.", "image_asset_ids": ["room"], "camera_axis": "Bench to window.", "continuity": "Afternoon."}],
        "audio": {"mode": "lines", "language": "EN"},
        "music": {"caption": "Slow harp.", "lyrics": "[Instrumental]"},
        "sound_cues": [{"id": "rain", "kind": "ambience", "asset_id": "rain", "description": "Rain.", "clip_id": "c1", "start_frame": 0, "frames": 100, "loop": true, "placement": "post"}],
        "clips": [clip(1, "Each mark is one sheep."), clip(2, "This one is a goat.")],
    })
}

/// A tone with a little silence around it, 16-bit mono at 24,000 samples a second.
fn tone(seconds: f64, cut_off: bool) -> Vec<u8> {
    let quiet = if cut_off { 0 } else { 4800 };
    let samples: Vec<i16> = (0..quiet).map(|_| 0).chain((0..(seconds * 24000.0) as usize).map(|i| ((i as f64 * 0.12).sin() * 9000.0) as i16)).chain((0..quiet).map(|_| 0)).collect();
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\xc0\x5d\0\0\x80\xbb\0\0\x02\0\x10\0data".to_vec();
    wav.extend((samples.len() as u32 * 2).to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    wav
}

/// A service that records lines and music. The words "cut off" give a bad recording.
fn studio() -> Service {
    let made = std::sync::Mutex::new(vec![]);
    Service::new(move |seen, _| {
        let place = |n: usize| format!("https://elsewhere.invalid/v1/queue/a/b/requests/{n}");
        let nth = || seen.path.rsplit('/').next().unwrap().parse::<usize>().unwrap();
        match seen.method.as_str() {
            "POST" if seen.path.starts_with("/v1/queue/") => {
                let input = seen.json();
                let mut made = made.lock().unwrap();
                made.push(if input["prompt"].is_string() { tone(12.0, false) } else { tone(1.0, input["text"].as_str().unwrap().contains("cut off")) });
                Ok(answer(200, json!({ "request_id": "r", "status": "IN_QUEUE", "response_url": place(made.len() - 1) })))
            }
            "GET" if seen.path.ends_with("/status") => Ok(answer(200, json!({ "status": "COMPLETED" }))),
            "GET" if seen.path.contains("/requests/") => {
                let size = made.lock().unwrap()[nth()].len();
                Ok(answer(200, json!({ "audio": { "url": format!("https://elsewhere.invalid/v1/files/{}", nth()), "file_name": "a.wav", "file_size": size }, "seed": 1 })))
            }
            "GET" if seen.path.starts_with("/v1/files/") => Ok(Some((200, vec![], made.lock().unwrap()[nth()].clone()))),
            _ => Err(()),
        }
    })
}

fn write(place: &Place, plan: &Value) {
    place.write("plan.json", plan.to_string());
}
fn ready(name: &str) -> Place {
    let place = Place::new(name);
    write(&place, &plan());
    place.write("voice.wav", tone(3.0, false));
    place.write("rain.wav", tone(2.0, true));
    place.write("face.png", "a face");
    place
}
const BUILD: [&str; 6] = ["film", "mockup", "plan.json", "--out", "mock", "--no-open"];
fn film(place: &Place) -> Value {
    serde_json::from_str::<Value>(&place.read("mock/mockup.json")).unwrap()["chapters"][0].take()
}
fn asked(service: &Service) -> usize {
    service.count("POST", "/v1/queue/")
}

#[test]
fn a_plan_is_checked_and_every_problem_is_named() {
    let place = Place::new("film-check");
    write(&place, &plan());
    let said = place.eon(&["film", "check", "plan.json"]).good();
    assert!(said.starts_with("The plan is valid: 6.1 s, 2 clips, 2 shots, 2 lines."), "{said}");
    let mut bad = plan();
    bad["clips"][0]["frames"] = 74.into();
    bad["clips"][1]["dialogue"][0]["character_id"] = "bo".into();
    write(&place, &bad);
    let said = String::from_utf8(place.command(&["film", "check", "plan.json"]).output().unwrap().stderr).unwrap();
    assert!(said.contains("The nearest is 73") && said.contains("there is no character called bo"), "{said}");
    bad["clips"][0]["colour"] = "red".into();
    write(&place, &bad);
    place.eon(&["film", "check", "plan.json"]).bad("clips[c1]: there is no field called colour");
    place.eon(&["film", "storyboard", "plan.json", "--out", "board"]).bad("colour");
    assert!(!place.path("board").exists());
}

#[test]
fn a_storyboard_holds_each_clips_prompt() {
    let place = Place::new("film-board");
    write(&place, &plan());
    place.eon(&["film", "storyboard", "plan.json", "--out", "board"]).good();
    let prompt = place.read("board/prompts/c2.txt");
    assert!(prompt.starts_with("subject_definitions:\n") && prompt.contains("<d>[English] This one is a goat.</d>"), "{prompt}");
    assert!(place.read("board/storyboard.md").contains("- voice.wav (voice)"));
}

#[test]
fn fields_come_from_the_rules() {
    let place = Place::new("film-fields");
    let all = place.eon(&["film", "fields"]).good();
    assert!(all.len() < 4500, "{} bytes", all.len());
    assert!(all.contains("\nclips.shots: id*; ") && !all.contains("qwen"));
    assert_eq!(place.eon(&["film", "fields", "music"]).good().lines().count(), 3);
    place.eon(&["film", "fields", "songs"]).bad("choose one of: chapter, ");
}

#[test]
fn a_mockup_makes_only_what_changed() {
    if !has_ffmpeg() {
        return;
    }
    let (place, service) = (ready("film-mockup"), studio());
    let pages = Pages(&place);
    assert_eq!(place.with(&service, &[&BUILD[..], &["--dry-run"]].concat()).good().trim(), "plan.json: 2 lines and the score to make");
    assert_eq!(asked(&service), 0);
    let said = place.with(&service, &BUILD).good();
    assert!(said.contains("- pictures still to make: room") && !said.contains("line"), "{said}");
    assert_eq!(asked(&service), 3);
    let first = film(&place);
    let line = &first["clips"][1]["lines"][0];
    assert_eq!((line["fits"].clone(), line["tries"].clone(), first["score"]["covers"].clone()), (true.into(), 1.into(), true.into()));
    assert!((line["start"].as_f64().unwrap() - 85.0 / 24.0).abs() < 1e-9 && (line["duration"].as_f64().unwrap() - 1.23).abs() < 0.02, "{line}");
    assert_eq!(first["clips"][0]["shots"][0]["text"], json!(["Grain"]));
    assert_eq!(first["planned_images"], json!(["room"]));

    // Nothing to make, even without the service.
    place.eon(&BUILD).good();
    assert_eq!(film(&place), first);

    let mut changed = plan();
    changed["clips"][1]["dialogue"][0]["text"] = "That is cut off".into();
    write(&place, &changed);
    let said = place.with(&service, &BUILD).good();
    assert!(said.contains("- line l2, best of 3 recordings: the end is cut off"), "{said}");
    assert_eq!(asked(&service), 6, "three recordings of the new line");
    let second = film(&place);
    assert_eq!(second["clips"][0]["sha256"], first["clips"][0]["sha256"]);
    assert_ne!(second["clips"][1]["sha256"], first["clips"][1]["sha256"]);

    let kept = fs::read_dir(place.path("mock/media")).unwrap().count();
    let named = second.to_string().split("media/").skip(1).map(|m| m[..20].to_string()).collect::<std::collections::HashSet<_>>().len();
    assert_eq!(kept, named, "media that nothing uses is removed");
    assert_eq!(pages.running().len(), 1);
}

#[test]
fn clips_are_reviewed_on_the_page() {
    if !has_ffmpeg() {
        return;
    }
    let (place, service) = (ready("film-review"), studio());
    let pages = Pages(&place);
    place.with(&service, &BUILD).good();
    let url = pages.running().remove(0);
    let shown = get(&url, "/api/film");
    let clips = &shown["film"]["chapters"][0]["clips"];
    let decide = |clip: usize, sha: &Value, status: &str, note: &str| post(&url, "/api/review", json!({ "project_id": "clay", "clip_id": clips[clip]["id"], "clip_sha256": sha, "status": status, "note": note }));
    assert_eq!(decide(0, &clips[0]["sha256"], "approved", "").0, 200);
    assert_eq!(decide(1, &clips[1]["sha256"], "changes", "Slower, please").0, 200);
    assert_eq!(decide(1, &"old".into(), "approved", "").0, 400);
    assert_eq!(decide(1, &clips[1]["sha256"], "maybe", "").0, 400);
    let said = place.eon(&["film", "review", "mock"]).good();
    assert_eq!(said, "clay: 1 of 2 clips approved\n- change c2: Slower, please\n");

    let mut changed = plan();
    changed["clips"][0]["shots"][0]["action"] = "She stands up.".into();
    write(&place, &changed);
    place.eon(&BUILD).good();
    assert_ne!(get(&url, "/api/news")["version"], shown["version"]);
    let said = place.eon(&["film", "review", "mock"]).good();
    assert_eq!(said, "clay: 0 of 2 clips approved\n- change c2: Slower, please\n- not reviewed: c1\n");

    let sound = ask(&url, &format!("/{}", shown["film"]["chapters"][0]["audio"]["full"].as_str().unwrap()), &[("Range", "bytes=0-3")], None);
    assert_eq!((sound.0, &sound.2[..]), (206, &b"RIFF"[..]));
    for outside in ["/mockup.json", "/media/..%2Fmockup.json", "/media/../mockup.json"] {
        assert_eq!(ask(&url, outside, &[], None).0, 404, "{outside}");
    }
    place.eon(&["film", "show", "."]).bad("holds no mockup");
}

#[test]
fn a_missing_recording_stops_the_mockup() {
    if !has_ffmpeg() {
        return;
    }
    let (place, service) = (ready("film-missing"), studio());
    fs::remove_file(place.path("rain.wav")).unwrap();
    place.with(&service, &BUILD).bad("rain.wav is missing");
    assert_eq!(asked(&service), 0);
}

/// A service that also makes clips: a test picture with a tone, as long as asked for.
fn stage() -> Service {
    let made = std::sync::Mutex::new(vec![]);
    let folder = Place::new("film-stage");
    Service::new(move |seen, _| {
        let nth = || seen.path.rsplit('/').next().unwrap().parse::<usize>().unwrap();
        match seen.method.as_str() {
            "POST" if seen.path == "/v1/queue/ntense/video" => {
                let input = seen.json();
                let (w, h, d) = (&input["width"], &input["height"], input["duration"].as_f64().unwrap());
                let mut made = made.lock().unwrap();
                let file = folder.path(&format!("{}.mp4", made.len()));
                let done = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", &format!("testsrc=s={w}x{h}:r=24"), "-f", "lavfi", "-i", "sine=f=330:r=48000"])
                    .args(["-frames:v", &format!("{:.0}", d * 24.0), "-t", &format!("{}", d + 0.02), "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac"]).arg(&file).status().unwrap();
                assert!(done.success());
                made.push(fs::read(file).unwrap());
                Ok(answer(200, json!({ "request_id": "r", "status": "IN_QUEUE", "response_url": format!("https://elsewhere.invalid/v1/queue/a/b/requests/{}", made.len() - 1) })))
            }
            "GET" if seen.path.ends_with("/status") => Ok(answer(200, json!({ "status": "COMPLETED" }))),
            "GET" if seen.path.contains("/requests/") => {
                let size = made.lock().unwrap()[nth()].len();
                Ok(answer(200, json!({ "video": { "url": format!("https://elsewhere.invalid/v1/files/{}", nth()), "file_name": "v.mp4", "file_size": size }, "seed": 1 })))
            }
            "GET" if seen.path.starts_with("/v1/files/") => Ok(Some((200, vec![], made.lock().unwrap()[nth()].clone()))),
            _ => Err(()),
        }
    })
}
/// The same film in draft size, with real pictures.
fn drafted(name: &str) -> Place {
    let place = ready(name);
    let picture = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"]).output().unwrap().stdout;
    place.write("face.png", &picture);
    place.write("room.png", &picture);
    write(&place, &small());
    place
}
fn small() -> Value {
    let mut plan = plan();
    plan["render"] = json!({ "profile": "draft" });
    plan
}
fn probe(place: &Place, file: &str, what: &str) -> String {
    let out = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", what, "-of", "csv=p=0"]).arg(place.path(file)).output().unwrap();
    assert!(out.status.success(), "ffprobe failed");
    // ffprobe on Windows separates its CSV records with CRLF.
    String::from_utf8(out.stdout).unwrap().trim().replace("\r\n", "\n")
}

/// What the user does when they press Approve on a clip.
fn approve(place: &Place, pages: &Pages, clip: usize) {
    let clip = &film(place)["clips"][clip];
    let decision = json!({ "project_id": "clay", "clip_id": clip["id"], "clip_sha256": clip["sha256"], "status": "approved", "note": "" });
    assert_eq!(post(&pages.running()[0], "/api/review", decision).0, 200);
}

#[test]
fn clips_are_made_once_and_joined() {
    if !has_ffmpeg() {
        return;
    }
    let (place, sounds, clips) = (drafted("film-render"), studio(), stage());
    let pages = Pages(&place);
    let render = |more: &[&str]| place.with(&clips, &[&["film", "render", "plan.json"], more].concat());
    render(&[]).bad("2 lines and the score to make first");
    place.with(&sounds, &BUILD).good();
    let said = render(&["--dry-run", "--mockup", "mock"]).good();
    assert_eq!(said, "0 of 2 clips approved in the mockup\n2 of 2 clips to make, 6.1 s of video\n- c1: new.\n- c2: new.\n");
    render(&[]).bad("the user has not approved a mockup");
    render(&["--mockup", "mock"]).bad("the user has not approved c1, c2");
    approve(&place, &pages, 1);
    render(&["--mockup", "mock"]).bad("the user has not approved c1. Open");
    assert_eq!(clips.count("POST", "/v1/queue/"), 0, "nothing is asked for without approval");
    let said = render(&["--mockup", "mock", "--only", "c2"]).good();
    assert!(said.contains("\nc2: made") && !said.contains("\n- "), "{said}");
    approve(&place, &pages, 0);
    render(&["--mockup", "mock"]).good();
    let asked = clips.all("POST", "/v1/queue/ntense/video");
    assert_eq!(asked.len(), 2);
    let first = asked[0].json();
    assert_eq!((first["width"].clone(), first["image_urls"].as_array().unwrap().len(), first["audio_urls"].as_array().unwrap().len()), (608.into(), 2, 1));
    assert!(first["readable_text"].is_null() && first["duration"].as_f64().unwrap() * 24.0 - 73.0 < 1e-9);

    // The last clip's words change. Only that clip is made again, on a new seed.
    let mut plan = small();
    plan["clips"][1]["summary"] = "Nin counts goats.".into();
    write(&place, &plan);
    render(&["--dry-run", "--mockup", "mock"]).bad("the plan changed after the mockup was made (c2)");
    let said = render(&["--dry-run"]).good();
    assert_eq!(said, "1 of 2 clips to make, 3.0 s of video\n- c2: changed since its last take: its description (1 take before).\n");
    place.eon(&["film", "assemble", "plan.json", "--out", "film.mp4"]).bad("not made as the plan is now: c2");
    render(&["--mockup", "mock", "--no-mockup"]).bad("cannot be used with");
    render(&["--no-mockup"]).good();
    let again = clips.all("POST", "/v1/queue/ntense/video");
    assert!(again.len() == 3 && again[2].json()["seed"] != again[0].json()["seed"]);
    let takes = place.eon(&["film", "takes", "plan.json"]).good();
    assert!(takes.contains("- take 2: made") && takes.contains(", changed its description"), "{takes}");

    // Joined exactly, though each clip's own sound is a little longer than its picture.
    place.eon(&["film", "assemble", "plan.json", "--out", "film.mp4"]).good();
    assert_eq!(probe(&place, "film.mp4", "stream=codec_type,width,height,nb_frames"), "video,608,352,146\naudio,287");
    assert_eq!(names(&place.0).iter().filter(|n| n.contains("eon-parts")).count(), 0);

    // An earlier take, or any other video, can stand in for a clip.
    let old = takes.lines().find(|l| l.contains("take 1") && l.contains("c2-")).unwrap().split([' ', ',']).nth(3).unwrap().to_string();
    plan["clips"][1]["video"] = old.replace('\\', "/").into();
    plan["clips"][0]["video"] = "card.mp4".into();
    let card = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=blue:s=300x300:r=30", "-t", "4", "-pix_fmt", "yuv420p"]).arg(place.path("card.mp4")).status().unwrap();
    assert!(card.success());
    write(&place, &plan);
    render(&[]).good();
    assert_eq!(clips.count("POST", "/v1/queue/ntense/video"), 3);
    plan["project_id"] = "clay-2".into();
    plan["chapter"] = json!({ "series_id": "clay", "index": 2, "title": "Two; more" });
    place.write("two.json", plan.to_string());
    place.eon(&["film", "assemble", "plan.json", "two.json", "--out", "film.mp4"]).good();
    assert_eq!(probe(&place, "film.mp4", "stream=nb_frames").lines().next(), Some("292"));
    assert_eq!(probe(&place, "film.mp4", "chapter=start_time:chapter_tags=title"), "0.000000,Clay\n6.083000,Two; more");
}

#[test]
fn a_film_is_inspected_and_finished() {
    if !has_ffmpeg() {
        return;
    }
    let (place, sounds, clips) = (drafted("film-finish"), studio(), stage());
    let _pages = Pages(&place);
    place.with(&sounds, &BUILD).good();
    place.with(&clips, &["film", "render", "plan.json", "--no-mockup"]).good();
    let said = place.eon(&["film", "inspect", "plan.json", "--out", "sheets"]).good();
    assert!(said.contains("- should read: Grain") && !said.contains("hiss") && !said.contains("silent"), "{said}");
    assert_eq!(names(&place.path("sheets")), ["c1.jpg", "c2.jpg"]);
    assert_eq!(probe(&place, "sheets/c2.jpg", "stream=width,height"), "1566,690");
    place.eon(&["film", "assemble", "plan.json", "--out", "film.mp4"]).good();
    place.eon(&["media", "frames", "film.mp4", "--out", "look.png", "--count", "4", "--width", "100", "--from", "1", "--to", "2"]).good();
    assert_eq!(probe(&place, "look.png", "stream=width,height"), "430,70");

    // Captions, a cut, a line on black, and a card to end on.
    let card = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=blue:s=300x200:r=30", "-f", "lavfi", "-i", "sine=f=500:r=44100", "-t", "2", "-pix_fmt", "yuv420p"]).arg(place.path("card.mp4")).status().unwrap();
    assert!(card.success());
    let done = place.eon(&["film", "finish", "film.mp4", "--plan", "plan.json", "--out", "final/clay.mp4", "--cut", "0-0.25", "--end-line", "Next: Goats", "--end-seconds", "1", "--end-card", "card.mp4", "--preview"]).good();
    // 146 frames less 6, one second of black, and two seconds that cross over 0.4.
    assert_eq!(probe(&place, "final/clay.mp4", "stream=codec_type,width,height,nb_frames").lines().next(), Some("video,1920,1080,203"), "{done}");
    assert!(done.contains("8.4 s, 1920 × 1080") && done.contains("captions keep the plan's times"), "{done}");
    let srt = place.read("final/clay.srt");
    assert!(srt.starts_with("1\n00:00:00,250 --> 00:00:01,") && srt.contains("\nEach mark is one sheep.\n"), "{srt}");
    let cards: Value = serde_json::from_str(&place.read("final/clay.captions.json")).unwrap();
    assert_eq!((cards[0]["start"].clone(), cards[1]["text"].clone()), (0.5.into(), "This one is a goat.".into()));
    assert!(names(&place.path("final")).contains(&"clay.captions.jpg".to_string()) && !names(&place.path("final")).iter().any(|n| n.contains("parts")));

    // Edited captions are used as they are.
    place.write("mine.json", json!([{ "text": "Hello.", "start": 1, "end": 2, "place": "top" }]).to_string());
    place.eon(&["film", "finish", "film.mp4", "--captions-file", "mine.json", "--captions", "file", "--out", "final/plain.mp4"]).good();
    assert_eq!(place.read("final/plain.srt"), "1\n00:00:01,000 --> 00:00:02,000\nHello.\n\n");
    place.eon(&["film", "finish", "film.mp4", "--out", "final/plain.mp4"]).bad("name the film's --plan");
    if std::env::var_os("EON_KEEP").is_some() {
        fs::create_dir_all(std::env::var_os("EON_KEEP").unwrap()).unwrap();
        for file in ["sheets/c2.jpg", "final/clay.captions.jpg", "final/clay.mp4", "look.png"] {
            fs::copy(place.path(file), std::path::Path::new(&std::env::var_os("EON_KEEP").unwrap()).join(file.replace('/', "-"))).unwrap();
        }
    }
}
