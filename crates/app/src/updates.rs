use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui;

const RELEASES: &str = "https://api.github.com/repos/oxcar/mapache/releases?per_page=10";

pub fn parse(v: &str) -> Option<(u32, u32, u32, u32)> {
    let v = v.trim().trim_start_matches('v');
    let (date, nth) = match v.as_bytes().last() {
        Some(c) if c.is_ascii_lowercase() => (&v[..v.len() - 1], u32::from(c - b'a') + 1),
        _ => (v, 0),
    };
    let mut parts = date.split('.').map(|p| p.parse::<u32>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some((y, m, d, nth))
}

pub fn newest(json: &str, pre: bool) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.as_array()?
        .iter()
        .filter(|r| r["draft"] != true && (pre || r["prerelease"] != true))
        .filter_map(|r| r["tag_name"].as_str())
        .filter_map(|t| parse(t).map(|p| (p, t.trim().trim_start_matches('v').to_string())))
        .max_by_key(|(p, _)| *p)
        .map(|(_, v)| v)
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

pub const FRESH: Duration = Duration::from_secs(6 * 60 * 60);

pub fn fresh(asked: Option<Instant>, now: Instant) -> bool {
    asked.is_some_and(|a| now.saturating_duration_since(a) < FRESH)
}

pub fn ask(ctx: egui::Context, pre: bool) -> mpsc::Receiver<Option<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let json = mapache_io::http::get_text_with(mapache_io::http::brief_agent(), RELEASES, 1 << 20, "releases");
        let _ = tx.send(json.ok().and_then(|j| newest(&j, pre)));
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_dates() {
        assert_eq!(parse("2026.12.1"), Some((2026, 12, 1, 0)));
        assert_eq!(parse("v2026.12.1"), Some((2026, 12, 1, 0)));
        assert_eq!(parse("v2026.12.1a"), Some((2026, 12, 1, 1)));
        assert_eq!(parse("2026.12.1c"), Some((2026, 12, 1, 3)));
        assert_eq!(parse("2026.12.1A"), None);
        assert_eq!(parse("2026.12.1ab"), None);
        assert_eq!(parse("2026.12"), None);
        assert_eq!(parse("2026.12.1.2"), None);
        assert_eq!(parse("v2026.12.1-rc"), None);
        assert!(is_newer("2026.12.10", "2026.12.9"));
        assert!(is_newer("2026.12.1a", "2026.12.1") && is_newer("2026.12.1b", "2026.12.1a"));
        assert!(is_newer("2026.12.2", "2026.12.1z") && !is_newer("2026.12.1", "2026.12.1a"));
        assert!(is_newer("2027.1.1", "2026.12.31"));
        assert!(!is_newer("2026.12.1", "2026.12.1"));
        assert!(!is_newer("2026.11.30", "2026.12.1"));
        assert!(!is_newer("nonsense", "2026.12.1"));
    }

    #[test]
    fn the_newest_release() {
        let json = r#"[
            {"tag_name": "v2026.12.9", "draft": true, "prerelease": false},
            {"tag_name": "v2026.12.5", "draft": false, "prerelease": true},
            {"tag_name": "v2026.12.10", "draft": false, "prerelease": true},
            {"tag_name": "v2026.12.2", "draft": false, "prerelease": false},
            {"tag_name": "something else", "draft": false, "prerelease": false}
        ]"#;
        assert_eq!(newest(json, true).as_deref(), Some("2026.12.10"));
        assert_eq!(newest(json, false).as_deref(), Some("2026.12.2"));
        assert_eq!(newest("[]", true), None);
        assert_eq!(newest("{\"message\": \"rate limited\"}", true), None);
        assert_eq!(newest("not json", true), None);
    }

    #[test]
    fn an_answer_holds_6_hours() {
        let now = Instant::now();
        assert!(!fresh(None, now));
        assert!(fresh(Some(now), now + Duration::from_secs(5 * 60 * 60)));
        assert!(!fresh(Some(now), now + FRESH));
    }
}
