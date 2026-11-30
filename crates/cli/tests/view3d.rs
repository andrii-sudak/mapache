//! The 3D view's export through the CLI: an area written as glTF and OBJ,
//! read back (layers, triangles, bounds), with no window.

mod common;


use serde_json::json;

/// A 10 m tall building, a street beside it, a tree.
const OSM: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"/>
  <node id="2" version="1" lat="0.0" lon="0.0002"/>
  <node id="3" version="1" lat="0.0002" lon="0.0002"/>
  <node id="4" version="1" lat="0.0002" lon="0.0"/>
  <node id="5" version="1" lat="-0.0002" lon="-0.0005"/>
  <node id="6" version="1" lat="-0.0002" lon="0.0005"/>
  <node id="7" version="1" lat="0.0005" lon="0.0005"><tag k="natural" v="tree"/><tag k="height" v="12"/></node>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="4"/><nd ref="1"/><tag k="building" v="yes"/><tag k="height" v="10"/></way>
  <way id="11" version="1"><nd ref="5"/><nd ref="6"/><tag k="highway" v="residential"/></way>
</osm>
"#;

#[test]
fn export_gltf_and_obj() {
    let dir = std::env::temp_dir().join(format!("mapache-view3d-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, OSM).unwrap();
    let (glb, obj) = (dir.join("area.glb"), dir.join("area.obj"));
    let lines = [
        json!({ "id": 1, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 2, "action": "view3d.export", "params": { "path": glb, "at": [0.0001, 0.0001], "reach": 200 } }),
        json!({ "id": 3, "action": "view3d.export", "params": { "path": obj, "layers": ["roads"] } }),
        json!({ "id": 4, "action": "view3d.export", "params": { "path": dir.join("x.stl"), "format": "stl" } }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a[..3] {
        assert!(x.get("error").is_none(), "{x}");
    }
    assert!(a[3]["error"].as_str().unwrap().contains("stl"));
    // The glTF: the buildings (from the buildings module), roads and trees.
    let bytes = std::fs::read(&glb).unwrap();
    assert_eq!(&bytes[0..4], b"glTF");
    let j = mapache_mod_view3d::export::glb_json(&bytes).unwrap();
    let names: Vec<&str> = j["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    for l in ["roads", "buildings", "trees"] {
        assert!(names.contains(&l), "{names:?}");
    }
    let mesh = |name: &str| {
        let i = names.iter().position(|n| *n == name).unwrap();
        let acc = j["meshes"][i]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize;
        j["accessors"][acc].clone()
    };
    // Y up: the building reaches 10 m, the tree 12 m.
    assert!((mesh("buildings")["max"][1].as_f64().unwrap() - 10.0).abs() < 1e-3);
    assert!((mesh("trees")["max"][1].as_f64().unwrap() - 12.0).abs() < 1e-3);
    assert_eq!(a[1]["ok"]["reach"], 200.0);
    // The OBJ: only the roads.
    let text = std::fs::read_to_string(&obj).unwrap();
    assert!(text.contains("o roads") && !text.contains("o buildings"));
    assert_eq!(text.lines().filter(|l| l.starts_with("f ")).count() * 3, text.lines().filter(|l| l.starts_with("v ")).count());
    assert_eq!(a[2]["ok"]["triangles"].as_u64().unwrap() as usize, text.lines().filter(|l| l.starts_with("f ")).count());
}

/// With downloaded elevation (Terrain Tiles, and Spain's IGN MDT): the
/// ground's surface comes too, and the building sits on it.
#[test]
#[ignore = "downloads elevation"]
fn live_export_on_terrain() {
    // A building on the slope west of Madrid's Segovia viaduct.
    let osm = r#"<osm version="0.6">
  <node id="1" version="1" lat="40.4125" lon="-3.7150"/>
  <node id="2" version="1" lat="40.4125" lon="-3.7148"/>
  <node id="3" version="1" lat="40.4127" lon="-3.7148"/>
  <node id="4" version="1" lat="40.4127" lon="-3.7150"/>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="4"/><nd ref="1"/><tag k="building" v="yes"/><tag k="height" v="10"/></way>
</osm>"#;
    let dir = std::env::temp_dir().join(format!("mapache-view3d-terrain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, osm).unwrap();
    let lines = [
        json!({ "id": 1, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 2, "action": "view3d.export", "params": { "path": dir.join("tiles.glb"), "reach": 300, "terrain": true } }),
        json!({ "id": 3, "action": "view3d.export", "params": { "path": dir.join("ign.glb"), "reach": 300, "terrain": "ign" } }),
    ];
    let a = common::serve(&dir, &lines);
    for (x, source) in a[1..].iter().zip(["tiles", "ign"]) {
        assert_eq!(x["ok"]["terrain"], source, "{x}");
        let j = mapache_mod_view3d::export::glb_json(&std::fs::read(x["ok"]["path"].as_str().unwrap()).unwrap()).unwrap();
        let names: Vec<&str> = j["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"terrain") && names.contains(&"buildings"), "{names:?}");
        let mesh = |name: &str| {
            let i = names.iter().position(|n| *n == name).unwrap();
            j["accessors"][j["meshes"][i]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize].clone()
        };
        // The ground rises and falls over 600 m here; the building stands 10 m on it.
        let (lo, hi) = (mesh("terrain")["min"][1].as_f64().unwrap(), mesh("terrain")["max"][1].as_f64().unwrap());
        assert!(hi - lo > 10.0, "{lo}..{hi}");
        let b = mesh("buildings");
        let (b0, b1) = (b["min"][1].as_f64().unwrap(), b["max"][1].as_f64().unwrap());
        assert!((b1 - b0 - 10.0).abs() < 1.0 && b0 > lo && b0 < hi, "{b0}..{b1} on {lo}..{hi}");
    }
}
