//! Plane geometry in metres around the area's centre (x east, y north):
//! areas' rings out of the data, clipped to the area and triangulated,
//! and ribbons along lines.

use mapache_core::geodesy::Flat;
use mapache_core::{DataSet, LatLon, NodeIdx, Prim};

pub type V2 = [f64; 2];

/// Metres east and north of the frame's origin (the tile's
/// `Area3d::frame`, which every other conversion shares).
pub fn local(f: &Flat, p: LatLon) -> V2 {
    f.to_xy(p)
}


/// A length as tagged (`12`, `12 m`, `40'`, `12'6"`), more than 0; a
/// decimal comma read as a point (`2,5`), as a road's width is
/// (`highway::width_tag`).
pub fn metres(v: &str) -> Option<f64> {
    mapache_core::measure::metres(&v.replace(',', ".")).filter(|x| *x > 0.0)
}

pub use mapache_core::plane::{ring_contains, signed_area};

/// An area's outer rings, each with the holes inside it, in metres
/// (open: the last point isn't the first again).
pub type Polygon = (Vec<V2>, Vec<Vec<V2>>);

/// The polygons of an area: a closed way, or a multipolygon's rings.
pub fn polygons(ds: &DataSet, p: Prim, f: &Flat) -> Vec<Polygon> {
    let ring = |nodes: &[NodeIdx]| -> Vec<V2> {
        let mut r: Vec<V2> = nodes.iter().map(|&n| local(f, ds.coord(n))).collect();
        if r.len() > 1 && r.first() == r.last() {
            r.pop();
        }
        r
    };
    mapache_core::multipolygon::area_polygons(ds, p)
        .iter()
        .map(|(o, hs)| (ring(o), hs.iter().map(|h| ring(h)).filter(|h| h.len() >= 3).collect()))
        .filter(|(o, _): &Polygon| o.len() >= 3)
        .collect()
}

/// A ring cut to the box from `min` to `max` (Sutherland–Hodgman: a
/// concave ring may come out with edges along the box, which triangulate
/// as nothing).
pub fn clip(ring: &[V2], min: V2, max: V2) -> Vec<V2> {
    let mut pts = ring.to_vec();
    // Each side of the box: which coordinate, the sign of the limit, the limit.
    for (axis, sign, r) in [(0usize, 1.0, max[0]), (0, -1.0, min[0]), (1, 1.0, max[1]), (1, -1.0, min[1])] {
        if pts.is_empty() {
            break;
        }
        pts = mapache_core::plane::clip_half(&pts, |p| (p[axis] - r) * sign);
    }
    pts
}

/// Triangles of an outline and its holes, counter-clockwise from above.
pub fn triangulate(outer: &[V2], holes: &[Vec<V2>]) -> Vec<[V2; 3]> {
    let rings: Vec<&[V2]> = std::iter::once(outer).chain(holes.iter().map(Vec::as_slice)).collect();
    mapache_core::plane::triangles(&rings)
}

/// A ribbon `width` wide along a line: a quad per segment and, where it
/// bends, the outside of the bend filled round (a closed line's first
/// point too); a whole round joint where `round` says (at junctions), so
/// pieces meet without gaps. Triangles face up (counter-clockwise from
/// above). Only the segments whose middle is `inside` and the joints
/// `inside` are made (a tile draws its share of a line).
pub fn ribbon(line: &[V2], width: f64, round: &dyn Fn(usize) -> bool, inside: &dyn Fn(V2) -> bool) -> Vec<[V2; 3]> {
    let h = width / 2.0;
    let mut out = Vec::new();
    for i in 0..line.len().saturating_sub(1) {
        let (a, b) = (line[i], line[i + 1]);
        if !inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) {
            continue;
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if len < 1e-6 {
            continue;
        }
        // Left of the way.
        let (nx, ny) = (-dy / len * h, dx / len * h);
        let (al, ar, bl, br) = ([a[0] + nx, a[1] + ny], [a[0] - nx, a[1] - ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny]);
        out.push([ar, br, bl]);
        out.push([ar, bl, al]);
    }
    let n = line.len();
    let closed = n >= 4 && line[0] == line[n - 1];
    for (i, &p) in line.iter().enumerate() {
        // A closed line's last point is its first.
        if !inside(p) || (closed && i == n - 1) {
            continue;
        }
        if round(i) {
            out.extend(disc(p, h, 12));
            continue;
        }
        let before = if i > 0 { Some(line[i - 1]) } else if closed { Some(line[n - 2]) } else { None };
        let after = if i + 1 < n { Some(line[i + 1]) } else { None };
        if let (Some(a), Some(b)) = (before, after) {
            out.extend(bend(a, p, b, h));
        }
    }
    out
}

/// The outside of a ribbon's bend at `p` (from `a`, on to `b`), `h` from
/// the line: a fan from one segment's side to the next's, a triangle
/// every 30° or less. Nothing where it goes straight on (under 5°).
fn bend(a: V2, p: V2, b: V2, h: f64) -> Vec<[V2; 3]> {
    let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
    let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
    if lu < 1e-6 || lv < 1e-6 {
        return Vec::new();
    }
    let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
    if turn.abs() < 0.09 {
        return Vec::new();
    }
    // Turning left: the outside is on the right, and the other way.
    let side = if turn > 0.0 { -1.0 } else { 1.0 };
    let start = [-u[1] / lu * h * side, u[0] / lu * h * side];
    let k = (turn.abs() / (std::f64::consts::TAU / 12.0)).ceil().max(1.0) as usize;
    let at = |j: usize| {
        let (sn, cs) = (turn * j as f64 / k as f64).sin_cos();
        [p[0] + start[0] * cs - start[1] * sn, p[1] + start[0] * sn + start[1] * cs]
    };
    (0..k)
        .map(|j| {
            let (q, r) = (at(j), at(j + 1));
            // Counter-clockwise from above.
            if signed_area(&[p, q, r]) >= 0.0 { [p, q, r] } else { [p, r, q] }
        })
        .collect()
}

/// A disc of `n` sides, counter-clockwise from above.
pub fn disc(c: V2, r: f64, n: usize) -> Vec<[V2; 3]> {
    let at = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        [c[0] + r * a.cos(), c[1] + r * a.sin()]
    };
    (0..n).map(|k| [c, at(k), at(k + 1)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(ts: &[[V2; 3]]) -> f64 {
        ts.iter().map(|t| signed_area(t)).sum()
    }

    #[test]
    fn clipping_keeps_what_is_inside() {
        let sq = vec![[-10.0, -10.0], [30.0, -10.0], [30.0, 10.0], [-10.0, 10.0]];
        let c = clip(&sq, [-20.0, -20.0], [20.0, 20.0]);
        assert!((signed_area(&c) - 30.0 * 20.0).abs() < 1e-6);
        assert!(clip(&[[50.0, 50.0], [60.0, 50.0], [60.0, 60.0]], [-20.0, -20.0], [20.0, 20.0]).is_empty());
        // A box off the middle.
        let c = clip(&sq, [0.0, 0.0], [100.0, 100.0]);
        assert!((signed_area(&c) - 30.0 * 10.0).abs() < 1e-6);
    }

    #[test]
    fn triangles_face_up_and_cover_the_area_less_its_holes() {
        // Clockwise outline, a hole.
        let outer = vec![[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]];
        let hole = vec![[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]];
        let t = triangulate(&outer, &[hole]);
        assert!(t.iter().all(|t| signed_area(t) > 0.0));
        assert!((area(&t) - 96.0).abs() < 1e-6);
    }

    #[test]
    fn a_ribbon_is_as_wide_as_asked_and_joins_its_bends() {
        let straight = ribbon(&[[0.0, 0.0], [10.0, 0.0]], 4.0, &|_| false, &|_| true);
        assert_eq!(straight.len(), 2);
        assert!((area(&straight) - 40.0).abs() < 1e-6);
        let bent = ribbon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], 4.0, &|_| false, &|_| true);
        // Two quads and the outside of the bend: 90° in three.
        assert_eq!(bent.len(), 4 + 3);
        assert!(bent.iter().all(|t| signed_area(t) > 0.0));
        // The outside of the bend filled, close to round.
        let covers = |ts: &[[V2; 3]], p: V2| ts.iter().any(|t| ring_contains(t, p));
        assert!(covers(&bent, [11.2, -1.2]) && !covers(&bent, [11.9, -1.9]));
        // A closed line (a roundabout): its first point is a bend too,
        // filled once.
        let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]];
        let closed = ribbon(&ring, 4.0, &|_| false, &|_| true);
        assert_eq!(closed.len(), 4 * 2 + 4 * 3);
        assert!(covers(&closed, [-1.2, -1.2]));
        // Elsewhere: nothing; half a line: its half.
        let near = |p: V2| p[0] < 100.0;
        assert!(ribbon(&[[500.0, 0.0], [600.0, 0.0]], 4.0, &|_| true, &near).is_empty());
        assert_eq!(ribbon(&[[0.0, 0.0], [150.0, 0.0], [300.0, 0.0]], 4.0, &|_| false, &near).len(), 2);
    }

    #[test]
    fn metres_as_tagged() {
        assert_eq!(metres("12"), Some(12.0));
        assert_eq!(metres("7.5 m"), Some(7.5));
        assert_eq!(metres("wide"), None);
        // A decimal comma, as roads' widths take it.
        assert_eq!(metres("2,5"), Some(2.5));
        assert_eq!(metres("0"), None);
        assert!(metres("40'").is_some_and(|m| (m - 12.192).abs() < 1e-9), "feet, as the buildings module reads them");
    }

    #[test]
    fn metres_are_the_ellipsoids_both_ways() {
        use mapache_core::geodesy;
        let o = LatLon::from_degrees(45.0, 7.0);
        let f = mapache_editor::module::Area3d::around(o, 200.0, false).frame();
        // 100 m north and 100 m east by geodesics, not by the frame.
        let lat = geodesy::direct(o, 0.0, 100.0).lat();
        let lon = geodesy::direct(o, 90.0, 100.0).lon();
        let p = local(&f, LatLon::from_degrees(lat, lon));
        assert!((p[0] - 100.0).abs() < 0.01 && (p[1] - 100.0).abs() < 0.01, "{p:?}");
        let (la, lo) = f.to_deg(p);
        assert!((la - lat).abs() < 1e-9 && (lo - lon).abs() < 1e-9);
    }
}
