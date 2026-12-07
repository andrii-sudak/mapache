use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::pack::Text;

include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

pub const REMOTE: &str = "https://raw.githubusercontent.com/oxcar/mapache/main/packs/";
pub const FORMAT: &str = "mapache-pack-catalog/1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub format: String,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: Text,
    #[serde(default)]
    pub description: Text,
    pub licence: String,
    #[serde(default)]
    pub attribution: String,
    pub format: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<String>,
    pub version: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Bundled,
    Remote,
}

static CURRENT: RwLock<Option<(Arc<Catalog>, Origin)>> = RwLock::new(None);

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let c: Catalog = serde_json::from_str(text).map_err(|e| format!("not a pack catalog: {e}"))?;
        if c.format != FORMAT {
            return Err(format!("catalog format \"{}\" isn't {FORMAT}", c.format));
        }
        Ok(c)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

pub fn bundled_file(path: &str) -> Option<&'static str> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, t)| *t)
}

pub fn bundled() -> Catalog {
    bundled_file("catalog.json").and_then(|t| Catalog::parse(t).ok()).unwrap_or(Catalog { format: FORMAT.into(), entries: Vec::new() })
}

pub fn current() -> (Arc<Catalog>, Origin) {
    if let Some(c) = CURRENT.read().ok().and_then(|c| c.clone()) {
        return c;
    }
    let c = (Arc::new(bundled()), Origin::Bundled);
    if let Ok(mut w) = CURRENT.write() {
        *w = Some(c.clone());
    }
    c
}

pub fn refresh() -> Result<Origin, String> {
    let c = Catalog::parse(&download(&format!("{REMOTE}catalog.json"))?)?;
    if let Ok(mut w) = CURRENT.write() {
        *w = Some((Arc::new(c), Origin::Remote));
    }
    Ok(Origin::Remote)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Refresh {
    #[default]
    Idle,
    Running,
    Failed(String),
    Done,
}

static REFRESH: RwLock<Refresh> = RwLock::new(Refresh::Idle);

pub fn refresh_state() -> Refresh {
    REFRESH.read().map(|r| r.clone()).unwrap_or_default()
}

pub fn refresh_in_background(done: impl FnOnce() + Send + 'static) {
    if refresh_state() == Refresh::Running {
        return;
    }
    if let Ok(mut r) = REFRESH.write() {
        *r = Refresh::Running;
    }
    std::thread::spawn(move || {
        let state = match refresh() {
            Ok(_) => Refresh::Done,
            Err(e) => Refresh::Failed(e),
        };
        if let Ok(mut r) = REFRESH.write() {
            *r = state;
        }
        done();
    });
}

pub fn fetch(path: &str, origin: Origin) -> Result<String, String> {
    if path.starts_with("https://") || path.starts_with("http://") {
        return download(path);
    }
    if origin == Origin::Remote
        && let Ok(t) = download(&format!("{REMOTE}{path}"))
    {
        return Ok(t);
    }
    bundled_file(path).map(str::to_string).ok_or_else(|| format!("no {path} in the packs folder"))
}

pub fn native_files(e: &Entry, origin: Origin) -> Result<Vec<(String, String)>, String> {
    match e.url.strip_suffix('/') {
        Some(_) if e.url.starts_with("http") => e.files.iter().map(|f| download(&format!("{}{f}", e.url)).map(|t| (f.clone(), t))).collect(),
        Some(_) => e.files.iter().map(|f| fetch(&format!("{}{f}", e.url), origin).map(|t| (f.clone(), t))).collect(),
        None => Ok(vec![("pack.json".to_string(), fetch(&e.url, origin)?)]),
    }
}

pub fn bundled_files(e: &Entry) -> Result<Vec<(String, String)>, String> {
    Ok(match e.url.strip_suffix('/') {
        Some(dir) => e.files.iter().map(|f| bundled_file(&format!("{dir}/{f}")).map(|t| (f.clone(), t.to_string())).ok_or_else(|| format!("no {dir}/{f} built in"))).collect::<Result<Vec<_>, _>>()?,
        None => vec![("pack.json".to_string(), bundled_file(&e.url).ok_or_else(|| format!("no {} built in", e.url))?.to_string())],
    })
}

pub fn read_bundled(e: &Entry) -> Result<crate::Pack, String> {
    crate::folder::from_files(&bundled_files(e)?)
}

pub fn download_files(e: &Entry, base: &str) -> Result<Vec<(String, String)>, String> {
    match e.url.strip_suffix('/') {
        Some(dir) => e.files.iter().map(|f| download(&format!("{base}{dir}/{f}")).map(|t| (f.clone(), t))).collect(),
        None => Ok(vec![("pack.json".to_string(), download(&format!("{base}{}", e.url))?)]),
    }
}

pub fn download(url: &str) -> Result<String, String> {
    mapache_io::http::get_text_with(mapache_io::http::brief_agent(), url, 64 << 20, url)
}

pub fn permissive(licence: &str) -> bool {
    let l = licence.trim().to_ascii_uppercase();
    if l.contains("-ND") || l.contains("-NC") || l.is_empty() {
        return false;
    }
    l.starts_with("CC0") || l.starts_with("CC-BY") || l.starts_with("ODBL") || l.starts_with("PDDL") || ["MIT", "ISC", "APACHE-2.0", "BSD-2-CLAUSE", "BSD-3-CLAUSE", "UNLICENSE"].contains(&l.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licences() {
        assert!(permissive("CC0-1.0") && permissive("CC-BY-4.0") && permissive("CC-BY-SA-2.0") && permissive("ODbL-1.0") && permissive("MIT"));
        assert!(!permissive("CC-BY-ND-4.0") && !permissive("CC-BY-NC-4.0") && !permissive("") && !permissive("Proprietary"));
    }

    #[test]
    fn repository_packs_are_listed() {
        let c = bundled();
        assert!(!c.entries.is_empty(), "catalog.json reads");
        for e in &c.entries {
            assert!(crate::pack::safe_id(&e.id), "{}", e.id);
            if e.url.starts_with("http") {
                continue;
            }
            if let Some(dir) = e.url.strip_suffix('/') {
                let have: Vec<&str> = FILES.iter().filter_map(|(p, _)| p.strip_prefix(&format!("{dir}/"))).collect();
                let mut listed: Vec<&str> = e.files.iter().map(String::as_str).collect();
                listed.sort();
                assert_eq!(listed, have, "{}: files lists the folder's", e.id);
            } else {
                assert!(bundled_file(&e.url).is_some(), "{}: no {}", e.id, e.url);
            }
            assert!(!e.default || (e.format == "native" && e.url.ends_with('/') && !e.url.starts_with("http")), "{}: a default pack is a native folder here", e.id);
            if e.format == "native" {
                let pack = read_bundled(e).unwrap_or_else(|err| panic!("{}: {err}", e.id));
                assert_eq!((pack.id.as_str(), pack.licence.as_str(), pack.version.as_str()), (e.id.as_str(), e.licence.as_str(), e.version.as_str()), "the catalog and the pack agree");
            }
        }
        for (path, _) in FILES {
            if let Some((dir, _)) = path.split_once('/') {
                assert!(c.entries.iter().any(|e| e.url.starts_with(&format!("{dir}/"))), "{path} isn't in catalog.json");
            }
        }
    }
}
