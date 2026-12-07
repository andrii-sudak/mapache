use std::collections::BTreeMap;

use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FORMAT: &str = "mapache-pack/1";
pub const OLD_FORMAT: &str = "mapache-ontology/1";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Text(pub BTreeMap<String, String>);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Text;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a text, or one per language")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Text, E> {
                Ok(Text(BTreeMap::from([("en".to_string(), s.to_string())])))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Text, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((k, v)) = m.next_entry::<String, String>()? {
                    out.insert(k, v);
                }
                Ok(Text(out))
            }
        }
        d.deserialize_any(V)
    }
}

impl Text {
    pub fn is_empty(&self) -> bool {
        self.0.values().all(|s| s.trim().is_empty())
    }

    pub fn get(&self, lang: &str) -> Option<&str> {
        self.0.get(lang).or_else(|| self.0.get("en")).or_else(|| self.0.values().next()).map(String::as_str)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Geometry {
    Point,
    Vertex,
    Line,
    Area,
    Relation,
}

impl Geometry {
    pub const ALL: [Geometry; 5] = [Geometry::Point, Geometry::Vertex, Geometry::Line, Geometry::Area, Geometry::Relation];

    pub fn bit(self) -> u8 {
        1 << self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Geometry::Point => "point",
            Geometry::Vertex => "vertex",
            Geometry::Line => "line",
            Geometry::Area => "area",
            Geometry::Relation => "relation",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Required,
    Expected,
    Optional,
    Suspicious,
    Forbidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    Text,
    Number,
    Integer,
    Boolean,
    Date,
    Url,
    Wikidata,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    #[serde(alias = "information")]
    Info,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Omission,
    Commission,
    ConceptualConsistency,
    DomainConsistency,
    TopologicalConsistency,
    NonQuantitativeAttribute,
    ClassificationCorrectness,
    TemporalValidity,
}

impl Element {
    pub fn label(self) -> &'static str {
        match self {
            Element::Omission => "Completeness: omission",
            Element::Commission => "Completeness: commission",
            Element::ConceptualConsistency => "Logical consistency: conceptual",
            Element::DomainConsistency => "Logical consistency: domain",
            Element::TopologicalConsistency => "Logical consistency: topological",
            Element::NonQuantitativeAttribute => "Thematic accuracy: non-quantitative attribute",
            Element::ClassificationCorrectness => "Thematic accuracy: classification",
            Element::TemporalValidity => "Temporal quality: validity",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replacement {
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub reason: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constraint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need: Option<Need>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Text>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replace: BTreeMap<String, Replacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ValueType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<Element>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

impl Constraint {
    pub fn merged(&self, over: &Constraint) -> Constraint {
        let mut replace = self.replace.clone();
        replace.extend(over.replace.clone());
        Constraint {
            need: over.need.or(self.need),
            reason: over.reason.clone().or_else(|| self.reason.clone()),
            replace,
            replaced_by: over.replaced_by.clone().or_else(|| self.replaced_by.clone()),
            kind: over.kind.or(self.kind),
            values: over.values.clone().or_else(|| self.values.clone()),
            open: over.open.or(self.open),
            min: over.min.or(self.min),
            max: over.max.or(self.max),
            unit: over.unit.clone().or_else(|| self.unit.clone()),
            pattern: over.pattern.clone().or_else(|| self.pattern.clone()),
            severity: over.severity.or(self.severity),
            element: over.element.or(self.element),
            same_as: over.same_as.clone().or_else(|| self.same_as.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PropertyRef {
    Shared(String),
    Own(Constraint),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Class {
    pub id: String,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub label: Text,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub description: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(rename = "abstract", default, skip_serializing_if = "std::ops::Not::not")]
    pub is_abstract: bool,
    #[serde(rename = "match", default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geometry: Vec<Geometry>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, PropertyRef>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implies {
    pub class: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OlderThan {
    pub class: String,
    pub years: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum At {
    Ends,
    Any,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodesOf {
    pub class: String,
    pub node_class: String,
    pub min: u32,
    #[serde(default = "any")]
    pub at: At,
}

fn any() -> At {
    At::Any
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct On {
    pub class: String,
    pub way_class: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connected {
    pub class: String,
    pub to: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inside {
    pub class: String,
    pub area_class: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Near {
    pub class: String,
    pub of: String,
    pub within: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assessments {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<Level>,
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<Category>,
    pub rules: Vec<AssessRule>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub level: u8,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub description: Text,
    pub colour: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub description: Text,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: String,
    pub label: Text,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssessRule {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub description: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(rename = "when", default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub node_when: Vec<String>,
    #[serde(default)]
    pub effects: BTreeMap<String, Effect>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub level: u8,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub impact: Text,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub impassable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disjoint: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implies: Option<Implies>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_than: Option<OlderThan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes_of: Option<NodesOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<On>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<Connected>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<Inside>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<RuleFix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<Element>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleFix {
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<BTreeMap<String, Option<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub params: serde_json::Value,
}

pub fn fix_action_allowed(action: &str) -> bool {
    ["edit.", "tool.", "relation."].iter().any(|p| action.starts_with(p)) && !["edit.batch", "edit.undo", "edit.redo", "edit.history_go", "tool.purge"].contains(&action)
}

impl Rule {
    pub fn is_refinement(&self) -> bool {
        self.id.is_some() && !self.off && self.kinds() == 0 && self.severity.is_some() && self.say.is_none() && self.fix.is_none() && self.reason.is_none() && self.element.is_none() && self.same_as.is_none()
    }

    fn kinds(&self) -> usize {
        [self.disjoint.is_some(), self.implies.is_some(), self.older_than.is_some(), self.nodes_of.is_some(), self.on.is_some(), self.connected.is_some(), self.inside.is_some(), self.near.is_some(), self.when.is_some()].iter().filter(|b| **b).count()
    }

    fn classes(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        if let Some(d) = &self.disjoint {
            v.extend(d.iter().map(String::as_str));
        }
        if let Some(i) = &self.implies {
            v.push(&i.class);
        }
        if let Some(o) = &self.older_than {
            v.push(&o.class);
        }
        if let Some(n) = &self.nodes_of {
            v.extend([n.class.as_str(), n.node_class.as_str()]);
        }
        if let Some(o) = &self.on {
            v.extend([o.class.as_str(), o.way_class.as_str()]);
        }
        if let Some(c) = &self.connected {
            v.push(&c.class);
            v.extend(c.to.iter().map(String::as_str));
        }
        if let Some(i) = &self.inside {
            v.extend([i.class.as_str(), i.area_class.as_str()]);
        }
        if let Some(n) = &self.near {
            v.extend([n.class.as_str(), n.of.as_str()]);
        }
        v
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub format: String,
    pub id: String,
    pub name: Text,
    #[serde(default)]
    pub version: String,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub description: Text,
    #[serde(default)]
    pub licence: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attribution: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub homepage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub iri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Class>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Constraint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assessments: Option<Assessments>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<crate::presets::Preset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<crate::presets::Field>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deprecated: Vec<crate::presets::Deprecation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mapcss: Vec<MapcssFile>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, CheckSetting>,
    #[serde(skip)]
    pub presets_of: Option<crate::presets::PresetsOf>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
}

impl CheckSetting {
    pub fn merged(&self, over: &CheckSetting) -> CheckSetting {
        CheckSetting { off: over.off.or(self.off), severity: over.severity.or(self.severity) }
    }

    pub fn is_empty(&self) -> bool {
        self.off.is_none() && self.severity.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapcssFile {
    pub file: String,
    pub rules: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub severity: BTreeMap<String, Severity>,
    #[serde(skip)]
    pub text: String,
}

pub use mapache_core::text::safe_id;

impl Pack {
    pub fn parse(text: &str) -> Result<Pack, String> {
        let pack: Pack = serde_json::from_str(text).map_err(|e| format!("not a pack: {e}"))?;
        pack.validate()?;
        Ok(pack)
    }

    pub fn name_rules(&mut self) {
        self.format = FORMAT.to_string();
        let mut taken: FxHashSet<String> = self.rules.iter().filter_map(|r| r.id.clone()).collect();
        for (i, r) in self.rules.iter_mut().enumerate() {
            if r.id.is_some() {
                continue;
            }
            let kind = [
                (r.disjoint.is_some(), "disjoint"),
                (r.implies.is_some(), "implies"),
                (r.older_than.is_some(), "older_than"),
                (r.nodes_of.is_some(), "nodes_of"),
                (r.on.is_some(), "on"),
                (r.connected.is_some(), "connected"),
                (r.inside.is_some(), "inside"),
                (r.near.is_some(), "near"),
            ]
            .into_iter()
            .find_map(|(is, k)| is.then_some(k));
            let base = match kind {
                Some(k) => std::iter::once(k).chain(r.classes().into_iter().take(2)).collect::<Vec<_>>().join("-"),
                None => format!("when-{}", i + 1),
            };
            let mut id = base.clone();
            let mut n = 2;
            while taken.contains(&id) {
                id = format!("{base}-{n}");
                n += 1;
            }
            taken.insert(id.clone());
            r.id = Some(id);
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut errs: Vec<String> = Vec::new();
        let open = self.extends.is_some() || !self.imports.is_empty();
        if self.format != FORMAT && self.format != OLD_FORMAT {
            errs.push(format!("format \"{}\" isn't {FORMAT}", self.format));
        }
        if !safe_id(&self.id) {
            errs.push(format!("bad pack id {:?} (letters, digits, -, _ and .)", self.id));
        }
        errs.extend(crate::presets::problems(self, open));
        for m in &self.mapcss {
            if !m.file.strip_prefix("mapcss/").and_then(|f| f.strip_suffix(".mapcss")).is_some_and(safe_id) {
                errs.push(format!("mapcss file {:?} isn't mapcss/<name>.mapcss", m.file));
            }
        }
        let mut ids: FxHashSet<&str> = FxHashSet::default();
        for c in &self.classes {
            if !ids.insert(&c.id) {
                errs.push(format!("class {} is defined twice", c.id));
            }
        }
        for c in &self.classes {
            if let Some(p) = &c.parent
                && !open
                && !ids.contains(p.as_str())
            {
                errs.push(format!("class {}: no parent class {p}", c.id));
            }
            for cond in &c.conditions {
                if let Err(e) = crate::compile::Condition::parse(cond) {
                    errs.push(format!("class {}: {e}", c.id));
                }
            }
            for (k, p) in &c.properties {
                match p {
                    PropertyRef::Shared(s) if !open && !self.properties.contains_key(s) => errs.push(format!("class {}: {k} refers to no shared property {s}", c.id)),
                    PropertyRef::Own(con) => check_constraint(&format!("class {}: {k}", c.id), con, &mut errs),
                    _ => {}
                }
            }
        }
        for (id, con) in &self.properties {
            check_constraint(&format!("property {id}"), con, &mut errs);
        }
        for c in &self.classes {
            let mut seen = FxHashSet::default();
            let mut at = Some(c);
            while let Some(x) = at {
                if !seen.insert(x.id.as_str()) {
                    errs.push(format!("class {}: its parents loop", c.id));
                    break;
                }
                at = x.parent.as_ref().and_then(|p| self.classes.iter().find(|y| &y.id == p));
            }
        }
        let mut rule_ids = FxHashSet::default();
        for (i, r) in self.rules.iter().enumerate() {
            if let Some(id) = &r.id
                && !rule_ids.insert(id.as_str())
            {
                errs.push(format!("rule {id} is defined twice"));
            }
            if r.id.is_none() && self.format == FORMAT {
                errs.push(format!("rule {}: an id, which {FORMAT} asks of every rule", i + 1));
            }
            if r.off {
                if r.id.is_none() {
                    errs.push(format!("rule {}: off needs the id of the base's rule to drop", i + 1));
                }
                continue;
            }
            if open && r.is_refinement() {
                continue;
            }
            if r.kinds() != 1 {
                errs.push(format!("rule {}: one of disjoint, implies, older_than, nodes_of, on, connected, inside, near, when", i + 1));
            }
            if let Some(when) = &r.when {
                let name = r.id.clone().unwrap_or_else(|| (i + 1).to_string());
                check_plain_rule(&name, when, r, &mut errs);
            } else if r.say.is_some() || r.fix.is_some() {
                errs.push(format!("rule {}: say and fix go with when", i + 1));
            }
            for c in r.classes() {
                if !open && !ids.contains(c) {
                    errs.push(format!("rule {}: no class {c}", i + 1));
                }
            }
            if let Some(i2) = &r.implies {
                for t in &i2.tags {
                    if crate::compile::Condition::parse(t).is_err() || !t.contains('=') {
                        errs.push(format!("rule {}: implied tag {t:?} isn't k=v", i + 1));
                    }
                }
            }
        }
        if let Some(n) = self.rules.iter().filter_map(|r| r.near.as_ref()).find(|n| n.within.is_nan() || n.within <= 0.0) {
            errs.push(format!("near {}: within is a distance in metres, over 0", n.class));
        }
        if let Some(a) = &self.assessments {
            let profiles: FxHashSet<&str> = a.profiles.iter().map(|p| p.id.as_str()).collect();
            if profiles.is_empty() && !open {
                errs.push("assessments: no profiles".into());
            }
            let cats: FxHashSet<&str> = a.categories.iter().map(|c| c.id.as_str()).collect();
            let mut rule_ids = FxHashSet::default();
            for r in &a.rules {
                if !rule_ids.insert(r.id.as_str()) {
                    errs.push(format!("assessment rule {} is defined twice", r.id));
                }
                if r.off {
                    continue;
                }
                if let Some(c) = &r.category
                    && !open
                    && !cats.contains(c.as_str())
                {
                    errs.push(format!("assessment rule {}: no category {c}", r.id));
                }
                if let Some(c) = &r.class
                    && !open
                    && !ids.contains(c.as_str())
                {
                    errs.push(format!("assessment rule {}: no class {c}", r.id));
                }
                if r.conditions.is_empty() && r.node_when.is_empty() && r.class.is_none() {
                    errs.push(format!("assessment rule {}: it needs when, node_when or class", r.id));
                }
                for cond in r.conditions.iter().chain(&r.node_when) {
                    if let Err(e) = crate::compile::Condition::parse(cond) {
                        errs.push(format!("assessment rule {}: {e}", r.id));
                    }
                }
                for (p, e) in &r.effects {
                    if !open && !profiles.contains(p.as_str()) {
                        errs.push(format!("assessment rule {}: no profile {p}", r.id));
                    }
                    if e.level > 9 {
                        errs.push(format!("assessment rule {}: level {} (0–9)", r.id, e.level));
                    }
                }
            }
        }
        if errs.is_empty() { Ok(()) } else { Err(errs.join("; ")) }
    }
}

fn check_plain_rule(name: &str, when: &str, r: &Rule, errs: &mut Vec<String>) {
    use crate::template::{Filled, Texts};
    let terms = match mapache_core::query::Query::parse(when) {
        Ok(q) => q.groups().iter().map(Vec::len).min().unwrap_or(0),
        Err(e) => return errs.push(format!("rule {name}: {e}")),
    };
    let mut named: Vec<usize> = Vec::new();
    match r.say.as_ref().filter(|t| !t.is_empty()).map(Texts::parse) {
        None => errs.push(format!("rule {name}: when needs say, the message")),
        Some(Err(e)) => errs.push(format!("rule {name}: say: {e}")),
        Some(Ok(t)) => named.extend(t.terms()),
    }
    if let Some(f) = &r.fix {
        match Texts::parse(&f.label) {
            Ok(t) => named.extend(t.terms()),
            Err(e) => errs.push(format!("rule {name}: fix label: {e}")),
        }
        let params = match (&f.tags, &f.action) {
            (Some(tags), None) => Some(serde_json::json!({ "tags": tags })),
            (None, Some(a)) if !fix_action_allowed(a) => {
                errs.push(format!("rule {name}: a fix can't run {a} (only actions that edit the data: edit., tool., relation.)"));
                None
            }
            (None, Some(_)) if f.label.is_empty() => {
                errs.push(format!("rule {name}: a fix with an action needs a label"));
                None
            }
            (None, Some(_)) => Some(f.params.clone()),
            _ => {
                errs.push(format!("rule {name}: a fix has tags or an action, one of them"));
                None
            }
        };
        match params.as_ref().map(Filled::parse) {
            Some(Ok(p)) => named.extend(p.terms()),
            Some(Err(e)) => errs.push(format!("rule {name}: fix: {e}")),
            None => {}
        }
    }
    if let Some(n) = named.into_iter().find(|&n| n >= terms) {
        errs.push(format!("rule {name}: {{{n}.…}} names no term of the query (it has {terms})"));
    }
}

fn check_constraint(at: &str, c: &Constraint, errs: &mut Vec<String>) {
    if let Some(p) = &c.pattern
        && let Err(e) = regex::Regex::new(&format!("^(?:{p})$"))
    {
        errs.push(format!("{at}: bad pattern: {e}"));
    }
    if let (Some(a), Some(b)) = (c.min, c.max)
        && a > b
    {
        errs.push(format!("{at}: min is over max"));
    }
    if let Some(u) = &c.unit
        && crate::value::Unit::parse(u).is_none()
    {
        errs.push(format!("{at}: unknown unit {u:?} (m, km/h, t, ratio…)"));
    }
    for (v, r) in &c.replace {
        if r.tags.iter().any(|t| !t.contains('=') || t.starts_with('=')) {
            errs.push(format!("{at}: replacement of {v}: tags are k=v"));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub use crate::testkit::EXAMPLE;

    #[test]
    fn reads_the_example() {
        let p = Pack::parse(EXAMPLE).unwrap();
        assert_eq!(p.classes.len(), 4);
        assert_eq!(p.name.get("es"), Some("Ejemplo peatonal"));
        assert_eq!(p.name.get("fr"), Some("Pedestrian example"));
        assert!(p.other.contains_key("later_version"), "unknown fields kept");
        assert_eq!(p.rules[1].nodes_of.as_ref().unwrap().at, At::Ends);
        let again = Pack::parse(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(again, p);
    }

    #[test]
    fn plain_text_is_english() {
        let p = Pack::parse(r#"{"format":"mapache-ontology/1","id":"a","name":"A"}"#).unwrap();
        assert_eq!(p.name.get("es"), Some("A"));
    }

    #[test]
    fn reports_every_problem() {
        let bad = r#"{"format":"mapache-ontology/2","id":"../x","name":"x",
          "classes":[{"id":"a","parent":"zz","match":["=v"],"properties":{"k":"nope","w":{"pattern":"(","min":3,"max":1,"unit":"parsecs"}}},
                     {"id":"a"},{"id":"b","parent":"c"},{"id":"c","parent":"b"}],
          "rules":[{"disjoint":["a","q"]},{},{"implies":{"class":"a","tags":["k"]}}]}"#;
        let e = Pack::parse(bad).unwrap_err();
        for want in ["format", "bad pack id", "twice", "no parent class zz", "empty key", "no shared property nope", "bad pattern", "min is over max", "unknown unit", "parents loop", "no class q", "rule 2: one of", "isn't k=v"] {
            assert!(e.contains(want), "{want} missing in: {e}");
        }
        assert!(Pack::parse(r#"{"format":"mapache-ontology/1","id":"a","name":"A","classes":[{"id":"x","colour":"red"}]}"#).is_err(), "unknown class fields refused");
    }
}
