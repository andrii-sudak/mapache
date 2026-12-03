//! How a junction's lanes connect: `type=connectivity` relations (from a
//! way, via a node, to a way) whose `connectivity` says, for each lane
//! coming in, the lanes it goes on to: `1:1|2:2,3`, lanes numbered from 1
//! on the left as driven, `bw` the centre lane both ways use, `(n)` a lane
//! reached only by changing lanes. Without one, lanes connect as usual.
//!
//! Tool `lanes_connect` {node, from, to, value}: sets the relation from →
//! node → to (value null or empty: none, as usual). Checks find relations
//! that can't be right.

use mapache_core::{Command, DataSet, Edit, Member, NodeIdx, Prim, RelIdx, WayIdx};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use mapache_validator::{issue, Issue, Severity};
use serde_json::Value;

use crate::tags::{self, Turns};

/// A lane in a connectivity value: a number from the left, or the centre
/// lane both ways use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneId {
    Bw,
    N(u32),
}

impl LaneId {
    /// Whether a road with `n` lanes this way (and a lane both ways use,
    /// `bw`) has this lane.
    fn fits(&self, n: usize, bw: bool) -> bool {
        match self {
            LaneId::Bw => bw,
            LaneId::N(k) => (*k as usize) <= n,
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "bw" => Some(LaneId::Bw),
            n => n.parse().ok().filter(|&n| n > 0).map(LaneId::N),
        }
    }
}

impl std::fmt::Display for LaneId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            LaneId::Bw => write!(f, "bw"),
            LaneId::N(n) => write!(f, "{n}"),
        }
    }
}

/// Each lane coming in, the lanes it goes on to (true: only by changing
/// lanes).
pub type Links = Vec<(LaneId, Vec<(LaneId, bool)>)>;

/// `1:1|2:2,(3)` → links.
pub fn parse(v: &str) -> Result<Links, String> {
    let mut out: Links = Vec::new();
    for part in v.split('|').map(str::trim).filter(|p| !p.is_empty()) {
        let (from, to) = part.split_once(':').ok_or_else(|| format!("no \":\" in {part}"))?;
        let from = LaneId::parse(from).ok_or_else(|| format!("not a lane: {from}"))?;
        let mut tos = Vec::new();
        for t in to.split(',').map(str::trim) {
            let (t, optional) = match t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
                Some(x) => (x, true),
                None => (t, false),
            };
            tos.push((LaneId::parse(t).ok_or_else(|| format!("not a lane: {t}"))?, optional));
        }
        if out.iter().any(|(f, _)| *f == from) {
            return Err(format!("lane {from} said twice"));
        }
        out.push((from, tos));
    }
    Ok(out)
}

/// Links → `1:1|2:2,(3)`, in lane order; lanes going nowhere left out.
pub fn format(links: &Links) -> String {
    let mut v: Vec<&(LaneId, Vec<(LaneId, bool)>)> = links.iter().filter(|(_, t)| !t.is_empty()).collect();
    v.sort_by_key(|(f, _)| *f);
    v.iter()
        .map(|(f, tos)| {
            let mut tos = tos.clone();
            tos.sort();
            tos.dedup_by_key(|t| t.0);
            let t: Vec<String> = tos.iter().map(|(t, o)| if *o { format!("({t})") } else { t.to_string() }).collect();
            format!("{f}:{}", t.join(","))
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// A road at a junction node, ending there.
#[derive(Clone, Debug)]
pub struct Arm {
    pub way: WayIdx,
    /// The node is the way's last (the way runs toward it).
    pub ends_here: bool,
    /// Lanes driven toward the node, and away from it.
    pub lanes_in: usize,
    pub lanes_out: usize,
    /// It has a centre lane both ways use.
    pub bw: bool,
    /// The arrows of the lanes coming in, left to right as driven.
    pub turns_in: Vec<Turns>,
    /// Its lanes are tagged.
    pub tagged: bool,
    /// Which way it leaves the junction (unit, east and north).
    pub dir: (f64, f64),
    /// How wide it is, in lanes; where each lane coming in, going out and
    /// its centre lane is across it, in lanes right of its middle as seen
    /// from the junction looking along it.
    pub width: f32,
    pub x_in: Vec<f32>,
    pub x_out: Vec<f32>,
    pub x_bw: Option<f32>,
}

/// The roads ending at `n`, and how many roads go through it (those need
/// splitting there before their lanes can be connected).
pub fn arms(ds: &DataSet, n: NodeIdx) -> (Vec<Arm>, usize) {
    let mut arms = Vec::new();
    let mut through = 0;
    for w in ds.parent_ways(n) {
        if !crate::is_road(ds, w) {
            continue;
        }
        let nodes = &ds.way(w).nodes;
        let (first, last) = (nodes[0] == n, nodes[nodes.len() - 1] == n);
        if !first && !last || ds.way(w).is_closed() {
            through += 1;
            continue;
        }
        let l = tags::read(ds, w);
        let (din, dout) = if last { ("forward", "backward") } else { ("backward", "forward") };
        let (inward, outward) = (l.dir(din), l.dir(dout));
        // Looking out from the junction: the way's own right, or its left
        // when it runs toward the junction.
        let s = if last { -1.0 } else { 1.0 };
        let o = ds.coord(n).project();
        let q = ds.coord(if last { nodes[nodes.len() - 2] } else { nodes[1] }).project();
        let (dx, dy) = (q.x - o.x, q.y - o.y);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        arms.push(Arm {
            way: w,
            ends_here: last,
            lanes_in: inward.len(),
            lanes_out: outward.len(),
            bw: l.both_ways > 0,
            turns_in: inward.iter().map(|x| x.turns.clone()).collect(),
            tagged: l.tagged,
            dir: (dx / len, dy / len),
            width: l.total().max(1) as f32,
            x_in: (0..inward.len()).map(|i| s * l.lane_x(din, i)).collect(),
            x_out: (0..outward.len()).map(|i| s * l.lane_x(dout, i)).collect(),
            x_bw: l.centre_x().map(|x| s * x),
        });
    }
    (arms, through)
}

/// The connectivity relations from → via → to (via a node).
pub fn is_connectivity(ds: &DataSet, r: RelIdx) -> bool {
    ds.tag(Prim::Relation(r), "type") == Some("connectivity")
}

/// A relation's (from, via, to) members.
pub fn members(ds: &DataSet, r: RelIdx) -> (Vec<Prim>, Vec<Prim>, Vec<Prim>) {
    let (mut f, mut v, mut t) = (vec![], vec![], vec![]);
    for m in &ds.relation(r).members {
        match ds.str(m.role) {
            "from" => f.push(m.prim),
            "via" => v.push(m.prim),
            "to" => t.push(m.prim),
            _ => {}
        }
    }
    (f, v, t)
}

/// The relation from `from` via node `n` to `to`, if there is one.
pub fn find(ds: &DataSet, from: WayIdx, n: NodeIdx, to: WayIdx) -> Option<RelIdx> {
    ds.relations_of(Prim::Node(n)).iter().copied().find(|&r| {
        ds.is_live(Prim::Relation(r)) && is_connectivity(ds, r) && {
            let (f, v, t) = members(ds, r);
            f == [Prim::Way(from)] && v == [Prim::Node(n)] && t == [Prim::Way(to)]
        }
    })
}

/// The links of every relation at `n`: (from, to, value).
pub fn at(ds: &DataSet, n: NodeIdx) -> Vec<(WayIdx, WayIdx, String)> {
    ds.relations_of(Prim::Node(n))
        .iter()
        .filter(|&&r| ds.is_live(Prim::Relation(r)) && is_connectivity(ds, r))
        .filter_map(|&r| {
            let (f, v, t) = members(ds, r);
            match (f.as_slice(), v.as_slice(), t.as_slice()) {
                ([Prim::Way(a)], [Prim::Node(x)], [Prim::Way(b)]) if *x == n => Some((*a, *b, ds.tag(Prim::Relation(r), "connectivity").unwrap_or("").to_string())),
                _ => None,
            }
        })
        .collect()
}

/// One lane connection at a junction, placed: where the lane coming in
/// meets the junction and which way it goes in, where the lane going out
/// leaves it and which way it goes out ([lat, lon], unit east-north), and
/// whether it is only by changing lanes.
#[derive(Clone, Debug)]
pub struct Placed {
    pub from: [f64; 2],
    pub from_dir: [f64; 2],
    pub to: [f64; 2],
    pub to_dir: [f64; 2],
    pub optional: bool,
}

/// The connections of the relations at `n`, lane to lane, each lane's end
/// `stop(way)` metres from the junction along its road.
pub fn placed(ds: &DataSet, n: NodeIdx, stop: &dyn Fn(WayIdx) -> f64) -> Vec<Placed> {
    // Metres on the ground about the junction (for drawing, a few metres
    // out: the local scales are enough).
    let flat = mapache_core::geodesy::Flat::new(ds.coord(n));
    // For lane `id` driven toward (or away from) the junction on `w`: the
    // way out of the junction along it (unit), and the lane's place across.
    let lane = |w: WayIdx, toward: bool, id: LaneId| -> Option<((f64, f64), (f64, f64))> {
        let LaneId::N(i) = id else { return None };
        let nodes = &ds.way(w).nodes;
        let last = nodes[nodes.len() - 1] == n;
        if nodes.len() < 2 || (!last && nodes[0] != n) {
            return None;
        }
        let other = if last { nodes[nodes.len() - 2] } else { nodes[1] };
        let [dx, dy] = flat.to_xy(ds.coord(other));
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        let away = (dx / len, dy / len);
        // The way runs toward the junction when it ends there.
        let run = if last { (-away.0, -away.1) } else { away };
        let right = (run.1, -run.0);
        let l = tags::read(ds, w);
        let dir = if last == toward { "forward" } else { "backward" };
        if i as usize > l.dir(dir).len() {
            return None;
        }
        let x = l.lane_x(dir, i as usize - 1) as f64 * crate::lane_width(ds, w, l.total()) as f64;
        Some((away, (right.0 * x, right.1 * x)))
    };
    let point = |(away, side): ((f64, f64), (f64, f64)), m: f64| {
        let (lat, lon) = flat.to_deg([away.0 * m + side.0, away.1 * m + side.1]);
        [lat, lon]
    };
    let mut out = Vec::new();
    for (from, to, value) in at(ds, n) {
        let Ok(links) = parse(&value) else { continue };
        for (f, tos) in links {
            let Some(a) = lane(from, true, f) else { continue };
            for (t, optional) in tos {
                let Some(b) = lane(to, false, t) else { continue };
                out.push(Placed { from: point(a, stop(from)), from_dir: [-a.0 .0, -a.0 .1], to: point(b, stop(to)), to_dir: [b.0 .0, b.0 .1], optional });
            }
        }
    }
    out
}

/// The connections at `n` as lines on the map, lane to lane: from a little
/// before the junction on the lane coming in to a little after it on the
/// lane going out ([lat, lon] points).
pub fn paths(ds: &DataSet, n: NodeIdx) -> Vec<Vec<[f64; 2]>> {
    let near = placed(ds, n, &|_| 5.0);
    let far = placed(ds, n, &|_| 14.0);
    near.iter().zip(far).map(|(a, b)| vec![b.from, a.from, a.to, b.to]).collect()
}

/// How a road ranks at a junction: its kind (motorway first), then its
/// lanes, then its bus and bike lanes. The highest goes through; the
/// others stop at its edge.
pub fn rank(ds: &DataSet, w: WayIdx) -> (u8, usize, usize) {
    let kind = match ds.tag(Prim::Way(w), "highway").unwrap_or("") {
        "motorway" => 20,
        "motorway_link" => 19,
        "trunk" => 18,
        "trunk_link" => 17,
        "primary" => 16,
        "primary_link" => 15,
        "secondary" => 14,
        "secondary_link" => 13,
        "tertiary" => 12,
        "tertiary_link" => 11,
        "unclassified" => 9,
        "residential" | "busway" => 8,
        "living_street" | "road" => 6,
        "service" => 4,
        _ => 0,
    };
    let l = tags::read(ds, w);
    let extras = l.forward.iter().chain(&l.backward).filter(|x| x.is_bus()).count() + l.cycle.iter().filter(|c| matches!(c.as_deref(), Some("lane" | "track"))).count();
    (kind, if l.tagged { l.total() } else { 0 }, extras)
}

/// The roads going through junction `n` uncut: the highest ranked, and the
/// road it goes on as (ahead within 60°, or 90° under the same name; the
/// one of the same name, else the straightest) when it ends there; between roads ranked the same, one that goes on
/// straight across. Every other road stops at their edge.
pub fn through(ds: &DataSet, n: NodeIdx) -> Vec<WayIdx> {
    let roads: Vec<WayIdx> = ds.ways_of(n).filter(|&w| crate::is_road(ds, w)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    // A link (slip road) that ends where it joins a road, not going on as
    // another link, gives way to it whatever it ranks.
    let link = |w: WayIdx| ds.tag(Prim::Way(w), "highway").is_some_and(|h| h.ends_with("_link"));
    let joining = |w: WayIdx| link(w) && is_end(ds, w, n) && !roads.iter().any(|&o| o != w && link(o));
    // A roundabout's ring goes through: the roads at it give way.
    let ring = |w: WayIdx| crate::is_ring(ds, w);
    let candidates: Vec<WayIdx> = if roads.iter().any(|&w| ring(w)) { roads.iter().copied().filter(|&w| ring(w)).collect() } else { roads.iter().copied().filter(|&w| !joining(w)).collect() };
    let pool = if candidates.is_empty() { &roads } else { &candidates };
    // The highest kind of road; among those, one going on across the
    // junction before one ending there (a T's stem doesn't cut the road
    // it meets), then more lanes, bus and bike lanes; else the first.
    // (Each ranked once: it reads the lanes' tags.)
    let ranks: Vec<(WayIdx, (u8, usize, usize))> = pool.iter().map(|&w| (w, rank(ds, w))).collect();
    let rank_of = |w: WayIdx| ranks.iter().find(|x| x.0 == w).map_or_else(|| rank(ds, w), |x| x.1);
    let Some(kind) = ranks.iter().map(|x| x.1.0).max() else { return vec![] };
    let groups: Vec<Vec<WayIdx>> = ranks.iter().filter(|x| x.1.0 == kind).map(|x| through_from(ds, n, pool, x.0)).collect();
    let goes_on = |g: &Vec<WayIdx>| g.len() == 2 || ds.way(g[0]).nodes.iter().filter(|&&x| x == n).count() == 1 && !is_end(ds, g[0], n);
    let key = |g: &Vec<WayIdx>| (goes_on(g), rank_of(g[0]));
    // The first of the best (max_by_key would take the last).
    let mut best: Option<&Vec<WayIdx>> = None;
    for g in &groups {
        if best.is_none_or(|b| key(g) > key(b)) {
            best = Some(g);
        }
    }
    best.cloned().unwrap_or_default()
}

/// Node `n` is an end of way `w`.
fn is_end(ds: &DataSet, w: WayIdx, n: NodeIdx) -> bool {
    let ns = &ds.way(w).nodes;
    ns[0] == n || ns[ns.len() - 1] == n
}

/// Road `best` and the one it goes on as at `n`, if it ends there.
fn through_from(ds: &DataSet, n: NodeIdx, roads: &[WayIdx], best: WayIdx) -> Vec<WayIdx> {
    let o = ds.coord(n).project();
    // Each way's directions out of the junction (unit).
    let outs = |w: WayIdx| -> Vec<(f64, f64)> {
        let ns = &ds.way(w).nodes;
        (0..ns.len())
            .filter(|&i| ns[i] == n)
            .flat_map(|i| [i.checked_sub(1), (i + 1 < ns.len()).then_some(i + 1)])
            .flatten()
            .map(|j| {
                let p = ds.coord(ns[j]).project();
                let (dx, dy) = (p.x - o.x, p.y - o.y);
                let l = (dx * dx + dy * dy).sqrt().max(1e-9);
                (dx / l, dy / l)
            })
            .collect()
    };
    let mine = outs(best);
    let mut group = vec![best];
    if mine.len() == 1 {
        // Ahead (within 60°, or 90° under the same name): the one of the
        // same name, else the straightest.
        let d = mine[0];
        let name = ds.tag(Prim::Way(best), "name");
        if let Some((w, _)) = roads
            .iter()
            .filter(|&&w| w != best)
            .flat_map(|&w| outs(w).into_iter().map(move |e| (w, d.0 * e.0 + d.1 * e.1)))
            .filter(|&(w, dot)| dot < -0.5 || (dot < 0.0 && name.is_some() && ds.tag(Prim::Way(w), "name") == name))
            .max_by(|a, b| {
                let same = |w: WayIdx| name.is_some() && ds.tag(Prim::Way(w), "name") == name;
                same(a.0).cmp(&same(b.0)).then(b.1.total_cmp(&a.1))
            })
        {
            group.push(w);
        }
    }
    group
}

/// Splits the roads going through junction `n` there, so their lanes can
/// be connected: tool `lanes_split_junction` {node}; the node stays
/// selected.
pub struct SplitAtJunction;

impl Tool for SplitAtJunction {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "lanes_split_junction",
            icon: "scissors",
            name: "Split the roads here",
            description: "Split the roads going through a junction there, so their lanes can be connected (params: node)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let n = mapache_tools::node_param(ds, sel, params, "node", "Select a junction")?;
        let through: Vec<WayIdx> = ds
            .parent_ways(n)
            .into_iter()
            .filter(|&w| {
                let ns = &ds.way(w).nodes;
                crate::is_road(ds, w) && !ds.way(w).is_closed() && ns[0] != n && ns[ns.len() - 1] != n
            })
            .collect();
        if through.is_empty() {
            return Err("No road goes through here".into());
        }
        let mut cmd = Command::new("Split the roads here");
        let mut sp = mapache_tools::split::Splitter::new();
        let at = std::iter::once(n).collect();
        for w in through {
            sp.split(ds, &mut cmd, w, &at);
        }
        // The relations the roads are in get their pieces too.
        sp.finish(ds, &mut cmd);
        Ok(Output { command: cmd, select: Some(vec![Prim::Node(n)]) })
    }
}

pub struct ConnectLanes;

fn way_param(ds: &DataSet, params: &Value, k: &str) -> Result<WayIdx, String> {
    mapache_tools::way_param(ds, &[], params, k, &format!("missing \"{k}\""))
}

impl Tool for ConnectLanes {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "lanes_connect",
            icon: "git-merge",
            name: "Connect lanes",
            description: "Which lanes of a road go on to which of another at a junction, as a connectivity relation (params: node, from, to: way ids, value: 1:1|2:2,(3); null for none, as usual)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let n = mapache_tools::node_param(ds, sel, params, "node", "Select a junction")?;
        let (from, to) = (way_param(ds, params, "from")?, way_param(ds, params, "to")?);
        let (arms, _) = arms(ds, n);
        let arm = |w: WayIdx| arms.iter().find(|a| a.way == w).cloned().ok_or("Both roads must end at the junction (split them there)".to_string());
        let (a, b) = (arm(from)?, arm(to)?);
        let value = params.get("value").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
        let existing = find(ds, from, n, to);
        let mut cmd = Command::new("Connect lanes");
        let Some(value) = value else {
            // None: as usual, the relation goes.
            if let Some(r) = existing {
                cmd.push(ds.delete_edit(Prim::Relation(r)));
            }
            return Ok(Output { command: cmd, select: None });
        };
        let links = parse(value)?;
        for (f, tos) in &links {
            if !f.fits(a.lanes_in, a.bw) {
                return Err(format!("lane {f} doesn't come in"));
            }
            if let Some((t, _)) = tos.iter().find(|(t, _)| !t.fits(b.lanes_out, b.bw)) {
                return Err(format!("lane {t} doesn't go out"));
            }
        }
        let value = format(&links);
        let r = match existing {
            Some(r) => r,
            None => {
                let (fr, vi, tr) = (ds.intern("from"), ds.intern("via"), ds.intern("to"));
                cmd.add_relation(ds, vec![Member { prim: Prim::Way(from), role: fr }, Member { prim: Prim::Node(n), role: vi }, Member { prim: Prim::Way(to), role: tr }])
            }
        };
        let t = ds.tags_with(Prim::Relation(r), &[("type", Some("connectivity")), ("connectivity", Some(&value))]);
        cmd.push(Edit::Tags { prim: Prim::Relation(r), tags: t });
        Ok(Output { command: cmd, select: None })
    }
}

pub const CATALOG: &[(&str, &str)] = &[
    ("ln_conn_members", "Lane connectivity without one from, via and to"),
    ("ln_conn_value", "Lane connectivity that can't be read"),
    ("ln_conn_lanes", "Lane connectivity to lanes the roads don't have"),
];

/// The lanes of `w` driven toward (or away from) the place it touches
/// `via` at, and its centre lane: None when it doesn't end there.
fn lanes_at(ds: &DataSet, w: WayIdx, via: &[NodeIdx], toward: bool) -> Option<(usize, bool)> {
    let nodes = &ds.way(w).nodes;
    let last = via.contains(&nodes[nodes.len() - 1]);
    if !last && !via.contains(&nodes[0]) {
        return None;
    }
    let l = tags::read(ds, w);
    let n = if last == toward { l.forward.len() } else { l.backward.len() };
    Some((n, l.both_ways > 0))
}

pub fn check(ds: &DataSet, p: Prim, out: &mut Vec<Issue>) {
    let Prim::Relation(r) = p else { return };
    if !ds.is_live(p) || !is_connectivity(ds, r) {
        return;
    }
    let issue = |code: &'static str, message: &str, detail: String| issue(Severity::Warning, code, message, detail, vec![p], None);
    let (f, v, t) = members(ds, r);
    let (Some(&[Prim::Way(from)]), Some(&[Prim::Way(to)]), false) = (Some(f.as_slice()), Some(t.as_slice()), v.is_empty()) else {
        out.push(issue("ln_conn_members", "Lane connectivity without one from, via and to", format!("from {}, via {}, to {}", f.len(), v.len(), t.len())));
        return;
    };
    let value = ds.tag(p, "connectivity").unwrap_or("");
    let links = match parse(value) {
        Ok(l) if !l.is_empty() => l,
        Ok(_) => return out.push(issue("ln_conn_value", "Lane connectivity that can't be read", "connectivity is empty".into())),
        Err(e) => return out.push(issue("ln_conn_value", "Lane connectivity that can't be read", e)),
    };
    let via: Vec<NodeIdx> = mapache_tools::split::via_nodes(ds, r).into_iter().collect();
    let (Some((n_in, bw_in)), Some((n_out, bw_out))) = (lanes_at(ds, from, &via, true), lanes_at(ds, to, &via, false)) else { return };
    let bad: Vec<String> = links
        .iter()
        .flat_map(|(f, tos)| {
            let mut v = Vec::new();
            if !f.fits(n_in, bw_in) {
                v.push(format!("from {f}"));
            }
            v.extend(tos.iter().filter(|(t, _)| !t.fits(n_out, bw_out)).map(|(t, _)| format!("to {t}")));
            v
        })
        .collect();
    if !bad.is_empty() {
        out.push(issue("ln_conn_lanes", "Lane connectivity to lanes the roads don't have", bad.join(", ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};
    use serde_json::json;

    #[test]
    fn values_read_and_written() {
        let l = parse("1:1|2:2,(3)|bw:bw").unwrap();
        assert_eq!(l[1], (LaneId::N(2), vec![(LaneId::N(2), false), (LaneId::N(3), true)]));
        assert_eq!(format(&l), "bw:bw|1:1|2:2,(3)");
        assert!(parse("1,2:1").is_err());
        assert!(parse("1:1|1:2").is_err());
    }

    /// A T: way 100 (2 lanes one way) ends at node 2, where ways 200 and
    /// 300 (two-way, 1 + 1) start.
    fn junction() -> (DataSet, NodeIdx, [WayIdx; 3]) {
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id, lat, lon| ds.load_node(Meta { id, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(lat, lon));
        let (a, j, b, c) = (node(&mut ds, 1, 0.0, -0.001), node(&mut ds, 2, 0.0, 0.0), node(&mut ds, 3, 0.001, 0.0), node(&mut ds, 4, -0.001, 0.0));
        let mut way = |id, tags: &[(&str, &str)], nodes| {
            let t = ds.make_tags(tags.iter().copied());
            ds.load_way(Meta { id, version: 1, ..Default::default() }, t, nodes)
        };
        let w1 = way(100, &[("highway", "primary"), ("oneway", "yes"), ("lanes", "2")], vec![a, j]);
        let w2 = way(200, &[("highway", "primary"), ("lanes", "2")], vec![j, b]);
        let w3 = way(300, &[("highway", "primary"), ("lanes", "2")], vec![j, c]);
        ds.finish_load();
        (ds, j, [w1, w2, w3])
    }

    #[test]
    fn the_main_road_goes_through() {
        // The T: 200 and 300 (both primary, 2 lanes) go on into each other
        // north–south; 100 (2 lanes one way) comes in from the west: ranked
        // the same, the straight pair goes through.
        let (mut ds, j, [w1, w2, w3]) = junction();
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
        // The road from the west ends there (a T's stem): given a bus lane,
        // or more lanes, it still doesn't cut the road it meets.
        let tags = ds.tags_with(Prim::Way(w1), &[("bus:lanes", Some("yes|designated"))]);
        ds.apply_all(vec![Edit::Tags { prim: Prim::Way(w1), tags }]);
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
        let tags = ds.tags_with(Prim::Way(w1), &[("bus:lanes", None), ("lanes", Some("3"))]);
        ds.apply_all(vec![Edit::Tags { prim: Prim::Way(w1), tags }]);
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
        // Going on as a road straight ahead (a crossing), it wins with them.
        let (a, b) = (ds.way(w1).nodes[0], ds.way(w1).nodes[1]);
        let east = ds.load_node(mapache_core::Meta { id: 9, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, 0.001));
        ds.apply_all(vec![Edit::WayNodes { way: w1, nodes: vec![a, b, east] }]);
        assert_eq!(through(&ds, j), vec![w1]);
        // A road of a higher kind wins whatever its lanes, going on as the
        // road straight ahead (even of a lower kind).
        let tags = ds.tags_with(Prim::Way(w2), &[("highway", Some("trunk"))]);
        ds.apply_all(vec![Edit::Tags { prim: Prim::Way(w2), tags }]);
        assert_eq!(through(&ds, j), vec![w2, w3]);
    }

    #[test]
    fn a_link_gives_way_where_it_joins() {
        // 100 a secondary link ending where 200 and 300 (tertiary) go on
        // into each other: they go through, the link stops at their edge.
        let (mut ds, j, [w1, w2, w3]) = junction();
        let tags = ds.tags_with(Prim::Way(w1), &[("highway", Some("secondary_link"))]);
        let mut edits = vec![Edit::Tags { prim: Prim::Way(w1), tags }];
        for w in [w2, w3] {
            edits.push(Edit::Tags { prim: Prim::Way(w), tags: ds.tags_with(Prim::Way(w), &[("highway", Some("tertiary"))]) });
        }
        ds.apply_all(edits);
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
        // Where links meet each other they count again: here 200, now a
        // link too, goes on straight into 300 and they go through.
        let tags = ds.tags_with(Prim::Way(w2), &[("highway", Some("secondary_link"))]);
        ds.apply_all(vec![Edit::Tags { prim: Prim::Way(w2), tags }]);
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
    }

    #[test]
    fn a_roundabout_goes_through() {
        // 200 and 300 a roundabout's ring (one lane), 100 coming in with
        // three: the ring still goes through.
        let (mut ds, j, [w1, w2, w3]) = junction();
        let mut edits = vec![Edit::Tags { prim: Prim::Way(w1), tags: ds.tags_with(Prim::Way(w1), &[("lanes", Some("3")), ("highway", Some("trunk"))]) }];
        for w in [w2, w3] {
            edits.push(Edit::Tags { prim: Prim::Way(w), tags: ds.tags_with(Prim::Way(w), &[("junction", Some("roundabout")), ("lanes", Some("1"))]) });
        }
        ds.apply_all(edits);
        let mut t = through(&ds, j);
        t.sort();
        assert_eq!(t, vec![w2, w3]);
    }

    #[test]
    fn a_closed_one_way_road_is_a_ring() {
        // Untagged as a roundabout, a road closed on itself one way round
        // goes through where a road with more lanes comes in.
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id, lat, lon| ds.load_node(Meta { id, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(lat, lon));
        let ring: Vec<NodeIdx> = (0..8).map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 8.0;
            node(&mut ds, 10 + k, 0.0002 * a.sin(), 0.0002 * a.cos())
        }).collect();
        let far = node(&mut ds, 1, 0.0, 0.002);
        let mut way = |id, tags: &[(&str, &str)], nodes| {
            let t = ds.make_tags(tags.iter().copied());
            ds.load_way(Meta { id, version: 1, ..Default::default() }, t, nodes)
        };
        let mut closed = ring.clone();
        closed.push(ring[0]);
        let r = way(100, &[("highway", "residential"), ("oneway", "yes"), ("lanes", "1")], closed.clone());
        let arm = way(200, &[("highway", "residential"), ("oneway", "yes"), ("lanes", "2")], vec![far, ring[0]]);
        // One way round said any way OSM says it; two ways round, no ring.
        let one = way(300, &[("highway", "residential"), ("oneway", "1")], closed.clone());
        let two = way(400, &[("highway", "residential"), ("oneway", "no")], closed);
        ds.finish_load();
        assert!(crate::is_ring(&ds, r) && !crate::is_ring(&ds, arm));
        assert!(crate::is_ring(&ds, one) && !crate::is_ring(&ds, two));
        assert_eq!(through(&ds, ring[0]), vec![r]);
    }

    #[test]
    fn roads_through_split_at_the_junction() {
        let (mut ds, j, [w1, w2, _]) = junction();
        // Join 100 and 200 into one way through the junction.
        let a = ds.way(w1).nodes[0];
        let b = ds.way(w2).nodes[1];
        ds.apply_all(vec![Edit::WayNodes { way: w1, nodes: vec![a, j, b] }, ds.delete_edit(Prim::Way(w2))]);
        assert_eq!(arms(&ds, j).1, 1);
        let (t, role) = (ds.make_tags([("type", "route"), ("route", "bus")]), ds.intern(""));
        let route = ds.load_relation(Meta { id: 300, version: 1, ..Default::default() }, t, vec![Member { prim: Prim::Way(w1), role }]);
        ds.finish_load();
        let out = SplitAtJunction.run(&mut ds, &[], &json!({ "node": "n2" })).unwrap();
        ds.apply_all(out.command.edits);
        let (after, through) = arms(&ds, j);
        assert_eq!((after.len(), through), (3, 0));
        // The route along the road has both pieces.
        assert_eq!(ds.relation(route).members.len(), 2);
    }

    #[test]
    fn a_relation_set_and_removed() {
        let (mut ds, j, [w1, w2, _]) = junction();
        let (arms, through) = arms(&ds, j);
        assert_eq!((arms.len(), through), (3, 0));
        assert_eq!((arms[0].lanes_in, arms[0].lanes_out), (2, 0));
        // Way 100 comes from the west: it leaves the junction westward; its
        // lanes, seen from the junction looking west, left one on the right.
        assert!(arms[0].dir.0 < -0.99);
        assert_eq!(arms[0].x_in, vec![0.5, -0.5]);
        // Way 200 goes north: lanes out on the right looking north.
        assert!(arms[1].dir.1 > 0.99);
        assert_eq!((arms[1].x_in.clone(), arms[1].x_out.clone()), (vec![-0.5], vec![0.5]));
        let out = ConnectLanes.run(&mut ds, &[], &json!({ "node": "n2", "from": "w100", "to": "w200", "value": "1:1|2:(1)" })).unwrap();
        ds.apply_all(out.command.edits);
        let r = find(&ds, w1, j, w2).unwrap();
        assert_eq!(ds.tag(Prim::Relation(r), "connectivity"), Some("1:1|2:(1)"));
        let mut issues = Vec::new();
        check(&ds, Prim::Relation(r), &mut issues);
        assert!(issues.is_empty());
        // A lane the road out doesn't have: refused.
        assert!(ConnectLanes.run(&mut ds, &[], &json!({ "node": "n2", "from": "w100", "to": "w200", "value": "1:2" })).is_err());
        // None: back to as usual.
        let out = ConnectLanes.run(&mut ds, &[], &json!({ "node": "n2", "from": "w100", "to": "w200", "value": null })).unwrap();
        ds.apply_all(out.command.edits);
        assert!(find(&ds, w1, j, w2).is_none());
    }
}
