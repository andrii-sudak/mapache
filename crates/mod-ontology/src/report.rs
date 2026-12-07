use std::collections::BTreeMap;
use std::sync::Arc;

use mapache_core::{DataSet, Prim};
use mapache_validator::Severity;
use rayon::prelude::*;

use crate::checks::{evaluate, Finding};
use crate::compile::Compiled;
use crate::pack::Element;

#[derive(Clone, Debug)]
pub struct ClassRow {
    pub pack: String,
    pub pack_name: String,
    pub class: String,
    pub label: String,
    pub objects: Vec<Prim>,
    pub unfit: Vec<Prim>,
    pub keys: Vec<(String, Vec<Prim>)>,
}

#[derive(Clone, Debug)]
pub struct ElementRow {
    pub element: Element,
    pub findings: usize,
    pub objects: Vec<Prim>,
}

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
    pub objects: usize,
    pub classes: Vec<ClassRow>,
    pub elements: Vec<ElementRow>,
    pub findings: Vec<(String, Prim, Finding)>,
    pub ratings: Vec<RatingRow>,
}

pub fn tagged(ds: &DataSet, prims: impl Iterator<Item = Prim>) -> Vec<Prim> {
    prims.filter(|&p| ds.is_live(p) && !ds.tags(p).is_empty()).collect()
}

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
                if found.iter().any(|f| f.severity != Severity::Info && f.class == Some(i)) {
                    per[i].1.push(q);
                }
            }
            for f in found {
                if let (Some(k), Some(i)) = (&f.key, f.class) {
                    let v = per[i].2.entry(k.clone()).or_default();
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
    use mapache_packs::testkit::{example, B};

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
