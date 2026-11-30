//! The index on disk: downloaded from the jsDelivr CDN (major version 9,
//! whose format this reads) into the cache folder, again when a week old;
//! offline, the copy there is used however old.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::index::Index;
use crate::places::Borders;

const BASE: &str = "https://cdn.jsdelivr.net/npm/name-suggestion-index@9/dist/json/";
const FILES: [&str; 2] = ["nsi.min.json", "featureCollection.min.json"];
pub const MAX_AGE: Duration = Duration::from_secs(7 * 86400);

fn path(dir: &Path, f: &str) -> PathBuf {
    dir.join("nsi").join(f)
}

/// Whether the cache has both files.
pub fn cached(dir: &Path) -> bool {
    FILES.iter().all(|f| path(dir, f).is_file())
}

/// Download the files older than `max_age` (or missing). A failed
/// download keeps the old copy; the error is returned only when there
/// is none.
pub fn update(dir: &Path, max_age: Duration) -> Result<(), String> {
    let mut error = None;
    for f in FILES {
        let p = path(dir, f);
        if mapache_io::atomic::age(&p).is_some_and(|a| a < max_age) {
            continue;
        }
        let got = mapache_io::http::get_bytes(&format!("{BASE}{f}"), 128 << 20, "name suggestion index");
        match got {
            Ok(bytes) => {
                std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
                // Written whole, then put in place: a reader never sees half.
                mapache_io::atomic::write_bytes(&p, mapache_io::atomic::Keep::Cache, &bytes)?;
            }
            Err(e) if !p.is_file() => error = Some(e),
            Err(_) => {}
        }
    }
    error.map_or(Ok(()), Err)
}

/// The index from the cache.
pub fn load(dir: &Path) -> Result<Index, String> {
    let read = |f: &str| std::fs::read_to_string(path(dir, f)).map_err(|e| format!("name suggestion index: {e}"));
    Index::parse(&read(FILES[0])?, &read(FILES[1])?, Borders::builtin())
}
