//! Local, bounded fit for a front silhouette. Never send reference pixels or file paths.
use super::*;
use crate::picture::Picture;

pub fn apply(recipe: &mut Value, path: &Path) -> Result<()> {
    let data = fs::read(path).map_err(|e| e.to_string())?;
    if data.len() > 32 * 1024 * 1024
        || !(data.starts_with(b"\x89PNG\r\n\x1a\n")
            || data.starts_with(&[255, 216, 255])
            || data.get(8..12) == Some(b"WEBP"))
    {
        return Err("Use a PNG, JPEG or WebP under 32 MiB.".into());
    }
    let picture = Picture::decode(&data)?;
    if picture.width < 64 || picture.height < 96 {
        return Err("The reference is too small.".into());
    }
    measure(recipe, &picture.smaller(picture.width.min(1200)))
}
fn measure(r: &mut Value, p: &Picture) -> Result<()> {
    let (w, h) = (p.width, p.height);
    let at = |x: usize, y: usize| p.points[y * w + x];
    let bg = at(0, 0);
    let inside = |x, y| {
        let a = at(x, y);
        a[3] > 100
            && (bg[3] < 100 || (0..3).map(|i| a[i].abs_diff(bg[i]) as usize).sum::<usize>() > 75)
    };
    let fail = "Use a clear front view with a plain background and space around the character.";
    // Choose the leftmost substantial view. Ignore small labels and divider lines.
    let mut col = vec![false; w + 1];
    for (x, v) in col[..w].iter_mut().enumerate() {
        *v = (0..h).filter(|&y| inside(x, y)).count() > h / 22;
    }
    let mut start = 0;
    let mut region = None;
    for (x, &on) in col.iter().enumerate() {
        if !on {
            if x - start > w / 18 {
                region = Some((start, x));
                break;
            }
            start = x + 1;
        }
    }
    let (l, u) = region.ok_or(fail)?;
    let rows: Vec<_> = (0..h)
        .map(|y| {
            let xs: Vec<_> = (l..u).filter(|&x| inside(x, y)).collect();
            if xs.len() < (u - l) / 25 + 1 {
                (0, 0)
            } else {
                (xs[0], xs[xs.len() - 1] + 1)
            }
        })
        .collect();
    let first = rows.iter().position(|&(a, b)| b > a).ok_or(fail)?;
    let last = rows.iter().rposition(|&(a, b)| b > a).ok_or(fail)?;
    let height = last - first;
    if height < h / 2 || (first == 0 && last == h - 1 && u - l > w * 9 / 10) {
        return Err(fail.into());
    }
    let y = |t: f32| first + (t * height as f32).round() as usize;
    let width = |t| {
        let (a, b) = rows[y(t)];
        (b - a) as f32
    };
    let ratio = (u - l) as f32 / height as f32;
    let full = ratio < 0.60;
    let head = if full { 0.133 } else { 0.72 };
    let width0 = width(head * 0.49);
    if width0 < 6. || width(head * 0.77) < 4. {
        return Err(fail.into());
    }
    let factor = |v: f32| json!((v.clamp(0.86, 1.14) * 100.).round() / 100.);
    r["faceWidth"] = factor(width0 / (height as f32 * head * 0.72));
    r["jawWidth"] = factor(width(head * 0.77) / width0 / 0.84);
    let sample = |from: f32, to: f32| -> Result<String> {
        let mut rgb = [vec![], vec![], vec![]];
        for (j, &(a, b)) in rows.iter().enumerate().take(y(to) + 1).skip(y(from)) {
            for x in a + (b - a) / 3..b - (b - a) / 3 {
                if inside(x, j) {
                    for (i, v) in rgb.iter_mut().enumerate() {
                        v.push(at(x, j)[i]);
                    }
                }
            }
        }
        if rgb[0].len() < 5 {
            return Err(fail.into());
        }
        let [a, b, c] = rgb.map(|mut v| {
            v.sort_unstable();
            v[v.len() / 2]
        });
        Ok(format!("#{a:02x}{b:02x}{c:02x}"))
    };
    r["hairColor"] = json!(sample(head * 0.04, head * 0.20)?);
    if full {
        r["shirtColor"] = json!(sample(0.21, 0.32)?);
        let v = (width(0.37) / height as f32 - 0.22) / 0.058;
        r["weight"] = json!((v.clamp(-1., 2.) * 100.).round() / 100.);
    }
    Ok(())
}
#[test]
fn local_only() {
    let mut pic = Picture::new(180, 320, [255; 4]);
    let mut r = base("p006");
    assert!(measure(&mut r, &pic).is_err());
    for y in 10..310 {
        let d = if y < 50 { 15 } else { 36 };
        for x in 90 - d..90 + d {
            pic.points[y * 180 + x] = if y < 20 {
                [50, 31, 18, 255]
            } else {
                [0, 100, 155, 255]
            };
        }
    }
    measure(&mut r, &pic).unwrap();
    assert_eq!(r["hairColor"], "#321f12");
    assert_eq!(r["shirtColor"], "#00649b");
    check(&r).unwrap();
}
