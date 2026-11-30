//! Where objects lie, for spatial rules (`inside`, `near`): positions,
//! distances in metres and areas, without shared nodes.

use mapache_core::geodesy::segment_distance;
use mapache_core::{BBox, DataSet, LatLon, Prim};

/// The points of an object's shape: a node's position, a way's nodes
/// (a relation: its members', one level down); nodes not downloaded left
/// out.
pub fn points(ds: &DataSet, p: Prim) -> Vec<LatLon> {
    ds.points_of(p)
}

/// Segments (or a lone point) of an object's shape.
fn segments(ds: &DataSet, p: Prim) -> Vec<(LatLon, LatLon)> {
    ds.segments_of(p)
}

/// The shortest distance between two objects' shapes, in metres.
pub fn distance(ds: &DataSet, a: Prim, b: Prim) -> f64 {
    let (sa, sb) = (segments(ds, a), segments(ds, b));
    let mut best = f64::INFINITY;
    for &(p, q) in &sa {
        for &(r, s) in &sb {
            best = best.min(segment_distance(p, r, s)).min(segment_distance(q, r, s)).min(segment_distance(r, p, q)).min(segment_distance(s, p, q));
        }
    }
    best
}

/// An object's box (`DataSet::bbox_of`: nodes not downloaded left out),
/// none when it has no position.
pub fn bbox(ds: &DataSet, p: Prim) -> Option<BBox> {
    Some(ds.bbox_of(&[p])).filter(|b| !b.is_empty())
}

/// A box around an object grown by `m` metres, at least `m` everywhere
/// (`geodesy::grown`, not at one of its points: a tall object's pole
/// side would grow too little).
pub fn grown(ds: &DataSet, p: Prim, m: f64) -> Option<BBox> {
    bbox(ds, p).map(|b| mapache_core::geodesy::grown(&b, m))
}

/// The objects whose shapes come within the box: nodes in it, ways
/// crossing it, and the relations of either (a stop area of nodes
/// only counts too). The view of the Conformance and Analysis tabs.
pub fn around(ds: &DataSet, b: &BBox) -> Vec<Prim> {
    let mut v: Vec<Prim> = ds.nodes_in(b).into_iter().map(Prim::Node).collect();
    let ways = ds.ways_in(b);
    let members: Vec<Prim> = v.iter().copied().chain(ways.iter().map(|&w| Prim::Way(w))).collect();
    for p in members {
        v.extend(ds.relations_of(p).iter().map(|&r| Prim::Relation(r)));
    }
    v.extend(ways.into_iter().map(Prim::Way));
    v.sort_unstable();
    v.dedup();
    v.retain(|&q| ds.is_live(q));
    v
}

/// Whether a point lies inside an area (holes left out).
pub use mapache_core::multipolygon::area_contains as contains;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metres() {
        let a = LatLon::from_degrees(40.0, -3.0);
        let b = LatLon::from_degrees(40.0, -3.0 + 0.001);
        let q = LatLon::from_degrees(40.0001, -2.9995);
        // About 11 m north of the segment's middle.
        assert!((segment_distance(q, a, b) - 11.05).abs() < 0.1, "{}", segment_distance(q, a, b));
    }

    #[test]
    fn grown_reaches_the_pole_side_of_tall_objects() {
        use mapache_core::Meta;
        let mut ds = DataSet::new();
        let ns = [(1, 0.0), (2, 60.0)].map(|(id, lat)| ds.load_node(Meta { id, ..Default::default() }, Box::new([]), LatLon::from_degrees(lat, 0.0)));
        let w = ds.load_way(Meta { id: 1, ..Default::default() }, Box::new([]), ns.to_vec());
        let b = grown(&ds, Prim::Way(w), 1000.0).unwrap();
        // A degree east is half as long at 60° as at the equator.
        let east = mapache_core::geodesy::degree_lengths(60.0).1;
        assert!((b.max.lon() * east - 1000.0).abs() < 1.0, "{}", b.max.lon() * east);
    }
}
