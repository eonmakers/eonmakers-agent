//! Recordings as samples: reading, checking, levels, fades and mixing. A recording on disk is never changed.
use super::plan::{Duck, DuckStyle, Finish, Lift, Master, Repair, RepairKind, pattern};
use crate::{Result, ffmpeg};
use serde_json::Value;
use std::ops::Range;
use std::path::Path;

pub const RATE: usize = 48_000;
/// Left and right.
pub type Sound = Vec<[f32; 2]>;

pub fn samples(seconds: f64) -> usize {
    (seconds * RATE as f64).round_ties_even().max(0.0) as usize
}
pub fn seconds(samples: usize) -> f64 {
    samples as f64 / RATE as f64
}
pub fn frames(frames: f64) -> usize {
    samples(frames / 24.0)
}
fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
fn mono(s: &[f32; 2]) -> f64 {
    (s[0] as f64 + s[1] as f64) / 2.0
}
fn scale(sound: &mut Sound, by: f64) {
    sound.iter_mut().flatten().for_each(|v| *v = (*v as f64 * by) as f32);
}
/// The loudness of some samples, as a root mean square.
fn power(sound: &[[f32; 2]]) -> f64 {
    (sound.iter().map(|s| mono(s).powi(2)).sum::<f64>() / sound.len().max(1) as f64).sqrt()
}

// ---------------------------------------------------------------- files

pub fn read(path: &Path) -> Result<Sound> {
    let args = ["-v", "error", "-i"].map(Into::into).into_iter().chain([path.as_os_str().to_owned()]).chain(["-map", "0:a:0", "-ar", "48000", "-c:a", "pcm_f32le", "-f", "wav", "-"].map(Into::into));
    let raw = ffmpeg::run("ffmpeg", args).map_err(|e| format!("{}: {e}", path.display()))?;
    let bad = || format!("{}: no sound could be read", path.display());
    let channels = raw.get(22..24).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).filter(|n| *n > 0).ok_or_else(bad)?;
    let start = raw.windows(4).position(|w| w == b"data").ok_or_else(bad)? + 8;
    let values: Vec<f32> = raw[start..].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    Ok(values.chunks_exact(channels).map(|c| [c[0], c[1.min(channels - 1)]]).collect())
}

/// A 16-bit WAV file.
pub fn wav(sound: &[[f32; 2]]) -> Vec<u8> {
    let size = sound.len() as u32 * 4;
    let mut out = Vec::with_capacity(size as usize + 44);
    out.extend(b"RIFF");
    out.extend((size + 36).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 4).to_le_bytes());
    out.extend(b"\x04\0\x10\0data");
    out.extend(size.to_le_bytes());
    out.extend(sound.iter().flatten().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0).round_ties_even() as i16).to_le_bytes()));
    out
}

// ---------------------------------------------------------------- checks on speech

/// Seconds in each step that is measured.
const STEP: f64 = 0.01;
/// A silence this long inside a phrase is heard as a stall.
const STALL: f64 = 0.3;

pub struct Speech {
    pub audible: bool,
    lead: f64,
    tail: f64,
    /// Start and length of each silence, in seconds.
    pauses: Vec<(f64, f64)>,
    /// How loud the last moment is, against the loudest.
    ending: f64,
}

/// Where the speech is. This measures sound and silence. It cannot hear words.
pub fn listen(sound: &[[f32; 2]]) -> Speech {
    let step = samples(STEP);
    let levels: Vec<_> = sound.chunks_exact(step).map(power).collect();
    let peak = levels.iter().copied().fold(0.0, f64::max);
    let on = |level: &f64| *level >= peak * gain(-30.0);
    let (Some(first), Some(last), true) = (levels.iter().position(on), levels.iter().rposition(on), peak >= gain(-60.0)) else {
        return Speech { audible: false, lead: seconds(sound.len()), tail: 0.0, pauses: vec![], ending: 0.0 };
    };
    let (mut pauses, mut start) = (vec![], None);
    for (i, level) in levels.iter().enumerate().take(last + 1).skip(first) {
        if !on(level) {
            start.get_or_insert(i);
        } else if let Some(from) = start.take() && i - from >= 10 {
            pauses.push((from as f64 * STEP, (i - from) as f64 * STEP));
        }
    }
    let end = &levels[levels.len().saturating_sub(3)..];
    let ending = (end.iter().map(|l| l * l).sum::<f64>() / end.len() as f64).sqrt();
    Speech { audible: true, lead: seconds(first * step), tail: seconds(sound.len() - (last + 1) * step), pauses, ending: 20.0 * (ending.max(1e-9) / peak).log10() }
}

pattern!(BREATH, r#"(?:[.,;:!?…—–，。？！、；：]+["'”’)\]]*|\s-)\s*(?=\w)"#);

impl Speech {
    /// What a listener would notice in a recorded line.
    pub fn problems(&self, text: &str, planned_pause: f64) -> Vec<String> {
        if !self.audible {
            return vec!["no speech can be heard".into()];
        }
        let mut found = vec![];
        let mut long: Vec<_> = self.pauses.iter().map(|p| p.1).filter(|s| *s >= STALL - 1e-9).collect();
        long.sort_by(|a, b| b.total_cmp(a));
        let longest = f64::max(0.9, planned_pause + 0.5);
        // The longest silences belong to the punctuation. The rest are stalls.
        let breaths = BREATH.find_iter(text.trim()).count();
        if long.first().is_some_and(|s| *s > longest) {
            found.push(format!("a pause of {:.2} s", long[0]));
        }
        if long.len() > breaths {
            let stalls = long[breaths..].iter().map(|s| format!("{s:.2} s")).collect::<Vec<_>>().join(", ");
            found.push(format!("it stops inside a phrase ({stalls})"));
        }
        if self.ending > -12.0 {
            found.push("the end is cut off".into());
        }
        found
    }
    /// Where the speech starts and ends, in a sound of this many samples.
    pub fn span(&self, length: usize) -> (f64, f64) {
        (if self.audible { self.lead } else { 0.0 }, seconds(length) - self.tail)
    }
    /// Seconds of long silence, to choose between recordings.
    pub fn stalled(&self) -> f64 {
        self.pauses.iter().map(|p| p.1).filter(|s| *s >= STALL - 1e-9).sum()
    }
    /// The samples to keep: the speech, and a breath on each side.
    fn kept(&self, length: usize) -> Range<usize> {
        if !self.audible {
            return 0..length;
        }
        samples(self.lead - 0.08)..length - samples(self.tail - 0.15)
    }
}

/// The spoken part of a recording, with soft edges where it was cut.
pub fn spoken(sound: &[[f32; 2]], speech: &Speech) -> Sound {
    let kept = speech.kept(sound.len());
    let mut out = sound[kept.clone()].to_vec();
    fade(&mut out, if kept.start > 0 { 0.005 } else { 0.0 }, if kept.end < sound.len() { 0.005 } else { 0.0 });
    out
}

/// A voice without long silences, or nothing if it has none. A cloned voice copies the pauses of its recording.
pub fn tighten(sound: &[[f32; 2]]) -> Option<Sound> {
    let (edge, keep) = (0.2, 0.15);
    let speech = listen(sound);
    let long: Vec<_> = speech.pauses.iter().filter(|p| p.1 > STALL + 1e-9).collect();
    if !speech.audible || (speech.lead <= edge && speech.tail <= edge && long.is_empty()) {
        return None;
    }
    let (start, end) = (samples(speech.lead - edge / 2.0), sound.len() - samples(speech.tail - edge / 2.0));
    let (mut out, mut cursor): (Sound, _) = (vec![], start);
    let join = |out: &mut Sound, piece: &[[f32; 2]]| {
        let n = samples(0.01).min(out.len()).min(piece.len());
        blend(out, piece, n);
    };
    for (from, length) in long {
        let (a, b) = (samples(*from), samples(*from) + samples(*length));
        join(&mut out, &sound[cursor..a + samples(keep / 2.0)]);
        cursor = b - samples(keep / 2.0);
    }
    join(&mut out, &sound[cursor..end]);
    Some(out)
}

/// Add `more` to the end of `out`, crossing over `n` samples.
fn blend(out: &mut Sound, more: &[[f32; 2]], n: usize) {
    let at = out.len() - n;
    for i in 0..n {
        let t = ramp(i, n);
        for c in 0..2 {
            out[at + i][c] = (out[at + i][c] as f64 * (1.0 - t) + more[i][c] as f64 * t) as f32;
        }
    }
    out.extend_from_slice(&more[n..]);
}
/// From 0 to 1 over `n` samples.
fn ramp(i: usize, n: usize) -> f64 {
    if n < 2 { 0.0 } else { i as f64 / (n - 1) as f64 }
}

/// Fade in and out, in seconds.
pub fn fade(sound: &mut Sound, fade_in: f64, fade_out: f64) {
    let length = sound.len();
    let (a, b) = (samples(fade_in).min(length), samples(fade_out).min(length));
    let quieter = |(s, by): (&mut [f32; 2], f64)| *s = s.map(|v| (v as f64 * by) as f32);
    sound.iter_mut().take(a).enumerate().map(|(i, s)| (s, ramp(i, a))).for_each(quieter);
    sound.iter_mut().rev().take(b).enumerate().map(|(i, s)| (s, ramp(i, b))).for_each(quieter);
}

// ---------------------------------------------------------------- levels

/// The level of what is heard: its quiet moments do not count.
pub fn level_of(sound: &[[f32; 2]]) -> f64 {
    let step = RATE / 50;
    let end = sound.len().saturating_sub(step).max(1);
    let blocks: Vec<_> = (0..end).step_by(step).filter(|_| !sound.is_empty()).map(|i| (power(&sound[i..(i + step).min(sound.len())]).powi(2) + 1e-12).sqrt()).collect();
    let peak = blocks.iter().copied().fold(0.0, f64::max);
    let loud: Vec<_> = blocks.into_iter().filter(|b| *b > peak * 0.12).collect();
    if loud.is_empty() { 1e-6 } else { (loud.iter().map(|b| b * b).sum::<f64>() / loud.len() as f64).sqrt().max(1e-6) }
}
pub fn level(sound: &mut Sound, db: f64) {
    let by = gain(db) / level_of(sound);
    scale(sound, by);
}
pub fn louder(sound: &mut Sound, db: f64) {
    scale(sound, gain(db));
}

/// How loud a sound is to a listener, in LUFS (ITU-R BS.1770). Silence is minus infinity.
pub fn loudness(sound: &[[f32; 2]]) -> f64 {
    let step = RATE / 10;
    let mut power = vec![0.0; sound.len() / step];
    for c in 0..2 {
        // Heard through a head, and with little care for the deepest sounds.
        let mut state = [[0.0; 2]; 2];
        for (i, s) in sound.iter().enumerate().take(power.len() * step) {
            let mut v = s[c] as f64;
            for (z, [b0, b1, b2, a1, a2]) in state.iter_mut().zip([[1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585], [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621]]) {
                let y = b0 * v + z[0];
                *z = [b1 * v - a1 * y + z[1], b2 * v - a2 * y];
                v = y;
            }
            power[i / step] += v * v / step as f64;
        }
    }
    let blocks: Vec<f64> = power.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let lufs = |p: f64| -0.691 + 10.0 * p.log10();
    let over = |least: f64| { let some: Vec<_> = blocks.iter().filter(|p| lufs(**p) > least).collect(); some.iter().copied().sum::<f64>() / some.len() as f64 };
    let first = over(-70.0);
    if first.is_finite() { lufs(over((lufs(first) - 10.0).max(-70.0))) } else { f64::NEG_INFINITY }
}
/// The highest point of the wave, also between samples.
pub fn peak(sound: &[[f32; 2]]) -> f64 {
    let lobe = |x: f64| if x.abs() < 1e-9 { 1.0 } else if x.abs() >= 8.0 { 0.0 } else { let p = std::f64::consts::PI * x; p.sin() / p * (p / 8.0).sin() / (p / 8.0) };
    let taps: Vec<[f64; 16]> = [0.25, 0.5, 0.75].iter().map(|part| std::array::from_fn(|i| lobe(i as f64 - 7.0 - part))).collect();
    let high = sound.iter().flatten().fold(0f32, |p, v| p.max(v.abs())) as f64;
    // Only near the highest samples can the wave be higher still.
    sound.windows(16).filter(|w| w[7].iter().chain(&w[8]).any(|v| v.abs() as f64 > high * 0.6)).flat_map(|w| taps.iter().flat_map(move |t| (0..2).map(move |c| w.iter().zip(t).map(|(s, k)| s[c] as f64 * k).sum::<f64>().abs()))).fold(high, f64::max)
}

/// Raise the quiet stretches smoothly, so that a dip does not sound like a break.
pub fn lift(sound: &mut Sound, lift: &Lift) {
    let step = RATE / 20;
    let gains: Vec<_> = (0..sound.len()).step_by(step).map(|i| {
        let around = &sound[i.saturating_sub(2 * step)..(i + 3 * step).min(sound.len())];
        (lift.floor_db - 20.0 * (power(around).powi(2) + 1e-12).sqrt().log10()).clamp(0.0, lift.max_db)
    }).collect();
    let at = |i: isize| gains[i.clamp(0, gains.len() as isize - 1) as usize];
    let smooth: Vec<_> = (0..gains.len() as isize).map(|i| (-4..=4).map(|k| at(i + k)).sum::<f64>() / 9.0).collect();
    for (i, s) in sound.iter_mut().enumerate() {
        let (k, part) = (i / step, (i % step) as f64 / step as f64);
        let next = smooth[(k + 1).min(smooth.len() - 1)];
        let by = gain(smooth[k] + (next - smooth[k]) * part);
        *s = s.map(|v| (v as f64 * by) as f32);
    }
}

/// Repeat a sound until it is `length` long, crossing each repeat over half a second.
pub fn repeat(sound: &Sound, length: usize) -> Sound {
    let mut out = sound.clone();
    let cross = samples(0.5).min(sound.len() / 4);
    while !sound.is_empty() && out.len() < length {
        blend(&mut out, sound, cross);
    }
    out.truncate(length);
    out
}

fn soft_clip(sound: &mut Sound, drive: f64) {
    sound.iter_mut().flatten().for_each(|v| *v = ((*v as f64 * drive).tanh() / drive) as f32);
}

/// Keep what is above `hz`, or below it. The `q` of each pass makes the filter's shape.
pub fn filter(sound: &mut Sound, hz: f64, q: f64, above: bool) {
    let (sin, cos) = (std::f64::consts::TAU * hz / RATE as f64).sin_cos();
    let a = sin / (2.0 * q);
    let side = if above { 1.0 + cos } else { 1.0 - cos };
    let (b0, b1) = (side / 2.0 / (1.0 + a), if above { -side } else { side } / (1.0 + a));
    let (a1, a2) = (-2.0 * cos / (1.0 + a), (1.0 - a) / (1.0 + a));
    for c in 0..2 {
        let (mut z1, mut z2) = (0.0, 0.0);
        for s in sound.iter_mut() {
            let x = s[c] as f64;
            let y = b0 * x + z1;
            (z1, z2) = (b1 * x - a1 * y + z2, b0 * x - a2 * y);
            s[c] = y as f32;
        }
    }
}

/// Correct parts of a clip's own sound, with soft edges inside each part.
pub fn repair(sound: &mut Sound, repairs: &[Repair]) {
    for r in repairs {
        let (from, to) = (frames(r.start_frame as f64), frames(r.end_frame as f64).min(sound.len()));
        if from >= to {
            continue;
        }
        let soften = r.action == RepairKind::Soften;
        // The filter starts a little early, so it has settled where it is first heard.
        let early = from.min(samples(0.05));
        let mut part = sound[from - early..to].to_vec();
        if let Some(hz) = r.lowpass_hz {
            // Fourth order: a Butterworth filter in two passes.
            [0.541_196_100_146_197, 1.306_562_964_876_376].iter().for_each(|q| filter(&mut part, hz, *q, false));
        }
        scale(&mut part, if soften { gain(r.gain_db.unwrap_or(0.0)) } else { 0.0 });
        let edge = samples(if soften { 0.2 } else { 0.01 }).min((to - from) / 2);
        for (i, new) in part[early..].iter().enumerate() {
            let t = ramp(i, edge).min(ramp(to - from - 1 - i, edge));
            let t = if edge < 2 { 1.0 } else { t.min(1.0) };
            let old = &mut sound[from + i];
            *old = [0, 1].map(|c| (old[c] as f64 * (1.0 - t) + new[c] as f64 * t) as f32);
        }
    }
}

/// What the plan's `mix.dialogue` asks for a supplied line.
pub fn finish(sound: &mut Sound, how: Option<&Finish>) {
    let Some(how) = how else { return };
    if let Some(hz) = how.highpass_hz {
        filter(sound, hz, std::f64::consts::FRAC_1_SQRT_2, true);
    }
    if let Some(db) = how.level_db {
        level(sound, db);
    }
    if let Some(drive) = how.soft_clip {
        soft_clip(sound, drive);
    }
}

// ---------------------------------------------------------------- the mix

#[derive(Clone, Copy, PartialEq)]
pub enum Layer {
    /// Dialogue.
    Line,
    /// A voice that is not dialogue, such as a phone.
    Voice,
    Music,
    Sound,
}

/// A sound in its place in the film, at its final level.
pub struct Piece {
    pub layer: Layer,
    /// It is laid over the clips' own sound, which does not follow it.
    pub laid: bool,
    pub at: usize,
    pub sound: Sound,
}

pub fn mix<'a>(length: usize, pieces: impl IntoIterator<Item = &'a Piece>) -> Sound {
    let mut out = vec![[0f32; 2]; length];
    for piece in pieces {
        for (to, from) in out.iter_mut().skip(piece.at).zip(&piece.sound) {
            to[0] += from[0];
            to[1] += from[1];
        }
    }
    out
}

/// How much to turn everything else down at each moment, so that speech is heard.
pub fn ducking(speech: &[(f64, f64)], slots: &[(i64, i64)], length: usize, depth: f64, how: &Duck) -> Vec<f32> {
    let mut out = vec![1.0; length];
    if depth == 0.0 {
        return out;
    }
    let low = gain(depth);
    if how.style == DuckStyle::Breathe {
        for (a, b) in speech {
            let (from, to) = (samples(a - how.lead_seconds).min(length), samples(b + how.tail_seconds).min(length));
            out[from..to.max(from)].fill(low as f32);
        }
        return smooth(&out, samples(how.ramp_seconds));
    }
    // Stay down through the short pauses of a conversation.
    let mut windows: Vec<(i64, i64)> = vec![];
    for (a, b) in slots {
        let (from, to) = ((a - 6).max(0), (b + 12).min(length as i64 / 2000));
        match windows.last_mut() {
            Some(last) if from - last.1 <= 12 => last.1 = last.1.max(to),
            _ => windows.push((from, to)),
        }
    }
    for (from, to) in windows {
        let (from, to) = (frames(from as f64), frames(to as f64).min(length));
        let edge = samples(0.15).min((to - from) / 2).max(1) as f64;
        for (i, g) in out[from..to].iter_mut().enumerate() {
            let down = (i.min(to - from - i) as f64 / edge).min(1.0);
            *g = (1.0 + (low - 1.0) * down) as f32;
        }
    }
    out
}

/// A moving average over `width` samples.
fn smooth(values: &[f32], width: usize) -> Vec<f32> {
    if width < 2 || values.is_empty() {
        return values.to_vec();
    }
    let at = |i: isize| values[i.clamp(0, values.len() as isize - 1) as usize] as f64;
    let after = (width as isize - 1) / 2;
    let mut sum: f64 = (after - width as isize + 1..=after).map(at).sum();
    (0..values.len() as isize).map(|i| {
        let now = sum / width as f64;
        sum += at(i + 1 + after) - at(i + after - width as isize + 1);
        now as f32
    }).collect()
}

pub fn shape(sound: &mut Sound, by: &[f32]) {
    sound.iter_mut().zip(by).for_each(|(s, g)| *s = s.map(|v| v * g));
}

/// The soft clip of the plan's master, or only a safe peak without one. Returns the change in level, in dB.
pub fn limit(sound: &mut Sound, master: Option<&Master>) -> f64 {
    if let Some(master) = master {
        if let Some(drive) = master.soft_clip {
            soft_clip(sound, drive);
        }
        return 0.0;
    }
    let peak = sound.iter().flatten().fold(0f32, |p, v| p.max(v.abs())) as f64;
    let by = (gain(-1.0) / peak.max(1e-9)).min(1.0);
    scale(sound, by);
    20.0 * by.log10()
}

/// The film's whole sound as the plan's master asks, as a WAV file, and the change in level in dB.
/// `folder` holds files for a moment.
pub fn finished(sound: &mut Sound, how: Option<&Master>, folder: &Path) -> Result<(Vec<u8>, f64)> {
    let mut change = limit(sound, how);
    let Some(how) = how.filter(|m| m.loudness_lufs.is_some()) else { return Ok((wav(sound), change)) };
    // Kept from distorting on the way. The loudness pass sets the final level.
    change += limit(sound, None);
    let (from, to) = (folder.join("eon-mix.wav"), folder.join("eon-master.wav"));
    super::takes::save(&from, &wav(sound))?;
    change += master(&from, &to, how)?;
    let bytes = std::fs::read(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    [from, to].iter().for_each(|p| drop(std::fs::remove_file(p)));
    Ok((bytes, change))
}

/// Bring a file to the loudness that the plan asks for. Returns the change in level, in dB.
fn master(from: &Path, to: &Path, how: &Master) -> Result<f64> {
    let Some(target) = how.loudness_lufs else { return Err("the plan's master has no loudness_lufs".into()) };
    let filter = format!("loudnorm=I={target}:TP={}:LRA={}", how.true_peak_db.unwrap_or(-1.0), how.lra.unwrap_or(11.0));
    let input = from.as_os_str();
    let first = format!("{filter}:print_format=json");
    let said = ffmpeg::said("ffmpeg", ["-hide_banner".as_ref(), "-nostdin".as_ref(), "-i".as_ref(), input, "-af".as_ref(), first.as_ref(), "-f".as_ref(), "null".as_ref(), "-".as_ref()])?;
    let found: Option<Value> = said.rfind('{').zip(said.rfind('}')).and_then(|(a, b)| serde_json::from_str(said.get(a..=b)?).ok());
    let found = found.ok_or("ffmpeg did not measure the loudness")?;
    let value = |name: &str| found[name].as_str().unwrap_or("0").to_string();
    let second = format!("{filter}:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}:linear=true", value("input_i"), value("input_tp"), value("input_lra"), value("input_thresh"), value("target_offset"));
    ffmpeg::run("ffmpeg", ["-v".as_ref(), "error".as_ref(), "-nostdin".as_ref(), "-y".as_ref(), "-i".as_ref(), input, "-af".as_ref(), second.as_ref(), "-ar".as_ref(), "48000".as_ref(), "-c:a".as_ref(), "pcm_s16le".as_ref(), to.as_os_str()])?;
    Ok(value("input_i").parse::<f64>().ok().filter(|v| v.is_finite()).map_or(0.0, |heard| target - heard))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tones and silences, in seconds. A silence is negative.
    fn made(parts: &[f64]) -> Sound {
        let mut out = vec![];
        for part in parts {
            let start = out.len();
            out.extend((0..samples(part.abs())).map(|i| [if *part > 0.0 { (((start + i) as f64) * 0.1).sin() as f32 * 0.3 } else { 0.0 }; 2]));
        }
        out
    }
    #[test]
    fn loudness_and_peaks_match_the_standard() {
        // A 997 Hz tone at full level on one side is -3.01 LUFS, and on both sides 0.
        let tone = |sides: f32| -> Sound { (0..samples(3.0)).map(|i| { let v = (std::f64::consts::TAU * 997.0 * i as f64 / RATE as f64).sin() as f32; [v, v * sides] }).collect() };
        near(loudness(&tone(0.0)), -3.01, 0.05);
        near(loudness(&tone(1.0)), 0.0, 0.05);
        assert_eq!(loudness(&vec![[0.0; 2]; RATE]), f64::NEG_INFINITY);
        // The samples of this wave miss its top by 3 dB.
        let quarter: Sound = (0..2000).map(|i| [(std::f64::consts::FRAC_PI_2 * i as f64 + std::f64::consts::FRAC_PI_4).sin() as f32; 2]).collect();
        near(peak(&quarter), 1.0, 0.02);
    }

    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() <= by, "{a} is not {b}");
    }

    #[test]
    fn stalls_and_cut_endings_are_heard() {
        let said = |parts: &[f64], text: &str| listen(&made(parts)).problems(text, 0.0);
        assert!(said(&[-0.2, 1.0, -0.5, 1.0, -0.2], "One, two").is_empty());
        assert!(said(&[-0.2, 1.0, -0.2, 1.0, -0.2], "One two").is_empty());
        assert_eq!(said(&[-0.2, 1.0, -0.5, 1.0, -0.2], "One two."), ["it stops inside a phrase (0.50 s)"]);
        assert_eq!(said(&[-0.2, 1.0, -1.2, 1.0, -0.2], "One, two"), ["a pause of 1.20 s"]);
        assert_eq!(said(&[-0.2, 1.0], "One"), ["the end is cut off"]);
        assert_eq!(said(&[-1.0], "One"), ["no speech can be heard"]);
        assert!(listen(&made(&[-0.2, 1.0, -1.2, 1.0, -0.2])).problems("One, two", 0.8).is_empty(), "the pause was planned");
    }

    #[test]
    fn only_silence_is_taken_out() {
        let line = made(&[-0.5, 1.0, -0.4, 1.0, -0.6]);
        near(seconds(spoken(&line, &listen(&line)).len()), 0.08 + 2.4 + 0.15, 0.02);
        let voice = tighten(&line).unwrap();
        near(seconds(voice.len()), 0.1 + 1.0 + 0.15 + 1.0 + 0.1, 0.03);
        assert!(tighten(&made(&[-0.1, 1.0, -0.2, 1.0, -0.1])).is_none());
    }

    #[test]
    fn levels_lengths_and_fades_are_exact() {
        let mut s = made(&[1.0]);
        level(&mut s, -30.0);
        near(20.0 * level_of(&s).log10(), -30.0, 0.01);
        assert_eq!(repeat(&s, samples(3.3)).len(), samples(3.3));
        fade(&mut s, 0.1, 0.1);
        assert_eq!((s[0], s[s.len() - 1]), ([0.0; 2], [0.0; 2]));
        let mut loud = vec![[1.5f32, -1.5]; 100];
        near(limit(&mut loud, None), -4.52, 0.01);
        near(loud[0][0] as f64, 0.891, 0.001);
        assert_eq!(wav(&made(&[0.5])).len(), 44 + 24_000 * 4);
    }

    #[test]
    fn a_clips_sound_is_repaired_with_soft_edges() {
        let repair_of = |action, start_frame, end_frame, gain_db, lowpass_hz| Repair { start_frame, end_frame, action, reason: String::new(), gain_db, lowpass_hz };
        let mut s: Sound = (0..RATE).map(|i| [((i as f64) * 0.1).sin() as f32 * 0.3; 2]).collect();
        repair(&mut s, &[repair_of(RepairKind::Soften, 6, 18, Some(-6.0), Some(1000.0)), repair_of(RepairKind::Mute, 20, 22, None, None)]);
        // Values from the tool that this replaces.
        for (i, expected) in [(11_990, -0.265765), (12_500, -0.102444), (16_000, -0.082965), (24_000, -0.094998), (24_005, -0.134202), (33_000, 0.165187), (35_990, -0.285784), (40_100, 0.230394), (40_300, 0.069034), (42_000, 0.0), (43_900, -0.221393), (44_010, 0.10885)] {
            near(s[i][0] as f64, expected, 2e-5);
        }
    }

    #[test]
    fn music_goes_down_under_speech_and_comes_back() {
        let hold = Duck { style: DuckStyle::Hold, lead_seconds: 0.12, tail_seconds: 0.15, ramp_seconds: 0.18 };
        let low = gain(-8.0) as f32;
        // Lines at 2 to 3 s and 3.5 to 4 s, in 8 s.
        let shape = ducking(&[], &[(48, 72), (84, 96)], samples(8.0), -8.0, &hold);
        assert_eq!((shape[0], shape[samples(2.5)], shape[samples(3.25)], shape[samples(7.0)]), (1.0, low, low, 1.0));
        let breathe = Duck { style: DuckStyle::Breathe, ..hold };
        let shape = ducking(&[(2.0, 2.5), (4.0, 5.0)], &[], samples(8.0), -8.0, &breathe);
        near(shape[samples(2.25)] as f64, low as f64, 1e-4);
        near(shape[samples(3.25)] as f64, 1.0, 1e-4);
        near(shape[samples(1.88)] as f64, (1.0 + low as f64) / 2.0, 0.01);
    }
}
