//! Background music written on the spot: chords, a groove and a shape, from a style, a mood and a seed.
//! It has an opening, full and lighter parts so that it does not seem to repeat, and a last chord that fades.
use super::plan::Music;
use super::tone::{Dice, Mono, RATE, above, band, below, count, echo, glide, over, shaped, sine, sum};
use crate::film::sound::{Sound, loudness};
use std::f64::consts::{PI, TAU};

fn hz(note: i32) -> f64 {
    440.0 * 2f64.powf((note - 69) as f64 / 12.0)
}
/// Rise, die away at a rate, and let go at the end.
fn held(sound: Mono, rise: f64, release: f64, decay: f64) -> Mono {
    let seconds = sound.len() as f64 / RATE;
    shaped(sound, move |t| (t / rise.max(1e-4)).min(1.0) * (-decay * t).exp() * ((seconds - t) / release.min(seconds)).min(1.0))
}

// ---- instruments: one note each

fn keys(f: f64, s: f64) -> Mono {
    held(over(s, |t| 0.75 * (TAU * f * t + 1.1 * (-4.0 * t).exp() * sine(2.0 * f, t)).sin() + 0.25 * sine(2.0 * f, t) * (-3.0 * t).exp()), 0.004, 0.15, 1.4)
}
fn pad(f: f64, s: f64) -> Mono {
    let voices = [-8.0, 0.0, 7.0].map(|cents: f64| f * 2f64.powf(cents / 1200.0));
    held(over(s, |t| voices.iter().map(|f| 2.0 * (f * t).fract() - 1.0).sum::<f64>() / 3.0), (s / 3.0).min(0.6), (s / 3.0).min(0.8), 0.0)
}
fn bass(f: f64, s: f64, bright: f64) -> Mono {
    held(over(s, |t| sine(f, t) + bright * (3.0 * sine(f, t)).tanh()), 0.008, 0.06, 1.8)
}
/// A string: a burst of noise that runs round a loop and softens each time.
fn pluck(f: f64, s: f64, dice: &mut Dice, bright: f64) -> Mono {
    let loop_ = ((RATE / f).round() as usize).max(2);
    let mut out = vec![0.0; count(s)];
    let mut last = 0.0;
    for i in 0..out.len() {
        let burst = if i < loop_ { dice.between(-1.0, 1.0) } else { 0.0 };
        let back = |n: usize| if i >= n { out[i - n] } else { 0.0 };
        out[i] = bright * burst + (1.0 - bright) * last + 0.497 * (back(loop_) + back(loop_ + 1));
        last = burst;
    }
    held(out, 0.001, 0.05, 0.0)
}
fn square(f: f64, s: f64, duty: f64, decay: f64) -> Mono {
    held(over(s, |t| if (f * t).fract() < duty { 0.5 } else { -0.5 }), 0.002, 0.03, decay)
}
fn triangle(f: f64, s: f64) -> Mono {
    held(over(s, |t| 2.0 * (2.0 * (f * t).fract() - 1.0).abs() - 1.0), 0.003, 0.03, 0.0)
}
fn kick(tight: f64) -> Mono {
    shaped(glide(0.35, |t| 45.0 + 80.0 * (-30.0 * t * tight).exp()), |t| (-9.0 * t * tight).exp())
}
fn snare(dice: &mut Dice, tone: f64) -> Mono {
    let noise = shaped(band(dice.noise(count(0.22)), 1200.0, 7000.0), |t| (-18.0 * t).exp());
    sum([(noise, 0.6), (over(0.22, |t| sine(190.0, t) * (-25.0 * t).exp()), tone)])
}
fn hat(dice: &mut Dice, s: f64) -> Mono {
    shaped(above(dice.noise(count(s)), 8000.0), |t| (-t / (s / 4.0)).exp())
}
fn shaker(dice: &mut Dice) -> Mono {
    shaped(band(dice.noise(count(0.09)), 4000.0, 11000.0), |t| (t / 0.02).min(1.0) * (-40.0 * t).exp())
}
fn tom(dice: &mut Dice, f: f64) -> Mono {
    let hit = shaped(below(dice.noise(count(0.8)), 400.0), |t| (-30.0 * t).exp());
    shaped(sum([(glide(0.8, |t| f * (1.0 + 0.5 * (-12.0 * t).exp())), 1.0), (hit, 0.6)]), |t| (-4.5 * t).exp())
}

// ---- the band

/// Instruments with their side, from -1 on the left to 1 on the right, and their level.
const BAND: [(f64, f64); 7] = [(0.0, 0.9), (0.25, 0.35), (0.0, 0.8), (-0.2, 0.55), (0.15, 0.32), (0.3, 0.42), (-0.35, 0.38)];
const DRUMS: usize = 0;
const HATS: usize = 1;
const BASS: usize = 2;
const CHORDS: usize = 3;
const PAD: usize = 4;
const LEAD: usize = 5;
const ARP: usize = 6;

struct Band(Vec<Mono>);
impl Band {
    fn play(&mut self, who: usize, at: f64, sound: &[f64], level: f64) {
        let track = &mut self.0[who];
        track.iter_mut().skip((at * RATE) as usize).zip(sound).for_each(|(o, v)| *o += v * level);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Opening,
    Full,
    Light,
    End,
}

pub fn compose(how: &Music, seconds: f64) -> Sound {
    let mood = how.mood.as_deref().unwrap_or("calm");
    let style = how.style.as_deref().unwrap_or(match mood { "warm" => "acoustic", "bright" => "electronic", "tense" => "cinematic", _ => "lofi" });
    let tempo = how.tempo.unwrap_or(match style { "chiptune" => 120.0, "ambient" => 70.0, "electronic" => 112.0, "acoustic" => 92.0, "cinematic" => 84.0, _ => 82.0 });
    let key = match how.key.as_deref() { Some("D") => 2, Some("E") => 4, Some("F") => 5, Some("G") => 7, Some("A") => 9, Some("B") => 11, _ => 0 };
    // Each chord by its distance from the key, and whether it is minor.
    let chords: [(i32, bool); 4] = match mood {
        "bright" => [(0, false), (7, false), (9, true), (5, false)],
        "warm" => [(0, false), (5, false), (9, true), (7, false)],
        "tense" => [(9, true), (5, false), (0, false), (7, false)],
        _ => [(0, false), (9, true), (5, false), (7, false)],
    };
    let mut dice = Dice::new(how.seed * 1000 + style.bytes().map(u64::from).sum::<u64>() * 12 + key as u64);
    let beat = 60.0 / tempo;
    let bar = beat * if style == "ambient" { 8.0 } else { 4.0 };
    let half = beat / 2.0;
    let length = (seconds * RATE).ceil() as usize;
    let bars = ((seconds / bar).ceil() as usize + 1).max(6);
    let mut band_ = Band(vec![vec![0.0; length]; BAND.len()]);
    let b = &mut band_;
    let swing = if style == "lofi" { 0.12 * half } else { 0.0 };

    for n in 0..bars - 1 {
        let part = if n < 4 { Part::Opening } else if n >= bars - 2 { Part::End } else if (n - 4) / 8 % 2 == 0 { Part::Full } else { Part::Light };
        let (full, last) = (part == Part::Full, part == Part::End);
        let (playing, light) = (!last, !full);
        let drums = playing && part != Part::Opening;
        let at = n as f64 * bar;
        let (away, minor) = chords[n % 4];
        let root = 48 + (key + away) % 12;
        let mut notes = vec![root + 12, root + 12 + if minor { 3 } else { 4 }, root + 19];
        if matches!(style, "lofi" | "acoustic" | "ambient") {
            notes.push(root + 12 + if minor { 10 } else { 11 });
        }
        let note = |i: usize| notes[i % notes.len()];
        // The last chord rings over two bars.
        let hold = bar * if last { 2.0 } else { 1.0 };
        let step = |i: usize| at + i as f64 * half + if i % 2 == 1 { swing } else { 0.0 };
        let shape = if part == Part::Light { [0, 2, 1, 3, 0, 2, 3, 1] } else { [0, 1, 2, 3, 2, 1, 2, 3] };
        let all = |make: &dyn Fn(f64) -> Mono, notes: &[i32], move_: i32| sum(notes.iter().map(|k| (make(hz(k + move_)), 1.0)));
        match style {
            "chiptune" => {
                (0..8).for_each(|i| b.play(BASS, at + i as f64 * half, &triangle(hz(root - 12 + if i % 2 == 1 { 7 } else { 0 }), half), 0.8));
                if drums {
                    for i in 0..8 {
                        if matches!(i, 0 | 3 | 4) { b.play(DRUMS, step(i), &kick(1.8), 0.56) }
                        if matches!(i, 2 | 6) { b.play(DRUMS, step(i), &hat(&mut dice, 0.09), 1.0) }
                        b.play(HATS, step(i), &hat(&mut dice, 0.025), 0.4);
                    }
                }
                for i in 0..if playing { 16 } else { 0 } {
                    b.play(ARP, at + i as f64 * beat / 4.0, &square(hz(note(shape[i % 8]) + 12), beat / 4.0, 0.125, 9.0), 0.45);
                }
                for i in 0..if full { 4 } else { 0 } {
                    b.play(LEAD, at + i as f64 * beat, &square(hz(note(dice.pick(4)) + 12), beat * 0.85, 0.5, 2.5), 0.5);
                }
                if last {
                    b.play(LEAD, at, &all(&|f| square(f, hold, 0.5, 0.8), &notes, 12), 0.2);
                }
            }
            "ambient" => {
                b.play(PAD, at, &all(&|f| pad(f, hold + bar * 0.4), &notes, 0), 1.0 / notes.len() as f64);
                b.play(BASS, at, &held(over(hold + 1.2, |t| sine(hz(root - 12), t)), 0.8, 1.6, 0.0), 0.6);
                for _ in 0..if light { 0 } else { 3 } {
                    let (when, which) = (dice.between(0.0, bar * 0.9), dice.pick(4));
                    b.play(LEAD, at + when, &keys(hz(note(which) + 24), 3.0), 0.35);
                }
                for (i, k) in shape.iter().take(if part == Part::Light { 8 } else { 0 }).enumerate() {
                    b.play(ARP, at + i as f64 * bar / 8.0, &pluck(hz(note(*k) + 12), 1.5, &mut dice, 0.3), 0.4);
                }
            }
            "electronic" => {
                b.play(PAD, at, &all(&|f| pad(f, hold), &notes, 0), 1.0 / 3.0);
                if drums {
                    for i in 0..4 {
                        b.play(DRUMS, at + i as f64 * beat, &kick(1.0), 0.95);
                        b.play(HATS, at + (i as f64 + 0.5) * beat, &hat(&mut dice, 0.07), 0.9);
                    }
                    for i in [1.0, 3.0] { b.play(DRUMS, at + i * beat, &snare(&mut dice, 0.25), if light { 0.45 } else { 0.6 }) }
                    for i in 0..16 { b.play(ARP, at + i as f64 * beat / 4.0, &pluck(hz(note(shape[i % 8]) + 12), half, &mut dice, 0.6), 0.55) }
                }
                for i in 0..if playing { 8 } else { 0 } {
                    b.play(BASS, step(i), &bass(hz(root - 12), half * 0.9, 0.6), if i % 2 == 1 { 0.75 } else { 0.9 });
                }
            }
            "acoustic" => {
                let pattern = if part == Part::Light { [0, 3, 2, 1, 2, 3, 1, 2] } else { [0, 2, 1, 3, 2, 1, 3, 2] };
                if last {
                    notes.iter().enumerate().for_each(|(i, k)| b.play(ARP, at + i as f64 * 0.05, &pluck(hz(*k), hold, &mut dice, 0.45), 0.6));
                } else {
                    (0..8).for_each(|i| b.play(ARP, step(i), &pluck(hz(note(pattern[i])), beat * 1.5, &mut dice, 0.45), 0.7));
                    b.play(BASS, at + 2.0 * beat, &bass(hz(root - 5), beat * 1.9, 0.05), 0.7);
                }
                b.play(BASS, at, &bass(hz(root - 12), beat * 1.9, 0.05), 0.85);
                b.play(PAD, at, &all(&|f| pad(f, hold), &notes[..3], 0), 0.35 / 3.0);
                if drums {
                    (0..8).for_each(|i| b.play(HATS, step(i), &shaker(&mut dice), if i % 2 == 1 { 0.9 } else { 0.5 }));
                    for i in if full { &[0.0, 2.0][..] } else { &[] } { b.play(DRUMS, at + i * beat, &below(kick(1.5), 900.0), 0.45) }
                }
            }
            "cinematic" => {
                b.play(PAD, at, &all(&|f| pad(f, hold + 0.5), &notes, -12), 1.0 / 3.0);
                b.play(BASS, at, &pad(hz(root - 24), hold + 0.5), 0.9);
                for i in 0..if playing { 8 } else { 0 } {
                    b.play(CHORDS, at + i as f64 * half, &keys(hz(note([0, 2, 1, 2, 0, 2, 1, 2][i]) + 12), half * 1.6), if light { 0.45 } else { 0.6 });
                }
                if drums {
                    b.play(DRUMS, at, &tom(&mut dice, 70.0), 0.9);
                    for (i, level) in if full { &[(2.5, 0.6), (3.0, 0.7)][..] } else { &[] } { b.play(DRUMS, at + i * beat, &tom(&mut dice, 95.0), *level) }
                }
            }
            _ => {
                // lofi
                b.play(PAD, at, &all(&|f| pad(f, hold + 0.6), &notes[..3], 0), 0.55 / 3.0);
                notes.iter().enumerate().for_each(|(i, k)| b.play(CHORDS, at + i as f64 * 0.012, &keys(hz(*k), bar * 0.95), 0.5));
                b.play(BASS, at, &bass(hz(root - 12), beat * 1.8, 0.15), 0.9);
                if playing {
                    b.play(CHORDS, at + 2.5 * beat, &all(&|f| keys(f, beat), &notes[1..], 0), 0.35 / 3.0);
                    b.play(BASS, at + 2.5 * beat, &bass(hz(root - 5), beat, 0.15), 0.7);
                }
                if drums {
                    for i in [0.0, 2.5] { b.play(DRUMS, at + i * beat, &kick(1.3), 0.8) }
                    for i in [1.0, 3.0] { b.play(DRUMS, at + i * beat, &below(snare(&mut dice, 0.15), 3500.0), 0.55) }
                    (0..8).for_each(|i| b.play(HATS, step(i), &hat(&mut dice, 0.04), if i % 2 == 1 { 0.5 } else { 0.8 }));
                }
                for i in 0..if part == Part::Light { 4 } else { 0 } {
                    b.play(LEAD, at + i as f64 * beat, &keys(hz(note(shape[i * 2]) + 12), beat * 0.9), 0.3);
                }
            }
        }
    }

    // ---- the room and the finish
    let mut sides: Vec<Mono> = (0..2).map(|c| sum(band_.0.iter().zip(BAND).map(|(track, (side, level))| {
        let angle = (side + 1.0) * PI / 4.0;
        (track.clone(), level * if c == 0 { angle.cos() } else { angle.sin() })
    }))).collect();
    let far = matches!(style, "ambient" | "cinematic");
    let room = if far { 2.8 } else { 1.6 };
    let wet = match style { "chiptune" => 0.08, "ambient" => 0.55, "electronic" => 0.15, "acoustic" => 0.22, "cinematic" => 0.4, _ => 0.18 };
    let power = |s: &Mono| s.iter().map(|v| v * v).sum::<f64>() / s.len().max(1) as f64;
    let crackle: Vec<(usize, f64)> = (0..if style == "lofi" { (seconds * 6.0) as usize } else { 0 }).map(|_| (dice.pick(length), dice.between(-0.3, 0.3))).collect();
    for side in &mut sides {
        if style == "electronic" {
            // The music gives way to each beat of the drum.
            *side = shaped(std::mem::take(side), |t| 1.0 - 0.35 * (-(t % beat) * 10.0).exp());
        }
        let tail = shaped(dice.noise(count(room)), |t| (-6.9 * t / room).exp());
        let far = echo(side, &below(tail, 5000.0));
        let by = wet * (power(side) / power(&far).max(1e-12)).sqrt();
        side.iter_mut().zip(far).for_each(|(o, v)| *o += v * by);
        if style == "lofi" {
            *side = below(std::mem::take(side), 4200.0);
            let mut dust = vec![0.0; length];
            crackle.iter().for_each(|(i, v)| dust[*i] = *v);
            side.iter_mut().zip(below(dust, 3000.0)).for_each(|(o, v)| *o += v * 0.05);
        }
        // Speech is clearest from 1 to 4 kHz, so leave it some room.
        let voice = band(side.clone(), 1200.0, 3800.0);
        side.iter_mut().zip(voice).for_each(|(o, v)| *o -= 0.35 * v);
        let (rise, fall) = ((seconds / 8.0).min(1.0), (seconds / 4.0).min(3.0));
        *side = shaped(above(std::mem::take(side), 35.0), |t| (t / rise).min((seconds - t) / fall).clamp(0.0, 1.0));
    }
    let mut out: Sound = sides[0].iter().zip(&sides[1]).map(|(l, r)| [*l as f32, *r as f32]).collect();
    let peak = out.iter().flatten().fold(0f32, |p, v| p.max(v.abs())) as f64;
    let by = 10f64.powf((-16.0 - loudness(&out)) / 20.0).min(0.9 / peak.max(1e-9)) as f32;
    out.iter_mut().flatten().for_each(|v| *v *= by);
    out
}

#[cfg(test)]
#[test]
fn every_style_makes_music_that_lasts() {
    for style in ["lofi", "chiptune", "ambient", "electronic", "acoustic", "cinematic"] {
        let how = Music { style: Some(style.into()), ..Music::default() };
        let sound = compose(&how, 20.0);
        assert_eq!(sound.len(), 20 * 48_000);
        let loud = loudness(&sound);
        assert!((-22.0..=-15.9).contains(&loud), "{style}: {loud}");
        assert!(sound.iter().flatten().all(|v| v.is_finite() && v.abs() <= 0.901));
        // It is heard all the way, and ends quietly.
        for part in sound.chunks(48_000 * 5).take(3) {
            assert!(loudness(part) > -40.0, "{style}");
        }
        assert!(sound[sound.len() - 100..].iter().flatten().all(|v| v.abs() < 0.01));
    }
}
