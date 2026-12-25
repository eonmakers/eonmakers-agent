//! `eon model`: 3D models as .glb files, from a short file of shapes, measured from a video or photos, or from a Godot or Blender script.
mod draw;
mod glb;
mod read;
mod script;
mod shape;
mod space;

use crate::film::takes::save;
use crate::picture::{self, Cell, Picture};
use crate::Result;
use clap::Subcommand;
use serde::Deserialize;
use serde_json::{Value, json};
use shape::{Mesh, Shape};
use space::{Camera, Eye, Frame, P, add, doubt, long, settle, sub, times};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum Command {
    /// Work out where the camera stood in each view, and better places for the points
    Measure { model: PathBuf },
    /// Lay the model over each view of the real thing, on one sheet
    Check {
        model: PathBuf,
        /// The sheet, such as sheet.jpg
        #[arg(long)]
        out: PathBuf,
        /// Only these views, counted from 1
        #[arg(long, value_delimiter = ',')]
        view: Vec<usize>,
        /// Width of each picture
        #[arg(long, default_value_t = 512, value_parser = clap::value_parser!(u32).range(128..=2048))]
        width: u32,
    },
    /// Write the model as a .glb file
    Build {
        model: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Also a picture of it from four sides
        #[arg(long)]
        picture: Option<PathBuf>,
    },
    /// Run a Godot (.gd) or Blender (.py) script on this computer, and check the .glb file that it makes
    Run {
        script: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Also a picture of it from four sides
        #[arg(long)]
        picture: Option<PathBuf>,
        /// Stop the script after this long
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..=120))]
        minutes: u64,
    },
    /// Say what a .glb file holds, and draw it from four sides
    Look {
        model: PathBuf,
        #[arg(long)]
        picture: Option<PathBuf>,
    },
}

// ---------------------------------------------------------------- the file

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Model {
    /// A video of the real thing. Each view then has a time in it, as `at`.
    video: Option<PathBuf>,
    /// The camera's height of view in degrees, if it is known.
    lens: Option<f64>,
    /// Places on the real thing that can be recognised, as [x, y, z].
    #[serde(default)]
    points: Listed<P>,
    /// Points whose place is certain, such as from a plan. They set the scale and are not moved.
    #[serde(default)]
    known: Vec<String>,
    #[serde(default)]
    views: Vec<View>,
    #[serde(default)]
    materials: Listed<Material>,
    #[serde(default)]
    parts: Vec<Part>,
}
/// Names with values, in the order of the file.
type Listed<T> = indexed::Indexed<T>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    at: Option<f64>,
    picture: Option<PathBuf>,
    /// Where each point is seen, in hundredths of the width and height from the upper left.
    #[serde(default)]
    marks: BTreeMap<String, [f64; 2]>,
    /// The camera by hand, in degrees and metres, when there are no marks.
    turn: Option<f64>,
    tilt: Option<f64>,
    distance: Option<f64>,
    look: Option<P>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
struct Material {
    colour: String,
    #[serde(default)]
    metal: f64,
    #[serde(default = "rough")]
    rough: f64,
    /// 1 is solid. Glass is about 0.3.
    #[serde(default = "one")]
    solid: f64,
    #[serde(default)]
    glow: f64,
    #[serde(skip)]
    rgb: [u8; 3],
}
fn rough() -> f64 { 0.6 }
fn one() -> f64 { 1.0 }

#[derive(Deserialize)]
struct Part {
    id: String,
    #[serde(flatten)]
    shape: Shape,
    material: String,
    #[serde(default)]
    at: P,
    #[serde(default)]
    turn: P,
    /// The part that this one is fixed to. Its place and turn are then inside that part.
    on: Option<String>,
    mirror: Option<Axis>,
    repeat: Option<Repeat>,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Axis { X, Y, Z }
/// More of the same: each a step further, or spread round an axis.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Repeat {
    count: usize,
    step: Option<P>,
    around: Option<Axis>,
    #[serde(default = "all_round")]
    angle: f64,
}
fn all_round() -> f64 { 360.0 }

mod indexed {
    use serde::de::{Deserialize, Deserializer};
    /// Read as an object; a name can be used once.
    pub struct Indexed<T>(pub Vec<(String, T)>);
    impl<T> Default for Indexed<T> {
        fn default() -> Self { Indexed(vec![]) }
    }
    impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Indexed<T> {
        fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
            let all = serde_json::Map::deserialize(from)?;
            all.into_iter().map(|(name, value)| {
                let read = serde_json::from_value(value).map_err(|e| serde::de::Error::custom(format!("{name}: {e}")))?;
                Ok((name, read))
            }).collect::<Result<_, _>>().map(Indexed)
        }
    }
    impl<T> Indexed<T> {
        pub fn get(&self, name: &str) -> Option<&T> { self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v) }
        pub fn place(&self, name: &str) -> Option<usize> { self.0.iter().position(|(n, _)| n == name) }
    }
}

/// A part where it stands. A part that is repeated has several.
struct Placed {
    part: usize,
    name: String,
    on: Option<usize>,
    local: Frame,
    world: Frame,
}
#[derive(Default)]
struct Scene {
    model: Model,
    meshes: Vec<Mesh>,
    /// The material of each mesh.
    looks: Vec<Material>,
    placed: Vec<Placed>,
}

const COMMON: &str = "id shape material at turn on mirror repeat";
/// What each shape may have.
const FIELDS: [(&str, &str); 8] = [("box", "size round top"), ("cylinder", "radius height top"), ("ball", "size"), ("capsule", "radius height"),
    ("ring", "radius thick"), ("turned", "profile smooth"), ("plate", "outline holes depth smooth"), ("tube", "path radius smooth closed")];

fn load(path: &Path) -> Result<Scene> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
    // A misspelt word in a part would otherwise be passed over.
    for part in raw["parts"].as_array().into_iter().flatten() {
        let (id, shape) = (part["id"].as_str().unwrap_or("a part without an id"), part["shape"].as_str().unwrap_or_default());
        let own = FIELDS.iter().find(|f| f.0 == shape).ok_or_else(|| format!("{id}: shape is one of {}", FIELDS.map(|f| f.0).join(", ")))?.1;
        for key in part.as_object().into_iter().flatten().map(|p| p.0) {
            if !COMMON.split(' ').chain(own.split(' ')).any(|k| k == key) {
                return Err(format!("{id}: a {shape} has no \"{key}\". It has {own}, and any part has {COMMON}"));
            }
        }
    }
    let mut model = Vec::<Part>::new();
    for part in raw["parts"].as_array().into_iter().flatten() {
        let id = part["id"].as_str().unwrap_or("a part without an id");
        model.push(serde_json::from_value(part.clone()).map_err(|e| format!("{id}: {e}"))?);
    }
    let mut rest = raw;
    rest.as_object_mut().ok_or("a model is an object")?.remove("parts");
    let mut model = Model { parts: model, ..serde_json::from_value::<Model>(rest).map_err(|e| format!("{}: {e}", path.display()))? };
    for (name, m) in &mut model.materials.0 {
        let hex = m.colour.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| format!("{name}: write the colour as #c04030"))?;
        m.rgb = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
        if [m.metal, m.rough, m.solid].iter().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(format!("{name}: metal, rough and solid are from 0 to 1"));
        }
    }
    // Files are named from where the model is.
    let home = path.parent().unwrap_or(Path::new(""));
    for file in model.video.iter_mut().chain(model.views.iter_mut().filter_map(|v| v.picture.as_mut())) {
        *file = home.join(&*file);
    }
    for (i, view) in model.views.iter().enumerate() {
        let name = format!("view {}", i + 1);
        if view.picture.is_none() && (view.at.is_none() || model.video.is_none()) {
            return Err(format!("{name} needs a picture, or a time as \"at\" with a \"video\" for the model"));
        }
        if let Some(mark) = view.marks.keys().find(|m| model.points.get(m).is_none()) {
            return Err(format!("{name}: there is no point called {mark}"));
        }
        if view.turn.is_none() && view.marks.len() < 4 {
            return Err(format!("{name} needs four marks or more, or a \"turn\" by hand"));
        }
    }
    if let Some(lost) = model.known.iter().find(|k| model.points.get(k).is_none()) {
        return Err(format!("known: there is no point called {lost}"));
    }
    let meshes = model.parts.iter().map(|p| p.shape.mesh().map_err(|e| format!("{}: {e}", p.id))).collect::<Result<_>>()?;
    let mut scene = Scene { model, meshes, looks: vec![], placed: vec![] };
    for (i, part) in scene.model.parts.iter().enumerate() {
        scene.looks.push(scene.model.materials.get(&part.material).ok_or_else(|| format!("{}: there is no material called {}", part.id, part.material))?.clone());
        if scene.model.parts[..i].iter().any(|p| p.id == part.id) {
            return Err(format!("two parts are called {}", part.id));
        }
    }
    scene.place(None, &Frame::HOME, 0)?;
    if let Some(lost) = (0..scene.model.parts.len()).find(|i| scene.placed.iter().all(|p| p.part != *i)) {
        let part = &scene.model.parts[lost];
        return Err(format!("{} is on {}, which is not a part, or is itself on this one", part.id, part.on.as_deref().unwrap_or_default()));
    }
    Ok(scene)
}

impl Part {
    /// Where its copies stand inside the part it is on.
    fn places(&self) -> Result<Vec<Frame>> {
        let one = Frame::new(self.at, self.turn);
        let mut all = vec![one];
        if let Some(r) = &self.repeat {
            if !(2..=500).contains(&r.count) || r.step.is_some() == r.around.is_some() {
                return Err(format!("{}: repeat needs a count from 2 to 500, and either a step or around", self.id));
            }
            // All the way round, the last would stand on the first.
            let gaps = if r.angle.abs() >= 360.0 { r.count } else { r.count - 1 } as f64;
            all = (0..r.count).map(|i| match (r.step, r.around) {
                (Some(step), _) => Frame { at: add(one.at, times(step, i as f64)), ..one },
                (_, Some(axis)) => {
                    let mut turn = [0.0; 3];
                    turn[axis as usize] = r.angle * i as f64 / gaps;
                    Frame::new([0.0; 3], turn).then(&one)
                }
                _ => one,
            }).collect();
        }
        if let Some(axis) = self.mirror {
            all.extend(all.clone().iter().map(|f| f.mirrored(axis as usize)));
        }
        Ok(all)
    }
}

impl Scene {
    fn place(&mut self, on: Option<usize>, world: &Frame, deep: usize) -> Result<()> {
        let parent = on.map(|i| self.model.parts[self.placed[i].part].id.clone());
        for i in 0..self.model.parts.len() {
            if self.model.parts[i].on != parent {
                continue;
            }
            for local in self.model.parts[i].places()? {
                let copy = self.placed.iter().filter(|p| p.part == i).count();
                let id = &self.model.parts[i].id;
                let name = if copy == 0 { id.clone() } else { format!("{id}.{}", copy + 1) };
                let here = world.then(&local);
                self.placed.push(Placed { part: i, name, on, local, world: here });
                if self.placed.len() > 5000 || deep > 50 {
                    return Err("the model has more than 5000 pieces, or parts that are on themselves".into());
                }
                self.place(Some(self.placed.len() - 1), &here, deep + 1)?;
            }
        }
        Ok(())
    }
    /// The lowest and highest corners of the whole.
    fn bounds(&self) -> (P, P) {
        let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
        let parts = self.placed.iter().flat_map(|p| self.meshes[p.part].corners.iter().map(|c| p.world.out(*c)));
        let points = self.model.points.0.iter().map(|p| p.1).filter(|_| self.placed.is_empty());
        for p in parts.chain(points) {
            (0..3).for_each(|k| { low[k] = low[k].min(p[k]); high[k] = high[k].max(p[k]); });
        }
        if low[0] > high[0] { ([0.0; 3], [1.0; 3]) } else { (low, high) }
    }
    /// A camera by hand, far enough away to see everything unless it says how far.
    fn camera(&self, turn: f64, tilt: f64, distance: Option<f64>, look: Option<P>, lens: f64) -> Camera {
        let (low, high) = self.bounds();
        let away = distance.unwrap_or_else(|| long(sub(high, low)) / 2.0 / (lens.to_radians() / 2.0).sin() * 1.05);
        Camera { turn: turn.to_radians(), tilt: tilt.to_radians(), lean: 0.0, far: away.max(1e-3).ln(), look: look.unwrap_or(times(add(low, high), 0.5)), lens }
    }
}

// ---------------------------------------------------------------- measuring

const LENS: f64 = 40.0;
/// A mark: which point, and where it is seen as a share of the picture's height from its middle.
type Mark = (usize, [f64; 2]);

/// A miss counts in full up to a hundredth of the picture, and then less and less, so that one wrong mark does not pull everything.
fn soft(miss: f64) -> f64 {
    const FAIR: f64 = 0.01;
    if miss.abs() <= FAIR { miss } else { miss.signum() * (2.0 * FAIR * miss.abs() - FAIR * FAIR).sqrt() }
}
fn miss<'a>(camera: &Camera, marks: &'a [Mark], points: impl Fn(usize) -> P + 'a) -> impl Iterator<Item = f64> + 'a {
    let eye = Eye::new(camera);
    marks.iter().flat_map(move |(i, [x, y])| { let seen = eye.see(points(*i)); [seen[0] - x, seen[1] - y] })
}

/// Where the camera stood, tried from all round. Also how badly it fits.
fn find(marks: &[Mark], points: &[P], lens: f64) -> (Camera, f64) {
    let middle = times(marks.iter().fold([0.0; 3], |sum, m| add(sum, points[m.0])), 1.0 / marks.len() as f64);
    let wide = marks.iter().map(|m| long(sub(points[m.0], middle))).fold(0.0, f64::max).max(1e-6);
    let spread = marks.iter().map(|m| m.1[0].hypot(m.1[1])).fold(0.05, f64::max);
    let far = (wide / spread * 0.5 / (lens.to_radians() / 2.0).tan()).max(wide * 1.2).ln();
    let mut best: Option<(Camera, f64)> = None;
    for turn in 0..8 {
        for tilt in [0.1, 0.8, -0.5] {
            let start = Camera { turn: turn as f64 * std::f64::consts::FRAC_PI_4, tilt, lean: 0.0, far, look: middle, lens };
            let (n, cost) = settle(&start.numbers(), 40, |n| miss(&start.with(n), marks, |i| points[i]).map(soft).chain([n[2] * 0.002]).collect());
            // A camera that looks from the other side of the points sees them through itself.
            let found = start.with(&n);
            let eye = Eye::new(&found);
            if marks.iter().all(|m| eye.see(points[m.0])[2] > 0.0) && best.as_ref().is_none_or(|b| cost < b.1) {
                best = Some((found, cost));
            }
        }
    }
    best.unwrap_or((Camera { turn: 0.0, tilt: 0.0, lean: 0.0, far, look: middle, lens }, f64::MAX))
}

fn pictures(model: &Model, chosen: &[usize], width: usize) -> Result<Vec<Picture>> {
    chosen.iter().map(|i| {
        let view = &model.views[*i];
        match (&view.picture, &model.video, view.at) {
            (Some(file), ..) => Ok(Picture::decode(&std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?)?.smaller(width)),
            (_, Some(video), Some(at)) => picture::frame(video, at, width),
            _ => Err("a view has no picture".into()),
        }
    }).collect()
}
/// Width of each view's picture as a share of its height.
fn shapes(model: &Model) -> Result<Vec<f64>> {
    let all: Vec<_> = (0..model.views.len()).collect();
    Ok(pictures(model, &all, 160)?.iter().map(|p| p.width as f64 / p.height as f64).collect())
}

fn title(view: &View, i: usize) -> String {
    match view.at { Some(at) if view.picture.is_none() => format!("view {}, {at:.2} s", i + 1), _ => format!("view {}", i + 1) }
}

/// How well a mark is read, as a share of the picture's height, and how good a guess is, as a share of the whole thing.
const READ: f64 = 0.003;
const GUESS: f64 = 0.15;

struct Refined {
    cameras: Vec<Camera>,
    points: Vec<P>,
    /// How far each point could still be from the truth.
    doubt: Vec<f64>,
    cost: f64,
}
/// Cameras, points and lens together. The points stay near the first guess where the pictures do not say otherwise.
fn refine(guess: &[P], known: &[bool], cameras: &[Camera], marks: &[Vec<Mark>], fixed: bool) -> Refined {
    let middle = times(guess.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / guess.len() as f64);
    let size = guess.iter().map(|p| long(sub(*p, middle))).fold(1e-6, f64::max);
    let mut start: Vec<f64> = cameras.iter().flat_map(Camera::numbers).collect();
    let first = start.len();
    start.extend(guess.iter().flatten().map(|v| v / size));
    start.push((cameras[0].lens / 100.0).ln());
    let last = start.len() - 1;
    let point = |n: &[f64], i: usize| [0, 1, 2].map(|k| n[first + i * 3 + k] * size);
    let camera = |n: &[f64], k: usize| Camera { lens: (n[last].exp() * 100.0).clamp(5.0, 120.0), ..cameras[k].with(&n[k * 7..k * 7 + 7]) };
    let misses = |n: &[f64]| {
        let mut all: Vec<f64> = (0..cameras.len()).flat_map(|k| miss(&camera(n, k), &marks[k], |i| point(n, i)).map(soft).collect::<Vec<_>>()).collect();
        all.extend((first..last).map(|i| (n[i] - start[i]) * if known[(i - first) / 3] { 10.0 } else { READ / GUESS }));
        all.push((n[last] - start[last]) * if fixed { 10.0 } else { 0.01 });
        all
    };
    let (n, cost) = settle(&start, 60, misses);
    let doubt = doubt(&n, misses);
    Refined {
        cameras: (0..cameras.len()).map(|k| camera(&n, k)).collect(),
        points: (0..guess.len()).map(|i| point(&n, i)).collect(),
        doubt: (0..guess.len()).map(|i| (0..3).map(|k| doubt[first + i * 3 + k].powi(2)).sum::<f64>().sqrt() * READ * size).collect(),
        cost,
    }
}

/// From the guess and the marks alone: every view on its own, and then all together.
fn solve(guess: &[P], known: &[bool], marks: &[Vec<Mark>], lens: Option<f64>) -> Refined {
    let alone = |lens: f64| -> (Vec<Camera>, f64) {
        let found: Vec<_> = std::thread::scope(|s| {
            let running: Vec<_> = marks.iter().map(|marks| s.spawn(move || find(marks, guess, lens))).collect();
            running.into_iter().map(|r| r.join().expect("only arithmetic")).collect()
        });
        (found.iter().map(|f| f.0).collect(), found.iter().map(|f| f.1).sum())
    };
    // One lens for the whole video. It shows only when there is enough to see.
    let lenses = match lens {
        Some(lens) => vec![lens],
        None if marks.iter().any(|m| m.len() >= 6) => vec![18.0, 25.0, 32.0, 40.0, 50.0, 62.0, 75.0],
        None => vec![LENS],
    };
    let mut starts: Vec<_> = lenses.into_iter().map(alone).collect();
    starts.sort_by(|a, b| a.1.total_cmp(&b.1));
    starts.iter().take(2).map(|(cameras, _)| refine(guess, known, cameras, marks, lens.is_some())).min_by(|a, b| a.cost.total_cmp(&b.cost)).expect("there is a lens")
}

struct Measured {
    /// The views that have marks, and what is seen in each.
    views: Vec<usize>,
    marks: Vec<Vec<Mark>>,
    /// Marks that fit nothing: the view, and the mark.
    wrong: Vec<(usize, Mark)>,
    found: Refined,
}
/// How far each mark of a view is off, as a share of the picture's height.
fn off(camera: &Camera, marks: &[Mark], points: &[P]) -> Vec<f64> {
    miss(camera, marks, |p| points[p]).collect::<Vec<_>>().chunks(2).map(|m| m[0].hypot(m[1])).collect()
}
fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}
fn measured(model: &Model) -> Result<Option<Measured>> {
    let views: Vec<usize> = (0..model.views.len()).filter(|i| model.views[*i].turn.is_none()).collect();
    if views.is_empty() {
        return Ok(None);
    }
    let wide = shapes(model)?;
    let mut marks: Vec<Vec<Mark>> = views.iter().map(|i| {
        model.views[*i].marks.iter().filter_map(|(name, [x, y])| Some((model.points.place(name)?, [(x / 100.0 - 0.5) * wide[*i], y / 100.0 - 0.5]))).collect()
    }).collect();
    let guess: Vec<P> = model.points.0.iter().map(|p| p.1).collect();
    let known: Vec<bool> = model.points.0.iter().map(|p| model.known.contains(&p.0)).collect();
    let (mut found, mut wrong) = (solve(&guess, &known, &marks, model.lens), vec![]);
    // One mark on the wrong thing bends everything, and then others look wrong. So each is left out in turn, to see which was at fault.
    while wrong.len() < 3 {
        let fits: Vec<f64> = (0..views.len()).map(|k| mean(&off(&found.cameras[k], &marks[k], &found.points))).collect();
        let mut poor: Vec<usize> = (0..views.len()).filter(|k| fits[*k] > 0.008 && marks[*k].len() > 5).collect();
        poor.sort_by(|a, b| fits[*b].total_cmp(&fits[*a]));
        let tries: Vec<(usize, usize)> = poor.iter().take(2).flat_map(|k| (0..marks[*k].len()).map(|i| (*k, i))).collect();
        let without = |(k, i): (usize, usize)| { let mut less = marks.clone(); less[k].remove(i); less };
        let mut best: Option<((usize, usize), Refined)> = None;
        for group in tries.chunks(6) {
            let done: Vec<_> = std::thread::scope(|s| {
                let running: Vec<_> = group.iter().map(|t| { let (less, guess, known) = (without(*t), &guess, &known); s.spawn(move || solve(guess, known, &less, model.lens)) }).collect();
                running.into_iter().map(|r| r.join().expect("only arithmetic")).collect()
            });
            for (t, tried) in group.iter().zip(done) {
                if best.as_ref().is_none_or(|b| tried.cost < b.1.cost) {
                    best = Some((*t, tried));
                }
            }
        }
        match best {
            Some(((k, i), better)) if better.cost < found.cost * 0.4 => {
                wrong.push((views[k], marks[k].remove(i)));
                found = better;
            }
            _ => break,
        }
    }
    Ok(Some(Measured { views, marks, wrong, found }))
}
/// Marks to read again, the worst first.
fn again(model: &Model, m: &Measured) {
    let name = |mark: &Mark, view: usize| format!("{} in {}", model.points.0[mark.0].0, title(&model.views[view], view));
    for (view, mark) in &m.wrong {
        println!("read again: {}. It fits nothing and was left out", name(mark, *view));
    }
    let mut poor: Vec<(f64, String)> = m.views.iter().enumerate().flat_map(|(k, view)| {
        off(&m.found.cameras[k], &m.marks[k], &m.found.points).into_iter().zip(&m.marks[k]).filter(|(off, _)| *off > 0.02).map(|(off, mark)| (off, name(mark, *view))).collect::<Vec<_>>()
    }).collect();
    poor.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (off, name) in poor.iter().take(8) {
        println!("read again: {name}, {:.1}% off", off * 100.0);
    }
}

/// A length with two figures.
fn brief(v: f64) -> String {
    let places = (1 - v.max(1e-6).log10().floor() as i32).clamp(0, 4) as usize;
    format!("{v:.places$}")
}

fn measure(path: &Path) -> Result<()> {
    let scene = load(path)?;
    let model = &scene.model;
    let m = measured(model)?.ok_or("measuring needs views with marks")?;
    let Refined { cameras: seen, points, doubt, .. } = &m.found;

    println!("lens: {:.0} degrees{}", seen[0].lens, if model.lens.is_some() { "" } else { ", worked out from the marks" });
    for (k, i) in m.views.iter().enumerate() {
        let c = &seen[k];
        println!("{}: camera turned {:.0}, tilted {:.0}, {:.2} away. The marks are {:.1}% off on average", title(&model.views[*i], *i), c.turn.to_degrees().rem_euclid(360.0), c.tilt.to_degrees(), c.far.exp(), mean(&off(c, &m.marks[k], points)) * 100.0);
    }
    let size = scene.model.points.0.iter().flat_map(|a| scene.model.points.0.iter().map(|b| long(sub(a.1, b.1)))).fold(1e-6, f64::max);
    println!("points, measured{}:", if !model.known.is_empty() { "" } else { ". Their scale is that of the first guess" });
    for (i, (name, old)) in model.points.0.iter().enumerate() {
        if model.known.contains(name) {
            continue;
        }
        let (new, times_seen) = (points[i], m.marks.iter().filter(|v| v.iter().any(|mark| mark.0 == i)).count());
        let far = long(sub(new, *old));
        let note = match times_seen { 0 => ", not marked", 1 => ", seen once", _ => "" };
        // Three figures of the whole thing's size are as many as marks can give.
        let fine = 10f64.powi(2 - size.log10().floor() as i32);
        println!("  \"{name}\": {}, moved {}, sure to {}{note}", json!(new.map(|v| (v * fine).round() / fine + 0.0)), brief(far), brief(doubt[i]));
    }
    again(model, &m);
    Ok(())
}

// ---------------------------------------------------------------- pictures of it

/// Drawn large and made smaller, for smooth edges.
fn drawn(scene: &Scene, camera: &Camera, width: usize, height: usize) -> Picture {
    draw::draw(scene, camera, width * 2, height * 2, [58, 62, 68, 255]).picture.sized(width, height)
}

fn check(path: &Path, out: &Path, view: &[usize], width: usize) -> Result<()> {
    let scene = load(path)?;
    let count = scene.model.views.len();
    if count == 0 {
        return Err("the model has no views to compare with".into());
    }
    if let Some(wrong) = view.iter().find(|v| **v == 0 || **v > count) {
        return Err(format!("there is no view {wrong}. There are {count}"));
    }
    let chosen: Vec<usize> = if view.is_empty() { (0..count).collect() } else { view.iter().map(|v| v - 1).collect() };
    let m = measured(&scene.model)?;
    let lens = m.as_ref().map(|m| m.found.cameras[0].lens).or(scene.model.lens).unwrap_or(LENS);
    let cameras: Vec<Camera> = scene.model.views.iter().enumerate().map(|(i, view)| {
        let marked = m.as_ref().and_then(|m| Some(m.found.cameras[m.views.iter().position(|v| *v == i)?]));
        marked.unwrap_or_else(|| scene.camera(view.turn.unwrap_or(0.0), view.tilt.unwrap_or(0.0), view.distance, view.look, lens))
    }).collect();
    let mut cells = vec![];
    for (i, mut real) in chosen.iter().copied().zip(pictures(&scene.model, &chosen, width & !1)?) {
        let camera = &cameras[i];
        let model = drawn(&scene, camera, real.width, real.height);
        let edges = draw::draw(&scene, camera, real.width, real.height, [0; 4]).part;
        draw::outline(&mut real, &edges);
        cells.push(Cell { label: format!("{} with the model's edges", title(&scene.model.views[i], i)), picture: real, other: false });
        cells.push(Cell { label: "the model".into(), picture: model, other: true });
    }
    picture::sheet(&cells, 2).save(out)?;
    println!("{}", out.display());
    if let Some(m) = &m {
        again(&scene.model, m);
    }
    Ok(())
}

fn build(path: &Path, out: &Path, picture: Option<&Path>) -> Result<()> {
    if out.extension().is_none_or(|e| e != "glb") {
        return Err("the name after --out ends in .glb".into());
    }
    let scene = load(path)?;
    if scene.placed.is_empty() {
        return Err("the model has no parts".into());
    }
    save(out, &glb::write(&scene, &side(&scene, 35.0, 18.0)))?;
    show(&scene, out, picture)
}

fn side(scene: &Scene, turn: f64, tilt: f64) -> Camera {
    scene.camera(turn, tilt, None, None, 30.0)
}
/// Say how large a model is, and draw it from four sides.
fn show(scene: &Scene, out: &Path, picture: Option<&Path>) -> Result<()> {
    let (low, high) = scene.bounds();
    let triangles: usize = scene.placed.iter().map(|p| scene.meshes[p.part].corners.len() / 3).sum();
    println!("{}: {:.2} wide, {:.2} high, {:.2} deep, from {:.2} up. {} pieces, {triangles} triangles", out.display(), high[0] - low[0], high[1] - low[1], high[2] - low[2], low[1], scene.placed.len());
    if let Some(picture) = picture {
        let cells: Vec<_> = [("front corner", 35.0, 18.0), ("front", 0.0, 5.0), ("its left side", 90.0, 5.0), ("back, from above", 215.0, 40.0)].into_iter()
            .map(|(label, turn, tilt)| Cell { label: label.into(), picture: drawn(scene, &side(scene, turn, tilt), 480, 360), other: false }).collect();
        picture::sheet(&cells, 2).save(picture)?;
        println!("{}", picture.display());
    }
    Ok(())
}

/// Read a model made elsewhere, say what it holds, and what would go wrong with it in a game.
fn look(bytes: &[u8], name: &Path, picture: Option<&Path>) -> Result<()> {
    let scene = read::read(bytes)?;
    show(&scene, name, picture)?;
    let mut names: Vec<&str> = scene.placed.iter().map(|p| p.name.as_str()).collect();
    names.dedup();
    let more = names.len().saturating_sub(24);
    println!("parts: {}{}", names[..names.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
    let mut wrong: Vec<&str> = vec![];
    for same in scene.placed.chunk_by(|a, b| a.name == b.name) {
        if read::inside_out(&same.iter().map(|p| &scene.meshes[p.part]).collect::<Vec<_>>()) && !wrong.contains(&same[0].name.as_str()) {
            wrong.push(&same[0].name);
        }
    }
    if !wrong.is_empty() {
        println!("inside out: {}. List the corners of their faces the other way round", wrong[..wrong.len().min(12)].join(", "));
    }
    let triangles: usize = scene.placed.iter().map(|p| scene.meshes[p.part].corners.len() / 3).sum();
    if triangles > 100_000 || bytes.len() > 10_000_000 {
        println!("this is heavy for a game ({:.1} MB). Use fewer steps in round shapes, and repeat small things in three.js", bytes.len() as f64 / 1e6);
    }
    Ok(())
}

fn made(script: &Path, out: &Path, picture: Option<&Path>, minutes: u64) -> Result<()> {
    if out.extension().is_none_or(|e| e != "glb") {
        return Err("the name after --out ends in .glb".into());
    }
    let bytes = script::run(script, minutes)?;
    // What was there before is kept if the new one is no good.
    read::read(&bytes)?;
    save(out, &bytes)?;
    look(&bytes, out, picture)
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Measure { model } => measure(&model),
        Command::Check { model, out, view, width } => check(&model, &out, &view, width as usize),
        Command::Build { model, out, picture } => build(&model, &out, picture.as_deref()),
        Command::Run { script, out, picture, minutes } => made(&script, &out, picture.as_deref(), minutes),
        Command::Look { model, picture } => look(&std::fs::read(&model).map_err(|e| format!("{}: {e}", model.display()))?, &model, picture.as_deref()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cameras and places are found again from marks that are a little wrong, one of them badly.
    #[test]
    fn a_thing_is_measured_from_marks() {
        let real: Vec<P> = vec![[-0.9, 0.3, 2.0], [0.9, 0.3, 2.0], [-0.9, 0.3, -2.0], [0.9, 0.3, -2.0], [-0.7, 1.5, 0.8], [0.7, 1.5, 0.8], [-0.7, 1.5, -1.6], [0.7, 1.5, -1.6], [0.0, 0.9, 2.1], [0.9, 0.9, 0.0]];
        let cameras: Vec<Camera> = [(0.3, 0.2), (1.2, 0.35), (2.6, 0.15), (4.2, 0.5), (5.5, 0.25)].iter()
            .map(|(turn, tilt)| Camera { turn: *turn, tilt: *tilt, lean: 0.03, far: 7f64.ln(), look: [0.1, 0.7, 0.0], lens: 38.0 }).collect();
        let mut noise = 7u64;
        let mut wrong = |most: f64| { noise = noise.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((noise >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0) * most };
        let mut marks: Vec<Vec<Mark>> = cameras.iter().map(|c| real.iter().enumerate().map(|(i, p)| { let s = Eye::new(c).see(*p); (i, [s[0] + wrong(0.003), s[1] + wrong(0.003)]) }).collect()).collect();
        marks[2][4].1[0] += 0.08;
        // The first guess is up to 12 cm out on a thing of 4 metres.
        let guess: Vec<P> = real.iter().map(|p| p.map(|v| v + wrong(0.12))).collect();
        let away = |all: &[P]| {
            // Only the shape counts: how far each pair of points is apart.
            let pairs: Vec<f64> = (0..all.len()).flat_map(|a| (0..a).map(move |b| (a, b))).map(|(a, b)| (long(sub(all[a], all[b])) - long(sub(real[a], real[b]))).abs()).collect();
            pairs.iter().sum::<f64>() / pairs.len() as f64
        };
        let first: Vec<Camera> = marks.iter().map(|m| find(m, &guess, 38.0).0).collect();
        for (c, truth) in first.iter().zip(&cameras) {
            assert!((c.turn - truth.turn).sin().abs() < 0.12 && (c.tilt - truth.tilt).abs() < 0.12, "{c:?} is not {truth:?}");
        }
        let Refined { points, doubt, .. } = refine(&guess, &[false; 10], &first, &marks, true);
        assert!(doubt.iter().all(|d| (0.005..0.4).contains(d)), "{doubt:?}");
        assert!(away(&points) < 0.03 && away(&points) < away(&guess) / 2.0, "{} from {}", away(&points), away(&guess));
    }
}
