//! Reads a .glb file that Godot, Blender or another program wrote.
use super::space::{Frame, P, cross, dot, sub, unit};
use super::{Material, Placed, Scene, shape::Mesh};
use crate::Result;
use serde_json::Value;
use std::collections::HashMap;

pub fn read(bytes: &[u8]) -> Result<Scene> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let length = word(12).filter(|_| bytes.starts_with(b"glTF")).ok_or("this is not a .glb file")?;
    let head: Value = bytes.get(20..20 + length).and_then(|t| serde_json::from_slice(t).ok()).ok_or("the .glb file is damaged")?;
    if let Some(needed) = head["extensionsRequired"].as_array().into_iter().flatten().find_map(Value::as_str).filter(|n| n.contains("draco") || n.contains("meshopt")) {
        return Err(format!("the .glb file is packed with {needed}, which three.js reads only with extra code. Save it without"));
    }
    let file = File { head: &head, data: bytes.get(28 + length..).unwrap_or_default() };
    let mut scene = Scene::default();
    let mut looks = vec![];
    for m in head["materials"].as_array().into_iter().flatten() {
        looks.push(look(m));
    }
    // Each mesh becomes one part for each of its materials.
    let mut parts: Vec<Vec<usize>> = vec![];
    for mesh in head["meshes"].as_array().into_iter().flatten() {
        let mut own = vec![];
        for piece in mesh["primitives"].as_array().into_iter().flatten().filter(|p| p["mode"].as_u64().unwrap_or(4) == 4) {
            own.push(scene.meshes.len());
            scene.meshes.push(file.mesh(piece)?);
            scene.looks.push(piece["material"].as_u64().and_then(|i| looks.get(i as usize)).cloned().unwrap_or_else(|| look(&Value::Null)));
        }
        parts.push(own);
    }
    let roots = head["scenes"][head["scene"].as_u64().unwrap_or(0) as usize]["nodes"].as_array().cloned().unwrap_or_default();
    let mut waiting: Vec<(usize, Frame, usize)> = roots.iter().rev().filter_map(|n| Some((n.as_u64()? as usize, Frame::HOME, 0))).collect();
    while let Some((i, outer, deep)) = waiting.pop() {
        let node = &head["nodes"][i];
        let local = frame(node);
        let world = outer.then(&local);
        for part in node["mesh"].as_u64().and_then(|m| parts.get(m as usize)).into_iter().flatten() {
            scene.placed.push(Placed { part: *part, name: node["name"].as_str().unwrap_or_default().to_string(), on: None, local, world });
        }
        if deep > 100 || scene.placed.len() > 100_000 {
            return Err("the .glb file holds too many pieces".into());
        }
        waiting.extend(node["children"].as_array().into_iter().flatten().rev().filter_map(|n| Some((n.as_u64()? as usize, world, deep + 1))));
    }
    if scene.placed.is_empty() {
        return Err("the .glb file holds nothing to see. Were its parts added to the model before it was saved?".into());
    }
    Ok(scene)
}

struct File<'a> {
    head: &'a Value,
    data: &'a [u8],
}
impl File<'_> {
    /// The numbers of one list, in rows.
    fn rows(&self, which: &Value) -> Option<Vec<Vec<f64>>> {
        let list = &self.head["accessors"][which.as_u64()? as usize];
        let view = &self.head["bufferViews"][list["bufferView"].as_u64()? as usize];
        let wide = match list["type"].as_str()? { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, _ => return None };
        let kind = list["componentType"].as_u64()?;
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return None };
        let start = (view["byteOffset"].as_u64().unwrap_or(0) + list["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let step = view["byteStride"].as_u64().map_or(wide * size, |s| s as usize);
        (0..list["count"].as_u64()? as usize).map(|row| (0..wide).map(|k| {
            let at = start.checked_add(row.checked_mul(step)?)? + k * size;
            let b = self.data.get(at..at + size)?;
            Some(match kind {
                5120 => b[0] as i8 as f64,
                5121 => b[0] as f64,
                5122 => i16::from_le_bytes([b[0], b[1]]) as f64,
                5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            })
        }).collect()).collect()
    }
    fn mesh(&self, piece: &Value) -> Result<Mesh> {
        let damaged = "the .glb file has a damaged mesh";
        let points = |name: &str| self.rows(&piece["attributes"][name]).filter(|r| r.first().is_none_or(|p| p.len() == 3)).map(|rows| rows.iter().map(|r| [r[0], r[1], r[2]]).collect::<Vec<P>>());
        let places = points("POSITION").ok_or(damaged)?;
        let order: Vec<usize> = if piece["indices"].is_null() { (0..places.len()).collect() } else { self.rows(&piece["indices"]).ok_or(damaged)?.iter().map(|r| r[0] as usize).collect() };
        if !order.len().is_multiple_of(3) || order.iter().any(|i| *i >= places.len()) {
            return Err(damaged.into());
        }
        let mut mesh = Mesh { corners: order.iter().map(|i| places[*i]).collect(), normals: vec![] };
        mesh.normals = match points("NORMAL").filter(|n| n.len() == places.len()) {
            Some(normals) => order.iter().map(|i| normals[*i]).collect(),
            None => mesh.corners.chunks(3).flat_map(|t| [unit(cross(sub(t[1], t[0]), sub(t[2], t[0]))); 3]).collect(),
        };
        Ok(mesh)
    }
}

/// Where a node stands in its parent. Its size is part of the three directions.
fn frame(node: &Value) -> Frame {
    let list = |name: &str| node[name].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect::<Vec<_>>());
    if let Some(m) = list("matrix").filter(|m| m.len() == 16) {
        return Frame { x: [m[0], m[1], m[2]], y: [m[4], m[5], m[6]], z: [m[8], m[9], m[10]], at: [m[12], m[13], m[14]] };
    }
    let three = |name: &str, or: f64| list(name).filter(|v| v.len() == 3).map_or([or; 3], |v| [v[0], v[1], v[2]]);
    let q = list("rotation").filter(|v| v.len() == 4).unwrap_or(vec![0.0, 0.0, 0.0, 1.0]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let s = three("scale", 1.0);
    Frame {
        x: [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)].map(|v| v * s[0]),
        y: [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)].map(|v| v * s[1]),
        z: [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)].map(|v| v * s[2]),
        at: three("translation", 0.0),
    }
}

fn look(m: &Value) -> Material {
    let base = &m["pbrMetallicRoughness"];
    let part = |i: usize| base["baseColorFactor"][i].as_f64().unwrap_or(1.0);
    let shown = |v: f64| { let v = v.clamp(0.0, 1.0); ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8 };
    Material {
        rgb: [shown(part(0)), shown(part(1)), shown(part(2))],
        metal: base["metallicFactor"].as_f64().unwrap_or(1.0),
        rough: base["roughnessFactor"].as_f64().unwrap_or(1.0),
        solid: if m["alphaMode"] == "BLEND" { part(3) } else { 1.0 },
        glow: (0..3).filter_map(|i| m["emissiveFactor"][i].as_f64()).fold(0.0, f64::max),
        ..Material::default()
    }
}

/// Whether a closed shape has its faces turned inwards. three.js would show its far side.
pub fn inside_out(meshes: &[&Mesh]) -> bool {
    let corners: Vec<P> = meshes.iter().flat_map(|m| m.corners.iter().copied()).collect();
    let spot = |p: &P| p.map(|v| (v * 1e4).round() as i64);
    let mut edges: HashMap<_, i32> = HashMap::new();
    for t in corners.chunks(3) {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (spot(&t[a]), spot(&t[b]));
            if a != b {
                *edges.entry(if a < b { (a, b) } else { (b, a) }).or_default() += if a < b { 1 } else { -1 };
            }
        }
    }
    let volume: f64 = corners.chunks(3).map(|t| dot(t[0], cross(t[1], t[2]))).sum();
    edges.values().all(|n| *n == 0) && volume < -1e-9
}
