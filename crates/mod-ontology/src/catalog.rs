//! The catalog of ontologies: the repository's `ontologies/` folder, kept
//! in the binary so it works offline and while the repository isn't
//! public; when `main`'s copy can be reached, it is used instead, so
//! ontologies change without a release (ADR 0011). Entries point to a
//! file in that folder or to an external original (OpenSidewalks), never
//! to a converted copy of a licence that forbids derivatives.

use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::import::Format;
use crate::pack::Text;

include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

/// The repository's `ontologies/` folder on `main`.
pub const REMOTE: &str = "https://raw.githubusercontent.com/oxcar/mapache/main/ontologies/";
pub const FORMAT: &str = "mapache-ontology-catalog/1";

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
    pub format: Format,
    /// A path in `ontologies/`, or an address.
    pub url: String,
    /// A mapping file, the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<String>,
    pub version: String,
    #[serde(default)]
    pub homepage: String,
}

/// Where the catalog in use came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// The copy built into Mapache.
    Bundled,
    /// The repository's `main`.
    Remote,
}

static CURRENT: RwLock<Option<(Arc<Catalog>, Origin)>> = RwLock::new(None);

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let c: Catalog = serde_json::from_str(text).map_err(|e| format!("not an ontology catalog: {e}"))?;
        if c.format != FORMAT {
            return Err(format!("catalog format \"{}\" isn't {FORMAT}", c.format));
        }
        Ok(c)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

/// A file of the built-in copy of `ontologies/`.
pub fn bundled_file(path: &str) -> Option<&'static str> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, t)| *t)
}

pub fn bundled() -> Catalog {
    bundled_file("catalog.json").and_then(|t| Catalog::parse(t).ok()).unwrap_or(Catalog { format: FORMAT.into(), entries: Vec::new() })
}

/// The catalog in use (the built-in one until `refresh` reaches `main`).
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

/// Fetch `main`'s catalog; on failure the one in use stays (the error
/// says why).
pub fn refresh() -> Result<Origin, String> {
    let c = Catalog::parse(&download(&format!("{REMOTE}catalog.json"))?)?;
    if let Ok(mut w) = CURRENT.write() {
        *w = Some((Arc::new(c), Origin::Remote));
    }
    Ok(Origin::Remote)
}

/// Where a fetch of `main`'s catalog stands.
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

/// `refresh` on a thread of its own (the app's buttons don't wait);
/// `done` runs when it ends (to redraw).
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

/// A file named by an entry (`url`, `mapping`): an address is downloaded;
/// a path is read from `main` when the catalog came from there (else, or
/// if that fails, from the built-in copy).
pub fn fetch(path: &str, origin: Origin) -> Result<String, String> {
    if path.starts_with("https://") || path.starts_with("http://") {
        return download(path);
    }
    if origin == Origin::Remote
        && let Ok(t) = download(&format!("{REMOTE}{path}"))
    {
        return Ok(t);
    }
    bundled_file(path).map(str::to_string).ok_or_else(|| format!("no {path} in the ontologies folder"))
}

pub fn download(url: &str) -> Result<String, String> {
    mapache_io::http::get_text_with(mapache_io::http::brief_agent(), url, 64 << 20, url)
}

/// Licences that let a pack be used and passed on without asking (CC0,
/// CC BY and BY-SA, ODbL, permissive software licences). Others (no
/// derivatives, non-commercial, unknown) are confirmed once.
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

    /// Every ontology of the repository converts, fully understood.
    #[test]
    fn repository_ontologies_convert() {
        let c = bundled();
        assert!(!c.entries.is_empty(), "catalog.json reads");
        for e in &c.entries {
            assert!(crate::pack::safe_id(&e.id), "{}", e.id);
            if e.url.starts_with("http") {
                continue;
            }
            let text = bundled_file(&e.url).unwrap_or_else(|| panic!("{}: no {}", e.id, e.url));
            let mapping = e.mapping.as_ref().map(|m| bundled_file(m).unwrap_or_else(|| panic!("{}: no {m}", e.id)));
            let (pack, report) = crate::import::import(text, e.format, &e.id, mapping).unwrap_or_else(|err| panic!("{}: {err}", e.id));
            assert!(report.is_empty(), "{}: {report:?}", e.id);
            assert_eq!(pack.licence, e.licence, "{}: the catalog and the ontology agree on the licence", e.id);
            assert_eq!(pack.version, e.version, "{}: and on the version", e.id);
        }
        // Every folder of ontologies/ has its entry.
        for (path, _) in FILES {
            if let Some((dir, _)) = path.split_once('/') {
                assert!(c.entries.iter().any(|e| e.url.starts_with(&format!("{dir}/"))), "{path} isn't in catalog.json");
            }
        }
    }
}
