//! The film before it is made: its real sound over still pictures, on a page where each clip is reviewed.
use super::plan::{AssetKind, AudioMode, Clip, Orientation, Output, Performance, Plan, count};
use super::sound::{self, Layer, Sound};
use super::takes::{Heard, Studio, save, strict};
use super::{notes, prompt};
use crate::web::{Reply, Request, Tool};
use crate::{Result, job};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

const PAGE: &str = include_str!("mockup.html");
pub const FILM: &str = "mockup.json";
const REVIEW: &str = "review.json";

// ---------------------------------------------------------------- building

/// The page's pictures and sounds, each named by what it holds.
struct Media {
    folder: PathBuf,
    names: HashSet<String>,
}
impl Media {
    fn add(&mut self, bytes: &[u8], extension: &str) -> Result<String> {
        let name = format!("{}.{extension}", &job::sha256(bytes)[..20]);
        let path = self.folder.join(&name);
        if !path.is_file() {
            save(&path, bytes)?;
        }
        self.names.insert(name.clone());
        Ok(format!("media/{name}"))
    }
    fn file(&mut self, path: &Path) -> Result<String> {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.add(&bytes, &path.extension().unwrap_or_default().to_string_lossy().to_lowercase())
    }
    fn sound(&mut self, sound: &Sound) -> Result<String> {
        self.add(&sound::wav(sound), "wav")
    }
    /// Remove what an earlier mockup left. Only names that this program gives are touched.
    fn tidy(&self) {
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let ours = name.split_once('.').is_some_and(|(n, _)| n.len() == 20 && n.chars().all(|c| c.is_ascii_hexdigit()));
            if ours && !self.names.contains(&name) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// The plan's files that exist, and the pictures still to be made.
pub fn files(plan: &Plan, folder: &Path) -> Result<(HashMap<String, PathBuf>, Vec<String>)> {
    let (mut found, mut missing) = (HashMap::new(), vec![]);
    for asset in &plan.assets {
        let path = folder.join(&asset.filename);
        if path.is_file() {
            if let Some(sha256) = &asset.sha256 && *sha256 != job::sha256(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?) {
                return Err(format!("{} is not the file that the plan names: its sha256 is different", path.display()));
            }
            found.insert(asset.id.clone(), path);
        } else if asset.kind == AssetKind::Image {
            missing.push(asset.id.clone());
        } else {
            return Err(format!("{} is missing. Every recording in the plan is needed", path.display()));
        }
    }
    Ok((found, missing))
}

fn audible(plan: &Plan) -> Result<()> {
    if plan.audio.mode == AudioMode::Native {
        return Err("with audio mode native there is nothing to hear before the clips are made. Use mode lines or source_track".into());
    }
    Ok(())
}

/// Say what a mockup of these plans would have to make.
pub fn missing(plans: &[(PathBuf, Plan)]) -> Result<()> {
    for (path, plan) in plans {
        audible(plan)?;
        let folder = path.parent().unwrap_or(Path::new(""));
        let (files, _) = files(plan, folder)?;
        let missing = Studio::new(plan, &files, folder).missing()?;
        println!("{}: {}", path.display(), if missing.is_empty() { "nothing to make".into() } else { format!("{missing} to make") });
    }
    Ok(())
}

pub fn build(plans: &[(PathBuf, Plan)], out: &Path) -> Result<()> {
    let mut media = Media { folder: out.join("media"), names: HashSet::new() };
    let mut ids = HashSet::new();
    if let Some((path, _)) = plans.iter().find(|(_, p)| !ids.insert(&p.project_id)) {
        return Err(format!("{}: each chapter needs its own project_id", path.display()));
    }
    if plans.iter().any(|(_, p)| p.render.size() != plans[0].1.render.size()) {
        return Err("every chapter needs the same picture size".into());
    }
    let chapters = plans.iter().map(|(path, plan)| chapter(plan, path, &mut media)).collect::<Result<Vec<_>>>()?;
    let film = json!({ "title": plans[0].1.title, "duration": plans.iter().map(|(_, p)| p.seconds()).sum::<f64>(), "chapters": chapters });
    save(&out.join(FILM), film.to_string().as_bytes())?;
    media.tidy();
    Ok(())
}

/// For each clip, a hash of what the reviewer sees and hears in it, wherever it is in the film.
fn identities(plan: &Plan, heard: &Heard, followed: &Sound, files: &HashMap<String, PathBuf>) -> Result<Vec<String>> {
    let laid = sound::mix(sound::frames(plan.frames() as f64), heard.pieces.iter().filter(|p| p.laid));
    let mut pictures: HashMap<&str, String> = HashMap::new();
    let mut hashes = vec![];
    for (at, clip) in plan.placed() {
        let span = sound::frames(at as f64)..sound::frames((at + clip.frames) as f64);
        let mut body = serde_json::to_value(clip).map_err(|e| e.to_string())?;
        ["seed", "text_sampling", "audio_repairs", "video"].iter().for_each(|k| drop(body.as_object_mut().map(|b| b.remove(*k))));
        body["dialogue"].as_array_mut().into_iter().flatten().for_each(|l| drop(l.as_object_mut().map(|l| l.remove("seed"))));
        let ends: Vec<_> = [&clip.first_frame_asset_id, &clip.last_frame_asset_id].into_iter().flatten().chain(&clip.reference_asset_ids).map(String::as_str).collect();
        for id in &ends {
            if let Some(path) = files.get(*id).filter(|_| !pictures.contains_key(id)) {
                pictures.insert(id, job::sha256(&fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?));
            }
        }
        let ends: Vec<_> = ends.iter().map(|id| pictures.get(id)).collect();
        let [hears, laid] = [followed, &laid].map(|s| job::sha256(&sound::wav(&s[span.clone()])));
        hashes.push(job::sha256(json!([body, prompt::compose(plan, clip), hears, laid, ends]).to_string().as_bytes()));
    }
    Ok(hashes)
}

/// Check that a mockup shows this plan as it is now and that no clip waits for a change. Returns the clips that nobody has approved yet.
pub fn waiting(folder: &Path, plan: &Plan, heard: &Heard, files: &HashMap<String, PathBuf>) -> Result<Vec<String>> {
    let (film, review) = (load(&folder.join(FILM))?, decisions(folder)?);
    let chapter = film["chapters"].as_array().into_iter().flatten().find(|c| c["project_id"] == plan.project_id.as_str());
    let shown = chapter.and_then(|c| c["clips"].as_array()).ok_or_else(|| format!("the mockup in {} is of another film", folder.display()))?;
    let hashes = identities(plan, heard, &heard.followed(plan), files)?;
    let now: Vec<_> = plan.clips.iter().zip(&hashes).map(|(c, h)| (c.id.as_str(), h.as_str())).collect();
    let was: Vec<_> = shown.iter().map(|c| (c["id"].as_str().unwrap_or(""), c["sha256"].as_str().unwrap_or(""))).collect();
    if now != was {
        let changed: Vec<_> = now.iter().filter(|n| !was.contains(n)).map(|n| n.0).collect();
        return Err(format!("the plan changed after the mockup was made ({}). Run eon film mockup again and have it reviewed", if changed.is_empty() { "its clips".into() } else { changed.join(", ") }));
    }
    let decided = |id: &str| &review[&plan.project_id][id];
    let refused: Vec<_> = now.iter().filter(|(id, _)| decided(id)["status"] == "changes").map(|n| n.0).collect();
    if !refused.is_empty() {
        return Err(format!("the reviewer asked for changes to {}. See eon film review. Change the plan, build the mockup again and have those clips reviewed", refused.join(", ")));
    }
    Ok(now.iter().filter(|(id, hash)| decided(id)["status"] != "approved" || decided(id)["clip_sha256"] != **hash).map(|n| n.0.to_string()).collect())
}

fn chapter(plan: &Plan, path: &Path, media: &mut Media) -> Result<Value> {
    audible(plan)?;
    let folder = path.parent().unwrap_or(Path::new(""));
    let (files, planned) = files(plan, folder)?;
    let studio = Studio::new(plan, &files, folder);
    let missing = studio.missing()?;
    if !missing.is_empty() {
        eprintln!("{}: making {missing}", plan.project_id);
    }
    let heard = studio.record()?;
    let film = sound::frames(plan.frames() as f64);
    let (audio, followed) = mixes(plan, &heard, film, media)?;
    report(plan, &heard, &planned);

    let mut owners: HashMap<&str, (&str, &str)> = HashMap::new();
    let mut own = |ids: &'_ [String], kind, label| owners.extend(ids.iter().filter_map(|a| plan.asset(a)).map(|a| (a.id.as_str(), (kind, label))));
    plan.characters.iter().for_each(|c| own(&c.image_asset_ids, "character", &c.name));
    plan.props.iter().for_each(|p| own(&p.image_asset_ids, "prop", &p.name));
    plan.scenes.iter().for_each(|s| own(&s.image_asset_ids, "place", &s.id));
    let mut pictures: HashMap<&str, Value> = HashMap::new();
    for asset in plan.assets.iter().filter(|a| a.kind == AssetKind::Image) {
        let (kind, label) = owners.get(asset.id.as_str()).copied().unwrap_or(("picture", &asset.id));
        let url = files.get(&asset.id).map(|p| media.file(p)).transpose()?;
        pictures.insert(&asset.id, json!({ "id": asset.id, "kind": kind, "label": label, "file": asset.filename, "url": url }));
    }
    let hashes = identities(plan, &heard, &followed, &files)?;
    let mut clips = vec![];
    for ((at, clip), hash) in plan.placed().zip(hashes) {
        let mut entry = clip_entry(plan, &heard, at, clip, &pictures, media)?;
        entry["sha256"] = hash.into();
        clips.push(entry);
    }

    let named: HashMap<_, _> = plan.assets.iter().map(|a| (a.id.as_str(), &a.filename)).collect();
    let mut cues = vec![];
    for (cue, placed) in plan.cues().into_iter().zip(&heard.cues) {
        cues.push(json!({
            "id": cue.id, "kind": cue.kind.name(), "laid": plan.cue_after(cue), "description": cue.description, "clip_id": cue.clip_id,
            "start": sound::seconds(placed.at), "end": sound::seconds(placed.at + placed.sound.len()), "gain_db": cue.gain_db,
            "duck_db": cue.duck_db.unwrap_or(cue.kind.duck()), "loop": cue.repeat, "file": named[cue.asset_id.as_str()], "url": media.sound(&placed.sound)?,
        }));
    }
    let mut characters = vec![];
    for c in &plan.characters {
        let voice = heard.voices.get(&c.id);
        characters.push(json!({ "id": c.id, "name": c.name, "voice": voice.map(|v| media.file(&v.file)).transpose()?, "voice_removed_seconds": voice.map_or(0.0, |v| v.removed_seconds) }));
    }
    let score = heard.score.as_ref().map(|s| json!({
        "seconds": s.seconds, "start": plan.music.as_ref().and_then(|m| m.start_frame).unwrap_or(0) as f64 / 24.0, "end": plan.music.as_ref().and_then(|m| m.end_frame).unwrap_or(plan.frames()) as f64 / 24.0,
        "covers": s.covers, "allow_short": plan.music.as_ref().is_some_and(|m| m.allow_short), "laid": plan.score_after(),
    }));
    let (width, height) = plan.render.size();
    let notes: Vec<_> = notes::notes(plan).into_iter().map(|n| format!("{}: {}. {}", n.about, n.places.join("; "), n.advice)).collect();
    Ok(json!({
        "project_id": plan.project_id, "title": plan.title, "chapter": plan.chapter, "width": width, "height": height,
        "orientation": if plan.render.orientation == Orientation::Portrait { "portrait" } else { "landscape" },
        "duration": plan.seconds(), "sync": plan.output() == Output::Sync, "strict": strict(plan),
        "audio": audio, "score": score, "sound_cues": cues, "characters": characters, "planned_images": planned, "clips": clips, "notes": notes,
    }))
}

/// Every way of listening to the film, and the sound that its clips follow.
fn mixes(plan: &Plan, heard: &Heard, film: usize, media: &mut Media) -> Result<(Value, Sound)> {
    let master = plan.mix.master.as_ref();
    let dialogue = heard.dialogue(film);
    let followed = heard.followed(plan);
    let others = heard.pieces.iter().any(|p| p.layer != Layer::Line);
    let laid = heard.pieces.iter().any(|p| p.laid);
    let mut full = sound::mix(film, &heard.pieces);
    let (bytes, change) = sound::finished(&mut full, master, &media.folder)?;
    let url = media.add(&bytes, "wav")?;
    let mut layers = Map::new();
    for (name, wanted) in [("voice", [Layer::Line, Layer::Voice]), ("music", [Layer::Music; 2]), ("sound", [Layer::Sound; 2])] {
        let pieces: Vec<_> = heard.pieces.iter().filter(|p| wanted.contains(&p.layer)).collect();
        let mut stem = None;
        if !pieces.is_empty() {
            let mut sound = sound::mix(film, pieces);
            if master.is_some() {
                sound::limit(&mut sound, master);
            }
            stem = Some(media.sound(&sound)?);
        }
        layers.insert(name.into(), stem.into());
    }
    let mut captions: Vec<_> = heard.takes.iter().zip(plan.clips.iter().flat_map(|c| &c.dialogue)).map(|(t, l)| (t.words.0, t.words.1, &l.text)).collect();
    captions.extend(plan.cues().into_iter().zip(&heard.cues).filter_map(|(c, p)| Some((sound::seconds(p.at), sound::seconds(p.at + p.sound.len()), c.caption.as_ref()?))));
    captions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let captions: Vec<_> = captions.into_iter().map(|(start, end, text)| json!({ "start": start, "end": end, "text": text })).collect();
    let audio = json!({
        "full": url, "dialogue": media.sound(&dialogue)?, "mixed": others || master.is_some(), "supplied": plan.audio.mode == AudioMode::SourceTrack,
        "followed": if laid && heard.pieces.iter().any(|p| !p.laid && p.layer != Layer::Line) { Some(media.sound(&followed)?) } else { None },
        "layers": layers, "layers_gain_db": change, "captions": captions,
    });
    Ok((audio, followed))
}

fn clip_entry(plan: &Plan, heard: &Heard, at: i64, clip: &Clip, pictures: &HashMap<&str, Value>, media: &mut Media) -> Result<Value> {
    let seconds = |frame: i64| (at + frame) as f64 / 24.0;
    let name = |id: &String| plan.character(id).map_or(id.as_str(), |c| c.name.as_str()).to_string();
    let prompt = prompt::compose(plan, clip);
    let sounds = prompt::heard(plan, clip, &prompt);
    let mut lines = vec![];
    for line in &clip.dialogue {
        let take = heard.takes.iter().find(|t| t.id == line.id);
        lines.push(json!({
            "id": line.id, "character_id": line.character_id, "speaker": name(&line.character_id), "text": line.text, "delivery": line.delivery,
            "sung": line.performance == Some(Performance::Singing), "start": seconds(line.start_frame), "slot_end": seconds(line.end_frame),
            "end": take.map_or(seconds(line.end_frame), |t| t.words.1), "duration": take.map(|t| t.words.1 - t.words.0), "fits": take.is_none_or(|t| t.fits),
            "end_frame": take.map(|t| t.end_frame), "problems": take.map(|t| &t.problems), "tries": take.map(|t| t.tries), "url": take.map(|t| media.sound(&t.sound)).transpose()?,
        }));
    }
    let shots: Vec<_> = clip.shots.iter().enumerate().map(|(i, s)| json!({
        "id": s.id, "kind": s.kind, "start": seconds(s.start_frame), "end": seconds(s.end_frame), "framing": prompt::framing(s), "camera": s.camera, "action": s.action,
        "props": s.prop_ids.iter().filter_map(|k| plan.prop(k)).map(|p| &p.name).collect::<Vec<_>>(),
        "listeners": s.listener_actions.iter().map(|l| json!({ "name": name(&l.character_id), "action": l.action })).collect::<Vec<_>>(),
        "pictures": plan.shot_pictures(clip, s), "text": prompt::lettering(plan, clip, s, &prompt), "sound": s.sound,
        "sounds": sounds.sounds[i], "laid_sounds": sounds.laid_sounds[i], "made_by": s.made_by, "code_note": s.code_note,
    })).collect();
    Ok(json!({
        "id": clip.id, "scene_id": clip.scene_id, "beat": clip.beat, "pacing": clip.pacing, "summary": clip.summary, "atmosphere": clip.atmosphere, "sound": clip.sound, "quiet": clip.quiet,
        "continuity_in": clip.continuity_in, "continuity_out": clip.continuity_out, "start": seconds(0), "end": seconds(clip.frames), "frames": clip.frames,
        "references": clip.reference_asset_ids.iter().map(|a| &pictures[a.as_str()]).collect::<Vec<_>>(), "shots": shots, "lines": lines,
        "music": sounds.music, "soundscape": sounds.soundscape, "tunes": sounds.tunes, "laid_tunes": sounds.laid_tunes,
    }))
}

/// What needs attention before the film can be made.
fn report(plan: &Plan, heard: &Heard, planned: &[String]) {
    println!("{}: {:.1} s, {}", plan.project_id, plan.seconds(), count(plan.clips.len(), "clip"));
    for t in heard.takes.iter().filter(|t| !t.fits) {
        println!("- line {} is too long for its place ({:.2} s). Set its end_frame to {} or more", t.id, t.words.1 - t.words.0, t.end_frame);
    }
    for t in heard.takes.iter().filter(|t| !t.problems.is_empty()) {
        println!("- line {}, best of {} recordings: {}", t.id, t.tries, t.problems.join(", "));
    }
    if let Some(s) = heard.score.as_ref().filter(|s| !s.covers) && !plan.music.as_ref().is_some_and(|m| m.allow_short) {
        println!("- the score lasts {:.1} s and does not reach the end. Add sections to its lyrics, or set allow_short", s.seconds);
    }
    if !planned.is_empty() {
        println!("- pictures still to make: {}", planned.join(", "));
    }
}

// ---------------------------------------------------------------- reviewing

fn load(path: &Path) -> Result<Value> {
    let raw = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&raw).map_err(|e| format!("{}: {e}", path.display()))
}
/// The decisions so far: for each project and clip, `status`, `note` and the clip they are about.
fn decisions(folder: &Path) -> Result<Value> {
    let path = folder.join(REVIEW);
    if path.is_file() { load(&path) } else { Ok(json!({})) }
}

/// Print what the reviewer decided.
pub fn decided(folder: &Path) -> Result<()> {
    let (film, review) = (load(&folder.join(FILM))?, decisions(folder)?);
    for chapter in film["chapters"].as_array().into_iter().flatten() {
        let project = chapter["project_id"].as_str().unwrap_or("");
        let (mut approved, mut open, mut said) = (0, vec![], vec![]);
        let clips = chapter["clips"].as_array().map(Vec::as_slice).unwrap_or_default();
        for clip in clips {
            let id = clip["id"].as_str().unwrap_or("");
            let entry = &review[project][id];
            let current = entry["clip_sha256"] == clip["sha256"];
            let status = entry["status"].as_str().unwrap_or("pending");
            match status {
                "approved" if current => approved += 1,
                "changes" => {}
                _ => open.push(id),
            }
            let note = entry["note"].as_str().unwrap_or("").trim();
            if status == "changes" || !note.is_empty() {
                let what = if status == "changes" { "change" } else { "note" };
                said.push(format!("- {what} {id}{}: {}", if current { "" } else { " (made again since)" }, if note.is_empty() { "no reason given" } else { note }));
            }
        }
        println!("{project}: {approved} of {} approved", count(clips.len(), "clip"));
        said.iter().for_each(|s| println!("{s}"));
        if !open.is_empty() {
            println!("- not reviewed: {}", open.join(", "));
        }
    }
    Ok(())
}

/// The page, showing the mockup in one folder at a time.
pub struct Page(Mutex<PathBuf>);

impl Page {
    pub fn new(folder: PathBuf) -> Self {
        Page(Mutex::new(folder))
    }
    fn folder(&self) -> MutexGuard<'_, PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Changes when another mockup is shown or this one is made again.
    fn version(&self) -> String {
        let folder = self.folder();
        let time = fs::metadata(folder.join(FILM)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis());
        format!("{time} {}", folder.display())
    }

    fn decide(&self, entry: &Value) -> Result<Value> {
        // One decision at a time, so none is lost.
        let folder = self.folder();
        let film = load(&folder.join(FILM))?;
        let find = |list: &Value, key: &str, id: &Value| list.as_array().into_iter().flatten().find(|v| v[key] == *id && !id.is_null()).cloned();
        let chapter = find(&film["chapters"], "project_id", &entry["project_id"]).ok_or("there is no such chapter")?;
        let clip = find(&chapter["clips"], "id", &entry["clip_id"]).ok_or("there is no such clip")?;
        let status = entry["status"].as_str().filter(|s| ["pending", "approved", "changes"].contains(s)).ok_or("choose approved, changes or pending")?;
        if entry["clip_sha256"] != clip["sha256"] {
            return Err("this clip was made again. Reload the page".into());
        }
        let note: String = entry["note"].as_str().unwrap_or("").chars().take(4000).collect();
        let mut review = decisions(&folder)?;
        review[chapter["project_id"].as_str().unwrap_or("")][clip["id"].as_str().unwrap_or("")] = json!({ "status": status, "note": note, "clip_sha256": clip["sha256"] });
        save(&folder.join(REVIEW), serde_json::to_string_pretty(&review).map_err(|e| e.to_string())?.as_bytes())?;
        Ok(review)
    }
}

impl Tool for Page {
    fn state(&self) -> (String, bool) {
        (self.folder().display().to_string(), false)
    }

    fn reply(&self, request: &Request) -> Result<Reply> {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => Ok(Reply::Bytes("text/html; charset=utf-8", Arc::new(PAGE.into()))),
            ("GET", "/api/news") => Ok(Reply::Json(200, json!({ "version": self.version() }))),
            ("GET", "/api/film") => {
                let version = self.version();
                let folder = self.folder();
                Ok(Reply::Json(200, json!({ "version": version, "film": load(&folder.join(FILM))?, "review": decisions(&folder)? })))
            }
            ("POST", "/api/review") => Ok(Reply::Json(200, self.decide(&request.body)?)),
            ("POST", "/api/open") => {
                *self.folder() = PathBuf::from(request.body["folder"].as_str().ok_or("name a folder")?);
                Ok(Reply::Json(200, json!({ "ok": true })))
            }
            ("GET", path) => {
                // Names here are hashes, so nothing else can be asked for.
                let Some((name, kind)) = path.strip_prefix("/media/").and_then(|n| Some((n, n.split_once('.')?))).filter(|(_, (n, e))| n.chars().chain(e.chars()).all(|c| c.is_ascii_alphanumeric())) else { return Ok(Reply::Missing) };
                let kind = match kind.1 { "wav" => "audio/wav", "flac" => "audio/flac", "mp3" => "audio/mpeg", "ogg" => "audio/ogg", "m4a" => "audio/mp4", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", _ => "application/octet-stream" };
                Ok(Reply::File(kind, self.folder().join("media").join(name)))
            }
            _ => Ok(Reply::Missing),
        }
    }
}
