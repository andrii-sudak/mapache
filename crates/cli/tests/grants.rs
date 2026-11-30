//! `mapache-cli serve --allow`: another program (an agent) gets only the
//! access listed, and never uploads (ADR 0014).

mod common;

use serde_json::{json, Value};

fn serve(dir: &std::path::Path, args: &[&str], lines: &[Value]) -> (bool, Vec<Value>) {
    common::run(dir, &[&["serve"], args].concat(), &[], lines)
}

#[test]
fn only_what_is_granted() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-grants-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, "<osm version='0.6'><node id='1' version='1' lat='0' lon='0'/></osm>").unwrap();
    let saved = dir.join("out.osm");
    let lines = [
        json!({ "action": "file.open", "params": { "path": file } }),
        json!({ "action": "file.new" }),
        json!({ "action": "draw.node", "params": { "lat": 0.0, "lon": 0.0, "tags": { "amenity": "bench" } } }),
        json!({ "action": "file.save", "params": { "path": saved } }),
        json!({ "action": "osm.upload", "params": { "comment": "Added a bench" } }),
        json!({ "action": "edit.batch", "params": { "calls": [{ "action": "file.save", "params": { "path": saved } }] } }),
        json!({ "action": "app.actions" }),
    ];
    let (ok, a) = serve(&dir, &["--allow", "none"], &lines);
    assert!(ok);
    assert!(a[0]["error"].as_str().unwrap().contains("needs files"), "{}", a[0]);
    assert!(a[1].get("error").is_none() && a[2].get("error").is_none(), "in memory: allowed");
    assert!(a[3]["error"].as_str().unwrap().contains("needs files"));
    assert!(a[4]["error"].as_str().unwrap().contains("only the user uploads"));
    assert!(a[5]["error"].as_str().unwrap().contains("needs files"), "a batch's calls count");
    assert!(!saved.exists());
    // Every module's actions say their access in words grants know.
    for s in a[6]["ok"].as_array().unwrap() {
        for x in s["access"].as_array().into_iter().flatten() {
            assert!(matches!(x.as_str(), Some("files" | "network" | "upload")), "{}: {x}", s["id"]);
        }
    }
    // Files granted: open and save work; uploading still doesn't.
    let (_, b) = serve(&dir, &["--allow", "files"], &lines[..5]);
    assert!(b[0].get("error").is_none() && b[3].get("error").is_none(), "{b:?}");
    assert!(saved.exists());
    assert!(b[4]["error"].as_str().unwrap().contains("only the user uploads"));
    // Upload can't be listed.
    let (ok, _) = serve(&dir, &["--allow", "files,upload"], &[]);
    assert!(!ok);
}

#[test]
fn some_access_only_with_a_param() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-grants-param-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, "<osm version='0.6'><node id='1' version='1' lat='0' lon='0'><tag k='natural' v='tree'/></node></osm>").unwrap();
    let lines = [
        json!({ "action": "file.open", "params": { "path": file } }),
        // Files granted: a flat export goes; one on downloaded elevation needs the network.
        json!({ "action": "view3d.export", "params": { "path": dir.join("a.obj"), "reach": 100 } }),
        json!({ "action": "view3d.export", "params": { "path": dir.join("b.obj"), "reach": 100, "terrain": "tiles" } }),
        json!({ "action": "view3d.export", "params": { "path": dir.join("c.obj"), "reach": 100, "terrain": false } }),
    ];
    let (ok, a) = serve(&dir, &["--allow", "files"], &lines);
    assert!(ok);
    assert!(a[0].get("error").is_none() && a[1].get("error").is_none(), "{} {}", a[0], a[1]);
    assert!(a[2]["error"].as_str().unwrap().contains("needs network"), "{}", a[2]);
    assert!(a[3].get("error").is_none(), "false asks nothing more: {}", a[3]);
}
