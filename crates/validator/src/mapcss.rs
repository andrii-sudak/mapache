//! Tag-checking rules in JOSM's validator MapCSS ("tag checker") format,
//! so the community's rule files can run here:
//!
//! ```css
//! *[playground=old_swing] {
//!   throwWarning: tr("{0} is outdated", "{0.tag}");
//!   group: tr("outdated tags");
//!   fixAdd: "playground=swing";
//!   fixAdd: "swing:type=basket";
//!   assertMatch: "node playground=old_swing";
//! }
//! ```
//!
//! Selectors are read and matched by `mapache-mapcss` (ADR 0022), as map
//! styles are: node/way/area/relation/* with conditions (`[k]`, `[!k]`,
//! `[k=v]`, `=~`, `^=`, `~=`, `<`/`>`, `[k?]`, `[/key regex/]`, `[k=*other]`…), links
//! (`relation[type=route] > way`, `∈`, `⧉`…) and the pseudo-classes the
//! data answers (:closed, :tagged, :new, :modified, :connection…). Here:
//! throwError / throwWarning / throwOther with `tr()` and
//! `{n.key}`/`{n.value}`/`{n.tag}` (a `tr()` argument may be an
//! expression of the tags); fixAdd (text, or an expression as
//! `concat("{0.key}", "=", replace(tag("{0.key}"), ",", "."))`: see
//! `mapache_mapcss::eval`), fixRemove, fixChangeKey;
//! assertMatch/NoMatch as self-tests; classes (ADR 0032): `set .x;` on
//! what a rule matches, read by the rules after it (`way.x`, `!.x`);
//! conditions with functions (ADR 0033: `[count(split("|",
//! tag("turn:lanes"))) != tag(lanes)]`, `[eval(areasize()) > 920000]`,
//! and the country, `[inside("DE,AT")]`, ADR 0035; the driving side,
//! `:righthandtraffic`, ADR 0036). Rules using anything else (style
//! settings, pseudo-classes only guessed such as :selected, a function
//! not known such as `JOSM_search()`…) are skipped and counted, never
//! half-applied: a selector reading a class only a skipped rule sets is
//! left out too.

use std::collections::BTreeMap;

use mapache_core::{DataSet, Prim};
use mapache_mapcss::eval::{self, Expr};
use mapache_mapcss::{blocks, declarations, parse_selector, split_selectors, strip_comments, unquote, Block, Cond, Options, Selector};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::Severity;

#[derive(Clone, Debug)]
enum FixOp {
    Add(String),
    /// `fixAdd: concat("{0.key}", "=", replace(tag("{0.key}"), ",", "."))`:
    /// "key=value" worked out for each object.
    AddExpr(Expr),
    Remove(String),
    ChangeKey(String, String),
}

#[derive(Clone, Debug)]
struct Rule {
    /// Stable id: a hash of the rule's text (survives reordering).
    id: String,
    /// The selectors as written, for people.
    selector_text: String,
    selectors: Vec<Selector>,
    severity: Severity,
    message: (String, Vec<Expr>),
    group: Option<String>,
    suggestion: Option<String>,
    fixes: Vec<FixOp>,
    asserts: Vec<(bool, String)>,
    /// Classes it sets on what it matches (`set .x;`, `set x;`), for the
    /// rules after it (`way.x`, `!.x`).
    sets: Vec<String>,
    /// It warns (else it only sets classes: not listed, not counted).
    throws: bool,
    /// Selectors left out: they read a class only a rule left out sets.
    left_out: Vec<Selector>,
}

/// A parsed rule file.
#[derive(Clone, Debug, Default)]
pub struct RuleSet {
    pub name: String,
    rules: Vec<Rule>,
    /// Rules left out because they use unsupported MapCSS.
    pub skipped: usize,
    by_key: FxHashMap<String, Vec<u32>>,
    keyless: Vec<u32>,
}

/// A rule of a set, described.
#[derive(Clone, Debug, serde::Serialize)]
pub struct RuleInfo {
    pub id: String,
    pub selector: String,
    /// The message template ("{0} is deprecated").
    pub message: String,
    pub group: Option<String>,
    pub severity: Severity,
}

/// FNV-1a: small, stable across runs and platforms.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// One rule firing on one object.
#[derive(Clone, Debug)]
pub struct Hit {
    pub severity: Severity,
    pub message: String,
    pub group: Option<String>,
    pub suggestion: Option<String>,
    /// Tag changes of the fix: key → Some(value) or None (remove).
    pub fix: Option<BTreeMap<String, Option<String>>>,
}

// ------------------------------------------------------------- scanning

/// `tr("fmt", "a", "b")` or `"text"` → (format, args); an argument may be
/// a `tr("text")` of its own, or an expression of the object's tags
/// (`concat("shop=", tag("shop"))`). None if it uses anything else.
fn parse_text(v: &str) -> Option<(String, Vec<Expr>)> {
    let v = v.trim();
    if v.starts_with('"') {
        return Some((unquote(v), Vec::new()));
    }
    let inner = v.strip_prefix("tr(")?.strip_suffix(')')?;
    let parts = mapache_mapcss::split_at(inner, b',');
    let mut it = parts.iter().map(|p| match parse_text(p) {
        Some((t, args)) if args.is_empty() => Some(Expr::Str(t)),
        Some(_) => None,
        None => eval::parse(p).ok().filter(|e| e.calls().iter().all(|f| *f != "prop" && eval::FUNCTIONS.contains(f))),
    });
    // `tr()` is Java's MessageFormat, where `''` is a quote.
    let fmt = unquote(parts.first().filter(|p| p.starts_with('"'))?).replace("''", "'");
    it.next();
    Some((fmt, it.collect::<Option<Vec<Expr>>>()?))
}

/// A [`parse_text`] whose arguments are texts, filled in (a group:
/// `tr("{0} inside {1}", "shop", "shop")`); one that depends on the
/// object keeps its place as written.
fn plain_text(v: &str) -> Option<String> {
    let (mut t, args) = parse_text(v)?;
    for (i, a) in args.iter().enumerate() {
        if let Expr::Str(s) = a {
            t = t.replace(&format!("{{{i}}}"), s);
        }
    }
    Some(t)
}

impl RuleSet {
    pub fn parse(name: &str, src: &str) -> RuleSet {
        let src = strip_comments(src);
        let mut rules = Vec::new();
        let mut skipped = 0;
        // Classes some rule left out sets: the selectors reading them are
        // left out too (`!.x` would fire where the rule setting x would
        // have kept it quiet), and a rule with none left with them.
        let mut unsure: FxHashSet<String> = FxHashSet::default();
        for Block { selectors: sel, body, .. } in blocks(&src) {
            if sel.starts_with('@') || sel == "meta" || sel.starts_with("meta[") {
                if !sel.starts_with("meta") {
                    skipped += 1;
                }
                continue;
            }
            let selectors: Option<Vec<Selector>> = split_selectors(&sel).into_iter().map(|s| parse_selector(s, Options::default()).ok().filter(checkable)).collect();
            let Some(selectors) = selectors.filter(|s| !s.is_empty()) else {
                unsure.extend(declarations(&body).into_iter().filter_map(|(k, v)| class_set(&k, &v)).flatten());
                skipped += 1;
                continue;
            };
            let id = format!("{:012x}", fnv(&format!("{sel}{{{body}}}")) & 0xffff_ffff_ffff);
            let selector_text: String = sel.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut rule = Rule { id, selector_text, selectors, severity: Severity::Warning, message: (String::new(), Vec::new()), group: None, suggestion: None, fixes: Vec::new(), asserts: Vec::new(), sets: Vec::new(), throws: false, left_out: Vec::new() };
            let mut throws = false;
            let mut ok = true;
            for (k, v) in declarations(&body) {
                match k.as_str() {
                    "throwError" | "throwWarning" | "throwOther" => {
                        rule.severity = match k.as_str() {
                            "throwError" => Severity::Error,
                            "throwWarning" => Severity::Warning,
                            _ => Severity::Info,
                        };
                        match parse_text(&v) {
                            Some(m) => rule.message = m,
                            None => ok = false,
                        }
                        throws = true;
                    }
                    "group" => rule.group = plain_text(&v),
                    "suggestAlternative" => rule.suggestion = plain_text(&v),
                    "fixAdd" => match parse_text(&v) {
                        Some((t, a)) if a.is_empty() => rule.fixes.push(FixOp::Add(t)),
                        Some(_) => ok = false,
                        None => match eval::parse(&v) {
                            Ok(e) => rule.fixes.push(FixOp::AddExpr(e)),
                            Err(_) => ok = false,
                        },
                    },
                    "fixRemove" => match parse_text(&v) {
                        Some((t, a)) if a.is_empty() => rule.fixes.push(FixOp::Remove(t)),
                        _ => ok = false,
                    },
                    "fixChangeKey" => match parse_text(&v).and_then(|(t, _)| t.split_once("=>").map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))) {
                        Some((a, b)) => rule.fixes.push(FixOp::ChangeKey(a, b)),
                        None => ok = false,
                    },
                    "assertMatch" => rule.asserts.push((true, unquote(&v))),
                    "assertNoMatch" => rule.asserts.push((false, unquote(&v))),
                    "fixDeleteObject" | "fixMessage" | "-osmoseItemClassLevel" | "-osmoseTags" | "-osmoseAssertMatchWithContext" | "-osmoseAssertNoMatchWithContext" => {}
                    // A class for the rules after it.
                    k if class_set(k, &v).is_some() => rule.sets.extend(class_set(k, &v).unwrap_or_default()),
                    _ => ok = false, // a property set to a value, eval…
                }
            }
            rule.throws = throws;
            // A rule that neither warns nor sets a class does nothing.
            if !ok || (!throws && rule.sets.is_empty()) {
                unsure.extend(rule.sets);
                skipped += 1;
                continue;
            }
            rules.push(rule);
        }
        loop {
            for r in &mut rules {
                let (out, kept) = std::mem::take(&mut r.selectors).into_iter().partition(|s: &Selector| s.conds.iter().any(|c| matches!(c, Cond::Class(name, _) if unsure.contains(name))));
                r.selectors = kept;
                r.left_out.extend::<Vec<Selector>>(out);
            }
            let (out, kept): (Vec<Rule>, Vec<Rule>) = rules.into_iter().partition(|r| r.selectors.is_empty());
            rules = kept;
            if out.is_empty() {
                break;
            }
            skipped += out.len();
            unsure.extend(out.into_iter().flat_map(|r| r.sets));
        }
        let mut by_key: FxHashMap<String, Vec<u32>> = FxHashMap::default();
        let mut keyless = Vec::new();
        for (i, r) in rules.iter().enumerate() {
            let keys: Vec<Option<&str>> = r.selectors.iter().map(|s| s.conds.iter().find_map(Cond::required_key)).collect();
            if keys.iter().all(Option::is_some) {
                let mut ks: Vec<&str> = keys.into_iter().flatten().collect();
                ks.sort_unstable();
                ks.dedup();
                for k in ks {
                    by_key.entry(k.to_string()).or_default().push(i as u32);
                }
            } else {
                keyless.push(i as u32);
            }
        }
        RuleSet { name: name.into(), rules, skipped, by_key, keyless }
    }

    /// The rules that warn (not those only setting classes).
    pub fn len(&self) -> usize {
        self.rules.iter().filter(|r| r.throws).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// What each rule is, for people to turn them on and off.
    pub fn rules(&self) -> Vec<RuleInfo> {
        self.rules
            .iter()
            .filter(|r| r.throws)
            .map(|r| RuleInfo { id: r.id.clone(), selector: r.selector_text.clone(), message: r.message.0.clone(), group: r.group.clone(), severity: r.severity })
            .collect()
    }

    /// Rules firing on `p`.
    pub fn check(&self, ds: &DataSet, p: Prim) -> Vec<Hit> {
        self.check_some(ds, p, &|_| true)
    }

    /// Rules firing on `p`, among those `on` lets through (by rule id).
    pub fn check_some(&self, ds: &DataSet, p: Prim, on: &dyn Fn(&str) -> bool) -> Vec<Hit> {
        let tags: Vec<(&str, &str)> = ds.tag_pairs(p).collect();
        let mut cand = self.keyless.clone();
        for (k, _) in &tags {
            if let Some(v) = self.by_key.get(*k) {
                cand.extend_from_slice(v);
            }
        }
        cand.sort_unstable();
        cand.dedup();
        // In the file's order: what a rule matches takes its classes, for
        // the rules after it. One turned off still sets them, so the rules
        // reading them do as they would.
        let mut out = Vec::new();
        let mut classes: Vec<&str> = Vec::new();
        for i in cand {
            let r = &self.rules[i as usize];
            let Some(sel) = r.selectors.iter().find(|s| s.matches(ds, p, &tags, &classes)) else { continue };
            classes.extend(r.sets.iter().map(String::as_str));
            if r.throws && on(&r.id) {
                out.push(hit(r, sel, &tags));
            }
        }
        out
    }

    /// The classes set on `p` before rule `upto`'s examples are tried, as
    /// JOSM tries them: only by the rules before it that set a class it
    /// reads, not by those that set the classes these read in turn.
    fn classes_before<'a>(&'a self, ds: &DataSet, p: Prim, tags: &[(&str, &str)], upto: usize) -> Vec<&'a str> {
        let rule = &self.rules[upto];
        let read: Vec<&str> = rule.selectors.iter().chain(&rule.left_out).flat_map(|s| &s.conds).filter_map(|c| match c {
            Cond::Class(name, _) => Some(name.as_str()),
            _ => None,
        }).collect();
        let mut classes: Vec<&str> = Vec::new();
        for r in self.rules[..upto].iter().filter(|r| r.sets.iter().any(|c| read.contains(&c.as_str()))) {
            if r.selectors.iter().any(|s| s.matches(ds, p, tags, &classes)) {
                classes.extend(r.sets.iter().map(String::as_str));
            }
        }
        classes
    }

    /// Run the rules' own assertMatch/assertNoMatch examples:
    /// (passed, failed, a few failure descriptions).
    pub fn self_test(&self) -> (usize, usize, Vec<String>) {
        let (mut pass, mut fail, mut why) = (0, 0, Vec::new());
        for (ri, r) in self.rules.iter().enumerate() {
            // As JOSM: in the first country a selector asks to be inside
            // of, else at 0°, 0°.
            let country = r.selectors.iter().chain(&r.left_out).flat_map(|s| &s.conds).find_map(|c| match c {
                Cond::Expr(e) => first_inside(e),
                _ => None,
            });
            let at = country.and_then(|c| mapache_core::borders::Borders::builtin().place_in(&c)).map_or(mapache_core::LatLon::from_degrees(0.0, 0.0), |(lon, lat)| mapache_core::LatLon::from_degrees(lat, lon));
            for (expect, example) in &r.asserts {
                let Some((ds, p)) = example_object_at(example, at) else { continue };
                let tags: Vec<(&str, &str)> = ds.tag_pairs(p).collect();
                let classes = self.classes_before(&ds, p, &tags, ri);
                // An example for a selector left out: not this rule's to pass.
                if r.left_out.iter().any(|s| s.matches(&ds, p, &tags, &classes)) {
                    continue;
                }
                let got = r.selectors.iter().any(|s| s.matches(&ds, p, &tags, &classes));
                if got == *expect {
                    pass += 1;
                } else {
                    fail += 1;
                    if why.len() < 10 {
                        why.push(format!("rule {ri} \"{}\": {} expected {}", r.message.0, example, if *expect { "match" } else { "no match" }));
                    }
                }
            }
        }
        (pass, fail, why)
    }
}

/// The classes a `set .x;` / `set x, y;` declaration sets; None for
/// anything else.
fn class_set(k: &str, v: &str) -> Option<Vec<String>> {
    let names = k.strip_prefix("set").filter(|r| v.is_empty() && r.starts_with([' ', '.']))?;
    Some(names.split(',').map(|c| c.trim().trim_start_matches('.').to_string()).filter(|c| !c.is_empty()).collect())
}

/// A selector a check can run: classes only on the object itself (those
/// the rules before set on it), no style settings, no subparts.
fn checkable(s: &Selector) -> bool {
    fn setting(c: &Cond) -> bool {
        match c {
            Cond::Setting(..) => true,
            Cond::Not(inner) => setting(inner),
            _ => false,
        }
    }
    let linked = s.link.iter().flat_map(|(_, other, link)| other.all_conds().chain(link.iter()).collect::<Vec<_>>());
    s.subpart == "default" && !s.all_conds().any(setting) && !linked.into_iter().any(|c| matches!(c, Cond::Class(..)))
}

/// "way highway=primary name=\"A B\"" (or `ele=12 m`) → a one-object
/// data set, at 0°, 0°.
#[cfg(test)]
fn example_object(s: &str) -> Option<(DataSet, Prim)> {
    example_object_at(s, mapache_core::LatLon::from_degrees(0.0, 0.0))
}

/// [`example_object`] at `at` (a way: a small triangle from there).
fn example_object_at(s: &str, at: mapache_core::LatLon) -> Option<(DataSet, Prim)> {
    let mut parts = s.split_whitespace();
    let kind = parts.next()?.to_string();
    // A word without `=` goes on the value before it (`ele=12 m`); a value
    // in quotes runs to its closing one (`name="A B"`), a quote elsewhere
    // is itself (`width=10'5"`).
    let mut kv: Vec<(String, String)> = Vec::new();
    let mut open = false;
    for t in parts {
        match (t.split_once('=').filter(|_| !open), kv.last_mut()) {
            (Some((k, v)), _) => {
                open = v.starts_with('"') && !(v.len() > 1 && v.ends_with('"'));
                kv.push((k.to_string(), v.to_string()));
            }
            (None, Some((_, v))) => {
                *v = format!("{v} {t}");
                open = open && !t.ends_with('"');
            }
            (None, None) => {}
        }
    }
    for (_, v) in &mut kv {
        if v.len() > 1 && v.starts_with('"') && v.ends_with('"') {
            *v = unquote(v);
        }
    }
    let mut ds = DataSet::new();
    let tags = ds.make_tags(kv.iter());
    let m = |id| mapache_core::Meta { id, version: 1, ..Default::default() };
    let near = |dlat: f64, dlon: f64| mapache_core::LatLon::from_degrees(at.lat() + dlat, at.lon() + dlon);
    let p = match kind.as_str() {
        "node" => Prim::Node(ds.load_node(m(1), tags, at)),
        "way" => {
            let a = ds.load_node(m(1), Default::default(), at);
            let b = ds.load_node(m(2), Default::default(), near(0.0, 0.001));
            // Closed: JOSM's examples take a `way …` for an `area` too.
            let c = ds.load_node(m(5), Default::default(), near(0.001, 0.0));
            Prim::Way(ds.load_way(m(3), tags, vec![a, b, c, a]))
        }
        "relation" => Prim::Relation(ds.load_relation(m(4), tags, Vec::new())),
        _ => return None,
    };
    ds.finish_load();
    Some((ds, p))
}

/// The first code of the first `inside("DE,AT")` in an expression.
fn first_inside(e: &Expr) -> Option<String> {
    match e {
        Expr::Call(f, args) if f == "inside" => match args.first() {
            Some(Expr::Str(codes)) => codes.split(',').next().map(|c| c.trim().to_string()),
            _ => None,
        },
        Expr::Call(_, args) => args.iter().find_map(first_inside),
        Expr::Bin(_, a, b) => first_inside(a).or_else(|| first_inside(b)),
        Expr::Not(x) | Expr::Neg(x) => first_inside(x),
        Expr::If(c, a, b) => first_inside(c).or_else(|| first_inside(a)).or_else(|| first_inside(b)),
        Expr::Num(_) | Expr::Str(_) => None,
    }
}

/// Expand `{0.key}`, `{1.value}`, `{2.tag}` against the matched selector.
fn expand(s: &str, sel: &Selector, tags: &[(&str, &str)]) -> String {
    let mut out = s.to_string();
    for (i, c) in sel.conds.iter().enumerate() {
        let Some(k) = c.key().or_else(|| c.matched_key(tags)) else { continue };
        let v = tags.iter().find(|(tk, _)| *tk == k).map(|(_, v)| *v).unwrap_or("");
        out = out.replace(&format!("{{{i}.key}}"), k).replace(&format!("{{{i}.value}}"), v).replace(&format!("{{{i}.tag}}"), &format!("{k}={v}"));
    }
    out
}

/// What expression `e` gives for the object, its texts expanded first.
fn eval_for(e: &Expr, sel: &Selector, tags: &[(&str, &str)]) -> String {
    eval::eval(&e.map_strings(&|s| expand(s, sel, tags)), &eval::Ctx::of_tags(tags)).to_text()
}

fn hit(r: &Rule, sel: &Selector, tags: &[(&str, &str)]) -> Hit {
    let (fmt, args) = &r.message;
    let mut msg = fmt.clone();
    for (i, a) in args.iter().enumerate() {
        msg = msg.replace(&format!("{{{i}}}"), &eval_for(a, sel, tags));
    }
    let msg = expand(&msg, sel, tags);
    let fix = (!r.fixes.is_empty()).then(|| {
        let mut changes: BTreeMap<String, Option<String>> = BTreeMap::new();
        for f in &r.fixes {
            match f {
                FixOp::Add(t) => {
                    if let Some((k, v)) = expand(t, sel, tags).split_once('=') {
                        changes.insert(k.trim().to_string(), Some(v.trim().to_string()));
                    }
                }
                FixOp::AddExpr(e) => {
                    let t = eval_for(e, sel, tags);
                    // Nothing to set when a part of it wasn't there.
                    if let Some((k, v)) = t.split_once('=').filter(|(k, v)| !k.trim().is_empty() && !k.contains('{') && !v.trim().is_empty()) {
                        changes.insert(k.trim().to_string(), Some(v.trim().to_string()));
                    }
                }
                FixOp::Remove(k) => {
                    changes.insert(expand(k, sel, tags), None);
                }
                FixOp::ChangeKey(a, b) => {
                    let (a, b) = (expand(a, sel, tags), expand(b, sel, tags));
                    if let Some((_, v)) = tags.iter().find(|(k, _)| *k == a) {
                        changes.insert(a.clone(), None);
                        changes.insert(b, Some(v.to_string()));
                    }
                }
            }
        }
        changes
    });
    Hit {
        severity: r.severity,
        message: msg,
        group: r.group.clone(),
        suggestion: r.suggestion.as_deref().map(|s| expand(s, sel, tags)),
        fix: fix.filter(|f| !f.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rules written for these tests (JOSM's rule files are GPL: none of
    // their text here, ADR 0005).
    const RULES: &str = r#"
meta { title: "test"; }
/* outdated */
*[playground=old_swing] {
  throwWarning: tr("{0} is outdated", "{0.tag}");
  group: tr("outdated tags");
  suggestAlternative: "playground=swing + swing:type=basket";
  fixAdd: "playground=swing";
  fixAdd: "swing:type=basket";
  assertMatch: "node playground=old_swing";
  assertNoMatch: "node playground=swing";
}
way[tracktype][!highway] {
  throwWarning: tr("{0} without {1}", "{0.key}", "{1.key}");
  fixRemove: "{0.key}";
  assertMatch: "way tracktype=grade1";
}
*[name=~/^\s|\s$/] { throwError: tr("{0} has leading or trailing space", "{0.key}"); assertMatch: "node name=\" x\""; }
*[maxspeed][maxspeed>200] { throwWarning: "very high maxspeed"; assertMatch: "way maxspeed=250"; assertNoMatch: "way maxspeed=50"; }
*[fixme_old] { fixChangeKey: "fixme_old => fixme"; throwOther: "rename"; }
*[x] { set .foo; }
way > node[y] { throwWarning: "child"; }
*[z] { throwWarning: tr("{0}", JOSM_search("z")); }
@supports (min-josm-version: 1) { *[q] { throwWarning: "q"; } }
"#;

    #[test]
    fn parses_matches_fixes_and_skips() {
        let rs = RuleSet::parse("test", RULES);
        assert_eq!(rs.len(), 6);
        assert_eq!(rs.skipped, 2, "a function not known and @supports");
        let (pass, fail, why) = rs.self_test();
        assert_eq!(fail, 0, "{why:?}");
        assert_eq!(pass, 6);

        let (ds, p) = example_object("node playground=old_swing").unwrap();
        let h = &rs.check(&ds, p)[0];
        assert_eq!(h.message, "playground=old_swing is outdated");
        let f = h.fix.as_ref().unwrap();
        assert_eq!(f["playground"].as_deref(), Some("swing"));
        assert_eq!(f["swing:type"].as_deref(), Some("basket"));

        let (ds, p) = example_object("way tracktype=grade2").unwrap();
        let h = &rs.check(&ds, p)[0];
        assert_eq!(h.message, "tracktype without highway");
        assert_eq!(h.fix.as_ref().unwrap()["tracktype"], None);

        let (ds, p) = example_object("node fixme_old=check").unwrap();
        let f = rs.check(&ds, p)[0].fix.clone().unwrap();
        assert_eq!(f["fixme"].as_deref(), Some("check"));
        assert_eq!(f["fixme_old"], None);

        // A child selector: a node of a way.
        let mut ds = DataSet::new();
        let m = |id| mapache_core::Meta { id, version: 1, ..Default::default() };
        let t = ds.make_tags([("y", "1")]);
        let n = ds.load_node(m(1), t.clone(), mapache_core::LatLon::from_degrees(0.0, 0.0));
        let other = ds.load_node(m(2), Default::default(), mapache_core::LatLon::from_degrees(0.0, 0.001));
        ds.load_way(m(3), Default::default(), vec![n, other]);
        let lone = ds.load_node(m(4), t, mapache_core::LatLon::from_degrees(1.0, 0.0));
        ds.finish_load();
        assert!(rs.check(&ds, Prim::Node(n)).iter().any(|h| h.message == "child"));
        assert!(!rs.check(&ds, Prim::Node(lone)).iter().any(|h| h.message == "child"), "not in a way");
    }

    #[test]
    fn fixes_worked_out_for_each_object() {
        let rs = RuleSet::parse(
            "t",
            r#"
*[depth=~/^[0-9]+,[0-9]$/] { throwWarning: "comma"; fixAdd: concat("{0.key}", "=", replace(tag("{0.key}"), ",", ".")); }
*[/^note:[a-z]+$/ =~ /%[0-9A-F]{2}/] { throwWarning: tr("{0} encoded", "{0.key}"); fixAdd: concat("{0.key}", "=", URL_decode(tag("{0.key}"))); }
*[code] { throwWarning: "code"; fixAdd: concat("code=", get(regexp_match("^x(.)$", tag("code")), 1)); }
"#,
        );
        assert_eq!((rs.len(), rs.skipped), (3, 0));
        let fix = |example: &str| {
            let (ds, p) = example_object(example).unwrap();
            rs.check(&ds, p).into_iter().map(|h| (h.message, h.fix)).next()
        };
        let (_, f) = fix("node depth=2,5").unwrap();
        assert_eq!(f.unwrap()["depth"].as_deref(), Some("2.5"));
        // The key the regex found, in the message and the fix.
        let (msg, f) = fix("node note:de=Foo%27s").unwrap();
        assert_eq!(msg, "note:de encoded");
        assert_eq!(f.unwrap()["note:de"].as_deref(), Some("Foo's"));
        assert!(fix("node note:de=Foo").is_none());
        // `''` in `tr()` is a quote (Java's MessageFormat).
        let rs2 = RuleSet::parse("t", r#"*[k] { throwWarning: tr("no ''{0}'' here", "{0.key}"); }"#);
        let (ds, p) = example_object("node k=1").unwrap();
        assert_eq!(rs2.check(&ds, p)[0].message, "no 'k' here");
        // A `tr()` inside a `tr()`; another tag's value in a condition.
        let rs3 = RuleSet::parse("t", r#"*[a][b][a=*b] { throwWarning: tr("{0} is {1}", "{0.key}", tr("the same")); } *[a][b][a!=*b] { throwWarning: "differ"; }"#);
        assert_eq!(rs3.len(), 2);
        let msgs = |e: &str| {
            let (ds, p) = example_object(e).unwrap();
            rs3.check(&ds, p).into_iter().map(|h| h.message).collect::<Vec<_>>()
        };
        assert_eq!(msgs("node a=1 b=1"), ["a is the same"]);
        // An expression of the tags in a message.
        let rs4 = RuleSet::parse("t", r#"*[shop][count(split(";", tag(shop))) > 1] { throwWarning: tr("{0}: {1} shops", concat("shop=", tag("shop")), count(split(";", tag(shop)))); }"#);
        let (ds, p) = example_object("node shop=bakery;butcher").unwrap();
        assert_eq!(rs4.check(&ds, p)[0].message, "shop=bakery;butcher: 2 shops");
        let rs5 = RuleSet::parse("t", r#"*[shop] { throwWarning: "s"; group: tr("{0} inside {1}", "shop", "shop"); }"#);
        assert_eq!(rs5.check(&ds, p)[0].group.as_deref(), Some("shop inside shop"));
        assert_eq!(msgs("node a=1 b=2"), ["differ"]);
        assert!(msgs("node a=1").is_empty());
        // A part that isn't there: a warning, no fix.
        assert_eq!(fix("node code=x1").unwrap().1.unwrap()["code"].as_deref(), Some("1"));
        assert_eq!(fix("node code=y1").unwrap().1, None);
    }

    #[test]
    fn rules_never_fire_on_guesses_or_styling() {
        let rs = RuleSet::parse("t", "way:selected[oneway] { throwWarning: \"a\"; } way[setting(\"s\")] { throwWarning: \"c\"; } way::casing { throwWarning: \"d\"; } node:connection[k] { throwWarning: \"e\"; } way.x > node { throwWarning: \"f\"; }");
        assert_eq!((rs.len(), rs.skipped), (1, 4), "a class on the linked object, too");
    }

    #[test]
    fn classes_set_by_rules_before() {
        let rs = RuleSet::parse(
            "t",
            r#"
way[highway=primary] { set major; }
way[highway=secondary] { set .major; throwWarning: "secondary"; }
way.major[!ref] { throwWarning: "major without ref"; }
way[name]!.major { throwWarning: "named minor road"; }
/* Set by a rule left out: what reads it is left out too, and so on; a
   rule keeps its other selectors. */
way[JOSM_search("x")] { set lonely; }
way[name]!.lonely { throwWarning: "would fire wrongly"; set .chained; }
way.chained { throwWarning: "chained"; }
way[note]!.lonely, way[fixme] { throwWarning: "fixme"; }
"#,
        );
        assert_eq!(rs.len(), 4, "secondary, major without ref, named minor road, fixme");
        assert_eq!(rs.skipped, 3);
        let msgs = |e: &str| {
            let (ds, p) = example_object(e).unwrap();
            rs.check(&ds, p).into_iter().map(|h| h.message).collect::<Vec<_>>()
        };
        assert_eq!(msgs("way highway=primary"), ["major without ref"]);
        assert_eq!(msgs("way highway=secondary ref=A1"), ["secondary"]);
        assert_eq!(msgs("way highway=residential name=X"), ["named minor road"]);
        assert!(msgs("way highway=primary ref=A1 name=X").is_empty());
        assert_eq!(msgs("way fixme=x"), ["fixme"]);
        assert!(msgs("way note=x").is_empty());
        // Turned off, a rule still sets its classes.
        let (ds, p) = example_object("way highway=secondary").unwrap();
        let off = rs.rules().into_iter().find(|r| r.message == "secondary").unwrap().id;
        let hits: Vec<String> = rs.check_some(&ds, p, &|id| id != off).into_iter().map(|h| h.message).collect();
        assert_eq!(hits, ["major without ref"]);
        // Quotes in examples: a value in them, or one standing for inches.
        let (ds, p) = example_object(r#"node name="A B" width=10'5" x=1"#).unwrap();
        let tags: Vec<(&str, &str)> = ds.tag_pairs(p).collect();
        assert_eq!(tags, [("name", "A B"), ("width", "10'5\""), ("x", "1")]);
    }

    #[test]
    fn examples_tried_as_josm_tries_them() {
        // Checking, every rule before sets its classes; trying an example,
        // only those setting a class the rule reads (JOSM's own examples
        // count on it).
        let rs = RuleSet::parse(
            "t",
            r#"
way[piste:type] { set a; }
way.a { set b; throwWarning: "b"; }
way[piste:type]!.b { throwOther: "c"; assertMatch: "way piste:type=nordic"; }
"#,
        );
        let (ds, p) = example_object("way piste:type=nordic").unwrap();
        assert_eq!(rs.check(&ds, p).into_iter().map(|h| h.message).collect::<Vec<_>>(), ["b"]);
        assert_eq!(rs.self_test().1, 0);
        // In the first country a rule asks to be inside of; else at 0°, 0°.
        mapache_mapcss::matching::set_real_places(|_| true);
        let rs = RuleSet::parse("t", r#"*[name=Calle][inside("MX,ES")] { throwWarning: "c"; assertMatch: "way name=Calle"; } *[name=Calle][outside("MX")] { throwWarning: "d"; assertMatch: "node name=Calle"; }"#);
        assert_eq!(rs.self_test(), (2, 0, Vec::new()));
    }

}
