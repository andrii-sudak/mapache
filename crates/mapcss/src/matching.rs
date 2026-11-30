//! Whether an object matches a selector, as JOSM reads MapCSS. Zoom
//! levels and subparts are the caller's (a style draws at a zoom; a rule
//! has none).

use mapache_core::plane::{self, P};
use mapache_core::{DataSet, Prim, WayIdx};

use crate::select::{Cond, Kind, Link, NumOp, Selector};

/// A relation that is an area: a multipolygon or a boundary (JOSM's
/// `Relation.isMultipolygon`).
pub use mapache_core::multipolygon::is_multipolygon as is_area_relation;

impl Kind {
    /// Whether `p` is of this kind.
    pub fn matches(self, ds: &DataSet, p: Prim) -> bool {
        match (self, p) {
            (Kind::Any, _) | (Kind::Node, Prim::Node(_)) | (Kind::Way, Prim::Way(_)) | (Kind::Relation, Prim::Relation(_)) => true,
            (Kind::Area, Prim::Way(w)) => ds.way(w).is_closed(),
            (Kind::Area, Prim::Relation(r)) => is_area_relation(ds, r),
            _ => false,
        }
    }
}

/// The number a value starts with (`6`, `6 m`, `6;7`).
fn number(v: &str) -> Option<f64> {
    v.trim().split(|c: char| c.is_whitespace() || c == ';').next()?.parse().ok().filter(|x: &f64| x.is_finite())
}

impl Cond {
    /// Whether it holds for `p`, with tags `tags` and the classes set on
    /// it so far.
    pub fn holds(&self, ds: &DataSet, p: Prim, tags: &[(&str, &str)], classes: &[&str]) -> bool {
        let get = |k: &str| tags.iter().find(|(tk, _)| *tk == k).map(|(_, v)| *v);
        match self {
            Cond::Has(k) => get(k).is_some(),
            Cond::Lacks(k) => get(k).is_none(),
            Cond::Eq(k, v) => get(k) == Some(v),
            Cond::Ne(k, v) => get(k) != Some(v),
            Cond::Prefix(k, v) => get(k).is_some_and(|x| x.starts_with(v.as_str())),
            Cond::Suffix(k, v) => get(k).is_some_and(|x| x.ends_with(v.as_str())),
            Cond::Contains(k, v) => get(k).is_some_and(|x| x.contains(v.as_str())),
            Cond::Regex(k, re, neg) => get(k).is_some_and(|x| re.is_match(x)) != *neg,
            Cond::ListHas(k, v) => get(k).is_some_and(|x| x.split(';').any(|e| e.trim() == v)),
            Cond::Num(k, op, n) => get(k).and_then(number).is_some_and(|x| match op {
                NumOp::Gt => x > *n,
                NumOp::Lt => x < *n,
                NumOp::Ge => x >= *n,
                NumOp::Le => x <= *n,
            }),
            Cond::Truthy(k) => matches!(get(k), Some("yes" | "true" | "1")),
            Cond::Falsy(k) => matches!(get(k), Some("no" | "false" | "0")),
            Cond::Class(c, neg) => classes.contains(&c.as_str()) != *neg,
            Cond::Closed => match p {
                Prim::Way(w) => ds.way(w).is_closed(),
                Prim::Relation(r) => is_area_relation(ds, r),
                Prim::Node(_) => false,
            },
            Cond::New => ds.meta(p).is_new(),
            Cond::Modified => ds.meta(p).is_edited(),
            Cond::Tagged => !tags.is_empty(),
            Cond::Untagged => tags.is_empty(),
            Cond::Connection => matches!(p, Prim::Node(n) if ds.parent_ways(n).len() > 1),
            Cond::Unconnected => matches!(p, Prim::Node(n) if ds.parent_ways(n).is_empty()),
            Cond::Const(b) => *b,
            Cond::KeyRegex(re, neg) => tags.iter().any(|(k, _)| re.is_match(k)) != *neg,
            Cond::Clockwise(cw) => match p {
                Prim::Way(w) if ds.way(w).is_closed() => {
                    // Negative going clockwise (north up).
                    let a = plane::signed_area(&ring(ds, w));
                    (a < 0.0) == *cw && a != 0.0
                }
                _ => false,
            },
            Cond::Setting(_, on) => *on,
            Cond::Not(c) => !c.holds(ds, p, tags, classes),
        }
    }
}

impl Selector {
    /// Whether `p` (tagged `tags`, with `classes` set so far) matches: its
    /// kind, conditions and link. Zoom and subpart are the caller's.
    pub fn matches(&self, ds: &DataSet, p: Prim, tags: &[(&str, &str)], classes: &[&str]) -> bool {
        self.kind.matches(ds, p) && self.conds.iter().all(|c| c.holds(ds, p, tags, classes)) && self.link.as_ref().is_none_or(|(kind, other, link)| linked(ds, p, *kind, other, link))
    }

    /// The same for an object found through a link: its own tags, no
    /// classes, not deleted.
    fn matches_alone(&self, ds: &DataSet, q: Prim) -> bool {
        if !ds.is_live(q) || !self.kind.matches(ds, q) {
            return false;
        }
        let tags: Vec<(&str, &str)> = ds.tag_pairs(q).collect();
        self.conds.iter().all(|c| c.holds(ds, q, &tags, &[]))
    }
}

/// Is `p` linked to an object matching `other`, as `kind` says?
fn linked(ds: &DataSet, p: Prim, kind: Link, other: &Selector, link: &[Cond]) -> bool {
    match kind {
        Link::Child => has_parent(ds, p, other, link),
        Link::Parent => has_child(ds, p, other, link),
        Link::Contains => contains_any(ds, p, other),
        Link::ContainsNone => !contains_any(ds, p, other),
        Link::Inside => inside_any(ds, p, other),
        Link::InsideNone => !inside_any(ds, p, other),
        Link::Crossing => crosses_any(ds, p, other),
    }
}

/// The link's role and index conditions, for the child at `at` (0 the
/// first) of `len`, held by `holder`.
fn link_holds(ds: &DataSet, holder: Prim, link: &[Cond], role: Option<&str>, at: usize, len: usize) -> bool {
    link.iter().all(|c| {
        // A negative index counts from the end.
        let from_end = matches!(c, Cond::Eq(_, v) | Cond::Ne(_, v) if v.starts_with('-')) || matches!(c, Cond::Num(_, _, n) if *n < 0.0);
        let index = if from_end { -((len - at) as i64) } else { at as i64 + 1 }.to_string();
        let r = [("role", role.unwrap_or("")), ("index", index.as_str())];
        c.holds(ds, holder, &r, &[])
    })
}

/// Does way or relation `p` have a node or member matching `child`?
fn has_child(ds: &DataSet, p: Prim, child: &Selector, link: &[Cond]) -> bool {
    match p {
        Prim::Way(w) => {
            let nodes = &ds.way(w).nodes;
            nodes.iter().enumerate().any(|(i, &n)| child.matches_alone(ds, Prim::Node(n)) && link_holds(ds, p, link, None, i, nodes.len()))
        }
        Prim::Relation(r) => {
            let members = &ds.relation(r).members;
            members.iter().enumerate().any(|(i, m)| child.matches_alone(ds, m.prim) && link_holds(ds, p, link, Some(ds.str(m.role)), i, members.len()))
        }
        Prim::Node(_) => false,
    }
}

/// Is `p` held by a parent matching `parent` (a relation it is a member
/// of, with the link's role conditions; a way it is a node of)?
fn has_parent(ds: &DataSet, p: Prim, parent: &Selector, link: &[Cond]) -> bool {
    let in_relations = ds.relations_of(p).iter().any(|&r| {
        let rel = ds.relation(r);
        let q = Prim::Relation(r);
        parent.matches_alone(ds, q) && rel.members.iter().enumerate().filter(|(_, m)| m.prim == p).any(|(i, m)| link_holds(ds, q, link, Some(ds.str(m.role)), i, rel.members.len()))
    });
    in_relations
        || matches!(p, Prim::Node(n) if ds.parent_ways(n).into_iter().any(|w| {
            let (q, nodes) = (Prim::Way(w), &ds.way(w).nodes);
            parent.matches_alone(ds, q) && nodes.iter().enumerate().filter(|(_, x)| **x == n).any(|(i, _)| link_holds(ds, q, link, None, i, nodes.len()))
        }))
}

/// A way's corners on the map's projection (only compared).
fn ring(ds: &DataSet, w: WayIdx) -> Vec<P> {
    ds.projected(&ds.way(w).nodes)
}

/// Is `q` inside closed way `area` (every point; shared corners count,
/// but not a way all of whose corners are the area's)?
fn within(ds: &DataSet, q: Prim, area: WayIdx) -> bool {
    if q == Prim::Way(area) {
        return false;
    }
    let r = ring(ds, area);
    let corners = &ds.way(area).nodes;
    let pts: Vec<(P, bool)> = match q {
        Prim::Node(n) => vec![(ds.coord(n).project().xy(), corners.contains(&n))],
        Prim::Way(w) => {
            if ds.way(w).nodes.iter().all(|n| corners.contains(n)) {
                return false;
            }
            ds.projected(&ds.way(w).nodes).into_iter().zip(&ds.way(w).nodes).map(|(pt, n)| (pt, corners.contains(n))).collect()
        }
        Prim::Relation(_) => Vec::new(),
    };
    !pts.is_empty() && pts.iter().all(|&(pt, shared)| shared || plane::ring_contains(&r, pt))
}

/// Does area `p` (a closed way) hold a node or way matching `inner`?
fn contains_any(ds: &DataSet, p: Prim, inner: &Selector) -> bool {
    let Prim::Way(w) = p else { return false };
    if !ds.way(w).is_closed() {
        return false;
    }
    let Some(b) = ds.way_bbox(w) else { return false };
    ds.nodes_in(&b).into_iter().map(Prim::Node).chain(ds.ways_in(&b).into_iter().map(Prim::Way)).any(|q| inner.matches_alone(ds, q) && within(ds, q, w))
}

/// Is `p` inside a closed way matching `outer`?
fn inside_any(ds: &DataSet, p: Prim, outer: &Selector) -> bool {
    let b = match p {
        Prim::Node(n) => mapache_core::BBox::point(ds.coord(n)),
        Prim::Way(w) => match ds.way_bbox(w) {
            Some(b) => b,
            None => return false,
        },
        Prim::Relation(_) => return false,
    };
    ds.ways_in(&b).into_iter().any(|a| ds.way(a).is_closed() && outer.matches_alone(ds, Prim::Way(a)) && within(ds, p, a))
}

/// Does way `p` cross a way matching `other` on the same layer?
fn crosses_any(ds: &DataSet, p: Prim, other: &Selector) -> bool {
    let Prim::Way(w) = p else { return false };
    let Some(b) = ds.way_bbox(w) else { return false };
    let layer = |q: Prim| ds.layer(q).unwrap_or(0);
    let mine = ring(ds, w);
    ds.ways_in(&b).into_iter().filter(|&o| o != w).any(|o| {
        if layer(Prim::Way(o)) != layer(p) || !other.matches_alone(ds, Prim::Way(o)) {
            return false;
        }
        let theirs = ring(ds, o);
        mine.windows(2).any(|s| theirs.windows(2).any(|t| plane::segments_cross(s[0], s[1], t[0], t[1])))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::{parse_selector, Options};
    use mapache_core::testkit::Builder as B;

    fn hit(ds: &DataSet, p: Prim, s: &str) -> bool {
        let sel = parse_selector(s, Options::default()).unwrap();
        let tags: Vec<(&str, &str)> = ds.tag_pairs(p).collect();
        sel.matches(ds, p, &tags, &[])
    }

    #[test]
    fn areas_and_closed_as_josm() {
        let mut b = B::new();
        let ns: Vec<_> = [(0.0, 0.0), (0.0, 0.001), (0.001, 0.001)].iter().map(|&(a, o)| b.point(a, o)).collect();
        let ring = b.way(&[ns[0], ns[1], ns[2], ns[0]], &[("landuse", "grass")]);
        let line = b.way(&[ns[0], ns[1]], &[("highway", "path"), ("cuisine", "burger; pizza"), ("width", "6 m")]);
        let mp = b.rel(&[(Prim::Way(ring), "")], &[("type", "multipolygon"), ("landuse", "grass")]);
        let route = b.rel(&[(Prim::Way(line), "")], &[("type", "route"), ("landuse", "grass")]);
        let ds = b.done();
        assert!(hit(&ds, Prim::Way(ring), "area[landuse]") && !hit(&ds, Prim::Way(line), "area"));
        assert!(hit(&ds, Prim::Relation(mp), "area[landuse]") && hit(&ds, Prim::Relation(mp), "relation:closed"));
        assert!(!hit(&ds, Prim::Relation(route), "area[landuse]") && !hit(&ds, Prim::Relation(route), "relation:closed"), "a route is no area");
        assert!(hit(&ds, Prim::Way(line), "way[cuisine~=pizza]"), "spaces after ; don't count");
        assert!(hit(&ds, Prim::Way(line), "way[width>5]") && !hit(&ds, Prim::Way(line), "way[width>6]"), "the value's first number");
        assert!(hit(&ds, Prim::Way(line), "relation[type=route] > way[highway]"));
        assert!(!hit(&ds, Prim::Way(line), "relation[type=multipolygon] > way"));
        assert!(hit(&ds, Prim::Node(ns[0]), "node:connection") && hit(&ds, Prim::Node(ns[2]), "node!:connection"));
    }
}
