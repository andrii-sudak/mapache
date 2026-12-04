//! A measure compared with an earlier one: the figures of a JSON export
//! (`analysis.export`) read back, and what changed since. Both should be
//! of the same area; nothing here can tell.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::Summary;

/// One class's figures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Class {
    pub objects: usize,
    pub unfit: usize,
    /// Objects without every key they should carry, and the mean share
    /// of those keys (classes with such keys only).
    pub incomplete: Option<(usize, f64)>,
}

/// What a measure counted, as an export keeps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figures {
    /// "2026-12-04T10:20:00Z" (exports made before it was written have
    /// none).
    pub measured_at: Option<String>,
    pub objects: usize,
    pub with_problems: usize,
    pub untagged: usize,
    /// Issues per check.
    pub issues: BTreeMap<String, usize>,
    /// Per pack and class.
    pub classes: BTreeMap<(String, String), Class>,
    /// Objects that can't be passed, per pack and profile.
    pub impassable: BTreeMap<(String, String), usize>,
}

impl Figures {
    pub fn of(s: &Summary) -> Figures {
        let mut classes: BTreeMap<(String, String), Class> = s.conformance.classes.iter().map(|c| ((c.pack.clone(), c.class.clone()), Class { objects: c.objects.len(), unfit: c.unfit.len(), incomplete: None })).collect();
        for p in &s.profiles {
            let c = classes.entry((p.pack.clone(), p.class.clone())).or_insert_with(|| Class { objects: p.objects.len(), ..Default::default() });
            c.incomplete = Some((p.objects.len() - p.complete.len(), p.completeness));
        }
        Figures {
            measured_at: None,
            objects: s.objects,
            with_problems: s.with_problems.len(),
            untagged: s.untagged.len(),
            issues: s.issues.iter().map(|r| (r.code.to_string(), r.count)).collect(),
            classes,
            impassable: s.conformance.ratings.iter().map(|r| ((r.pack.clone(), r.profile.clone()), r.impassable.len())).collect(),
        }
    }

    /// From a JSON export's text (`analysis.export` format json, or
    /// `analysis.summary`'s answer).
    pub fn read(text: &str) -> Result<Figures, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not a JSON export of the analysis: {e}"))?;
        let n = |v: &Value| v.as_u64().map(|x| x as usize);
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let objects = n(&v["objects"]).ok_or("not a JSON export of the analysis: no \"objects\"")?;
        let mut classes: BTreeMap<(String, String), Class> = BTreeMap::new();
        for c in v["conformance"]["classes"].as_array().into_iter().flatten() {
            let objects = n(&c["objects"]).unwrap_or(0);
            classes.insert((s(&c["pack"]), s(&c["class"])), Class { objects, unfit: objects.saturating_sub(n(&c["fitting"]).unwrap_or(objects)), incomplete: None });
        }
        for p in v["profiles"].as_array().into_iter().flatten() {
            let objects = n(&p["objects"]).unwrap_or(0);
            let c = classes.entry((s(&p["pack"]), s(&p["class"]))).or_insert_with(|| Class { objects, ..Default::default() });
            c.incomplete = Some((objects.saturating_sub(n(&p["complete"]).unwrap_or(0)), p["completeness"].as_f64().unwrap_or(0.0)));
        }
        Ok(Figures {
            measured_at: v["measured_at"].as_str().map(str::to_string),
            objects,
            with_problems: n(&v["with_problems"]).unwrap_or(0),
            untagged: n(&v["untagged"]).unwrap_or(0),
            issues: v["issues"].as_array().into_iter().flatten().map(|r| (s(&r["code"]), n(&r["count"]).unwrap_or(0))).collect(),
            classes,
            impassable: v["conformance"]["ratings"].as_array().into_iter().flatten().map(|r| ((s(&r["pack"]), s(&r["profile"])), n(&r["impassable"]).unwrap_or(0))).collect(),
        })
    }
}

/// How much a count went up (+) or down (−).
pub fn delta(now: usize, before: usize) -> i64 {
    now as i64 - before as i64
}

/// What changed from `before` to `now`, as `analysis.summary` gives it
/// (`compared`): each count's change, and per class and check those
/// that changed (gone ones counted as 0 now).
pub fn compare(now: &Figures, before: &Figures) -> Value {
    let mut issues = serde_json::Map::new();
    for code in now.issues.keys().chain(before.issues.keys()) {
        let d = delta(now.issues.get(code).copied().unwrap_or(0), before.issues.get(code).copied().unwrap_or(0));
        if d != 0 {
            issues.insert(code.clone(), json!(d));
        }
    }
    let mut keys: Vec<&(String, String)> = now.classes.keys().chain(before.classes.keys()).collect();
    keys.sort();
    keys.dedup();
    let classes: Vec<Value> = keys
        .into_iter()
        .filter_map(|k| {
            let (a, b) = (now.classes.get(k).cloned().unwrap_or_default(), before.classes.get(k).cloned().unwrap_or_default());
            if a == b {
                return None;
            }
            let mut v = json!({ "pack": k.0, "class": k.1, "objects": delta(a.objects, b.objects), "unfit": delta(a.unfit, b.unfit) });
            if let (Some((ia, ca)), Some((ib, cb))) = (a.incomplete, b.incomplete) {
                v["incomplete"] = json!(delta(ia, ib));
                v["completeness"] = json!(((ca - cb) * 1000.0).round() / 1000.0);
            }
            Some(v)
        })
        .collect();
    let mut impassable: Vec<&(String, String)> = now.impassable.keys().chain(before.impassable.keys()).collect();
    impassable.sort();
    impassable.dedup();
    let impassable: Vec<Value> = impassable
        .into_iter()
        .filter_map(|k| {
            let d = delta(now.impassable.get(k).copied().unwrap_or(0), before.impassable.get(k).copied().unwrap_or(0));
            (d != 0).then(|| json!({ "pack": k.0, "profile": k.1, "impassable": d }))
        })
        .collect();
    json!({
        "since": before.measured_at,
        "objects": delta(now.objects, before.objects),
        "with_problems": delta(now.with_problems, before.with_problems),
        "untagged": delta(now.untagged, before.untagged),
        "issues": issues,
        "classes": classes,
        "impassable": impassable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_read_back_and_compared() {
        let before = Figures::read(
            r#"{"measured_at":"2026-11-20T09:00:00Z","objects":10,"with_problems":4,"untagged":1,"issues":[{"code":"fixme","count":2},{"code":"onto_required","count":3}],
              "profiles":[{"pack":"p","class":"shop","objects":5,"complete":2,"completeness":0.5}],
              "conformance":{"classes":[{"pack":"p","class":"shop","objects":5,"fitting":3},{"pack":"p","class":"bench","objects":2,"fitting":2}],"ratings":[{"pack":"o","profile":"wheelchair","impassable":3}]}}"#,
        )
        .unwrap();
        assert_eq!(before.classes[&("p".into(), "shop".into())], Class { objects: 5, unfit: 2, incomplete: Some((3, 0.5)) });
        let mut now = before.clone();
        now.measured_at = None;
        now.objects = 12;
        now.with_problems = 1;
        now.issues.remove("fixme");
        now.classes.insert(("p".into(), "shop".into()), Class { objects: 6, unfit: 0, incomplete: Some((1, 0.9)) });
        now.impassable.insert(("o".into(), "wheelchair".into()), 1);
        let d = compare(&now, &before);
        assert_eq!(d["since"], "2026-11-20T09:00:00Z");
        assert_eq!((d["objects"].as_i64(), d["with_problems"].as_i64(), d["untagged"].as_i64()), (Some(2), Some(-3), Some(0)));
        assert_eq!(d["issues"], json!({ "fixme": -2 }), "only what changed");
        assert_eq!(d["classes"], json!([{ "pack": "p", "class": "shop", "objects": 1, "unfit": -2, "incomplete": -2, "completeness": 0.4 }]));
        assert_eq!(d["impassable"], json!([{ "pack": "o", "profile": "wheelchair", "impassable": -2 }]));
        assert!(Figures::read("{}").is_err() && Figures::read("[").is_err());
    }
}
