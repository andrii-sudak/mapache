//! Installed packs: `ontologies/<id>/pack.json` in the config folder (the
//! converted form), the original and its mapping file beside it when it
//! was converted, `installed.json` (where it came from, when, its
//! licence, what the conversion didn't understand), and
//! `ontologies/enabled.json`, the ids turned on. Kept apart from
//! settings.json, as preset packs are, so the module writes them without
//! racing the app's settings.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::pack::{safe_id, Pack};

/// The packs' folder in the config folder.
pub fn dir() -> Option<PathBuf> {
    mapache_editor::config::dir().map(|d| d.join("ontologies"))
}

/// Where an installed pack came from.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Installed {
    /// A file, an address, or `generated:wiki` / `generated:presets`.
    pub source: String,
    pub version: String,
    /// Seconds since the epoch.
    pub date: i64,
    pub licence: String,
    /// The catalog entry it was installed from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
    /// What the conversion didn't understand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub report: Vec<String>,
}

/// What comes with a pack besides itself.
#[derive(Default)]
pub struct Extra<'a> {
    pub catalog: Option<&'a str>,
    /// Files kept beside it (the original, its mapping): name, text.
    pub files: Vec<(String, &'a str)>,
    pub report: Vec<String>,
}

use mapache_core::timestamp::now;

/// Keep a pack (replacing one with its id).
pub fn install(root: &Path, pack: &Pack, source: &str, extra: Extra) -> Result<(), String> {
    if !safe_id(&pack.id) {
        return Err(format!("bad pack id {:?}", pack.id));
    }
    let d = root.join(&pack.id);
    // A pack installed again starts clean (an old original goes).
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    for (name, text) in &extra.files {
        mapache_io::atomic::write_bytes(&d.join(name), mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    }
    let text = serde_json::to_string(pack).map_err(|e| e.to_string())?;
    mapache_io::atomic::write_bytes(&d.join("pack.json"), mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    let meta = Installed { source: source.to_string(), version: pack.version.clone(), date: now(), licence: pack.licence.clone(), catalog: extra.catalog.map(str::to_string), report: extra.report };
    mapache_editor::config::write_json(&d.join("installed.json"), &meta, false)
}

pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    if !safe_id(id) {
        return Err(format!("bad pack id {id:?}"));
    }
    let d = root.join(id);
    if !d.join("pack.json").exists() {
        return Err(format!("no ontology pack {id}"));
    }
    std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    set_enabled(root, id, false)
}

/// The installed packs, each with where it came from (those that can't
/// be read are left out, with why).
pub fn installed(root: &Path) -> (Vec<(Pack, Installed)>, Vec<String>) {
    let mut out = Vec::new();
    let mut errs = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else { return (out, errs) };
    let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.join("pack.json").is_file()).collect();
    dirs.sort();
    for d in dirs {
        let text = match std::fs::read_to_string(d.join("pack.json")) {
            Ok(t) => t,
            Err(e) => {
                errs.push(format!("{}: {e}", d.display()));
                continue;
            }
        };
        match Pack::parse(&text) {
            Ok(p) => {
                let meta = mapache_editor::config::read_file(&d.join("installed.json"), false).unwrap_or_default();
                out.push((p, meta));
            }
            Err(e) => errs.push(format!("{}: {e}", d.display())),
        }
    }
    (out, errs)
}

pub fn enabled(root: &Path) -> Vec<String> {
    mapache_editor::config::read_file(&root.join("enabled.json"), false).unwrap_or_default()
}

pub fn set_enabled(root: &Path, id: &str, on: bool) -> Result<(), String> {
    let mut ids = enabled(root);
    ids.retain(|x| x != id);
    if on {
        ids.push(id.to_string());
    }
    mapache_editor::config::write_json(&root.join("enabled.json"), &ids, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::tests::EXAMPLE;

    #[test]
    fn install_enable_remove() {
        let root = std::env::temp_dir().join(format!("mapache-onto-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let p = Pack::parse(EXAMPLE).unwrap();
        install(&root, &p, "example.json", Extra { files: vec![("original.json".into(), "{}")], report: vec!["x".into()], ..Default::default() }).unwrap();
        assert!(root.join(&p.id).join("original.json").is_file());
        let (got, errs) = installed(&root);
        assert!(errs.is_empty());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, p);
        assert_eq!(got[0].1.source, "example.json");
        assert_eq!(got[0].1.report, ["x"]);
        set_enabled(&root, &p.id, true).unwrap();
        set_enabled(&root, &p.id, true).unwrap();
        assert_eq!(enabled(&root), vec![p.id.clone()], "once");
        remove(&root, &p.id).unwrap();
        assert!(installed(&root).0.is_empty() && enabled(&root).is_empty());
        assert!(remove(&root, "../x").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
