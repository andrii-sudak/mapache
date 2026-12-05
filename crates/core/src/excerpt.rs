//! A copy of some objects around a place, in a data set of their own: what
//! is made from them (a 3D scene) can then be built on another thread
//! while the original goes on being edited. Every copy remembers its
//! original, so what is found in the copy points back at the editor's
//! objects.

use rustc_hash::FxHashMap;

use crate::{BBox, DataSet, Member, Prim, RelIdx, WayIdx};

pub struct Excerpt {
    pub ds: DataSet,
    /// Each copy's original.
    back: FxHashMap<Prim, Prim>,
}

impl Excerpt {
    /// The ways in `bb` that `keep` wants, the relations holding any way
    /// there that it wants, and those it wants whose members' box covers
    /// `bb` (the middle of a lake whose rings are all far away), with
    /// their members (a multipolygon's rings, relations inside it that it
    /// wants too); the ways it wants that go on from the ends of those
    /// (a bridge's next stretch, to know it stays up); the nodes in `bb`
    /// that it wants, and every node of the ways copied.
    pub fn new(ds: &DataSet, bb: &BBox, keep: impl Fn(&DataSet, Prim) -> bool) -> Excerpt {
        let mut ways: Vec<WayIdx> = Vec::new();
        let mut rels: Vec<RelIdx> = Vec::new();
        let mut seen: rustc_hash::FxHashSet<RelIdx> = Default::default();
        let wanted_rel = |r: RelIdx| ds.is_live(Prim::Relation(r)) && keep(ds, Prim::Relation(r));
        for w in ds.ways_in(bb) {
            let p = Prim::Way(w);
            if !ds.is_live(p) {
                continue;
            }
            if keep(ds, p) {
                ways.push(w);
            }
            for &r in ds.relations_of(p) {
                if !seen.contains(&r) && wanted_rel(r) {
                    seen.insert(r);
                    rels.push(r);
                }
            }
        }
        // Relations around `bb` without a member in it.
        for r in ds.relations_around(bb) {
            if !seen.contains(&r) && wanted_rel(r) {
                seen.insert(r);
                rels.push(r);
            }
        }
        // Ways going on from the ends of those wanted.
        let ends: Vec<WayIdx> = ways
            .iter()
            .flat_map(|&w| [ds.way(w).nodes.first().copied(), ds.way(w).nodes.last().copied()])
            .flatten()
            .flat_map(|n| ds.ways_of(n).collect::<Vec<_>>())
            .filter(|&o| ds.is_live(Prim::Way(o)) && keep(ds, Prim::Way(o)))
            .collect();
        ways.extend(ends);
        let mut i = 0;
        while i < rels.len() {
            for m in &ds.relation(rels[i]).members {
                match m.prim {
                    Prim::Way(w) if ds.is_live(m.prim) => ways.push(w),
                    Prim::Relation(r) if !seen.contains(&r) && wanted_rel(r) => {
                        seen.insert(r);
                        rels.push(r);
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        ways.sort();
        ways.dedup();
        let mut nodes: Vec<_> = ways.iter().flat_map(|&w| ds.way(w).nodes.iter().copied()).collect();
        nodes.extend(ds.nodes_in(bb).into_iter().filter(|&n| ds.is_live(Prim::Node(n)) && keep(ds, Prim::Node(n))));
        nodes.sort();
        nodes.dedup();
        let mut sub = DataSet::new();
        let mut back = FxHashMap::default();
        let mut node_map = FxHashMap::default();
        for n in nodes {
            let tags = sub.make_tags(ds.tag_pairs(Prim::Node(n)));
            let nn = sub.load_node(ds.meta(Prim::Node(n)), tags, ds.coord(n));
            node_map.insert(n, nn);
            back.insert(Prim::Node(nn), Prim::Node(n));
        }
        let mut way_map = FxHashMap::default();
        for w in ways {
            let tags = sub.make_tags(ds.tag_pairs(Prim::Way(w)));
            let nw = sub.load_way(ds.meta(Prim::Way(w)), tags, ds.way(w).nodes.iter().map(|n| node_map[n]).collect());
            way_map.insert(w, nw);
            back.insert(Prim::Way(nw), Prim::Way(w));
        }
        // Relations made of ways first, then those holding relations.
        rels.sort_by_key(|&r| ds.relation(r).members.iter().any(|m| matches!(m.prim, Prim::Relation(_))));
        let mut rel_map = FxHashMap::default();
        for r in rels {
            let members: Vec<(Prim, String)> = ds
                .relation(r)
                .members
                .iter()
                .filter_map(|m| {
                    let prim = match m.prim {
                        Prim::Way(w) => Prim::Way(*way_map.get(&w)?),
                        Prim::Relation(x) => Prim::Relation(*rel_map.get(&x)?),
                        Prim::Node(_) => return None,
                    };
                    Some((prim, ds.str(m.role).to_string()))
                })
                .collect();
            let members = members.into_iter().map(|(prim, role)| Member { prim, role: sub.intern(&role) }).collect();
            let tags = sub.make_tags(ds.tag_pairs(Prim::Relation(r)));
            let nr = sub.load_relation(ds.meta(Prim::Relation(r)), tags, members);
            rel_map.insert(r, nr);
            back.insert(Prim::Relation(nr), Prim::Relation(r));
        }
        sub.finish_load();
        Excerpt { ds: sub, back }
    }

    /// The original of a copy (itself if it isn't one).
    pub fn original(&self, p: Prim) -> Prim {
        self.back.get(&p).copied().unwrap_or(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LatLon, Meta};

    #[test]
    fn a_big_area_around_the_box_and_the_next_stretch_of_a_way() {
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id: i64, lat: f64, lon: f64| ds.load_node(Meta { id, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(lat, lon));
        // A lake 0.02° across of four outer ways; a box in its middle.
        let c = [(1, -0.01, -0.01), (2, -0.01, 0.01), (3, 0.01, 0.01), (4, 0.01, -0.01)].map(|(id, a, b)| node(&mut ds, id, a, b));
        let role = ds.intern("outer");
        let sides: Vec<Member> = (0..4)
            .map(|k| {
                let t = crate::Tags::default();
                let w = ds.load_way(Meta { id: 100 + k as i64, version: 1, ..Default::default() }, t, vec![c[k], c[(k + 1) % 4]]);
                Member { prim: Prim::Way(w), role }
            })
            .collect();
        let t = ds.make_tags([("type", "multipolygon"), ("natural", "water")]);
        let lake = ds.load_relation(Meta { id: 1, version: 1, ..Default::default() }, t, sides);
        // A bridge crossing the box's edge, and its next stretch beyond.
        let (a, b, d) = (node(&mut ds, 5, 0.0, -0.0005), node(&mut ds, 6, 0.0, 0.0015), node(&mut ds, 7, 0.0, 0.004));
        let t = ds.make_tags([("highway", "primary"), ("bridge", "yes")]);
        let first = ds.load_way(Meta { id: 200, version: 1, ..Default::default() }, t, vec![a, b]);
        let t = ds.make_tags([("highway", "primary"), ("bridge", "yes")]);
        let next = ds.load_way(Meta { id: 201, version: 1, ..Default::default() }, t, vec![b, d]);
        ds.finish_load();
        let bb = BBox::from_degrees(-0.001, -0.001, 0.001, 0.001);
        let e = Excerpt::new(&ds, &bb, |ds, p| ds.tag(p, "natural").is_some() || ds.tag(p, "highway").is_some());
        let rels: Vec<Prim> = e.ds.relation_indices().map(|r| e.original(Prim::Relation(r))).collect();
        assert_eq!(rels, [Prim::Relation(lake)]);
        let ways: Vec<Prim> = e.ds.way_indices().map(|w| e.original(Prim::Way(w))).collect();
        assert!(ways.contains(&Prim::Way(first)) && ways.contains(&Prim::Way(next)));
    }

    #[test]
    fn copies_what_is_wanted_and_points_back() {
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id: i64, lat: f64, lon: f64, tags: &[(&str, &str)]| {
            let t = ds.make_tags(tags.iter().copied());
            ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(lat, lon))
        };
        let a = node(&mut ds, 1, 0.0, 0.0, &[]);
        let b = node(&mut ds, 2, 0.0, 0.001, &[]);
        let c = node(&mut ds, 3, 0.001, 0.001, &[]);
        let tree = node(&mut ds, 4, 0.0005, 0.0005, &[("natural", "tree")]);
        let _far = node(&mut ds, 5, 1.0, 1.0, &[("natural", "tree")]);
        let _bench = node(&mut ds, 6, 0.0005, 0.0004, &[("amenity", "bench")]);
        let t = ds.make_tags([("highway", "residential")]);
        let road = ds.load_way(Meta { id: 10, version: 1, ..Default::default() }, t, vec![a, b, c]);
        let ring = crate::Tags::default();
        let outer = ds.load_way(Meta { id: 11, version: 1, ..Default::default() }, ring, vec![a, b, c, a]);
        let t = ds.make_tags([("type", "multipolygon"), ("landuse", "grass")]);
        let role = ds.intern("outer");
        let mp = ds.load_relation(Meta { id: 20, version: 1, ..Default::default() }, t, vec![Member { prim: Prim::Way(outer), role }]);
        ds.finish_load();
        let bb = BBox::from_degrees(-0.01, -0.01, 0.01, 0.01);
        let e = Excerpt::new(&ds, &bb, |ds, p| ds.tag(p, "highway").is_some() || ds.tag(p, "landuse").is_some() || ds.tag(p, "natural").is_some());
        let (n, w, r) = e.ds.live_counts();
        // a, b, c and the tree; the road and the ring (the multipolygon's member).
        assert_eq!((n, w, r), (4, 2, 1));
        let originals: Vec<Prim> = e.ds.ways_in(&bb).into_iter().map(|w| e.original(Prim::Way(w))).collect();
        assert!(originals.contains(&Prim::Way(road)) && originals.contains(&Prim::Way(outer)));
        let trees: Vec<Prim> = e.ds.nodes_in(&bb).into_iter().filter(|&n| e.ds.tag(Prim::Node(n), "natural").is_some()).map(|n| e.original(Prim::Node(n))).collect();
        assert_eq!(trees, [Prim::Node(tree)]);
        let rels: Vec<Prim> = e.ds.relations_of(Prim::Way(e.ds.ways_in(&bb).into_iter().find(|&w| e.original(Prim::Way(w)) == Prim::Way(outer)).unwrap())).iter().map(|&r| e.original(Prim::Relation(r))).collect();
        assert_eq!(rels, [Prim::Relation(mp)]);
    }

    #[test]
    fn relations_around_follow_edits_and_trials() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 1, ..Default::default() };
        let node = |ds: &mut DataSet, id: i64, lon: f64| ds.load_node(m(id), Default::default(), LatLon::from_degrees(0.0, lon));
        let (a, b, c) = (node(&mut ds, 1, 0.010), node(&mut ds, 2, 0.011), node(&mut ds, 3, 0.012));
        let role = ds.intern("outer");
        let w = ds.load_way(m(10), Default::default(), vec![a, b, c]);
        let t = ds.make_tags([("type", "multipolygon")]);
        let r = ds.load_relation(m(20), t, vec![Member { prim: Prim::Way(w), role }]);
        ds.finish_load();
        let here = BBox::from_degrees(-0.001, -0.001, 0.001, 0.001);
        assert!(ds.relations_around(&here).is_empty());
        // Its ring stretched to the box: found there now.
        ds.apply_all(vec![crate::Edit::Coord { node: a, coord: LatLon::from_degrees(0.0, -0.002) }]);
        assert_eq!(ds.relations_around(&here), [r]);
        // A trial taking it away and back, then another edit at the
        // trial's generation: measured again.
        let t = ds.trial_start();
        let undo = ds.apply_all(vec![crate::Edit::Coord { node: a, coord: LatLon::from_degrees(0.0, 0.010) }]);
        assert!(ds.relations_around(&here).is_empty());
        ds.apply_all(undo);
        ds.trial_end(t);
        // (The ring still reaches the box: what the trial saw is gone.)
        ds.apply_all(vec![crate::Edit::Coord { node: c, coord: LatLon::from_degrees(0.0, 0.013) }]);
        assert_eq!(ds.relations_around(&here), [r]);
    }
}
