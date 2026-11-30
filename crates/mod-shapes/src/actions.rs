//! The module's actions: `shapes.editor` opens the window (with a design
//! to start from), `shapes.edit` opens areas of the map in it. They only
//! ask the app to show it (`ActionOutput::show`); without a window (the
//! CLI) they answer with what it would open, which `tool.shape_apply`
//! takes back.


use mapache_editor::module::{ActionContext, ActionOutput};
use mapache_editor::ActionSpec;
use serde_json::{json, Value};

use crate::Design;

pub fn specs() -> Vec<ActionSpec> {
    vec![
        ActionSpec::new(
            "shapes.edit",
            "Edit precisely",
            "Shapes",
            "drafting-compass",
            "Open closed ways or multipolygons (ids, else the selection) in the precision shapes window, in their own axes (x along the first outline's longest side): answers the design with each point's node, and at and rotation, for tool.shape_apply",
            &[("ids", "the areas (else the selection)", false), ("at", "[lat, lon] of the axes' origin, with rotation (else along the longest side)", false), ("rotation", "the axes' turn, degrees clockwise, with at", false)],
        ),
        ActionSpec::new(
            "shapes.editor",
            "Precision shapes",
            "Shapes",
            "drafting-compass",
            "Open the precision shapes window (with a design to start from: {shapes: [{rings: [{pts: [[x, y], ...]}]}]}, metres east and north)",
            &[("design", "a design to open (shapes of rings of [x, y] metres)", false)],
        ),
    ]
}

pub fn run(id: &str, params: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
    match id {
        "shapes.edit" => {
            let ds = cx.ds.ok_or("no layer")?;
            let sel = mapache_tools::prims_param(ds, cx.selection, params, "ids")?;
            // In axes given (opened again after it was put back).
            let axes = match (mapache_tools::latlon_param(params, "at")?, params.get("rotation").and_then(Value::as_f64)) {
                (Some(a), Some(r)) => Some((a, r)),
                _ => None,
            };
            let (design, at, rotation) = crate::existing::open_in(ds, &sel, axes)?;
            Ok(ActionOutput::show(json!({ "design": design, "at": [at.lat(), at.lon()], "rotation": rotation, "edit": true })))
        }
        "shapes.editor" => {
            let design = match params.get("design") {
                None | Some(Value::Null) => None,
                Some(v) => Some(serde_json::from_value::<Design>(v.clone()).map_err(|e| format!("\"design\": {e}"))?),
            };
            Ok(ActionOutput::show(json!({ "design": design })))
        }
        _ => Err(format!("unknown action {id}")),
    }
}
