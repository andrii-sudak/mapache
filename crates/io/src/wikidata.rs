//! Wikidata items for `wikidata=*` (and `brand:wikidata`…): found by name
//! (`wbsearchentities`), described by id (`wbgetentities`: label,
//! description and the Wikipedia article in a language), and the facts
//! the validator checks against (`facts`: what kind of thing each is, where,
//! and the OSM tags Wikidata gives its kind). Only the text searched, or
//! the ids asked about, are sent. Everything goes through the Wikibase
//! API: the query service (SPARQL) would take one query, but it is often
//! rate limited hard (one request a minute during its outages).

use serde_json::Value;

use crate::url::encode;

const API: &str = "https://www.wikidata.org/w/api.php";
/// Items asked about in one query.
const BATCH: usize = 50;

/// An item: its id (`Q42`), label and description in the language asked
/// (else English), and its Wikipedia article (language, title) in that
/// language, else in English.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub description: String,
    pub wikipedia: Option<(String, String)>,
}

impl Item {
    /// The `wikipedia` tag's value for its article (`es:Título`).
    pub fn wikipedia_tag(&self) -> Option<String> {
        self.wikipedia.as_ref().map(|(l, t)| format!("{l}:{t}"))
    }
}

/// Is this a Wikidata item id (`Q` and digits)?
pub fn is_item_id(s: &str) -> bool {
    s.len() > 1 && s.starts_with('Q') && s[1..].chars().all(|c| c.is_ascii_digit()) && !s[1..].starts_with('0')
}

fn get(url: &str) -> Result<Value, String> {
    crate::http::get_json(url, "Wikidata")
}

/// Items whose label or alias matches `text`, best first.
pub fn search(text: &str, lang: &str, n: usize) -> Result<Vec<Item>, String> {
    let url = format!("{API}?action=wbsearchentities&type=item&format=json&limit={n}&search={}&language={}&uselang={}", encode(text), encode(lang), encode(lang));
    Ok(parse_search(&get(&url)?))
}

pub fn parse_search(v: &Value) -> Vec<Item> {
    v["search"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(Item {
                id: r["id"].as_str().filter(|id| is_item_id(id))?.to_string(),
                label: r["label"].as_str().or(r["display"]["label"]["value"].as_str()).unwrap_or("").to_string(),
                description: r["description"].as_str().or(r["display"]["description"]["value"].as_str()).unwrap_or("").to_string(),
                wikipedia: None,
            })
        })
        .collect()
}

/// An item described in `lang` (else English).
pub fn item(id: &str, lang: &str) -> Result<Item, String> {
    if !is_item_id(id) {
        return Err(format!("not a Wikidata item: {id}"));
    }
    let url = format!(
        "{API}?action=wbgetentities&format=json&props=labels|descriptions|sitelinks&ids={id}&languages={}|en&sitefilter={}wiki|enwiki",
        encode(lang),
        encode(lang)
    );
    parse_item(&get(&url)?, id, lang)
}

pub fn parse_item(v: &Value, id: &str, lang: &str) -> Result<Item, String> {
    let e = &v["entities"][id];
    if e.is_null() || e.get("missing").is_some() {
        return Err(format!("Wikidata has no item {id}"));
    }
    let text = |field: &str| e[field][lang]["value"].as_str().or(e[field]["en"]["value"].as_str()).unwrap_or("").to_string();
    let wiki = |l: &str| e["sitelinks"][format!("{l}wiki")]["title"].as_str().map(|t| (l.to_string(), t.to_string()));
    Ok(Item { id: id.to_string(), label: text("labels"), description: text("descriptions"), wikipedia: wiki(lang).or_else(|| wiki("en")) })
}

/// What the validator needs to know about an item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// False: no such item (deleted, or never was).
    pub exists: bool,
    /// The item it was merged into.
    pub redirect: Option<String>,
    /// Its kinds (P31, "instance of").
    pub classes: Vec<String>,
    /// Its coordinates (P625), (lat, lon).
    pub coords: Vec<(f64, f64)>,
    /// OSM tags or keys Wikidata gives its kinds (P1282: "tourism=museum",
    /// "shop"), and those of its kinds' broader kinds (P279), apart.
    pub tags: Vec<String>,
    pub broader_tags: Vec<String>,
}

/// Entities as `wbgetentities` gives them (`props`: "info|claims"…),
/// by the id asked, 50 at a time.
fn entities(ids: &[String], props: &str) -> Result<serde_json::Map<String, Value>, String> {
    let mut out = serde_json::Map::new();
    for chunk in ids.chunks(BATCH) {
        let url = format!("{API}?action=wbgetentities&format=json&props={props}&ids={}", chunk.join("|"));
        let v = get(&url)?;
        if let Some(e) = v["error"]["info"].as_str() {
            return Err(format!("Wikidata: {e}"));
        }
        if let Some(m) = v["entities"].as_object() {
            out.extend(m.clone());
        }
    }
    Ok(out)
}

/// The values of an entity's statements for a property (deprecated ones
/// left out): Wikidata's and the OSM wiki's data items alike.
pub(crate) fn values<'a>(e: &'a Value, p: &str) -> impl Iterator<Item = &'a Value> {
    e["claims"][p].as_array().into_iter().flatten().filter(|c| c["rank"] != "deprecated").map(|c| &c["mainsnak"]["datavalue"]["value"])
}

fn ids_of(e: &Value, p: &str) -> Vec<String> {
    values(e, p).filter_map(|v| v["id"].as_str()).filter(|i| is_item_id(i)).map(str::to_string).collect()
}

/// P1282 values as tags or keys ("Tag:amenity=bar" → "amenity=bar").
fn osm_tags(e: &Value) -> Vec<String> {
    values(e, "P1282").filter_map(Value::as_str).map(|s| s.strip_prefix("Tag:").or_else(|| s.strip_prefix("Key:")).unwrap_or(s).to_string()).collect()
}

fn push_new(list: &mut Vec<String>, items: impl IntoIterator<Item = String>) {
    for x in items {
        if !list.contains(&x) {
            list.push(x);
        }
    }
}

/// The facts about these items (ids that aren't items are left out): the
/// items, then their kinds, then their kinds' broader kinds.
pub fn facts(ids: &[&str]) -> Result<std::collections::HashMap<String, Facts>, String> {
    let ids: Vec<String> = ids.iter().filter(|i| is_item_id(i)).map(|i| i.to_string()).collect();
    let items = entities(&ids, "info|claims")?;
    let mut classes: Vec<String> = Vec::new();
    for e in items.values() {
        push_new(&mut classes, ids_of(e, "P31"));
    }
    let kinds = if classes.is_empty() { Default::default() } else { entities(&classes, "claims")? };
    let mut parents: Vec<String> = Vec::new();
    for e in kinds.values() {
        push_new(&mut parents, ids_of(e, "P279"));
    }
    let broader = if parents.is_empty() { Default::default() } else { entities(&parents, "claims")? };
    Ok(ids.iter().map(|id| (id.clone(), facts_of(items.get(id), &kinds, &broader))).collect())
}

/// One item's facts, from it (None: not in the answer), its kinds and
/// their broader kinds.
pub fn facts_of(item: Option<&Value>, kinds: &serde_json::Map<String, Value>, broader: &serde_json::Map<String, Value>) -> Facts {
    let Some(e) = item.filter(|e| e.get("missing").is_none()) else { return Facts::default() };
    let mut f = Facts { exists: true, ..Default::default() };
    if let Some(to) = e["redirects"]["to"].as_str() {
        f.redirect = Some(to.to_string());
        return f;
    }
    f.classes = ids_of(e, "P31");
    f.coords = values(e, "P625").filter_map(|v| Some((v["latitude"].as_f64()?, v["longitude"].as_f64()?))).collect();
    for c in &f.classes {
        let Some(k) = kinds.get(c) else { continue };
        push_new(&mut f.tags, osm_tags(k));
        for p in ids_of(k, "P279") {
            if let Some(b) = broader.get(&p) {
                push_new(&mut f.broader_tags, osm_tags(b));
            }
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids() {
        assert!(is_item_id("Q42") && is_item_id("Q377705"));
        for no in ["Q", "q42", "Q04", "P31", "Q42a", ""] {
            assert!(!is_item_id(no), "{no}");
        }
    }

    #[test]
    fn answers() {
        let s = json!({"search": [
            {"id": "Q179199", "label": "Guggenheim Museum Bilbao", "description": "museum of modern and contemporary art in Bilbao"},
            {"id": "L123", "label": "a lexeme"}
        ]});
        let found = parse_search(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "Q179199");
        let e = json!({"entities": {"Q179199": {
            "labels": {"es": {"value": "Museo Guggenheim Bilbao"}, "en": {"value": "Guggenheim Museum Bilbao"}},
            "descriptions": {"en": {"value": "museum in Bilbao"}},
            "sitelinks": {"eswiki": {"title": "Museo Guggenheim Bilbao"}, "enwiki": {"title": "Guggenheim Museum Bilbao"}}
        }}});
        let it = parse_item(&e, "Q179199", "es").unwrap();
        assert_eq!(it.label, "Museo Guggenheim Bilbao");
        assert_eq!(it.description, "museum in Bilbao", "English when there's none in the language");
        assert_eq!(it.wikipedia_tag().as_deref(), Some("es:Museo Guggenheim Bilbao"));
        let fr = parse_item(&e, "Q179199", "fr").unwrap();
        assert_eq!(fr.wikipedia_tag().as_deref(), Some("en:Guggenheim Museum Bilbao"));
        assert!(parse_item(&json!({"entities": {"Q1": {"id": "Q1", "missing": ""}}}), "Q1", "es").is_err());
    }

    #[test]
    fn facts_from_the_entities() {
        let claim = |v: serde_json::Value| json!({"rank": "normal", "mainsnak": {"datavalue": {"value": v}}});
        let item = |q: &str| claim(json!({"id": q}));
        let museum = json!({"id": "Q179199", "claims": {
            "P31": [item("Q24699794"), item("Q33506"), {"rank": "deprecated", "mainsnak": {"datavalue": {"value": {"id": "Q1"}}}}],
            "P625": [claim(json!({"latitude": 43.26883, "longitude": -2.934099}))]
        }});
        let kinds: serde_json::Map<String, Value> = [
            ("Q24699794".to_string(), json!({"claims": {"P1282": [claim(json!("Tag:building=museum"))], "P279": [item("Q41176")]}})),
            ("Q33506".to_string(), json!({"claims": {"P1282": [claim(json!("tourism=museum"))]}})),
        ].into_iter().collect();
        let broader: serde_json::Map<String, Value> = [("Q41176".to_string(), json!({"claims": {"P1282": [claim(json!("Key:building"))]}}))].into_iter().collect();
        let g = facts_of(Some(&museum), &kinds, &broader);
        assert!(g.exists && g.redirect.is_none());
        assert_eq!(g.classes, ["Q24699794", "Q33506"], "deprecated statements left out");
        assert_eq!(g.tags, ["building=museum", "tourism=museum"]);
        assert_eq!(g.broader_tags, ["building"]);
        assert_eq!(g.coords, [(43.26883, -2.934099)]);
        let merged = facts_of(Some(&json!({"id": "Q1000", "redirects": {"from": "Q19746657", "to": "Q1000"}})), &kinds, &broader);
        assert_eq!(merged.redirect.as_deref(), Some("Q1000"));
        assert!(!facts_of(Some(&json!({"id": "Q999999999", "missing": ""})), &kinds, &broader).exists);
        assert!(!facts_of(None, &kinds, &broader).exists);
    }
}
