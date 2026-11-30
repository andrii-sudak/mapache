//! Downloading editable OSM data from Overpass (`out meta` keeps versions,
//! so the data can be edited and uploaded like an API download). Used for
//! polygons and for areas too big for the main API.

use std::io::BufReader;
use std::sync::Arc;

use mapache_core::{BBox, DataSet, LatLon};

use crate::osm_xml::{self, ReadStats};
use crate::progress::{CountingReader, Progress};

pub const DEFAULT_OVERPASS: &str = "https://overpass-api.de/api/interpreter";
/// Overpass gets slow with huge polygon filters; simplify rings to this.
const MAX_VERTICES: usize = 500;

/// Reduce a ring to at most `MAX_VERTICES` by dropping vertices that add
/// the least area. Removing a vertex can shrink the polygon slightly, so
/// the result is then grown by the largest removed deviation, which keeps
/// every original point inside (no data lost at the edges).
pub fn simplify_ring(ring: &[LatLon]) -> Vec<(f64, f64)> {
    use mapache_core::plane::{add, centroid, cross, len, mul, sub};
    let mut pts: Vec<[f64; 2]> = ring.iter().map(|p| [p.lat(), p.lon()]).collect();
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    // Twice the triangle a corner makes with its neighbours.
    let corner = |pts: &[[f64; 2]], i: usize| {
        let n = pts.len();
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        (cross(sub(b, a), sub(c, a)).abs(), len(sub(c, a)).max(1e-12))
    };
    let mut max_dev: f64 = 0.0;
    while pts.len() > MAX_VERTICES {
        let (i, (area, base)) = (0..pts.len()).map(|i| (i, corner(&pts, i))).min_by(|x, y| x.1 .0.total_cmp(&y.1 .0)).unwrap();
        max_dev = max_dev.max(area / base);
        pts.remove(i);
    }
    if max_dev > 0.0 {
        // Grow away from the centroid by the largest deviation.
        let c = centroid(&pts);
        for p in &mut pts {
            let d = sub(*p, c);
            *p = add(*p, mul(d, max_dev / len(d).max(1e-12)));
        }
    }
    pts.into_iter().map(|p| (p[0], p[1])).collect()
}

/// Public instances tried in order when one is overloaded.
const FALLBACKS: &[&str] = &[DEFAULT_OVERPASS, "https://overpass.kumi.systems/api/interpreter"];

fn run(endpoint: &str, query: &str, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let mut endpoints = vec![endpoint];
    endpoints.extend(FALLBACKS.iter().copied().filter(|e| *e != endpoint));
    let mut last = String::new();
    for ep in endpoints {
        progress.check()?;
        match crate::http::slow_agent().post(ep).send_form([("data", query)]) {
            Ok(resp) => {
                let counted = CountingReader::new(resp.into_body().into_reader(), progress.clone());
                return osm_xml::read_with(BufReader::with_capacity(1 << 16, counted), Some(progress)).and_then(failed_partway);
            }
            // Overloaded or down: try the next instance.
            Err(ureq::Error::StatusCode(code @ (429 | 502 | 503 | 504))) => {
                last = match code {
                    429 => "Overpass is busy (too many requests); try again in a minute".into(),
                    504 => "Overpass timed out; try a smaller area".into(),
                    _ => format!("Overpass is unavailable right now (HTTP {code}); try again later"),
                };
            }
            Err(ureq::Error::StatusCode(400)) => return Err("Overpass rejected the query (HTTP 400)".into()),
            Err(e) => last = format!("Overpass request failed: {e}"),
        }
    }
    Err(last)
}

/// Overpass reports errors met after it started answering (a timeout,
/// running out of memory) as `200 OK` with a `<remark> runtime error: …`
/// and whatever data it had: incomplete, so an error, and nothing of it
/// is kept (nor the area recorded as downloaded).
fn failed_partway((ds, stats): (DataSet, ReadStats)) -> Result<(DataSet, ReadStats), String> {
    match &stats.remark {
        Some(r) if r.contains("runtime error") => {
            let why = r.split_once("runtime error:").map_or(r.as_str(), |(_, w)| w).trim();
            Err(format!("Overpass stopped partway: {why}; try a smaller area"))
        }
        _ => Ok((ds, stats)),
    }
}

/// The same selection the OSM API's `/map` makes, for any area filter:
/// all nodes in the area, the ways using them (complete, so they can be
/// edited), and the relations that contain any of them — as references
/// only, without pulling in their whole geometry (a city boundary or a bus
/// route would otherwise drag in hundreds of thousands of nodes).
fn map_like_query(node_filters: &str) -> String {
    format!(
        "[out:xml][timeout:300];({node_filters})->.n;way(bn.n)->.w;(.w;>;)->.wn;(rel(bn.n);rel(bw.w);)->.r;(.n;.w;.wn;.r;);out meta;"
    )
}

/// The result of an Overpass QL query (it should print `out meta`, else
/// objects come without the versions editing needs). No download area is
/// recorded: a query brings matching objects, not everything there.
pub fn download_ql(endpoint: &str, ql: &str, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let (mut ds, stats) = run(endpoint, ql, progress)?;
    ds.bounds.clear();
    Ok((ds, stats))
}

/// The Overpass QL of a query in Mapache's search syntax, or the text
/// itself if it already is Overpass QL (`{{bbox}}` filled in, as in
/// overpass-turbo).
pub fn ql_for(query: &str, bbox: &BBox) -> Result<String, String> {
    let q = query.trim();
    let looks_ql = q.contains(';') || q.starts_with('[') || q.contains("{{bbox}}");
    if looks_ql {
        let bb = bbox.overpass();
        return Ok(q.replace("{{bbox}}", &bb));
    }
    Ok(mapache_core::query::Query::parse(q)?.to_overpass(bbox))
}

/// Everything inside the given polygons (outer rings; holes are ignored,
/// so their contents are downloaded too).
pub fn download_polygons(endpoint: &str, rings: &[&[LatLon]], progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    if rings.is_empty() {
        return Err("no polygon to download".into());
    }
    let mut filters = String::new();
    let mut bounds = BBox::EMPTY;
    for ring in rings {
        let pts = simplify_ring(ring);
        if pts.len() < 3 {
            continue;
        }
        let poly: Vec<String> = pts.iter().map(|(lat, lon)| format!("{lat:.6} {lon:.6}")).collect();
        filters.push_str(&format!("node(poly:\"{}\");", poly.join(" ")));
        ring.iter().for_each(|p| bounds.extend(*p));
    }
    let (mut ds, stats) = run(endpoint, &map_like_query(&filters), progress)?;
    ds.bounds.push(bounds);
    Ok((ds, stats))
}

/// Everything within `width_m` of lines (a GPS trace, a road to survey):
/// nodes near them, the ways through the corridor (also those without a
/// node in it), their nodes, and the relations of all that. `boxes`
/// records the corridor as download areas.
pub fn download_along(endpoint: &str, lines: &[&[LatLon]], width_m: f64, boxes: &[BBox], progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let mut around = String::new();
    for line in lines {
        let pts = crate::along::simplify(line, width_m / 3.0);
        if pts.is_empty() {
            continue;
        }
        let coords: Vec<String> = pts.iter().map(|p| format!("{:.6},{:.6}", p.lat(), p.lon())).collect();
        around.push_str(&format!("(around:{width_m:.0},{})", coords.join(",")));
        around.push('|');
    }
    if around.is_empty() {
        return Err("no line to download along".into());
    }
    let parts: Vec<&str> = around.trim_end_matches('|').split('|').collect();
    let nodes: String = parts.iter().map(|a| format!("node{a};")).collect();
    let ways: String = parts.iter().map(|a| format!("way{a};")).collect();
    let q = format!("[out:xml][timeout:300];({nodes})->.n;(way(bn.n);{ways})->.w;(.w;>;)->.wn;(rel(bn.n);rel(bw.w);)->.r;(.n;.w;.wn;.r;);out meta;");
    let (mut ds, stats) = run(endpoint, &q, progress)?;
    ds.bounds = boxes.to_vec();
    Ok((ds, stats))
}

/// Everything in a bounding box (for areas the main API refuses).
pub fn download_bbox(endpoint: &str, b: &BBox, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let bb = b.overpass();
    let (mut ds, stats) = run(endpoint, &map_like_query(&format!("node({bb});")), progress)?;
    ds.bounds.push(*b);
    Ok((ds, stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Overpass's answer when a query runs out of time: 200 OK, a
    /// remark, and the data it had.
    #[test]
    fn a_runtime_error_is_an_error() {
        let partial = r#"<?xml version="1.0" encoding="UTF-8"?>
<osm version="0.6" generator="Overpass API">
<note>The data included in this document is from www.openstreetmap.org.</note>
<meta osm_base="2026-11-23T10:00:00Z"/>
  <node id="1" lat="1" lon="2" version="1"/>
<remark> runtime error: Query timed out in &quot;query&quot; at line 1 after 301 seconds. </remark>
</osm>"#;
        let fine = r#"<osm version="0.6"><node id="1" lat="1" lon="2" version="1"/><remark> runtime remark: Timeout is 300 and maxsize is 536870912. </remark></osm>"#;
        let (server, h) = crate::upload::tests::fake_api(vec![(200, partial.into()), (200, fine.into())]);
        let endpoint = format!("{}/api/interpreter", server.web);
        let b = BBox::from_degrees(0.0, 1.0, 2.0, 3.0);
        let Err(e) = download_bbox(&endpoint, &b, &Progress::new(0)) else { panic!("a timed-out answer was taken") };
        assert_eq!(e, r#"Overpass stopped partway: Query timed out in "query" at line 1 after 301 seconds.; try a smaller area"#);
        let (ds, stats) = download_bbox(&endpoint, &b, &Progress::new(0)).unwrap();
        assert_eq!((stats.nodes, ds.bounds.len()), (1, 1), "a remark that isn't an error changes nothing");
        assert!(h.join().unwrap()[0].starts_with("POST /api/interpreter"));
    }

    #[test]
    fn simplified_ring_keeps_every_original_point_inside() {
        // A wobbly circle with 2000 vertices.
        let ring: Vec<LatLon> = (0..2000)
            .map(|i| {
                let a = i as f64 / 2000.0 * std::f64::consts::TAU;
                let r = 0.01 * (1.0 + 0.05 * (17.0 * a).sin());
                LatLon::from_degrees(19.4 + r * a.sin(), -99.1 + r * a.cos())
            })
            .collect();
        let s = simplify_ring(&ring);
        assert!(s.len() <= MAX_VERTICES);
        // (lat, lon) as x and y: even–odd doesn't mind which axis is which.
        let s: Vec<[f64; 2]> = s.iter().map(|&(la, lo)| [la, lo]).collect();
        assert!(ring.iter().all(|p| mapache_core::plane::ring_contains(&s, [p.lat(), p.lon()])));
    }
}
