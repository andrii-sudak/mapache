//! Whether an object matches a selector, as JOSM reads MapCSS. Zoom
//! levels and subparts are the caller's (a style draws at a zoom; a rule
//! has none).

use mapache_core::plane::{self, P};
use mapache_core::{DataSet, LatLon, Prim, WayIdx};

use crate::eval::{self, Val};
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
    /// The key of `tags` a key regex found (`{0.key}` of `[/re/]` and
    /// `[/k/ =~ /v/]`): the first in order.
    pub fn matched_key<'t>(&self, tags: &[(&'t str, &'t str)]) -> Option<&'t str> {
        match self {
            Cond::KeyRegex(re, false) => tags.iter().find(|(k, _)| re.is_match(k)).map(|(k, _)| *k),
            Cond::KeyValueRegex(k, v, false) => tags.iter().find(|(tk, tv)| k.is_match(tk) && v.is_match(tv)).map(|(k, _)| *k),
            _ => None,
        }
    }

    /// Whether it holds for `p`, with tags `tags` and the classes set on
    /// it so far.
    pub fn holds(&self, ds: &DataSet, p: Prim, tags: &[(&str, &str)], classes: &[&str]) -> bool {
        self.holds_in(ds, p, tags, classes, None)
    }

    /// [`holds`](Self::holds) for an object found from `parent` (an area
    /// it is inside, a way it crosses), which `parent_tag(k)` reads; with
    /// none, `parent_tag` reads the ways and relations holding `p`.
    fn holds_in(&self, ds: &DataSet, p: Prim, tags: &[(&str, &str)], classes: &[&str], parent: Option<Prim>) -> bool {
        let get = |k: &str| tags.iter().find(|(tk, _)| *tk == k).map(|(_, v)| *v);
        match self {
            Cond::Has(k) => get(k).is_some(),
            Cond::Lacks(k) => get(k).is_none(),
            Cond::Eq(k, v) => get(k) == Some(v),
            Cond::Ne(k, v) => get(k) != Some(v),
            Cond::EqTag(a, b) => get(a).is_some_and(|x| get(b) == Some(x)),
            Cond::NeTag(a, b) => !get(a).is_some_and(|x| get(b) == Some(x)),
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
            Cond::KeyValueRegex(k, v, neg) => tags.iter().any(|(tk, tv)| k.is_match(tk) && v.is_match(tv)) != *neg,
            Cond::Clockwise(cw) => match p {
                Prim::Way(w) if ds.way(w).is_closed() => {
                    // Negative going clockwise (north up).
                    let a = plane::signed_area(&ring(ds, w));
                    (a < 0.0) == *cw && a != 0.0
                }
                _ => false,
            },
            Cond::RightHandTraffic(right) => right_hand_traffic(ds, p) == Some(*right),
            Cond::Setting(_, on) => *on,
            Cond::Expr(e) => {
                let obj = |f: &str, args: &[Val]| place_value(ds, p, parent, f, args);
                eval::eval(e, &eval::Ctx { tags, prop: &eval::no_prop, obj: &obj }).truthy()
            }
            Cond::Not(c) => !c.holds_in(ds, p, tags, classes, parent),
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
    /// classes, not deleted; `parent` the object it was found from, when
    /// that is an area it lies in or a way it crosses (as JOSM: not a
    /// relation or way holding it, nor its node or member).
    fn matches_alone(&self, ds: &DataSet, q: Prim, parent: Option<Prim>) -> bool {
        if !ds.is_live(q) || !self.kind.matches(ds, q) {
            return false;
        }
        let tags: Vec<(&str, &str)> = ds.tag_pairs(q).collect();
        self.conds.iter().all(|c| c.holds_in(ds, q, &tags, &[], parent))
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

/// The functions an expression can ask about `p`'s place in the map
/// (see [`place_value`]).
pub const PLACE_FUNCTIONS: &[&str] = &["waylength", "areasize", "parent_tag", "parent_tags", "parent_osm_primitives", "at", "inside", "outside"];

/// Whether a data set's places are real ones, by its server's address
/// (`ds.server`): a map of another world (ADR 0027) is in no country.
type RealPlaces = fn(Option<&str>) -> bool;
static REAL_PLACES: std::sync::RwLock<Option<RealPlaces>> = std::sync::RwLock::new(None);

/// Say how to tell real places (`mapache_io::osm_auth::on_earth`; the
/// editor does on starting). Until then no object is in any country.
pub fn set_real_places(f: RealPlaces) {
    *REAL_PLACES.write().unwrap_or_else(|e| e.into_inner()) = Some(f);
}

fn real_places(ds: &DataSet) -> bool {
    REAL_PLACES.read().unwrap_or_else(|e| e.into_inner()).is_some_and(|f| f(ds.server.as_deref()))
}

/// What one of [`PLACE_FUNCTIONS`] gives for `p`, given `args`:
/// `waylength()` (m) of a way, `areasize()` (m²) of a closed way or a
/// multipolygon; `parent_tag(k)`, `parent_tags(k)` and
/// `parent_osm_primitives(k, re)` read `parent` if it was found through
/// a link, else the ways and relations holding `p` (the first that has
/// `k`; all their values, sorted, once each; those that have `k`, with a
/// value matching `re` if given, as ids); `at(lat, lon)`, whether `p`
/// is there (see [`center`]; to 1e-7°, as the API stores places);
/// `inside("DE,AT")` and `outside(…)`, whether it is in one of the
/// countries or regions of those ISO 3166 codes, nothing on a map of
/// another world or for an object without a place. `None` for another
/// function.
pub fn place_value(ds: &DataSet, p: Prim, parent: Option<Prim>, f: &str, args: &[Val]) -> Option<Val> {
    let arg = |i: usize| args.get(i).filter(|v| !v.is_null()).map(Val::to_text);
    let holders = || -> Vec<Prim> {
        let ways = match p {
            Prim::Node(n) => ds.parent_ways(n),
            _ => Vec::new(),
        };
        ways.into_iter().map(Prim::Way).chain(ds.relations_of(p).iter().map(|&r| Prim::Relation(r))).collect()
    };
    let parents = || parent.map_or_else(holders, |q| vec![q]);
    Some(match f {
        "waylength" => match p {
            Prim::Way(w) => Val::Num(mapache_core::measure::path_length(ds, &ds.way(w).nodes)),
            _ => Val::Null,
        },
        "areasize" => match p {
            Prim::Way(w) if ds.way(w).is_closed() => Val::Num(mapache_core::measure::measure(ds, &[p]).area),
            Prim::Relation(r) if is_area_relation(ds, r) => Val::Num(mapache_core::measure::measure(ds, &[p]).area),
            _ => Val::Null,
        },
        "parent_tag" => {
            let k = arg(0)?;
            parents().into_iter().find_map(|q| ds.tag(q, &k)).map_or(Val::Null, |v| Val::Str(v.to_string()))
        }
        "parent_tags" => {
            let k = arg(0)?;
            let mut v: Vec<String> = parents().into_iter().filter_map(|q| ds.tag(q, &k).map(str::to_string)).collect();
            v.sort();
            v.dedup();
            Val::List(v)
        }
        "parent_osm_primitives" => {
            let re = match arg(1) {
                Some(r) => Some(regex::Regex::new(&r).ok()?),
                None => None,
            };
            let key = arg(0);
            let wanted = |q: Prim| match &key {
                None => true,
                Some(k) => ds.tag(q, k).is_some_and(|v| re.as_ref().is_none_or(|re| re.is_match(v))),
            };
            let qs: Vec<Prim> = match parent {
                Some(q) => vec![q],
                None => holders().into_iter().filter(|&q| wanted(q)).collect(),
            };
            Val::List(ds.id_strings(qs))
        }
        "at" => {
            let deg = |i: usize| arg(i).and_then(|t| t.trim().parse::<f64>().ok());
            let (lat, lon) = (deg(0)?, deg(1)?);
            let close = |a: f64, b: f64| ((a - b) * mapache_core::geo::E7).round().abs() <= 1.0;
            Val::Bool(center(ds, p).is_some_and(|c| close(c.lat(), lat) && close(c.lon(), lon)))
        }
        "inside" | "outside" => {
            let codes = arg(0)?;
            match center(ds, p).filter(|_| real_places(ds)) {
                Some(c) => {
                    let borders = mapache_core::borders::Borders::builtin();
                    let inside = codes.split(',').any(|code| borders.has_code_at(code.trim(), c.lon(), c.lat()));
                    Val::Bool(inside == (f == "inside"))
                }
                None => Val::Null,
            }
        }
        _ => return None,
    })
}

/// Whether traffic drives on the right at `p`: its `driving_side` tag,
/// else its place (see [`center`]) on a map of real places; none
/// otherwise.
fn right_hand_traffic(ds: &DataSet, p: Prim) -> Option<bool> {
    match ds.tag(p, "driving_side") {
        Some("left") => Some(false),
        Some("right") => Some(true),
        _ => center(ds, p).filter(|_| real_places(ds)).map(|c| !mapache_core::borders::Borders::builtin().left_hand_at(c.lon(), c.lat())),
    }
}

/// Where `p` is, as JOSM's `at()` and `inside()` take it: a node's place, else the
/// middle of its box; none when nothing of it has a place (a node not
/// downloaded).
fn center(ds: &DataSet, p: Prim) -> Option<LatLon> {
    match p {
        Prim::Node(n) => ds.is_placed(n).then(|| ds.coord(n)),
        _ => Some(ds.bbox_of(&[p])).filter(|b| !b.is_empty()).map(|b| b.center()),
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
            nodes.iter().enumerate().any(|(i, &n)| child.matches_alone(ds, Prim::Node(n), None) && link_holds(ds, p, link, None, i, nodes.len()))
        }
        Prim::Relation(r) => {
            let members = &ds.relation(r).members;
            members.iter().enumerate().any(|(i, m)| child.matches_alone(ds, m.prim, None) && link_holds(ds, p, link, Some(ds.str(m.role)), i, members.len()))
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
        parent.matches_alone(ds, q, None) && rel.members.iter().enumerate().filter(|(_, m)| m.prim == p).any(|(i, m)| link_holds(ds, q, link, Some(ds.str(m.role)), i, rel.members.len()))
    });
    in_relations
        || matches!(p, Prim::Node(n) if ds.parent_ways(n).into_iter().any(|w| {
            let (q, nodes) = (Prim::Way(w), &ds.way(w).nodes);
            parent.matches_alone(ds, q, None) && nodes.iter().enumerate().filter(|(_, x)| **x == n).any(|(i, _)| link_holds(ds, q, link, None, i, nodes.len()))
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
    ds.nodes_in(&b).into_iter().map(Prim::Node).chain(ds.ways_in(&b).into_iter().map(Prim::Way)).any(|q| inner.matches_alone(ds, q, Some(p)) && within(ds, q, w))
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
    ds.ways_in(&b).into_iter().any(|a| ds.way(a).is_closed() && outer.matches_alone(ds, Prim::Way(a), Some(p)) && within(ds, p, a))
}

/// Does way `p` cross a way matching `other` on the same layer?
fn crosses_any(ds: &DataSet, p: Prim, other: &Selector) -> bool {
    let Prim::Way(w) = p else { return false };
    let Some(b) = ds.way_bbox(w) else { return false };
    let layer = |q: Prim| ds.layer(q).unwrap_or(0);
    let mine = ring(ds, w);
    ds.ways_in(&b).into_iter().filter(|&o| o != w).any(|o| {
        if layer(Prim::Way(o)) != layer(p) || !other.matches_alone(ds, Prim::Way(o), Some(p)) {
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

    #[test]
    fn functions_of_the_place() {
        // A square about 111 m a side with a school (a node) in it, a
        // track and a road on two of its sides, the track in a route.
        let square = |b: &mut B, inside: &str| {
            let c: Vec<_> = [(0.0, 0.0), (0.0, 0.001), (0.001, 0.001), (0.001, 0.0)].iter().map(|&(a, o)| b.point(a, o)).collect();
            let area = b.way(&[c[0], c[1], c[2], c[3], c[0]], &[("amenity", "school")]);
            b.node(0.0005, 0.0005, &[("amenity", inside)]);
            (c, area)
        };
        let mut b = B::new();
        let (c, school) = square(&mut b, "school");
        let track = b.way(&[c[0], c[1]], &[("railway", "rail")]);
        let road = b.way(&[c[0], c[3]], &[("highway", "service")]);
        b.rel(&[(Prim::Way(track), "")], &[("type", "route"), ("piste:difficulty", "easy")]);
        let ds = b.done();
        assert!(hit(&ds, Prim::Way(track), "way[eval(waylength()) > 100][eval(waylength()) < 120]"));
        assert!(hit(&ds, Prim::Way(school), "area[eval(areasize()) > 12000][eval(areasize()) < 13000]"));
        assert!(!hit(&ds, Prim::Way(track), "way[eval(areasize()) > 0]"), "an open way has no area");
        // Found inside the area: the area is the parent.
        let same = r#"node[tag("amenity") = parent_tag("amenity")] ∈ area[amenity]"#;
        assert!(hit(&ds, Prim::Way(school), same));
        let mut b = B::new();
        let (_, other) = square(&mut b, "cafe");
        assert!(!hit(&b.done(), Prim::Way(other), same), "a café in a school");
        // No link: the ways and relations holding it.
        assert!(hit(&ds, Prim::Node(c[0]), r#"node[count(parent_osm_primitives("railway")) == 1]"#));
        assert!(hit(&ds, Prim::Node(c[0]), "node[count(parent_osm_primitives()) == 3]"));
        assert!(hit(&ds, Prim::Node(c[0]), r#"node[parent_tag("highway") = service]"#));
        assert!(hit(&ds, Prim::Way(track), r#"way[count(parent_tags("piste:difficulty")) == 1]"#));
        assert!(hit(&ds, Prim::Way(road), r#"way[count(parent_tags("piste:difficulty")) == 0]"#));
        // At a place: a node's own, a way's the middle of its box.
        assert!(hit(&ds, Prim::Node(c[0]), "node[at(0.0,0.0)]") && !hit(&ds, Prim::Node(c[1]), "node[at(0.0,0.0)]"));
        assert!(hit(&ds, Prim::Node(c[2]), "node[at(0.001, 0.001)]") && !hit(&ds, Prim::Node(c[2]), "node[at(0.0010002, 0.001)]"));
        assert!(hit(&ds, Prim::Way(track), "way[at(0, 0.0005)]") && !hit(&ds, Prim::Way(track), "way[at(0, 0)]"));
        // Held by a relation: its holders, as JOSM reads the subject.
        assert!(hit(&ds, Prim::Way(track), r#"relation[type=route] > way[parent_tag("piste:difficulty") = easy]"#));
    }

    #[test]
    fn countries_on_real_maps_only() {
        set_real_places(|server| server != Some("https://fiction.example.org"));
        let in_world = |server: Option<&str>, lat: f64, lon: f64, sel: &str| {
            let mut b = B::new();
            let n = b.node(lat, lon, &[("amenity", "bench")]);
            let mut ds = b.done();
            ds.server = server.map(str::to_string);
            hit(&ds, Prim::Node(n), sel)
        };
        // Paris, Vienna, Mexico City.
        assert!(in_world(None, 48.8566, 2.3522, r#"node[inside("FR")]"#) && !in_world(None, 48.8566, 2.3522, r#"node[outside("FR")]"#));
        assert!(in_world(None, 48.2082, 16.3738, r#"node[inside("DE,AT")]"#) && in_world(None, 48.2082, 16.3738, r#"node[outside("FR")]"#));
        assert!(!in_world(None, 19.4326, -99.1332, r#"node[inside("DE,AT")]"#) && in_world(None, 19.4326, -99.1332, r#"node[outside("DE, AT")]"#));
        // Another world: in no country, and not outside any either.
        let fic = Some("https://fiction.example.org");
        assert!(!in_world(fic, 48.8566, 2.3522, r#"node[inside("FR")]"#) && !in_world(fic, 48.8566, 2.3522, r#"node[outside("US")]"#));
        // The driving side: Paris right, London left; on another world
        // neither, unless the object says (`driving_side`).
        assert!(in_world(None, 48.8566, 2.3522, "node:righthandtraffic") && !in_world(None, 48.8566, 2.3522, "node!:righthandtraffic"));
        assert!(in_world(None, 51.5074, -0.1278, "node!:righthandtraffic") && !in_world(None, 51.5074, -0.1278, "node:righthandtraffic"));
        assert!(!in_world(fic, 51.5074, -0.1278, "node:righthandtraffic") && !in_world(fic, 51.5074, -0.1278, "node!:righthandtraffic"));
        let mut b = B::new();
        let n = b.node(51.5074, -0.1278, &[("highway", "mini_roundabout"), ("driving_side", "right")]);
        assert!(hit(&b.done(), Prim::Node(n), "node:righthandtraffic"), "its own tag first");
    }
}
