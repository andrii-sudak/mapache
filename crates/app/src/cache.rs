//! Small JSON caches in the config folder's `cache/` (taginfo answers,
//! wiki cards): read whole at first use, written whole (`io::atomic`), so a
//! quit mid-write leaves the last good one and not broken JSON.

use serde::de::DeserializeOwned;
use serde::Serialize;

/// Seconds since the epoch, to date entries.
pub fn now() -> u64 {
    mapache_core::timestamp::now().max(0) as u64
}

/// How long answers fetched from outside (taginfo, the wiki) are kept.
const KEEP_SECS: u64 = 14 * 24 * 3600;

/// Whether an entry dated `at` is still fresh.
pub fn fresh(at: u64) -> bool {
    now().saturating_sub(at) < KEEP_SECS
}

fn path(name: &str) -> Option<std::path::PathBuf> {
    mapache_editor::config::cache_dir().map(|d| d.join(name))
}

/// Whether the cache file `file` is an earlier version of `current`
/// ("wiki.json" or "wiki-2.json" of "wiki-3.json"): same name before its
/// number, any other number or none.
fn earlier_version(file: &str, current: &str) -> bool {
    let stem = |f: &str| -> Option<String> {
        let f = f.strip_suffix(".json")?;
        Some(match f.rsplit_once('-') {
            Some((s, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => s.to_string(),
            _ => f.to_string(),
        })
    };
    file != current && stem(file).is_some() && stem(file) == stem(current)
}

/// Delete the earlier versions of the cache `current` (a cache whose
/// format changed is kept under a new name; the old file would stay
/// forever).
pub fn drop_earlier(current: &str) {
    let Some(dir) = mapache_editor::config::cache_dir() else { return };
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    for e in rd.flatten() {
        if e.file_name().to_str().is_some_and(|f| earlier_version(f, current)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The cache `name` (empty when missing or unreadable).
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    path(name).and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Keep `value` as the cache `name` (a cache: a failure is let go).
pub fn save<T: Serialize>(name: &str, value: &T) {
    let (Some(f), Ok(json)) = (path(name), serde_json::to_vec(value)) else { return };
    mapache_io::atomic::write_cache(&f, &json);
}

/// A key for what `v` holds (to tell whether something drawn or worked
/// out must be made again): equal values, equal keys, in one run.
pub fn hash_of(v: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_versions_of_a_cache() {
        assert!(earlier_version("wiki.json", "wiki-3.json"));
        assert!(earlier_version("wiki-2.json", "wiki-3.json"));
        assert!(!earlier_version("wiki-3.json", "wiki-3.json"));
        assert!(!earlier_version("wiki-pack.json", "wiki-3.json"), "another name, not a version");
        assert!(!earlier_version("taginfo.json", "wiki-3.json"));
        assert!(!earlier_version("wiki-2.json.tmp", "wiki-3.json"));
    }
}
