//! Helps for drawing buildings: split a block into houses that share
//! their walls (`building_split_row`), and turn buildings square to the
//! street beside them (`building_align_street`).

use mapache_core::geodesy::Plane;
use mapache_core::{plane, Command, DataSet, EastNorth, Edit, NodeIdx, Prim, Tags, WayIdx};
use mapache_tools::{param_f64, Category, Output, ParamKind, ParamSpec, Tool, ToolInfo};
use serde_json::Value;

use crate::{kind, Kind};

/// The one building way selected.
fn one_building(ds: &DataSet, sel: &[Prim]) -> Result<WayIdx, String> {
    match sel {
        [Prim::Way(w)] if kind(ds, Prim::Way(*w)) == Some(Kind::Building) => Ok(*w),
        _ => Err("Select one building drawn as a way".into()),
    }
}

/// Tags a house split off a block takes: the block's, without what names
/// that one house (name, number).
fn house_tags(ds: &DataSet, w: WayIdx) -> Tags {
    let keep: Vec<(mapache_core::Sym, mapache_core::Sym)> = ds
        .tags(Prim::Way(w))
        .iter()
        .copied()
        .filter(|(k, _)| !matches!(ds.str(*k), "name" | "addr:housenumber" | "addr:unit" | "ref" | "wikidata" | "wikipedia" | "website" | "phone" | "email" | "description"))
        .collect();
    Tags::from(keep.as_slice())
}

// ------------------------------------------------------------ split a row

pub struct SplitRow;

impl Tool for SplitRow {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "building_split_row",
            icon: "columns-3",
            name: "Split into houses",
            description: "Cut a building into equal houses along its long side, sharing their walls (params: parts, 2 or more)",
            category: Category::Panel,
            shortcut: None,
            params: vec![ParamSpec { name: "parts", label: "Houses", kind: ParamKind::Number { default: 3.0, min: 2.0, max: 40.0, unit: "" } }],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        one_building(ds, sel).map(|_| ())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], params: &Value) -> Result<Output, String> {
        let w = one_building(ds, sel)?;
        let parts = param_f64(&self.info(), params, "parts").round() as usize;
        let (plane, pts) = ring_m(ds, w);
        let (c, u, a, _) = crate::model::frame(&pts);
        let cuts: Vec<f64> = (1..parts).map(|i| -a + 2.0 * a * i as f64 / parts as f64).collect();
        let mut cmd = Command::new("Split into houses");
        let cut = cut_across(ds, &mut cmd, w, &plane, c, u, &cuts).map_err(|e| if e.is_empty() { "This outline can't be cut into that many houses".to_string() } else { e })?;
        // The block keeps the first house (and its history); the rest are new.
        cmd.push(Edit::WayNodes { way: w, nodes: cut.pieces[0].clone() });
        let tags = house_tags(ds, w);
        let mut select = vec![Prim::Way(w)];
        for house in &cut.pieces[1..] {
            let nw = cmd.add_way(ds, house.clone());
            cmd.push(Edit::Tags { prim: Prim::Way(nw), tags: tags.clone() });
            select.push(Prim::Way(nw));
        }
        share_new_nodes(ds, &mut cmd, &[w], &cut);
        Ok(Output { command: cmd, select: Some(select) })
    }
}

/// The outline of a way as projected points (without the closing node).
pub(crate) fn ring_en(ds: &DataSet, w: WayIdx) -> Vec<[f64; 2]> {
    ds.projected(ds.way(w).ring())
}

/// The outline of a way in metres on the ground about its middle (without
/// the closing node), and that plane: where cuts are measured and made, so
/// houses come out equal and cuts square on the ground (the map's
/// projection keeps neither).
pub(crate) fn ring_m(ds: &DataSet, w: WayIdx) -> (Plane, Vec<[f64; 2]>) {
    let ring = ds.way(w).ring();
    let plane = Plane::new(ds.mean_of(ring).unwrap_or_default());
    (plane, ring.iter().map(|&x| plane.to_plane(ds.coord(x))).collect())
}

/// A closed way cut across axis `u` (through `c`, both on `plane`) at
/// these distances (m) along it: its ring with a new node where each cut
/// crosses it, and the pieces between cuts (closed node lists).
pub(crate) struct Cut {
    pub ring: Vec<NodeIdx>,
    pub pieces: Vec<Vec<NodeIdx>>,
    /// (an edge's ends, the nodes put on it in order), for other ways
    /// along that edge.
    pub on_edges: Vec<(NodeIdx, NodeIdx, Vec<NodeIdx>)>,
}

/// Cuts `w` (new nodes go into `cmd`). Err("") when a piece would be
/// too small; a message when a cut crosses the outline more than twice.
pub(crate) fn cut_across(ds: &mut DataSet, cmd: &mut Command, w: WayIdx, plane: &Plane, c: [f64; 2], u: [f64; 2], cuts: &[f64]) -> Result<Cut, String> {
    let ring: Vec<NodeIdx> = ds.way(w).ring().to_vec();
    let pts: Vec<[f64; 2]> = ring.iter().map(|&n| plane.to_plane(ds.coord(n))).collect();
    let along = |p: [f64; 2]| (p[0] - c[0]) * u[0] + (p[1] - c[1]) * u[1];
    // The outline with a new node where each cut crosses it.
    let mut outline: Vec<(NodeIdx, f64)> = Vec::new();
    let mut on_edges: Vec<(NodeIdx, NodeIdx, Vec<NodeIdx>)> = Vec::new();
    let mut made = Vec::new();
    for i in 0..ring.len() {
        let (p, q) = (pts[i], pts[(i + 1) % ring.len()]);
        let (xp, xq) = (along(p), along(q));
        outline.push((ring[i], xp));
        let mut crossings: Vec<(f64, f64)> = cuts
            .iter()
            .filter(|&&x| (xp < x - 1e-6 && xq > x + 1e-6) || (xq < x - 1e-6 && xp > x + 1e-6))
            .map(|&x| ((x - xp) / (xq - xp), x))
            .collect();
        crossings.sort_by(|s, t| s.0.total_cmp(&t.0));
        for (t, x) in crossings {
            let at = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
            made.push((i, at));
            outline.push((NodeIdx(u32::MAX - (made.len() as u32 - 1)), x));
        }
    }
    // Each piece: the outline's nodes between two cuts, in order; a cut
    // must cross the outline just twice (a block, not a comb).
    for &x in cuts {
        if outline.iter().filter(|(_, ox)| (ox - x).abs() < 1e-6).count() != 2 {
            return Err("The outline is too irregular to cut across, so draw the cuts with Split area".into());
        }
    }
    let bounds: Vec<f64> = std::iter::once(f64::MIN).chain(cuts.iter().copied()).chain(std::iter::once(f64::MAX)).collect();
    let mut pieces: Vec<Vec<NodeIdx>> = Vec::new();
    for k in 0..bounds.len() - 1 {
        let (lo, hi) = (bounds[k], bounds[k + 1]);
        let mut piece: Vec<NodeIdx> = outline.iter().filter(|(_, x)| *x >= lo - 1e-6 && *x <= hi + 1e-6).map(|(n, _)| *n).collect();
        if piece.len() < 3 {
            return Err(String::new());
        }
        // Start at a corner so the ring keeps its order.
        piece.push(piece[0]);
        pieces.push(piece);
    }
    // Valid: the new nodes now (placeholders in the lists until then).
    let mut real = Vec::with_capacity(made.len());
    for &(i, at) in &made {
        let n = cmd.add_node(ds, plane.to_map(at));
        real.push((i, n));
    }
    let swap = |n: NodeIdx| if n.0 > u32::MAX - made.len() as u32 { real[(u32::MAX - n.0) as usize].1 } else { n };
    for piece in &mut pieces {
        piece.iter_mut().for_each(|n| *n = swap(*n));
    }
    outline.iter_mut().for_each(|(n, _)| *n = swap(*n));
    for (i, n) in real {
        match on_edges.iter_mut().find(|e| e.0 == ring[i]) {
            Some(e) => e.2.push(n),
            None => on_edges.push((ring[i], ring[(i + 1) % ring.len()], vec![n])),
        }
    }
    let mut full: Vec<NodeIdx> = outline.iter().map(|(n, _)| *n).collect();
    full.push(full[0]);
    Ok(Cut { ring: full, pieces, on_edges })
}

/// Ways that shared a cut edge (the house next door, the building's
/// outline, its other parts) get its new nodes too, so they stay joined.
pub(crate) fn share_new_nodes(ds: &DataSet, cmd: &mut Command, skip: &[WayIdx], cut: &Cut) {
    let mut others: Vec<WayIdx> = cut.on_edges.iter().flat_map(|(p, _, _)| ds.parent_ways(*p)).collect();
    others.sort();
    others.dedup();
    for o in others {
        if skip.contains(&o) {
            continue;
        }
        let old = &ds.way(o).nodes;
        let mut new = Vec::with_capacity(old.len());
        for (i, &n) in old.iter().enumerate() {
            new.push(n);
            if let Some(&next) = old.get(i + 1) {
                for (p, q, added) in &cut.on_edges {
                    if n == *p && next == *q {
                        new.extend(added.iter().copied());
                    } else if n == *q && next == *p {
                        new.extend(added.iter().rev().copied());
                    }
                }
            }
        }
        if new.len() != old.len() {
            cmd.push(Edit::WayNodes { way: o, nodes: new });
        }
    }
}

// --------------------------------------------------- square to the street

/// Streets a building lines up with.
fn is_road(ds: &DataSet, w: WayIdx) -> bool {
    let p = Prim::Way(w);
    ds.is_live(p) && mapache_core::highway::is_way(ds, w) && !matches!(ds.tag(p, "highway"), Some("footway" | "path" | "steps" | "cycleway" | "bridleway"))
}

pub struct AlignStreet;

impl Tool for AlignStreet {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "building_align_street",
            icon: "align-horizontal-justify-center",
            name: "Square to the street",
            description: "Turn the selected buildings (together, about their middle) so their sides run along the nearest street",
            category: Category::Panel,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        buildings(ds, sel).map(|_| ())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        let mut ways = buildings(ds, sel)?;
        // Their parts turn with them.
        let parts: Vec<WayIdx> = ways.iter().filter(|&&w| kind(ds, Prim::Way(w)) == Some(Kind::Building)).flat_map(|&w| crate::parts_of(ds, Prim::Way(w))).collect();
        for p in parts {
            if !ways.contains(&p) {
                ways.push(p);
            }
        }
        // Their nodes, which must not hold anything else in place (another
        // building, a fence, a landuse, a road).
        let mut nodes: Vec<NodeIdx> = ways.iter().flat_map(|&w| ds.way(w).nodes.iter().copied()).collect();
        nodes.sort();
        nodes.dedup();
        if let Some(o) = nodes.iter().flat_map(|&n| ds.parent_ways(n)).find(|o| !ways.contains(o)) {
            return Err(if kind(ds, Prim::Way(o)).is_some() { "They share walls with other buildings, so select those too".into() } else { "They share nodes with other lines or areas, which would bend".into() });
        }
        // Turned on the ground about their middle, in metres: a turn in the
        // map's projection skews them (its scales east and north differ).
        let plane = Plane::new(ds.mean_of(&nodes).unwrap_or_default());
        let at = |n: NodeIdx| {
            let [x, y] = plane.to_plane(ds.coord(n));
            EastNorth::new(x, y)
        };
        let k = nodes.len() as f64;
        let mid = nodes.iter().fold(EastNorth::new(0.0, 0.0), |s, &n| EastNorth::new(s.x + at(n).x / k, s.y + at(n).y / k));
        // Their direction: the largest one's long side.
        let largest = *ways.iter().max_by(|&&a, &&b| area(ds, a).total_cmp(&area(ds, b))).unwrap();
        let ring: Vec<[f64; 2]> = ds.way(largest).nodes.iter().map(|&n| [at(n).x, at(n).y]).collect();
        let (_, u, _, _) = crate::model::frame(&ring);
        let facing = u[1].atan2(u[0]);
        // The nearest street's direction there.
        let hit = ds.nearest_segment(plane.to_map([mid.x, mid.y]), 80.0, |r| is_road(ds, r)).ok_or("No street near enough (80 m) to line up with")?;
        let (a, b) = (at(hit.a), at(hit.b));
        let street = (b.y - a.y).atan2(b.x - a.x);
        // The smallest turn that makes a side run along the street.
        let quarter = std::f64::consts::FRAC_PI_2;
        let mut turn = (street - facing) % quarter;
        if turn > quarter / 2.0 {
            turn -= quarter;
        } else if turn < -quarter / 2.0 {
            turn += quarter;
        }
        if turn.abs() < 1e-4 {
            return Err("Already square to the street".into());
        }
        let mut cmd = Command::new("Square to the street");
        for &n in &nodes {
            cmd.push(Edit::Coord { node: n, coord: plane.to_map(plane::rotate(at(n).xy(), mid.xy(), turn)) });
        }
        Ok(Output::new(cmd))
    }
}

fn buildings(ds: &DataSet, sel: &[Prim]) -> Result<Vec<WayIdx>, String> {
    let ways: Vec<WayIdx> = sel.iter().filter_map(|&p| p.way()).filter(|&w| kind(ds, Prim::Way(w)).is_some()).collect();
    if ways.is_empty() { Err("Select buildings drawn as ways".into()) } else { Ok(ways) }
}

/// A way's area in the map's projection: only compared with each other.
pub(crate) fn area(ds: &DataSet, w: WayIdx) -> f64 {
    ring_area(ds, ds.way(w).ring())
}

/// As [`area`], of a ring of nodes.
pub(crate) fn ring_area(ds: &DataSet, r: &[NodeIdx]) -> f64 {
    plane::signed_area(&ds.projected(r)).abs()
}
