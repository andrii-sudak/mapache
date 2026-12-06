//! The processing toolbox.
//!
//! A tool is a pure function: (data, selection, params) -> command. Tools
//! never touch the UI or the undo history, so they can be previewed, chained,
//! tested and called from scripts or the CLI exactly like from a button.
//! The editor registers every tool as the action `tool.<id>`.

mod aim;
mod areas;
mod cad;
mod delete;
mod geometry;
mod topology;
pub mod split;
mod relations;
pub mod members;
pub mod merge;
mod more;
mod transform;
mod util;

use mapache_core::{Command, DataSet, Prim};
use serde_json::Value;

pub use more::offset_line;
pub use relations::{connect_at, ways_in_order, SortMembers};
pub use util::{bbox, bbox_param, bool_param, collect_nodes, insert_between, PendingWays, lat_lon_params, latlon, latlon_param, node_param, num_param, prim_param, prims_param, remove_nodes_from_way, str_param, u64_param, way_param};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Edit,
    /// Move, turn, scale or flip the selection as it is.
    Transform,
    Geometry,
    Topology,
    Relations,
    /// Tools from the public transport module.
    Transit,
    /// Run from a module's panel with parameters it fills in (a turn in a
    /// junction…): not in menus, the contextual bar, the radial menu or
    /// the palette.
    Panel,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Edit => "Edit",
            Category::Transform => "Transform",
            Category::Geometry => "Geometry",
            Category::Topology => "Topology",
            Category::Relations => "Relations",
            Category::Transit => "Public transport",
            Category::Panel => "Panels",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ParamKind {
    Number { default: f64, min: f64, max: f64, unit: &'static str },
    Bool { default: bool },
    /// Free text (empty: none).
    Text { default: &'static str },
    /// One of these values, each with its label.
    Choice { default: &'static str, options: &'static [(&'static str, &'static str)] },
}

/// One tool parameter; the UI builds its form from these.
#[derive(Clone, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ParamKind,
}

#[derive(Clone, Debug)]
pub struct ToolInfo {
    /// Stable id. The action id is `tool.<id>`.
    pub id: &'static str,
    /// Lucide icon name (https://lucide.dev/icons), e.g. "scissors".
    pub icon: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: Category,
    /// Default key binding, e.g. "R", "Shift+Y".
    pub shortcut: Option<&'static str>,
    pub params: Vec<ParamSpec>,
}

pub struct Output {
    pub command: Command,
    /// Selection after applying, if the tool wants to change it.
    pub select: Option<Vec<Prim>>,
}

impl Output {
    pub fn new(command: Command) -> Self {
        Output { command, select: None }
    }
}

pub trait Tool: Send + Sync {
    fn info(&self) -> ToolInfo;
    /// Cheap applicability test: Ok if `run` makes sense for this selection.
    /// The error text explains to the user what is missing.
    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String>;
    /// Compute the command. May allocate (hidden) primitives in `ds`, but
    /// must not change any visible state.
    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String>;
}

/// Refuse a number outside its spec's range, or not a number: a script
/// or an agent may send anything (the app's fields keep to the range).
/// Run before every tool (`Editor::preview_tool`).
pub fn check_params(info: &ToolInfo, params: &Value) -> Result<(), String> {
    for p in &info.params {
        let ParamKind::Number { min, max, unit, .. } = p.kind else { continue };
        let Some(v) = params.get(p.name).filter(|v| !v.is_null()) else { continue };
        let n = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| format!("\"{}\" must be a number", p.name))?;
        if n < min || n > max {
            let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
            return Err(format!("\"{}\" must be between {min} and {max}{unit}", p.name));
        }
    }
    Ok(())
}

/// Read a number parameter, falling back to the spec default (its range
/// is checked before the tool runs: `check_params`).
pub fn param_f64(info: &ToolInfo, params: &Value, name: &str) -> f64 {
    let default = info
        .params
        .iter()
        .find(|p| p.name == name)
        .map(|p| match p.kind {
            ParamKind::Number { default, .. } => default,
            ParamKind::Bool { default } => default as u8 as f64,
            ParamKind::Text { .. } | ParamKind::Choice { .. } => 0.0,
        })
        .unwrap_or(0.0);
    params.get(name).and_then(Value::as_f64).unwrap_or(default)
}

/// Read a text or choice parameter (trimmed), falling back to the spec
/// default.
pub fn param_str(info: &ToolInfo, params: &Value, name: &str) -> String {
    let default = info
        .params
        .iter()
        .find(|p| p.name == name)
        .map(|p| match p.kind {
            ParamKind::Text { default } | ParamKind::Choice { default, .. } => default,
            _ => "",
        })
        .unwrap_or("");
    params.get(name).and_then(Value::as_str).unwrap_or(default).trim().to_string()
}

/// Every built-in tool.
pub fn builtin() -> Vec<Box<dyn Tool>> {
    // In the order menus list them (by category).
    vec![
        Box::new(delete::Delete),
        Box::new(delete::Purge),
        Box::new(merge::MergeInto),
        Box::new(more::Duplicate),
        Box::new(more::ExtractPoint),
        Box::new(geometry::Move),
        Box::new(more::Rotate),
        Box::new(transform::Scale),
        Box::new(transform::Mirror),
        Box::new(transform::MirrorVertical),
        Box::new(geometry::AlignLine),
        Box::new(transform::Distribute),
        Box::new(geometry::AlignCircle),
        Box::new(transform::CreateCircle),
        Box::new(geometry::Orthogonalize),
        Box::new(geometry::Perpendicular),
        Box::new(geometry::Simplify),
        Box::new(geometry::Reverse),
        Box::new(more::Parallel),
        Box::new(transform::Extrude),
        Box::new(aim::AimDirection),
        Box::new(topology::Split),
        Box::new(topology::Combine),
        Box::new(topology::Merge),
        Box::new(more::Unglue),
        Box::new(areas::JoinAreas),
        Box::new(areas::SplitArea),
        Box::new(cad::JoinCrossings),
        Box::new(cad::Extend),
        Box::new(cad::Trim),
        Box::new(cad::ConnectEnds),
        Box::new(relations::CreateRelation),
        Box::new(relations::CreateMultipolygon),
        Box::new(relations::UpdateMultipolygon),
        Box::new(relations::SortMembers),
    ]
}

#[cfg(test)]
pub(crate) mod testutil {
    use mapache_core::{DataSet, NodeIdx, Prim, WayIdx};

    /// Builds small datasets for tests.
    pub use mapache_core::testkit::Builder as B;
    pub fn w(w: WayIdx) -> Prim {
        Prim::Way(w)
    }
    pub fn n(n: NodeIdx) -> Prim {
        Prim::Node(n)
    }
    /// A node's place in ground metres about the first node: for checking
    /// sizes and angles as they are on the ground.
    pub fn ground(ds: &DataSet, n: NodeIdx) -> mapache_core::EastNorth {
        crate::util::Local::around(ds, &[NodeIdx(0)]).en(ds, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_out_of_their_range_are_refused() {
        let info = ToolInfo { id: "t", icon: "", name: "T", description: "", category: Category::Edit, shortcut: None, params: vec![ParamSpec { name: "reach", label: "Reach", kind: ParamKind::Number { default: 10.0, min: 1.0, max: 100.0, unit: "m" } }] };
        assert_eq!(check_params(&info, &json!({ "reach": 5000 })), Err("\"reach\" must be between 1 and 100 m".into()));
        assert!(check_params(&info, &json!({ "reach": "far" })).is_err());
        assert!(check_params(&info, &json!({ "reach": 42.5 })).is_ok() && check_params(&info, &json!({})).is_ok());
        assert_eq!(param_f64(&info, &json!({}), "reach"), 10.0);
    }
}
