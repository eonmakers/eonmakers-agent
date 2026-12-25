//! Short sounds for moving graphics, made on the spot.
use super::plan::{Plan, Timeline};
use super::tone::{Dice, Mono, RATE, above, band, below, count, glide, over, shaped, sine, sum};
use crate::Result;
use crate::film::sound::{self, Sound};
use std::f64::consts::PI;

/// The highest point of every sound, before its own level.
pub const PEAK: f64 = 0.5;

fn fall(attack: f64, decay: f64) -> impl Fn(f64) -> f64 {
    move |t| (t / attack).min(1.0) * (-t / decay).exp()
}
fn slide(seconds: f64, from: f64, to: f64) -> Mono {
    glide(seconds, move |t| from * (to / from).powf(t / seconds))
}
fn click(dice: &mut Dice) -> Mono {
    sum([(shaped(dice.noise(count(0.04)), fall(0.0005, 0.003)), 0.6), (shaped(over(0.04, |t| sine(2200.0, t)), fall(0.0005, 0.008)), 1.0)])
}

/// A sound by its name, and how long it takes to reach its moment.
fn made(name: &str, dice: &mut Dice) -> (Sound, f64) {
    let both = |mono: Mono| -> Sound { mono.into_iter().map(|v| [v as f32; 2]).collect() };
    match name {
        "whoosh" => {
            let noise = dice.noise(count(0.7));
            let (low, high) = (band(noise.clone(), 300.0, 1200.0), band(noise, 1200.0, 4000.0));
            let n = low.len() as f64;
            let sound = low.iter().zip(high).enumerate().map(|(i, (low, high))| {
                let part = i as f64 / n;
                let v = (low * (1.0 - part) + high * part) * (PI * part).sin().powi(2);
                let side = part * 1.6 - 0.8;
                [(v * (1.0 - side) / 2.0) as f32, (v * (1.0 + side) / 2.0) as f32]
            }).collect();
            (sound, 0.35)
        }
        "riser" => {
            let noise = band(dice.noise(count(1.5)), 800.0, 6000.0);
            (both(shaped(sum([(slide(1.5, 200.0, 1400.0), 0.6), (noise, 0.4)]), |t| (t / 1.5).powi(2))), 1.5)
        }
        "pop" => (both(shaped(slide(0.12, 900.0, 220.0), fall(0.002, 0.03))), 0.0),
        "click" => (both(click(dice)), 0.0),
        "tick" => (both(shaped(over(0.03, |t| sine(3200.0, t)), fall(0.0005, 0.005))), 0.0),
        "ding" => (both(shaped(over(1.4, |t| [(1.0, 1.0), (2.76, 0.35), (5.4, 0.12)].iter().map(|(h, a)| a * sine(1318.5 * h, t)).sum()), fall(0.003, 0.45))), 0.0),
        "chime" => {
            let bell = |i: usize, t: f64| if t < 0.0 { 0.0 } else { sine([1046.5, 1318.5, 1568.0][i], t) * fall(0.003, 0.35)(t) };
            (both(over(1.6, |t| (0..3).map(|i| bell(i, t - i as f64 * 0.11)).sum())), 0.0)
        }
        "thud" => {
            let hit = shaped(below(dice.noise(count(0.45)), 300.0), fall(0.001, 0.03));
            (both(sum([(shaped(slide(0.45, 110.0, 45.0), fall(0.002, 0.12)), 1.0), (hit, 0.5)])), 0.0)
        }
        "glitch" => {
            let mut out = vec![0.0; count(0.28)];
            for _ in 0..7 {
                let (start, length, f) = (dice.pick(out.len() - 1200), 300 + dice.pick(900), dice.between(200.0, 2000.0));
                (0..length).for_each(|i| out[start + i] += 0.5 * sine(f, i as f64 / RATE).signum());
            }
            (both(out), 0.0)
        }
        _ => {
            // typing
            let mut out = vec![0.0; count(0.7)];
            let mut at = 0;
            while at + 2000 < out.len() {
                let level = dice.between(0.5, 1.0);
                click(dice).iter().take(1800).enumerate().for_each(|(i, v)| out[at + i] += v * level);
                at += count(dice.between(0.06, 0.11));
            }
            (both(above(out, 60.0)), 0.0)
        }
    }
}

/// Every sound of the plan in its place, and when each is heard.
pub fn track(plan: &Plan, timeline: &Timeline) -> Result<(Sound, Vec<(String, f64)>)> {
    let mut out: Sound = vec![[0.0; 2]; sound::samples(timeline.seconds)];
    let mut heard = vec![];
    for (n, scene) in plan.scenes.iter().enumerate() {
        for cue in &scene.sfx {
            let (mut sound, lead) = match &cue.file {
                Some(file) => (sound::read(&plan.file(file))?, 0.0),
                None => made(cue.sound.as_deref().unwrap_or("pop"), &mut Dice::new(heard.len() as u64)),
            };
            let name = cue.sound.as_ref().or(cue.file.as_ref()).cloned().unwrap_or_default();
            let peak = sound.iter().flatten().fold(0f32, |p, v| p.max(v.abs())) as f64;
            if peak <= 0.0 {
                return Err(format!("{name} is silent"));
            }
            let by = (PEAK / peak * 10f64.powf(cue.gain_db / 20.0)) as f32;
            sound.iter_mut().flatten().for_each(|v| *v *= by);
            let at = timeline.when(n, cue);
            for (o, v) in out.iter_mut().skip(sound::samples(at - lead)).zip(sound) {
                (o[0], o[1]) = (o[0] + v[0], o[1] + v[1]);
            }
            heard.push((name, at));
        }
    }
    Ok((out, heard))
}

#[cfg(test)]
#[test]
fn every_sound_can_be_heard() {
    for name in ["whoosh", "pop", "click", "tick", "ding", "chime", "thud", "riser", "glitch", "typing"] {
        let (sound, _) = made(name, &mut Dice::new(1));
        assert!(sound.iter().flatten().any(|v| v.abs() > 0.05) && sound.iter().flatten().all(|v| v.is_finite()), "{name}");
    }
}
