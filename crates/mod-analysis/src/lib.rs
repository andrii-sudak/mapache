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

pub fn in_bbox(ds: &DataSet, b: &BBox) -> Vec<Prim> {
    measure::objects(ds, mapache_mod_ontology::spatial::around(ds, b).into_iter())
}

pub fn is_area(ds: &DataSet, p: Prim) -> bool {
    match p {
        Prim::Way(w) => ds.way(w).is_ring(),
        Prim::Relation(r) => mapache_core::multipolygon::is_multipolygon(ds, r),
        Prim::Node(_) => false,
    }
}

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
