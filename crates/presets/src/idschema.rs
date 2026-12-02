//! Importer for iD's tagging schema (`@openstreetmap/id-tagging-schema`,
//! ISC license): ~1,700 community-maintained presets and ~750 fields.
//!
//! Reads the published `dist` files (presets, fields and the English
//! translations, which hold names, labels, terms and option labels) and
//! produces a Mapache pack. iD conventions handled:
//! - a preset without `fields`/`moreFields` inherits its parent's
//!   (`amenity/bench` → `amenity`);
//! - `{other/preset}` inside a field list expands to that preset's fields;
//! - `searchable: false` presets still match objects but are not offered
//!   in search;
//! - `universal` fields are offered on every preset as "more fields".

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{Field, FieldKind, Geometry, Pack, Preset};

fn strs(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        // Translations sometimes give terms as "a,b,c".
        Value::String(s) => s.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        _ => Vec::new(),
    }
}

fn tags(v: &Value) -> BTreeMap<String, String> {
    mapache_core::json::string_pairs(v).into_iter().collect()
}

fn kind(t: &str) -> FieldKind {
    match t {
        "combo" | "typeCombo" | "directionalCombo" | "networkCombo" => FieldKind::Combo,
        "radio" => FieldKind::Radio,
        "structureRadio" => FieldKind::Structure,
        // Access for all and per mode, each key its own value.
        "access" => FieldKind::Access,
        "check" | "defaultCheck" | "onewayCheck" => FieldKind::Check,
        "semiCombo" => FieldKind::MultiCombo,
        "number" | "integer" | "roadspeed" | "roadheight" => FieldKind::Number,
        "textarea" => FieldKind::Textarea,
        "url" | "wikipedia" => FieldKind::Url,
        "tel" => FieldKind::Tel,
        "email" => FieldKind::Email,
        "address" => FieldKind::Address,
        "multiCombo" | "manyCombo" => FieldKind::Checks,
        "localized" => FieldKind::Localized,
        "wikidata" => FieldKind::Wikidata,
        "date" => FieldKind::Date,
        "colour" => FieldKind::Colour,
        "identifier" => FieldKind::Identifier,
        // schedule, restrictions…: edited as text on their key (the hours
        // and turns modules have panels of their own).
        _ => FieldKind::Text,
    }
}

/// The address parts worth a form row, in reading order.
const ADDRESS_KEYS: &[&str] = &["addr:street", "addr:housenumber", "addr:unit", "addr:place", "addr:postcode", "addr:city"];

fn humanize(id: &str) -> String {
    let last = id.rsplit('/').next().unwrap_or(id).replace('_', " ");
    mapache_core::text::capitalize(&last)
}

pub fn import(presets_json: &str, fields_json: &str, en_json: &str) -> Result<Pack, String> {
    import_localized(presets_json, fields_json, en_json, None)
}

/// Like `import`, with names, labels and options from another of iD's
/// translations (e.g. es.min.json) where it has them, English elsewhere.
/// Search terms of both languages are kept, so either finds a preset.
pub fn import_localized(presets_json: &str, fields_json: &str, en_json: &str, local_json: Option<&str>) -> Result<Pack, String> {
    let presets: Value = serde_json::from_str(presets_json).map_err(|e| format!("presets: {e}"))?;
    let fields: Value = serde_json::from_str(fields_json).map_err(|e| format!("fields: {e}"))?;
    let en: Value = serde_json::from_str(en_json).map_err(|e| format!("translations: {e}"))?;
    let local: Value = match local_json {
        Some(s) => serde_json::from_str(s).map_err(|e| format!("translations: {e}"))?,
        None => Value::Null,
    };
    let local_tr = local.as_object().and_then(|o| o.values().next()).map(|v| &v["presets"]).unwrap_or(&Value::Null);
    let tr_en = &en["en"]["presets"];
    // English with the local translation laid over it, per entry.
    let overlay = |a: &Value, b: &Value| -> Value {
        let mut m = a.as_object().cloned().unwrap_or_default();
        if let Some(o) = b.as_object() {
            for (k, v) in o {
                match (k.as_str(), m.get(k)) {
                    ("terms" | "aliases", Some(old)) => {
                        let mut all = strs(v);
                        all.extend(strs(old));
                        m.insert(k.clone(), Value::from(all));
                    }
                    ("options", Some(old)) => {
                        let mut opts = old.as_object().cloned().unwrap_or_default();
                        if let Some(lo) = v.as_object() {
                            opts.extend(lo.clone());
                        }
                        m.insert(k.clone(), Value::Object(opts));
                    }
                    _ => {
                        m.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        Value::Object(m)
    };
    let field_tr = |id: &str| overlay(&tr_en["fields"][id], &local_tr["fields"][id]);
    let preset_tr = |id: &str| overlay(&tr_en["presets"][id], &local_tr["presets"][id]);
    let presets = presets.as_object().ok_or("presets: not an object")?;
    let fields_obj = fields.as_object().ok_or("fields: not an object")?;

    // ---- fields
    let mut out_fields = BTreeMap::new();
    for (id, f) in fields_obj {
        let t = &field_tr(id);
        let k = kind(f["type"].as_str().unwrap_or("text"));
        let key = match (f["key"].as_str(), f["type"].as_str()) {
            (Some(key), _) => key.to_string(),
            (None, Some("access")) => strs(&f["keys"]).into_iter().next().unwrap_or_default(),
            _ => String::new(),
        };
        let mut option_labels = BTreeMap::new();
        let mut option_descriptions = BTreeMap::new();
        if let Some(o) = t["options"].as_object() {
            for (val, label) in o {
                let l = label.as_str().or(label["title"].as_str()).unwrap_or(val);
                option_labels.insert(val.clone(), l.to_string());
                if let Some(d) = label["description"].as_str() {
                    option_descriptions.insert(val.clone(), d.to_string());
                }
            }
        }
        // An access field's modes by name (All, Foot…).
        let key_labels: BTreeMap<String, String> = t["types"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
        let mut options = strs(&f["options"]);
        if options.is_empty() {
            options = option_labels.keys().cloned().collect();
        }
        let keys = match k {
            FieldKind::Address => {
                let all = strs(&f["keys"]);
                ADDRESS_KEYS.iter().filter(|k| all.iter().any(|a| a == *k)).map(|k| k.to_string()).collect()
            }
            FieldKind::Structure | FieldKind::Checks | FieldKind::Wikidata | FieldKind::Access => strs(&f["keys"]),
            _ => Vec::new(),
        };
        let requires = f["prerequisiteTag"].as_object().map(|r| crate::Requires {
            key: r.get("key").and_then(Value::as_str).unwrap_or("").to_string(),
            value: r.get("value").and_then(Value::as_str).map(str::to_string),
            value_not: r.get("valueNot").and_then(Value::as_str).map(str::to_string),
            key_not: r.get("keyNot").and_then(Value::as_str).map(str::to_string),
        });
        if key.is_empty() && keys.is_empty() {
            continue;
        }
        out_fields.insert(
            id.clone(),
            Field {
                key,
                keys,
                label: t["label"].as_str().map(str::to_string).unwrap_or_else(|| humanize(id)),
                kind: k,
                options,
                option_labels,
                option_descriptions,
                key_labels,
                placeholder: t["placeholder"].as_str().unwrap_or("").to_string(),
                universal: f["universal"].as_bool().unwrap_or(false),
                requires,
                regional: f["locationSet"].is_object() && !strs(&f["locationSet"]["include"]).iter().any(|c| c == "Planet" || c == "001"),
                url_format: f["urlFormat"].as_str().map(str::to_string),
                pattern: f["pattern"].as_str().map(str::to_string),
            },
        );
    }

    // ---- field lists, with inheritance and {preset} references
    fn resolve(
        presets: &serde_json::Map<String, Value>,
        id: &str,
        which: &str,
        depth: usize,
    ) -> Vec<String> {
        if depth > 8 {
            return Vec::new();
        }
        let own = presets.get(id).map(|p| &p[which]);
        let list = match own {
            Some(Value::Array(_)) => strs(own.unwrap()),
            // No list: inherit from the parent preset id.
            _ => match id.rsplit_once('/') {
                Some((parent, _)) => return resolve(presets, parent, which, depth + 1),
                None => return Vec::new(),
            },
        };
        let mut out = Vec::new();
        for f in list {
            if let Some(r) = f.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
                out.extend(resolve(presets, r, which, depth + 1));
            } else {
                out.push(f);
            }
        }
        out.dedup();
        out
    }

    // ---- presets
    let mut out = Vec::new();
    for (id, p) in presets {
        let geometry: Vec<Geometry> = strs(&p["geometry"])
            .iter()
            .filter_map(|g| match g.as_str() {
                "point" => Some(Geometry::Point),
                "vertex" => Some(Geometry::Vertex),
                "line" => Some(Geometry::Line),
                "area" => Some(Geometry::Area),
                "relation" => Some(Geometry::Relation),
                _ => None,
            })
            .collect();
        let t = &preset_tr(id);
        let known = |list: Vec<String>| list.into_iter().filter(|f| out_fields.contains_key(f)).collect::<Vec<_>>();
        out.push(Preset {
            id: id.clone(),
            name: t["name"].as_str().map(str::to_string).unwrap_or_else(|| humanize(id)),
            terms: strs(&t["terms"]),
            aliases: strs(&t["aliases"]),
            geometry,
            tags: tags(&p["tags"]),
            add_tags: tags(&p["addTags"]),
            remove_tags: tags(&p["removeTags"]),
            fields: known(resolve(presets, id, "fields", 0)),
            more_fields: known(resolve(presets, id, "moreFields", 0)),
            match_score: p["matchScore"].as_f64().unwrap_or(1.0) as f32,
            searchable: p["searchable"].as_bool().unwrap_or(true),
            roles: Vec::new(),
            icon: p["icon"].as_str().map(str::to_string),
            // Already resolved in the built schema ({other/preset} expanded).
            expected_vertices: strs(&p["related"]["expectedVertices"]),
        });
    }
    Ok(Pack {
        id: "id-tagging-schema".into(),
        name: "OpenStreetMap (iD tagging schema)".into(),
        version: "7.3.0".into(),
        description: "Community presets from the iD editor's tagging schema (ISC license)".into(),
        fields: out_fields,
        presets: out,
    })
}
