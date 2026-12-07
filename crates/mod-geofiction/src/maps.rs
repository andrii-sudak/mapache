use mapache_editor::module::Imagery;

pub const CLIENT_ID: &str = env!("MAPACHE_BUILT_CLIENT_ID_OGF");

pub const BACKGROUND: &str = "ogf-carto";

const ATTRIBUTION: &str = "© OpenGeofiction contributors";

pub fn maps() -> Vec<Imagery> {
    vec![
        Imagery { id: BACKGROUND, name: "OpenGeofiction Carto", url: "https://tile.opengeofiction.net/ogf-carto/{z}/{x}/{y}.png", max_zoom: 19, attribution: ATTRIBUTION },
        Imagery { id: "ogf-topo", name: "OpenGeofiction Topo", url: "https://tile.opengeofiction.net/ttopo/{z}/{x}/{y}.png", max_zoom: 19, attribution: ATTRIBUTION },
    ]
}
