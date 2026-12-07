use std::sync::Arc;

use mapache_core::{DataSet, Prim};
use mapache_mod_ontology::pack::Need;
use mapache_mod_ontology::report::Report;
use mapache_mod_ontology::Compiled;
use mapache_validator::{Issue, Severity};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Debug)]
pub struct IssueRow {
    pub code: &'static str,
    pub severity: Severity,
    pub title: String,
    pub count: usize,
    pub objects: Vec<Prim>,
}

#[derive(Clone, Debug)]
pub struct KeyRow {
    pub key: String,
    pub counts: bool,
    pub have: usize,
    pub missing: Vec<Prim>,
}

#[derive(Clone, Debug)]
pub struct ProfileRow {
    pub pack: String,
    pub pack_name: String,
    pub class: String,
    pub label: String,
    pub objects: Vec<Prim>,
    pub complete: Vec<Prim>,
    pub completeness: f64,
    pub keys: Vec<KeyRow>,
}

#[derive(Clone, Debug, Default)]
pub struct Age {
    pub median_days: u32,
    pub p90_days: u32,
    pub unknown: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub objects: usize,
    pub untagged: Vec<Prim>,
    pub issues: Vec<IssueRow>,
    pub with_problems: Vec<Prim>,
    pub profiles: Vec<ProfileRow>,
    pub age: Age,
    pub editors: usize,
    pub conformance: Report,
}

impl Summary {
    pub fn issue_rate(&self) -> f64 {
        if self.objects == 0 { 0.0 } else { self.with_problems.len() as f64 * 100.0 / self.objects as f64 }
    }
}

pub fn objects(ds: &DataSet, prims: impl Iterator<Item = Prim>) -> Vec<Prim> {
    prims.filter(|&p| ds.is_live(p) && (!matches!(p, Prim::Node(_)) || !ds.tags(p).is_empty())).collect()
}

pub fn all(ds: &DataSet) -> Vec<Prim> {
    objects(ds, ds.prims())
}

fn profile_classes(c: &Compiled) -> Vec<usize> {
    (0..c.classes.len())
        .filter(|&i| !c.classes[i].is_abstract && c.classes[i].props.values().any(|p| matches!(p.need, Need::Required | Need::Expected)))
        .collect()
}

pub fn summary(ds: &DataSet, objects: &[Prim], packs: &[Arc<Compiled>], issues: &[Issue], ignored: impl Fn(&Issue) -> bool) -> Summary {
    let mut out = Summary { objects: objects.len(), ..Default::default() };
    let set: FxHashSet<Prim> = objects.iter().copied().collect();
    out.untagged = objects.iter().copied().filter(|&p| !matches!(p, Prim::Node(_)) && ds.tags(p).is_empty()).collect();

    let mut by_code: FxHashMap<&'static str, IssueRow> = FxHashMap::default();
    let mut problems: FxHashSet<Prim> = FxHashSet::default();
    for i in issues.iter().filter(|i| !ignored(i)) {
        let touched: Vec<Prim> = i.prims.iter().copied().filter(|p| set.contains(p)).collect();
        if touched.is_empty() {
            continue;
        }
        if i.severity != Severity::Info {
            problems.extend(touched.iter().copied());
        }
        let row = by_code.entry(i.code).or_insert_with(|| IssueRow { code: i.code, severity: i.severity, title: i.message.clone(), count: 0, objects: Vec::new() });
        if row.title != i.message
            && let Some(t) = mapache_validator::check_title(i.code)
        {
            row.title = t.to_string();
        }
        row.count += 1;
        row.severity = row.severity.min(i.severity);
        row.objects.extend(touched);
    }
    let mut rows: Vec<IssueRow> = by_code.into_values().collect();
    for r in &mut rows {
        r.objects.sort_unstable();
        r.objects.dedup();
    }
    rows.sort_by(|a, b| a.severity.cmp(&b.severity).then(b.count.cmp(&a.count)).then(a.code.cmp(b.code)));
    out.issues = rows;
    let mut problems: Vec<Prim> = problems.into_iter().collect();
    problems.sort_unstable();
    out.with_problems = problems;

    for c in packs {
        let profiles = profile_classes(c);
        if profiles.is_empty() {
            continue;
        }
        let best: Vec<(Prim, Vec<usize>)> = objects.par_iter().map(|&p| (p, c.classify(ds, p).best)).filter(|(_, b)| !b.is_empty()).collect();
        for &i in &profiles {
            let class = &c.classes[i];
            let objs: Vec<Prim> = best.iter().filter(|(_, b)| b.contains(&i)).map(|(p, _)| *p).collect();
            if objs.is_empty() {
                continue;
            }
            let mut keys: Vec<KeyRow> = class
                .props
                .iter()
                .filter(|(_, p)| !matches!(p.need, Need::Suspicious | Need::Forbidden))
                .map(|(k, p)| KeyRow { key: k.clone(), counts: matches!(p.need, Need::Required | Need::Expected), have: 0, missing: Vec::new() })
                .collect();
            let counted = keys.iter().filter(|k| k.counts).count().max(1);
            let mut complete = Vec::new();
            let mut sum = 0.0;
            for &p in &objs {
                let mut present = 0;
                for k in &mut keys {
                    if mapache_mod_ontology::compile::key_value(ds, p, &k.key).is_some() {
                        k.have += 1;
                        present += usize::from(k.counts);
                    } else {
                        k.missing.push(p);
                    }
                }
                sum += present as f64 / counted as f64;
                if present == counted {
                    complete.push(p);
                }
            }
            keys.sort_by(|a, b| b.counts.cmp(&a.counts).then(b.missing.len().cmp(&a.missing.len())).then(a.key.cmp(&b.key)));
            out.profiles.push(ProfileRow { pack: c.id().to_string(), pack_name: c.name(&mapache_mod_ontology::language()), class: class.id.clone(), label: c.chain(i, &mapache_mod_ontology::language()), completeness: sum / objs.len() as f64, objects: objs, complete, keys });
        }
    }

    let now = mapache_core::timestamp::now();
    let mut days: Vec<u32> = Vec::new();
    let mut editors = FxHashSet::default();
    for &p in objects {
        let m = ds.meta(p);
        if m.timestamp > 0 {
            days.push(((now - m.timestamp).max(0) / 86_400) as u32);
            editors.insert(m.user);
        } else {
            out.age.unknown += 1;
        }
    }
    days.sort_unstable();
    if !days.is_empty() {
        out.age.median_days = days[days.len() / 2];
        out.age.p90_days = days[(days.len() * 9 / 10).min(days.len() - 1)];
    }
    out.editors = editors.len();
    let tagged = mapache_mod_ontology::report::tagged(ds, objects.iter().copied());
    out.conformance = mapache_mod_ontology::report::report(ds, &tagged, packs, &mapache_mod_ontology::language());
    out
}

pub fn missing(ds: &DataSet, objects: &[Prim], c: &Compiled, class: &str, key: Option<&str>) -> Result<Vec<Prim>, String> {
    let i = c.classes.iter().position(|x| x.id == class).ok_or_else(|| format!("no class {class} in {}", c.id()))?;
    let keys: Vec<&String> = match key {
        Some(k) => vec![c.classes[i].props.keys().find(|x| *x == k).ok_or_else(|| format!("{class} has no key {k}"))?],
        None => c.classes[i].props.iter().filter(|(_, p)| matches!(p.need, Need::Required | Need::Expected)).map(|(k, _)| k).collect(),
    };
    Ok(objects
        .iter()
        .copied()
        .filter(|&p| c.classify(ds, p).best.contains(&i))
        .filter(|&p| keys.iter().any(|k| mapache_mod_ontology::compile::key_value(ds, p, k).is_none()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};

    const PACK: &str = r#"{"format":"mapache-ontology/1","id":"basics","name":"Basics","classes":[
      {"id":"restaurant","match":["amenity=restaurant"],"properties":{
        "name":{"need":"expected"},"opening_hours":{"need":"expected"},"website":{"need":"optional"}}},
      {"id":"bench","match":["amenity=bench"],"properties":{"backrest":{"need":"optional"}}}]}"#;

    fn node(ds: &mut DataSet, id: i64, ts: i64, tags: &[(&str, &str)]) -> Prim {
        let t = ds.make_tags(tags.iter().copied());
        Prim::Node(ds.load_node(Meta { id, timestamp: ts, ..Default::default() }, t, LatLon::from_degrees(40.0, -3.0)))
    }

    #[test]
    fn measures() {
        let c = Arc::new(Compiled::new(mapache_mod_ontology::Pack::parse(PACK).unwrap()));
        let mut ds = DataSet::new();
        let day = 86_400;
        let now = mapache_core::timestamp::now();
        let full = node(&mut ds, 1, now - 10 * day, &[("amenity", "restaurant"), ("name", "Casa"), ("opening_hours", "Mo-Fr 09:00-17:00")]);
        let half = node(&mut ds, 2, now - 100 * day, &[("amenity", "restaurant"), ("name", "Bar")]);
        let bare = node(&mut ds, 3, now - 1000 * day, &[("amenity", "restaurant")]);
        let bench = node(&mut ds, 4, 0, &[("amenity", "bench")]);
        let _untagged_node = node(&mut ds, 5, 0, &[]);
        let objs = all(&ds);
        assert_eq!(objs.len(), 4, "a node without tags isn't an object");
        let issue = mapache_validator::issue(Severity::Warning, "x_test", "Test", String::new(), vec![bare], None);
        let info = mapache_validator::issue(Severity::Info, "x_note", "Note", String::new(), vec![half], None);
        let s = summary(&ds, &objs, std::slice::from_ref(&c), &[issue.clone(), info], |_| false);
        assert_eq!(s.with_problems, vec![bare], "information isn't a problem");
        assert!((s.issue_rate() - 25.0).abs() < 1e-9);
        assert_eq!(s.issues.iter().map(|r| r.code).collect::<Vec<_>>(), ["x_test", "x_note"], "worst first");
        assert_eq!(s.profiles.len(), 1, "a bench has only optional keys: no profile");
        let r = &s.profiles[0];
        assert_eq!(r.objects.len(), 3);
        assert_eq!(r.complete, vec![full]);
        assert!((r.completeness - 0.5).abs() < 1e-9, "(1 + 0.5 + 0) / 3");
        assert_eq!(r.keys[0].key, "opening_hours", "the worst covered first");
        assert_eq!(r.keys[0].missing, vec![half, bare]);
        assert!(!r.keys.last().unwrap().counts, "optional last");
        assert_eq!((s.age.median_days, s.age.unknown), (100, 1));
        assert_eq!(missing(&ds, &objs, &c, "restaurant", Some("name")).unwrap(), vec![bare]);
        assert_eq!(missing(&ds, &objs, &c, "restaurant", None).unwrap(), vec![half, bare]);
        let f1 = mapache_validator::issue(Severity::Warning, "fixme", "Fixme: check the name", String::new(), vec![bare], None);
        let f2 = mapache_validator::issue(Severity::Warning, "fixme", "Fixme: survey", String::new(), vec![half], None);
        let s = summary(&ds, &objs, std::slice::from_ref(&c), std::slice::from_ref(&f1), |_| false);
        assert_eq!(s.issues[0].title, "Fixme: check the name", "one message: itself");
        let s = summary(&ds, &objs, std::slice::from_ref(&c), &[f1, f2], |_| false);
        assert_eq!(s.issues[0].title, "Marked fixme");
        let s = summary(&ds, &objs, &[c], &[issue], |_| true);
        assert!(s.issues.is_empty() && s.with_problems.is_empty());
        let _ = bench;
    }
}
