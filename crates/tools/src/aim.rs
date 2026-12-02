//! Point the selected points at a place: their direction (or another
//! direction key) set to the bearing toward it, as a click on the map
//! sets it.

use mapache_core::{Command, DataSet, Edit, Prim};
use serde_json::Value;

use crate::util::latlon_param;
use crate::{Category, Output, Tool, ToolInfo};

pub struct AimDirection;

impl Tool for AimDirection {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "aim_direction",
            icon: "crosshair",
            name: "Point it at",
            description: "Set where the selected points face toward a place (params: at: [lat, lon]; key: direction (default) or another direction key such as camera:direction; shift: true rounds to the nearest 45°), in whole degrees from north",
            // Run from the direction field's button, with a click's place.
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        if sel.iter().any(|p| p.node().is_some()) {
            Ok(())
        } else {
            Err("Select a point first".into())
        }
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let at = latlon_param(params, "at")?.ok_or("give \"at\": [lat, lon]")?.project();
        let key = params.get("key").and_then(Value::as_str).unwrap_or("direction");
        if !mapache_core::facing::KEYS.contains(&key) {
            return Err(format!("\"{key}\" isn't a direction key ({})", mapache_core::facing::KEYS.join(", ")));
        }
        let snap = params.get("shift").and_then(Value::as_bool) == Some(true);
        let mut cmd = Command::new("Point it at");
        for n in sel.iter().filter_map(|p| p.node()) {
            let from = ds.coord(n).project();
            let (dx, dy) = (at.x - from.x, at.y - from.y);
            if dx == 0.0 && dy == 0.0 {
                continue;
            }
            let d = dx.atan2(dy).to_degrees().rem_euclid(360.0);
            let d = if snap { (d / 45.0).round() * 45.0 } else { d.round() } as i64 % 360;
            let p = Prim::Node(n);
            let value = d.to_string();
            if ds.tag(p, key) != Some(value.as_str()) {
                let tags = ds.tags_with(p, [(key, Some(value.as_str()))]);
                cmd.push(Edit::Tags { prim: p, tags });
            }
        }
        Ok(Output { command: cmd, select: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{n, B};

    #[test]
    fn points_face_the_place_clicked() {
        let mut b = B::new();
        let sign = b.point(0.0, 0.0);
        let camera = b.point(0.0, 0.001);
        let mut ds = b.done();
        // East of the sign: 90°.
        let out = AimDirection.run(&mut ds, &[n(sign)], &serde_json::json!({ "at": [0.0, 0.001] })).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.tag(Prim::Node(sign), "direction"), Some("90"));
        // A bit east of south from the camera, snapped: 180.
        let out = AimDirection.run(&mut ds, &[n(camera)], &serde_json::json!({ "at": [-0.001, 0.00105], "key": "camera:direction", "shift": true })).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.tag(Prim::Node(camera), "camera:direction"), Some("180"));
        assert_eq!(ds.tag(Prim::Node(camera), "direction"), None, "only the key asked");
        assert!(AimDirection.run(&mut ds, &[n(sign)], &serde_json::json!({ "at": [0.0, 0.001], "key": "name" })).is_err());
        assert!(AimDirection.check(&ds, &[]).is_err());
    }
}
