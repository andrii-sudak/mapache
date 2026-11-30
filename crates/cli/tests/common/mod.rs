//! What the CLI's integration tests share: `mapache-cli` run with JSON
//! lines on its stdin, and its answers read back.
#![allow(dead_code)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

/// `mapache-cli <args>` with its config in `dir`, `env` set, and each of
/// `lines` on a line of its stdin: whether it ended well, and each line it
/// wrote, as JSON.
pub fn run(dir: &Path, args: &[&str], env: &[(&str, &str)], lines: &[Value]) -> (bool, Vec<Value>) {
    let text: String = lines.iter().map(|l| l.to_string() + "\n").collect();
    run_text(dir, args, env, &text)
}

/// As [`run`], with the stdin text as it is (lines that aren't JSON).
pub fn run_text(dir: &Path, args: &[&str], env: &[(&str, &str)], text: &str) -> (bool, Vec<Value>) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapache-cli"));
    cmd.args(args).env("MAPACHE_CONFIG_DIR", dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect())
}

/// `mapache-cli serve`: its answers.
pub fn serve(dir: &Path, lines: &[Value]) -> Vec<Value> {
    run(dir, &["serve"], &[], lines).1
}
