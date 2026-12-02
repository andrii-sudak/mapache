//! Which side traffic drives on: the left in the regions of
//! `data/left_traffic.json` (from country-coder, see data/SOURCE.txt), the
//! right elsewhere — unless the user says one side for everywhere
//! (settings `driving_side`); a road's own `driving_side` tag wins.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// 0: by place, 1: right everywhere, 2: left everywhere.
static FORCED: AtomicU8 = AtomicU8::new(0);

/// The user's choice: "left", "right", or anything else (by place).
pub fn set_driving_side(side: &str) {
    FORCED.store(
        match side {
            "right" => 1,
            "left" => 2,
            _ => 0,
        },
        Ordering::Relaxed,
    );
}

use mapache_core::{DataSet, Prim, WayIdx};

/// One polygon: its box and rings, in 1e-4 degrees (lon, lat).
struct Poly {
    bbox: [i32; 4],
    rings: Vec<Vec<(i32, i32)>>,
}

fn regions() -> &'static [Poly] {
    static REGIONS: OnceLock<Vec<Poly>> = OnceLock::new();
    REGIONS.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("../data/left_traffic.json")).expect("left_traffic.json");
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let rings: Vec<Vec<(i32, i32)>> = p["r"].as_array()?.iter().map(|r| r.as_array().into_iter().flatten().filter_map(|x| x.as_i64()).collect::<Vec<_>>().chunks(2).map(|c| (c[0] as i32, c[1] as i32)).collect()).collect();
                let outer = rings.first()?;
                let bbox = outer.iter().fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, &(x, y)| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]);
                Some(Poly { bbox, rings })
            })
            .collect()
    })
}

/// Even-odd: inside the outer ring and outside its holes.
fn inside(p: &Poly, x: i32, y: i32) -> bool {
    if x < p.bbox[0] || x > p.bbox[2] || y < p.bbox[1] || y > p.bbox[3] {
        return false;
    }
    let mut c = false;
    for ring in &p.rings {
        let n = ring.len();
        for i in 0..n {
            let (xi, yi) = ring[i];
            let (xj, yj) = ring[(i + n - 1) % n];
            if (yi > y) != (yj > y) {
                let at = xi as f64 + (y - yi) as f64 * (xj - xi) as f64 / (yj - yi) as f64;
                if (x as f64) < at {
                    c = !c;
                }
            }
        }
    }
    c
}

/// Traffic drives on the left at this place.
pub fn left_hand_at(lat: f64, lon: f64) -> bool {
    let (x, y) = ((lon * 1e4).round() as i32, (lat * 1e4).round() as i32);
    regions().iter().any(|p| inside(p, x, y))
}

/// Traffic drives on the left on this road: its `driving_side`, else the
/// user's choice, else where its middle is. On a map that isn't of the
/// Earth (ADR 0027) no real country says: the right.
pub fn left_hand(ds: &DataSet, w: WayIdx) -> bool {
    match ds.tag(Prim::Way(w), "driving_side") {
        Some("left") => true,
        Some("right") => false,
        _ if FORCED.load(Ordering::Relaxed) != 0 => FORCED.load(Ordering::Relaxed) == 2,
        _ if !mapache_io::osm_auth::on_earth(ds.server.as_deref()) => false,
        _ => {
            let nodes = &ds.way(w).nodes;
            nodes.get(nodes.len() / 2).is_some_and(|&n| {
                let c = ds.coord(n);
                left_hand_at(c.lat(), c.lon())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_a_map_of_other_places_no_real_country_says() {
        use mapache_core::{LatLon, Meta};
        let fic = mapache_io::osm_auth::ServerInfo { on_earth: false, ..mapache_io::osm_auth::ServerInfo::new("fic-side", "Fictionland", "https://fic-side.example.org", "fic-side") };
        mapache_io::osm_auth::set_servers("test-side", vec![fic]);
        // A road in London: the left there, the right on the other map
        // (its own tag still wins).
        let road = |server: Option<&str>, tags: &[(&str, &str)]| {
            let mut ds = DataSet::new();
            ds.server = server.map(str::to_string);
            let a = ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(51.5074, -0.1278));
            let b = ds.load_node(Meta { id: 2, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(51.5075, -0.1278));
            let t = ds.make_tags(tags.iter().copied());
            let w = ds.load_way(Meta { id: 3, version: 1, ..Default::default() }, t, vec![a, b]);
            left_hand(&ds, w)
        };
        assert!(road(Some("https://www.openstreetmap.org"), &[("highway", "primary")]));
        assert!(!road(Some("https://fic-side.example.org"), &[("highway", "primary")]));
        assert!(road(Some("https://fic-side.example.org"), &[("highway", "primary"), ("driving_side", "left")]));
        mapache_io::osm_auth::set_servers("test-side", Vec::new());
    }

    #[test]
    fn places() {
        // London, Tokyo, Sydney, Hong Kong, Mumbai, Nairobi: left.
        for (lat, lon) in [(51.5074, -0.1278), (35.6812, 139.7671), (-33.8688, 151.2093), (22.2819, 114.1582), (19.0760, 72.8777), (-1.2921, 36.8219)] {
            assert!(left_hand_at(lat, lon), "{lat},{lon}");
        }
        // Mexico City, Paris, New York, Shenzhen, Bangkok's neighbour Vientiane: right.
        for (lat, lon) in [(19.4326, -99.1332), (48.8566, 2.3522), (40.7128, -74.006), (22.5431, 114.0579), (17.9757, 102.6331)] {
            assert!(!left_hand_at(lat, lon), "{lat},{lon}");
        }
    }
}
