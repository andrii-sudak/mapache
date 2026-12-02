//! AI agents on the open data (ADR 0014): the app's
//! end of the bridge. It listens on 127.0.0.1 (a port of the system's
//! choosing) and writes `bridge.json` (port, token, pid) in the config
//! folder; `mapache-cli mcp` reads it and connects. Each connection says
//! its token and client's name, then sends calls one per line. Calls wait
//! in the app until the user allows that connection (with the access
//! chosen), and run on the next frame as the agent's (`Editor::run_as`).
//! A connection that calls `app.subscribe` hears `{"event": "view"}` when
//! the user changes the view or the selection (at most every
//! `EVERY_VIEW`).

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often a subscribed agent hears about the view at most.
const EVERY_VIEW: Duration = Duration::from_millis(400);

/// Where a connection's lines go: its answers and the app's events.
type Writer = Arc<Mutex<TcpStream>>;

fn send(w: &Writer, v: &Value) -> bool {
    let mut s = w.lock().unwrap_or_else(|p| p.into_inner());
    writeln!(s, "{v}").and_then(|_| s.flush()).is_ok()
}

use eframe::egui;
use mapache_editor::Grants;
use serde_json::{json, Value};

/// The longest client name kept (it is shown to the user).
const MAX_NAME: usize = 60;

/// A call changing more objects than this is taken back and the user
/// asked first.
pub const ASK_ABOVE: usize = 500;

/// A call taken back until the user says whether it may change that much.
pub struct Held {
    pub client: String,
    pub grants: Grants,
    pub call: Call,
    /// Objects it changed, and its step's name.
    pub count: usize,
    pub name: String,
}

enum Msg {
    Hello { conn: u64, client: String, writer: Writer },
    Call { conn: u64, action: String, params: Value, reply: Sender<Result<Value, String>> },
    Bye { conn: u64 },
}

/// A call running in the background.
pub enum Waiting {
    /// As the app's background task (a download, a file opening):
    /// answered when it ends, with the status line's message.
    Task(Call),
    /// On a thread of its own, which answers it; done when this hears.
    Thread(Receiver<()>),
    /// Its network part on a thread; then it runs with the params that
    /// part gives (who sent it, with what grants).
    Then(Receiver<Result<Value, String>>, Call, String, Grants),
}

/// A call waiting to run, answered through its connection.
pub struct Call {
    /// The connection it came on.
    pub conn: u64,
    pub action: String,
    pub params: Value,
    reply: Sender<Result<Value, String>>,
    /// Where its answer is noted (the agents' recent activity, Settings > Automation).
    log: Log,
    client: String,
}

impl Call {
    pub fn answer(self, r: Result<Value, String>) {
        if self.action != "app.subscribe" {
            let mut log = self.log.lock().unwrap_or_else(|p| p.into_inner());
            if log.len() == MAX_ACTIVITY {
                log.pop_front();
            }
            log.push_back(Activity { at: std::time::SystemTime::now(), client: self.client.clone(), action: self.action.clone(), error: r.as_ref().err().cloned() });
        }
        let _ = self.reply.send(r);
    }
}

/// How many answered calls the activity keeps.
const MAX_ACTIVITY: usize = 50;

/// A call an agent made, as Settings > Automation lists it.
#[derive(Clone, Debug)]
pub struct Activity {
    pub at: std::time::SystemTime,
    pub client: String,
    pub action: String,
    /// Why it failed (None: done).
    pub error: Option<String>,
}

type Log = Arc<Mutex<VecDeque<Activity>>>;

/// What an agent is told when agents are off in the app.
pub const OFF: &str = "AI agents are turned off in Mapache: the user can turn them on in Settings > Automation";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Consent {
    /// Not answered yet: its calls wait.
    Asking,
    Allowed(Grants),
    Refused,
}

pub struct Session {
    pub conn: u64,
    pub client: String,
    pub consent: Consent,
    queue: VecDeque<Call>,
    writer: Writer,
    /// It wants to hear when the view changes.
    subscribed: bool,
}

pub struct Agents {
    rx: Receiver<Msg>,
    /// Connections, oldest first.
    pub sessions: Vec<Session>,
    file: PathBuf,
    /// The consent dialog's choices (files, network) while it is open.
    pub choice: Grants,
    /// The consent dialog's "don't ask again for this client".
    pub remember: bool,
    /// Agents are turned off: connections are refused, saying so.
    pub off: bool,
    /// The calls answered lately, oldest first.
    log: Log,
    /// A call that needs access its connection wasn't given: the user is
    /// asked whether to give it.
    pub wants: Option<(String, Grants, Call)>,
    /// What the dialog starts from (the access set in the AI agents
    /// window).
    pub preset: Grants,
    /// Calls run so far (UI checks wait for some: MAPACHE_AGENT_CALLS).
    pub ran: usize,
    /// A big change waiting for the user's yes; no other call runs meanwhile.
    pub held: Option<Held>,
    /// A call running in the background: no other call runs meanwhile.
    pub waiting: Option<Waiting>,
    /// The view as last seen, whether subscribers still have to hear of a
    /// change, and when they last did.
    view: (u64, bool, Option<Instant>),
}

fn token() -> Result<String, String> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).map_err(|e| format!("no random source: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Whether another Mapache window serves agents from `dir`: its
/// `bridge.json` names another process whose port answers.
pub fn other_window(dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join(mapache_mcp::bridge::FILE)) else { return false };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return false };
    if v["pid"] == std::process::id() {
        return false;
    }
    let Some(port) = v["port"].as_u64() else { return false };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port as u16));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

impl Agents {
    /// Listen and write `bridge.json` in `dir`.
    pub fn start(ctx: egui::Context, dir: &Path) -> Result<Agents, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let token = token()?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let file = dir.join(mapache_mcp::bridge::FILE);
        // Only the user reads the token, from the moment the file exists
        // (written whole, created private: no moment readable by others).
        mapache_editor::config::write_json(&file, &json!({ "port": port, "token": token, "pid": std::process::id() }), true)?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for (conn, stream) in listener.incoming().enumerate() {
                let Ok(stream) = stream else { continue };
                let (tx, ctx, token) = (tx.clone(), ctx.clone(), token.clone());
                std::thread::spawn(move || connection(conn as u64, stream, &token, &tx, &ctx));
            }
        });
        Ok(Agents { rx, sessions: Vec::new(), file, choice: Grants::NONE, remember: false, off: false, log: Log::default(), wants: None, preset: Grants::NONE, ran: 0, held: None, waiting: None, view: (0, false, None) })
    }

    /// Take in what the connections sent.
    pub fn poll(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Hello { conn, client, writer } => {
                    let consent = if self.off { Consent::Refused } else { Consent::Asking };
                    self.sessions.push(Session { conn, client, consent, queue: VecDeque::new(), writer, subscribed: false })
                }
                Msg::Call { conn, action, params, reply } => match self.sessions.iter_mut().find(|s| s.conn == conn) {
                    Some(s) => s.queue.push_back(Call { conn, action, params, reply, log: self.log.clone(), client: s.client.clone() }),
                    None => {
                        let _ = reply.send(Err("not connected".into()));
                    }
                },
                Msg::Bye { conn } => self.sessions.retain(|s| s.conn != conn),
            }
        }
        // A refused connection's calls are answered at once.
        let why = if self.off { OFF } else { "the user didn't allow this agent in Mapache" };
        for s in self.sessions.iter_mut().filter(|s| s.consent == Consent::Refused) {
            for c in s.queue.drain(..) {
                c.answer(Err(why.into()));
            }
        }
    }

    /// Turn agents off (every connection closes; new ones are told agents
    /// are off) or on again.
    pub fn set_off(&mut self, off: bool) {
        self.off = off;
        if off {
            let conns: Vec<u64> = self.sessions.iter().map(|s| s.conn).collect();
            for c in conns {
                self.disconnect(c);
            }
            if let Some((_, _, c)) = self.wants.take() {
                c.answer(Err(OFF.into()));
            }
        }
    }

    /// The calls answered lately, newest first.
    pub fn activity(&self) -> Vec<Activity> {
        self.log.lock().unwrap_or_else(|p| p.into_inner()).iter().rev().cloned().collect()
    }

    /// Give a connection more access (asked when one of its calls needed
    /// it), and run that call again first.
    pub fn grant(&mut self, conn: u64, g: Grants, call: Call) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.conn == conn) {
            s.consent = Consent::Allowed(g);
            s.queue.push_front(call);
        } else {
            call.answer(Err("not connected".into()));
        }
    }

    /// The connection waiting for the user's answer, with a call queued.
    pub fn asking(&self) -> Option<&Session> {
        self.sessions.iter().find(|s| s.consent == Consent::Asking && !s.queue.is_empty())
    }

    /// The user's answer for a connection.
    pub fn decide(&mut self, conn: u64, consent: Consent) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.conn == conn) {
            s.consent = consent;
        }
        self.choice = self.preset;
        self.remember = false;
    }

    /// The next call allowed to run, with who sent it and its grants.
    pub fn next_call(&mut self) -> Option<(String, Grants, Call)> {
        if self.held.is_some() || self.waiting.is_some() || self.wants.is_some() {
            return None;
        }
        loop {
            let next = self.sessions.iter_mut().find_map(|s| match s.consent {
                Consent::Allowed(g) => s.queue.pop_front().map(|c| (s, g, c)),
                _ => None,
            });
            let Some((s, g, c)) = next else { return None };
            self.ran += 1;
            // Subscribing is between the connection and this module.
            if c.action == "app.subscribe" {
                s.subscribed = c.params["on"] != false;
                c.answer(Ok(Value::Null));
                continue;
            }
            return Some((s.client.clone(), g, c));
        }
    }

    /// The view or selection as it is now (any number that changes with
    /// them): subscribers hear of a change, at most every `EVERY_VIEW`.
    pub fn view_is(&mut self, key: u64, ctx: &egui::Context) {
        if !self.sessions.iter().any(|s| s.subscribed) {
            self.view = (key, false, self.view.2);
            return;
        }
        if key != self.view.0 {
            self.view.0 = key;
            self.view.1 = true;
        }
        if !self.view.1 {
            return;
        }
        match self.view.2.map(|t| t.elapsed()) {
            Some(s) if s < EVERY_VIEW => ctx.request_repaint_after(EVERY_VIEW - s),
            _ => {
                for s in self.sessions.iter().filter(|s| s.subscribed) {
                    send(&s.writer, &json!({ "event": "view" }));
                }
                self.view.1 = false;
                self.view.2 = Some(Instant::now());
            }
        }
    }

    /// Connections allowed: (conn, client).
    pub fn connected(&self) -> Vec<(u64, String)> {
        self.sessions.iter().filter(|s| matches!(s.consent, Consent::Allowed(_))).map(|s| (s.conn, s.client.clone())).collect()
    }

    /// Close a connection (the user cut it off).
    pub fn disconnect(&mut self, conn: u64) {
        if let Some(i) = self.sessions.iter().position(|s| s.conn == conn) {
            let s = self.sessions.remove(i);
            for c in s.queue {
                c.answer(Err("the user disconnected this agent".into()));
            }
            let _ = s.writer.lock().unwrap_or_else(|p| p.into_inner()).shutdown(Shutdown::Both);
        }
    }
}

impl Drop for Agents {
    /// The file goes with the app, unless another app wrote its own since.
    fn drop(&mut self) {
        let ours = std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["pid"] == std::process::id());
        if ours {
            let _ = std::fs::remove_file(&self.file);
        }
        for s in &self.sessions {
            let _ = s.writer.lock().unwrap_or_else(|p| p.into_inner()).shutdown(Shutdown::Both);
        }
    }
}

/// One connection: its hello, then calls answered as the app runs them.
fn connection(conn: u64, stream: TcpStream, token: &str, tx: &Sender<Msg>, ctx: &egui::Context) {
    let Ok(read) = stream.try_clone() else { return };
    let mut lines = BufReader::new(read).lines();
    let write: Writer = Arc::new(Mutex::new(stream));
    let Some(Ok(hello)) = lines.next() else { return };
    let hello: Value = serde_json::from_str(&hello).unwrap_or_default();
    if hello["token"].as_str() != Some(token) {
        send(&write, &json!({ "error": "wrong token: read it from the config folder's bridge.json" }));
        return;
    }
    let client: String = hello["client"].as_str().unwrap_or("an agent").chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    if tx.send(Msg::Hello { conn, client, writer: write.clone() }).is_err() {
        return;
    }
    ctx.request_repaint();
    if !send(&write, &json!({ "ok": true })) {
        return;
    }
    for line in lines {
        let Ok(line) = line else { break };
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                send(&write, &json!({ "error": format!("not JSON: {e}") }));
                continue;
            }
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let (reply, answer) = channel();
        let action = msg["action"].as_str().unwrap_or("").to_string();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        if tx.send(Msg::Call { conn, action, params, reply }).is_err() {
            break;
        }
        ctx.request_repaint();
        let out = match answer.recv() {
            Ok(Ok(v)) => json!({ "id": id, "ok": v }),
            Ok(Err(e)) => json!({ "id": id, "error": e }),
            Err(_) => json!({ "id": id, "error": "the user disconnected this agent" }),
        };
        if !send(&write, &out) {
            break;
        }
    }
    let _ = tx.send(Msg::Bye { conn });
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A client's side of a connection: hello, then calls, as
    /// `mapache_mcp::bridge` does.
    #[test]
    fn a_connection_is_allowed_runs_calls_and_hears_of_the_view() {
        let dir = std::env::temp_dir().join(format!("mapache-agents-{}", std::process::id()));
        let ctx = egui::Context::default();
        // A copy readable by others from an earlier run is replaced.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(mapache_mcp::bridge::FILE), "{}").unwrap();
        let mut a = Agents::start(ctx.clone(), &dir).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(mapache_mcp::bridge::FILE)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "only the user reads the token");
        }
        let info: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(mapache_mcp::bridge::FILE)).unwrap()).unwrap();
        let s = TcpStream::connect(("127.0.0.1", info["port"].as_u64().unwrap() as u16)).unwrap();
        let mut w = s.try_clone().unwrap();
        let mut r = BufReader::new(s).lines();
        let mut say = |v: Value| writeln!(w, "{v}").unwrap();
        let mut hear = || serde_json::from_str::<Value>(&r.next().unwrap().unwrap()).unwrap();
        say(json!({ "token": info["token"], "client": "bot\u{7}" }));
        assert_eq!(hear(), json!({ "ok": true }));
        say(json!({ "id": 1, "action": "app.subscribe", "params": { "on": true } }));
        say(json!({ "id": 2, "action": "data.info", "params": {} }));
        // Nothing runs before the user allows it.
        let t0 = Instant::now();
        while a.asking().is_none() && t0.elapsed() < Duration::from_secs(2) {
            a.poll();
        }
        let (conn, name) = a.asking().map(|s| (s.conn, s.client.clone())).expect("asks");
        assert_eq!(name, "bot", "control characters dropped");
        assert!(a.next_call().is_none());
        a.decide(conn, Consent::Allowed(Grants::NONE));
        // The subscription is taken here; the call goes to the app.
        let t0 = Instant::now();
        let (client, _, call) = loop {
            a.poll();
            if let Some(c) = a.next_call() {
                break c;
            }
            assert!(t0.elapsed() < Duration::from_secs(2), "the call arrives");
        };
        assert_eq!((client.as_str(), call.action.as_str()), ("bot", "data.info"));
        call.answer(Ok(json!(42)));
        assert_eq!(hear(), json!({ "id": 1, "ok": null }));
        assert_eq!(hear(), json!({ "id": 2, "ok": 42 }));
        // The view changes: the subscriber hears it.
        a.view_is(7, &ctx);
        assert_eq!(hear(), json!({ "event": "view" }));
        assert_eq!(a.connected(), [(conn, "bot".to_string())]);
        a.disconnect(conn);
        assert!(r.next().is_none_or(|l| l.is_err()), "closed");
        drop(a);
        assert!(!dir.join(mapache_mcp::bridge::FILE).exists(), "the file goes with the app");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
