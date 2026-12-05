//! Buildings as plain boxes: the buildings layer when the buildings
//! module (roofs, parts, colours) is off. Each outline rises from
//! `min_height` to `height`, else to its levels × 3 m, else one level.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{Edge3d, Face3d, Mesh3d, Tri3d};

use crate::geom::{self, V2};
use crate::Scope;

use mapache_core::building::{self, LEVEL_HEIGHT as LEVEL};
const WALL: [u8; 3] = [0xd8, 0xd1, 0xc4];
const ROOF: [u8; 3] = [0x9c, 0x9a, 0x96];

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    !matches!(p, Prim::Node(_)) && mapache_core::building::is_building(ds, p)
}

/// Bottom and top of a building, in metres.
/// (Levels and roof as the buildings module reads them: `core::building`.)
pub fn heights(ds: &DataSet, p: Prim) -> (f64, f64) {
    let base = building::base(ds, p);
    let top = building::height(ds, p).unwrap_or(LEVEL);
    (base, top.max(base + 0.5))
}

pub fn boxes(ds: &DataSet, s: &Scope) -> Mesh3d {
    let mut m = Mesh3d { layer: "buildings", rigid: true, ..Default::default() };
    for p in s.areas(ds, |p| wanted(ds, p)) {
        let polys = geom::polygons(ds, p, &s.frame);
        // In this tile: its first point.
        if !polys.first().is_some_and(|(o, _)| o.first().is_some_and(|&q| s.holds(q))) {
            continue;
        }
        // Below the ground (a car park): only when that is shown, its
        // top a little under it.
        let under = building::underground(ds, p);
        if under && !s.below {
            continue;
        }
        let (base, top) = if under { (-building::height(ds, p).unwrap_or(LEVEL), -building::UNDER_GAP) } else { heights(ds, p) };
        let guessed = ["height", "building:levels"].iter().all(|k| ds.tag(p, k).is_none());
        m.objects += 1;
        for (outer, holes) in polys {
            solid(&mut m, p, &outer, &holes, base as f32, top as f32, guessed, under);
        }
    }
    m
}

/// Walls round every ring (facing out), a flat roof, outlines at the
/// foot and the top and the corners.
#[allow(clippy::too_many_arguments)]
fn solid(m: &mut Mesh3d, p: Prim, outer: &[V2], holes: &[Vec<V2>], base: f32, top: f32, guessed: bool, under: bool) {
    let mut rings: Vec<Vec<V2>> = Vec::new();
    // Outline counter-clockwise, holes clockwise: walls go round each
    // with the outside on the right.
    let mut o = outer.to_vec();
    if geom::signed_area(&o) < 0.0 {
        o.reverse();
    }
    rings.push(o);
    for h in holes {
        let mut h = h.clone();
        if geom::signed_area(&h) > 0.0 {
            h.reverse();
        }
        rings.push(h);
    }
    let v = |q: V2, z: f32| [q[0] as f32, q[1] as f32, z];
    for r in &rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            m.tris.push(Tri3d { p: [v(a, base), v(b, base), v(b, top)], color: WALL, prim: p, face: Face3d::Wall, under, guessed });
            m.tris.push(Tri3d { p: [v(a, base), v(b, top), v(a, top)], color: WALL, prim: p, face: Face3d::Wall, under, guessed });
            for z in [base, top] {
                m.edges.push(Edge3d { a: v(a, z), b: v(b, z), prim: p, floor: false });
            }
            m.edges.push(Edge3d { a: v(a, base), b: v(a, top), prim: p, floor: false });
        }
    }
    for t in geom::triangulate(outer, holes) {
        m.tris.push(Tri3d { p: t.map(|q| v(q, top)), color: ROOF, prim: p, face: Face3d::Roof, under, guessed });
        // Its underside, facing down (clockwise from above), when it
        // starts above the ground: else it is open below.
        if base > 0.05 {
            let [a, mut b, mut c] = t;
            if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            m.tris.push(Tri3d { p: [v(a, base), v(b, base), v(c, base)], color: WALL, prim: p, face: Face3d::Wall, under, guessed });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, scope, way};

    #[test]
    fn heights_from_tags_levels_or_one_level() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let h = way(&mut ds, &[a], &[("building", "yes"), ("height", "12")]);
        let l = way(&mut ds, &[a], &[("building", "yes"), ("building:levels", "4"), ("roof:levels", "1")]);
        let none = way(&mut ds, &[a], &[("building", "yes")]);
        let raised = way(&mut ds, &[a], &[("building", "roof"), ("min_height", "4"), ("height", "6")]);
        assert_eq!(heights(&ds, h), (0.0, 12.0));
        assert_eq!(heights(&ds, l), (0.0, 15.0));
        assert_eq!(heights(&ds, none), (0.0, 3.0));
        assert_eq!(heights(&ds, raised), (4.0, 6.0));
    }

    /// A building below the ground (a car park): not standing on it;
    /// shown under it with what is below ground.
    #[test]
    fn an_underground_building_only_below_the_ground() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0001, 0.0, &[]);
        let c = node(&mut ds, 0.0001, 0.0001, &[]);
        let park = way(&mut ds, &[a, b, c, a], &[("building", "parking"), ("layer", "-1"), ("height", "6")]);
        let cellar = way(&mut ds, &[a, b, c, a], &[("building", "yes"), ("location", "underground")]);
        ds.finish_load();
        let m = boxes(&ds, &scope(false));
        assert!(m.tris.is_empty() && m.objects == 0);
        let m = boxes(&ds, &scope(true));
        assert_eq!(m.objects, 2);
        assert!(m.tris.iter().all(|t| t.under && t.p.iter().all(|v| v[2] < 0.0)));
        let low = |p: Prim| m.tris.iter().filter(|t| t.prim == p).flat_map(|t| t.p).map(|v| v[2]).fold(0.0f32, f32::min);
        assert_eq!((low(park), low(cellar)), (-6.0, -3.0));
    }

    /// Up high (a roof on pillars), a box is closed below, facing down.
    #[test]
    fn a_raised_box_has_an_underside() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0001, 0.0, &[]);
        let c = node(&mut ds, 0.0001, 0.0001, &[]);
        let d = node(&mut ds, 0.0, 0.0001, &[]);
        way(&mut ds, &[a, b, c, d, a], &[("building", "roof"), ("min_height", "4"), ("height", "6")]);
        ds.finish_load();
        let m = boxes(&ds, &scope(false));
        let under: Vec<&Tri3d> = m.tris.iter().filter(|t| t.p.iter().all(|v| (v[2] - 4.0).abs() < 1e-4)).collect();
        assert_eq!(under.len(), 2);
        for t in under {
            let [p, q, r] = t.p;
            assert!((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) < 0.0, "facing down");
        }
    }

    #[test]
    fn a_box_with_walls_facing_out_and_a_roof() {
        let mut ds = DataSet::new();
        // Clockwise outline, about 11 m a side.
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0001, 0.0, &[]);
        let c = node(&mut ds, 0.0001, 0.0001, &[]);
        let d = node(&mut ds, 0.0, 0.0001, &[]);
        let bldg = way(&mut ds, &[a, b, c, d, a], &[("building", "yes"), ("height", "10")]);
        ds.finish_load();
        let m = boxes(&ds, &scope(false));
        assert_eq!(m.objects, 1);
        assert_eq!(m.tris.iter().filter(|t| t.face == Face3d::Wall).count(), 8);
        assert_eq!(m.tris.iter().filter(|t| t.face == Face3d::Roof).count(), 2);
        assert!(m.tris.iter().all(|t| t.prim == bldg));
        // Walls face away from the middle.
        let mid = geom::local(&scope(false).frame, mapache_core::LatLon::from_degrees(0.00005, 0.00005));
        for t in m.tris.iter().filter(|t| t.face == Face3d::Wall) {
            let (p, q, r) = (t.p[0], t.p[1], t.p[2]);
            let (u, w) = ([q[0] - p[0], q[1] - p[1], q[2] - p[2]], [r[0] - p[0], r[1] - p[1], r[2] - p[2]]);
            let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2]];
            assert!((p[0] - mid[0] as f32) * n[0] + (p[1] - mid[1] as f32) * n[1] > 0.0);
        }
        assert!(m.tris.iter().filter(|t| t.face == Face3d::Roof).all(|t| t.p.iter().all(|q| (q[2] - 10.0).abs() < 1e-4)));
    }
}
