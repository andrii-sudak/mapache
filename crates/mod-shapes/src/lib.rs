mod actions;
pub mod existing;
pub mod ops;
pub mod place;

use mapache_editor::module::{ActionContext, ActionOutput, Module, ModuleInfo};
use serde::{Deserialize, Serialize};
use serde_json::Value;

fn none<T>(v: &Option<T>) -> bool {
    v.is_none()
}
fn empty<T>(v: &[T]) -> bool {
    v.is_empty()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub rings: Vec<Ring>,
    #[serde(default, skip_serializing_if = "none")]
    pub source: Option<String>,
}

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

    pub fn id(&self, i: usize) -> Option<&str> {
        self.ids.get(i).and_then(|x| x.as_deref())
    }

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

    pub fn reverse(&mut self) {
        self.pts.reverse();
        self.ids.reverse();
    }
}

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

    pub fn vertices(&self) -> Vec<Vertex> {
        let mut out = Vec::new();
        for (s, shape) in self.shapes.iter().enumerate() {
            for (r, ring) in shape.rings.iter().enumerate() {
                out.extend((0..ring.pts.len()).map(|i| Vertex { shape: s, ring: r, i }));
            }
        }
        out
    }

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
