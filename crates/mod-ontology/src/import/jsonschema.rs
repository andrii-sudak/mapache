//! A JSON Schema in the OpenSidewalks way (draft-07, one file,
//! `definitions`): each feature a definition whose `geometry` is a
//! GeoJSON type and whose `properties` are a `…Fields` definition of OSM
//! keys. Each feature becomes a class: its required keys with one value
//! are its tags; other required keys are required; `enum`, `type`,
//! `minimum`, `maximum` and `pattern` become constraints (enums closed,
//! as OSW means them); `additionalProperties: false` closes the class.
//!
//! OSW's own keys (`_id`, `_u_id`, `_v_id`: its graph serialization) and
//! `ext:*` are left out. OSW's numbers are bare (metres, a ratio); OSM
//! writes `2 m` and `5%`, so lengths take metres and `incline` a ratio.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::pack::{Class, Constraint, Geometry, Need, Pack, PropertyRef, Text, ValueType, FORMAT};

/// Keys measured in metres, and as a ratio.
const METRES: &[&str] = &["width", "length", "height", "maxheight", "maxwidth", "est_width"];
const RATIO: &[&str] = &["incline"];

fn name_of(def: &str) -> String {
    // "CurbRamp" → "Curb ramp".
    let mut out = String::new();
    for (i, ch) in def.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn resolve<'a>(root: &'a Value, v: &'a Value) -> &'a Value {
    match v.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/definitions/")) {
        Some(name) => root["definitions"].get(name).unwrap_or(v),
        None => v,
    }
}

/// The schema as a pack, and what wasn't taken.
pub fn translate(text: &str, id: &str) -> Result<(Pack, Vec<String>), String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
    let defs = root.get("definitions").and_then(Value::as_object).ok_or("not an OpenSidewalks-style schema: no \"definitions\"")?;
    let mut report = Vec::new();
    let mut classes = Vec::new();
    let mut untagged = Vec::new();
    let mut skipped_keywords: BTreeMap<String, usize> = BTreeMap::new();
    for (name, def) in defs {
        let props = def.get("properties");
        let Some(geom) = props.and_then(|p| p.get("geometry")).and_then(|g| g.get("$ref")).and_then(Value::as_str) else { continue };
        let Some(fields) = props.and_then(|p| p.get("properties")).map(|f| resolve(&root, f)) else { continue };
        let geometry: Vec<Geometry> = match geom.rsplit('.').next().unwrap_or("") {
            "Point" | "MultiPoint" => vec![Geometry::Point, Geometry::Vertex],
            "LineString" | "MultiLineString" => vec![Geometry::Line],
            "Polygon" | "MultiPolygon" => vec![Geometry::Area],
            other => {
                report.push(format!("{name}: geometry {other} not understood"));
                continue;
            }
        };
        let required: Vec<&str> = fields.get("required").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).filter(|k| !k.starts_with('_')).collect()).unwrap_or_default();
        let keys = fields.get("properties").and_then(Value::as_object).cloned().unwrap_or_default();
        let one_value = |k: &str| -> Option<String> {
            let p = resolve(&root, keys.get(k)?);
            match p.get("enum").and_then(Value::as_array).map(Vec::as_slice) {
                Some([v]) => v.as_str().map(str::to_string),
                _ => p.get("const").and_then(Value::as_str).map(str::to_string),
            }
        };
        let enum_of = |k: &str| -> Option<Vec<String>> {
            let p = resolve(&root, keys.get(k)?);
            Some(p.get("enum")?.as_array()?.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        };
        let mut conditions: Vec<String> = required.iter().filter_map(|k| one_value(k).map(|v| format!("{k}={v}"))).collect();
        if conditions.is_empty() {
            // No key with one value: its required keys' lists, else the
            // keys themselves.
            conditions = required.iter().filter_map(|k| enum_of(k).filter(|v| !v.is_empty()).map(|v| format!("{k}={}", v.join("|")))).collect();
        }
        if conditions.is_empty() {
            conditions = required.iter().map(|k| k.to_string()).collect();
        }
        if conditions.is_empty() {
            untagged.push(name.clone());
            continue;
        }
        let mut properties = BTreeMap::new();
        for (k, p) in &keys {
            if k.starts_with('_') || conditions.iter().any(|c| c.split('=').next() == Some(k.as_str())) {
                continue;
            }
            let p = resolve(&root, p);
            let mut c = Constraint { need: required.contains(&k.as_str()).then_some(Need::Required), ..Default::default() };
            if let Some(vals) = p.get("enum").and_then(Value::as_array) {
                c.values = Some(vals.iter().filter_map(|v| v.as_str().map(str::to_string).or_else(|| v.as_f64().map(|n| n.to_string()))).collect());
            }
            match p.get("type").and_then(Value::as_str) {
                Some("number") => c.kind = Some(ValueType::Number),
                Some("integer") => c.kind = Some(ValueType::Integer),
                Some("boolean") => c.kind = Some(ValueType::Boolean),
                _ => {}
            }
            if p.get("format").and_then(Value::as_str).is_some_and(|f| f.starts_with("date")) {
                c.kind = Some(ValueType::Date);
            }
            c.min = p.get("minimum").and_then(Value::as_f64);
            c.max = p.get("maximum").and_then(Value::as_f64);
            c.pattern = p.get("pattern").and_then(Value::as_str).map(str::to_string);
            if c.kind == Some(ValueType::Number) {
                if METRES.contains(&k.as_str()) {
                    c.unit = Some("m".into());
                } else if RATIO.contains(&k.as_str()) {
                    c.unit = Some("ratio".into());
                }
            }
            if let Some(d) = p.get("description").and_then(Value::as_str).filter(|d| !d.is_empty()) {
                c.reason = Some(Text(BTreeMap::from([("en".to_string(), d.lines().next().unwrap_or(d).to_string())])));
            }
            for kw in p.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() {
                if !["enum", "type", "minimum", "maximum", "pattern", "description", "format", "$ref", "minLength", "const"].contains(&kw.as_str()) {
                    *skipped_keywords.entry(kw).or_default() += 1;
                }
            }
            properties.insert(k.clone(), PropertyRef::Own(c));
        }
        classes.push(Class {
            id: name.clone(),
            label: Text(BTreeMap::from([("en".to_string(), name_of(name))])),
            description: def.get("description").and_then(Value::as_str).map(|d| Text(BTreeMap::from([("en".to_string(), d.to_string())]))).unwrap_or_default(),
            conditions,
            geometry,
            properties,
            closed: fields.get("additionalProperties") == Some(&Value::Bool(false)),
            ..Default::default()
        });
    }
    if classes.is_empty() {
        return Err("not an OpenSidewalks-style schema: no feature definitions (geometry + properties)".into());
    }
    if !untagged.is_empty() {
        report.push(format!("left out, without OSM tags: {}", untagged.join(", ")));
    }
    for (kw, n) in skipped_keywords {
        report.push(format!("keyword {kw} ×{n} not understood"));
    }
    let version = root.get("$id").and_then(Value::as_str).and_then(|i| i.split('/').rev().nth(1)).unwrap_or_default().to_string();
    let pack = Pack {
        format: FORMAT.into(),
        id: id.to_string(),
        name: Text(BTreeMap::from([("en".to_string(), root.get("title").and_then(Value::as_str).unwrap_or(id).to_string())])),
        version,
        source: root.get("$id").and_then(Value::as_str).unwrap_or_default().to_string(),
        classes,
        ..Default::default()
    };
    Ok((pack, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written for the test in the OpenSidewalks way (not a copy of OSW,
    /// whose licence forbids derivatives).
    const SCHEMA: &str = r##"{
      "$id": "https://example.org/walks/1.0/schema.json",
      "definitions": {
        "Walk": { "description": "A walkway.", "properties": {
            "geometry": { "$ref": "#/definitions/GeoJSON.LineString" },
            "properties": { "$ref": "#/definitions/WalkFields" } } },
        "WalkFields": { "additionalProperties": false, "required": ["_id", "highway", "footway"],
          "properties": {
            "_id": { "type": "string" },
            "highway": { "enum": ["footway"] }, "footway": { "enum": ["sidewalk"] },
            "surface": { "enum": ["asphalt", "concrete"], "description": "What it's made of." },
            "width": { "type": "number", "minimum": 0, "maximum": 20 },
            "incline": { "type": "number", "minimum": -1, "maximum": 1 },
            "colour": { "anyOf": [{ "type": "string" }] } } },
        "Bin": { "properties": {
            "geometry": { "$ref": "#/definitions/GeoJSON.Point" },
            "properties": { "$ref": "#/definitions/BinFields" } } },
        "BinFields": { "required": ["amenity"], "properties": { "amenity": { "enum": ["waste_basket", "recycling"] } } },
        "Thing": { "properties": {
            "geometry": { "$ref": "#/definitions/GeoJSON.Point" },
            "properties": { "$ref": "#/definitions/ThingFields" } } },
        "ThingFields": { "required": ["man_made"], "properties": { "man_made": { "type": "string" } } },
        "Nothing": { "properties": {
            "geometry": { "$ref": "#/definitions/GeoJSON.Point" },
            "properties": { "$ref": "#/definitions/NothingFields" } } },
        "NothingFields": { "required": ["_id"], "properties": {} }
      } }"##;

    #[test]
    fn features_become_classes() {
        let (pack, report) = translate(SCHEMA, "walks").unwrap();
        pack.validate().unwrap();
        assert_eq!(pack.version, "1.0");
        let walk = pack.classes.iter().find(|c| c.id == "Walk").unwrap();
        assert_eq!(walk.conditions, ["highway=footway", "footway=sidewalk"]);
        assert_eq!(walk.geometry, [Geometry::Line]);
        assert!(walk.closed);
        let PropertyRef::Own(w) = &walk.properties["width"] else { panic!() };
        assert_eq!((w.kind, w.unit.as_deref(), w.max), (Some(ValueType::Number), Some("m"), Some(20.0)));
        let PropertyRef::Own(i) = &walk.properties["incline"] else { panic!() };
        assert_eq!(i.unit.as_deref(), Some("ratio"));
        assert!(!walk.properties.contains_key("_id"));
        let bin = pack.classes.iter().find(|c| c.id == "Bin").unwrap();
        assert_eq!(bin.conditions, ["amenity=waste_basket|recycling"], "no single value: the list");
        assert_eq!(bin.label.get("en"), Some("Bin"));
        let thing = pack.classes.iter().find(|c| c.id == "Thing").unwrap();
        assert_eq!(thing.conditions, ["man_made"], "no list: the key itself");
        assert!(report.iter().any(|r| r.contains("Nothing")), "{report:?}");
        assert!(report.iter().any(|r| r.contains("anyOf")), "{report:?}");
    }
}
