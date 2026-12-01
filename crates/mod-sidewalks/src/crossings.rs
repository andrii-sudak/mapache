//! Crossings at a junction: for each road leaving it (arm), whether a
//! pedestrian crossing goes over it, what kind, and its kerbs. Tool
//! `crossing_set` {node, arm, key, value} draws, changes or removes one.
//!
//! A crossing is drawn as in OpenSidewalkMap's model: a footway=crossing
//! way across the road — sidewalk end, kerb, the road (a shared
//! highway=crossing node), kerb, sidewalk end — with barrier=kerb nodes
//! where it meets the kerbs, joined to separately drawn sidewalks when
//! there are any close by.

use mapache_core::geodesy::Plane;
use mapache_core::highway::crossing_kind as kind_of;
use mapache_core::{Command, DataSet, Edit, LatLon, NodeIdx, Prim, WayIdx};
use mapache_editor::module::{CrossingArm, Crossings};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use mapache_mod_turns::junction::{self, Arm};
use serde_json::Value;

/// Meters between two points on the ellipsoid.
pub fn meters(a: LatLon, b: LatLon) -> f64 {
    mapache_core::geodesy::distance(a, b)
}

/// A point `east`, `north` meters from `o`: on the ground plane about it
/// (azimuthal equidistant, exact), since what is built here (sidewalks,
/// crossings at stated widths) is written to the data.
pub fn offset(o: LatLon, east: f64, north: f64) -> LatLon {
    Plane::new(o).to_map([east, north])
}

/// East and north meters from `o` to `p`, on the same plane as [`offset`].
pub fn local(o: LatLon, p: LatLon) -> (f64, f64) {
    let [x, y] = Plane::new(o).to_plane(p);
    (x, y)
}

/// Road widths by kind, for roads that say neither width=* nor lanes=*
/// (OSM SidewalKreator's defaults, a little narrower for the smallest
/// streets). Links count as their road; "other" is anything else.
pub const DEFAULT_WIDTHS: &[(&str, f64)] = &[
    ("motorway", 22.0),
    ("trunk", 18.0),
    ("primary", 12.0),
    ("secondary", 10.0),
    ("tertiary", 8.0),
    ("residential", 6.0),
    ("unclassified", 5.0),
    ("living_street", 5.0),
    ("other", 4.0),
];

/// The user's own widths by kind (settings), over the defaults.
static WIDTHS: std::sync::RwLock<Vec<(String, f64)>> = std::sync::RwLock::new(Vec::new());

pub fn set_road_widths(widths: impl IntoIterator<Item = (String, f64)>) {
    if let Ok(mut w) = WIDTHS.write() {
        *w = widths.into_iter().filter(|(_, v)| *v > 1.0 && *v < 60.0).collect();
    }
}

/// The width a road of this kind (a DEFAULT_WIDTHS key) is taken to have.
pub fn kind_width(kind: &str) -> f64 {
    if let Some(v) = WIDTHS.read().ok().and_then(|w| w.iter().find(|(k, _)| k == kind).map(|(_, v)| *v)) {
        return v;
    }
    DEFAULT_WIDTHS.iter().find(|(k, _)| *k == kind).map_or(4.0, |(_, v)| *v)
}

/// A road's width in meters: width=*, else lanes ([`mapache_core::highway::tagged_width`]), else by kind
/// (DEFAULT_WIDTHS, or the user's own).
pub fn road_width(ds: &DataSet, w: WayIdx) -> f64 {
    let p = Prim::Way(w);
    if let Some(v) = mapache_core::highway::tagged_width(ds, w) {
        return v;
    }
    let kind = match ds.tag(p, "highway").unwrap_or("") {
        "road" => "residential",
        h => h.strip_suffix("_link").unwrap_or(h),
    };
    kind_width(if DEFAULT_WIDTHS.iter().any(|(k, _)| *k == kind) { kind } else { "other" })
}

pub use mapache_mod_turns::junction::arm_path;

/// A crossing found on an arm: the node on the road, and its way.
#[derive(Clone, Debug)]
pub struct Found {
    pub node: NodeIdx,
    pub way: Option<WayIdx>,
}

/// How far from the junction crossings are looked for.
const LOOK: f64 = 35.0;

/// The crossing way through node `n`, if any.
pub fn crossing_way_at(ds: &DataSet, n: NodeIdx) -> Option<WayIdx> {
    mapache_core::highway::crossings_at(ds, n, None).first().copied()
}

/// The crossing over an arm, if any: the first node along it (within 35
/// m) tagged as a crossing or where a footway=crossing way meets it.
pub fn find(ds: &DataSet, n: NodeIdx, a: &Arm) -> Option<Found> {
    let path = arm_path(ds, n, a);
    let mut along = 0.0;
    for k in 1..path.len() {
        along += meters(ds.coord(path[k - 1]), ds.coord(path[k]));
        if along > LOOK {
            break;
        }
        let m = path[k];
        let p = Prim::Node(m);
        let way = crossing_way_at(ds, m);
        if ds.tag(p, "highway") == Some("crossing") || kind_of(ds, p).is_some() || way.is_some() {
            return Some(Found { node: m, way });
        }
        // The arm's next junction ends the search.
        if ds.parent_ways(m).into_iter().filter(|&w| crate::cuts(ds, w)).count() > 1 {
            break;
        }
    }
    None
}

/// The arm `id` names ("w12/n34": its way, the next node from the
/// junction), also as it was before a crossing node went in between (a
/// script keeping the id it had): the arm of that way going towards that
/// node.
fn arm_by_id<'a>(ds: &DataSet, junction: NodeIdx, arms: &'a [junction::Arm], id: &str) -> Option<&'a junction::Arm> {
    if let Some(a) = arms.iter().find(|a| a.id(ds) == id) {
        return Some(a);
    }
    let (w, n) = id.split_once('/')?;
    let way = ds.find_way(w.trim_start_matches('w').parse().ok()?)?;
    let node = ds.find_node(n.trim_start_matches('n').parse().ok()?)?;
    let nodes = &ds.way(way).nodes;
    let (j, k) = (nodes.iter().position(|&x| x == junction)?, nodes.iter().position(|&x| x == node)?);
    arms.iter().find(|a| {
        a.way == way && nodes.iter().position(|&x| x == a.next).is_some_and(|i| (i > j) == (k > j))
    })
}

/// The kerb nodes of a crossing way.
pub fn kerbs(ds: &DataSet, w: WayIdx) -> Vec<NodeIdx> {
    ds.way(w).nodes.iter().copied().filter(|&k| ds.tag(Prim::Node(k), "barrier") == Some("kerb")).collect()
}

pub fn panel(ds: &DataSet, n: NodeIdx) -> Crossings {
    let arms = junction::arms(ds, n);
    let node = ds.osm_id(Prim::Node(n)).to_string();
    let arms = arms
        .iter()
        .filter(|a| crate::is_street(ds, a.way))
        .map(|a| {
            let found = find(ds, n, a);
            let (crossing, markings, drawn, kerb, tactile, prims) = match &found {
                Some(f) => {
                    let np = Prim::Node(f.node);
                    // A crossing whose kind nobody said yet: "unknown".
                    let value = kind_of(ds, np).or_else(|| f.way.and_then(|w| kind_of(ds, Prim::Way(w)))).unwrap_or("unknown").to_string();
                    let markings = ds.tag(np, "crossing:markings").or_else(|| f.way.and_then(|w| ds.tag(Prim::Way(w), "crossing:markings"))).unwrap_or("").to_string();
                    let ks = f.way.map(|w| kerbs(ds, w)).unwrap_or_default();
                    let first = |k: &str| ks.iter().find_map(|&x| ds.tag(Prim::Node(x), k)).unwrap_or("").to_string();
                    let mut prims = vec![np];
                    prims.extend(f.way.map(Prim::Way));
                    (value, markings, f.way.is_some(), first("kerb"), first("tactile_paving"), prims)
                }
                None => (String::new(), String::new(), false, String::new(), String::new(), vec![Prim::Way(a.way)]),
            };
            CrossingArm { id: a.id(ds), label: junction::label(ds, a.way), bearing: a.bearing as f32, crossing, markings, drawn, kerb, tactile, prims }
        })
        .collect();
    Crossings { node, arms, action: "tool.crossing_set".into(), pick: None }
}

pub struct SetCrossing;

const TYPES: &[&str] = &["unmarked", "marked", "traffic_signals"];
const KERBS: &[&str] = &["lowered", "raised", "flush", "rolled", "no"];
const MARKINGS: &[&str] = &["yes", "no", "zebra", "lines", "ladder", "dashes", "dots", "surface", "pictograms", "ladder:skewed", "ladder:paired"];

impl Tool for SetCrossing {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "crossing_set",
            icon: "footprints",
            name: "Set a crossing",
            description: "Draw, change or remove the pedestrian crossing over a road at a junction (params: node, arm as \"w12/n34\", key: type (unmarked, marked, traffic_signals; null removes; sets crossing:markings and crossing:signals to match), markings (crossing:markings: yes, no, zebra, lines, ladder…; any but no makes a crossing of no kind, unknown or unmarked marked, and no makes a marked one unmarked), kerb (lowered, raised, flush, rolled, no) or tactile (yes, no), value)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let n = mapache_tools::node_param(ds, sel, params, "node", "Select a junction node")?;
        let arms = junction::arms(ds, n);
        let arm_id = mapache_tools::str_param(params, "arm")?;
        let arm = arm_by_id(ds, n, &arms, arm_id).ok_or_else(|| format!("no road {arm_id} at this junction"))?.clone();
        let key = mapache_tools::str_param(params, "key")?;
        let value = params.get("value").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        let found = find(ds, n, &arm);
        let mut cmd = Command::new("Set a crossing");
        match key {
            "type" => match (value, found) {
                (None, Some(f)) => {
                    remove(ds, &mut cmd, &f);
                    cmd.name = "Remove a crossing".into();
                }
                (None, None) => {}
                (Some(v), _) if !TYPES.contains(&v.as_str()) => return Err(format!("type must be unmarked, marked or traffic_signals, not {v}")),
                (Some(v), Some(f)) => {
                    retag_crossing(ds, &mut cmd, &f, &v);
                    if f.way.is_none() {
                        // Only a node: draw the way around it too.
                        draw(ds, &mut cmd, n, &arms, &arm, Some(f.node), Some(&v), SETBACK, &crate::draw::Shape::default(), [None, None], [None, None]);
                    }
                }
                (Some(v), None) => {
                    draw(ds, &mut cmd, n, &arms, &arm, None, Some(&v), SETBACK, &crate::draw::Shape::default(), [None, None], [None, None]);
                    cmd.name = "Draw a crossing".into();
                }
            },
            "markings" => {
                let Some(f) = found else { return Err("Draw the crossing first".into()) };
                if let Some(v) = &value {
                    if !MARKINGS.contains(&v.as_str()) {
                        return Err(format!("markings can't be {v}"));
                    }
                }
                for p in std::iter::once(Prim::Node(f.node)).chain(f.way.map(Prim::Way)) {
                    // crossing=* follows where it would say the opposite,
                    // or says nothing yet: markings make it marked.
                    let kind = match (ds.tag(p, "crossing"), value.as_deref()) {
                        // crossing:signals=yes says traffic lights already.
                        (None, _) if ds.tag(p, "crossing:signals") == Some("yes") => None,
                        (None | Some("unknown" | "unmarked"), Some(m)) if m != "no" => Some("marked"),
                        (Some("marked"), Some("no")) => Some("unmarked"),
                        (k, _) => k,
                    }
                    .map(str::to_string);
                    let tags = ds.tags_with(p, &[("crossing:markings", value.as_deref()), ("crossing", kind.as_deref())]);
                    cmd.push(Edit::Tags { prim: p, tags });
                }
                cmd.name = "Set a crossing's markings".into();
            }
            "kerb" | "tactile" => {
                let Some(f) = found else { return Err("Draw the crossing first".into()) };
                let Some(w) = f.way else { return Err("Draw the crossing first".into()) };
                let (k, ok): (&str, &[&str]) = if key == "kerb" { ("kerb", KERBS) } else { ("tactile_paving", &["yes", "no"]) };
                if let Some(v) = &value {
                    if !ok.contains(&v.as_str()) {
                        return Err(format!("{key} can't be {v}"));
                    }
                }
                for kn in kerbs(ds, w) {
                    let tags = ds.tags_with(Prim::Node(kn), &[(k, value.as_deref())]);
                    cmd.push(Edit::Tags { prim: Prim::Node(kn), tags });
                }
                cmd.name = "Set a crossing's kerbs".into();
            }
            k => return Err(format!("unknown key {k}")),
        }
        Ok(Output { command: cmd, select: Some(vec![Prim::Node(n)]) })
    }
}

/// A crossing's kind as tags on its node or way, from what `p` says now:
/// crossing=`v`, and the separate keys the OSM US pedestrian schema reads
/// (crossing:markings, crossing:signals). Unmarked: no markings, no
/// signals. Marked: markings (yes, or the kind it says already: zebra,
/// lines…), no signals. Traffic signals: signals, markings as they were
/// (said apart). No kind: those two as they were.
pub fn kind_tags(ds: &DataSet, p: Prim, v: Option<&str>) -> [(&'static str, Option<String>); 3] {
    let now = |k: &str| ds.tag(p, k).map(str::to_string);
    let markings = match v {
        Some("unmarked") => Some("no".to_string()),
        Some("marked") => now("crossing:markings").filter(|m| m != "no").or(Some("yes".to_string())),
        _ => now("crossing:markings"),
    };
    let signals = match v {
        Some("traffic_signals") => Some("yes".to_string()),
        Some("marked" | "unmarked") => Some("no".to_string()),
        _ => now("crossing:signals"),
    };
    [("crossing", v.map(str::to_string)), ("crossing:markings", markings), ("crossing:signals", signals)]
}

fn changes<'a>(t: &'a [(&'static str, Option<String>)]) -> Vec<(&'static str, Option<&'a str>)> {
    t.iter().map(|(k, v)| (*k, v.as_deref())).collect()
}

/// crossing=* (and what follows from it) on the road node and the way.
fn retag_crossing(ds: &mut DataSet, cmd: &mut Command, f: &Found, v: &str) {
    let kind = kind_tags(ds, Prim::Node(f.node), Some(v));
    let mut c = changes(&kind);
    // highway=crossing on a node that is nothing else yet: traffic
    // signals (crossing=traffic_signals on the same node, common and
    // valid) or a stop sign stay what they are.
    if ds.tag(Prim::Node(f.node), "highway").is_none() {
        c.push(("highway", Some("crossing")));
    }
    let tags = ds.tags_with(Prim::Node(f.node), &c);
    cmd.push(Edit::Tags { prim: Prim::Node(f.node), tags });
    if let Some(w) = f.way {
        let kind = kind_tags(ds, Prim::Way(w), Some(v));
        let tags = ds.tags_with(Prim::Way(w), &changes(&kind));
        cmd.push(Edit::Tags { prim: Prim::Way(w), tags });
    }
}

/// Take a crossing away: its way, its own nodes (kerbs, free ends), and
/// the crossing tags of the road node (the node too when nothing else
/// holds it).
fn remove(ds: &mut DataSet, cmd: &mut Command, f: &Found) {
    if let Some(w) = f.way {
        cmd.push(ds.delete_edit(Prim::Way(w)));
        for &k in &ds.way(w).nodes.clone() {
            if k == f.node {
                continue;
            }
            let others = ds.ways_of(k).into_iter().filter(|&o| o != w && ds.is_live(Prim::Way(o))).count();
            if others == 0 {
                cmd.push(ds.delete_edit(Prim::Node(k)));
            }
        }
    }
    let np = Prim::Node(f.node);
    // Only the crossing's tags: highway goes when it says crossing (not
    // traffic signals on the same node).
    let mut drop: Vec<(&str, Option<&str>)> = vec![("crossing", None), ("crossing:markings", None), ("crossing:signals", None), ("crossing_ref", None)];
    if ds.tag(np, "highway") == Some("crossing") {
        drop.push(("highway", None));
    }
    let tags = ds.tags_with(np, &drop);
    let bare = tags.is_empty();
    cmd.push(Edit::Tags { prim: np, tags });
    // An untagged node in the middle of one road, made for the crossing:
    // out of the road and gone.
    let roads: Vec<WayIdx> = ds.ways_of(f.node).into_iter().filter(|&o| Some(o) != f.way && ds.is_live(Prim::Way(o))).collect();
    if bare && roads.len() == 1 && ds.relations_of(np).is_empty() {
        let w = roads[0];
        let ns = &ds.way(w).nodes;
        if ns.first() != Some(&f.node) && ns.last() != Some(&f.node) {
            let nodes: Vec<NodeIdx> = ns.iter().copied().filter(|&x| x != f.node).collect();
            cmd.push(Edit::WayNodes { way: w, nodes });
            cmd.push(ds.delete_edit(np));
        }
    }
}

/// Draw a crossing over `arm`: a node on the road (or `at`), kerbs at the
/// road's edges, ends a step beyond (on a separate sidewalk when one is
/// close), all in one footway=crossing way.
/// A crossing over `arm` without a kind (generated: to review).
pub fn draw_unreviewed(ds: &mut DataSet, cmd: &mut Command, n: NodeIdx, arms: &[Arm], arm: &Arm, setback: f64, shape: &crate::draw::Shape) {
    draw(ds, cmd, n, arms, arm, None, None, setback, shape, [None, None], [None, None]);
}

/// The same, its ends where the sidewalks it joins run: `ends` (left,
/// right of the arm, seen going away from the junction) as the distance
/// of the sidewalk on that side from the axis of the street beside.
#[allow(clippy::too_many_arguments)]
pub fn draw_unreviewed_at(ds: &mut DataSet, cmd: &mut Command, n: NodeIdx, arms: &[Arm], arm: &Arm, setback: f64, shape: &crate::draw::Shape, ends: [Option<f64>; 2]) {
    draw(ds, cmd, n, arms, arm, None, None, setback, shape, ends, [None, None]);
}

/// The same, and its ends `across` (left, right of the arm, seen going
/// away from the junction) as far from the arm's axis as its own
/// sidewalks run there (else half its width + `shape.beyond`).
#[allow(clippy::too_many_arguments)]
pub fn draw_unreviewed_between(ds: &mut DataSet, cmd: &mut Command, n: NodeIdx, arms: &[Arm], arm: &Arm, setback: f64, shape: &crate::draw::Shape, ends: [Option<f64>; 2], across: [Option<f64>; 2]) {
    draw(ds, cmd, n, arms, arm, None, None, setback, shape, ends, across);
}

/// Degrees clockwise from north, from `a` to `b`.
pub use mapache_core::geodesy::bearing;

/// The street beside an arm leaving junction `n` at `bearing` (not of
/// way `own`), on its left or right as seen going out, and the angle
/// between them (degrees, 0–360): of the streets that make corners.
pub fn beside(ds: &DataSet, n: NodeIdx, bearing: f64, own: WayIdx, left: bool, shape: &crate::draw::Shape) -> Option<(f64, WayIdx)> {
    junction::arms(ds, n)
        .into_iter()
        .filter(|a| a.way != own && shape.cuts(ds, a.way))
        .map(|a| ((if left { bearing - a.bearing } else { a.bearing - bearing }).rem_euclid(360.0), a.way))
        .filter(|(d, _)| *d > 1.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Corners wider than this (degrees) are the outside of a bend or a
/// street going on: no corner to cut.
pub const WIDE: f64 = 160.0;

/// Where two sidewalks meet in a corner of `angle` degrees between their
/// streets: how far along this street from the junction, for this
/// sidewalk `own` meters from its axis and the other's `other` meters
/// from its own. None when the streets are nearly in line (or the
/// corner is too sharp to say).
pub fn corner_along(angle: f64, own: f64, other: f64) -> Option<f64> {
    if !(10.0..=WIDE).contains(&angle) {
        return None;
    }
    let t = angle.to_radians();
    Some(((other + own * t.cos()) / t.sin()).max(0.0))
}

/// How far past the other roads' kerbs a crossing goes, by default.
pub const SETBACK: f64 = 2.0;

/// Meters along an arm from its junction to the next junction (a node
/// another street meets) or its end.
pub fn stretch(ds: &DataSet, n: NodeIdx, arm: &Arm) -> f64 {
    let path = arm_path(ds, n, arm);
    let mut len = 0.0;
    for k in 1..path.len() {
        len += meters(ds.coord(path[k - 1]), ds.coord(path[k]));
        if ds.parent_ways(path[k]).into_iter().any(|o| o != arm.way && crate::cuts(ds, o)) {
            break;
        }
    }
    len
}

/// An arm's nodes from its junction up to the next junction (a node
/// another street that cuts sidewalks meets), or its end.
fn to_next_junction(ds: &DataSet, n: NodeIdx, arm: &Arm) -> Vec<NodeIdx> {
    let mut path = arm_path(ds, n, arm);
    if let Some(k) = path.iter().skip(1).position(|&m| ds.parent_ways(m).into_iter().any(|o| o != arm.way && crate::cuts(ds, o))) {
        path.truncate(k + 2);
    }
    path
}

/// Where a crossing over `arm` goes: how far out from junction `n`,
/// and which way it runs, as parts along the arm and across it to the
/// left. Each end goes in its corner, `setback` past the kerb of the
/// street beside it there and out of the corner's turn; the crossing is
/// the line between them — along the street beside when that runs
/// straight through, as people walk on. None with no street beside.
fn layout(ds: &DataSet, n: NodeIdx, arm: &Arm, setback: f64, shape: &crate::draw::Shape, ends: [Option<f64>; 2]) -> Option<(f64, (f64, f64))> {
    let own = road_width(ds, arm.way) / 2.0 + shape.beyond;
    let end = |left: bool| -> Option<f64> {
        let (angle, x) = beside(ds, n, arm.bearing, arm.way, left, shape)?;
        let hx = road_width(ds, x) / 2.0;
        // From the street beside: where its sidewalk runs, when known;
        // else past its kerb.
        let from_it = ends[if left { 0 } else { 1 }].unwrap_or_else(|| (hx + setback).max(hx + shape.beyond));
        corner_along(angle, own, from_it).map(|v| v.clamp(1.0, 60.0))
    };
    let (mut tl, mut tr) = match (end(true), end(false)) {
        (Some(l), Some(r)) => (l, r),
        (Some(l), None) => (l, l),
        (None, Some(r)) => (r, r),
        (None, None) => return None,
    };
    // At most 50° off square: the nearer end moves out (never in, where
    // it would land in the other street).
    let most = 2.0 * own * 50f64.to_radians().tan();
    if tl - tr > most {
        tr = tl - most;
    } else if tr - tl > most {
        tl = tr - most;
    }
    // Ends at (tl, own) and (tr, -own): the crossing runs from the right
    // one to the left one, crossing the axis halfway.
    let (ua, un) = (tl - tr, 2.0 * own);
    let l = (ua * ua + un * un).sqrt();
    Some(((tl + tr) / 2.0, (ua / l, un / l)))
}

#[allow(clippy::too_many_arguments)]
fn draw(ds: &mut DataSet, cmd: &mut Command, n: NodeIdx, arms: &[Arm], arm: &Arm, at: Option<NodeIdx>, v: Option<&str>, setback: f64, shape: &crate::draw::Shape, ends: [Option<f64>; 2], across_at: [Option<f64>; 2]) {
    let start = cmd.edits.len();
    // A new one goes before the arm's next junction.
    let path = if at.is_some() { arm_path(ds, n, arm) } else { to_next_junction(ds, n, arm) };
    // Where it goes and which way it runs (square across when nothing
    // stands beside it).
    let lay = layout(ds, n, arm, setback, shape, ends);
    let others = arms.iter().filter(|o| o.way != arm.way && shape.cuts(ds, o.way)).map(|o| road_width(ds, o.way) / 2.0).fold(0.0f64, f64::max);
    let known: Vec<f64> = ends.iter().flatten().copied().collect();
    let fallback = if known.is_empty() { others + setback.max(shape.beyond) } else { known.iter().sum::<f64>() / known.len() as f64 };
    let want = lay.map(|l| l.0).unwrap_or(fallback).clamp(3.0, 60.0);
    let (ua, un) = lay.map(|l| l.1).unwrap_or((0.0, 1.0));
    let (on_road, dir) = match at {
        Some(x) => {
            let k = path.iter().position(|&p| p == x).unwrap_or(1).max(1);
            let (a, b) = (ds.coord(path[k - 1]), ds.coord(path[k]));
            (x, local(a, b))
        }
        None => {
            // Walk `want` meters out (not past the arm's last node).
            let total = mapache_core::measure::path_length(ds, &path);
            // Too short a stretch (junctions a few meters apart): none
            // generated; one asked for goes halfway.
            if v.is_none() && want > total * 0.5 {
                return;
            }
            let want = want.min(total * 0.5);
            // Only a plain node of this road will do as the crossing's.
            let plain = |m: NodeIdx| ds.parent_ways(m).len() == 1 && ds.node(m).tags.is_empty();
            let mut along = 0.0;
            let mut placed = None;
            for k in 1..path.len() {
                let (a, b) = (ds.coord(path[k - 1]), ds.coord(path[k]));
                let seg = meters(a, b);
                if along + seg >= want {
                    let t = ((want - along) / seg.max(1e-6)).clamp(0.0, 1.0);
                    let (dx, dy) = local(a, b);
                    // An existing node close by will do.
                    if (1.0 - t) * seg < 1.5 && plain(path[k]) {
                        placed = Some((path[k], (dx, dy), None));
                    } else if t * seg < 1.5 && plain(path[k - 1]) {
                        placed = Some((path[k - 1], (dx, dy), None));
                    } else {
                        let p = offset(a, dx * t, dy * t);
                        let nn = ds.alloc_node(p);
                        placed = Some((nn, (dx, dy), Some((path[k - 1], path[k]))));
                    }
                    break;
                }
                along += seg;
            }
            let Some((node, d, insert)) = placed else { return };
            if let Some((before, after)) = insert {
                cmd.push(ds.create_edit(Prim::Node(node)));
                let mut nodes = ds.way(arm.way).nodes.clone();
                if mapache_tools::insert_between(&mut nodes, before, after, node) {
                    cmd.push(Edit::WayNodes { way: arm.way, nodes });
                }
            }
            (node, d)
        }
    };
    // The node's kind, and the way says the same.
    let kind = kind_tags(ds, Prim::Node(on_road), v);
    let mut c = changes(&kind);
    c.push(("highway", Some("crossing")));
    let tags = ds.tags_with(Prim::Node(on_road), &c);
    cmd.push(Edit::Tags { prim: Prim::Node(on_road), tags });
    // Across the road (at a slant where the street beside runs so):
    // kerbs where it meets the road's edges, ends a step beyond.
    let len = (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(1e-9);
    let d = (dir.0 / len, dir.1 / len);
    let left = (-d.1, d.0);
    let across = (ua * d.0 + un * left.0, ua * d.1 + un * left.1);
    let slant = un.abs().max(0.3);
    let o = ds.coord(on_road);
    let half = road_width(ds, arm.way) / 2.0 / slant;
    let beyond = shape.beyond / slant;
    // Generated ones never cross another street from kerb to kerb (where
    // a street splits into two carriageways): left out.
    if v.is_none() {
        let k1 = offset(o, -across.0 * half, -across.1 * half);
        let k2 = offset(o, across.0 * half, across.1 * half);
        if crosses_a_street(ds, &[k1, k2], Some(arm.way)) {
            cmd.edits.truncate(start);
            return;
        }
    }
    let mut nodes = Vec::new();
    for s in [-1.0, 1.0] {
        let kerb_at = offset(o, across.0 * half * s, across.1 * half * s);
        // Out to where the sidewalk on that side runs (left: +1).
        let reach = across_at[if s > 0.0 { 0 } else { 1 }].map_or(half + beyond, |d| (d / slant).max(half + 0.3 / slant));
        let end_at = offset(o, across.0 * reach * s, across.1 * reach * s);
        let kerb = cmd.add_node(ds, kerb_at);
        let tags = ds.tags_with(Prim::Node(kerb), &[("barrier", Some("kerb"))]);
        cmd.push(Edit::Tags { prim: Prim::Node(kerb), tags });
        // Past the kerb only when that doesn't run into another street
        // (a narrow median between carriageways): else it ends there.
        let end = if crosses_a_street(ds, &[kerb_at, end_at], Some(arm.way)) {
            kerb
        } else {
            crossing_end_at(ds, end_at).or_else(|| join_sidewalk(ds, cmd, end_at)).unwrap_or_else(|| {
                let e = cmd.add_node(ds, end_at);
                e
            })
        };
        nodes.push((end, kerb));
    }
    let mut list = vec![nodes[0].0, nodes[0].1, on_road, nodes[1].1, nodes[1].0];
    list.dedup();
    let way = cmd.add_way(ds, list);
    let mut c = changes(&kind);
    c.extend([("highway", Some("footway")), ("footway", Some("crossing"))]);
    let tags = ds.tags_with(Prim::Way(way), &c);
    cmd.push(Edit::Tags { prim: Prim::Way(way), tags });
}

/// Whether a line crosses any street (but `except`).
pub fn crosses_a_street(ds: &DataSet, line: &[LatLon], except: Option<WayIdx>) -> bool {
    let b = mapache_core::BBox::around(line.iter().copied());
    let o = line[0];
    let xy: Vec<(f64, f64)> = line.iter().map(|&p| local(o, p)).collect();
    ds.ways_in(&b).into_iter().filter(|&w| crate::is_street(ds, w) && Some(w) != except).any(|w| {
        let s: Vec<(f64, f64)> = ds.way(w).nodes.iter().map(|&n| local(o, ds.coord(n))).collect();
        s.windows(2).any(|q| {
            xy.windows(2).any(|a| {
                // Their ends included.
                mapache_core::plane::line_crossing([a[0].0, a[0].1], [a[1].0, a[1].1], [q[0].0, q[0].1], [q[1].0, q[1].1]).is_some_and(|(t, u)| (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
            })
        })
    })
}

/// A separately drawn sidewalk within 4 m of `p`: a node of it there
/// (an existing one close by, else a new one put into it).
/// The end of another crossing within 20 cm of `p`: at a corner
/// the crossings over its two streets end on the same spot (worked out
/// each on its own, a few centimeters apart), one node for both.
fn crossing_end_at(ds: &DataSet, p: LatLon) -> Option<NodeIdx> {
    let b = mapache_core::geodesy::grown(&mapache_core::BBox::point(p), 1.0);
    ds.ways_in(&b)
        .into_iter()
        .filter(|&w| ds.is_live(Prim::Way(w)) && ds.tag(Prim::Way(w), "footway") == Some("crossing"))
        .flat_map(|w| {
            let ns = &ds.way(w).nodes;
            [ns.first().copied(), ns.last().copied()]
        })
        .flatten()
        .map(|e| (meters(ds.coord(e), p), e))
        .filter(|(d, _)| *d < 0.5)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
}

fn join_sidewalk(ds: &mut DataSet, cmd: &mut Command, p: LatLon) -> Option<NodeIdx> {
    let hit = ds.nearest_segment(p, 4.0, |w| ds.tag(Prim::Way(w), "footway") == Some("sidewalk"))?;
    let (w, i, q) = (hit.way, hit.i, hit.at);
    let ns = ds.way(w).nodes.clone();
    for &k in [ns[i], ns[i + 1]].iter() {
        if meters(ds.coord(k), q) < 1.0 {
            return Some(k);
        }
    }
    let nn = cmd.add_node(ds, q);
    let mut nodes = ns;
    nodes.insert(i + 1, nn);
    cmd.push(Edit::WayNodes { way: w, nodes });
    Some(nn)
}
