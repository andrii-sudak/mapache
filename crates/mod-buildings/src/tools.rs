//! Changing buildings' 3D tags: tool `building_set` {key, value} on the
//! selected buildings and parts (all of them: a value copied to several).
//! Levels are whole numbers, heights meters; null or "" removes the tag.

use mapache_core::{Command, DataSet, Edit, Prim};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use serde_json::Value;

use crate::{kind, meters, whole, FIELDS, HEIGHT_KEYS, LEVEL_KEYS};

pub struct SetBuilding;

/// The value as it goes in the tag, or why it can't.
pub fn normalize(key: &str, value: &str) -> Result<String, String> {
    let v = value.trim();
    if LEVEL_KEYS.contains(&key) {
        return match whole(v) {
            Some(n) if n <= 300 => Ok(n.to_string()),
            _ => Err(format!("{key} takes a whole number of levels, not {v}")),
        };
    }
    if HEIGHT_KEYS.contains(&key) {
        let m = meters(&v.replace(',', ".")).filter(|m| *m <= 1000.0).ok_or_else(|| format!("{key} takes meters, not {v}"))?;
        // Feet as typed (40', 12'6"): valid, and what the user said.
        if v.contains('\'') {
            return Ok(v.to_string());
        }
        return Ok(format!("{}", (m * 100.0).round() / 100.0));
    }
    if key == "roof:angle" {
        let d = crate::angle(&v.replace(',', ".")).ok_or_else(|| format!("{key} takes degrees between 0 and 90, not {v}"))?;
        return Ok(format!("{}", (d * 10.0).round() / 10.0));
    }
    if key == "roof:direction" {
        let d = crate::direction(v).ok_or_else(|| format!("{key} takes degrees (0 north, 90 east) or N, NE, E…, not {v}"))?;
        // A compass point as typed (upper case), degrees as a whole number.
        return Ok(if v.parse::<f64>().is_ok() || v.ends_with('°') { format!("{}", d.round() as i64 % 360) } else { v.to_uppercase() });
    }
    if key == "roof:orientation" {
        return match v {
            "along" | "across" => Ok(v.into()),
            _ => Err(format!("{key} is along or across, not {v}")),
        };
    }
    if key == "roof:shape" {
        // A misspelling as what it means.
        return Ok(crate::roof_shape(v).filter(|s| *s != "many").unwrap_or(v).to_string());
    }
    if key.ends_with(":colour") {
        let ok = crate::model::colour(v).is_some() || v.chars().all(|c| c.is_ascii_alphabetic());
        return if ok { Ok(v.to_lowercase()) } else { Err(format!("{key} takes a colour name or #rrggbb, not {v}")) };
    }
    Ok(v.to_string())
}

impl Tool for SetBuilding {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "building_set",
            icon: "building-2",
            name: "Set building height and roof",
            description: "Set a 3D tag on the selected buildings and building parts (params: key: building:levels, height, roof:shape, roof:levels, roof:height, roof:angle, roof:direction, roof:orientation, building:min_level, min_height, building:colour, roof:colour, building:material, roof:material or building:levels:underground; value, null removes)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        if sel.iter().any(|&p| kind(ds, p).is_some()) { Ok(()) } else { Err("Select a building".into()) }
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let key = mapache_tools::str_param(params, "key")?;
        let key = *FIELDS.iter().find(|k| **k == key).ok_or_else(|| format!("not a building tag: {key}"))?;
        // A string or a number (scripts pass 12); null or "" removes it.
        let given = match params.get("value") {
            Some(Value::Number(n)) => Some(n.to_string()),
            Some(Value::String(v)) => Some(v.trim().to_string()).filter(|v| !v.is_empty()),
            Some(Value::Null) | None => None,
            Some(other) => return Err(format!("value: a string or a number, not {other}")),
        };
        let value = match given {
            Some(v) => Some(normalize(key, &v)?),
            None => None,
        };
        let targets: Vec<Prim> = sel.iter().copied().filter(|&p| kind(ds, p).is_some()).collect();
        if targets.is_empty() {
            return Err("Select a building".into());
        }
        let mut cmd = Command::new("Set building tags");
        for p in targets {
            if ds.tag(p, key) == value.as_deref() {
                continue;
            }
            let tags = ds.tags_with(p, &[(key, value.as_deref())]);
            cmd.push(Edit::Tags { prim: p, tags });
        }
        Ok(Output { command: cmd, select: None })
    }
}
