//! Points, turns and cameras in space. Metres, Y up, and the front of a thing looks towards +Z.
pub type P = [f64; 3];

pub fn add(a: P, b: P) -> P { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn times(a: P, k: f64) -> P { a.map(|v| v * k) }
pub fn dot(a: P, b: P) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: P, b: P) -> P { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn long(a: P) -> f64 { dot(a, a).sqrt() }
pub fn unit(a: P) -> P { times(a, 1.0 / long(a).max(1e-12)) }

/// Where a part stands: three directions and a place.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub x: P,
    pub y: P,
    pub z: P,
    pub at: P,
}
impl Frame {
    pub const HOME: Frame = Frame { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], at: [0.0; 3] };
    /// Turned about X, then Y, then Z, in degrees, and moved.
    pub fn new(at: P, turn: P) -> Frame {
        let [a, b, c] = turn.map(f64::to_radians);
        let spin = |p: P| {
            let p = [p[0], p[1] * a.cos() - p[2] * a.sin(), p[1] * a.sin() + p[2] * a.cos()];
            let p = [p[0] * b.cos() + p[2] * b.sin(), p[1], -p[0] * b.sin() + p[2] * b.cos()];
            [p[0] * c.cos() - p[1] * c.sin(), p[0] * c.sin() + p[1] * c.cos(), p[2]]
        };
        Frame { x: spin([1.0, 0.0, 0.0]), y: spin([0.0, 1.0, 0.0]), z: spin([0.0, 0.0, 1.0]), at }
    }
    /// A direction from inside this frame, seen from outside.
    pub fn way(&self, p: P) -> P {
        add(add(times(self.x, p[0]), times(self.y, p[1])), times(self.z, p[2]))
    }
    pub fn out(&self, p: P) -> P {
        add(self.way(p), self.at)
    }
    /// A frame that is given inside this one.
    pub fn then(&self, inner: &Frame) -> Frame {
        Frame { x: self.way(inner.x), y: self.way(inner.y), z: self.way(inner.z), at: self.out(inner.at) }
    }
    /// Seen in a mirror that stands across one direction (0 is X).
    pub fn mirrored(&self, across: usize) -> Frame {
        let flip = |mut p: P| { p[across] = -p[across]; p };
        Frame { x: flip(self.x), y: flip(self.y), z: flip(self.z), at: flip(self.at) }
    }
}

/// A camera: seven numbers and a lens.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Round the thing from its front, above it, and leaning, in radians.
    pub turn: f64,
    pub tilt: f64,
    pub lean: f64,
    /// How far, as a natural logarithm, so that it never becomes negative.
    pub far: f64,
    pub look: P,
    /// Height of view in degrees.
    pub lens: f64,
}
impl Camera {
    pub fn numbers(&self) -> [f64; 7] {
        [self.turn, self.tilt, self.lean, self.far, self.look[0], self.look[1], self.look[2]]
    }
    pub fn with(&self, n: &[f64]) -> Camera {
        Camera { turn: n[0], tilt: n[1], lean: n[2], far: n[3], look: [n[4], n[5], n[6]], lens: self.lens }
    }
    /// Right, up and back, and where it stands.
    pub fn frame(&self) -> Frame {
        let back = [self.turn.sin() * self.tilt.cos(), self.tilt.sin(), self.turn.cos() * self.tilt.cos()];
        let right = [self.turn.cos(), 0.0, -self.turn.sin()];
        let up = cross(back, right);
        let (s, c) = self.lean.sin_cos();
        Frame { x: add(times(right, c), times(up, s)), y: sub(times(up, c), times(right, s)), z: back, at: add(self.look, times(back, self.far.exp())) }
    }
}
/// A camera made ready for many points: across and down as a share of the picture's height from its middle, and depth.
pub struct Eye(Frame, f64);
impl Eye {
    pub fn new(camera: &Camera) -> Eye {
        Eye(camera.frame(), 0.5 / (camera.lens.to_radians() / 2.0).tan())
    }
    pub fn see(&self, p: P) -> [f64; 3] {
        let d = sub(p, self.0.at);
        let depth = -dot(d, self.0.z);
        // What is behind the camera is pushed far to the side, so that a search turns away from it.
        let near = depth.max(1e-3);
        [dot(d, self.0.x) / near * self.1, -dot(d, self.0.y) / near * self.1, depth]
    }
}

/// How the misses change with each number, and the products of those changes.
fn slopes(now: &[f64], miss: &[f64], misses: impl Fn(&[f64]) -> Vec<f64>) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let slopes: Vec<Vec<f64>> = (0..now.len()).map(|i| {
        let mut moved = now.to_vec();
        moved[i] += 1e-6;
        misses(&moved).iter().zip(miss).map(|(a, b)| (a - b) / 1e-6).collect()
    }).collect();
    let square = slopes.iter().map(|a| slopes.iter().map(|b| product(a, b)).collect()).collect();
    (slopes, square)
}
fn product(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
/// How far each number could be from the truth, when a miss of 1 is as likely as not.
pub fn doubt(now: &[f64], misses: impl Fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
    let (_, square) = slopes(now, &misses(now), &misses);
    (0..now.len()).map(|i| {
        let mut one = vec![0.0; now.len()];
        one[i] = 1.0;
        solve(square.clone(), one)[i].max(0.0).sqrt()
    }).collect()
}

/// Change `start` until the misses are least (Levenberg and Marquardt). Returns the numbers and the sum of squares.
pub fn settle(start: &[f64], rounds: usize, misses: impl Fn(&[f64]) -> Vec<f64>) -> (Vec<f64>, f64) {
    let sum = |m: &[f64]| m.iter().map(|v| v * v).sum::<f64>();
    let (mut now, n) = (start.to_vec(), start.len());
    let mut miss = misses(&now);
    let (mut cost, mut damp) = (sum(&miss), 1e-2);
    for _ in 0..rounds {
        let (slopes, square) = slopes(&now, &miss, &misses);
        let pull: Vec<f64> = slopes.iter().map(|s| -product(s, &miss)).collect();
        let mut better = false;
        for _ in 0..8 {
            let mut system = square.clone();
            (0..n).for_each(|i| system[i][i] += damp * (square[i][i] + 1e-9));
            let step = solve(system, pull.clone());
            let tried: Vec<f64> = now.iter().zip(&step).map(|(a, b)| a + b).collect();
            let (next, before) = (misses(&tried), cost);
            if sum(&next) < cost {
                (now, cost, miss, damp) = (tried, sum(&next), next, (damp * 0.3).max(1e-9));
                if before - cost < 1e-12 * before.max(1e-12) {
                    return (now, cost);
                }
                better = true;
                break;
            }
            damp *= 5.0;
        }
        if !better {
            break;
        }
    }
    (now, cost)
}
/// Solve a square system by elimination.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        let best = (i..n).max_by(|p, q| a[*p][i].abs().total_cmp(&a[*q][i].abs())).unwrap_or(i);
        a.swap(i, best);
        b.swap(i, best);
        if a[i][i].abs() < 1e-18 {
            continue;
        }
        for r in i + 1..n {
            let k = a[r][i] / a[i][i];
            let (top, low) = a.split_at_mut(r);
            (i..n).for_each(|c| low[0][c] -= k * top[i][c]);
            b[r] -= k * b[i];
        }
    }
    for i in (0..n).rev() {
        let rest: f64 = (i + 1..n).map(|c| a[i][c] * b[c]).sum();
        b[i] = if a[i][i].abs() < 1e-18 { 0.0 } else { (b[i] - rest) / a[i][i] };
    }
    b
}
