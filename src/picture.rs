//! Pictures in memory: frames of a video, sheets of them to look at, and text drawn on top.
//! Files go through ffmpeg. Letters come from the fonts that the computer has.
use crate::{Result, ffmpeg};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use std::cell::OnceCell;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

pub type Colour = [u8; 3];

#[derive(Clone)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and how solid, for each point.
    pub points: Vec<[u8; 4]>,
}

impl Picture {
    pub fn new(width: usize, height: usize, fill: [u8; 4]) -> Self {
        Picture { width, height, points: vec![fill; width * height] }
    }

    /// Read the PAM format, a plain header and then the points.
    fn parse(raw: &[u8]) -> Option<Picture> {
        let end = raw.windows(7).position(|w| w == b"ENDHDR\n")? + 7;
        let head = std::str::from_utf8(&raw[..end]).ok()?;
        let value = |name: &str| head.lines().find_map(|l| l.strip_prefix(name)?.trim().parse::<usize>().ok());
        let (width, height, depth) = (value("WIDTH")?, value("HEIGHT")?, value("DEPTH")?);
        let points: Vec<_> = raw[end..].chunks_exact(depth).take(width * height).map(|p| [p[0], p[1.min(depth - 1)], p[2.min(depth - 1)], if depth == 4 { p[3] } else { 255 }]).collect();
        (points.len() == width * height).then_some(Picture { width, height, points })
    }
    /// Read a picture file that is in memory, such as a PNG.
    pub fn decode(file: &[u8]) -> Result<Picture> {
        let raw = ffmpeg::through(["-v", "error", "-i", "pipe:0", "-frames:v", "1", "-pix_fmt", "rgba", "-f", "image2pipe", "-c:v", "pam", "-"], file)?;
        Picture::parse(&raw).ok_or_else(|| "a picture could not be read".into())
    }
    pub fn smaller(&self, width: usize) -> Picture {
        self.sized(width, (self.height * width / self.width).max(1))
    }
    /// The same picture at another size, each point the mean of those it covers.
    pub fn sized(&self, width: usize, height: usize) -> Picture {
        let mut out = Picture::new(width, height, [0; 4]);
        for y in 0..height {
            for x in 0..width {
                let (x0, y0) = (x * self.width / width, y * self.height / height);
                let (x1, y1) = (((x + 1) * self.width / width).max(x0 + 1), ((y + 1) * self.height / height).max(y0 + 1));
                // A clear point has no colour to give.
                let (mut sum, mut solid) = ([0u32; 3], 0u32);
                for p in (y0..y1).flat_map(|py| &self.points[py * self.width + x0..py * self.width + x1]) {
                    (0..3).for_each(|c| sum[c] += p[c] as u32 * p[3] as u32);
                    solid += p[3] as u32;
                }
                let mean = sum.map(|v| (v / solid.max(1)) as u8);
                out.points[y * width + x] = [mean[0], mean[1], mean[2], (solid / ((x1 - x0) * (y1 - y0)) as u32) as u8];
            }
        }
        out
    }
    /// Write a file of the kind its name says, such as sheet.jpg.
    pub fn save(&self, path: &Path) -> Result<()> {
        let part = path.with_extension("part.pam");
        let made = self.save_plain(&part).and_then(|()| {
            let args: [OsString; 9] = ["-v".into(), "error".into(), "-nostdin".into(), "-y".into(), "-i".into(), part.clone().into(), "-q:v".into(), "3".into(), path.into()];
            ffmpeg::run("ffmpeg", args)
        });
        let _ = fs::remove_file(&part);
        made.map(|_| ())
    }
    /// Write a PAM file, which ffmpeg reads.
    pub fn save_plain(&self, path: &Path) -> Result<()> {
        let mut raw = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", self.width, self.height).into_bytes();
        raw.extend(self.points.iter().flatten());
        path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(path, raw)).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Lay another picture on this one.
    pub fn lay(&mut self, other: &Picture, left: usize, top: usize) {
        for y in 0..other.height.min(self.height.saturating_sub(top)) {
            for x in 0..other.width.min(self.width.saturating_sub(left)) {
                blend(&mut self.points[(top + y) * self.width + left + x], other.points[y * other.width + x]);
            }
        }
    }
    pub fn fill(&mut self, (left, top, width, height): (usize, usize, usize, usize), colour: [u8; 4]) {
        for y in top..(top + height).min(self.height) {
            for x in left..(left + width).min(self.width) {
                blend(&mut self.points[y * self.width + x], colour);
            }
        }
    }
}

/// Lay one point over another.
pub fn blend(under: &mut [u8; 4], over: [u8; 4]) {
    let (a, b) = (over[3] as f32 / 255.0, under[3] as f32 / 255.0);
    let whole = a + b * (1.0 - a);
    if whole > 0.0 {
        for c in 0..3 {
            under[c] = ((over[c] as f32 * a + under[c] as f32 * b * (1.0 - a)) / whole).round() as u8;
        }
    }
    under[3] = (whole * 255.0).round() as u8;
}

// ---------------------------------------------------------------- frames of a video

/// The frame at a time, `width` wide.
pub fn frame(video: &Path, at: f64, width: usize) -> Result<Picture> {
    let args: Vec<OsString> = vec!["-v".into(), "error".into(), "-nostdin".into(), "-ss".into(), format!("{:.4}", at.max(0.0)).into(), "-i".into(), video.into(),
        "-frames:v".into(), "1".into(), "-vf".into(), format!("scale={width}:-2:flags=area,format=rgba").into(), "-f".into(), "image2pipe".into(), "-c:v".into(), "pam".into(), "-".into()];
    Picture::parse(&ffmpeg::run("ffmpeg", args)?).ok_or_else(|| format!("{} has no picture at {at:.2} s", video.display()))
}
/// Several frames, some at once.
pub fn frames(video: &Path, times: &[f64], width: usize) -> Result<Vec<Picture>> {
    let mut made = vec![];
    for some in times.chunks(6) {
        let part: Vec<_> = thread::scope(|s| {
            let running: Vec<_> = some.iter().map(|t| s.spawn(move || frame(video, *t, width))).collect();
            running.into_iter().map(|r| r.join().unwrap_or_else(|_| Err("reading a frame failed".into()))).collect()
        });
        made.extend(part.into_iter().collect::<Result<Vec<_>>>()?);
    }
    Ok(made)
}

/// `count` times spread over a part of a video, from its start to just before its end.
pub fn spread(from: f64, to: f64, count: usize) -> Vec<f64> {
    let last = (to - 0.05).max(from);
    (0..count).map(|i| if count < 2 { (from + to) / 2.0 } else { from + (last - from) * i as f64 / (count - 1) as f64 }).collect()
}

/// Thin lines at each tenth, with their numbers in hundredths along the bottom and the right.
pub fn grid(on: &mut Picture) {
    let (letters, size) = (Letters::new(None, false).ok(), (on.width as f32 / 48.0).clamp(10.0, 18.0));
    for tenth in 1..10 {
        let (x, y) = (on.width * tenth / 10, on.height * tenth / 10);
        let strong = if tenth == 5 { 150 } else { 85 };
        on.fill((x, 0, 1, on.height), [255, 255, 255, strong]);
        on.fill((0, y, on.width, 1), [255, 255, 255, strong]);
        on.fill((x + 1, 0, 1, on.height), [0, 0, 0, strong]);
        on.fill((0, y + 1, on.width, 1), [0, 0, 0, strong]);
        // Without a font the lines can still be counted.
        let (Some(letters), name) = (&letters, format!("{tenth}0")) else { continue };
        let wide = letters.width(&name, size);
        for (left, top) in [(x as f32 - wide / 2.0, on.height as f32 - size - 2.0), (on.width as f32 - wide - 3.0, y as f32 - size / 2.0)] {
            on.fill((left as usize - 1, top as usize, wide as usize + 3, size as usize + 2), [0, 0, 0, 170]);
            letters.draw(on, &name, size, (left, top + size - 1.0), [255; 3]);
        }
    }
}

pub struct Cell {
    pub label: String,
    pub picture: Picture,
    /// Shown for comparison, with another colour.
    pub other: bool,
}

/// Pictures in rows, each with its label. Where there is no font, the labels are printed.
pub fn sheet(cells: &[Cell], columns: usize) -> Picture {
    let letters = Letters::new(None, false).ok();
    if letters.is_none() {
        eprintln!("eon: no font was found, so the sheet has no labels. From the upper left, row by row: {}", cells.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" | "));
    }
    let gap = 6;
    let (w, h) = (cells.iter().map(|c| c.picture.width).max().unwrap_or(1), cells.iter().map(|c| c.picture.height).max().unwrap_or(1));
    let columns = columns.clamp(1, cells.len().max(1));
    let mut sheet = Picture::new(columns * (w + gap) + gap, cells.len().div_ceil(columns) * (h + gap) + gap, [24, 24, 24, 255]);
    let size = (w as f32 / 16.0).clamp(13.0, 26.0);
    for (i, cell) in cells.iter().enumerate() {
        let (x, y) = (gap + i % columns * (w + gap), gap + i / columns * (h + gap));
        sheet.lay(&cell.picture, x, y);
        let Some(letters) = &letters else { continue };
        let wide = letters.width(&cell.label, size) as usize + 10;
        sheet.fill((x, y, wide.min(w), size as usize + 8), if cell.other { [170, 20, 20, 230] } else { [0, 0, 0, 200] });
        letters.draw(&mut sheet, &cell.label, size, (x as f32 + 5.0, y as f32 + size), [255; 3]);
    }
    sheet
}

// ---------------------------------------------------------------- letters

/// A font, and others for the letters it does not have.
pub struct Letters {
    first: FontVec,
    more: Vec<PathBuf>,
    others: OnceCell<Vec<FontVec>>,
}

fn known(bold: bool) -> Vec<PathBuf> {
    let list = |folder: PathBuf, names: &[&str]| names.iter().map(|n| folder.join(n)).collect::<Vec<_>>();
    if cfg!(windows) {
        let folder = PathBuf::from(env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
        list(folder, &[if bold { "arialbd.ttf" } else { "arial.ttf" }, "msyh.ttc", "YuGothM.ttc", "msgothic.ttc", "malgun.ttf", "seguisym.ttf"])
    } else if cfg!(target_os = "macos") {
        let mut all = list("/System/Library/Fonts/Supplemental".into(), &[if bold { "Arial Bold.ttf" } else { "Arial.ttf" }, "Arial Unicode.ttf"]);
        all.extend(list("/System/Library/Fonts".into(), &["Hiragino Sans GB.ttc", "Helvetica.ttc"]));
        all
    } else {
        // Every system keeps its fonts somewhere else, so ask it.
        let ask = |name: &str| Command::new("fc-match").args(["-f", "%{file}", name]).output().ok().map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).into_owned()));
        let weight = if bold { ":bold" } else { "" };
        let mut all = list("/usr/share/fonts/truetype/dejavu".into(), &[if bold { "DejaVuSans-Bold.ttf" } else { "DejaVuSans.ttf" }]);
        all.extend([format!("sans{weight}"), "sans:lang=zh".into(), "sans:lang=ja".into(), "sans:lang=ko".into()].iter().filter_map(|n| ask(n)));
        all
    }
}
fn font(path: &Path) -> Option<FontVec> {
    FontVec::try_from_vec_and_index(fs::read(path).ok()?, 0).ok()
}

impl Letters {
    pub fn new(chosen: Option<&Path>, bold: bool) -> Result<Self> {
        let mut paths = known(bold);
        if let Some(path) = chosen {
            let first = font(path).ok_or_else(|| format!("{} is not a font that can be used", path.display()))?;
            return Ok(Letters { first, more: paths, others: OnceCell::new() });
        }
        while !paths.is_empty() {
            if let Some(first) = font(&paths.remove(0)) {
                return Ok(Letters { first, more: paths, others: OnceCell::new() });
            }
        }
        Err("no font was found on this computer. Install one, such as DejaVu Sans".into())
    }
    fn font_for(&self, letter: char) -> &FontVec {
        if letter.is_whitespace() || self.first.glyph_id(letter).0 != 0 {
            return &self.first;
        }
        self.others.get_or_init(|| self.more.iter().filter_map(|p| font(p)).collect()).iter().find(|f| f.glyph_id(letter).0 != 0).unwrap_or(&self.first)
    }
    /// Letters that no font here can draw.
    pub fn missing(&self, text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace() && self.font_for(*c).glyph_id(*c).0 == 0).collect()
    }

    /// Each letter with its font and place, and the whole width.
    fn placed(&self, text: &str, size: f32) -> (Vec<(&FontVec, char, f32)>, f32) {
        let (mut x, mut last) = (0.0, None);
        let mut all = vec![];
        for c in text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }) {
            let font = self.font_for(c);
            let scaled = font.as_scaled(scale(font, size));
            if let Some((_, prior)) = last.filter(|(f, _)| std::ptr::eq::<FontVec>(*f, font)) {
                x += scaled.kern(prior, font.glyph_id(c));
            }
            all.push((font, c, x));
            x += scaled.h_advance(font.glyph_id(c));
            last = Some((font, font.glyph_id(c)));
        }
        (all, x)
    }
    pub fn width(&self, text: &str, size: f32) -> f32 {
        self.placed(text, size).1
    }
    /// Draw from the left end of the line that the letters stand on.
    pub fn draw(&self, on: &mut Picture, text: &str, size: f32, (left, base): (f32, f32), colour: Colour) {
        for (font, c, x) in self.placed(text, size).0 {
            let glyph = font.glyph_id(c).with_scale_and_position(scale(font, size), point(left + x, base));
            let Some(shape) = font.outline_glyph(glyph) else { continue };
            let corner = shape.px_bounds().min;
            shape.draw(|dx, dy, cover| {
                let (px, py) = (corner.x as i64 + dx as i64, corner.y as i64 + dy as i64);
                if px >= 0 && py >= 0 && (px as usize) < on.width && (py as usize) < on.height {
                    blend(&mut on.points[py as usize * on.width + px as usize], [colour[0], colour[1], colour[2], (cover.min(1.0) * 255.0) as u8]);
                }
            });
        }
    }

    /// Lines of white text in the middle of a clear picture, with a soft shadow.
    pub fn card(&self, lines: &[String], size: f32) -> Picture {
        let (margin, step) = (24, (size * 1.32) as usize);
        let width = lines.iter().map(|l| self.width(l, size).ceil() as usize).max().unwrap_or(0) + 2 * margin;
        let mut card = Picture::new(width, step * lines.len() + 2 * margin, [0; 4]);
        let write = |on: &mut Picture, colour| lines.iter().enumerate().for_each(|(i, line)| {
            self.draw(on, line, size, ((width as f32 - self.width(line, size)) / 2.0, (margin + step * i) as f32 + size), colour);
        });
        write(&mut card, [0; 3]);
        card.soften([0; 3], 4, 2.4, 215.0);
        write(&mut card, [255; 3]);
        card
    }
}
/// Fonts state their size in different ways. This makes `size` the height of the letters' square.
fn scale(font: &FontVec, size: f32) -> PxScale {
    font.pt_to_px_scale(size * 0.75).unwrap_or(PxScale::from(size))
}

impl Picture {
    /// Spread what is drawn into a soft patch of one colour, such as a shadow.
    pub fn soften(&mut self, colour: Colour, reach: usize, strength: f32, most: f32) {
        let (w, h, reach) = (self.width as isize, self.height as isize, reach as isize);
        let mut solid: Vec<f32> = self.points.iter().map(|p| p[3] as f32).collect();
        for _ in 0..2 {
            for (along, count, across) in [(1, w, w), (w, h, 1)] {
                let lines = solid.len() as isize / count;
                for line in 0..lines {
                    let start = if across == w { line * w } else { line };
                    let read: Vec<f32> = (0..count).map(|i| solid[(start + i * along) as usize]).collect();
                    for i in 0..count {
                        let near = &read[(i - reach).max(0) as usize..(i + reach + 1).min(count) as usize];
                        solid[(start + i * along) as usize] = near.iter().sum::<f32>() / (2 * reach + 1) as f32;
                    }
                }
            }
        }
        self.points.iter_mut().zip(solid).for_each(|(p, s)| *p = [colour[0], colour[1], colour[2], (s * strength).min(most) as u8]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_reach_from_the_first_frame_to_the_last() {
        assert_eq!(spread(1.0, 3.05, 3).iter().map(|t| (t * 1000.0).round() / 1000.0).collect::<Vec<_>>(), [1.0, 2.0, 3.0]);
        assert_eq!(spread(0.0, 2.0, 1), [1.0]);
    }

    #[test]
    fn points_blend_and_files_are_read_back() {
        let mut p = Picture::new(2, 1, [0, 0, 0, 255]);
        p.fill((1, 0, 5, 5), [255, 255, 255, 128]);
        assert_eq!(p.points, [[0, 0, 0, 255], [128, 128, 128, 255]]);
        let path = env::temp_dir().join(format!("eon-picture-{}.pam", std::process::id()));
        p.save_plain(&path).unwrap();
        let read = Picture::parse(&fs::read(&path).unwrap()).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!((read.width, read.points), (2, p.points));
    }
}
