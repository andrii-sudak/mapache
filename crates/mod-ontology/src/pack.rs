//! The pack format, `mapache-ontology/1`: what a pack says, read from
//! JSON and checked for consistency (`Pack::parse`). Every field of the
//! format is read here, graph rules included, though some only take
//! effect elsewhere.
//!
//! Unknown top-level fields are kept and ignored, so later versions of
//! the format (assessments) can add some without breaking this reader.

use std::collections::BTreeMap;

use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The format this reader takes.
pub const FORMAT: &str = "mapache-ontology/1";

/// Text in several languages (`{"en": "Sidewalk", "es": "Acera"}`), or a
/// plain string taken as English.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "TextIn")]
pub struct Text(pub BTreeMap<String, String>);

#[derive(Deserialize)]
#[serde(untagged)]
enum TextIn {
    One(String),
    Many(BTreeMap<String, String>),
}

impl From<TextIn> for Text {
    fn from(t: TextIn) -> Self {
        match t {
            TextIn::One(s) => Text(BTreeMap::from([("en".to_string(), s)])),
            TextIn::Many(m) => Text(m),
        }
    }
}

impl Text {
    pub fn is_empty(&self) -> bool {
        self.0.values().all(|s| s.trim().is_empty())
    }

    /// In this language, else English, else any.
    pub fn get(&self, lang: &str) -> Option<&str> {
        self.0.get(lang).or_else(|| self.0.get("en")).or_else(|| self.0.values().next()).map(String::as_str)
    }
}

/// The kinds of object a class can be, as `mapache_presets::Geometry`.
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
    /// Absent: a warning.
    Required,
    /// Absent: information.
    Expected,
    Optional,
    /// Present: information ("may be fine, check").
    Suspicious,
    /// Present: a warning.
    Forbidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    Text,
    Number,
    Integer,
    /// yes or no.
    Boolean,
    /// ISO 8601, partial allowed (2024, 2024-05, 2024-05-17).
    Date,
    Url,
    /// A Wikidata item id (Q42).
    Wikidata,
    /// `;`-separated, each item checked.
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

/// ISO 19157 data quality elements, to group what packs find.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    /// Completeness: data missing (a required key absent).
    Omission,
    /// Completeness: data in excess (a key that doesn't belong).
    Commission,
    /// Logical consistency: the conceptual schema's rules (geometry,
    /// disjoint classes).
    ConceptualConsistency,
    /// Logical consistency: values within their domain (ranges, types).
    DomainConsistency,
    /// Logical consistency: how things connect.
    TopologicalConsistency,
    /// Thematic accuracy: attributes that aren't numbers, right or wrong.
    NonQuantitativeAttribute,
    /// Thematic accuracy: classified as the right class.
    ClassificationCorrectness,
    /// Temporal quality: still valid (not too old).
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

/// A value to replace and the tags suggested instead (the key itself is
/// removed unless they set it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replacement {
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Text::is_empty")]
    pub reason: Text,
    /// A validator or module check that covers this value: while it is
    /// on, this replacement is skipped (two fixes for one value, maybe
    /// undoing each other, become one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

/// What a class says about one key. Every field is optional so a child
/// class can change only some of its parent's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constraint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need: Option<Need>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Text>,
    /// Value → what to use instead.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replace: BTreeMap<String, Replacement>,
    /// For a forbidden key: the key its value belongs in (the fix moves it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ValueType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    /// The values are suggestions: others are only information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// A regular expression the whole value matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<Element>,
    /// The module check this one duplicates (`sw_surface`): skipped while
    /// that check runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

impl Constraint {
    /// This one with `over`'s fields where it sets them (a child over its
    /// parent).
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

/// A key's constraint in a class: its own, or a shared property's id.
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
    /// Only a parent: never matched itself.
    #[serde(rename = "abstract", default, skip_serializing_if = "std::ops::Not::not")]
    pub is_abstract: bool,
    /// Conditions, all of them: `k=v`, `k=v1|v2`, `k` (present), `-k`
    /// (absent). A class also needs its parents' conditions.
    #[serde(rename = "match", default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// Empty: its parent's, or any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geometry: Vec<Geometry>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, PropertyRef>,
    /// Keys it doesn't list are reported.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// The check (a module's or the validator's own) that already says
    /// when its tags are on the wrong geometry: its geometry finding is
    /// skipped while that check runs (else its parent's).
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

/// Where a way's nodes of a class must be.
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

/// An object of the class lies inside an area of the other (a closed way
/// or a multipolygon): its position, or a way's middle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inside {
    pub class: String,
    pub area_class: String,
}

/// An object of the class lies within `within` metres of an object of
/// the other, sharing no node needed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Near {
    pub class: String,
    pub of: String,
    pub within: f64,
}

/// How usable objects are for kinds of people (accessibility), as rules
/// that rate them: per profile, a level (0: no rule matched the data
/// there is, not "fine") and whether it can't be passed at all. Rating,
/// not conformance: it never makes issues.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assessments {
    /// The levels' names and colours (default: 0–4 from "no issue
    /// detected" to "critical").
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
    /// `#rrggbb`.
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
    /// How sure the rule is, 0–100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<u8>,
    /// Only objects of this class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Conditions on the object, all of them (the `match` syntax, with
    /// comparisons: `|incline|>8%`).
    #[serde(rename = "when", default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// Conditions one of its nodes meets, all on that node (a crossing's
    /// kerb: `kerb=flush` + `tactile_paving=no`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub node_when: Vec<String>,
    /// Per profile id, what it means for them.
    #[serde(default)]
    pub effects: BTreeMap<String, Effect>,
    /// In a pack that extends another: drops the base's rule with this id.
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

/// A rule: exactly one of its kinds, with what any rule may carry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Names it, so a pack that extends this one can replace or drop it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// In a pack that extends another: drops the base's rule with this id.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// An object can't be of both classes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disjoint: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implies: Option<Implies>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_than: Option<OlderThan>,
    /// Graph rules: how objects of classes connect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes_of: Option<NodesOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<On>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<Connected>,
    /// Spatial rules: where objects lie, sharing no node needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<Inside>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<Element>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

impl Rule {
    fn kinds(&self) -> usize {
        [self.disjoint.is_some(), self.implies.is_some(), self.older_than.is_some(), self.nodes_of.is_some(), self.on.is_some(), self.connected.is_some(), self.inside.is_some(), self.near.is_some()].iter().filter(|b| **b).count()
    }

    /// The classes it names.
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
    /// SPDX id or text.
    #[serde(default)]
    pub licence: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attribution: String,
    /// Where the original comes from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub homepage: String,
    /// Its ontology's IRI (the `owl:Ontology` node's), by which another
    /// ontology's `owl:imports` names it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub iri: String,
    /// The pack this one builds on, by id or ontology IRI (`extend`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// Its ontology's `owl:imports`: one that is an installed pack's IRI
    /// is its base when `extends` doesn't say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(default)]
    pub classes: Vec<Class>,
    /// Shared property definitions classes refer to by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Constraint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assessments: Option<Assessments>,
    /// Fields of later versions: kept, not used.
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// A pack id names a folder (`io::url::safe_id`).
pub use mapache_io::url::safe_id;

impl Pack {
    /// Read a pack and check it holds together.
    pub fn parse(text: &str) -> Result<Pack, String> {
        let pack: Pack = serde_json::from_str(text).map_err(|e| format!("not an ontology pack: {e}"))?;
        pack.validate()?;
        Ok(pack)
    }

    /// The problems that keep it from being used, all of them. A pack
    /// that extends another may name what its base has (classes, shared
    /// properties, profiles): those are checked once it is resolved over
    /// its base (`extend::resolve`).
    pub fn validate(&self) -> Result<(), String> {
        let mut errs: Vec<String> = Vec::new();
        let open = self.extends.is_some() || !self.imports.is_empty();
        if self.format != FORMAT {
            errs.push(format!("format \"{}\" isn't {FORMAT}", self.format));
        }
        if !safe_id(&self.id) {
            errs.push(format!("bad pack id {:?} (letters, digits, -, _ and .)", self.id));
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
        // Parents can't loop.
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
            if r.off {
                if r.id.is_none() {
                    errs.push(format!("rule {}: off needs the id of the base's rule to drop", i + 1));
                }
                continue;
            }
            if r.kinds() != 1 {
                errs.push(format!("rule {}: one of disjoint, implies, older_than, nodes_of, on, connected, inside, near", i + 1));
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

    /// The spec's example pack.
    pub const EXAMPLE: &str = r#"{
      "format": "mapache-ontology/1",
      "id": "example-pedestrian",
      "name": { "en": "Pedestrian example", "es": "Ejemplo peatonal" },
      "version": "0.1",
      "licence": "CC0-1.0",
      "classes": [
        { "id": "edge", "abstract": true, "geometry": ["line"],
          "properties": { "surface": { "need": "expected", "values": ["asphalt", "concrete", "paving_stones"], "open": true },
                          "width": { "type": "number", "unit": "m", "min": 0, "max": 50 } } },
        { "id": "sidewalk", "parent": "edge", "label": { "en": "Sidewalk", "es": "Acera" },
          "match": ["highway=footway", "footway=sidewalk"],
          "properties": { "surface": { "need": "required" },
                          "kerb": { "need": "forbidden", "reason": { "en": "kerbs are points where the sidewalk meets the road" } },
                          "name": { "need": "suspicious", "reason": { "en": "most sidewalks have no name of their own" } } } },
        { "id": "crossing", "parent": "edge", "label": { "en": "Crossing", "es": "Cruce" },
          "match": ["highway=footway", "footway=crossing"],
          "properties": { "crossing": { "replace": { "zebra": { "tags": ["crossing=uncontrolled", "crossing:markings=zebra"] } } } } },
        { "id": "curb_ramp", "geometry": ["vertex", "point"], "label": { "en": "Curb ramp", "es": "Bordillo rebajado" },
          "match": ["barrier=kerb", "kerb=lowered"],
          "properties": { "tactile_paving": { "need": "expected", "values": ["yes", "no", "contrasted", "primitive"] } } }
      ],
      "rules": [
        { "disjoint": ["sidewalk", "curb_ramp"] },
        { "nodes_of": { "class": "crossing", "node_class": "curb_ramp", "min": 2, "at": "ends" } },
        { "older_than": { "class": "sidewalk", "years": 5 } }
      ],
      "later_version": { "later": true }
    }"#;

    #[test]
    fn reads_the_example() {
        let p = Pack::parse(EXAMPLE).unwrap();
        assert_eq!(p.classes.len(), 4);
        assert_eq!(p.name.get("es"), Some("Ejemplo peatonal"));
        assert_eq!(p.name.get("fr"), Some("Pedestrian example"));
        assert!(p.other.contains_key("later_version"), "unknown fields kept");
        assert_eq!(p.rules[1].nodes_of.as_ref().unwrap().at, At::Ends);
        // Written and read again: the same.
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
