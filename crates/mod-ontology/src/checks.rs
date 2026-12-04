//! What a pack finds on one object (`evaluate`), and the validator check
//! that reports it for the objects you edited. Messages name the pack
//! and say "doesn't fit", never "wrong": a pack is a target schema, and
//! data outside it may still be good OSM tagging.

use mapache_core::{DataSet, NodeIdx, Prim};
use mapache_validator::{issue, set_tags_fix, Fix, Issue, Severity};
use serde_json::{json, Map, Value};

use crate::compile::{CRuleKind, Classes, Compiled, Prop};
use crate::pack::{Element, Need};
use crate::value::Problem;

pub const CATALOG: &[(&str, &str)] = &[
    ("onto_required", "Ontology: required key missing"),
    ("onto_expected", "Ontology: expected key missing"),
    ("onto_value", "Ontology: value that doesn't fit"),
    ("onto_forbidden", "Ontology: key that doesn't belong"),
    ("onto_suspicious", "Ontology: key to check"),
    ("onto_replace", "Ontology: value to replace"),
    ("onto_graph", "Ontology: not connected as its class should be"),
    ("onto_spatial", "Ontology: not where its class should be"),
    ("onto_geometry", "Ontology: class on another geometry"),
    ("onto_disjoint", "Ontology: classes that exclude each other"),
    ("onto_age", "Ontology: not edited for years"),
    ("onto_implied", "Ontology: tag already implied"),
    ("onto_unknown_key", "Ontology: key its class doesn't list"),
];

/// Codes the normal validation leaves out until the user turns them on
/// (Settings → Validation): they speak of most old data or are only
/// tidiness. `ontology.check` and the panel always show them.
pub const ON_REQUEST: &[&str] = &["onto_age", "onto_implied", "onto_unknown_key"];

/// One thing a pack finds.
#[derive(Clone, Debug)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub element: Element,
    /// The class it's about.
    pub class: usize,
    /// The key it's about, if one.
    pub key: Option<String>,
    pub message: String,
    pub detail: String,
    pub fix: Option<Fix>,
}

fn severity(s: Option<crate::pack::Severity>, default: Severity) -> Severity {
    match s {
        Some(crate::pack::Severity::Error) => Severity::Error,
        Some(crate::pack::Severity::Warning) => Severity::Warning,
        Some(crate::pack::Severity::Info) => Severity::Info,
        None => default,
    }
}

/// A check that stands for this one runs now (a module's, or one of the
/// validator's own): skip this.
fn duplicated(same_as: Option<&str>) -> bool {
    same_as.is_some_and(|code| mapache_validator::is_enabled(code) && (mapache_validator::module_catalog().iter().any(|(c, _)| *c == code) || mapache_validator::BUILTIN.iter().any(|(c, _)| *c == code)))
}

/// A detail of pieces, " · " between them (each translated on its own).
fn pieces<const N: usize>(parts: [Option<String>; N]) -> String {
    parts.into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// "a, b, c" (the first few).
fn list(values: &[String]) -> String {
    let mut s = values.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if values.len() > 8 {
        s.push_str(", …");
    }
    s
}

/// Everything a pack finds on an object, with what it is.
pub fn evaluate(c: &Compiled, ds: &DataSet, p: Prim, lang: &str) -> (Classes, Vec<Finding>) {
    let classes = c.classify(ds, p);
    let mut out = Vec::new();
    let pack = c.name(lang);
    for &i in &classes.best {
        let class = &c.classes[i];
        let name = c.chain(i, lang);
        for (key, prop) in &class.props {
            if duplicated(prop.same_as.as_deref()) {
                continue;
            }
            key_findings(&pack, &name, i, key, prop, crate::compile::key_value(ds, p, key), lang, &mut out);
        }
        if class.closed {
            let known = |k: &str| class.props.keys().any(|pk| crate::compile::key_names(pk, k)) || class.conditions.iter().any(|x| x.key() == k);
            for (k, _) in ds.tags(p) {
                let k = ds.str(*k);
                if !known(k) {
                    out.push(Finding {
                        code: "onto_unknown_key",
                        severity: Severity::Info,
                        element: Element::Commission,
                        class: i,
                        key: Some(k.to_string()),
                        message: format!("{pack}: {k} isn't in its class"),
                        detail: name.clone(),
                        fix: None,
                    });
                }
            }
        }
    }
    for &i in &classes.wrong_geometry {
        let class = &c.classes[i];
        if duplicated(class.same_as.as_deref()) {
            continue;
        }
        let geometry = crate::compile::geometry_of(ds, p);
        let goes_on = class.geometries().iter().map(|g| g.label()).collect::<Vec<_>>().join(", ");
        let (name, here) = (class.name(lang), geometry.label());
        out.push(Finding {
            code: "onto_geometry",
            severity: Severity::Info,
            element: Element::ConceptualConsistency,
            class: i,
            key: None,
            message: format!("{pack}: {name} as a {here}"),
            detail: pieces([Some(c.chain(i, lang)), Some(format!("goes on: {goes_on}"))]),
            fix: None,
        });
    }
    for r in &c.rules {
        if duplicated(r.same_as.as_deref()) {
            continue;
        }
        let reason = r.reason.as_ref().and_then(|t| t.get(lang)).map(str::to_string);
        match &r.kind {
            CRuleKind::Disjoint(a, b) if classes.all.contains(a) && classes.all.contains(b) => {
                let (na, nb) = (c.classes[*a].name(lang), c.classes[*b].name(lang));
                out.push(Finding {
                    code: "onto_disjoint",
                    severity: severity(r.severity, Severity::Warning),
                    element: r.element.unwrap_or(Element::ConceptualConsistency),
                    class: *a,
                    key: None,
                    message: format!("{pack}: both {na} and {nb}"),
                    detail: pieces([Some("one excludes the other".to_string()), reason]),
                    fix: None,
                });
            }
            CRuleKind::Implies(a, tags) if classes.all.contains(a) => {
                for (k, v) in tags {
                    if ds.tag(p, k) == Some(v.as_str()) {
                        out.push(Finding {
                            code: "onto_implied",
                            severity: severity(r.severity, Severity::Info),
                            element: r.element.unwrap_or(Element::Commission),
                            class: *a,
                            key: Some(k.clone()),
                            message: format!("{pack}: {k}={v} already implied"),
                            detail: pieces([Some(c.chain(*a, lang)), reason.clone()]),
                            fix: None,
                        });
                    }
                }
            }
            CRuleKind::OlderThan(a, years) if classes.all.contains(a) => {
                let m = ds.meta(p);
                let now = mapache_core::timestamp::now();
                let age = (now - m.timestamp) as f64 / (365.25 * 86400.0);
                if m.timestamp > 0 && !m.is_new() && !m.is_modified() && age > *years {
                    let years = format!("{years}");
                    out.push(Finding {
                        code: "onto_age",
                        severity: severity(r.severity, Severity::Info),
                        element: r.element.unwrap_or(Element::TemporalValidity),
                        class: *a,
                        key: None,
                        message: format!("{pack}: not edited in {years} years"),
                        detail: pieces([Some(c.chain(*a, lang)), reason]),
                        fix: None,
                    });
                }
            }
            CRuleKind::NodesOf { class, node_class, min, ends } if classes.all.contains(class) => {
                let Prim::Way(w) = p else { continue };
                let nodes = &ds.way(w).nodes;
                let mut at: Vec<NodeIdx> = if *ends { nodes.first().into_iter().chain(nodes.last()).copied().collect() } else { nodes.clone() };
                at.sort_unstable();
                at.dedup();
                let k = at.iter().filter(|&&n| c.classify(ds, Prim::Node(n)).all.contains(node_class)).count() as u32;
                if k < *min {
                    let (name, node) = (c.classes[*class].name(lang), c.classes[*node_class].name(lang));
                    let count = if *ends { format!("{k} of {min} at its ends") } else { format!("{k} of {min} on it") };
                    out.push(graph(r, *class, format!("{pack}: {name} lacks {node}"), pieces([Some(c.chain(*class, lang)), Some(count), reason])));
                }
            }
            CRuleKind::On { class, way_class } if classes.all.contains(class) => {
                let Prim::Node(n) = p else { continue };
                if !ds.parent_ways(n).into_iter().any(|w| c.classify(ds, Prim::Way(w)).all.contains(way_class)) {
                    let (name, way) = (c.classes[*class].name(lang), c.classes[*way_class].name(lang));
                    out.push(graph(r, *class, format!("{pack}: {name} not on a {way}"), pieces([Some(c.chain(*class, lang)), reason])));
                }
            }
            CRuleKind::Connected { class, to } if classes.all.contains(class) => {
                let Prim::Way(w) = p else { continue };
                let joined = ds.way(w).nodes.iter().flat_map(|&n| ds.parent_ways(n)).filter(|&o| o != w).any(|o| {
                    let all = c.classify(ds, Prim::Way(o)).all;
                    to.iter().any(|t| all.contains(t))
                });
                if !joined {
                    let name = c.classes[*class].name(lang);
                    let others = to.iter().map(|&t| c.classes[t].name(lang)).collect::<Vec<_>>().join(" / ");
                    out.push(graph(r, *class, format!("{pack}: {name} not joined to {others}"), pieces([Some(c.chain(*class, lang)), reason])));
                }
            }
            CRuleKind::Inside { class, area_class } if classes.all.contains(class) => {
                let Some(q) = ds.point_of(p) else { continue };
                let bb = mapache_core::BBox::from_degrees(q.lat(), q.lon(), q.lat(), q.lon());
                let inside = crate::spatial::around(ds, &bb).into_iter().filter(|&a| a != p).any(|a| c.classify(ds, a).all.contains(area_class) && crate::spatial::contains(ds, a, q));
                if !inside {
                    let (name, area) = (c.classes[*class].name(lang), c.classes[*area_class].name(lang));
                    out.push(spatial(r, *class, format!("{pack}: {name} outside any {area}"), pieces([Some(c.chain(*class, lang)), reason])));
                }
            }
            CRuleKind::Near { class, of, within } if classes.all.contains(class) => {
                let Some(bb) = crate::spatial::grown(ds, p, *within) else { continue };
                let near = crate::spatial::around(ds, &bb).into_iter().filter(|&o| o != p).any(|o| c.classify(ds, o).all.contains(of) && crate::spatial::distance(ds, p, o) <= *within);
                if !near {
                    let (name, other) = (c.classes[*class].name(lang), c.classes[*of].name(lang));
                    let m = format!("{within}");
                    out.push(spatial(r, *class, format!("{pack}: {name} not within {m} m of a {other}"), pieces([Some(c.chain(*class, lang)), reason])));
                }
            }
            _ => {}
        }
    }
    (classes, out)
}

/// A spatial rule's finding.
fn spatial(r: &crate::compile::CRule, class: usize, message: String, detail: String) -> Finding {
    Finding { code: "onto_spatial", severity: severity(r.severity, Severity::Warning), element: r.element.unwrap_or(Element::TopologicalConsistency), class, key: None, message, detail, fix: None }
}

/// A graph rule's finding.
fn graph(r: &crate::compile::CRule, class: usize, message: String, detail: String) -> Finding {
    Finding { code: "onto_graph", severity: severity(r.severity, Severity::Warning), element: r.element.unwrap_or(Element::TopologicalConsistency), class, key: None, message, detail, fix: None }
}

/// What one key's constraint finds.
#[allow(clippy::too_many_arguments)]
fn key_findings(pack: &str, class_name: &str, class: usize, key: &str, prop: &Prop, value: Option<&str>, lang: &str, out: &mut Vec<Finding>) {
    let reason = prop.reason.as_ref().and_then(|t| t.get(lang)).map(str::to_string);
    let name = Some(class_name.to_string());
    let mut push = |code: &'static str, sev: Severity, element: Element, message: String, detail: String, fix: Option<Fix>| {
        out.push(Finding { code, severity: severity(prop.severity, sev), element: prop.element.unwrap_or(element), class, key: Some(key.to_string()), message, detail, fix });
    };
    let Some(value) = value else {
        match prop.need {
            Need::Required => push("onto_required", Severity::Warning, Element::Omission, format!("{pack}: {key} missing"), pieces([name, Some(format!("needs {key}")), reason]), None),
            Need::Expected => push("onto_expected", Severity::Info, Element::Omission, format!("{pack}: {key} missing"), pieces([name, Some(format!("usually has {key}")), reason]), None),
            _ => {}
        }
        return;
    };
    match prop.need {
        Need::Forbidden => {
            // Moved to the key it belongs in, when that one is free.
            let fix = prop.replaced_by.as_ref().and_then(|to| {
                let mut m = Map::new();
                m.insert(key.to_string(), Value::Null);
                m.insert(to.clone(), json!(value));
                set_tags_fix(m, format!("Move it to {to}"))
            });
            push("onto_forbidden", Severity::Warning, Element::Commission, format!("{pack}: {key} doesn't belong"), pieces([name, Some(format!("{key}={value}")), reason]), fix);
            return;
        }
        Need::Suspicious => push("onto_suspicious", Severity::Info, Element::NonQuantitativeAttribute, format!("{pack}: {key} to check"), pieces([name.clone(), Some(format!("{key}={value}")), reason.clone()]), None),
        _ => {}
    }
    if let Some(r) = prop.replace.get(value) {
        // The check named says it: the value is its to judge.
        if duplicated(r.same_as.as_deref()) {
            return;
        }
        let mut m = Map::new();
        if !r.tags.iter().any(|t| t.split_once('=').is_some_and(|(k, _)| k.trim() == key)) {
            m.insert(key.to_string(), Value::Null);
        }
        for t in &r.tags {
            if let Some((k, v)) = t.split_once('=') {
                m.insert(k.trim().to_string(), json!(v.trim()));
            }
        }
        let why = r.reason.get(lang).map(str::to_string);
        let to = r.tags.join(" + ");
        push("onto_replace", Severity::Info, Element::NonQuantitativeAttribute, format!("{pack}: {key}={value} to replace"), pieces([name, Some(format!("instead: {to}")), why]), set_tags_fix(m, format!("Use {to}")));
        return;
    }
    for (item, problem) in prop.rule.check(value) {
        let (sev, element, what, fix) = match problem {
            Problem::NotListed { close: Some(v), .. } => {
                let mut m = Map::new();
                m.insert(key.to_string(), json!(if item == value { v.clone() } else { value.replace(&item, &v) }));
                (Severity::Warning, Element::NonQuantitativeAttribute, format!("{item} is written {v}"), set_tags_fix(m, format!("Write {v}")))
            }
            Problem::NotListed { open: true, .. } => {
                let usual = list(&prop.values);
                (Severity::Info, Element::NonQuantitativeAttribute, format!("{item} isn't one of the usual ({usual})"), None)
            }
            Problem::NotListed { .. } => {
                let values = list(&prop.values);
                (Severity::Warning, Element::NonQuantitativeAttribute, format!("{item} isn't one of {values}"), None)
            }
            Problem::Type => {
                let kind = type_name(prop);
                (Severity::Warning, Element::DomainConsistency, format!("{item} isn't a {kind}"), None)
            }
            Problem::Range(n) => {
                let unit = prop.rule.unit.map(|_| prop_unit(prop)).unwrap_or_default();
                let range = match (prop.rule.min, prop.rule.max) {
                    (Some(a), Some(b)) => format!("{}–{}{}", a, b, unit),
                    (Some(a), None) => format!("≥{}{}", a, unit),
                    (None, Some(b)) => format!("≤{}{}", b, unit),
                    (None, None) => String::new(),
                };
                // The value as compared only when it reads otherwise
                // (`200 cm` is 2 m), not `60 (60)`.
                let what = if [format!("{n}"), format!("{n}{unit}")].iter().any(|x| x == item.trim()) {
                    format!("{item} is outside {range}")
                } else {
                    format!("{item} ({n}{unit}) is outside {range}")
                };
                (Severity::Warning, Element::DomainConsistency, what, None)
            }
            Problem::Pattern => (Severity::Warning, Element::DomainConsistency, format!("{item} isn't written as expected"), None),
        };
        push("onto_value", sev, element, format!("{pack}: {key} doesn't fit"), pieces([name.clone(), Some(format!("{key}: {what}")), reason.clone()]), fix);
    }
}

fn prop_unit(prop: &Prop) -> String {
    use crate::value::Unit;
    match prop.rule.unit {
        Some(Unit::Metre) => format!(" {}", "m"),
        Some(Unit::Kmh) => format!(" {}", "km/h"),
        Some(Unit::Tonne) => format!(" {}", "t"),
        Some(Unit::Degree) => "°".into(),
        Some(Unit::Ratio) | None => String::new(),
    }
}

fn type_name(prop: &Prop) -> &'static str {
    use crate::pack::ValueType as T;
    match prop.rule.kind {
        Some(T::Number) if prop.rule.unit.is_some() => "number in its unit",
        Some(T::Number) => "number",
        Some(T::Integer) => "whole number",
        Some(T::Boolean) => "yes or no",
        Some(T::Date) => "date (2024-05-17)",
        Some(T::Url) => "web address",
        Some(T::Wikidata) => "Wikidata id (Q…)",
        Some(T::Text | T::List) | None => "value of its kind",
    }
}

/// The validator check: what the enabled packs find on the objects you
/// edited (old data isn't yours to answer for; `ontology.check` looks at
/// all of it).
pub fn check(ds: &DataSet, p: Prim, out: &mut Vec<Issue>) {
    if !ds.meta(p).is_edited() {
        return;
    }
    let packs = crate::enabled();
    if packs.is_empty() {
        return;
    }
    let lang = crate::language();
    for c in packs.iter() {
        let (_, found) = evaluate(c, ds, p, &lang);
        out.extend(found.into_iter().filter(|f| !ON_REQUEST.contains(&f.code) || mapache_validator::is_enabled(f.code)).map(|f| to_issue(f, p)));
        // A node edited (a kerb moved or retagged) can break a graph rule
        // of the ways it is on.
        if let Prim::Node(n) = p
            && c.rules.iter().any(|r| matches!(r.kind, CRuleKind::NodesOf { .. } | CRuleKind::Connected { .. }))
        {
            for w in ds.parent_ways(n) {
                let (_, found) = evaluate(c, ds, Prim::Way(w), &lang);
                out.extend(found.into_iter().filter(|f| f.code == "onto_graph").map(|f| to_issue(f, Prim::Way(w))));
            }
        }
        spatial_around(c, ds, p, &lang, out);
    }
}

/// An edited object (or a node of a way, which moves the way) can make
/// a spatial rule of something around it hold or fail: a bench now
/// outside its park, a bin whose bench moved away. Objects around where
/// it is now are checked again; where it was before isn't known.
fn spatial_around(c: &Compiled, ds: &DataSet, p: Prim, lang: &str, out: &mut Vec<Issue>) {
    // Rules whose other class this object may be: (its class, distance).
    let mut reach: Vec<(usize, f64)> = Vec::new();
    for r in &c.rules {
        match r.kind {
            CRuleKind::Near { of, within, .. } => reach.push((of, within)),
            CRuleKind::Inside { area_class, .. } => reach.push((area_class, 0.0)),
            _ => {}
        }
    }
    if reach.is_empty() {
        return;
    }
    let mut moved = vec![p];
    if let Prim::Node(n) = p {
        moved.extend(ds.parent_ways(n).into_iter().map(Prim::Way));
    }
    for q in moved {
        let all = c.classify(ds, q).all;
        let Some(m) = reach.iter().filter(|(class, _)| all.contains(class)).map(|(_, d)| *d).reduce(f64::max) else { continue };
        let Some(bb) = crate::spatial::grown(ds, q, m) else { continue };
        for o in crate::spatial::around(ds, &bb) {
            if o == p || o == q {
                continue;
            }
            let (_, found) = evaluate(c, ds, o, lang);
            out.extend(found.into_iter().filter(|f| f.code == "onto_spatial").map(|f| to_issue(f, o)));
        }
    }
}

pub fn to_issue(f: Finding, p: Prim) -> Issue {
    issue(f.severity, f.code, &f.message, f.detail, vec![p], f.fix)
}

/// What packs find on these objects, edited or not, as issues: the
/// analysis module counts the whole data's, where the validator's check
/// looks only at what was edited. Checks the user left off aren't there.
pub fn issues_of(ds: &DataSet, objects: &[Prim], packs: &[std::sync::Arc<Compiled>]) -> Vec<Issue> {
    use rayon::prelude::*;
    let lang = crate::language();
    objects.par_iter().flat_map_iter(|&p| findings_of(ds, p, packs, &lang).into_iter().map(move |(_, f)| to_issue(f, p))).collect()
}

/// What each pack finds on an object (its index in `packs`), checks the
/// user left off left out.
pub fn findings_of(ds: &DataSet, p: Prim, packs: &[std::sync::Arc<Compiled>], lang: &str) -> Vec<(usize, Finding)> {
    packs
        .iter()
        .enumerate()
        .flat_map(|(i, c)| evaluate(c, ds, p, lang).1.into_iter().map(move |f| (i, f)))
        .filter(|(_, f)| !ON_REQUEST.contains(&f.code) || mapache_validator::is_enabled(f.code))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::tests::{example, B};

    fn codes(found: &[Finding]) -> Vec<&'static str> {
        let mut v: Vec<_> = found.iter().map(|f| f.code).collect();
        v.sort();
        v
    }

    #[test]
    fn keys_values_and_fixes() {
        let c = example();
        let mut b = B::new();
        // No surface (required here), a kerb (forbidden), a name (suspicious).
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("kerb", "lowered"), ("name", "Calle Mayor")]);
        let (_, found) = evaluate(&c, &b.0.ds, w, "es");
        assert_eq!(codes(&found), ["onto_forbidden", "onto_required", "onto_suspicious"]);
        let req = found.iter().find(|f| f.code == "onto_required").unwrap();
        assert_eq!(req.severity, Severity::Warning);
        assert_eq!(req.element, Element::Omission);
        assert!(req.message.contains("Ejemplo peatonal") && req.detail.starts_with("Acera ⊂ edge"), "{req:?}");
        let forb = found.iter().find(|f| f.code == "onto_forbidden").unwrap();
        assert!(forb.detail.contains("kerbs are points"), "the pack's reason");

        // A listed value but for its case: the fix writes the listed one.
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("surface", "Concrete"), ("width", "200 cm")]);
        let (_, found) = evaluate(&c, &b.0.ds, w, "en");
        assert_eq!(codes(&found), ["onto_value"]);
        assert_eq!(found[0].fix.as_ref().unwrap().params, json!({ "tags": { "surface": "concrete" } }));
        // Open list: another value is only information; width out of range.
        let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("surface", "sett"), ("width", "60")]);
        let (_, found) = evaluate(&c, &b.0.ds, w, "en");
        let sev: Vec<_> = found.iter().map(|f| (f.key.clone().unwrap(), f.severity)).collect();
        assert!(sev.contains(&("surface".into(), Severity::Info)) && sev.contains(&("width".into(), Severity::Warning)), "{sev:?}");
        // The value as compared, only when it reads otherwise.
        let mut range = |width: &str| {
            let w = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("surface", "asphalt"), ("width", width)]);
            evaluate(&c, &b.0.ds, w, "en").1.into_iter().find(|f| f.key.as_deref() == Some("width")).unwrap().detail
        };
        for (width, says) in [("60", "width: 60 is outside 0–50 m"), ("60 m", "width: 60 m is outside 0–50 m"), ("6000 cm", "width: 6000 cm (60 m) is outside 0–50 m")] {
            let got = range(width);
            assert!(got.contains(says), "{got}");
        }

        // A replacement: the old key goes unless the new tags set it.
        let w = b.way(&[("highway", "footway"), ("footway", "crossing"), ("crossing", "zebra")]);
        let (_, found) = evaluate(&c, &b.0.ds, w, "en");
        let r = found.iter().find(|f| f.code == "onto_replace").unwrap();
        assert_eq!(r.fix.as_ref().unwrap().params, json!({ "tags": { "crossing": "uncontrolled", "crossing:markings": "zebra" } }));
    }

    /// Tests that set the validator's module checks (global) take turns.
    static MODULE_CHECKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_replacement_a_module_check_covers_is_skipped() {
        let pack = r#"{"format":"mapache-ontology/1","id":"z","name":"Z","classes":[{"id":"crossing","match":["highway=footway","footway=crossing"],"properties":{"crossing":{"replace":{
          "zebra":{"tags":["crossing=uncontrolled"],"same_as":"sw_test_zebra"},
          "island":{"tags":["crossing:island=yes"]}}}}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        let zebra = b.way(&[("highway", "footway"), ("footway", "crossing"), ("crossing", "zebra")]);
        let island = b.way(&[("highway", "footway"), ("footway", "crossing"), ("crossing", "island")]);
        let replaced = |b: &B, q| evaluate(&c, &b.0.ds, q, "en").1.iter().filter(|f| f.code == "onto_replace").count();
        assert_eq!((replaced(&b, zebra), replaced(&b, island)), (1, 1), "no such check: the pack's");
        let _turn = MODULE_CHECKS.lock().unwrap_or_else(|e| e.into_inner());
        mapache_validator::set_checks(vec![], vec![("sw_test_zebra", "test")]);
        assert_eq!((replaced(&b, zebra), replaced(&b, island)), (0, 1), "the module's check says it; the other value is still the pack's");
        mapache_validator::set_checks(vec![], vec![]);
    }

    #[test]
    fn spatial_rules() {
        let pack = r#"{"format":"mapache-ontology/1","id":"s","name":"S","classes":[
          {"id":"bench","geometry":["point"],"match":["amenity=bench"]},
          {"id":"park","geometry":["area"],"match":["leisure=park"]},
          {"id":"bin","geometry":["point"],"match":["amenity=waste_basket"]}],
          "rules":[{"inside":{"class":"bench","area_class":"park"}},{"near":{"class":"bin","of":"bench","within":15}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        let at = |b: &mut B, lat: f64, lon: f64, tags: &[(&str, &str)]| b.node_at(lat, lon, tags);
        let ring: Vec<_> = [(40.0, -3.0), (40.0, -2.999), (40.001, -2.999), (40.001, -3.0)].iter().map(|&(la, lo)| at(&mut b, la, lo, &[])).collect();
        let mut nodes = ring.clone();
        nodes.push(ring[0]);
        b.way_of(&nodes, &[("leisure", "park")]);
        let in_park = at(&mut b, 40.0005, -2.9995, &[("amenity", "bench")]);
        let outside = at(&mut b, 40.01, -2.9995, &[("amenity", "bench")]);
        let near = at(&mut b, 40.0005 + 0.0001, -2.9995, &[("amenity", "waste_basket")]);
        let far = at(&mut b, 40.0005 + 0.001, -2.9995, &[("amenity", "waste_basket")]);
        b.0.ds.finish_load();
        let codes = |q| evaluate(&c, &b.0.ds, Prim::Node(q), "en").1.into_iter().filter(|f| f.code == "onto_spatial").map(|f| f.message).collect::<Vec<_>>();
        assert!(codes(in_park).is_empty());
        assert_eq!(codes(outside), ["S: bench outside any park"]);
        assert!(codes(near).is_empty(), "11 m from a bench");
        assert_eq!(codes(far), ["S: bin not within 15 m of a bench"]);
    }

    /// Editing a park reports a bench around it that isn't inside it
    /// (the bench itself wasn't edited).
    #[test]
    fn spatial_rules_around_an_edit() {
        let pack = r#"{"format":"mapache-ontology/1","id":"s","name":"S","classes":[
          {"id":"bench","geometry":["point"],"match":["amenity=bench"]},
          {"id":"park","geometry":["area"],"match":["leisure=park"]}],
          "rules":[{"inside":{"class":"bench","area_class":"park"}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        // A triangle: its box's top-left corner is outside it.
        let ring: Vec<_> = [(40.0, -3.0), (40.0, -2.999), (40.001, -2.999)].iter().map(|&(la, lo)| b.node_at(la, lo, &[])).collect();
        let mut nodes = ring.clone();
        nodes.push(ring[0]);
        let park = b.way_of(&nodes, &[("leisure", "park")]);
        let inside = b.node_at(40.0002, -2.9992, &[("amenity", "bench")]);
        let outside = b.node_at(40.0008, -2.9998, &[("amenity", "bench")]);
        b.0.ds.finish_load();
        let mut out = Vec::new();
        spatial_around(&c, &b.0.ds, park, "en", &mut out);
        let ids: Vec<_> = out.iter().map(|i| i.prims[0]).collect();
        assert_eq!(ids, [Prim::Node(outside)], "{out:?}");
        assert!(!ids.contains(&Prim::Node(inside)));
        // Moving one of the park's nodes counts as editing the park.
        let mut out = Vec::new();
        spatial_around(&c, &b.0.ds, Prim::Node(ring[1]), "en", &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn graph_rules() {
        let pack = r#"{"format":"mapache-ontology/1","id":"g","name":"G","classes":[
          {"id":"path","abstract":true,"geometry":["line"]},
          {"id":"sidewalk","parent":"path","match":["highway=footway","footway=sidewalk"]},
          {"id":"crossing","parent":"path","match":["highway=footway","footway=crossing"]},
          {"id":"kerb","geometry":["vertex","point"],"match":["barrier=kerb"]}],
          "rules":[
            {"nodes_of":{"class":"crossing","node_class":"kerb","min":2,"at":"ends"},"same_as":"sw_test_kerbs","reason":"each end has its kerb"},
            {"on":{"class":"kerb","way_class":"crossing"}},
            {"connected":{"class":"sidewalk","to":["path"]}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        let k1 = b.node(&[("barrier", "kerb")]);
        let mid = b.node(&[]);
        let end = b.node(&[]);
        let crossing = b.way_of(&[k1, mid, end], &[("highway", "footway"), ("footway", "crossing")]);
        let sidewalk = b.way_of(&[end, b.0.ds.node_indices().last().unwrap()], &[("highway", "footway"), ("footway", "sidewalk")]);
        let loose = b.way(&[("highway", "footway"), ("footway", "sidewalk")]);
        let stray = b.node(&[("barrier", "kerb")]);
        b.0.ds.finish_load();
        let graph = |q: Prim| -> Vec<String> { evaluate(&c, &b.0.ds, q, "en").1.into_iter().filter(|f| f.code == "onto_graph").map(|f| format!("{} | {}", f.message, f.detail)).collect() };
        assert_eq!(graph(crossing), ["G: crossing lacks kerb | crossing ⊂ path · 1 of 2 at its ends · each end has its kerb"]);
        assert!(graph(Prim::Node(k1)).is_empty(), "on the crossing");
        assert_eq!(graph(Prim::Node(stray)), ["G: kerb not on a crossing | kerb"]);
        assert!(graph(sidewalk).is_empty(), "joined to the crossing (a path)");
        assert_eq!(graph(loose), ["G: sidewalk not joined to path | sidewalk ⊂ path"]);
        // A module check that says the same: this rule is skipped.
        let _turn = MODULE_CHECKS.lock().unwrap_or_else(|e| e.into_inner());
        mapache_validator::set_checks(vec![], vec![("sw_test_kerbs", "test")]);
        assert!(graph(crossing).is_empty());
        mapache_validator::set_checks(vec![], vec![]);
    }

    #[test]
    fn alternatives_and_prefixes() {
        let pack = r#"{"format":"mapache-ontology/1","id":"k","name":"K","classes":[
          {"id":"house","match":["addr:housenumber"],"closed":true,"properties":{
            "addr:street|addr:place":{"need":"required"},
            "sidewalk:*":{"need":"expected","values":["yes","no","separate"]}}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        let codes = |b: &B, q| { let mut v: Vec<_> = evaluate(&c, &b.0.ds, Prim::Node(q), "en").1.into_iter().map(|f| format!("{}:{}", f.code, f.key.unwrap_or_default())).collect(); v.sort(); v };
        let bare = b.node(&[("addr:housenumber", "3")]);
        assert_eq!(codes(&b, bare), ["onto_expected:sidewalk:*", "onto_required:addr:street|addr:place"]);
        let placed = b.node(&[("addr:housenumber", "3"), ("addr:place", "La Granja"), ("sidewalk:left", "no")]);
        assert!(codes(&b, placed).is_empty(), "an alternative and a key under the prefix count; the closed class knows them");
        let odd = b.node(&[("addr:housenumber", "3"), ("addr:street", "Mayor"), ("sidewalk:right", "maybe")]);
        assert_eq!(codes(&b, odd), ["onto_value:sidewalk:*"]);
        let mut ds = DataSet::new();
        let t = ds.make_tags([("sidewalk", "both")]);
        let n = Prim::Node(ds.load_node(mapache_core::Meta { id: 1, ..Default::default() }, t, mapache_core::LatLon::from_degrees(0.0, 0.0)));
        assert_eq!(crate::compile::key_value(&ds, n, "sidewalk|sidewalk:*"), Some("both"));
        assert!(crate::compile::key_names("sidewalk|sidewalk:*", "sidewalk:left") && !crate::compile::key_names("sidewalk|sidewalk:*", "sidewalks"));
    }

    #[test]
    fn rules() {
        let pack = r#"{"format":"mapache-ontology/1","id":"r","name":"R","classes":[
          {"id":"bench","match":["amenity=bench"],"properties":{"seats":{"type":"integer"},"material":{"need":"forbidden","replaced_by":"bench:material"}}},
          {"id":"seat","match":["leisure=picnic_table"]}],
          "rules":[{"disjoint":["bench","seat"],"reason":"one or the other"},{"implies":{"class":"bench","tags":["leisure=no"]}}]}"#;
        let c = crate::Compiled::new(crate::Pack::parse(pack).unwrap());
        let mut b = B::new();
        let n = b.node(&[("amenity", "bench"), ("leisure", "picnic_table"), ("seats", "3.5"), ("material", "wood")]);
        let (_, found) = evaluate(&c, &b.0.ds, Prim::Node(n), "en");
        assert_eq!(codes(&found), ["onto_disjoint", "onto_forbidden", "onto_value"]);
        assert!(found.iter().any(|f| f.code == "onto_disjoint" && f.detail.contains("one or the other")));
        let moved = found.iter().find(|f| f.code == "onto_forbidden").unwrap().fix.clone().unwrap();
        assert_eq!(moved.params, json!({ "tags": { "material": null, "bench:material": "wood" } }));
        let n = b.node(&[("amenity", "bench"), ("leisure", "no")]);
        assert_eq!(codes(&evaluate(&c, &b.0.ds, Prim::Node(n), "en").1), ["onto_implied"]);
    }
}
