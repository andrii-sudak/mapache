use crate::{Compiled, Pack};
use mapache_core::{NodeIdx, Prim};

pub const EXAMPLE: &str = r#"{
  "format": "mapache-ontology/1",
  "id": "example-pedestrian",
  "name": { "en": "Pedestrian example", "es": "Ejemplo peatonal" },
  "version": "0.1",
  "licence": "CC0-1.0",
  "classes": [
    { "id": "edge", "abstract": true, "geometry": ["line"],
      "properties": { "surface": { "need": "expected", "values": ["asphalt", "concrete", "paving_stones"], "open": true },
                      "width": { "type": "number", "unit": "m", "min": 0, "max": 50 } } },
    { "id": "sidewalk", "parent": "edge", "label": { "en": "Sidewalk", "es": "Acera" },
      "match": ["highway=footway", "footway=sidewalk"],
      "properties": { "surface": { "need": "required" },
                      "kerb": { "need": "forbidden", "reason": { "en": "kerbs are points where the sidewalk meets the road" } },
                      "name": { "need": "suspicious", "reason": { "en": "most sidewalks have no name of their own" } } } },
    { "id": "crossing", "parent": "edge", "label": { "en": "Crossing", "es": "Cruce" },
      "match": ["highway=footway", "footway=crossing"],
      "properties": { "crossing": { "replace": { "zebra": { "tags": ["crossing=uncontrolled", "crossing:markings=zebra"] } } } } },
    { "id": "curb_ramp", "geometry": ["vertex", "point"], "label": { "en": "Curb ramp", "es": "Bordillo rebajado" },
      "match": ["barrier=kerb", "kerb=lowered"],
      "properties": { "tactile_paving": { "need": "expected", "values": ["yes", "no", "contrasted", "primitive"] } } }
  ],
  "rules": [
    { "disjoint": ["sidewalk", "curb_ramp"] },
    { "nodes_of": { "class": "crossing", "node_class": "curb_ramp", "min": 2, "at": "ends" } },
    { "older_than": { "class": "sidewalk", "years": 5 } }
  ],
  "later_version": { "later": true }
}"#;

pub fn example() -> Compiled {
    Compiled::new(Pack::parse(EXAMPLE).unwrap())
}

#[derive(Default)]
pub struct B(pub mapache_core::testkit::Builder);
impl B {
    pub fn new() -> Self {
        B(mapache_core::testkit::Builder::new())
    }
    pub fn node(&mut self, tags: &[(&str, &str)]) -> NodeIdx {
        let row = self.0.ds.node_indices().count() as f64 + 1.0;
        self.0.node(40.0 + row * 1e-4, -3.0, tags)
    }
    pub fn node_at(&mut self, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
        self.0.node(lat, lon, tags)
    }
    pub fn way_of(&mut self, nodes: &[NodeIdx], tags: &[(&str, &str)]) -> Prim {
        Prim::Way(self.0.way(nodes, tags))
    }
    pub fn way(&mut self, tags: &[(&str, &str)]) -> Prim {
        let (a, b) = (self.node(&[]), self.node(&[]));
        Prim::Way(self.0.way(&[a, b], tags))
    }
}
