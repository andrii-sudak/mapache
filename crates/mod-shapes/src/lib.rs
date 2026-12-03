//! Precision shapes module (opt-in): areas designed on a plane in metres
//! (x east, y north) with numbers, a grid and alignment, then placed on
//! the map.
//!
//! A [`Design`] holds shapes; a shape its rings, the first its outline,
//! the others holes. [`ops`] changes a design (each operation once, no
//! constraints that stay); [`place`] puts it on the map (`tool.shape_place`).
//! The app draws the window (`shapes_ui.rs`) and opens it on
//! `shapes.editor`.
//!
//! Existing areas open in their own axes and are put back keeping nodes
//! and tags (`existing`: `shapes.edit`, `tool.shape_apply`; each point
//! carries its node id, `Ring::ids`); symmetric editing pairs points
//! (`ops::partner`, `ops::follow`). The window has its own undo and takes
//! its keys only with the pointer over it, before the map's; the top
//! bar's compass opens the selection when it can.

mod actions;
pub mod existing;
pub mod ops;
pub mod place;

use mapache_editor::module::{ActionContext, ActionOutput, Module, ModuleInfo};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// For serde: what is left out of the JSON when unset.
fn none<T>(v: &Option<T>) -> bool {
    v.is_none()
}
fn empty<T>(v: &[T]) -> bool {
    v.is_empty()
}

/// Shapes to place together, in metres from the design's origin.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub shapes: Vec<Shape>,
}

/// An area: its outline, then its holes. Opened from the map, the object
/// it came from (`w12`, `r3`), where it goes back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub rings: Vec<Ring>,
    #[serde(default, skip_serializing_if = "none")]
    pub source: Option<String>,
}

/// A closed line, open as stored (its last point joins its first).
/// Opened from the map: its way, and each point's node (none for a point
/// added since), so shared nodes stay the same nodes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub pts: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "empty")]
    pub ids: Vec<Option<String>>,
    #[serde(default, skip_serializing_if = "none")]
    pub way: Option<String>,
}

impl Ring {
    pub fn new(pts: Vec<[f64; 2]>) -> Self {
        Ring { pts, ..Default::default() }
    }

    /// The node point `i` was, if it was one.
    pub fn id(&self, i: usize) -> Option<&str> {
        self.ids.get(i).and_then(|x| x.as_deref())
    }

    /// A point added before `i` (a new node once written back).
    pub fn insert(&mut self, i: usize, p: [f64; 2]) {
        if !self.ids.is_empty() {
            self.ids.insert(i.min(self.ids.len()), None);
        }
        self.pts.insert(i, p);
    }

    pub fn push(&mut self, p: [f64; 2]) {
        self.insert(self.pts.len(), p);
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.ids.len() {
            self.ids.remove(i);
        }
        self.pts.remove(i);
    }

    /// The other way round, nodes with their points.
    pub fn reverse(&mut self) {
        self.pts.reverse();
        self.ids.reverse();
    }
}

/// A vertex of a design: its shape, ring and place in the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Vertex {
    pub shape: usize,
    pub ring: usize,
    pub i: usize,
}

impl Design {
    pub fn point(&self, v: Vertex) -> Option<[f64; 2]> {
        self.shapes.get(v.shape)?.rings.get(v.ring)?.pts.get(v.i).copied()
    }

    pub fn point_mut(&mut self, v: Vertex) -> Option<&mut [f64; 2]> {
        self.shapes.get_mut(v.shape)?.rings.get_mut(v.ring)?.pts.get_mut(v.i)
    }

    /// Every vertex, in order.
    pub fn vertices(&self) -> Vec<Vertex> {
        let mut out = Vec::new();
        for (s, shape) in self.shapes.iter().enumerate() {
            for (r, ring) in shape.rings.iter().enumerate() {
                out.extend((0..ring.pts.len()).map(|i| Vertex { shape: s, ring: r, i }));
            }
        }
        out
    }

    /// What's wrong with it to be placed, if anything.
    pub fn problem(&self) -> Option<String> {
        if self.shapes.is_empty() {
            return Some("The design has no shape".into());
        }
        for (s, shape) in self.shapes.iter().enumerate() {
            if shape.rings.is_empty() {
                return Some(format!("Shape {} has no outline", s + 1));
            }
            for ring in &shape.rings {
                if ring.pts.len() < 3 {
                    return Some(format!("A ring of shape {0} needs 3 points at least", s + 1));
                }
                if ring.pts.iter().flatten().any(|v| !v.is_finite()) {
                    return Some(format!("Shape {0} has a point that isn't a number", s + 1));
                }
            }
        }
        None
    }
}

pub struct Shapes;

impl Module for Shapes {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "shapes", name: "Precision shapes", description: "Design areas on a grid in metres (exact sides, lined-up vertices, symmetry, holes), then place them on the map", opt_in: true, early: false }
    }

    fn tools(&self) -> Vec<Box<dyn mapache_tools::Tool>> {
        vec![Box::new(place::PlaceShape), Box::new(existing::ApplyShape)]
    }

    fn actions(&self) -> Vec<mapache_editor::ActionSpec> {
        actions::specs()
    }

    fn run_action(&self, id: &str, params: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
        actions::run(id, params, cx)
    }
}
