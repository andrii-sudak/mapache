//! File formats: OSM XML (read/write, JOSM-compatible) and PBF (read).
//!
//! Also everything that talks to servers and reads other files: the OSM
//! API (`api`), OAuth 2 sign-in (`osm_auth`), upload and its conflicts
//! (`upload`, `conflicts`, `osmchange`, `changesets`), Overpass
//! (`overpass`), corridors and polygons as boxes to download (`cover`),
//! notes, object history, Nominatim, taginfo, the wiki and Wikidata,
//! imagery offsets (`offsets`), reference layers (`vector`: GeoJSON, KML,
//! Shapefile with `proj`, GPX), saved sessions (`session`) and map style
//! catalogs (`styles`).

pub mod atomic;
pub mod api;
pub mod changesets;
pub mod cover;
pub mod styles;
pub mod taginfo;
pub mod traces;
pub mod wiki;
pub mod wikidata;
pub mod wiki_pack;
pub mod conflicts;
pub mod exif;
pub mod geojson;
pub mod geocode;
pub mod history;
pub mod http;
pub mod notes;
pub mod offsets;
pub mod osm_auth;
pub mod osm_xml;
pub mod osmchange;
pub mod overpass;
pub mod pbf;
pub mod progress;
pub mod proj;
pub mod session;
pub mod upload;
pub mod url;
pub mod vector;

use std::path::Path;

use mapache_core::DataSet;
pub use osm_xml::{write_file, ReadStats};

pub use progress::{Phase, Progress};

/// Read any supported file, by extension: `.osm.pbf`/`.pbf`, `.osm`,
/// `.osm.bz2`, and `.osc` (osmChange, as pending edits).
pub fn read_file(path: &Path) -> Result<(DataSet, ReadStats), String> {
    read_file_with(path, &Progress::new(0))
}

/// Like `read_file`, reporting progress and honoring cancellation.
pub fn read_file_with(path: &Path, progress: &std::sync::Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let name = path.to_string_lossy().to_ascii_lowercase();
    let r = if name.ends_with(".pbf") {
        pbf::read_file_with(path, progress)
    } else if name.ends_with(".osc") {
        // osmChange: opened as pending edits, ready to review and upload.
        std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|s| osmchange::read_as_edits(&s))
            .map(|ds| {
                let (nodes, ways, relations) = ds.live_counts();
                (ds, ReadStats { nodes, ways, relations, ..Default::default() })
            })
    } else {
        osm_xml::read_file_with(path, progress)
    };
    progress.set_phase(Phase::Done);
    r
}

/// Whether `path` is plain OSM XML (`.osm`, any case): the only kind
/// saving writes over (a `.pbf` or `.bz2` source is never overwritten
/// with XML).
pub fn is_osm_xml(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("osm"))
}

/// A data file's name without its OSM extensions, any case
/// (`x.osm.pbf` → `x`): to offer `x.osm` or `x.osc` when saving.
pub fn base_name(name: &str) -> &str {
    let mut n = name;
    for ext in [".pbf", ".bz2", ".osm"] {
        // (A name that is the extension alone stays.)
        n = url::strip_suffix_ci(n, ext).filter(|s| !s.is_empty()).unwrap_or(n);
    }
    n
}

/// All of `r` as UTF-8 text, refusing more than `limit` bytes: an entry
/// of a zip can unpack to far more than the zip itself.
pub(crate) fn read_capped(r: impl std::io::Read, limit: u64, what: &str) -> Result<String, String> {
    use std::io::Read;
    let mut v = Vec::new();
    r.take(limit + 1).read_to_end(&mut v).map_err(|e| format!("{what}: {e}"))?;
    if v.len() as u64 > limit {
        return Err(format!("{what} is too large (more than {} MB)", limit >> 20));
    }
    String::from_utf8(v).map_err(|e| format!("{what}: {e}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn names_of_data_files() {
        assert!(super::is_osm_xml(Path::new("a/Data.OSM")) && super::is_osm_xml(Path::new("x.osm")));
        assert!(!super::is_osm_xml(Path::new("x.osm.pbf")) && !super::is_osm_xml(Path::new("x.OSM.BZ2")) && !super::is_osm_xml(Path::new("osm")));
        assert_eq!(super::base_name("x.osm.pbf"), "x");
        assert_eq!(super::base_name("X.OSM.BZ2"), "X");
        assert_eq!(super::base_name("Madrid.osm"), "Madrid");
        assert_eq!(super::base_name("Download 3"), "Download 3");
        assert_eq!(super::base_name("aéx"), "aéx", "no cut inside a letter");
        assert_eq!(super::base_name(".osm"), ".osm");
    }

    #[test]
    fn capped_reads() {
        assert_eq!(super::read_capped(&b"12345"[..], 5, "x").unwrap(), "12345");
        assert!(super::read_capped(&b"123456"[..], 5, "x").unwrap_err().starts_with("x is too large"));
    }
}
