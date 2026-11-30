//! A session file (`.mapache`): a zip with the app's description of the
//! session (`session.json`, whatever the app puts in it) and each data
//! layer as an .osm file (`layers/N.osm`, edits included, as saved).

use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use mapache_core::DataSet;

/// The most `session.json` may unpack to.
const MAX_JSON: u64 = 64 << 20;

/// Write `json` and the data sets (in order) to `path`. The session is
/// written beside it first and then put in its place, so a failed save
/// leaves the previous one as it was.
pub fn write(path: &Path, json: &str, layers: &[&DataSet]) -> Result<(), String> {
    crate::atomic::write(path, crate::atomic::Keep::Durable, |w| write_to(w, json, layers))
}

fn write_to(w: &mut BufWriter<std::fs::File>, json: &str, layers: &[&DataSet]) -> Result<(), String> {
    let mut zip = zip::ZipWriter::new(w);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("session.json", opts).map_err(|e| e.to_string())?;
    zip.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
    for (i, ds) in layers.iter().enumerate() {
        zip.start_file(format!("layers/{i}.osm"), opts).map_err(|e| e.to_string())?;
        crate::osm_xml::write(ds, &mut zip).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
}

/// The session's json and its data layers, in order.
pub fn read(path: &Path) -> Result<(String, Vec<DataSet>), String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: not a session ({e})", path.display()))?;
    let entry = zip.by_name("session.json").map_err(|_| "not a session: no session.json".to_string())?;
    let json = crate::read_capped(entry, MAX_JSON, "session.json")?;
    let mut layers = Vec::new();
    for i in 0.. {
        let Ok(entry) = zip.by_name(&format!("layers/{i}.osm")) else { break };
        let (ds, _) = crate::osm_xml::read(BufReader::new(entry))?;
        layers.push(ds);
    }
    Ok((json, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{Edit, LatLon, Prim};

    #[test]
    fn a_session_keeps_its_layers_and_their_edits() {
        let mut ds = DataSet::new();
        let n = ds.alloc_node(LatLon::from_degrees(1.0, 2.0));
        let t = ds.make_tags([("amenity", "bench")]);
        ds.apply_all(vec![ds.create_edit(Prim::Node(n)), Edit::Tags { prim: Prim::Node(n), tags: t }]);
        ds.server = Some("https://master.apis.dev.openstreetmap.org".into());
        let empty = DataSet::new();
        let path = std::env::temp_dir().join(format!("mapache-session-{}.mapache", std::process::id()));
        write(&path, r#"{"version":1}"#, &[&ds, &empty]).unwrap();
        let (json, layers) = read(&path).unwrap();
        assert_eq!(json, r#"{"version":1}"#);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].changes().created.len(), 1, "the new bench is still to upload");
        assert_eq!(layers[0].server, ds.server);
        let _ = std::fs::remove_file(&path);
        assert!(read(Path::new("/nonexistent.mapache")).is_err());
    }

    /// The new session goes beside the old one and replaces it only when
    /// complete: one that can't be written leaves the old one whole.
    #[test]
    fn a_failed_save_keeps_the_previous_session() {
        let dir = std::env::temp_dir().join(format!("mapache-session-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("work.mapache");
        write(&path, r#"{"version":1}"#, &[&DataSet::new()]).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left");
        // The folder can't take a new file.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            assert!(write(&path, r#"{"version":2}"#, &[]).is_err());
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            let (json, layers) = read(&path).unwrap();
            assert_eq!((json.as_str(), layers.len()), (r#"{"version":1}"#, 1));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_huge_session_json_is_refused() {
        let path = std::env::temp_dir().join(format!("mapache-session-big-{}.mapache", std::process::id()));
        // A few hundred kB of zip that unpacks past the limit.
        write(&path, &" ".repeat(MAX_JSON as usize + 1), &[]).unwrap();
        let Err(e) = read(&path) else { panic!("read a session.json past the limit") };
        assert!(e.contains("too large"), "{e}");
        let _ = std::fs::remove_file(&path);
    }
}
