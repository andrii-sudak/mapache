mod common;

use serde_json::json;

const OSM: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"/>
  <node id="2" version="1" lat="0.0" lon="0.001"/>
  <node id="3" version="1" lat="0.001" lon="0.0"/>
  <node id="4" version="1" lat="0.001" lon="0.001"/>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><tag k="highway" v="footway"/><tag k="footway" v="sidewalk"/><tag k="surface" v="asphalt"/></way>
  <way id="11" version="1"><nd ref="3"/><nd ref="4"/><tag k="highway" v="footway"/><tag k="footway" v="sidewalk"/></way>
</osm>
"#;

const PACK: &str = r#"{
  "format": "mapache-ontology/1", "id": "test-sidewalks", "name": "Test sidewalks", "version": "1", "licence": "CC0-1.0",
  "classes": [
    { "id": "sidewalk", "label": "Sidewalk", "geometry": ["line"], "match": ["highway=footway", "footway=sidewalk"],
      "properties": { "surface": { "need": "required", "values": ["asphalt", "concrete"] },
                      "kerb": { "need": "forbidden" } } }
  ]
}"#;

#[test]
fn install_enable_check_validate() {
    let dir = std::env::temp_dir().join(format!("mapache-onto-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, OSM).unwrap();
    let pack = dir.join("pack.json");
    std::fs::write(&pack, PACK).unwrap();
    let lines = [
        json!({ "id": 1, "action": "pack.install", "params": { "path": pack } }),
        json!({ "id": 2, "action": "pack.list" }),
        json!({ "id": 3, "action": "pack.enable", "params": { "id": "test-sidewalks", "on": true } }),
        json!({ "id": 4, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 5, "action": "ontology.check", "params": { "scope": "all" } }),
        json!({ "id": 6, "action": "edit.set_tags", "params": { "ids": ["w10"], "tags": { "kerb": "lowered" } } }),
        json!({ "id": 7, "action": "data.validate" }),
        json!({ "id": 8, "action": "ontology.classify", "params": { "ids": ["w10"] } }),
    ];
    let a = common::serve(&dir, &lines);
    assert_eq!(a.len(), lines.len(), "{a:?}");
    for x in &a {
        assert!(x.get("error").is_none(), "{x}");
    }
    assert_eq!(a[0]["ok"]["classes"], 1);
    assert_eq!(a[0]["ok"]["enabled"], false, "installed packs start off");
    let listed = a[1]["ok"]["packs"].as_array().unwrap();
    assert_eq!(
        listed.iter().map(|p| (p["id"].as_str().unwrap(), p["backup"] == true)).collect::<Vec<_>>(),
        [("id-tagging-schema", true), ("mapache", true), ("mapache-id", true), ("tag2link", true), ("test-sidewalks", false)]
    );

    let check = &a[4]["ok"];
    assert_eq!(check["classes"][0]["objects"], 2);
    assert_eq!(check["classes"][0]["fitting"], 1);
    assert_eq!(check["classes"][0]["keys"]["surface"], 1);
    assert_eq!(check["issues"][0]["code"], "onto_required");
    assert_eq!(check["issues"][0]["element"], "omission");
    assert_eq!(check["issues"][0]["ids"][0], "w11");

    let codes: Vec<&str> = a[6]["ok"].as_array().unwrap().iter().filter_map(|i| i["code"].as_str()).filter(|c| c.starts_with("onto_")).collect();
    assert_eq!(codes, ["onto_forbidden"], "{}", a[6]);
    assert_eq!(a[7]["ok"][0]["packs"][0]["best"][0]["chain"], "Sidewalk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn catalog_example() {
    let dir = std::env::temp_dir().join(format!("mapache-onto-cat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, OSM).unwrap();
    let lines = [
        json!({ "id": 1, "action": "pack.catalog" }),
        json!({ "id": 2, "action": "pack.install", "params": { "id": "example-pedestrian" } }),
        json!({ "id": 3, "action": "pack.enable", "params": { "id": "example-pedestrian", "on": true } }),
        json!({ "id": 4, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 5, "action": "ontology.check", "params": { "scope": "all" } }),
        json!({ "id": 6, "action": "pack.catalog" }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a {
        assert!(x.get("error").is_none(), "{x}");
    }
    assert_eq!(a[0]["ok"]["origin"], "bundled");
    assert!(a[0]["ok"]["entries"].as_array().unwrap().iter().any(|e| e["id"] == "example-pedestrian" && e["installed"].is_null()));
    assert_eq!(a[1]["ok"]["report"], json!([]), "the repository's ontologies are fully understood");
    let sidewalk = a[4]["ok"]["classes"].as_array().unwrap().iter().find(|c| c["class"] == "Sidewalk").cloned().unwrap();
    assert_eq!(sidewalk["objects"], 2);
    assert_eq!(sidewalk["fitting"], 1);
    assert!(a[5]["ok"]["entries"].as_array().unwrap().iter().any(|e| e["id"] == "example-pedestrian" && e["installed"] == "1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oswm_pack() {
    const DATA: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"><tag k="barrier" v="kerb"/><tag k="kerb" v="lowered"/></node>
  <node id="2" version="1" lat="0.0" lon="0.0001"/>
  <node id="3" version="1" lat="0.0" lon="0.0002"/>
  <node id="4" version="1" lat="0.001" lon="0.0"><tag k="barrier" v="kerb"/></node>
  <node id="5" version="1" lat="0.002" lon="0.0"/>
  <node id="6" version="1" lat="0.002" lon="0.001"/>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><nd ref="3"/><tag k="highway" v="footway"/><tag k="footway" v="crossing"/><tag k="crossing" v="zebra"/></way>
  <way id="11" version="1"><nd ref="3"/><nd ref="5"/><tag k="highway" v="footway"/><tag k="footway" v="sidewalk"/><tag k="surface" v="asphalt"/><tag k="name" v="Acera"/></way>
  <way id="12" version="1"><nd ref="5"/><nd ref="6"/><tag k="highway" v="steps"/></way>
</osm>
"#;
    let dir = std::env::temp_dir().join(format!("mapache-onto-oswm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, DATA).unwrap();
    let lines = [
        json!({ "id": 1, "action": "pack.install", "params": { "id": "oswm" } }),
        json!({ "id": 2, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 3, "action": "ontology.classify", "params": { "ids": ["w10", "w11", "w12", "n1"], "pack": "oswm" } }),
        json!({ "id": 4, "action": "ontology.export", "params": { "id": "oswm" } }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a {
        assert!(x.get("error").is_none(), "{x}");
    }
    assert_eq!(a[0]["ok"]["report"], json!([]), "fully understood with its mapping");
    assert_eq!(a[0]["ok"]["licence"], "MIT");
    let per = |i: usize| -> (String, Vec<String>) {
        let p = &a[2]["ok"][i]["packs"][0];
        let codes = p["findings"].as_array().unwrap().iter().map(|f| format!("{}:{}", f["code"].as_str().unwrap(), f["key"].as_str().unwrap_or(""))).collect();
        (p["best"][0]["chain"].as_str().unwrap_or("").to_string(), codes)
    };
    let (crossing, codes) = per(0);
    assert_eq!(crossing, "Crossing ⊂ Footway ⊂ Pathway");
    assert!(codes.is_empty(), "{:?}", a[2]);
    let (sidewalk, codes) = per(1);
    assert_eq!(sidewalk, "Sidewalk ⊂ Footway ⊂ Pathway");
    assert_eq!(codes, ["onto_suspicious:name"]);
    let (stairs, codes) = per(2);
    assert_eq!(stairs, "Stairway ⊂ Footway ⊂ Pathway");
    assert_eq!(codes, ["onto_expected:surface"], "not a sidewalk or crossing: the surface check is OSWM's own");
    let (kerb, codes) = per(3);
    assert_eq!(kerb, "Kerb access point ⊂ Utility point");
    assert!(codes.is_empty(), "on the crossing: {codes:?}");
    assert!(a[3]["ok"]["text"].as_str().unwrap().contains("mapache:nodesOf"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oswm_ratings() {
    const DATA: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"><tag k="barrier" v="kerb"/><tag k="kerb" v="raised"/></node>
  <node id="2" version="1" lat="0.0" lon="0.0001"/>
  <node id="3" version="1" lat="0.001" lon="0.0"/>
  <node id="4" version="1" lat="0.001" lon="0.0001"/>
  <way id="10" version="1"><nd ref="1"/><nd ref="2"/><tag k="highway" v="footway"/><tag k="footway" v="crossing"/></way>
  <way id="11" version="1"><nd ref="2"/><nd ref="3"/><tag k="highway" v="steps"/></way>
  <way id="12" version="1"><nd ref="3"/><nd ref="4"/><tag k="highway" v="footway"/><tag k="incline" v="-10%"/></way>
  <way id="13" version="1"><nd ref="4"/><nd ref="1"/><tag k="highway" v="footway"/><tag k="surface" v="asphalt"/></way>
</osm>
"#;
    let dir = std::env::temp_dir().join(format!("mapache-onto-rate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, DATA).unwrap();
    let lines = [
        json!({ "id": 1, "action": "pack.install", "params": { "id": "oswm" } }),
        json!({ "id": 2, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 3, "action": "ontology.classify", "params": { "ids": ["w10", "w11", "w12", "w13"], "pack": "oswm" } }),
        json!({ "id": 4, "action": "ontology.check", "params": { "packs": "oswm" } }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a {
        assert!(x.get("error").is_none(), "{x}");
    }
    let wheelchair = |i: usize| -> Option<(u64, bool)> {
        let ratings = a[2]["ok"][i]["packs"][0]["ratings"].as_array()?;
        let r = ratings.iter().find(|r| r["profile"] == "wheelchair")?;
        Some((r["level"].as_u64().unwrap(), r["impassable"].as_bool().unwrap()))
    };
    assert_eq!(wheelchair(0), Some((4, true)), "a raised kerb on the crossing");
    assert_eq!(wheelchair(1), Some((4, true)), "steps");
    assert_eq!(wheelchair(2), Some((3, false)), "-10%: a steep descent, walked either way");
    assert_eq!(wheelchair(3), None, "asphalt: no rule matched, nothing said");
    let w = a[3]["ok"]["ratings"].as_array().unwrap().iter().find(|r| r["profile"] == "wheelchair").cloned().unwrap();
    assert_eq!(w["impassable"], 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checks_off_until_turned_on() {
    const IMPLIES: &str = r#"{"format":"mapache-ontology/1","id":"imp","name":"Implied","classes":[
      {"id":"sidewalk","geometry":["line"],"match":["highway=footway","footway=sidewalk"]}],
      "rules":[{"implies":{"class":"sidewalk","tags":["foot=yes"]}}]}"#;
    let dir = std::env::temp_dir().join(format!("mapache-onto-quiet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (file, pack) = (dir.join("in.osm"), dir.join("pack.json"));
    std::fs::write(&file, OSM).unwrap();
    std::fs::write(&pack, IMPLIES).unwrap();
    let lines = [
        json!({ "id": 1, "action": "pack.install", "params": { "path": pack } }),
        json!({ "id": 2, "action": "pack.enable", "params": { "id": "imp", "on": true } }),
        json!({ "id": 3, "action": "file.open", "params": { "path": file } }),
        json!({ "id": 4, "action": "edit.set_tags", "params": { "ids": ["w10"], "tags": { "foot": "yes" } } }),
        json!({ "id": 5, "action": "data.validate" }),
        json!({ "id": 6, "action": "validator.set_enabled", "params": { "id": "onto_implied", "enabled": true } }),
        json!({ "id": 7, "action": "data.validate" }),
    ];
    let a = common::serve(&dir, &lines);
    for x in &a {
        assert!(x.get("error").is_none(), "{x}");
    }
    let implied = |i: usize| a[i]["ok"].as_array().unwrap().iter().any(|x| x["code"] == "onto_implied");
    assert!(!implied(4), "off by default");
    assert!(implied(6), "turned on: {}", a[6]);
    let _ = std::fs::remove_dir_all(&dir);
}
