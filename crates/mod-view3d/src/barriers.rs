//! The barriers layer: walls, fences, hedges and the like standing along
//! their ways, `height` tall (else their kind's usual height, marked as
//! guessed) and as thick as their kind usually is.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::Mesh3d;

use crate::geom::{metres, V2};
use crate::lines::{self, V3};
use crate::Scope;

/// A kind: its usual height and thickness (m) and its colour.
fn kind(v: &str) -> Option<(f64, f64, [u8; 3])> {
    Some(match v {
        "wall" => (2.0, 0.3, [0xb5, 0xaa, 0x9a]),
        "city_wall" => (6.0, 2.0, [0xc2, 0xb4, 0x9a]),
        "retaining_wall" => (1.5, 0.4, [0xa3, 0x9d, 0x92]),
        "fence" => (1.5, 0.06, [0x8a, 0x81, 0x78]),
        "hedge" => (1.5, 0.9, [0x4f, 0x7a, 0x3f]),
        "guard_rail" => (0.8, 0.1, [0xa6, 0xa8, 0xab]),
        _ => return None,
    })
}

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Way(_)) && ds.tag(p, "barrier").is_some_and(|v| kind(v).is_some())
}

pub fn barriers(ds: &DataSet, s: &Scope) -> Mesh3d {
    let mut m = Mesh3d { layer: "barriers", ..Default::default() };
    for w in ds.ways_in(&s.bbox) {
        let p = Prim::Way(w);
        if !ds.is_live(p) || !wanted(ds, p) {
            continue;
        }
        let Some((usual, thick, colour)) = ds.tag(p, "barrier").and_then(kind) else { continue };
        let line: Vec<V2> = s.line(ds, w);
        let tagged = ds.tag(p, "height").and_then(metres).filter(|h| *h < 100.0);
        let h = tagged.unwrap_or(usual);
        let top: Vec<V3> = line.iter().map(|q| [q[0], q[1], h]).collect();
        // On uneven ground, following it between its points too.
        let top = if s.area.relief { crate::terrain::along_ground(&top) } else { top };
        let (lid, sides) = lines::slab(&top, ds.tag(p, "width").and_then(metres).filter(|w| *w < 20.0).unwrap_or(thick), h, false, &|q| s.holds(q));
        m.objects += s.owns(&line);
        m.tris.extend(lines::tris(&lid, colour, p, false, tagged.is_none()));
        m.tris.extend(lines::tris(&sides, colour, p, false, tagged.is_none()));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, scope, way};

    #[test]
    fn walls_of_their_height_or_a_usual_one() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.0005, &[]);
        let wall = way(&mut ds, &[a, b], &[("barrier", "wall"), ("height", "3")]);
        let hedge = way(&mut ds, &[a, b], &[("barrier", "hedge")]);
        let _kerb = way(&mut ds, &[a, b], &[("barrier", "kerb")]);
        ds.finish_load();
        let m = barriers(&ds, &scope(false));
        assert_eq!(m.objects, 2);
        let top = |p: Prim| m.tris.iter().filter(|t| t.prim == p).flat_map(|t| t.p).map(|q| q[2]).fold(0.0f32, f32::max);
        assert!((top(wall) - 3.0).abs() < 1e-4 && (top(hedge) - 1.5).abs() < 1e-4);
        assert!(m.tris.iter().filter(|t| t.prim == wall).all(|t| !t.guessed));
        assert!(m.tris.iter().filter(|t| t.prim == hedge).all(|t| t.guessed));
    }

    #[test]
    fn walls_follow_uneven_ground_between_their_points() {
        let mut ds = DataSet::new();
        // A wall 55 m long, two points.
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.0005, &[]);
        let wall = way(&mut ds, &[a, b], &[("barrier", "wall"), ("height", "2")]);
        ds.finish_load();
        let flat = barriers(&ds, &scope(false));
        let mut s = scope(false);
        s.area.relief = true;
        let uneven = barriers(&ds, &s);
        // On flat ground as it was (a top, two sides, two ends); with
        // relief, a piece between each two of the ground's grid lines it
        // crosses: every 10 m (it runs along one, the diagonals meeting it
        // there too), six pieces.
        assert_eq!(flat.tris.len(), 10);
        assert_eq!(uneven.tris.len(), 6 * 6 + 4);
        assert!(uneven.tris.iter().all(|t| t.prim == wall));
    }
}
