//! The railways layer: tracks on their ballast with two rails at their
//! `gauge` (trams' rails alone, laid in the street), on bridges raised by
//! `layer` and in tunnels below the ground, as roads are.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::Mesh3d;

use crate::geom::{self, V2};
use crate::lines::{self, Level, V3};
use crate::{flat, Scope};

const BALLAST: [u8; 3] = [0x9a, 0x91, 0x87];
const RAIL: [u8; 3] = [0x5a, 0x5c, 0x60];
const RAIL_WIDTH: f64 = 0.12;

/// A kind of track: whether it lies on ballast, and its usual gauge (m).
fn kind(v: &str) -> Option<(bool, f64)> {
    Some(match v {
        "rail" | "light_rail" | "subway" | "preserved" => (true, 1.435),
        "narrow_gauge" | "funicular" => (true, 1.0),
        "tram" => (false, 1.435),
        _ => return None,
    })
}

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Way(_)) && ds.tag(p, "railway").is_some_and(|v| kind(v).is_some())
}

/// The gauge in metres: `gauge` in millimetres (the first of several),
/// else the kind's usual one.
fn gauge(ds: &DataSet, p: Prim, usual: f64) -> f64 {
    ds.tag(p, "gauge").and_then(|g| g.split(';').next()?.trim().parse::<f64>().ok()).filter(|g| (300.0..3000.0).contains(g)).map_or(usual, |g| g / 1000.0)
}

/// A line moved sideways by `d` metres (left of its way), its heights
/// kept: mitred at bends, so a rail stays the gauge from its pair.
fn beside(line: &[V3], d: f64) -> Vec<V3> {
    let flat: Vec<[f64; 2]> = line.iter().map(|p| [p[0], p[1]]).collect();
    mapache_core::plane::offset(&flat, d, false, 4.0).into_iter().zip(line).map(|(q, p)| [q[0], q[1], p[2]]).collect()
}

pub fn railways(ds: &DataSet, s: &Scope) -> Vec<Mesh3d> {
    let mut m = flat("railways", 3);
    let mut up = Mesh3d { layer: "railways", ..Default::default() };
    for w in ds.ways_in(&s.bbox) {
        let p = Prim::Way(w);
        if !ds.is_live(p) || !wanted(ds, p) {
            continue;
        }
        let Some((ballast, usual)) = ds.tag(p, "railway").and_then(kind) else { continue };
        let line: Vec<V2> = s.line(ds, w);
        let g = gauge(ds, p, usual);
        let width = if ballast { g + 1.6 } else { g + RAIL_WIDTH };
        // The track's line in space, and the mesh it goes in.
        let (path, under, high_guess, target) = match lines::level(ds, p) {
            Level::Ground => (line.iter().map(|q| [q[0], q[1], 0.0]).collect::<Vec<V3>>(), false, false, &mut m),
            Level::Bridge { height, guessed } => (lines::profile(ds, w, &line, height, true), false, guessed, &mut up),
            Level::Tunnel { depth } if s.below => (lines::profile(ds, w, &line, -depth, false), true, false, &mut up),
            Level::Tunnel { .. } => continue,
        };
        target.objects += s.owns(&line);
        if target.flat {
            if ballast {
                let tris = geom::ribbon(&line, width, &|_| false, &|q| s.holds(q));
                target.tris.extend(tris.iter().map(|t| crate::tri(t, 0.0, BALLAST, p)));
            }
            for side in [-1.0, 1.0] {
                let rail: Vec<V2> = beside(&path, side * g / 2.0).iter().map(|q| [q[0], q[1]]).collect();
                let tris = geom::ribbon(&rail, RAIL_WIDTH, &|_| false, &|q| s.holds(q));
                target.tris.extend(tris.iter().map(|t| crate::tri(t, 0.0, RAIL, p)));
            }
        } else {
            let (top, sides) = lines::slab(&path, width, if under { 0.0 } else { crate::roads::DECK_DEPTH }, !under, &|q| s.holds(q));
            target.tris.extend(lines::tris(&top, BALLAST, p, under, high_guess));
            if !under {
                target.tris.extend(lines::tris(&sides, crate::roads::DECK, p, false, high_guess));
            }
            // Rails a little over the deck.
            for side in [-1.0, 1.0] {
                let rail: Vec<V3> = beside(&path, side * g / 2.0).into_iter().map(|q| [q[0], q[1], q[2] + 0.05]).collect();
                let (top, _) = lines::slab(&rail, RAIL_WIDTH, 0.0, false, &|q| s.holds(q));
                target.tris.extend(lines::tris(&top, RAIL, p, under, false));
            }
        }
    }
    vec![m, up]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, scope, way};

    #[test]
    fn tracks_with_rails_at_their_gauge_trams_without_ballast() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let rail = way(&mut ds, &[a, b], &[("railway", "rail"), ("gauge", "1668")]);
        let tram = way(&mut ds, &[a, b], &[("railway", "tram")]);
        let _old = way(&mut ds, &[a, b], &[("railway", "abandoned")]);
        let subway = way(&mut ds, &[a, b], &[("railway", "subway"), ("tunnel", "yes")]);
        ds.finish_load();
        assert!((gauge(&ds, rail, 1.435) - 1.668).abs() < 1e-9);
        let meshes = railways(&ds, &scope(false));
        let m = &meshes[0];
        assert_eq!(m.objects, 2);
        assert!(m.tris.iter().any(|t| t.prim == rail && t.color == BALLAST));
        assert!(m.tris.iter().filter(|t| t.prim == tram).all(|t| t.color == RAIL));
        assert!(!meshes.iter().flat_map(|m| &m.tris).any(|t| t.prim == subway));
        let below = railways(&ds, &scope(true));
        assert!(below[1].tris.iter().any(|t| t.prim == subway && t.under));
    }
}
