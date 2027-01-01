//! Making a film's clips. Each is kept in `made/clips/`, named by what was asked for, so a clip is made again
//! only when something in it changed.
use super::plan::{AssetKind, AudioMode, Clip, Output, Plan, Profile, count};
use super::sound;
use super::takes::{Heard, Studio, save, strict};
use crate::job::Request;
use super::{mockup, prompt};
use crate::{Result, ffmpeg, job};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long one clip may take, apart from its time in the queue.
const LIMIT: Duration = Duration::from_secs(3 * 60 * 60);
const LARGEST: u64 = 64 * 1024 * 1024;

/// Where a clip comes from.
pub enum Source {
    /// The plan names a video.
    Own(PathBuf),
    Made(Request),
}
impl Source {
    pub fn file(&self) -> Option<PathBuf> {
        match self {
            Source::Own(path) => Some(path.clone()).filter(|p| p.is_file()),
            Source::Made(request) => job::made(&request.out),
        }
    }
}

/// The plan's files, checked before anything is asked for.
pub fn files(plan: &Plan, folder: &Path) -> Result<HashMap<String, PathBuf>> {
    let (files, missing) = mockup::files(plan, folder)?;
    if !missing.is_empty() {
        return Err(format!("these pictures do not exist yet: {}", missing.join(", ")));
    }
    let bad: Vec<_> = plan.assets.iter().filter(|a| a.kind == AssetKind::Image).filter_map(|a| unusable(&files[&a.id])).collect();
    if bad.is_empty() { Ok(files) } else { Err(bad.join("\n")) }
}
fn unusable(path: &Path) -> Option<String> {
    let large = fs::metadata(path).is_ok_and(|m| m.len() > LARGEST);
    // A picture is one frame to ffmpeg.
    let why = match ffmpeg::video(path) {
        _ if large => "is over 64 MB",
        Err(_) => "cannot be read as a picture",
        Ok(v) if !["png", "mjpeg"].contains(&v.format.split(' ').next().unwrap_or("")) => "is not a PNG or JPEG. Save it as one",
        Ok(_) => return None,
    };
    Some(format!("{} {why}", path.display()))
}

/// Where each clip comes from, in the film's order.
pub fn sources(plan: &Plan, studio: &Studio, files: &HashMap<String, PathBuf>, folder: &Path, heard: &Heard) -> Result<Vec<Source>> {
    let followed = heard.followed(plan);
    let picture = |id: &String| job::file_input(&files[id]);
    let native = plan.audio.mode == AudioMode::Native;
    let (width, height) = plan.render.size();
    let mut sources = vec![];
    for (at, clip) in plan.placed() {
        if let Some(video) = &clip.video {
            sources.push(Source::Own(folder.join(video)));
            continue;
        }
        let prompt = prompt::compose(plan, clip);
        let mut input = json!({ "prompt": prompt, "duration": clip.frames as f64 / 24.0, "width": width, "height": height });
        input["image_urls"] = clip.reference_asset_ids.iter().map(picture).collect::<Result<_>>()?;
        if native {
            let mut speakers: Vec<&str> = vec![];
            clip.dialogue.iter().map(|l| l.character_id.as_str()).for_each(|k| if !speakers.contains(&k) { speakers.push(k) });
            if !speakers.is_empty() {
                input["audio_urls"] = speakers.iter().map(|k| job::file_input(&heard.voices[*k].file)).collect::<Result<_>>()?;
            }
        } else {
            let bytes = sound::wav(&followed[sound::frames(at as f64)..sound::frames((at + clip.frames) as f64)]);
            let file = studio.maker.made.join("followed").join(format!("{}-{}.wav", clip.id, &job::sha256(&bytes)[..12]));
            if !file.is_file() {
                save(&file, &bytes)?;
            }
            let file = job::file_input(&file)?;
            if plan.output() == Output::Sync { input["soundtrack_url"] = file } else { input["audio_urls"] = json!([file]) }
        }
        for (name, id) in [("first_frame_url", &clip.first_frame_asset_id), ("last_frame_url", &clip.last_frame_asset_id)] {
            if let Some(id) = id {
                input[name] = picture(id)?;
            }
        }
        let small_faces = plan.render.face_refine_below_px.unwrap_or(if plan.render.profile == Profile::Prod { 128 } else { 0 });
        if small_faces > 0 {
            input["restore_faces_below"] = small_faces.into();
        }
        if prompt::direct(plan, clip) {
            input["readable_text"] = true.into();
        }
        input["seed"] = plan.clip_seed(clip, &prompt).into();
        sources.push(Source::Made(studio.maker.request("ntense/video", "clips", &clip.id, input)?));
    }
    Ok(sources)
}

/// What stops the film from being made, though the plan is valid.
fn unready(plan: &Plan, heard: &Heard) -> Vec<String> {
    let mut found: Vec<_> = heard.takes.iter().filter(|t| !t.fits).map(|t| format!("line {} is too long for its place. Set its end_frame to {} or more", t.id, t.end_frame)).collect();
    if strict(plan) {
        found.extend(heard.takes.iter().filter(|t| !t.problems.is_empty()).map(|t| format!("line {}: {}. Change it, or set audio.gate to report", t.id, t.problems.join(", "))));
    }
    if heard.score.as_ref().is_some_and(|s| !s.covers) && !plan.music.as_ref().is_some_and(|m| m.allow_short) {
        found.push("the score does not reach the end. Add sections to its lyrics, or set allow_short".into());
    }
    found
}

pub struct Options {
    /// Only these clips.
    pub only: Vec<String>,
    pub mockup: Option<PathBuf>,
    /// The user chose to go without a mockup.
    pub no_mockup: bool,
    pub dry_run: bool,
    pub no_wait: bool,
}

pub fn run(plan: &Plan, path: &Path, options: &Options) -> Result<()> {
    if let Some(id) = options.only.iter().find(|id| !plan.clips.iter().any(|c| c.id == **id)) {
        return Err(format!("there is no clip called {id}"));
    }
    let folder = path.parent().unwrap_or(Path::new(""));
    let files = files(plan, folder)?;
    let studio = Studio::new(plan, &files, folder);
    let missing = studio.missing()?;
    if !missing.is_empty() {
        return Err(format!("{missing} to make first. Run eon film mockup and have it reviewed"));
    }
    let heard = studio.record()?;
    let unready = unready(plan, &heard);
    if !unready.is_empty() {
        return Err(unready.join("\n"));
    }
    let waiting = match &options.mockup {
        Some(folder) => {
            let waiting = mockup::waiting(folder, plan, &heard, &files)?;
            println!("{} of {} approved in the mockup", plan.clips.len() - waiting.len(), count(plan.clips.len(), "clip"));
            waiting
        }
        None => plan.clips.iter().map(|c| c.id.clone()).collect(),
    };
    let sources = sources(plan, &studio, &files, folder, &heard)?;
    let wanted: Vec<_> = plan.clips.iter().zip(&sources).filter(|(c, _)| options.only.is_empty() || options.only.contains(&c.id)).collect();
    let mut asked = vec![];
    for (clip, source) in &wanted {
        match source {
            Source::Own(path) if !path.is_file() => return Err(format!("clip {}: {} is missing", clip.id, path.display())),
            Source::Made(request) if source.file().is_none() => asked.push((*clip, request)),
            _ => {}
        }
    }
    if options.dry_run {
        let frames: i64 = asked.iter().map(|(c, _)| c.frames).sum();
        println!("{} of {} to make, {:.1} s of video", asked.len(), count(wanted.len(), "clip"), frames as f64 / 24.0);
        for (clip, request) in asked {
            let slow = if request.input.contains_key("readable_text") { " It holds small text, so it takes about twice as long." } else { "" };
            println!("- {}: {}.{slow}", clip.id, reason(&studio.maker.made, &clip.id, request));
        }
        return Ok(());
    }
    // In the cloud builder there is no mockup page, so nobody could approve a clip there.
    if !options.no_mockup && std::env::var_os("NTENSE_BUILDER_SOCKET").is_none() {
        let held: Vec<_> = asked.iter().map(|(c, _)| c.id.as_str()).filter(|id| waiting.iter().any(|w| w == id)).collect();
        if !held.is_empty() {
            return Err(match &options.mockup {
                Some(folder) => format!("the user has not approved {}. Open the mockup with eon film show {} and ask them to review it", held.join(", "), folder.display()),
                None => "the user has not approved a mockup. Run eon film mockup, ask them to review it, then add --mockup FOLDER. Use --no-mockup only if they chose to skip it".into(),
            });
        }
    }

    // Ask for everything first, so that the service can work on several at once.
    let mut failed = vec![];
    if !options.no_wait {
        // Existing checks below still resolve or report every individual clip.
        let _ = job::batch::prefetch(&studio.maker, asked.iter().map(|(_,r)|*r), LIMIT);
    }
    for (clip, request) in asked.iter().filter(|_| options.no_wait) {
        let sent = studio.maker.ask(request);
        if options.no_wait {
            match sent.and_then(|()| job::status(studio.maker.api()?, &job::record_path(&request.out)?)) {
                Ok(state) => println!("{}: {state}", clip.id),
                Err(error) => failed.push(format!("{}: {error}", clip.id)),
            }
        }
    }
    for (clip, source) in wanted.iter().filter(|_| !options.no_wait) {
        let made = match source { Source::Own(path) => Ok(path.clone()), Source::Made(request) => wait(&studio, request) };
        match made.and_then(|file| Ok((faults(plan, clip, &file)?, file))) {
            Ok((faults, file)) => println!("{}: {}{}", clip.id, file.display(), faults.iter().map(|f| format!("\n- {f}")).collect::<String>()),
            Err(error) => failed.push(format!("{}: {error}", clip.id)),
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}

/// Wait for a clip. One that ends without a result is made again, once.
fn wait(studio: &Studio, request: &Request) -> Result<PathBuf> {
    studio.maker.get(request, LIMIT).or_else(|error| if job::lost(&request.out) && !error.contains("cancel") { studio.maker.get(request, LIMIT) } else { Err(error) })
}

/// What is measurably wrong with a clip.
pub fn faults(plan: &Plan, clip: &Clip, file: &Path) -> Result<Vec<String>> {
    let v = ffmpeg::video(file)?;
    let (width, height) = plan.render.size();
    let mut found = vec![];
    if (v.width, v.height) != (width, height) && clip.video.is_none() {
        found.push(format!("it is {} × {}, not {width} × {height}", v.width, v.height));
    }
    if v.rate != "24/1" && clip.video.is_none() {
        found.push(format!("it has {} frames a second, not 24", v.rate));
    }
    if v.frames < clip.frames && v.rate == "24/1" {
        found.push(format!("it has {} frames, and the plan needs {}", v.frames, clip.frames));
    }
    if !v.sound && clip.video.is_none() {
        found.push("it has no sound".into());
    }
    Ok(found)
}

// ---------------------------------------------------------------- earlier takes

/// The takes of a clip, oldest first, each with its record.
fn takes(made: &Path, clip: &str) -> Vec<(PathBuf, job::Job)> {
    let mut found: Vec<_> = fs::read_dir(made.join("clips")).into_iter().flatten().flatten().filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let hash = name.strip_suffix(".job.json")?.strip_prefix(clip)?.strip_prefix('-')?;
        if hash.len() != 12 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let time = entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        Some((time, entry.path(), job::load(&entry.path()).ok()?))
    }).collect();
    found.sort_by_key(|(time, ..)| *time);
    found.into_iter().map(|(_, path, job)| (path, job)).collect()
}

/// Why a clip has to be made.
fn reason(made: &Path, clip: &str, request: &Request) -> String {
    let earlier = takes(made, clip);
    if job::record_path(&request.out).is_ok_and(|p| p.exists()) && !job::lost(&request.out) {
        return "already asked for".into();
    }
    let Some((_, last)) = earlier.last() else { return "new".into() };
    let changed = changed(&last.input, &request.input);
    let changed = if changed.is_empty() { "its last request gave nothing".into() } else { format!("changed since its last take: {}", changed.join(", ")) };
    format!("{changed} ({} before)", count(earlier.len(), "take"))
}

fn changed(old: &Map<String, Value>, new: &Map<String, Value>) -> Vec<&'static str> {
    let differs = |names: &[&str]| names.iter().any(|n| !job::same(old.get(*n), new.get(*n)));
    let mut found: Vec<_> = [
        (&["prompt"][..], "its description"), (&["image_urls"], "its pictures"), (&["first_frame_url", "last_frame_url"], "its first or last picture"),
        (&["audio_urls", "soundtrack_url"], "its sound"), (&["duration"], "its length"), (&["width", "height"], "the picture size"),
        (&["readable_text", "restore_faces_below"], "how small text or faces are made"),
    ].into_iter().filter(|(names, _)| differs(names)).map(|(_, words)| words).collect();
    // New words bring a new seed, so a seed is worth naming only alone.
    if found.is_empty() && differs(&["seed"]) {
        found.push("its seed");
    }
    found
}

/// List every take of a film's clips, with what changed from one to the next.
pub fn list(plan: &Plan, path: &Path) -> Result<()> {
    let made = path.parent().unwrap_or(Path::new("")).join("made");
    for clip in &plan.clips {
        println!("{}{}", clip.id, clip.video.as_ref().map(|v| format!(": uses {v}")).unwrap_or_default());
        let takes = takes(&made, &clip.id);
        for (n, (path, job)) in takes.iter().enumerate() {
            let why = n.checked_sub(1).map(|p| changed(&takes[p].1.input, &job.input)).filter(|c| !c.is_empty()).map(|c| format!(", changed {}", c.join(", "))).unwrap_or_default();
            let file = job::made(path).map_or("no result".into(), |f| f.display().to_string());
            println!("- take {}: {file}, seed {}{why}", n + 1, job.input.get("seed").unwrap_or(&Value::Null));
        }
    }
    Ok(())
}
