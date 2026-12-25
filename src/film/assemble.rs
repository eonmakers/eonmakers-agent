//! Joining a film's clips, with its sound. Several plans become the chapters of one film.
use super::plan::{Output, Plan};
use super::sound::{self, Sound};
use super::takes::{Studio, save};
use super::render;
use crate::{Result, ffmpeg};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// A clip in its place.
struct Shown {
    file: PathBuf,
    frames: i64,
}
struct Chapter {
    title: String,
    clips: Vec<Shown>,
    sound: PathBuf,
}
impl Chapter {
    fn frames(&self) -> i64 {
        self.clips.iter().map(|c| c.frames).sum()
    }
}

/// Folder for files that are needed only while joining. It goes when this is dropped.
pub struct Bench(pub PathBuf);
impl Bench {
    /// Beside the file being made.
    pub fn new(out: &Path) -> Result<Self> {
        let bench = Bench(out.with_extension("eon-parts"));
        fs::create_dir_all(&bench.0).map_err(|e| format!("{}: {e}", bench.0.display()))?;
        Ok(bench)
    }
}
impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run(plans: &[(PathBuf, Plan)], out: &Path) -> Result<()> {
    let size = plans[0].1.render.size();
    if plans.iter().any(|(_, p)| p.render.size() != size) {
        return Err("every chapter needs the same picture size".into());
    }
    let bench = Bench::new(out)?;
    let chapters = plans.iter().enumerate().map(|(n, (path, plan))| chapter(plan, path, &bench.0, n)).collect::<Result<Vec<_>>>()?;
    join(&chapters, &plans[0].1.title, size, &bench.0, out)?;

    let frames: i64 = chapters.iter().map(Chapter::frames).sum();
    let film = ffmpeg::video(out)?;
    println!("{}: {:.1} s, {} × {}", out.display(), frames as f64 / 24.0, film.width, film.height);
    if film.frames != frames || !film.sound {
        return Err(format!("the film has {} frames{}, and the plan {frames}. Look at its clips with eon film render", film.frames, if film.sound { "" } else { " and no sound" }));
    }
    Ok(())
}

fn chapter(plan: &Plan, path: &Path, bench: &Path, n: usize) -> Result<Chapter> {
    let folder = path.parent().unwrap_or(Path::new(""));
    let files = render::files(plan, folder)?;
    let studio = Studio::new(plan, &files, folder);
    let missing = studio.missing()?;
    if !missing.is_empty() {
        return Err(format!("{}: {missing} to make first", path.display()));
    }
    let heard = studio.record()?;
    let sources = render::sources(plan, &studio, &files, folder, &heard)?;
    let (mut clips, mut lost) = (vec![], vec![]);
    for (clip, source) in plan.clips.iter().zip(sources) {
        match source.file() {
            Some(file) => clips.push(Shown { file, frames: clip.frames }),
            None => lost.push(clip.id.as_str()),
        }
    }
    if !lost.is_empty() {
        return Err(format!("{}: these clips are not made as the plan is now: {}. Run eon film render, or eon film takes to use an earlier take", path.display(), lost.join(", ")));
    }

    let length = sound::frames(plan.frames() as f64);
    let mut mixed = if plan.output() == Output::Sync {
        // The recordings are the sound. The clips were made to match them.
        sound::mix(length, &heard.pieces)
    } else {
        let mut own: Sound = vec![];
        for (clip, shown) in plan.clips.iter().zip(&clips) {
            // Each clip's sound gets exactly the length of its picture, so nothing drifts.
            let mut sound = if ffmpeg::video(&shown.file)?.sound { sound::read(&shown.file)? } else { vec![] };
            sound.resize(sound::frames(clip.frames as f64), [0.0; 2]);
            sound::repair(&mut sound, &clip.audio_repairs);
            own.extend(sound);
        }
        let laid = sound::mix(length, heard.pieces.iter().filter(|p| p.laid));
        own.iter_mut().zip(laid).for_each(|(to, from)| *to = [to[0] + from[0], to[1] + from[1]]);
        own
    };
    let (bytes, _) = sound::finished(&mut mixed, plan.mix.master.as_ref(), bench)?;
    let sound = bench.join(format!("sound-{n}.wav"));
    save(&sound, &bytes)?;
    Ok(Chapter { title: plan.chapter.as_ref().map_or(&plan.title, |c| &c.title).clone(), clips, sound })
}

/// A list of files for ffmpeg to play one after the other.
fn list(path: &Path, files: impl Iterator<Item = (PathBuf, i64)>) -> Result<()> {
    let mut text = String::from("ffconcat version 1.0\n");
    for (file, frames) in files {
        let file = crate::web::real(&file)?;
        // The stated length keeps a clip's longer sound from moving the next picture.
        text += &format!("file '{}'\nduration {:.6}\n", crate::web::text(&file)?.replace('\'', r"'\''"), frames as f64 / 24.0);
    }
    save(path, text.as_bytes())
}

fn join(chapters: &[Chapter], title: &str, (width, height): (u32, u32), bench: &Path, out: &Path) -> Result<()> {
    let clips: Vec<_> = chapters.iter().flat_map(|c| &c.clips).collect();
    let mut kinds = vec![];
    for clip in &clips {
        let v = ffmpeg::video(&clip.file)?;
        if v.rate == "24/1" && v.frames < clip.frames {
            return Err(format!("{} has {} frames, and the plan needs {}", clip.file.display(), v.frames, clip.frames));
        }
        kinds.push((v.format, v.rate, (v.width, v.height), v.frames == clip.frames));
    }
    let alike = kinds.iter().all(|k| *k == kinds[0]) && kinds[0].1 == "24/1" && kinds[0].2 == (width, height) && kinds[0].3;

    let (sounds, titles, pictures) = (bench.join("sounds.txt"), bench.join("titles.txt"), bench.join("pictures.txt"));
    list(&sounds, chapters.iter().map(|c| (c.sound.clone(), c.frames())))?;
    let mut notes = format!(";FFMETADATA1\ntitle={}\n", plain(title));
    let mut at = 0;
    for c in chapters.iter().filter(|_| chapters.len() > 1) {
        let millis = |frames: i64| (frames as f64 / 0.024).round();
        notes += &format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n", millis(at), millis(at + c.frames()), plain(&c.title));
        at += c.frames();
    }
    save(&titles, notes.as_bytes())?;

    let mut args: Vec<OsString> = ["-v", "error", "-nostdin", "-y", "-f", "concat", "-safe", "0", "-i"].map(Into::into).into();
    args.push(sounds.into());
    args.extend(["-f", "ffmetadata", "-i"].map(Into::into));
    args.push(titles.into());
    if alike {
        list(&pictures, clips.iter().map(|c| (c.file.clone(), c.frames)))?;
        args.extend(["-f", "concat", "-safe", "0", "-i"].map(Into::into));
        args.push(pictures.into());
        args.extend(["-map", "2:v:0", "-c:v", "copy"].map(Into::into));
    } else {
        // Videos of different kinds are fitted into the film's picture and encoded again.
        let mut graph = String::new();
        for (i, clip) in clips.iter().enumerate() {
            args.extend(["-i".into(), clip.file.clone().into()]);
            graph += &format!("[{}:v:0]fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease:flags=lanczos,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p,trim=end_frame={},setpts=PTS-STARTPTS[v{i}];", i + 2, clip.frames);
        }
        graph += &format!("{}concat=n={}:v=1:a=0[v]", (0..clips.len()).map(|i| format!("[v{i}]")).collect::<String>(), clips.len());
        args.extend(["-filter_complex", &graph, "-map", "[v]", "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-r", "24"].map(Into::into));
    }
    let length = format!("{:.6}", chapters.iter().map(Chapter::frames).sum::<i64>() as f64 / 24.0);
    args.extend(["-map", "0:a:0", "-c:a", "aac", "-b:a", "256k", "-map_metadata", "1", "-map_chapters", "1", "-t", &length, "-movflags", "+faststart", "-f", "mp4"].map(Into::into));
    // Written beside the film and then renamed, so that a stopped run leaves no broken film.
    let part = bench.join("film.mp4");
    args.push(part.clone().into());
    ffmpeg::run("ffmpeg", args)?;
    fs::rename(&part, out).map_err(|e| format!("{}: {e}", out.display()))
}

/// Text for ffmpeg's list of titles.
fn plain(text: &str) -> String {
    text.chars().flat_map(|c| ['\\'].into_iter().filter(move |_| "=;#\\\n".contains(c)).chain([c])).collect()
}
