//! A film made ready to show: full size, captions, an ending, and a safe sound level.
use super::plan::{AudioMode, Output, Performance, Plan, distinct};
use super::sound::{self, Sound};
use super::takes::{Studio, save};
use super::words::{self, Ear, plain};
use super::{prompt, render};
use crate::picture::{self, Cell, Letters};
use crate::{Result, ffmpeg};
use clap::{Args, ValueEnum};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// A caption stays this long after its words, and leaves this long before the next.
const HOLD: f64 = 0.3;
const GAP: f64 = 0.04;
/// The highest peak that is safe after encoding, in dB.
const PEAK: f64 = -1.0;

#[derive(Args)]
pub struct Finish {
    /// The film, such as film.mp4
    film: PathBuf,
    /// The film's plan, for its captions. Repeat for each chapter, in order
    #[arg(long)]
    plan: Vec<PathBuf>,
    /// The finished film, such as final/clay-marks.mp4
    #[arg(long)]
    out: PathBuf,
    #[arg(long, value_enum, default_value = "burn")]
    captions: Captions,
    /// Use these captions, such as the edited OUT.captions.json of an earlier run
    #[arg(long, value_name = "FILE")]
    captions_file: Option<PathBuf>,
    /// Leave out this part, in seconds, such as 23.2-25. Repeat for more
    #[arg(long, value_parser = span, value_name = "FROM-TO")]
    cut: Vec<(f64, f64)>,
    /// Words on black after the film, such as "Next: Three Seconds"
    #[arg(long, value_name = "TEXT")]
    end_line: Option<String>,
    #[arg(long, value_name = "SECONDS", default_value_t = 2.0)]
    end_seconds: f64,
    /// A video to play after the film. Its loudness is matched to the film's
    #[arg(long, value_name = "VIDEO")]
    end_card: Option<PathBuf>,
    /// Seconds of crossfade into the end card
    #[arg(long, value_name = "SECONDS", default_value_t = 0.4)]
    end_fade: f64,
    /// Make the end card louder or quieter than the film, in dB
    #[arg(long, value_name = "DB", default_value_t = 0.0, allow_negative_numbers = true)]
    end_gain: f64,
    /// A font file for the captions
    #[arg(long)]
    font: Option<PathBuf>,
    /// Also write a small copy to check on a phone
    #[arg(long)]
    preview: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Captions {
    /// In the picture, and as an SRT file
    Burn,
    /// Only as an SRT file
    File,
    None,
}

#[derive(Clone, Serialize, Deserialize)]
struct Caption {
    text: String,
    /// Seconds in the film, before any cut.
    start: f64,
    end: f64,
    #[serde(default)]
    place: Place,
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Place {
    #[default]
    Bottom,
    Top,
}

fn span(text: &str) -> std::result::Result<(f64, f64), String> {
    text.split_once('-').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))).filter(|(a, b)| a < b).ok_or_else(|| "write it as 23.2-25".into())
}

// ---------------------------------------------------------------- captions

static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r".+?(?:[.?!…]+(?=\s|$)|[。？！]+|$)").expect("the pattern is valid"));

fn sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for part in SENTENCE.find_iter(text.trim()).flatten().map(|m| m.as_str().trim()).filter(|p| !p.is_empty()) {
        // A closing mark on its own stays with its sentence.
        match out.last_mut().filter(|_| !part.contains(char::is_alphanumeric)) {
            Some(last) => *last += &format!(" {part}"),
            None => out.push(part.into()),
        }
    }
    out
}

/// Scripts written without spaces between words.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}
/// Break a text into lines that fit.
fn wrap(text: &str, fits: &dyn Fn(&str) -> bool) -> Vec<String> {
    // Each piece can start a line: a word with the space before it, or one letter of an unspaced script.
    let mut pieces: Vec<String> = vec![];
    let mut last = ' ';
    for c in text.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        let mark = !c.is_alphanumeric() && c != ' ';
        if pieces.is_empty() || c == ' ' || (!mark && (unspaced(c) || unspaced(last))) { pieces.push(c.into()) } else if let Some(p) = pieces.last_mut() { p.push(c) }
        last = c;
    }
    let mut lines: Vec<String> = vec![];
    for piece in pieces {
        match lines.last_mut().filter(|l| fits(&format!("{l}{piece}"))) {
            Some(line) => *line += &piece,
            None => lines.push(piece.trim_start().into()),
        }
    }
    lines
}

/// A caption for each sentence. Short ones are joined, and one of more than two lines is split at a comma.
fn split(text: &str, fits: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut cards: Vec<String> = vec![];
    for sentence in sentences(text) {
        let joined = cards.last().map(|c| format!("{c} {sentence}")).filter(|j| wrap(j, fits).len() == 1);
        if let (Some(last), Some(joined)) = (cards.last_mut(), joined) {
            *last = joined;
        } else if let Some((head, tail)) = sentence.split_once(", ").filter(|_| wrap(&sentence, fits).len() > 2) {
            cards.extend([format!("{head},"), tail.into()]);
        } else {
            cards.push(sentence);
        }
    }
    cards
}

/// What is said in the film and when, from its plans.
fn said(plans: &[(PathBuf, Plan)], film: &Path, bench: &Path, notes: &mut Vec<String>) -> Result<Vec<Caption>> {
    let ear = Ear::find();
    let mut own: Option<Sound> = None;
    let mut all = vec![];
    let mut begins = 0.0;
    for (path, plan) in plans {
        let folder = path.parent().unwrap_or(Path::new(""));
        let files = render::files(plan, folder)?;
        let heard = Studio::new(plan, &files, folder).record()?;
        let first = all.len();
        // The clips say the lines again, so a line can move a little.
        let moves = plan.output() == Output::Native && plan.audio.mode != AudioMode::SourceTrack;
        if moves && ear.is_none() && plan.clips.iter().any(|c| !c.dialogue.is_empty()) {
            notes.push(format!("captions keep the plan's times, because {}", words::HOW));
        }
        let mut joins: Option<(f64, bool)> = None;
        for (at, clip) in plan.placed() {
            let (from, to) = (at as f64 / 24.0, (at + clip.frames) as f64 / 24.0);
            let mut spoken = vec![];
            if let Some(ear) = ear.as_ref().filter(|_| moves && !clip.dialogue.is_empty()) {
                if own.is_none() {
                    own = Some(sound::read(film)?);
                }
                let own = own.as_deref().unwrap_or_default();
                let part = own[sound::samples(begins + from).min(own.len())..sound::samples(begins + to).min(own.len())].to_vec();
                spoken = ear.hear(&part, &plan.audio.language.as_deref().unwrap_or("EN").to_lowercase(), bench)?;
            }
            let prompt = prompt::compose(plan, clip);
            let shown = plain(&distinct(clip.shots.iter().flat_map(|s| prompt::lettering(plan, clip, s, &prompt))).join(" ")).into_iter().collect::<String>();
            for line in &clip.dialogue {
                // What the picture already spells out needs no caption.
                if !shown.is_empty() && sentences(&line.text).iter().all(|s| shown.contains(&plain(s).into_iter().collect::<String>())) {
                    joins = None;
                    continue;
                }
                let slot = (from + line.start_frame as f64 / 24.0, from + line.end_frame as f64 / 24.0);
                let (mut start, mut end) = heard.takes.iter().find(|t| t.id == line.id).map_or(slot, |t| t.words);
                if let Some((a, b, _)) = words::find(&plan.spoken(line), &spoken, start - from) {
                    (start, end) = (from + spoken[a].from, (from + spoken[b].to).min(to));
                    spoken.drain(a..=b);
                } else if !spoken.is_empty() {
                    notes.push(format!("line {} was not heard in the film, so its caption keeps the planned time", line.id));
                }
                let sung = line.performance == Some(Performance::Singing);
                // A lyric that the plan divides between two clips is one caption.
                let whole = joins.is_some_and(|(edge, s)| plan.audio.mode == AudioMode::SourceTrack && s == sung && (from - edge).abs() <= 0.25 && start - from <= 0.25);
                joins = Some((end, sung));
                match all.last_mut().filter(|_| whole) {
                    Some(Caption { text, end: last, .. }) => {
                        *text = format!("{} {}{}", text.trim_end_matches(" ♪"), line.text, if sung { " ♪" } else { "" });
                        *last = begins + end;
                    }
                    None => all.push(Caption { text: if sung { format!("♪ {} ♪", line.text) } else { line.text.clone() }, start: begins + start, end: begins + end, place: Place::Bottom }),
                }
            }
        }
        for (cue, placed) in plan.cues().into_iter().zip(&heard.cues) {
            if let Some(text) = &cue.caption {
                let (a, b) = sound::listen(&placed.sound).span(placed.sound.len());
                let at = begins + sound::seconds(placed.at);
                all.push(Caption { text: text.clone(), start: at + a, end: at + b, place: Place::Bottom });
            }
        }
        all[first..].sort_by(|a, b| a.start.total_cmp(&b.start));
        begins += plan.seconds();
    }
    Ok(all)
}

/// Share the time of each line between its captions.
fn timed(lines: &[Caption], fits: &dyn Fn(&str) -> bool) -> Vec<Caption> {
    let mut out = vec![];
    for (i, line) in lines.iter().enumerate() {
        let parts = split(&line.text, fits);
        let stop = lines.get(i + 1).map_or(f64::INFINITY, |next| next.start - GAP);
        let whole = (line.end.min(stop) - line.start).max(0.2 * parts.len() as f64);
        let letters: usize = parts.iter().map(|p| p.chars().count()).sum();
        let mut at = line.start;
        for (n, text) in parts.iter().enumerate() {
            let length = whole * text.chars().count() as f64 / letters as f64;
            let end = (at + length + if n + 1 == parts.len() { HOLD } else { 0.0 }).min(stop).max(at + 0.2);
            out.push(Caption { text: text.clone(), start: at, end, place: line.place });
            at += length;
        }
    }
    out
}

fn srt(cards: &[Caption], fits: &dyn Fn(&str) -> bool) -> String {
    let stamp = |s: f64| {
        let ms = (s * 1000.0).round() as u64;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    cards.iter().enumerate().map(|(i, c)| format!("{}\n{} --> {}\n{}\n\n", i + 1, stamp(c.start), stamp(c.end), wrap(&c.text, fits).join("\n"))).collect()
}

// ---------------------------------------------------------------- cuts

/// The parts that stay, on whole frames.
fn kept(cuts: &[(f64, f64)], length: f64, rate: f64) -> Result<Vec<(f64, f64)>> {
    let grid = |t: f64| ((t * rate).round() / rate).clamp(0.0, length);
    let mut cuts: Vec<_> = cuts.iter().map(|(a, b)| (grid(*a), grid(*b))).collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut kept, mut at) = (vec![], 0.0);
    for (a, b) in cuts {
        if a > at {
            kept.push((at, a));
        }
        at = b.max(at);
    }
    if length - at > 1.0 / rate {
        kept.push((at, length));
    }
    if kept.is_empty() { Err("the cuts leave nothing of the film".into()) } else { Ok(kept) }
}
/// Where a caption is after the cuts, or nothing if too little of its words is left.
fn moved(card: &Caption, kept: &[(f64, f64)]) -> Option<Caption> {
    let place = |t: f64| kept.iter().map(|(a, b)| t.clamp(*a, *b) - a).sum::<f64>();
    let (start, end) = (place(card.start), place(card.end));
    let whole = card.end - card.start;
    (end - start > whole.min(0.6) - 1e-6).then(|| Caption { start, end, ..card.clone() })
}

// ---------------------------------------------------------------- sound

struct Loudness {
    whole: f64,
    peak: f64,
}
fn loudness(file: &Path) -> Result<Loudness> {
    let said = ffmpeg::said("ffmpeg", ["-hide_banner".into(), "-nostdin".into(), "-i".into(), file.as_os_str().to_owned(), "-map".into(), "0:a:0".into(), "-af".into(), "ebur128=peak=true".into(), "-f".into(), "null".into(), "-".into()])?;
    let summary = said.rfind("Summary:").map_or("", |i| &said[i..]);
    let value = |name: &str| summary.lines().find_map(|l| l.trim().strip_prefix(name)?.split_whitespace().next()?.parse().ok()).unwrap_or(f64::NEG_INFINITY);
    Ok(Loudness { whole: value("I:"), peak: value("Peak:") })
}

/// How loud to make the end card, so that it matches the film.
fn match_card(film: &Path, card: &Path, more: f64) -> Result<String> {
    let (film, card) = (loudness(film)?, loudness(card)?);
    if !(film.whole.is_finite() && card.whole.is_finite()) {
        return Ok(String::new());
    }
    let gain = (film.whole - card.whole).clamp(-12.0, 12.0) + more;
    // Hold a loud card's peaks, or they would make the whole film quieter.
    let most = PEAK - 0.7;
    let hold = if card.peak + gain > most { format!(",alimiter=limit={:.4}:attack=2:release=60:level=disabled", 10f64.powf(most / 20.0)) } else { String::new() };
    Ok(format!(",volume={gain:.2}dB{hold}"))
}

// ---------------------------------------------------------------- the film

fn arg(text: &str) -> OsString {
    text.into()
}

pub fn run(o: Finish) -> Result<()> {
    let bench = super::assemble::Bench::new(&o.out)?;
    let video = ffmpeg::video(&o.film)?;
    let rate = ffmpeg::per_second(&video.rate);
    let length = video.frames as f64 / rate;
    let portrait = video.height > video.width;
    let (w, h) = if portrait { (1080, 1920) } else { (1920, 1080) };
    let size = if portrait { 54.0 } else { 48.0 };
    let letters = Letters::new(o.font.as_deref(), false).map_err(|e| if o.font.is_none() { e + ", or name a font file with --font" } else { e })?;
    let room = w as f32 * if portrait { 0.86 } else { 0.7 };
    let fits = |line: &str| letters.width(line, size) <= room;
    let mut notes = vec![];

    // Captions are kept in the film's own times, so that they can be edited and used with other cuts.
    let mut cards = vec![];
    if o.captions != Captions::None {
        cards = match &o.captions_file {
            Some(file) => serde_json::from_slice(&fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?).map_err(|e| format!("{}: {e}", file.display()))?,
            None if o.plan.is_empty() => return Err("name the film's --plan for its captions, or use --captions none".into()),
            None => timed(&said(&super::load(o.plan)?, &o.film, &bench.0, &mut notes)?, &fits),
        };
        save(&o.out.with_extension("captions.json"), serde_json::to_string_pretty(&cards).map_err(|e| e.to_string())?.as_bytes())?;
        let unknown = distinct(letters.missing(&cards.iter().map(|c| c.text.as_str()).collect::<String>()).chars()).iter().collect::<String>();
        if !unknown.is_empty() {
            notes.push(format!("no font here can draw {unknown}. Name one that can with --font"));
        }
    }
    let kept = kept(&o.cut, length, rate)?;
    let before = cards.len();
    cards = cards.iter().filter_map(|c| moved(c, &kept)).collect();
    if cards.len() < before {
        notes.push(format!("{} captions fall in the cuts and are left out", before - cards.len()));
    }
    let shown: f64 = kept.iter().map(|(a, b)| b - a).sum();
    let black_frames = if o.end_line.is_some() {
        if !o.end_seconds.is_finite() || o.end_seconds < 0.0 {
            return Err("--end-seconds must be a finite, non-negative duration".into());
        }
        (o.end_seconds * rate).round() as u64
    } else {
        0
    };
    let black = black_frames as f64 / rate;
    let whole = shown + black;
    if o.captions != Captions::None {
        save(&o.out.with_extension("srt"), srt(&cards, &fits).as_bytes())?;
    }

    // The picture: cut, enlarged, then each card in its time.
    let mut graph = String::new();
    for (i, (a, b)) in kept.iter().enumerate() {
        graph += &format!("[0:v:0]trim=start_frame={:.0}:end_frame={:.0},setpts=PTS-STARTPTS[p{i}];", a * rate, b * rate);
    }
    let parts: String = (0..kept.len()).map(|i| format!("[p{i}]")).collect();
    graph += &format!("{parts}concat=n={}:v=1:a=0,scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1", kept.len());
    // FFmpeg 7 can end a padded concat at the last real frame. Give the title
    // its own counted video segment so the fade to the end card can start.
    if black_frames > 0 {
        graph += &format!("[body];color=black:s={w}x{h}:r={},trim=end_frame={black_frames},setsar=1[title];[body][title]concat=n=2:v=1:a=0", video.rate);
    }
    graph += "[v0]";
    let mut overlays = vec![];
    if o.captions == Captions::Burn {
        for card in &cards {
            let image = letters.card(&wrap(&card.text, &fits), size);
            // Phone apps cover the lowest part of an upright video.
            let base = h as f64 * if portrait { 0.815 } else { 0.92 };
            let y = if card.place == Place::Top { h as f64 * 0.08 } else { base + 24.0 - image.height as f64 };
            overlays.push((image, y, card.start, card.end));
        }
    }
    if let Some(line) = &o.end_line {
        let heavy = Letters::new(o.font.as_deref(), true)?;
        let size = size * 1.15;
        let lines: Vec<_> = line.replace("\\n", "\n").lines().flat_map(|l| wrap(l, &|t| heavy.width(t, size) <= room)).collect();
        let image = heavy.card(&lines, size);
        overlays.push((image.clone(), (h as f64 - image.height as f64) / 2.0, shown, whole + 1.0));
    }
    let mut inputs: Vec<OsString> = vec![];
    let mut last = "v0".to_string();
    for (i, (image, y, from, to)) in overlays.iter().enumerate() {
        let file = bench.0.join(format!("card-{i}.pam"));
        image.save_plain(&file)?;
        inputs.extend([arg("-i"), file.into()]);
        graph += &format!(";[{last}][{}:v]overlay=(W-w)/2:{y:.0}:enable='gte(t,{from:.3})*lt(t,{to:.3})'[v{}]", i + 2, i + 1);
        last = format!("v{}", i + 1);
    }

    // The sound, with the picture's exact length.
    let mut audio = String::new();
    let form = "aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo";
    if video.sound {
        for (i, (a, b)) in kept.iter().enumerate() {
            let soft = |on: bool, how: String| if on { how } else { String::new() };
            audio += &format!("[0:a:0]{form},atrim=start={a:.5}:end={b:.5},asetpts=PTS-STARTPTS{}{}[s{i}];", soft(i > 0, ",afade=t=in:d=0.008".into()), soft(i + 1 < kept.len(), format!(",afade=t=out:st={:.4}:d=0.008", b - a - 0.008)));
        }
        audio += &format!("{}concat=n={}:v=0:a=1,apad=whole_dur={whole:.5},atrim=duration={whole:.5}[f]", (0..kept.len()).map(|i| format!("[s{i}]")).collect::<String>(), kept.len());
    } else {
        audio += &format!("anullsrc=r=48000:cl=stereo,atrim=duration={whole:.5},{form}[f]");
    }
    let mut total = whole;
    let mut card_input: Vec<OsString> = vec![];
    if let Some(card) = &o.end_card {
        let v = ffmpeg::video(card)?;
        let seconds = crate::media::length(card)?;
        let fade = o.end_fade.clamp(0.0, whole.min(seconds) / 2.0);
        card_input = vec![arg("-i"), card.into()];
        total = whole + seconds - fade;
        let n = overlays.len() + 2;
        graph += &format!(";[{last}]format=yuv420p,fps={rate},settb=AVTB[a];[{n}:v:0]scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p,fps={rate},settb=AVTB[b];");
        graph += &if fade > 0.0 { format!("[a][b]xfade=transition=fade:duration={fade:.3}:offset={:.3}[end]", whole - fade) } else { "[a][b]concat=n=2:v=1:a=0[end]".into() };
        last = "end".into();
        let level = if v.sound && video.sound { match_card(&o.film, card, o.end_gain)? } else { String::new() };
        audio += &if v.sound { format!(";[1:a:0]{form}{level},apad=whole_dur={seconds:.5},atrim=duration={seconds:.5}[c]") } else { format!(";anullsrc=r=48000:cl=stereo,atrim=duration={seconds:.5},{form}[c]") };
        audio += &if fade > 0.0 { format!(";[f][c]acrossfade=d={fade:.3}:c1=qsin:c2=qsin[s]") } else { ";[f][c]concat=n=2:v=0:a=1[s]".into() };
    } else {
        audio += ";[f]anull[s]";
    }
    let start = || ["-v", "error", "-nostdin", "-y"].map(arg).into_iter();
    let (mixed, encoded) = (bench.0.join("sound.wav"), bench.0.join("sound.m4a"));
    ffmpeg::run("ffmpeg", start().chain([arg("-i"), (&o.film).into()]).chain(card_input.clone()).chain([arg("-filter_complex"), arg(&audio), arg("-map"), arg("[s]"), arg("-c:a"), arg("pcm_s24le"), (&mixed).into()]))?;
    // Encoding can raise the peaks, so measure after it and turn down what is too high.
    let mut gain = 0.0;
    for _ in 0..4 {
        ffmpeg::run("ffmpeg", start().chain([arg("-i"), (&mixed).into(), arg("-af"), arg(&format!("volume={gain:.2}dB")), arg("-c:a"), arg("aac"), arg("-b:a"), arg("256k"), (&encoded).into()]))?;
        let peak = loudness(&encoded)?.peak;
        if peak <= PEAK {
            break;
        }
        gain += PEAK - peak - 0.2;
    }

    let part = bench.0.join("film.mp4");
    ffmpeg::run("ffmpeg", start().chain([arg("-i"), (&o.film).into(), arg("-i"), (&encoded).into()]).chain(inputs).chain(card_input)
        .chain(["-filter_complex", &graph, "-map", &format!("[{last}]"), "-map", "1:a:0", "-c:v", "libx264", "-preset", "slow", "-crf", "16", "-pix_fmt", "yuv420p", "-r", &video.rate, "-c:a", "copy", "-movflags", "+faststart"].map(arg)).chain([(&part).into()]))?;
    fs::rename(&part, &o.out).map_err(|e| format!("{}: {e}", o.out.display()))?;

    let level = loudness(&o.out)?;
    println!("{}: {total:.1} s, {w} × {h}, {:.1} LUFS, peak {:.1} dB", o.out.display(), level.whole, level.peak);
    let made = ffmpeg::video(&o.out)?.frames as f64 / rate;
    if (made - total).abs() > 1.5 / rate {
        notes.push(format!("it lasts {made:.2} s, and {total:.2} s were expected"));
    }
    if o.preview {
        let small = o.out.with_extension("720p.mp4");
        ffmpeg::run("ffmpeg", start().chain([arg("-i"), (&o.out).into(), arg("-vf"), arg(if portrait { "scale=720:1280" } else { "scale=1280:720" })])
            .chain(["-c:v", "libx264", "-preset", "medium", "-crf", "22", "-c:a", "copy", "-movflags", "+faststart"].map(arg)).chain([(&small).into()]))?;
        println!("- small copy: {}", small.display());
    }
    if o.captions != Captions::None {
        println!("- captions: {} and {}", o.out.with_extension("srt").display(), o.out.with_extension("captions.json").display());
    }
    if o.captions == Captions::Burn {
        for (i, some) in cards.chunks(24).enumerate() {
            let path = o.out.with_extension(if i == 0 { "captions.jpg".into() } else { format!("captions-{}.jpg", i + 1) });
            sheet(&o.out, some, i * 24, portrait)?.save(&path)?;
            println!("- look at each caption: {}", path.display());
        }
    }
    notes.iter().for_each(|n| println!("- {n}"));
    Ok(())
}

/// The film at each caption, to see what it covers.
fn sheet(film: &Path, cards: &[Caption], first: usize, portrait: bool) -> Result<picture::Picture> {
    let times: Vec<_> = cards.iter().map(|c| (c.start + c.end) / 2.0).collect();
    let pictures = picture::frames(film, &times, if portrait { 230 } else { 384 })?;
    let cells: Vec<_> = pictures.into_iter().zip(cards).enumerate().map(|(i, (picture, c))| Cell { label: format!("{}  {:.1} s", first + i + 1, c.start), picture, other: false }).collect();
    Ok(picture::sheet(&cells, if portrait { 6 } else { 4 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(line: &str) -> bool {
        line.chars().count() <= 12
    }
    fn card(text: &str, start: f64, end: f64) -> Caption {
        Caption { text: text.into(), start, end, place: Place::Bottom }
    }

    #[test]
    fn captions_are_split_where_a_reader_pauses() {
        assert_eq!(sentences("It rains. Is it? 6.5 mm … "), ["It rains.", "Is it?", "6.5 mm …"]);
        assert_eq!(wrap("each mark is one sheep", &short), ["each mark is", "one sheep"]);
        assert_eq!(wrap("每一个记号就是一只羊，对吗？没错", &short), ["每一个记号就是一只羊，对", "吗？没错"]);
        assert_eq!(split("No. Yes. When the rain stops, we all go out to play", &short), ["No. Yes.", "When the rain stops,", "we all go out to play"]);
    }

    #[test]
    fn captions_share_the_time_of_their_line() {
        let cards = timed(&[card("No. When it rains.", 1.0, 3.0), card("Go.", 3.1, 3.5)], &short);
        let times: Vec<_> = cards.iter().map(|c| (c.start, (c.end * 1000.0).round() / 1000.0)).collect();
        assert_eq!((times[0].0, times[1].1, times[2]), (1.0, 3.06, (3.1, 3.8)));
        assert_eq!(srt(&cards[2..], &short), "1\n00:00:03,100 --> 00:00:03,800\nGo.\n\n");
    }

    #[test]
    fn cuts_move_captions_with_the_picture() {
        let kept = kept(&[(4.0, 6.0), (5.0, 7.0)], 10.0, 24.0).unwrap();
        assert_eq!(kept, [(0.0, 4.0), (7.0, 10.0)]);
        let after = |a, b| moved(&card("x", a, b), &kept).map(|c| (c.start, c.end));
        assert_eq!((after(1.0, 2.0), after(8.0, 9.0), after(3.0, 8.0)), (Some((1.0, 2.0)), Some((5.0, 6.0)), Some((3.0, 5.0))));
        assert_eq!((after(4.5, 6.0), after(3.9, 6.0)), (None, None));
        assert!(super::kept(&[(0.0, 20.0)], 10.0, 24.0).is_err());
    }
}
