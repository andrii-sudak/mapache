use serde_json::{json, Value};

use super::*;

/// A backend that records the calls and answers from a table.
#[derive(Default)]
struct Fake {
    calls: Vec<(String, Value)>,
    client: Option<String>,
}

impl Backend for Fake {
    fn run(&mut self, action: &str, params: Value) -> Result<Value, String> {
        self.calls.push((action.to_string(), params.clone()));
        match action {
            "data.query" => Ok(json!({ "ids": ["n1", "w2"] })),
            "app.actions" => Ok(json!([
                { "id": "edit.set_tags", "name": "Change tags", "category": "Edit", "description": "Change tags", "params": [{ "name": "tags", "description": "the tags", "required": true, "schema": { "type": "object" } }] },
                { "id": "file.save", "name": "Save", "category": "File", "description": "Save", "params": [{ "name": "path" }], "access": ["files"] },
            ])),
            "file.save" => Err("file.save needs files: not granted to this session".into()),
            _ => Ok(json!({ "ran": action })),
        }
    }
    fn mode(&self) -> &'static str {
        "own"
    }
    fn hello(&mut self, client: &str) {
        self.client = Some(client.to_string());
    }
}

fn rpc(b: &mut Fake, method: &str, params: Value) -> Value {
    handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }), b).unwrap()
}

#[test]
fn initialize_negotiates_and_learns_the_client() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "initialize", json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "some-agent", "version": "1" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert_eq!(b.client.as_deref(), Some("some-agent"));
    // A version not known: ours.
    let r = rpc(&mut b, "initialize", json!({ "protocolVersion": "1999-01-01" }));
    assert!(VERSIONS.contains(&r["result"]["protocolVersion"].as_str().unwrap()));
    // Notifications get no answer.
    assert!(handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &mut b).is_none());
    assert_eq!(rpc(&mut b, "nothing", json!({}))["error"]["code"], -32601);
}

#[test]
fn tools_are_listed_with_schemas() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "tools/list", json!({}));
    let tools = r["result"]["tools"].as_array().unwrap();
    assert!(tools.len() >= 15);
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        assert!(t["description"].as_str().unwrap().len() > 20);
    }
}

#[test]
fn a_tool_runs_its_actions() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "tools/call", json!({ "name": "search", "arguments": { "query": "amenity=bench", "select": true } }));
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(r["result"]["structuredContent"]["result"]["ids"], json!(["n1", "w2"]));
    assert_eq!(r["result"]["structuredContent"]["mode"], "own");
    assert_eq!(b.calls[0], ("data.query".to_string(), json!({ "query": "amenity=bench", "limit": 200 })));
    assert_eq!(b.calls[1], ("selection.set".to_string(), json!({ "ids": ["n1", "w2"] })));
    // Per-object tags.
    rpc(&mut b, "tools/call", json!({ "name": "set_tags", "arguments": { "changes": { "n1": { "bench": "yes" } } } }));
    assert_eq!(b.calls.last().unwrap().0, "edit.set_tags_each");
    // A tool by id, its objects selected first.
    rpc(&mut b, "tools/call", json!({ "name": "run_tool", "arguments": { "tool": "orthogonalize", "ids": ["w2"] } }));
    let n = b.calls.len();
    assert_eq!((b.calls[n - 2].0.as_str(), b.calls[n - 1].0.as_str()), ("selection.set", "tool.orthogonalize"));
}

#[test]
fn errors_are_for_the_agent_to_read() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "tools/call", json!({ "name": "run_action", "arguments": { "action": "file.save", "params": { "path": "x.osm" } } }));
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("not granted"));
    let r = rpc(&mut b, "tools/call", json!({ "name": "set_tags", "arguments": { "ids": ["n1"] } }));
    assert_eq!(r["result"]["isError"], true, "tags missing");
    assert_eq!(rpc(&mut b, "tools/call", json!({ "name": "nope" }))["error"]["code"], -32602);
}

#[test]
fn actions_are_listed_and_filtered() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "tools/call", json!({ "name": "list_actions", "arguments": { "category": "file" } }));
    let out = &r["result"]["structuredContent"]["result"];
    assert_eq!(out["count"], 1);
    assert_eq!(out["actions"][0]["access"], json!(["files"]));
    let r = rpc(&mut b, "tools/call", json!({ "name": "describe_action", "arguments": { "action": "edit.set_tags" } }));
    let spec = &r["result"]["structuredContent"]["result"];
    assert_eq!(spec["name"], "Change tags");
    assert_eq!(spec["inputSchema"]["properties"]["tags"], json!({ "type": "object", "description": "the tags" }));
    assert_eq!(spec["inputSchema"]["required"], json!(["tags"]));
}

#[test]
fn resources_are_read_through_actions() {
    let mut b = Fake::default();
    let r = rpc(&mut b, "resources/list", json!({}));
    assert!(r["result"]["resources"].as_array().unwrap().iter().any(|x| x["uri"] == "mapache://validator/checks"));
    let r = rpc(&mut b, "resources/read", json!({ "uri": "mapache://preset/amenity/bench" }));
    assert_eq!(r["result"]["contents"][0]["uri"], "mapache://preset/amenity/bench");
    assert_eq!(b.calls.last().unwrap(), &("preset.get".to_string(), json!({ "id": "amenity/bench" })));
    rpc(&mut b, "resources/read", json!({ "uri": "mapache://tag/surface=paving_stones" }));
    assert_eq!(b.calls.last().unwrap(), &("tag.wiki_card".to_string(), json!({ "key": "surface", "value": "paving_stones" })));
    rpc(&mut b, "resources/read", json!({ "uri": "mapache://ontology/oswm" }));
    assert_eq!(b.calls.last().unwrap(), &("ontology.get".to_string(), json!({ "id": "oswm" })));
    assert!(rpc(&mut b, "resources/read", json!({ "uri": "mapache://nothing" }))["error"].is_object());
}

#[test]
fn serve_answers_line_by_line() {
    let mut b = Fake::default();
    let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\nnot json\n";
    let out = Shared::default();
    serve(input.as_bytes(), out.clone(), &mut b).unwrap();
    let lines = out.lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"], json!({}));
    assert_eq!(lines[1]["error"]["code"], -32700);
}

/// A buffer the server writes to from its threads.
#[derive(Clone, Default)]
struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Shared {
    /// The lines written so far: whole ones only (a line is written in
    /// pieces, maybe while this reads).
    fn lines(&self) -> Vec<Value> {
        let text = String::from_utf8(self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()).unwrap();
        let whole = &text[..text.rfind('\n').map_or(0, |i| i + 1)];
        whole.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
}

/// A backend whose app announces a change of view.
struct Announcing(Option<std::sync::mpsc::Receiver<Value>>, Vec<(String, Value)>);

impl Backend for Announcing {
    fn run(&mut self, action: &str, params: Value) -> Result<Value, String> {
        self.1.push((action.to_string(), params));
        Ok(Value::Null)
    }
    fn mode(&self) -> &'static str {
        "app"
    }
    fn events(&mut self) -> Option<std::sync::mpsc::Receiver<Value>> {
        self.0.take()
    }
}

#[test]
fn view_changes_are_announced_to_subscribers() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut b = Announcing(Some(rx), Vec::new());
    let r = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }), &mut b).unwrap();
    assert_eq!(r["result"]["capabilities"]["resources"]["subscribe"], true);
    let sub = format!("{}\n", json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/subscribe", "params": { "uri": VIEW } }));
    tx.send(json!({ "event": "view" })).unwrap();
    drop(tx);
    let out = Shared::default();
    serve(sub.as_bytes(), out.clone(), &mut b).unwrap();
    assert_eq!(b.1, [("app.subscribe".to_string(), json!({ "on": true }))]);
    // The forwarder runs on its own thread: wait for its line.
    let t0 = std::time::Instant::now();
    while out.lines().len() < 2 && t0.elapsed() < std::time::Duration::from_secs(2) {
        std::thread::yield_now();
    }
    let lines = out.lines();
    assert!(lines.iter().any(|l| l["method"] == "notifications/resources/updated" && l["params"]["uri"] == VIEW), "{lines:?}");
    assert!(lines.iter().any(|l| l["id"] == 2 && l["result"] == json!({})));
}

/// A fake app: checks the token, answers one call, then closes.
#[test]
fn the_bridge_relays_to_the_app_and_falls_back_when_it_closes() {
    use std::io::{BufRead, BufReader, Write};
    let dir = std::env::temp_dir().join(format!("mapache-mcp-bridge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::fs::write(dir.join(bridge::FILE), json!({ "port": port, "token": "secret", "pid": 1 }).to_string()).unwrap();
    let app = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let mut w = s.try_clone().unwrap();
        let mut lines = BufReader::new(s).lines();
        let hello: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!((hello["token"].as_str(), hello["client"].as_str()), (Some("secret"), Some("an-agent")));
        writeln!(w, "{}", json!({ "ok": true })).unwrap();
        let call: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        writeln!(w, "{}", json!({ "id": call["id"], "ok": { "ran": call["action"], "in": "app" } })).unwrap();
        // Then the app closes.
    });
    let mut b = bridge::Switching::new(dir.clone(), Fake::default());
    b.hello("an-agent");
    assert_eq!(b.run("data.info", json!({})).unwrap(), json!({ "ran": "data.info", "in": "app" }));
    assert_eq!(b.mode(), "app");
    app.join().unwrap();
    assert!(b.run("data.info", json!({})).unwrap_err().contains("Mapache was closed"));
    assert_eq!(b.mode(), "own");
    // The file is stale now (nothing listens): the session of its own.
    assert_eq!(b.run("data.info", json!({})).unwrap(), json!({ "ran": "data.info" }));
    assert_eq!(b.own.calls.len(), 1);
    // A wrong token is refused.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::fs::write(dir.join(bridge::FILE), json!({ "port": port, "token": "other" }).to_string()).unwrap();
    let app = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let mut w = s.try_clone().unwrap();
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).unwrap();
        writeln!(w, "{}", json!({ "error": "wrong token" })).unwrap();
    });
    let mut b = bridge::Switching::new(dir.clone(), Fake::default());
    assert!(b.run("data.info", json!({})).unwrap_err().contains("wrong token"));
    app.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
