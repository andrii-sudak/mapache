//! Analysis module (opt-in, read-only): how good the loaded data is, for
//! a mapper finding what to map next. It counts the validator's issues,
//! measures how complete objects are against the enabled ontology packs'
//! classes (its profiles: it needs the ontology module), and how old
//! the data is and how many people edited it. It never writes and
//! never makes checks of its own (ADR 0013).
//!
//! Where things are: measures of an area (`measure`: objects, issues by
//! code minus ignored, completeness per pack class with required and
//! expected keys, untagged, age, editors); `analysis.*` actions
//! (`actions`); a measure compared with an earlier export (`compare`); a grid of one measure per tile z15–z17 that follows edits
//! by object fingerprints (`grid`: `LiveGrid`; drawn by
//! `MapView::draw_grid`); export to JSON, CSV, GeoJSON; coverage gaps by
//! rules and against reference layers (`coverage`,
//! `ActionContext::references`; outlined by `MapView::draw_gaps`). The
//! app's Analysis tab is `analysis_ui.rs`; profiles are packs' classes
//! (the catalog's `analysis-basics`).

pub mod actions;
pub mod compare;
pub mod coverage;
pub mod grid;
pub mod measure;

use mapache_core::{BBox, DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput, Module, ModuleInfo};
use mapache_editor::ActionSpec;
use serde_json::Value;

pub use measure::{Summary, objects as measured};

pub struct Analysis;

/// The objects in a box, as the ontology's spatial rules see it
/// (`spatial::around`), counted as measures count objects.
pub fn in_bbox(ds: &DataSet, b: &BBox) -> Vec<Prim> {
    measure::objects(ds, mapache_mod_ontology::spatial::around(ds, b).into_iter())
}

/// Whether an object can bound an area: a closed way, or a multipolygon
/// or boundary relation.
pub fn is_area(ds: &DataSet, p: Prim) -> bool {
    match p {
        Prim::Way(w) => ds.way(w).is_ring(),
        Prim::Relation(r) => mapache_core::multipolygon::is_multipolygon(ds, r),
        Prim::Node(_) => false,
    }
}

/// The objects inside an area (a closed way, a multipolygon or a
/// boundary relation): those whose place is inside it. The area itself
/// and the ways that draw it are left out. A boundary whose ways aren't
/// all downloaded has only the rings they close.
pub fn inside(ds: &DataSet, area: Prim) -> Vec<Prim> {
    let Some(b) = mapache_mod_ontology::spatial::bbox(ds, area) else { return Vec::new() };
    let own: Vec<Prim> = match area {
        Prim::Relation(r) => ds.relation(r).members.iter().map(|m| m.prim).collect(),
        _ => Vec::new(),
    };
    in_bbox(ds, &b)
        .into_iter()
        .filter(|&p| p != area && !own.contains(&p))
        .filter(|&p| ds.point_of(p).is_some_and(|q| mapache_mod_ontology::spatial::contains(ds, area, q)))
        .collect()
}

/// Whether the user set an issue aside (as the Issues tab hides it).
pub fn ignored_by(ds: &DataSet, ignored: &std::collections::BTreeSet<String>, i: &mapache_validator::Issue) -> bool {
    !ignored.is_empty() && (ignored.contains(&mapache_editor::issue_key(ds, i, true)) || ignored.contains(&mapache_editor::issue_key(ds, i, false)))
}

/// The whole data's issues (as a check of all of it gives them), with
/// what the packs find on every object: the validator's pack check looks
/// only at edited objects, and the measures are of all the data.
pub fn all_issues(ds: &DataSet, packs: &[std::sync::Arc<mapache_mod_ontology::Compiled>]) -> Vec<mapache_validator::Issue> {
    let mut v: Vec<mapache_validator::Issue> = mapache_validator::validate(ds, mapache_validator::Scope::All).into_iter().filter(|i| !i.code.starts_with("onto_")).collect();
    let tagged = mapache_mod_ontology::report::tagged(ds, ds.prims());
    v.extend(mapache_mod_ontology::checks::issues_of(ds, &tagged, packs));
    v
}

impl Module for Analysis {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "analysis", name: "Analysis", description: "How good the loaded data is, from the issues counted, how complete objects are by the ontology packs' classes, how old it is and how many edited it. Read-only; needs the Ontologies module for completeness", opt_in: true, early: true }
    }

    fn actions(&self) -> Vec<ActionSpec> {
        actions::specs()
    }

    fn run_action(&self, id: &str, p: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
        actions::run(id, p, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Member, Meta, NodeIdx};

    #[test]
    fn the_view_has_ways_crossing_it_with_no_node_in_it() {
        let mut ds = DataSet::new();
        let meta = |id| Meta { id, version: 1, ..Default::default() };
        let a = ds.load_node(meta(1), Default::default(), LatLon::from_degrees(0.5, -1.0));
        let b = ds.load_node(meta(2), Default::default(), LatLon::from_degrees(0.5, 2.0));
        let tags = ds.make_tags([("highway", "residential")]);
        let w = ds.load_way(meta(1), tags, vec![a, b]);
        // A stop area of nodes only, one of them in view: it counts too.
        let t = ds.make_tags([("public_transport", "platform")]);
        let stop = ds.load_node(meta(3), t, LatLon::from_degrees(0.5, 0.5));
        let (role, t) = (ds.intern("platform"), ds.make_tags([("type", "public_transport"), ("public_transport", "stop_area")]));
        let area = ds.load_relation(meta(1), t, vec![Member { prim: Prim::Node(stop), role }]);
        ds.finish_load();
        let got = in_bbox(&ds, &BBox::from_degrees(0.0, 0.0, 1.0, 1.0));
        assert!(got.contains(&Prim::Way(w)), "a way crossing the view with no node in it: {got:?}");
        assert!(got.contains(&Prim::Relation(area)), "a relation of nodes only: {got:?}");
    }

    #[test]
    fn packs_count_on_data_nobody_edited() {
        let pack = mapache_mod_ontology::Pack::parse(r#"{"format":"mapache-ontology/1","id":"p","name":"P","classes":[{"id":"shop","match":["shop"],"properties":{"name":{"need":"required"}}}]}"#).unwrap();
        let packs = [std::sync::Arc::new(mapache_mod_ontology::Compiled::new(pack))];
        let mut ds = DataSet::new();
        let t = ds.make_tags([("shop", "bakery")]);
        let shop = Prim::Node(ds.load_node(Meta { id: 1, version: 3, ..Default::default() }, t, LatLon::from_degrees(40.0, -3.0)));
        ds.finish_load();
        let issues = all_issues(&ds, &packs);
        assert!(issues.iter().any(|i| i.code == "onto_required" && i.prims == [shop]), "{issues:?}");
        assert!(all_issues(&ds, &[]).iter().all(|i| !i.code.starts_with("onto_")));
    }

    #[test]
    fn inside_a_boundary() {
        let mut ds = DataSet::new();
        let mut id = 0;
        let mut node = |ds: &mut DataSet, lat: f64, lon: f64, tags: &[(&str, &str)]| -> NodeIdx {
            id += 1;
            let t = ds.make_tags(tags.iter().copied());
            ds.load_node(Meta { id, ..Default::default() }, t, LatLon::from_degrees(lat, lon))
        };
        let ring: Vec<NodeIdx> = [(40.0, -3.0), (40.0, -2.99), (40.01, -2.99), (40.01, -3.0)].iter().map(|&(a, b)| node(&mut ds, a, b, &[])).collect();
        let shop = node(&mut ds, 40.005, -2.995, &[("shop", "bakery")]);
        let outside = node(&mut ds, 40.02, -2.995, &[("shop", "bakery")]);
        let mut nodes = ring.clone();
        nodes.push(ring[0]);
        let none = mapache_core::Tags::default();
        let edge = ds.load_way(Meta { id: 100, ..Default::default() }, none, nodes);
        let outer = ds.intern("outer");
        let t = ds.make_tags([("type", "boundary"), ("boundary", "administrative"), ("name", "Villa")]);
        let r = ds.load_relation(Meta { id: 200, ..Default::default() }, t, vec![Member { prim: Prim::Way(edge), role: outer }]);
        ds.finish_load();
        let rel = Prim::Relation(r);
        assert!(is_area(&ds, rel) && is_area(&ds, Prim::Way(edge)));
        assert!(!is_area(&ds, Prim::Node(shop)));
        let found = inside(&ds, rel);
        assert!(found.contains(&Prim::Node(shop)), "{found:?}");
        assert!(!found.contains(&Prim::Node(outside)));
        assert!(!found.contains(&Prim::Way(edge)) && !found.contains(&rel), "the boundary and its ways left out");
    }
}
