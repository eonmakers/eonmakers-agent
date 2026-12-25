//! The whole sound of a motion video: its voices or song, its music and its effects. The voice decides the timing.
use super::effects;
use super::music::compose;
use super::plan::{Line, Music, Plan, SONG, Spoken, Stretch, Timeline};
use crate::film::sound::{self, RATE, Sound, loudness};
use crate::film::takes::{best, save};
use crate::film::words::{Ear, Word, plain};
use crate::job::{Maker, Request, file_input};
use crate::{Result, film};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(60 * 60);
/// How far the music sits under the voice, and how much further while someone speaks.
const UNDER: f64 = 6.0;
const DUCK: f64 = 6.0;
/// How far the highest point of an effect is under that of the voice.
const EFFECT: f64 = 3.0;

struct Recorded {
    sound: Sound,
    problems: Vec<String>,
}

/// The request for a line, for each attempt.
fn line_request(plan: &Plan, maker: &Maker, voices: &HashMap<&str, PathBuf>, line: &Line, attempt: i64) -> Result<Request> {
    let speaker = plan.speakers.iter().find(|s| s.id == line.speaker).ok_or_else(|| format!("there is no speaker {}", line.speaker))?;
    let seed = i64::from_str_radix(&crate::job::sha256(format!("{}/{}", plan.seed, line.id).as_bytes())[..7], 16).unwrap_or(0);
    let language = match plan.language.as_str() { "ZH" => "Chinese", "JA" => "Japanese", "ES" => "Spanish", "DE" => "German", "FR" => "French", "PT" => "Portuguese", "IT" => "Italian", "KO" => "Korean", "RU" => "Russian", _ => "English" };
    let mut input = json!({ "text": line.spoken.as_ref().unwrap_or(&line.text).trim(), "audio_url": file_input(&voices[speaker.id.as_str()])?, "language": language, "seed": (line.seed.unwrap_or(seed) + attempt * 7919) % 2_147_483_648 });
    if let Some(words) = &speaker.voice_text {
        input["reference_text"] = words.as_str().into();
    }
    maker.request("ntense/speech/voice-clone", "lines", &line.id, input)
}

fn record(plan: &Plan, maker: &Maker) -> Result<HashMap<String, Recorded>> {
    let mut voices = HashMap::new();
    for s in &plan.speakers {
        let Some(voice) = s.voice.as_ref().filter(|_| plan.lines().any(|l| l.speaker == s.id && l.recording.is_none())) else { continue };
        // A cloned voice copies the pauses of its recording.
        let file = plan.file(voice);
        let file = match sound::tighten(&sound::read(&file)?) {
            None => file,
            Some(tight) => {
                let bytes = sound::wav(&tight);
                let kept = maker.made.join("voices").join(format!("{}-{}.wav", s.id, &crate::job::sha256(&bytes)[..12]));
                if !kept.is_file() {
                    save(&kept, &bytes)?;
                }
                kept
            }
        };
        voices.insert(s.id.as_str(), file);
    }
    // Ask for everything first, so that the service can work on several at once.
    for l in plan.lines().filter(|l| l.recording.is_none()) {
        maker.ask(&line_request(plan, maker, &voices, l, 0)?)?;
    }
    plan.lines().map(|l| {
        let (sound, problems) = match &l.recording {
            Some(file) => {
                let whole = sound::read(&plan.file(file))?;
                let speech = sound::listen(&whole);
                if !speech.audible {
                    return Err(format!("the recording of line {} is silent", l.id));
                }
                (sound::spoken(&whole, &speech), vec![])
            }
            None => {
                let (sound, problems, _) = best(maker, l.spoken.as_ref().unwrap_or(&l.text), 0.0, |attempt| line_request(plan, maker, &voices, l, attempt))?;
                (sound, problems)
            }
        };
        Ok((l.id.clone(), Recorded { sound, problems }))
    }).collect()
}

/// The song that the video is made to.
fn song(plan: &Plan, maker: &Maker) -> Result<Option<Sound>> {
    let Some(song) = &plan.song else { return Ok(None) };
    let file = match &song.file {
        Some(file) => plan.file(file),
        None => {
            let input = json!({ "prompt": song.caption, "lyrics": song.lyrics, "max_duration": song.seconds, "seed": song.seed.unwrap_or(15505) });
            maker.get(&maker.request("ntense/music", "music", "song", input)?, LIMIT)?
        }
    };
    let sound = sound::read(&file)?;
    let seconds = sound::seconds(sound.len());
    if !(5.0..=SONG + 5.0).contains(&seconds) || !loudness(&sound).is_finite() {
        return Err(format!("the song lasts {seconds:.0} s or cannot be heard. It must last 5 to {SONG:.0} s"));
    }
    Ok(Some(sound))
}

/// The time of a stretch, from its first scene to its last.
fn span(timeline: &Timeline, s: &Stretch) -> (f64, f64) {
    let scene = |id: &str| timeline.scenes.iter().find(|t| t.id == id);
    (scene(&s.from).map_or(0.0, |t| t.start), scene(&s.to).map_or(timeline.seconds, |t| t.end))
}
fn lay(over: &mut Sound, sound: &Sound, at: f64) {
    over.iter_mut().skip(sound::samples(at)).zip(sound).for_each(|(o, v)| *o = [o[0] + v[0], o[1] + v[1]]);
}

/// The music under the voice, as long as the video.
fn music(plan: &Plan, timeline: &Timeline) -> Result<Sound> {
    if plan.music.parts.is_empty() {
        return piece(plan, &plan.music, false, timeline.seconds);
    }
    let mut out: Sound = vec![[0.0; 2]; sound::samples(timeline.seconds)];
    for part in &plan.music.parts {
        let (from, to) = span(timeline, part);
        // Each piece fades out over the start of the next.
        let mut sound = piece(plan, &part.music, part.repeat, (to + 1.5).min(timeline.seconds) - from)?;
        let now = loudness(&sound);
        if now.is_finite() {
            sound::louder(&mut sound, -24.0 - now + part.music.gain_db);
        }
        sound::fade(&mut sound, 1.5, 1.5);
        lay(&mut out, &sound, from);
    }
    Ok(out)
}

/// One piece of music, written here or from a file.
fn piece(plan: &Plan, how: &Music, repeat: bool, seconds: f64) -> Result<Sound> {
    let length = sound::samples(seconds);
    let Some(file) = &how.file else {
        return Ok(if how.style.as_deref() == Some("none") { vec![[0.0; 2]; length] } else { compose(how, seconds) });
    };
    let whole = sound::read(&plan.file(file))?;
    let mut sound: Sound = whole.into_iter().skip(sound::samples(how.start)).take(length).collect();
    if repeat && sound.len() < length {
        sound = sound::repeat(&sound, length);
    }
    if sound.len() < length {
        return Err(format!("{file} lasts {:.1} s after its start, and the video {seconds:.1} s. Use a longer one, or in parts set loop", sound::seconds(sound.len())));
    }
    sound::fade(&mut sound, if how.start > 0.0 { 0.05 } else { 0.0 }, (seconds / 4.0).min(3.0));
    Ok(sound)
}

/// The sounds of places and clips, and the clips that speak. The speaking ones join the voice.
fn places(plan: &Plan, timeline: &Timeline, voice: &mut Sound) -> Result<Sound> {
    let level = Some(loudness(voice)).filter(|l| l.is_finite()).unwrap_or(-20.0);
    let mut out: Sound = vec![[0.0; 2]; voice.len()];
    let put = |mut sound: Sound, name: &str, at: f64, to: f64, over: &mut Sound| -> Result<()> {
        let now = loudness(&sound);
        if !now.is_finite() {
            return Err(format!("{name} is silent"));
        }
        sound::louder(&mut sound, to - now);
        lay(over, &sound, at);
        Ok(())
    };
    for s in &plan.ambience {
        let (from, to) = span(timeline, s);
        let mut sound = piece(plan, &s.music, s.repeat, to - from)?;
        sound::fade(&mut sound, 1.0, 1.0);
        put(sound, s.music.file.as_deref().unwrap_or_default(), from, level - 18.0 + s.music.gain_db, &mut out)?;
    }
    for (s, t) in plan.scenes.iter().zip(&timeline.scenes) {
        for c in s.clips.iter().filter(|c| c.sound.is_some()) {
            let mut sound: Sound = sound::read(&plan.file(&c.file))?.into_iter().skip(sound::samples(c.r#in)).take(sound::samples(c.duration)).collect();
            if c.sound.as_deref() == Some("voice") {
                sound::fade(&mut sound, 0.02, 0.02);
                put(sound, &c.file, t.start + c.start, level, voice)?;
            } else {
                sound::fade(&mut sound, 0.4, 0.4);
                put(sound, &c.file, t.start + c.start, level - 14.0, &mut out)?;
            }
        }
    }
    Ok(out)
}

/// When each letter of a line is said, from the words that were heard. Between them it goes evenly.
fn letters(text: &str, seconds: f64, heard: &[Word]) -> Option<Vec<f64>> {
    let count = text.chars().count();
    let (mut known, mut next, mut at, mut words) = (vec![(0usize, 0.0)], 0, 0, 0);
    for part in text.split_inclusive(char::is_whitespace) {
        let word = plain(part);
        if !word.is_empty() {
            words += 1;
            if let Some(n) = heard.iter().skip(next).take(4).position(|h| plain(&h.text) == word) {
                next += n + 1;
                if heard[next - 1].from > known[known.len() - 1].1 && at > 0 {
                    known.push((at, heard[next - 1].from));
                }
            }
        }
        at += part.chars().count();
    }
    // Too few to trust, or a script that has no spaces.
    if known.len() * 2 < words || words < 2 {
        return None;
    }
    known.push((count, seconds.max(known[known.len() - 1].1)));
    Some((0..=count).map(|i| {
        let n = known.iter().rposition(|k| k.0 <= i).unwrap_or(0).min(known.len() - 2);
        let ((a, from), (b, to)) = (known[n], known[n + 1]);
        from + (to - from) * (i - a) as f64 / (b - a).max(1) as f64
    }).collect())
}

/// Put everything together. Music and effects follow the level of the voice.
fn mix(voice: &Sound, mut music: Sound, mut effects: Sound, places: &Sound, plan: &Plan) -> Sound {
    let turn = |sound: &mut Sound, db: f64| if db.is_finite() { sound::louder(sound, db) };
    let level = loudness(voice);
    if level.is_finite() {
        // The level that only the very loudest moments pass.
        let mut all: Vec<f32> = voice.iter().map(|s| s[0].abs().max(s[1].abs())).collect();
        let near = all.len() * 999 / 1000;
        let loud = *all.select_nth_unstable_by(near, f32::total_cmp).1 as f64;
        let now = loudness(&music);
        turn(&mut music, level - UNDER + plan.music.gain_db - now);
        if plan.music.duck != Some(false) {
            let block = RATE / 100;
            let mut by = 1.0;
            let quiet = 10f64.powf(-DUCK / 20.0);
            let mut before = 1.0;
            for (part, said) in music.chunks_mut(block).zip(voice.chunks(block)) {
                let speaking = said.iter().flatten().any(|v| v.abs() as f64 > 0.1 * loud);
                let to = if speaking { quiet } else { 1.0 };
                by = to + (by - to) * (-0.01f64 / if to < by { 0.03 } else { 0.45 }).exp();
                for (i, s) in part.iter_mut().enumerate() {
                    let g = before + (by - before) * i as f64 / block as f64;
                    *s = s.map(|v| (v as f64 * g) as f32);
                }
                before = by;
            }
        }
        turn(&mut effects, 20.0 * (loud / effects::PEAK).log10() - EFFECT + plan.sfx.gain_db);
    } else {
        turn(&mut effects, -9.0 + plan.sfx.gain_db);
    }
    for (((o, v), e), p) in music.iter_mut().zip(voice).zip(&effects).zip(places) {
        *o = [o[0] + v[0] + e[0] + p[0], o[1] + v[1] + e[1] + p[1]];
    }
    let gain = (-16.0 - loudness(&music)).min(-1.5 - 20.0 * sound::peak(&music).max(1e-9).log10());
    turn(&mut music, gain);
    music
}

pub fn run(plan: &Plan) -> Result<()> {
    crate::ffmpeg::need()?;
    let missing = plan.missing().into_iter().filter(|f| !plan.scenes.iter().any(|s| s.images.contains(f) || s.clips.iter().any(|c| c.file == *f)) && !plan.assets.iter().any(|a| a.file == *f)).collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!("these files are missing: {}", missing.join(", ")));
    }
    let maker = Maker::new(plan.folder.join("made"));
    let mut notes = vec![];
    let ear = Ear::find();
    let (timeline, mut voice, under) = match song(plan, &maker)? {
        Some(mut song) => {
            let timeline = plan.sung(sound::seconds(song.len()).min(SONG))?;
            song.truncate(sound::samples(timeline.seconds));
            let length = song.len();
            (timeline, vec![[0.0; 2]; length], song)
        }
        None => {
            let lines = record(plan, &maker)?;
            let mut timeline = plan.placed(|l| sound::seconds(lines[&l.id].sound.len()))?;
            let mut voice: Sound = vec![[0.0; 2]; sound::samples(timeline.seconds)];
            for l in timeline.scenes.iter_mut().flat_map(|s| &mut s.lines) {
                let r = &lines[&l.id];
                lay(&mut voice, &r.sound, l.start);
                if let Some(ear) = &ear {
                    let words = ear.hear(&r.sound, &plan.language.to_lowercase(), &plan.made("lines"))?;
                    l.heard = letters(&l.text, l.end - l.start, &words);
                }
                notes.extend(r.problems.iter().map(|p| format!("line {}: {p}. Listen to it, and change its words or its seed", l.id)));
            }
            let under = music(plan, &timeline)?;
            (timeline, voice, under)
        }
    };
    let (effects, heard) = effects::track(plan, &timeline)?;
    let places = places(plan, &timeline, &mut voice)?;
    let whole = mix(&voice, under, effects, &places, plan);
    save(&plan.made("sound.wav"), &sound::wav(&whole))?;
    save(&plan.made("timeline.json"), serde_json::to_string_pretty(&timeline).map_err(|e| e.to_string())?.as_bytes())?;
    println!("{}: {:.1} s, {:.1} LUFS", plan.made("sound.wav").display(), timeline.seconds, loudness(&whole));
    for (s, planned) in timeline.scenes.iter().zip(&plan.scenes) {
        println!("- {} {:.1} to {:.1} s{}", s.id, s.start, s.end, if planned.lines.is_empty() { String::new() } else { format!(": {}", film::plan::count(planned.lines.len(), "line")) });
    }
    if plan.sfx.mode.as_deref() != Some("none") && heard.is_empty() {
        notes.push("no scene has a sound effect. Add some to sfx, or set sfx.mode to none if the user wants none".into());
    }
    notes.iter().for_each(|n| println!("- {n}"));
    Ok(())
}

/// Captions for a web page: each line in pieces of a readable length.
pub fn captions(plan: &Plan, timeline: &Timeline) -> String {
    let stamp = |s: f64| { let ms = (s * 1000.0).round() as u64; format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000) };
    let mut out = String::from("WEBVTT\n");
    // What is said in the scenes and in their clips, in order.
    let mut said: Vec<Spoken> = plan.scenes.iter().zip(&timeline.scenes).flat_map(|(s, t)| {
        let clips = s.clips.iter().flat_map(move |c| c.said.iter().map(move |w| {
            let at = |inside: f64| t.start + c.start + (inside - c.r#in).clamp(0.0, c.duration);
            Spoken { id: String::new(), speaker: String::new(), text: w.text.clone(), start: at(w.start), end: at(w.end), heard: None }
        }));
        t.lines.iter().cloned().chain(clips)
    }).filter(|l| l.end > l.start).collect();
    said.sort_by(|a, b| a.start.total_cmp(&b.start));
    for l in &said {
        let mut parts: Vec<String> = vec![];
        // Pieces of about the same length, so that none is one word.
        let letters = l.text.chars().count();
        let most = if letters <= 84 { 84 } else { letters / letters.div_ceil(76) + 8 };
        // A script without spaces breaks after its punctuation.
        for word in l.text.split_inclusive(|c: char| c.is_whitespace() || "，。？！；、".contains(c)) {
            match parts.last_mut().filter(|p| p.chars().count() + word.trim_end().chars().count() <= most) {
                Some(part) => part.push_str(word),
                None => parts.push(word.into()),
            }
        }
        let who = plan.speakers.iter().find(|s| s.id == l.speaker && plan.speakers.len() > 1).map_or(String::new(), |s| format!("<v {}>", s.name.as_ref().unwrap_or(&s.id)));
        let whole: usize = parts.iter().map(|p| p.chars().count()).sum();
        let mut at = l.start;
        for part in parts {
            let end = at + (l.end - l.start) * part.chars().count() as f64 / whole as f64;
            out += &format!("\n{} --> {}\n{who}{}\n", stamp(at), stamp(end), part.trim().replace('&', "&amp;").replace('<', "&lt;"));
            at = end;
        }
    }
    out
}

#[cfg(test)]
#[test]
fn letters_follow_the_words_that_were_heard() {
    let word = |from: f64, text: &str| Word { from, to: from + 0.2, text: text.into() };
    let times = letters("Look, a slow boat sinks.", 5.0, &[word(0.0, "Look"), word(2.0, "a"), word(2.4, "slow"), word(3.0, "goat"), word(4.0, "sinks")]).unwrap();
    assert_eq!((times[0], times[6], times[8], times[18]), (0.0, 2.0, 2.4, 4.0));
    assert!(times.windows(2).all(|t| t[0] <= t[1]) && times.len() == 25);
    assert_eq!(letters("Look, a slow boat sinks.", 5.0, &[word(0.0, "Hm")]), None);
}
