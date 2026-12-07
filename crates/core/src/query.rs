use crate::value::Unit;
use crate::{DataSet, OsmType, Prim};

#[derive(Clone, Debug)]
pub struct Pattern {
    pub written: String,
    pub re: regex::Regex,
}

impl PartialEq for Pattern {
    fn eq(&self, o: &Pattern) -> bool {
        self.written == o.written
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Within {
    Way,
    Relation,
    RelationWhere(Box<Term>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    Has(String),
    Lacks(String),
    Eq(String, Vec<String>),
    Ne(String, Vec<String>),
    NotContains(String, String),
    NotRegex(String, Pattern),
    Contains(String, String),
    Regex(String, Pattern),
    Compare { key: String, abs: bool, op: Op, value: f64, unit: Option<Unit> },
    Type(OsmType),
    Closed,
    Untagged,
    Only(Vec<String>),
    In { within: Within, negated: bool },
    Modified,
    New,
}

fn raw_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let (mut regex, mut escaped) = (false, false);
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if regex {
            cur.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '/' {
                let ends_at = |j: usize| chars.get(j).is_none_or(|n| n.is_whitespace());
                regex = !(ends_at(i + 1) || (chars.get(i + 1) == Some(&'i') && ends_at(i + 2)));
            }
            continue;
        }
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            '/' if !quoted && cur.ends_with('~') => {
                regex = true;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(s: &str) -> String {
    s.replace('"', "")
}

fn find_outside(s: &str, pat: &[char]) -> Option<usize> {
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted && pat.contains(&c) {
            return Some(i);
        }
    }
    None
}

impl Term {
    pub fn parse(word: &str) -> Result<Term, String> {
        let w = word.trim();
        if w.is_empty() {
            return Err("empty condition".into());
        }
        match w {
            "modified" => return Ok(Term::Modified),
            "new" => return Ok(Term::New),
            "closed" => return Ok(Term::Closed),
            "untagged" => return Ok(Term::Untagged),
            _ => {}
        }
        if let Some(ty) = w.strip_prefix("type:") {
            return Ok(Term::Type(OsmType::parse(ty).ok_or_else(|| format!("unknown type: {ty}"))?));
        }
        if let Some(keys) = w.strip_prefix("only:") {
            let keys: Vec<String> = keys.split(',').map(|k| unquote(k.trim())).filter(|k| !k.is_empty()).collect();
            return Ok(Term::Only(keys));
        }
        let (negated, inner) = match (w.strip_prefix("-in:"), w.strip_prefix("in:")) {
            (Some(r), _) => (true, Some(r)),
            (_, Some(r)) => (false, Some(r)),
            _ => (false, None),
        };
        if let Some(r) = inner {
            let within = match r {
                "way" => Within::Way,
                "relation" => Within::Relation,
                r => Within::RelationWhere(Box::new(Term::parse(r)?)),
            };
            return Ok(Term::In { within, negated });
        }
        let empty_key = || format!("empty key in condition {w:?}");
        if let Some(i) = find_outside(w, &['>', '<']) {
            let (k, rest) = w.split_at(i);
            let (op, n) = match rest {
                r if r.starts_with(">=") => (Op::Ge, &r[2..]),
                r if r.starts_with("<=") => (Op::Le, &r[2..]),
                r if r.starts_with('>') => (Op::Gt, &r[1..]),
                r => (Op::Lt, &r[1..]),
            };
            let k = unquote(k.trim());
            let (key, abs) = match k.strip_prefix('|').and_then(|x| x.strip_suffix('|')) {
                Some(inner) => (inner.trim().to_string(), true),
                None => (k, false),
            };
            if key.is_empty() {
                return Err(empty_key());
            }
            let (value, unit) = crate::value::threshold(&unquote(n)).ok_or_else(|| format!("not a number in condition {w:?}"))?;
            return Ok(Term::Compare { key, abs, op, value, unit });
        }
        if let Some(i) = w.find("!=") {
            let (k, v) = (unquote(&w[..i]), &w[i + 2..]);
            if k.is_empty() {
                return Err(empty_key());
            }
            let vs: Vec<String> = if v.starts_with('"') { vec![unquote(v)] } else { v.split('|').map(|x| x.trim().to_string()).collect() };
            return if vs.iter().any(String::is_empty) && vs.len() > 1 { Err(format!("empty value in condition {w:?}")) } else { Ok(Term::Ne(k, vs)) };
        }
        if let Some(i) = find_outside(w, &['~']) {
            let negated = i > 0 && w[..i].ends_with('!');
            let (k, v) = (unquote(&w[..if negated { i - 1 } else { i }]), &w[i + 1..]);
            if k.is_empty() {
                return Err(empty_key());
            }
            if negated {
                return match Term::parse(&format!("{}~{v}", written(&k)))? {
                    Term::Regex(k, pat) => Ok(Term::NotRegex(k, pat)),
                    Term::Contains(k, v) => Ok(Term::NotContains(k, v)),
                    _ => Err(format!("bad condition {w:?}")),
                };
            }
            if let Some(body) = v.strip_prefix('/') {
                let (body, any_case) = match (body.strip_suffix("/i"), body.strip_suffix('/')) {
                    (Some(b), _) => (b, true),
                    (_, Some(b)) => (b, false),
                    _ => return Err(format!("a regular expression ends with / in {w:?}")),
                };
                let re = regex::Regex::new(&if any_case { format!("(?i){body}") } else { body.to_string() }).map_err(|e| format!("bad regular expression in {w:?}: {e}"))?;
                return Ok(Term::Regex(k, Pattern { written: v.to_string(), re }));
            }
            return Ok(Term::Contains(k, unquote(v).to_lowercase()));
        }
        if let Some(i) = find_outside(w, &['=']) {
            let (k, v) = (unquote(&w[..i]), &w[i + 1..]);
            if k.is_empty() {
                return Err(empty_key());
            }
            if k.starts_with('-') {
                return Err(format!("bad condition {w:?}"));
            }
            if v == "*" {
                return Ok(Term::Has(k));
            }
            let vs: Vec<String> = if v.starts_with('"') { vec![unquote(v)] } else { v.split('|').map(|x| x.trim().to_string()).collect() };
            return if vs.iter().any(String::is_empty) { Err(format!("empty value in condition {w:?}")) } else { Ok(Term::Eq(k, vs)) };
        }
        if let Some(k) = w.strip_prefix('-') {
            let k = unquote(k.trim());
            return if k.is_empty() { Err(format!("bad condition {w:?}")) } else { Ok(Term::Lacks(k)) };
        }
        Ok(Term::Has(unquote(w)))
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Term::Has(k) | Term::Lacks(k) | Term::Eq(k, _) | Term::Ne(k, _) | Term::Contains(k, _) | Term::Regex(k, _) | Term::NotContains(k, _) | Term::NotRegex(k, _) | Term::Compare { key: k, .. } => Some(k),
            _ => None,
        }
    }

    pub fn required_key(&self) -> Option<&str> {
        match self {
            Term::Has(k) | Term::Eq(k, _) | Term::Contains(k, _) | Term::Regex(k, _) | Term::Compare { key: k, .. } => Some(k),
            _ => None,
        }
    }

    pub fn holds(&self, ds: &DataSet, p: Prim) -> bool {
        match self {
            Term::Has(k) => ds.tag(p, k).is_some(),
            Term::Lacks(k) => ds.tag(p, k).is_none(),
            Term::Eq(k, vs) => ds.tag(p, k).is_some_and(|v| vs.iter().any(|x| x == v)),
            Term::Ne(k, vs) => ds.tag(p, k).is_none_or(|v| !vs.iter().any(|x| x == v)),
            Term::NotContains(k, v) => !ds.tag(p, k).is_some_and(|x| x.to_lowercase().contains(v.as_str())),
            Term::NotRegex(k, pat) => !ds.tag(p, k).is_some_and(|x| pat.re.is_match(x)),
            Term::Contains(k, v) => ds.tag(p, k).is_some_and(|x| x.to_lowercase().contains(v.as_str())),
            Term::Regex(k, pat) => ds.tag(p, k).is_some_and(|x| pat.re.is_match(x)),
            Term::Compare { key, abs, op, value, unit } => {
                let Some(n) = ds.tag(p, key).and_then(|v| crate::value::number(v, *unit)) else { return false };
                let n = if *abs { n.abs() } else { n };
                match op {
                    Op::Gt => n > *value,
                    Op::Ge => n >= *value,
                    Op::Lt => n < *value,
                    Op::Le => n <= *value,
                }
            }
            Term::Type(ty) => ds.osm_id(p).kind == *ty,
            Term::Closed => matches!(p, Prim::Way(w) if ds.way(w).is_closed()),
            Term::Untagged => ds.tags(p).is_empty(),
            Term::Only(keys) => ds.tags(p).iter().all(|(k, _)| keys.iter().any(|x| x == ds.str(*k))),
            Term::In { within, negated } => {
                let inside = match within {
                    Within::Way => matches!(p, Prim::Node(n) if !ds.is_standalone(n)),
                    Within::Relation => ds.relations_of(p).iter().any(|&r| ds.is_live(Prim::Relation(r))),
                    Within::RelationWhere(t) => ds.relations_of(p).iter().any(|&r| ds.is_live(Prim::Relation(r)) && t.holds(ds, Prim::Relation(r))),
                };
                inside != *negated
            }
            Term::Modified => {
                let edited = |q: Prim| ds.meta(q).is_edited();
                edited(p) || matches!(p, Prim::Way(w) if ds.way(w).nodes.iter().any(|&n| edited(Prim::Node(n))))
            }
            Term::New => ds.meta(p).is_new(),
        }
    }
}

fn written(s: &str) -> String {
    if s.is_empty() || s.contains(|c: char| c.is_whitespace() || "\"|=~<>!".contains(c)) { format!("\"{s}\"") } else { s.to_string() }
}

impl std::fmt::Display for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Term::Has(k) => write!(f, "{}", written(k)),
            Term::Lacks(k) => write!(f, "-{}", written(k)),
            Term::Eq(k, vs) if vs.len() == 1 => write!(f, "{}={}", written(k), written(&vs[0])),
            Term::Eq(k, vs) => write!(f, "{}={}", written(k), vs.join("|")),
            Term::Ne(k, vs) if vs.len() == 1 => write!(f, "{}!={}", written(k), written(&vs[0])),
            Term::Ne(k, vs) => write!(f, "{}!={}", written(k), vs.join("|")),
            Term::NotContains(k, v) => write!(f, "{}!~{}", written(k), written(v)),
            Term::NotRegex(k, pat) => write!(f, "{}!~{}", written(k), pat.written),
            Term::Contains(k, v) => write!(f, "{}~{}", written(k), written(v)),
            Term::Regex(k, pat) => write!(f, "{}~{}", written(k), pat.written),
            Term::Compare { key, abs, op, value, unit } => {
                let key = if *abs { format!("|{key}|") } else { key.clone() };
                let op = match op {
                    Op::Gt => ">",
                    Op::Ge => ">=",
                    Op::Lt => "<",
                    Op::Le => "<=",
                };
                let n = |x: f64| {
                    let s = format!("{x:.4}");
                    let s = s.trim_end_matches('0').trim_end_matches('.');
                    if s.is_empty() || s == "-" { "0".to_string() } else { s.to_string() }
                };
                let value = match unit {
                    None => n(*value),
                    Some(Unit::Ratio) => format!("{}%", n(value * 100.0)),
                    Some(Unit::Metre) => format!("{}m", n(*value)),
                    Some(Unit::Kmh) => format!("{}km/h", n(*value)),
                    Some(Unit::Tonne) => format!("{}t", n(*value)),
                    Some(Unit::Degree) => format!("{}°", n(*value)),
                };
                write!(f, "{key}{op}{value}")
            }
            Term::Type(ty) => write!(f, "type:{}", ty.name()),
            Term::Closed => write!(f, "closed"),
            Term::Untagged => write!(f, "untagged"),
            Term::Only(keys) => write!(f, "only:{}", keys.join(",")),
            Term::In { within, negated } => {
                let neg = if *negated { "-" } else { "" };
                match within {
                    Within::Way => write!(f, "{neg}in:way"),
                    Within::Relation => write!(f, "{neg}in:relation"),
                    Within::RelationWhere(t) => write!(f, "{neg}in:{t}"),
                }
            }
            Term::Modified => write!(f, "modified"),
            Term::New => write!(f, "new"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    groups: Vec<Vec<Term>>,
}

impl Query {
    pub fn parse(s: &str) -> Result<Query, String> {
        let mut groups = vec![Vec::new()];
        for t in raw_words(s) {
            if t == "|" || t == "OR" {
                groups.push(Vec::new());
                continue;
            }
            groups.last_mut().unwrap().push(Term::parse(&t)?);
        }
        if groups.iter().any(Vec::is_empty) {
            return Err(if groups.len() == 1 { "empty query".into() } else { "empty alternative around |".into() });
        }
        Ok(Query { groups })
    }

    pub fn groups(&self) -> &[Vec<Term>] {
        &self.groups
    }

    pub fn asks_edits(&self) -> bool {
        self.groups.iter().flatten().any(|t| *t == Term::Modified)
    }

    pub fn asks_local(&self) -> bool {
        self.groups.iter().flatten().any(|t| matches!(t, Term::Modified | Term::New))
    }

    pub fn looks_like_query(s: &str) -> bool {
        s.contains('=') || s.contains('~') || ["type:", "in:", "-in:", "only:"].iter().any(|p| s.starts_with(p))
    }

    pub fn matches(&self, ds: &DataSet, p: Prim) -> bool {
        self.groups.iter().any(|g| g.iter().all(|t| t.holds(ds, p)))
    }

    pub fn run(&self, ds: &DataSet) -> Vec<Prim> {
        let types: Vec<Option<OsmType>> = self.groups.iter().map(|g| g.iter().find_map(|t| if let Term::Type(ty) = t { Some(*ty) } else { None })).collect();
        let only = match types.first() {
            Some(&Some(t)) if types.iter().all(|x| *x == Some(t)) => Some(t),
            _ => None,
        };
        let mut out = Vec::new();
        let want = |ty| only.is_none_or(|o| o == ty);
        if want(OsmType::Node) {
            out.extend(ds.node_indices().map(Prim::Node).filter(|&p| ds.is_live(p) && self.matches(ds, p)));
        }
        if want(OsmType::Way) {
            out.extend(ds.way_indices().map(Prim::Way).filter(|&p| ds.is_live(p) && self.matches(ds, p)));
        }
        if want(OsmType::Relation) {
            out.extend(ds.relation_indices().map(Prim::Relation).filter(|&p| ds.is_live(p) && self.matches(ds, p)));
        }
        out
    }
}

impl Query {
    pub fn to_overpass(&self, area: &str) -> Result<String, String> {
        let q = crate::text::escape_quotes;
        let bb = format!("({area})");
        let mut statements = String::new();
        for g in &self.groups {
            let ty = g.iter().find_map(|t| if let Term::Type(ty) = t { Some(ty.name()) } else { None }).unwrap_or("nwr");
            let mut filters = String::new();
            for t in g {
                let cant = || Err(format!("{t} can't be asked of Overpass"));
                filters.push_str(&match t {
                    Term::Has(k) => format!("[\"{}\"]", q(k)),
                    Term::Lacks(k) => format!("[!\"{}\"]", q(k)),
                    Term::Eq(k, vs) if vs.len() == 1 => format!("[\"{}\"=\"{}\"]", q(k), q(&vs[0])),
                    Term::Eq(k, vs) => format!("[\"{}\"~\"^({})$\"]", q(k), q(&vs.iter().map(|v| regex_literal(v)).collect::<Vec<_>>().join("|"))),
                    Term::Ne(k, vs) if vs.len() == 1 => format!("[\"{}\"!=\"{}\"]", q(k), q(&vs[0])),
                    Term::Ne(k, vs) => format!("[\"{}\"!~\"^({})$\"]", q(k), q(&vs.iter().map(|v| regex_literal(v)).collect::<Vec<_>>().join("|"))),
                    Term::NotContains(k, v) => format!("[\"{}\"!~\"{}\",i]", q(k), q(&regex_literal(v))),
                    Term::NotRegex(k, pat) => {
                        let body = pat.re.as_str();
                        match body.strip_prefix("(?i)") {
                            Some(b) => format!("[\"{}\"!~\"{}\",i]", q(k), q(b)),
                            None => format!("[\"{}\"!~\"{}\"]", q(k), q(body)),
                        }
                    }
                    Term::Contains(k, v) => format!("[\"{}\"~\"{}\",i]", q(k), q(&regex_literal(v))),
                    Term::Regex(k, pat) => {
                        let body = pat.re.as_str();
                        match body.strip_prefix("(?i)") {
                            Some(b) => format!("[\"{}\"~\"{}\",i]", q(k), q(b)),
                            None => format!("[\"{}\"~\"{}\"]", q(k), q(body)),
                        }
                    }
                    Term::Compare { key, abs: false, op, value, unit: None } => {
                        let op = match op {
                            Op::Gt => ">",
                            Op::Ge => ">=",
                            Op::Lt => "<",
                            Op::Le => "<=",
                        };
                        format!("[\"{}\"](if:number(t[\"{}\"]){op}{value})", q(key), q(key))
                    }
                    Term::Closed => "(if:is_closed())".to_string(),
                    Term::Untagged => "(if:count_tags()==0)".to_string(),
                    Term::Compare { .. } | Term::Only(_) | Term::In { .. } => return cant(),
                    Term::Type(_) | Term::Modified | Term::New => String::new(),
                });
            }
            statements.push_str(&format!("  {ty}{filters}{bb};\n"));
        }
        Ok(format!("[out:xml][timeout:120];\n(\n{statements});\n(._;>;);\nout meta;"))
    }
}

impl Query {
    pub fn to_mapcss(&self, kind: Option<&str>) -> Result<Vec<String>, String> {
        let q = crate::text::escape_quotes;
        self.groups
            .iter()
            .map(|g| {
                let ty = g.iter().find_map(|t| if let Term::Type(ty) = t { Some(ty.name()) } else { None }).or(kind).unwrap_or("*");
                let mut sel = ty.to_string();
                for t in g {
                    sel.push_str(&match t {
                        Term::Has(k) => format!("[\"{}\"]", q(k)),
                        Term::Lacks(k) => format!("[!\"{}\"]", q(k)),
                        Term::Eq(k, vs) if vs.len() == 1 => format!("[\"{}\"=\"{}\"]", q(k), q(&vs[0])),
                        Term::Eq(k, vs) => format!("[\"{}\"=~/^({})$/]", q(k), vs.iter().map(|v| regex_literal(v)).collect::<Vec<_>>().join("|").replace('/', "\\/")),
                        Term::Ne(k, vs) if vs.len() == 1 => format!("[\"{}\"!=\"{}\"]", q(k), q(&vs[0])),
                        Term::Ne(k, vs) => format!("[\"{}\"!~/^({})$/]", q(k), vs.iter().map(|v| regex_literal(v)).collect::<Vec<_>>().join("|").replace('/', "\\/")),
                        Term::NotContains(k, v) => format!("[\"{}\"!~/(?i){}/]", q(k), regex_literal(v).replace('/', "\\/")),
                        Term::NotRegex(k, pat) => format!("[\"{}\"!~/{}/]", q(k), pat.re.as_str().replace('/', "\\/")),
                        Term::Contains(k, v) => format!("[\"{}\"=~/(?i){}/]", q(k), regex_literal(v).replace('/', "\\/")),
                        Term::Regex(k, pat) => format!("[\"{}\"=~/{}/]", q(k), pat.re.as_str().replace('/', "\\/")),
                        Term::Compare { key, abs: false, op, value, unit: None } => {
                            let op = match op {
                                Op::Gt => ">",
                                Op::Ge => ">=",
                                Op::Lt => "<",
                                Op::Le => "<=",
                            };
                            format!("[\"{}\"{op}{value}]", q(key))
                        }
                        Term::Closed => ":closed".to_string(),
                        Term::Untagged => ":untagged".to_string(),
                        Term::Compare { .. } | Term::Only(_) | Term::In { .. } => return Err(format!("{t} can't be said in MapCSS")),
                        Term::Type(_) | Term::Modified | Term::New => String::new(),
                    });
                }
                Ok(sel)
            })
            .collect()
    }
}

fn regex_literal(s: &str) -> String {
    s.chars().flat_map(|c| if "\\.^$|?*+()[]{}".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_object_read_from_a_file_is_modified() {
        let mut ds = DataSet::new();
        let n = ds.load_node(crate::Meta { id: -1, ..Default::default() }, Default::default(), crate::LatLon::from_degrees(0.0, 0.0));
        ds.finish_load();
        assert!(!ds.meta(Prim::Node(n)).is_modified(), "no flag from the file");
        assert_eq!(Query::parse("modified").unwrap().run(&ds), [Prim::Node(n)]);
    }

    #[test]
    fn mapcss_from_a_query() {
        let q = Query::parse(r#"highway=bus_stop | building -addr:housenumber type:way | name~"st. ana""#).unwrap();
        assert_eq!(q.to_mapcss(Some("node")).unwrap(), [r#"node["highway"="bus_stop"]"#, r#"way["building"][!"addr:housenumber"]"#, r#"node["name"=~/(?i)st\. ana/]"#]);
        assert_eq!(Query::parse("amenity").unwrap().to_mapcss(None).unwrap(), [r#"*["amenity"]"#]);
    }

    #[test]
    fn overpass_from_a_query() {
        let ql = Query::parse(r#"highway=bus_stop | building -addr:housenumber type:way | name~"st. ana""#).unwrap().to_overpass("{{bbox}}").unwrap();
        assert_eq!(
            ql,
            r#"[out:xml][timeout:120];
(
  nwr["highway"="bus_stop"]({{bbox}});
  way["building"][!"addr:housenumber"]({{bbox}});
  nwr["name"~"st\\. ana",i]({{bbox}});
);
(._;>;);
out meta;"#
        );
    }

    #[test]
    fn what_was_edited() {
        use crate::{Edit, LatLon, Meta};
        let mut ds = DataSet::new();
        let n: Vec<_> = (0..3).map(|i| ds.load_node(Meta { id: i + 1, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, i as f64 * 0.001))).collect();
        let t = ds.make_tags([("highway", "residential")]);
        let road = ds.load_way(Meta { id: 10, version: 1, ..Default::default() }, t.clone(), vec![n[0], n[1]]);
        let other = ds.load_way(Meta { id: 11, version: 1, ..Default::default() }, t, vec![n[1], n[2]]);
        ds.finish_load();
        let q = Query::parse("modified").unwrap();
        assert!(q.run(&ds).is_empty(), "nothing edited");
        ds.apply_all(vec![Edit::Coord { node: n[0], coord: LatLon::from_degrees(0.0001, 0.0) }]);
        let p = ds.alloc_node(LatLon::from_degrees(1.0, 1.0));
        let e = ds.create_edit(Prim::Node(p));
        ds.apply_all(vec![e]);
        let got = q.run(&ds);
        assert!(got.contains(&Prim::Node(n[0])) && got.contains(&Prim::Way(road)) && got.contains(&Prim::Node(p)));
        assert!(!got.contains(&Prim::Way(other)) && !got.contains(&Prim::Node(n[2])));
        assert_eq!(Query::parse("new").unwrap().run(&ds), [Prim::Node(p)]);
    }

    #[test]
    fn parses_terms() {
        let q = Query::parse(r#"highway=residential name~"main st" -oneway type:way"#).unwrap();
        assert_eq!(q.groups[0].len(), 4);
        assert_eq!(q.groups[0][1], Term::Contains("name".into(), "main st".into()));
        assert_eq!(q.groups[0][0], Term::Eq("highway".into(), vec!["residential".into()]));
        assert!(Query::parse("  ").is_err());
        assert_eq!(Query::parse("landuse | natural OR leisure=park").unwrap().groups.len(), 3);
        assert!(Query::parse("landuse |").is_err());
        assert!(Query::looks_like_query("building=yes"));
        assert!(!Query::looks_like_query("orthogonalize"));
    }
}

#[cfg(test)]
mod language_tests {
    use super::*;
    use crate::testkit::Builder;

    #[test]
    fn terms_read_and_written() {
        for w in ["highway=footway|path", "kerb", "-name", "|incline|>8%", "width<=1.2m", "lanes>2", "maxspeed<30km/h", "incline>=0", "ref~/^A-?\\d+$/i", "name~main", "type:way", "closed", "untagged", "only:type,name", "in:way", "-in:relation", "in:type=route", "name!=Main", "surface!=asphalt|concrete", "name!~main", "ref!~/^A/i", r#"turn:lanes="left|through""#, r#"name="Main Street""#] {
            assert_eq!(Term::parse(w).unwrap().to_string(), w, "{w}");
        }
        assert_eq!(Term::parse(r#"turn:lanes="left|through""#).unwrap(), Term::Eq("turn:lanes".into(), vec!["left|through".into()]));
        assert_eq!(Term::parse("highway=a|b").unwrap(), Term::Eq("highway".into(), vec!["a".into(), "b".into()]));
        assert_eq!(Term::parse("|incline|>8%").unwrap(), Term::Compare { key: "incline".into(), abs: true, op: Op::Gt, value: 0.08, unit: Some(Unit::Ratio) });
        for bad in ["k=", "=v", "-", "-k=v", "k~/x", "k~/(/", "incline>steep", "type:area", ">3", ""] {
            assert!(Term::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_each_term_holds_for() {
        let mut b = Builder::new();
        let n: Vec<_> = (0..4).map(|i| b.node(0.0, i as f64 * 0.001, &[])).collect();
        let alone = b.node(1.0, 1.0, &[]);
        let ring = b.way(&[n[0], n[1], n[2], n[0]], &[("building", "yes")]);
        let road = b.way(&[n[2], n[3]], &[("highway", "primary"), ("maxspeed", "50 mph"), ("ref", "A-7"), ("incline", "-10%")]);
        let route = b.rel(&[(Prim::Way(road), "")], &[("type", "route"), ("route", "bus")]);
        let mp = b.rel(&[(Prim::Way(ring), "outer")], &[("type", "multipolygon")]);
        let ds = b.done();
        let q = |s: &str| Query::parse(s).unwrap().run(&ds);
        let (ring, road, route, mp) = (Prim::Way(ring), Prim::Way(road), Prim::Relation(route), Prim::Relation(mp));
        assert_eq!(q("highway=primary|secondary"), [road]);
        assert!(q("maxspeed>70").is_empty(), "50 mph read with no unit asked: not a number");
        assert_eq!(q("maxspeed>70km/h"), [road], "50 mph is 80 km/h");
        assert_eq!(q("|incline|>8%"), [road]);
        assert_eq!(q("ref~/^A-?\\d+$/"), [road]);
        assert_eq!(q("highway highway!=secondary|primary"), Vec::<Prim>::new());
        assert_eq!(q("highway!=secondary|tertiary type:way"), [ring, road], "a missing key holds");
        assert_eq!(q("type:way ref!~/^A/"), [ring]);
        assert_eq!(q("type:way ref!~a-"), [ring], "any case");
        assert_eq!(q("ref~/^A -?/ | maxspeed~/^\\d+ ?MPH$/i highway"), [road]);
        assert_eq!(Query::parse("name~/a b/i highway").unwrap().groups()[0].len(), 2);
        assert_eq!(Query::parse("name~/a\\/ b/ x~/c/d/").unwrap().groups()[0].iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["name~/a\\/ b/", "x~/c/d/"]);
        assert!(q("ref~/^a/").is_empty() && q("ref~/^a/i") == [road]);
        assert_eq!(q("closed"), [ring]);
        assert_eq!(q("in:type=route"), [road]);
        assert_eq!(q("in:relation type:way"), [ring, road]);
        assert_eq!(q("type:node -in:way"), [Prim::Node(alone)]);
        assert!(q("untagged type:node").contains(&Prim::Node(alone)));
        assert_eq!(q("type=multipolygon only:type"), [mp]);
        assert_eq!(q("type=route only:type"), Vec::<Prim>::new());
        assert!(q("type:relation").contains(&route));
    }

    #[test]
    fn what_overpass_and_mapcss_cant_say() {
        let q = Query::parse("highway=a|b maxspeed>50 closed").unwrap();
        assert_eq!(q.to_mapcss(Some("way")).unwrap(), [r#"way["highway"=~/^(a|b)$/]["maxspeed">50]:closed"#]);
        assert!(q.to_overpass("{{bbox}}").unwrap().contains(r#"  nwr["highway"~"^(a|b)$"]["maxspeed"](if:number(t["maxspeed"])>50)(if:is_closed())({{bbox}});"#));
        for s in ["in:way", "only:name", "width>2m", "|incline|>8%"] {
            let q = Query::parse(s).unwrap();
            assert!(q.to_mapcss(None).is_err() && q.to_overpass("{{bbox}}").is_err(), "{s}");
        }
    }
}

#[cfg(test)]
mod count_tests {
    use crate::{DataSet, LatLon, Meta};

    #[test]
    fn value_and_key_counts() {
        let mut ds = DataSet::new();
        for (i, v) in ["residential", "residential", "service"].iter().enumerate() {
            let t = ds.make_tags([("highway", *v)]);
            ds.load_node(Meta { id: i as i64 + 1, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0));
        }
        let t = ds.make_tags([("name", "x")]);
        ds.load_node(Meta { id: 9, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0));
        ds.finish_load();
        assert_eq!(ds.value_counts("highway"), vec![("residential".to_string(), 2), ("service".to_string(), 1)]);
        assert_eq!(ds.key_counts()[0], ("highway".to_string(), 3));
        assert!(ds.value_counts("nope").is_empty());
    }
}
