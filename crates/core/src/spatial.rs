//! Uniform grid spatial index over fixed-point lat/lon.
//!
//! Simple and update-friendly: moving a node touches one or two cells.
//! A way is registered in every cell its bounding box overlaps, except
//! ways whose box covers very many cells (a long boundary, a way with a
//! stray node far away, one across the antimeridian): those go to one
//! list of their own instead of thousands of cells.
//!
//! Costs follow the data, not the area: removing from a cell is O(1)
//! (cells that see removals keep a map of positions), and a query box
//! bigger than the data visits only the cells that exist.

use std::hash::Hash;

use rustc_hash::FxHashMap;

use crate::dataset::{NodeIdx, WayIdx};
use crate::geo::{BBox, LatLon};

/// ~0.04° (≈4.4 km). Few cells keep per-cell overhead low on country-sized
/// data; queries filter by exact bbox, so bigger cells cost little.
const CELL: i32 = 400_000;

/// Ways whose box covers more cells than this go to `big_ways`.
const BIG_WAY_CELLS: u64 = 256;

/// Lists up to this long are scanned to remove from; longer ones get a
/// map of positions the first time something is removed.
const SCAN: usize = 32;

/// A set of indices as a vector (fast to iterate), with positions kept
/// in a map once removals happen in a long one: removal is a swap_remove.
#[derive(Clone)]
struct Slots<T> {
    items: Vec<T>,
    pos: Option<FxHashMap<T, u32>>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots { items: Vec::new(), pos: None }
    }
}

impl<T: Copy + Eq + Hash> Slots<T> {
    fn push(&mut self, x: T) {
        if let Some(p) = &mut self.pos {
            p.insert(x, self.items.len() as u32);
        }
        self.items.push(x);
    }

    fn remove(&mut self, x: T) -> bool {
        if self.pos.is_none() && self.items.len() > SCAN {
            self.pos = Some(self.items.iter().enumerate().map(|(i, &v)| (v, i as u32)).collect());
        }
        let i = match &mut self.pos {
            Some(p) => match p.remove(&x) {
                Some(i) => i as usize,
                None => return false,
            },
            None => match self.items.iter().position(|&v| v == x) {
                Some(i) => i,
                None => return false,
            },
        };
        self.items.swap_remove(i);
        if let (Some(p), Some(&moved)) = (&mut self.pos, self.items.get(i)) {
            p.insert(moved, i as u32);
        }
        if self.items.len() <= SCAN / 2 {
            self.pos = None;
        }
        true
    }

    fn heap_bytes(&self) -> usize {
        let item = std::mem::size_of::<T>();
        self.items.capacity() * item + self.pos.as_ref().map_or(0, |p| p.capacity() * (item + 5))
    }
}

#[derive(Clone, Default)]
struct Cell {
    nodes: Slots<NodeIdx>,
    ways: Slots<WayIdx>,
}

/// Cells (min lat, min lon, max lat, max lon), inclusive.
type CellRange = (i32, i32, i32, i32);

#[derive(Clone, Default)]
pub struct SpatialIndex {
    cells: FxHashMap<(i32, i32), Cell>,
    /// Range of every cell ever made (until `clear`): queries are
    /// clipped to it.
    extent: Option<CellRange>,
    /// Ways too big for cells (see `BIG_WAY_CELLS`).
    big_ways: Slots<WayIdx>,
    /// Indexed bbox per way (`None` if not indexed).
    way_bbox: Vec<Option<BBox>>,
}

fn cell_of(p: LatLon) -> (i32, i32) {
    (p.lat.div_euclid(CELL), p.lon.div_euclid(CELL))
}

fn range_of(b: &BBox) -> CellRange {
    let (a0, o0) = cell_of(b.min);
    let (a1, o1) = cell_of(b.max);
    (a0, o0, a1, o1)
}

fn range_cells(r: CellRange) -> u64 {
    (r.2 as i64 - r.0 as i64 + 1) as u64 * (r.3 as i64 - r.1 as i64 + 1) as u64
}

fn cells_in(r: CellRange) -> impl Iterator<Item = (i32, i32)> {
    let (a0, o0, a1, o1) = r;
    (a0..=a1).flat_map(move |a| (o0..=o1).map(move |o| (a, o)))
}

fn is_big(b: &BBox) -> bool {
    range_cells(range_of(b)) > BIG_WAY_CELLS
}

impl SpatialIndex {
    pub fn heap_bytes(&self) -> usize {
        self.cells.values().map(|c| c.nodes.heap_bytes() + c.ways.heap_bytes() + 64).sum::<usize>()
            + self.big_ways.heap_bytes()
            + self.way_bbox.capacity() * std::mem::size_of::<Option<BBox>>()
    }

    pub fn clear(&mut self) {
        self.cells.clear();
        self.extent = None;
        self.big_ways = Slots::default();
        self.way_bbox.clear();
    }

    fn cell_mut(&mut self, c: (i32, i32)) -> &mut Cell {
        let e = self.extent.get_or_insert((c.0, c.1, c.0, c.1));
        *e = (e.0.min(c.0), e.1.min(c.1), e.2.max(c.0), e.3.max(c.1));
        self.cells.entry(c).or_default()
    }

    pub fn insert_node(&mut self, n: NodeIdx, p: LatLon) {
        self.cell_mut(cell_of(p)).nodes.push(n);
    }

    pub fn remove_node(&mut self, n: NodeIdx, p: LatLon) {
        if let Some(c) = self.cells.get_mut(&cell_of(p)) {
            c.nodes.remove(n);
        }
    }

    pub fn move_node(&mut self, n: NodeIdx, from: LatLon, to: LatLon) {
        if cell_of(from) != cell_of(to) {
            self.remove_node(n, from);
            self.insert_node(n, to);
        }
    }

    pub fn way_bbox(&self, w: WayIdx) -> Option<BBox> {
        self.way_bbox.get(w.0 as usize).copied().flatten()
    }

    /// Set (or clear with `None`) the bbox a way is indexed under.
    pub fn set_way(&mut self, w: WayIdx, bbox: Option<BBox>) {
        let i = w.0 as usize;
        if self.way_bbox.len() <= i {
            self.way_bbox.resize(i + 1, None);
        }
        let old = self.way_bbox[i];
        let bbox = bbox.filter(|b| !b.is_empty());
        if old == bbox {
            return;
        }
        if let Some(old) = old {
            if is_big(&old) {
                self.big_ways.remove(w);
            } else {
                for c in cells_in(range_of(&old)) {
                    if let Some(cell) = self.cells.get_mut(&c) {
                        cell.ways.remove(w);
                    }
                }
            }
        }
        if let Some(b) = bbox {
            if is_big(&b) {
                self.big_ways.push(w);
            } else {
                for c in cells_in(range_of(&b)) {
                    self.cell_mut(c).ways.push(w);
                }
            }
        }
        self.way_bbox[i] = bbox;
    }

    /// Call `f` with every existing cell overlapping `b`; returns how many
    /// cells were looked up (the cost: never more than the cells there are).
    fn for_cells<'a>(&'a self, b: &BBox, mut f: impl FnMut(&'a Cell)) -> usize {
        let Some(e) = self.extent.filter(|_| !b.is_empty()) else { return 0 };
        let q = range_of(b);
        let r = (q.0.max(e.0), q.1.max(e.1), q.2.min(e.2), q.3.min(e.3));
        if r.0 > r.2 || r.1 > r.3 {
            return 0;
        }
        if range_cells(r) > self.cells.len() as u64 {
            // A box bigger than the data (the world zoomed out): go
            // through the cells there are instead.
            for (&(a, o), cell) in &self.cells {
                if a >= r.0 && a <= r.2 && o >= r.1 && o <= r.3 {
                    f(cell);
                }
            }
            self.cells.len()
        } else {
            for c in cells_in(r) {
                if let Some(cell) = self.cells.get(&c) {
                    f(cell);
                }
            }
            range_cells(r) as usize
        }
    }

    /// Nodes whose cell overlaps `b` (callers filter exact containment).
    pub fn nodes_near(&self, b: &BBox, out: &mut Vec<NodeIdx>) {
        self.for_cells(b, |cell| out.extend_from_slice(&cell.nodes.items));
    }

    /// How many nodes sit in the cells overlapping `b`: never fewer than
    /// inside it, and nothing copied.
    pub fn nodes_near_count(&self, b: &BBox) -> usize {
        let mut n = 0;
        self.for_cells(b, |cell| n += cell.nodes.items.len());
        n
    }

    /// Ways whose bbox intersects `b`, deduplicated.
    pub fn ways_in(&self, b: &BBox, out: &mut Vec<WayIdx>) {
        let start = out.len();
        let hits = |w: &WayIdx| self.way_bbox(*w).is_some_and(|wb| wb.intersects(b));
        self.for_cells(b, |cell| out.extend(cell.ways.items.iter().filter(|w| hits(w))));
        if !b.is_empty() {
            out.extend(self.big_ways.items.iter().filter(|w| hits(w)));
        }
        out[start..].sort_unstable();
        let mut v = out.split_off(start);
        v.dedup();
        out.extend(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ll(lat: f64, lon: f64) -> LatLon {
        LatLon::from_degrees(lat, lon)
    }

    #[test]
    fn bulk_removal_from_one_cell_uses_positions() {
        // 20 000 points in one city cell, all removed one by one.
        let mut ix = SpatialIndex::default();
        let p = |i: u32| ll(40.41 + (i % 100) as f64 * 1e-4, -3.70 + (i / 100) as f64 * 1e-4);
        let n = 20_000u32;
        for i in 0..n {
            ix.insert_node(NodeIdx(i), p(i));
        }
        assert_eq!(ix.cells.len(), 1);
        for i in (0..n).step_by(2) {
            ix.remove_node(NodeIdx(i), p(i));
        }
        let cell = ix.cells.values().next().unwrap();
        assert!(cell.nodes.pos.is_some(), "a long cell removes by position, not by scanning");
        let mut left = Vec::new();
        ix.nodes_near(&BBox::from_degrees(40.0, -4.0, 41.0, -3.0), &mut left);
        left.sort_unstable();
        assert_eq!(left, (1..n).step_by(2).map(NodeIdx).collect::<Vec<_>>());
        // The same for ways (buildings deleted in a city).
        for i in 0..n {
            ix.set_way(WayIdx(i), Some(BBox::point(p(i))));
        }
        for i in 0..n - 1 {
            ix.set_way(WayIdx(i), None);
        }
        let mut ways = Vec::new();
        ix.ways_in(&BBox::from_degrees(40.0, -4.0, 41.0, -3.0), &mut ways);
        assert_eq!(ways, [WayIdx(n - 1)]);
    }

    #[test]
    fn queries_cost_what_the_data_has() {
        let mut ix = SpatialIndex::default();
        // A city, and one stray node at (0, 0) (a placeholder's place).
        for i in 0..100 {
            ix.insert_node(NodeIdx(i), ll(40.41 + i as f64 * 0.01, -3.7));
        }
        ix.insert_node(NodeIdx(100), ll(0.0, 0.0));
        let cells = ix.cells.len();
        let world = BBox::from_degrees(-85.0, -180.0, 85.0, 180.0);
        let mut out = Vec::new();
        let probes = ix.for_cells(&world, |c| out.extend_from_slice(&c.nodes.items));
        assert!(probes <= cells, "{probes} lookups for {cells} cells");
        assert_eq!(out.len(), 101);
        // Between the stray node and the city: clipped, still cheap.
        let probes = ix.for_cells(&BBox::from_degrees(-1.0, -4.0, 41.5, 1.0), |_| {});
        assert!(probes <= cells, "{probes}");
        // A small box costs its few cells.
        let probes = ix.for_cells(&BBox::from_degrees(40.40, -3.71, 40.42, -3.69), |_| {});
        assert!(probes <= 4, "{probes}");
        // Outside the data: nothing.
        assert_eq!(ix.for_cells(&BBox::from_degrees(60.0, 60.0, 61.0, 61.0), |_| {}), 0);
        // Counted without a list: all of them, those around a box (at
        // least those inside it), none away from the data.
        assert_eq!(ix.nodes_near_count(&world), 101);
        let around = ix.nodes_near_count(&BBox::from_degrees(40.40, -3.71, 40.42, -3.69));
        assert!((2..=10).contains(&around), "{around}");
        assert_eq!(ix.nodes_near_count(&BBox::from_degrees(60.0, 60.0, 61.0, 61.0)), 0);
    }

    #[test]
    fn huge_ways_are_kept_apart() {
        let mut ix = SpatialIndex::default();
        // A way with a stray node at (0, 0) and one across the world.
        let stray = BBox { min: ll(0.0, -3.7), max: ll(40.5, 0.0) };
        let across = BBox { min: ll(-16.5, -179.9), max: ll(-16.0, 179.9) };
        ix.set_way(WayIdx(0), Some(stray));
        ix.set_way(WayIdx(1), Some(across));
        ix.set_way(WayIdx(2), Some(BBox::from_degrees(40.40, -3.71, 40.42, -3.69)));
        assert!(ix.cells.len() <= 4, "{} cells", ix.cells.len());
        let found = |ix: &SpatialIndex, b: BBox| {
            let mut v = Vec::new();
            ix.ways_in(&b, &mut v);
            v
        };
        assert_eq!(found(&ix, BBox::from_degrees(40.41, -3.70, 40.411, -3.699)), [WayIdx(0), WayIdx(2)]);
        assert_eq!(found(&ix, BBox::from_degrees(-16.2, 100.0, -16.1, 100.1)), [WayIdx(1)]);
        assert!(found(&ix, BBox::from_degrees(60.0, 60.0, 61.0, 61.0)).is_empty());
        // Moved back to normal size, and removed.
        ix.set_way(WayIdx(0), Some(BBox::from_degrees(40.40, -3.71, 40.42, -3.69)));
        ix.set_way(WayIdx(1), None);
        assert!(ix.big_ways.items.is_empty());
        assert_eq!(found(&ix, BBox::from_degrees(40.41, -3.70, 40.411, -3.699)), [WayIdx(0), WayIdx(2)]);
    }

    #[test]
    fn matches_a_plain_scan_through_edits() {
        // Random inserts, moves and removals against a list.
        let mut ix = SpatialIndex::default();
        let mut seed = 12345u64;
        let mut rnd = move |m: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % m
        };
        let mut nodes: Vec<Option<LatLon>> = vec![None; 300];
        let mut ways: Vec<Option<BBox>> = vec![None; 300];
        let rp = |r: &mut dyn FnMut(u64) -> u64| ll(40.0 + r(2000) as f64 * 1e-3, -4.0 + r(2000) as f64 * 1e-3);
        for _ in 0..20_000 {
            let i = rnd(300) as usize;
            match rnd(4) {
                0 => {
                    let p = rp(&mut rnd);
                    match nodes[i] {
                        Some(old) => ix.move_node(NodeIdx(i as u32), old, p),
                        None => ix.insert_node(NodeIdx(i as u32), p),
                    }
                    nodes[i] = Some(p);
                }
                1 => {
                    if let Some(old) = nodes[i].take() {
                        ix.remove_node(NodeIdx(i as u32), old);
                    }
                }
                _ => {
                    let b = if rnd(5) == 0 {
                        None
                    } else {
                        let mut b = BBox::point(rp(&mut rnd));
                        b.extend(if rnd(20) == 0 { ll(0.0, 0.0) } else { rp(&mut rnd) });
                        Some(b)
                    };
                    ix.set_way(WayIdx(i as u32), b);
                    ways[i] = b;
                }
            }
        }
        for _ in 0..200 {
            let mut q = BBox::point(rp(&mut rnd));
            q.extend(rp(&mut rnd));
            let mut got = Vec::new();
            ix.nodes_near(&q, &mut got);
            let mut got: Vec<u32> = got.into_iter().filter(|n| q.contains(nodes[n.0 as usize].unwrap())).map(|n| n.0).collect();
            got.sort_unstable();
            let want: Vec<u32> = (0..300).filter(|&i| nodes[i as usize].is_some_and(|p| q.contains(p))).collect();
            assert_eq!(got, want);
            let mut gw = Vec::new();
            ix.ways_in(&q, &mut gw);
            let want: Vec<WayIdx> = (0..300).filter(|&i| ways[i as usize].is_some_and(|b| b.intersects(&q))).map(WayIdx).collect();
            assert_eq!(gw, want);
        }
    }
}
