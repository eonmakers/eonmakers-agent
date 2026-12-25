//! Pictures made ready for a game, a lab or a page: icons cut from one sheet, green backgrounds removed, pixel art.
use crate::Result;
use crate::film::takes::save;
use crate::picture::Picture;
use clap::{Args, ValueEnum};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, ValueEnum)]
pub enum Keep {
    /// Only the dark shape, in white, so that a page can colour it
    Shape,
    /// Its colours, without the plain background
    Colour,
}
#[derive(Args)]
pub struct Icons {
    /// A picture with one icon in each cell of a grid
    sheet: PathBuf,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=20))]
    columns: u32,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=20))]
    rows: u32,
    /// A name for each cell, row by row: sun,moon,star
    #[arg(long, value_delimiter = ',', required = true)]
    names: Vec<String>,
    #[arg(long, value_enum, default_value = "shape")]
    keep: Keep,
    /// Width and height of each icon
    #[arg(long, default_value_t = 360)]
    size: u32,
    /// The folder to write them in
    #[arg(long)]
    out: PathBuf,
}
#[derive(Args)]
pub struct Cutout {
    /// A picture on a flat, bright green background
    picture: PathBuf,
    /// The clear picture, such as tree.png or tree.webp
    #[arg(long)]
    out: PathBuf,
    /// Width of the result
    #[arg(long)]
    width: Option<u32>,
}
#[derive(Args)]
pub struct Sprites {
    /// Objects side by side on a flat, bright green background
    picture: PathBuf,
    /// One row of equal frames, such as birds.png. Its sizes go in birds.json
    #[arg(long)]
    out: PathBuf,
    /// Height of the tallest object, in pixels
    #[arg(long, default_value_t = 32, value_parser = clap::value_parser!(u32).range(4..=512))]
    height: u32,
    #[arg(long, default_value_t = 16, value_parser = clap::value_parser!(u32).range(2..=256))]
    colours: u32,
    /// Stop if another number of objects is found
    #[arg(long)]
    count: Option<usize>,
}

fn read(path: &PathBuf) -> Result<Picture> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Picture::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}
/// The smallest box around the points that pass: left, top, width, height.
fn around(width: usize, solid: impl Iterator<Item = usize>) -> Option<(usize, usize, usize, usize)> {
    let (l, t, r, b) = solid.map(|i| (i % width, i / width)).fold((usize::MAX, usize::MAX, 0, 0), |(l, t, r, b), (x, y)| (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)));
    (l < r).then(|| (l, t, r - l, b - t))
}
fn part(p: &Picture, (left, top, width, height): (usize, usize, usize, usize)) -> Picture {
    let points = (top..top + height).flat_map(|y| p.points[y * p.width + left..][..width].iter().copied()).collect();
    Picture { width, height, points }
}

// ---- icons

pub fn icons(o: &Icons) -> Result<()> {
    let (columns, rows) = (o.columns as usize, o.rows as usize);
    if o.names.len() != columns * rows {
        return Err(format!("{} names for {} cells", o.names.len(), columns * rows));
    }
    for (i, name) in o.names.iter().enumerate() {
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)) || o.names[..i].contains(name) {
            return Err(format!("\"{name}\" cannot be a name. Use letters, numbers and -, each name once"));
        }
    }
    let sheet = read(&o.sheet)?;
    let (w, h) = (sheet.width, sheet.height);
    let corners = [0, w - 1, (h - 1) * w, w * h - 1].map(|i| sheet.points[i]);
    let back: [f32; 3] = std::array::from_fn(|c| corners.iter().map(|p| p[c] as f32).sum::<f32>() / 4.0);
    for (n, name) in o.names.iter().enumerate() {
        let (x, y) = (n % columns, n / columns);
        let (left, top) = (x * w / columns, y * h / rows);
        let mut cell = part(&sheet, (left, top, (x + 1) * w / columns - left, (y + 1) * h / rows - top));
        for p in &mut cell.points {
            let solid = match o.keep {
                Keep::Shape => (0.75 - p[..3].iter().map(|v| *v as f32).sum::<f32>() / 765.0) / 0.5,
                Keep::Colour => ((0..3).map(|c| (p[c] as f32 - back[c]).abs()).fold(0.0, f32::max) / 255.0 - 0.06) / 0.18,
            };
            p[3] = (solid.clamp(0.0, 1.0) * 255.0) as u8;
            if matches!(o.keep, Keep::Shape) {
                p[..3].fill(255);
            }
        }
        let Some(found) = around(cell.width, (0..cell.points.len()).filter(|i| cell.points[*i][3] > 127)) else {
            return Err(format!("the cell for {name} is empty. Check --columns and --rows"));
        };
        let icon = part(&cell, found);
        let side = icon.width.max(icon.height) * 13 / 12;
        let mut square = Picture::new(side, side, [0; 4]);
        square.lay(&icon, (side - icon.width) / 2, (side - icon.height) / 2);
        square.sized(o.size as usize, o.size as usize).save(&o.out.join(format!("{name}.png")))?;
    }
    println!("{}: {} icons", o.out.display(), o.names.len());
    Ok(())
}

// ---- green backgrounds

/// Blur colour and solidity together, three quick passes in each direction.
fn blur(layer: &mut [[f32; 4]], width: usize, reach: usize) {
    let height = layer.len() / width;
    let mut line = |start: usize, step: usize, count: usize| {
        for _ in 0..3 {
            let read: Vec<[f32; 4]> = (0..count).map(|i| layer[start + i * step]).collect();
            let mut sum = [0.0f32; 4];
            read.iter().take(reach).for_each(|p| (0..4).for_each(|c| sum[c] += p[c]));
            for i in 0..count {
                (0..4).for_each(|c| {
                    sum[c] += read.get(i + reach).map_or(0.0, |p| p[c]) - if i > reach { read[i - reach - 1][c] } else { 0.0 };
                    layer[start + i * step][c] = sum[c] / (2 * reach + 1) as f32;
                });
            }
        }
    };
    (0..height).for_each(|y| line(y * width, 1, width));
    (0..width).for_each(|x| line(x, width, height));
}

/// Make the green clear. Half-clear points at an edge take their colour from the solid ones beside them,
/// because only taking the green out leaves a purple line around hair.
fn clear(p: &mut Picture) {
    let part = |v: u8| v as f32 / 255.0;
    let points: Vec<[f32; 4]> = p.points.iter().map(|q| {
        let other = part(q[0].max(q[2]));
        [part(q[0]), part(q[1]).min(other), part(q[2]), (1.0 - ((part(q[1]) - other - 0.08) / 0.62).clamp(0.0, 1.0)) * part(q[3])]
    }).collect();
    let spread = |reach| {
        let mut layer: Vec<[f32; 4]> = points.iter().map(|q| if q[3] >= 1.0 { *q } else { [0.0; 4] }).collect();
        blur(&mut layer, p.width, reach);
        layer
    };
    let (near, far) = (spread(3), spread(14));
    for (i, q) in points.iter().enumerate() {
        let from = if near[i][3] > 0.03 { near[i] } else { far[i] };
        let colour = |c: usize| if q[3] >= 1.0 { q[c] } else { (from[c] / from[3].max(1.0 / 255.0)).min(1.0) };
        p.points[i] = [colour(0), colour(1), colour(2), q[3]].map(|v| (v * 255.0).round() as u8);
    }
}

pub fn cutout(o: &Cutout) -> Result<()> {
    if o.out.extension().is_some_and(|e| e == "jpg" || e == "jpeg") {
        return Err("a JPEG cannot be clear. Use .png or .webp".into());
    }
    let mut p = read(&o.picture)?;
    clear(&mut p);
    let open = p.points.iter().filter(|q| q[3] < 128).count() * 100 / p.points.len();
    if open == 0 {
        return Err("no green background was found".into());
    }
    if let Some(width) = o.width {
        p = p.smaller(width as usize);
    }
    p.save(&o.out)?;
    println!("{}: {} × {}, {open}% clear", o.out.display(), p.width, p.height);
    Ok(())
}

// ---- pixel art

/// The separate objects of a picture, from left to right, each as the points it covers.
fn objects(solid: &[bool], width: usize) -> Vec<Vec<usize>> {
    let beside = |i: usize| [(!i.is_multiple_of(width)).then(|| i - 1), (i % width + 1 < width).then_some(i + 1), i.checked_sub(width), (i + width < solid.len()).then_some(i + width)].into_iter().flatten();
    // Join parts that nearly touch.
    let mut near = solid.to_vec();
    let mut edge: Vec<usize> = (0..solid.len()).filter(|i| solid[*i]).collect();
    for _ in 0..(width / 150).max(3) {
        edge = edge.into_iter().flat_map(beside).filter(|i| !std::mem::replace(&mut near[*i], true)).collect();
    }
    let mut found = vec![];
    for start in 0..near.len() {
        if !std::mem::replace(&mut near[start], false) {
            continue;
        }
        let (mut todo, mut points) = (vec![start], vec![]);
        while let Some(i) = todo.pop() {
            if solid[i] {
                points.push(i);
            }
            todo.extend(beside(i).filter(|i| std::mem::replace(&mut near[*i], false)));
        }
        // A speck is not an object.
        if points.len() * 500 >= solid.len() {
            found.push(points);
        }
    }
    found.sort_by_key(|points| points.iter().map(|i| i % width).min());
    found
}

/// Few colours that stand for many, by halving the widest group again and again.
fn palette(points: &mut [[u8; 4]], most: usize) {
    let mut groups: Vec<Vec<usize>> = vec![(0..points.len()).filter(|i| points[*i][3] > 0).collect()];
    let range = |group: &[usize], c: usize, points: &[[u8; 4]]| { let all = group.iter().map(|i| points[*i][c]); all.clone().max().unwrap_or(0) - all.min().unwrap_or(0) };
    while groups.len() < most {
        let widest = groups.iter().enumerate().map(|(n, g)| { let c = (0..3).max_by_key(|c| range(g, *c, points)).unwrap_or(0); (range(g, c, points) as usize * g.len().min(4096), n, c) }).max();
        let Some((1.., n, c)) = widest else { break };
        let mut group = groups.swap_remove(n);
        group.sort_by_key(|i| points[*i][c]);
        // Points of one colour stay together.
        let middle = points[group[group.len() / 2]][c].max(points[group[0]][c] + 1);
        let at = group.partition_point(|i| points[*i][c] < middle);
        let rest = group.split_off(at);
        groups.extend([group, rest]);
    }
    for group in groups.iter().filter(|g| !g.is_empty()) {
        let mean: [u8; 3] = std::array::from_fn(|c| (group.iter().map(|i| points[*i][c] as usize).sum::<usize>() / group.len()) as u8);
        group.iter().for_each(|i| points[*i][..3].copy_from_slice(&mean));
    }
}

pub fn sprites(o: &Sprites) -> Result<()> {
    let mut p = read(&o.picture)?;
    let solid: Vec<bool> = p.points.iter().map(|q| (q[1] as i32) < q[0].max(q[2]) as i32 + 90 && q[3] > 127).collect();
    p.points.iter_mut().for_each(|q| q[1] = q[1].min(q[0].max(q[2]).saturating_add(30)));
    let found = objects(&solid, p.width);
    if found.is_empty() || o.count.is_some_and(|c| c != found.len()) {
        return Err(format!("found {} objects, expected {}. Check that the background is one flat green and that there are gaps between them", found.len(), o.count.map_or("at least one".into(), |c| c.to_string())));
    }
    let boxes: Vec<_> = found.iter().filter_map(|points| around(p.width, points.iter().copied())).collect();
    let tallest = boxes.iter().map(|b| b.3).max().unwrap_or(1) as f64;
    let small: Vec<Picture> = found.iter().zip(&boxes).map(|(points, at)| {
        let mut one = Picture::new(p.width, p.height, [0; 4]);
        points.iter().for_each(|i| one.points[*i] = [p.points[*i][0], p.points[*i][1], p.points[*i][2], 255]);
        let to = |v: usize| ((v as f64 * o.height as f64 / tallest).round() as usize).max(1);
        let mut one = part(&one, *at).sized(to(at.2), to(at.3));
        one.points.iter_mut().for_each(|q| if q[3] >= 128 { q[3] = 255 } else { *q = [0; 4] });
        one
    }).collect();
    let (w, h) = (small.iter().map(|s| s.width).max().unwrap_or(1), o.height as usize);
    let mut sheet = Picture::new(w * small.len(), h, [0; 4]);
    small.iter().enumerate().for_each(|(i, s)| sheet.lay(s, i * w + (w - s.width) / 2, h - s.height));
    palette(&mut sheet.points, o.colours as usize);
    sheet.save(&o.out)?;
    let large = o.out.with_extension("large.png");
    sheet.sized(sheet.width * 8, sheet.height * 8).save(&large)?;
    let sizes = json!({ "frame": [w, h], "objects": small.iter().map(|s| [s.width, s.height]).collect::<Vec<_>>() });
    save(&o.out.with_extension("json"), sizes.to_string().as_bytes())?;
    println!("{}: {} objects in frames of {w} × {h}\n- to look at, 8 times larger: {}", o.out.display(), small.len(), large.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_are_found_from_left_to_right() {
        let mut p = Picture::new(120, 40, [0, 255, 0, 255]);
        p.fill((80, 5, 20, 30), [200, 0, 0, 255]);
        p.fill((10, 20, 10, 15), [0, 0, 200, 255]);
        p.fill((23, 20, 10, 15), [0, 0, 200, 255]);
        p.fill((60, 2, 2, 2), [0, 0, 0, 255]);
        let solid: Vec<bool> = p.points.iter().map(|q| q[1] < 90).collect();
        let found = objects(&solid, 120);
        // Two parts that nearly touch are one, and a speck is none.
        assert_eq!(found.iter().map(Vec::len).collect::<Vec<_>>(), [300, 600]);
        assert_eq!(around(120, found[0].iter().copied()), Some((10, 20, 23, 15)));
    }

    #[test]
    fn green_goes_and_edges_keep_the_colour_beside_them() {
        let mut p = Picture::new(60, 20, [0, 255, 0, 255]);
        p.fill((0, 0, 30, 20), [200, 40, 40, 255]);
        p.fill((30, 0, 1, 20), [100, 148, 20, 255]);
        clear(&mut p);
        assert_eq!((p.points[10], p.points[50][3]), ([200, 40, 40, 255], 0));
        let edge = p.points[30];
        assert!(edge[3] > 100 && edge[3] < 255 && edge[0].abs_diff(200) < 3 && edge[1].abs_diff(40) < 3, "{edge:?}");
    }

    #[test]
    fn a_palette_has_no_more_colours_than_asked() {
        let mut points: Vec<[u8; 4]> = (0..=255).map(|v| [v, 255 - v, 7, 255]).chain([[1, 2, 3, 0]]).collect();
        palette(&mut points, 4);
        let mut colours = points[..256].to_vec();
        colours.dedup();
        assert_eq!((colours.len(), points[256]), (4, [1, 2, 3, 0]));
        assert!(points[0][0].abs_diff(32) < 3);
    }
}
