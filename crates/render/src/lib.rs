//! Map rendering on the GPU (wgpu), embedded in egui via a paint callback.
//!
//! `Scene` (CPU) turns the data set into instance buffers in chunks and
//! rebuilds only what edits touched; `MapPaint` uploads those chunks and
//! draws every visible line and point with two instanced draw calls per
//! chunk and layer. Panning and zooming only update a small uniform.

pub mod eval;
pub mod gpu;
pub mod lanes;
pub mod scene;
pub mod mapcss;
pub mod style;

pub use egui_wgpu;
pub use gpu::{LayerDraw, MapPaint, UpdateQueue, ViewUniform};
pub use lanes::{LaneMesh, LaneVert, LanesChange, LanesPaint, LanesQueue, LanesView};
pub use scene::{Scene, Updates};
pub use style::Look;
