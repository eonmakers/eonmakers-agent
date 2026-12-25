//! What an agent needs to judge clips that it cannot watch or hear: a sheet of frames for each, and what can be measured.
use super::plan::{AudioMode, Clip, Plan, distinct};
use super::sound::{self, Sound};
use super::takes::Studio;
use super::words::{self, Ear};
use super::{prompt, render};
use crate::picture::{self, Cell};
use crate::{Result, ffmpeg};
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

const CELLS: usize = 16;

pub fn run(plan: &Plan, path: &Path, out: &Path, only: &[String]) -> Result<()> {
    if let Some(id) = only.iter().find(|id| !plan.clips.iter().any(|c| c.id == **id)) {
        return Err(format!("there is no clip called {id}"));
    }
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let folder = path.parent().unwrap_or(Path::new(""));
    let files = render::files(plan, folder)?;
    let studio = Studio::new(plan, &files, folder);
    let missing = studio.missing()?;
    if !missing.is_empty() {
        return Err(format!("{missing} to make first"));
    }
    let sources = render::sources(plan, &studio, &files, folder, &studio.record()?)?;
    let made: Vec<_> = sources.iter().map(|s| s.file()).collect();
    let ear = Ear::find();
    for (i, clip) in plan.clips.iter().enumerate().filter(|(_, c)| only.is_empty() || only.contains(&c.id)) {
        let Some(file) = &made[i] else {
            println!("{}: not made yet", clip.id);
            continue;
        };
        let before = i.checked_sub(1).and_then(|b| Some((&plan.clips[b], made[b].as_ref()?)));
        let sheet = out.join(format!("{}.jpg", clip.id));
        frames(plan, clip, file, before)?.save(&sheet)?;
        println!("{}: {}", clip.id, sheet.display());

        let prompt = prompt::compose(plan, clip);
        let lettering = distinct(clip.shots.iter().flat_map(|s| prompt::lettering(plan, clip, s, &prompt)));
        if !lettering.is_empty() {
            println!("- should read: {}", lettering.join(" / "));
        }
        let mut found = render::faults(plan, clip, file)?;
        if ffmpeg::video(file)?.sound {
            let sound = sound::read(file)?;
            found.extend(hiss(&sound).iter().map(|(a, b)| format!("flat hiss from {a:.1} to {b:.1} s. If it stands for weather, soften it and lay a recorded sound over it")));
            if !sound.iter().flatten().any(|v| v.abs() > 0.001) && !clip.dialogue.is_empty() {
                found.push("it is silent".into());
            }
            if let Some(ear) = ear.as_ref().filter(|_| !clip.dialogue.is_empty()) {
                let language = plan.audio.language.as_deref().unwrap_or("EN").to_lowercase();
                found.extend(words::compare(plan, &clip.dialogue, &ear.hear(&sound, &language, out)?));
            }
        }
        found.iter().for_each(|f| println!("- {f}"));
    }
    if ear.is_none() && plan.audio.mode != AudioMode::SourceTrack && plan.clips.iter().any(|c| !c.dialogue.is_empty()) {
        println!("Spoken {}", words::HOW);
    }
    Ok(())
}

/// The first and last frame of every shot, the middle of every line, and more in between.
/// The last frame of the clip before comes first, to compare clothes, hands and places across the cut.
fn frames(plan: &Plan, clip: &Clip, file: &Path, before: Option<(&Clip, &std::path::PathBuf)>) -> Result<picture::Picture> {
    let mut wanted: Vec<i64> = clip.shots.iter().flat_map(|s| [s.start_frame + 1, s.end_frame - 3]).collect();
    wanted.extend(clip.dialogue.iter().map(|l| (l.start_frame + l.end_frame) / 2));
    wanted.sort_unstable();
    wanted.dedup_by_key(|f| *f / 4);
    // Fill the longest gaps.
    while wanted.len() < CELLS - 1 {
        let Some((i, gap)) = wanted.windows(2).map(|w| w[1] - w[0]).enumerate().max_by_key(|(_, g)| *g).filter(|(_, g)| *g > 12) else { break };
        wanted.insert(i + 1, wanted[i] + gap / 2);
    }
    let (w, h) = plan.render.size();
    let (width, columns) = if h > w { (190, 8) } else { (384, 4) };
    let mut cells = vec![];
    if let Some((clip, file)) = before {
        let end = (clip.frames - 2) as f64 / 24.0;
        cells.push(Cell { label: format!("{} at its end", clip.id), picture: picture::frame(file, end, width)?, other: true });
    }
    let times: Vec<_> = wanted.iter().map(|f| *f as f64 / 24.0).collect();
    for (picture, frame) in picture::frames(file, &times, width)?.into_iter().zip(wanted) {
        let shot = clip.shots.iter().rposition(|s| s.start_frame <= frame).unwrap_or(0) + 1;
        cells.push(Cell { label: format!("shot {shot}  {:.1} s", frame as f64 / 24.0), picture, other: false });
    }
    Ok(picture::sheet(&cells, columns))
}

/// Stretches of at least a second that are flat noise. Rain is made of separate drops, so its loudness jumps about.
fn hiss(sound: &Sound) -> Vec<(f64, f64)> {
    let mono: Vec<f64> = sound.iter().map(|s| (s[0] as f64 + s[1] as f64) / 2.0).collect();
    let mut high = sound.clone();
    [0.541_196_100_146_197, 1.306_562_964_876_376].iter().for_each(|q| sound::filter(&mut high, 1000.0, *q, true));
    let high: Vec<f64> = high.iter().map(|s| (s[0] as f64 + s[1] as f64) / 2.0).collect();
    let step = sound::RATE / 2;
    let flat: Vec<bool> = mono.chunks_exact(step).zip(high.chunks_exact(step)).map(|(all, high)| {
        let level = 10.0 * (all.iter().map(|v| v * v).sum::<f64>() / step as f64 + 1e-18).log10();
        let mut peaks: Vec<f64> = high.chunks_exact(sound::RATE / 20).map(peakedness).collect();
        peaks.sort_by(f64::total_cmp);
        level > -42.0 && peaks[peaks.len() / 2] < 0.8 && brightness(all) > 0.08
    }).collect();
    let mut found = vec![];
    let mut from = None;
    for (i, flat) in flat.iter().copied().chain([false]).enumerate() {
        match (flat, from) {
            (true, None) => from = Some(i),
            (false, Some(a)) => {
                if i - a >= 2 {
                    found.push((a as f64 / 2.0, i as f64 / 2.0));
                }
                from = None;
            }
            _ => {}
        }
    }
    found
}
/// How much a sound's loud moments stand out: about 0 for noise, and well above for drops. This is excess kurtosis.
fn peakedness(sound: &[f64]) -> f64 {
    let n = sound.len() as f64;
    let mean = sound.iter().sum::<f64>() / n;
    let moment = |p: i32| sound.iter().map(|v| (v - mean).powi(p)).sum::<f64>() / n;
    let square = moment(2);
    if square == 0.0 { 0.0 } else { moment(4) / (square * square) - 3.0 }
}
/// The share of a sound's spectrum above 8 kHz.
fn brightness(sound: &[f64]) -> f64 {
    const N: usize = 16_384;
    let mut re: Vec<f64> = sound.iter().copied().chain(std::iter::repeat(0.0)).take(N).collect();
    let mut im = vec![0.0; N];
    transform(&mut re, &mut im);
    let size: Vec<f64> = (0..N / 2).map(|i| re[i].hypot(im[i])).collect();
    let edge = 8000 * N / sound::RATE;
    size[edge..].iter().sum::<f64>() / (size.iter().sum::<f64>() + 1e-12)
}
/// A Fourier transform in place. The length is a power of two.
pub fn transform(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f64 / (2 * half) as f64).sin_cos();
            for a in (k..n).step_by(2 * half) {
                let b = a + half;
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_told_from_drops_and_tones() {
        let mut state = 7u64;
        let mut chance = || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        // Twelve chances added up are close to a normal spread.
        let noise: Sound = (0..sound::RATE * 2).map(|_| [((0..12).map(|_| chance()).sum::<f64>() - 6.0) as f32 * 0.1; 2]).collect();
        assert_eq!(hiss(&noise), [(0.0, 2.0)]);
        let drops: Sound = noise.iter().enumerate().map(|(i, s)| if i % 1200 < 40 { s.map(|v| v * 6.0) } else { [0.0; 2] }).collect();
        assert!(hiss(&drops).is_empty());
        let tone: Sound = (0..sound::RATE * 2).map(|i| [(i as f32 * 0.05).sin() * 0.3; 2]).collect();
        assert!(hiss(&tone).is_empty());
    }

    #[test]
    fn a_transform_finds_the_tone() {
        let mut re: Vec<f64> = (0..64).map(|i| (TAU * 5.0 * i as f64 / 64.0).cos()).collect();
        let mut im = vec![0.0; 64];
        transform(&mut re, &mut im);
        let sizes: Vec<_> = (0..32).map(|i| re[i].hypot(im[i]).round()).collect();
        assert_eq!(sizes.iter().position(|s| *s == 32.0), Some(5));
        assert_eq!(sizes.iter().sum::<f64>(), 32.0);
    }
}
