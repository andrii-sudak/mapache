//! Changing a street's sidewalks: tool `sidewalk_set` {way, side, key,
//! value}. side: left, right or both (as seen along the way); key:
//! presence (yes, no, separate; null: unknown), surface, width,
//! smoothness (null removes). The road's sidewalk tags are rewritten in
//! one tidy form (see tags::write).

use mapache_core::{Command, DataSet, Edit, Prim};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use serde_json::Value;

use crate::tags::{self, Presence, LEFT, RIGHT};

pub struct SetSidewalk;

impl Tool for SetSidewalk {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "sidewalk_set",
            icon: "footprints",
            name: "Set a street's sidewalk",
            description: "Say whether a side of the street has a sidewalk and how it is (params: way, side: left, right or both, key: presence, surface, width or smoothness, value; null clears)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let w = mapache_tools::way_param(ds, sel, params, "way", "Select a street")?;
        if !crate::is_street(ds, w) {
            return Err("Not a street that can have sidewalks".into());
        }
        let which: &[usize] = match params.get("side").and_then(Value::as_str).unwrap_or("both") {
            "left" => &[LEFT],
            "right" => &[RIGHT],
            "both" => &[LEFT, RIGHT],
            s => return Err(format!("side must be left, right or both, not {s}")),
        };
        let key = mapache_tools::str_param(params, "key")?;
        let value = params.get("value").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        let mut sides = tags::read(ds, w);
        for &i in which {
            match key {
                "presence" => {
                    sides[i].presence = Presence::parse(value.as_deref().unwrap_or("")).ok_or_else(|| format!("presence must be yes, no or separate, not {}", value.clone().unwrap_or_default()))?;
                }
                "surface" | "smoothness" => sides[i].set_attr(key, value.clone()),
                "width" => {
                    if let Some(v) = &value {
                        let n = mapache_core::measure::metres(&v.replace(',', ".")).ok_or_else(|| format!("width must be meters, not {v}"))?;
                        if !(0.1..=30.0).contains(&n) {
                            return Err(format!("width must be meters, not {v}"));
                        }
                        sides[i].width = Some(format!("{}", (n * 100.0).round() / 100.0));
                    } else {
                        sides[i].width = None;
                    }
                }
                k => return Err(format!("unknown key {k}")),
            }
            // Saying how it is means there is one.
            if key != "presence" && value.is_some() && sides[i].presence != Presence::Yes {
                sides[i].presence = Presence::Yes;
            }
        }
        let changes = tags::write(ds, w, &sides);
        let mut cmd = Command::new("Set a street's sidewalk");
        if !changes.is_empty() {
            let tags = ds.tags_with(Prim::Way(w), changes.iter());
            cmd.push(Edit::Tags { prim: Prim::Way(w), tags });
        }
        Ok(Output { command: cmd, select: None })
    }
}
