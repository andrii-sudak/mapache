//! Autosave and crash recovery. Layers with pending OSM changes are
//! written every minute (once editing pauses) as JOSM-style .osm files,
//! which keep new, modified and deleted objects, next to a small JSON
//! with the layer's name and source. A clean exit removes them; at start,
//! files left by a session that is no longer running are offered back.
//!
//! The writing happens on a thread of its own, from a copy of the layers'
//! objects (`DataSet::copy_for_writing`), so a big layer doesn't stop the
//! interface; one write at a time.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mapache_core::DataSet;
use mapache_editor::Editor;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use crate::i18n::{tr, trf};

/// Interval (MAPACHE_AUTOSAVE_SECS overrides it, for tests).
fn every() -> Duration {
    Duration::from_secs(std::env::var("MAPACHE_AUTOSAVE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(60))
}
/// Bigger layers (country extracts) are not autosaved: writing them takes
/// seconds and they are usually opened from a file anyway.
const MAX_NODES: usize = 3_000_000;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Meta {
    pub name: String,
    /// Where the layer came from (opened file), if anywhere.
    pub source: Option<PathBuf>,
    pub changes: usize,
    /// Seconds since the Unix epoch.
    pub saved: u64,
    pub pid: u32,
}

/// An autosave that can be recovered.
#[derive(Clone, Debug)]
pub struct Found {
    pub osm: PathBuf,
    pub meta: Meta,
}

/// One layer to write: its uid, data generation, objects and description.
struct Snapshot {
    uid: u64,
    generation: u64,
    ds: DataSet,
    meta: Meta,
}

/// A write on its way: each layer's uid, generation and how it went.
struct Running {
    handle: JoinHandle<Vec<(u64, u64, Result<(), String>)>>,
    /// Layers saved, uploaded or closed meanwhile: their files go again
    /// once it's done.
    forgotten: Vec<u64>,
}

pub struct Autosave {
    last_run: Instant,
    /// Layer uid → data generation last written.
    written: FxHashMap<u64, u64>,
    pub disabled: bool,
    /// Where the files go (None: no config folder).
    dir: Option<PathBuf>,
    running: Option<Running>,
}

fn dir() -> Option<PathBuf> {
    mapache_editor::config::dir().map(|d| d.join("autosave"))
}

fn files_in(dir: &Path, uid: u64) -> (PathBuf, PathBuf) {
    let stem = format!("{}-{uid}", std::process::id());
    (dir.join(format!("{stem}.osm")), dir.join(format!("{stem}.json")))
}

fn alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    if cfg!(unix) {
        std::process::Command::new("ps")
            .args(["-p", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    } else {
        false
    }
}

impl Default for Autosave {
    fn default() -> Self {
        Autosave::in_dir(dir(), std::env::var_os("MAPACHE_NO_AUTOSAVE").is_some())
    }
}

impl Autosave {
    fn in_dir(dir: Option<PathBuf>, disabled: bool) -> Self {
        Autosave { last_run: Instant::now(), written: FxHashMap::default(), disabled, dir, running: None }
    }

    /// Start writing what needs writing, if it's time, and take in a
    /// write that has finished. `idle`: editing has paused. Returns an
    /// error message to show, if any.
    pub fn tick(&mut self, editor: &Editor, idle: bool) -> Option<String> {
        let err = self.finish(false);
        if self.disabled || self.running.is_some() || !idle || self.last_run.elapsed() < every() {
            return err;
        }
        self.write(editor, err)
    }

    /// Write now what changed since the last write, and wait for it: when
    /// the app quits without its edits saved (the system quitting it),
    /// so that the last minute isn't lost.
    pub fn flush(&mut self, editor: &Editor) -> Option<String> {
        let err = self.finish(true);
        if self.disabled {
            return err;
        }
        let err = self.write(editor, err);
        self.finish(true).or(err)
    }

    /// Start writing the layers changed since the last write.
    fn write(&mut self, editor: &Editor, err: Option<String>) -> Option<String> {
        self.last_run = Instant::now();
        let live: Vec<u64> = editor.layers().iter().map(|l| l.uid).collect();
        // Layers closed since: their files go.
        let gone: Vec<u64> = self.written.keys().copied().filter(|u| !live.contains(u)).collect();
        for uid in gone {
            self.forget(uid);
        }
        let mut batch = Vec::new();
        for l in editor.layers() {
            if self.written.get(&l.uid) == Some(&l.ds.generation()) {
                continue;
            }
            // Saved to its own .osm: that file already holds everything.
            if !l.is_dirty() && l.path.as_ref().is_some_and(|p| mapache_io::is_osm_xml(p)) {
                self.forget(l.uid);
                continue;
            }
            let changes = l.ds.changes().len();
            if changes == 0 {
                self.forget(l.uid);
                continue;
            }
            if l.ds.node_count() > MAX_NODES {
                continue;
            }
            let meta = Meta {
                name: l.name.clone(),
                source: l.path.clone(),
                changes,
                saved: crate::cache::now(),
                pid: std::process::id(),
            };
            batch.push(Snapshot { uid: l.uid, generation: l.ds.generation(), ds: l.ds.copy_for_writing(), meta });
        }
        if batch.is_empty() {
            return err;
        }
        let dir = self.dir.clone();
        let handle = std::thread::spawn(move || {
            batch
                .into_iter()
                .map(|s| {
                    let r = match &dir {
                        Some(d) => write(d, &s),
                        None => Err("no config folder".to_string()),
                    };
                    (s.uid, s.generation, r)
                })
                .collect()
        });
        self.running = Some(Running { handle, forgotten: Vec::new() });
        err
    }

    /// Take in the write on its way when it's done (or, with `wait`,
    /// once it is).
    fn finish(&mut self, wait: bool) -> Option<String> {
        if !wait && !self.running.as_ref().is_some_and(|r| r.handle.is_finished()) {
            return None;
        }
        let running = self.running.take()?;
        let results = running.handle.join().unwrap_or_default();
        let mut err = None;
        for (uid, generation, r) in results {
            if running.forgotten.contains(&uid) {
                self.remove_files(uid);
                continue;
            }
            match r {
                Ok(()) => {
                    self.written.insert(uid, generation);
                }
                Err(e) => err = Some(format!("autosave failed: {e}")),
            }
        }
        err
    }

    /// The layer was saved, uploaded or closed: drop its autosave.
    pub fn forget(&mut self, uid: u64) {
        self.written.remove(&uid);
        self.remove_files(uid);
        if let Some(r) = &mut self.running {
            r.forgotten.push(uid);
        }
    }

    fn remove_files(&self, uid: u64) {
        if let Some(d) = &self.dir {
            let (a, b) = files_in(d, uid);
            let _ = std::fs::remove_file(a);
            let _ = std::fs::remove_file(b);
        }
    }

    /// Clean exit: nothing to recover (a write on its way ends first).
    pub fn clear_own(&mut self) {
        let _ = self.finish(true);
        let uids: Vec<u64> = self.written.keys().copied().collect();
        for uid in uids {
            self.forget(uid);
        }
    }
}

fn write(dir: &Path, s: &Snapshot) -> Result<(), String> {
    let (osm, json) = files_in(dir, s.uid);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    mapache_io::osm_xml::write_file(&s.ds, &osm)?;
    let meta = serde_json::to_string_pretty(&s.meta).map_err(|e| e.to_string())?;
    mapache_io::atomic::write_bytes(&json, mapache_io::atomic::Keep::Durable, meta.as_bytes())
}

/// Autosaves left by sessions that are no longer running, newest first.
pub fn recoverable() -> Vec<Found> {
    let Some(d) = dir() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&d) else { return Vec::new() };
    let mut out: Vec<Found> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|json| {
            let meta: Meta = serde_json::from_str(&std::fs::read_to_string(&json).ok()?).ok()?;
            let osm = json.with_extension("osm");
            (osm.is_file() && !alive(meta.pid)).then_some(Found { osm, meta })
        })
        .collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.meta.saved));
    out
}

pub fn discard(f: &Found) {
    let _ = std::fs::remove_file(&f.osm);
    let _ = std::fs::remove_file(f.osm.with_extension("json"));
}

/// "3 min ago", "yesterday 18:20"-ish, without a time zone database.
pub fn ago(saved: u64) -> String {
    let now = crate::cache::now();
    let s = now.saturating_sub(saved);
    match s {
        0..=59 => tr("just now").to_string(),
        60..=3599 => trf("{n} min ago", &[("n", &(s / 60))]),
        3600..=86399 => trf("{n} h ago", &[("n", &(s / 3600))]),
        _ => crate::i18n::trn("{n} day ago", "{n} days ago", (s / 86400) as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"<osm version="0.6">
      <node id="1" version="2" lat="40.1" lon="-3.7" user="ana" uid="7"><tag k="name" v="A &amp; B"/></node>
      <node id="-1" lat="40.2" lon="-3.8"/>
      <way id="-2"><nd ref="1"/><nd ref="-1"/><tag k="highway" v="path"/></way>
      <relation id="-3"><member type="way" ref="-2" role="outer"/><tag k="type" v="route"/></relation>
    </osm>"#;

    fn editor() -> Editor {
        let (ds, _) = mapache_io::osm_xml::read(DATA.as_bytes()).unwrap();
        let mut ed = Editor::new();
        ed.add_layer(mapache_editor::Layer::new("work", ds, None));
        ed
    }

    #[test]
    fn the_copy_writes_the_same_file() {
        let ed = editor();
        let ds = &ed.layer().unwrap().ds;
        let (mut a, mut b) = (Vec::new(), Vec::new());
        mapache_io::osm_xml::write(ds, &mut a).unwrap();
        mapache_io::osm_xml::write(&ds.copy_for_writing(), &mut b).unwrap();
        assert_eq!(String::from_utf8(a).unwrap(), String::from_utf8(b).unwrap());
    }

    #[test]
    fn layers_are_written_in_the_background_one_write_at_a_time() {
        let d = std::env::temp_dir().join(format!("mapache-autosave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let ed = editor();
        let uid = ed.layer().unwrap().uid;
        let mut a = Autosave::in_dir(Some(d.clone()), false);
        let (osm, json) = files_in(&d, uid);
        // While a write is on its way (however long it takes), no second
        // one starts.
        let (go, wait) = std::sync::mpsc::channel::<()>();
        a.running = Some(Running { handle: std::thread::spawn(move || wait.recv().map_or_else(|_| Vec::new(), |_| Vec::new())), forgotten: Vec::new() });
        a.last_run -= every();
        assert_eq!(a.tick(&ed, true), None);
        assert!(!a.running.as_ref().unwrap().handle.is_finished());
        go.send(()).unwrap();
        assert_eq!(a.finish(true), None);
        assert!(!osm.exists() && a.written.is_empty());
        // Then this layer's.
        a.last_run -= every();
        assert_eq!(a.tick(&ed, true), None);
        assert!(a.running.is_some());
        assert_eq!(a.finish(true), None);
        let (back, _) = mapache_io::osm_xml::read_file(&osm).unwrap();
        assert_eq!(back.live_counts(), (2, 1, 1));
        assert!(std::fs::read_to_string(&json).unwrap().contains("\"work\""));
        assert_eq!(a.written.get(&uid), Some(&ed.layer().unwrap().ds.generation()));
        // Written already: nothing to do until the data changes.
        a.last_run -= every();
        let _ = a.tick(&ed, true);
        assert!(a.running.is_none());
        // A layer saved while its write was on the way leaves no file.
        a.written.clear();
        a.last_run -= every();
        let _ = a.tick(&ed, true);
        a.forget(uid);
        assert_eq!(a.finish(true), None);
        assert!(!osm.exists() && !json.exists());
        assert!(a.written.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
