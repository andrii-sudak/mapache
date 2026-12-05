//! `mapache-cli mcp`: an agent's session over MCP, as a client drives it
//! (JSON-RPC lines on the process's stdin and stdout), with no app open.

mod common;

use serde_json::{json, Value};

fn session(dir: &std::path::Path, allow: &str, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut lines = vec![
        json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    ];
    for (i, (method, params)) in calls.iter().enumerate() {
        lines.push(json!({ "jsonrpc": "2.0", "id": i + 1, "method": method, "params": params }));
    }
    let (_, answers) = common::run(dir, &["mcp", "--allow", allow], &[], &lines);
    assert_eq!(answers.len(), calls.len() + 1, "one answer per request, none for the notification");
    assert_eq!(answers[0]["result"]["serverInfo"]["name"], "mapache");
    answers[1..].to_vec()
}

fn tool(name: &str, args: Value) -> (&'static str, Value) {
    ("tools/call", json!({ "name": name, "arguments": args }))
}

fn ok(a: &Value) -> &Value {
    assert_eq!(a["result"]["isError"], false, "{a}");
    &a["result"]["structuredContent"]["result"]
}

fn refused(a: &Value) -> String {
    assert_eq!(a["result"]["isError"], true, "{a}");
    a["result"]["content"][0]["text"].as_str().unwrap().to_string()
}

#[test]
fn an_agent_edits_a_session_of_its_own() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("in.osm");
    std::fs::write(&file, "<osm version='0.6'><node id='1' version='1' lat='40.0' lon='-3.0'><tag k='amenity' v='bench'/></node><node id='2' version='1' lat='40.001' lon='-3.001'/></osm>").unwrap();
    let a = session(&dir, "files", &[
        ("tools/list", json!({})),
        tool("run_action", json!({ "action": "file.open", "params": { "path": file } })),
        tool("get_view", json!({})),
        tool("search", json!({ "query": "amenity=bench" })),
        tool("find_preset", json!({ "query": "bench", "limit": 3 })),
        tool("set_tags", json!({ "ids": ["n1"], "tags": { "backrest": "yes" } })),
        tool("get_objects", json!({ "ids": ["n1"] })),
        tool("changes", json!({})),
        tool("run_action", json!({ "action": "osm.upload", "params": { "comment": "x" } })),
        tool("frame", json!({ "ids": ["n1"] })),
        tool("undo", json!({})),
        tool("get_objects", json!({ "ids": ["n1"] })),
        ("resources/read", json!({ "uri": "mapache://preset/amenity/bench" })),
        tool("run_action", json!({ "action": "osm.download", "params": { "bbox": [40.0, -3.0, 40.001, -3.0] } })),
    ]);
    assert!(a[0]["result"]["tools"].as_array().unwrap().len() >= 15);
    ok(&a[1]);
    let view = ok(&a[2]);
    assert_eq!(view["mode"], "own");
    assert_eq!(view["bbox"], json!([40.0, -3.001, 40.001, -3.0]));
    assert_eq!(ok(&a[3])["ids"], json!(["n1"]));
    assert_eq!(ok(&a[4])[0]["id"], "amenity/bench");
    ok(&a[5]);
    assert!(ok(&a[6]).to_string().contains("backrest"), "{}", a[6]);
    assert!(ok(&a[7]).to_string().contains("n1"), "{}", a[7]);
    assert!(refused(&a[8]).contains("only the user uploads"));
    assert!(refused(&a[9]).contains("isn't open"));
    ok(&a[10]);
    assert!(!ok(&a[11]).to_string().contains("backrest"), "undone: {}", a[11]);
    assert!(a[12]["result"]["contents"][0]["text"].as_str().unwrap().contains("backrest"), "the preset's fields");
    assert!(refused(&a[13]).contains("needs network"));
}

/// What the task tools' schemas and descriptions say of the actions is
/// what the actions take: `analyse`'s heuristics are `analysis.coverage`'s,
/// the categories named exist, and the search they suggest for the
/// editing tools finds every one.
#[test]
fn task_tools_say_what_the_actions_take() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-mcp-words-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = session(&dir, "none", &[("tools/list", json!({})), tool("run_action", json!({ "action": "app.actions" })), tool("list_actions", json!({ "search": "tool." }))]);
    let tools = a[0]["result"]["tools"].as_array().unwrap();
    let specs = ok(&a[1]).as_array().unwrap();
    let tool_of = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap();
    // analyse: every heuristic analysis.coverage takes, and no other.
    let coverage = specs.iter().find(|s| s["id"] == "analysis.coverage").unwrap();
    let heuristic = coverage["params"].as_array().unwrap().iter().find(|p| p["name"] == "heuristic").unwrap();
    let analyse = tool_of("analyse");
    assert_eq!(analyse["inputSchema"]["properties"]["heuristic"]["enum"], heuristic["schema"]["enum"]);
    for h in heuristic["schema"]["enum"].as_array().unwrap() {
        assert!(analyse["description"].as_str().unwrap().contains(h.as_str().unwrap()), "analyse doesn't name {h}");
    }
    // The categories list_actions offers exist.
    let desc = tool_of("list_actions")["description"].as_str().unwrap();
    let named = desc.split_once("by category (").unwrap().1.split_once('…').unwrap().0;
    for c in named.split(", ") {
        assert!(specs.iter().any(|s| s["category"] == c), "no action of category {c}");
    }
    // search "tool." lists every editing tool (and what names one).
    let found: Vec<&str> = ok(&a[2])["actions"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    let all: Vec<&str> = specs.iter().map(|s| s["id"].as_str().unwrap()).filter(|id| id.starts_with("tool.")).collect();
    assert!(!all.is_empty());
    for t in all {
        assert!(found.contains(&t), "search \"tool.\" misses {t}");
    }
}

/// Each task tool runs actions that exist (or the app's own).
#[test]
fn task_tools_map_onto_actions() {
    let dir = std::env::temp_dir().join(format!("mapache-cli-mcp-drift-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = session(&dir, "none", &[tool("run_action", json!({ "action": "app.actions" }))]);
    let ids: Vec<String> = ok(&a[0]).as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap().to_string()).collect();
    // Every param of every action, modules' too, has a type.
    let untyped: Vec<String> = ok(&a[0]).as_array().unwrap().iter().flat_map(|s| s["params"].as_array().unwrap().iter().filter(|p| p.get("schema").is_none() && p["name"] != "…").map(move |p| format!("{}.{}", s["id"].as_str().unwrap(), p["name"].as_str().unwrap()))).collect();
    assert!(untyped.is_empty(), "add them to param_schema: {untyped:?}");
    for t in mapache_mcp::tool_names() {
        for action in mapache_mcp::actions_of(t) {
            assert!(ids.iter().any(|i| i == action) || matches!(*action, "app.view" | "view.zoom_selection" | "app.actions"), "{t}: {action}");
        }
    }
}
