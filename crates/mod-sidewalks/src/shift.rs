//! Moving a sidewalk drawn as its own way sideways, keeping its shape and
//! its connections: tool `sidewalk_shift` {way, by: metres (positive:
//! further from the street beside it; without one, to the way's left) or
//! at: [lat, lon] (to pass there)}. A node it shares with another way (a
//! crossing, the sidewalk round the corner, a footway) slides along that
//! way, so the connection stays and the other way stays straight; one
//! shared with a way going on in line with it moves with the sidewalk.
//!
//! Tool `sidewalk_parallel` {way}: the sidewalk made parallel to the
//! street beside it, at the distance of its nearest point: the points
//! further away come closer (connections sliding along as above).

use mapache_core::geodesy::{Flat, Plane};
use mapache_core::{Command, DataSet, Edit, EastNorth, LatLon, NodeIdx, Prim, WayIdx};
use mapache_tools::{Category, Output, Tool, ToolInfo};
use serde_json::Value;

/// A sidewalk drawn as its own way.
pub fn is_sidewalk(ds: &DataSet, w: WayIdx) -> bool {
    let p = Prim::Way(w);
    ds.is_live(p) && ds.tag(p, "footway") == Some("sidewalk") && ds.way(w).nodes.len() >= 2
}

/// Metres on the ground about sidewalk `w`'s middle (x east, y north):
/// where it moves by stated distances. The map's projection has
/// different scales north and east on the ellipsoid.
fn ground(ds: &DataSet, w: WayIdx) -> Plane {
    ds.way_bbox(w).map_or(Plane::at(0.0, 0.0), |b| Plane::new(b.center()))
}


use mapache_core::plane::{cross, len};

/// `a − b`.
pub(crate) fn sub(a: EastNorth, b: EastNorth) -> [f64; 2] {
    mapache_core::plane::sub(a.xy(), b.xy())
}

/// `v` 1 long (nothing for a direction of nothing).
fn unit(v: [f64; 2]) -> [f64; 2] {
    mapache_core::plane::unit(v).unwrap_or_default()
}

/// The point of polyline `ps` nearest `p`, and how far.
fn nearest(ps: &[EastNorth], p: EastNorth) -> (EastNorth, f64) {
    let (q, d, _) = foot(ps, p);
    (q, d)
}

/// The middle of a polyline's longest segment, and its direction: a
/// place that moves straight sideways when the line does.
fn middle(ps: &[EastNorth]) -> (EastNorth, [f64; 2]) {
    let s = ps.windows(2).max_by(|a, b| {
        let l = |s: &[EastNorth]| len(sub(s[1], s[0]));
        l(a).total_cmp(&l(b))
    });
    match s {
        Some(s) => (EastNorth::new((s[0].x + s[1].x) / 2.0, (s[0].y + s[1].y) / 2.0), unit(sub(s[1], s[0]))),
        None => (ps[0], [1.0, 0.0]),
    }
}

/// The street beside sidewalk `w` (within 30 m of the middle of its
/// longest stretch): it, how far its axis is there (m), and which way is
/// further from it (1: the sidewalk's left, -1: its right).
pub fn street_beside(ds: &DataSet, w: WayIdx) -> Option<(WayIdx, f64, f64)> {
    let plane = ground(ds, w);
    let ps: Vec<EastNorth> = ds.way(w).nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
    let (mid, dir) = middle(&ps);
    let r = 30.0;
    let b = Flat::bbox_around(plane.ll(mid), r);
    let (street, (at, d)) = ds
        .ways_in(&b)
        .into_iter()
        .filter(|&o| crate::is_street(ds, o))
        .map(|o| (o, nearest(&ds.way(o).nodes.iter().map(|&n| plane.en(ds.coord(n))).collect::<Vec<_>>(), mid)))
        .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
    if d > r {
        return None;
    }
    // From the street to the sidewalk, against the sidewalk's left.
    let away = cross(dir, sub(mid, at));
    Some((street, d, if away >= 0.0 { 1.0 } else { -1.0 }))
}

/// Which way on the map sidewalk `w` moves further from the street
/// beside it: a unit vector (east, north) across its longest stretch.
pub fn further_direction(ds: &DataSet, w: WayIdx) -> Option<(f64, f64)> {
    let (.., away) = street_beside(ds, w)?;
    let plane = ground(ds, w);
    let ps: Vec<EastNorth> = ds.way(w).nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
    let (_, dir) = middle(&ps);
    Some((-dir[1] * away, dir[0] * away))
}

/// The Lucide arrow nearest a direction (east, north).
pub fn arrow(d: (f64, f64)) -> &'static str {
    const ARROWS: [&str; 8] = ["arrow-right", "arrow-up-right", "arrow-up", "arrow-up-left", "arrow-left", "arrow-down-left", "arrow-down", "arrow-down-right"];
    let a = d.1.atan2(d.0).rem_euclid(std::f64::consts::TAU);
    ARROWS[((a / std::f64::consts::FRAC_PI_4).round() as usize) % 8]
}

/// Where node `k` of the sidewalk goes, moved to `q` along with the
/// sidewalk (direction `t` there): along a way it shares the node with,
/// where that way meets the moved sidewalk.
fn slide(plane: &Plane, ds: &DataSet, w: WayIdx, k: usize, q: EastNorth, t: [f64; 2]) -> EastNorth {
    let nodes = &ds.way(w).nodes;
    let n = nodes[k];
    let p = plane.en(ds.coord(n));
    let moved = len(sub(q, p));
    for o in ds.ways_of(n) {
        if o == w || !ds.is_live(Prim::Way(o)) {
            continue;
        }
        let on = &ds.way(o).nodes;
        // Its segments at the node: slide along one across the sidewalk.
        for i in (0..on.len()).filter(|&i| on[i] == n) {
            for j in [i.checked_sub(1), (i + 1 < on.len()).then_some(i + 1)].into_iter().flatten() {
                let u = unit(sub(plane.en(ds.coord(on[j])), p));
                // In line with the sidewalk: it moves with it.
                if cross(u, t).abs() < 0.4 {
                    continue;
                }
                // p + s·u on the moved line through q along t.
                let s = cross(sub(q, p), t) / cross(u, t);
                if s.abs() <= moved * 3.0 + 1e-9 {
                    return EastNorth::new(p.x + u[0] * s, p.y + u[1] * s);
                }
            }
        }
    }
    q
}

/// The moves that put sidewalk `w` `d` metres to its left.
pub fn shifted(ds: &DataSet, w: WayIdx, d: f64) -> Vec<(NodeIdx, LatLon)> {
    let plane = ground(ds, w);
    let way = ds.way(w);
    let closed = way.is_closed();
    let nodes: Vec<NodeIdx> = way.ring().to_vec();
    let ps: Vec<EastNorth> = nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
    let moved = mapache_tools::offset_line(&ps, d, closed);
    (0..nodes.len())
        .map(|k| {
            let (a, b) = (if k > 0 { k - 1 } else if closed { nodes.len() - 1 } else { k }, if k + 1 < nodes.len() { k + 1 } else if closed { 0 } else { k });
            let t = unit(sub(ps[b], ps[a]));
            (nodes[k], plane.ll(slide(&plane, ds, w, k, moved[k], t)))
        })
        .collect()
}

pub struct ShiftSidewalk;

impl Tool for ShiftSidewalk {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "sidewalk_shift",
            icon: "move-horizontal",
            name: "Move a sidewalk sideways",
            description: "Move a sidewalk drawn as its own way sideways, keeping its shape and connections, with the crossings and footways joined to it sliding along (params: way, by: metres further from the street, or at: [lat, lon] to pass there)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let w = mapache_tools::way_param(ds, sel, params, "way", "Select a sidewalk")?;
        if !is_sidewalk(ds, w) {
            return Err("Not a sidewalk drawn as its own way".into());
        }
        // To its left, metres.
        let d = if let Some(at) = mapache_tools::latlon_param(params, "at")? {
            let plane = ground(ds, w);
            let [x, y] = plane.to_plane(at);
            let p = EastNorth::new(x, y);
            let ps: Vec<EastNorth> = ds.way(w).nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
            // Signed: the click's distance to it, + on its left.
            let mut best = (f64::MAX, 0.0);
            for s in ps.windows(2) {
                let (q, dist) = nearest(s, p);
                if dist < best.0 {
                    let side = cross(unit(sub(s[1], s[0])), sub(p, q));
                    best = (dist, if side >= 0.0 { dist } else { -dist });
                }
            }
            best.1
        } else {
            let by = params.get("by").and_then(Value::as_f64).ok_or("missing \"by\" (metres) or \"at\"")?;
            let away = street_beside(ds, w).map_or(1.0, |s| s.2);
            by * away
        };
        if d.abs() < 0.01 {
            return Ok(Output { command: Command::new("Move a sidewalk sideways"), select: None });
        }
        if d.abs() > 50.0 {
            return Err("At most 50 m at a time".into());
        }
        let mut cmd = Command::new("Move a sidewalk sideways");
        for (n, q) in shifted(ds, w, d) {
            cmd.push(Edit::Coord { node: n, coord: q });
        }
        Ok(Output { command: cmd, select: None })
    }
}

/// The point of polyline `ps` nearest `p`, and whether it falls past the
/// polyline's ends (then the point isn't beside it).
fn foot(ps: &[EastNorth], p: EastNorth) -> (EastNorth, f64, bool) {
    let line: Vec<[f64; 2]> = ps.iter().map(|q| [q.x, q.y]).collect();
    mapache_core::plane::nearest_on_line(&line, [p.x, p.y]).map_or((ps[0], f64::MAX, true), |n| (EastNorth::new(n.at[0], n.at[1]), n.dist, n.past_end))
}

pub struct ParallelSidewalk;

impl Tool for ParallelSidewalk {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "sidewalk_parallel",
            icon: "equal",
            name: "Make a sidewalk parallel to its street",
            description: "Bring a sidewalk drawn as its own way to the same distance from the street beside it all along, that of its nearest point. Crossings and footways joined to it slide along (params: way)",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, _: &DataSet, _: &[Prim]) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let w = mapache_tools::way_param(ds, sel, params, "way", "Select a sidewalk")?;
        if !is_sidewalk(ds, w) {
            return Err("Not a sidewalk drawn as its own way".into());
        }
        let (street, ..) = street_beside(ds, w).ok_or("No street beside this sidewalk")?;
        let plane = ground(ds, w);
        let line: Vec<EastNorth> = ds.way(street).nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
        let way = ds.way(w);
        let closed = way.is_closed();
        let nodes: Vec<NodeIdx> = way.ring().to_vec();
        let ps: Vec<EastNorth> = nodes.iter().map(|&n| plane.en(ds.coord(n))).collect();
        // Each point's foot on the street; those past its ends (round a
        // corner) aren't beside it and stay.
        let feet: Vec<(EastNorth, f64, bool)> = ps.iter().map(|&p| foot(&line, p)).collect();
        let target = feet.iter().filter(|f| !f.2).map(|f| f.1).fold(f64::MAX, f64::min);
        if target == f64::MAX {
            return Err("No part of this sidewalk runs beside its street".into());
        }
        let mut cmd = Command::new("Make a sidewalk parallel to its street");
        for k in 0..nodes.len() {
            let (q, d, past) = feet[k];
            // Within 5 cm already, or not beside the street.
            if past || d - target < 0.05 {
                continue;
            }
            let away = unit(sub(ps[k], q));
            let to = EastNorth::new(q.x + away[0] * target, q.y + away[1] * target);
            let (a, b) = (if k > 0 { k - 1 } else if closed { nodes.len() - 1 } else { k }, if k + 1 < nodes.len() { k + 1 } else if closed { 0 } else { k });
            let t = unit(sub(ps[b], ps[a]));
            cmd.push(Edit::Coord { node: nodes[k], coord: plane.ll(slide(&plane, ds, w, k, to, t)) });
        }
        Ok(Output { command: cmd, select: None })
    }
}
