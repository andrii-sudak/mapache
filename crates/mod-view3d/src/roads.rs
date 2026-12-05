//! The roads layer: each highway a ribbon of its width (`width`, else its
//! lanes, else its class's usual width), round where it bends and where
//! roads meet, so they join without gaps. Paths first and big roads last,
//! so a junction shows the bigger road. Squares and other highway areas
//! are drawn flat under them; steps in bands across. Bridges stand as
//! decks raised by their `layer`, ramping down where they meet the
//! ground; tunnels run below it (shown with what is below ground).

use mapache_core::{DataSet, NodeIdx, Prim};
use mapache_editor::module::{Mesh3d, Tri3d};
use rustc_hash::FxHashMap;

use crate::geom::{self, V2};
use crate::lines::{self, Level};
use crate::{flat, Scope};


/// A class: its usual width (a display default, never written), its
/// colour, and where it is drawn (higher on top).
fn class(v: &str) -> Option<(f64, [u8; 3], u8)> {
    let main = [0x5f, 0x62, 0x69];
    let street = [0x72, 0x75, 0x7c];
    let minor = [0x84, 0x87, 0x8d];
    let path = [0xc4, 0xb8, 0x9e];
    Some(match v.strip_suffix("_link").unwrap_or(v) {
        "motorway" => (if v.ends_with("_link") { 5.0 } else { 11.0 }, main, 9),
        "trunk" => (if v.ends_with("_link") { 5.0 } else { 9.0 }, main, 8),
        "primary" => (if v.ends_with("_link") { 5.0 } else { 8.0 }, main, 7),
        "secondary" => (if v.ends_with("_link") { 5.0 } else { 7.5 }, street, 6),
        "tertiary" => (if v.ends_with("_link") { 5.0 } else { 7.0 }, street, 5),
        "unclassified" | "road" => (5.5, street, 4),
        "residential" => (6.0, street, 4),
        "busway" => (6.0, street, 4),
        "living_street" => (5.0, minor, 3),
        "pedestrian" => (5.0, [0xc9, 0xc3, 0xb8], 3),
        "service" => (4.0, minor, 2),
        "raceway" => (10.0, street, 2),
        "track" => (3.0, [0xa6, 0x8f, 0x6c], 1),
        "cycleway" => (2.0, [0xa8, 0xb3, 0xc7], 1),
        "footway" | "path" | "bridleway" => (2.0, path, 0),
        "steps" => (2.0, [0xb0, 0xa4, 0x8e], 0),
        _ => return None,
    })
}

/// Drawn as a road (not a square: `area=yes`).
fn is_road(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Way(_)) && ds.tag(p, "highway").is_some_and(|v| class(v).is_some()) && ds.tag(p, "area") != Some("yes")
}

/// A pedestrian square or a road's surface drawn as an area.
fn is_road_area(ds: &DataSet, p: Prim) -> bool {
    (ds.tag(p, "area") == Some("yes") && ds.tag(p, "highway").is_some()) || ds.tag(p, "area:highway").is_some()
}

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    is_road(ds, p) || is_road_area(ds, p)
}

/// How wide a road is drawn: as tagged, else by its lanes, else its
/// class's usual width.
pub fn width(ds: &DataSet, p: Prim) -> Option<f64> {
    width_guessed(ds, p).map(|w| w.0)
}

/// The width, and whether it is the class's usual one (not tagged).
fn width_guessed(ds: &DataSet, p: Prim) -> Option<(f64, bool)> {
    let (usual, _, _) = class(ds.tag(p, "highway")?)?;
    let tagged = p.way().and_then(|w| mapache_core::highway::tagged_width(ds, w));
    Some((tagged.unwrap_or(usual), tagged.is_none()))
}

/// A deck's sides and underside.
pub const DECK: [u8; 3] = [0x9a, 0x95, 0x8c];
/// How deep a bridge's deck is.
pub const DECK_DEPTH: f64 = 0.8;
/// Steps: bands this long, in two shades.
const STEP_BAND: f64 = 0.6;

/// The roads on the ground (flat), and bridges and tunnels (standing).
pub fn roads(ds: &DataSet, s: &Scope) -> Vec<Mesh3d> {
    let mut m = flat("roads", 2);
    let mut up = Mesh3d { layer: "roads", ..Default::default() };
    // Squares first, under the roads.
    let colour = [0xc9, 0xc3, 0xb8];
    for p in s.areas(ds, |p| is_road_area(ds, p)) {
        let polys = geom::polygons(ds, p, &s.frame);
        m.objects += polys.first().map_or(0, |(o, _)| s.owns(o));
        let tris = s.fill(&polys);
        m.tris.extend(tris.iter().map(|t| crate::tri(t, 0.0, colour, p)));
    }
    let mut ways: Vec<(u8, Prim)> = ds
        .ways_in(&s.bbox)
        .into_iter()
        .map(Prim::Way)
        .filter(|&p| ds.is_live(p) && is_road(ds, p))
        // In a tunnel: under the ground, shown only with what is below.
        .filter(|&p| s.below || !matches!(lines::level(ds, p), Level::Tunnel { .. }))
        .filter_map(|p| Some((class(ds.tag(p, "highway")?)?.2, p)))
        .collect();
    ways.sort_by_key(|(rank, p)| (*rank, *p));
    // Where roads meet: round there. (Each way once at a node: a closed
    // one, a roundabout, meets only itself where it closes.)
    let mut ends: FxHashMap<NodeIdx, u8> = FxHashMap::default();
    for &(_, p) in &ways {
        let Prim::Way(w) = p else { continue };
        let mut nodes = ds.way(w).nodes.clone();
        nodes.sort();
        nodes.dedup();
        for n in nodes {
            *ends.entry(n).or_default() += 1;
        }
    }
    for (_, p) in ways {
        let Prim::Way(w) = p else { continue };
        let (Some((width, guessed)), Some((_, colour, _))) = (width_guessed(ds, p), ds.tag(p, "highway").and_then(class)) else { continue };
        let nodes = &ds.way(w).nodes;
        let line: Vec<V2> = s.line(ds, w);
        // Counted by the tile holding its first point.
        let owned = s.owns(&line);
        match lines::level(ds, p) {
            Level::Ground => {
                let round = |i: usize| ends.get(&nodes[i]).is_some_and(|&k| k > 1);
                let tris = if ds.tag(p, "highway") == Some("steps") { steps(&line, width, colour, &|q| s.holds(q)) } else { geom::ribbon(&line, width, &round, &|q| s.holds(q)).into_iter().map(|t| (t, colour)).collect() };
                m.objects += owned;
                m.tris.extend(tris.iter().map(|(t, c)| Tri3d { guessed, ..crate::tri(t, 0.0, *c, p) }));
            }
            Level::Bridge { height, guessed: high } => {
                let path = lines::profile(ds, w, &line, height, true);
                let (top, sides) = lines::slab(&path, width, DECK_DEPTH, true, &|q| s.holds(q));
                up.objects += owned;
                up.tris.extend(lines::tris(&top, colour, p, false, guessed || high));
                up.tris.extend(lines::tris(&sides, DECK, p, false, high));
            }
            Level::Tunnel { depth } => {
                let path = lines::profile(ds, w, &line, -depth, false);
                let (top, _) = lines::slab(&path, width, 0.0, false, &|q| s.holds(q));
                up.objects += owned;
                up.tris.extend(lines::tris(&top, colour, p, true, guessed));
            }
        }
    }
    vec![m, up]
}

/// Steps on the ground: bands across, in two shades.
fn steps(line: &[V2], width: f64, colour: [u8; 3], inside: &dyn Fn(V2) -> bool) -> Vec<([V2; 3], [u8; 3])> {
    let dark = colour.map(|c| (c as f64 * 0.82) as u8);
    let mut out = Vec::new();
    let mut k = 0usize;
    for seg in line.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (len / STEP_BAND).round().max(1.0) as usize;
        for i in 0..n {
            let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let band = [at(i as f64 / n as f64), at((i + 1) as f64 / n as f64)];
            let c = if k.is_multiple_of(2) { colour } else { dark };
            k += 1;
            out.extend(geom::ribbon(&band, width, &|_| false, inside).into_iter().map(|t| (t, c)));
        }
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, way, scope};

    #[test]
    fn widths_from_tags_lanes_or_class() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let tagged = way(&mut ds, &[a, b], &[("highway", "residential"), ("width", "9")]);
        let lanes = way(&mut ds, &[a, b], &[("highway", "residential"), ("lanes", "3")]);
        let plain = way(&mut ds, &[a, b], &[("highway", "residential")]);
        let link = way(&mut ds, &[a, b], &[("highway", "primary_link")]);
        let other = way(&mut ds, &[a, b], &[("highway", "proposed")]);
        assert_eq!(width(&ds, tagged), Some(9.0));
        assert!((width(&ds, lanes).unwrap() - 9.6).abs() < 1e-9);
        assert_eq!(width(&ds, plain), Some(6.0));
        assert_eq!(width(&ds, link), Some(5.0));
        assert_eq!(width(&ds, other), None);
    }

    #[test]
    fn ribbons_bigger_roads_on_top_and_tunnels_only_below() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, -0.0005, &[]);
        let b = node(&mut ds, 0.0, 0.0, &[]);
        let c = node(&mut ds, 0.0, 0.0005, &[]);
        let d = node(&mut ds, 0.0005, 0.0, &[]);
        let main = way(&mut ds, &[a, b, c], &[("highway", "primary")]);
        let path = way(&mut ds, &[b, d], &[("highway", "footway")]);
        let tunnel = way(&mut ds, &[a, d], &[("highway", "service"), ("tunnel", "yes")]);
        ds.finish_load();
        let m = &roads(&ds, &scope(false))[0];
        assert!(m.flat && m.objects == 2);
        let first = |p: Prim| m.tris.iter().position(|t| t.prim == p).unwrap();
        assert!(first(path) < first(main));
        assert!(!m.tris.iter().any(|t| t.prim == tunnel));
        let m = &roads(&ds, &scope(true))[1];
        assert!(!m.flat && m.tris.iter().any(|t| t.prim == tunnel && t.under));
        assert!(m.tris.iter().filter(|t| t.prim == tunnel).flat_map(|t| t.p).all(|q| q[2] <= 0.0));
    }

    #[test]
    fn a_roundabout_meets_only_other_roads_round() {
        let mut ds = DataSet::new();
        // A square ring (as a roundabout) and a road meeting it at a corner.
        let c = [(0.0, 0.0), (0.0, 0.0002), (0.0002, 0.0002), (0.0002, 0.0)].map(|(la, lo)| node(&mut ds, la, lo, &[]));
        let ring = way(&mut ds, &[c[0], c[1], c[2], c[3], c[0]], &[("highway", "residential"), ("junction", "roundabout")]);
        let far = node(&mut ds, 0.0006, 0.0002, &[]);
        let _road = way(&mut ds, &[c[2], far], &[("highway", "residential")]);
        ds.finish_load();
        let m = &roads(&ds, &scope(false))[0];
        let n = m.tris.iter().filter(|t| t.prim == ring).count();
        // Four sides, three bends filled outside, a whole round joint
        // where the road meets it; not one where it closes on itself.
        assert_eq!(n, 4 * 2 + 3 * 3 + 12);
    }

    #[test]
    fn bridges_stand_over_the_ground_and_guesses_are_marked() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, -0.001, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let c = node(&mut ds, 0.001, 0.0, &[]);
        let bridge = way(&mut ds, &[a, b], &[("highway", "primary"), ("bridge", "yes"), ("layer", "1"), ("width", "10")]);
        let plain = way(&mut ds, &[a, c], &[("highway", "residential")]);
        let steps_way = way(&mut ds, &[b, c], &[("highway", "steps"), ("width", "3")]);
        ds.finish_load();
        let meshes = roads(&ds, &scope(false));
        let (flat_m, up) = (&meshes[0], &meshes[1]);
        assert!(up.tris.iter().all(|t| t.prim == bridge));
        let top = up.tris.iter().flat_map(|t| t.p).map(|q| q[2]).fold(0.0f32, f32::max);
        assert!((top - lines::STEP as f32).abs() < 1e-3);
        // Tagged: not guessed; the residential street's width is.
        assert!(up.tris.iter().all(|t| !t.guessed));
        assert!(flat_m.tris.iter().filter(|t| t.prim == plain).all(|t| t.guessed));
        // Steps in two shades.
        let shades: std::collections::BTreeSet<[u8; 3]> = flat_m.tris.iter().filter(|t| t.prim == steps_way).map(|t| t.color).collect();
        assert_eq!(shades.len(), 2);
    }
}
