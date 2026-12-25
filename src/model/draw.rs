//! A plain drawing of a model, made on this computer, for comparing it with a picture of the real thing.
use super::Scene;
use super::space::{Camera, Eye, P, dot, unit};
use crate::picture::{Picture, blend};

/// The drawing, and which part is seen at each point (0 is none).
pub struct Drawing {
    pub picture: Picture,
    pub part: Vec<u32>,
}

pub fn draw(scene: &Scene, camera: &Camera, width: usize, height: usize, back: [u8; 4]) -> Drawing {
    let (eye, frame) = (Eye::new(camera), camera.frame());
    // Light comes over the viewer's left shoulder, so that every view is readable.
    let light = unit(frame.way([-0.5, 0.7, 0.8]));
    let mut picture = Picture::new(width, height, back);
    let (mut near, mut part) = (vec![f64::MAX; width * height], vec![0u32; width * height]);
    let mut clear = vec![];
    for (i, placed) in scene.placed.iter().enumerate() {
        let (mesh, material) = (&scene.meshes[placed.part], &scene.looks[placed.part]);
        for (corners, normals) in mesh.corners.chunks(3).zip(mesh.normals.chunks(3)) {
            let seen: Vec<P> = corners.iter().map(|p| {
                let [x, y, depth] = eye.see(placed.world.out(*p));
                [x * height as f64 + width as f64 / 2.0, y * height as f64 + height as f64 / 2.0, depth]
            }).collect();
            if seen.iter().any(|p| p[2] < 0.01) {
                continue;
            }
            let shades: Vec<f64> = normals.iter().map(|n| 0.42 + 0.58 * dot(placed.world.way(*n), light).max(0.0) + material.glow * 0.5).collect();
            let face = Face { seen: [seen[0], seen[1], seen[2]], shades: [shades[0], shades[1], shades[2]], colour: material.rgb, solid: (material.solid * 255.0) as u8, part: i as u32 + 1 };
            if face.solid == 255 { face.fill(width, height, |at, depth, colour| if depth < near[at] { near[at] = depth; part[at] = face.part; picture.points[at] = colour; }) } else { clear.push(face) }
        }
    }
    // Clear things go on top, the furthest first.
    clear.sort_by(|a, b| b.depth().total_cmp(&a.depth()));
    for face in clear {
        face.fill(width, height, |at, depth, colour| if depth < near[at] { part[at] = face.part; blend(&mut picture.points[at], colour); });
    }
    Drawing { picture, part }
}

struct Face {
    seen: [P; 3],
    shades: [f64; 3],
    colour: [u8; 3],
    solid: u8,
    part: u32,
}
impl Face {
    fn depth(&self) -> f64 {
        self.seen.iter().map(|p| p[2]).sum()
    }
    fn fill(&self, width: usize, height: usize, mut put: impl FnMut(usize, f64, [u8; 4])) {
        let [a, b, c] = self.seen;
        let whole = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if whole.abs() < 1e-12 {
            return;
        }
        let span = |k: usize, most: usize| {
            let (low, high) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (low - 0.5).ceil().clamp(0.0, most as f64) as usize..(high + 0.5).floor().clamp(0.0, most as f64) as usize
        };
        for y in span(1, height) {
            for x in span(0, width) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let v = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / whole;
                let w = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / whole;
                let u = 1.0 - v - w;
                if u < -1e-9 || v < -1e-9 || w < -1e-9 {
                    continue;
                }
                let depth = 1.0 / (u / a[2] + v / b[2] + w / c[2]);
                let shade = u * self.shades[0] + v * self.shades[1] + w * self.shades[2];
                let [r, g, b] = self.colour.map(|k| (k as f64 * shade).min(255.0) as u8);
                put(y * width + x, depth, [r, g, b, self.solid]);
            }
        }
    }
}

/// The edges between parts, drawn on a picture of the same size.
pub fn outline(on: &mut Picture, part: &[u32]) {
    let (w, h) = (on.width, on.height);
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let own = part[y * w + x];
            if [y * w + x + 1, (y + 1) * w + x].iter().any(|i| part[*i] != own) {
                // Dark beside bright, so that it shows on any picture.
                blend(&mut on.points[y * w + x - 1], [0, 0, 0, 120]);
                on.points[y * w + x] = [0, 255, 170, 255];
            }
        }
    }
}
