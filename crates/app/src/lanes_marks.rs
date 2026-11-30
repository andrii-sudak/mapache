//! Road markings painted on the lanes mesh: turn arrows (one per lane,
//! with a head for each way it turns), words (BUS) and the bike symbol.
//! Each is drawn in a frame on the road: across it (to the right as one
//! travels) and along it (the way one travels), in metres, so it grows
//! and turns with the road like paint.

use mapache_core::plane::{add, mul};
use mapache_mod_lanes::junction::{self, P};
use mapache_render::LaneMesh;
use crate::lanes_mesh::f32p;

/// Where a marking is painted: its middle and the way one travels (unit;
/// local, y north).
#[derive(Clone, Copy)]
pub struct Frame {
    pub at: P,
    pub up: P,
}

impl Frame {
    /// `x` to the right and `y` ahead of its middle.
    fn to(&self, x: f64, y: f64) -> P {
        let right = [self.up[1], -self.up[0]];
        add(self.at, add(mul(right, x), mul(self.up, y)))
    }
}

/// A line through `pts` (frame metres), `w` wide.
fn stroke(m: &mut LaneMesh, f: &Frame, pts: &[P], w: f64, color: [u8; 4]) {
    if pts.len() < 2 {
        return;
    }
    let world: Vec<P> = pts.iter().map(|p| f.to(p[0], p[1])).collect();
    let a: Vec<[f32; 2]> = junction::offset(&world, w / 2.0).into_iter().map(f32p).collect();
    let b: Vec<[f32; 2]> = junction::offset(&world, -w / 2.0).into_iter().map(f32p).collect();
    m.strip(&a, &b, &vec![0.0; a.len()], color, [0.0; 2], true);
}

/// A filled convex shape (frame metres).
fn fill(m: &mut LaneMesh, f: &Frame, pts: &[P], color: [u8; 4]) {
    let world: Vec<[f32; 2]> = pts.iter().map(|p| f32p(f.to(p[0], p[1]))).collect();
    m.fan(&world, color);
}

/// An arrow's head: its tip at `tip`, pointing `d` (unit, frame).
fn head(m: &mut LaneMesh, f: &Frame, tip: P, d: P, len: f64, width: f64, color: [u8; 4]) {
    let back = add(tip, mul(d, -len));
    let side = [d[1], -d[0]];
    fill(m, f, &[tip, add(back, mul(side, width / 2.0)), add(back, mul(side, -width / 2.0))], color);
}

/// A lane's arrow, `len` long (from its tail to its tip ahead), in a lane
/// `lane` wide: one stem, then a branch and a head for each turn. Unknown
/// turns (none, empty) draw nothing.
pub fn turn_arrow(m: &mut LaneMesh, f: &Frame, turns: &[&str], len: f64, lane: f64, color: [u8; 4]) {
    let width = lane * 0.3;
    let sw = width * 0.22;
    let (hl, hw) = (len * 0.24, width);
    let tail = -len / 2.0;
    let mut turns: Vec<&str> = turns.iter().copied().filter(|t| !t.is_empty() && *t != "none").collect();
    turns.dedup();
    if turns.is_empty() {
        return;
    }
    // Merges: a slanted arrow, alone.
    if let Some(&t) = turns.iter().find(|t| t.starts_with("merge_to_")) {
        let s = if t.ends_with("left") { -1.0 } else { 1.0 };
        let (from, to) = ([-s * width * 0.35, tail], [s * width * 0.35, len / 2.0]);
        let c = [-s * width * 0.35, 0.0];
        let pts: Vec<P> = (0..=12).map(|k| bezier(from, c, to, k as f64 / 12.0)).collect();
        let d = unit([to[0] - c[0], to[1] - c[1]]);
        stroke(m, f, &pts[..pts.len() - 3], sw, color);
        head(m, f, to, d, hl, hw, color);
        return;
    }
    // Shifts (`slide_*`: the lane moves sideways and goes on): straight,
    // a jog to that side, straight again; alone, as merges.
    if let Some(&t) = turns.iter().find(|t| t.starts_with("slide_")) {
        let s = if t.ends_with("left") { -1.0 } else { 1.0 };
        let x = s * width * 0.45;
        let pts = [[-x, tail], [-x, tail + len * 0.3], [x, tail + len * 0.55], [x, len / 2.0 - hl * 0.8]];
        stroke(m, f, &pts, sw, color);
        head(m, f, [x, len / 2.0], [0.0, 1.0], hl, hw, color);
        return;
    }
    // Where the branches leave the stem.
    // Where the way ahead leaves the stem, and where turns do.
    let fork = tail + len * 0.45;
    let side_at = tail + len * 0.5;
    let mut stem = fork;
    for t in &turns {
        if *t == "reverse" {
            // Up, round to the left (right where they drive on the left:
            // drawn as tagged, left) and back down.
            let r = width * 0.4;
            let up = fork + len * 0.15;
            let mut pts = vec![[0.0, fork], [0.0, up]];
            for k in 1..=10 {
                let a = std::f64::consts::PI * k as f64 / 10.0;
                pts.push([-r + r * a.cos(), up + r * a.sin()]);
            }
            let end = [-2.0 * r, up - len * 0.12];
            pts.push(end);
            stroke(m, f, &pts, sw, color);
            head(m, f, [end[0], end[1] - hl * 0.8], [0.0, -1.0], hl * 0.8, hw * 0.8, color);
            continue;
        }
        // A U-turn, merges and shifts are drawn apart.
        let Some(deg) = mapache_mod_lanes::tags::turn_angle(t) else { continue };
        let a = deg.to_radians();
        let d = [a.sin(), a.cos()];
        if deg == 0.0 {
            let tip = [0.0, len / 2.0];
            stroke(m, f, &[[0.0, fork], add(tip, [0.0, -hl * 0.9])], sw, color);
            head(m, f, tip, d, hl, hw, color);
            continue;
        }
        // Turning: up the stem a little more, a bend, then sideways (no
        // further than the lane's edge, near enough) to a smaller head.
        let bend = [0.0, side_at + len * 0.15];
        let reach = (len * 0.4).min(lane * 0.42 / a.sin().abs().max(0.5));
        let tip = add(bend, mul(d, reach));
        let (hls, hws) = (hl.min(reach * 0.55), hw.min(reach * 0.8));
        let base = add(tip, mul(d, -hls * 0.9));
        let pts: Vec<P> = (0..=10).map(|k| bezier([0.0, side_at], bend, base, k as f64 / 10.0)).collect();
        stroke(m, f, &pts, sw, color);
        head(m, f, tip, d, hls, hws, color);
        stem = stem.max(side_at);
    }
    stroke(m, f, &[[0.0, tail], [0.0, stem]], sw, color);
}

/// A double-headed arrow (a lane used both ways), `len` long.
pub fn both_ways(m: &mut LaneMesh, f: &Frame, len: f64, lane: f64, color: [u8; 4]) {
    let width = lane * 0.3;
    let (hl, sw) = (len * 0.24, width * 0.22);
    stroke(m, f, &[[0.0, -len / 2.0 + hl * 0.9], [0.0, len / 2.0 - hl * 0.9]], sw, color);
    head(m, f, [0.0, len / 2.0], [0.0, 1.0], hl, width, color);
    head(m, f, [0.0, -len / 2.0], [0.0, -1.0], hl, width, color);
}

use mapache_core::plane::bezier2 as bezier;

/// `a` 1 long (along the road, ahead, for a direction of nothing).
fn unit(a: P) -> P {
    mapache_core::plane::unit(a).unwrap_or([0.0, 1.0])
}

/// Block capitals as strokes in a box 0.6 wide, 1 high.
fn glyph(c: char) -> Vec<Vec<P>> {
    match c {
        'B' => vec![
            vec![[0.0, 0.0], [0.0, 1.0], [0.4, 1.0], [0.55, 0.9], [0.55, 0.6], [0.4, 0.5], [0.0, 0.5]],
            vec![[0.4, 0.5], [0.6, 0.4], [0.6, 0.1], [0.45, 0.0], [0.0, 0.0]],
        ],
        'U' => vec![vec![[0.0, 1.0], [0.0, 0.2], [0.12, 0.03], [0.3, 0.0], [0.48, 0.03], [0.6, 0.2], [0.6, 1.0]]],
        'S' => vec![vec![[0.6, 0.85], [0.45, 1.0], [0.15, 1.0], [0.0, 0.85], [0.0, 0.62], [0.15, 0.52], [0.45, 0.48], [0.6, 0.38], [0.6, 0.15], [0.45, 0.0], [0.15, 0.0], [0.0, 0.15]]],
        _ => vec![],
    }
}

/// A word painted along the road, `height` long (letters stretched along
/// it, as painted for drivers) across `width`.
pub fn word(m: &mut LaneMesh, f: &Frame, text: &str, width: f64, height: f64, color: [u8; 4]) {
    let n = text.chars().count().max(1) as f64;
    // Each letter 0.6 wide with 0.25 between, scaled to the width.
    let k = width / (n * 0.85 - 0.25);
    let sw = k * 0.18;
    for (i, c) in text.chars().enumerate() {
        let x0 = -width / 2.0 + i as f64 * 0.85 * k;
        for line in glyph(c) {
            let pts: Vec<P> = line.iter().map(|p| [x0 + p[0] * k, (p[1] - 0.5) * height]).collect();
            stroke(m, f, &pts, sw, color);
        }
    }
}

/// The bike symbol, `size` across: two wheels, the frame and the bars.
pub fn bike(m: &mut LaneMesh, f: &Frame, size: f64, color: [u8; 4]) {
    let s = size / 2.0;
    let r = s * 0.42;
    let sw = s * 0.09;
    let (back, front) = ([-s + r, -s * 0.15], [s - r, -s * 0.15]);
    for c in [back, front] {
        let pts: Vec<P> = (0..=24).map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 24.0;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        }).collect();
        stroke(m, f, &pts, sw, color);
    }
    let (crank, seat, bars) = ([-s * 0.05, back[1]], [-s * 0.25, back[1] + s * 0.55], [front[0] - s * 0.12, back[1] + s * 0.62]);
    stroke(m, f, &[back, seat, crank, back], sw, color);
    stroke(m, f, &[seat, [bars[0] - s * 0.05, seat[1]], crank], sw, color);
    stroke(m, f, &[front, bars, [bars[0] + s * 0.12, bars[1] + s * 0.05]], sw, color);
    stroke(m, f, &[[seat[0] - s * 0.1, seat[1] + s * 0.05], [seat[0] + s * 0.1, seat[1] + s * 0.05]], sw, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_has_a_head_for_each_turn() {
        let f = Frame { at: [0.0, 0.0], up: [0.0, 1.0] };
        let mut one = LaneMesh::default();
        turn_arrow(&mut one, &f, &["through"], 5.0, 3.0, [255; 4]);
        let mut two = LaneMesh::default();
        turn_arrow(&mut two, &f, &["left", "through", "right"], 5.0, 3.0, [255; 4]);
        assert!(two.idx.len() > one.idx.len());
        // Within the lane: 5 m along, 3 m across.
        for v in &two.verts {
            assert!(v.p[1].abs() <= 2.6 && v.p[0].abs() <= 1.55, "{:?}", v.p);
        }
        let mut none = LaneMesh::default();
        turn_arrow(&mut none, &f, &["none"], 5.0, 3.0, [255; 4]);
        assert!(none.idx.is_empty());
    }

    #[test]
    fn a_shift_jogs_to_its_side_within_the_lane() {
        let f = Frame { at: [0.0, 0.0], up: [0.0, 1.0] };
        for (turn, side) in [("slide_left", -1.0), ("slide_right", 1.0)] {
            let mut m = LaneMesh::default();
            turn_arrow(&mut m, &f, &[turn], 5.0, 3.0, [255; 4]);
            assert!(!m.idx.is_empty(), "{turn} drawn");
            for v in &m.verts {
                assert!(v.p[1].abs() <= 2.6 && v.p[0].abs() <= 1.55, "{turn}: {:?}", v.p);
            }
            // The tip (the highest point) is on the shift's side; the frame's
            // right is +x here.
            let tip = m.verts.iter().max_by(|a, b| a.p[1].total_cmp(&b.p[1])).unwrap();
            assert!(tip.p[0] as f64 * side > 0.0, "{turn}: tip at {:?}", tip.p);
        }
    }

    #[test]
    fn a_frame_turns_with_the_road() {
        // Travelling east: ahead is east, right is south.
        let f = Frame { at: [10.0, 0.0], up: [1.0, 0.0] };
        assert_eq!(f.to(0.0, 2.0), [12.0, 0.0]);
        assert_eq!(f.to(1.0, 0.0), [10.0, -1.0]);
    }
}
