//! Ontologies in other formats converted into packs on the user's
//! machine: OWL + SHACL in Turtle or OWL/XML (`owl`), JSON Schema in the
//! OpenSidewalks way (`jsonschema`), each optionally with a mapping file
//! (`Mapping`) that says what the ontology doesn't: the OSM tags of its
//! classes, constraints, rules. Every conversion comes with a report of
//! what wasn't understood (ADR 0010).

pub mod graph;
pub mod jsonschema;
pub mod owl;
pub mod owlxml;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::pack::{Class, Constraint, Geometry, Pack, PropertyRef, Rule, Text};

/// The formats packs come in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    /// Mapache's own (`mapache-ontology/1`).
    Native,
    Turtle,
    OwlXml,
    JsonschemaOsw,
}

impl Format {
    pub fn parse(s: &str) -> Option<Format> {
        serde_json::from_value(serde_json::json!(s)).ok()
    }

    /// The extension its original is kept under.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Native | Format::JsonschemaOsw => "json",
            Format::Turtle => "ttl",
            Format::OwlXml => "owl",
        }
    }
}

/// The format of a file, from its text (and name).
pub fn detect(text: &str, name: &str) -> Option<Format> {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('{') {
        if t.contains("\"mapache-ontology/1\"") {
            return Some(Format::Native);
        }
        if t.contains("\"definitions\"") {
            return Some(Format::JsonschemaOsw);
        }
        return None;
    }
    if t.starts_with('<') {
        return t.contains("<Ontology").then_some(Format::OwlXml);
    }
    if name.ends_with(".ttl") || t.starts_with("@prefix") || t.starts_with("PREFIX") || t.starts_with("@base") || t.starts_with('#') {
        return Some(Format::Turtle);
    }
    None
}

/// What a mapping file says about an ontology: its classes' OSM tags and
/// whatever else the ontology doesn't (`mapache-ontology-mapping/1`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub format: String,
    /// Pack fields to set (`name`, `licence`, `attribution`…).
    #[serde(default)]
    pub pack: BTreeMap<String, serde_json::Value>,
    /// Per class id: fields to set or add; ids the ontology lacks are
    /// added as classes.
    #[serde(default)]
    pub classes: BTreeMap<String, MappedClass>,
    #[serde(default)]
    pub properties: BTreeMap<String, Constraint>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Statements known not to matter (an editor's own annotations, as
    /// the report names them: `rdfs:domain`, `http://example.com/IRI`):
    /// left out of the report.
    #[serde(default)]
    pub ignore: Vec<String>,
}

pub const MAPPING_FORMAT: &str = "mapache-ontology-mapping/1";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappedClass {
    pub label: Option<Text>,
    pub description: Option<Text>,
    pub parent: Option<String>,
    #[serde(rename = "abstract")]
    pub is_abstract: Option<bool>,
    #[serde(rename = "match")]
    pub conditions: Option<Vec<String>>,
    pub geometry: Option<Vec<Geometry>>,
    #[serde(default)]
    pub properties: BTreeMap<String, PropertyRef>,
    pub closed: Option<bool>,
    pub same_as: Option<String>,
}

impl Mapping {
    pub fn parse(text: &str) -> Result<Mapping, String> {
        let m: Mapping = serde_json::from_str(text).map_err(|e| format!("not a mapping file: {e}"))?;
        if m.format != MAPPING_FORMAT {
            return Err(format!("mapping format \"{}\" isn't {MAPPING_FORMAT}", m.format));
        }
        Ok(m)
    }

    /// Put it over a converted pack.
    pub fn apply(&self, pack: &mut Pack) -> Result<(), String> {
        if !self.pack.is_empty() {
            let mut v = serde_json::to_value(&*pack).map_err(|e| e.to_string())?;
            for (k, x) in &self.pack {
                if k == "classes" || k == "rules" {
                    return Err("a mapping's \"pack\" can't set classes or rules".into());
                }
                v[k] = x.clone();
            }
            *pack = serde_json::from_value(v).map_err(|e| format!("mapping: {e}"))?;
        }
        for (id, mc) in &self.classes {
            let c = match pack.classes.iter_mut().find(|c| &c.id == id) {
                Some(c) => c,
                None => {
                    pack.classes.push(Class { id: id.clone(), ..Default::default() });
                    pack.classes.last_mut().expect("pushed")
                }
            };
            if let Some(l) = &mc.label {
                c.label.0.extend(l.0.clone());
            }
            if let Some(d) = &mc.description {
                c.description.0.extend(d.0.clone());
            }
            if mc.parent.is_some() {
                c.parent = mc.parent.clone();
            }
            if let Some(a) = mc.is_abstract {
                c.is_abstract = a;
            }
            if let Some(m) = &mc.conditions {
                c.conditions = m.clone();
            }
            if let Some(g) = &mc.geometry {
                c.geometry = g.clone();
            }
            if let Some(cl) = mc.closed {
                c.closed = cl;
            }
            if mc.same_as.is_some() {
                c.same_as = mc.same_as.clone();
            }
            for (k, p) in &mc.properties {
                let merged = match (c.properties.remove(k), p) {
                    (Some(PropertyRef::Own(old)), PropertyRef::Own(new)) => PropertyRef::Own(old.merged(new)),
                    (_, p) => p.clone(),
                };
                c.properties.insert(k.clone(), merged);
            }
        }
        pack.properties.extend(self.properties.clone());
        pack.rules.extend(self.rules.clone());
        Ok(())
    }
}

/// Classes no object can ever be: not abstract, no children, and no OSM
/// tags of their own or their parents'.
fn untagged_leaves(pack: &Pack) -> Vec<String> {
    let mut out = Vec::new();
    for c in &pack.classes {
        let has_child = pack.classes.iter().any(|x| x.parent.as_deref() == Some(&c.id));
        let mut at = Some(c);
        let mut tagged = false;
        let mut guard = 0;
        while let Some(x) = at {
            if !x.conditions.is_empty() {
                tagged = true;
                break;
            }
            guard += 1;
            at = x.parent.as_ref().filter(|_| guard < 64).and_then(|p| pack.classes.iter().find(|y| &y.id == p));
        }
        // A class that may be a base's (refined, or a parent's child),
        // its tags in the base: said once resolved over it.
        let base_class = (pack.extends.is_some() || !pack.imports.is_empty()) && at.is_none_or(|x| x.parent.is_some());
        if !c.is_abstract && !has_child && !tagged && !base_class {
            out.push(format!("{}: no OSM tags (mapache:osmTag, P1282 or a mapping file): never matched", c.id));
        }
    }
    out
}

/// A file converted into a pack (with `id` unless the ontology names its
/// own), with a mapping put over it, and what wasn't understood.
pub fn import(text: &str, format: Format, id: &str, mapping: Option<&str>) -> Result<(Pack, Vec<String>), String> {
    let (mut pack, mut report) = match format {
        Format::Native => (Pack::parse(text)?, Vec::new()),
        Format::Turtle => {
            let g = graph::from_turtle(text, &format!("urn:mapache:{id}#"))?;
            owl::translate(&g, id)
        }
        Format::OwlXml => {
            let (g, skipped) = owlxml::read(text)?;
            let (p, mut r) = owl::translate(&g, id);
            r.extend(skipped.into_iter().map(|(what, n)| format!("{what} ×{n} not understood")));
            (p, r)
        }
        Format::JsonschemaOsw => jsonschema::translate(text, id)?,
    };
    if let Some(m) = mapping {
        let m = Mapping::parse(m)?;
        m.apply(&mut pack)?;
        report.retain(|r| !m.ignore.iter().any(|i| r.starts_with(&format!("{i} ×"))));
    }
    if format != Format::Native {
        report.extend(untagged_leaves(&pack));
    }
    pack.validate()?;
    Ok((pack, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::tests::B;
    use crate::compile::Compiled;
    use mapache_core::Prim;

    #[test]
    fn detects_formats() {
        assert_eq!(detect(r#"{"format":"mapache-ontology/1"}"#, "a.json"), Some(Format::Native));
        assert_eq!(detect(r#"{"$schema":"x","definitions":{}}"#, "a.json"), Some(Format::JsonschemaOsw));
        assert_eq!(detect("@prefix owl: <http://www.w3.org/2002/07/owl#> .", "a"), Some(Format::Turtle));
        assert_eq!(detect("<?xml version=\"1.0\"?>\n<Ontology xmlns=\"…\">", "a.owl"), Some(Format::OwlXml));
        assert_eq!(detect("hello", "a.txt"), None);
    }

    /// Written for the test: OWL classes, SHACL shapes, mapache: terms.
    pub const TURTLE: &str = r#"
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix key: <https://wiki.openstreetmap.org/wiki/Key:> .
@prefix mapache: <https://w3id.org/mapache/ontology#> .
@prefix : <https://example.org/walks#> .

: a owl:Ontology ; dcterms:title "Walks"@en, "Paseos"@es ; owl:versionInfo "2" ;
  dcterms:license <https://spdx.org/licenses/CC0-1.0> ; dcterms:creator "Someone" .

:Way a owl:Class ; mapache:abstract true ; mapache:geometry "line" .
:Sidewalk a owl:Class ; rdfs:subClassOf :Way ; rdfs:label "Sidewalk"@en, "Acera"@es ;
  mapache:osmTag "highway=footway", "footway=sidewalk" ; owl:disjointWith :Kerb .
:Kerb a owl:Class ; mapache:osmTag "barrier=kerb" ; mapache:geometry "vertex", "point" .
:Stairs a owl:Class ; <http://www.wikidata.org/prop/direct/P1282> "Tag:highway=steps" .
:Lonely a owl:Class .

:SidewalkShape a sh:NodeShape ; sh:targetClass :Sidewalk ;
  sh:property [ sh:path key:surface ; sh:minCount 1 ; sh:in ( "asphalt" "concrete" ) ;
                sh:message "It needs a surface"@en ] ;
  sh:property [ sh:path key:width ; sh:datatype xsd:decimal ; mapache:unit "m" ; sh:minInclusive 0 ; sh:maxInclusive 50 ] ;
  sh:property [ sh:path key:kerb ; sh:maxCount 0 ; mapache:reason "kerbs are points"@en ] ;
  sh:property [ sh:path key:crossing ; mapache:replace [ mapache:value "zebra" ; mapache:tags "crossing=uncontrolled", "crossing:markings=zebra" ] ] ;
  sh:property [ sh:path key:sidewalk%3Aleft ; mapache:need "suspicious" ] ;
  sh:property [ sh:path :material ; sh:minExclusive 3 ] .
:material mapache:osmKey "material" .
"#;

    #[test]
    fn turtle_owl_shacl() {
        let (pack, report) = import(TURTLE, Format::Turtle, "walks", None).unwrap();
        assert_eq!(pack.name.get("es"), Some("Paseos"));
        assert_eq!((pack.version.as_str(), pack.licence.as_str(), pack.attribution.as_str()), ("2", "CC0-1.0", "Someone"));
        let sw = pack.classes.iter().find(|c| c.id == "Sidewalk").unwrap();
        assert_eq!(sw.parent.as_deref(), Some("Way"));
        assert_eq!(sw.conditions, ["highway=footway", "footway=sidewalk"]);
        let stairs = pack.classes.iter().find(|c| c.id == "Stairs").unwrap();
        assert_eq!(stairs.conditions, ["highway=steps"], "P1282");
        let keys: Vec<&String> = sw.properties.keys().collect();
        assert_eq!(keys, ["crossing", "kerb", "material", "sidewalk:left", "surface", "width"]);
        assert!(pack.rules.iter().any(|r| r.disjoint.is_some()));
        // What isn't understood: the leaf without tags, an exclusive bound.
        assert!(report.iter().any(|r| r.starts_with("Lonely:")), "{report:?}");
        assert!(report.iter().any(|r| r.contains("sh:minExclusive ×1")), "{report:?}");
        assert_eq!(report.len(), 2, "{report:?}");

        // And it checks as the native example does.
        let c = Compiled::new(pack);
        let mut b = B::new();
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("kerb", "raised"), ("width", "80 m"), ("crossing", "zebra"), ("sidewalk:left", "yes")]);
        let (_, found) = crate::checks::evaluate(&c, &b.0.ds, w, "en");
        let mut codes: Vec<&str> = found.iter().map(|f| f.code).collect();
        codes.sort();
        assert_eq!(codes, ["onto_forbidden", "onto_replace", "onto_required", "onto_suspicious", "onto_value"]);
        assert!(found.iter().any(|f| f.code == "onto_required" && f.detail.contains("It needs a surface")));
        let n = b.node(&[("barrier", "kerb")]);
        assert!(crate::checks::evaluate(&c, &b.0.ds, Prim::Node(n), "en").1.is_empty());
    }

    #[test]
    fn mapping_files() {
        let mapping = r#"{"format":"mapache-ontology-mapping/1",
          "pack": { "licence": "MIT", "attribution": "Them" },
          "classes": { "Lonely": { "match": ["amenity=bench"], "geometry": ["point"] },
                       "Sidewalk": { "properties": { "surface": { "values": ["asphalt"] } } },
                       "Extra": { "match": ["leisure=park"], "parent": "Way" } },
          "rules": [ { "nodes_of": { "class": "Sidewalk", "node_class": "Kerb", "min": 2, "at": "ends" } } ] }"#;
        let (pack, report) = import(TURTLE, Format::Turtle, "walks", Some(mapping)).unwrap();
        assert_eq!(pack.licence, "MIT");
        assert!(!report.iter().any(|r| r.starts_with("Lonely:")), "mapped now: {report:?}");
        assert_eq!(pack.classes.iter().find(|c| c.id == "Lonely").unwrap().conditions, ["amenity=bench"]);
        let sw = pack.classes.iter().find(|c| c.id == "Sidewalk").unwrap();
        let PropertyRef::Own(s) = &sw.properties["surface"] else { panic!() };
        assert_eq!(s.values.as_deref(), Some(&["asphalt".to_string()][..]));
        assert_eq!(s.need, Some(crate::pack::Need::Required), "the rest kept");
        assert!(pack.classes.iter().any(|c| c.id == "Extra"));
        assert_eq!(pack.rules.iter().filter(|r| r.nodes_of.is_some()).count(), 1);
        assert!(Mapping::parse(r#"{"format":"x"}"#).is_err());
    }
}
