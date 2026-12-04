//! The analysis module through the CLI: the catalog's Mapping basics as
//! profiles, an area measured, and the objects lacking a key listed.

mod common;


use serde_json::{json, Value};

const OSM: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" timestamp="2020-01-01T00:00:00Z" user="a" uid="1" lat="0.0" lon="0.0"><tag k="shop" v="bakery"/><tag k="name" v="Pan"/><tag k="opening_hours" v="Mo-Sa 08:00-14:00"/></node>
  <node id="2" version="1" timestamp="2020-01-01T00:00:00Z" user="b" uid="2" lat="0.0" lon="0.001"><tag k="shop" v="bakery"/></node>
  <node id="3" version="1" lat="0.001" lon="0.0"/>
  <node id="4" version="1" lat="0.001" lon="0.001"/>
  <node id="5" version="1" lat="0.002" lon="0.0"/>
  <node id="6" version="1" lat="0.002" lon="0.001"/>
  <way id="10" version="1"><nd ref="3"/><nd ref="4"/><tag k="highway" v="residential"/></way>
  <way id="11" version="1"><nd ref="5"/><nd ref="6"/></way>
</osm>
"#;

#[test]
fn summary_and_missing() {
    let dir = std::env::temp_dir().join(format!("mapache-analysis-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, OSM).unwrap();
    let lines = [
        json!({ "id": 1, "action": "ontology.install", "params": { "id": "analysis-basics" } }),
        json!({ "id": 2, "action": "ontology.enable", "params": { "id": "analysis-basics", "on": true } }),
        json!({ "id": 3, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 4, "action": "analysis.summary" }),
        json!({ "id": 5, "action": "analysis.missing", "params": { "pack": "analysis-basics", "class": "shop", "key": "opening_hours" } }),
        json!({ "id": 6, "action": "analysis.summary", "params": { "area": [-0.0005, -0.0005, 0.0005, 0.0015], "issues": false } }),
        json!({ "id": 7, "action": "analysis.grid", "params": { "measure": "incomplete", "zoom": 17 } }),
        json!({ "id": 8, "action": "analysis.grid", "params": { "measure": "colour" } }),
        json!({ "id": 9, "action": "analysis.export", "params": { "path": dir.join("grid.geojson"), "measure": "objects", "zoom": 15 } }),
        json!({ "id": 10, "action": "analysis.export", "params": { "path": dir.join("keys.csv") } }),
        json!({ "id": 11, "action": "analysis.export", "params": { "path": dir.join("all.json"), "measure": "untagged" } }),
        json!({ "id": 12, "action": "ontology.get", "params": { "id": "analysis-basics" } }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a[..7] {
        assert!(x.get("error").is_none(), "{x}");
    }
    let s = &a[3]["ok"];
    assert_eq!(s["objects"], 4, "two shops and two ways; untagged nodes of ways don't count");
    assert_eq!(s["untagged"], 1);
    assert!(s["issues"].as_array().unwrap().iter().any(|i| i["code"] == "untagged_way"), "{s}");
    assert_eq!(s["editors"], 2);
    let shop = s["profiles"].as_array().unwrap().iter().find(|p| p["class"] == "shop").cloned().unwrap();
    assert_eq!((shop["objects"].as_u64(), shop["complete"].as_u64()), (Some(2), Some(1)));
    assert_eq!(shop["completeness"], 0.5);
    let street = s["profiles"].as_array().unwrap().iter().find(|p| p["class"] == "street").cloned().unwrap();
    assert_eq!(street["complete"], 0, "no name");
    // The packs' conformance with it, their findings on data nobody
    // edited counted as issues.
    let c = s["conformance"]["classes"].as_array().unwrap().iter().find(|p| p["class"] == "shop").cloned().unwrap();
    assert_eq!((c["objects"].as_u64(), c["fitting"].as_u64()), (Some(2), Some(2)), "expected keys are information: both fit");
    assert!(s["issues"].as_array().unwrap().iter().any(|i| i["code"] == "onto_expected"), "{s}");
    assert_eq!(a[4]["ok"]["ids"], json!(["n2"]));
    // A box around the shops only.
    assert_eq!(a[5]["ok"]["objects"], 2);
    assert_eq!(a[5]["ok"]["issues"], json!([]), "issues left out");
    // The grid: the shops and the street share a z17 tile; incomplete keys
    // per cell (shops: 1 of 4 missing; the street: its name).
    let cells = a[6]["ok"]["cells"].as_array().unwrap();
    assert!(!cells.is_empty() && cells.iter().all(|c| c["tile"].as_str().unwrap().starts_with("17/")), "{}", a[6]);
    let total: u64 = cells.iter().map(|c| c["behind"].as_u64().unwrap()).sum();
    assert_eq!(total, 2, "the bakery without hours and the street without a name");
    assert!(a[7].get("error").is_some(), "an unknown measure is refused");
    for x in &a[8..] {
        assert!(x.get("error").is_none(), "{x}");
    }
    // The pack as Mapache reads it.
    assert!(a[11]["ok"]["classes"].as_array().is_some_and(|c| !c.is_empty()), "{}", a[11]);
    let geo: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("grid.geojson")).unwrap()).unwrap();
    assert_eq!(geo["type"], "FeatureCollection");
    assert_eq!(geo["features"][0]["geometry"]["type"], "Polygon");
    // The data sits on 0°, 0°, a corner of tiles: count over every cell.
    let n: u64 = geo["features"].as_array().unwrap().iter().map(|f| f["properties"]["objects"].as_u64().unwrap()).sum();
    assert_eq!(n, 4, "every object in some cell, once");
    let csv = std::fs::read_to_string(dir.join("keys.csv")).unwrap();
    assert!(csv.starts_with("pack,class,label,objects,complete,completeness,key,counts,have,missing\n"));
    assert!(csv.contains("analysis-basics,shop,Shop,2,1,0.500,opening_hours,true,1,1"), "{csv}");
    assert!(csv.contains("\"website|contact:website\"") || csv.contains("website|contact:website"));
    let all: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("all.json")).unwrap()).unwrap();
    assert_eq!(all["objects"], 4);
    let behind: u64 = all["grid"]["cells"].as_array().unwrap().iter().map(|c| c["behind"].as_u64().unwrap()).sum();
    assert_eq!(behind, 1, "the untagged way");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A residential area with nothing in it, a named street with one
/// building without an address, and a reference layer of two buildings,
/// one of them mapped.
const GAPS: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"/>
  <node id="2" version="1" lat="0.0" lon="0.002"/>
  <node id="3" version="1" lat="0.002" lon="0.002"/>
  <node id="4" version="1" lat="0.002" lon="0.0"/>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="4"/><nd ref="1"/><tag k="landuse" v="residential"/></way>
  <node id="5" version="1" lat="0.01" lon="0.0"/>
  <node id="6" version="1" lat="0.01" lon="0.002"/>
  <way id="11" version="1"><nd ref="5"/><nd ref="6"/><tag k="highway" v="residential"/><tag k="name" v="Calle Mayor"/></way>
  <node id="7" version="1" lat="0.0101" lon="0.0005"/>
  <node id="8" version="1" lat="0.0101" lon="0.0006"/>
  <node id="9" version="1" lat="0.0102" lon="0.0006"/>
  <node id="20" version="1" lat="0.0102" lon="0.0005"/>
  <way id="12" version="1"><nd ref="7"/><nd ref="8"/><nd ref="9"/><nd ref="20"/><nd ref="7"/><tag k="building" v="house"/></way>
</osm>
"#;

#[test]
fn coverage_gaps() {
    let dir = std::env::temp_dir().join(format!("mapache-analysis-gaps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, GAPS).unwrap();
    let reference = dir.join("buildings.geojson");
    let square = |lat: f64, lon: f64| json!({ "type": "Feature", "properties": {}, "geometry": { "type": "Polygon", "coordinates": [[[lon, lat], [lon + 0.0001, lat], [lon + 0.0001, lat + 0.0001], [lon, lat + 0.0001], [lon, lat]]] } });
    std::fs::write(&reference, json!({ "type": "FeatureCollection", "features": [square(0.0101, 0.0005), square(0.0101, 0.0015)] }).to_string()).unwrap();
    let lines = [
        json!({ "id": 1, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 2, "action": "reference.open", "params": { "path": reference } }),
        json!({ "id": 3, "action": "analysis.coverage", "params": { "heuristic": "empty_residential" } }),
        json!({ "id": 4, "action": "analysis.coverage", "params": { "heuristic": "buildings_without_address" } }),
        json!({ "id": 5, "action": "analysis.coverage", "params": { "heuristic": "streets_without_addresses" } }),
        json!({ "id": 6, "action": "analysis.coverage", "params": { "heuristic": "reference", "layer": 0, "query": "building" } }),
        json!({ "id": 7, "action": "analysis.coverage", "params": { "heuristic": "reference", "layer": 3, "query": "building" } }),
        json!({ "id": 8, "action": "analysis.coverage", "params": { "heuristic": "guess" } }),
        json!({ "id": 9, "action": "analysis.grid", "params": { "measure": "editors" } }),
        // Inside the residential area: nothing; inside a street: refused.
        json!({ "id": 10, "action": "analysis.coverage", "params": { "heuristic": "buildings_without_address", "area": { "inside": "w10" } } }),
        json!({ "id": 11, "action": "analysis.summary", "params": { "area": { "inside": "w11" }, "issues": false } }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a[..6] {
        assert!(x.get("error").is_none(), "{x}");
    }
    assert_eq!(a[2]["ok"]["places"][0]["ids"], json!(["w10"]), "{}", a[2]);
    assert_eq!(a[3]["ok"]["places"][0]["ids"], json!(["w12"]), "{}", a[3]);
    assert_eq!(a[4]["ok"]["places"][0]["ids"], json!(["w11"]), "{}", a[4]);
    // The second footprint has no building at it.
    assert_eq!(a[5]["ok"]["count"], 1, "{}", a[5]);
    assert_eq!(a[5]["ok"]["places"][0]["feature"], json!({ "layer": 0, "feature": 1 }));
    assert_eq!(a[5]["ok"]["places"][0]["ids"], json!([]));
    assert!(a[6].get("error").is_some(), "no such layer");
    assert!(a[7].get("error").is_some(), "unknown heuristic");
    // No editors recorded in the file: no cell.
    assert!(a[8].get("error").is_none(), "{}", a[8]);
    assert_eq!(a[9]["ok"]["count"], 0, "{}", a[9]);
    assert!(a[10]["error"].as_str().is_some_and(|e| e.contains("not an area")), "{}", a[10]);
}
