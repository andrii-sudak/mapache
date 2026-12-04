//! Coverage gaps: places where something is probably not mapped yet,
//! found by simple rules. Each is a place to check, never an issue: a
//! residential area may have no buildings on purpose, a reference layer
//! may be out of date. Nothing is added or changed.

use mapache_core::geodesy::{grown, segment_distance};
use mapache_core::{BBox, DataSet, LatLon, Prim};
use mapache_io::vector::{Feature, Geometry};
use mapache_mod_ontology::spatial;

/// The rules.
#[derive(Clone, Debug, PartialEq)]
pub enum Heuristic {
    /// `landuse=residential` areas with no building in them.
    EmptyResidential,
    /// Buildings without an address (on them or on a point inside),
    /// within `within` metres of a named street.
    BuildingsWithoutAddress { within: f64 },
    /// Named streets with no address within `within` metres.
    StreetsWithoutAddresses { within: f64 },
    /// Streets with a side nothing says of: no sidewalk tag for it and
    /// no sidewalk drawn along it (as the sidewalks module reads both).
    StreetsWithoutSidewalks,
    /// Features of a reference layer with no OSM object matching `query`
    /// within `within` metres (inside, for areas).
    Reference { layer: usize, query: String, within: f64 },
}

/// A place to check.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// Where to look.
    pub at: LatLon,
    pub bbox: BBox,
    /// The OSM objects it is about (none for a reference feature).
    pub prims: Vec<Prim>,
    /// The reference feature (layer, feature), for a comparison.
    pub feature: Option<(usize, usize)>,
}

const STREETS: &[&str] = &["residential", "living_street", "unclassified", "tertiary", "secondary", "primary", "pedestrian", "service"];

fn is_named_street(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Way(_)) && ds.tag(p, "name").is_some() && ds.tag(p, "highway").is_some_and(|h| STREETS.contains(&h))
}

use mapache_core::building::is_building;

fn has_address(ds: &DataSet, p: Prim) -> bool {
    ds.tag(p, "addr:housenumber").is_some() || ds.tag(p, "addr:housename").is_some()
}

fn candidate(ds: &DataSet, p: Prim) -> Option<Candidate> {
    Some(Candidate { at: ds.point_of(p)?, bbox: spatial::bbox(ds, p)?, prims: vec![p], feature: None })
}

/// A reference feature's segments (points as zero-length ones).
fn feature_segments(f: &Feature) -> Vec<(LatLon, LatLon)> {
    let mut v = Vec::new();
    for g in &f.parts {
        match g {
            Geometry::Point(p) => v.push((*p, *p)),
            Geometry::Line(l) => v.extend(l.windows(2).map(|w| (w[0], w[1]))),
            Geometry::Polygon(rings) => {
                for r in rings {
                    v.extend(r.windows(2).map(|w| (w[0], w[1])));
                }
            }
        }
    }
    v
}

fn feature_bbox(f: &Feature) -> Option<BBox> {
    let mut b = BBox::EMPTY;
    for (a, c) in feature_segments(f) {
        b.extend(a);
        b.extend(c);
    }
    Some(b).filter(|b| !b.is_empty())
}

/// Whether an OSM object answers a reference feature: for an area, an
/// object whose place is inside it; for anything, an object whose shape
/// comes within `within` metres.
fn answers(ds: &DataSet, f: &Feature, p: Prim, within: f64) -> bool {
    if let Some(q) = ds.point_of(p)
        && f.contains(q)
    {
        return true;
    }
    let segs = feature_segments(f);
    let pts = spatial::points(ds, p);
    let near_pt = |q: LatLon| segs.iter().any(|&(a, b)| segment_distance(q, a, b) <= within);
    if pts.iter().any(|&q| near_pt(q)) {
        return true;
    }
    // The feature's points near the object's segments (a long way past a
    // small point feature).
    let own: Vec<(LatLon, LatLon)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    segs.iter().any(|&(a, _)| own.iter().any(|&(c, d)| segment_distance(a, c, d) <= within))
}

/// Places to check among `objects`; for a reference comparison, the
/// layer's features that touch the box of `objects` (outside it, the data
/// says nothing either way).
pub fn find(ds: &DataSet, objects: &[Prim], h: &Heuristic, references: &[mapache_editor::ReferenceLayer]) -> Result<Vec<Candidate>, String> {
    let mut out = Vec::new();
    match h {
        Heuristic::EmptyResidential => {
            for &p in objects.iter().filter(|&&p| ds.tag(p, "landuse") == Some("residential") && !matches!(p, Prim::Node(_))) {
                let Some(b) = spatial::bbox(ds, p) else { continue };
                let built = spatial::around(ds, &b).into_iter().filter(|&q| q != p && is_building(ds, q)).any(|q| ds.point_of(q).is_some_and(|at| spatial::contains(ds, p, at)));
                if !built && let Some(c) = candidate(ds, p) {
                    out.push(c);
                }
            }
        }
        Heuristic::BuildingsWithoutAddress { within } => {
            for &p in objects.iter().filter(|&&p| is_building(ds, p) && !has_address(ds, p)) {
                // An address point inside counts.
                let Some(b) = spatial::bbox(ds, p) else { continue };
                if matches!(p, Prim::Way(_) | Prim::Relation(_)) && ds.nodes_in(&b).into_iter().any(|n| has_address(ds, Prim::Node(n)) && spatial::contains(ds, p, ds.coord(n))) {
                    continue;
                }
                let near_street = spatial::around(ds, &grown(&b, *within)).into_iter().any(|q| is_named_street(ds, q) && spatial::distance(ds, p, q) <= *within);
                if near_street && let Some(c) = candidate(ds, p) {
                    out.push(c);
                }
            }
        }
        Heuristic::StreetsWithoutAddresses { within } => {
            for &p in objects.iter().filter(|&&p| is_named_street(ds, p)) {
                let Some(b) = spatial::bbox(ds, p) else { continue };
                let addressed = spatial::around(ds, &grown(&b, *within)).into_iter().any(|q| q != p && has_address(ds, q) && spatial::distance(ds, p, q) <= *within);
                if !addressed && let Some(c) = candidate(ds, p) {
                    out.push(c);
                }
            }
        }
        Heuristic::StreetsWithoutSidewalks => {
            use mapache_mod_sidewalks::tags::Presence;
            for &p in objects {
                let Prim::Way(w) = p else { continue };
                if !mapache_mod_sidewalks::generate::generates(ds, w) {
                    continue;
                }
                let sides = mapache_mod_sidewalks::tags::read(ds, w);
                if sides.iter().all(|s| s.presence != Presence::Unknown) {
                    continue;
                }
                let drawn = mapache_mod_sidewalks::separate_nearby(ds, w);
                if sides.iter().zip(drawn).any(|(s, d)| s.presence == Presence::Unknown && !d)
                    && let Some(c) = candidate(ds, p)
                {
                    out.push(c);
                }
            }
        }
        Heuristic::Reference { layer, query, within } => {
            let r = references.get(*layer).ok_or_else(|| format!("no reference layer {layer}"))?;
            let q = mapache_core::query::Query::parse(query)?;
            let area = ds.bbox_of(objects);
            if area.is_empty() {
                return Ok(out);
            }
            for (i, f) in r.data.features.iter().enumerate() {
                let Some(b) = feature_bbox(f).filter(|b| b.intersects(&area)) else { continue };
                let found = spatial::around(ds, &grown(&b, *within)).into_iter().any(|p| q.matches(ds, p) && answers(ds, f, p, *within));
                if !found {
                    let at = b.center();
                    out.push(Candidate { at, bbox: b, prims: Vec::new(), feature: Some((*layer, i)) });
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::NodeIdx;

    /// The core test builder, with ways made from their points.
    struct B(mapache_core::testkit::Builder);
    impl B {
        fn node(&mut self, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
            self.0.node(lat, lon, tags)
        }
        fn way(&mut self, pts: &[(f64, f64)], closed: bool, tags: &[(&str, &str)]) -> Prim {
            let mut nodes: Vec<NodeIdx> = pts.iter().map(|&(a, b)| self.0.point(a, b)).collect();
            if closed {
                nodes.push(nodes[0]);
            }
            Prim::Way(self.0.way(&nodes, tags))
        }
    }

    fn square(lat: f64, lon: f64, d: f64) -> Vec<(f64, f64)> {
        vec![(lat, lon), (lat, lon + d), (lat + d, lon + d), (lat + d, lon)]
    }

    #[test]
    fn heuristics() {
        let mut b = B(mapache_core::testkit::Builder::new());
        let empty = b.way(&square(40.0, -3.0, 0.002), true, &[("landuse", "residential")]);
        let built = b.way(&square(40.01, -3.0, 0.002), true, &[("landuse", "residential")]);
        b.way(&square(40.0105, -2.9995, 0.0002), true, &[("building", "yes")]);
        // A named street with a building beside it, one with an address
        // point inside, and a far one.
        let street = b.way(&[(40.02, -3.0), (40.02, -2.998)], false, &[("highway", "residential"), ("name", "Mayor")]);
        let bare = b.way(&square(40.0201, -2.9995, 0.0001), true, &[("building", "house")]);
        let with_point = b.way(&square(40.0201, -2.9990, 0.0001), true, &[("building", "house")]);
        b.node(40.02015, -2.99895, &[("addr:housenumber", "3")]);
        let _far = b.way(&square(40.05, -3.0, 0.0001), true, &[("building", "house")]);
        let lonely = b.way(&[(40.03, -3.0), (40.03, -2.998)], false, &[("highway", "residential"), ("name", "Sola")]);
        b.0.ds.finish_load();
        let ds = &b.0.ds;
        let objs = crate::measure::all(ds);
        let prims = |h: Heuristic| find(ds, &objs, &h, &[]).unwrap().into_iter().flat_map(|c| c.prims).collect::<Vec<_>>();
        assert_eq!(prims(Heuristic::EmptyResidential), vec![empty]);
        let _ = built;
        assert_eq!(prims(Heuristic::BuildingsWithoutAddress { within: 50.0 }), vec![bare], "not the one with an address point, not the far one");
        let _ = with_point;
        assert_eq!(prims(Heuristic::StreetsWithoutAddresses { within: 100.0 }), vec![lonely], "Mayor has the address point near it");
        let _ = street;
    }

    #[test]
    fn streets_without_sidewalks() {
        let mut b = B(mapache_core::testkit::Builder::new());
        let street = |b: &mut B, lat: f64, tags: &[(&str, &str)]| {
            let mut t = vec![("highway", "residential")];
            t.extend_from_slice(tags);
            b.way(&[(lat, -3.0), (lat, -2.998)], false, &t)
        };
        let bare = street(&mut b, 40.00, &[]);
        let _tagged = street(&mut b, 40.01, &[("sidewalk", "both")]);
        let one_side = street(&mut b, 40.02, &[("sidewalk:left", "yes")]);
        // Nothing tagged, a sidewalk drawn along each side (~6 m away).
        let _drawn = street(&mut b, 40.03, &[]);
        b.way(&[(40.030055, -3.0), (40.030055, -2.998)], false, &[("highway", "footway"), ("footway", "sidewalk")]);
        b.way(&[(40.029945, -3.0), (40.029945, -2.998)], false, &[("highway", "footway"), ("footway", "sidewalk")]);
        // A driveway isn't expected to have sidewalks.
        b.way(&[(40.04, -3.0), (40.04, -2.998)], false, &[("highway", "service")]);
        b.0.ds.finish_load();
        let ds = &b.0.ds;
        let objs = crate::measure::all(ds);
        let found: Vec<Prim> = find(ds, &objs, &Heuristic::StreetsWithoutSidewalks, &[]).unwrap().into_iter().flat_map(|c| c.prims).collect();
        assert_eq!(found, vec![bare, one_side], "the right side of the one tagged left is unsaid");
    }

    #[test]
    fn reference_layer() {
        let mut b = B(mapache_core::testkit::Builder::new());
        b.way(&square(40.0, -3.0, 0.0002), true, &[("building", "yes")]);
        // Something mapped up to the second footprint, so the data covers it.
        b.way(&[(40.0, -3.001), (40.012, -3.001)], false, &[("highway", "residential")]);
        b.0.ds.finish_load();
        let poly = |lat: f64, lon: f64| Feature { parts: vec![Geometry::Polygon(vec![square(lat, lon, 0.0002).into_iter().map(|(a, b)| LatLon::from_degrees(a, b)).collect()])], properties: vec![] };
        let layer = mapache_editor::ReferenceLayer {
            uid: 1,
            name: "footprints".into(),
            path: "f.geojson".into(),
            data: mapache_io::vector::VectorLayer { features: vec![poly(40.0, -3.0), poly(40.01, -3.0), poly(41.0, -3.0)], warnings: vec![] },
            visible: true,
            task: None,
        };
        let objs = crate::measure::all(&b.0.ds);
        let found = find(&b.0.ds, &objs, &Heuristic::Reference { layer: 0, query: "building".into(), within: 5.0 }, &[layer]).unwrap();
        assert_eq!(found.iter().map(|c| c.feature).collect::<Vec<_>>(), vec![Some((0, 1))], "the second footprint has no building; the third is outside the data");
        assert!(find(&b.0.ds, &objs, &Heuristic::Reference { layer: 3, query: "building".into(), within: 5.0 }, &[]).is_err());
    }
}
