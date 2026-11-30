//! Selectors and their conditions, parsed: `way[highway=primary]|z14-:closed`,
//! `relation[type=route] >[role=stop] node`, `area[landuse] ∈ node`…
//! Anything this doesn't read is an `Err`: the caller skips the rule and
//! counts it, never applying half of it.

use regex::Regex;

use crate::text::unquote;

/// The objects a selector is about. `Area` is a closed way or a
/// multipolygon (or boundary) relation, as in JOSM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Node,
    Way,
    Area,
    Relation,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumOp {
    Gt,
    Lt,
    Ge,
    Le,
}

/// One condition on an object.
#[derive(Clone, Debug)]
pub enum Cond {
    Has(String),
    Lacks(String),
    Eq(String, String),
    Ne(String, String),
    Prefix(String, String),
    Suffix(String, String),
    Contains(String, String),
    /// `=~` (false) or `!~` (true).
    Regex(String, Regex, bool),
    /// `~=`: one of the `;` list's values (trimmed).
    ListHas(String, String),
    Num(String, NumOp, f64),
    /// `[k?]`: yes, true or 1.
    Truthy(String),
    /// `[k?!]`: no, false or 0.
    Falsy(String),
    /// `.name` (false) or `!.name` (true): a class set by another rule.
    Class(String, bool),
    /// A closed way or an area relation.
    Closed,
    New,
    Modified,
    Tagged,
    Untagged,
    /// A node shared by several ways.
    Connection,
    /// A node in no way.
    Unconnected,
    /// A pseudo-class the map doesn't track, taken as its usual value
    /// (only with `Options::approximate`).
    Const(bool),
    /// `[/re/]`: some key matches (or, negated, none does).
    KeyRegex(Regex, bool),
    /// A closed way going clockwise (true) or the other way.
    Clockwise(bool),
    /// `[setting("name")]`: a style option, with its current value.
    Setting(String, bool),
    Not(Box<Cond>),
}

impl Cond {
    /// The key it is about, for `{0.key}` in messages.
    pub fn key(&self) -> Option<&str> {
        match self {
            Cond::Has(k)
            | Cond::Lacks(k)
            | Cond::Eq(k, _)
            | Cond::Ne(k, _)
            | Cond::Prefix(k, _)
            | Cond::Suffix(k, _)
            | Cond::Contains(k, _)
            | Cond::Regex(k, _, _)
            | Cond::ListHas(k, _)
            | Cond::Num(k, _, _)
            | Cond::Truthy(k)
            | Cond::Falsy(k) => Some(k),
            _ => None,
        }
    }

    /// A key the object must have for it to hold (to index rules by).
    pub fn required_key(&self) -> Option<&str> {
        match self {
            Cond::Has(k) | Cond::Eq(k, _) | Cond::Prefix(k, _) | Cond::Suffix(k, _) | Cond::Contains(k, _) | Cond::ListHas(k, _) | Cond::Num(k, _, _) | Cond::Truthy(k) => Some(k),
            Cond::Regex(k, _, false) => Some(k),
            _ => None,
        }
    }
}

/// How the object a selector is about (on the right) relates to the
/// other one (on the left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// `parent > this`: a relation holding it, a way holding the node.
    Child,
    /// `child < this`: one of its nodes or members.
    Parent,
    /// `inner ∈ this` (also `⊆`): an area holding something matching.
    Contains,
    /// `⊈`: an area holding nothing matching.
    ContainsNone,
    /// `outer ⊇ this`: inside an area matching.
    Inside,
    /// `⊉`: inside no area matching.
    InsideNone,
    /// `other ⧉ this`: a way crossing one matching (same layer).
    Crossing,
}

/// A selector: the kind of object, its conditions, the zoom levels it
/// applies at, maybe a link to another object, and its subpart.
#[derive(Clone, Debug)]
pub struct Selector {
    pub kind: Kind,
    pub conds: Vec<Cond>,
    /// Zoom levels (inclusive); (0, 30) when it doesn't say.
    pub zoom: (u8, u8),
    /// `other OP this`, with conditions on the link (`[role=outer]`,
    /// `[index=1]`).
    pub link: Option<(Link, Box<Selector>, Vec<Cond>)>,
    /// `::name`: "default", "*" (every subpart) or a named one.
    pub subpart: String,
}

impl Selector {
    /// Every condition: its own, the linked selector's and the link's.
    pub fn all_conds(&self) -> impl Iterator<Item = &Cond> {
        let linked = self.link.iter().flat_map(|(_, other, link)| other.all_conds().chain(link.iter()).collect::<Vec<_>>());
        self.conds.iter().chain(linked)
    }

    /// Every condition, to change (a style's settings' values).
    pub fn all_conds_mut(&mut self) -> Vec<&mut Cond> {
        let mut out: Vec<&mut Cond> = self.conds.iter_mut().collect();
        if let Some((_, other, link)) = &mut self.link {
            out.extend(other.all_conds_mut());
            out.extend(link.iter_mut());
        }
        out
    }
}

/// How to read what only some readers can use.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Take pseudo-classes the map doesn't track (`:righthandtraffic`,
    /// `:selected`…) as their usual value: fine for drawing, not for a
    /// check (which then refuses the rule).
    pub approximate: bool,
}

/// `|z12-`, `|z-16`, `|z14-17`, `|z15`.
fn parse_zoom(s: &str) -> Option<(u8, u8)> {
    let r = s.strip_prefix('z')?;
    let (a, b) = r.split_once('-').unwrap_or((r, r));
    let lo = if a.is_empty() { 0 } else { a.parse().ok()? };
    let hi = if b.is_empty() { 30 } else { b.parse().ok()? };
    Some((lo, hi))
}

/// `/re/` or `/re/i`.
fn regex_lit(s: &str) -> Result<Regex, String> {
    let inner = s.trim().strip_prefix('/').ok_or("bad regex")?;
    let end = inner.rfind('/').ok_or("bad regex")?;
    let (pat, flags) = (inner[..end].replace("\\/", "/"), &inner[end + 1..]);
    let pat = if flags.contains('i') { format!("(?i){pat}") } else { pat };
    Regex::new(&pat).map_err(|e| e.to_string())
}

/// Where `op` first appears outside quotes and regexes.
fn find_op(c: &str, op: &str) -> Option<usize> {
    let b = c.as_bytes();
    let (mut q, mut re, mut i) = (None, false, 0);
    while i < b.len() {
        match (q, b[i]) {
            (_, b'\\') if q.is_some() || re => i += 1,
            (Some(x), y) if x == y => q = None,
            (Some(_), _) => {}
            (None, b'/') if re => re = false,
            (None, b'/') if c[..i].trim_end().ends_with('~') => re = true,
            (None, b'"' | b'\'') if !re => q = Some(b[i]),
            (None, _) if !re && b[i..].starts_with(op.as_bytes()) => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// One condition inside `[…]`.
pub fn parse_cond(c: &str) -> Result<Cond, String> {
    let c = c.trim();
    let (neg, bare) = match c.strip_prefix('!') {
        Some(r) => (true, r.trim()),
        None => (false, c),
    };
    // `[/re/]`: some key matches; `[!/re/]`: none does.
    if bare.starts_with('/') {
        return Ok(Cond::KeyRegex(regex_lit(bare)?, neg));
    }
    // `[setting("name")]`: a style option of the user's.
    if let Some(name) = bare.strip_prefix("setting(").and_then(|r| r.trim_end().strip_suffix(')')) {
        let c = Cond::Setting(unquote(name.trim()), false);
        return Ok(if neg { Cond::Not(Box::new(c)) } else { c });
    }
    if neg {
        // `[!k?]`: not true (also when there is no k).
        if let Some(k) = bare.strip_suffix('?') {
            return Ok(Cond::Not(Box::new(Cond::Truthy(unquote(k)))));
        }
        if ["=", "<", ">", "~", "("].iter().any(|op| find_op(bare, op).is_some()) {
            return Err(format!("negated comparison [{c}]"));
        }
        return Ok(Cond::Lacks(unquote(bare)));
    }
    if let Some(k) = c.strip_suffix("?!") {
        return Ok(Cond::Falsy(unquote(k)));
    }
    if let Some(k) = c.strip_suffix('?') {
        return Ok(Cond::Truthy(unquote(k)));
    }
    // Operators, longest first.
    for op in ["=~", "!~", "!=", "^=", "$=", "*=", ">=", "<=", "~=", "=", ">", "<"] {
        let Some(at) = find_op(c, op) else { continue };
        let k = c[..at].trim();
        // Functions (`tag()`, `count()`…) aren't read.
        if k.contains('(') {
            return Err(format!("function in [{c}]"));
        }
        let k = unquote(k);
        let v = c[at + op.len()..].trim();
        // `[a=*b]` compares with another tag's value: not read.
        if v.starts_with('*') && op != "*=" {
            return Err(format!("tag reference in [{c}]"));
        }
        return Ok(match op {
            "=~" | "!~" => Cond::Regex(k, regex_lit(v)?, op == "!~"),
            "!=" => Cond::Ne(k, unquote(v)),
            "^=" => Cond::Prefix(k, unquote(v)),
            "$=" => Cond::Suffix(k, unquote(v)),
            "*=" => Cond::Contains(k, unquote(v)),
            "~=" => Cond::ListHas(k, unquote(v)),
            "=" => Cond::Eq(k, unquote(v)),
            _ => {
                let n: f64 = unquote(v).parse().map_err(|_| format!("not a number in [{c}]"))?;
                Cond::Num(k, match op { ">" => NumOp::Gt, "<" => NumOp::Lt, ">=" => NumOp::Ge, _ => NumOp::Le }, n)
            }
        });
    }
    if c.contains('(') {
        return Err(format!("function in [{c}]"));
    }
    Ok(Cond::Has(unquote(c)))
}

/// The link operators.
const OPS: [char; 8] = ['>', '<', '∈', '⊆', '⊇', '⊈', '⊉', '⧉'];

/// One selector, maybe linked to another: `parent > child`,
/// `child < parent`, `inner ∈ area`, `area ⊇ inner`, `way ⧉ way`…, with
/// conditions on the link (`>[role=x]`).
pub fn parse_selector(s: &str, opts: Options) -> Result<Selector, String> {
    // `relation way` (or `relation[…]way`): the same as `relation > way`.
    let s = with_descendants(s.trim());
    let s = s.as_str();
    // The last operator outside brackets splits the two.
    let (mut depth, mut split, mut q) = (0, None, None);
    for (i, c) in s.char_indices() {
        match (q, c) {
            (Some(x), y) if x == y => q = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => q = Some(c),
            (None, '[') => depth += 1,
            (None, ']') => depth -= 1,
            (None, c) if depth == 0 && OPS.contains(&c) => split = Some((i, c)),
            _ => {}
        }
    }
    let Some((at, op)) = split else { return parse_simple(s, opts) };
    let kind = match op {
        '>' => Link::Child,
        '<' => Link::Parent,
        '∈' | '⊆' => Link::Contains,
        '⊈' => Link::ContainsNone,
        '⊇' => Link::Inside,
        '⊉' => Link::InsideNone,
        _ => Link::Crossing,
    };
    let parent = parse_selector(s[..at].trim(), opts)?;
    if parent.link.is_some() {
        return Err(format!("more than one link in \"{}\"", s.chars().take(70).collect::<String>()));
    }
    // Link conditions right after the operator, then the object itself.
    let mut rest = s[at + op.len_utf8()..].trim_start();
    let mut link = Vec::new();
    while let Some(r) = rest.strip_prefix('[') {
        let end = r.find(']').ok_or("unclosed [")?;
        let c = parse_cond(&r[..end])?;
        match &c {
            Cond::Eq(k, _) | Cond::Ne(k, _) | Cond::Has(k) | Cond::Lacks(k) | Cond::Regex(k, _, _) if k == "role" => link.push(c),
            // The child's place in its parent (1 first; -1 last).
            Cond::Eq(k, _) | Cond::Ne(k, _) | Cond::Num(k, _, _) if k == "index" => link.push(c),
            Cond::Setting(..) => link.push(c),
            Cond::Not(inner) if matches!(**inner, Cond::Setting(..)) => link.push(c),
            _ => return Err(format!("link conditions other than role in \"{}\"", s.chars().take(70).collect::<String>())),
        }
        rest = r[end + 1..].trim_start();
    }
    let mut child = parse_simple(rest, opts)?;
    child.link = Some((kind, Box::new(parent), link));
    Ok(child)
}

/// `A B` and `A[…]B` (a selector right after another, no operator) as
/// `A > B`, the way JOSM reads them.
fn with_descendants(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    let (mut depth, mut q) = (0, None);
    let mut prev_sig: Option<char> = None;
    let mut gap = false;
    // Only link conditions (`>[role=x]`) since the last operator.
    let mut on_link = false;
    let starts_kind = |rest: &str| {
        ["node", "way", "area", "relation", "line", "*"].iter().any(|k| rest.strip_prefix(k).is_some_and(|r| r.chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'))))
    };
    for (i, c) in s.char_indices() {
        match (q, c) {
            (Some(x), y) if x == y => q = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => q = Some(c),
            (None, '[') => depth += 1,
            (None, ']') => depth -= 1,
            _ => {}
        }
        if q.is_none() && depth == 0 && !c.is_whitespace() {
            let after_selector = match prev_sig {
                Some(']') => true,
                Some(p) => gap && !OPS.contains(&p) && p != ',',
                None => false,
            };
            if after_selector && !on_link && starts_kind(&s[i..]) && c != '[' {
                out.push_str(" > ");
            }
            match c {
                c if OPS.contains(&c) || c == ',' => on_link = true,
                '[' | ']' => {}
                _ => on_link = false,
            }
        }
        if !c.is_whitespace() {
            prev_sig = if depth == 0 || c == '[' { Some(c) } else { prev_sig };
            gap = false;
        } else if depth == 0 && q.is_none() {
            gap = true;
        }
        out.push(c);
    }
    out
}

/// One selector without links, e.g. `way[highway=primary]|z14-:closed`.
fn parse_simple(s: &str, opts: Options) -> Result<Selector, String> {
    let s = s.trim();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'*') {
        i += 1;
    }
    let kind = match &s[..i] {
        "node" => Kind::Node,
        "way" | "line" => Kind::Way,
        "area" => Kind::Area,
        "relation" => Kind::Relation,
        "*" => Kind::Any,
        other => return Err(format!("selector \"{other}\" in \"{}\"", s.chars().take(60).collect::<String>())),
    };
    let mut sel = Selector { kind, conds: Vec::new(), zoom: (0, 30), link: None, subpart: "default".into() };
    let name_at = |from: usize, extra: &[char]| -> String { s[from..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || extra.contains(c)).collect() };
    while i < b.len() {
        match b[i] {
            b'[' => {
                // Up to the matching ], past strings and regexes.
                let mut j = i + 1;
                let (mut q, mut re) = (None, false);
                while j < b.len() {
                    match (q, b[j]) {
                        (Some(_), b'\\') => j += 1,
                        (Some(x), y) if x == y => q = None,
                        (Some(_), _) => {}
                        (None, b'"' | b'\'') if !re => q = Some(b[j]),
                        (None, b'/') if re || s[i..j].contains('~') || s[i + 1..j].trim_start_matches('!').trim().is_empty() => re = !re,
                        (None, b'\\') => j += 1,
                        (None, b']') if !re => break,
                        _ => {}
                    }
                    j += 1;
                }
                if j >= b.len() {
                    return Err("unclosed [".into());
                }
                sel.conds.push(parse_cond(&s[i + 1..j])?);
                i = j + 1;
            }
            b'|' => {
                let st = i + 1;
                let mut j = st;
                while j < b.len() && !matches!(b[j], b'[' | b':' | b'.' | b'!') {
                    j += 1;
                }
                sel.zoom = parse_zoom(s[st..j].trim()).ok_or("bad zoom range")?;
                i = j;
            }
            b':' if b.get(i + 1) == Some(&b':') => {
                let name = name_at(i + 2, &['*']);
                if name.is_empty() {
                    return Err("empty subpart".into());
                }
                i += 2 + name.len();
                sel.subpart = name;
            }
            b':' => {
                let name = name_at(i + 1, &[]);
                sel.conds.push(pseudo(&name, opts)?);
                i += 1 + name.len();
            }
            b'!' if b.get(i + 1) == Some(&b':') => {
                let name = name_at(i + 2, &[]);
                sel.conds.push(Cond::Not(Box::new(pseudo(&name, opts)?)));
                i += 2 + name.len();
            }
            b'!' if b.get(i + 1) == Some(&b'.') => {
                let name = name_at(i + 2, &[]);
                i += 2 + name.len();
                sel.conds.push(Cond::Class(name, true));
            }
            b'.' => {
                let name = name_at(i + 1, &[]);
                i += 1 + name.len();
                sel.conds.push(Cond::Class(name, false));
            }
            c if c.is_ascii_whitespace() || c == b'>' || c == b'<' => return Err(format!("child selectors in \"{}\"", s.chars().take(70).collect::<String>())),
            _ => return Err(format!("unexpected \"{}\"", String::from_utf8_lossy(&b[i..]))),
        }
    }
    Ok(sel)
}

fn pseudo(name: &str, opts: Options) -> Result<Cond, String> {
    Ok(match name {
        "closed" | "closed2" | "area" => Cond::Closed,
        "new" => Cond::New,
        "modified" => Cond::Modified,
        "tagged" => Cond::Tagged,
        "untagged" => Cond::Untagged,
        "connection" => Cond::Connection,
        "unconnected" => Cond::Unconnected,
        "clockwise" => Cond::Clockwise(true),
        "anticlockwise" => Cond::Clockwise(false),
        // Mapache checks what it holds, as if all of it were downloaded.
        "completely_downloaded" | "in-downloaded-area" => Cond::Const(true),
        "righthandtraffic" if opts.approximate => Cond::Const(true),
        "lefthandtraffic" | "selected" | "hover" | "sameTags" | "unclosed_multipolygon" if opts.approximate => Cond::Const(false),
        other => return Err(format!("pseudo-class :{other}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(s: &str) -> Selector {
        parse_selector(s, Options::default()).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    #[test]
    fn conditions() {
        assert!(matches!(parse_cond("name=\"a>=b\""), Ok(Cond::Eq(k, v)) if k == "name" && v == "a>=b"), "an operator inside quotes is text");
        assert!(matches!(parse_cond("name=\"x^=y\""), Ok(Cond::Eq(_, v)) if v == "x^=y"));
        assert!(matches!(parse_cond("k=~/a=b|c\\/d/i"), Ok(Cond::Regex(k, re, false)) if k == "k" && re.is_match("C/D")));
        assert!(matches!(parse_cond("cuisine~=pizza"), Ok(Cond::ListHas(..))));
        assert!(matches!(parse_cond("width>=\"5\""), Ok(Cond::Num(_, NumOp::Ge, n)) if n == 5.0));
        assert!(matches!(parse_cond("!k?"), Ok(Cond::Not(_))));
        assert!(matches!(parse_cond("!/^name:/"), Ok(Cond::KeyRegex(_, true))));
        assert!(matches!(parse_cond("'addr:street'"), Ok(Cond::Has(k)) if k == "addr:street"));
        for bad in ["!k=v", "a=*b", "count(tag(\"x\"))>1", "tag(\"x\")"] {
            assert!(parse_cond(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn selectors_and_links() {
        let s = sel("way[highway]|z14-:closed::casing");
        assert_eq!((s.kind, s.zoom, s.subpart.as_str(), s.conds.len()), (Kind::Way, (14, 30), "casing", 2));
        let s = sel("relation[type=route] >[role=stop] node[public_transport]");
        let (link, parent, conds) = s.link.as_ref().unwrap();
        assert_eq!((*link, parent.kind, conds.len(), s.kind), (Link::Child, Kind::Relation, 1, Kind::Node));
        assert!(sel("relation way").link.is_some(), "a descendant is a child");
        assert_eq!(sel("area[landuse] ∈ node").link.as_ref().unwrap().0, Link::Contains);
        assert!(sel("*[k].x!.y").conds.iter().filter(|c| matches!(c, Cond::Class(..))).count() == 2);
    }

    #[test]
    fn descendants_are_children() {
        // `A B` and `A[…]B` mean `A > B`; link conditions stay links.
        assert_eq!(with_descendants("relation[type=route] way"), "relation[type=route]  > way");
        assert_eq!(with_descendants("relation[x]way::dashes"), "relation[x] > way::dashes");
        assert_eq!(with_descendants("relation >[role=outer] way"), "relation >[role=outer] way");
        assert_eq!(with_descendants("way[a], way[b]"), "way[a], way[b]");
    }

    #[test]
    fn guesses_only_when_asked() {
        assert!(parse_selector("way:righthandtraffic", Options::default()).is_err(), "a rule never fires on a guess");
        assert!(parse_selector("way:righthandtraffic", Options { approximate: true }).is_ok());
        assert!(parse_selector("node:connection", Options::default()).is_ok());
        assert!(parse_selector("way[a] > node > node", Options::default()).is_err());
    }
}
