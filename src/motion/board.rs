//! Whiteboard videos: scenes drawn by a pen on one large board, from layouts named in the plan.
use super::plan::{Plan, Timeline};
use crate::film::takes::save;
use crate::{Result, ffmpeg};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// Every value called `name` anywhere below.
fn named<'a>(value: &'a Value, name: &str, found: &mut Vec<&'a str>) {
    match value {
        Value::Object(o) => o.iter().for_each(|(k, v)| if k == name { found.extend(v.as_str()) } else { named(v, name, found) }),
        Value::Array(a) => a.iter().for_each(|v| named(v, name, found)),
        _ => {}
    }
}

/// What is wrong with the drawings of the plan.
pub fn problems(plan: &Plan, found: &mut Vec<String>) {
    if plan.song.is_some() {
        found.push("a whiteboard video needs a voice, not a song".into());
    }
    if plan.width * 9 != plan.height * 16 {
        found.push("a whiteboard video is 16:9, such as 1920 × 1080".into());
    }
    if plan.scenes.len() < 2 {
        found.push("a whiteboard video needs two scenes or more".into());
    }
    for a in plan.assets.iter().filter(|a| a.kind == "clip" && a.duration.is_none()) {
        found.push(format!("asset {}: say how many seconds of it to play, in duration", a.id));
    }
    for s in &plan.scenes {
        let mut wrong = |what: String| found.push(format!("scene {}: {what}", s.id));
        let Some(template) = s.template.as_deref() else {
            wrong("every scene of a whiteboard video needs a template".into());
            continue;
        };
        if s.lines.is_empty() {
            wrong("a whiteboard scene needs a line".into());
        }
        let v = &s.visual;
        let many = |name: &str| v[name].as_array().map_or(0, Vec::len);
        let media = v["media"]["asset_id"].is_string();
        let kind = |id: &Value| plan.assets.iter().find(|a| *id == a.id.as_str()).map(|a| a.kind.as_str());
        let mut need = |ok: bool, what: &str| if !ok { wrong(format!("{template} needs visual.{what}")) };
        match template {
            "split_media_notes" => {
                need(media, "media.asset_id");
                need(v["notes_box"]["bullets"].as_array().is_some_and(|b| !b.is_empty()), "notes_box.bullets");
            }
            "comparison_split" => {
                need(many("sides") == 2, "sides, two of them");
                need(v["sides"].as_array().is_some_and(|s| s.iter().all(|s| s["title"].is_string())), "sides with a title each");
            }
            "erase_myths" => {
                need((1..=4).contains(&many("myths")), "myths, one to four");
                need(v["truth_card"]["title"].is_string(), "truth_card.title");
            }
            "concept_grid" => {
                need((2..=6).contains(&many("cards")), "cards, two to six");
                need(v["cards"].as_array().is_some_and(|c| c.iter().all(|c| c["title"].is_string())), "cards with a title each");
            }
            "code_anatomy" => {
                need(media || many("code_lines") > 0, "code_lines, or media.asset_id");
                need((1..=4).contains(&many("callouts")), "callouts, one to four");
            }
            "pipeline_flow" => need(media || (2..=5).contains(&many("nodes")), "nodes, two to five, or media.asset_id"),
            "live_clip_showcase" => need(kind(&v["clip"]["asset_id"]) == Some("clip"), "clip.asset_id, naming a clip"),
            "scorecard_table" => {
                need(many("headers") >= 2 && (2..=6).contains(&many("rows")), "headers, two or more, and rows, two to six");
                let cells = |r: &Value| r["cells"].as_array().or(r.as_array()).map_or(0, Vec::len);
                need(v["rows"].as_array().is_some_and(|r| r.iter().all(|r| cells(r) == many("headers"))), "rows with one cell for each header");
            }
            _ if s.annotations.is_empty() => wrong("freeform draws its annotations, so give it some".into()),
            _ => {}
        }
        let marks = Value::Array(s.annotations.clone());
        for (name, known, what) in [
            ("asset_id", plan.assets.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), "asset"),
            ("line_id", s.lines.iter().map(|l| l.id.as_str()).collect(), "line in this scene"),
            ("erase_line_id", s.lines.iter().map(|l| l.id.as_str()).collect(), "line in this scene"),
            ("strike_line_id", s.lines.iter().map(|l| l.id.as_str()).collect(), "line in this scene"),
        ] {
            let mut used = vec![];
            named(v, name, &mut used);
            named(&marks, name, &mut used);
            used.iter().filter(|u| !known.contains(u)).for_each(|u| found.push(format!("scene {}: there is no {what} called {u}", s.id)));
        }
        for m in s.annotations.iter().filter(|m| m["kind"] == "card" && kind(&m["asset_id"]).is_none()) {
            found.push(format!("scene {}: a card needs an asset_id{}", s.id, m["x"].as_f64().map_or(String::new(), |x| format!(" (at x {x})"))));
        }
    }
    let line = &plan_value(plan, "finale")["line_id"];
    if let Some(id) = line.as_str().filter(|id| !plan.lines().any(|l| l.id == **id)) {
        found.push(format!("finale: there is no line {id}"));
    }
}
fn plan_value(plan: &Plan, name: &str) -> Value {
    plan.raw.get(name).cloned().unwrap_or_default()
}

/// Write the page that draws the plan.
pub fn page(plan: &Plan, timeline: &Timeline) -> Result<PathBuf> {
    let mut assets = Map::new();
    for a in &plan.assets {
        let file = plan.file(&a.file);
        // The page is in `made`, beside the plan's own files.
        let mut entry = json!({ "id": a.id, "kind": a.kind, "fit": "cover", "url": format!("../{}", a.file), "duration": a.duration, "in": a.r#in });
        if a.kind == "clip" {
            let (length, duration) = (crate::media::length(&file)?, a.duration.unwrap_or(0.0));
            if a.r#in + duration > length + 0.05 {
                return Err(format!("asset {}: the clip lasts {length:.2} s, and the plan plays it to {:.2} s", a.id, a.r#in + duration));
            }
            // A still holds its place before and after it plays.
            let name = crate::job::sha256(format!("{}{:?}{}", a.file, std::fs::metadata(&file).and_then(|m| m.modified()).ok(), a.r#in + duration).as_bytes());
            for (what, at) in [("first", a.r#in), ("last", a.r#in + duration - 0.06)] {
                let still = format!("stills/{}-{what}-{}.jpg", a.id, &name[..10]);
                if !plan.made(&still).is_file() {
                    let width = ffmpeg::video(&file)?.width as usize & !1;
                    std::fs::create_dir_all(plan.made("stills")).map_err(|e| e.to_string())?;
                    crate::picture::frame(&file, at, width)?.save(&plan.made(&still))?;
                }
                entry[format!("{what}_frame_url")] = still.into();
            }
        }
        assets.insert(a.id.clone(), entry);
    }
    for (a, raw) in plan.raw["assets"].as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?, r))) {
        if let Some(fit) = raw["fit"].as_str() {
            assets[a]["fit"] = fit.into();
        }
    }
    let (palette, design) = (plan_value(plan, "palette"), plan_value(plan, "design"));
    let preset = match palette["preset"].as_str() { Some("forest") => ["#23262c", "#2e8b57", "#c8363a"], Some("navy_teal") => ["#1f2a44", "#1f8a8a", "#7a4fb3"], _ => ["#23262c", "#2a5cb3", "#d97757"] };
    let own = match design["stylesheet"].as_str() {
        Some(name) => std::fs::read_to_string(plan.file(name)).map_err(|e| format!("{name}: {e}"))?,
        None => String::new(),
    };
    let mut shown = plan.raw.clone();
    if let Some(topic) = plan.raw["topic"].as_str() {
        shown["hud"] = json!({ "topic_badge": topic });
    }
    // Text inside a script must not close it.
    let inside = |v: &Value| v.to_string().replace("</", "<\\/");
    let mut page = include_str!("board.html").to_string();
    let mut put = |name: &str, value: &str| page = page.replace(name, value);
    for (name, value) in ["DARK", "PRIMARY", "ACCENT"].iter().zip(["dark", "primary", "accent"].iter().zip(preset).map(|(k, d)| palette[k].as_str().unwrap_or(d).to_string())) {
        put(&format!("@{name}@"), &value);
    }
    for (name, key, usual) in [("@BOARD@", "board", "#faf7f0"), ("@PAPER@", "paper", "#ffffff"), ("@FRAME@", "frame", "#c9c4b8"),
        ("@FONT@", "font", "\"Noteworthy\", \"Chalkboard SE\", \"Segoe Print\", \"Comic Neue\", \"Bradley Hand\", system-ui, sans-serif"), ("@MONO@", "mono_font", "\"SF Mono\", \"Menlo\", \"Cascadia Mono\", \"DejaVu Sans Mono\", monospace")] {
        put(name, design[key].as_str().unwrap_or(usual));
    }
    put("/*OWN*/", &own.replace("</", "<\\/"));
    put("/*DATA*/", &format!("window.MOTION = Object.assign({}, window.MOTION);", inside(&json!({ "plan": shown, "timeline": timeline, "resolvedAssets": assets, "fps": plan.fps, "width": 1920, "height": 1080 }))));
    put("/*ENGINE*/", include_str!("board.js"));
    let path = plan.made("board.html");
    save(&path, page.as_bytes())?;
    Ok(path)
}
