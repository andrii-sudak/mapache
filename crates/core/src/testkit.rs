//! Small data sets for tests, in any crate (`testkit` feature, as a
//! dev-dependency): objects loaded as if read from a file, ids from 1.

use crate::dataset::{DataSet, NodeIdx, Prim, RelIdx, WayIdx};
use crate::geo::LatLon;
use crate::{Member, Meta, Tags};

pub struct Builder {
    pub ds: DataSet,
    next: i64,
}

impl Default for Builder {
    fn default() -> Self {
        Builder::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Builder { ds: DataSet::new(), next: 0 }
    }

    /// The next object's meta: a fresh id, version 1.
    pub fn meta(&mut self) -> Meta {
        self.next += 1;
        Meta { id: self.next, version: 1, ..Default::default() }
    }

    pub fn node(&mut self, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        self.ds.load_node(m, t, LatLon::from_degrees(lat, lon))
    }

    /// An untagged node.
    pub fn point(&mut self, lat: f64, lon: f64) -> NodeIdx {
        let m = self.meta();
        self.ds.load_node(m, Tags::default(), LatLon::from_degrees(lat, lon))
    }

    pub fn way(&mut self, nodes: &[NodeIdx], tags: &[(&str, &str)]) -> WayIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        self.ds.load_way(m, t, nodes.to_vec())
    }

    pub fn rel(&mut self, members: &[(Prim, &str)], tags: &[(&str, &str)]) -> RelIdx {
        let (m, t) = (self.meta(), self.ds.make_tags(tags.iter().copied()));
        let members = members.iter().map(|&(prim, role)| Member { prim, role: self.ds.intern(role) }).collect();
        self.ds.load_relation(m, t, members)
    }

    /// The data set, loaded (indexes built).
    pub fn done(mut self) -> DataSet {
        self.ds.finish_load();
        self.ds
    }
}
