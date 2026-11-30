//! Ways in space: how high one runs (a bridge raised by its `layer`, a
//! tunnel below the ground), its ramps where it meets the ground, and
//! solids along it (bridge decks, walls).

use mapache_core::{DataSet, NodeIdx, Prim, WayIdx};
use mapache_editor::module::{Face3d, Tri3d};

use crate::geom::V2;

/// How high a `layer` lifts a bridge (or how deep a tunnel goes), each.
pub const STEP: f64 = 5.0;

pub type V3 = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Ground,
    /// Raised this high; `guessed`: without a `layer`, one step.
    Bridge { height: f64, guessed: bool },
    /// This deep.
    Tunnel { depth: f64 },
}

use mapache_core::filter::{is_bridge, is_underground as is_tunnel};

pub fn level(ds: &DataSet, p: Prim) -> Level {
    let l = ds.layer(p);
    if is_bridge(ds, p) {
        let steps = l.filter(|&l| l > 0).unwrap_or(1);
        Level::Bridge { height: steps as f64 * STEP, guessed: l.is_none() }
    } else if is_tunnel(ds, p) {
        Level::Tunnel { depth: l.filter(|&l| l < 0).map_or(1, |l| -l) as f64 * STEP }
    } else {
        Level::Ground
    }
}

/// Does the way go on at node `n` as another bridge (or tunnel), so it
/// stays up (or down) there instead of ramping to the ground?
fn held(ds: &DataSet, w: WayIdx, n: NodeIdx, bridge: bool) -> bool {
    ds.ways_of(n).any(|o| o != w && ds.is_live(Prim::Way(o)) && if bridge { is_bridge(ds, Prim::Way(o)) } else { is_tunnel(ds, Prim::Way(o)) })
}

/// The line at height `z`, cut into pieces of at most 5 m, ramping down
/// to the ground over its first and last stretch (up to 40 m, at most
/// 30 % of it each) at the ends where it doesn't go on as another way
/// at the same level.
pub fn profile(ds: &DataSet, w: WayIdx, line: &[V2], z: f64, bridge: bool) -> Vec<V3> {
    let nodes = &ds.way(w).nodes;
    let keep = [nodes.first(), nodes.last()].map(|n| n.is_some_and(|&n| held(ds, w, n, bridge)));
    let mut pts: Vec<V2> = Vec::new();
    for (i, &b) in line.iter().enumerate() {
        if i > 0 {
            let a = line[i - 1];
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = (len / 5.0).ceil().max(1.0) as usize;
            for k in 1..n {
                let t = k as f64 / n as f64;
                pts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        pts.push(b);
    }
    let s = mapache_core::plane::cumulative(&pts);
    let total = *s.last().unwrap_or(&0.0);
    let ramp = (total * 0.3).clamp(1e-6, 40.0);
    pts.iter()
        .zip(&s)
        .map(|(p, &d)| {
            let up = if keep[0] { 1.0 } else { d / ramp };
            let down = if keep[1] { 1.0 } else { (total - d) / ramp };
            [p[0], p[1], z * up.min(down).min(1.0)]
        })
        .collect()
}

/// A slab along a line: its top `width` wide at the line's height, its
/// sides `thick` deep, a bottom if asked and the ends closed; only the
/// segments whose middle is `inside`. The top's triangles are returned
/// apart from the sides'.
pub fn slab(line: &[V3], width: f64, thick: f64, bottom: bool, inside: &dyn Fn(V2) -> bool) -> (Vec<[V3; 3]>, Vec<[V3; 3]>) {
    let h = width / 2.0;
    let (mut top, mut sides) = (Vec::new(), Vec::new());
    let down = |p: V3| [p[0], p[1], p[2] - thick];
    for i in 0..line.len().saturating_sub(1) {
        let (a, b) = (line[i], line[i + 1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        if mapache_core::plane::len(d) < 1e-6 || !inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) {
            continue;
        }
        let u = mapache_core::plane::unit(d).unwrap_or([1.0, 0.0]);
        let [lx, ly] = mapache_core::plane::left_of(u);
        let left = [lx, ly, 0.0];
        let off = |p: V3, k: f64| [p[0] + left[0] * h * k, p[1] + left[1] * h * k, p[2]];
        let (al, ar, bl, br) = (off(a, 1.0), off(a, -1.0), off(b, 1.0), off(b, -1.0));
        quad(&mut top, [ar, br, bl, al], [0.0, 0.0, 1.0]);
        quad(&mut sides, [al, bl, down(bl), down(al)], left);
        quad(&mut sides, [ar, br, down(br), down(ar)], [-left[0], -left[1], 0.0]);
        if bottom {
            quad(&mut sides, [down(ar), down(br), down(bl), down(al)], [0.0, 0.0, -1.0]);
        }
        let dir = [u[0], u[1], 0.0];
        if i == 0 {
            quad(&mut sides, [al, ar, down(ar), down(al)], [-dir[0], -dir[1], 0.0]);
        }
        if i + 2 == line.len() {
            quad(&mut sides, [bl, br, down(br), down(bl)], dir);
        }
    }
    (top, sides)
}

/// Two triangles of a four-sided face, turned to face `outward`.
fn quad(out: &mut Vec<[V3; 3]>, q: [V3; 4], outward: V3) {
    use mapache_core::space::{dot, normal};
    if dot(normal(&[q[0], q[1], q[2]]), outward) >= 0.0 {
        out.push([q[0], q[1], q[2]]);
        out.push([q[0], q[2], q[3]]);
    } else {
        out.push([q[0], q[2], q[1]]);
        out.push([q[0], q[3], q[2]]);
    }
}

/// Triangles in space as the view's.
pub fn tris(ts: &[[V3; 3]], color: [u8; 3], prim: Prim, under: bool, guessed: bool) -> impl Iterator<Item = Tri3d> + '_ {
    ts.iter().map(move |t| Tri3d { p: t.map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]), color, prim, face: Face3d::Plain, under, guessed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, way};

    #[test]
    fn levels_from_bridge_tunnel_and_layer() {
        let mut ds = mapache_core::DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let bridge = way(&mut ds, &[a, b], &[("highway", "primary"), ("bridge", "yes")]);
        let high = way(&mut ds, &[a, b], &[("highway", "primary"), ("bridge", "viaduct"), ("layer", "2")]);
        let tunnel = way(&mut ds, &[a, b], &[("highway", "primary"), ("tunnel", "yes"), ("layer", "-2")]);
        let passage = way(&mut ds, &[a, b], &[("highway", "footway"), ("tunnel", "building_passage")]);
        assert_eq!(level(&ds, bridge), Level::Bridge { height: STEP, guessed: true });
        assert_eq!(level(&ds, high), Level::Bridge { height: 2.0 * STEP, guessed: false });
        assert_eq!(level(&ds, tunnel), Level::Tunnel { depth: 2.0 * STEP });
        assert_eq!(level(&ds, passage), Level::Ground);
    }

    #[test]
    fn a_bridge_ramps_down_where_it_meets_the_ground_and_not_where_it_goes_on() {
        let mut ds = mapache_core::DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let c = node(&mut ds, 0.0, 0.002, &[]);
        let first = way(&mut ds, &[a, b], &[("highway", "primary"), ("bridge", "yes")]);
        let _second = way(&mut ds, &[b, c], &[("highway", "primary"), ("bridge", "yes")]);
        ds.finish_load();
        let Prim::Way(w) = first else { unreachable!() };
        let line = [[0.0, 0.0], [111.0, 0.0]];
        let p = profile(&ds, w, &line, 5.0, true);
        assert!(p.len() > 20);
        assert_eq!(p[0][2], 0.0);
        assert_eq!(p.last().unwrap()[2], 5.0);
        assert!(p.iter().all(|q| (0.0..=5.0).contains(&q[2])));
    }

    #[test]
    fn slabs_face_out() {
        // A box 10 m long, 4 wide, 1 deep: every face looks away from its middle.
        let (top, sides) = slab(&[[0.0, 0.0, 5.0], [10.0, 0.0, 5.0]], 4.0, 1.0, true, &|_| true);
        assert_eq!((top.len(), sides.len()), (2, 10));
        let mid = [5.0, 0.0, 4.5];
        for t in top.iter().chain(&sides) {
            let n = mapache_core::space::normal(t);
            let c = [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0);
            assert!(n[0] * (c[0] - mid[0]) + n[1] * (c[1] - mid[1]) + n[2] * (c[2] - mid[2]) > 0.0);
        }
    }
}
