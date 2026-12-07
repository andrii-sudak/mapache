use mapache_core::{DataSet, Prim};

use crate::compile::{CAssessRule, Compiled};

#[derive(Clone, Debug)]
pub struct Said {
    pub rule: String,
    pub category: Option<String>,
    pub level: u8,
    pub impassable: bool,
    pub impact: String,
    pub confidence: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Rating {
    pub profile: usize,
    pub level: u8,
    pub impassable: bool,
    pub said: Vec<Said>,
}

fn holds(c: &Compiled, ds: &DataSet, p: Prim, r: &CAssessRule, all: Option<&[usize]>) -> bool {
    if let Some(class) = r.class {
        let in_class = match all {
            Some(all) => all.contains(&class),
            None => c.classify(ds, p).all.contains(&class),
        };
        if !in_class {
            return false;
        }
    }
    if !r.conditions.iter().all(|x| x.holds(ds, p)) {
        return false;
    }
    if !r.node_when.is_empty() {
        let Prim::Way(w) = p else { return false };
        return ds.way(w).nodes.iter().any(|&n| r.node_when.iter().all(|x| x.holds(ds, Prim::Node(n))));
    }
    true
}

pub fn rate(c: &Compiled, ds: &DataSet, p: Prim, lang: &str) -> Vec<Rating> {
    let Some(a) = &c.assessment else { return Vec::new() };
    if ds.tags(p).is_empty() {
        return Vec::new();
    }
    let all = c.classify(ds, p).all;
    let mut out: Vec<Rating> = (0..a.profiles.len()).map(|profile| Rating { profile, level: 0, impassable: false, said: Vec::new() }).collect();
    let mut any = false;
    for r in a.rules.iter().filter(|r| holds(c, ds, p, r, Some(&all))) {
        any = true;
        for (i, e) in &r.effects {
            let o = &mut out[*i];
            o.level = o.level.max(e.level);
            o.impassable |= e.impassable;
            let impact = e.impact.get(lang).map(str::to_string).or_else(|| r.description.get(lang).map(str::to_string)).unwrap_or_else(|| r.id.clone());
            o.said.push(Said { rule: r.id.clone(), category: r.category.clone(), level: e.level, impassable: e.impassable, impact, confidence: r.confidence });
        }
    }
    if !any {
        return Vec::new();
    }
    for o in &mut out {
        o.said.sort_by(|x, y| y.level.cmp(&x.level).then(y.impassable.cmp(&x.impassable)));
    }
    out
}

pub fn level(c: &Compiled, ds: &DataSet, p: Prim, profile: usize) -> Option<(u8, bool)> {
    let a = c.assessment.as_ref()?;
    if ds.tags(p).is_empty() {
        return None;
    }
    let mut best: Option<(u8, bool)> = None;
    for r in &a.rules {
        let Some((_, e)) = r.effects.iter().find(|(i, _)| *i == profile) else { continue };
        if holds(c, ds, p, r, None) {
            let b = best.get_or_insert((0, false));
            b.0 = b.0.max(e.level);
            b.1 |= e.impassable;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_packs::testkit::B;

    const PACK: &str = r#"{"format":"mapache-ontology/1","id":"a","name":"A","classes":[
      {"id":"crossing","match":["highway=footway","footway=crossing"],"geometry":["line"]}],
      "assessments":{
        "profiles":[{"id":"wheelchair","label":"Wheelchair user"},{"id":"blind","label":{"en":"Blind","es":"Ciego"}}],
        "categories":[{"id":"kerb","label":"Kerb"}],
        "rules":[
          {"id":"steps","when":["highway=steps"],"effects":{"wheelchair":{"level":4,"impact":"Step-free passage blocked","impassable":true},"blind":{"level":2}}},
          {"id":"raised","category":"kerb","class":"crossing","node_when":["kerb=raised"],"effects":{"wheelchair":{"level":4,"impassable":true}}},
          {"id":"flush_no_tactile","class":"crossing","node_when":["kerb=flush","tactile_paving=no"],"effects":{"blind":{"level":4,"impact":{"en":"Street boundary may be undetectable"}}}},
          {"id":"steep","when":["|incline|>8%"],"effects":{"wheelchair":{"level":3}}}]}}"#;

    #[test]
    fn ratings() {
        let c = Compiled::new(crate::Pack::parse(PACK).unwrap());
        assert_eq!(c.assessment.as_ref().unwrap().levels.len(), 5, "default levels");
        let mut b = B::new();
        let steps = b.way(&[("highway", "steps"), ("incline", "-12%")]);
        let r = rate(&c, &b.0.ds, steps, "en");
        assert_eq!((r[0].level, r[0].impassable, r[0].said.len()), (4, true, 2), "steps and steep");
        assert_eq!(r[0].said[0].impact, "Step-free passage blocked");
        assert_eq!((r[1].level, r[1].impassable), (2, false));
        assert_eq!(level(&c, &b.0.ds, steps, 0), Some((4, true)));

        let k1 = b.node(&[("kerb", "flush"), ("tactile_paving", "yes")]);
        let k2 = b.node(&[("kerb", "lowered"), ("tactile_paving", "no")]);
        let crossing = b.way_of(&[k1, k2], &[("highway", "footway"), ("footway", "crossing")]);
        assert!(rate(&c, &b.0.ds, crossing, "en").is_empty(), "nothing matched: nothing said");
        let k3 = b.node(&[("kerb", "flush"), ("tactile_paving", "no")]);
        let crossing2 = b.way_of(&[k1, k3], &[("highway", "footway"), ("footway", "crossing")]);
        let r = rate(&c, &b.0.ds, crossing2, "es");
        assert_eq!((r[1].level, r[0].level), (4, 0));
        let plain = b.way(&[("highway", "footway")]);
        assert!(rate(&c, &b.0.ds, plain, "en").is_empty() && level(&c, &b.0.ds, plain, 0).is_none());
    }
}
