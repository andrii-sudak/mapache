//! Small JSON caches in the config folder's `cache/` (taginfo answers,
//! wiki cards): read whole at first use, written whole (`io::atomic`), so a
//! quit mid-write leaves the last good one and not broken JSON. And
//! `Recent`, what is kept in memory up to a limit.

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

/// Forget the entries no longer fresh (dated as `fresh` reads them):
/// they would only be asked for again, and the file grew with them.
pub fn drop_stale<K, T>(entries: &mut std::collections::HashMap<K, (u64, T)>) {
    entries.retain(|_, (at, _)| fresh(*at));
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

/// What is kept in memory by key, the one used last first: past `KEEP`,
/// the oldest go (a picture's texture freed with it), so going through
/// many (pictures, photo tiles) doesn't hold them all.
pub struct Recent<K, V, const KEEP: usize> {
    order: std::collections::VecDeque<K>,
    items: std::collections::HashMap<K, V>,
}

impl<K, V, const KEEP: usize> Default for Recent<K, V, KEEP> {
    fn default() -> Self {
        Recent { order: Default::default(), items: Default::default() }
    }
}

impl<K: std::hash::Hash + Eq + Clone, V, const KEEP: usize> Recent<K, V, KEEP> {
    pub fn get<Q: std::hash::Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.items.get(key)
    }

    pub fn contains<Q: std::hash::Hash + Eq + ?Sized>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
    {
        self.items.contains_key(key)
    }

    /// Used now: the last to go.
    pub fn touch<Q: std::hash::Hash + Eq + ToOwned<Owned = K> + ?Sized>(&mut self, key: &Q)
    where
        K: std::borrow::Borrow<Q>,
    {
        self.order.retain(|k| k.borrow() != key);
        self.order.push_front(key.to_owned());
        self.trim();
    }

    /// Came in (or is on the way): counted with the rest if it wasn't yet.
    pub fn insert(&mut self, key: K, value: V) {
        if !self.order.contains(&key) {
            self.order.push_front(key.clone());
        }
        self.items.insert(key, value);
        self.trim();
    }

    /// Forgotten (to load it again); its place in line stays.
    pub fn remove<Q: std::hash::Hash + Eq + ?Sized>(&mut self, key: &Q)
    where
        K: std::borrow::Borrow<Q>,
    {
        self.items.remove(key);
    }

    fn trim(&mut self) {
        while self.order.len() > KEEP {
            if let Some(old) = self.order.pop_back() {
                self.items.remove(&old);
            }
        }
    }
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

    #[test]
    fn stale_entries_are_dropped() {
        let mut m: std::collections::HashMap<&str, (u64, u8)> = [("new", (now(), 1)), ("old", (now() - KEEP_SECS - 1, 2))].into_iter().collect();
        drop_stale(&mut m);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), ["new"]);
    }

    /// Past the limit the one looked at longest ago goes, whether it
    /// came in first or not; looking at one again keeps it.
    #[test]
    fn the_oldest_looked_at_goes() {
        let mut r = Recent::<String, _, 2>::default();
        r.insert("a".into(), 1);
        r.insert("b".into(), 2);
        r.touch("a");
        r.insert("c".into(), 3);
        assert!(r.contains("a") && r.contains("c") && !r.contains("b"));
        // Looked at before it came: it counts from then.
        r.touch("d");
        assert!(!r.contains("a"), "a went for d, on its way");
        r.insert("d".into(), 4);
        assert_eq!((r.get("c"), r.get("d")), (Some(&3), Some(&4)));
        assert_eq!(r.items.len(), 2);
        r.remove("d");
        assert!(!r.contains("d"));
    }
}
