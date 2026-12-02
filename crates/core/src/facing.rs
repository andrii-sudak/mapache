//! Where a point faces, as its direction tags say (a stop sign, a camera,
//! a street lamp): to draw it on the map.

use crate::dataset::{DataSet, NodeIdx, Prim};

/// The 16 compass points, from north clockwise.
const COMPASS: [&str; 16] = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];

/// The keys a point's direction is in (`direction` first; the others say
/// which part of it faces there).
pub const KEYS: [&str; 6] = ["direction", "camera:direction", "light:direction", "traffic_sign:direction", "traffic_signals:direction", "railway:signal:direction"];

/// A bearing as degrees clockwise from north: a number (`90`, `90°`), or a
/// compass point (`N`, `NNE`, `NE`…).
pub fn bearing(v: &str) -> Option<f64> {
    let t = v.trim().trim_end_matches('°').trim();
    if let Ok(d) = t.parse::<f64>() {
        return d.is_finite().then(|| d.rem_euclid(360.0));
    }
    COMPASS.iter().position(|c| c.eq_ignore_ascii_case(t)).map(|i| i as f64 * 22.5)
}

/// Where something faces: a bearing (`from == to`) or a span clockwise
/// from `from` to `to` (degrees from north).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facing {
    pub from: f64,
    pub to: f64,
}

/// A direction value as facings: bearings and compass points, spans
/// (`0-90`, `N-E`), several (`90;270`); `forward`, `backward` and `both`
/// by `way` (the bearing of the way at the point, if it has one). Anything
/// else is left out.
///
/// `forward` is for what travels the way it is drawn, so the point faces
/// it, back along the way (the wiki: a sign faces "against the direction
/// of travel"; iD's cone points to the node before); `backward` faces
/// ahead.
pub fn parse(v: &str, way: Option<f64>) -> Vec<Facing> {
    let mut out = Vec::new();
    for part in v.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let along = |back: bool| way.map(|w| (w + if back { 180.0 } else { 0.0 }).rem_euclid(360.0));
        let single = |d: f64| Facing { from: d, to: d };
        match part.to_ascii_lowercase().as_str() {
            "forward" => out.extend(along(true).map(single)),
            "backward" => out.extend(along(false).map(single)),
            "both" => out.extend([along(false), along(true)].into_iter().flatten().map(single)),
            _ => {
                if let Some(d) = bearing(part) {
                    out.push(single(d));
                } else if let Some((a, b)) = span(part) {
                    out.push(Facing { from: a, to: b });
                }
            }
        }
    }
    out
}

/// `a-b` (bearings or compass points), clockwise from a to b. A leading
/// minus is a number's sign, not the dash between.
fn span(v: &str) -> Option<(f64, f64)> {
    let i = v.char_indices().skip(1).find(|&(_, c)| c == '-').map(|(i, _)| i)?;
    Some((bearing(&v[..i])?, bearing(&v[i + 1..])?))
}

/// Where a point faces, as its direction keys say. `forward` and
/// `backward` go by the way it is on (only when it is on one way).
pub fn of_node(ds: &DataSet, n: NodeIdx) -> Vec<Facing> {
    let p = Prim::Node(n);
    let mut out = Vec::new();
    for k in KEYS {
        if let Some(v) = ds.tag(p, k) {
            let relative = v.split(';').any(|x| matches!(x.trim().to_ascii_lowercase().as_str(), "forward" | "backward" | "both"));
            out.extend(parse(v, if relative { way_bearing(ds, n) } else { None }));
        }
    }
    out
}

/// The bearing of the one way a node is on, there (from the node before
/// it to the one after); None on no way, or on more than one.
pub fn way_bearing(ds: &DataSet, n: NodeIdx) -> Option<f64> {
    let ways = ds.parent_ways(n);
    let [w] = ways[..] else { return None };
    let nodes = &ds.way(w).nodes;
    let i = nodes.iter().position(|&x| x == n)?;
    let closed = nodes.len() > 2 && nodes.first() == nodes.last();
    let before = if i > 0 { Some(nodes[i - 1]) } else if closed { Some(nodes[nodes.len() - 2]) } else { None };
    let after = if i + 1 < nodes.len() { Some(nodes[i + 1]) } else if closed { Some(nodes[1]) } else { None };
    let (a, b) = match (before, after) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => (a, n),
        (None, Some(b)) => (n, b),
        (None, None) => return None,
    };
    let (pa, pb) = (ds.coord(a).project(), ds.coord(b).project());
    let (dx, dy) = (pb.x - pa.x, pb.y - pa.y);
    (dx != 0.0 || dy != 0.0).then(|| dx.atan2(dy).to_degrees().rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::Builder;

    fn one(d: f64) -> Facing {
        Facing { from: d, to: d }
    }

    #[test]
    fn values_as_facings() {
        assert_eq!(parse("90", None), [one(90.0)]);
        assert_eq!(parse("90°", None), [one(90.0)]);
        assert_eq!(parse("-90", None), [one(270.0)], "a minus is the number's sign");
        assert_eq!(parse("NE", None), [one(45.0)]);
        assert_eq!(parse("ssw", None), [one(202.5)]);
        assert_eq!(parse("90;270", None), [one(90.0), one(270.0)]);
        assert_eq!(parse("0-90", None), [Facing { from: 0.0, to: 90.0 }]);
        assert_eq!(parse("NW-NE", None), [Facing { from: 315.0, to: 45.0 }]);
        // forward: for the traffic going the way it is drawn, so facing back.
        assert_eq!(parse("forward", Some(10.0)), [one(190.0)]);
        assert_eq!(parse("backward", Some(10.0)), [one(10.0)]);
        assert_eq!(parse("both", Some(10.0)), [one(10.0), one(190.0)]);
        assert!(parse("forward", None).is_empty(), "no way: nothing to follow");
        assert!(parse("clockwise", None).is_empty());
        assert!(parse("", None).is_empty());
    }

    #[test]
    fn a_stop_sign_faces_the_traffic_it_stops() {
        let mut b = Builder::new();
        // A street drawn east, a stop sign in its middle for the traffic
        // going east (forward: it faces west, toward it), one at its end
        // for the traffic going west (backward: it faces east).
        let (w, m, e) = (b.point(0.0, 0.0), b.node(0.0, 0.001, &[("highway", "stop"), ("direction", "forward")]), b.node(0.0, 0.002, &[("highway", "stop"), ("direction", "backward")]));
        let camera = b.node(0.001, 0.0, &[("man_made", "surveillance"), ("camera:direction", "180")]);
        b.way(&[w, m, e], &[("highway", "residential")]);
        let ds = b.done();
        let near = |f: &[Facing], d: f64| f.len() == 1 && (f[0].from - d).abs() < 0.01;
        assert!(near(&of_node(&ds, m), 270.0), "{:?}", of_node(&ds, m));
        assert!(near(&of_node(&ds, e), 90.0), "{:?}", of_node(&ds, e));
        assert!(near(&of_node(&ds, camera), 180.0));
        assert!(of_node(&ds, w).is_empty());
    }
}
