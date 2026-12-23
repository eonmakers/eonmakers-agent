//! `eon cut`: delete parts of a video in the browser. A lossless save joins the kept parts without
//! re-encoding, so its cuts fall on keyframes. A frame-accurate save re-encodes the whole video.
use crate::web::{self, Reply, Request, Tool};
use crate::{Result, ffmpeg};
use base64::Engine;
use clap::{Args, ValueEnum};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;
use std::{env, fs};

const PAGE: &str = include_str!("cut.html");
const EPS: f64 = 1e-6;
const VIDEOS: [&str; 3] = ["mp4", "m4v", "mov"];

#[derive(Args)]
pub struct Options {
    /// Video to edit. Without one, pick it on the page
    input: Option<PathBuf>,
    /// Where to save. Usually over INPUT
    output: Option<PathBuf>,
    /// Folder to pick a video from
    #[arg(long, value_name = "FOLDER")]
    dir: Option<PathBuf>,
    /// How to save. Can be changed on the page
    #[arg(long, value_enum, default_value = "copy")]
    mode: Mode,
    #[command(flatten)]
    web: web::Options,
}

#[derive(Clone, Copy, PartialEq, Debug, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    /// Lossless and fast. Cuts move to the nearest keyframe
    Copy,
    /// Cuts on any frame. Slower, and re-encodes the video
    Reencode,
}
impl Mode {
    fn name(self) -> &'static str {
        if self == Mode::Copy { "copy" } else { "reencode" }
    }
}

pub fn run(options: Options) -> Result<()> {
    ffmpeg::need()?;
    let input = options.input.as_deref().map(real).transpose()?;
    if let Some(input) = &input && !input.is_file() {
        return Err(format!("{} is not a file", input.display()));
    }
    let output = options.output.as_deref().map(|p| real(p).or_else(|_| std::path::absolute(p).map_err(|e| e.to_string()))).transpose()?;
    let dir = options.dir.as_deref().map(real).transpose()?;
    if let Some(dir) = &dir && !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    if options.web.serving() {
        return options.web.serve(Cutter::new(input, output, dir, options.mode)?);
    }
    let mut args = vec!["cut".to_string(), "--mode".into(), options.mode.name().into()];
    if let Some(dir) = &dir {
        args.push(format!("--dir={}", text(dir)?));
    }
    for path in [&input, &output].into_iter().flatten() {
        args.push(text(path)?.into());
    }
    let open = input.map(|input| Ok::<_, String>(json!({ "path": text(&input)?, "output": output.as_deref().map(text).transpose()?, "mode": options.mode.name() }))).transpose()?;
    web::show("cut", &options.web, &args, open.as_ref())
}

// ---------------------------------------------------------------- paths

/// The full path, with links followed.
fn real(path: &Path) -> Result<PathBuf> {
    let path = match (path.strip_prefix("~"), env::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    };
    let full = fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Windows gives \\?\C:\..., which other programs do not all accept.
    Ok(match full.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| s.as_bytes().get(1) == Some(&b':')) {
        Some(plain) => PathBuf::from(plain),
        None => full,
    })
}

fn text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| format!("{}: this name cannot be used", path.display()))
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn is_video(path: &Path) -> bool {
    path.extension().is_some_and(|e| VIDEOS.iter().any(|v| e.eq_ignore_ascii_case(v)))
}

// ---------------------------------------------------------------- reading a video

#[derive(Debug, Default)]
struct Info {
    duration: f64,
    start: f64,
    fps: f64,
    width: Value,
    height: Value,
    video_codec: Value,
    audio_codecs: Vec<Value>,
    audio_start: f64,
    /// When each keyframe is shown and when it is decoded, in seconds.
    keyframes: Vec<(f64, f64)>,
}

fn round6(value: f64) -> f64 {
    format!("{value:.6}").parse().unwrap_or(value)
}

fn number(value: &Value) -> Option<f64> {
    value.as_str()?.parse().ok()
}

fn rate(value: &Value) -> Option<f64> {
    let (n, d) = value.as_str()?.split_once('/')?;
    let rate = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
    (rate.is_finite() && rate > 0.0).then_some(rate)
}

fn probe(path: &Path) -> Result<Info> {
    let path = text(path)?;
    let raw = ffmpeg::run("ffprobe", ["-v", "error", "-show_entries", "format=duration,start_time:stream=codec_type,codec_name,width,height,start_time,avg_frame_rate,r_frame_rate", "-of", "json", path])?;
    let data: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let streams = data["streams"].as_array().cloned().unwrap_or_default();
    let video = streams.iter().find(|s| s["codec_type"] == "video").ok_or_else(|| format!("{path} has no video in it"))?;
    let audio: Vec<_> = streams.iter().filter(|s| s["codec_type"] == "audio").collect();
    let start = number(&data["format"]["start_time"]).unwrap_or(0.0);
    // Packets are listed without decoding, so this is fast for long videos too.
    let packets = ffmpeg::run("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pts_time,dts_time,flags", "-of", "compact=p=0", path])?;
    let mut keyframes: Vec<(f64, f64)> = vec![];
    for line in String::from_utf8_lossy(&packets).lines() {
        let fields: HashMap<_, _> = line.split('|').filter_map(|part| part.split_once('=')).collect();
        if !fields.get("flags").is_some_and(|f| f.contains('K')) {
            continue;
        }
        let at = |field| fields.get(field).and_then(|v: &&str| v.parse::<f64>().ok()).map(|v| v - start);
        if let Some(shown) = at("pts_time") {
            keyframes.push((round6(shown), round6(at("dts_time").unwrap_or(shown))));
        }
    }
    keyframes.sort_by(|a, b| a.0.total_cmp(&b.0));
    keyframes.dedup_by(|a, b| a.0 == b.0);
    if keyframes.is_empty() {
        keyframes.push((0.0, 0.0));
    }
    Ok(Info {
        duration: number(&data["format"]["duration"]).ok_or_else(|| format!("{path} does not say how long it is"))?,
        start,
        fps: rate(&video["avg_frame_rate"]).or_else(|| rate(&video["r_frame_rate"])).unwrap_or(25.0),
        width: video["width"].clone(),
        height: video["height"].clone(),
        video_codec: video["codec_name"].clone(),
        audio_codecs: audio.iter().map(|s| s["codec_name"].clone()).collect(),
        audio_start: audio.first().map_or(0.0, |s| number(&s["start_time"]).unwrap_or(start) - start),
        keyframes,
    })
}

/// The loudness of the first sound track, as one 0 to 255 peak for each small step of time.
fn wave(path: &Path, info: &Info) -> Result<Value> {
    const SAMPLES: usize = 8000;
    if info.audio_codecs.is_empty() {
        return Ok(json!({ "rate": 0, "offset": 0.0, "bins": 0, "peaks": "" }));
    }
    // Fine enough for the closest zoom, and limited for long videos.
    let rate = ((600_000.0 / info.duration.max(0.001)) as usize).clamp(10, 400);
    let step = SAMPLES / rate;
    let raw = ffmpeg::run("ffmpeg", ["-v", "error", "-i", text(path)?, "-map", "0:a:0", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])?;
    let peaks: Vec<u8> = raw[..raw.len() / 2 * 2].chunks(step * 2)
        .map(|chunk| chunk.chunks(2).map(|s| i32::from(i16::from_le_bytes([s[0], s[1]])).abs()).max().unwrap_or(0))
        .map(|peak| (peak * 255 / 32767).min(255) as u8).collect();
    Ok(json!({ "rate": SAMPLES as f64 / step as f64, "offset": info.audio_start, "bins": peaks.len(), "peaks": base64::engine::general_purpose::STANDARD.encode(peaks) }))
}

// ---------------------------------------------------------------- planning

type Span = (f64, f64);

/// Move a cut's edge to where this kind of save can cut.
fn snap(at: f64, info: &Info, mode: Mode) -> f64 {
    let at = at.clamp(0.0, info.duration);
    if mode == Mode::Copy {
        let ends = [0.0, round6(info.duration)];
        let mut points: Vec<f64> = info.keyframes.iter().map(|k| k.0).chain(ends).filter(|p| *p <= info.duration + EPS).collect();
        points.sort_by(f64::total_cmp);
        return points.into_iter().min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(0.0);
    }
    if (info.duration - at).abs() < 0.5 / info.fps { info.duration } else { ((at * info.fps).round_ties_even() / info.fps).min(info.duration) }
}

/// Snap, order and merge cuts. One that snaps to nothing is dropped.
fn merge(cuts: &[Span], info: &Info, mode: Mode) -> Vec<Span> {
    let mut cuts: Vec<Span> = cuts.iter().map(|c| (snap(c.0, info, mode), snap(c.1, info, mode))).map(|(a, b)| (a.min(b), a.max(b))).filter(|(a, b)| b - a > EPS).collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut merged: Vec<Span> = vec![];
    for (from, to) in cuts {
        match merged.last_mut() {
            Some(last) if from <= last.1 + EPS => last.1 = last.1.max(to),
            _ => merged.push((from, to)),
        }
    }
    merged
}

/// What is left between merged cuts.
fn kept(cuts: &[Span], duration: f64) -> Vec<Span> {
    let starts = std::iter::once(0.0).chain(cuts.iter().map(|c| c.1));
    let ends = cuts.iter().map(|c| c.0).chain([duration]);
    starts.zip(ends).filter(|(a, b)| b - a > EPS).collect()
}

/// Lists that make ffmpeg read the kept parts straight from the video: one for the picture, one for the sound.
///
/// A kept part starts on a keyframe. Its picture ends just before the time when the next keyframe is
/// *decoded*, so no frame is lost and that keyframe cannot come twice. The half frame allows for rounding.
/// Both lists give the same length for each part, so sound and picture stay together.
fn lists(path: &str, kept: &[Span], info: &Info) -> [String; 2] {
    let file = path.replace('\'', r"'\''");
    [true, false].map(|picture| {
        let mut list = "ffconcat version 1.0\n".to_string();
        for (from, to) in kept {
            list += &format!("file '{file}'\n");
            if *from > EPS {
                list += &format!("inpoint {:.6}\n", from + info.start);
            }
            if *to < info.duration - EPS {
                let decoded = info.keyframes.iter().find(|k| k.0 == round6(*to)).map_or(*to, |k| k.1) - 0.5 / info.fps;
                list += &format!("outpoint {:.6}\n", if picture { decoded } else { *to } + info.start);
            }
            list += &format!("duration {:.6}\n", to - from);
        }
        list
    })
}

// ---------------------------------------------------------------- saving

/// Removed when dropped.
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn save(from: &Path, to: &Path, cuts: &[Span], info: &Info, mode: Mode) -> Result<Value> {
    let cuts = merge(cuts, info, mode);
    if cuts.is_empty() {
        return Err("nothing is cut. A lossless save moves cuts to keyframes, so a short one can vanish".into());
    }
    let kept = kept(&cuts, info.duration);
    if kept.is_empty() {
        return Err("the cuts remove the whole video".into());
    }
    let folder = to.parent().ok_or("there is no folder to save in")?;
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // Written beside the result and renamed at the end, so a failed save damages nothing.
    let stem = to.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mov = to.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov"));
    let part = Temporary(folder.join(format!(".{stem}.eon-tmp.{}", if mov { "mov" } else { "mp4" })));
    let sound = !info.audio_codecs.is_empty();
    let mut args: Vec<String> = ["-hide_banner", "-v", "error", "-y"].map(String::from).into();
    let mut add = |more: &[&str]| args.extend(more.iter().map(|s| s.to_string()));
    let mut parts = vec![];
    if mode == Mode::Copy {
        let id = crate::api::random_hex(8)?;
        for (kind, list) in ["picture", "sound"].iter().zip(lists(text(from)?, &kept, info)) {
            if *kind == "sound" && !sound {
                continue;
            }
            let path = Temporary(env::temp_dir().join(format!("eon-cut-{id}-{kind}.ffconcat")));
            fs::write(&path.0, list).map_err(|e| format!("{}: {e}", path.0.display()))?;
            add(&["-f", "concat", "-safe", "0", "-i", text(&path.0)?]);
            parts.push(path);
        }
        add(&["-map", "0:v:0"]);
        if sound {
            add(&["-map", "1:a"]);
        }
        // Without -copyts, ffmpeg moves the sound about one audio frame off the picture at every save.
        add(&["-c", "copy", "-copyts"]);
    } else {
        let half = 0.5 / info.fps;
        let keep = kept.iter().map(|(a, b)| format!("between(t,{:.6},{:.6})", (a - half).max(0.0), b - half)).collect::<Vec<_>>().join("+");
        let mut graph = format!("[0:v:0]select='{keep}',setpts=N/FRAME_RATE/TB[v]");
        if sound {
            graph += &format!(";[0:a:0]aselect='{keep}',asetpts=N/SR/TB[a]");
        }
        add(&["-i", text(from)?, "-filter_complex", &graph, "-map", "[v]"]);
        if sound {
            add(&["-map", "[a]"]);
        }
        add(&["-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p", "-r", &format!("{:.6}", info.fps)]);
        if sound {
            add(&["-c:a", "aac", "-b:a", "192k"]);
        }
    }
    add(&["-movflags", "+faststart", "-f", if mov { "mov" } else { "mp4" }, text(&part.0)?]);
    ffmpeg::run("ffmpeg", &args)?;
    fs::rename(&part.0, to).map_err(|e| format!("{}: {e}", to.display()))?;
    let removed: f64 = cuts.iter().map(|(a, b)| b - a).sum();
    Ok(json!({ "output": to.to_string_lossy(), "mode": mode.name(), "cuts": cuts, "kept": kept, "removed_seconds": round6(removed) }))
}

// ---------------------------------------------------------------- the page

/// The video that is open. Replaced whole, so that work on the old one is not disturbed.
#[derive(Clone)]
struct Open {
    version: u64,
    from: PathBuf,
    to: PathBuf,
    info: Arc<Info>,
    saved: Option<Value>,
}

struct State {
    open: Option<Open>,
    version: u64,
    mode: Mode,
    dir: PathBuf,
    /// Cuts marked on the page and not saved yet, so that another tab can go on with them.
    marks: Value,
    /// The newest tab. Older ones step aside.
    tab: String,
}

/// By version, milliseconds and height.
type Frames = HashMap<(u64, u64, u32), Arc<Vec<u8>>>;

struct Cutter {
    state: Mutex<State>,
    saving: Mutex<()>,
    frames: Mutex<Frames>,
    waves: Mutex<Option<(u64, Value)>>,
    /// Pictures being made now.
    busy: (Mutex<usize>, Condvar),
}

fn hold<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cutter {
    fn new(input: Option<PathBuf>, output: Option<PathBuf>, dir: Option<PathBuf>, mode: Mode) -> Result<Self> {
        let dir = match dir.or_else(|| input.as_ref()?.parent().map(Path::to_path_buf)) {
            Some(dir) => dir,
            None => real(Path::new("."))?,
        };
        let state = State { open: None, version: 0, mode, dir, marks: Value::Null, tab: String::new() };
        let cutter = Cutter { state: Mutex::new(state), saving: Mutex::new(()), frames: Mutex::default(), waves: Mutex::default(), busy: Default::default() };
        if let Some(input) = input {
            let info = probe(&input)?;
            let to = output.unwrap_or_else(|| input.clone());
            cutter.put(input, to, info, None);
        }
        Ok(cutter)
    }

    fn put(&self, from: PathBuf, to: PathBuf, info: Info, saved: Option<Value>) {
        let mut state = hold(&self.state);
        state.version += 1;
        state.marks = Value::Null;
        state.open = Some(Open { version: state.version, from, to, info: Arc::new(info), saved });
        hold(&self.frames).clear();
    }

    fn opened(&self) -> Result<Open> {
        hold(&self.state).open.clone().ok_or_else(|| "no video is open".into())
    }

    fn info(&self) -> Value {
        let state = hold(&self.state);
        let Some(open) = &state.open else {
            return json!({ "loaded": false, "mode": state.mode.name(), "version": state.version, "dir": state.dir.to_string_lossy() });
        };
        let (from, to, info) = (&open.from, &open.to, &open.info);
        let folder = |p: &Path| p.parent().unwrap_or(p).to_string_lossy().into_owned();
        json!({
            "loaded": true, "dir": folder(from), "name": name(from), "input": from.to_string_lossy(),
            "output": to.to_string_lossy(), "output_name": name(to), "output_dir": folder(to), "overwrite": from == to,
            "duration": info.duration, "fps": info.fps, "width": info.width, "height": info.height,
            "video_codec": info.video_codec, "audio_codecs": info.audio_codecs, "keyframes": info.keyframes.iter().map(|k| k.0).collect::<Vec<_>>(),
            "mode": state.mode.name(), "version": open.version, "saved": open.saved, "marks": state.marks,
        })
    }

    /// Show another video. Cuts that are not saved are kept unless `discard` is set.
    fn open(&self, body: &Value) -> Result<Reply> {
        let path = real(Path::new(body["path"].as_str().unwrap_or("")))?;
        if !path.is_file() {
            return Err(format!("{} is not a file", path.display()));
        }
        let to = body["output"].as_str().map_or_else(|| path.clone(), PathBuf::from);
        let mode = Mode::deserialize(&body["mode"]).ok();
        {
            let mut state = hold(&self.state);
            if let Some(open) = &state.open && !state.marks.is_null() && body["discard"] != true {
                if open.from == path && open.to == to {
                    // The same video: a new tab goes on with the same cuts.
                    drop(state);
                    return Ok(Reply::Json(200, self.info()));
                }
                return Err(format!("{} has cuts that are not saved. Ask the user to save or remove them. Use --new only if they ask for a second page", name(&open.from)));
            }
            if let Some(mode) = mode {
                state.mode = mode;
            }
        }
        let info = probe(&path).map_err(|e| format!("{} cannot be opened: {e}", name(&path)))?;
        println!("opened {}", path.display());
        self.put(path, to, info, None);
        Ok(Reply::Json(200, self.info()))
    }

    fn save(&self, body: &Value) -> Result<Reply> {
        let _one = hold(&self.saving);
        let open = self.opened()?;
        if body["version"] != open.version {
            return Err("another video was opened since. Reload this page".into());
        }
        let mode = Mode::deserialize(&body["mode"]).map_err(|_| "the save mode must be copy or reencode")?;
        let cuts: Option<Vec<Span>> = body["cuts"].as_array().and_then(|list| list.iter().map(|c| Some((c["start"].as_f64()?, c["end"].as_f64()?))).collect());
        let to = target(&open.to, body["name"].as_str().unwrap_or(""))?;
        if to != open.to && to.exists() && body["replace"] != true {
            return Ok(Reply::Json(409, json!({ "error": format!("{} already exists in {}", name(&to), to.parent().unwrap_or(&to).display()), "exists": true })));
        }
        let mut done = save(&open.from, &to, &cuts.ok_or("the cuts could not be read")?, &open.info, mode)?;
        let info = probe(&to)?;
        done["duration"] = info.duration.into();
        println!("saved {}, {} s shorter", to.display(), done["removed_seconds"]);
        hold(&self.state).mode = mode;
        self.put(to.clone(), to, info, Some(done.clone()));
        Ok(Reply::Json(200, done))
    }

    /// One frame as a JPEG. Kept in memory while its video is open.
    fn frame(&self, query: &HashMap<String, String>) -> Result<Reply> {
        let open = self.opened()?;
        let number = |key: &str, usual: f64| query.get(key).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(usual);
        let at = number("t", 0.0).clamp(0.0, (open.info.duration - 1.0 / open.info.fps).max(0.0));
        let height = number("h", 90.0).clamp(16.0, 1080.0) as u32;
        let key = (open.version, (at * 1000.0).round() as u64, height);
        if let Some(found) = hold(&self.frames).get(&key) {
            return Ok(Reply::Bytes("image/jpeg", found.clone()));
        }
        // A browser asks for many at once. Four at a time leaves the computer usable.
        let (count, free) = &self.busy;
        *free.wait_while(hold(count), |n| *n >= 4).unwrap_or_else(PoisonError::into_inner) += 1;
        // ffmpeg gives the first frame at or after a time. A quarter frame earlier is sure to reach the last one.
        let seek = (at - 0.25 / open.info.fps).max(0.0) + open.info.start;
        let made = ffmpeg::run("ffmpeg", ["-hide_banner", "-v", "error", "-ss", &format!("{seek:.6}"), "-i", text(&open.from)?, "-frames:v", "1", "-vf", &format!("scale=-2:{height}"), "-q:v", "4", "-f", "image2pipe", "-c:v", "mjpeg", "-"]);
        *hold(count) -= 1;
        free.notify_one();
        let picture = Arc::new(made?);
        if picture.is_empty() {
            return Err("there is no picture at that time".into());
        }
        let mut frames = hold(&self.frames);
        if frames.values().map(|f| f.len()).sum::<usize>() > 128 * 1024 * 1024 {
            frames.clear();
        }
        frames.insert(key, picture.clone());
        Ok(Reply::Bytes("image/jpeg", picture))
    }

    fn wave(&self) -> Result<Reply> {
        let open = self.opened()?;
        let mut waves = hold(&self.waves);
        if waves.as_ref().is_none_or(|w| w.0 != open.version) {
            *waves = Some((open.version, wave(&open.from, &open.info)?));
        }
        Ok(Reply::Json(200, waves.as_ref().map(|w| w.1.clone()).unwrap_or_default()))
    }

    fn browse(&self, dir: Option<&String>) -> Result<Reply> {
        let (start, current) = {
            let state = hold(&self.state);
            let open = state.open.as_ref().map(|o| o.from.clone());
            (open.as_ref().and_then(|p| p.parent()).unwrap_or(&state.dir).to_path_buf(), open)
        };
        let mut listed = browse(&dir.map_or(Ok(start), |d| real(Path::new(d)))?)?;
        listed["current"] = current.map(|p| p.to_string_lossy().into_owned()).into();
        Ok(Reply::Json(200, listed))
    }
}

/// Where to save: the usual place, or another name in the same folder.
fn target(usual: &Path, wanted: &str) -> Result<PathBuf> {
    let wanted = wanted.trim();
    if wanted.is_empty() || wanted == name(usual) {
        return Ok(usual.to_path_buf());
    }
    if wanted.contains(['/', '\\', ':']) || wanted == "." || wanted == ".." {
        return Err(format!("{wanted} is not a file name"));
    }
    let ending = usual.extension().map_or("mp4".into(), |e| e.to_string_lossy());
    Ok(usual.with_file_name(if is_video(Path::new(wanted)) { wanted.to_string() } else { format!("{wanted}.{ending}") }))
}

/// The folders and videos in a folder.
fn browse(dir: &Path) -> Result<Value> {
    let mut found = vec![];
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let path = entry.path();
        let name = name(&path);
        let Ok(about) = fs::metadata(&path) else { continue };
        if name.starts_with('.') || !(about.is_dir() || is_video(&path)) {
            continue;
        }
        let mut item = json!({ "name": name, "path": path.to_string_lossy(), "type": if about.is_dir() { "dir" } else { "video" } });
        if about.is_file() {
            item["size"] = about.len().into();
            item["mtime"] = about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0.0, |t| t.as_secs_f64()).into();
        }
        found.push((!about.is_dir(), name.to_lowercase(), item));
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    Ok(json!({ "dir": dir.to_string_lossy(), "parent": dir.parent().map(|p| p.to_string_lossy()), "entries": found.into_iter().map(|f| f.2).collect::<Vec<_>>() }))
}

impl Tool for Cutter {
    fn state(&self) -> (String, bool) {
        let state = hold(&self.state);
        let unsaved = !state.marks.is_null();
        let line = match &state.open {
            None => "no video open".into(),
            Some(open) if unsaved => format!("{}, with cuts not saved", open.from.display()),
            Some(open) if open.saved.is_some() => format!("{}, saved", open.from.display()),
            Some(open) => format!("{}, no cuts", open.from.display()),
        };
        (line, unsaved)
    }

    fn reply(&self, request: &Request) -> Result<Reply> {
        let body = &request.body;
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => Ok(Reply::Bytes("text/html; charset=utf-8", Arc::new(PAGE.into()))),
            ("GET", "/api/info") => {
                if let Some(tab) = request.query.get("tab") {
                    hold(&self.state).tab = tab.clone();
                }
                Ok(Reply::Json(200, self.info()))
            }
            ("GET", "/api/news") => {
                let state = hold(&self.state);
                Ok(Reply::Json(200, json!({ "version": state.version, "tab": state.tab })))
            }
            ("POST", "/api/marks") => {
                let mut state = hold(&self.state);
                if body["version"] == state.version && body["tab"] == state.tab.as_str() {
                    state.marks = body["marks"].clone();
                }
                Ok(Reply::Json(200, json!({ "ok": true })))
            }
            ("GET", "/api/browse") => self.browse(request.query.get("dir")),
            ("GET", "/video") => {
                let open = self.opened()?;
                let mov = open.from.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov"));
                Ok(Reply::File(if mov { "video/quicktime" } else { "video/mp4" }, open.from))
            }
            ("GET", "/wave") => self.wave(),
            ("GET", "/frame") => self.frame(&request.query),
            ("POST", "/api/open") => self.open(body),
            ("POST", "/api/save") => self.save(body),
            _ => Ok(Reply::Missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 s at 24 frames a second, with a keyframe every 2 s that decodes two frames early.
    fn info() -> Info {
        Info { duration: 10.0, fps: 24.0, audio_codecs: vec!["aac".into()], keyframes: [0.0, 2.0, 4.0, 6.0, 8.0].map(|k| (k, round6(k - 2.0 / 24.0))).into(), ..Info::default() }
    }

    #[test]
    fn edges_move_to_where_a_save_can_cut() {
        for (at, copy, reencode) in [(2.9, 2.0, 70.0 / 24.0), (3.1, 4.0, 74.0 / 24.0), (9.4, 10.0, 226.0 / 24.0), (-3.0, 0.0, 0.0), (9.99, 10.0, 10.0), (3.0, 2.0, 3.0)] {
            assert_eq!(snap(at, &info(), Mode::Copy), copy, "{at}");
            assert!((snap(at, &info(), Mode::Reencode) - reencode).abs() < 1e-9, "{at}");
        }
    }

    #[test]
    fn cuts_merge_and_empty_ones_go() {
        assert_eq!(merge(&[(8.2, 5.9), (1.9, 4.1), (3.5, 6.1), (8.6, 8.9)], &info(), Mode::Copy), [(2.0, 8.0)]);
        assert_eq!(kept(&[(2.0, 4.0), (6.0, 10.0)], 10.0), [(0.0, 2.0), (4.0, 6.0)]);
        assert_eq!(kept(&[(0.0, 4.0)], 10.0), [(4.0, 10.0)]);
        assert!(kept(&[(0.0, 10.0)], 10.0).is_empty());
    }

    #[test]
    fn the_picture_ends_before_the_next_keyframe_is_decoded() {
        let [picture, sound] = lists("/x/it's.mp4", &[(0.0, 2.0), (6.0, 10.0)], &info());
        assert!(picture.contains(r"file '/x/it'\''s.mp4'"));
        assert!(picture.contains(&format!("outpoint {:.6}\n", round6(2.0 - 2.0 / 24.0) - 0.5 / 24.0)));
        assert!(sound.contains("outpoint 2.000000\n") && sound.contains("inpoint 6.000000\n"));
        assert_eq!(picture.matches("outpoint").count(), 1, "the last part runs to the end");
    }

    #[test]
    fn a_new_name_stays_in_the_folder() {
        let usual = Path::new("films").join("episode.mp4");
        for (wanted, expected) in [("", "episode.mp4"), ("episode.mp4", "episode.mp4"), (" short cut ", "short cut.mp4"), ("short.mov", "short.mov"), ("v1.2", "v1.2.mp4")] {
            assert_eq!(target(&usual, wanted).unwrap(), Path::new("films").join(expected));
        }
        for bad in ["../x.mp4", "a/b.mp4", "..", r"a\b", "C:x.mp4"] {
            assert!(target(&usual, bad).is_err(), "{bad}");
        }
    }
}
