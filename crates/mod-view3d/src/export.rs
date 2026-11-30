//! The 3D view's meshes written as files: glTF (binary, `.glb`) and OBJ
//! (with vertex colours), one object per layer, for 3D software and
//! viewers.
//!
//! Both are Y-up: metres east are X, up is Y, north is −Z. Things lying
//! flat are lifted a hair by their drawing order (the view draws them
//! without depth; a viewer with depth would make them flicker).


use mapache_editor::module::Mesh3d;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Gltf,
    Obj,
}

/// One layer's triangles, ready to write: positions (Y-up), one colour
/// (linear, 0–1) and one normal per vertex.
struct Part {
    name: String,
    pos: Vec<[f32; 3]>,
    color: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
}

use mapache_core::colour::linear;

/// The meshes by layer, in Y-up metres.
fn parts(meshes: &[Mesh3d]) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for m in meshes {
        let i = match out.iter().position(|p| p.name == m.layer) {
            Some(i) => i,
            None => {
                out.push(Part { name: m.layer.to_string(), pos: Vec::new(), color: Vec::new(), normal: Vec::new() });
                out.len() - 1
            }
        };
        let part = &mut out[i];
        let n = m.tris.len().max(1) as f32;
        for (k, t) in m.tris.iter().enumerate() {
            // Flat: up by order (2 cm a step) and, within it, by drawing order.
            let lift = if m.flat { 0.02 * (m.order as f32 + 1.0) + 0.015 * k as f32 / n } else { 0.0 };
            let p = t.p.map(|q| [q[0], q[2] + lift, -q[1]]);
            let Some(normal) = mapache_core::space::unit(mapache_core::space::normal(&p)) else { continue };
            // The corners' own normals where the mesh has them (smooth
            // ground), in Y-up too.
            let normals = m.normals.get(k).map_or([normal; 3], |ns| ns.map(|n| [n[0], n[2], -n[1]]));
            let color = t.color.map(linear);
            for (q, nn) in p.into_iter().zip(normals) {
                part.pos.push(q);
                part.color.push(color);
                part.normal.push(nn);
            }
        }
    }
    out.retain(|p| !p.pos.is_empty());
    out
}

/// Write the meshes; what was written (layers, triangles).
pub fn write(meshes: &[Mesh3d], path: &std::path::Path, format: Format) -> Result<Value, String> {
    let parts = parts(meshes);
    let bytes = match format {
        Format::Gltf => glb(&parts),
        Format::Obj => obj(&parts),
    };
    mapache_io::atomic::write_bytes(path, mapache_io::atomic::Keep::Durable, &bytes)?;
    let layers: Vec<Value> = parts.iter().map(|p| json!({ "layer": p.name, "triangles": p.pos.len() / 3 })).collect();
    Ok(json!({ "path": path, "layers": layers, "triangles": parts.iter().map(|p| p.pos.len() / 3).sum::<usize>(), "bytes": bytes.len() }))
}

fn obj(parts: &[Part]) -> Vec<u8> {
    let mut s = String::from("# Mapache 3D view (metres; Y up, -Z north; vertex colours)\n");
    let mut base = 1;
    for p in parts {
        s.push_str(&format!("o {}\n", p.name));
        for (q, c) in p.pos.iter().zip(&p.color) {
            // OBJ viewers read vertex colours as they are (sRGB).
            let g = |x: f32| if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
            s.push_str(&format!("v {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}\n", q[0], q[1], q[2], g(c[0]), g(c[1]), g(c[2])));
        }
        for k in (0..p.pos.len()).step_by(3) {
            s.push_str(&format!("f {} {} {}\n", base + k, base + k + 1, base + k + 2));
        }
        base += p.pos.len();
    }
    s.into_bytes()
}

/// A binary glTF: a node and a mesh per layer, unindexed triangles with
/// normals and colours, one material taking the vertices' colours.
fn glb(parts: &[Part]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let mut attr = |data: &[[f32; 3]], bin: &mut Vec<u8>, minmax: bool| {
            let offset = bin.len();
            for v in data {
                for x in v {
                    bin.extend_from_slice(&x.to_le_bytes());
                }
            }
            views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": data.len() * 12, "target": 34962 }));
            let mut a = json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": data.len(), "type": "VEC3" });
            if minmax {
                let lo = (0..3).map(|k| data.iter().map(|v| v[k]).fold(f32::MAX, f32::min)).collect::<Vec<_>>();
                let hi = (0..3).map(|k| data.iter().map(|v| v[k]).fold(f32::MIN, f32::max)).collect::<Vec<_>>();
                a["min"] = json!(lo);
                a["max"] = json!(hi);
            }
            accessors.push(a);
            accessors.len() - 1
        };
        let pos = attr(&p.pos, &mut bin, true);
        let normal = attr(&p.normal, &mut bin, false);
        let color = attr(&p.color, &mut bin, false);
        meshes.push(json!({ "name": p.name, "primitives": [{ "attributes": { "POSITION": pos, "NORMAL": normal, "COLOR_0": color }, "material": 0, "mode": 4 }] }));
        nodes.push(json!({ "name": p.name, "mesh": i }));
    }
    let doc = json!({
        "asset": { "version": "2.0", "generator": "Mapache" },
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{ "name": "vertex colours", "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0 }, "doubleSided": true }],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    let mut json = doc.to_string().into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

/// The JSON of a binary glTF (to read one back).
pub fn glb_json(bytes: &[u8]) -> Option<Value> {
    if bytes.get(0..4)? != b"glTF" {
        return None;
    }
    let len = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    serde_json::from_slice(bytes.get(20..20 + len)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{Prim, WayIdx};
    use mapache_editor::module::{Face3d, Tri3d};

    fn meshes() -> Vec<Mesh3d> {
        let tri = |z: f32| Tri3d { p: [[0.0, 0.0, z], [10.0, 0.0, z], [0.0, 10.0, z]], color: [255, 0, 0], prim: Prim::Way(WayIdx(1)), face: Face3d::Wall, under: false, guessed: false };
        vec![Mesh3d { layer: "roads", flat: true, order: 2, tris: vec![tri(0.0)], ..Default::default() }, Mesh3d { layer: "buildings", tris: vec![tri(10.0), tri(12.0)], ..Default::default() }]
    }

    #[test]
    fn a_glb_reads_back_with_a_node_per_layer() {
        let bytes = glb(&parts(&meshes()));
        assert_eq!(&bytes[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize, bytes.len());
        let j = glb_json(&bytes).unwrap();
        assert_eq!(j["nodes"].as_array().unwrap().len(), 2);
        let pos = &j["accessors"][j["meshes"][1]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
        assert_eq!(pos["count"], 6);
        // Y up: the buildings' triangles at 10 and 12 m.
        assert_eq!(pos["min"][1], 10.0);
        assert_eq!(pos["max"][1], 12.0);
        // North is -Z.
        assert_eq!(pos["min"][2], -10.0);
    }

    #[test]
    fn an_obj_has_a_vertex_per_corner_and_coloured_vertices() {
        let text = String::from_utf8(obj(&parts(&meshes()))).unwrap();
        assert_eq!(text.lines().filter(|l| l.starts_with("v ")).count(), 9);
        assert_eq!(text.lines().filter(|l| l.starts_with("f ")).count(), 3);
        assert!(text.contains("o roads") && text.contains("o buildings"));
        assert!(text.lines().any(|l| l.starts_with("v ") && l.ends_with("1.000 0.000 0.000")));
    }
}
