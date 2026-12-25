//! `eon model`, and a voice with a feeling.
mod common;
use common::*;
use serde_json::{Value, json};
use std::fs;
use std::process::Command;

/// The example in the guide, as an agent would copy it.
fn example(place: &Place) -> Value {
    let text = place.eon(&["guide", "model"]).good();
    serde_json::from_str(text.split("```json\n").nth(1).unwrap().split("```").next().unwrap()).unwrap()
}
fn put(place: &Place, name: &str, model: &Value) {
    place.write(name, model.to_string());
}
/// The description inside a .glb file.
fn inside(bytes: &[u8]) -> Value {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!((&bytes[..4], word(4), word(8), &bytes[16..20]), (&b"glTF"[..], 2, bytes.len(), &b"JSON"[..]));
    let head: Value = serde_json::from_slice(&bytes[20..20 + word(12)]).unwrap();
    assert_eq!(head["buffers"][0]["byteLength"], word(20 + word(12)));
    head
}

#[test]
fn the_example_becomes_a_model_file() {
    let place = Place::new("model-build");
    put(&place, "tower.json", &example(&place));
    let said = place.eon(&["model", "build", "tower.json", "--out", "tower.glb"]).good();
    assert!(said.contains("10.00 high") && said.contains("6 pieces"), "{said}");
    if has_ffmpeg() {
        place.eon(&["model", "build", "tower.json", "--out", "tower.glb", "--picture", "sides.jpg"]).good();
        assert!(fs::metadata(place.path("sides.jpg")).unwrap().len() > 5000);
    }
    let head = inside(&fs::read(place.path("tower.glb")).unwrap());
    let nodes = head["nodes"].as_array().unwrap();
    let find = |name: &str| nodes.iter().position(|n| n["name"] == name).unwrap();
    // Four windows on the body, all drawn from one shape.
    assert_eq!(nodes[find("body")]["children"].as_array().unwrap().len(), 4);
    assert_eq!(nodes[find("window")]["mesh"], nodes[find("window.4")]["mesh"]);
    assert_eq!(head["meshes"].as_array().unwrap().len(), 3);
    assert_eq!(head["materials"][2]["alphaMode"], "BLEND");
    assert!(nodes[find("camera")]["camera"] == 0);
    // The second window faces +X, a quarter turn from the first.
    let at: Vec<f64> = nodes[find("window.2")]["matrix"].as_array().unwrap()[12..15].iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((at[0].abs() - 1.75).abs() < 1e-6 && at[2].abs() < 1e-6, "{at:?}");
    // A model file that is already there is kept when the new one is wrong.
    place.write("bad.json", "{");
    place.eon(&["model", "build", "bad.json", "--out", "tower.glb"]).bad("bad.json");
    inside(&fs::read(place.path("tower.glb")).unwrap());
}

#[test]
fn a_model_is_measured_and_laid_over_the_video() {
    if !has_ffmpeg() {
        return;
    }
    let place = Place::new("model-measure");
    let made = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=c=gray:s=640x360:r=24:d=4", "-pix_fmt", "yuv420p"]).arg(place.path("tower.mp4")).output().unwrap();
    assert!(made.status.success());
    let mut model = example(&place);
    put(&place, "tower.json", &model);
    let said = place.eon(&["model", "measure", "tower.json"]).good();
    // The marks were made from a tower with its tip at 10.4. The example guesses 10.
    let tip = said.lines().find(|l| l.contains("\"tip\"")).unwrap();
    let place_of: Vec<f64> = serde_json::from_str(&tip[tip.find('[').unwrap()..=tip.find(']').unwrap()]).unwrap();
    assert!((place_of[1] - 10.4).abs() < 0.3, "{said}");
    assert!(!said.contains("\"base-l\"") && !said.contains("read again"), "known points are not listed: {said}");
    place.eon(&["model", "check", "tower.json", "--out", "both.jpg"]).good();
    place.eon(&["model", "check", "tower.json", "--out", "one.jpg", "--view", "2"]).good();
    assert!(fs::metadata(place.path("both.jpg")).unwrap().len() > fs::metadata(place.path("one.jpg")).unwrap().len());
    place.eon(&["model", "check", "tower.json", "--out", "x.jpg", "--view", "3"]).bad("there is no view 3");

    // A mark that was read badly is named.
    model["views"].as_array_mut().unwrap().push(json!({ "at": 3.5, "marks": {"base-l": [47, 88], "base-r": [60, 79], "base-back": [52, 65], "top-l": [47, 36], "top-r": [59, 31], "tip": [50, 11]} }));
    model["views"][0]["marks"]["top-r"] = json!([20, 60]);
    put(&place, "wrong.json", &model);
    let said = place.eon(&["model", "measure", "wrong.json"]).good();
    assert!(said.lines().any(|l| l.starts_with("read again: top-r in view 1")), "{said}");

    // Chosen times, with lines to read places from.
    for (name, more) in [("plain.jpg", None), ("grid.jpg", Some("--grid"))] {
        place.eon(&["media", "frames", "tower.mp4", "--at", "0.5,3", "--out", name].into_iter().chain(more).collect::<Vec<_>>()).good();
    }
    assert!(fs::metadata(place.path("grid.jpg")).unwrap().len() > fs::metadata(place.path("plain.jpg")).unwrap().len());
}

#[test]
fn mistakes_in_a_model_are_explained() {
    let place = Place::new("model-wrong");
    let good = example(&place);
    for (change, expected) in [
        (("/parts/0/shape", json!("cube")), "body: shape is one of box, cylinder"),
        (("/parts/0/material", json!("wood")), "body: there is no material called wood"),
        (("/parts/1/on", json!("wall")), "window is on wall, which is not a part"),
        (("/parts/0/on", json!("window")), "which is not a part, or is itself on this one"),
        (("/parts/1/repeat/count", json!(1)), "window: repeat needs a count"),
        (("/parts/1/id", json!("body")), "two parts are called body"),
        (("/materials/stone/colour", json!("grey")), "stone: write the colour as"),
        (("/known/0", json!("corner")), "there is no point called corner"),
        (("/views/0/marks", json!({ "tip": [1, 1] })), "view 1 needs four marks or more"),
        (("/views/0/marks/tap", json!([1, 1])), "view 1: there is no point called tap"),
        (("/parts/0/sise", json!([1, 1, 1])), "body: a box has no \"sise\""),
        (("/vidio", json!("a.mp4")), "vidio"),
    ] {
        let mut model = good.clone();
        let (path, name) = change.0.rsplit_once('/').unwrap();
        match model.pointer_mut(path).unwrap() {
            Value::Array(list) => list[name.parse::<usize>().unwrap()] = change.1,
            other => other[name] = change.1,
        }
        put(&place, "m.json", &model);
        place.eon(&["model", "build", "m.json", "--out", "m.glb"]).bad(expected);
        assert!(!place.path("m.glb").exists());
    }
    put(&place, "m.json", &good);
    place.eon(&["model", "build", "m.json", "--out", "m.obj"]).bad("ends in .glb");
}

#[test]
fn a_voice_can_follow_a_feeling() {
    let place = Place::new("feeling");
    place.write("v.flac", "voice");
    place.write("f.flac", "feeling");
    let speech = ["media", "speech", "--text", "Hello.", "--voice", "v.flac", "--feeling", "f.flac", "--out", "s", "--dry-run"];
    let said = place.eon(&speech).good();
    assert!(said.contains("indexteam/indextts-2.5") && said.contains("emotion_audio_url"), "{said}");
    place.eon(&[&speech[..], &["--voice-text", "Hi"]].concat()).bad("cannot be used with");
}

/// Whether Godot or Blender is on this computer. Tests have an empty home folder, so only the user's own is found.
fn has(tool: &str) -> bool {
    let here = !Place::new(tool).eon(&["setup"]).good().lines().any(|l| l.to_lowercase().starts_with(tool) && l.contains(": not "));
    if !here { eprintln!("skipped: no {tool}"); }
    here
}

#[test]
fn the_scripts_in_the_guides_make_models() {
    for (tool, ending, fence) in [("godot", "gd", "```gdscript\n"), ("blender", "py", "```python\n")] {
        let place = Place::new(&format!("script-{tool}"));
        let (name, bad) = (format!("shed.{ending}"), format!("bad.{ending}"));
        let text = place.eon(&["guide", &format!("model-{tool}")]).good();
        let script = text.split(fence).nth(1).unwrap().split("```").next().unwrap().to_string();
        place.write(&name, &script);
        if !has(tool) {
            continue;
        }
        let said = place.eon(&["model", "run", &name, "--out", "shed.glb"]).good();
        assert!(said.contains("3.40 wide, 2.80 high") && said.contains("from 0.00 up") && !said.contains("inside out"), "{said}");
        let made = fs::read(place.path("shed.glb")).unwrap();
        let head = inside(&made);
        let nodes = head["nodes"].as_array().unwrap();
        let find = |name: &str| nodes.iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("{tool}: no {name}"));
        // The door turns about its hinge, and the front of the shed looks towards +Z.
        assert!(find("door")["children"].as_array().unwrap().iter().any(|c| nodes[c.as_u64().unwrap() as usize]["name"] == "door-panel"));
        assert!((find("door")["translation"][0].as_f64().unwrap() - 0.3).abs() < 1e-5);
        assert!((find("post-0")["translation"][2].as_f64().unwrap() - 1.0).abs() < 1e-5);
        assert!(find("wall")["mesh"].is_u64());

        // A mistake is named with its line, and the last good model stays.
        let line = script.lines().position(|l| l.contains("---- the model")).unwrap() + 3;
        let broken: Vec<_> = script.lines().enumerate().map(|(i, l)| if i + 1 == line { format!("{}x = nothing_here", l.chars().take_while(|c| c.is_whitespace()).collect::<String>()) } else { l.into() }).collect();
        place.write(&bad, broken.join("\n"));
        let ran = || place.eon(&["model", "run", &bad, "--out", "shed.glb"]);
        ran().bad("nothing_here");
        ran().bad(&format!("line {line}"));
        assert_eq!(fs::read(place.path("shed.glb")).unwrap(), made);
    }
}

#[test]
fn a_model_file_is_looked_at() {
    let place = Place::new("model-look");
    put(&place, "tower.json", &example(&place));
    let built = place.eon(&["model", "build", "tower.json", "--out", "tower.glb"]).good();
    let seen = place.eon(&["model", "look", "tower.glb"]).good();
    // Reading it back gives the same size and pieces.
    assert_eq!(built.lines().next(), seen.lines().next());
    assert!(seen.contains("parts: body, window") && !seen.contains("inside out"), "{seen}");
    // The same file with every triangle turned over.
    let mut bytes = fs::read(place.path("tower.glb")).unwrap();
    let head = inside(&bytes);
    let data = 28 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    for view in head["bufferViews"].as_array().unwrap().iter().filter(|v| v["target"] == 34963) {
        let (start, long) = (data + view["byteOffset"].as_u64().unwrap() as usize, view["byteLength"].as_u64().unwrap() as usize);
        for t in bytes[start..start + long].chunks_mut(12) {
            let (first, rest) = t.split_at_mut(4);
            first.swap_with_slice(&mut rest[..4]);
        }
    }
    fs::write(place.path("turned.glb"), &bytes).unwrap();
    assert!(place.eon(&["model", "look", "turned.glb"]).good().contains("inside out: body, window"));

    fs::write(place.path("half.glb"), &bytes[..bytes.len() / 2]).unwrap();
    place.eon(&["model", "look", "half.glb"]).bad("damaged");
    place.write("not.glb", "hello");
    place.eon(&["model", "look", "not.glb"]).bad("not a .glb");
    place.write("a.txt", "x");
    place.eon(&["model", "run", "a.txt", "--out", "a.glb"]).bad(".gd for Godot");
    place.eon(&["model", "run", "none.gd", "--out", "a.glb"]).bad("no such file");
}
