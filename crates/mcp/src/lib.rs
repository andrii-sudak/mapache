//! Mapache for AI agents through the Model Context Protocol (ADR 0014):
//! JSON-RPC 2.0 over stdio, one message per line,
//! answered in order.
//!
//! Resources can be subscribed to: `mapache://view/current` (the view and
//! the selection) is announced with `notifications/resources/updated`
//! when the user changes them in the open app.
//!
//! The server only translates. Every tool runs editor actions through a
//! [`Backend`]: the open app (bridged, `bridge.rs`) or a session of its
//! own (the CLI's editor). What an agent may reach beyond the data in
//! memory is the backend's to enforce (`Editor::run_with`).

use std::io::{BufRead, Write};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

pub mod bridge;
mod resources;
mod tools;

pub use tools::{actions_of, names as tool_names};

/// Where actions run.
pub trait Backend {
    /// Run an action: an editor action, or one the app answers
    /// (`app.view`, `view.zoom_selection`). Its result, or why not.
    fn run(&mut self, action: &str, params: Value) -> Result<Value, String>;
    /// "app" (the open app) or "own" (a session of its own).
    fn mode(&self) -> &'static str;
    /// The client said who it is (MCP's `initialize`).
    fn hello(&mut self, _client: &str) {}
    /// What the app announces (`{"event": "view"}`), taken once.
    fn events(&mut self) -> Option<Receiver<Value>> {
        None
    }
}

/// The resource announced when the user changes the view or selection.
pub const VIEW: &str = "mapache://view/current";

/// The protocol versions understood, newest first.
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Answer messages from `input` on `output` until the input ends; what
/// the backend announces goes out as notifications meanwhile.
pub fn serve<W: Write + Send + 'static>(input: impl BufRead, output: W, backend: &mut dyn Backend) -> Result<(), String> {
    let output = Arc::new(Mutex::new(output));
    if let Some(events) = backend.events() {
        let out = output.clone();
        std::thread::spawn(move || {
            for e in events {
                if e["event"] == "view" {
                    let n = json!({ "jsonrpc": "2.0", "method": "notifications/resources/updated", "params": { "uri": VIEW } });
                    let mut o = out.lock().unwrap_or_else(|p| p.into_inner());
                    if writeln!(o, "{n}").and_then(|_| o.flush()).is_err() {
                        break;
                    }
                }
            }
        });
    }
    for line in input.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg, backend),
            Err(e) => Some(error(Value::Null, -32700, &format!("not JSON: {e}"))),
        };
        if let Some(a) = answer {
            let mut o = output.lock().unwrap_or_else(|p| p.into_inner());
            writeln!(o, "{a}").and_then(|_| o.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// One message's answer; None for notifications (no id).
pub fn handle(msg: &Value, backend: &mut dyn Backend) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    // Notifications (initialized, cancelled…) and answers get no answer.
    let id = id?;
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[1]);
            if let Some(name) = params.pointer("/clientInfo/name").and_then(Value::as_str) {
                backend.hello(name);
            }
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": {}, "resources": { "subscribe": true } },
                "serverInfo": { "name": "mapache", "title": "Mapache", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::list() })),
        "tools/call" => match params.get("name").and_then(Value::as_str) {
            Some(name) if tools::exists(name) => Ok(tools::call(name, params.get("arguments").cloned().unwrap_or(json!({})), backend)),
            Some(name) => Err((-32602, format!("unknown tool \"{name}\""))),
            None => Err((-32602, "missing tool name".to_string())),
        },
        "resources/list" => Ok(json!({ "resources": resources::list() })),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": resources::templates() })),
        "resources/read" => match params.get("uri").and_then(Value::as_str) {
            Some(uri) => resources::read(uri, backend).map_err(|e| (-32002, e)),
            None => Err((-32602, "missing uri".to_string())),
        },
        // Only the view changes by itself (the user's doing).
        "resources/subscribe" | "resources/unsubscribe" => match params.get("uri").and_then(Value::as_str) {
            Some(VIEW) => backend.run("app.subscribe", json!({ "on": method == "resources/subscribe" })).map(|_| json!({})).map_err(|e| (-32603, e)),
            Some(_) => Ok(json!({})),
            None => Err((-32602, "missing uri".to_string())),
        },
        _ => Err((-32601, format!("unknown method \"{method}\""))),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, m)) => error(id, code, &m),
    })
}

const INSTRUCTIONS: &str = "Mapache is an OpenStreetMap editor. With the app open, the tools work on \
the data the user has open: every edit shows on the map, can be undone, and is marked as yours. \
Uploading to OSM is the user's, never yours: prepare the edits and leave them for the user's review \
(the `changes` tool shows what would be uploaded). Start with get_view; find objects with search; \
read them with get_objects; find the right tags with find_preset. Edits that are guesses should be \
proposed to the user, not made: OSM's tags describe what is on the ground.";

#[cfg(test)]
mod tests;
