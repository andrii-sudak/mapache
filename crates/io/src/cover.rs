use mapache_core::{BBox, LatLon};

pub const MAX_API_BOXES: usize = 300;
pub const MAX_POLYGON_BOXES: usize = 200;
const MIN_CELL: f64 = 50.0;

fn meters(a: LatLon, b: LatLon) -> f64 {
    mapache_core::geodesy::distance(a, b)
}

pub fn corridor_boxes(line: &[LatLon], width_m: f64) -> Vec<BBox> {
    if line.is_empty() {
        return Vec::new();
    }
    let step = (4.0 * width_m).max(300.0);
    let mut pts: Vec<LatLon> = vec![line[0]];
    for w in line.windows(2) {
        let d = meters(w[0], w[1]);
        let n = (d / step).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            pts.push(LatLon::from_degrees(w[0].lat() + (w[1].lat() - w[0].lat()) * t, w[0].lon() + (w[1].lon() - w[0].lon()) * t));
        }
    }
    let grow = |b: BBox| mapache_core::geodesy::grown(&b, width_m);
    let mut out = Vec::new();
    let mut cur = BBox::EMPTY;
    let mut len = 0.0;
    let mut prev: Option<LatLon> = None;
    for p in pts {
        if let Some(q) = prev {
            len += meters(q, p);
        }
        cur.extend(p);
        if len >= step {
            out.push(grow(cur));
            cur = BBox::EMPTY;
            cur.extend(p);
            len = 0.0;
        }
        prev = Some(p);
    }
    if !cur.is_empty() && (out.is_empty() || len > 0.0) {
        out.push(grow(cur));
    }
    out
}

pub fn cover_ring(ring: &[LatLon], max: usize) -> Vec<BBox> {
    let b = BBox::around(ring.iter().copied());
    if ring.len() < 3 || b.is_empty() {
        return Vec::new();
    }
    let (north, east) = mapache_core::geodesy::degree_lengths(b.center().lat());
    let (h, w) = ((b.max.lat() - b.min.lat()) * north, (b.max.lon() - b.min.lon()) * east);
    let mut best = vec![b];
    let mut side = h.max(w) / 2.0;
    while side >= MIN_CELL {
        let boxes = cells(ring, &b, (h / side).ceil().max(1.0) as usize, (w / side).ceil().max(1.0) as usize);
        if boxes.len() > max {
            break;
        }
        best = boxes;
        side /= 2.0;
    }
    best
}

fn cells(ring: &[LatLon], b: &BBox, rows: usize, cols: usize) -> Vec<BBox> {
    let (y0, x0) = (b.min.lat(), b.min.lon());
    let (dy, dx) = ((b.max.lat() - y0) / rows as f64, (b.max.lon() - x0) / cols as f64);
    let at = |v: f64, v0: f64, d: f64, n: usize| if d > 0.0 { (((v - v0) / d).floor().max(0.0) as usize).min(n - 1) } else { 0 };
    let row = |y: f64| at(y, y0, dy, rows);
    let col = |x: f64| at(x, x0, dx, cols);
    let pts: Vec<[f64; 2]> = ring.iter().map(|p| [p.lon(), p.lat()]).collect();
    let edges = || (0..pts.len()).map(|i| (pts[i], pts[(i + 1) % pts.len()]));
    let mut on = vec![false; rows * cols];
    for (a, c) in edges() {
        let (ylo, yhi) = (a[1].min(c[1]), a[1].max(c[1]));
        for r in row(ylo)..=row(yhi) {
            let (xa, xb) = if a[1] == c[1] {
                (a[0], c[0])
            } else {
                let x_at = |y: f64| a[0] + (c[0] - a[0]) * (y - a[1]) / (c[1] - a[1]);
                (x_at(ylo.max(y0 + r as f64 * dy)), x_at(yhi.min(y0 + (r + 1) as f64 * dy)))
            };
            for k in col(xa.min(xb))..=col(xa.max(xb)) {
                on[r * cols + k] = true;
            }
        }
    }
    for r in 0..rows {
        let y = y0 + (r as f64 + 0.5) * dy;
        let mut xs: Vec<f64> = edges().filter(|(a, c)| (a[1] > y) != (c[1] > y)).map(|(a, c)| a[0] + (c[0] - a[0]) * (y - a[1]) / (c[1] - a[1])).collect();
        xs.sort_by(f64::total_cmp);
        for [from, to] in xs.as_chunks::<2>().0 {
            for k in col(*from)..=col(*to) {
                on[r * cols + k] = true;
            }
        }
    }
    let edge = |i: usize, n: usize, v0: f64, d: f64, end: f64| if i == n { end } else { v0 + i as f64 * d };
    let mut out: Vec<BBox> = Vec::new();
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    for r in 0..rows {
        let (s, n) = (edge(r, rows, y0, dy, b.max.lat()), edge(r + 1, rows, y0, dy, b.max.lat()));
        let mut next = Vec::new();
        let mut k = 0;
        while k < cols {
            if !on[r * cols + k] {
                k += 1;
                continue;
            }
            let first = k;
            while k < cols && on[r * cols + k] {
                k += 1;
            }
            let last = k - 1;
            let i = match open.iter().find(|o| (o.0, o.1) == (first, last)) {
                Some(&(_, _, i)) => {
                    out[i].max = LatLon::from_degrees(n, out[i].max.lon());
                    i
                }
                None => {
                    out.push(BBox::from_degrees(s, edge(first, cols, x0, dx, b.max.lon()), n, edge(last + 1, cols, x0, dx, b.max.lon())));
                    out.len() - 1
                }
            };
            next.push((first, last, i));
        }
        open = next;
    }
    out
}

pub fn simplify(line: &[LatLon], tolerance_m: f64) -> Vec<LatLon> {
    let mut line = line.to_vec();
    line.dedup();
    if tolerance_m <= 0.0 || line.len() < 3 {
        return line;
    }
    let plane = mapache_core::geodesy::Plane::new(line[line.len() / 2]);
    let xy: Vec<[f64; 2]> = line.iter().map(|&p| plane.to_plane(p)).collect();
    let mut keep = vec![false; line.len()];
    mapache_core::plane::simplify(&xy, tolerance_m, &mut keep);
    line.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corridor_is_covered() {
        let north = mapache_core::geodesy::degree_lengths(19.4).0;
        let line = [LatLon::from_degrees(19.40, -99.20), LatLon::from_degrees(19.43, -99.17), LatLon::from_degrees(19.43, -99.15)];
        let boxes = corridor_boxes(&line, 100.0);
        assert!(boxes.len() >= 8 && boxes.len() < 40, "{}", boxes.len());
        for w in line.windows(2) {
            for i in 0..=200 {
                let t = i as f64 / 200.0;
                let p = LatLon::from_degrees(w[0].lat() + (w[1].lat() - w[0].lat()) * t, w[0].lon() + (w[1].lon() - w[0].lon()) * t);
                let off = LatLon::from_degrees(p.lat() + 90.0 / north, p.lon());
                assert!(boxes.iter().any(|b| b.contains(p)) && boxes.iter().any(|b| b.contains(off)), "{p:?}");
            }
        }
        assert!(boxes.iter().all(|b| (b.max.lat() - b.min.lat()) * north < 1000.0));
    }

    #[test]
    fn a_ring_is_covered_whatever_its_shape() {
        let arc = |r0: f64, i: usize| {
            let a = i as f64 / 1500.0 * 300f64.to_radians();
            let r = r0 * (1.0 + 0.03 * (40.0 * a).sin());
            LatLon::from_degrees(19.4 + r * a.sin(), -99.1 + r * a.cos())
        };
        let mut ring: Vec<LatLon> = (0..=1500).map(|i| arc(0.02, i)).collect();
        ring.extend((0..=1500).rev().map(|i| arc(0.015, i)));
        let boxes = cover_ring(&ring, MAX_POLYGON_BOXES);
        assert!(boxes.len() > 4 && boxes.len() <= MAX_POLYGON_BOXES, "{}", boxes.len());
        let inside = (0..=1500).map(|i| {
            let (o, n) = (arc(0.02, i), arc(0.015, i));
            LatLon::from_degrees((o.lat() + n.lat()) / 2.0, (o.lon() + n.lon()) / 2.0)
        });
        for p in ring.iter().copied().chain(inside) {
            assert!(boxes.iter().any(|b| b.contains(p)), "{p:?} left out");
        }
        let area = |b: &BBox| (b.max.lat() - b.min.lat()) * (b.max.lon() - b.min.lon());
        let total: f64 = boxes.iter().map(area).sum();
        assert!(total < 0.6 * area(&BBox::around(ring.iter().copied())), "the boxes fill the bounds");
        assert!(!boxes.iter().any(|b| b.contains(LatLon::from_degrees(19.4, -99.1))));
    }

    #[test]
    fn a_rectangle_is_one_box_and_a_small_ring_its_bounds() {
        let square = [LatLon::from_degrees(19.40, -99.20), LatLon::from_degrees(19.40, -99.10), LatLon::from_degrees(19.50, -99.10), LatLon::from_degrees(19.50, -99.20)];
        assert_eq!(cover_ring(&square, 50), vec![BBox::around(square)]);
        let tiny = [LatLon::from_degrees(19.4, -99.2), LatLon::from_degrees(19.4001, -99.2), LatLon::from_degrees(19.4001, -99.1999)];
        assert_eq!(cover_ring(&tiny, 50), vec![BBox::around(tiny)]);
        assert!(cover_ring(&tiny[..2], 50).is_empty(), "not a ring");
    }

    #[test]
    fn simplifying_keeps_the_shape() {
        let mut line: Vec<LatLon> = (0..1000).map(|i| LatLon::from_degrees(19.4, -99.2 + i as f64 * 0.00001)).collect();
        line.push(LatLon::from_degrees(19.41, -99.19));
        let s = simplify(&line, 10.0);
        assert_eq!(s.len(), 3, "{s:?}");
        assert_eq!(s[2], line[1000]);
    }
}
