//! A tiny query language to select by tags, used by the universal search
//! and the `selection.query` action.
//!
//! Terms are separated by spaces and all must match (AND):
//!   `building`            has key            `-name`        lacks key
//!   `highway=residential` exact value        `highway=*`    any value
//!   `name!=Main`          different value    `name~main`    value contains (case-insensitive)
//!   `type:way`            primitive type (node, way, relation)
//!   `modified`            edited (new, changed, or a way whose nodes moved)
//!   `new`                 created here, not uploaded yet
//! Values with spaces go in quotes: `name="Main Street"`.

use crate::{DataSet, OsmType, Prim};

#[derive(Debug, Clone, PartialEq)]
enum Term {
    Has(String),
    Lacks(String),
    Eq(String, String),
    Ne(String, String),
    Contains(String, String),
    Type(OsmType),
    /// Edited: new or changed, or a way with an edited node (it moved).
    Modified,
    New,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    /// Alternatives (OR) of term lists (AND).
    groups: Vec<Vec<Term>>,
}

impl Query {
    pub fn parse(s: &str) -> Result<Query, String> {
        let mut groups = vec![Vec::new()];
        for t in crate::text::words(s) {
            if t == "|" || t == "OR" {
                groups.push(Vec::new());
                continue;
            }
            let term = if t == "modified" {
                Term::Modified
            } else if t == "new" {
                Term::New
            } else if let Some(ty) = t.strip_prefix("type:") {
                Term::Type(OsmType::parse(ty).ok_or_else(|| format!("unknown type: {ty}"))?)
            } else if let Some((k, v)) = t.split_once("!=") {
                Term::Ne(k.into(), v.into())
            } else if let Some((k, v)) = t.split_once('~') {
                Term::Contains(k.into(), v.to_lowercase())
            } else if let Some((k, v)) = t.split_once('=') {
                if v == "*" {
                    Term::Has(k.into())
                } else {
                    Term::Eq(k.into(), v.into())
                }
            } else if let Some(k) = t.strip_prefix('-') {
                Term::Lacks(k.into())
            } else {
                Term::Has(t)
            };
            groups.last_mut().unwrap().push(term);
        }
        if groups.iter().any(Vec::is_empty) {
            return Err(if groups.len() == 1 { "empty query".into() } else { "empty alternative around |".into() });
        }
        Ok(Query { groups })
    }

    /// Whether it asks for what was edited (`modified`).
    pub fn asks_edits(&self) -> bool {
        self.groups.iter().flatten().any(|t| *t == Term::Modified)
    }

    /// Whether it asks for what exists only here: edits (`modified`) or
    /// new objects (`new`), which a server can't select.
    pub fn asks_local(&self) -> bool {
        self.groups.iter().flatten().any(|t| matches!(t, Term::Modified | Term::New))
    }

    /// Whether the text looks like a tag query (vs. a free-text search).
    pub fn looks_like_query(s: &str) -> bool {
        s.contains('=') || s.contains('~') || s.starts_with("type:")
    }

    pub fn matches(&self, ds: &DataSet, p: Prim) -> bool {
        self.groups.iter().any(|g| Self::group_matches(g, ds, p))
    }

    fn group_matches(terms: &[Term], ds: &DataSet, p: Prim) -> bool {
        terms.iter().all(|t| match t {
            Term::Has(k) => ds.tag(p, k).is_some(),
            Term::Lacks(k) => ds.tag(p, k).is_none(),
            Term::Eq(k, v) => ds.tag(p, k) == Some(v.as_str()),
            Term::Ne(k, v) => ds.tag(p, k) != Some(v.as_str()),
            Term::Contains(k, v) => ds.tag(p, k).is_some_and(|x| x.to_lowercase().contains(v.as_str())),
            Term::Type(ty) => ds.osm_id(p).kind == *ty,
            Term::Modified => {
                let edited = |q: Prim| ds.meta(q).is_edited();
                edited(p) || matches!(p, Prim::Way(w) if ds.way(w).nodes.iter().any(|&n| edited(Prim::Node(n))))
            }
            Term::New => ds.meta(p).is_new(),
        })
    }

    /// All live primitives that match.
    pub fn run(&self, ds: &DataSet) -> Vec<Prim> {
        // A type term in every alternative limits the scan.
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
    /// The same query in Overpass QL, limited to `area` (a box as
    /// [`crate::BBox::overpass`] writes it, or overpass-turbo's
    /// `{{bbox}}`), with complete results (ways' nodes, relations'
    /// members) and the metadata editing needs; a statement a line, to be
    /// read and edited: `[out:xml]…( group; group; );(._;>;);out meta;`.
    pub fn to_overpass(&self, area: &str) -> String {
        let q = crate::text::escape_quotes;
        let bb = format!("({area})");
        let mut statements = String::new();
        for g in &self.groups {
            let ty = g.iter().find_map(|t| if let Term::Type(ty) = t { Some(ty.name()) } else { None }).unwrap_or("nwr");
            let mut filters = String::new();
            for t in g {
                filters.push_str(&match t {
                    Term::Has(k) => format!("[\"{}\"]", q(k)),
                    Term::Lacks(k) => format!("[!\"{}\"]", q(k)),
                    Term::Eq(k, v) => format!("[\"{}\"=\"{}\"]", q(k), q(v)),
                    Term::Ne(k, v) => format!("[\"{}\"!=\"{}\"]", q(k), q(v)),
                    Term::Contains(k, v) => format!("[\"{}\"~\"{}\",i]", q(k), q(&regex_literal(v))),
                    Term::Type(_) | Term::Modified | Term::New => String::new(),
                });
            }
            statements.push_str(&format!("  {ty}{filters}{bb};\n"));
        }
        format!("[out:xml][timeout:120];\n(\n{statements});\n(._;>;);\nout meta;")
    }
}

impl Query {
    /// The query as MapCSS selectors (one per alternative), for rule files:
    /// `kind` ("node", "way", "area", "relation") unless a `type:` term
    /// says otherwise, else any object (`*`).
    pub fn to_mapcss(&self, kind: Option<&str>) -> Vec<String> {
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
                        Term::Eq(k, v) => format!("[\"{}\"=\"{}\"]", q(k), q(v)),
                        Term::Ne(k, v) => format!("[\"{}\"!=\"{}\"]", q(k), q(v)),
                        Term::Contains(k, v) => format!("[\"{}\"=~/(?i){}/]", q(k), regex_literal(v).replace('/', "\\/")),
                        Term::Type(_) | Term::Modified | Term::New => String::new(),
                    });
                }
                sel
            })
            .collect()
    }
}

/// `s` matched literally inside an Overpass regular expression.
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
        assert_eq!(q.to_mapcss(Some("node")), [r#"node["highway"="bus_stop"]"#, r#"way["building"][!"addr:housenumber"]"#, r#"node["name"=~/(?i)st\. ana/]"#]);
        assert_eq!(Query::parse("amenity").unwrap().to_mapcss(None), [r#"*["amenity"]"#]);
    }

    #[test]
    fn overpass_from_a_query() {
        let ql = Query::parse(r#"highway=bus_stop | building -addr:housenumber type:way | name~"st. ana""#).unwrap().to_overpass("{{bbox}}");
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
        // A node moved: it and both its ways; a new point: new and edited.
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
        assert!(Query::parse("  ").is_err());
        assert_eq!(Query::parse("landuse | natural OR leisure=park").unwrap().groups.len(), 3);
        assert!(Query::parse("landuse |").is_err());
        assert!(Query::looks_like_query("building=yes"));
        assert!(!Query::looks_like_query("orthogonalize"));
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
