//! Measuring on the ground: lengths of ways and areas of closed ways and
//! multipolygons, in metres on the WGS84 ellipsoid ([`crate::geodesy`]),
//! for the selection; and lengths as tags write them (`metres`).

use crate::dataset::{DataSet, NodeIdx, Prim};
use crate::geo::LatLon;

/// A length as tags write it (height, width, min_height…): a number of
/// metres ("12", "12.5", "12 m"), or feet and inches as the wiki writes
/// them ("40'", "12'6\"", no spaces) turned into metres. Not negative;
/// 0 is a length (a building's min_height), callers that need more
/// filter it.
pub fn metres(v: &str) -> Option<f64> {
    let t = v.trim();
    if let Some((ft, inches)) = t.split_once('\'') {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        let inches = match inches {
            "" => 0.0,
            i => i.strip_suffix("\"").filter(|i| digits(i)).and_then(|i| i.parse::<f64>().ok()).filter(|i| *i < 12.0)?,
        };
        let ft = Some(ft).filter(|f| digits(f)).and_then(|f| f.parse::<f64>().ok())?;
        return Some((ft * 12.0 + inches) * 0.0254).filter(|x| x.is_finite());
    }
    let t = t.strip_suffix('m').map(str::trim_end).unwrap_or(t);
    t.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0)
}

/// A length for people: metres to one decimal, kilometres from 1 km.
pub fn format_length(m: f64) -> String {
    if m >= 1000.0 { format!("{:.2} km", m / 1000.0) } else { format!("{m:.1} m") }
}

/// An area for people: square metres, hectares from 1 ha, square
/// kilometres from 1 km².
pub fn format_area(m2: f64) -> String {
    if m2 >= 1_000_000.0 {
        format!("{:.2} km²", m2 / 1_000_000.0)
    } else if m2 >= 10_000.0 {
        format!("{:.2} ha", m2 / 10_000.0)
    } else {
        format!("{m2:.0} m²")
    }
}

/// A box's size on the ground for people: "1.20 × 0.85 km".
pub fn format_box(b: &crate::BBox) -> String {
    let (w, h) = crate::geodesy::bbox_size(b);
    format!("{:.2} × {:.2} km", w / 1000.0, h / 1000.0)
}

/// Distance between two points on the ellipsoid (m).
pub fn distance(a: LatLon, b: LatLon) -> f64 {
    crate::geodesy::distance(a, b)
}

/// Length of a node path (m): the segments between known nodes (as
/// drawn: a node not downloaded breaks the line).
pub fn path_length(ds: &DataSet, nodes: &[NodeIdx]) -> f64 {
    path_length_partial(ds, nodes).0
}

/// [`path_length`], and whether stretches were left out (touching a node
/// not downloaded, whose place isn't known).
pub fn path_length_partial(ds: &DataSet, nodes: &[NodeIdx]) -> (f64, bool) {
    let mut partial = false;
    let mut m = 0.0;
    for s in nodes.windows(2) {
        if ds.is_placed(s[0]) && ds.is_placed(s[1]) {
            m += distance(ds.coord(s[0]), ds.coord(s[1]));
        } else {
            partial = true;
        }
    }
    (m, partial)
}

/// Area enclosed by a ring on the ellipsoid (m²). Nodes not downloaded
/// are left out.
pub fn ring_area(ds: &DataSet, ring: &[NodeIdx]) -> f64 {
    crate::geodesy::ring_area(&ds.placed(ring))
}

/// What a selection measures: the length of its open ways, the perimeter
/// and area of its closed ways and multipolygons (outer rings less inner).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Measure {
    pub length: f64,
    pub perimeter: f64,
    pub area: f64,
}

pub fn measure(ds: &DataSet, prims: &[Prim]) -> Measure {
    let mut m = Measure::default();
    for &p in prims {
        if !ds.is_live(p) {
            continue;
        }
        match p {
            Prim::Way(w) => {
                let nodes = &ds.way(w).nodes;
                if ds.way(w).is_ring() {
                    m.perimeter += path_length(ds, nodes);
                    m.area += ring_area(ds, &nodes[..nodes.len() - 1]);
                } else {
                    m.length += path_length(ds, nodes);
                }
            }
            Prim::Relation(r) if crate::multipolygon::is_multipolygon(ds, r) => {
                let rings = crate::multipolygon::rings(ds, r);
                for o in &rings.outer {
                    m.perimeter += path_length(ds, o);
                    m.area += ring_area(ds, &o[..o.len() - 1]);
                }
                for i in &rings.inner {
                    m.perimeter += path_length(ds, i);
                    m.area -= ring_area(ds, &i[..i.len() - 1]);
                }
            }
            Prim::Relation(r) => {
                for mm in &ds.relation(r).members {
                    if let Prim::Way(w) = mm.prim {
                        if ds.is_live(mm.prim) {
                            m.length += path_length(ds, &ds.way(w).nodes);
                        }
                    }
                }
            }
            Prim::Node(_) => {}
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Meta, Tags};

    #[test]
    fn nodes_not_downloaded_do_not_count() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 1, ..Default::default() };
        let c: Vec<_> = [(0.0, 0.0), (0.0, 0.001), (0.001, 0.001), (0.001, 0.0)].iter().enumerate().map(|(i, &(a, b))| ds.load_node(m(i as i64 + 1), Tags::default(), LatLon::from_degrees(a + 50.0, b + 10.0))).collect();
        // A placeholder (at 0, 0) in the square and at the end of a line.
        let gone = ds.load_node_ref(99);
        let sq = ds.load_way(m(10), Tags::default(), vec![c[0], c[1], gone, c[2], c[3], c[0]]);
        let line = ds.load_way(m(11), Tags::default(), vec![c[0], c[1], gone]);
        ds.finish_load();
        let s = measure(&ds, &[Prim::Way(sq)]);
        // About 111 m × 71 m at 50°N; with (0, 0) in it, thousands of km.
        assert!(s.area > 7_000.0 && s.area < 9_000.0, "{s:?}");
        assert!(s.perimeter < 300.0, "{s:?}");
        let l = measure(&ds, &[Prim::Way(line)]);
        assert!((l.length - 71.5).abs() < 1.0, "{l:?}");
        // Its box leaves the placeholder out too.
        let b = ds.bbox_of(&[Prim::Way(sq)]);
        assert!(b.min.lat() > 49.0 && b.min.lon() > 9.0, "{b:?}");
    }

    #[test]
    fn lengths_and_areas_on_the_ground() {
        // One degree of latitude at the equator is 110.574 km on the
        // ellipsoid (a sphere would say 111.2).
        let d = distance(LatLon::from_degrees(0.0, 0.0), LatLon::from_degrees(1.0, 0.0));
        assert!((d - 110_574.389).abs() < 0.01, "{d}");
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 1, ..Default::default() };
        // 0.001° at the equator: 110.574 m north, 111.319 m east.
        let c: Vec<_> = [(0.0, 0.0), (0.0, 0.001), (0.001, 0.001), (0.001, 0.0)].iter().enumerate().map(|(i, &(a, b))| ds.load_node(m(i as i64 + 1), Tags::default(), LatLon::from_degrees(a, b))).collect();
        let sq = ds.load_way(m(10), Tags::default(), vec![c[0], c[1], c[2], c[3], c[0]]);
        let line = ds.load_way(m(11), Tags::default(), vec![c[0], c[1]]);
        ds.finish_load();
        let s = measure(&ds, &[Prim::Way(sq)]);
        assert!((s.area - 110.574 * 111.319).abs() < 1.0 && (s.perimeter - 443.787).abs() < 0.01, "{s:?}");
        let l = measure(&ds, &[Prim::Way(line), Prim::Way(sq)]);
        assert!((l.length - 111.319).abs() < 0.001 && l.area > 0.0, "{l:?}");
    }
}
