//! The conformance report: how much of some data fits the packs, per
//! class (objects, how many fit, the keys at fault) and per ISO 19157
//! element, with the objects behind each number so they can be selected.

use std::collections::BTreeMap;
use std::sync::Arc;

use mapache_core::{DataSet, Prim};
use mapache_validator::Severity;
use rayon::prelude::*;

use crate::checks::{evaluate, Finding};
use crate::compile::Compiled;
use crate::pack::Element;

/// One class of a pack: its objects (as the most specific class), those
/// with something above information about it, and per key the objects
/// at fault.
#[derive(Clone, Debug)]
pub struct ClassRow {
    pub pack: String,
    pub pack_name: String,
    pub class: String,
    /// The class with its parents ("Sidewalk ⊂ Path").
    pub label: String,
    pub objects: Vec<Prim>,
    /// Those that don't fit: a warning or an error about the class.
    pub unfit: Vec<Prim>,
    /// Most objects first.
    pub keys: Vec<(String, Vec<Prim>)>,
}

#[derive(Clone, Debug)]
pub struct ElementRow {
    pub element: Element,
    pub findings: usize,
    pub objects: Vec<Prim>,
}

/// How a profile of a pack rates the objects: per level the objects at
/// it (level 0: rules matched, none said more), and those that can't be
/// passed.
#[derive(Clone, Debug)]
pub struct RatingRow {
    pub pack: String,
    pub pack_name: String,
    pub profile: String,
    pub label: String,
    pub levels: Vec<(u8, Vec<Prim>)>,
    pub impassable: Vec<Prim>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Objects looked at.
    pub objects: usize,
    pub classes: Vec<ClassRow>,
    pub elements: Vec<ElementRow>,
    /// Every finding: the pack's id, the object, what.
    pub findings: Vec<(String, Prim, Finding)>,
    pub ratings: Vec<RatingRow>,
}

/// The objects worth looking at: tagged and live.
pub fn tagged(ds: &DataSet, prims: impl Iterator<Item = Prim>) -> Vec<Prim> {
    prims.filter(|&p| ds.is_live(p) && !ds.tags(p).is_empty()).collect()
}

/// A class's objects, those that don't fit, and per key the objects at
/// fault.
type PerClass = (Vec<Prim>, Vec<Prim>, BTreeMap<String, Vec<Prim>>);

pub fn report(ds: &DataSet, objects: &[Prim], packs: &[Arc<Compiled>], lang: &str) -> Report {
    let mut out = Report { objects: objects.len(), ..Default::default() };
    let mut elements: BTreeMap<Element, (usize, Vec<Prim>)> = BTreeMap::new();
    for c in packs {
        let results: Vec<(Prim, Vec<usize>, Vec<Finding>)> = objects
            .par_iter()
            .filter_map(|&q| {
                let (cl, found) = evaluate(c, ds, q, lang);
                (!cl.best.is_empty() || !found.is_empty()).then_some((q, cl.best, found))
            })
            .collect();
        let mut per: Vec<PerClass> = vec![(Vec::new(), Vec::new(), BTreeMap::new()); c.classes.len()];
        for (q, best, found) in results {
            for &i in &best {
                per[i].0.push(q);
                if found.iter().any(|f| f.severity != Severity::Info && f.class == i) {
                    per[i].1.push(q);
                }
            }
            for f in found {
                if let Some(k) = &f.key {
                    let v = per[f.class].2.entry(k.clone()).or_default();
                    if v.last() != Some(&q) {
                        v.push(q);
                    }
                }
                let e = elements.entry(f.element).or_default();
                e.0 += 1;
                if e.1.last() != Some(&q) {
                    e.1.push(q);
                }
                out.findings.push((c.id().to_string(), q, f));
            }
        }
        if let Some(a) = &c.assessment {
            let rated: Vec<(Prim, Vec<crate::assess::Rating>)> = objects.par_iter().map(|&q| (q, crate::assess::rate(c, ds, q, lang))).filter(|(_, r)| !r.is_empty()).collect();
            for (i, prof) in a.profiles.iter().enumerate() {
                let mut levels: BTreeMap<u8, Vec<Prim>> = BTreeMap::new();
                let mut impassable = Vec::new();
                for (q, rs) in &rated {
                    let r = &rs[i];
                    levels.entry(r.level).or_default().push(*q);
                    if r.impassable {
                        impassable.push(*q);
                    }
                }
                out.ratings.push(RatingRow { pack: c.id().to_string(), pack_name: c.name(lang), profile: prof.id.clone(), label: prof.label.get(lang).unwrap_or(&prof.id).to_string(), levels: levels.into_iter().collect(), impassable });
            }
        }
        for (i, (objs, unfit, keys)) in per.into_iter().enumerate() {
            if objs.is_empty() {
                continue;
            }
            let mut keys: Vec<(String, Vec<Prim>)> = keys.into_iter().collect();
            keys.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
            out.classes.push(ClassRow { pack: c.id().to_string(), pack_name: c.name(lang), class: c.classes[i].id.clone(), label: c.chain(i, lang), objects: objs, unfit, keys });
        }
    }
    out.elements = elements
        .into_iter()
        .map(|(element, (findings, mut objects))| {
            objects.sort_unstable();
            objects.dedup();
            ElementRow { element, findings, objects }
        })
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::tests::{example, B};

    #[test]
    fn counts_per_class_key_and_element() {
        let c = Arc::new(example());
        let mut b = B::new();
        let ok = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("surface", "asphalt")]);
        let bare = b.way(&[("highway", "footway"), ("footway", "sidewalk")]);
        let kerb = b.way(&[("highway", "footway"), ("footway", "sidewalk"), ("kerb", "raised")]);
        let other = b.way(&[("highway", "residential")]);
        let r = report(&b.0.ds, &[ok, bare, kerb, other], &[c], "en");
        assert_eq!(r.objects, 4);
        let row = r.classes.iter().find(|x| x.class == "sidewalk").unwrap();
        assert_eq!(row.objects.len(), 3);
        assert_eq!(row.unfit, vec![bare, kerb]);
        assert_eq!(row.keys[0], ("surface".to_string(), vec![bare, kerb]));
        let omission = r.elements.iter().find(|e| e.element == Element::Omission).unwrap();
        assert_eq!(omission.objects, vec![bare, kerb]);
    }
}
