//! The places layer: named points of interest (shops, cafés, museums…)
//! as pins with their name over them, so the view reads like the map. A
//! place inside a building gets a pin rising over its roof (its name
//! would be hidden in it).

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{Label3d, Mesh3d};

use crate::geom;
use crate::lines::{self, V3};
use crate::Scope;

/// How tall a pin is, and how far it rises over the roof of the building
/// it is in.
pub const PIN: f64 = 6.0;
const OVER_ROOF: f64 = 3.0;
const POST: [u8; 3] = [0x6a, 0x6d, 0x72];

/// The kinds of places pinned, and their head's colour.
const KINDS: &[(&str, [u8; 3])] = &[
    ("amenity", [0xe0, 0x7b, 0x39]),
    ("shop", [0xa3, 0x5d, 0xd6]),
    ("tourism", [0x2f, 0x8f, 0xd8]),
    ("historic", [0x9b, 0x6b, 0x3e]),
    ("leisure", [0x3c, 0xa5, 0x5c]),
    ("office", [0x5b, 0x6b, 0x8a]),
    ("craft", [0x8a, 0x6b, 0x5b]),
    ("healthcare", [0xd0, 0x3e, 0x4a]),
];

/// A pinned place's colour: named, of a kind above.
fn colour(ds: &DataSet, p: Prim) -> Option<[u8; 3]> {
    ds.tag(p, "name")?;
    KINDS.iter().find(|(k, _)| ds.tag(p, k).is_some_and(|v| v != "no")).map(|k| k.1)
}

pub fn wanted(ds: &DataSet, p: Prim) -> bool {
    matches!(p, Prim::Node(_)) && colour(ds, p).is_some()
}

pub fn places(ds: &DataSet, s: &Scope) -> Mesh3d {
    let mut m = Mesh3d { layer: "places", rigid: true, ..Default::default() };
    for n in ds.nodes_in(&s.bbox) {
        let p = Prim::Node(n);
        let Some(head) = colour(ds, p).filter(|_| ds.is_live(p)) else { continue };
        let at = geom::local(&s.frame, ds.coord(n));
        if !s.holds(at) {
            continue;
        }
        m.objects += 1;
        let h = roof_under(ds, s, ds.coord(n)).map_or(PIN, |top| (top + OVER_ROOF).max(PIN));
        // A thin post, and a head (a small diamond) on top.
        let post: Vec<V3> = vec![[at[0] - 0.06, at[1], h], [at[0] + 0.06, at[1], h]];
        let (lid, sides) = lines::slab(&post, 0.12, h, false, &|_| true);
        m.tris.extend(lines::tris(&lid, POST, p, false, false));
        m.tris.extend(lines::tris(&sides, POST, p, false, false));
        m.tris.extend(lines::tris(&diamond([at[0], at[1], h + 0.6], 0.6), head, p, false, false));
        m.labels.push(Label3d { at: [at[0] as f32, at[1] as f32, (h + 1.4) as f32], prim: p });
    }
    m
}

/// The top of the building a point is in (a way, or a multipolygon one of
/// the ways there belongs to), if any.
fn roof_under(ds: &DataSet, _s: &Scope, c: mapache_core::LatLon) -> Option<f64> {
    let near = mapache_core::BBox::from_degrees(c.lat(), c.lon(), c.lat(), c.lon());
    let ways = ds.ways_in(&near);
    let mps = ways.iter().flat_map(|&w| ds.relations_of(Prim::Way(w)).iter().copied()).filter(|&r| mapache_core::multipolygon::is_multipolygon(ds, r)).map(Prim::Relation);
    ways.iter()
        .map(|&w| Prim::Way(w))
        .chain(mps)
        .filter(|&p| ds.is_live(p) && crate::boxes::wanted(ds, p) && mapache_core::multipolygon::area_contains(ds, p, c))
        .map(|p| crate::boxes::heights(ds, p).1)
        .reduce(f64::max)
}

/// An octahedron around `c`, its faces out.
fn diamond(c: V3, r: f64) -> Vec<[V3; 3]> {
    let side = [[r, 0.0], [0.0, r], [-r, 0.0], [0.0, -r]].map(|d| [c[0] + d[0], c[1] + d[1], c[2]]);
    let (top, bottom) = ([c[0], c[1], c[2] + r], [c[0], c[1], c[2] - r]);
    (0..4).flat_map(|k| [[side[k], side[(k + 1) % 4], top], [side[(k + 1) % 4], side[k], bottom]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, scope};

    #[test]
    fn named_places_get_a_pin_and_a_label() {
        let mut ds = DataSet::new();
        let cafe = node(&mut ds, 0.0, 0.0, &[("amenity", "cafe"), ("name", "Café Central")]);
        // A shop in a 20 m building.
        let corners: Vec<Prim> = [(0.0004, 0.0004), (0.0004, 0.0006), (0.0006, 0.0006), (0.0006, 0.0004)].iter().map(|&(a, b)| node(&mut ds, a, b, &[])).collect();
        let _block = crate::tests::way(&mut ds, &[corners[0], corners[1], corners[2], corners[3], corners[0]], &[("building", "yes"), ("height", "20")]);
        let shop = node(&mut ds, 0.0005, 0.0005, &[("shop", "bakery"), ("name", "Horno")]);
        let _bench = node(&mut ds, 0.0001, 0.0, &[("amenity", "bench")]);
        let _street_name = node(&mut ds, 0.0002, 0.0, &[("name", "Nothing")]);
        ds.finish_load();
        let m = places(&ds, &scope(false));
        assert_eq!(m.objects, 2);
        let label = |p: Prim| m.labels.iter().find(|l| l.prim == p).unwrap().at[2];
        assert!((label(cafe) - (PIN + 1.4) as f32).abs() < 1e-4);
        // Over the roof.
        assert!((label(shop) - (20.0 + OVER_ROOF + 1.4) as f32).abs() < 1e-4);
        let top = m.tris.iter().flat_map(|t| t.p).map(|q| q[2]).fold(0.0f32, f32::max);
        assert!(top > PIN as f32);
        // The head faces out.
        for t in diamond([0.0, 0.0, 0.0], 1.0) {
            let c = [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0);
            assert!(mapache_core::space::dot(mapache_core::space::normal(&t), c) > 0.0);
        }
    }
}
