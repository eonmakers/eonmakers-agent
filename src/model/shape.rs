//! The shapes that a model is put together from, as triangles.
use super::space::{P, add, cross, dot, long, sub, times, unit};
use crate::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Steps round a circle, and along a curve between two of its points.
const ROUND: usize = 32;
const CURVE: usize = 8;

#[derive(Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Shape {
    /// `top` makes the upper face smaller or larger, as a share of the width and depth.
    Box { size: P, #[serde(default)] round: f64, #[serde(default = "same")] top: [f64; 2] },
    /// Stands along Y. `top` is the upper radius; 0 makes a cone.
    Cylinder { radius: f64, height: f64, top: Option<f64> },
    Ball { size: P },
    Capsule { radius: f64, height: f64 },
    /// Lies flat, round Y. `radius` is to the middle of the band.
    Ring { radius: f64, thick: f64 },
    /// An outline turned round Y: pairs of radius and height, from one end to the other.
    Turned { profile: Vec<[f64; 2]>, #[serde(default)] smooth: bool },
    /// A flat outline of X and Y, made `depth` thick along Z.
    Plate { outline: Vec<[f64; 2]>, #[serde(default)] holes: Vec<Vec<[f64; 2]>>, depth: f64, #[serde(default)] smooth: bool },
    Tube { path: Vec<P>, radius: f64, #[serde(default)] smooth: bool, #[serde(default)] closed: bool },
}
fn same() -> [f64; 2] { [1.0, 1.0] }

/// Triangles, each corner with its own direction for the light.
#[derive(Default)]
pub struct Mesh {
    pub corners: Vec<P>,
    pub normals: Vec<P>,
}

type Triangles = Vec<[P; 3]>;
/// Join two rows of points of the same length with faces.
fn band(out: &mut Triangles, low: &[P], high: &[P]) {
    for i in 1..low.len().min(high.len()) {
        out.push([low[i - 1], low[i], high[i]]);
        out.push([low[i - 1], high[i], high[i - 1]]);
    }
}
/// A row of points turned round Y.
fn circle(radius: f64, y: f64, steps: usize) -> Vec<P> {
    (0..=steps).map(|i| { let a = TAU * (i % steps) as f64 / steps as f64; [radius * a.sin(), y, radius * a.cos()] }).collect()
}
fn turned(profile: &[[f64; 2]]) -> Triangles {
    let mut out = vec![];
    for pair in profile.windows(2) {
        band(&mut out, &circle(pair[0][0], pair[0][1], ROUND), &circle(pair[1][0], pair[1][1], ROUND));
    }
    // Open ends are closed with a flat face.
    for [r, y] in [profile[0], profile[profile.len() - 1]] {
        if r > 1e-9 && profile[0] != profile[profile.len() - 1] {
            let (ring, first) = (circle(r, y, ROUND), y == profile[0][1] && r == profile[0][0]);
            ring.windows(2).for_each(|w| out.push(if first { [[0.0, y, 0.0], w[1], w[0]] } else { [[0.0, y, 0.0], w[0], w[1]] }));
        }
    }
    out
}

/// A curve through all the points.
fn curve<const N: usize>(points: &[[f64; N]], closed: bool) -> Vec<[f64; N]> {
    let n = points.len() as i64;
    let get = |i: i64| points[if closed { i.rem_euclid(n) } else { i.clamp(0, n - 1) } as usize];
    let mut out = vec![];
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for s in 0..CURVE {
            let t = s as f64 / CURVE as f64;
            out.push(std::array::from_fn(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)));
        }
    }
    if !closed {
        out.push(points[points.len() - 1]);
    }
    out
}

fn boxed(size: P, round: f64, top: [f64; 2]) -> Triangles {
    let half = times(size, 0.5);
    let round = round.clamp(0.0, half.iter().copied().fold(f64::MAX, f64::min));
    // Lines across a face: only the rounded edge needs more than one step.
    let lines = |h: f64| -> Vec<f64> {
        if round < 1e-9 {
            return vec![-h, h];
        }
        let edge = |i: usize| (h - round) + round * (i as f64 / 4.0 * PI / 4.0).tan();
        let mut all: Vec<f64> = (0..=4).rev().map(|i| -edge(i)).collect();
        if h - round > 1e-9 { all.extend((0..=4).map(edge)) } else { all.extend((1..=4).map(edge)) }
        all
    };
    let place = |p: P| -> P {
        let p = if round < 1e-9 { p } else {
            let core = std::array::from_fn(|k| p[k].clamp(-(half[k] - round), half[k] - round));
            add(core, times(unit(sub(p, core)), round))
        };
        let up = (p[1] / size[1] + 0.5).clamp(0.0, 1.0);
        [p[0] * (1.0 + (top[0] - 1.0) * up), p[1], p[2] * (1.0 + (top[1] - 1.0) * up)]
    };
    let mut out = vec![];
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1.0, 1.0] {
            let rows: Vec<Vec<P>> = lines(half[v]).iter().map(|b| lines(half[u]).iter().map(|a| {
                let mut p = [0.0; 3];
                (p[axis], p[u], p[v]) = (side * half[axis], *a, *b);
                place(p)
            }).collect()).collect();
            for pair in rows.windows(2) {
                if side > 0.0 { band(&mut out, &pair[0], &pair[1]) } else { band(&mut out, &pair[1], &pair[0]) }
            }
        }
    }
    out
}

/// Twice the area, positive when the points go round to the left.
fn area(points: &[[f64; 2]]) -> f64 {
    (0..points.len()).map(|i| { let (a, b) = (points[i], points[(i + 1) % points.len()]); a[0] * b[1] - b[0] * a[1] }).sum()
}
fn wound(points: &[[f64; 2]], left: bool) -> Vec<[f64; 2]> {
    let mut points = points.to_vec();
    if (area(&points) > 0.0) != left { points.reverse() }
    points
}
/// Cut a flat outline with holes into triangles, by cutting off corners.
fn flat(outline: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Result<Vec<[[f64; 2]; 3]>> {
    let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let crosses = |a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]| side(a, b, c) * side(a, b, d) < -1e-15 && side(c, d, a) * side(c, d, b) < -1e-15;
    for ring in std::iter::once(outline).chain(holes.iter().map(Vec::as_slice)) {
        let edge = |i: usize| (ring[i], ring[(i + 1) % ring.len()]);
        if (0..ring.len()).any(|i| (0..i).any(|j| crosses(edge(i).0, edge(i).1, edge(j).0, edge(j).1))) {
            return Err("an outline must not cross itself".into());
        }
    }
    let mut ring = wound(outline, true);
    // Each hole is joined to the outline by a cut from its rightmost point, the furthest right first.
    let mut holes: Vec<_> = holes.iter().map(|h| wound(h, false)).collect();
    let most = |h: &Vec<[f64; 2]>| h.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    holes.sort_by(|a, b| most(b).total_cmp(&most(a)));
    for hole in holes {
        let from = (0..hole.len()).max_by(|a, b| hole[*a][0].total_cmp(&hole[*b][0])).unwrap_or(0);
        let start = hole[from];
        let near = |p: [f64; 2]| (p[0] - start[0]).powi(2) + (p[1] - start[1]).powi(2);
        let to = (0..ring.len()).filter(|i| (0..ring.len()).all(|j| !crosses(start, ring[*i], ring[j], ring[(j + 1) % ring.len()])))
            .filter(|i| ring[*i][0] >= start[0]).min_by(|a, b| near(ring[*a]).total_cmp(&near(ring[*b]))).ok_or("a hole must be inside its outline")?;
        let round: Vec<_> = (0..=hole.len()).map(|k| hole[(from + k) % hole.len()]).chain([ring[to]]).collect();
        ring.splice(to + 1..to + 1, round);
    }
    let mut out = vec![];
    while ring.len() > 3 {
        let n = ring.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            side(a, b, c) > 1e-15 && ring.iter().all(|p| *p == a || *p == b || *p == c || side(a, b, *p) < 0.0 || side(b, c, *p) < 0.0 || side(c, a, *p) < 0.0)
        });
        match ear {
            Some(i) => {
                out.push([ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
                ring.remove(i);
            }
            // Points in one line add nothing.
            None => match (0..n).find(|&i| side(ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]).abs() <= 1e-15) {
                Some(i) => drop(ring.remove(i)),
                None => return Err("an outline must not cross itself".into()),
            },
        }
    }
    out.push([ring[0], ring[1], ring[2]]);
    Ok(out)
}

fn tube(path: &[P], radius: f64, closed: bool) -> Triangles {
    let n = path.len();
    let ahead = |i: usize| {
        let (a, b) = if closed { (path[(i + n - 1) % n], path[(i + 1) % n]) } else { (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)]) };
        unit(sub(b, a))
    };
    let first = ahead(0);
    let mut side = unit(cross(first, if first[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let mut rings = vec![];
    for (i, at) in path.iter().enumerate() {
        // Carried along the path, so that the tube does not twist.
        let way = ahead(i);
        side = unit(sub(side, times(way, dot(side, way))));
        let other = cross(way, side);
        rings.push((0..=16).map(|k| { let a = TAU * (k % 16) as f64 / 16.0; add(*at, add(times(side, radius * a.cos()), times(other, radius * a.sin()))) }).collect::<Vec<_>>());
    }
    let mut out = vec![];
    rings.windows(2).for_each(|w| band(&mut out, &w[0], &w[1]));
    if closed {
        // The last ring meets the first where they are nearest, because the way round may have turned them.
        let (last, start) = (&rings[n - 1], &rings[0]);
        let shift = (0..16).min_by(|a, b| long(sub(start[*a], last[0])).total_cmp(&long(sub(start[*b], last[0])))).unwrap_or(0);
        band(&mut out, last, &(0..=16).map(|k| start[(k + shift) % 16]).collect::<Vec<_>>());
    } else {
        rings[0].windows(2).for_each(|w| out.push([path[0], w[1], w[0]]));
        rings[n - 1].windows(2).for_each(|w| out.push([path[n - 1], w[0], w[1]]));
    }
    out
}

impl Shape {
    pub fn mesh(&self) -> Result<Mesh> {
        let some = |all: &[f64]| if all.iter().all(|v| *v > 0.0 && v.is_finite()) { Ok(()) } else { Err("sizes must be more than 0") };
        let arc = |radius: f64, middle: f64, from: f64, to: f64| (0..=ROUND / 4).map(move |i| { let a = from + (to - from) * i as f64 / (ROUND / 4) as f64; [(radius * a.cos()).max(0.0), middle + radius * a.sin()] });
        let triangles = match self {
            Shape::Box { size, round, top } => { some(size)?; boxed(*size, *round, *top) }
            Shape::Cylinder { radius, height, top } => {
                some(&[radius.max(top.unwrap_or(*radius)), *height])?;
                turned(&[[*radius, -height / 2.0], [top.unwrap_or(*radius), height / 2.0]])
            }
            Shape::Ball { size } => {
                some(size)?;
                let ball: Vec<_> = arc(0.5, 0.0, -PI / 2.0, 0.0).chain(arc(0.5, 0.0, 0.0, PI / 2.0).skip(1)).collect();
                turned(&ball).into_iter().map(|t| t.map(|p| [p[0] * size[0], p[1] * size[1], p[2] * size[2]])).collect()
            }
            Shape::Capsule { radius, height } => {
                some(&[*radius, *height])?;
                let straight = (height / 2.0 - radius).max(0.0);
                turned(&arc(*radius, -straight, -PI / 2.0, 0.0).chain(arc(*radius, straight, 0.0, PI / 2.0)).collect::<Vec<_>>())
            }
            Shape::Ring { radius, thick } => {
                some(&[*radius, *thick])?;
                turned(&(0..=16).map(|i| { let a = TAU * (i % 16) as f64 / 16.0; [radius + thick / 2.0 * a.cos(), thick / 2.0 * a.sin()] }).collect::<Vec<_>>())
            }
            Shape::Turned { profile, smooth } => {
                if profile.len() < 2 || profile.iter().any(|p| p[0] < 0.0) {
                    return Err("a profile needs two or more points, each a radius from 0 up and a height".into());
                }
                let line = if *smooth { curve(profile, false).into_iter().map(|p| [p[0].max(0.0), p[1]]).collect() } else { profile.clone() };
                turned(&line)
            }
            Shape::Plate { outline, holes, depth, smooth } => {
                some(&[*depth])?;
                if outline.len() < 3 || holes.iter().any(|h| h.len() < 3) {
                    return Err("an outline needs three or more points".into());
                }
                let bend = |p: &Vec<[f64; 2]>| if *smooth { curve(p, true) } else { p.clone() };
                let (outline, holes) = (bend(outline), holes.iter().map(bend).collect::<Vec<_>>());
                let z = |p: [f64; 2], front: bool| [p[0], p[1], if front { depth / 2.0 } else { -depth / 2.0 }];
                let mut out: Triangles = flat(&outline, &holes)?.into_iter().flat_map(|[a, b, c]| [[z(a, true), z(b, true), z(c, true)], [z(a, false), z(c, false), z(b, false)]]).collect();
                for mut edge in std::iter::once(wound(&outline, true)).chain(holes.iter().map(|h| wound(h, false))) {
                    edge.push(edge[0]);
                    let row = |front| edge.iter().map(|p| z(*p, front)).collect::<Vec<_>>();
                    band(&mut out, &row(false), &row(true));
                }
                out
            }
            Shape::Tube { path, radius, smooth, closed } => {
                some(&[*radius])?;
                if path.len() < if *closed { 3 } else { 2 } {
                    return Err("a path needs more points".into());
                }
                tube(&if *smooth { curve(path, *closed) } else { path.clone() }, *radius, *closed)
            }
        };
        Ok(finish(triangles))
    }
}

/// Point the faces outwards, drop those without a size, and round the light where faces meet gently.
fn finish(mut triangles: Triangles) -> Mesh {
    triangles.retain(|[a, b, c]| long(cross(sub(*b, *a), sub(*c, *a))) > 1e-14);
    if triangles.iter().map(|[a, b, c]| dot(*a, cross(*b, *c))).sum::<f64>() < 0.0 {
        triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let faces: Vec<P> = triangles.iter().map(|[a, b, c]| cross(sub(*b, *a), sub(*c, *a))).collect();
    let spot = |p: &P| p.map(|v| (v * 1e6).round() as i64);
    let mut meet: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (i, t) in triangles.iter().enumerate() {
        t.iter().for_each(|p| meet.entry(spot(p)).or_default().push(i));
    }
    let mut mesh = Mesh::default();
    for (i, t) in triangles.iter().enumerate() {
        let own = unit(faces[i]);
        for p in t {
            let near = meet[&spot(p)].iter().filter(|j| dot(unit(faces[**j]), own) > 0.76).fold([0.0; 3], |sum, j| add(sum, faces[*j]));
            mesh.corners.push(*p);
            mesh.normals.push(unit(near));
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made(shape: &str) -> Mesh { serde_json::from_str::<Shape>(shape).unwrap().mesh().unwrap() }
    fn volume(m: &Mesh) -> f64 { m.corners.chunks(3).map(|t| dot(t[0], cross(t[1], t[2])) / 6.0).sum() }
    /// Every edge is used once in each direction, so nothing is open or inside out.
    fn closed(m: &Mesh) -> bool {
        let spot = |p: &P| p.map(|v| (v * 1e6).round() as i64);
        let mut edges: HashMap<_, i32> = HashMap::new();
        for t in m.corners.chunks(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (spot(&t[a]), spot(&t[b]));
                *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        edges.values().all(|v| *v == 0)
    }

    #[test]
    fn shapes_are_closed_and_have_the_right_size() {
        for (shape, size, within) in [
            (r#"{"shape":"box","size":[1,2,3]}"#, 6.0, 1e-9),
            (r#"{"shape":"box","size":[2,2,2],"round":1}"#, 4.189, 0.1),
            (r#"{"shape":"box","size":[2,2,2],"round":0.2}"#, 7.805, 0.02),
            (r#"{"shape":"box","size":[2,3,2],"top":[0,0]}"#, 4.0, 1e-9),
            (r#"{"shape":"cylinder","radius":1,"height":2}"#, TAU, 0.05),
            (r#"{"shape":"cylinder","radius":1,"height":3,"top":0}"#, PI, 0.03),
            (r#"{"shape":"ball","size":[2,2,2]}"#, 4.189, 0.07),
            (r#"{"shape":"capsule","radius":0.5,"height":3}"#, 2.094, 0.04),
            (r#"{"shape":"ring","radius":2,"thick":0.5}"#, 2.467, 0.1),
            (r#"{"shape":"turned","profile":[[0.5,0],[1,1],[0.5,2]]}"#, 3.665, 0.04),
            (r#"{"shape":"plate","outline":[[0,0],[4,0],[4,3],[2,1],[0,3]],"depth":0.5}"#, 4.0, 1e-9),
            (r#"{"shape":"plate","outline":[[0,0],[4,0],[4,3],[0,3]],"holes":[[[1,1],[2,1],[2,2],[1,2]],[[3,1],[3.5,1],[3.5,2],[3,2]]],"depth":2}"#, 21.0, 1e-9),
            (r#"{"shape":"tube","path":[[0,0,0],[0,2,0]],"radius":0.5}"#, 1.571, 0.05),
            (r#"{"shape":"tube","path":[[1,0,0],[0,0,1],[-1,0,0],[0,0,-1]],"radius":0.1,"smooth":true,"closed":true}"#, 0.183, 0.005),
        ] {
            let mesh = made(shape);
            assert!((volume(&mesh) - size).abs() <= within, "{shape}: {}", volume(&mesh));
            assert!(closed(&mesh), "{shape} is not closed");
            assert!(mesh.normals.iter().all(|n| (long(*n) - 1.0).abs() < 1e-9));
        }
        assert!(serde_json::from_str::<Shape>(r#"{"shape":"plate","outline":[[0,0],[1,1],[1,0],[0,1]],"depth":1}"#).unwrap().mesh().is_err());
    }
}
