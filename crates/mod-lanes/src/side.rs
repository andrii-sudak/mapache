//! Which side traffic drives on: the left where country-coder's borders
//! say so (`mapache_core::borders`), the right elsewhere — unless the
//! user says one side for everywhere (settings `driving_side`); a road's
//! own `driving_side` tag wins.

use std::sync::atomic::{AtomicU8, Ordering};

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

/// Traffic drives on the left at this place.
pub fn left_hand_at(lat: f64, lon: f64) -> bool {
    mapache_core::borders::Borders::builtin().left_hand_at(lon, lat)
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
}
