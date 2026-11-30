//! The trees layer: each `natural=tree` a low-poly tree of its height
//! (`height`, else a usual one), its crown as wide as `diameter_crown`
//! (else in proportion): a cone when needle-leaved, a ball otherwise.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{Face3d, Mesh3d, Tri3d};

use crate::geom::{self, metres};
use crate::Scope;

/// A tree's height when it isn't tagged (a display default).
pub const USUAL_HEIGHT: f64 = 8.0;
const SIDES: usize = 8;
const TRUNK: [u8; 3] = [0x6b, 0x4f, 0x3a];
const BROAD: [u8; 3] = [0x5f, 0x8f, 0x4e];
const NEEDLE: [u8; 3] = [0x3f, 0x6e, 0x4a];

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Node(_)) && ds.tag(p, "natural") == Some("tree")
}

pub fn trees(ds: &DataSet, s: &Scope) -> Mesh3d {
    let mut m = Mesh3d { layer: "trees", rigid: true, ..Default::default() };
    for n in ds.nodes_in(&s.bbox) {
        let p = Prim::Node(n);
        if !ds.is_live(p) || !wanted(ds, p) {
            continue;
        }
        let at = geom::local(&s.frame, ds.coord(n));
        if !s.holds(at) {
            continue;
        }
        m.objects += 1;
        m.tris.extend(tree(ds, p, at));
    }
    m
}

/// One tree's triangles, standing at `at`.
fn tree(ds: &DataSet, p: Prim, at: [f64; 2]) -> Vec<Tri3d> {
    let tagged = ds.tag(p, "height").and_then(metres);
    let guessed = tagged.is_none();
    let h = tagged.unwrap_or(USUAL_HEIGHT).min(120.0);
    let needles = ds.tag(p, "leaf_type") == Some("needleleaved");
    let crown = ds.tag(p, "diameter_crown").and_then(metres).unwrap_or(h * if needles { 0.4 } else { 0.6 }).clamp(1.0, 40.0);
    let r = crown / 2.0;
    // The crown starts this high.
    let low = if needles { h * 0.2 } else { (h - crown).max(h * 0.3) };
    let trunk = (h * 0.025).clamp(0.12, 0.6);
    let mut out = Vec::new();
    let v = |x: f64, y: f64, z: f64| [(at[0] + x) as f32, (at[1] + y) as f32, z as f32];
    let ring = |k: usize, rad: f64| {
        let a = std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64;
        (rad * a.cos(), rad * a.sin())
    };
    let mut push = |a, b, c, color| out.push(Tri3d { p: [a, b, c], color, prim: p, face: Face3d::Plain, under: false, guessed });
    // The trunk: four sides up to the crown.
    let corners = [(trunk, -trunk), (trunk, trunk), (-trunk, trunk), (-trunk, -trunk)];
    for k in 0..4 {
        let ((ax, ay), (bx, by)) = (corners[k], corners[(k + 1) % 4]);
        push(v(ax, ay, 0.0), v(bx, by, 0.0), v(bx, by, low), TRUNK);
        push(v(ax, ay, 0.0), v(bx, by, low), v(ax, ay, low), TRUNK);
    }
    if needles {
        // A cone: its sides and its base.
        for k in 0..SIDES {
            let ((x0, y0), (x1, y1)) = (ring(k, r), ring(k + 1, r));
            push(v(x0, y0, low), v(x1, y1, low), v(0.0, 0.0, h), NEEDLE);
            push(v(0.0, 0.0, low), v(x1, y1, low), v(x0, y0, low), NEEDLE);
        }
    } else {
        // A ball of rings: widest a little below its middle.
        let rings = [(0.0, 0.0), (0.2, 0.75), (0.45, 1.0), (0.75, 0.8), (1.0, 0.0)];
        let span = h - low;
        for w in rings.windows(2) {
            let ((z0, r0), (z1, r1)) = (w[0], w[1]);
            let (z0, z1) = (low + z0 * span, low + z1 * span);
            for k in 0..SIDES {
                let ((a0, b0), (a1, b1)) = (ring(k, r * r0), ring(k + 1, r * r0));
                let ((c0, d0), (c1, d1)) = (ring(k, r * r1), ring(k + 1, r * r1));
                if r0 > 0.0 {
                    push(v(a0, b0, z0), v(a1, b1, z0), v(c1, d1, z1), BROAD);
                }
                if r1 > 0.0 {
                    push(v(a0, b0, z0), v(c1, d1, z1), v(c0, d0, z1), BROAD);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, scope};

    #[test]
    fn trees_of_their_height_facing_out() {
        let mut ds = DataSet::new();
        let tall = node(&mut ds, 0.0, 0.0, &[("natural", "tree"), ("height", "20"), ("leaf_type", "needleleaved")]);
        let usual = node(&mut ds, 0.0001, 0.0001, &[("natural", "tree")]);
        let _bench = node(&mut ds, 0.0002, 0.0, &[("amenity", "bench")]);
        ds.finish_load();
        let m = trees(&ds, &scope(false));
        assert_eq!(m.objects, 2);
        let top = |p: Prim| m.tris.iter().filter(|t| t.prim == p).flat_map(|t| t.p).map(|q| q[2]).fold(0.0f32, f32::max);
        assert!((top(tall) - 20.0).abs() < 1e-3);
        assert!((top(usual) - USUAL_HEIGHT as f32).abs() < 1e-3);
        // Every face looks away from the tree's axis or straight up/down.
        for t in m.tris.iter().filter(|t| t.prim == usual) {
            let c = t.p.iter().fold([0.0f32; 3], |s, q| [s[0] + q[0] / 3.0, s[1] + q[1] / 3.0, s[2] + q[2] / 3.0]);
            let base = geom::local(&scope(false).frame, ds.coord(match usual {
                Prim::Node(n) => n,
                _ => unreachable!(),
            }));
            let n = mapache_core::space::normal(&t.p);
            let out = (c[0] - base[0] as f32) * n[0] + (c[1] - base[1] as f32) * n[1];
            assert!(out >= -1e-4, "a face looks inwards");
        }
    }
}
