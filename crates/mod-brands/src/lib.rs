//! Brands module (opt-in): the Name Suggestion Index's brands, operators,
//! transit networks and flags, offered for places. A place whose name (or
//! operator, network…) is an entry's, for its kind of place and where it
//! is, shows that entry and the tags it would set, applied when the user
//! asks; a place of a kind the index knows offers its entries there to
//! pick from. The validator points out places that lack some of their
//! entry's tags, with a fix that only adds them.
//!
//! The index is downloaded on use (`data`), not shipped; where each entry
//! exists comes from country-coder's borders (`mapache_core::borders`,
//! shipped; location sets in `places`). The app loads it in the
//! background (`set_index`); the CLI reads the cached copy on first use
//! (`load_lazily_from`).
//!
//! Where things are: the download (`data`: jsDelivr, major version 9,
//! cached a week), entries by kind of place and name (`index`), location
//! sets (`places`), the `brand_set` tool and the `brand_tags` check. The
//! app draws the panel (`brands_ui.rs`).

pub mod checks;
pub mod data;
pub mod index;
pub mod places;
pub mod tools;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{BrandChange, BrandChoice, BrandForm, Inspector, Module, ModuleInfo};

pub use index::Index;

pub struct Brands;

static INDEX: RwLock<Option<Arc<Index>>> = RwLock::new(None);
/// What the index is doing while it isn't there.
static STATUS: RwLock<String> = RwLock::new(String::new());
/// A cache folder to read the index from on first use.
static LAZY: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_index(index: Arc<Index>) {
    if let Ok(mut i) = INDEX.write() {
        *i = Some(index);
    }
}

/// The index, when loaded (or, after `load_lazily_from`, once read).
pub fn index() -> Option<Arc<Index>> {
    if let Some(i) = INDEX.read().ok().and_then(|i| i.clone()) {
        return Some(i);
    }
    let dir = LAZY.lock().ok()?.take()?;
    match data::load(&dir) {
        Ok(i) => {
            let i = Arc::new(i);
            set_index(i.clone());
            Some(i)
        }
        Err(e) => {
            set_status(e);
            None
        }
    }
}

pub fn set_status(s: impl Into<String>) {
    if let Ok(mut st) = STATUS.write() {
        *st = s.into();
    }
}

fn status() -> String {
    STATUS.read().map(|s| s.clone()).unwrap_or_default()
}

/// Read the index from this cache folder the first time it is needed
/// (if it has been downloaded there).
pub fn load_lazily_from(dir: PathBuf) {
    if data::cached(&dir)
        && let Ok(mut l) = LAZY.lock()
    {
        *l = Some(dir);
    }
}

/// Keys of the places the index is mostly about: while it loads, these
/// get the panel saying so.
const LIKELY: &[&str] = &["shop", "amenity", "craft", "office", "healthcare", "tourism", "leisure"];

fn choice(it: &index::Item) -> BrandChoice {
    BrandChoice { id: it.id.clone(), name: it.name.clone(), kind: it.kind.label().into(), wikidata: it.wikidata().map(str::to_string) }
}

/// The panel for one selected place.
pub fn inspect(ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
    let [p] = sel else { return None };
    let p = *p;
    // Real brands belong on a map of real places (ADR 0027): elsewhere,
    // for a place that might have one, why there are none.
    if !mapache_io::osm_auth::on_earth(ds.server.as_deref()) {
        if !LIKELY.iter().any(|k| ds.tag(p, k).is_some()) {
            return None;
        }
        return Some(Inspector {
            title: "Brand".into(),
            summary: String::new(),
            rows: vec![mapache_editor::module::Row::new("info", "No brands: this map isn't of real places", mapache_editor::module::Status::Info, Vec::new())],
            ..Default::default()
        });
    }
    let form = match index() {
        None => {
            if !LIKELY.iter().any(|k| ds.tag(p, k).is_some()) {
                return None;
            }
            let st = status();
            BrandForm { status: if st.is_empty() { "Loading the brand index…".into() } else { st }, matched: None, changes: vec![], options: vec![], action: "tool.brand_set".into() }
        }
        Some(idx) => {
            let matched = idx.matches(ds, p).into_iter().next();
            // Nothing to offer where it is (a kind with brands only in
            // other countries): no panel, rather than an empty one.
            let options = idx.options(ds, p);
            if matched.is_none() && options.is_empty() {
                return None;
            }
            let changes = matched.map(|m| m.changes(ds, p).into_iter().map(|(key, from, to)| BrandChange { key, from, to }).collect()).unwrap_or_default();
            BrandForm { status: String::new(), matched: matched.map(choice), changes, options: options.into_iter().map(choice).collect(), action: "tool.brand_set".into() }
        }
    };
    Some(Inspector {
        title: "Brand".into(),
        summary: String::new(),
        brand: Some(form),
        ..Default::default()
    })
}

impl Module for Brands {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "brands", name: "Brands", description: "Brands, operators and networks of the Name Suggestion Index, offered for places and applied when you choose", opt_in: true, early: false }
    }

    fn earth_only(&self) -> bool {
        true
    }

    fn tools(&self) -> Vec<Box<dyn mapache_tools::Tool>> {
        vec![Box::new(tools::SetBrand)]
    }

    fn checks(&self) -> Vec<mapache_validator::Check> {
        vec![checks::check]
    }

    fn check_catalog(&self) -> Vec<(&'static str, &'static str)> {
        checks::CATALOG.to_vec()
    }

    fn inspect(&self, ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
        inspect(ds, sel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::{index as test_index, node};
    use mapache_tools::Tool;
    use serde_json::json;

    /// The test index for every test here (they share the global).
    fn with_index() {
        set_index(Arc::new(test_index()));
    }

    #[test]
    fn no_panel_where_its_kind_has_no_brands() {
        with_index();
        let mut ds = DataSet::new();
        // Government offices: the index has one, in Spain only.
        let madrid = node(&mut ds, 40.42, -3.70, &[("office", "government")]);
        let mexico = node(&mut ds, 19.43, -99.13, &[("office", "government")]);
        assert!(inspect(&ds, &[madrid]).is_some());
        assert!(inspect(&ds, &[mexico]).is_none());
    }

    #[test]
    fn no_real_brands_on_a_map_of_other_places() {
        with_index();
        let fic = mapache_io::osm_auth::ServerInfo { on_earth: false, ..mapache_io::osm_auth::ServerInfo::new("fic-brands", "Fictionland", "https://fic-brands.example.org", "fic-brands") };
        mapache_io::osm_auth::set_servers("test-brands", vec![fic]);
        let mut ds = DataSet::new();
        ds.server = Some("https://fic-brands.example.org".into());
        let shop = node(&mut ds, 40.42, -3.70, &[("shop", "supermarket"), ("name", "MERCADONA")]);
        let bench = node(&mut ds, 40.42, -3.70, &[("amenity", "bench")]);
        // The panel says why, without suggestions; nothing for a bench.
        let i = inspect(&ds, &[shop]).unwrap();
        assert!(i.brand.is_none() && i.rows.len() == 1);
        assert!(inspect(&ds, &[bench]).is_some(), "a place that might have one says so too");
        let mut ds2 = DataSet::new();
        ds2.server = ds.server.clone();
        let tree = node(&mut ds2, 40.42, -3.70, &[("natural", "tree")]);
        assert!(inspect(&ds2, &[tree]).is_none());
        // And the validator doesn't ask for its tags.
        let mut issues = Vec::new();
        checks::check(&ds, shop, &mut issues);
        assert!(issues.is_empty());
        mapache_io::osm_auth::set_servers("test-brands", Vec::new());
    }

    #[test]
    fn panel_fix_and_tool() {
        with_index();
        let mut ds = DataSet::new();
        let shop = node(&mut ds, 40.42, -3.70, &[("shop", "supermarket"), ("name", "MERCADONA")]);
        let bench = node(&mut ds, 40.42, -3.70, &[("amenity", "bench")]);
        let unnamed = node(&mut ds, 40.42, -3.70, &[("shop", "supermarket")]);
        assert!(inspect(&ds, &[bench]).is_none());
        let f = inspect(&ds, &[shop]).unwrap().brand.unwrap();
        assert_eq!(f.matched.as_ref().unwrap().wikidata.as_deref(), Some("Q377705"));
        assert_eq!(f.changes.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["brand", "brand:wikidata", "name"]);
        let f = inspect(&ds, &[unnamed]).unwrap().brand.unwrap();
        assert!(f.matched.is_none() && f.options.len() == 2);

        // The validator: missing tags, and a fix adding only those.
        let mut issues = Vec::new();
        checks::check(&ds, shop, &mut issues);
        assert_eq!(issues.len(), 1);
        let fix = issues[0].fix.clone().unwrap();
        let out = tools::SetBrand.run(&mut ds, &[shop], &fix.params).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.tag(shop, "brand:wikidata"), Some("Q377705"));
        assert_eq!(ds.tag(shop, "name"), Some("MERCADONA"), "the fix doesn't rewrite the name");
        let mut issues = Vec::new();
        checks::check(&ds, shop, &mut issues);
        assert!(issues.is_empty());
        // Picked in the panel: every tag of it.
        let out = tools::SetBrand.run(&mut ds, &[unnamed], &json!({ "id": "lidl-5866c3" })).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.tag(unnamed, "name"), Some("Lidl"));
        assert_eq!(ds.tag(unnamed, "brand"), Some("Lidl"));
        assert!(tools::SetBrand.run(&mut ds, &[unnamed], &json!({ "id": "nope" })).is_err());
    }
}
