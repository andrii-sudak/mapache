//! Roads drawn lane by lane on the GPU: the mesh (in metres, from the
//! scene's origin) built on the CPU when the data or what is shown changes,
//! drawn every frame by `mapache_render::LanesPaint`. Arrows, words and
//! bikes are painted into it (`lanes_marks`); the few icons left (parking
//! rules) go in a list the app paints over it with egui.
//!
//! Junctions come from `mapache_mod_lanes::junction`: every road at a junction
//! is cut where its corners reach, and the junction is one polygon through
//! those cuts and its kerbs. Each junction stands alone: a short road
//! between two (a dual carriageway's crossing) is cut from both ends, their
//! asphalt overlapping, and a kerb stops where it runs over the other's
//! asphalt or a road. Each level (tunnels, the ground,
//! bridges) is drawn in passes over all its roads: the asphalt, the white
//! edge band, the asphalt again a little narrower (so where roads meet or
//! overlap only the outer edge of them all stays white), the coloured
//! lanes, the markings, the kerbs, then stop lines and zebras.

use eframe::egui::Color32;
use mapache_core::{geo, plane, DataSet, EastNorth, NodeIdx, Prim, WayIdx};
use mapache_mod_lanes::junction::{self, Arm, P};
use mapache_mod_lanes::tags::Lanes;
use mapache_render::LaneMesh;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::lanes_marks;
use crate::lanes_ui::{self, Mark, Strip};

/// A painted line's width (m).
const LINE_M: f64 = 0.15;
/// The road's edge lines' and kerbs' width (m).
const EDGE_M: f64 = 0.08;
/// Physical pixels each side an edge line or kerb keeps whole zoomed out.
const EDGE_KEEP_PX: f32 = 0.75;
/// A bike track's kerbs each side, its green in from them (m).
const BIKE_KERB_M: f64 = 0.25;
/// Lane lines' dash and gap (m).
const DASH_M: [f32; 2] = [3.0, 5.0];
/// How far before a zebra (or the junction) a stop line stands (m).
const STOP_BACK_M: f64 = 1.0;
/// A turning lane's arrows, again about this often along it (m), unless
/// the module's settings say otherwise.
pub const ARROW_EVERY_M: u16 = 50;
/// A signal, stop or give way along a road this near a junction (m) has
/// the stop line for it, not the junction's.
const SIGN_NEAR_M: f64 = 25.0;
/// Without a direction on a two-way road, a signal or sign is for the
/// traffic going to a junction this near (m) on one side only.
const SIGN_JUNCTION_M: f64 = 30.0;

/// Passes within a level, drawn in this order.
const SHADOW: u8 = 0;
const ASPHALT: u8 = 1;
const EDGE: u8 = 2;
const INNER: u8 = 3;
const COLOUR: u8 = 4;
/// Bus lanes across junctions, over bike lanes across them.
const BUS_ACROSS: u8 = 5;
const MARK: u8 = 6;
const RIM: u8 = 7;
const TOP: u8 = 8;

/// A road as the builder sees it.
pub struct RoadIn {
    pub way: WayIdx,
    /// Drawn with its lanes: them, a lane's width where unsaid (m), how
    /// strongly (filters). None: only its width counts (it meets others).
    pub lanes: Option<(Lanes, f32, f32)>,
}

/// What to build.
pub struct Input<'a> {
    pub ds: &'a DataSet,
    pub origin: EastNorth,
    pub roads: Vec<RoadIn>,
    /// The road selected and its lane picked in the panel.
    pub picked: Option<(WayIdx, String, usize)>,
    pub zebras: bool,
    /// How they look: the module's settings.
    pub look: Look,
    /// Building one tile: the roads it draws (the others are only there
    /// for its junctions' shapes) and its area (projected metres: min x,
    /// min y, max x, max y), which holds the junctions it draws. None:
    /// draw all.
    pub own: Option<(FxHashSet<WayIdx>, [f64; 4])>,
    /// What builds read from the data, kept from one to the next.
    pub memo: &'a std::cell::RefCell<Memo>,
}

/// How roads with their lanes look, as the lanes module's settings say.
#[derive(Clone, Copy, Debug, Hash, PartialEq)]
pub struct Look {
    pub bus: Color32,
    pub bike: Color32,
    /// A turning lane's arrow again along the road (issue #23), about
    /// this often (m).
    pub repeat_arrows: bool,
    pub arrow_every: u16,
    /// Stop lines at signals, stops and give ways along a road (issue
    /// #21), not only where lanes come into a junction.
    pub sign_lines: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { bus: lanes_ui::BUS_RED, bike: lanes_ui::BIKE_GREEN, repeat_arrows: true, arrow_every: ARROW_EVERY_M, sign_lines: true }
    }
}

/// What a build reads from the data, kept between builds of the same data
/// (tiles share junctions): each junction's roads going through.
#[derive(Default)]
pub struct Memo {
    through: FxHashMap<NodeIdx, Vec<WayIdx>>,
}

/// Something painted over the mesh with egui.
pub struct Icon {
    pub at: P,
    /// Its top points this way (local, y north).
    pub up: P,
    /// Its icon's name.
    pub what: &'static str,
    /// Its size (m); not drawn under 7 points nor over `max_pt`.
    pub size: f64,
    pub max_pt: f32,
    pub color: Color32,
}


pub struct Built {
    pub mesh: LaneMesh,
    pub icons: Vec<Icon>,
}

// ----------------------------------------------------------------- geometry

use mapache_core::plane::{add, dot, len as norm, mul, right_of, sub};

/// `a` 1 long (east for a direction of nothing).
fn unit(a: P) -> P {
    plane::unit(a).unwrap_or([1.0, 0.0])
}
pub(crate) fn f32p(p: P) -> [f32; 2] {
    [p[0] as f32, p[1] as f32]
}

/// `c` at `alpha` over asphalt, opaque: what lies under it (a bike lane
/// under a bus lane) doesn't show through.
fn on_asphalt(c: Color32, alpha: f32) -> Color32 {
    let (a, b) = (lanes_ui::ASPHALT.to_srgba_unmultiplied(), c.to_srgba_unmultiplied());
    let mix = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * alpha).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

fn rgba(c: Color32, fade: f32) -> [u8; 4] {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [r, g, b, (a as f32 * fade).round() as u8]
}

/// The mesh per level and pass, joined in order at the end.
#[derive(Default)]
struct Meshes(std::collections::BTreeMap<(i32, u8), LaneMesh>);

impl Meshes {
    fn at(&mut self, level: i32, pass: u8) -> &mut LaneMesh {
        self.0.entry((level, pass)).or_default()
    }
    fn join(self) -> LaneMesh {
        let mut out = LaneMesh::default();
        for ((level, pass), m) in self.0 {
            if m.idx.is_empty() {
                continue;
            }
            let base = out.verts.len() as u32;
            out.groups.push((level, pass, out.idx.len() as u32, m.idx.len() as u32));
            out.verts.extend(m.verts);
            out.idx.extend(m.idx.into_iter().map(|i| i + base));
        }
        out
    }
}

/// How a road narrows at an end: over `len` metres from it, its left side
/// in by `left`, its right by `right` (pivoting at `pl`, `pr`), and the
/// whole of it `shift` sideways; eased in and out, or (`linear`) evenly, as
/// a branch draws away from its trunk. Or it widens: its left side out by
/// `grow_left` from `pl`, its right by `grow_right` from `pr` (what lies
/// beyond them, bike lanes and parking, moved out whole).
#[derive(Clone, Copy, Debug)]
struct Taper {
    len: f64,
    left: f64,
    right: f64,
    pl: f64,
    pr: f64,
    shift: f64,
    linear: bool,
    grow_left: f64,
    grow_right: f64,
    /// Where the end is mitred, each line waits until the mitre (its
    /// reach along the road: `(x + mid) * reach` metres for a line `x`
    /// right of the middle, the way `mid` left of it), so both roads'
    /// lines meet the cut at the same points; `hold`, the most of it.
    reach: f64,
    mid: f64,
    hold: f64,
}

/// A stretch of a road between cuts: its points, how far along the way
/// each lies, the way at its ends where it goes on into another (a mitre),
/// and how the road narrows near its ends.
struct Piece {
    pts: Vec<P>,
    s: Vec<f64>,
    cut_start: bool,
    cut_end: bool,
    start_dir: Option<P>,
    end_dir: Option<P>,
    total: f64,
    tapers: [Option<Taper>; 2],
    /// Moved sideways along a stretch (along the way, metres right), kept
    /// off a road beside it: a slip road's.
    push: Push,
}

/// How far a narrowing moves `x` (right), its side `left` metres wide from
/// `pivot` outwards (to the left) going to nothing, `f` of the way: the
/// edge lines at either end of that side stay whole (the outer one moves,
/// the one by the pivot stays), what is between them is pressed.
fn squeeze(x: f64, pivot: f64, left: f64, f: f64) -> f64 {
    if x >= pivot || left <= 0.0 || f <= 0.0 {
        return 0.0;
    }
    let outer = pivot - left;
    if left <= 2.0 * EDGE_M {
        return f * left.min(pivot - x);
    }
    if x <= outer + EDGE_M {
        return f * left;
    }
    if x >= pivot - EDGE_M {
        return 0.0;
    }
    // Between the two lines, pressed into what is left (nothing, at the end).
    let (from, to) = (outer + EDGE_M, pivot - EDGE_M);
    let scale = ((to - from - f * left) / (to - from)).max(0.0);
    let at = (to - (to - x) * scale).max(from + f * left);
    at - x
}

/// A road moved sideways along stretches of it: (along the way, metres
/// right) in order, each stretch on its own.
type Push = Option<std::sync::Arc<Vec<Vec<(f64, f64)>>>>;

/// How far a push moves a road at `s`.
fn pushed(push: &Push, s: f64) -> f64 {
    let Some(runs) = push else { return 0.0 };
    runs.iter()
        .map(|run| match run.iter().position(|p| p.0 >= s) {
            Some(0) => if (run[0].0 - s).abs() < 1e-9 { run[0].1 } else { 0.0 },
            Some(i) => {
                let (a, b) = (run[i - 1], run[i]);
                a.1 + (b.1 - a.1) * (s - a.0) / (b.0 - a.0).max(1e-9)
            }
            None => 0.0,
        })
        .sum()
}

impl Piece {
    /// A line drawn as it is: no cut ends, no tapers, not pushed aside;
    /// `s`: how far along each point is.
    fn plain(pts: Vec<P>, s: Vec<f64>) -> Piece {
        let total = s.last().copied().unwrap_or(0.0);
        Piece { pts, s, cut_start: false, cut_end: false, start_dir: None, end_dir: None, total, tapers: [None, None], push: None }
    }

    fn len(&self) -> f64 {
        self.s.last().unwrap_or(&0.0) - self.s.first().unwrap_or(&0.0)
    }

    /// `x` metres right of the road's middle at `s` along the way, as the
    /// tapers move it.
    fn warp(&self, s: f64, x: f64) -> f64 {
        let mut out = x;
        for (i, t) in self.tapers.iter().enumerate() {
            let Some(t) = t else { continue };
            // Where the line is at the node: moved out whole if it widens.
            let grown = if x <= t.pl + EDGE_M + 1e-6 { -t.grow_left } else if x >= t.pr - EDGE_M - 1e-6 { t.grow_right } else { 0.0 };
            let wait = ((x + grown + t.mid) * t.reach).clamp(0.0, t.hold);
            let d = (if i == 0 { s } else { self.total - s } - wait).max(0.0);
            if d >= t.len {
                continue;
            }
            let f = 1.0 - (d / t.len).clamp(0.0, 1.0);
            let f = if t.linear { f } else { f * f * (3.0 - 2.0 * f) };
            out += squeeze(x, t.pl, t.left, f) - squeeze(-x, -t.pr, t.right, f) + f * t.shift;
            // The edge line moved whole (its inner side too: a hair of
            // slack, or float noise leaves it behind and stretches it).
            if x <= t.pl + EDGE_M + 1e-6 {
                out -= f * t.grow_left;
            }
            if x >= t.pr - EDGE_M - 1e-6 {
                out += f * t.grow_right;
            }
        }
        out + pushed(&self.push, s)
    }

    /// The line `x` metres right of the way (plus the road's `shift`).
    fn line(&self, x: f64, shift: f64) -> Vec<P> {
        let n = self.pts.len();
        let mut out: Vec<P> = (0..n)
            .map(|k| {
                let xk = self.warp(self.s[k], x) + shift;
                let prev = (k > 0).then(|| unit(sub(self.pts[k], self.pts[k - 1])));
                let next = (k + 1 < n).then(|| unit(sub(self.pts[k + 1], self.pts[k])));
                let r = match (k, prev, next) {
                    (0, _, Some(b)) => match self.start_dir {
                        Some(d) => mul(right_of(d), 1.0 / dot(d, b).max(0.3)),
                        None => right_of(b),
                    },
                    (_, Some(a), None) => match self.end_dir {
                        Some(d) => mul(right_of(d), 1.0 / dot(d, a).max(0.3)),
                        None => right_of(a),
                    },
                    (_, Some(a), Some(b)) => {
                        let m = unit(add(right_of(a), right_of(b)));
                        mul(m, 1.0 / dot(m, right_of(a)).max(0.25))
                    }
                    _ => [0.0, 0.0],
                };
                add(self.pts[k], mul(r, xk))
            })
            .collect();
        // Mitred to the road going on: on the inside of the turn the mitre
        // lies ahead of the points just after it (more so on a wide or
        // widened road), which would fold the line back on itself. The
        // line is cut where it crosses the mitre (the cut's line, through
        // the node across `d`): the points behind it wait there, so what
        // shows goes on straight from the crossing.
        let cut = |out: &mut [P], d: P, node: P, order: &mut dyn Iterator<Item = usize>| {
            let ahead = |q: P| dot(sub(q, node), d);
            let mut prev: Option<usize> = None;
            let mut behind = Vec::new();
            for k in order {
                if ahead(out[k]) >= 0.0 {
                    if let Some(j) = prev.filter(|_| !behind.is_empty()) {
                        let (a, b) = (out[j], out[k]);
                        let t = (ahead(a) / (ahead(a) - ahead(b))).clamp(0.0, 1.0);
                        let at = add(a, mul(sub(b, a), t));
                        for &i in &behind {
                            out[i] = at;
                        }
                    }
                    return;
                }
                behind.push(k);
                prev = Some(k);
            }
        };
        if let (Some(d), true) = (self.start_dir, n > 2) {
            cut(&mut out, d, self.pts[0], &mut (1..n - 1));
        }
        if let (Some(d), true) = (self.end_dir, n > 2) {
            // Ahead of the end's cut: back along the road.
            cut(&mut out, mul(d, -1.0), self.pts[n - 1], &mut (1..n - 1).rev());
        }
        out
    }

    /// Cut into the stretches outside `gaps` (along the way: from, to).
    fn without(&self, gaps: &[(f64, f64)]) -> Vec<Piece> {
        let (a0, b0) = (self.s[0], *self.s.last().unwrap());
        let mut keep = vec![(a0, b0)];
        for &(g0, g1) in gaps {
            keep = keep.into_iter().flat_map(|(a, b)| [(a, b.min(g0)), (a.max(g1), b)]).filter(|(a, b)| b - a > 0.05).collect();
        }
        keep.into_iter()
            .filter_map(|(a, b)| {
                let mut pts = vec![self.at(a)];
                let mut s = vec![a];
                for k in 0..self.pts.len() {
                    if self.s[k] > a + 1e-6 && self.s[k] < b - 1e-6 {
                        pts.push(self.pts[k]);
                        s.push(self.s[k]);
                    }
                }
                pts.push(self.at(b));
                s.push(b);
                (pts.len() >= 2).then_some(Piece {
                    pts,
                    s,
                    cut_start: if a > a0 + 1e-6 { false } else { self.cut_start },
                    cut_end: if b < b0 - 1e-6 { false } else { self.cut_end },
                    start_dir: if a > a0 + 1e-6 { None } else { self.start_dir },
                    end_dir: if b < b0 - 1e-6 { None } else { self.end_dir },
                    total: self.total,
                    tapers: self.tapers,
                    push: self.push.clone(),
                })
            })
            .collect()
    }

    /// The point `s` along the way (within this piece, carried on past it).
    fn at(&self, s: f64) -> P {
        self.at_dir(s).0
    }

    fn at_dir(&self, s: f64) -> (P, P) {
        plane::at_distance(&self.pts, &self.s, s)
    }

    /// Points every `step` metres where tapers bend the road.
    fn densified(mut self, step: f64) -> Piece {
        let mut ranges: Vec<(f64, f64)> = [self.tapers[0].map(|t| (0.0, t.hold + t.len)), self.tapers[1].map(|t| (self.total - t.hold - t.len, self.total))].into_iter().flatten().collect();
        if let Some(runs) = &self.push {
            ranges.extend(runs.iter().filter_map(|r| Some((r.first()?.0, r.last()?.0))));
        }
        if ranges.is_empty() {
            return self;
        }
        // Finer where mitred ends hold their lines (each line starts its
        // slant at its own point there: coarse samples would kink it).
        const FINE: f64 = 0.1;
        let fine: Vec<(f64, f64)> = [self.tapers[0].filter(|t| t.hold > 0.0).map(|t| (0.0, t.hold + 2.0 * step)), self.tapers[1].filter(|t| t.hold > 0.0).map(|t| (self.total - t.hold - 2.0 * step, self.total))].into_iter().flatten().collect();
        let mut pts = vec![self.pts[0]];
        let mut s = vec![self.s[0]];
        for k in 0..self.pts.len() - 1 {
            let (s0, s1) = (self.s[k], self.s[k + 1]);
            if ranges.iter().any(|&(a, b)| s0 < b && s1 > a) {
                let m = ((s1 - s0) / step).ceil().max(1.0) as usize;
                let mut at: Vec<f64> = (1..m).map(|i| s0 + (s1 - s0) * i as f64 / m as f64).collect();
                for &(a, b) in &fine {
                    let (a, b) = (a.max(s0), b.min(s1));
                    let mut v = a + FINE;
                    while v < b {
                        at.push(v);
                        v += FINE;
                    }
                }
                at.retain(|&v| v > s0 + 1e-6 && v < s1 - 1e-6);
                at.sort_by(|a, b| a.total_cmp(b));
                at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                for v in at {
                    let t = (v - s0) / (s1 - s0);
                    pts.push(add(self.pts[k], mul(sub(self.pts[k + 1], self.pts[k]), t)));
                    s.push(v);
                }
            }
            pts.push(self.pts[k + 1]);
            s.push(s1);
        }
        self.pts = pts;
        self.s = s;
        self
    }
}

/// A strip between `x0` and `x1` (metres right of the road's middle) along
/// a piece.
#[allow(clippy::too_many_arguments)]
fn strip(m: &mut LaneMesh, p: &Piece, x0: f64, x1: f64, shift: f64, color: [u8; 4], dash: [f32; 2], soft: bool) {
    let a: Vec<[f32; 2]> = p.line(x0, shift).into_iter().map(f32p).collect();
    let b: Vec<[f32; 2]> = p.line(x1, shift).into_iter().map(f32p).collect();
    let s: Vec<f32> = p.s.iter().map(|&v| v as f32).collect();
    m.strip(&a, &b, &s, color, dash, soft);
}

/// An edge line or kerb between `x0` and `x1` along a piece: kept whole
/// (a pixel and a half) when zoomed out, so roads keep their edges.
fn edge(m: &mut LaneMesh, p: &Piece, x0: f64, x1: f64, shift: f64, color: [u8; 4]) {
    let a: Vec<[f32; 2]> = p.line(x0, shift).into_iter().map(f32p).collect();
    let b: Vec<[f32; 2]> = p.line(x1, shift).into_iter().map(f32p).collect();
    m.strip_keeping(&a, &b, &vec![0.0; a.len()], color, [0.0; 2], true, EDGE_KEEP_PX);
}

/// A painted line centred `x` right of the road's middle.
fn line(m: &mut LaneMesh, p: &Piece, x: f64, shift: f64, w: f64, color: [u8; 4], dash: [f32; 2]) {
    strip(m, p, x - w / 2.0, x + w / 2.0, shift, color, dash, true);
}

/// The box round `pts`: min x, min y, max x, max y.
fn bbox(pts: &[P]) -> [f64; 4] {
    pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// How far `p` is from the polygon's edge.
fn edge_dist(p: P, poly: &[P]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| plane::segment_distance(p, poly[i], poly[(i + 1) % n])).fold(f64::MAX, f64::min)
}

/// The stretches of `line` outside every polygon of `polys` (well inside
/// one: 5 cm; to within 25 cm along it).
#[cfg(test)]
fn outside(line: &[P], polys: &[&[P]]) -> Vec<Vec<P>> {
    outside_by(line, polys, &|_| false)
}

/// The same, also leaving out where `covered` says.
fn outside_by(line: &[P], polys: &[&[P]], covered: &dyn Fn(P) -> bool) -> Vec<Vec<P>> {
    let b = bbox(line);
    let polys: Vec<&[P]> = polys.iter().copied().filter(|p| overlaps(bbox(p), b)).collect();
    let mut out: Vec<Vec<P>> = vec![Vec::new()];
    for (k, w) in line.windows(2).enumerate() {
        let n = (norm(sub(w[1], w[0])) / 0.25).ceil().max(1.0) as usize;
        for i in (if k == 0 { 0 } else { 1 })..=n {
            let p = add(w[0], mul(sub(w[1], w[0]), i as f64 / n as f64));
            if polys.iter().any(|poly| plane::ring_contains(poly, p) && edge_dist(p, poly) > 0.05) || covered(p) {
                if !out.last().unwrap().is_empty() {
                    out.push(Vec::new());
                }
                continue;
            }
            let cur = out.last_mut().unwrap();
            // A point mid-segment replaces the one before it on the same
            // segment: only vertices and the ends of each stretch stay.
            if i > 1 && cur.len() >= 2 {
                cur.pop();
            }
            cur.push(p);
        }
    }
    out.into_iter().filter(|r| r.len() >= 2).collect()
}

/// A lane at a junction: its direction, index, left and right edges.
type LaneAt = (&'static str, usize, f64, f64);

/// The lanes of arm `a` driven into its junction (or out of it), as driven
/// left to right: their direction, index, left and right edges (metres
/// right of the way's middle).
fn lanes_at(layout: &(Vec<Strip>, Vec<f64>), a: ArmRef, incoming: bool) -> Vec<LaneAt> {
    let d = if (a.dir < 0) == incoming { "forward" } else { "backward" };
    let (strips, edges) = layout;
    let mut v: Vec<LaneAt> = strips
        .iter()
        .enumerate()
        .filter_map(|(k, s)| match *s {
            Strip::Lane(dd, i) if dd == d => Some(if d == "forward" { (d, i, edges[k], edges[k + 1]) } else { (d, i, edges[k + 1], edges[k]) }),
            _ => None,
        })
        .collect();
    v.sort_by_key(|x| x.1);
    v
}

/// Lines across a junction: a road in, a road out, and the places across
/// each (metres right of its way's middle) a line joins, and which line:
/// a guide painted on the road, a lane connection, or one only by
/// changing lanes.
type Guides = Vec<(ArmRef, f64, ArmRef, f64, Vec<(f64, f64, Across)>)>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Across {
    Guide,
    Connection,
    ByChanging,
}

/// Where lines cross a junction. Its lane connections (relations), where
/// it has them: each lane to each it goes on to, middle to middle (short
/// dashes: only by changing lanes). Else guide lines from the lanes'
/// arrows: between lanes side by side that go on side by side, edge to
/// edge (each arrow to the road out that way nearest its angle; turning
/// lanes keep to that side of the road out; only where the way ends, as
/// arrows say; ahead only over a junction 25 m across or more).
fn movements(ds: &DataSet, roads: &[Road], layouts: &[Option<(Vec<Strip>, Vec<f64>)>], arms: &[ArmRef], cuts: &FxHashMap<ArmRef, f64>, line_of: &dyn Fn(ArmRef) -> Vec<P>) -> Guides {
    use mapache_mod_lanes::connectivity::{self, LaneId};
    let mut out = Vec::new();
    let cut = |a: &ArmRef| cuts.get(a).copied().filter(|c| c.is_finite());
    for &a in arms {
        let (Some(la), Some((l, ..)), Some(ca)) = (&layouts[a.r], roads[a.r].lanes, cut(&a)) else { continue };
        let ins = lanes_at(la, a, true);
        if ins.is_empty() {
            continue;
        }
        let line_a = line_of(a);
        let (pa, da) = junction::along(&line_a, ca);
        let ua = mul(da, -1.0);
        // The roads out: their lanes and angle from ahead (left positive),
        // where they're cut.
        let outs: Vec<(ArmRef, f64, Vec<LaneAt>, P, f64)> = arms
            .iter()
            .filter(|&&b| b != a)
            .filter_map(|&b| {
                let cb = cut(&b)?;
                let o = lanes_at(layouts[b.r].as_ref()?, b, false);
                if o.is_empty() {
                    return None;
                }
                let (pb, ub) = junction::along(&line_of(b), cb);
                Some((b, (ua[0] * ub[1] - ua[1] * ub[0]).atan2(dot(ua, ub)).to_degrees(), o, pb, cb))
            })
            .collect();
        // Per road out: lanes in → lanes out (as driven, from 0).
        let mut per: FxHashMap<usize, Vec<(usize, usize)>> = FxHashMap::default();
        let node = roads[a.r].nodes[a.k];
        let explicit: Vec<(WayIdx, String)> = connectivity::at(ds, node).into_iter().filter(|x| x.0 == roads[a.r].way).map(|x| (x.1, x.2)).collect();
        if !explicit.is_empty() {
            let mid = |x: &LaneAt| (x.2 + x.3) / 2.0;
            for (to, v) in explicit {
                let (Some(bi), Ok(links)) = (outs.iter().position(|o| roads[o.0.r].way == to), connectivity::parse(&v)) else { continue };
                let (b, _, o, _, cb) = &outs[bi];
                let mut lines = Vec::new();
                for (f, tos) in links {
                    let Some(x) = (match f { LaneId::N(f) => ins.get(f as usize - 1), LaneId::Bw => None }) else { continue };
                    for (t, maybe) in tos {
                        if let Some(y) = match t { LaneId::N(t) => o.get(t as usize - 1), LaneId::Bw => None } {
                            lines.push((mid(x), mid(y), if maybe { Across::ByChanging } else { Across::Connection }));
                        }
                    }
                }
                if !lines.is_empty() {
                    out.push((a, ca, *b, *cb, lines));
                }
            }
            continue;
        }
        if (a.dir < 0 && a.k + 1 == roads[a.r].nodes.len()) || (a.dir > 0 && a.k == 0) {
            // (Arrows say where lanes go at the way's end.)
            let mut want: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
            for (pos, &(d, i, ..)) in ins.iter().enumerate() {
                let Some(lane) = l.dir(d).get(i) else { continue };
                for t in &lane.turns {
                    // Left positive here.
                    let Some(nominal) = mapache_mod_lanes::tags::turn_angle(t).map(|a| -a) else { continue };
                    let fits = |deg: f64| if nominal == 0.0 { deg.abs() < 50.0 } else { deg.signum() == nominal.signum() && deg.abs() > 20.0 };
                    let best = outs.iter().enumerate().filter(|(_, o)| fits(o.1)).min_by(|x, y| (x.1 .1 - nominal).abs().total_cmp(&(y.1 .1 - nominal).abs()));
                    if let Some((bi, _)) = best {
                        want.entry(bi).or_default().push(pos);
                    }
                }
            }
            for (bi, mut from) in want {
                from.sort_unstable();
                from.dedup();
                let (g, n_out) = (from.len(), outs[bi].2.len());
                if g > n_out {
                    continue;
                }
                let first = if outs[bi].1 < -20.0 { n_out - g } else { 0 };
                per.entry(bi).or_default().extend(from.into_iter().enumerate().map(|(k, p)| (p, first + k)));
            }
        }
        for (bi, mut links) in per {
            let (b, deg, o, pb, cb) = &outs[bi];
            if deg.abs() < 50.0 && norm(sub(*pb, pa)) < 25.0 {
                continue;
            }
            links.sort_unstable();
            links.dedup();
            let pairs: Vec<(f64, f64, Across)> = links
                .windows(2)
                .filter(|w| w[1].0 == w[0].0 + 1 && w[1].1 == w[0].1 + 1 && w[1].0 < ins.len() && w[1].1 < o.len())
                .map(|w| (ins[w[0].0].3, o[w[0].1].3, Across::Guide))
                .collect();
            if !pairs.is_empty() {
                out.push((a, ca, *b, *cb, pairs));
            }
        }
    }
    out
}

/// A painted line curving across a junction from `pa` (going in `ua`) to
/// `pb` (coming in `ub`, the other way round): through where the two
/// ends' lines meet, else halfway.
#[allow(clippy::too_many_arguments)]
fn across(m: &mut LaneMesh, pa: P, ua: P, pb: P, ub: P, width: f64, color: [u8; 4], dash: [f32; 2]) {
    let w = sub(pb, pa);
    let den = ua[0] * ub[1] - ua[1] * ub[0];
    let t = if den.abs() > 1e-6 { (w[0] * ub[1] - w[1] * ub[0]) / den } else { -1.0 };
    let ctrl = if t > 0.0 && t < norm(w) { add(pa, mul(ua, t)) } else { mul(add(pa, pb), 0.5) };
    let pts: Vec<P> = (0..=16).map(|k| plane::bezier2(pa, ctrl, pb, k as f64 / 16.0)).collect();
    let curve = Piece::plain(pts.clone(), plane::cumulative(&pts));
    line(m, &curve, 0.0, 0.0, width, color, dash);
}


// ------------------------------------------------------------------ build

/// A road in the builder: its points (local metres), half width and
/// sideways shift (metres right of its way), level.
struct Road<'a> {
    way: WayIdx,
    nodes: &'a [NodeIdx],
    pts: Vec<P>,
    s: Vec<f64>,
    lanes: Option<&'a (Lanes, f32, f32)>,
    half: f64,
    shift: f64,
    level: i32,
}

/// An arm of a junction: road `r` from its vertex `k` going `dir` (+1
/// along the way, −1 against it).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct ArmRef {
    r: usize,
    k: usize,
    dir: i8,
}

/// An arm's line, the node it ends at, and each segment's road and where
/// it runs along it (from, to).
type ArmPath = (Vec<P>, NodeIdx, Vec<(usize, f64, f64)>);

/// Which of a road's bus or bike lanes go on as which of the next road's
/// across a node. `xa`: a's (from, to, side: a bus lane's way driven, 1
/// forward and -1 backward; a bike lane's side, 1 right and -1 left), in
/// its way's terms (`sa` its shift); `xb`: b's, as `a` sees them (from,
/// to, side) and as b's own (from, to). Only lanes on the same side are
/// paired (a bus lane ending on one side and another starting on the
/// other aren't one lane crossing the road); among them, in order across
/// when both have as many, else those that overlap by half a lane. Each
/// pair: a's (from, to) and b's own.
fn pair_across(xa: &[(f64, f64, i8)], xb: &[((f64, f64), i8, (f64, f64))], sa: f64) -> Vec<((f64, f64), (f64, f64))> {
    let mut out = Vec::new();
    for dir in [-1i8, 1] {
        let mut a: Vec<(f64, f64)> = xa.iter().filter(|x| x.2 == dir).map(|x| (x.0, x.1)).collect();
        let mut b: Vec<((f64, f64), (f64, f64))> = xb.iter().filter(|x| x.1 == dir).map(|x| (x.0, x.2)).collect();
        a.sort_by(|p, q| p.0.total_cmp(&q.0));
        b.sort_by(|p, q| p.0 .0.total_cmp(&q.0 .0));
        if a.len() == b.len() {
            out.extend(a.iter().zip(&b).map(|(p, q)| (*p, q.1)));
        } else {
            out.extend(a.iter().flat_map(|&(a0, a1)| b.iter().filter(move |q| q.0 .1.min(a1 + sa) - q.0 .0.max(a0 + sa) > 0.5 * (a1 - a0)).map(move |q| ((a0, a1), q.1))));
        }
    }
    out
}

pub fn build(input: &Input) -> Built {
    let ds = input.ds;
    let mut meshes = Meshes::default();
    let mut icons = Vec::new();
    let Some(first) = input.roads.iter().find_map(|r| ds.way(r.way).nodes.first().copied()) else {
        return Built { mesh: LaneMesh::default(), icons };
    };
    // Metres on the ground to metres of the map's projection.
    let k = 1.0 / geo::ground_scale(ds.coord(first).lat());
    let local = |n: NodeIdx| {
        let e = ds.coord(n).project();
        [e.x - input.origin.x, e.y - input.origin.y]
    };
    let roads: Vec<Road> = input
        .roads
        .iter()
        .map(|ri| {
            let w = ri.way;
            let nodes = &ds.way(w).nodes[..];
            let pts: Vec<P> = nodes.iter().map(|&n| local(n)).collect();
            let s = plane::cumulative(&pts);
            // Drawn with its lanes: half of what they lay out (the edges
            // painted, `width:lanes` too); else two lanes of the usual width.
            let half = match &ri.lanes {
                Some((l, dm, _)) => *lanes_ui::laid(l, *dm).1.last().unwrap_or(&0.0) as f64,
                None => mapache_mod_lanes::lane_width(ds, w, 2) as f64,
            } * k;
            let shift = ri.lanes.as_ref().map_or(0.0, |(l, dm, _)| lanes_ui::centre_shift(l, *dm) as f64 * k);
            Road { way: w, nodes, pts, s, lanes: ri.lanes.as_ref(), half, shift, level: crate::map::level(ds, w) }
        })
        .collect();

    // Each road's strips across it, left to right, and where each starts
    // (metres right of its middle).
    let layouts: Vec<Option<(Vec<Strip>, Vec<f64>)>> = roads
        .iter()
        .map(|road| {
            let (l, default_m, _) = road.lanes?;
            let (strips, edges) = lanes_ui::laid(l, *default_m);
            Some((strips, edges.iter().map(|&e| e as f64 * k).collect()))
        })
        .collect();
    // Its bus (0) and bike (1) lanes: from, to (as its edges), as painted
    // (in from the road's edge line; a track in from its kerbs), and its
    // side of the road as the way runs: a bus lane by which way it is
    // driven (1 forward, -1 backward), a bike lane by its side (1 right,
    // -1 left).
    let kinds = |r: usize| -> Vec<(f64, f64, u8, i8)> {
        let (Some((strips, edges)), Some((l, ..))) = (&layouts[r], roads[r].lanes) else { return Vec::new() };
        let half = *edges.last().unwrap();
        let mut v: Vec<(f64, f64, u8, i8)> = Vec::new();
        for (i, s) in strips.iter().enumerate() {
            let (x0, x1) = (edges[i].max(-half + EDGE_M), edges[i + 1].min(half - EDGE_M));
            match *s {
                Strip::Bike(side, track) => {
                    let kerb = if track { BIKE_KERB_M } else { 0.0 };
                    v.push((x0 + kerb, x1 - kerb, 1, if side == 1 { 1 } else { -1 }))
                }
                Strip::Lane(d, j) if d != "both_ways" && l.dir(d).get(j).is_some_and(|x| x.is_bus()) => v.push((x0, x1, 0, if d == "backward" { -1 } else { 1 })),
                _ => {}
            }
        }
        v.sort_by_key(|x| x.2);
        v
    };

    // Arms at each node.
    let mut at: FxHashMap<NodeIdx, Vec<ArmRef>> = FxHashMap::default();
    for (r, road) in roads.iter().enumerate() {
        for (k, &n) in road.nodes.iter().enumerate() {
            if k > 0 {
                at.entry(n).or_default().push(ArmRef { r, k, dir: -1 });
            }
            if k + 1 < road.nodes.len() {
                at.entry(n).or_default().push(ArmRef { r, k, dir: 1 });
            }
        }
    }
    // Forks: a one-way road splitting in two close beside each other (or
    // two joining in one), all three ending there. Not a junction: where
    // the branches' lanes add up to the trunk's, each starts on its part
    // of the trunk; else (a slip road leaving or joining) the slip road
    // starts as nothing on the main road's edge. Either way each comes back
    // onto its own way as the two draw apart (tapers at their ends there).
    let mut forks: FxHashMap<(usize, usize), Taper> = FxHashMap::default();
    let mut pushes: FxHashMap<usize, Vec<Vec<(f64, f64)>>> = FxHashMap::default();
    // A slip road (arm `slip`, half `hb` wide, on side `side` of the road
    // it leaves or joins, `hm` wide, along `beside`): kept off that road
    // point by point while their ways are closer than both halves (so it
    // runs on its edge), back on its own way once they're apart; and
    // narrowing to nothing over its last metres to the node.
    // (None for a short link from one road to another, across a median:
    // on its own way, from under one to under the other.)
    let slip_of = |slip: ArmRef, beside: &[Vec<P>], hm: f64, hb: f64, side: f64| -> Option<(Taper, Vec<(f64, f64)>)> {
        let road = &roads[slip.r];
        let far = if slip.k == 0 { *road.nodes.last().unwrap() } else { road.nodes[0] };
        if *road.s.last().unwrap() < 100.0 && at.get(&far).is_some_and(|v| v.len() >= 3) {
            return None;
        }
        let ow = road.lanes.map_or(1.0, |l| l.0.oneway as f64);
        let total = *road.s.last().unwrap();
        // Pressed onto its edge by the road it leaves: the whole of it on
        // the other side of that edge, its other edge line moving whole.
        let inner = -side * hb * ow;
        let (left, right) = if inner < 0.0 { (0.0, 2.0 * hb) } else { (2.0 * hb, 0.0) };
        let taper = Taper { len: (total * 0.5).clamp(3.0, 40.0), left, right, pl: inner, pr: inner, shift: 0.0, linear: false, grow_left: 0.0, grow_right: 0.0, reach: 0.0, mid: 0.0, hold: 0.0 };
        let at = |sw: f64| plane::at_distance(&road.pts, &road.s, sw.clamp(0.0, total)).0;
        let s0 = road.s[slip.k];
        let mut samples: Vec<(f64, f64)> = Vec::new();
        let mut clear = 0;
        let mut d = 0.0;
        while d <= total.min(300.0) {
            let sw = s0 + d * slip.dir as f64;
            if !(0.0..=total).contains(&sw) {
                break;
            }
            let p = at(sw);
            let dist = beside.iter().filter(|l| l.len() >= 2).map(|l| norm(sub(p, junction::along(l, junction::project(l, p)).0))).fold(f64::MAX, f64::min);
            let lat = (hm + hb - dist).max(0.0);
            samples.push((sw, side * ow * lat));
            clear = if lat > 0.0 { 0 } else { clear + 1 };
            if clear > 2 {
                break;
            }
            d += 1.0;
        }
        samples.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some((taper, samples))
    };
    let mut fork_nodes: FxHashSet<NodeIdx> = FxHashSet::default();
    for (&n, arms) in &at {
        let [x, y, z] = arms[..] else { continue };
        let usable = |a: ArmRef| {
            let road = &roads[a.r];
            let at_end = a.k == 0 || a.k + 1 == road.nodes.len();
            // (A roundabout's ring goes through its junctions.)
            at_end && layouts[a.r].is_some() && road.lanes.is_some_and(|l| l.0.oneway != 0) && !mapache_mod_lanes::is_ring(ds, road.way)
        };
        // A slip road leaving or joining a road going on through: it
        // starts as nothing on that road's edge.
        let through: Vec<ArmRef> = [x, y, z].into_iter().filter(|a| [x, y, z].iter().any(|b| b != a && b.r == a.r && b.k == a.k)).collect();
        if let [m0, m1] = through[..] {
            let slip = [x, y, z].into_iter().find(|a| !through.contains(a)).unwrap();
            let main = &roads[m0.r];
            let (Some((ml, ..)), true) = (main.lanes, usable(slip)) else { continue };
            if ml.oneway == 0 || layouts[m0.r].is_none() || mapache_mod_lanes::is_ring(ds, main.way) {
                continue;
            }
            let out = |a: ArmRef| {
                let pts = &roads[a.r].pts;
                unit(sub(pts[(a.k as isize + a.dir as isize) as usize], pts[a.k]))
            };
            // The way traffic goes on the main road; the slip road beside
            // its arm going the same way.
            let fwd = if m0.dir * ml.oneway > 0 { m0 } else { m1 };
            let travel = out(fwd);
            let ds_ = out(slip);
            let beside = if dot(ds_, travel) > 0.0 { fwd } else if fwd == m0 { m1 } else { m0 };
            if dot(ds_, out(beside)) < junction::FORK_ANGLE.cos() {
                continue;
            }
            let side = if travel[0] * ds_[1] - travel[1] * ds_[0] > 0.0 { -1.0 } else { 1.0 };
            let hm = *layouts[m0.r].as_ref().unwrap().1.last().unwrap();
            let hb = *layouts[slip.r].as_ref().unwrap().1.last().unwrap();
            if let Some((t, run)) = slip_of(slip, std::slice::from_ref(&main.pts), hm, hb, side) {
                pushes.entry(slip.r).or_default().push(run);
                forks.insert((slip.r, if slip.k == 0 { 0 } else { 1 }), t);
            }
            fork_nodes.insert(n);
            continue;
        }
        if ![x, y, z].iter().all(|&a| usable(a)) {
            continue;
        }
        let oneway = |a: ArmRef| roads[a.r].lanes.unwrap().0.oneway as f64;
        // Coming in: driven toward the node.
        let incoming = |a: ArmRef| (a.dir as f64) * oneway(a) < 0.0;
        let ins: Vec<ArmRef> = [x, y, z].into_iter().filter(|&a| incoming(a)).collect();
        let (trunk, branches) = match ins.len() {
            1 => (ins[0], [x, y, z].into_iter().filter(|a| *a != ins[0]).collect::<Vec<_>>()),
            2 => {
                let t = [x, y, z].into_iter().find(|a| !ins.contains(a)).unwrap();
                (t, ins.clone())
            }
            _ => continue,
        };
        // Out from the node, a few metres along.
        let out = |a: ArmRef| {
            let pts = &roads[a.r].pts;
            let j = (a.k as isize + a.dir as isize) as usize;
            unit(sub(pts[j], pts[a.k]))
        };
        let (d0, d1, dt) = (out(branches[0]), out(branches[1]), out(trunk));
        if dot(d0, d1) < junction::FORK_ANGLE.cos() || dot(d0, dt) > -0.5 || dot(d1, dt) > -0.5 {
            continue;
        }
        // The way traffic goes, and each branch's side of it (right: +1).
        let travel = if ins.len() == 1 { mul(dt, -1.0) } else { dt };
        let side = |d: P| if travel[0] * d[1] - travel[1] * d[0] > 0.0 { -1.0 } else { 1.0 };
        let (s0, s1) = (side(d0), side(d1));
        if s0 == s1 {
            continue;
        }
        let half = |a: ArmRef| *layouts[a.r].as_ref().unwrap().1.last().unwrap();
        let total = |a: ArmRef| roads[a.r].lanes.unwrap().0.total();
        let ht = half(trunk);
        // Each branch's middle at the node, right of the trunk's (travel
        // terms), and whether it starts as nothing; how far apart the two
        // ways are when they're done.
        let plan: Vec<(ArmRef, f64, bool)> = if total(branches[0]) + total(branches[1]) == total(trunk) {
            branches.iter().zip([s0, s1]).map(|(&b, s)| (b, s * (ht - half(b)), false)).collect()
        } else {
            let main = branches.iter().copied().find(|&b| total(b) == total(trunk));
            let Some(main) = main else { continue };
            // The road going on turns more than the one leaving it (which
            // goes on nearly straight): not a slip road beside it, a
            // junction (its asphalt fills the corner between them).
            let other = branches.iter().copied().find(|&b| b != main).unwrap();
            let ahead = |b: ArmRef| -dot(out(b), dt);
            if ahead(main) < ahead(other) {
                continue;
            }
            branches.iter().zip([s0, s1]).filter(|(b, _)| **b != main).map(|(&b, s)| (b, s * (ht + half(b)), true)).collect()
        };
        // How fast a branch draws away from the trunk's line, sideways
        // per metre (over its first 10 m).
        let spread = |a: ArmRef| {
            let pts = &roads[a.r].pts;
            let line: Vec<P> = if a.dir > 0 { pts[a.k..].to_vec() } else { pts[..=a.k].iter().rev().copied().collect() };
            let reach = junction::length(&line).clamp(1e-3, 10.0);
            let p = junction::along(&line, reach).0;
            let v = sub(p, roads[a.r].pts[a.k]);
            (travel[0] * v[1] - travel[1] * v[0]).abs() / reach
        };
        for (b, lateral, nothing) in plan {
            let road = &roads[b.r];
            let total_len = *road.s.last().unwrap();
            // Back onto its way as fast as it draws away: its outer edge
            // (or a slip road's inner one) goes on along the trunk's.
            let len = (lateral.abs() / spread(b).max(0.02)).clamp(3.0, (total_len * 0.9).max(3.0));
            // Travel terms to the way's (right of the way as drawn).
            let ow = oneway(b);
            let shift = lateral * ow - road.shift;
            let hb = half(b);
            let t = if nothing {
                // Beside the main branch and the trunk.
                let main = branches.iter().copied().find(|&x| x != b).unwrap();
                let Some((t, run)) = slip_of(b, &[roads[main.r].pts.clone(), roads[trunk.r].pts.clone()], ht, hb, lateral.signum()) else { continue };
                pushes.entry(b.r).or_default().push(run);
                t
            } else {
                Taper { len, left: 0.0, right: 0.0, pl: -hb, pr: hb, shift, linear: true, grow_left: 0.0, grow_right: 0.0, reach: 0.0, mid: 0.0, hold: 0.0 }
            };
            let i = if b.k == 0 { 0 } else { 1 };
            forks.insert((b.r, i), t);
        }
        fork_nodes.insert(n);
    }
    // Not a junction either: a road with lanes going on (nearly straight)
    // past roads without (a driveway, a service road): those are the map's.
    let passing = |arms: &[ArmRef]| {
        let laned: Vec<ArmRef> = arms.iter().copied().filter(|a| roads[a.r].lanes.is_some()).collect();
        let [a, b] = laned[..] else { return false };
        let out = |x: ArmRef| {
            let pts = &roads[x.r].pts;
            unit(sub(pts[(x.k as isize + x.dir as isize) as usize], pts[x.k]))
        };
        dot(out(a), out(b)) < -0.7
    };
    let junctions: FxHashSet<NodeIdx> = at.iter().filter(|(n, a)| a.len() >= 3 && !fork_nodes.contains(n) && !passing(a)).map(|(&n, _)| n).collect();
    // An arm's line, out to the next junction (or the road's end, at most
    // 120 m), and the node it ends at: on into the next way where one goes
    // on as another (or a closed way round its ends).
    // Also each segment's road and where it runs along it (from, to).
    // The road a way goes on as at node `n`, coming from arm `back`: the
    // other way there, or the other drawn with lanes where roads without
    // (a driveway, a service road) meet it too, as they don't stop it.
    let goes_on = |n: NodeIdx, back: ArmRef| -> Option<ArmRef> {
        let v = at.get(&n)?;
        if v.len() == 2 {
            return v.iter().copied().find(|x| *x != back);
        }
        let laned: Vec<ArmRef> = v.iter().copied().filter(|a| roads[a.r].lanes.is_some()).collect();
        match laned[..] {
            [a, b] if a == back => Some(b),
            [a, b] if b == back => Some(a),
            _ => None,
        }
    };
    let walk = |a: ArmRef| -> ArmPath {
        let mut segs: Vec<(usize, f64, f64)> = Vec::new();
        let mut cur = a;
        let mut line = vec![roads[a.r].pts[a.k]];
        let mut end = roads[a.r].nodes[a.k];
        let mut run = 0.0;
        for _ in 0..64 {
            let road = &roads[cur.r];
            let mut j = cur.k as isize;
            loop {
                j += cur.dir as isize;
                if j < 0 || j as usize >= road.pts.len() {
                    break;
                }
                let p = road.pts[j as usize];
                run += norm(sub(p, *line.last().unwrap()));
                line.push(p);
                segs.push((cur.r, road.s[(j - cur.dir as isize) as usize], road.s[j as usize]));
                end = road.nodes[j as usize];
                if junctions.contains(&end) || run > 120.0 {
                    return (line, end, segs);
                }
            }
            // At the way's end: on along the way it joins, if one.
            let k = j.clamp(0, road.pts.len() as isize - 1) as usize;
            let back = ArmRef { r: cur.r, k, dir: -cur.dir };
            let Some(next) = goes_on(road.nodes[k], back) else { break };
            if next == a {
                break;
            }
            cur = next;
        }
        (line, end, segs)
    };
    // The junctions to shape: building a tile, those on its roads or in
    // it; each arm's path, once.
    let mut paths: FxHashMap<ArmRef, ArmPath> = FxHashMap::default();
    let relevant: FxHashSet<NodeIdx> = match &input.own {
        None => junctions.clone(),
        Some((own, area)) => {
            let inside = |n: NodeIdx| {
                let e = ds.coord(n).project();
                e.x >= area[0] && e.y >= area[1] && e.x < area[2] && e.y < area[3]
            };
            let base: FxHashSet<NodeIdx> = junctions.iter().copied().filter(|&n| inside(n) || at[&n].iter().any(|a| own.contains(&roads[a.r].way))).collect();
            base
        }
    };
    for &n in &relevant {
        for &a in &at[&n] {
            paths.entry(a).or_insert_with(|| walk(a));
        }
    }
    let arm_path = |a: ArmRef| &paths[&a];
    let arm_line = |a: ArmRef| -> (&[P], NodeIdx) {
        let p = &paths[&a];
        (&p.0, p.1)
    };
    let arm = |a: ArmRef| -> Arm {
        let road = &roads[a.r];
        let line = arm_line(a).0.to_vec();
        let (l, r) = (road.half - road.shift, road.half + road.shift);
        let (left, right) = if a.dir > 0 { (l, r) } else { (r, l) };
        Arm { line, left: left.max(0.1), right: right.max(0.1) }
    };

    // Each junction on its own, however close the next: a short road
    // between two (a dual carriageway's crossing) is cut from both ends,
    // their asphalt overlapping, rather than one junction made of both.
    let groups: Vec<Vec<NodeIdx>> = relevant.iter().map(|&n| vec![n]).collect();
    // Where each arm is cut (metres from its node).
    let mut cuts: FxHashMap<ArmRef, f64> = FxHashMap::default();
    let mut through_at: FxHashMap<NodeIdx, Vec<WayIdx>> = FxHashMap::default();
    let mut shapes: Vec<(&Vec<NodeIdx>, Vec<ArmRef>, junction::Shape)> = Vec::new();
    for nodes in &groups {
        let arms: Vec<ArmRef> = nodes.iter().flat_map(|n| at[n].iter().copied()).collect();
        let shape = junction::shape(&arms.iter().map(|&a| arm(a)).collect::<Vec<_>>());
        if std::env::var_os("MAPACHE_JUNCTION_DUMP").is_some_and(|v| !v.is_empty()) {
            let ids: Vec<String> = nodes.iter().map(|&n| format!("{:?}", ds.osm_id(mapache_core::Prim::Node(n)))).collect();
            eprintln!("JUNCTION {ids:?}");
            for &a in &arms {
                eprintln!("  ARM {:?} dir {} {:?}", ds.osm_id(mapache_core::Prim::Way(roads[a.r].way)), a.dir, arm(a));
            }
            eprintln!("  SHAPE {shape:?}");
        }
        // No shape (its roads all one way out, as where a motorway's slip
        // road leaves it): no junction, its roads go on uncut.
        if shape.outline.len() >= 3 {
            for (j, &a) in arms.iter().enumerate() {
                cuts.insert(a, shape.cuts[j]);
            }
        }
        shapes.push((nodes, arms, shape));
    }
    // The gaps the junctions leave in each road (along it: from, to),
    // followed on into the next way where a cut reaches past a way's end.
    let mut gaps_of: Vec<Vec<(f64, f64)>> = vec![Vec::new(); roads.len()];
    for (&a, &c) in &cuts {
        let (_, _, segs) = arm_path(a);
        let mut left = c;
        for (i, &(r, s0, s1)) in segs.iter().enumerate() {
            if left <= 0.0 {
                break;
            }
            let d = (s1 - s0).abs().min(left);
            let to = if s1 >= s0 { s0 + d } else { s0 - d };
            gaps_of[r].push((s0.min(to), s0.max(to)));
            left -= d;
            // Cut just where the way goes on as the next: that one is cut
            // there too (an end square with the junction's, not mitred).
            if left <= 1e-6
                && let Some(&(r2, t0, _)) = segs.get(i + 1)
                && (r2 != r || (t0 - s1).abs() > 1e-6)
            {
                gaps_of[r2].push((t0, t0));
            }
        }
    }

    // Where a road is drawn (its asphalt well inside its edges, outside
    // its gaps): no kerb runs over it.
    let road_boxes: Vec<[f64; 4]> = roads.iter().map(|r| {
        let b = bbox(&r.pts);
        let m = r.half + r.shift.abs();
        [b[0] - m, b[1] - m, b[2] + m, b[3] + m]
    }).collect();
    // (Each road near as the stretches of it near: road, points, how far
    // along the way the first is.)
    let near_runs = |b: [f64; 4]| -> Vec<(usize, Vec<P>, f64)> {
        let mut out = Vec::new();
        for (r, road) in roads.iter().enumerate() {
            if road.lanes.is_none() || !overlaps(road_boxes[r], b) {
                continue;
            }
            let m = road.half + road.shift.abs();
            let mut run: Option<(Vec<P>, f64)> = None;
            for k in 0..road.pts.len().saturating_sub(1) {
                let sb = bbox(&road.pts[k..k + 2]);
                if overlaps([sb[0] - m, sb[1] - m, sb[2] + m, sb[3] + m], b) {
                    match &mut run {
                        Some((pts, _)) => pts.push(road.pts[k + 1]),
                        None => run = Some((vec![road.pts[k], road.pts[k + 1]], road.s[k])),
                    }
                } else if let Some((pts, s0)) = run.take() {
                    out.push((r, pts, s0));
                }
            }
            if let Some((pts, s0)) = run {
                out.push((r, pts, s0));
            }
        }
        out
    };
    let on_road = |p: P, near: &[(usize, Vec<P>, f64)]| {
        near.iter().any(|(r, pts, s0)| {
            let road = &roads[*r];
            let sl = junction::project(pts, p);
            let (q, d) = junction::along(pts, sl);
            let s = s0 + sl;
            let x = right_of(d)[0] * (p[0] - q[0]) + right_of(d)[1] * (p[1] - q[1]) - road.shift;
            x.abs() < road.half - 0.3 && s > 0.0 && s < *road.s.last().unwrap() && !gaps_of[*r].iter().any(|g| s > g.0 - 0.05 && s < g.1 + 0.05)
        })
    };
    let through_of = |n: NodeIdx| input.memo.borrow_mut().through.entry(n).or_insert_with(|| mapache_mod_lanes::connectivity::through(ds, n)).clone();
    // Each junction's outline and its box, for kerbs that run into a
    // neighbour's (two close junctions overlapping): cut short there.
    let boxes: Vec<[f64; 4]> = shapes.iter().map(|(.., sh)| bbox(&sh.outline)).collect();
    for (gi, (nodes, arms, shape)) in shapes.iter().enumerate() {
        let (nodes, arms) = (*nodes, arms.clone());
        // Another tile's: only which road goes through it (for the stop
        // lines of the roads drawn here).
        let mine = input.own.as_ref().is_none_or(|(_, area)| {
            let e = ds.coord(*nodes.iter().min().unwrap()).project();
            e.x >= area[0] && e.y >= area[1] && e.x < area[2] && e.y < area[3]
        });
        if !mine {
            for &n in nodes {
                through_at.insert(n, through_of(n));
            }
            continue;
        }
        if shape.outline.len() < 3 {
            continue;
        }
        let level = arms.iter().map(|a| roads[a.r].level).max().unwrap_or(0);
        let fade = arms.iter().filter_map(|a| roads[a.r].lanes.map(|l| l.2)).fold(0.0f32, f32::max);
        if fade <= 0.0 {
            continue;
        }
        // The asphalt, then its kerbs (each a white line just inside).
        let pts: Vec<[f32; 2]> = shape.outline.iter().map(|&p| f32p(p)).collect();
        let tris = mapache_core::plane::triangulate(&[&shape.outline]);
        meshes.at(level, INNER).triangles(&pts, &tris, rgba(lanes_ui::ASPHALT, fade));
        for patch in &shape.patches {
            let pts: Vec<[f32; 2]> = patch.iter().map(|&p| f32p(p)).collect();
            meshes.at(level, INNER).fan(&pts, rgba(lanes_ui::ASPHALT, fade));
        }
        // Each mouth a little further out: no hairline left where a road
        // between two junctions is too short to draw.
        for (j, &a) in arms.iter().enumerate() {
            let c = shape.cuts[j];
            if !c.is_finite() || c <= 0.0 {
                continue;
            }
            let (line, _) = arm_line(a);
            let am = arm(a);
            let end = |s: f64| {
                let (p, d) = junction::along(line, s);
                [f32p(add(p, mul(right_of(d), -am.left))), f32p(add(p, mul(right_of(d), am.right)))]
            };
            let ([l0, r0], [l1, r1]) = (end(c), end(c + 0.06));
            meshes.at(level, ASPHALT).fan(&[l0, r0, r1, l1], rgba(lanes_ui::ASPHALT, fade));
        }
        let others: Vec<&[P]> = (0..shapes.len()).filter(|&o| o != gi && overlaps(boxes[o], boxes[gi]) && shapes[o].2.outline.len() >= 3).map(|o| &shapes[o].2.outline[..]).collect();
        let rims: Vec<Vec<P>> = shape
            .rims
            .iter()
            .flat_map(|r| {
                let b = bbox(r);
                let near = near_runs(b);
                outside_by(r, &others, &|p| on_road(p, &near))
            })
            .collect();
        for rim in rims.iter().filter(|r| r.len() >= 2) {
            let inner = junction::offset(rim, EDGE_M);
            let a: Vec<[f32; 2]> = rim.iter().map(|&p| f32p(p)).collect();
            let b: Vec<[f32; 2]> = inner.iter().map(|&p| f32p(p)).collect();
            let s: Vec<f32> = vec![0.0; a.len()];
            meshes.at(level, RIM).strip_keeping(&a, &b, &s, rgba(Color32::from_gray(235), fade), [0.0, 0.0], true, EDGE_KEEP_PX);
        }
        // Where an arm's cut line is `x` right of its way's middle.
        let end_at = |a: ArmRef, c: f64, x: f64| -> P {
            let (line, _) = arm_line(a);
            let (p, d_out) = junction::along(line, c);
            let d_way = mul(d_out, a.dir as f64);
            add(p, mul(right_of(d_way), x + roads[a.r].shift))
        };
        let colour = |kind: u8| if kind == 0 { rgba(on_asphalt(input.look.bus, 0.75), fade) } else { rgba(on_asphalt(input.look.bike, 0.85), fade) };
        // A road's bus and bike lanes on across to the road `b` it goes on
        // as, where it has the same: each half along its own road, from
        // the node to its cut, as the road draws it (the next junction's
        // half over the same road lies just on it).
        let go_on = |meshes: &mut Meshes, a: ArmRef, b: ArmRef| {
            let (ca, cb) = (cuts[&a], cuts[&b]);
            let same = a.dir == -b.dir;
            // Each kind side by side in order across (the first bike
            // lane on with the first...); else those that overlap.
            let (sa, sb) = (roads[a.r].shift, roads[b.r].shift);
            for kind in [0u8, 1] {
                let xa: Vec<(f64, f64, i8)> = kinds(a.r).into_iter().filter(|x| x.2 == kind).map(|x| (x.0, x.1, x.3)).collect();
                // b's, as `a` sees them across (and as b's own): its way
                // turned round, forward is backward.
                let xb: Vec<((f64, f64), i8, (f64, f64))> = kinds(b.r)
                    .into_iter()
                    .filter(|x| x.2 == kind)
                    .map(|x| if same { ((x.0 + sb, x.1 + sb), x.3, (x.0, x.1)) } else { ((-x.1 - sb, -x.0 - sb), -x.3, (x.0, x.1)) })
                    .collect();
                let pairs = pair_across(&xa, &xb, sa);
                // Each half along its own road, from the node to its
                // cut, as the road draws it: the next junction's half
                // over the same road lies just on it.
                let pass = if kind == 0 { BUS_ACROSS } else { COLOUR };
                // Each road's way at the node, on its arm's side.
                let way_dir = |arm: ArmRef| {
                    let pts = &roads[arm.r].pts;
                    let k = arm.k;
                    if arm.dir > 0 { unit(sub(pts[k + 1], pts[k])) } else { unit(sub(pts[k], pts[k - 1])) }
                };
                let node = roads[a.r].pts[a.k];
                let (da, db) = (way_dir(a), way_dir(b));
                let world = |d: P, x: f64, shift: f64| add(node, mul(right_of(d), x + shift));
                let local = |d: P, p: P, shift: f64| dot(sub(p, node), right_of(d)) - shift;
                for ((xa0, xa1), (xb0, xb1)) in pairs {
                    // At the node, halfway between where each road has it
                    // (the same place, on a road going through): no step.
                    let (b0, b1) = if same { (xb0, xb1) } else { (xb1, xb0) };
                    let m0 = mul(add(world(da, xa0, sa), world(db, b0, sb)), 0.5);
                    let m1 = mul(add(world(da, xa1, sa), world(db, b1, sb)), 0.5);
                    let mid_a = (local(da, m0, sa), local(da, m1, sa));
                    let mid_b = if same { (local(db, m0, sb), local(db, m1, sb)) } else { (local(db, m1, sb), local(db, m0, sb)) };
                    // Where the two roads bend at the node, the gap between
                    // their halves' square ends there, filled.
                    let (a0, a1) = (world(da, mid_a.0, sa), world(da, mid_a.1, sa));
                    let (b0, b1) = if same { (world(db, mid_b.0, sb), world(db, mid_b.1, sb)) } else { (world(db, mid_b.1, sb), world(db, mid_b.0, sb)) };
                    meshes.at(level, pass).fan(&[f32p(a0), f32p(a1), f32p(b1), f32p(b0)], colour(kind));
                    for (arm, c, (x0, x1), (n0, n1)) in [(a, ca, (xa0, xa1), mid_a), (b, cb, (xb0, xb1), mid_b)] {
                        let road = &roads[arm.r];
                        let s = road.s[arm.k];
                        // (A little past the node: no slit where the road bends.)
                        let (lo, hi) = if arm.dir > 0 { (s - 0.3, s + c) } else { (s - c, s + 0.3) };
                        let whole = Piece::plain(road.pts.clone(), road.s.clone());
                        for q in whole.without(&[(f64::MIN, lo), (hi, f64::MAX)]) {
                            // From the node's place out to the road's own.
                            let t: Vec<f64> = q.s.iter().map(|&v| ((v - s).abs() / c.max(1e-6)).clamp(0.0, 1.0)).collect();
                            let edge = |near: f64, far: f64| -> Vec<[f32; 2]> {
                                let (a, b) = (q.line(near, road.shift), q.line(far, road.shift));
                                a.iter().zip(&b).zip(&t).map(|((p, r), &t)| f32p(add(mul(*p, 1.0 - t), mul(*r, t)))).collect()
                            };
                            let (e0, e1) = (edge(n0, x0), edge(n1, x1));
                            let along: Vec<f32> = vec![0.0; e0.len()];
                            meshes.at(level, pass).strip(&e0, &e1, &along, colour(kind), [0.0; 2], false);
                        }
                    }
                }
            }
        };
        let mut paired: FxHashSet<ArmRef> = FxHashSet::default();
        for &n in nodes {
            let thr = through_of(n);
            // The road going through: its bus and bike lanes on across,
            // where it has the same on the other side.
            let pair: Vec<ArmRef> = arms.iter().copied().filter(|a| roads[a.r].nodes[a.k] == n && thr.contains(&roads[a.r].way)).collect();
            if let [a, b] = pair[..] {
                go_on(&mut meshes, a, b);
                let (ca, cb) = (cuts[&a], cuts[&b]);
                let same = a.dir == -b.dir;
                // A roundabout's ring: its lane lines on round it, curving
                // from one end to the other.
                let ring = |r: usize| mapache_mod_lanes::is_ring(ds, roads[r].way);
                if let (true, Some((sa, ea)), Some((sb, eb))) = (ring(a.r) && ring(b.r), &layouts[a.r], &layouts[b.r])
                    && sa.len() == sb.len()
                {
                    let (la, _) = arm_line(a);
                    let (lb, _) = arm_line(b);
                    // Into the junction at each end.
                    let ua = mul(junction::along(la, ca).1, -1.0);
                    let ub = mul(junction::along(lb, cb).1, -1.0);
                    for i in 1..sa.len() {
                        let one_way = matches!((&sa[i - 1], &sa[i]), (Strip::Lane(d0, _), Strip::Lane(d1, _)) if d0 == d1);
                        if !one_way {
                            continue;
                        }
                        let j = if same { i } else { sb.len() - i };
                        let (pa, pb) = (end_at(a, ca, ea[i]), end_at(b, cb, eb[j]));
                        across(meshes.at(level, MARK), pa, ua, pb, ub, LINE_M, rgba(Color32::from_gray(235), fade), DASH_M);
                    }
                }
                paired.insert(a);
                paired.insert(b);
            }
            // A side road's lanes going on as another straight across (a
            // street crossing a dual carriageway goes on as the short
            // road between): on across the same way.
            let dir_of = |a: ArmRef| {
                let (l, _) = arm_line(a);
                junction::along(l, junction::length(l).min(5.0)).1
            };
            let side: Vec<ArmRef> = arms.iter().copied().filter(|a| roads[a.r].nodes[a.k] == n && !pair.contains(a) && !kinds(a.r).is_empty()).collect();
            for &a in &side {
                if paired.contains(&a) {
                    continue;
                }
                let best = side.iter().copied().filter(|b| *b != a && !paired.contains(b)).map(|b| (b, dot(dir_of(a), dir_of(b)))).filter(|x| x.1 < -0.7).min_by(|x, y| x.1.total_cmp(&y.1));
                if let Some((b, _)) = best {
                    go_on(&mut meshes, a, b);
                    paired.insert(a);
                    paired.insert(b);
                }
            }
            through_at.insert(n, thr);
        }
        // A side road's bike lanes across the junction, to its far side:
        // only coming at the roads there nearly square (more than 60° from
        // each), not a long slant across them, and only to a bike lane or
        // track the road going through has over there.
        let dirs: Vec<P> = paired.iter().map(|&p| junction::along(arm_line(p).0, cuts[&p]).1).collect();
        for &a in arms.iter().filter(|a| !paired.contains(a) && !paired.is_empty()) {
            let c = cuts[&a];
            let (line, _) = arm_line(a);
            let (_, d_out) = junction::along(line, c);
            let into = mul(d_out, -1.0);
            if dirs.iter().any(|d| dot(*d, into).abs() > 0.5) {
                continue;
            }
            // Only to a bike lane or track there to join: the road going
            // through has one on the far side (one on the near side, or
            // none, and it ends at the road's edge, as at any T).
            let node = roads[a.r].pts[a.k];
            let far_bikes = paired.iter().any(|&p| {
                kinds(p.r).into_iter().filter(|x| x.2 == 1).any(|(x0, x1, ..)| dot(sub(end_at(p, cuts[&p], (x0 + x1) / 2.0), node), into) > 0.5)
            });
            if !far_bikes {
                continue;
            }
            for (x0, x1, kind, _) in kinds(a.r).into_iter().filter(|x| x.2 == 1) {
                let (p0, p1) = (end_at(a, c, x0), end_at(a, c, x1));
                let mid = mul(add(p0, p1), 0.5);
                // The farthest the outline is along `into` from `mid`.
                let o = &shape.outline;
                let mut far: f64 = 0.0;
                for i in 0..o.len() {
                    let (q0, q1) = (o[i], o[(i + 1) % o.len()]);
                    let e = sub(q1, q0);
                    let den = into[0] * e[1] - into[1] * e[0];
                    if den.abs() < 1e-9 {
                        continue;
                    }
                    let w = sub(q0, mid);
                    let (t, u) = ((w[0] * e[1] - w[1] * e[0]) / den, (w[0] * into[1] - w[1] * into[0]) / den);
                    if t > 0.0 && (0.0..=1.0).contains(&u) {
                        far = far.max(t);
                    }
                }
                if far > 0.5 {
                    meshes.at(level, COLOUR).strip(&[f32p(p0), f32p(add(p0, mul(into, far)))], &[f32p(p1), f32p(add(p1, mul(into, far)))], &[0.0, 0.0], colour(kind), [0.0; 2], false);
                }
            }
        }
        // Guide lines: between lanes side by side going the same way
        // across (turning together, or ahead over a big junction), from
        // each lane's connections or else its arrows.
        let guide = rgba(Color32::from_gray(235), fade * 0.9);
        for (a, ca, b, cb, pairs) in movements(ds, &roads, &layouts, &arms, &cuts, &|a| arm_line(a).0.to_vec()) {
            let ua = mul(junction::along(arm_line(a).0, ca).1, -1.0);
            let ub = mul(junction::along(arm_line(b).0, cb).1, -1.0);
            for (xa, xb, which) in pairs {
                // Connections (data, not paint): thin, short dashes.
                let (w, dash) = match which {
                    Across::Guide => (LINE_M, [1.0, 1.5]),
                    Across::Connection => (0.06, [0.4, 0.4]),
                    Across::ByChanging => (0.06, [0.15, 0.45]),
                };
                across(meshes.at(level, MARK), end_at(a, ca, xa), ua, end_at(b, cb, xb), ub, w, guide, dash);
            }
        }
    }

    // Each road drawn with its lanes, between its cuts.
    for (r, road) in roads.iter().enumerate() {
        let Some((l, default_m, fade)) = road.lanes else { continue };
        if input.own.as_ref().is_some_and(|(roads, _)| !roads.contains(&road.way)) {
            continue;
        }
        if road.pts.len() < 2 {
            continue;
        }
        let total = *road.s.last().unwrap();
        let gaps = &gaps_of[r];
        // At an end where it goes on as another road: mitred to it, and
        // narrowing to it.
        let ends = [0usize, road.nodes.len() - 1];
        let joint = |i: usize| -> Option<(ArmRef, ArmRef)> {
            let n = road.nodes[ends[i]];
            if junctions.contains(&n) {
                return None;
            }
            let mine = *at.get(&n)?.iter().find(|a| a.r == r && a.k == ends[i])?;
            Some((mine, goes_on(n, mine)?))
        };
        let dirs: [Option<P>; 2] = [0, 1].map(|i| {
            let (mine, other) = joint(i)?;
            let o = &roads[other.r];
            let beyond = o.pts[(other.k as isize + other.dir as isize) as usize];
            let c = road.pts[mine.k];
            let away = unit(sub(beyond, c));
            let me = if i == 0 { unit(sub(road.pts[1], c)) } else { unit(sub(c, road.pts[road.pts.len() - 2])) };
            let d = if i == 0 { sub(me, away) } else { add(me, away) };
            (norm(d) > 1e-6).then(|| unit(d))
        });
        let Some((strips, edges)) = &layouts[r] else { continue };
        let half = *edges.last().unwrap();
        // Where it goes on as another road with other lanes: never
        // narrowed; the narrower one widens to cover the lanes it lacks
        // (on the side they are, as placement draws them), the wider one
        // goes on as tagged to a straight cut. A branch drawing away from
        // its trunk tapers as before.
        let tapers: [Option<Taper>; 2] = [0, 1].map(|i| {
            if let Some(t) = forks.get(&(r, i)) {
                return Some(*t);
            }
            let (mine, other) = joint(i)?;
            let o = &roads[other.r];
            o.lanes?;
            // Only a narrower road widens: as wide as the other, nothing
            // is missing (placements that differ show as the jump they are).
            if half + 0.05 >= o.half {
                return None;
            }
            // Their edges in this road's terms: the same way round when one
            // ends where the other starts.
            let same = other.dir == -mine.dir && (other.k == 0) == (i == 1);
            let sp = if same { o.shift } else { -o.shift };
            let (grow_left, grow_right) = (((road.shift - half) - (sp - o.half)).max(0.0), ((sp + o.half) - (road.shift + half)).max(0.0));
            let d = grow_left.max(grow_right);
            if d <= 0.05 {
                return None;
            }
            // From its lanes' outer edges: its bike lanes and parking move
            // out whole, the new width opens in its outer lanes.
            let lanes_at = strips.iter().enumerate().filter(|(_, s)| matches!(s, Strip::Lane(..))).map(|(i, _)| (edges[i], edges[i + 1])).fold(None, |acc: Option<(f64, f64)>, (a, b)| Some(acc.map_or((a, b), |(x, _)| (x, b))));
            let (a, b) = lanes_at.unwrap_or((-half, half));
            // Mitred at an angle: whole over the mitre's reach (its widest
            // line's), then a straight slant, not an eased curve.
            let along = if i == 0 { unit(sub(road.pts[1], road.pts[0])) } else { unit(sub(road.pts[road.pts.len() - 1], road.pts[road.pts.len() - 2])) };
            // A line x right of the way meets the mitre x * reach along the
            // road from the node (behind it: nothing to wait for).
            let reach = dirs[i].map_or(0.0, |m| {
                let q = dot(right_of(m), along) / dot(m, along).abs().max(0.3);
                if i == 0 { q } else { -q }
            });
            let widest = road.shift.abs() + half + grow_left.max(grow_right);
            let hold = (widest * reach.abs()).min(total / 4.0);
            Some(Taper { len: (d * 10.0).clamp(10.0, 30.0).min(total / 2.0), left: 0.0, right: 0.0, pl: a, pr: b, shift: 0.0, linear: true, grow_left, grow_right, reach, mid: road.shift, hold })
        });
        let whole = Piece {
            pts: road.pts.clone(),
            s: road.s.clone(),
            cut_start: false,
            cut_end: false,
            start_dir: dirs[0],
            end_dir: dirs[1],
            total,
            tapers,
            push: pushes.get(&r).map(|v| std::sync::Arc::new(v.clone())),
        };
        // Cut ends: a piece's end on a gap is a cut.
        let pieces: Vec<Piece> = whole
            .without(gaps)
            .into_iter()
            .map(|mut p| {
                let (a, b) = (p.s[0], *p.s.last().unwrap());
                p.cut_start = gaps.iter().any(|g| (g.1 - a).abs() < 1e-6);
                p.cut_end = gaps.iter().any(|g| (g.0 - b).abs() < 1e-6);
                // A cut end is square, not mitred to the way going on.
                if p.cut_start {
                    p.start_dir = None;
                }
                if p.cut_end {
                    p.end_dir = None;
                }
                p.densified(1.0)
            })
            .collect();
        if pieces.is_empty() {
            continue;
        }
        draw_road(&mut meshes, &mut icons, input, road, l, *default_m as f64 * k, *fade, &pieces, strips, edges, &through_at, k);
    }
    Built { mesh: meshes.join(), icons }
}

/// A stop line across a road at `s` along it, from `x0` to `x1` (metres
/// right of its middle), as wide as a lane line; dashed where traffic
/// gives way.
#[allow(clippy::too_many_arguments)]
fn stop_line(mesh: &mut LaneMesh, p: &Piece, s: f64, x0: f64, x1: f64, sh: f64, lw: f64, white: [u8; 4], gives_way: bool) {
    let seg = p.without(&[(f64::MIN, s - lw * 1.1), (s + lw * 1.1, f64::MAX)]);
    for q in seg {
        // Across the lanes: a short strip along the road, as wide as the
        // line, from x0 to x1.
        let a: Vec<[f32; 2]> = q.line(x0, sh).into_iter().map(f32p).collect();
        let bb: Vec<[f32; 2]> = q.line(x1, sh).into_iter().map(f32p).collect();
        if a.len() < 2 {
            continue;
        }
        // Turned: the strip's "along" runs across the road, so dashes for
        // giving way come out across it.
        let (a0, a1) = (a[0], *a.last().unwrap());
        let (b0, b1) = (bb[0], *bb.last().unwrap());
        let mid0 = [(a0[0] + a1[0]) / 2.0, (a0[1] + a1[1]) / 2.0];
        let mid1 = [(b0[0] + b1[0]) / 2.0, (b0[1] + b1[1]) / 2.0];
        let w = ((a1[0] - a0[0]).powi(2) + (a1[1] - a0[1]).powi(2)).sqrt() / 2.0;
        let t = [(a1[0] - a0[0]) / (2.0 * w).max(1e-6), (a1[1] - a0[1]) / (2.0 * w).max(1e-6)];
        let lft = [mid0[0] - t[0] * w, mid0[1] - t[1] * w];
        let rgt = [mid0[0] + t[0] * w, mid0[1] + t[1] * w];
        let lft1 = [mid1[0] - t[0] * w, mid1[1] - t[1] * w];
        let rgt1 = [mid1[0] + t[0] * w, mid1[1] + t[1] * w];
        let across = ((mid1[0] - mid0[0]).powi(2) + (mid1[1] - mid0[1]).powi(2)).sqrt();
        let dash = if gives_way { [0.6f32, 0.4] } else { [0.0, 0.0] };
        mesh.strip(&[lft, lft1], &[rgt, rgt1], &[0.0, across], white, dash, true);
    }
}

/// How many arms of roads for cars meet at node `n`, with lanes tagged or
/// not (paths and footways aren't): one for a way ending there, two for
/// one going through. Three or more: a junction, a signal there is the
/// junction's, not along the road (a way split there makes two).
fn road_arms(ds: &DataSet, n: NodeIdx) -> usize {
    ds.parent_ways(n)
        .into_iter()
        .filter(|&w| mapache_core::highway::is_car_road(ds, w))
        .map(|w| {
            let nodes = &ds.way(w).nodes;
            let closed = nodes.len() > 2 && nodes.first() == nodes.last();
            let ends_here = !closed && (nodes.first() == Some(&n) || nodes.last() == Some(&n));
            if ends_here { 1 } else { 2 }
        })
        .sum()
}

/// Which way the traffic a signal, stop or give way on a road is for goes
/// (1 along the way, -1 against it): as its direction says (`forward`,
/// `backward`, `both`; a bearing is where the sign faces, so the traffic
/// coming at it, within 60° of the way at `bearing`); else a one-way
/// road's way (`oneway`); else, on a two-way road, the way to a junction
/// near on one side only (`toward`). Nothing when it can't be told.
fn stop_ways(said: Option<&str>, bearing: Option<f64>, oneway: i8, toward: Option<i8>) -> Vec<i8> {
    let Some(v) = said.map(str::trim).filter(|v| !v.is_empty()) else {
        return if oneway != 0 { vec![oneway] } else { toward.into_iter().collect() };
    };
    let apart = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    let mut out = Vec::new();
    for part in v.split(';').map(|x| x.trim().to_ascii_lowercase()) {
        let ways: &[i8] = match part.as_str() {
            "forward" => &[1],
            "backward" => &[-1],
            "both" | "all" => &[1, -1],
            _ => match (mapache_core::facing::bearing(&part), bearing) {
                // It faces `f`: the traffic it is for comes the other way.
                (Some(f), Some(w)) if apart(f + 180.0, w) <= 60.0 => &[1],
                (Some(f), Some(w)) if apart(f, w) <= 60.0 => &[-1],
                _ => &[],
            },
        };
        for &w in ways {
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_road(meshes: &mut Meshes, icons: &mut Vec<Icon>, input: &Input, road: &Road, l: &Lanes, lane_m: f64, fade: f32, pieces: &[Piece], strips: &[Strip], edges: &[f64], through_at: &FxHashMap<NodeIdx, Vec<WayIdx>>, k: f64) {
    let ds = input.ds;
    let level = road.level;
    let sh = road.shift;
    let half = edges.last().copied().unwrap_or(0.0);
    let known = l.tagged;
    let white = rgba(Color32::from_gray(235), fade);
    let yellow = rgba(Color32::from_rgb(0xf0, 0xc8, 0x30), fade);
    let lw = LINE_M;
    let lane = |s: Strip| match s {
        Strip::Lane(d, i) if d != "both_ways" => l.dir(d).get(i),
        _ => None,
    };

    // Zebras along it: where (metres along the way), how painted, the
    // crossing's way across it.
    let mut zebras: Vec<(f64, crate::map::CrossingPaint, Option<P>)> = Vec::new();
    if input.zebras {
        for (kk, &n) in road.nodes.iter().enumerate() {
            if let Some(lines) = crate::map::marked_crossing(ds, n) {
                let dir = mapache_mod_lanes::tools::crossings_at(ds, n, Some(road.way)).into_iter().find_map(|c| {
                    let cn = &ds.way(c).nodes;
                    let i = cn.iter().position(|&x| x == n)?;
                    let (a, b) = (cn[i.saturating_sub(1)], cn[(i + 1).min(cn.len() - 1)]);
                    let (pa, pb) = (ds.coord(a).project(), ds.coord(b).project());
                    let d = [pb.x - pa.x, pb.y - pa.y];
                    (norm(d) > 1e-9).then(|| unit(d))
                });
                zebras.push((road.s[kk], lines, dir));
            }
        }
    }
    let zebra_m = lanes_ui::ZEBRA_M as f64;
    // A zebra's reach along the road either way (its band's slant).
    let reach = |z: &(f64, crate::map::CrossingPaint, Option<P>), t: P| -> f64 {
        let right = right_of(t);
        let mut c = z.2.filter(|d| dot(*d, right).abs() >= 0.35).unwrap_or(right);
        if dot(c, right) < 0.0 {
            c = mul(c, -1.0);
        }
        let kk = dot(c, right);
        zebra_m / kk / 2.0 + half * (dot(c, t) / kk).abs()
    };
    // How far back from a cut end the stop line stands (past a zebra near
    // it).
    let back = |p: &Piece, at_end: bool| -> f64 {
        let e = if at_end { *p.s.last().unwrap() } else { p.s[0] };
        let mut b = 2.0 * lw;
        for z in &zebras {
            let d = if at_end { e - z.0 } else { z.0 - e };
            if (-2.0..lanes_ui::ZEBRA_NEAR_M as f64).contains(&d) {
                let (_, t) = p.at_dir(z.0);
                b = b.max(d + reach(z, t) + STOP_BACK_M);
            }
        }
        b
    };
    let zebra_gaps = |p: &Piece| -> Vec<(f64, f64)> {
        zebras
            .iter()
            .map(|z| {
                let (_, t) = p.at_dir(z.0);
                let r = reach(z, t) + 0.5;
                (z.0 - r, z.0 + r)
            })
            .collect()
    };

    // Signals, stops and give ways along the road, not at a junction: where
    // (metres along the way), the way the traffic they are for goes (1
    // along the way, -1 against it) and whether it gives way.
    let mut signs: Vec<(f64, i8, bool)> = Vec::new();
    if known && input.look.sign_lines {
        let junctions: Vec<f64> = road.nodes.iter().enumerate().filter(|(_, n)| through_at.contains_key(n)).map(|(i, _)| road.s[i]).collect();
        for (kk, &n) in road.nodes.iter().enumerate() {
            let node = Prim::Node(n);
            let Some(hw @ ("traffic_signals" | "stop" | "give_way")) = ds.tag(node, "highway") else { continue };
            if through_at.contains_key(&n) || road_arms(ds, n) >= 3 {
                continue;
            }
            let at = road.s[kk];
            let near = |ahead: bool| junctions.iter().any(|&j| (0.5 * k..=SIGN_JUNCTION_M * k).contains(&(if ahead { j - at } else { at - j })));
            let toward = match (near(true), near(false)) {
                (true, false) => Some(1),
                (false, true) => Some(-1),
                _ => None,
            };
            let (a, b) = (road.pts[kk.saturating_sub(1)], road.pts[(kk + 1).min(road.pts.len() - 1)]);
            let bearing = (norm(sub(b, a)) > 1e-9).then(|| (b[0] - a[0]).atan2(b[1] - a[1]).to_degrees().rem_euclid(360.0));
            let said = if hw == "traffic_signals" { ds.tag(node, "traffic_signals:direction").or(ds.tag(node, "direction")) } else { ds.tag(node, "direction") };
            for way in stop_ways(said, bearing, l.oneway, toward) {
                signs.push((at, way, hw == "give_way"));
            }
        }
    }

    for p in pieces {
        // A bridge's shadow on what is under it, not at its ends.
        if level > 0 {
            let end_m = 2.5;
            let sub_pieces = p.without(&[(f64::MIN, end_m), (p.total - end_m, f64::MAX)]);
            for q in sub_pieces {
                for (shift, alpha) in [(1.2, 50u8), (0.7, 70)] {
                    let moved = Piece { pts: q.pts.iter().map(|&v| add(v, [0.6 * shift, -0.8 * shift])).collect(), s: q.s.clone(), cut_start: false, cut_end: false, start_dir: q.start_dir, end_dir: q.end_dir, total: q.total, tapers: q.tapers, push: q.push.clone() };
                    strip(meshes.at(level, SHADOW), &moved, -half, half, sh, rgba(Color32::from_black_alpha(alpha), fade), [0.0; 2], false);
                }
            }
        }
        if known {
            strip(meshes.at(level, ASPHALT), p, -half, half, sh, rgba(lanes_ui::ASPHALT, fade), [0.0; 2], false);
            strip(meshes.at(level, INNER), p, -half + EDGE_M, half - EDGE_M, sh, rgba(lanes_ui::ASPHALT, fade), [0.0; 2], false);
        }
        // The road's edges (where a kerb-side strip doesn't hide them).
        for (side, x0, x1) in [(0usize, -half, -half + EDGE_M), (1, half - EDGE_M, half)] {
            let (a, b) = if side == 0 { (None, strips.first().copied()) } else { (strips.last().copied(), None) };
            if matches!(lanes_ui::mark(a, b), Mark::None) || (!known && !matches!(b.or(a), Some(Strip::Bike(..) | Strip::Park(..)))) {
                continue;
            }
            edge(meshes.at(level, EDGE), p, x0, x1, sh, white);
        }
        // Coloured strips: parking (stopped short of zebras), bike lanes,
        // bus lanes.
        for (i, s) in strips.iter().enumerate() {
            let (x0, x1) = (edges[i].max(-half + EDGE_M), edges[i + 1].min(half - EDGE_M));
            match *s {
                Strip::Park(side, place, how) => {
                    let ground = if place == 3 { Color32::from_rgb(78, 76, 72) } else { Color32::from_rgb(58, 60, 65) };
                    let (step, slant) = match how {
                        2 => (2.6, 0.0),
                        1 => (3.2, 0.6),
                        _ => (6.0, 0.0),
                    };
                    for q in p.without(&zebra_gaps(p)) {
                        strip(meshes.at(level, COLOUR), &q, x0, x1, sh, rgba(ground, fade), [0.0; 2], false);
                        // Its stalls.
                        let mut a = q.s[0] + step;
                        let end = *q.s.last().unwrap();
                        while a < end - 0.5 {
                            let (at, t) = q.at_dir(a);
                            let right = right_of(t);
                            let pa = add(at, mul(right, q.warp(a, x0) + sh));
                            let pb = add(add(at, mul(right, q.warp(a, x1) + sh)), mul(t, slant * (x1 - x0)));
                            let seg = Piece::plain(vec![pa, pb], vec![0.0, norm(sub(pb, pa))]);
                            strip(meshes.at(level, MARK), &seg, -0.06, 0.06, 0.0, rgba(Color32::from_gray(235), fade * 0.7), [0.0; 2], true);
                            a += step;
                        }
                    }
                    // Its restriction by the kerb.
                    let x = if side == 0 { -half + lw * 3.0 } else { half - lw * 3.0 };
                    match l.parking[side].restriction.as_deref() {
                        Some("no_stopping") => {
                            for q in p.without(&zebra_gaps(p)) {
                                line(meshes.at(level, MARK), &q, x, sh, lw * 1.4, yellow, [0.0; 2]);
                            }
                        }
                        Some("no_parking" | "no_standing") => {
                            for q in p.without(&zebra_gaps(p)) {
                                line(meshes.at(level, MARK), &q, x, sh, lw * 1.4, yellow, [1.5, 1.0]);
                            }
                        }
                        Some(rule @ ("loading_only" | "charging_only")) if norm(sub(*p.pts.last().unwrap(), p.pts[0])) > 6.0 => {
                            let (at, t) = p.at_dir((p.s[0] + p.s.last().unwrap()) / 2.0);
                            icons.push(Icon { at: add(at, mul(right_of(t), (x0 + x1) / 2.0 + sh)), up: t, what: if rule == "loading_only" { "truck" } else { "plug-zap" }, size: (x1 - x0).min(lane_m) * 0.8, max_pt: 26.0, color: Color32::from_gray(235).gamma_multiply(fade) });
                        }
                        _ => {}
                    }
                }
                Strip::Bike(side, track) => {
                    let kerb = if track { BIKE_KERB_M } else { 0.0 };
                    strip(meshes.at(level, COLOUR), p, x0 + kerb, x1 - kerb, sh, rgba(on_asphalt(input.look.bike, 0.85), fade), [0.0; 2], false);
                    // A track: its kerb on the lanes' side, white.
                    if track {
                        let x = if side == 0 { x1 - kerb / 2.0 } else { x0 + kerb / 2.0 };
                        edge(meshes.at(level, MARK), p, x - LINE_M / 2.0, x + LINE_M / 2.0, sh, white);
                    }
                }
                _ if lane(*s).is_some_and(|x| x.is_bus()) => strip(meshes.at(level, COLOUR), p, x0, x1, sh, rgba(on_asphalt(input.look.bus, 0.75), fade), [0.0; 2], false),
                _ => {}
            }
        }
        // The lines between strips: lane lines stop at the stop line (and
        // the zebra before it) where a junction cuts the road short; those
        // beside parking where parking does.
        for kk in 1..strips.len() {
            let (a, b) = (strips[kk - 1], strips[kk]);
            if !known && !matches!(a, Strip::Bike(..) | Strip::Park(..)) && !matches!(b, Strip::Bike(..) | Strip::Park(..)) {
                continue;
            }
            let kind = lanes_ui::mark(Some(a), Some(b));
            let x = edges[kk];
            let mut gaps: Vec<(f64, f64)> = Vec::new();
            if p.cut_end {
                let e = *p.s.last().unwrap();
                gaps.push((e - back(p, true) - lw, f64::MAX));
            }
            if p.cut_start {
                gaps.push((f64::MIN, p.s[0] + back(p, false) + lw));
            }
            if matches!(a, Strip::Park(..)) || matches!(b, Strip::Park(..)) {
                gaps.extend(zebra_gaps(p));
            }
            let qs = p.without(&gaps);
            let shifts: Vec<(f64, bool)> = match kind {
                Mark::Dashed => lanes_ui::change_lines(Some(a), Some(b), |d, i| l.dir(d).get(i).map(|x| x.change.as_str())).into_iter().map(|(x, d)| (x as f64 * lw * 1.3, d)).collect(),
                Mark::Yellow => lanes_ui::divider_lines(l.divider.as_deref(), l.both_ways > 0).into_iter().map(|(x, d)| (x as f64 * lw * 1.3, d)).collect(),
                Mark::White => vec![(0.0, false)],
                Mark::None => vec![],
            };
            for q in &qs {
                for &(dx, dashed) in &shifts {
                    let dash = if dashed { DASH_M } else { [0.0, 0.0] };
                    match kind {
                        Mark::Yellow => line(meshes.at(level, MARK), q, x + dx, sh, lw * 1.3, yellow, dash),
                        Mark::Dashed if dashed => line(meshes.at(level, MARK), q, x + dx, sh, lw, white, dash),
                        _ => line(meshes.at(level, MARK), q, x + dx, sh, lw, white, [0.0; 2]),
                    }
                }
            }
        }
        // Stop lines where lanes come into a junction (dashed where they
        // give way): not on the road going through.
        if known {
            let span = |dir: &str| {
                let way = if dir == "forward" { 1 } else { -1 };
                let xs: Vec<(f64, f64)> = strips
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| match s {
                        Strip::Lane(d, _) => *d == dir,
                        Strip::Bike(side, _) => {
                            let ridden = l.cycle_oneway[*side].unwrap_or_else(|| lanes_ui::usual_cycle_dir(l.oneway, l.left_hand, *side));
                            ridden == way || ridden == 0
                        }
                        Strip::Park(..) => false,
                    })
                    .map(|(kk, _)| (edges[kk], edges[kk + 1]))
                    .collect();
                (!xs.is_empty()).then(|| (xs.iter().map(|x| x.0).fold(f64::MAX, f64::min), xs.iter().map(|x| x.1).fold(f64::MIN, f64::max)))
            };
            // (None on a short stretch cut at both ends: a link between two
            // junctions of one big crossing.)
            let link = p.cut_start && p.cut_end && p.len() < 20.0;
            for (at_end, dir) in [(true, "forward"), (false, "backward")] {
                if link || (at_end && !p.cut_end) || (!at_end && !p.cut_start) {
                    continue;
                }
                let e = if at_end { *p.s.last().unwrap() } else { p.s[0] };
                // A signal or sign along the road for this way, near the
                // junction: its line stands for this one.
                let way = if at_end { 1 } else { -1 };
                if signs.iter().any(|&(at, w, _)| w == way && (if at_end { e - at } else { at - e }) >= 0.0 && (if at_end { e - at } else { at - e }) <= SIGN_NEAR_M * k) {
                    continue;
                }
                // The junction there: the node nearest the cut.
                let node = road.nodes.iter().enumerate().filter(|(_, n)| through_at.contains_key(n)).min_by(|a, b| (road.s[a.0] - e).abs().total_cmp(&(road.s[b.0] - e).abs())).map(|(_, &n)| n);
                if node.is_some_and(|n| through_at[&n].contains(&road.way)) {
                    continue;
                }
                let Some((x0, x1)) = span(dir) else { continue };
                let b = back(p, at_end);
                let s = if at_end { e - b } else { e + b };
                let gives_way = node.is_some_and(|n| {
                    let round = through_at[&n].iter().any(|&m| mapache_mod_lanes::is_ring(ds, m));
                    let sign = ds.tag(Prim::Node(n), "highway");
                    (round || sign == Some("give_way")) && sign != Some("stop")
                });
                stop_line(meshes.at(level, TOP), p, s, x0, x1, sh, lw, white, gives_way);
            }
            // At a signal, a stop or a give way along the road (issue #21),
            // across the lanes of the way it is for: before a zebra just
            // after it.
            for &(at, way, gives_way) in &signs {
                if at < p.s[0] || at > *p.s.last().unwrap() {
                    continue;
                }
                let Some((x0, x1)) = span(if way > 0 { "forward" } else { "backward" }) else { continue };
                let mut s = at;
                for z in &zebras {
                    let d = (z.0 - at) * way as f64;
                    if (-2.0..lanes_ui::ZEBRA_NEAR_M as f64).contains(&d) {
                        let (_, t) = p.at_dir(z.0);
                        let before = z.0 - (reach(z, t) + STOP_BACK_M) * way as f64;
                        s = if way > 0 { s.min(before) } else { s.max(before) };
                    }
                }
                stop_line(meshes.at(level, TOP), p, s, x0, x1, sh, lw, white, gives_way);
            }
        }
        // The lane picked in the panel, outlined.
        if let Some((w, d, i)) = &input.picked
            && *w == road.way
            && let Some(kk) = strips.iter().position(|s| matches!(*s, Strip::Lane(sd, si) if sd == d && si == *i))
        {
            let c = rgba(Color32::from_rgb(0xff, 0xd0, 0x40), 1.0);
            for x in [edges[kk] + lw, edges[kk + 1] - lw] {
                line(meshes.at(level, TOP), p, x, sh, lw * 1.5, c, [0.0; 2]);
            }
        }
    }

    // Zebras, over everything: a band following the crossing across the
    // whole road (in a junction's mouth too).
    let whole = Piece::plain(road.pts.clone(), road.s.clone());
    let paint = rgba(Color32::from_gray(235), fade * 0.9);
    for z in &zebras {
        let (at, t) = whole.at_dir(z.0);
        let right = right_of(t);
        let mut c = z.2.filter(|d| dot(*d, right).abs() >= 0.35).unwrap_or(right);
        if dot(c, right) < 0.0 {
            c = mul(c, -1.0);
        }
        let kk = dot(c, right);
        let on = |x: f64| add(add(at, mul(right, x + sh)), mul(t, x * dot(c, t) / kk));
        let lz = zebra_m / kk / 2.0;
        use crate::map::CrossingPaint as Cp;
        // The two lines bounding it, across the road: solid, dashed
        // (dash, gap in metres) or dotted.
        let rails = |meshes: &mut Meshes, dash: Option<(f64, f64)>, w: f64| {
            let side = mul([-c[1], c[0]], zebra_m / 2.0);
            for sgn in [-1.0, 1.0] {
                let (p0, p1) = (add(on(-half), mul(side, sgn)), add(on(half), mul(side, sgn)));
                let len = norm(sub(p1, p0));
                let u = mul(sub(p1, p0), 1.0 / len.max(1e-9));
                let runs: Vec<(f64, f64)> = match dash {
                    None => vec![(0.0, len)],
                    Some((d, g)) => (0..).map(|k| k as f64 * (d + g)).take_while(|&a| a < len).map(|a| (a, (a + d).min(len))).collect(),
                };
                for (a, b) in runs {
                    let (q0, q1) = (add(p0, mul(u, a)), add(p0, mul(u, b)));
                    let seg = Piece::plain(vec![q0, q1], vec![0.0, b - a]);
                    strip(meshes.at(level, TOP), &seg, -w / 2.0, w / 2.0, 0.0, paint, [0.0; 2], true);
                }
            }
        };
        // The whole band, filled.
        let band = |meshes: &mut Meshes, colour: [u8; 4]| {
            let (p0, p1) = (on(-half), on(half));
            let quad = [f32p(sub(p0, mul(t, lz))), f32p(add(p0, mul(t, lz))), f32p(add(p1, mul(t, lz))), f32p(sub(p1, mul(t, lz)))];
            meshes.at(level, TOP).fan(&quad, colour);
        };
        // Stripes along the road, `inset` short of the band's edges.
        let stripes = |meshes: &mut Meshes, inset: f64| {
            let l = lz - inset / kk;
            let mut x = -half + 0.25;
            while x + 0.5 <= half {
                let (p0, p1) = (on(x), on(x + 0.5));
                let quad = [f32p(sub(p0, mul(t, l))), f32p(add(p0, mul(t, l))), f32p(add(p1, mul(t, l))), f32p(sub(p1, mul(t, l)))];
                meshes.at(level, TOP).fan(&quad, paint);
                x += 1.0;
            }
        };
        match z.1 {
            Cp::Zebra => stripes(meshes, 0.0),
            Cp::Ladder => {
                rails(meshes, None, 0.3);
                stripes(meshes, 0.3);
            }
            Cp::Lines => rails(meshes, None, 0.3),
            Cp::Dashes => rails(meshes, Some((0.6, 0.5)), 0.3),
            Cp::Dots => rails(meshes, Some((0.3, 0.35)), 0.3),
            Cp::Surface => band(meshes, rgba(Color32::from_rgb(0xb8, 0x4a, 0x3a), fade * 0.85)),
            Cp::Other => band(meshes, rgba(Color32::from_gray(235), fade * 0.35)),
        }
    }

    // Where the road ends going on only as a path (a footway on from its
    // last node): its asphalt closed by a kerb across, so it shows that
    // cars don't go on. A barrier on that node: bollards (or a bar) there.
    let total = *road.s.last().unwrap();
    for p in pieces {
        let ends = [
            (!p.cut_start && p.start_dir.is_none() && p.s[0] <= 1e-6, 0usize, p.s[0], 1.0),
            (!p.cut_end && p.end_dir.is_none() && (total - p.s.last().unwrap()) <= 1e-6, road.nodes.len() - 1, *p.s.last().unwrap(), -1.0),
        ];
        for (dead, k, at_s, inward) in ends {
            if !dead {
                continue;
            }
            let n = road.nodes[k];
            let path_on = ds.ways_of(n).any(|c| c != road.way && ds.is_live(Prim::Way(c)) && matches!(ds.tag(Prim::Way(c), "highway"), Some("footway" | "path" | "pedestrian" | "steps" | "cycleway" | "bridleway")));
            let barrier = ds.tag(Prim::Node(n), "barrier");
            if !path_on && barrier.is_none() {
                continue;
            }
            let (at, t) = p.at_dir(at_s);
            let right = right_of(t);
            let across = |x: f64, back: f64| add(add(at, mul(right, x + sh)), mul(t, back * inward));
            let bar = |meshes: &mut Meshes, back: f64, w: f64, colour: [u8; 4], dash: Option<(f64, f64)>| {
                let (p0, p1) = (across(-half, back), across(half, back));
                let len = norm(sub(p1, p0));
                let u = mul(sub(p1, p0), 1.0 / len.max(1e-9));
                let runs: Vec<(f64, f64)> = match dash {
                    None => vec![(0.0, len)],
                    Some((d, g)) => (0..).map(|i| i as f64 * (d + g)).take_while(|&a| a < len).map(|a| (a, (a + d).min(len))).collect(),
                };
                for (a, b) in runs {
                    let (q0, q1) = (add(p0, mul(u, a)), add(p0, mul(u, b)));
                    let seg = Piece::plain(vec![q0, q1], vec![0.0, b - a]);
                    strip(meshes.at(level, TOP), &seg, -w / 2.0, w / 2.0, 0.0, colour, [0.0; 2], true);
                }
            };
            if path_on {
                bar(meshes, EDGE_M, 2.0 * EDGE_M, white, None);
            }
            match barrier {
                None => {}
                // Posts across the way, about a car's width short of
                // passing between them.
                Some("bollard" | "block" | "post" | "planter" | "jersey_barrier" | "kerb" | "rock") => {
                    let r = 0.2;
                    let gaps = ((2.0 * half - 0.8) / 1.3).floor().max(1.0);
                    let step = (2.0 * half - 0.8) / gaps;
                    let mut x = -half + 0.4;
                    while x <= half - 0.4 + 1e-6 {
                        let c = across(x, 0.45);
                        let ring: Vec<[f32; 2]> = (0..10).map(|i| {
                            let a = i as f64 * std::f64::consts::TAU / 10.0;
                            f32p(add(c, [r * a.cos(), r * a.sin()]))
                        }).collect();
                        meshes.at(level, TOP).fan(&ring, rgba(Color32::from_gray(225), fade));
                        x += step;
                    }
                }
                // A gate, a chain, a lift gate…: a bar across.
                Some(_) => bar(meshes, 0.45, 0.18, rgba(Color32::from_rgb(0xe0, 0x50, 0x40), fade), Some((0.5, 0.3))),
            }
        }
    }

    // Arrows a little before each lane's end (a turning lane's again
    // along it), BUS behind them; a bike
    // halfway along a bike lane, and the way it is ridden: painted.
    let longest = pieces.iter().max_by(|a, b| a.len().total_cmp(&b.len())).unwrap();
    let paint = rgba(Color32::from_gray(235), fade);
    let marks = meshes.at(level, MARK);
    for (i, s) in strips.iter().enumerate() {
        let centre = (edges[i] + edges[i + 1]) / 2.0;
        let w = edges[i + 1] - edges[i];
        if let Strip::Bike(side, _) = *s {
            let mid = (longest.s[0] + longest.s.last().unwrap()) / 2.0;
            let (at, d) = longest.at_dir(mid);
            let dir = l.cycle_oneway[side].unwrap_or_else(|| lanes_ui::usual_cycle_dir(l.oneway, l.left_hand, side));
            let travel = if dir < 0 { mul(d, -1.0) } else { d };
            let c = add(at, mul(right_of(d), longest.warp(mid, centre) + sh));
            let size = w * 0.95;
            if longest.len() < size * 4.0 {
                continue;
            }
            lanes_marks::bike(marks, &lanes_marks::Frame { at: c, up: travel }, size, paint);
            let f = lanes_marks::Frame { at: add(c, mul(travel, size * 1.6)), up: travel };
            if dir == 0 {
                lanes_marks::both_ways(marks, &f, size * 1.4, w, paint);
            } else {
                lanes_marks::turn_arrow(marks, &f, &["through"], size * 1.4, w, paint);
            }
            continue;
        }
        let Strip::Lane(dir, _) = *s else { continue };
        if !known {
            continue;
        }
        let backward = dir == "backward";
        let turns: Vec<&str> = lane(*s).map(|x| x.turns.iter().map(|t| t.as_str()).collect()).unwrap_or_default();
        // A lane that turns (the centre one too) shows how far it goes:
        // its arrow again about every 50 m back along each stretch, as
        // far as the stretch's start (issue #23). Others, one arrow.
        let turning = input.look.repeat_arrows && (dir == "both_ways" || turns.iter().any(|t| !matches!(*t, "" | "none" | "through")));
        let last = if backward { 0 } else { pieces.len() - 1 };
        for (pi, p) in pieces.iter().enumerate() {
            if pi != last && !turning {
                continue;
            }
            let cut_here = if backward { p.cut_start } else { p.cut_end };
            // About 5 m long, less on a short road.
            let len = (lane_m * 1.5).min(p.len() / 3.0);
            if len < lane_m * 0.5 {
                continue;
            }
            let stop_at = if cut_here { back(p, !backward) } else { 0.0 };
            let off = (stop_at + 1.5 + len / 2.0).max((len).min(p.len() / 3.0));
            let sa = if backward { p.s[0] + off } else { p.s.last().unwrap() - off };
            let travel_of = |d: P| if backward { mul(d, -1.0) } else { d };
            if pi == last && lane(*s).is_some_and(|x| x.is_bus()) {
                let tall = w * 0.65;
                let gap = len / 2.0 + 2.0 + tall / 2.0;
                let sb = if backward { sa + gap } else { sa - gap };
                if sb > p.s[0] && sb < *p.s.last().unwrap() {
                    let (bat, bd) = p.at_dir(sb);
                    let f = lanes_marks::Frame { at: add(bat, mul(right_of(bd), p.warp(sb, centre) + sh)), up: travel_of(bd) };
                    lanes_marks::word(marks, &f, "BUS", w * 0.6, tall, paint);
                }
            }
            let places = if turning {
                // Back to where the stretch starts, out of the junction
                // there; not on a zebra nor a stop line along the way.
                let cut_from = if backward { p.cut_end } else { p.cut_start };
                let from_off = if cut_from { back(p, backward) } else { 0.0 } + 1.5 + len / 2.0;
                let from = if backward { p.s.last().unwrap() - from_off } else { p.s[0] + from_off };
                let mut gaps: Vec<(f64, f64)> = zebra_gaps(p).into_iter().map(|(a, b)| (a - len / 2.0 - 1.5, b + len / 2.0 + 1.5)).collect();
                gaps.extend(signs.iter().map(|&(at, _, _)| (at - len / 2.0 - 2.0, at + len / 2.0 + 2.0)));
                // Behind the end one only (a short stretch has no room).
                if (from - sa) * (if backward { 1.0 } else { -1.0 }) > 0.0 { arrow_places(sa, from, f64::from(input.look.arrow_every.max(1)) * k, &gaps) } else { vec![sa] }
            } else {
                vec![sa]
            };
            for sa in places {
                let (at, d) = p.at_dir(sa);
                let f = lanes_marks::Frame { at: add(at, mul(right_of(d), p.warp(sa, centre) + sh)), up: travel_of(d) };
                match lane(*s) {
                    _ if dir == "both_ways" => lanes_marks::both_ways(marks, &f, len, w, paint),
                    Some(_) => lanes_marks::turn_arrow(marks, &f, &turns, len, w, paint),
                    None => {}
                }
            }
        }
    }
}

/// Where a turning lane's arrows go along a stretch (metres along the
/// way): `end`, the one before the stretch's end, then again evenly back
/// to `from` (its start), about `every` apart; one alone on a stretch
/// shorter than half that. Those in a gap (a zebra, a stop line) are left
/// out, never the one at the end.
fn arrow_places(end: f64, from: f64, every: f64, gaps: &[(f64, f64)]) -> Vec<f64> {
    let span = from - end;
    let n = (span.abs() / every).round() as usize;
    if n == 0 || span.abs() < every / 2.0 {
        return vec![end];
    }
    let step = span / n as f64;
    (0..=n).map(|i| end + step * i as f64).enumerate().filter(|&(i, s)| i == 0 || !gaps.iter().any(|&(a, b)| (a..=b).contains(&s))).map(|(_, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A T at 0°, 0°: a one-way street from the north (its bike lane on
    /// its right, the west) ends on a one-way road going east or west
    /// with a bike track on its right. Whether green paint covers a
    /// point in that road's lanes on the far (south) side, in line with
    /// the street's bike lane.
    fn bike_paint_across(main_eastward: bool) -> bool {
        use mapache_core::{LatLon, Meta};
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id: i64, lat: f64, lon: f64| ds.load_node(Meta { id, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(lat, lon));
        let (w, n, e, north) = (node(&mut ds, 1, 0.0, -0.001), node(&mut ds, 2, 0.0, 0.0), node(&mut ds, 3, 0.0, 0.001), node(&mut ds, 4, 0.0008, 0.0));
        let t = ds.make_tags([("highway", "secondary"), ("oneway", "yes"), ("lanes", "2"), ("cycleway:right", "track")]);
        let main = ds.load_way(Meta { id: 10, version: 1, ..Default::default() }, t, if main_eastward { vec![w, n, e] } else { vec![e, n, w] });
        let t = ds.make_tags([("highway", "residential"), ("oneway", "yes"), ("lanes", "1"), ("cycleway:right", "lane")]);
        let side = ds.load_way(Meta { id: 11, version: 1, ..Default::default() }, t, vec![north, n]);
        ds.finish_load();
        let road = |w: WayIdx| {
            let l = mapache_mod_lanes::tags::read(&ds, w);
            let m = mapache_mod_lanes::lane_width(&ds, w, l.total());
            RoadIn { way: w, lanes: Some((l, m, 1.0)) }
        };
        let memo = std::cell::RefCell::new(Memo::default());
        let built = build(&Input { ds: &ds, origin: ds.coord(n).project(), roads: vec![road(main), road(side)], picked: None, zebras: false, look: Look::default(), own: None, memo: &memo });
        // Metres here (at the equator, a projected metre is one): the
        // street's bike lane is 0.85-2.27 m west of its way (one lane and
        // it, round the way's middle); 1 m south, in the road's lanes.
        let at = [-1.55f32, -1.0];
        let inside = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            let side = |p: [f32; 2], q: [f32; 2]| (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0]);
            let (x, y, z) = (side(a, b), side(b, c), side(c, a));
            (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
        };
        let m = &built.mesh;
        m.groups.iter().filter(|g| g.1 == COLOUR).any(|&(_, _, start, count)| {
            m.idx[start as usize..(start + count) as usize].chunks(3).any(|t| inside(m.verts[t[0] as usize].p, m.verts[t[1] as usize].p, m.verts[t[2] as usize].p))
        })
    }

    #[test]
    fn a_side_roads_bike_lane_crosses_only_to_a_bike_lane() {
        // The road's track on the far side: the bike lane crosses to it.
        assert!(bike_paint_across(true));
        // On the near side (nothing for bikes across): it ends at the road.
        assert!(!bike_paint_across(false));
    }

    #[test]
    fn a_narrowing_moves_the_edge_line_whole() {
        // A side 3 m wide from the pivot at 0, halfway gone.
        let (edge, line_in) = (-3.0, -3.0 + EDGE_M);
        let (a, b) = (edge + squeeze(edge, 0.0, 3.0, 0.5), line_in + squeeze(line_in, 0.0, 3.0, 0.5));
        assert!((b - a - EDGE_M).abs() < 1e-9, "{a} {b}");
        assert!((a + 1.5).abs() < 1e-9);
        // Inside it, pressed in order; the line by the pivot stays whole.
        let xs: Vec<f64> = [-2.5, -2.0, -1.0, -EDGE_M, 0.0].iter().map(|&x| x + squeeze(x, 0.0, 3.0, 0.5)).collect();
        assert!(xs.windows(2).all(|w| w[0] <= w[1]) && xs[0] >= b && xs[3] == -EDGE_M && xs[4] == 0.0, "{xs:?}");
        // All gone: the edge line on the pivot.
        assert!((edge + squeeze(edge, 0.0, 3.0, 1.0)).abs() < 1e-9);
    }

    #[test]
    fn bus_lanes_go_on_only_as_driven_the_same_way() {
        // Paseo Cuéllar (w420078305 → w451757778, both drawn north to
        // south): a bus lane southbound by the west kerb ends at the node,
        // another northbound by the east kerb starts there. Seen along the
        // way, west is right of the middle.
        let north = [(4.5, 7.5, 1i8)];
        let south_as_north = [((-10.0, -7.0), -1i8, (-10.0, -7.0))];
        assert!(pair_across(&north, &south_as_north, 0.0).is_empty(), "not one lane crossing the road");
        // The southbound one going on, on the same side: joined.
        let south_as_north = [((4.5, 7.5), 1i8, (4.5, 7.5))];
        assert_eq!(pair_across(&north, &south_as_north, 0.0), vec![((4.5, 7.5), (4.5, 7.5))]);
        // The next way drawn the other way round: its backward lane is
        // driven as `a`'s forward one (the caller turns it), still paired.
        let turned = [((4.5, 7.5), 1i8, (-7.5, -4.5))];
        assert_eq!(pair_across(&north, &turned, 0.0), vec![((4.5, 7.5), (-7.5, -4.5))]);
        // Bike lanes by their side: both sides go on; one on the right
        // doesn't go on as one on the left.
        let bikes = [(-8.0, -6.5, -1i8), (6.5, 8.0, 1)];
        let next = [((-8.5, -7.0), -1i8, (-8.5, -7.0)), ((7.0, 8.5), 1, (7.0, 8.5))];
        assert_eq!(pair_across(&bikes, &next, 0.0).len(), 2);
        assert!(pair_across(&bikes[1..], &next[..1], 0.0).is_empty());
    }

    #[test]
    fn lanes_into_a_junction_as_driven() {
        // Two lanes each way: backward on the left as seen along the way.
        let strips = vec![Strip::Lane("backward", 1), Strip::Lane("backward", 0), Strip::Lane("forward", 0), Strip::Lane("forward", 1)];
        let layout = (strips, vec![-6.0, -3.0, 0.0, 3.0, 6.0]);
        // The way ending here: forward lanes come in, left to right.
        let ins = lanes_at(&layout, ArmRef { r: 0, k: 5, dir: -1 }, true);
        assert_eq!(ins, vec![("forward", 0, 0.0, 3.0), ("forward", 1, 3.0, 6.0)]);
        // Starting here: backward lanes come in, the first by the middle,
        // their left on the way's right.
        let ins = lanes_at(&layout, ArmRef { r: 0, k: 0, dir: 1 }, true);
        assert_eq!(ins, vec![("backward", 0, 0.0, -3.0), ("backward", 1, -3.0, -6.0)]);
    }

    #[test]
    fn a_turning_lanes_arrows_along_it() {
        // 190 m from the stretch's start to the arrow at its end: about
        // every 50 m, evenly (4 gaps of 47.5 m).
        assert_eq!(arrow_places(200.0, 10.0, 50.0, &[]), vec![200.0, 152.5, 105.0, 57.5, 10.0]);
        // Driven against the way: the same, the other way round.
        assert_eq!(arrow_places(10.0, 200.0, 50.0, &[]), vec![10.0, 57.5, 105.0, 152.5, 200.0]);
        // Shorter than half the spacing: the end one alone.
        assert_eq!(arrow_places(100.0, 80.0, 50.0, &[]), vec![100.0]);
        // On a zebra or a stop line: left out; the end one never.
        assert_eq!(arrow_places(200.0, 10.0, 50.0, &[(100.0, 110.0), (195.0, 205.0)]), vec![200.0, 152.5, 57.5, 10.0]);
    }

    /// A one-way road 200 m long drawn east, 2 lanes, with `more` tags,
    /// drawn as `look` says: its mesh, and its half width.
    fn one_way_road(more: &[(&str, &str)], look: Look) -> (LaneMesh, f32) {
        use mapache_core::{LatLon, Meta};
        let deg = |m: f64| m / 111_319.49;
        let mut ds = DataSet::new();
        let a = ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, deg(-100.0)));
        let b = ds.load_node(Meta { id: 2, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, deg(100.0)));
        let mut tags = vec![("highway", "secondary"), ("oneway", "yes"), ("lanes", "2")];
        tags.extend_from_slice(more);
        let t = ds.make_tags(tags);
        let w = ds.load_way(Meta { id: 100, version: 1, ..Default::default() }, t, vec![a, b]);
        ds.finish_load();
        let l = mapache_mod_lanes::tags::read(&ds, w);
        let m = mapache_mod_lanes::lane_width(&ds, w, l.total());
        let memo = std::cell::RefCell::new(Memo::default());
        let built = build(&Input { ds: &ds, origin: ds.coord(a).project(), roads: vec![RoadIn { way: w, lanes: Some((l, m, 1.0)) }], picked: None, zebras: false, look, own: None, memo: &memo });
        (built.mesh, m)
    }

    #[test]
    fn bus_and_bike_lanes_in_the_colours_set() {
        let has = |mesh: &LaneMesh, c: Color32| mesh.verts.iter().any(|v| v.color == rgba(c, 1.0));
        let blue = Color32::from_rgb(30, 90, 200);
        let tags = [("bus:lanes", "|designated"), ("cycleway:right", "lane")];
        let (usual, _) = one_way_road(&tags, Look::default());
        assert!(has(&usual, on_asphalt(lanes_ui::BUS_RED, 0.75)) && has(&usual, on_asphalt(lanes_ui::BIKE_GREEN, 0.85)));
        let (set, _) = one_way_road(&tags, Look { bus: blue, bike: Color32::from_rgb(200, 40, 30), ..Look::default() });
        assert!(has(&set, on_asphalt(blue, 0.75)) && has(&set, on_asphalt(Color32::from_rgb(200, 40, 30), 0.85)));
        assert!(!has(&set, on_asphalt(lanes_ui::BUS_RED, 0.75)), "not the usual red too");
    }

    /// The arrows painted in a lane (the MARK pass, its middle metre) of
    /// `one_way_road`, its lanes tagged `turns`: how many, by where they
    /// are along it (more than 3 m apart).
    fn arrows_in_lanes(turns: Option<&str>, look: Look) -> [usize; 2] {
        let (mesh, m) = one_way_road(&turns.map(|t| vec![("turn:lanes", t)]).unwrap_or_default(), look);
        let half = m;
        // Going east the first lane (the left) is the north one.
        [half / 2.0, -half / 2.0].map(|y| {
            let mut xs: Vec<f32> = mesh
                .groups
                .iter()
                .filter(|g| g.1 == MARK)
                .flat_map(|&(_, _, start, count)| mesh.idx[start as usize..(start + count) as usize].chunks(3).map(|t| t.iter().map(|&i| mesh.verts[i as usize].p).fold([0.0, 0.0], |c, p| [c[0] + p[0] / 3.0, c[1] + p[1] / 3.0])).collect::<Vec<_>>())
                .filter(|c| (c[1] - y).abs() < 0.5)
                .map(|c| c[0])
                .collect();
            xs.sort_by(f32::total_cmp);
            xs.windows(2).filter(|p| p[1] - p[0] > 3.0).count() + usize::from(!xs.is_empty())
        })
    }

    #[test]
    fn only_a_lane_that_turns_repeats_its_arrow() {
        // The left one turns: from the start to the end, about every 50 m;
        // the one going straight on, once before the end.
        let usual = Look::default();
        assert_eq!(arrows_in_lanes(Some("left|through"), usual), [5, 1]);
        assert_eq!(arrows_in_lanes(Some("through|through;right"), usual), [1, 5]);
        // No turns tagged: no arrows.
        assert_eq!(arrows_in_lanes(None, usual), [0, 0]);
        // Not repeated, as the module's settings may say: one each.
        assert_eq!(arrows_in_lanes(Some("left|through"), Look { repeat_arrows: false, ..usual }), [1, 1]);
        // Every 100 m: 190 m from the first to the last, 2 gaps.
        assert_eq!(arrows_in_lanes(Some("left|through"), Look { arrow_every: 100, ..usual }), [3, 1]);
    }

    /// A two-way street drawn east, 2 lanes, ending at x = 0 on a two-way
    /// road running north-south through there (a T at 0°, 0°), with a node
    /// tagged `sign` 15 m before the end (none if empty). Whether the stop
    /// lines (the TOP pass) cover a point, metres east and north of the T.
    fn stop_lines(sign: &[(&str, &str)], look: Look) -> impl Fn(f32, f32) -> bool {
        use mapache_core::{LatLon, Meta};
        let deg = |m: f64| m / 111_319.49;
        let mut ds = DataSet::new();
        let mut id = 0;
        let mut node = |ds: &mut DataSet, x: f64, y: f64, tags: &[(&str, &str)]| {
            id += 1;
            let t = ds.make_tags(tags.iter().copied());
            ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(deg(y), deg(x)))
        };
        let a = node(&mut ds, -60.0, 0.0, &[]);
        let at = node(&mut ds, -15.0, 0.0, sign);
        let j = node(&mut ds, 0.0, 0.0, &[]);
        let (n, s) = (node(&mut ds, 0.0, 50.0, &[]), node(&mut ds, 0.0, -50.0, &[]));
        let t = ds.make_tags([("highway", "residential"), ("lanes", "2")]);
        let street = ds.load_way(Meta { id: 100, version: 1, ..Default::default() }, t, vec![a, at, j]);
        let t = ds.make_tags([("highway", "secondary"), ("lanes", "2")]);
        let cross = ds.load_way(Meta { id: 101, version: 1, ..Default::default() }, t, vec![n, j, s]);
        ds.finish_load();
        let road = |w: WayIdx| {
            let l = mapache_mod_lanes::tags::read(&ds, w);
            let m = mapache_mod_lanes::lane_width(&ds, w, l.total());
            RoadIn { way: w, lanes: Some((l, m, 1.0)) }
        };
        let memo = std::cell::RefCell::new(Memo::default());
        let built = build(&Input { ds: &ds, origin: ds.coord(j).project(), roads: vec![road(street), road(cross)], picked: None, zebras: false, look, own: None, memo: &memo });
        let m = built.mesh;
        move |x: f32, y: f32| {
            let inside = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                let side = |p: [f32; 2], q: [f32; 2]| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
                let (u, v, w) = (side(a, b), side(b, c), side(c, a));
                (u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0)
            };
            m.groups.iter().filter(|g| g.1 == TOP).any(|&(_, _, start, count)| m.idx[start as usize..(start + count) as usize].chunks(3).any(|t| inside(m.verts[t[0] as usize].p, m.verts[t[1] as usize].p, m.verts[t[2] as usize].p)))
        }
    }

    #[test]
    fn a_stop_line_at_a_sign_along_the_road() {
        // Going east the street's lane is on its right, the south (y < 0).
        // (Every 5 cm: a line is 15 cm wide.)
        let near_junction = |covers: &dyn Fn(f32, f32) -> bool| (-240..=-40).any(|i| covers(i as f32 * 0.05, -1.5));
        // No sign: the stop line where the street comes into the T.
        let covers = stop_lines(&[], Look::default());
        assert!(near_junction(&covers), "the junction's line");
        assert!(!covers(-15.0, -1.5));
        // A stop for the traffic going east (forward): its line, across
        // that lane only, and the junction's goes (one line, not two).
        let covers = stop_lines(&[("highway", "stop"), ("direction", "forward")], Look::default());
        assert!(covers(-15.0, -1.5) && !covers(-15.0, 1.5));
        assert!(!near_junction(&covers), "no second line at the junction");
        // No direction on a two-way street, the T 15 m ahead and nothing
        // behind: for the traffic going to it, the same.
        let covers = stop_lines(&[("highway", "traffic_signals")], Look::default());
        assert!(covers(-15.0, -1.5) && !covers(-15.0, 1.5));
        assert!(!near_junction(&covers));
        // For the traffic going west (backward): across the north lane,
        // and the junction keeps its line for the east-going one.
        let covers = stop_lines(&[("highway", "give_way"), ("direction", "backward")], Look::default());
        assert!(covers(-15.0, 1.5) && !covers(-15.0, -1.5));
        assert!(near_junction(&covers));
        // Off in the module's settings: only the junction's.
        let covers = stop_lines(&[("highway", "stop"), ("direction", "forward")], Look { sign_lines: false, ..Look::default() });
        assert!(!covers(-15.0, -1.5) && near_junction(&covers));
    }

    #[test]
    fn a_signal_at_a_junction_with_a_street_without_lanes_draws_no_line() {
        // A one-way avenue with lanes going east, a street without lanes
        // crossing it at x = 0, the signal on the node they share: the
        // junction's, not a line across the avenue there (on the street).
        use mapache_core::{LatLon, Meta};
        let deg = |m: f64| m / 111_319.49;
        let mut ds = DataSet::new();
        let mut id = 0;
        let mut node = |ds: &mut DataSet, x: f64, y: f64, tags: &[(&str, &str)]| {
            id += 1;
            let t = ds.make_tags(tags.iter().copied());
            ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(deg(y), deg(x)))
        };
        let (w, e) = (node(&mut ds, -60.0, 0.0, &[]), node(&mut ds, 60.0, 0.0, &[]));
        let j = node(&mut ds, 0.0, 0.0, &[("highway", "traffic_signals")]);
        let (s, n) = (node(&mut ds, 0.0, -50.0, &[]), node(&mut ds, 0.0, 50.0, &[]));
        let t = ds.make_tags([("highway", "primary"), ("oneway", "yes"), ("lanes", "3")]);
        let avenue = ds.load_way(Meta { id: 100, version: 1, ..Default::default() }, t, vec![w, j, e]);
        let t = ds.make_tags([("highway", "residential"), ("oneway", "yes")]);
        ds.load_way(Meta { id: 101, version: 1, ..Default::default() }, t, vec![s, j, n]);
        ds.finish_load();
        assert_eq!(road_arms(&ds, j), 4);
        let l = mapache_mod_lanes::tags::read(&ds, avenue);
        let m = mapache_mod_lanes::lane_width(&ds, avenue, l.total());
        let memo = std::cell::RefCell::new(Memo::default());
        let built = build(&Input { ds: &ds, origin: ds.coord(j).project(), roads: vec![RoadIn { way: avenue, lanes: Some((l, m, 1.0)) }], picked: None, zebras: false, look: Look::default(), own: None, memo: &memo });
        assert!(!built.mesh.groups.iter().any(|g| g.1 == TOP && g.3 > 0), "no stop line");
        // The avenue split at a signal along it (two ways, one road): a
        // signal along the road, not a junction.
        let mut ds = DataSet::new();
        let mut id = 0;
        let mut node = |ds: &mut DataSet, x: f64, tags: &[(&str, &str)]| {
            id += 1;
            let t = ds.make_tags(tags.iter().copied());
            ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(0.0, deg(x)))
        };
        let (w, at, e) = (node(&mut ds, -60.0, &[]), node(&mut ds, 0.0, &[("highway", "traffic_signals")]), node(&mut ds, 60.0, &[]));
        let t = ds.make_tags([("highway", "primary"), ("oneway", "yes"), ("lanes", "3")]);
        ds.load_way(Meta { id: 100, version: 1, ..Default::default() }, t, vec![w, at]);
        let t = ds.make_tags([("highway", "primary"), ("oneway", "yes"), ("lanes", "3")]);
        ds.load_way(Meta { id: 101, version: 1, ..Default::default() }, t, vec![at, e]);
        ds.finish_load();
        assert_eq!(road_arms(&ds, at), 2);
    }

    #[test]
    fn which_way_a_sign_is_for() {
        // As tagged.
        assert_eq!(stop_ways(Some("forward"), Some(90.0), 0, None), [1]);
        assert_eq!(stop_ways(Some("backward"), Some(90.0), 0, None), [-1]);
        assert_eq!(stop_ways(Some("both"), Some(90.0), 0, None), [1, -1]);
        // A bearing is where it faces: facing west on a way drawn east,
        // it is for the traffic going east; facing east, the other.
        assert_eq!(stop_ways(Some("270"), Some(90.0), 0, None), [1]);
        assert_eq!(stop_ways(Some("W"), Some(90.0), 0, None), [1]);
        assert_eq!(stop_ways(Some("90"), Some(90.0), 0, None), [-1]);
        // Across the road (north on a way drawn east): neither.
        assert!(stop_ways(Some("0"), Some(90.0), 0, None).is_empty());
        // Untold on a one-way road: its way; on a two-way one, toward the
        // only junction near, else nothing.
        assert_eq!(stop_ways(None, Some(90.0), -1, None), [-1]);
        assert_eq!(stop_ways(None, Some(90.0), 0, Some(1)), [1]);
        assert!(stop_ways(None, Some(90.0), 0, None).is_empty());
        // Something it doesn't know: nothing, not a guess.
        assert!(stop_ways(Some("clockwise"), Some(90.0), 1, Some(1)).is_empty());
    }

    #[test]
    fn a_kerb_stops_inside_another_junction() {
        // A kerb along y = 1 from x = 0 to 10; a junction over x 4..6.
        let square: Vec<P> = vec![[4.0, 0.0], [6.0, 0.0], [6.0, 2.0], [4.0, 2.0]];
        let runs = outside(&[[0.0, 1.0], [10.0, 1.0]], &[&square]);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0].len(), 2);
        assert!((runs[0][1][0] - 4.0).abs() < 0.2 && (runs[1][0][0] - 6.0).abs() < 0.2, "{runs:?}");
        assert!(runs[1][1] == [10.0, 1.0]);
        // Just touching its edge: whole.
        assert_eq!(outside(&[[0.0, 0.0], [10.0, 0.0]], &[&square]).len(), 1);
    }

}
