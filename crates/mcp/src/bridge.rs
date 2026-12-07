use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use serde_json::{json, Value};

pub const FILE: &str = "bridge.json";

const WAIT: Duration = Duration::from_secs(300);

#[derive(Debug)]
pub enum Failure {
    App(String),
    Gone(String),
}

pub struct Bridge {
    writer: TcpStream,
    answers: Receiver<Value>,
    next: u64,
}

impl Bridge {
    pub fn connect(dir: &Path, client: &str, events: Sender<Value>) -> Result<Option<Bridge>, String> {
        let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return Ok(None) };
        let Ok(info) = serde_json::from_str::<Value>(&text) else { return Ok(None) };
        let (Some(port), Some(token)) = (info["port"].as_u64(), info["token"].as_str()) else { return Ok(None) };
        let addr = SocketAddr::from(([127, 0, 0, 1], port as u16));
        let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_secs(1)) else { return Ok(None) };
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let (tx, answers) = channel();
        std::thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(&line) else { break };
                if v.get("event").is_some() {
                    let _ = events.send(v);
                } else if tx.send(v).is_err() {
                    break;
                }
            }
        });
        let mut b = Bridge { writer: stream, answers, next: 0 };
        let hello = b.exchange(&json!({ "token": token, "client": client })).map_err(|e| match e {
            Failure::App(e) | Failure::Gone(e) => e,
        })?;
        if hello.get("ok").is_none() {
            return Err(hello["error"].as_str().unwrap_or("the app refused the connection").to_string());
        }
        Ok(Some(b))
    }

    fn exchange(&mut self, msg: &Value) -> Result<Value, Failure> {
        writeln!(self.writer, "{msg}").and_then(|_| self.writer.flush()).map_err(|e| Failure::Gone(e.to_string()))?;
        self.answers.recv_timeout(WAIT).map_err(|e| Failure::Gone(match e {
            std::sync::mpsc::RecvTimeoutError::Timeout => "the app didn't answer in time".into(),
            std::sync::mpsc::RecvTimeoutError::Disconnected => "the app closed the connection".into(),
        }))
    }

    pub fn call(&mut self, action: &str, params: Value) -> Result<Value, Failure> {
        self.next += 1;
        let answer = self.exchange(&json!({ "id": self.next, "action": action, "params": params }))?;
        match (answer.get("ok"), answer.get("error")) {
            (Some(v), _) => Ok(v.clone()),
            (None, Some(e)) => Err(Failure::App(e.as_str().unwrap_or("error").to_string())),
            _ => Err(Failure::Gone("an answer with neither ok nor error".into())),
        }
    }
}

pub struct Switching<B: crate::Backend> {
    dir: std::path::PathBuf,
    client: String,
    bridge: Option<Bridge>,
    pub own: B,
    subscribed: bool,
    events: (Sender<Value>, Option<Receiver<Value>>),
}

impl<B: crate::Backend> Switching<B> {
    pub fn new(dir: std::path::PathBuf, own: B) -> Self {
        let (tx, rx) = channel();
        Switching { dir, client: "an agent".into(), bridge: None, own, subscribed: false, events: (tx, Some(rx)) }
    }
}

impl<B: crate::Backend> crate::Backend for Switching<B> {
    fn run(&mut self, action: &str, params: Value) -> Result<Value, String> {
        if action == "app.subscribe" {
            self.subscribed = params["on"] != false;
        }
        if self.bridge.is_none() {
            self.bridge = Bridge::connect(&self.dir, &self.client, self.events.0.clone())?;
            if let Some(b) = self.bridge.as_mut().filter(|_| self.subscribed && action != "app.subscribe") {
                let _ = b.call("app.subscribe", json!({ "on": true }));
            }
        }
        if action == "app.subscribe" && self.bridge.is_none() {
            return Ok(Value::Null);
        }
        match self.bridge.as_mut() {
            Some(b) => match b.call(action, params) {
                Ok(v) => Ok(v),
                Err(Failure::App(e)) => Err(e),
                Err(Failure::Gone(e)) => {
                    self.bridge = None;
                    Err(format!("Mapache was closed ({e}); the next call works on a session of its own, unless it is opened again"))
                }
            },
            None => self.own.run(action, params),
        }
    }

    fn mode(&self) -> &'static str {
        if self.bridge.is_some() { "app" } else { self.own.mode() }
    }

    fn hello(&mut self, client: &str) {
        self.client = client.to_string();
        self.own.hello(client);
    }

    fn events(&mut self) -> Option<Receiver<Value>> {
        self.events.1.take()
    }
}
