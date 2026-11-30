//! Tool `brand_set` {id, only_missing}: the tags of an entry of the Name
//! Suggestion Index (a brand, an operator…) on the selected places: every
//! tag of it that differs, except those a place keeps (its own name for
//! some operators); with `only_missing`, only the keys a place lacks.

use mapache_core::{Command, DataSet, Edit, Prim};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use serde_json::Value;

pub struct SetBrand;

impl Tool for SetBrand {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "brand_set",
            icon: "badge-check",
            name: "Set a brand's tags",
            description: "Set the tags of a brand, operator or network of the Name Suggestion Index on the selected places (params: id: the entry's id; only_missing: true adds only the keys a place lacks)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        if sel.is_empty() { Err("Select a place".into()) } else { Ok(()) }
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let id = mapache_tools::str_param(params, "id")?;
        let only_missing = params.get("only_missing").and_then(Value::as_bool).unwrap_or(false);
        let index = crate::index().ok_or("The brand index isn't loaded yet")?;
        let item = index.item(id).ok_or_else(|| format!("No brand with the id {id}"))?;
        let mut cmd = Command::new(format!("Set the tags of {}", item.name));
        for &p in sel {
            let changes: Vec<(String, String)> = item.changes(ds, p).into_iter().filter(|(_, have, _)| !only_missing || have.is_none()).map(|(k, _, v)| (k, v)).collect();
            if changes.is_empty() {
                continue;
            }
            let set: Vec<(&str, Option<&str>)> = changes.iter().map(|(k, v)| (k.as_str(), Some(v.as_str()))).collect();
            let tags = ds.tags_with(p, &set);
            cmd.push(Edit::Tags { prim: p, tags });
        }
        Ok(Output { command: cmd, select: None })
    }
}
