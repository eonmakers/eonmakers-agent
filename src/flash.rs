//! Flashing light that can cause seizures, after WCAG 2.3.1: more than three flashes in a second over a large area.
//! A flash is a pair of opposite changes of a tenth of full brightness or more, whose darker side is below 0.8.
use crate::{Result, ffmpeg};
use std::path::Path;

const W: usize = 192;
const H: usize = 108;
const RATE: usize = 24;
/// The share of a block, a third of the picture wide and high, that may flash.
const LIMIT: f64 = 0.25;

/// The worst share of a block that flashes too often, and the second when it starts.
fn worst(light: &[f32]) -> (f64, f64) {
    let size = W * H;
    let count = light.len() / size;
    let (mut from, mut way) = (light[..size.min(light.len())].to_vec(), vec![0i8; size]);
    // For each point, how often its light has turned in the last second.
    let mut turns = vec![false; light.len()];
    let mut recent = vec![0u8; size];
    let mut found = (0.0, 0.0);
    for n in 1..count {
        for i in 0..size {
            let (v, step) = (light[n * size + i], light[n * size + i] - from[i]);
            let (up, down) = (step >= 0.1 && from[i] < 0.8, step <= -0.1 && v < 0.8);
            if (up && way[i] != 1) || (down && way[i] != -1) {
                turns[n * size + i] = true;
                recent[i] += 1;
            }
            if up || down {
                way[i] = if up { 1 } else { -1 };
            }
            // Follow a change to its peak, so that a slow fade counts once.
            if up || down || (way[i] == 1 && step > 0.0) || (way[i] == -1 && step < 0.0) {
                from[i] = v;
            }
            if n >= RATE && turns[(n - RATE) * size + i] {
                recent[i] -= 1;
            }
        }
        // Sums over every block, from sums over every corner.
        let mut sums = vec![0u32; (W + 1) * (H + 1)];
        for y in 0..H {
            for x in 0..W {
                sums[(y + 1) * (W + 1) + x + 1] = sums[y * (W + 1) + x + 1] + sums[(y + 1) * (W + 1) + x] - sums[y * (W + 1) + x] + (recent[y * W + x] > 6) as u32;
            }
        }
        let (bw, bh) = (W / 3, H / 3);
        let most = (bh..=H).flat_map(|y| (bw..=W).map(move |x| (x, y))).map(|(x, y)| sums[y * (W + 1) + x] + sums[(y - bh) * (W + 1) + x - bw] - sums[(y - bh) * (W + 1) + x] - sums[y * (W + 1) + x - bw]).max().unwrap_or(0);
        let share = most as f64 / (bw * bh) as f64;
        if share > found.0 {
            found = (share, (n + 1).saturating_sub(RATE) as f64 / RATE as f64);
        }
    }
    found
}

pub fn run(video: &Path) -> Result<()> {
    let filter = format!("scale={W}:{H},format=gray");
    let raw = ffmpeg::run("ffmpeg", ["-v".as_ref(), "error".as_ref(), "-nostdin".as_ref(), "-i".as_ref(), video.as_os_str(), "-vf".as_ref(), filter.as_ref(), "-r".as_ref(), "24".as_ref(), "-f".as_ref(), "rawvideo".as_ref(), "-".as_ref()])?;
    let light: Vec<f32> = raw.iter().map(|v| (*v as f32 / 255.0).powf(2.2)).collect();
    let (share, at) = worst(&light);
    if share > LIMIT {
        return Err(format!("{}: {:.0}% of an area flashes more than three times a second, from {at:.1} s. It can cause seizures. Slow it down, soften it or make it smaller", video.display(), share * 100.0));
    }
    println!("{}: no dangerous flashing", video.display());
    Ok(())
}

#[cfg(test)]
#[test]
fn fast_flashes_are_found_and_slow_ones_are_not() {
    // Half of the picture turns on and off `per_second` times.
    let film = |per_second: usize| -> Vec<f32> { (0..RATE * 3).flat_map(|n| (0..W * H).map(move |i| if i % W < W / 2 && n * per_second * 2 / RATE % 2 == 1 { 0.7 } else { 0.1 })).collect() };
    assert!(worst(&film(6)).0 > 0.9);
    assert_eq!(worst(&film(2)).0, 0.0);
    // A slow fade is one change.
    let fade: Vec<f32> = (0..RATE * 2).flat_map(|n| std::iter::repeat_n(n as f32 / 48.0 * 0.7, W * H)).collect();
    assert_eq!(worst(&fade).0, 0.0);
}
