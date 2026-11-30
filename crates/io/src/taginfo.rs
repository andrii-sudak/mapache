//! Tag suggestions from taginfo (what the whole of OpenStreetMap uses
//! most). Only the key, or the typed part of one, is sent.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::url::encode;

const TAGINFO: &str = "https://taginfo.openstreetmap.org/api/4";

/// A key or value and how many objects use it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Used {
    pub text: String,
    pub count: u64,
    /// The wiki's short description, when taginfo has one (values only).
    pub description: Option<String>,
}

fn get(url: &str) -> Result<Value, String> {
    crate::http::get_json(url, "download failed")
}

/// Objects with a key or tag on openstreetmap.org (taginfo): all, nodes,
/// ways, relations.
pub fn usage(key: &str, value: Option<&str>) -> Option<[u64; 4]> {
    let stats = match value {
        Some(v) => format!("{TAGINFO}/tag/stats?key={}&value={}", encode(key), encode(v)),
        None => format!("{TAGINFO}/key/stats?key={}", encode(key)),
    };
    let s = get(&stats).ok()?;
    let count = |t: &str| s["data"].as_array().and_then(|a| a.iter().find(|x| x["type"] == t)).and_then(|x| x["count"].as_u64()).unwrap_or(0);
    Some([count("all"), count("nodes"), count("ways"), count("relations")])
}


fn rows(answer: &Value, text: &str, count: &str) -> Vec<Used> {
    answer["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(Used {
                text: r[text].as_str()?.to_string(),
                count: r[count].as_u64().unwrap_or(0),
                description: r["description"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
            })
        })
        .collect()
}

/// The `n` most used values of a key.
pub fn values(key: &str, n: usize) -> Result<Vec<Used>, String> {
    let url = format!("{TAGINFO}/key/values?key={}&page=1&rp={n}&sortname=count_all&sortorder=desc", encode(key));
    Ok(rows(&get(&url)?, "value", "count"))
}

/// The `n` most used keys containing `typed`.
pub fn keys(typed: &str, n: usize) -> Result<Vec<Used>, String> {
    let url = format!("{TAGINFO}/keys/all?query={}&page=1&rp={n}&sortname=count_all&sortorder=desc", encode(typed));
    Ok(rows(&get(&url)?, "key", "count_all"))
}

/// 38343843 → "38M", 5779 → "5.8k".
pub fn short_count(n: u64) -> String {
    let f = n as f64;
    match n {
        0..=999 => n.to_string(),
        1_000..=9_999 => format!("{:.1}k", f / 1e3),
        10_000..=999_999 => format!("{:.0}k", f / 1e3),
        1_000_000..=9_999_999 => format!("{:.1}M", f / 1e6),
        _ => format!("{:.0}M", f / 1e6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_short() {
        assert_eq!(short_count(512), "512");
        assert_eq!(short_count(5779), "5.8k");
        assert_eq!(short_count(313_685), "314k");
        assert_eq!(short_count(5_779_652), "5.8M");
        assert_eq!(short_count(38_343_843), "38M");
    }

}
