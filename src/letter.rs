//! Words laid onto a blank, glowing screen in a video, following it as the camera moves.
use crate::picture::{Colour, Letters, Picture, blend};
use crate::{Result, ffmpeg};
use clap::Args;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Args)]
pub struct Letter {
    video: PathBuf,
    /// The lettered video, such as lettered.mp4
    #[arg(long)]
    out: PathBuf,
    /// A line of words. Repeat for more, from top to bottom
    #[arg(long, required = true, value_name = "TEXT")]
    line: Vec<String>,
    /// A smaller line below them. Repeat for more
    #[arg(long, value_name = "TEXT")]
    small: Vec<String>,
    /// When the words are on the screen, in seconds
    #[arg(long)]
    from: f64,
    #[arg(long)]
    to: f64,
    /// Where to look for the screen: left,top,right,bottom as parts of the picture, such as 0.2,0.1,0.8,0.6
    #[arg(long, value_parser = region, default_value = "0,0,1,1")]
    region: [f64; 4],
    /// Colour of the words, such as fffaf6
    #[arg(long, value_parser = colour, default_value = "fffaf6")]
    color: Colour,
    /// Colour of the light around them. Choose a dark tone of the screen
    #[arg(long, value_parser = colour, default_value = "301018")]
    glow: Colour,
    /// How much of the screen the words may fill
    #[arg(long, default_value_t = 0.8)]
    fill: f32,
}

fn region(text: &str) -> std::result::Result<[f64; 4], String> {
    let parts: Vec<f64> = text.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    <[f64; 4]>::try_from(parts).ok().filter(|[l, t, r, b]| 0.0 <= *l && l < r && *r <= 1.0 && 0.0 <= *t && t < b && *b <= 1.0).ok_or_else(|| "write it as 0.2,0.1,0.8,0.6".into())
}
fn colour(text: &str) -> std::result::Result<Colour, String> {
    let n = u32::from_str_radix(text.trim_start_matches('#'), 16).ok().filter(|_| text.trim_start_matches('#').len() == 6).ok_or("write it as fffaf6")?;
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

type Corners = [[f64; 2]; 4];

/// The corners of the largest bright patch in the region: top left, top right, bottom right, bottom left.
fn corners(frame: &Picture, [l, t, r, b]: [f64; 4]) -> Option<Corners> {
    let (w, h) = (frame.width as f64, frame.height as f64);
    let (x0, y0) = ((l * w) as usize, (t * h) as usize);
    let (wide, high) = ((r * w) as usize - x0, (b * h) as usize - y0);
    // The strongest colour, so that a deep red screen counts as bright.
    let light: Vec<u8> = (0..wide * high).map(|i| { let p = frame.points[(y0 + i / wide) * frame.width + x0 + i % wide]; p[0].max(p[1]).max(p[2]) }).collect();
    let mut sorted = light.clone();
    let near = sorted.len() * 97 / 100;
    let level = (*sorted.select_nth_unstable(near).1 as f64 * 0.75).max(100.0) as u8;
    let mut left: Vec<bool> = light.iter().map(|v| *v >= level).collect();
    let (mut best, mut most) = (None, (0.002 * w * h) as usize);
    for start in 0..left.len() {
        if !std::mem::take(&mut left[start]) {
            continue;
        }
        let (mut open, mut count) = (vec![start], 0);
        let mut ends = [(i64::MAX, 0); 4];
        while let Some(i) = open.pop() {
            count += 1;
            let (x, y) = ((i % wide) as i64, (i / wide) as i64);
            for (end, reach) in ends.iter_mut().zip([x + y, y - x, -x - y, x - y]) {
                if reach < end.0 {
                    *end = (reach, i);
                }
            }
            // A step of two points crosses small gaps from noise.
            for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))) {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < wide as i64 && ny < high as i64 && std::mem::take(&mut left[ny as usize * wide + nx as usize]) {
                    open.push(ny as usize * wide + nx as usize);
                }
            }
        }
        if count > most {
            most = count;
            best = Some(ends.map(|(_, i)| [(x0 + i % wide) as f64, (y0 + i / wide) as f64]));
        }
    }
    best
}

/// The map from the picture back to a flat card, from where the card's corners are.
fn flatten(to: &Corners, (w, h): (f64, f64)) -> Option<[f64; 9]> {
    let from = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let mut m = [[0.0; 9]; 8];
    for i in 0..4 {
        let ([x, y], [u, v]) = (to[i], from[i]);
        m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for i in 0..8 {
        let pivot = (i..8).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, pivot);
        if m[i][i].abs() < 1e-9 {
            return None;
        }
        let row = m[i];
        for other in (0..8).filter(|j| *j != i) {
            let k = m[other][i] / row[i];
            (0..9).for_each(|c| m[other][c] -= k * row[c]);
        }
    }
    let mut out = [1.0; 9];
    (0..8).for_each(|i| out[i] = m[i][8] / m[i][i]);
    Some(out)
}

/// Lay a card on the picture between four corners.
fn warp(on: &mut Picture, card: &Picture, to: &Corners, solid: f64) {
    let Some(m) = flatten(to, (card.width as f64, card.height as f64)) else { return };
    let reach = |axis: usize, most: usize| {
        let all = to.map(|p| p[axis]);
        (all.iter().copied().fold(f64::INFINITY, f64::min).max(0.0) as usize, (all.iter().copied().fold(0.0, f64::max).ceil() as usize).min(most))
    };
    let ((x0, x1), (y0, y1)) = (reach(0, on.width), reach(1, on.height));
    // The card is larger than its place, so take the mean of the points that fall on each one.
    let parts = [0.125, 0.375, 0.625, 0.875];
    for y in y0..y1 {
        for x in x0..x1 {
            let mut sum = [0.0; 4];
            for (dx, dy) in parts.iter().flat_map(|dy| parts.map(|dx| (dx, *dy))) {
                let (px, py) = (x as f64 + dx, y as f64 + dy);
                let depth = m[6] * px + m[7] * py + 1.0;
                let (u, v) = ((m[0] * px + m[1] * py + m[2]) / depth, (m[3] * px + m[4] * py + m[5]) / depth);
                if u >= 0.0 && v >= 0.0 && (u as usize) < card.width && (v as usize) < card.height {
                    let p = card.points[v as usize * card.width + u as usize];
                    let a = p[3] as f64;
                    (0..3).for_each(|c| sum[c] += p[c] as f64 * a);
                    sum[3] += a;
                }
            }
            if sum[3] > 0.0 {
                let point = [0, 1, 2].map(|c| (sum[c] / sum[3]).round() as u8);
                blend(&mut on.points[y * on.width + x], [point[0], point[1], point[2], (sum[3] / 16.0 * solid) as u8]);
            }
        }
    }
}

/// The words on a clear card of the screen's shape.
fn card(o: &Letter, shape: f64) -> Result<Picture> {
    let letters = Letters::new(None, true)?;
    let (w, h) = (1200usize, (1200.0 / shape).clamp(150.0, 4000.0) as usize);
    let (wide, high) = (w as f32 * o.fill, h as f32 * o.fill);
    let lines: Vec<(&String, f32)> = o.line.iter().map(|l| (l, 1.0)).chain(o.small.iter().map(|l| (l, 0.5))).collect();
    let size = high / lines.iter().map(|l| l.1 * 1.25).sum::<f32>();
    let sizes: Vec<_> = lines.iter().map(|(l, s)| (size * s).min(size * s * wide / letters.width(l, size * s).max(1.0))).collect();
    let mut card = Picture::new(w, h, [0; 4]);
    let write = |on: &mut Picture, colour| {
        let mut y = (h as f32 - sizes.iter().map(|s| s * 1.25).sum::<f32>()) / 2.0;
        for ((line, _), s) in lines.iter().zip(&sizes) {
            letters.draw(on, line, *s, ((w as f32 - letters.width(line, *s)) / 2.0, y + s), colour);
            y += s * 1.25;
        }
    };
    write(&mut card, o.glow);
    card.soften(o.glow, (h / 60).max(3), 1.0, 205.0);
    write(&mut card, o.color);
    Ok(card)
}

pub fn run(o: &Letter) -> Result<()> {
    if o.from >= o.to {
        return Err("--from must come before --to".into());
    }
    if o.out == o.video {
        return Err("--out must not be the video itself".into());
    }
    let video = ffmpeg::video(&o.video)?;
    let rate = ffmpeg::per_second(&video.rate);
    let size = format!("{}x{}", video.width, video.height);
    let missing = |e: std::io::Error| format!("ffmpeg: {e}");
    let mut read = Command::new(crate::setup::ffmpeg("ffmpeg")).args(["-v", "error", "-nostdin", "-i"]).arg(&o.video).args(["-map", "0:v:0", "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(missing)?;
    let mut write = Command::new(crate::setup::ffmpeg("ffmpeg")).args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", &video.rate, "-i", "-", "-i"]).arg(&o.video)
        .args(["-map", "0:v", "-map", "1:a?", "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p", "-c:a", "copy", "-movflags", "+faststart"]).arg(&o.out).stdin(Stdio::piped()).spawn().map_err(missing)?;
    let work = (|| {
        let (mut from, mut to) = (read.stdout.take().ok_or("ffmpeg gave no picture")?, write.stdin.take().ok_or("ffmpeg takes no picture")?);
        let mut raw = vec![0; (video.width * video.height * 4) as usize];
        let (mut seen, mut words, mut lettered, mut lost): (Option<Corners>, Option<Picture>, i64, i64) = (None, None, 0, 0);
        for n in 0.. {
            if from.read_exact(&mut raw).is_err() {
                break;
            }
            let t = n as f64 / rate;
            if t >= o.from && t < o.to {
                let mut frame = Picture { width: video.width as usize, height: video.height as usize, points: raw.chunks_exact(4).map(|p| [p[0], p[1], p[2], 255]).collect() };
                match corners(&frame, o.region) {
                    // Follow the screen smoothly.
                    Some(now) => seen = Some(seen.map_or(now, |was: Corners| std::array::from_fn(|i| std::array::from_fn(|c| was[i][c] * 0.6 + now[i][c] * 0.4)))),
                    None => lost += 1,
                }
                if let Some(at) = &seen {
                    let side = |a: usize, b: usize| (at[a][0] - at[b][0]).hypot(at[a][1] - at[b][1]);
                    if words.is_none() {
                        words = Some(card(o, (side(0, 1) + side(3, 2)) / (side(0, 3) + side(1, 2)).max(1.0))?);
                    }
                    if let Some(words) = &words {
                        warp(&mut frame, words, at, ((t - o.from + 1.0 / rate) / 0.12).min((o.to - t) / 0.12).min(1.0) * 0.95);
                    }
                    lettered += 1;
                    raw.iter_mut().zip(frame.points.iter().flatten()).for_each(|(a, b)| *a = *b);
                }
            }
            to.write_all(&raw).map_err(|e| format!("ffmpeg stopped: {e}"))?;
        }
        drop(to);
        Ok::<_, String>((lettered, lost))
    })();
    if work.is_err() {
        let _ = (read.kill(), write.kill());
    }
    let ends = (read.wait(), write.wait());
    let (lettered, lost) = work?;
    if !matches!(ends, (Ok(a), Ok(b)) if a.success() && b.success()) {
        return Err(format!("{} could not be written", o.out.display()));
    }
    if lettered == 0 {
        return Err("no bright screen was found there. Check --from, --to and --region".into());
    }
    println!("{}: {lettered} frames lettered", o.out.display());
    if lost > 0 {
        println!("- the screen was not found in {lost} frames, so the words stayed where they were");
    }
    println!("- look at it with: eon media frames {} --from {} --to {} --out letters.jpg", o.out.display(), o.from, o.to);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_screen_is_found_and_flattened() {
        let mut frame = Picture::new(200, 120, [20, 20, 20, 255]);
        // A screen whose right side is lower.
        for x in 50..150 {
            let top = 30 + (x - 50) / 5;
            for y in top..top + 40 { frame.points[y * 200 + x] = [170, 10, 25, 255]; }
        }
        frame.fill((5, 5, 10, 10), [255; 4]);
        let at = corners(&frame, [0.0, 0.0, 1.0, 1.0]).unwrap();
        for (is, near) in at.iter().zip([[50.0, 30.0], [149.0, 49.0], [149.0, 88.0], [50.0, 69.0]]) {
            assert!((is[0] - near[0]).hypot(is[1] - near[1]) < 6.0, "{at:?}");
        }
        assert!(corners(&frame, [0.8, 0.0, 1.0, 1.0]).is_none());
        let m = flatten(&at, (100.0, 40.0)).unwrap();
        let place = |[x, y]: [f64; 2]| { let d = m[6] * x + m[7] * y + 1.0; ((m[0] * x + m[1] * y + m[2]) / d, (m[3] * x + m[4] * y + m[5]) / d) };
        let (u, v) = place(at[2]);
        assert!((u - 100.0).abs() < 1e-6 && (v - 40.0).abs() < 1e-6);
        warp(&mut frame, &Picture::new(100, 40, [0, 0, 255, 255]), &at, 1.0);
        assert_eq!((frame.points[60 * 200 + 100], frame.points[10 * 200 + 100]), ([0, 0, 255, 255], [20, 20, 20, 255]));
    }
}
