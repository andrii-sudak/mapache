//! `mapache-cli serve`: actions as JSON lines on stdin, one answer per line
//! on stdout, the same session from line to line.

mod common;

use serde_json::json;

const OSM: &str = r#"<?xml version='1.0' encoding='UTF-8'?>
<osm version="0.6">
  <node id="1" version="1" lat="0.0" lon="0.0"><tag k="amenity" v="bench"/><tag k="name" v="C/ Mayor"/></node>
  <node id="2" version="1" lat="0.0" lon="0.001"><tag k="amenity" v="bench"/></node>
</osm>
"#;

#[test]
fn a_session_over_stdin() {
    let dir = std::env::temp_dir().join(format!("mapache-serve-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, OSM).unwrap();
    let lines = [
        json!({ "id": 1, "action": "file.open", "params": { "path": file } }).to_string(),
        json!({ "id": 2, "action": "data.query", "params": { "query": "amenity=bench" } }).to_string(),
        json!({ "id": 3, "action": "tag.replace", "params": { "all": true, "key": "name", "find": "^C/\\s*", "replace": "Calle " } }).to_string(),
        json!({ "id": 4, "action": "data.query", "params": { "query": "name=\"Calle Mayor\"" } }).to_string(),
        json!({ "id": 5, "action": "no.such_action" }).to_string(),
        "this isn't JSON".to_string(),
    ];
    let (_, answers) = common::run_text(&dir, &["serve"], &[], &(lines.join("\n") + "\n"));
    assert_eq!(answers.len(), lines.len(), "one answer per line: {answers:?}");
    assert_eq!(answers[0]["id"], 1);
    assert_eq!(answers[0]["ok"]["nodes"], 2);
    assert_eq!(answers[1]["ok"]["count"], 2);
    assert_eq!(answers[2]["ok"]["tags"], 1);
    // The session lives on: the replacement is there for the next line.
    assert_eq!(answers[3]["ok"]["count"], 1, "{:?}", answers[3]);
    assert!(answers[4]["error"].as_str().is_some_and(|e| e.contains("no.such_action")));
    assert_eq!(answers[4]["id"], 5);
    assert!(answers[5]["error"].as_str().is_some_and(|e| e.starts_with("not JSON")));
    let _ = std::fs::remove_dir_all(&dir);
}
