//! `wikidata=*` checked against its item, for objects you edited: an
//! item that doesn't exist or was merged, one that isn't a place (a
//! person, a name, a Wikimedia page, a species, a brand: those go in
//! other keys), one far from the object, and one whose kind Wikidata
//! tags differently in OSM. The facts come from Wikidata (looked up by
//! the editor, `set_wikidata`); unknown items aren't checked.

use std::sync::{Arc, RwLock};

use mapache_core::{BBox, DataSet, LatLon, Prim};
use serde_json::json;

use crate::{Fix, Issue, Severity};

/// What Wikidata says about an item (see `mapache_io::wikidata::Facts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemFacts {
    pub exists: bool,
    pub redirect: Option<String>,
    /// Its kinds (P31).
    pub classes: Vec<String>,
    /// (lat, lon) of its coordinates (P625).
    pub coords: Vec<(f64, f64)>,
    /// OSM tags or keys Wikidata gives its kinds (P1282), and its kinds'
    /// broader kinds.
    pub tags: Vec<String>,
    pub broader_tags: Vec<String>,
}

/// The facts about an item, when known.
pub type WikidataLookup = Arc<dyn Fn(&str) -> Option<ItemFacts> + Send + Sync>;

static LOOKUP: RwLock<Option<WikidataLookup>> = RwLock::new(None);

/// Check `wikidata` tags against these facts (None: no check).
pub fn set_wikidata(f: Option<WikidataLookup>) {
    if let Ok(mut l) = LOOKUP.write() {
        *l = f;
    }
}

pub(crate) fn lookup() -> Option<WikidataLookup> {
    LOOKUP.read().ok().and_then(|l| l.clone())
}

/// An item this far from its object (the nearest of its coordinates to
/// the object's bounds) is likely another one.
pub const FAR_KM: f64 = 10.0;

/// Kinds of things that aren't the place itself, and where they go.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NotAPlace {
    Person,
    Name,
    Page,
    Taxon,
    Chain,
}

fn not_a_place(class: &str) -> Option<NotAPlace> {
    Some(match class {
        "Q5" => NotAPlace::Person,
        // given name, family name, male and female given name
        "Q202444" | "Q101352" | "Q12308941" | "Q11879590" => NotAPlace::Name,
        // disambiguation page, list, category, template
        "Q4167410" | "Q13406463" | "Q4167836" | "Q11266439" => NotAPlace::Page,
        "Q16521" => NotAPlace::Taxon,
        // brand; retail, supermarket, restaurant, fast food, café and hotel
        // chains; business, enterprise, public company, corporation
        "Q431289" | "Q507619" | "Q18043413" | "Q18534542" | "Q18509232" | "Q76212517" | "Q1631129" | "Q4830453" | "Q6881511" | "Q891723" | "Q167037" => NotAPlace::Chain,
        _ => return None,
    })
}

/// Keys whose values Wikidata and OSM split differently (place=city for a
/// "municipality of Spain", shop types): the key alone has to match.
const LOOSE_KEYS: &[&str] = &["place", "building", "boundary", "shop"];

/// Keys of places that a brand or chain has branches of.
const BRANCH_KEYS: &[&str] = &["shop", "amenity", "tourism", "leisure", "craft", "healthcare"];

fn has_tag(ds: &DataSet, p: Prim, t: &str) -> bool {
    match t.split_once('=') {
        Some((k, v)) => ds.tag(p, k) == Some(v) || (LOOSE_KEYS.contains(&k) && ds.tag(p, k).is_some()),
        None => ds.tag(p, t).is_some(),
    }
}

/// Metres from a point to the nearest point of a box (0 inside).
fn to_bounds(b: &BBox, lat: f64, lon: f64) -> f64 {
    let at = LatLon::from_degrees(lat, lon);
    let near = LatLon { lat: at.lat.clamp(b.min.lat, b.max.lat), lon: at.lon.clamp(b.min.lon, b.max.lon) };
    mapache_core::measure::distance(at, near)
}

/// Moving the item to the key it belongs in: the change, when that key is
/// free (or already says the same).
fn move_to(ds: &DataSet, p: Prim, id: &str, key: &'static str, label: &'static str) -> Option<Fix> {
    match ds.tag(p, key) {
        Some(v) if v != id => None,
        Some(_) => crate::set_tags_fix(json!({ "wikidata": null }), "Remove wikidata"),
        None => crate::set_tags_fix(json!({ "wikidata": null, key: id }), label),
    }
}

pub(crate) fn check(ds: &DataSet, p: Prim, facts: &dyn Fn(&str) -> Option<ItemFacts>, issues: &mut Vec<Issue>) {
    let Some(id) = ds.tag(p, "wikidata") else { return };
    let Some(f) = facts(id) else { return };
    let issue = |severity, code, message: &str, detail: String, fix| crate::issue(severity, code, message, detail, vec![p], fix);
    if !f.exists {
        issues.push(issue(Severity::Warning, "wikidata_missing", "Wikidata item that doesn't exist", format!("{id} was deleted, or never existed"), None));
        return;
    }
    if let Some(to) = &f.redirect {
        let fix = crate::set_tags_fix(json!({ "wikidata": to }), "Use the item it was merged into");
        issues.push(issue(Severity::Info, "wikidata_redirect", "Wikidata item merged into another", format!("{id} is now {to}"), fix));
        return;
    }
    // Not a place: only when every kind it has says so.
    let kinds: Vec<Option<NotAPlace>> = f.classes.iter().map(|c| not_a_place(c)).collect();
    if let Some(Some(first)) = kinds.first()
        && kinds.iter().all(|k| k.is_some())
    {
        let tribute = ds.tag(p, "historic").is_some_and(|v| v == "memorial" || v == "monument") || ds.tag(p, "tourism") == Some("artwork") || ds.tag(p, "memorial").is_some();
        let (message, detail, fix) = match first {
            NotAPlace::Person if tribute => ("Wikidata item is a person", format!("{id} is a person, so who it honours goes in subject:wikidata"), move_to(ds, p, id, "subject:wikidata", "Move to subject:wikidata")),
            NotAPlace::Person => ("Wikidata item is a person", format!("{id} is a person, so who the name honours goes in name:etymology:wikidata"), move_to(ds, p, id, "name:etymology:wikidata", "Move to name:etymology:wikidata")),
            NotAPlace::Name => ("Wikidata item is a name", format!("{id} is a given or family name, not this place"), None),
            NotAPlace::Page => ("Wikidata item is a Wikimedia page", format!("{id} is a disambiguation page, list or category, not this place"), None),
            NotAPlace::Taxon => ("Wikidata item is a species", format!("{id} is a species or other taxon, so it goes in species:wikidata"), move_to(ds, p, id, "species:wikidata", "Move to species:wikidata")),
            NotAPlace::Chain if BRANCH_KEYS.iter().any(|k| ds.tag(p, k).is_some()) && ds.tag(p, "office").is_none() => {
                ("Wikidata item is a brand or chain", format!("{id} is a brand or company, so its places take it in brand:wikidata"), move_to(ds, p, id, "brand:wikidata", "Move to brand:wikidata"))
            }
            // A company's own office or building may be it.
            NotAPlace::Chain => return,
        };
        issues.push(issue(Severity::Warning, "wikidata_not_a_place", message, detail, fix));
        return;
    }
    // Far away.
    let b = ds.bbox_of(&[p]);
    if !b.is_empty()
        && let Some(km) = f.coords.iter().map(|&(lat, lon)| to_bounds(&b, lat, lon) / 1000.0).reduce(f64::min)
        && km > FAR_KM
    {
        let km = format!("{km:.0}");
        issues.push(issue(Severity::Warning, "wikidata_far", "Far from its Wikidata item", format!("{id} is {km} km away"), None));
    }
    // A kind Wikidata tags otherwise: none of its kinds' tags here (their
    // broader kinds' count by key).
    if f.tags.is_empty() && f.broader_tags.is_empty() {
        return;
    }
    let key = |t: &String| t.split_once('=').map_or(t.clone(), |(k, _)| k.to_string());
    if f.tags.iter().any(|t| has_tag(ds, p, t)) || f.broader_tags.iter().any(|t| ds.tag(p, &key(t)).is_some()) {
        return;
    }
    let wanted: Vec<&String> = if f.tags.is_empty() { f.broader_tags.iter().collect() } else { f.tags.iter().collect() };
    // "a or b or c", nested so each part translates.
    let list = wanted.iter().take(3).rev().fold(String::new(), |rest, w| if rest.is_empty() { w.to_string() } else { format!("{w} or {rest}") });
    issues.push(issue(Severity::Info, "wikidata_kind", "Tags unlike its Wikidata item's", format!("{id} is a kind of thing OSM tags {list}"), None));
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{Meta, NodeIdx};
    use std::collections::HashMap;

    fn node(ds: &mut DataSet, id: i64, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
        let t = ds.make_tags(tags.iter().copied());
        ds.load_node(Meta { id, ..Default::default() }, t, LatLon::from_degrees(lat, lon))
    }

    fn facts() -> HashMap<&'static str, ItemFacts> {
        let item = |classes: &[&str], coords: Vec<(f64, f64)>, tags: &[&str], broader: &[&str]| ItemFacts {
            exists: true,
            redirect: None,
            classes: classes.iter().map(|s| s.to_string()).collect(),
            coords,
            tags: tags.iter().map(|s| s.to_string()).collect(),
            broader_tags: broader.iter().map(|s| s.to_string()).collect(),
        };
        HashMap::from([
            ("Q1", ItemFacts::default()),
            ("Q2", ItemFacts { exists: true, redirect: Some("Q3".into()), ..Default::default() }),
            ("Q42", item(&["Q5"], vec![], &[], &[])),
            ("Q377705", item(&["Q18043413"], vec![], &[], &[])),
            ("Q4", item(&["Q4167410"], vec![], &[], &[])),
            ("Q179199", item(&["Q24699794", "Q33506"], vec![(43.26883, -2.934099)], &["building=museum", "tourism=museum"], &["building=yes"])),
            ("Q2807", item(&["Q2074737"], vec![(40.416944, -3.703333)], &[], &["place=municipality"])),
            ("Q16970", item(&["Q16970"], vec![], &["amenity=place_of_worship", "building=church"], &[])),
        ])
    }

    fn found(ds: &DataSet, p: NodeIdx) -> Vec<(&'static str, String, Option<serde_json::Value>)> {
        let f = facts();
        let mut out = Vec::new();
        check(ds, Prim::Node(p), &|id: &str| f.get(id).cloned(), &mut out);
        out.into_iter().map(|i| (i.code, i.detail, i.fix.map(|f| f.params))).collect()
    }

    #[test]
    fn wikidata_against_its_item() {
        let mut ds = DataSet::new();
        let at = |ds: &mut DataSet, id, tags: &[(&str, &str)]| node(ds, id, 43.2688, -2.9341, tags);
        let gone = at(&mut ds, 1, &[("tourism", "museum"), ("wikidata", "Q1")]);
        let merged = at(&mut ds, 2, &[("tourism", "museum"), ("wikidata", "Q2")]);
        let street_node = at(&mut ds, 3, &[("highway", "bus_stop"), ("name", "Douglas Adams"), ("wikidata", "Q42")]);
        let statue = at(&mut ds, 4, &[("historic", "memorial"), ("wikidata", "Q42")]);
        let shop = at(&mut ds, 5, &[("shop", "supermarket"), ("wikidata", "Q377705")]);
        let office = at(&mut ds, 6, &[("office", "company"), ("wikidata", "Q377705")]);
        let page = at(&mut ds, 7, &[("tourism", "museum"), ("wikidata", "Q4")]);
        let museum = at(&mut ds, 8, &[("tourism", "museum"), ("wikidata", "Q179199")]);
        let far = node(&mut ds, 9, 40.0, -2.9341, &[("tourism", "museum"), ("wikidata", "Q179199")]);
        let madrid = node(&mut ds, 10, 40.4168, -3.7038, &[("place", "city"), ("wikidata", "Q2807")]);
        let bar = at(&mut ds, 11, &[("amenity", "bar"), ("wikidata", "Q16970")]);
        let unknown = at(&mut ds, 12, &[("amenity", "bar"), ("wikidata", "Q99")]);
        let named = at(&mut ds, 13, &[("highway", "bus_stop"), ("wikidata", "Q42"), ("name:etymology:wikidata", "Q42")]);
        ds.finish_load();

        assert_eq!(found(&ds, gone)[0].0, "wikidata_missing");
        let m = &found(&ds, merged)[0];
        assert_eq!((m.0, m.2.clone().unwrap()), ("wikidata_redirect", json!({ "tags": { "wikidata": "Q3" } })));
        let person = &found(&ds, street_node)[0];
        assert_eq!(person.2.clone().unwrap(), json!({ "tags": { "wikidata": null, "name:etymology:wikidata": "Q42" } }));
        assert_eq!(found(&ds, statue)[0].2.clone().unwrap(), json!({ "tags": { "wikidata": null, "subject:wikidata": "Q42" } }));
        assert_eq!(found(&ds, named)[0].2.clone().unwrap(), json!({ "tags": { "wikidata": null } }), "already there: only removed");
        assert_eq!(found(&ds, shop)[0].2.clone().unwrap(), json!({ "tags": { "wikidata": null, "brand:wikidata": "Q377705" } }));
        assert!(found(&ds, office).is_empty(), "a company's office may be the company");
        assert_eq!(found(&ds, page)[0].0, "wikidata_not_a_place");
        assert!(found(&ds, museum).is_empty());
        assert_eq!(found(&ds, far).iter().map(|i| (i.0, i.1.as_str())).collect::<Vec<_>>(), [("wikidata_far", "Q179199 is 363 km away")]);
        assert!(found(&ds, madrid).is_empty(), "place values differ between both: the key is enough");
        assert_eq!(found(&ds, bar).iter().map(|i| (i.0, i.1.as_str())).collect::<Vec<_>>(), [("wikidata_kind", "Q16970 is a kind of thing OSM tags amenity=place_of_worship or building=church")]);
        assert!(found(&ds, unknown).is_empty(), "not looked up yet");
    }
}
