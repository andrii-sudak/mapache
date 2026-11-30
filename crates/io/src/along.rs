//! Downloading along lines: the corridor around a line as a few boxes,
//! and lines simplified for an Overpass query.

use mapache_core::{BBox, LatLon};

/// The API is asked one box at a time; past this, the line is too long.
pub const MAX_API_BOXES: usize = 300;

fn meters(a: LatLon, b: LatLon) -> f64 {
    mapache_core::geodesy::distance(a, b)
}

/// Boxes that together cover everything within `width_m` of the line:
/// the line cut into pieces about `max(4 × width, 300 m)` long, each
/// piece's bounds grown by the width.
pub fn corridor_boxes(line: &[LatLon], width_m: f64) -> Vec<BBox> {
    if line.is_empty() {
        return Vec::new();
    }
    let step = (4.0 * width_m).max(300.0);
    // Points no further apart than a piece (long straight segments are cut).
    let mut pts: Vec<LatLon> = vec![line[0]];
    for w in line.windows(2) {
        let d = meters(w[0], w[1]);
        let n = (d / step).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            pts.push(LatLon::from_degrees(w[0].lat() + (w[1].lat() - w[0].lat()) * t, w[0].lon() + (w[1].lon() - w[0].lon()) * t));
        }
    }
    let grow = |b: BBox| mapache_core::geodesy::grown(&b, width_m);
    let mut out = Vec::new();
    let mut cur = BBox::EMPTY;
    let mut len = 0.0;
    let mut prev: Option<LatLon> = None;
    for p in pts {
        if let Some(q) = prev {
            len += meters(q, p);
        }
        cur.extend(p);
        if len >= step {
            out.push(grow(cur));
            // The next piece starts where this one ended.
            cur = BBox::EMPTY;
            cur.extend(p);
            len = 0.0;
        }
        prev = Some(p);
    }
    if !cur.is_empty() && (out.is_empty() || len > 0.0) {
        out.push(grow(cur));
    }
    out
}

/// The line with fewer points, none of the dropped ones further than
/// `tolerance_m` from it (Douglas–Peucker); repeated points go either
/// way, and a tolerance of 0 or less keeps the rest.
pub fn simplify(line: &[LatLon], tolerance_m: f64) -> Vec<LatLon> {
    let mut line = line.to_vec();
    line.dedup();
    if tolerance_m <= 0.0 || line.len() < 3 {
        return line;
    }
    // Ground metres about the middle (a tolerance: exact to millimetres
    // hundreds of kilometres away).
    let plane = mapache_core::geodesy::Plane::new(line[line.len() / 2]);
    let xy: Vec<[f64; 2]> = line.iter().map(|&p| plane.to_plane(p)).collect();
    let mut keep = vec![false; line.len()];
    mapache_core::plane::simplify(&xy, tolerance_m, &mut keep);
    line.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corridor_is_covered() {
        let north = mapache_core::geodesy::degree_lengths(19.4).0;
        // A 5 km diagonal line with a bend.
        let line = [LatLon::from_degrees(19.40, -99.20), LatLon::from_degrees(19.43, -99.17), LatLon::from_degrees(19.43, -99.15)];
        let boxes = corridor_boxes(&line, 100.0);
        assert!(boxes.len() >= 8 && boxes.len() < 40, "{}", boxes.len());
        // Every point near the line (here: along it and 90 m off it) is in a box.
        for w in line.windows(2) {
            for i in 0..=200 {
                let t = i as f64 / 200.0;
                let p = LatLon::from_degrees(w[0].lat() + (w[1].lat() - w[0].lat()) * t, w[0].lon() + (w[1].lon() - w[0].lon()) * t);
                let off = LatLon::from_degrees(p.lat() + 90.0 / north, p.lon());
                assert!(boxes.iter().any(|b| b.contains(p)) && boxes.iter().any(|b| b.contains(off)), "{p:?}");
            }
        }
        // Small boxes: none much bigger than a piece and its margins.
        assert!(boxes.iter().all(|b| (b.max.lat() - b.min.lat()) * north < 1000.0));
    }

    #[test]
    fn simplifying_keeps_the_shape() {
        // A straight line with 1000 points (a GPS trace) and a corner.
        let mut line: Vec<LatLon> = (0..1000).map(|i| LatLon::from_degrees(19.4, -99.2 + i as f64 * 0.00001)).collect();
        line.push(LatLon::from_degrees(19.41, -99.19));
        let s = simplify(&line, 10.0);
        assert_eq!(s.len(), 3, "{s:?}");
        assert_eq!(s[2], line[1000]);
    }
}
