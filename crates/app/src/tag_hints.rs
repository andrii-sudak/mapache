//! Help while tagging, from outside the open data: the keys and values
//! the whole of OpenStreetMap uses most (taginfo), and which tags the OSM
//! wiki marks as outdated. Looked up in the background; values and wiki
//! answers are kept on disk for two weeks. Only keys and values are sent.
//! Settings → Tagging turns it off. With the wiki downloaded for
//! offline use (`tag.wiki_offline`), wiki answers come from that copy and
//! nothing is sent for them.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;
use mapache_io::taginfo::Used;
use mapache_io::wiki::Outdated;
use serde::{Deserialize, Serialize};


/// The offline copy of the wiki: loaded, being downloaded (progress
/// text), or why the last download failed.
#[derive(Default)]
struct Offline {
    pack: Option<std::sync::Arc<mapache_io::wiki_pack::Pack>>,
    /// The pack on disk was built by an older Mapache: not used until
    /// downloaded again.
    stale: bool,
    working: Option<String>,
    error: Option<String>,
}

fn offline() -> std::sync::MutexGuard<'static, Offline> {
    static O: std::sync::OnceLock<std::sync::Mutex<Offline>> = std::sync::OnceLock::new();
    O.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The offline wiki, when downloaded.
pub fn pack() -> Option<std::sync::Arc<mapache_io::wiki_pack::Pack>> {
    offline().pack.clone()
}

/// What Settings shows: when the offline copy was made, a download on
/// the way, or the last error.
pub struct OfflineStatus {
    pub data_until: Option<String>,
    pub stale: bool,
    pub working: Option<String>,
    pub error: Option<String>,
}

pub fn offline_status() -> OfflineStatus {
    let o = offline();
    OfflineStatus { data_until: o.pack.as_ref().map(|p| p.data_until.chars().take(10).collect()), stale: o.stale, working: o.working.clone(), error: o.error.clone() }
}

/// Load the offline wiki if it was downloaded (in the background: it
/// takes a moment).
pub fn load_offline() {
    let Some(path) = mapache_editor::config::wiki_pack_path().filter(|p| p.exists()) else { return };
    std::thread::spawn(move || {
        if let Ok(p) = mapache_io::wiki_pack::Pack::load(&path) {
            let mut o = offline();
            if p.version < mapache_io::wiki_pack::VERSION {
                o.stale = true;
            } else {
                o.pack = Some(std::sync::Arc::new(p));
                mapache_editor::config::use_wiki_pack(o.pack.clone());
            }
        }
    });
}

/// Download (or update) the offline wiki, or delete it.
pub fn offline_action(ctx: &egui::Context, remove: bool) {
    let Some(path) = mapache_editor::config::wiki_pack_path() else { return };
    if remove {
        let _ = std::fs::remove_file(&path);
        let mut o = offline();
        o.pack = None;
        o.stale = false;
        mapache_editor::config::use_wiki_pack(None);
        o.error = None;
        return;
    }
    {
        let mut o = offline();
        if o.working.is_some() {
            return;
        }
        o.working = Some(crate::i18n::tr("Starting…").into());
        o.error = None;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let work = mapache_editor::config::cache_dir().unwrap_or_else(std::env::temp_dir).join("wiki-download");
        let progress = |n: u64, total: Option<u64>| {
            let mb = |b: u64| format!("{:.0}", b as f64 / 1e6);
            offline().working = Some(match total {
                Some(t) => crate::i18n::trf("Downloading… {n} of {total} MB", &[("n", &mb(n)), ("total", &mb(t))]),
                None => crate::i18n::trf("Downloading… {n} MB", &[("n", &mb(n))]),
            });
            ctx.request_repaint();
        };
        let r = mapache_io::wiki_pack::build(&work, &progress).and_then(|p| p.save(&path).map(|_| p));
        let _ = std::fs::remove_dir_all(&work);
        let mut o = offline();
        o.working = None;
        match r {
            Ok(p) => {
                o.pack = Some(std::sync::Arc::new(p));
                mapache_editor::config::use_wiki_pack(o.pack.clone());
                o.stale = false;
            }
            Err(e) => o.error = Some(e),
        }
        drop(o);
        ctx.request_repaint();
    });
}
/// Values asked per key, keys per typed text.
const VALUES: usize = 40;
const KEYS: usize = 12;

enum Msg {
    Values(String, Result<Vec<Used>, String>),
    Keys(String, Result<Vec<Used>, String>),
    Outdated(Vec<String>, Result<Vec<Option<Outdated>>, String>),
}

#[derive(Default, Serialize, Deserialize)]
struct Disk {
    values: HashMap<String, (u64, Vec<Used>)>,
    outdated: HashMap<String, (u64, Option<Outdated>)>,
}

pub struct TagHints {
    /// Look things up (off: only the open data and presets are used).
    pub on: bool,
    values: HashMap<String, Option<Vec<Used>>>,
    keys: HashMap<String, Vec<Used>>,
    /// A key search is on the way (text typed meanwhile waits for it).
    keys_busy: bool,
    /// "key\tvalue" → what the wiki says (None: nothing); pending ones are
    /// missing here and in `asked`.
    outdated: HashMap<String, Option<Outdated>>,
    asked: HashSet<String>,
    disk: Option<Disk>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Default for TagHints {
    fn default() -> Self {
        let (tx, rx) = channel();
        TagHints {
            on: true,
            values: HashMap::new(),
            keys: HashMap::new(),
            keys_busy: false,
            outdated: HashMap::new(),
            asked: HashSet::new(),
            disk: None,
            tx,
            rx,
        }
    }
}

use crate::cache::now;

const CACHE: &str = "taginfo.json";

fn tag_id(key: &str, value: Option<&str>) -> String {
    format!("{key}\t{}", value.unwrap_or(""))
}

/// Keys whose values are free text (names, addresses, notes…): only the
/// key is looked up in the wiki, never what was written.
fn free_text(key: &str) -> bool {
    const PARTS: &[&str] = &["name", "addr:", "note", "description", "fixme", "source", "operator", "brand", "network", "website", "url", "email", "phone", "contact:", "wikipedia", "wikidata", "ref", "opening_hours", "date", "inscription", "image", "mapillary", "panoramax"];
    let k = key.to_lowercase();
    PARTS.iter().any(|p| k.contains(p))
}

/// A word-like value (residential, yes, bus_stop): worth a wiki lookup.
fn word_value(v: &str) -> bool {
    !v.is_empty() && v.len() <= 40 && v.starts_with(|c: char| c.is_ascii_lowercase()) && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == ':')
}

impl TagHints {
    fn disk(&mut self) -> &mut Disk {
        self.disk.get_or_insert_with(|| {
            let mut d: Disk = crate::cache::load(CACHE);
            crate::cache::drop_stale(&mut d.values);
            crate::cache::drop_stale(&mut d.outdated);
            d
        })
    }

    fn save(&mut self) {
        if let Some(d) = &self.disk {
            crate::cache::save(CACHE, d);
        }
    }

    /// Take in finished lookups.
    fn receive(&mut self) {
        let mut changed = false;
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Values(key, r) => {
                    let v = r.unwrap_or_default();
                    if !v.is_empty() {
                        self.disk().values.insert(key.clone(), (now(), v.clone()));
                        changed = true;
                    }
                    self.values.insert(key, Some(v));
                }
                Msg::Keys(typed, r) => {
                    self.keys_busy = false;
                    self.keys.insert(typed, r.unwrap_or_default());
                }
                Msg::Outdated(ids, r) => match r {
                    Ok(answers) => {
                        let t = now();
                        for (id, a) in ids.into_iter().zip(answers) {
                            self.disk().outdated.insert(id.clone(), (t, a.clone()));
                            self.outdated.insert(id, a);
                        }
                        changed = true;
                    }
                    // Offline or the wiki is down: ask again another time.
                    Err(_) => {
                        for id in ids {
                            self.asked.remove(&id);
                        }
                    }
                },
            }
        }
        if changed {
            self.save();
        }
    }

    /// The most used values of `key` (empty while they're on the way).
    pub fn values(&mut self, ctx: &egui::Context, key: &str) -> Vec<Used> {
        if !self.on || key.trim().is_empty() {
            return Vec::new();
        }
        self.receive();
        if !self.values.contains_key(key) {
            let fresh = self.disk().values.get(key).filter(|(at, _)| crate::cache::fresh(*at)).map(|(_, v)| v.clone());
            if let Some(v) = fresh {
                self.values.insert(key.to_string(), Some(v));
            } else {
                self.values.insert(key.to_string(), None);
                let key = key.to_string();
                crate::loader::reply(&self.tx, ctx, move || Msg::Values(key.clone(), mapache_io::taginfo::values(&key, VALUES)));
            }
        }
        self.values.get(key).cloned().flatten().unwrap_or_default()
    }

    /// The most used keys containing `typed` (two letters or more). One
    /// search at a time: what's typed meanwhile is searched after it.
    pub fn keys(&mut self, ctx: &egui::Context, typed: &str) -> Vec<Used> {
        let typed = typed.trim().to_lowercase();
        if !self.on || typed.chars().count() < 2 {
            return Vec::new();
        }
        self.receive();
        if let Some(k) = self.keys.get(&typed) {
            return k.clone();
        }
        if !self.keys_busy {
            self.keys_busy = true;
            let next = typed.clone();
            crate::loader::reply(&self.tx, ctx, move || Msg::Keys(next.clone(), mapache_io::taginfo::keys(&next, KEYS)));
        }
        // Meanwhile: the answer for a shorter text, narrowed down.
        (1..typed.len())
            .rev()
            .filter(|&n| typed.is_char_boundary(n))
            .find_map(|n| self.keys.get(&typed[..n]))
            .map(|k| k.iter().filter(|u| u.text.to_lowercase().contains(&typed)).cloned().collect())
            .unwrap_or_default()
    }

    /// What the wiki says about each tag (None: not outdated, or not known
    /// yet). Unknown ones are looked up together.
    pub fn outdated(&mut self, ctx: &egui::Context, tags: &[(String, Option<String>)]) -> Vec<Option<Outdated>> {
        // The offline copy answers everything, sending nothing.
        if let Some(p) = pack() {
            return tags.iter().map(|(k, v)| p.outdated(k, v.as_deref())).collect();
        }
        if !self.on {
            return vec![None; tags.len()];
        }
        self.receive();
        // Free text is never sent: those tags are looked up by key.
        let asked: Vec<(String, Option<String>)> = tags.iter().map(|(k, v)| (k.clone(), v.clone().filter(|v| !free_text(k) && word_value(v)))).collect();
        let mut missing: Vec<(String, Option<String>)> = Vec::new();
        let mut ids: Vec<String> = Vec::new();
        for (k, v) in &asked {
            let id = tag_id(k, v.as_deref());
            if self.outdated.contains_key(&id) || self.asked.contains(&id) {
                continue;
            }
            let fresh = self.disk().outdated.get(&id).filter(|(at, _)| crate::cache::fresh(*at)).map(|(_, o)| o.clone());
            if let Some(o) = fresh {
                self.outdated.insert(id, o);
                continue;
            }
            self.asked.insert(id.clone());
            ids.push(id);
            missing.push((k.clone(), v.clone()));
        }
        if !missing.is_empty() {
            crate::loader::reply(&self.tx, ctx, move || Msg::Outdated(ids, mapache_io::wiki::outdated(&missing)));
        }
        asked.iter().map(|(k, v)| self.outdated.get(&tag_id(k, v.as_deref())).cloned().flatten()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_text_stays_home() {
        assert!(free_text("name") && free_text("addr:street") && free_text("official_name:es") && free_text("ref"));
        assert!(!free_text("highway") && !free_text("surface"));
        assert!(word_value("residential") && word_value("bus_stop") && word_value("yes"));
        assert!(!word_value("Calle Mayor") && !word_value("12") && !word_value("https://x.org") && !word_value("a;b"));
    }
}
