use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::folder;
use crate::pack::{safe_id, Pack};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Installed {
    pub source: String,
    pub version: String,
    pub date: i64,
    pub licence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mapache: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reload_error: Option<String>,
}

#[derive(Default)]
pub struct Extra<'a> {
    pub catalog: Option<&'a str>,
    pub files: Vec<(String, String)>,
    pub whole: bool,
    pub originals: Vec<(String, &'a str)>,
    pub report: Vec<String>,
    pub format: Option<String>,
    pub mapping: Option<String>,
    pub modified: Option<u64>,
}

pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub(crate) fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    mapache_io::atomic::write_bytes(path, mapache_io::atomic::Keep::Durable, text.as_bytes())
}

fn checked(id: &str) -> Result<(), String> {
    if safe_id(id) { Ok(()) } else { Err(format!("bad pack id {id:?}")) }
}

pub fn install(root: &Path, pack: &Pack, source: &str, extra: Extra) -> Result<(), String> {
    checked(&pack.id)?;
    let d = root.join(&pack.id);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    if !extra.files.is_empty() {
        folder::write_files(&d, &extra.files)?;
    } else if extra.whole {
        folder::write_whole(&d, pack)?;
    } else {
        folder::write(&d, pack)?;
    }
    for (name, text) in &extra.originals {
        let p = d.join("original").join(name);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        mapache_io::atomic::write_bytes(&p, mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    }
    if !extra.report.is_empty() {
        let mut text = extra.report.join("\n");
        text.push('\n');
        mapache_io::atomic::write_bytes(&d.join("report.txt"), mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    }
    let meta = Installed {
        source: source.to_string(),
        version: pack.version.clone(),
        date: mapache_core::timestamp::now(),
        licence: pack.licence.clone(),
        catalog: extra.catalog.map(str::to_string),
        fingerprint: folder::fingerprint(&d),
        mapache: mapache_io::api::version().to_string(),
        format: extra.format,
        mapping: extra.mapping,
        modified: extra.modified,
        reload_error: None,
    };
    write_json(&d.join("installed.json"), &meta)
}

fn dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|d| d.join("pack.json").is_file()).collect();
    out.sort();
    out
}

pub fn metas(root: &Path) -> Vec<(String, Installed)> {
    dirs(root).into_iter().filter_map(|d| Some((d.file_name()?.to_str()?.to_string(), read_json(&d.join("installed.json")).unwrap_or_default()))).collect()
}

pub fn meta(root: &Path, id: &str) -> Option<Installed> {
    checked(id).ok()?;
    read_json(&root.join(id).join("installed.json"))
}

pub fn set_meta(root: &Path, id: &str, change: impl FnOnce(&mut Installed)) -> Result<(), String> {
    checked(id)?;
    let f = root.join(id).join("installed.json");
    let mut meta: Installed = read_json(&f).unwrap_or_default();
    change(&mut meta);
    write_json(&f, &meta)
}

pub fn changed(root: &Path, id: &str) -> bool {
    meta(root, id).is_some_and(|m| !m.fingerprint.is_empty() && m.fingerprint != folder::fingerprint(&root.join(id)))
}

pub fn report(root: &Path, id: &str) -> Vec<String> {
    if checked(id).is_err() {
        return Vec::new();
    }
    std::fs::read_to_string(root.join(id).join("report.txt")).map(|t| t.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

pub fn is_local(source: &str) -> bool {
    !source.is_empty() && source != "default" && source != "local" && !["http://", "https://", "catalog:", "generated:", "copy:", "extends:"].iter().any(|p| source.starts_with(p))
}

pub fn modified(files: &[&str]) -> Option<u64> {
    files
        .iter()
        .filter(|f| is_local(f))
        .map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64))
        .try_fold(0, |acc, m| m.map(|m| acc.max(m)))
}

pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    checked(id)?;
    let d = root.join(id);
    if !d.join("pack.json").exists() {
        return Err(format!("no pack {id}"));
    }
    std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    set_enabled(root, id, false)
}

pub type Broken = Vec<(String, String)>;

pub struct Read {
    pub pack: Pack,
    pub meta: Installed,
    pub changed: bool,
}

pub fn installed(root: &Path) -> (Vec<Read>, Broken) {
    let mut out = Vec::new();
    let mut errs = Vec::new();
    for d in dirs(root) {
        let id = d.file_name().and_then(|f| f.to_str()).unwrap_or_default().to_string();
        let files = folder::files(&d).unwrap_or_default();
        let meta: Installed = read_json(&d.join("installed.json")).unwrap_or_default();
        let changed = !meta.fingerprint.is_empty() && meta.fingerprint != folder::fingerprint_of(&files);
        let checked = !meta.fingerprint.is_empty() && !changed && meta.mapache == mapache_io::api::version();
        match if checked { folder::read_files(&files) } else { folder::from_files(&files) } {
            Ok(pack) => out.push(Read { pack, meta, changed }),
            Err(e) => errs.push((id, e)),
        }
    }
    (out, errs)
}

pub fn enabled(root: &Path) -> Vec<String> {
    read_json(&root.join("enabled.json")).unwrap_or_default()
}

pub fn set_enabled(root: &Path, id: &str, on: bool) -> Result<(), String> {
    let mut ids = enabled(root);
    ids.retain(|x| x != id);
    if on {
        ids.push(id.to_string());
    }
    write_json(&root.join("enabled.json"), &ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::EXAMPLE;

    #[test]
    fn install_enable_remove() {
        let root = std::env::temp_dir().join(format!("mapache-pack-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut p = Pack::parse(EXAMPLE).unwrap();
        p.name_rules();
        install(&root, &p, "example.json", Extra { originals: vec![("example.ttl".into(), "x")], report: vec!["x".into()], ..Default::default() }).unwrap();
        assert!(root.join(&p.id).join("original/example.ttl").is_file());
        let (got, errs) = installed(&root);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(got.len(), 1);
        let mut back = got[0].pack.clone();
        back.classes.sort_by(|a, b| a.id.cmp(&b.id));
        let mut want = p.clone();
        want.classes.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(back, want);
        assert_eq!(got[0].meta.source, "example.json");
        assert!(!got[0].changed && !got[0].meta.mapache.is_empty());
        assert_eq!(report(&root, &p.id), ["x"]);
        assert!(!changed(&root, &p.id));
        std::fs::write(root.join(&p.id).join("rules.json"), "[]").unwrap();
        assert!(changed(&root, &p.id) && installed(&root).0[0].changed);
        std::fs::write(root.join(&p.id).join("rules.json"), r#"[{"id":"x","when":"highway~/(/","say":"x"}]"#).unwrap();
        assert!(installed(&root).1[0].1.contains("highway~/(/"), "{:?}", installed(&root).1);
        std::fs::write(root.join(&p.id).join("rules.json"), "[]").unwrap();
        set_enabled(&root, &p.id, true).unwrap();
        set_enabled(&root, &p.id, true).unwrap();
        assert_eq!(enabled(&root), vec![p.id.clone()], "once");
        std::fs::create_dir_all(root.join("broken")).unwrap();
        std::fs::write(root.join("broken/pack.json"), "{").unwrap();
        assert_eq!(installed(&root).1[0].0, "broken");
        remove(&root, &p.id).unwrap();
        assert!(installed(&root).0.is_empty() && enabled(&root).is_empty());
        assert!(remove(&root, "../x").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
