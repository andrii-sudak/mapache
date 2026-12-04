//! A pack that extends another: resolved over its base (and the base's
//! own base, if any) into one pack, compiled as any other. New classes
//! are added; a class with a base class's id refines it (its keys merged
//! over the base's, as a child's over its parent's) and can't change
//! which objects belong to it; rules and assessment rules with a base
//! rule's id replace it, or drop it with `off`.

use std::collections::BTreeMap;

use crate::pack::{Assessments, Class, Pack, PropertyRef, FORMAT};

/// A pack as it runs: itself over its bases, and the ids of those bases
/// (nearest first).
#[derive(Clone, Debug)]
pub struct Resolved {
    pub pack: Pack,
    pub bases: Vec<String>,
}

/// An IRI without its closing `#` or `/`, to compare.
fn bare(iri: &str) -> &str {
    iri.trim_end_matches(['#', '/'])
}

/// The installed pack `pack` builds on, if it says so: `extends` by id or
/// ontology IRI, else the first of its `owl:imports` that is an installed
/// pack's IRI. Err when `extends` names nothing installed.
pub fn base_of<'a>(pack: &Pack, installed: &'a [Pack]) -> Result<Option<&'a Pack>, String> {
    let by_iri = |i: &str| installed.iter().find(|p| !p.iri.is_empty() && bare(&p.iri) == bare(i));
    if let Some(e) = &pack.extends {
        return installed.iter().find(|p| &p.id == e).or_else(|| by_iri(e)).map(Some).ok_or_else(|| format!("it extends {e}, which isn't installed"));
    }
    Ok(pack.imports.iter().find_map(|i| by_iri(i)))
}

/// `pack` over its bases, checked as a whole. A pack that extends nothing
/// comes back as it is.
pub fn resolve(pack: &Pack, installed: &[Pack]) -> Result<Resolved, String> {
    let mut bases: Vec<String> = Vec::new();
    let mut chain: Vec<&Pack> = vec![pack];
    while let Some(b) = base_of(chain[chain.len() - 1], installed)? {
        if b.id == pack.id || bases.contains(&b.id) {
            return Err(format!("its bases loop ({} again)", b.id));
        }
        bases.push(b.id.clone());
        chain.push(b);
    }
    if bases.is_empty() {
        return Ok(Resolved { pack: pack.clone(), bases });
    }
    // From the farthest base up.
    let mut out = chain[chain.len() - 1].clone();
    for ext in chain.iter().rev().skip(1) {
        out = merge(&out, ext)?;
    }
    out.validate()?;
    Ok(Resolved { pack: out, bases })
}

/// `ext` over `base` (already resolved).
fn merge(base: &Pack, ext: &Pack) -> Result<Pack, String> {
    let mut errs: Vec<String> = Vec::new();
    let mut out = base.clone();
    out.format = FORMAT.to_string();
    out.id = ext.id.clone();
    out.name = ext.name.clone();
    out.version = ext.version.clone();
    out.licence = ext.licence.clone();
    out.iri = ext.iri.clone();
    out.extends = None;
    out.imports = Vec::new();
    if !ext.description.is_empty() {
        out.description = ext.description.clone();
    }
    out.attribution = [ext.attribution.as_str(), base.attribution.as_str()].into_iter().filter(|a| !a.is_empty()).collect::<Vec<_>>().join("; ");
    out.source = ext.source.clone();
    out.homepage = ext.homepage.clone();
    out.other.extend(ext.other.clone());

    // Shared properties, then classes (which may name them).
    for (id, c) in &ext.properties {
        let merged = out.properties.get(id).map_or_else(|| c.clone(), |b| b.merged(c));
        out.properties.insert(id.clone(), merged);
    }
    for c in &ext.classes {
        match out.classes.iter().position(|b| b.id == c.id) {
            Some(i) => {
                let shared = out.properties.clone();
                refine(&mut out.classes[i], c, &shared, &mut errs);
            }
            None => {
                if c.conditions.is_empty() && c.parent.is_none() && !c.is_abstract {
                    errs.push(format!("class {}: not in {}, and no match or parent of its own", c.id, base.id));
                }
                out.classes.push(c.clone());
            }
        }
    }

    for r in &ext.rules {
        let at = r.id.as_ref().and_then(|id| out.rules.iter().position(|b| b.id.as_ref() == Some(id)));
        match (at, r.off) {
            (Some(i), true) => {
                out.rules.remove(i);
            }
            (None, true) => errs.push(format!("rule {}: {} has no rule with that id to drop", r.id.as_deref().unwrap_or_default(), base.id)),
            (Some(i), false) => out.rules[i] = r.clone(),
            (None, false) => out.rules.push(r.clone()),
        }
    }

    match (&mut out.assessments, &ext.assessments) {
        (_, None) => {}
        (None, Some(a)) => {
            if let Some(r) = a.rules.iter().find(|r| r.off) {
                errs.push(format!("assessment rule {}: {} has no assessments", r.id, base.id));
            }
            let mut a = a.clone();
            a.rules.retain(|r| !r.off);
            out.assessments = Some(a);
        }
        (Some(b), Some(a)) => assessments(b, a, &base.id, &mut errs),
    }
    if errs.is_empty() { Ok(out) } else { Err(errs.join("; ")) }
}

/// A base class refined by the extension's class of the same id.
fn refine(b: &mut Class, c: &Class, shared: &BTreeMap<String, crate::pack::Constraint>, errs: &mut Vec<String>) {
    let changed = (!c.conditions.is_empty() && c.conditions != b.conditions) || (!c.geometry.is_empty() && c.geometry != b.geometry) || (c.parent.is_some() && c.parent != b.parent) || (c.is_abstract && !b.is_abstract);
    if changed {
        errs.push(format!("class {}: refining a base class can't change its match, geometry, parent or abstract; define a child class instead", c.id));
        return;
    }
    if !c.label.is_empty() {
        b.label = c.label.clone();
    }
    if !c.description.is_empty() {
        b.description = c.description.clone();
    }
    b.closed |= c.closed;
    if c.same_as.is_some() {
        b.same_as = c.same_as.clone();
    }
    for (k, p) in &c.properties {
        let merged = match (b.properties.get(k), p) {
            (_, PropertyRef::Shared(_)) | (None, _) => p.clone(),
            (Some(PropertyRef::Own(base)), PropertyRef::Own(own)) => PropertyRef::Own(base.merged(own)),
            (Some(PropertyRef::Shared(id)), PropertyRef::Own(own)) => PropertyRef::Own(shared.get(id).map_or_else(|| own.clone(), |base| base.merged(own))),
        };
        b.properties.insert(k.clone(), merged);
    }
}

/// The extension's assessments over the base's: levels, profiles and
/// categories added or replaced by id, rules replaced, dropped or added.
fn assessments(b: &mut Assessments, a: &Assessments, base: &str, errs: &mut Vec<String>) {
    for l in &a.levels {
        match b.levels.iter_mut().find(|x| x.level == l.level) {
            Some(x) => *x = l.clone(),
            None => b.levels.push(l.clone()),
        }
    }
    b.levels.sort_by_key(|l| l.level);
    for p in &a.profiles {
        match b.profiles.iter_mut().find(|x| x.id == p.id) {
            Some(x) => *x = p.clone(),
            None => b.profiles.push(p.clone()),
        }
    }
    for c in &a.categories {
        match b.categories.iter_mut().find(|x| x.id == c.id) {
            Some(x) => *x = c.clone(),
            None => b.categories.push(c.clone()),
        }
    }
    for r in &a.rules {
        match (b.rules.iter().position(|x| x.id == r.id), r.off) {
            (Some(i), true) => {
                b.rules.remove(i);
            }
            (None, true) => errs.push(format!("assessment rule {}: {base} has no rule with that id to drop", r.id)),
            (Some(i), false) => b.rules[i] = r.clone(),
            (None, false) => b.rules.push(r.clone()),
        }
    }
}

/// The installed packs as they run with `on` turned on: each resolved
/// over its bases, a base left out while an extension of it runs (it runs
/// inside it: on its own, its findings would show twice), and why a pack
/// can't be resolved.
#[derive(Debug, Default)]
pub struct Running {
    pub packs: Vec<Pack>,
    /// A base's id → the extension it runs inside.
    pub inside: BTreeMap<String, String>,
    /// A pack's id → why it isn't run.
    pub problems: BTreeMap<String, String>,
    /// A pack's id → its base's id.
    pub extends: BTreeMap<String, String>,
}

pub fn running(installed: &[Pack], on: &[String]) -> Running {
    let mut out = Running::default();
    let mut resolved: BTreeMap<String, Pack> = BTreeMap::new();
    for p in installed {
        if let Ok(Some(b)) = base_of(p, installed) {
            out.extends.insert(p.id.clone(), b.id.clone());
        }
        if p.extends.is_none() && p.imports.is_empty() {
            continue;
        }
        match resolve(p, installed) {
            Ok(r) => {
                if on.contains(&p.id) {
                    for b in &r.bases {
                        out.inside.entry(b.clone()).or_insert_with(|| p.id.clone());
                    }
                }
                resolved.insert(p.id.clone(), r.pack);
            }
            Err(e) => {
                out.problems.insert(p.id.clone(), e);
            }
        }
    }
    out.packs = installed
        .iter()
        .filter(|p| on.contains(&p.id) && !out.inside.contains_key(&p.id) && !out.problems.contains_key(&p.id))
        .map(|p| resolved.remove(&p.id).unwrap_or_else(|| p.clone()))
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::Need;

    const BASE: &str = r#"{
      "format": "mapache-ontology/1", "id": "base", "name": "Base", "version": "2", "licence": "CC0-1.0",
      "attribution": "Base people", "iri": "https://example.org/base#",
      "classes": [
        { "id": "path", "abstract": true, "geometry": ["line"], "properties": { "surface": { "need": "expected" } } },
        { "id": "sidewalk", "parent": "path", "match": ["highway=footway", "footway=sidewalk"],
          "properties": { "width": { "need": "expected", "type": "number", "unit": "m" }, "lit": "lit" } },
        { "id": "kerb", "match": ["barrier=kerb"], "geometry": ["vertex"] }
      ],
      "properties": { "lit": { "need": "optional", "values": ["yes", "no"] } },
      "rules": [
        { "id": "old", "older_than": { "class": "sidewalk", "years": 5 } },
        { "disjoint": ["sidewalk", "kerb"] }
      ]
    }"#;

    fn base() -> Pack {
        Pack::parse(BASE).unwrap()
    }

    fn ext(body: &str) -> Pack {
        Pack::parse(&format!(r#"{{"format":"mapache-ontology/1","id":"mine","name":"Mine","version":"1","licence":"CC0-1.0","attribution":"Me",{body}}}"#)).unwrap()
    }

    fn own(p: &Pack, class: &str, key: &str) -> crate::pack::Constraint {
        match &p.classes.iter().find(|c| c.id == class).unwrap().properties[key] {
            PropertyRef::Own(c) => c.clone(),
            PropertyRef::Shared(s) => panic!("{key} still shared ({s})"),
        }
    }

    #[test]
    fn an_extension_adds_classes_and_refines_the_bases() {
        let e = ext(r#""extends":"base","classes":[
            {"id":"bench","match":["amenity=bench"],"properties":{"backrest":{"need":"expected"}}},
            {"id":"lowered","parent":"kerb","match":["kerb=lowered"]},
            {"id":"sidewalk","label":"My sidewalk","properties":{"width":{"need":"required","min":1.2},"lit":{"need":"required"},"smoothness":{"need":"expected"}}}],
          "rules":[{"near":{"class":"bench","of":"sidewalk","within":10}}]"#);
        let r = resolve(&e, &[base(), e.clone()]).unwrap();
        assert_eq!(r.bases, ["base"]);
        let p = r.pack;
        assert_eq!((p.id.as_str(), p.version.as_str(), p.attribution.as_str()), ("mine", "1", "Me; Base people"));
        assert!(p.extends.is_none());
        assert_eq!(p.classes.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["path", "sidewalk", "kerb", "bench", "lowered"], "the base's first, then the new ones");
        let s = p.classes.iter().find(|c| c.id == "sidewalk").unwrap();
        assert_eq!(s.label.get("en"), Some("My sidewalk"));
        assert_eq!(s.conditions, ["highway=footway", "footway=sidewalk"], "its match stays");
        let w = own(&p, "sidewalk", "width");
        assert_eq!((w.need, w.min, w.unit.as_deref()), (Some(Need::Required), Some(1.2), Some("m")), "tightened, the base's unit kept");
        let lit = own(&p, "sidewalk", "lit");
        assert_eq!((lit.need, lit.values.as_ref().map(Vec::len)), (Some(Need::Required), Some(2)), "over the shared property");
        assert!(s.properties.contains_key("smoothness"));
        assert_eq!(p.rules.len(), 3);
        // It compiles and classifies as one pack.
        let c = crate::Compiled::new(p);
        let lowered = c.classes.iter().position(|k| k.id == "lowered").unwrap();
        assert_eq!(c.chain(lowered, "en"), "lowered ⊂ kerb");
    }

    #[test]
    fn a_requirement_loosened_and_a_rule_replaced_or_dropped() {
        let e = ext(r#""extends":"base","classes":[{"id":"sidewalk","properties":{"width":{"need":"optional"}}}],
          "rules":[{"id":"old","older_than":{"class":"sidewalk","years":10}}]"#);
        let p = resolve(&e, &[base()]).unwrap().pack;
        assert_eq!(own(&p, "sidewalk", "width").need, Some(Need::Optional));
        assert_eq!(p.rules.iter().find(|r| r.id.as_deref() == Some("old")).unwrap().older_than.as_ref().unwrap().years, 10.0);
        let e = ext(r#""extends":"base","rules":[{"id":"old","off":true}]"#);
        let p = resolve(&e, &[base()]).unwrap().pack;
        assert!(p.rules.iter().all(|r| r.id.as_deref() != Some("old")) && p.rules.len() == 1);
    }

    #[test]
    fn what_an_extension_cant_do() {
        let fails = |body: &str, want: &str| {
            let e = ext(body);
            let err = resolve(&e, &[base()]).unwrap_err();
            assert!(err.contains(want), "{want} not in: {err}");
        };
        fails(r#""extends":"base","classes":[{"id":"sidewalk","match":["highway=path"]}]"#, "define a child class instead");
        fails(r#""extends":"base","classes":[{"id":"sidewalk","geometry":["area"]}]"#, "define a child class instead");
        fails(r#""extends":"base","classes":[{"id":"sidwalk","properties":{"width":{"need":"required"}}}]"#, "not in base, and no match or parent");
        fails(r#""extends":"base","rules":[{"id":"gone","off":true}]"#, "no rule with that id");
        fails(r#""extends":"base","classes":[{"id":"x","parent":"nowhere"}]"#, "no parent class nowhere");
        fails(r#""extends":"elsewhere""#, "isn't installed");
        // The same match is no change.
        let e = ext(r#""extends":"base","classes":[{"id":"kerb","match":["barrier=kerb"],"properties":{"kerb":{"need":"expected"}}}]"#);
        assert!(resolve(&e, &[base()]).is_ok());
        // Without extends, what the base has is unknown.
        assert!(Pack::parse(r#"{"format":"mapache-ontology/1","id":"m","name":"M","classes":[{"id":"x","parent":"kerb"}]}"#).is_err());
        assert!(Pack::parse(r#"{"format":"mapache-ontology/1","id":"m","name":"M","rules":[{"off":true}]}"#).unwrap_err().contains("off needs the id"));
    }

    #[test]
    fn bases_chain_by_id_or_iri_and_cant_loop() {
        let mid = ext(r#""extends":"https://example.org/base","classes":[{"id":"bench","match":["amenity=bench"]}]"#);
        let mut top = ext(r#""extends":"mine","classes":[{"id":"bench","properties":{"backrest":{"need":"required"}}}]"#);
        top.id = "top".into();
        let all = [base(), mid.clone(), top.clone()];
        let r = resolve(&top, &all).unwrap();
        assert_eq!(r.bases, ["mine", "base"], "by id, then by the base's IRI");
        assert!(r.pack.classes.iter().any(|c| c.id == "sidewalk") && own(&r.pack, "bench", "backrest").need == Some(Need::Required));
        // owl:imports alone: the imported ontology that is installed.
        let mut imp = ext(r#""classes":[{"id":"bench","match":["amenity=bench"]}]"#);
        imp.imports = vec!["http://www.w3.org/ns/shacl#".into(), "https://example.org/base".into()];
        assert_eq!(resolve(&imp, &all).unwrap().bases, ["base"]);
        imp.imports.truncate(1);
        assert!(resolve(&imp, &all).unwrap().bases.is_empty(), "imports of nothing installed: a pack of its own");
        // A loop.
        let mut b = base();
        b.extends = Some("mine".into());
        assert!(resolve(&mid, &[b, mid.clone()]).unwrap_err().contains("loop"));
    }

    #[test]
    fn a_base_runs_inside_its_extension_not_beside_it() {
        let e = ext(r#""extends":"base","classes":[{"id":"bench","match":["amenity=bench"]}]"#);
        let installed = [base(), e.clone()];
        let on = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let r = running(&installed, &on(&["base", "mine"]));
        assert_eq!(r.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["mine"]);
        assert_eq!(r.inside.get("base").map(String::as_str), Some("mine"));
        assert_eq!(r.extends.get("mine").map(String::as_str), Some("base"));
        assert!(r.packs[0].classes.iter().any(|c| c.id == "sidewalk"), "the base's classes inside");
        // The extension off: the base runs on its own.
        let r = running(&installed, &on(&["base"]));
        assert_eq!(r.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["base"]);
        // A base gone: the extension doesn't run, and says why.
        let r = running(&[e], &on(&["mine"]));
        assert!(r.packs.is_empty());
        assert!(r.problems["mine"].contains("isn't installed"));
    }

    #[test]
    fn assessments_extend_by_id() {
        let mut b = base();
        b.assessments = Some(serde_json::from_str(r#"{"profiles":[{"id":"walker","label":"Walker"}],
          "rules":[{"id":"steep","when":["incline>10%"],"effects":{"walker":{"level":2}}},{"id":"dark","when":["lit=no"],"effects":{"walker":{"level":1}}}]}"#).unwrap());
        let e = ext(r#""extends":"base","assessments":{"profiles":[{"id":"wheelchair","label":"Wheelchair"}],
          "rules":[{"id":"steep","when":["incline>6%"],"effects":{"walker":{"level":2},"wheelchair":{"level":3}}},{"id":"dark","off":true}]}"#);
        let a = resolve(&e, &[b]).unwrap().pack.assessments.unwrap();
        assert_eq!(a.profiles.len(), 2);
        assert_eq!(a.rules.len(), 1);
        assert_eq!(a.rules[0].conditions, ["incline>6%"]);
    }
}
