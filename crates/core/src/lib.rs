//! Mapache core: the OSM data model, reversible edits, undo history and a
//! spatial index. No UI, no I/O: everything else builds on this crate.
//!
//! Where things are: the data set in arenas with interned tags and i32 E7
//! coordinates (`dataset`, `interner`, `geo`); edits and commands
//! (`edit`), undo history (`history`, `History::recent_changes`); the
//! spatial index (`spatial`); the search language and filters (`query`,
//! `filter`); multipolygon rings (`multipolygon`); what changed and upload
//! results (`changes`); which roads cars drive on and which way
//! (`highway`); how tall a building is (`building`); measures (`measure`), vectors on a plane and in space (`plane`, `space`); tags given as a JSON object (`json`); hex colours (`colour`) and geodesy on the WGS84
//! ellipsoid (`geodesy`, ADR 0020: geodesics to measure, `Plane` to build
//! with sizes, `Flat` for many points; no metres-a-degree constants,
//! `geo::ground_scale` only for tolerances and drawing).

pub mod borders;
pub mod building;
pub mod changes;
pub mod colour;
pub mod dataset;
pub mod edit;
pub mod excerpt;
pub mod facing;
pub mod filter;
pub mod geo;
pub mod geodesy;
pub mod highway;
pub mod history;
pub mod interner;
pub mod json;
pub mod measure;
pub mod merge;
pub mod multipolygon;
pub mod plane;
pub mod query;
pub mod space;
pub mod spatial;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
pub mod text;
pub mod timestamp;

pub use dataset::{is_ring, AllocMark, Trial, flags, DataSet, Member, Meta, Node, NodeIdx, OsmId, OsmType, Prim, RelIdx, Relation, SegmentHit, StoredMeta, TagChange, TagPair, TagSpan, Tags, Way, WayIdx};
pub use changes::{Changes, UploadResult};
pub use edit::{Command, Edit};
pub use geo::{BBox, EastNorth, LatLon};
pub use history::History;
pub use merge::MergeStats;
pub use interner::Sym;
