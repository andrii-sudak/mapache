//! The continuity column of a relation's members (as JOSM's relation
//! editor): how consecutive ways join and which way each is walked, and
//! where the chain breaks: a gap, a branch that leads nowhere, a way that
//! starts in the middle of another, a turn back. Each break is a mark
//! that shows its place on the map and offers its fix.

use eframe::egui::{self, pos2, Color32, Stroke};
use mapache_core::{DataSet, Member, NodeIdx, Prim, WayIdx};

use crate::i18n::{tr, trf, trn};

/// What breaks the chain on top of a row.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Break {
    #[default]
    None,
    /// The way above stops short: where it ends (its end nearest to this
    /// one when its direction is unknown), where this one starts, and the
    /// distance between.
    Gap { from: NodeIdx, to: NodeIdx, meters: f64 },
    /// This way starts in the middle of a way above (split that one there).
    Fork { at: NodeIdx },
    /// This way goes back over the one above.
    UTurn { at: NodeIdx },
}

/// The edit a mark offers.
#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// Take out these members (a branch that leads nowhere).
    Remove(Vec<usize>),
    /// Bring this member here: it goes on from where the chain stops.
    MoveHere(usize),
}

/// One row of the column.
#[derive(Clone, Debug, Default)]
pub struct Link {
    pub way: bool,
    pub up: bool,
    pub down: bool,
    /// 1: walked first node to last; -1: the other way; 0: unknown.
    pub dir: i8,
    pub closed: bool,
    pub brk: Break,
    /// On a branch that leads nowhere (drawn in a lane of its own).
    pub branch: bool,
    /// The main line passes by this branch row (there is chain above).
    pub pass: bool,
    /// First row of a branch: the node it leaves the main line at.
    pub branch_out: Option<NodeIdx>,
    /// Last row of a branch.
    pub dead_end: bool,
    pub fix: Option<Fix>,
}

impl Link {
    /// Whether the row carries a mark (something to show and fix).
    pub fn marked(&self) -> bool {
        self.brk != Break::None || self.branch_out.is_some()
    }
}

/// The column for a relation's members.
pub fn continuity(ds: &DataSet, members: &[Member]) -> Vec<Link> {
    continuity_of(ds, members, false)
}

/// The column for an area's rings (multipolygon, boundary): a closed
/// ring stands alone, so nothing breaks between it and the next member;
/// open ways still chain into rings.
/// Order means nothing there (the panel says which ways don't close into
/// rings), so it marks no breaks.
pub fn rings(ds: &DataSet, members: &[Member]) -> Vec<Link> {
    let mut links = continuity_of(ds, members, true);
    for l in &mut links {
        *l = Link { way: l.way, up: l.up, down: l.down, dir: l.dir, closed: l.closed, ..Default::default() };
    }
    links
}

fn continuity_of(ds: &DataSet, members: &[Member], rings: bool) -> Vec<Link> {
    let ends: Vec<Option<(NodeIdx, NodeIdx)>> = members
        .iter()
        .map(|m| match m.prim {
            Prim::Way(w) if ds.is_live(m.prim) && ds.way(w).nodes.len() >= 2 => {
                let n = &ds.way(w).nodes;
                Some((n[0], n[n.len() - 1]))
            }
            _ => None,
        })
        .collect();
    let way_of = |i: usize| match members[i].prim {
        Prim::Way(w) => w,
        _ => unreachable!("only ways have ends"),
    };
    let touch = |a: (NodeIdx, NodeIdx), b: (NodeIdx, NodeIdx)| a.0 == b.0 || a.0 == b.1 || a.1 == b.0 || a.1 == b.1;
    let mut links: Vec<Link> = ends.iter().map(|e| Link { way: e.is_some(), closed: e.is_some_and(|(a, b)| a == b), ..Default::default() }).collect();
    let mut tip: Option<NodeIdx> = None;
    // The ways of the chain so far: (member, way, node it was entered at).
    let mut chain: Vec<(usize, WayIdx, Option<NodeIdx>)> = Vec::new();
    for i in 0..members.len() {
        let Some((a, b)) = ends[i] else {
            tip = None;
            chain.clear();
            continue;
        };
        let w = way_of(i);
        let is_end = |x: NodeIdx| x == a || x == b;
        let mut entry: Option<NodeIdx> = None;
        let apart = rings && (links[i].closed || (i > 0 && links[i - 1].closed));
        if let Some(prev) = if i > 0 && !apart { ends[i - 1] } else { None } {
            let joined = |links: &mut Vec<Link>| {
                links[i].up = true;
                links[i - 1].down = true;
            };
            if let Some(t) = tip.filter(|&t| is_end(t)) {
                joined(&mut links);
                entry = Some(t);
                if way_of(i - 1) == w {
                    links[i].brk = Break::UTurn { at: t };
                }
            } else if links[i - 1].closed && ds.way(way_of(i - 1)).nodes.iter().any(|&x| is_end(x)) {
                // Out of a ring (a roundabout) at any of its nodes.
                joined(&mut links);
                entry = ds.way(way_of(i - 1)).nodes.iter().copied().find(|&x| is_end(x));
            } else if tip.is_none() && touch(prev, (a, b)) {
                joined(&mut links);
                entry = [a, b].into_iter().find(|&x| x == prev.0 || x == prev.1);
            } else if let Some(pos) = chain.iter().rposition(|&(_, _, e)| e.is_some_and(is_end)) {
                // Back at a node the chain went through: the ways since
                // then are a branch that leads nowhere.
                let (k, _, at) = chain[pos];
                for j in k..i {
                    links[j].branch = true;
                    links[j].pass = pos > 0;
                }
                links[k].branch_out = at;
                links[k].fix = Some(Fix::Remove((k..i).collect()));
                links[i - 1].dead_end = true;
                links[i - 1].down = false;
                links[i].up = pos > 0;
                entry = at;
                chain.truncate(pos);
            } else if let Some(at) = chain.iter().flat_map(|&(_, cw, _)| ds.way(cw).nodes.iter().copied()).find(|&x| is_end(x)) {
                joined(&mut links);
                links[i].brk = Break::Fork { at };
                entry = Some(at);
            } else {
                let from: Vec<NodeIdx> = match tip {
                    Some(t) => vec![t],
                    None => vec![prev.0, prev.1],
                };
                let (f, to, meters) = from
                    .iter()
                    .flat_map(|&f| [a, b].map(|t| (f, t, mapache_core::measure::distance(ds.coord(f), ds.coord(t)))))
                    .min_by(|x, y| x.2.total_cmp(&y.2))
                    .expect("two ends");
                links[i].brk = Break::Gap { from: f, to, meters };
                // The member that goes on from where the chain stops, if
                // it is further down.
                links[i].fix = (i + 1..members.len()).find(|&m| ends[m].is_some_and(|(x, y)| from.contains(&x) || from.contains(&y))).map(Fix::MoveHere);
                chain.clear();
            }
        }
        if links[i].closed {
            tip = None;
            chain.push((i, w, entry.or(Some(a))));
            continue;
        }
        // The node it is entered at decides the direction; a chain's first
        // way takes it from the next one.
        let dir = match entry {
            Some(e) if e == a => 1,
            Some(e) if e == b => -1,
            _ => match ends.get(i + 1).copied().flatten() {
                Some(n) if n.0 == b || n.1 == b => 1,
                Some(n) if n.0 == a || n.1 == a => -1,
                _ => 0,
            },
        };
        links[i].dir = dir;
        let (start, end) = match dir {
            1 => (Some(a), Some(b)),
            -1 => (Some(b), Some(a)),
            _ => (None, None),
        };
        tip = end;
        chain.push((i, w, entry.or(start)));
    }
    links
}

/// Whether the column needs the second lane (some branch).
pub fn wide(links: &[Link]) -> bool {
    links.iter().any(|l| l.branch)
}

/// What a row's mark asks for: objects to light on the map, a place to
/// go to, a fix to run.
#[derive(Default)]
pub struct CellOut {
    pub hover: Vec<Prim>,
    pub focus: Option<Vec<Prim>>,
    pub fix: Option<Fix>,
    /// Close the gap over the streets (a route's: the transport module).
    pub fill: bool,
}

/// One row of the column. `can_fill`: the gap on top of it can be closed
/// by routing.
pub fn cell(ui: &mut egui::Ui, ds: &DataSet, members: &[Member], links: &[Link], i: usize, wide: bool, can_fill: bool) -> CellOut {
    let l = &links[i];
    let mut out = CellOut::default();
    let w = if wide { 22.0 } else { 12.0 };
    let sense = if l.marked() { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, crate::theme::ROW), sense);
    // A mark answers the pointer, so it reads as something to click.
    if l.marked() && resp.hovered() {
        ui.painter().rect_filled(rect.expand(1.0), 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    if !l.way {
        return out;
    }
    let p = ui.painter();
    let ink = ui.visuals().text_color().gamma_multiply(0.7);
    let stroke = Stroke::new(1.5, ink);
    let orange = crate::theme::WARNING;
    let red = crate::theme::ERROR;
    let (x0, x1, mid) = (rect.left() + 6.0, rect.left() + 16.0, rect.center().y);
    // Rows have a gap between them: the lines span it.
    let reach = ui.spacing().item_spacing.y / 2.0 + 0.5;
    let (top, bottom) = (rect.top() - reach, rect.bottom() + reach);
    let arrow = |x: f32, dir: i8, color: Color32| {
        let s = dir as f32 * 3.5;
        egui::Shape::convex_polygon(vec![pos2(x - 3.5, mid - s / 2.0), pos2(x + 3.5, mid - s / 2.0), pos2(x, mid + s / 2.0 + dir as f32)], color, Stroke::NONE)
    };
    if l.branch {
        if l.pass {
            p.line_segment([pos2(x0, top), pos2(x0, bottom)], stroke);
        }
        let branch = Stroke::new(1.5, orange);
        if l.branch_out.is_some() {
            let from = pos2(x0, top);
            let to = pos2(x1, mid);
            p.add(egui::epaint::CubicBezierShape::from_points_stroke([from, pos2(x0, mid), pos2(x1, top), to], false, Color32::TRANSPARENT, branch));
            p.circle_filled(from, 2.5, orange);
        } else {
            p.line_segment([pos2(x1, top), pos2(x1, mid)], branch);
        }
        if l.dead_end {
            p.line_segment([pos2(x1 - 3.5, mid + 6.0), pos2(x1 + 3.5, mid + 6.0)], Stroke::new(2.0, orange));
        } else {
            p.line_segment([pos2(x1, mid), pos2(x1, bottom)], branch);
        }
        if l.dir != 0 {
            p.add(arrow(x1, l.dir, orange));
        }
    } else {
        if l.up {
            let color = if matches!(l.brk, Break::Fork { .. }) { orange } else { ink };
            p.line_segment([pos2(x0, top), pos2(x0, mid)], Stroke::new(1.5, color));
        }
        if l.down {
            p.line_segment([pos2(x0, mid), pos2(x0, bottom)], stroke);
        }
        if l.closed {
            p.circle_stroke(pos2(x0, mid), 3.5, stroke);
        } else if l.dir == 0 {
            p.circle_filled(pos2(x0, mid), 2.0, ink);
        } else {
            p.add(arrow(x0, l.dir, ink));
        }
    }
    match l.brk {
        Break::Gap { .. } => {
            p.line_segment([pos2(x0 - 5.0, top), pos2(x0 + 5.0, top)], Stroke::new(2.0, red));
        }
        Break::Fork { .. } => {
            p.circle_filled(pos2(x0, top), 2.5, orange);
        }
        Break::UTurn { .. } => {
            p.text(pos2(x0 + 0.5, top + 1.0), egui::Align2::CENTER_CENTER, crate::icons::icon("undo-2"), egui::FontId::proportional(9.0), orange);
        }
        Break::None => {}
    }
    if !l.marked() {
        return out;
    }
    // What the mark is about, on the map: its nodes (and a branch's ways).
    let mut prims: Vec<Prim> = match l.brk {
        Break::Gap { from, to, .. } => vec![Prim::Node(from), Prim::Node(to)],
        Break::Fork { at } | Break::UTurn { at } => vec![Prim::Node(at)],
        Break::None => Vec::new(),
    };
    if let Some(at) = l.branch_out {
        prims.push(Prim::Node(at));
        if let Some(Fix::Remove(ix)) = &l.fix {
            prims.extend(ix.iter().map(|&j| members[j].prim));
        }
    }
    let text = describe(l);
    if resp.hovered() {
        out.hover = prims.clone();
    }
    let name = |j: usize| ds.label(members[j].prim);
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_max_width(260.0);
        ui.label(&text);
        ui.add_space(crate::theme::space::S);
        if ui.button(crate::icons::with("scan-search", &tr("Zoom here"))).clicked() {
            out.focus = Some(prims.clone());
        }
        match &l.fix {
            Some(Fix::Remove(ix)) => {
                if ui.button(crate::icons::with("x", &trn("Remove this way from the relation", "Remove these {n} ways from the relation", ix.len()))).clicked() {
                    out.fix = l.fix.clone();
                }
            }
            Some(Fix::MoveHere(m)) => {
                if ui.button(crate::icons::with("arrow-up", &trf("Move {name} here", &[("name", &name(*m))]))).clicked() {
                    out.fix = l.fix.clone();
                }
            }
            None => {}
        }
        if matches!(l.brk, Break::Gap { .. }) && can_fill && ui.button(crate::icons::with("wand-sparkles", tr("Fill this gap (shortest path)"))).clicked() {
            out.fill = true;
        }
    });
    if !text.is_empty() {
        resp.on_hover_text(text);
    }
    out
}

/// What a mark means, in a sentence.
fn describe(l: &Link) -> String {
    match l.brk {
        Break::Gap { meters, .. } => trf("Gap: {m} m between the way above and this one", &[("m", &format!("{meters:.0}"))]),
        Break::Fork { .. } => tr("Fork. This way starts in the middle of a way above, so split that way there").to_string(),
        Break::UTurn { .. } => tr("Turns back: this way goes back over the one above").to_string(),
        Break::None => match &l.fix {
            Some(Fix::Remove(ix)) => trn("Branch that leads nowhere, since the route goes on from where it leaves, not from its end ({n} way)", "Branch that leads nowhere, since the route goes on from where it leaves, not from its end ({n} ways)", ix.len()),
            _ => String::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta, Sym, Tags};

    /// Nodes along a line, 0.001° apart, and ways over them.
    fn data(n: usize) -> (DataSet, Vec<NodeIdx>) {
        let mut ds = DataSet::new();
        let nodes = (0..n).map(|i| ds.load_node(Meta { id: i as i64 + 1, version: 1, ..Default::default() }, Tags::default(), LatLon::from_degrees(0.0, i as f64 * 0.001))).collect();
        (ds, nodes)
    }

    fn way(ds: &mut DataSet, n: &[NodeIdx], id: i64, nodes: &[usize]) -> Member {
        let w = ds.load_way(Meta { id, version: 1, ..Default::default() }, Tags::default(), nodes.iter().map(|&i| n[i]).collect());
        Member { prim: Prim::Way(w), role: Sym::EMPTY }
    }

    #[test]
    fn joins_directions_rings_and_gaps() {
        let (mut ds, n) = data(8);
        let w1 = way(&mut ds, &n, 10, &[0, 1]);
        let w2 = way(&mut ds, &n, 11, &[2, 1]); // walked backwards
        let w3 = way(&mut ds, &n, 12, &[4, 5]); // after a gap
        let ring = way(&mut ds, &n, 13, &[5, 6, 7, 5]);
        ds.finish_load();
        let point = Member { prim: Prim::Node(n[3]), role: Sym::EMPTY };
        let l = continuity(&ds, &[w1, w2, point, w3, ring]);
        assert!(l[0].down && l[1].up && !l[1].down, "w1 and w2 join");
        assert_eq!((l[0].dir, l[1].dir), (1, -1));
        assert!(!l[2].way && l[3].brk == Break::None, "a point between them isn't a gap");
        assert!(l[3].down && l[4].up && l[4].closed);
        let gap = continuity(&ds, &[w1, w3]);
        assert!(matches!(gap[1].brk, Break::Gap { meters, .. } if (meters - 333.6).abs() < 1.0), "{:?}", gap[1].brk);
        assert!(!gap[0].down);
    }

    #[test]
    fn a_branch_that_leads_nowhere() {
        // 0 → 1, then a spur 1 → 2, then the route goes on 1 → 3.
        let (mut ds, n) = data(5);
        let a = way(&mut ds, &n, 10, &[0, 1]);
        let spur = way(&mut ds, &n, 11, &[1, 2]);
        let b = way(&mut ds, &n, 12, &[1, 3]);
        let c = way(&mut ds, &n, 13, &[3, 4]);
        ds.finish_load();
        let l = continuity(&ds, &[a, spur, b, c]);
        assert!(l[1].branch && l[1].pass && l[1].dead_end && l[1].branch_out == Some(n[1]));
        assert_eq!(l[1].fix, Some(Fix::Remove(vec![1])));
        assert!(!l[0].branch && !l[2].branch && l[2].up && l[2].brk == Break::None);
        assert_eq!((l[2].dir, l[3].dir), (1, 1));
    }

    #[test]
    fn forks_turns_back_and_the_member_that_goes_on() {
        let (mut ds, n) = data(6);
        let long = way(&mut ds, &n, 10, &[0, 1, 2]);
        let off_middle = way(&mut ds, &n, 11, &[1, 3]);
        ds.finish_load();
        let l = continuity(&ds, &[long, off_middle]);
        assert_eq!(l[1].brk, Break::Fork { at: n[1] });

        let (mut ds, n) = data(6);
        let a = way(&mut ds, &n, 10, &[0, 1]);
        let b = way(&mut ds, &n, 11, &[1, 2]);
        let far = way(&mut ds, &n, 12, &[4, 5]);
        ds.finish_load();
        let l = continuity(&ds, &[a, b, b]);
        assert_eq!((l[2].brk.clone(), l[2].dir), (Break::UTurn { at: n[2] }, -1));
        // b is listed after a way it doesn't touch: bring it up.
        let l = continuity(&ds, &[a, far, b]);
        assert!(matches!(l[1].brk, Break::Gap { .. }));
        assert_eq!(l[1].fix, Some(Fix::MoveHere(2)));
    }

    #[test]
    fn an_areas_rings_stand_alone() {
        let (mut ds, n) = data(8);
        let outer = way(&mut ds, &n, 10, &[0, 1, 2, 0]);
        let inner = way(&mut ds, &n, 11, &[4, 5, 6, 4]);
        // Two open ways that make one more ring together.
        let half = way(&mut ds, &n, 12, &[3, 7]);
        let other = way(&mut ds, &n, 13, &[7, 3]);
        ds.finish_load();
        let l = rings(&ds, &[outer, inner, half, other]);
        assert!(l.iter().all(|k| k.brk == Break::None), "{:?}", l.iter().map(|k| k.brk.clone()).collect::<Vec<_>>());
        assert!(l[3].up && l[2].down, "open ways still chain");
        // In a route the same would be a gap.
        assert!(matches!(continuity(&ds, &[outer, inner])[1].brk, Break::Gap { .. }));
    }

    #[test]
    fn out_of_a_roundabout_anywhere() {
        let (mut ds, n) = data(6);
        let into = way(&mut ds, &n, 10, &[0, 1]);
        let ring = way(&mut ds, &n, 11, &[1, 2, 3, 1]);
        let out = way(&mut ds, &n, 12, &[3, 4]);
        ds.finish_load();
        let l = continuity(&ds, &[into, ring, out]);
        assert!(l[2].up && l[2].brk == Break::None && l[2].dir == 1);
    }
}
