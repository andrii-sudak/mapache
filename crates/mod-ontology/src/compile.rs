//! A pack made ready for checking: inheritance flattened (each class
//! with its parents' conditions and constraints), classes indexed by a
//! key every object of them has, rules by class.

use std::collections::BTreeMap;

use mapache_core::{DataSet, Prim};
use rustc_hash::FxHashMap;

use crate::pack::{Constraint, Element, Geometry, Need, Pack, PropertyRef, Severity, Text};
use crate::value::ValueRule;

/// One condition of a class's `match` (or an assessment rule's `when`).
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// `k=v` or `k=v1|v2`.
    Is(String, Vec<String>),
    /// `k`: present, any value.
    Has(String),
    /// `-k`: absent.
    Lacks(String),
    /// `k>n`, `k>=n`, `k<n`, `k<=n`, the number with a unit (`8%`,
    /// `0.03 m`) that the value is read in; `|k|>n` compares its absolute
    /// value (a slope either way). A value that isn't a number fails.
    Compare { key: String, abs: bool, op: Op, value: f64, unit: Option<crate::value::Unit> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Gt,
    Ge,
    Lt,
    Le,
}

impl Condition {
    pub fn parse(s: &str) -> Result<Condition, String> {
        let s = s.trim();
        if let Some(i) = s.find(['>', '<']) {
            let (k, rest) = s.split_at(i);
            let (op, n) = match rest {
                r if r.starts_with(">=") => (Op::Ge, &r[2..]),
                r if r.starts_with("<=") => (Op::Le, &r[2..]),
                r if r.starts_with('>') => (Op::Gt, &r[1..]),
                r => (Op::Lt, &r[1..]),
            };
            let k = k.trim();
            let (key, abs) = match k.strip_prefix('|').and_then(|x| x.strip_suffix('|')) {
                Some(inner) => (inner.trim(), true),
                None => (k, false),
            };
            if key.is_empty() {
                return Err(format!("empty key in condition {s:?}"));
            }
            let (value, unit) = crate::value::threshold(n).ok_or_else(|| format!("not a number in condition {s:?}"))?;
            return Ok(Condition::Compare { key: key.into(), abs, op, value, unit });
        }
        if let Some(k) = s.strip_prefix('-') {
            let k = k.trim();
            return if k.is_empty() || k.contains('=') { Err(format!("bad condition {s:?}")) } else { Ok(Condition::Lacks(k.into())) };
        }
        match s.split_once('=') {
            Some((k, _)) if k.trim().is_empty() => Err(format!("empty key in condition {s:?}")),
            Some((k, v)) => {
                let vs: Vec<String> = v.split('|').map(|x| x.trim().to_string()).collect();
                if vs.iter().any(String::is_empty) { Err(format!("empty value in condition {s:?}")) } else { Ok(Condition::Is(k.trim().into(), vs)) }
            }
            None if s.is_empty() => Err("empty condition".into()),
            None => Ok(Condition::Has(s.into())),
        }
    }

    pub fn key(&self) -> &str {
        match self {
            Condition::Is(k, _) | Condition::Has(k) | Condition::Lacks(k) | Condition::Compare { key: k, .. } => k,
        }
    }

    pub fn holds(&self, ds: &DataSet, p: Prim) -> bool {
        match self {
            Condition::Is(k, vs) => ds.tag(p, k).is_some_and(|v| vs.iter().any(|x| x == v)),
            Condition::Has(k) => ds.tag(p, k).is_some(),
            Condition::Lacks(k) => ds.tag(p, k).is_none(),
            Condition::Compare { key, abs, op, value, unit } => {
                let Some(n) = ds.tag(p, key).and_then(|v| crate::value::number(v, *unit)) else { return false };
                let n = if *abs { n.abs() } else { n };
                match op {
                    Op::Gt => n > *value,
                    Op::Ge => n >= *value,
                    Op::Lt => n < *value,
                    Op::Le => n <= *value,
                }
            }
        }
    }
}

/// A pack key's value on an object. A key can name alternatives
/// (`addr:street|addr:place`: the first present counts), and each can be
/// a prefix (`sidewalk:*`: any key starting `sidewalk:`), so
/// `sidewalk|sidewalk:*` takes `sidewalk=both` or `sidewalk:left=no`.
pub fn key_value<'a>(ds: &'a DataSet, p: Prim, key: &str) -> Option<&'a str> {
    key.split('|').map(str::trim).find_map(|alt| match alt.strip_suffix('*') {
        Some(prefix) => ds.tags(p).iter().find(|(k, _)| ds.str(*k).starts_with(prefix)).map(|(_, v)| ds.str(*v)),
        None => ds.tag(p, alt),
    })
}

/// Whether a key of the data is one a pack key names (itself, one of its
/// alternatives, or under one's prefix).
pub fn key_names(pack_key: &str, key: &str) -> bool {
    pack_key.split('|').map(str::trim).any(|alt| match alt.strip_suffix('*') {
        Some(prefix) => key.starts_with(prefix),
        None => alt == key,
    })
}

/// A key's constraint, flattened and compiled.
#[derive(Clone, Debug)]
pub struct Prop {
    pub need: Need,
    pub reason: Option<Text>,
    pub replace: BTreeMap<String, crate::pack::Replacement>,
    pub replaced_by: Option<String>,
    pub rule: ValueRule,
    pub severity: Option<Severity>,
    pub element: Option<Element>,
    pub same_as: Option<String>,
    /// The values listed, for the inspector to offer.
    pub values: Vec<String>,
}

impl Prop {
    fn new(c: &Constraint) -> Prop {
        Prop {
            need: c.need.unwrap_or(Need::Optional),
            reason: c.reason.clone(),
            replace: c.replace.clone(),
            replaced_by: c.replaced_by.clone(),
            rule: ValueRule::new(c),
            severity: c.severity,
            element: c.element,
            same_as: c.same_as.clone(),
            values: c.values.clone().unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CClass {
    pub id: String,
    pub label: Text,
    pub description: Text,
    pub is_abstract: bool,
    /// Its own and its parents' conditions.
    pub conditions: Vec<Condition>,
    /// Bits of `Geometry`; 0: any.
    pub geometry: u8,
    pub props: BTreeMap<String, Prop>,
    pub closed: bool,
    /// The check its geometry finding duplicates (its own, else its
    /// nearest parent's).
    pub same_as: Option<String>,
    /// Parent first, up to the root.
    pub ancestors: Vec<usize>,
}

impl CClass {
    /// Its name in a language, else its id.
    pub fn name(&self, lang: &str) -> String {
        self.label.get(lang).map(str::to_string).unwrap_or_else(|| self.id.clone())
    }

    pub fn fits(&self, g: Geometry) -> bool {
        self.geometry == 0 || self.geometry & g.bit() != 0
    }

    pub fn geometries(&self) -> Vec<Geometry> {
        Geometry::ALL.into_iter().filter(|g| self.geometry & g.bit() != 0).collect()
    }

    pub fn matches_tags(&self, ds: &DataSet, p: Prim) -> bool {
        !self.conditions.is_empty() && self.conditions.iter().all(|c| c.holds(ds, p))
    }
}

#[derive(Clone, Debug)]
pub struct CRule {
    pub kind: CRuleKind,
    pub reason: Option<Text>,
    pub severity: Option<Severity>,
    pub element: Option<Element>,
    pub same_as: Option<String>,
}

#[derive(Clone, Debug)]
pub enum CRuleKind {
    Disjoint(usize, usize),
    Implies(usize, Vec<(String, String)>),
    OlderThan(usize, f64),
    /// A way of the class has at least `min` nodes of the other class (at
    /// its ends only, or anywhere on it).
    NodesOf { class: usize, node_class: usize, min: u32, ends: bool },
    /// A node of the class lies on a way of the other.
    On { class: usize, way_class: usize },
    /// A way of the class shares a node with a way of one of the others.
    Connected { class: usize, to: Vec<usize> },
    /// An object of the class lies inside an area of the other.
    Inside { class: usize, area_class: usize },
    /// An object of the class lies within `within` metres of one of the
    /// other.
    Near { class: usize, of: usize, within: f64 },
}

/// A pack's assessments, compiled.
#[derive(Clone, Debug)]
pub struct CAssessment {
    pub levels: Vec<crate::pack::Level>,
    pub profiles: Vec<crate::pack::Profile>,
    pub categories: Vec<crate::pack::Category>,
    pub rules: Vec<CAssessRule>,
}

#[derive(Clone, Debug)]
pub struct CAssessRule {
    pub id: String,
    pub category: Option<String>,
    pub description: Text,
    pub confidence: Option<u8>,
    pub class: Option<usize>,
    pub conditions: Vec<Condition>,
    pub node_when: Vec<Condition>,
    /// Per profile (index in `profiles`).
    pub effects: Vec<(usize, crate::pack::Effect)>,
}

impl CAssessment {
    /// A level's name and colour (`#rrggbb`).
    pub fn level(&self, level: u8) -> Option<&crate::pack::Level> {
        self.levels.iter().find(|l| l.level == level)
    }
}

/// Levels when a pack doesn't name its own.
pub fn default_levels() -> Vec<crate::pack::Level> {
    let t = |en: &str, es: &str| Text(BTreeMap::from([("en".to_string(), en.to_string()), ("es".to_string(), es.to_string())]));
    [
        (0, t("No issue detected", "Sin problemas detectados"), "#ffffff"),
        (1, t("Uncomfortable", "Incómodo"), "#fee08b"),
        (2, t("Unfavourable", "Desfavorable"), "#fdae61"),
        (3, t("Dangerous", "Peligroso"), "#f46d43"),
        (4, t("Critical", "Crítico"), "#a50026"),
    ]
    .into_iter()
    .map(|(level, label, colour)| crate::pack::Level { level, label, description: Text::default(), colour: colour.into() })
    .collect()
}

/// A pack ready to check with.
#[derive(Debug)]
pub struct Compiled {
    pub pack: Pack,
    pub classes: Vec<CClass>,
    pub rules: Vec<CRule>,
    /// Key → classes whose conditions need it present.
    by_key: FxHashMap<String, Vec<usize>>,
    /// Classes with only `-k` conditions: tried on everything.
    always: Vec<usize>,
    pub assessment: Option<CAssessment>,
}

/// What a pack makes of one object.
#[derive(Clone, Debug, Default)]
pub struct Classes {
    /// Every class whose conditions and geometry hold, and their parents.
    pub all: Vec<usize>,
    /// The most specific of them: their constraints apply.
    pub best: Vec<usize>,
    /// Classes whose tags hold on a geometry they don't allow.
    pub wrong_geometry: Vec<usize>,
}

impl Compiled {
    pub fn new(pack: Pack) -> Compiled {
        let index: FxHashMap<&str, usize> = pack.classes.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
        let mut classes = Vec::with_capacity(pack.classes.len());
        for c in &pack.classes {
            // Root first, down to the class.
            let mut chain = vec![c];
            while let Some(p) = chain.last().and_then(|x| x.parent.as_ref()).and_then(|p| index.get(p.as_str())) {
                let parent = &pack.classes[*p];
                if chain.iter().any(|x| x.id == parent.id) {
                    break;
                }
                chain.push(parent);
            }
            let ancestors: Vec<usize> = chain[1..].iter().map(|x| index[x.id.as_str()]).collect();
            chain.reverse();
            let mut conditions: Vec<Condition> = Vec::new();
            let mut geometry = 0u8;
            let mut constraints: BTreeMap<String, Constraint> = BTreeMap::new();
            let mut closed = false;
            for x in &chain {
                for s in &x.conditions {
                    if let Ok(cond) = Condition::parse(s)
                        && !conditions.contains(&cond)
                    {
                        conditions.push(cond);
                    }
                }
                if !x.geometry.is_empty() {
                    geometry = x.geometry.iter().fold(0, |b, g| b | g.bit());
                }
                for (k, r) in &x.properties {
                    let own = match r {
                        PropertyRef::Own(c) => c.clone(),
                        PropertyRef::Shared(id) => pack.properties.get(id).cloned().unwrap_or_default(),
                    };
                    let merged = constraints.get(k).map_or(own.clone(), |base| base.merged(&own));
                    constraints.insert(k.clone(), merged);
                }
                closed |= x.closed;
            }
            classes.push(CClass {
                id: c.id.clone(),
                label: c.label.clone(),
                description: c.description.clone(),
                is_abstract: c.is_abstract,
                conditions,
                geometry,
                props: constraints.iter().map(|(k, c)| (k.clone(), Prop::new(c))).collect(),
                closed,
                same_as: chain.iter().rev().find_map(|x| x.same_as.clone()),
                ancestors,
            });
        }
        let mut by_key: FxHashMap<String, Vec<usize>> = FxHashMap::default();
        let mut always = Vec::new();
        for (i, c) in classes.iter().enumerate() {
            if c.is_abstract || c.conditions.is_empty() {
                continue;
            }
            match c.conditions.iter().find(|x| !matches!(x, Condition::Lacks(_))) {
                Some(x) => by_key.entry(x.key().to_string()).or_default().push(i),
                None => always.push(i),
            }
        }
        let rules = pack
            .rules
            .iter()
            .filter_map(|r| {
                let kind = if let Some([a, b]) = &r.disjoint {
                    CRuleKind::Disjoint(*index.get(a.as_str())?, *index.get(b.as_str())?)
                } else if let Some(i) = &r.implies {
                    CRuleKind::Implies(*index.get(i.class.as_str())?, i.tags.iter().filter_map(|t| t.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect())
                } else if let Some(o) = &r.older_than {
                    CRuleKind::OlderThan(*index.get(o.class.as_str())?, o.years)
                } else if let Some(n) = &r.nodes_of {
                    CRuleKind::NodesOf { class: *index.get(n.class.as_str())?, node_class: *index.get(n.node_class.as_str())?, min: n.min, ends: n.at == crate::pack::At::Ends }
                } else if let Some(o) = &r.on {
                    CRuleKind::On { class: *index.get(o.class.as_str())?, way_class: *index.get(o.way_class.as_str())? }
                } else if let Some(c) = &r.connected {
                    CRuleKind::Connected { class: *index.get(c.class.as_str())?, to: c.to.iter().filter_map(|t| index.get(t.as_str()).copied()).collect() }
                } else if let Some(i) = &r.inside {
                    CRuleKind::Inside { class: *index.get(i.class.as_str())?, area_class: *index.get(i.area_class.as_str())? }
                } else if let Some(n) = &r.near {
                    CRuleKind::Near { class: *index.get(n.class.as_str())?, of: *index.get(n.of.as_str())?, within: n.within }
                } else {
                    return None;
                };
                Some(CRule { kind, reason: r.reason.clone(), severity: r.severity, element: r.element, same_as: r.same_as.clone() })
            })
            .collect();
        let assessment = pack.assessments.as_ref().map(|a| CAssessment {
            levels: if a.levels.is_empty() { default_levels() } else { a.levels.clone() },
            profiles: a.profiles.clone(),
            categories: a.categories.clone(),
            rules: a
                .rules
                .iter()
                .map(|r| CAssessRule {
                    id: r.id.clone(),
                    category: r.category.clone(),
                    description: r.description.clone(),
                    confidence: r.confidence,
                    class: r.class.as_ref().and_then(|c| index.get(c.as_str()).copied()),
                    conditions: r.conditions.iter().filter_map(|c| Condition::parse(c).ok()).collect(),
                    node_when: r.node_when.iter().filter_map(|c| Condition::parse(c).ok()).collect(),
                    effects: r.effects.iter().filter_map(|(p, e)| a.profiles.iter().position(|x| &x.id == p).map(|i| (i, e.clone()))).collect(),
                })
                .collect(),
        });
        Compiled { pack, classes, rules, by_key, always, assessment }
    }

    pub fn id(&self) -> &str {
        &self.pack.id
    }

    pub fn name(&self, lang: &str) -> String {
        self.pack.name.get(lang).map(str::to_string).unwrap_or_else(|| self.pack.id.clone())
    }

    /// Which classes an object belongs to.
    pub fn classify(&self, ds: &DataSet, p: Prim) -> Classes {
        let tags = ds.tags(p);
        if tags.is_empty() && self.always.is_empty() {
            return Classes::default();
        }
        let g = geometry_of(ds, p);
        let mut hits: Vec<usize> = Vec::new();
        let mut wrong = Vec::new();
        let candidates = tags.iter().filter_map(|(k, _)| self.by_key.get(ds.str(*k))).flatten().chain(&self.always);
        for &i in candidates {
            let c = &self.classes[i];
            if hits.contains(&i) || wrong.contains(&i) || !c.matches_tags(ds, p) {
                continue;
            }
            if fits(c, g, p) {
                hits.push(i);
            } else {
                wrong.push(i);
            }
        }
        // Most conditions, then deepest; ties all kept.
        let rank = |i: usize| (self.classes[i].conditions.len(), self.classes[i].ancestors.len());
        let top = hits.iter().map(|&i| rank(i)).max();
        let mut best: Vec<usize> = hits.iter().copied().filter(|&i| Some(rank(i)) == top).collect();
        best.sort_unstable();
        let mut all = hits.clone();
        for &i in &hits {
            all.extend(self.classes[i].ancestors.iter().copied());
        }
        all.sort_unstable();
        all.dedup();
        // A class that fits as specifically speaks for the object (a
        // pedestrian area, not a footway drawn as an area); a vaguer one
        // doesn't (`natural` fits a line, `natural=tree` doesn't). Of the
        // rest, the most specific speak (a building drawn as a line once,
        // not as `building` and again as `building=yes`).
        wrong.retain(|&i| top.is_none_or(|t| rank(i) > t));
        let top = wrong.iter().map(|&i| rank(i)).max();
        wrong.retain(|&i| Some(rank(i)) == top);
        wrong.sort_unstable();
        Classes { all, best, wrong_geometry: wrong }
    }

    /// "Curb ramp ⊂ Curb ⊂ Pedestrian node": a class and its parents.
    pub fn chain(&self, i: usize, lang: &str) -> String {
        std::iter::once(i).chain(self.classes[i].ancestors.iter().copied()).map(|j| self.classes[j].name(lang)).collect::<Vec<_>>().join(" ⊂ ")
    }
}

/// The object's geometry as packs speak of it. A multipolygon is an area;
/// a boundary relation too.
pub fn geometry_of(ds: &DataSet, p: Prim) -> Geometry {
    use mapache_presets::Geometry as G;
    match mapache_presets::geometry_of(ds, p) {
        G::Point => Geometry::Point,
        G::Vertex => Geometry::Vertex,
        G::Line => Geometry::Line,
        G::Area => Geometry::Area,
        G::Relation if ds.tag(p, "type") == Some("boundary") => Geometry::Area,
        G::Relation => Geometry::Relation,
    }
}

/// Whether a class allows this geometry; a multipolygon fits a class of
/// relations too. (A closed way is an area only with area tags, as in
/// presets: a closed footway is a line.)
fn fits(c: &CClass, g: Geometry, p: Prim) -> bool {
    c.fits(g) || (g == Geometry::Area && matches!(p, Prim::Relation(_)) && c.fits(Geometry::Relation))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pack::tests::EXAMPLE;
    use mapache_core::NodeIdx;

    pub fn example() -> Compiled {
        Compiled::new(Pack::parse(EXAMPLE).unwrap())
    }

    /// The core test builder, with the shapes these tests use: nodes in
    /// a row north of a place, two-node ways, ways as `Prim`s.
    pub struct B(pub mapache_core::testkit::Builder);
    impl B {
        pub fn new() -> Self {
            B(mapache_core::testkit::Builder::new())
        }
        pub fn node(&mut self, tags: &[(&str, &str)]) -> NodeIdx {
            let row = self.0.ds.node_indices().count() as f64 + 1.0;
            self.0.node(40.0 + row * 1e-4, -3.0, tags)
        }
        pub fn node_at(&mut self, lat: f64, lon: f64, tags: &[(&str, &str)]) -> NodeIdx {
            self.0.node(lat, lon, tags)
        }
        pub fn way_of(&mut self, nodes: &[NodeIdx], tags: &[(&str, &str)]) -> Prim {
            Prim::Way(self.0.way(nodes, tags))
        }
        pub fn way(&mut self, tags: &[(&str, &str)]) -> Prim {
            let (a, b) = (self.node(&[]), self.node(&[]));
            Prim::Way(self.0.way(&[a, b], tags))
        }
    }

    #[test]
    fn conditions() {
        assert_eq!(Condition::parse("highway=footway|path").unwrap(), Condition::Is("highway".into(), vec!["footway".into(), "path".into()]));
        assert_eq!(Condition::parse(" kerb ").unwrap(), Condition::Has("kerb".into()));
        assert_eq!(Condition::parse("-name").unwrap(), Condition::Lacks("name".into()));
        assert!(Condition::parse("k=").is_err() && Condition::parse("-k=v").is_err() && Condition::parse("").is_err());
        assert_eq!(Condition::parse("|incline|>8%").unwrap(), Condition::Compare { key: "incline".into(), abs: true, op: Op::Gt, value: 0.08, unit: Some(crate::value::Unit::Ratio) });
        assert_eq!(Condition::parse("width<=1.2 m").unwrap(), Condition::Compare { key: "width".into(), abs: false, op: Op::Le, value: 1.2, unit: Some(crate::value::Unit::Metre) });
        assert_eq!(Condition::parse("lanes>2").unwrap(), Condition::Compare { key: "lanes".into(), abs: false, op: Op::Gt, value: 2.0, unit: None });
        assert!(Condition::parse("incline>steep").is_err());
        let mut b = B::new();
        let steep = b.way(&[("incline", "-10%")]);
        let flat = b.way(&[("incline", "2%")]);
        let up = b.way(&[("incline", "up")]);
        let c = Condition::parse("|incline|>8%").unwrap();
        assert!(c.holds(&b.0.ds, steep) && !c.holds(&b.0.ds, flat) && !c.holds(&b.0.ds, up));
    }

    #[test]
    fn inherits_and_matches() {
        let c = example();
        let sw = c.classes.iter().position(|x| x.id == "sidewalk").unwrap();
        let s = &c.classes[sw];
        assert_eq!(s.geometry, Geometry::Line.bit(), "the parent's geometry");
        assert_eq!(s.props["surface"].need, Need::Required, "the child tightens");
        assert_eq!(s.props["surface"].values.len(), 3, "and keeps the parent's values");
        assert!(s.props.contains_key("width"));

        let mut b = B::new();
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk")]);
        let got = c.classify(&b.0.ds, w);
        assert_eq!(got.best, vec![sw]);
        assert_eq!(c.chain(sw, "es"), "Acera ⊂ edge");
        let n = b.node(&[("highway", "footway"), ("footway", "sidewalk")]);
        let got = c.classify(&b.0.ds, Prim::Node(n));
        assert!(got.best.is_empty() && got.wrong_geometry == vec![sw], "a sidewalk point: the wrong geometry");
        let plain = b.way(&[("highway", "footway")]);
        assert!(c.classify(&b.0.ds, plain).all.is_empty());
    }

    #[test]
    fn most_specific_wins() {
        let pack = r#"{"format":"mapache-ontology/1","id":"t","name":"t","classes":[
          {"id":"footway","match":["highway=footway"]},
          {"id":"sidewalk","parent":"footway","match":["footway=sidewalk"]},
          {"id":"lit_way","match":["lit=yes"]}]}"#;
        let c = Compiled::new(Pack::parse(pack).unwrap());
        let mut b = B::new();
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("lit", "yes")]);
        let got = c.classify(&b.0.ds, w);
        assert_eq!(got.best, vec![1], "two conditions (one inherited) beat one");
        assert_eq!(got.all, vec![0, 1, 2]);
        let only_child_tag = b.way(&[("footway", "sidewalk")]);
        assert!(c.classify(&b.0.ds, only_child_tag).all.is_empty(), "a child needs its parent's conditions");
    }
}
