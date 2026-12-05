//! The ground and water layers: areas flat on the ground, coloured by
//! kind, and wide waterways as ribbons. Bigger areas are drawn first, so
//! a park inside a residential area shows on top of it.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{Mesh3d, Tri3d};

use crate::geom::{self, metres, V2};
use crate::{flat, Scope};

/// Kinds of ground and their colour (close to the map style's).
const GROUND: &[(&str, &str, [u8; 3])] = &[
    ("landuse", "residential", [0xe0, 0xdf, 0xdf]),
    ("landuse", "commercial", [0xf2, 0xda, 0xd9]),
    ("landuse", "retail", [0xff, 0xd6, 0xd1]),
    ("landuse", "industrial", [0xeb, 0xdb, 0xe8]),
    ("landuse", "railway", [0xeb, 0xdb, 0xe8]),
    ("landuse", "construction", [0xc7, 0xc7, 0xb4]),
    ("landuse", "brownfield", [0xc7, 0xc7, 0xb4]),
    ("landuse", "greenfield", [0xf1, 0xee, 0xe8]),
    ("landuse", "garages", [0xdf, 0xdd, 0xce]),
    ("landuse", "farmland", [0xee, 0xf0, 0xd5]),
    ("landuse", "farmyard", [0xf5, 0xdc, 0xba]),
    ("landuse", "meadow", [0xcd, 0xeb, 0xb0]),
    ("landuse", "grass", [0xcd, 0xeb, 0xb0]),
    ("landuse", "village_green", [0xcd, 0xeb, 0xb0]),
    ("landuse", "flowerbed", [0xcd, 0xeb, 0xb0]),
    ("landuse", "recreation_ground", [0xdf, 0xfc, 0xe2]),
    ("landuse", "forest", [0xad, 0xd1, 0x9e]),
    ("landuse", "orchard", [0xae, 0xdf, 0xa3]),
    ("landuse", "vineyard", [0xae, 0xdf, 0xa3]),
    ("landuse", "plant_nursery", [0xae, 0xdf, 0xa3]),
    ("landuse", "allotments", [0xc9, 0xe1, 0xbf]),
    ("landuse", "cemetery", [0xaa, 0xcb, 0xaf]),
    ("landuse", "religious", [0xd0, 0xd0, 0xd0]),
    ("landuse", "military", [0xf3, 0xe3, 0xdd]),
    ("landuse", "quarry", [0xc5, 0xc3, 0xc3]),
    ("landuse", "landfill", [0xb6, 0xb5, 0x92]),
    ("natural", "wood", [0xad, 0xd1, 0x9e]),
    ("natural", "scrub", [0xc8, 0xd7, 0xab]),
    ("natural", "heath", [0xd6, 0xd9, 0x9f]),
    ("natural", "grassland", [0xcd, 0xeb, 0xb0]),
    ("natural", "wetland", [0xd6, 0xe4, 0xd3]),
    ("natural", "sand", [0xf5, 0xe9, 0xc6]),
    ("natural", "beach", [0xff, 0xf1, 0xba]),
    ("natural", "bare_rock", [0xd5, 0xd1, 0xcb]),
    ("natural", "scree", [0xed, 0xe4, 0xdc]),
    ("natural", "glacier", [0xdd, 0xec, 0xec]),
    ("leisure", "park", [0xc8, 0xfa, 0xcc]),
    ("leisure", "garden", [0xcd, 0xeb, 0xb0]),
    ("leisure", "pitch", [0xaa, 0xe0, 0xcb]),
    ("leisure", "track", [0xaa, 0xe0, 0xcb]),
    ("leisure", "playground", [0xdf, 0xfc, 0xe2]),
    ("leisure", "sports_centre", [0xdf, 0xfc, 0xe2]),
    ("leisure", "stadium", [0xdf, 0xfc, 0xe2]),
    ("leisure", "golf_course", [0xde, 0xf6, 0xc0]),
    ("leisure", "dog_park", [0xe0, 0xfc, 0xe3]),
    ("amenity", "parking", [0xee, 0xee, 0xee]),
    ("amenity", "school", [0xff, 0xff, 0xe5]),
    ("amenity", "college", [0xff, 0xff, 0xe5]),
    ("amenity", "university", [0xff, 0xff, 0xe5]),
    ("amenity", "kindergarten", [0xff, 0xff, 0xe5]),
    ("amenity", "hospital", [0xff, 0xff, 0xe5]),
    ("aeroway", "apron", [0xda, 0xda, 0xe0]),
];

pub const WATER: [u8; 3] = [0xaa, 0xd3, 0xdf];

/// The colour of a kind of ground, if it is one.
pub fn ground_colour(ds: &DataSet, p: Prim) -> Option<[u8; 3]> {
    GROUND.iter().find(|(k, v, _)| ds.tag(p, k) == Some(v)).map(|g| g.2)
}

/// Is this a body of water (an area)?
pub fn is_water_area(ds: &DataSet, p: Prim) -> bool {
    ds.tag(p, "natural") == Some("water") || ds.tag(p, "waterway") == Some("riverbank") || matches!(ds.tag(p, "landuse"), Some("reservoir" | "basin")) || ds.tag(p, "leisure") == Some("swimming_pool")
}

/// A waterway drawn as a ribbon, and its width: as tagged (up to 1 km:
/// more is a slip), else its kind's usual one.
pub fn waterway_width(ds: &DataSet, p: Prim) -> Option<f64> {
    let usual = match ds.tag(p, "waterway")? {
        "river" => 12.0,
        "canal" => 8.0,
        "stream" => 2.5,
        "ditch" | "drain" => 1.2,
        _ => return None,
    };
    Some(ds.tag(p, "width").and_then(metres).filter(|w| *w <= 1000.0).unwrap_or(usual))
}

/// Areas whose tags say `colour` of them, drawn biggest first: by their
/// whole size, not what the tile cuts of them, so an area inside another
/// lies over it in every tile.
/// An area found: its size, the object, its triangles, its colour.
type Found = (f64, Prim, Vec<[V2; 3]>, [u8; 3]);

fn areas(ds: &DataSet, s: &Scope, colour: impl Fn(Prim) -> Option<[u8; 3]>) -> (Vec<Found>, usize) {
    let mut out = Vec::new();
    let mut objects = 0;
    for p in s.areas(ds, |_| true) {
        let Some(col) = colour(p) else { continue };
        let polys = geom::polygons(ds, p, &s.frame);
        // Counted by the tile holding its first point.
        objects += polys.first().map_or(0, |(o, _)| s.owns(o));
        let tris = s.fill(&polys);
        if !tris.is_empty() {
            let size: f64 = polys.iter().map(|(o, _)| geom::signed_area(o).abs()).sum();
            out.push((size, p, tris, col));
        }
    }
    // The same order in every tile, the same size too.
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    (out, objects)
}

pub fn ground(ds: &DataSet, s: &Scope) -> Mesh3d {
    let (found, objects) = areas(ds, s, |p| ground_colour(ds, p));
    let mut m = flat("ground", 0);
    for (_, p, tris, col) in found {
        m.tris.extend(tris.iter().map(|t| crate::tri(t, 0.0, col, p)));
    }
    m.objects = objects;
    m
}

pub fn water(ds: &DataSet, s: &Scope) -> Mesh3d {
    let (found, mut objects) = areas(ds, s, |p| is_water_area(ds, p).then_some(WATER));
    let mut m = flat("water", 1);
    for (_, p, tris, col) in found {
        m.tris.extend(tris.iter().map(|t| crate::tri(t, 0.0, col, p)));
    }
    for w in ds.ways_in(&s.bbox) {
        let p = Prim::Way(w);
        // In a tunnel or a culvert: under the ground.
        let under = mapache_core::filter::is_underground(ds, p);
        let Some(width) = waterway_width(ds, p).filter(|_| ds.is_live(p) && (!under || s.below)) else { continue };
        let line: Vec<V2> = s.line(ds, w);
        let tris = geom::ribbon(&line, width, &|_| false, &|q| s.holds(q));
        objects += s.owns(&line);
        m.tris.extend(tris.iter().map(|t| Tri3d { under, ..crate::tri(t, 0.0, WATER, p) }));
    }
    m.objects = objects;
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{node, way};

    #[test]
    fn a_waterway_s_width_as_tagged_within_reason() {
        let mut ds = DataSet::new();
        let (a, b) = (node(&mut ds, 0.0, 0.0, &[]), node(&mut ds, 0.0, 0.001, &[]));
        let mut river = |width: &str| {
            let p = way(&mut ds, &[a, b], &[("waterway", "river"), ("width", width)]);
            waterway_width(&ds, p)
        };
        assert_eq!(river("30"), Some(30.0));
        assert_eq!(river("2,5"), Some(2.5));
        // A slip (3 km): its kind's usual width.
        assert_eq!(river("3000"), Some(12.0));
    }
}
