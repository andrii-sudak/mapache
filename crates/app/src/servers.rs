//! How the interface names and marks servers (ADR 0027): from what the
//! table says of them, so a server a module adds shows like the others.

use mapache_io::osm_auth::Server;

use crate::i18n::tr;

/// A globe for openstreetmap.org, a flask for a sandbox (the development
/// server), a map for any other real one.
pub fn icon(s: &Server) -> &'static str {
    if s.is_live() {
        "globe"
    } else if s.is_real() {
        "map"
    } else {
        "flask-conical"
    }
}

/// Its name as the interface shows it.
pub fn label(s: &Server) -> String {
    if s.is_live() {
        "OpenStreetMap".into()
    } else if *s == Server::dev() {
        tr("Development server").to_string()
    } else {
        tr(&s.name).to_string()
    }
}
