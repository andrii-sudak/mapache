//! An upload part whose fate isn't known blocks uploads to its server
//! until `osm.upload_check` clears it; agents can't clear it.

mod common;

use serde_json::{json, Value};

fn serve(dir: &std::path::Path, args: &[&str], lines: &[Value]) -> Vec<Value> {
    common::run(dir, &[&["serve"], args].concat(), &[("MAPACHE_OSM_TOKEN", "T")], lines).1
}

#[test]
fn an_unsure_upload_blocks_until_checked() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-unsure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dev = "https://master.apis.dev.openstreetmap.org";
    std::fs::write(dir.join("upload-unsure.json"), json!([{ "server": dev, "changeset": 42, "sent": "<osmChange/>", "known": [] }]).to_string()).unwrap();
    let edit = [json!({ "action": "file.new" }), json!({ "action": "draw.node", "params": { "lat": 0.0, "lon": 0.0, "tags": { "amenity": "bench" } } })];
    let upload = json!({ "action": "osm.upload", "params": { "comment": "Added a bench" } });
    // An agent can't clear it.
    let a = serve(&dir, &["--allow", "files,network"], &[json!({ "action": "osm.upload_check", "params": { "discard": true } })]);
    assert!(a[0]["error"].as_str().unwrap().contains("only the user"), "{}", a[0]);
    let mut lines = edit.to_vec();
    lines.extend([upload.clone(), json!({ "action": "osm.upload_check", "params": { "discard": true } }), upload]);
    let a = serve(&dir, &[], &lines);
    assert!(a[2]["error"].as_str().unwrap().contains("may have reached changeset 42"), "{}", a[2]);
    assert_eq!(a[3]["ok"]["discarded"], true, "{}", a[3]);
    // Cleared: the upload gets past that (and fails for another reason,
    // with no server here).
    assert!(!a[4]["error"].as_str().unwrap_or("").contains("changeset 42"), "{}", a[4]);
    let left: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("upload-unsure.json")).unwrap()).unwrap();
    assert_eq!(left, json!([]));
}
