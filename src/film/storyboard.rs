//! The plan as a page to read, with the prompt for each clip beside it.
use super::notes::notes;
use super::plan::{Clip, Output, Plan, Shot, count};
use super::prompt::{compose, framing, stamp};
use crate::Result;
use std::fs;
use std::path::Path;

pub fn write(plan: &Plan, file: &Path, out: &Path) -> Result<()> {
    let prompts = out.join("prompts");
    let save = |path: &Path, text: String| fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()));
    fs::create_dir_all(&prompts).map_err(|e| format!("{}: {e}", prompts.display()))?;
    for clip in &plan.clips {
        save(&prompts.join(format!("{}.txt", clip.id)), compose(plan, clip) + "\n")?;
    }
    save(&out.join("storyboard.md"), page(plan, file.parent().unwrap_or(Path::new(""))))
}

/// Text that fits in a table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}
fn times(from: i64, to: i64) -> String {
    format!("{}–{}", stamp(from as f64), stamp(to as f64))
}

fn page(plan: &Plan, folder: &Path) -> String {
    let (w, h) = plan.render.size();
    let mut out = vec![format!("# {}", plan.title), String::new()];
    let mut say = |text: String| out.push(text);
    say(format!("{:.1} s, {}, {w}×{h}. Sound: {}.", plan.seconds(), count(plan.clips.len(), "clip"),
        if plan.output() == Output::Sync { "the recordings, exactly" } else { "made with each clip, following the recordings" }));
    if let Some(c) = &plan.chapter {
        say(format!("\nChapter {} of {}: **{}**. {}", c.index, c.series_id, c.title, c.synopsis.as_deref().unwrap_or("")));
    }
    if let Some(style) = &plan.style {
        say(format!("\nStyle: {style}"));
    }
    if let Some(m) = &plan.music {
        say(format!("\nScore: {}", m.caption));
    }
    let notes = notes(plan);
    if !notes.is_empty() {
        say("\n## Notes\n".into());
        notes.iter().for_each(|n| say(format!("- **{}**: {}. {}", n.about, n.places.join("; "), n.advice)));
    }
    say("\n## Cast and props\n\n| Name | Look | Voice |\n| --- | --- | --- |".into());
    plan.characters.iter().for_each(|c| say(format!("| {} | {} | {} |", cell(&c.name), cell(&c.description), c.voice_asset_id.as_deref().unwrap_or("—"))));
    plan.props.iter().for_each(|p| say(format!("| {} | {} | — |", cell(&p.name), cell(&p.description))));
    if !plan.sound_cues.is_empty() {
        say("\n## Sound cues\n\n| Cue | Kind | Starts | Plays | Heard |\n| --- | --- | --- | --- | --- |".into());
        for c in plan.cues() {
            let plays = c.frames.map_or_else(|| "all of it".into(), |f| format!("{:.2} s", f / 24.0));
            say(format!("| {} | {} | {} | {plays} | {} |", c.id, c.kind.name(), stamp(plan.cue_start(c)), cell(&c.description)));
        }
    }
    for (at, clip) in plan.placed() {
        clip_page(plan, at, clip, &mut say);
    }
    let missing: Vec<_> = plan.assets.iter().filter(|a| !folder.join(&a.filename).is_file()).collect();
    if !missing.is_empty() {
        say("\n## Files still to make\n".into());
        missing.iter().for_each(|a| say(format!("- {} ({})", a.filename, a.id)));
    }
    out.join("\n") + "\n"
}

fn clip_page(plan: &Plan, at: i64, clip: &Clip, say: &mut impl FnMut(String)) {
    say(format!("\n## {} · {} · {}\n\n{}", clip.id, times(at, at + clip.frames), clip.scene_id, clip.summary));
    for (name, text) in [("Beat", clip.beat.as_deref().unwrap_or("")), ("Atmosphere", &clip.atmosphere), ("Sound", &clip.sound), ("Quiet on purpose", &clip.quiet), ("Before", &clip.continuity_in), ("After", &clip.continuity_out)] {
        if !text.is_empty() {
            say(format!("\n{name}: {text}"));
        }
    }
    say("\n| Shot | Time | Seen | Camera and action | Pictures |\n| --- | --- | --- | --- | --- |".into());
    for s in &clip.shots {
        let off = if s.offscreen_speaker_ids.is_empty() { String::new() } else { format!(" (heard: {})", s.offscreen_speaker_ids.join(", ")) };
        say(format!("| {} | {} | {}{off} | {} | {} |", s.id, times(s.start_frame, s.end_frame), s.visible_character_ids.join(", "), cell(&action(s)), plan.shot_pictures(clip, s).join(", ")));
    }
    if !clip.dialogue.is_empty() {
        say("\n| Line | Time | Who | Words |\n| --- | --- | --- | --- |".into());
        clip.dialogue.iter().for_each(|l| say(format!("| {} | {} | {} | {} |", l.id, times(l.start_frame, l.end_frame), l.character_id, cell(&l.text))));
    }
    say(format!("\n[Prompt](prompts/{}.txt)", clip.id));
}

fn action(shot: &Shot) -> String {
    let listeners = shot.listener_actions.iter().map(|l| format!("{}: {}", l.character_id, l.action)).collect::<Vec<_>>().join(" ");
    let sound = if shot.sound.is_empty() { String::new() } else { format!("Sound: {}", shot.sound) };
    [&framing(shot), &shot.camera, &shot.action, &listeners, &sound].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}
