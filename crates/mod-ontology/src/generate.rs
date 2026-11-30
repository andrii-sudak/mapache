//! Packs built on the user's machine from what Mapache already reads:
//! the OSM wiki (its offline copy) and the presets in use. They describe
//! OSM's own practice, so their checks are gentle: information, never
//! required keys.

use std::collections::BTreeMap;

use mapache_io::wiki_pack;
use mapache_presets::{FieldKind, PresetIndex};

use crate::pack::{Class, Constraint, Geometry, Implies, Need, Pack, PropertyRef, Rule, Text, ValueType, FORMAT};

pub const WIKI_ID: &str = "osm-wiki";
pub const PRESETS_ID: &str = "presets";

/// A class per wiki page of a key or tag that says where it goes or what
/// it implies; a tag's class is its key's child, so the tag's page
/// answers first, as the wiki check does. "Implies" become rules. "Often
/// used with" is left out: it lists what many objects never need (a
/// footway's `covered`, `maxheight`), so as expected keys it would report
/// nearly every object; the tag table offers it instead ("Often with").
pub fn from_wiki(w: &wiki_pack::Pack) -> Pack {
    let mut entries: Vec<(&String, &wiki_pack::Entry)> = w.entries.iter().filter(|(_, e)| e.on.is_some() || !e.implies.is_empty()).collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let mut classes: BTreeMap<String, Class> = BTreeMap::new();
    let mut rules = Vec::new();
    let class_of = |tag: &str, e: Option<&wiki_pack::Entry>| -> Class {
        let parent = tag.split_once('=').map(|(k, _)| k.to_string());
        // The validator's wiki check already says when a tag is on a
        // geometry its page doesn't list.
        let mut c = Class { id: tag.to_string(), label: Text(BTreeMap::from([("en".to_string(), tag.to_string())])), conditions: vec![tag.to_string()], parent, same_as: Some("wiki_geometry".into()), ..Default::default() };
        if let Some(e) = e {
            c.description = Text(e.desc.clone());
            if let Some([node, way, area, relation]) = e.on {
                // A closed way is a way too.
                for (on, gs) in [(node, &[Geometry::Point, Geometry::Vertex][..]), (way, &[Geometry::Line, Geometry::Area][..]), (area, &[Geometry::Area][..]), (relation, &[Geometry::Relation][..])] {
                    for g in gs {
                        if on && !c.geometry.contains(g) {
                            c.geometry.push(*g);
                        }
                    }
                }
            }
        }
        c
    };
    for (tag, e) in &entries {
        if tag.is_empty() || tag.starts_with('=') {
            continue;
        }
        classes.insert(tag.to_string(), class_of(tag, Some(e)));
        let implied: Vec<String> = e.implies.iter().filter(|t| t.contains('=') && !t.starts_with('=')).cloned().collect();
        if !implied.is_empty() {
            rules.push(Rule { implies: Some(Implies { class: tag.to_string(), tags: implied }), ..Default::default() });
        }
    }
    // Keys of tags whose key has no page of its own: a bare parent.
    let keys: Vec<String> = classes.keys().filter_map(|t| t.split_once('=').map(|(k, _)| k.to_string())).collect();
    for k in keys {
        classes.entry(k.clone()).or_insert_with(|| class_of(&k, None));
    }
    Pack {
        format: FORMAT.into(),
        id: WIKI_ID.into(),
        name: Text(BTreeMap::from([("en".to_string(), "OSM wiki".to_string()), ("es".to_string(), "Wiki de OSM".to_string())])),
        version: w.data_until.split(' ').next().unwrap_or_default().to_string(),
        description: Text(BTreeMap::from([("en".to_string(), "Where tags go and what they imply, as the OSM wiki says (built from its offline copy)".to_string())])),
        licence: "CC-BY-SA-2.0".into(),
        attribution: "OpenStreetMap wiki contributors, through taginfo".into(),
        source: "https://wiki.openstreetmap.org".into(),
        classes: classes.into_values().collect(),
        rules,
        ..Default::default()
    }
}

/// A class per preset with tags: its tags as conditions, its geometry,
/// its fields as optional keys with their kind, options (as suggestions)
/// and pattern. "amenity/restaurant" is the child of "amenity".
pub fn from_presets(idx: &PresetIndex) -> Pack {
    let mut classes: Vec<Class> = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    for (pi, (pack, on)) in idx.packs().enumerate() {
        if !on {
            continue;
        }
        for (i, p) in pack.presets.iter().enumerate() {
            if p.tags.is_empty() || !ids.insert(p.id.clone()) {
                continue;
            }
            let r = mapache_presets::PresetRef { pack: pi, preset: i };
            let mut props = BTreeMap::new();
            for f in idx.fields(r) {
                if !f.keys.is_empty() || f.key.is_empty() {
                    continue;
                }
                let kind = match f.kind {
                    FieldKind::Number => Some(ValueType::Number),
                    FieldKind::Check => Some(ValueType::Boolean),
                    FieldKind::MultiCombo => Some(ValueType::List),
                    FieldKind::Url => Some(ValueType::Url),
                    FieldKind::Date => Some(ValueType::Date),
                    FieldKind::Wikidata => Some(ValueType::Wikidata),
                    _ => None,
                };
                let options = matches!(f.kind, FieldKind::Combo | FieldKind::Radio | FieldKind::MultiCombo) && !f.options.is_empty();
                let c = Constraint {
                    need: Some(Need::Optional),
                    // A yes/no field takes other values in OSM (limited…):
                    // suggestions, as combo options are.
                    kind: if f.kind == FieldKind::Check { None } else { kind },
                    values: options.then(|| f.options.clone()),
                    open: options.then_some(true),
                    pattern: f.pattern.clone(),
                    ..Default::default()
                };
                props.insert(f.key.clone(), PropertyRef::Own(c));
            }
            classes.push(Class {
                id: p.id.clone(),
                label: Text(BTreeMap::from([("en".to_string(), p.name.clone()), (idx.lang.clone(), p.name.clone())])),
                conditions: p.tags.iter().map(|(k, v)| if v == "*" { k.clone() } else { format!("{k}={v}") }).collect(),
                geometry: p.geometry.iter().map(|g| match g {
                    mapache_presets::Geometry::Point => Geometry::Point,
                    mapache_presets::Geometry::Vertex => Geometry::Vertex,
                    mapache_presets::Geometry::Line => Geometry::Line,
                    mapache_presets::Geometry::Area => Geometry::Area,
                    mapache_presets::Geometry::Relation => Geometry::Relation,
                }).collect(),
                properties: props,
                // The validator says it already (from these very presets).
                same_as: Some("mismatched_geometry".into()),
                ..Default::default()
            });
        }
    }
    // The nearest preset up the id's path is the parent.
    let known: std::collections::BTreeSet<String> = classes.iter().map(|c| c.id.clone()).collect();
    for c in &mut classes {
        let mut id = c.id.as_str();
        while let Some((up, _)) = id.rsplit_once('/') {
            if known.contains(up) {
                c.parent = Some(up.to_string());
                break;
            }
            id = up;
        }
    }
    Pack {
        format: FORMAT.into(),
        id: PRESETS_ID.into(),
        name: Text(BTreeMap::from([("en".to_string(), "Presets".to_string()), ("es".to_string(), "Presets".to_string())])),
        version: idx.packs().filter(|(_, on)| *on).map(|(p, _)| format!("{} {}", p.id, p.version)).collect::<Vec<_>>().join(", "),
        description: Text(BTreeMap::from([("en".to_string(), "The presets in use as classes: their tags, geometry and fields (built from them)".to_string())])),
        licence: "ISC".into(),
        attribution: "iD tagging schema contributors, and the authors of added preset packs".into(),
        classes,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::tests::B;
    use crate::compile::Compiled;
    use mapache_core::Prim;

    #[test]
    fn wiki_pack() {
        let mut w = wiki_pack::Pack::default();
        let e = |on: Option<[bool; 4]>, implies: &[&str], combination: &[&str]| wiki_pack::Entry { on, implies: implies.iter().map(|s| s.to_string()).collect(), combination: combination.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        w.entries.insert("oneway".into(), e(Some([false, true, false, false]), &[], &[]));
        w.entries.insert("natural=tree".into(), e(Some([true, false, false, false]), &[], &["leaf_type", "species=*"]));
        w.entries.insert("highway=motorway".into(), e(None, &["oneway=yes"], &[]));
        let p = from_wiki(&w);
        p.validate().unwrap();
        let c = Compiled::new(p);
        let mut b = B::new();
        let tree = b.node(&[("natural", "tree")]);
        let (classes, found) = crate::checks::evaluate(&c, &b.0.ds, Prim::Node(tree), "en");
        assert_eq!(classes.best.len(), 1);
        assert!(found.is_empty(), "\"often used with\" isn't expected: {found:?}");
        let line = b.way(&[("natural", "tree")]);
        let point = b.node(&[("oneway", "yes")]);
        let geometry = |q: Prim| crate::checks::evaluate(&c, &b.0.ds, q, "en").1.iter().any(|f| f.code == "onto_geometry");
        // The validator's wiki_geometry says it already: not twice…
        assert!(!geometry(line) && !geometry(Prim::Node(point)));
        // …unless that check is off.
        mapache_validator::set_disabled(["wiki_geometry".to_string()]);
        assert!(geometry(line), "a tree as a line");
        assert!(geometry(Prim::Node(point)), "oneway on a point");
        mapache_validator::set_disabled(Vec::new());
        let road = b.way(&[("highway", "motorway"), ("oneway", "yes")]);
        let (_, found) = crate::checks::evaluate(&c, &b.0.ds, road, "en");
        assert!(found.iter().any(|f| f.code == "onto_implied" && f.key.as_deref() == Some("oneway")));
    }

    #[test]
    fn presets_pack() {
        let idx = PresetIndex::builtin();
        let p = from_presets(&idx);
        p.validate().unwrap();
        assert!(p.classes.len() > 500);
        let sidewalk = p.classes.iter().find(|c| c.id == "highway/footway/sidewalk").unwrap();
        assert_eq!(sidewalk.parent.as_deref(), Some("highway/footway"));
        let c = Compiled::new(p);
        let mut b = B::new();
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("surface", "asphalt")]);
        let (classes, found) = crate::checks::evaluate(&c, &b.0.ds, w, "en");
        assert_eq!(c.classes[classes.best[0]].id, "highway/footway/sidewalk");
        assert!(found.iter().all(|f| f.severity == mapache_validator::Severity::Info), "{found:?}");
    }
}
