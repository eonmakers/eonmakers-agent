//! `eon motion`: explainer videos made of moving graphics or whiteboard drawings, timed to a voice or a song.
mod board;
mod effects;
mod look;
mod music;
mod plan;
mod sound;
mod stage;
mod tone;

use crate::film::{schema, takes::save};
use crate::picture::{self, Cell, Picture};
use crate::{Result, ffmpeg};
use clap::{Args, Subcommand};
use plan::{Plan, Timeline};
use serde_json::json;
use stage::{Film, Stage};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// Start a folder with a small plan and page that work
    New {
        folder: PathBuf,
        /// Start a whiteboard video, which needs no page
        #[arg(long)]
        board: bool,
    },
    /// Check a plan, before anything is made
    Check { plan: PathBuf },
    /// List what a plan can hold, or one part of it, such as scenes.sfx
    Fields { part: Option<String> },
    /// Record the voice, add music and effects, and work out the timing
    Sound { plan: PathBuf },
    /// Say when words are spoken, from the start of their scene and of the video
    When { plan: PathBuf, line: String, phrase: Option<String> },
    /// Look at moments of the video before making it
    Stills(Stills),
    /// Make the video, its captions and its cover picture
    Render(Render),
    /// Make a picture or a silent clip of any HTML page
    Page(OnePage),
}

#[derive(Args)]
pub struct Source {
    plan: PathBuf,
    /// The page that draws the video. A whiteboard needs none [default: scene.html beside the plan]
    #[arg(long)]
    page: Option<PathBuf>,
}
#[derive(Args)]
pub struct Stills {
    #[command(flatten)]
    source: Source,
    /// The sheet to write
    #[arg(long, default_value = "stills.jpg")]
    out: PathBuf,
    /// Moments to look at, in seconds. Without it, the middle and end of every scene
    #[arg(long, value_delimiter = ',')]
    at: Vec<f64>,
    /// Width of each picture on the sheet
    #[arg(long, default_value_t = 640)]
    width: u32,
}
#[derive(Args)]
pub struct Render {
    #[command(flatten)]
    source: Source,
    /// The video to write, such as final.mp4
    #[arg(long)]
    out: PathBuf,
    /// Draw only these scenes again, and keep the others from the last time
    #[arg(long, value_delimiter = ',', value_name = "SCENES")]
    only: Vec<String>,
    /// The moment of the cover picture, in seconds [default: the end of the first scene]
    #[arg(long)]
    cover: Option<f64>,
    /// The largest file that is allowed, in MB
    #[arg(long, value_name = "MB")]
    max_size: Option<f64>,
}
#[derive(Args)]
pub struct OnePage {
    html: PathBuf,
    /// A picture such as card.png, or a clip such as demo.mp4
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// How long a clip lasts
    #[arg(long, default_value_t = 5.0)]
    seconds: f64,
    /// The moment of a picture, in seconds
    #[arg(long, default_value_t = 0.0)]
    at: f64,
    /// Draw a picture this many times larger, for sharp print
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=4))]
    scale: u32,
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::New { folder, board } => new(&folder, board),
        Command::Check { plan } => check(&Plan::read(&plan)?),
        Command::Fields { part } => schema::fields(&plan::SCHEMA, part.as_deref()).map(|t| print!("{t}")),
        Command::Sound { plan } => sound::run(&Plan::read(&plan)?),
        Command::When { plan, line, phrase } => when(&Plan::read(&plan)?.timeline()?, &line, phrase.as_deref()),
        Command::Stills(o) => stills(&o),
        Command::Render(o) => render(&o),
        Command::Page(o) => page(&o),
    }
}

fn new(folder: &Path, board: bool) -> Result<()> {
    let plan = folder.join("plan.json");
    if plan.exists() {
        return Err(format!("{} already exists", plan.display()));
    }
    save(&plan, if board { include_bytes!("board.json") } else { include_bytes!("starter.json") })?;
    println!("{}: an example to change", plan.display());
    if !board {
        save(&folder.join("scene.html"), include_bytes!("starter.html"))?;
        println!("{}: draws the example. Its kit has titles, steps, flows and callouts", folder.join("scene.html").display());
    }
    Ok(())
}

fn check(plan: &Plan) -> Result<()> {
    let seconds = plan.estimate();
    let count = crate::film::plan::count;
    println!("{}: {}, {}, about {seconds:.0} s", plan.title, count(plan.scenes.len(), "scene"), count(plan.lines().count(), "line"));
    if seconds > plan::LONGEST {
        println!("- the most is {:.0} s. Shorten the words, or make two parts", plan::LONGEST);
    }
    let missing = plan.missing();
    if !missing.is_empty() {
        println!("- still to make: {}", missing.join(", "));
    }
    if plan.sfx.mode.as_deref() != Some("none") && plan.scenes.iter().all(|s| s.sfx.is_empty()) {
        println!("- no scene has a sound effect. One for each thing that moves makes a video feel finished");
    }
    Ok(())
}

fn when(timeline: &Timeline, line: &str, phrase: Option<&str>) -> Result<()> {
    let (scene, said) = timeline.scenes.iter().find_map(|s| Some((s, s.lines.iter().find(|l| l.id == line)?))).ok_or_else(|| format!("there is no line {line}"))?;
    let at = said.phrase(phrase).ok_or_else(|| format!("line {line} does not say \"{}\"", phrase.unwrap_or_default()))?;
    println!("{:.2} s into scene {}, which lasts {:.2} s. {at:.2} s into the video", at - scene.start, scene.id, scene.end - scene.start);
    Ok(())
}

/// The page of a plan, ready to draw.
fn stage(source: &Source) -> Result<(Plan, Timeline, Stage)> {
    let plan = Plan::read(&source.plan)?;
    let missing = plan.missing();
    if !missing.is_empty() {
        return Err(format!("these files are missing: {}", missing.join(", ")));
    }
    let timeline = plan.timeline()?;
    for s in &plan.scenes {
        for c in &s.clips {
            let (file, length) = (plan.file(&c.file), crate::media::length(&plan.file(&c.file))?);
            if c.r#in + c.duration * c.rate > length + 0.001 {
                return Err(format!("scene {}: {} lasts {length:.2} s, and the plan plays it to {:.2} s", s.id, c.file, c.r#in + c.duration * c.rate));
            }
            ready(&file)?;
        }
    }
    let stage = if plan.board() {
        plan.assets.iter().filter(|a| a.kind == "clip").try_for_each(|a| ready(&plan.file(&a.file)))?;
        Stage { file: board::page(&plan, &timeline)?, width: 1920, height: 1080, fps: plan.fps, motion: json!({}) }
    } else {
        let file = source.page.clone().unwrap_or_else(|| plan.file("scene.html"));
        if !file.is_file() {
            return Err(format!("{} is missing. It draws the video. Start one with eon motion new", file.display()));
        }
        Stage { file, width: plan.width, height: plan.height, fps: plan.fps, motion: json!({ "timeline": timeline, "plan": plan.raw, "width": plan.width, "height": plan.height }) }
    };
    Ok((plan, timeline, stage))
}

/// A browser moves through a video only if its index comes first. Rewrite one that has it last, without changing its picture.
fn ready(clip: &Path) -> Result<()> {
    let raw = fs::read(clip).map_err(|e| format!("{}: {e}", clip.display()))?;
    let mut at = 0;
    while let Some(head) = raw.get(at..at + 16) {
        let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        match &head[4..8] {
            b"mdat" => break,
            b"moov" => return Ok(()),
            _ => {}
        }
        let size = if size == 1 { u64::from_be_bytes(head[8..16].try_into().unwrap_or_default()) as usize } else { size };
        if size < 8 {
            return Ok(());
        }
        at += size;
    }
    if raw.get(at + 4..at + 8) != Some(b"mdat") {
        return Ok(());
    }
    let part = clip.with_extension("eon-part.mp4");
    let args = ["-v", "error", "-nostdin", "-y", "-i"].map(std::ffi::OsStr::new);
    ffmpeg::run("ffmpeg", args.into_iter().chain([clip.as_os_str()]).chain(["-map", "0", "-c", "copy", "-movflags", "+faststart"].map(std::ffi::OsStr::new)).chain([part.as_os_str()]))?;
    fs::rename(&part, clip).map_err(|e| format!("{}: {e}", clip.display()))
}

fn stills(o: &Stills) -> Result<()> {
    ffmpeg::need()?;
    let (_, timeline, stage) = stage(&o.source)?;
    let last = timeline.seconds - 1.0 / timeline.fps as f64;
    let mut times: Vec<f64> = if o.at.is_empty() { timeline.scenes.iter().flat_map(|s| [(s.start + s.end) / 2.0, s.end - 0.5]).collect() } else { o.at.clone() };
    if let Some(t) = times.iter().find(|t| !(0.0..=timeline.seconds).contains(*t)) {
        return Err(format!("{t} s is outside the video, which lasts {:.2} s", timeline.seconds));
    }
    times.iter_mut().for_each(|t| *t = (t.clamp(0.0, last) * 1000.0).round() / 1000.0);
    times.sort_by(f64::total_cmp);
    times.dedup();
    let (mut cells, mut found) = (vec![], Vec::<(String, Vec<String>)>::new());
    for (at, (png, report)) in times.iter().zip(stage.stills(&times, 1)?) {
        let picture = Picture::decode(&png)?;
        let scene = timeline.scenes.iter().rfind(|s| s.start <= *at).map_or("", |s| &s.id);
        for problem in look::problems(&report, &picture) {
            match found.iter_mut().find(|(p, _)| *p == problem) {
                Some((_, times)) => times.push(format!("{at:.1}")),
                None => found.push((problem, vec![format!("{at:.1}")])),
            }
        }
        cells.push(Cell { label: format!("{scene}  {at:.1} s"), picture: picture.smaller(o.width as usize), other: false });
    }
    picture::sheet(&cells, if stage.height > stage.width { 5 } else { 3 }).save(&o.out)?;
    println!("{}: {} moments. Look at each one", o.out.display(), cells.len());
    found.iter().for_each(|(problem, times)| println!("- at {} s: {problem}", times.join(", ")));
    Ok(())
}

fn render(o: &Render) -> Result<()> {
    let (plan, timeline, stage) = stage(&o.source)?;
    if let Some(folder) = o.out.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let size = (plan.width, plan.height);
    let film = Film { frames: timeline.frames, size: (size != (stage.width, stage.height)).then_some(size), most_bytes: o.max_size.map(|m| m * 1e6), pages: None };
    // Each scene is a file of its own, so that one can be drawn again without the others.
    let folder = plan.made("scenes");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if let Some(id) = o.only.iter().find(|id| !timeline.scenes.iter().any(|s| s.id == **id)) {
        return Err(format!("there is no scene {id}"));
    }
    let frame = |s: f64| (s * timeline.fps as f64).round() as usize;
    let mut again = vec![];
    for s in &timeline.scenes {
        let (frames, file) = (frame(s.start)..frame(s.end), folder.join(format!("{}.mp4", s.id)));
        if o.only.is_empty() || o.only.contains(&s.id) {
            again.push((frames, file));
        } else if !ffmpeg::video(&file).is_ok_and(|v| v.frames == frames.len() as i64 && (v.width, v.height) == size) {
            return Err(format!("scene {} has not been drawn at this length and size. Add it to --only, or leave --only out", s.id));
        }
    }
    stage.scenes(&again, &film)?;
    let list = folder.join("list.txt");
    save(&list, timeline.scenes.iter().map(|s| format!("file '{}.mp4'\n", s.id)).collect::<String>().as_bytes())?;
    let part = o.out.with_extension("eon-part.mp4");
    let sound = plan.made("sound.wav");
    let args = ["-v", "error", "-nostdin", "-y", "-f", "concat", "-i"].map(std::ffi::OsStr::new).into_iter().chain([list.as_os_str(), "-i".as_ref(), sound.as_os_str()]);
    let length = format!("{:.5}", timeline.seconds);
    ffmpeg::run("ffmpeg", args.chain(["-map", "0:v", "-map", "1:a:0", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-t", &length, "-movflags", "+faststart"].map(std::ffi::OsStr::new)).chain([part.as_os_str()]))?;
    fs::rename(&part, &o.out).map_err(|e| format!("{}: {e}", o.out.display()))?;
    save(&o.out.with_extension("vtt"), sound::captions(&plan, &timeline).as_bytes())?;
    let cover = o.cover.unwrap_or(timeline.scenes[0].end - 0.6).clamp(0.0, timeline.seconds - 0.05);
    picture::frame(&o.out, cover, plan.width as usize)?.save(&o.out.with_extension("jpg"))?;

    let made = ffmpeg::video(&o.out)?;
    let bytes = fs::metadata(&o.out).map_or(0, |m| m.len()) as f64 / 1e6;
    println!("{}: {:.1} s, {} × {}, {bytes:.1} MB", o.out.display(), made.frames as f64 / timeline.fps as f64, made.width, made.height);
    println!("- captions: {}\n- cover: {}", o.out.with_extension("vtt").display(), o.out.with_extension("jpg").display());
    if made.frames != timeline.frames as i64 || !made.sound {
        println!("- it has {} frames where {} were planned{}", made.frames, timeline.frames, if made.sound { "" } else { ", and no sound" });
    }
    if o.max_size.is_some_and(|m| bytes > m) {
        println!("- it is larger than allowed. Shorten it, or make it smaller");
    }
    let said = ffmpeg::said("ffmpeg", ["-hide_banner".as_ref(), "-nostdin".as_ref(), "-i".as_ref(), o.out.as_os_str(), "-vf".as_ref(), "blackdetect=d=1:pix_th=0.05:pic_th=0.998".as_ref(), "-af".as_ref(), "silencedetect=n=-55dB:d=2".as_ref(), "-f".as_ref(), "null".as_ref(), "-".as_ref()])?;
    let after = |name: &str| said.split(name).skip(1).filter_map(|r| r.trim_start_matches([':', ' ']).split_whitespace().next()?.parse::<f64>().ok()).map(|t| format!("{t:.1} s")).collect::<Vec<_>>().join(", ");
    for (what, times) in [("a black picture", after("black_start")), ("silence", after("silence_start"))] {
        if !times.is_empty() {
            println!("- {what} from {times}");
        }
    }
    Ok(())
}

fn page(o: &OnePage) -> Result<()> {
    ffmpeg::need()?;
    let stage = Stage::plain(&o.html, (o.width, o.height), 24);
    let clip = o.out.extension().is_some_and(|e| e == "mp4");
    if let Some(folder) = o.out.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    if clip {
        if o.width % 2 + o.height % 2 > 0 || !(0.5..=60.0).contains(&o.seconds) {
            return Err("a clip has an even width and height, and lasts 0.5 to 60 s".into());
        }
        stage.film(&o.out, &Film { frames: (o.seconds * 24.0).round() as usize, ..Film::default() })?;
        println!("{}: {:.1} s, silent", o.out.display(), o.seconds);
        return Ok(());
    }
    let (png, report) = stage.stills(&[o.at], o.scale)?.remove(0);
    if o.out.extension().is_some_and(|e| e == "png") {
        save(&o.out, &png)?;
    } else {
        Picture::decode(&png)?.save(&o.out)?;
    }
    println!("{}", o.out.display());
    if let Some(fonts) = report["fonts"].as_array().filter(|f| !f.is_empty()) {
        println!("- this computer has none of these fonts: {}", fonts.iter().filter_map(|f| f.as_str()).collect::<Vec<_>>().join("; "));
    }
    Ok(())
}
