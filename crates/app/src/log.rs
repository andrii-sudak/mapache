use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX: u64 = 1 << 20;

static LAST: Mutex<String> = Mutex::new(String::new());

pub fn path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    mapache_io::config_dir().map(|d| d.join("mapache.log"))
}

pub fn start(version: &str) {
    if let Some(p) = path() {
        start_at(&p, version);
    }
}

fn start_at(p: &Path, version: &str) {
    if std::fs::metadata(p).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(p, p.with_file_name("mapache.old.log"));
    }
    write_to(p, &format!("Mapache {version} started ({} {})", std::env::consts::OS, std::env::consts::ARCH));
}

pub fn write(what: &str) {
    if let Some(p) = path() {
        write_to(&p, what);
    }
}

fn write_to(p: &Path, what: &str) {
    let what = &hide_keys(what.trim());
    if what.is_empty() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last == *what && p.exists() {
        return;
    }
    *last = what.to_string();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}  {}", mapache_core::timestamp::format(mapache_core::timestamp::now()), what.replace('\n', " "));
    }
}

fn hide_keys(s: &str) -> String {
    const NAMES: &[&str] = &["access_token=", "apikey=", "api_key=", "api-key=", "subscription-key=", "key=", "token="];
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let param = |rest: &str, n: &'static str| rest.to_ascii_lowercase().match_indices(n).map(|(i, _)| i).find(|&i| i > 0 && matches!(rest.as_bytes()[i - 1], b'?' | b'&')).map(|i| (i, n));
    while let Some((at, name)) = NAMES.iter().filter_map(|n| param(rest, n)).min_by_key(|(i, _)| *i) {
        out.push_str(&rest[..at + name.len()]);
        rest = &rest[at + name.len()..];
        let end = rest.find(|c: char| c == '&' || c == '#' || c.is_whitespace()).unwrap_or(rest.len());
        if end > 0 {
            out.push('…');
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_with_their_time_once_each() {
        let dir = std::env::temp_dir().join(format!("mapache-log-{}", std::process::id()));
        let p = dir.join("mapache.log");
        start_at(&p, "1.0");
        write_to(&p, "Panoramax: https://example.org/api: connection refused");
        write_to(&p, "Panoramax: https://example.org/api: connection refused");
        write_to(&p, "two\nlines");
        let text = std::fs::read_to_string(&p).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].ends_with(&format!("Mapache 1.0 started ({} {})", std::env::consts::OS, std::env::consts::ARCH)));
        assert!(lines[1].starts_with("20") && lines[1].contains("Z  Panoramax"));
        assert!(lines[2].ends_with("two lines"));
        assert_eq!(hide_keys("https://t.example/1/2?access_token=MLY|123&x=1: refused"), "https://t.example/1/2?access_token=…&x=1: refused");
        assert_eq!(hide_keys("https://b.example/t?key=abc https://c.example/?monkey=1"), "https://b.example/t?key=… https://c.example/?monkey=1");
        assert_eq!(hide_keys("https://c.example/?monkey=1&key=abc"), "https://c.example/?monkey=1&key=…");
        assert_eq!(hide_keys("https://atlas.example/t?api-version=2&subscription-key=abc&x=1"), "https://atlas.example/t?api-version=2&subscription-key=…&x=1");
        assert_eq!(hide_keys("https://d.example/?apiKey=abc&API-KEY=def"), "https://d.example/?apiKey=…&API-KEY=…");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
