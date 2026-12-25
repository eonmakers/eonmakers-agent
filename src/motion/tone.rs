//! Simple sounds made from numbers: waves, noise, filters and echoes. The same seed always makes the same sound.
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

pub const RATE: f64 = 48_000.0;
pub type Mono = Vec<f64>;

pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Self {
        Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d)
    }
    /// A number from 0 to 1.
    pub fn part(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as f64 / u64::MAX as f64
    }
    pub fn between(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * self.part()
    }
    pub fn pick(&mut self, count: usize) -> usize {
        ((self.part() * count as f64) as usize).min(count - 1)
    }
    pub fn noise(&mut self, n: usize) -> Mono {
        (0..n).map(|_| (-2.0 * self.part().max(1e-12).ln()).sqrt() * (TAU * self.part()).cos()).collect()
    }
}

pub fn count(seconds: f64) -> usize {
    (seconds * RATE) as usize
}
/// A sound of `seconds` from a function of time.
pub fn over(seconds: f64, f: impl Fn(f64) -> f64) -> Mono {
    (0..count(seconds)).map(|i| f(i as f64 / RATE)).collect()
}
pub fn sine(f: f64, t: f64) -> f64 {
    (TAU * f * t).sin()
}
/// A tone whose pitch follows a function of time.
pub fn glide(seconds: f64, pitch: impl Fn(f64) -> f64) -> Mono {
    let mut turn = 0.0;
    (0..count(seconds)).map(|i| { turn += pitch(i as f64 / RATE) / RATE; (TAU * turn).sin() }).collect()
}
/// Shape a sound with a function of time.
pub fn shaped(mut sound: Mono, f: impl Fn(f64) -> f64) -> Mono {
    sound.iter_mut().enumerate().for_each(|(i, v)| *v *= f(i as f64 / RATE));
    sound
}
pub fn sum(parts: impl IntoIterator<Item = (Mono, f64)>) -> Mono {
    let mut out: Mono = vec![];
    for (part, level) in parts {
        out.resize(out.len().max(part.len()), 0.0);
        out.iter_mut().zip(part).for_each(|(o, v)| *o += v * level);
    }
    out
}

/// A second-order filter, from its five numbers.
pub fn pass(sound: &mut [f64], [b0, b1, b2, a1, a2]: [f64; 5]) {
    let (mut z1, mut z2) = (0.0, 0.0);
    for v in sound {
        let y = b0 * *v + z1;
        (z1, z2) = (b1 * *v - a1 * y + z2, b2 * *v - a2 * y);
        *v = y;
    }
}
fn edge(sound: &mut [f64], hz: f64, above: bool) {
    let (sin, cos) = (TAU * hz / RATE).sin_cos();
    let a = sin * FRAC_1_SQRT_2;
    let side = if above { 1.0 + cos } else { 1.0 - cos };
    pass(sound, [side / 2.0, if above { -side } else { side }, side / 2.0, -2.0 * cos, 1.0 - a].map(|v| v / (1.0 + a)));
}
pub fn below(mut sound: Mono, hz: f64) -> Mono {
    edge(&mut sound, hz, false);
    sound
}
pub fn above(mut sound: Mono, hz: f64) -> Mono {
    edge(&mut sound, hz, true);
    sound
}
pub fn band(sound: Mono, from: f64, to: f64) -> Mono {
    below(above(sound, from), to)
}

/// A room's echo: each sample leaves a tail of noise that dies away.
pub fn echo(sound: &[f64], tail: &[f64]) -> Mono {
    use crate::film::inspect::transform;
    let size = (2 * tail.len()).next_power_of_two();
    let step = size - tail.len();
    let mut tail_re = tail.to_vec();
    tail_re.resize(size, 0.0);
    let mut tail_im = vec![0.0; size];
    transform(&mut tail_re, &mut tail_im);
    let mut out = vec![0.0; sound.len() + size];
    for (n, part) in sound.chunks(step).enumerate() {
        let mut re = part.to_vec();
        re.resize(size, 0.0);
        let mut im = vec![0.0; size];
        transform(&mut re, &mut im);
        // Multiply, then turn back: the inverse is the same turn with the sign of `im` changed twice.
        for i in 0..size {
            (re[i], im[i]) = (re[i] * tail_re[i] - im[i] * tail_im[i], -(re[i] * tail_im[i] + im[i] * tail_re[i]));
        }
        transform(&mut re, &mut im);
        out[n * step..].iter_mut().zip(re).for_each(|(o, v)| *o += v / size as f64);
    }
    out.truncate(sound.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_echo_adds_the_tail_of_every_sample() {
        let mut sound = vec![0.0; 300];
        (sound[0], sound[200]) = (1.0, 2.0);
        let out = echo(&sound, &[0.5, 0.25, 0.125]);
        for (i, want) in [(0, 0.5), (1, 0.25), (2, 0.125), (3, 0.0), (200, 1.0), (201, 0.5)] {
            assert!((out[i] - want).abs() < 1e-9, "{i}: {}", out[i]);
        }
    }

    #[test]
    fn filters_keep_their_side() {
        let level = |s: Mono| (s[4800..].iter().map(|v| v * v).sum::<f64>() / (s.len() - 4800) as f64).sqrt();
        let tone = |f| over(0.5, move |t| sine(f, t));
        assert!(level(below(tone(100.0), 1000.0)) > 0.7 && level(below(tone(10_000.0), 1000.0)) < 0.01);
        assert!(level(above(tone(10_000.0), 1000.0)) > 0.7 && level(above(tone(100.0), 1000.0)) < 0.01);
    }
}
