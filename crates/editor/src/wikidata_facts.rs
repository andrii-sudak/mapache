use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use mapache_core::{DataSet, Prim};
use mapache_validator::ItemFacts;

static FACTS: RwLock<Option<HashMap<String, ItemFacts>>> = RwLock::new(None);
static ASKED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static PAUSE_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
const PAUSE: Duration = Duration::from_secs(60);

pub fn install() {
    mapache_validator::set_wikidata(Some(Arc::new(|id: &str| FACTS.read().ok()?.as_ref()?.get(id).cloned())));
}

pub fn wanted(ds: &DataSet) -> Vec<String> {
    if !mapache_io::osm_auth::on_earth(ds.server.as_deref()) {
        return Vec::new();
    }
    if PAUSE_UNTIL.lock().ok().and_then(|p| *p).is_some_and(|t| Instant::now() < t) {
        return Vec::new();
    }
    let c = ds.changes();
    let asked = ASKED.lock().ok();
    let asked = asked.as_ref().and_then(|a| a.as_ref());
    let mut out: Vec<String> = c
        .created
        .iter()
        .chain(&c.modified)
        .filter(|&&p: &&Prim| ds.is_live(p))
        .filter_map(|&p| ds.tag(p, "wikidata"))
        .filter(|id| mapache_io::wikidata::is_item_id(id) && !asked.is_some_and(|a| a.contains(*id)))
        .map(str::to_string)
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn fetch(ids: &[String]) -> Result<usize, String> {
    if let Ok(mut a) = ASKED.lock() {
        a.get_or_insert_with(HashSet::new).extend(ids.iter().cloned());
    }
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let found = match mapache_io::wikidata::facts(&refs) {
        Ok(f) => f,
        Err(e) => {
            if let Ok(mut a) = ASKED.lock()
                && let Some(a) = a.as_mut()
            {
                for id in ids {
                    a.remove(id);
                }
            }
            if let Ok(mut p) = PAUSE_UNTIL.lock() {
                *p = Some(Instant::now() + PAUSE);
            }
            return Err(e);
        }
    };
    let n = found.len();
    if let Ok(mut f) = FACTS.write() {
        let f = f.get_or_insert_with(HashMap::new);
        for (id, x) in found {
            f.insert(id, ItemFacts { exists: x.exists, redirect: x.redirect, classes: x.classes, coords: x.coords, tags: x.tags, broader_tags: x.broader_tags });
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};

    #[test]
    fn no_items_asked_on_a_map_of_other_places() {
        let fic = mapache_io::osm_auth::ServerInfo { on_earth: false, ..mapache_io::osm_auth::ServerInfo::new("fic-wd", "Fictionland", "https://fic-wd.example.org", "fic-wd") };
        mapache_io::osm_auth::set_servers("test-wikidata", vec![fic]);
        let with_item = |server: &str| {
            let mut ds = DataSet::new();
            ds.server = Some(server.into());
            let t = ds.make_tags([("amenity", "library"), ("wikidata", "Q987654321")]);
            ds.load_node(Meta { id: -1, version: 0, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0));
            wanted(&ds)
        };
        assert_eq!(with_item("https://www.openstreetmap.org"), ["Q987654321"]);
        assert!(with_item("https://fic-wd.example.org").is_empty());
        mapache_io::osm_auth::set_servers("test-wikidata", Vec::new());
    }
}
