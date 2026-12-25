//! Writes a model as one GLB file, which browsers, games and 3D programs read.
use super::Scene;
use super::space::Camera;
use serde_json::{Value, json};
use std::collections::HashMap;

pub fn write(scene: &Scene, camera: &Camera) -> Vec<u8> {
    let (mut bytes, mut views, mut numbers, mut meshes) = (vec![], vec![], vec![], vec![]);
    for (mesh, part) in scene.meshes.iter().zip(&scene.model.parts) {
        // Corners that are the same are kept once.
        let (mut places, mut corners, mut order) = (HashMap::new(), vec![], vec![]);
        for (p, n) in mesh.corners.iter().zip(&mesh.normals) {
            let both = [*p, *n].map(|v| v.map(|k| k as f32));
            let next = corners.len() as u32;
            order.push(*places.entry(both.map(|v| v.map(f32::to_bits))).or_insert_with(|| { corners.push(both); next }));
        }
        let first = numbers.len();
        for k in 0..2 {
            let start = bytes.len();
            corners.iter().for_each(|c| c[k].iter().for_each(|v| bytes.extend(v.to_le_bytes())));
            let edge = |pick: fn(f32, f32) -> f32| [0, 1, 2].map(|a| corners.iter().map(|c| c[k][a]).reduce(pick).unwrap_or(0.0));
            views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": bytes.len() - start, "target": 34962 }));
            numbers.push(json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": corners.len(), "type": "VEC3", "min": edge(f32::min), "max": edge(f32::max) }));
        }
        let start = bytes.len();
        order.iter().for_each(|i| bytes.extend(i.to_le_bytes()));
        views.push(json!({ "buffer": 0, "byteOffset": start, "byteLength": bytes.len() - start, "target": 34963 }));
        numbers.push(json!({ "bufferView": views.len() - 1, "componentType": 5125, "count": order.len(), "type": "SCALAR" }));
        let material = scene.model.materials.place(&part.material).unwrap_or(0);
        meshes.push(json!({ "name": part.id, "primitives": [{ "attributes": { "POSITION": first, "NORMAL": first + 1 }, "indices": first + 2, "material": material }] }));
    }

    let matrix = |f: &super::space::Frame| -> Vec<f64> { [(f.x, 0.0), (f.y, 0.0), (f.z, 0.0), (f.at, 1.0)].iter().flat_map(|(p, last)| [p[0], p[1], p[2], *last]).collect() };
    let mut nodes: Vec<Value> = scene.placed.iter().map(|p| json!({ "name": p.name, "mesh": p.part, "matrix": matrix(&p.local) })).collect();
    for (i, placed) in scene.placed.iter().enumerate() {
        if let Some(parent) = placed.on {
            match nodes[parent]["children"].as_array_mut() {
                Some(children) => children.push(json!(i)),
                None => nodes[parent]["children"] = json!([i]),
            }
        }
    }
    let mut roots: Vec<usize> = (0..scene.placed.len()).filter(|i| scene.placed[*i].on.is_none()).collect();
    roots.push(nodes.len());
    nodes.push(json!({ "name": "camera", "camera": 0, "matrix": matrix(&camera.frame()) }));

    let linear = |c: u8| { let v = c as f64 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let materials: Vec<Value> = scene.model.materials.0.iter().map(|(name, m)| {
        let c = m.rgb.map(linear);
        let mut made = json!({ "name": name, "pbrMetallicRoughness": { "baseColorFactor": [c[0], c[1], c[2], m.solid], "metallicFactor": m.metal, "roughnessFactor": m.rough } });
        if m.solid < 1.0 { made["alphaMode"] = "BLEND".into(); }
        if m.glow > 0.0 { made["emissiveFactor"] = json!(c.map(|v| (v * m.glow).min(1.0))); }
        made
    }).collect();
    let far = camera.far.exp();
    let head = json!({
        "asset": { "version": "2.0", "generator": "eon" }, "scene": 0, "scenes": [{ "nodes": roots }], "nodes": nodes, "meshes": meshes, "materials": materials,
        "cameras": [{ "type": "perspective", "perspective": { "yfov": camera.lens.to_radians(), "znear": far / 100.0, "zfar": far * 20.0 } }],
        "accessors": numbers, "bufferViews": views, "buffers": [{ "byteLength": bytes.len() }],
    });
    let mut text = head.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut file = b"glTF".to_vec();
    let word = |file: &mut Vec<u8>, n: usize| file.extend((n as u32).to_le_bytes());
    word(&mut file, 2);
    word(&mut file, 28 + text.len() + bytes.len());
    word(&mut file, text.len());
    file.extend(b"JSON");
    file.extend(text);
    word(&mut file, bytes.len());
    file.extend(b"BIN\0");
    file.extend(bytes);
    file
}
