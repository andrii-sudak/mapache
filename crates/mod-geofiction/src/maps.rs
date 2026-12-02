//! What isn't translated: the build's client id, and OpenGeofiction's
//! maps as it names and credits them.

use mapache_editor::module::Imagery;

/// The client id of Mapache's app registration there (`build.rs`); empty:
/// none in this build.
pub const CLIENT_ID: &str = env!("MAPACHE_BUILT_CLIENT_ID_OGF");

/// Its own map, the background on it unless the user chose another.
pub const BACKGROUND: &str = "ogf-carto";

/// What its maps credit.
const ATTRIBUTION: &str = "© OpenGeofiction contributors";

/// The maps OpenGeofiction lists for editors.
pub fn maps() -> Vec<Imagery> {
    vec![
        Imagery { id: BACKGROUND, name: "OpenGeofiction Carto", url: "https://tile.opengeofiction.net/ogf-carto/{z}/{x}/{y}.png", max_zoom: 19, attribution: ATTRIBUTION },
        Imagery { id: "ogf-topo", name: "OpenGeofiction Topo", url: "https://tile.opengeofiction.net/ttopo/{z}/{x}/{y}.png", max_zoom: 19, attribution: ATTRIBUTION },
    ]
}
