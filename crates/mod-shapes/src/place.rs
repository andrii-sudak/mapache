//! Tool `shape_place`: a design put on the map at a place, turned, on the
//! ground's scale there. A shape without holes becomes a closed way; one
//! with holes a multipolygon of closed ways (its only tag `type`, what
//! makes it one). Nothing else is tagged: its kind is chosen after.

use mapache_core::geodesy::Plane;
use mapache_core::{Command, DataSet, Edit, LatLon, Member, Prim};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use serde_json::Value;

use crate::{Design, Shape};

pub struct PlaceShape;

/// Where a point of the map lands in a design whose origin is at `at`,
/// turned `rotation` degrees clockwise (the inverse of [`to_map`]).
pub fn from_map(at: LatLon, rotation: f64, p: LatLon) -> [f64; 2] {
    mapache_core::plane::rotate(Plane::new(at).to_plane(p), [0.0, 0.0], rotation.to_radians())
}

/// A shape as new objects: a closed way, or with holes a multipolygon of
/// closed ways (tagged only `type`). Its edits go into `cmd`.
pub fn new_objects(ds: &mut DataSet, cmd: &mut Command, shape: &Shape, at: LatLon, rotation: f64) -> Prim {
    let (outer, inner) = (ds.intern("outer"), ds.intern("inner"));
    let mut ways = Vec::new();
    for ring in &shape.rings {
        ways.push(new_ring(ds, cmd, &ring.pts, at, rotation));
    }
    if ways.len() == 1 {
        return Prim::Way(ways[0]);
    }
    let members = ways.iter().enumerate().map(|(k, &w)| Member { prim: Prim::Way(w), role: if k == 0 { outer } else { inner } }).collect();
    let r = cmd.add_relation(ds, members);
    let tags = ds.make_tags([("type", "multipolygon")]);
    cmd.push(Edit::Tags { prim: Prim::Relation(r), tags });
    Prim::Relation(r)
}

/// A new closed way through new nodes at `pts`.
pub fn new_ring(ds: &mut DataSet, cmd: &mut Command, pts: &[[f64; 2]], at: LatLon, rotation: f64) -> mapache_core::WayIdx {
    let mut nodes = Vec::with_capacity(pts.len() + 1);
    for &p in pts {
        let n = cmd.add_node(ds, to_map(at, rotation, p));
        nodes.push(n);
    }
    nodes.push(nodes[0]);
    let w = cmd.add_way(ds, nodes);
    w
}

/// Where a design's point `p` (metres east and north) lands with the
/// design's origin at `at` and turned `rotation` degrees clockwise: on
/// the ground's plane there ([`Plane`]), so its sizes and angles are
/// true on the ellipsoid.
pub fn to_map(at: LatLon, rotation: f64, p: [f64; 2]) -> LatLon {
    // Clockwise: east goes south, north goes east.
    Plane::new(at).to_map(mapache_core::plane::rotate(p, [0.0, 0.0], -rotation.to_radians()))
}

impl Tool for PlaceShape {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "shape_place",
            icon: "drafting-compass",
            name: "Place a precise shape",
            description: "Put a design on the map (params: design: {shapes: [{rings: [{pts: [[x, y], …]}]}]} in metres east and north of its origin, the first ring of a shape its outline, the others holes; at: [lat, lon] where its origin goes; rotation: degrees clockwise, default 0). A shape becomes an untagged closed way, one with holes a multipolygon",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, _sel: &[Prim], params: &Value) -> Result<Output, String> {
        let design: Design = serde_json::from_value(params.get("design").cloned().ok_or("missing \"design\"")?).map_err(|e| format!("\"design\": {e}"))?;
        if let Some(p) = design.problem() {
            return Err(p);
        }
        let at = mapache_tools::latlon_param(params, "at")?.ok_or("missing \"at\": [lat, lon]")?;
        let rotation = params.get("rotation").and_then(Value::as_f64).unwrap_or(0.0);
        if !rotation.is_finite() {
            return Err("\"rotation\" is a number of degrees".into());
        }
        let mut cmd = Command::new("Place a precise shape");
        let placed = design.shapes.iter().map(|shape| new_objects(ds, &mut cmd, shape, at, rotation)).collect();
        Ok(Output { command: cmd, select: Some(placed) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ops, Ring, Shape};
    use serde_json::json;

    fn metres(a: LatLon, b: LatLon) -> f64 {
        mapache_core::geodesy::distance(a, b)
    }

    #[test]
    fn a_design_lands_true_to_size_and_turned() {
        let at = LatLon::from_degrees(40.4168, -3.7038);
        let a = to_map(at, 0.0, [0.0, 0.0]);
        let b = to_map(at, 0.0, [10.0, 0.0]);
        assert!((metres(a, b) - 10.0).abs() < 0.01, "{}", metres(a, b));
        // North too: the map's projection is 0.4 % short that way here.
        let n = to_map(at, 0.0, [0.0, 10.0]);
        assert!((metres(a, n) - 10.0).abs() < 0.01, "{}", metres(a, n));
        assert!((a.lat() - b.lat()).abs() < 1e-9 && b.lon() > a.lon(), "along x is east");
        // Turned 90° clockwise, east goes south.
        let c = to_map(at, 90.0, [10.0, 0.0]);
        assert!(c.lat() < a.lat() && (c.lon() - a.lon()).abs() < 1e-9);
        assert!((metres(a, c) - 10.0).abs() < 0.01);
    }

    #[test]
    fn to_the_map_and_back() {
        let at = LatLon::from_degrees(19.4443, -99.1668);
        for rot in [0.0, 33.0, -120.0] {
            let p = [12.5, -3.25];
            let q = from_map(at, rot, to_map(at, rot, p));
            // Coordinates are kept in 1e-7 degrees: about a centimetre.
            assert!((q[0] - p[0]).abs() < 0.02 && (q[1] - p[1]).abs() < 0.02, "{rot}: {q:?}");
        }
    }

    #[test]
    fn shapes_placed_as_ways_and_multipolygons_untagged() {
        let mut ds = DataSet::new();
        let hole = Ring::new(vec![[2.0, 2.0], [2.0, 4.0], [4.0, 4.0], [4.0, 2.0]]);
        let design = Design { shapes: vec![Shape { rings: vec![ops::rectangle(10.0, 6.0)], source: None }, Shape { rings: vec![ops::rectangle(10.0, 10.0), hole], source: None }] };
        let out = PlaceShape.run(&mut ds, &[], &json!({ "design": design, "at": [0.0, 0.0] })).unwrap();
        let sel = out.select.unwrap();
        assert_eq!(sel.len(), 2);
        let mut history = mapache_core::History::default();
        history.commit(&mut ds, out.command);
        let Prim::Way(w) = sel[0] else { panic!("a way first") };
        assert!(ds.way(w).is_closed() && ds.way(w).nodes.len() == 5);
        assert!(ds.tags(sel[0]).is_empty(), "untagged");
        let Prim::Relation(r) = sel[1] else { panic!("then a multipolygon") };
        assert_eq!(ds.tag(sel[1], "type"), Some("multipolygon"));
        assert_eq!(ds.tags(sel[1]).len(), 1, "type only");
        let roles: Vec<&str> = ds.relation(r).members.iter().map(|m| ds.str(m.role)).collect();
        assert_eq!(roles, ["outer", "inner"]);
    }

    #[test]
    fn a_bad_design_is_refused() {
        let mut ds = DataSet::new();
        let bad = json!({ "design": { "shapes": [{ "rings": [{ "pts": [[0, 0], [1, 0]] }] }] }, "at": [0.0, 0.0] });
        assert!(PlaceShape.run(&mut ds, &[], &bad).is_err());
        assert!(PlaceShape.run(&mut ds, &[], &json!({ "design": { "shapes": [] }, "at": [0.0, 0.0] })).is_err());
    }
}
