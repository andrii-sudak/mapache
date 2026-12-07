use serde_json::{json, Value};

use crate::Backend;

const FIXED: &[(&str, &str, &str, &str)] = &[
    ("mapache://validator/checks", "Validator checks", "Every check (built-in, modules', rule files') and whether it is on", "validator.catalog"),
    ("mapache://packs", "Packs", "The installed validation packs and which are on", "pack.list"),
    ("mapache://actions", "Actions", "Every action with its params and access", "app.actions"),
    (crate::VIEW, "The view", "Where the user is working: the view's box, the selection, the layers; subscribe to hear when they change", "app.view"),
];

pub fn list() -> Vec<Value> {
    FIXED.iter().map(|(uri, name, description, _)| json!({ "uri": uri, "name": name, "description": description, "mimeType": "application/json" })).collect()
}

pub fn templates() -> Vec<Value> {
    vec![
        json!({
            "uriTemplate": "mapache://preset/{id}",
            "name": "Preset",
            "description": "A preset (kind of feature, such as amenity/bench): its tags and its fields with their keys and options",
            "mimeType": "application/json",
        }),
        json!({
            "uriTemplate": "mapache://pack/{id}",
            "name": "Pack",
            "description": "An installed validation pack (ids in mapache://packs): its rules, its classes, what matches each and the keys each needs or should have",
            "mimeType": "application/json",
        }),
        json!({
            "uriTemplate": "mapache://tag/{tag}",
            "name": "Tag documentation",
            "description": "What the downloaded OSM wiki says about a key (`surface`) or tag (`surface=paving_stones`): description, status, replacements, where it goes, what it implies",
            "mimeType": "application/json",
        }),
    ]
}

pub fn read(uri: &str, b: &mut dyn Backend) -> Result<Value, String> {
    let value = if let Some((_, _, _, action)) = FIXED.iter().find(|f| f.0 == uri) {
        b.run(action, json!({}))?
    } else if let Some(id) = uri.strip_prefix("mapache://preset/") {
        b.run("preset.get", json!({ "id": id }))?
    } else if let Some(id) = uri.strip_prefix("mapache://pack/") {
        b.run("pack.get", json!({ "id": id }))?
    } else if let Some(tag) = uri.strip_prefix("mapache://tag/") {
        let (key, value) = match tag.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (tag, None),
        };
        b.run("tag.wiki_card", json!({ "key": key, "value": value }))?
    } else {
        return Err(format!("no resource {uri}"));
    };
    Ok(json!({ "contents": [{ "uri": uri, "mimeType": "application/json", "text": value.to_string() }] }))
}
