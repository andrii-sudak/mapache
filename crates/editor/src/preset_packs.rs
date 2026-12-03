//! The user's preset packs: JOSM preset files (XML) or Mapache packs
//! (JSON), kept as they came in `<config>/presets/` (so a change of
//! language reads their translations again), plus which packs are off
//! (`off.json`, built-in ones too).

use std::path::PathBuf;

use mapache_presets::Pack;

pub fn dir() -> Option<PathBuf> {
    crate::config::dir().map(|d| d.join("presets"))
}

/// A pack from a file's text: JOSM's XML or Mapache's JSON. `hint` (a
/// file name) gives a JOSM pack its id. Returns the pack, how many items
/// were left out, and the extension to keep the file under.
pub fn read(text: &str, hint: &str, lang: &str) -> Result<(Pack, usize, &'static str), String> {
    if text.trim_start().starts_with('<') {
        let id = slug(hint);
        let i = mapache_presets::josm::import(text, if id.is_empty() { "presets" } else { &id }, lang)?;
        Ok((i.pack, i.skipped, "xml"))
    } else {
        let p = Pack::from_json(text).map_err(|e| format!("not a JOSM presets file nor a Mapache pack: {e}"))?;
        if !safe_id(&p.id) {
            return Err(format!("the pack's id {0:?} can't name a file (letters, digits, - and _ only)", p.id));
        }
        Ok((p, 0, "json"))
    }
}

use mapache_io::url::safe_id;

/// Keep a pack's file (replacing one with the same id).
pub fn save(id: &str, ext: &str, text: &str) -> Result<PathBuf, String> {
    if !safe_id(id) {
        return Err(format!("bad preset pack id {id:?}"));
    }
    let d = dir().ok_or("no config folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for old in ["xml", "json"] {
        let _ = std::fs::remove_file(d.join(format!("{id}.{old}")));
    }
    let path = d.join(format!("{id}.{ext}"));
    mapache_io::atomic::write_bytes(&path, mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    Ok(path)
}

pub fn remove(id: &str) -> bool {
    let Some(d) = dir().filter(|_| safe_id(id)) else { return false };
    let mut gone = false;
    for ext in ["xml", "json"] {
        gone |= std::fs::remove_file(d.join(format!("{id}.{ext}"))).is_ok();
    }
    gone
}

/// The packs kept, read in `lang`; files that no longer read are skipped
/// (and said on stderr).
pub fn load(lang: &str) -> Vec<Pack> {
    let Some(d) = dir() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&d) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "xml" || x == "json") && p.file_stem().is_some_and(|s| s != "off")).collect();
    paths.sort();
    let mut out = Vec::new();
    for p in paths {
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| read(&t, &stem, lang)) {
            Ok((pack, _, _)) => out.push(pack),
            Err(e) => eprintln!("preset pack {}: {e}", p.display()),
        }
    }
    out
}

/// Packs turned off, by id.
pub fn off() -> Vec<String> {
    dir().and_then(|d| crate::config::read_file(&d.join("off.json"), false)).unwrap_or_default()
}

pub fn set_off(ids: &[String]) -> Result<(), String> {
    crate::config::write_json(&dir().ok_or("no config folder")?.join("off.json"), ids, false)
}

fn slug(s: &str) -> String {
    mapache_io::url::file_slug(s, &[".xml", ".json"], "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_id_names_no_other_file() {
        let pack = |id: &str| format!(r#"{{"id":{id:?},"name":"x","version":"1","presets":[]}}"#);
        assert!(read(&pack("transport"), "", "en").is_ok());
        for bad in ["../../settings", "/Users/x/data", "..", "a/b", "a\\b", ""] {
            assert!(read(&pack(bad), "", "en").is_err(), "{bad}");
            assert!(save(bad, "json", "{}").is_err(), "{bad}");
            assert!(!remove(bad));
        }
    }
}
