//! OSM objects as GeoJSON: a FeatureCollection with one Feature per object,
//! its tags as properties (and its id as "@id"). A node is a Point; a way a
//! LineString, or a Polygon when it is a closed area (whether its tags make
//! it one is the caller's: `presets::area`, as iD decides); a multipolygon a
//! MultiPolygon (each outer ring with the inner rings inside it); another
//! relation a GeometryCollection of its loaded members (nodes and ways).
//!
//! Nodes not downloaded (placeholders at 0°, 0°) have no place: they are
//! left out, a way is written as its stretches between them (an area
//! missing a corner is not a polygon one can know), and a multipolygon's
//! rings through them are dropped.

use mapache_core::multipolygon;
use mapache_core::{DataSet, NodeIdx, Prim, WayIdx};
use serde_json::{json, Map, Value};

/// Whether a closed way's tags make it an area (a building, a park) and
/// not a loop of line (a roundabout, a fence).
pub type IsArea<'a> = &'a dyn Fn(&DataSet, WayIdx) -> bool;

/// The objects as a GeoJSON FeatureCollection (objects deleted here are
/// left out).
pub fn features(ds: &DataSet, prims: &[Prim], is_area: IsArea) -> Value {
    let features: Vec<Value> = prims.iter().filter(|&&p| ds.is_live(p)).filter_map(|&p| feature(ds, p, is_area)).collect();
    json!({ "type": "FeatureCollection", "features": features })
}

fn feature(ds: &DataSet, p: Prim, is_area: IsArea) -> Option<Value> {
    let mut props: Map<String, Value> = ds.tag_pairs(p).map(|(k, v)| (k.to_string(), json!(v))).collect();
    props.insert("@id".into(), json!(ds.osm_id(p).to_string()));
    Some(json!({ "type": "Feature", "id": ds.osm_id(p).to_string(), "properties": props, "geometry": geometry(ds, p, 0, is_area)? }))
}


fn position(ds: &DataSet, n: NodeIdx) -> Value {
    let c = ds.coord(n);
    json!([c.lon(), c.lat()])
}

fn ring(ds: &DataSet, nodes: &[NodeIdx]) -> Vec<Value> {
    nodes.iter().map(|&n| position(ds, n)).collect()
}

/// A polygon: closed, with a ring of three corners at least, and an area
/// by its tags.
fn polygon(ds: &DataSet, w: WayIdx, is_area: IsArea) -> bool {
    let nodes = &ds.way(w).nodes;
    mapache_core::is_ring(nodes) && is_area(ds, w)
}

fn way_geometry(ds: &DataSet, w: WayIdx, is_area: IsArea) -> Option<Value> {
    let nodes = &ds.way(w).nodes;
    if nodes.len() < 2 {
        return None;
    }
    if !nodes.iter().all(|&n| ds.is_placed(n)) {
        // The stretches of two known nodes or more, as lines.
        let lines: Vec<Value> = nodes.split(|&n| !ds.is_placed(n)).filter(|s| s.len() >= 2).map(|s| Value::Array(ring(ds, s))).collect();
        return match lines.len() {
            0 => None,
            1 => Some(json!({ "type": "LineString", "coordinates": lines[0] })),
            _ => Some(json!({ "type": "MultiLineString", "coordinates": lines })),
        };
    }
    Some(if polygon(ds, w, is_area) { json!({ "type": "Polygon", "coordinates": [ring(ds, nodes)] }) } else { json!({ "type": "LineString", "coordinates": ring(ds, nodes) }) })
}

/// `depth`: how deep in relations of relations (members of members are
/// left out past a few levels, and cycles end there).
fn geometry(ds: &DataSet, p: Prim, depth: usize, is_area: IsArea) -> Option<Value> {
    match p {
        Prim::Node(n) => ds.is_placed(n).then(|| json!({ "type": "Point", "coordinates": position(ds, n) })),
        Prim::Way(w) => way_geometry(ds, w, is_area),
        Prim::Relation(r) if multipolygon::is_multipolygon(ds, r) => {
            let polygons = multipolygon::placed_polygons(ds, r);
            if polygons.is_empty() {
                return None;
            }
            let polygons: Vec<Value> = polygons
                .iter()
                .map(|(outer, inners)| Value::Array(std::iter::once(outer).chain(inners).map(|r| Value::Array(ring(ds, r))).collect()))
                .collect();
            Some(json!({ "type": "MultiPolygon", "coordinates": polygons }))
        }
        Prim::Relation(r) => {
            if depth > 4 {
                return None;
            }
            let parts: Vec<Value> = ds.relation(r).members.iter().filter(|m| ds.is_live(m.prim)).filter_map(|m| geometry(ds, m.prim, depth + 1, is_area)).collect();
            (!parts.is_empty()).then(|| json!({ "type": "GeometryCollection", "geometries": parts }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The caller's rule, for these tests: buildings are areas.
    fn buildings(ds: &DataSet, w: WayIdx) -> bool {
        ds.tag(Prim::Way(w), "building").is_some()
    }

    fn data() -> DataSet {
        let xml = r#"<osm version="0.6">
          <node id="1" lat="19.0" lon="-99.0"><tag k="amenity" v="bench"/></node>
          <node id="2" lat="19.0" lon="-98.9"/>
          <node id="3" lat="19.1" lon="-98.9"/>
          <node id="4" lat="19.1" lon="-99.0"/>
          <way id="10"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="4"/><nd ref="1"/><tag k="building" v="yes"/></way>
          <way id="11"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="4"/><nd ref="1"/><tag k="highway" v="residential"/></way>
          <way id="12"><nd ref="1"/><nd ref="3"/><tag k="highway" v="footway"/></way>
          <relation id="20"><member type="way" ref="10" role="outer"/><tag k="type" v="multipolygon"/><tag k="landuse" v="grass"/></relation>
          <relation id="21"><member type="node" ref="1" role="stop"/><member type="way" ref="12" role=""/><tag k="type" v="route"/></relation>
        </osm>"#;
        crate::osm_xml::read(xml.as_bytes()).unwrap().0
    }

    fn geometry_of(ds: &DataSet, id: &str) -> Value {
        let p = ds.find(id.parse().unwrap()).unwrap();
        features(ds, &[p], &buildings)["features"][0]["geometry"].clone()
    }

    #[test]
    fn objects_as_geojson() {
        let ds = data();
        let p = ds.find("n1".parse().unwrap()).unwrap();
        let fc = features(&ds, &[p], &buildings);
        assert_eq!(fc["type"], "FeatureCollection");
        let f = &fc["features"][0];
        assert_eq!(f["properties"]["amenity"], "bench");
        assert_eq!(f["properties"]["@id"], "n1");
        assert_eq!(f["geometry"], json!({ "type": "Point", "coordinates": [-99.0, 19.0] }));
        // A closed building is an area; a closed road a loop of line.
        assert_eq!(geometry_of(&ds, "w10")["type"], "Polygon");
        assert_eq!(geometry_of(&ds, "w11")["type"], "LineString");
        assert_eq!(geometry_of(&ds, "w12")["coordinates"], json!([[-99.0, 19.0], [-98.9, 19.1]]));
        let mp = geometry_of(&ds, "r20");
        assert_eq!(mp["type"], "MultiPolygon");
        assert_eq!(mp["coordinates"][0][0].as_array().unwrap().len(), 5);
        let route = geometry_of(&ds, "r21");
        assert_eq!(route["type"], "GeometryCollection");
        assert_eq!(route["geometries"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn nodes_not_downloaded_are_left_out() {
        // A way and a building half downloaded: node 9 is only a reference.
        let xml = r#"<osm version="0.6">
          <node id="1" lat="19.0" lon="-99.0"/>
          <node id="2" lat="19.0" lon="-98.9"/>
          <node id="3" lat="19.1" lon="-98.9"/>
          <node id="4" lat="19.1" lon="-99.0"/>
          <way id="10"><nd ref="1"/><nd ref="2"/><nd ref="9"/><nd ref="3"/><nd ref="4"/><tag k="highway" v="residential"/></way>
          <way id="11"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="9"/><nd ref="1"/><tag k="building" v="yes"/></way>
          <way id="12"><nd ref="1"/><nd ref="9"/><tag k="highway" v="footway"/></way>
        </osm>"#;
        let ds = crate::osm_xml::read(xml.as_bytes()).unwrap().0;
        let text = features(&ds, &[ds.find("w10".parse().unwrap()).unwrap(), ds.find("w11".parse().unwrap()).unwrap()], &buildings).to_string();
        assert!(!text.contains("[0.0,0.0]"), "no point at 0°, 0°: {text}");
        let line = geometry_of(&ds, "w10");
        assert_eq!(line["type"], "MultiLineString");
        assert_eq!(line["coordinates"], json!([[[-99.0, 19.0], [-98.9, 19.0]], [[-98.9, 19.1], [-99.0, 19.1]]]));
        // The building isn't a polygon one can know: its known outline.
        let b = geometry_of(&ds, "w11");
        assert_eq!(b["type"], "LineString");
        assert_eq!(b["coordinates"].as_array().unwrap().len(), 3);
        // One known node: no geometry, no feature.
        let p = ds.find("w12".parse().unwrap()).unwrap();
        assert!(features(&ds, &[p], &buildings)["features"].as_array().unwrap().is_empty());
    }
}
