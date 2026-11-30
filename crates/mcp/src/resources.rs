//! Read-only resources: the model the editor tags and checks with, so an
//! agent tags from it rather than from memory.

use serde_json::{json, Value};

use crate::Backend;

/// (uri, name, description, the action that answers it).
const FIXED: &[(&str, &str, &str, &str)] = &[
    ("mapache://validator/checks", "Validator checks", "Every check (built-in, modules', rule files') and whether it is on", "validator.catalog"),
    ("mapache://ontology/packs", "Ontology packs", "The installed ontology packs and which are on", "ontology.list"),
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
            "uriTemplate": "mapache://ontology/{id}",
            "name": "Ontology pack",
            "description": "An installed ontology pack (ids in mapache://ontology/packs): its classes, what matches each, the keys each needs or should have, its rules",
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
    } else if let Some(id) = uri.strip_prefix("mapache://ontology/") {
        b.run("ontology.get", json!({ "id": id }))?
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
