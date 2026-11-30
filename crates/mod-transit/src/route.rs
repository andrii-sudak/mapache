//! Reading a public transport route (PTv2): its stops and platforms, the
//! ways it drives along in order, and what's wrong with it.
//!
//! PTv2: `type=route`, `route=bus|tram|train|…`,
//! `public_transport:version=2`; members are first the stops and
//! platforms in travel order (roles `stop`, `platform`, and their
//! `_entry_only`/`_exit_only` variants), then the ways in travel order
//! (empty role), each continuing where the previous one ends.

use mapache_core::{DataSet, LatLon, Member, NodeIdx, Prim, RelIdx, WayIdx};
use rustc_hash::FxHashSet;

pub const ROUTE_TYPES: &[&str] = &["bus", "minibus", "trolleybus", "tram", "train", "subway", "light_rail", "monorail", "ferry", "share_taxi", "coach", "funicular", "aerialway"];

/// Route types that run on roads (and must keep to what buses may use).
pub const ROAD_MODES: &[&str] = &["bus", "minibus", "trolleybus", "coach", "share_taxi"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Stop,
    Platform,
    Way,
    Other,
}

pub fn role_of(role: &str, p: Prim) -> Role {
    match role {
        "stop" | "stop_entry_only" | "stop_exit_only" | "forward_stop" | "backward_stop" => Role::Stop,
        "platform" | "platform_entry_only" | "platform_exit_only" | "forward_platform" | "backward_platform" => Role::Platform,
        "" | "forward" | "backward" if matches!(p, Prim::Way(_)) => Role::Way,
        _ => Role::Other,
    }
}

pub fn is_route(ds: &DataSet, r: RelIdx) -> bool {
    let p = Prim::Relation(r);
    ds.tag(p, "type") == Some("route") && ds.tag(p, "route").is_some_and(|t| ROUTE_TYPES.contains(&t))
}

pub fn is_route_master(ds: &DataSet, r: RelIdx) -> bool {
    ds.tag(Prim::Relation(r), "type") == Some("route_master")
}

/// A stop area: a stop or station with its platforms, stop positions,
/// entrances…
pub fn is_stop_area(ds: &DataSet, r: RelIdx) -> bool {
    ds.tag(Prim::Relation(r), "public_transport") == Some("stop_area")
}

/// Stop areas that belong together (an interchange).
pub fn is_stop_area_group(ds: &DataSet, r: RelIdx) -> bool {
    ds.tag(Prim::Relation(r), "public_transport") == Some("stop_area_group")
}

/// Members of a stop area whose role doesn't fit: stop positions take
/// "stop", platforms "platform", the rest (station, entrances) none.
/// (member index, object, the role it should have).
pub fn stop_area_wrong_roles(ds: &DataSet, r: RelIdx) -> Vec<(usize, Prim, &'static str)> {
    let mut out = Vec::new();
    for (i, m) in ds.relation(r).members.iter().enumerate() {
        if !ds.is_live(m.prim) {
            continue;
        }
        let role = ds.str(m.role);
        let want = match guess_role(ds, m.prim) {
            Some("stop") => "stop",
            Some("platform") => "platform",
            _ => "",
        };
        let fits = role == want || (want != "" && role.starts_with(want) && (role.ends_with("_entry_only") || role.ends_with("_exit_only")));
        if !fits {
            out.push((i, m.prim, want));
        }
    }
    out
}

/// The routes that call at an object (a stop, a platform) or at any
/// member of a stop area.
pub fn routes_at(ds: &DataSet, p: Prim) -> Vec<RelIdx> {
    let objects: Vec<Prim> = match p {
        Prim::Relation(r) => ds.relation(r).members.iter().map(|m| m.prim).collect(),
        other => vec![other],
    };
    let mut out: Vec<RelIdx> = Vec::new();
    for o in objects {
        for &r in ds.relations_of(o) {
            if is_route(ds, r) && !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out
}

/// PTv1 routes (version=1) follow other rules; they aren't checked.
pub fn is_ptv1(ds: &DataSet, r: RelIdx) -> bool {
    ds.tag(Prim::Relation(r), "public_transport:version") == Some("1")
}

/// The first route among the selection.
pub fn selected_route(ds: &DataSet, sel: &[Prim]) -> Option<RelIdx> {
    sel.iter().find_map(|&p| match p {
        Prim::Relation(r) if ds.is_live(p) && is_route(ds, r) => Some(r),
        _ => None,
    })
}

/// The role a member should have, from its tags: "stop", "platform" or
/// "" (a way to drive along). None: nothing to say.
pub fn guess_role(ds: &DataSet, p: Prim) -> Option<&'static str> {
    let t = |k| ds.tag(p, k);
    if t("public_transport") == Some("stop_position") || (matches!(p, Prim::Node(_)) && matches!(t("railway"), Some("stop" | "halt" | "tram_stop"))) {
        Some("stop")
    } else if t("public_transport") == Some("platform") || t("highway") == Some("bus_stop") || matches!(t("railway"), Some("platform")) {
        Some("platform")
    } else if matches!(p, Prim::Way(_)) && (t("highway").is_some() || t("railway").is_some() || t("route") == Some("ferry")) {
        Some("")
    } else {
        None
    }
}

/// How a way is driven: from its first node to its last, or back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Forward,
    Backward,
    /// A closed way (roundabout) entered and left at some nodes.
    Around,
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub struct Analysis {
    /// (member index, object, stop or platform), in member order.
    pub stops: Vec<(usize, Prim, Role)>,
    /// (member index, way, direction).
    pub ways: Vec<(usize, WayIdx, Dir)>,
    /// The route's nodes in travel order.
    pub chain: Vec<NodeIdx>,
    /// For each of `ways`: where in `chain` it starts and ends.
    pub spans: Vec<(usize, usize)>,
    /// Where in `chain` the route goes on after a gap.
    pub breaks: Vec<usize>,
    /// Positions in `ways` that don't continue the previous way.
    pub gap_before: Vec<usize>,
    /// Pairs of consecutive way members that don't connect.
    pub gaps: Vec<(WayIdx, WayIdx)>,
    /// One-way streets driven the wrong way.
    pub against_oneway: Vec<WayIdx>,
    /// Ways buses may not use (footways, railways, …).
    pub not_for_mode: Vec<WayIdx>,
    /// Stop positions not on any of the route's ways.
    pub stops_off_route: Vec<Prim>,
    /// A stop or platform listed after the ways.
    pub stops_after_ways: bool,
    /// Stops and platforms whose place in the list doesn't match where
    /// they are along the route.
    pub out_of_order: Vec<Prim>,
    /// (member index, object, the role it should have).
    pub wrong_roles: Vec<(usize, Prim, &'static str)>,
    /// Members not downloaded: the analysis is partial.
    pub incomplete: bool,
    pub length_m: f64,
    /// Stretches left out of `length_m`: they touch a node not downloaded.
    pub length_partial: bool,
    pub missing_tags: Vec<&'static str>,
}

pub fn dist_m(p: LatLon, q: LatLon) -> f64 {
    mapache_core::geodesy::distance(p, q)
}

/// Metres along `nodes`, and whether stretches were left out: those
/// touching a node not downloaded, whose place isn't known (its
/// placeholder sits at 0°, 0°, thousands of kilometres away).
use mapache_core::measure::path_length_partial as nodes_length;

/// A way's length in metres, and whether part of it is unknown (see
/// `nodes_length`).
pub fn way_length(ds: &DataSet, w: WayIdx) -> (f64, bool) {
    nodes_length(ds, &ds.way(w).nodes)
}

/// Kilometres as shown, "≥ " before them when part is unknown.
pub fn km(m: f64, partial: bool) -> String {
    format!("{}{:.1}", if partial { "≥ " } else { "" }, m / 1000.0)
}

/// Where a stop or platform is (a platform drawn as a way: its middle;
/// not a relation).
pub fn place(ds: &DataSet, p: Prim) -> Option<LatLon> {
    ds.point_of(p).filter(|_| !matches!(p, Prim::Relation(_)))
}

/// Is the way one-way, and in which sense? Some(true): only
/// first→last; Some(false): only last→first (the reading every module
/// shares, `mapache_core::highway::oneway`).
fn oneway(ds: &DataSet, w: WayIdx) -> Option<bool> {
    match mapache_core::highway::oneway(ds, w) {
        1 => Some(true),
        -1 => Some(false),
        _ => None,
    }
}

/// May this vehicle drive the way against its one-way sense? A
/// contraflow lane or access for buses: `oneway:bus=no`,
/// `bus:backward=designated`, `bus:lanes:backward=designated`,
/// `lanes:psv:backward=1`, `busway=opposite_lane`… (`backward` is the
/// sense against the way, here the sense the route drives).
fn contraflow(ds: &DataSet, w: WayIdx, mode: &str, sense: &str) -> bool {
    if !ROAD_MODES.contains(&mode) {
        return false;
    }
    let t = |k: &str| ds.tag(Prim::Way(w), k);
    let yes = |v: Option<&str>| matches!(v, Some("yes" | "designated" | "permissive"));
    let lanes = |v: Option<&str>| v.is_some_and(|v| v.split('|').any(|l| matches!(l, "yes" | "designated" | "permissive")));
    let count = |v: Option<&str>| v.and_then(|v| v.parse::<u32>().ok()).is_some_and(|n| n > 0);
    let opposite = |v: Option<&str>| matches!(v, Some("opposite_lane" | "opposite_track" | "opposite"));
    [mode, "bus", "psv"].iter().any(|v| {
        t(&format!("oneway:{v}")) == Some("no")
            || yes(t(&format!("{v}:{sense}")))
            || lanes(t(&format!("{v}:lanes:{sense}")))
            || count(t(&format!("lanes:{v}:{sense}")))
    }) || opposite(t("busway"))
        || opposite(t("busway:left"))
        || opposite(t("busway:right"))
        || opposite(t("busway:both"))
}

/// Can the route's vehicle drive along the way in this sense (first→last
/// node when `forward`)? For finding paths: buses on roads they may use,
/// trams on tram tracks, trains on railways.
pub fn can_drive(ds: &DataSet, w: WayIdx, mode: &str, forward: bool) -> bool {
    let t = |k| ds.tag(Prim::Way(w), k);
    let fits = if ROAD_MODES.contains(&mode) {
        t("highway").is_some() && usable(ds, w, mode)
    } else {
        match mode {
            "tram" => t("railway") == Some("tram"),
            "train" | "light_rail" | "subway" | "monorail" | "funicular" => matches!(t("railway"), Some("rail" | "light_rail" | "subway" | "narrow_gauge" | "monorail" | "funicular")),
            "ferry" => t("route") == Some("ferry"),
            _ => false,
        }
    };
    if !fits {
        return false;
    }
    let one = oneway(ds, w);
    match (one, forward) {
        (Some(true), false) => contraflow(ds, w, mode, "backward"),
        (Some(false), true) => contraflow(ds, w, mode, "forward"),
        _ => true,
    }
}

/// Can a bus (or the route's vehicle) drive here?
fn usable(ds: &DataSet, w: WayIdx, mode: &str) -> bool {
    if !ROAD_MODES.contains(&mode) {
        return true;
    }
    let t = |k| ds.tag(Prim::Way(w), k);
    let allowed = matches!(t("bus"), Some("yes" | "designated")) || matches!(t("psv"), Some("yes" | "designated")) || matches!(t(mode), Some("yes" | "designated"));
    match t("highway") {
        None => false,
        Some(h) if !mapache_core::highway::is_way_value(h) || matches!(h, "footway" | "path" | "cycleway" | "steps" | "pedestrian" | "bridleway") => allowed,
        Some(_) => !matches!(t("access"), Some("no" | "private")) || allowed,
    }
}

/// The nodes of a closed way from `a` to `b`, in its node order.
fn arc(nodes: &[NodeIdx], a: NodeIdx, b: NodeIdx) -> Vec<NodeIdx> {
    let ring = &nodes[..nodes.len() - 1];
    let Some(i) = ring.iter().position(|&n| n == a) else { return nodes.to_vec() };
    let mut out = vec![a];
    for k in 1..=ring.len() {
        let n = ring[(i + k) % ring.len()];
        out.push(n);
        if n == b {
            break;
        }
    }
    out
}

pub fn analyze(ds: &DataSet, r: RelIdx) -> Analysis {
    analyze_members(ds, r, &ds.relation(r).members)
}

/// The analysis of route `r` as if it had these members (to compare
/// orders before changing anything).
pub fn analyze_members(ds: &DataSet, r: RelIdx, members: &[Member]) -> Analysis {
    let rp = Prim::Relation(r);
    let mode = ds.tag(rp, "route").unwrap_or("bus");
    let mut a = Analysis::default();
    let mut seen_way = false;
    for (i, m) in members.iter().enumerate() {
        if !ds.is_live(m.prim) {
            a.incomplete = true;
            continue;
        }
        let role = ds.str(m.role);
        let guess = guess_role(ds, m.prim);
        match role_of(role, m.prim) {
            kind @ (Role::Stop | Role::Platform) => {
                if seen_way {
                    a.stops_after_ways = true;
                }
                let want = match (kind, guess) {
                    (Role::Stop, Some("platform")) => Some(role.replacen("stop", "platform", 1)),
                    (Role::Platform, Some("stop")) => Some(role.replacen("platform", "stop", 1)),
                    _ if role.starts_with("forward_") || role.starts_with("backward_") => Some(role.split_once('_').map(|x| x.1).unwrap_or(role).to_string()),
                    _ => None,
                };
                let kind = match want.as_deref() {
                    Some(w) if w.starts_with("platform") => Role::Platform,
                    Some(w) if w.starts_with("stop") => Role::Stop,
                    _ => kind,
                };
                if let Some(want) = want {
                    a.wrong_roles.push((i, m.prim, leak(&want)));
                }
                a.stops.push((i, m.prim, kind));
            }
            Role::Way => {
                if guess == Some("platform") {
                    // A platform drawn as a way, without its role.
                    a.wrong_roles.push((i, m.prim, "platform"));
                    a.stops.push((i, m.prim, Role::Platform));
                    continue;
                }
                if role != "" {
                    a.wrong_roles.push((i, m.prim, ""));
                }
                seen_way = true;
                if let Prim::Way(w) = m.prim {
                    if ds.way(w).nodes.len() >= 2 {
                        a.ways.push((i, w, Dir::Unknown));
                    }
                }
            }
            Role::Other => {
                // A stop or platform with no role (or a typo).
                if let Some(g @ ("stop" | "platform")) = guess {
                    a.wrong_roles.push((i, m.prim, g));
                    a.stops.push((i, m.prim, if g == "stop" { Role::Stop } else { Role::Platform }));
                    if seen_way {
                        a.stops_after_ways = true;
                    }
                }
            }
        }
    }
    walk(ds, mode, &mut a);
    // Stop positions belong on the route's ways.
    let route_nodes: FxHashSet<NodeIdx> = a.chain.iter().copied().collect();
    for &(_, p, role) in &a.stops {
        if let (Role::Stop, Prim::Node(n)) = (role, p) {
            if !a.ways.is_empty() && !route_nodes.contains(&n) {
                a.stops_off_route.push(p);
            }
        }
    }
    if !a.ways.is_empty() && a.gaps.is_empty() {
        let stops: Vec<Prim> = a.stops.iter().map(|s| s.1).collect();
        a.out_of_order = out_of_order(ds, &a.chain, &stops);
    }
    for k in ["name", "ref", "from", "to"] {
        if ds.tag(rp, k).is_none() {
            a.missing_tags.push(k);
        }
    }
    a
}

/// Interned role strings live as long as the program (there are few).
fn leak(s: &str) -> &'static str {
    match s {
        "stop" => "stop",
        "platform" => "platform",
        "stop_entry_only" => "stop_entry_only",
        "stop_exit_only" => "stop_exit_only",
        "platform_entry_only" => "platform_entry_only",
        "platform_exit_only" => "platform_exit_only",
        _ => "",
    }
}

/// Follow the ways in member order: each must start where the last one
/// ended. Fills directions, chain, gaps, one-way and usability problems.
fn walk(ds: &DataSet, mode: &str, a: &mut Analysis) {
    let mut cur: Option<NodeIdx> = None;
    for k in 0..a.ways.len() {
        let w = a.ways[k].1;
        let nodes = ds.way(w).nodes.clone();
        let (first, last) = (nodes[0], *nodes.last().unwrap());
        let closed = ds.way(w).is_closed();
        let next = a.ways.get(k + 1).map(|x| x.1);
        let touches_next = |n: NodeIdx| next.is_some_and(|nw| ds.way(nw).nodes.contains(&n));
        let mut seg: Vec<NodeIdx>;
        let dir = match cur {
            Some(c) if closed && nodes.contains(&c) => {
                // Leave the roundabout where the next way joins it.
                let exit = nodes.iter().copied().find(|&n| n != c && touches_next(n)).unwrap_or(c);
                seg = arc(&nodes, c, exit);
                cur = Some(exit);
                Dir::Around
            }
            Some(c) if c == first => {
                seg = nodes.clone();
                cur = Some(last);
                Dir::Forward
            }
            Some(c) if c == last => {
                seg = nodes.iter().rev().copied().collect();
                cur = Some(first);
                Dir::Backward
            }
            _ => {
                if cur.is_some() {
                    a.gaps.push((a.ways[k - 1].1, w));
                    a.gap_before.push(k);
                    a.breaks.push(a.chain.len());
                }
                // Start (again): orient towards the next way.
                if closed {
                    let exit = nodes.iter().copied().find(|&n| touches_next(n)).unwrap_or(first);
                    seg = arc(&nodes, first, exit);
                    cur = Some(exit);
                    Dir::Around
                } else if touches_next(last) {
                    seg = nodes.clone();
                    cur = Some(last);
                    Dir::Forward
                } else if touches_next(first) {
                    seg = nodes.iter().rev().copied().collect();
                    cur = Some(first);
                    Dir::Backward
                } else {
                    seg = nodes.clone();
                    cur = Some(last);
                    Dir::Unknown
                }
            }
        };
        a.ways[k].2 = dir;
        // A closed roundabout is driven in part: which sense the route
        // takes it in isn't its node order, so it isn't judged here.
        match (dir, oneway(ds, w).filter(|_| !ds.way(w).is_closed())) {
            (Dir::Backward, Some(true)) if !contraflow(ds, w, mode, "backward") => a.against_oneway.push(w),
            (Dir::Forward, Some(false)) if !contraflow(ds, w, mode, "forward") => a.against_oneway.push(w),
            _ => {}
        }
        if !usable(ds, w, mode) {
            a.not_for_mode.push(w);
        }
        let (m, partial) = nodes_length(ds, &seg);
        a.length_m += m;
        a.length_partial |= partial;
        let start = if a.chain.last() == seg.first() {
            seg.remove(0);
            a.chain.len() - 1
        } else {
            a.chain.len()
        };
        a.chain.extend(seg);
        a.spans.push((start, a.chain.len().saturating_sub(1).max(start)));
    }
}

/// Stops listed in an order that doesn't follow the route: walking the
/// list, each stop should be found ahead of the previous one. A stop is
/// out of order when the nearest route point ahead is much farther than
/// the nearest one overall (it lies behind).
pub fn out_of_order(ds: &DataSet, chain: &[NodeIdx], stops: &[Prim]) -> Vec<Prim> {
    if chain.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut from = 0;
    for &s in stops {
        let Some(at) = place(ds, s) else { continue };
        let (_, best) = nearest_node(ds, chain, 0, at).unwrap();
        match nearest_node(ds, chain, from, at) {
            Some((i, d)) if d <= (best * 2.0).max(best + 30.0) => from = i,
            _ => out.push(s),
        }
    }
    out
}

/// The node of `chain[from..]` nearest `at`: its index in the chain and
/// how far it is (m).
pub fn nearest_node(ds: &DataSet, chain: &[NodeIdx], from: usize, at: LatLon) -> Option<(usize, f64)> {
    (from..chain.len()).map(|i| (i, dist_m(ds.coord(chain[i]), at))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Where along the chain a stop is (index of the nearest node).
pub fn position_along(ds: &DataSet, chain: &[NodeIdx], p: Prim) -> usize {
    place(ds, p).and_then(|at| nearest_node(ds, chain, 0, at)).map_or(usize::MAX, |(i, _)| i)
}

/// Chain ways end to end: start at a loose end (near the first stop when
/// there are several), then always the way touching the current end; at a
/// gap, the way whose end is nearest. Returns the order (indices into
/// `ways`) and the nodes in travel order.
fn chain_ways(ds: &DataSet, ways: &[WayIdx], first_stop: Option<LatLon>) -> (Vec<usize>, Vec<NodeIdx>) {
    if ways.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let ends = |w: WayIdx| {
        let ns = &ds.way(w).nodes;
        (ns[0], *ns.last().unwrap())
    };
    let on_other = |n: NodeIdx, me: usize| ways.iter().enumerate().any(|(j, &o)| j != me && ds.way(o).nodes.contains(&n));
    // Loose ends: where the route starts or ends.
    let mut loose: Vec<(usize, NodeIdx)> = Vec::new();
    for (i, &w) in ways.iter().enumerate() {
        if ds.way(w).is_closed() {
            continue;
        }
        let (a, b) = ends(w);
        for n in [a, b] {
            if !on_other(n, i) {
                loose.push((i, n));
            }
        }
    }
    let near = |n: NodeIdx| first_stop.map_or(0.0, |s| dist_m(ds.coord(n), s));
    let (start, start_node) = match loose.iter().min_by(|a, b| near(a.1).total_cmp(&near(b.1))) {
        Some(&(i, n)) => (i, n),
        None => (0, ends(ways[0]).0),
    };
    let mut used = vec![false; ways.len()];
    let mut order = Vec::new();
    let mut chain: Vec<NodeIdx> = Vec::new();
    let mut cur = start_node;
    let mut next = Some(start);
    while let Some(i) = next {
        used[i] = true;
        order.push(i);
        let w = ways[i];
        let ns = ds.way(w).nodes.clone();
        let rest_touch = |n: NodeIdx, used: &[bool]| ways.iter().enumerate().any(|(j, &o)| !used[j] && ds.way(o).nodes.contains(&n));
        let seg: Vec<NodeIdx> = if ds.way(w).is_closed() {
            let entry = if ns.contains(&cur) { cur } else { ns[0] };
            let exit = ns.iter().copied().find(|&n| n != entry && rest_touch(n, &used)).unwrap_or(entry);
            arc(&ns, entry, exit)
        } else if ns[0] == cur || (*ns.last().unwrap() != cur && dist_m(ds.coord(ns[0]), ds.coord(cur)) <= dist_m(ds.coord(*ns.last().unwrap()), ds.coord(cur))) {
            ns
        } else {
            ns.into_iter().rev().collect()
        };
        cur = *seg.last().unwrap();
        chain.extend(seg);
        // The next way: one touching the current end, else the nearest.
        next = ways
            .iter()
            .enumerate()
            .filter(|(j, _)| !used[*j])
            .find(|&(_, &o)| {
                let (a, b) = ends(o);
                a == cur || b == cur || (ds.way(o).is_closed() && ds.way(o).nodes.contains(&cur))
            })
            .map(|(j, _)| j)
            .or_else(|| {
                let d = |o: WayIdx| {
                    let (a, b) = ends(o);
                    dist_m(ds.coord(a), ds.coord(cur)).min(dist_m(ds.coord(b), ds.coord(cur)))
                };
                ways.iter().enumerate().filter(|(j, _)| !used[*j]).min_by(|a, b| d(*a.1).total_cmp(&d(*b.1))).map(|(j, _)| j)
            });
    }
    (order, chain)
}

/// Members in PTv2 order: stops and platforms along the route, then the
/// ways in travel order, anything else at the end. Ways that already
/// connect keep their order; stops already in order keep theirs.
pub fn sorted_members(ds: &DataSet, r: RelIdx) -> Vec<Member> {
    let members = ds.relation(r).members.clone();
    let a = analyze_members(ds, r, &members);
    let stop_at: FxHashSet<usize> = a.stops.iter().map(|s| s.0).collect();
    let way_at: FxHashSet<usize> = a.ways.iter().map(|w| w.0).collect();
    let mut stops: Vec<Member> = members.iter().enumerate().filter(|(i, _)| stop_at.contains(i)).map(|(_, m)| *m).collect();
    let other: Vec<Member> = members.iter().enumerate().filter(|(i, _)| !stop_at.contains(i) && !way_at.contains(i)).map(|(_, m)| *m).collect();
    let (ways, chain): (Vec<Member>, Vec<NodeIdx>) = if a.gaps.is_empty() {
        (a.ways.iter().map(|w| members[w.0]).collect(), a.chain.clone())
    } else {
        let ws: Vec<WayIdx> = a.ways.iter().map(|w| w.1).collect();
        let first_stop = a.stops.first().and_then(|s| place(ds, s.1));
        let (order, chain) = chain_ways(ds, &ws, first_stop);
        let forward: Vec<Member> = order.iter().map(|&i| members[a.ways[i].0]).collect();
        // Which way round? The one that keeps to one-way streets (the
        // stops' order may be the very thing being fixed).
        let backward: Vec<Member> = forward.iter().rev().copied().collect();
        let wrong = |ways: &[Member]| analyze_members(ds, r, ways).against_oneway.len();
        if wrong(&backward) < wrong(&forward) {
            (backward, chain.into_iter().rev().collect())
        } else {
            (forward, chain)
        }
    };
    let prims: Vec<Prim> = stops.iter().map(|m| m.prim).collect();
    if !out_of_order(ds, &chain, &prims).is_empty() {
        // A stop before its platform when both are at the same place.
        stops.sort_by_key(|m| (position_along(ds, &chain, m.prim), (role_of(ds.str(m.role), m.prim) == Role::Platform) as u8));
    }
    stops.into_iter().chain(ways).chain(other).collect()
}
