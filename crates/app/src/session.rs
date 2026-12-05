//! Sessions: the whole of the work in one `.mapache` file and back (as
//! JOSM's .joz): data layers with their edits, reference layers (by
//! path), imagery with its opacity and offset, photo and note layers,
//! the view, and the panels and windows open. The undo history isn't kept.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub struct SessionFile {
    pub version: u32,
    /// The map's middle (lat, lon) and meters per point.
    pub view: (f64, f64, f64),
    #[serde(default)]
    pub active: Option<usize>,
    #[serde(default)]
    pub layers: Vec<DataEntry>,
    #[serde(default)]
    pub references: Vec<ReferenceEntry>,
    #[serde(default)]
    pub imagery: Vec<ImageryEntry>,
    /// Street photo sources shown ("Panoramax", "Mapillary").
    #[serde(default)]
    pub photos: Vec<String>,
    #[serde(default)]
    pub notes: bool,
    /// Panels and windows open.
    #[serde(default)]
    pub windows: Windows,
}

/// What was open around the map.
#[derive(Serialize, Deserialize, Default)]
pub struct Windows {
    #[serde(default)]
    pub left: Option<bool>,
    #[serde(default)]
    pub right: Option<bool>,
    /// The left panel's tab (layers, view, issues, history, changes).
    #[serde(default)]
    pub left_tab: Option<String>,
    #[serde(default)]
    pub view3d: Option<View3dState>,
    #[serde(default)]
    pub changesets: bool,
    #[serde(default)]
    pub review: bool,
}

/// The 3D view: where it looks from and how it draws.
#[derive(Serialize, Deserialize, Clone)]
pub struct View3dState {
    /// Its place (lat, lon).
    pub center: (f64, f64),
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub target: [f32; 3],
    /// How high above the ground the target is (none in sessions kept
    /// before it).
    #[serde(default)]
    pub lift: Option<f32>,
    /// shaded, color or wireframe.
    pub mode: String,
    /// What is below ground shown.
    #[serde(default)]
    pub below: bool,
    /// Layers turned on or off by id (the others on).
    #[serde(default)]
    pub layers: std::collections::BTreeMap<String, bool>,
    /// Following the map's middle.
    #[serde(default)]
    pub follow: bool,
    /// What isn't tagged tinted.
    #[serde(default)]
    pub guessed: bool,
    /// Walking at eye height (from `center`), looking up or down by `look`.
    #[serde(default)]
    pub walk: bool,
    #[serde(default)]
    pub look: f32,
    /// The map's imagery on the ground.
    #[serde(default)]
    pub imagery: bool,
    /// The ground's elevation, and where it comes from ("tiles", "ign").
    #[serde(default)]
    pub terrain: bool,
    #[serde(default)]
    pub terrain_source: String,
    /// Pointing and clicking don't select (Select off).
    #[serde(default)]
    pub no_select: bool,
}

/// A data layer; its data is `layers/N.osm` in the file, in this order.
#[derive(Serialize, Deserialize)]
pub struct DataEntry {
    pub name: String,
    /// The file it was opened from, if any (saving goes there again).
    pub path: Option<PathBuf>,
    pub visible: bool,
    /// It had changes not saved to that file.
    pub unsaved: bool,
}

#[derive(Serialize, Deserialize)]
pub struct ReferenceEntry {
    pub name: String,
    pub path: PathBuf,
    pub visible: bool,
    /// A Tasking Manager task's boundary: its URL and the site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct ImageryEntry {
    pub source: crate::imagery::SourceEntry,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub offset: [f64; 2],
}

pub const VERSION: u32 = 1;

/// Where a data layer of the session file `session` saves to, from the
/// path the file gives (`DataEntry::path`). A session can come from
/// anywhere and name any file, so an .osm (the only kind saving writes
/// over) is kept only in the session's folder or below it; elsewhere
/// the first save asks where (None). Other kinds are never written over.
pub fn save_path(session: &std::path::Path, path: &std::path::Path) -> Option<PathBuf> {
    if !mapache_io::is_osm_xml(path) {
        return Some(path.to_path_buf());
    }
    let dir = session.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let dir = dir.canonicalize().ok()?;
    let path = dir.join(path);
    // The folder as it really is (no "..", no links), then the file's name.
    let folder = path.parent()?.canonicalize().ok()?;
    let name = path.file_name()?;
    folder.starts_with(&dir).then(|| folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_only_save_into_their_own_folder() {
        let root = std::env::temp_dir().join(format!("mapache-session-{}", std::process::id()));
        let dir = root.join("work");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let dir = dir.canonicalize().unwrap();
        let session = dir.join("s.mapache");
        assert_eq!(save_path(&session, &dir.join("a.osm")), Some(dir.join("a.osm")));
        assert_eq!(save_path(&session, &dir.join("sub/b.osm")), Some(dir.join("sub/b.osm")));
        assert_eq!(save_path(&session, std::path::Path::new("a.osm")), Some(dir.join("a.osm")));
        // Elsewhere: asked for.
        assert_eq!(save_path(&session, &dir.join("../x.osm")), None);
        assert_eq!(save_path(&session, &dir.join("sub/../../x.osm")), None);
        assert_eq!(save_path(&session, std::path::Path::new("/etc/x.osm")), None);
        assert_eq!(save_path(&session, &dir.join("gone/c.osm")), None);
        // Kinds that saving never writes over stay as they were.
        assert_eq!(save_path(&session, std::path::Path::new("/data/spain.osm.pbf")), Some(PathBuf::from("/data/spain.osm.pbf")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
