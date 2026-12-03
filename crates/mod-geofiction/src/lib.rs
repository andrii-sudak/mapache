//! OpenGeofiction (https://opengeofiction.net): a shared fictional world
//! mapped with OpenStreetMap's software, as a server of its own world in
//! the table (ADR 0027). Its data never mixes with OpenStreetMap's: the
//! editor keeps worlds apart (invariant U10), and its rules forbid
//! copying OSM data, real-world geography or real companies into it.
//!
//! Its addresses, as OpenGeofiction documents them: the API and OAuth 2
//! (with PKCE) on opengeofiction.net, Overpass on
//! overpass.opengeofiction.net, Nominatim on
//! nominatim-api.opengeofiction.net (OSM's Nominatim usage policy
//! applies; refreshed weekly), tiles on tile.opengeofiction.net.

use mapache_editor::module::{Imagery, Module, ModuleInfo};
use mapache_io::osm_auth::{OverpassAt, ServerInfo};

mod maps;
pub use maps::BACKGROUND;

pub struct Geofiction;

/// Its key in settings, actions and journals.
pub const KEY: &str = "ogf";
pub const WEB: &str = "https://opengeofiction.net";
pub const OVERPASS: &str = "https://overpass.opengeofiction.net/api/interpreter";
pub const NOMINATIM: &str = "https://nominatim-api.opengeofiction.net/search";

impl Module for Geofiction {
    fn info(&self) -> ModuleInfo {
        ModuleInfo {
            id: "geofiction",
            name: "OpenGeofiction",
            description: "Map OpenGeofiction, a shared fictional world made with OpenStreetMap's software, with its server, maps and place search. Its data never mixes with OpenStreetMap's",
            opt_in: true,
            early: true,
        }
    }

    fn servers(&self) -> Vec<ServerInfo> {
        let id = maps::CLIENT_ID;
        vec![ServerInfo {
            on_earth: false,
            overpass: OverpassAt::At(OVERPASS.into()),
            nominatim: Some(NOMINATIM.into()),
            background: Some(BACKGROUND.into()),
            // The site, its wiki and its overpass turbo send "Edit" links.
            sites: vec!["opengeofiction.net".into()],
            client_id: (!id.is_empty()).then(|| id.to_string()),
            warning: Some("Don't copy anything from OpenStreetMap or the real world.".into()),
            ..ServerInfo::new(KEY, "OpenGeofiction", WEB, KEY)
        }]
    }

    fn imagery(&self) -> Vec<Imagery> {
        maps::maps()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_io::osm_auth::{same_world, Server};

    #[test]
    fn a_world_of_its_own_while_on() {
        mapache_io::osm_auth::set_servers("test-geofiction", Geofiction.servers());
        let ogf = Server::in_table(KEY).expect("in the table");
        assert_eq!(ogf.api(), "https://opengeofiction.net/api/0.6");
        assert!(ogf.is_real() && !ogf.on_earth());
        assert!(!same_world(&ogf.web, &Server::live().web) && !same_world(&ogf.web, &Server::dev().web));
        assert_eq!(ogf.overpass().as_deref(), Some(OVERPASS));
        assert_eq!(ogf.nominatim().as_deref(), Some(NOMINATIM));
        // Its sites' links mean its data; OpenStreetMap's don't.
        assert_eq!(Server::of_site("https://wiki.opengeofiction.net/index.php/Main_Page"), Some(ogf.clone()));
        assert_eq!(Server::of_site("https://overpass.opengeofiction.net/"), Some(ogf));
        assert_eq!(Server::of_site("https://www.openstreetmap.org/"), None);
        // Its own map is its background, and one of its maps.
        assert_eq!(Geofiction.servers()[0].background.as_deref(), Some(BACKGROUND));
        assert!(Geofiction.imagery().iter().any(|i| i.id == BACKGROUND));
        mapache_io::osm_auth::set_servers("test-geofiction", Vec::new());
    }
}
