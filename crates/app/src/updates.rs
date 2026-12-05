//! Whether a newer Mapache is out, for the start window: asked to GitHub's
//! list of releases, only when the user turned it on (Settings > General >
//! Updates), each time the app opens and, while it stays open, again once
//! the answer is 6 hours old. The request says nothing but the version
//! (the User-Agent).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui;

/// The public repository's releases, newest first.
const RELEASES: &str = "https://api.github.com/repos/oxcar/mapache/releases?per_page=10";

/// A version, which is a date and a publication's letter (a for the
/// day's first; up to 2026.12.4 that one had none, nor do builds between
/// publications): "2026.12.1" or the tag "v2026.12.1" → (2026, 12, 1,
/// 0), "2026.12.1b" → (2026, 12, 1, 2). In order as published. Anything
/// else: None.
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

/// The newest release in GitHub's answer (a list of releases), as its
/// version ("2026.12.5"): never a draft, a pre-release only with `pre`
/// (while Mapache is in beta, every release is one).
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

/// `latest` is a newer version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

/// How long an answer holds while the app stays open: a later
/// publication the same day is told once the start window opens after it.
pub const FRESH: Duration = Duration::from_secs(6 * 60 * 60);

/// An answer got at `asked` still holds at `now`.
pub fn fresh(asked: Option<Instant>, now: Instant) -> bool {
    asked.is_some_and(|a| now.saturating_duration_since(a) < FRESH)
}

/// Ask GitHub in the background. The answer comes through the receiver
/// (None: no answer, as offline: nothing is said), and `ctx` repaints.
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
        // A publication's letter.
        assert_eq!(parse("v2026.12.1a"), Some((2026, 12, 1, 1)));
        assert_eq!(parse("2026.12.1c"), Some((2026, 12, 1, 3)));
        assert_eq!(parse("2026.12.1A"), None);
        assert_eq!(parse("2026.12.1ab"), None);
        assert_eq!(parse("2026.12"), None);
        assert_eq!(parse("2026.12.1.2"), None);
        assert_eq!(parse("v2026.12.1-rc"), None);
        // By number, not as text: the 10th after the 9th.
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
        // In beta, pre-releases count (drafts never), by date not order.
        assert_eq!(newest(json, true).as_deref(), Some("2026.12.10"));
        // Out of it, only the stable ones.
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
