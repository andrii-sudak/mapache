//! OSM API 0.6 client: downloading. Signing in is in `osm_auth`,
//! uploading in `upload`.

use std::io::BufReader;
use std::sync::{Arc, OnceLock};

use mapache_core::{BBox, DataSet, LatLon};

use crate::osm_auth::Server;
use crate::osm_xml::{self, ReadStats};
use crate::progress::{CountingReader, Progress};

pub const DEFAULT_API: &str = "https://api.openstreetmap.org/api/0.6";
static VERSION: OnceLock<&'static str> = OnceLock::new();

/// Says which version this program is, for the User-Agent and the
/// changesets' `created_by`: the binaries call it first thing with their
/// `MAPACHE_VERSION` (`build/version.rs`). It isn't built into this crate
/// because it follows the last commit: a build script watching git would
/// rebuild this crate, and all that depend on it, after every commit.
pub fn set_version(v: &'static str) {
    let _ = VERSION.set(v);
}

/// The version given to [`set_version`]; before it (tests, a library
/// user), the package's.
pub fn version() -> &'static str {
    VERSION.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Identifies the client to the OSM servers, as their usage policy asks,
/// and to the other services (taginfo, Nominatim, Wikimedia), with a way
/// to reach whoever built it when MAPACHE_CONTACT was set at build time
/// (`build.rs`): "Mapache/2026.11.24 (OpenStreetMap editor;
/// https://example.org/mapache)".
pub fn user_agent() -> String {
    format!("Mapache/{} (OpenStreetMap editor{})", version(), env!("MAPACHE_CONTACT_PART"))
}
/// The API refuses larger areas (square degrees).
pub const MAX_AREA: f64 = 0.25;

pub fn bbox_area(b: &BBox) -> f64 {
    (b.max.lat() - b.min.lat()) * (b.max.lon() - b.min.lon())
}

/// Download everything in `bbox` (GET /map).
pub fn download(api: &str, bbox: &BBox) -> Result<(DataSet, ReadStats), String> {
    download_with(api, bbox, &Progress::new(0))
}

const TOO_MANY: &str = "the OSM API refused the request: too many nodes in this area";

pub fn download_with(api: &str, bbox: &BBox, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    if bbox.is_empty() {
        return Err("empty area".into());
    }
    let area = bbox_area(bbox);
    if area > MAX_AREA {
        return Err(format!("area too large for the OSM API ({area:.3} > {MAX_AREA} square degrees); zoom in"));
    }
    let url = format!(
        "{api}/map?bbox={:.7},{:.7},{:.7},{:.7}",
        bbox.min.lon(),
        bbox.min.lat(),
        bbox.max.lon(),
        bbox.max.lat()
    );
    let resp = crate::http::slow_agent().get(&url).call().map_err(|e| match e {
        ureq::Error::StatusCode(400) => TOO_MANY.to_string(),
        ureq::Error::StatusCode(509) => "the OSM API limits download volume; try again later".to_string(),
        other => format!("download failed: {other}"),
    })?;
    let counted = CountingReader::new(resp.into_body().into_reader(), progress.clone());
    let reader = BufReader::with_capacity(1 << 16, counted);
    osm_xml::read_with(reader, Some(progress))
}

/// Where a download came from, for the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Api,
    Overpass,
}

/// Download an area the best way from `server`: its API for small areas;
/// on openstreetmap.org, Overpass when the area is larger than the API
/// allows or holds too many nodes. Other servers (the development one)
/// have no Overpass, so there only the API's limits apply.
pub fn download_area(server: &Server, bbox: &BBox, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats, Source), String> {
    if bbox_area(bbox) <= MAX_AREA {
        match download_with(&server.api(), bbox, progress) {
            Ok((ds, st)) => return Ok((ds, st, Source::Api)),
            Err(e) if e == TOO_MANY && server.overpass().is_some() => {}
            Err(e) => return Err(e),
        }
    }
    let Some(overpass) = server.overpass() else {
        return Err(no_overpass(server));
    };
    let (ds, st) = crate::overpass::download_boxes(&overpass, &[*bbox], progress)?;
    Ok((ds, st, Source::Overpass))
}

/// Everything inside polygons (outer rings; holes are ignored, so their
/// contents come too): on openstreetmap.org, everything in the boxes that
/// cover them ([`crate::cover::cover_ring`]) from Overpass. Servers
/// without Overpass give everything in the polygons' bounding box instead,
/// from the API. Either way a little more than the polygons, never less.
pub fn download_inside(server: &Server, rings: &[&[LatLon]], progress: &Arc<Progress>) -> Result<(DataSet, ReadStats, Source), String> {
    if let Some(overpass) = server.overpass() {
        let each = (crate::cover::MAX_POLYGON_BOXES / rings.len().max(1)).max(1);
        let boxes: Vec<BBox> = rings.iter().flat_map(|r| crate::cover::cover_ring(r, each)).collect();
        if boxes.is_empty() {
            return Err("no polygon to download".into());
        }
        let (ds, st) = crate::overpass::download_boxes(&overpass, &boxes, progress)?;
        return Ok((ds, st, Source::Overpass));
    }
    let b = BBox::around(rings.iter().flat_map(|r| r.iter().copied()));
    if bbox_area(&b) > MAX_AREA {
        return Err(no_overpass(server));
    }
    let (ds, st) = download_with(&server.api(), &b, progress)?;
    Ok((ds, st, Source::Api))
}

/// Everything within `width_m` of lines, as the boxes of their corridors
/// ([`crate::cover::corridor_boxes`]): in one Overpass query on
/// openstreetmap.org; elsewhere from the API, one box after another.
pub fn download_along(server: &Server, lines: &[&[LatLon]], width_m: f64, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats, Source), String> {
    let boxes: Vec<BBox> = lines.iter().flat_map(|l| crate::cover::corridor_boxes(l, width_m)).collect();
    if boxes.is_empty() {
        return Err("no line to download along".into());
    }
    if let Some(overpass) = server.overpass() {
        let (ds, st) = crate::overpass::download_boxes(&overpass, &boxes, progress)?;
        return Ok((ds, st, Source::Overpass));
    }
    if boxes.len() > crate::cover::MAX_API_BOXES {
        return Err(format!("too long for the OSM API ({} requests); use a narrower corridor or a shorter line", boxes.len()));
    }
    let mut ds = DataSet::new();
    let mut stats = ReadStats::default();
    for b in &boxes {
        progress.check()?;
        let (part, st) = download_with(&server.api(), b, progress)?;
        ds.merge(&part);
        stats.nodes += st.nodes;
        stats.ways += st.ways;
        stats.relations += st.relations;
    }
    ds.server = Some(server.web.clone());
    Ok((ds, stats, Source::Api))
}

/// What [`download_objects`] brought: the objects, and of those asked
/// for, the ones the server has deleted (with their last version: their
/// history is there) and the ones it never had.
pub struct Objects {
    /// Without the deleted ones asked for ([`DataSet::merge_live`]).
    pub ds: DataSet,
    pub deleted: Vec<(mapache_core::OsmId, u32)>,
    pub missing: Vec<mapache_core::OsmId>,
}

/// Objects by id (JOSM's "Download object"): nodes, ways with their
/// nodes, relations with their members when `members` (else members as
/// placeholders), with `levels` the members of member relations too,
/// that many levels down ([`download_down`]), and when `referrers` the ways
/// and relations that use them; a handful of requests whatever the count
/// ([`download_missing`]). The ids the server doesn't have (deleted
/// there, or never there) are said, not added: the others still come.
pub fn download_objects(server: &Server, ids: &[mapache_core::OsmId], members: bool, levels: usize, referrers: bool) -> Result<Objects, String> {
    use mapache_core::OsmType;
    let rels: Vec<mapache_core::OsmId> = if members { ids.iter().filter(|i| i.kind == OsmType::Relation).copied().collect() } else { Vec::new() };
    let (got, gone) = if levels > 0 && !rels.is_empty() { download_down(server, ids, levels)? } else { download_missing(server, ids, &rels)? };
    // Of those asked: never there (404), or deleted there (a list
    // answers those as their last version, visible="false").
    let missing: Vec<mapache_core::OsmId> = ids.iter().copied().filter(|id| gone.contains(id)).collect();
    let deleted: Vec<(mapache_core::OsmId, u32)> = ids.iter().filter_map(|&id| got.find(id).map(|p| got.meta(p)).filter(|m| m.is_deleted()).map(|m| (id, m.version))).collect();
    let mut ds = DataSet::new();
    ds.merge_live(&got);
    if referrers {
        let found: Vec<mapache_core::OsmId> = ids.iter().copied().filter(|id| !missing.contains(id) && !deleted.iter().any(|(d, _)| d == id)).collect();
        if !found.is_empty() {
            ds.merge(&download_referrers(server, &found)?);
        }
    }
    ds.server = Some(server.web.clone());
    Ok(Objects { ds, deleted, missing })
}

/// The missing members of a relation, by id (see
/// `DataSet::missing_members`): nodes, ways with their nodes, and
/// relations (whose own members stay placeholders, as in JOSM). A handful
/// of requests whatever the count: the API's multi-fetch calls
/// (/nodes?nodes=, /ways?ways=, /relations?relations=) take lists of ids.
/// Returns the objects and the ids the server doesn't have.
///
/// `then`: relations among `ids` whose own missing members come next,
/// once they are loaded (the routes of a route master).
pub fn download_missing(server: &Server, ids: &[mapache_core::OsmId], then: &[mapache_core::OsmId]) -> Result<(DataSet, Vec<mapache_core::OsmId>), String> {
    let (mut ds, mut gone) = download_latest(server, ids)?;
    let mut more: Vec<mapache_core::OsmId> = Vec::new();
    for r in then.iter().filter_map(|id| ds.find_relation(id.id)) {
        for id in ds.missing_members(r) {
            if !more.contains(&id) {
                more.push(id);
            }
        }
    }
    if !more.is_empty() {
        let (part, g) = download_latest(server, &more)?;
        ds.merge(&part);
        gone.extend(g);
    }
    Ok((ds, gone))
}

/// At most this many objects are fetched down a relation's relations
/// ([`download_down`]): more is an area's worth, better downloaded as one.
/// The Download Objects window's (i) says the number.
pub const MAX_DOWN: usize = 50_000;

/// `ids` with the members of their relations, and those of member
/// relations `levels` levels further down (1: the children's members; a
/// superrelation whole once deep enough; `usize::MAX`, all the way down),
/// deeper ones as placeholders. A handful of requests per level; each
/// relation looked at once, so a loop of relations ends. Errs past
/// [`MAX_DOWN`] objects. Returns the objects and the ids the server
/// doesn't have.
pub fn download_down(server: &Server, ids: &[mapache_core::OsmId], levels: usize) -> Result<(DataSet, Vec<mapache_core::OsmId>), String> {
    use mapache_core::Prim;
    let (mut ds, mut gone) = download_latest(server, ids)?;
    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let mut fetched = 0;
    // The asked relations' members, then one round per level below.
    for _ in 0..=levels {
        // The members missing from the relations loaded since last time
        // (those still placeholders wait until they come).
        let mut more: Vec<mapache_core::OsmId> = Vec::new();
        let mut wanted = std::collections::HashSet::new();
        for r in ds.relation_indices().collect::<Vec<_>>() {
            let p = Prim::Relation(r);
            if !ds.is_live(p) || !seen.insert(ds.osm_id(p).id) {
                continue;
            }
            more.extend(ds.missing_members(r).into_iter().filter(|id| !gone.contains(id) && wanted.insert(*id)));
        }
        if more.is_empty() {
            break;
        }
        fetched += more.len();
        if fetched > MAX_DOWN {
            return Err(format!("More than {n} objects down these relations. Download their area instead", n = MAX_DOWN));
        }
        let (part, g) = download_latest(server, &more)?;
        ds.merge(&part);
        gone.extend(g);
    }
    Ok((ds, gone))
}

/// At most this many members are fetched to complete relations after an
/// area download (beyond it, the relations with fewest missing go first).
pub const MAX_COMPLETE: usize = 10_000;

/// Fetch the members `ds`'s relations lack (a route master's routes
/// whole), so they come complete. Boundaries are left as they are: an
/// administrative area can span a country. `overpass`: in one Overpass
/// query when the server has one (openstreetmap.org), else in batches
/// from the API. Returns how many relations were completed and how many
/// were left (too many members to fetch). `progress`: cancelling, and the
/// Overpass instance asked.
pub fn complete_relations(server: &Server, ds: &mut DataSet, overpass: bool, progress: &Arc<Progress>) -> Result<(usize, usize), String> {
    use mapache_core::Prim;
    // (relations to fetch whole: it and a route master's routes, its
    // missing members, routes to fill once loaded)
    type Wanted = (Vec<i64>, Vec<mapache_core::OsmId>, Vec<mapache_core::OsmId>);
    let mut wanted: Vec<Wanted> = ds
        .relation_indices()
        .filter(|&r| ds.is_live(Prim::Relation(r)) && ds.tag(Prim::Relation(r), "type") != Some("boundary"))
        .map(|r| {
            let p = Prim::Relation(r);
            let (ids, then) = ds.members_to_download(r);
            let mut whole = vec![ds.osm_id(p).id];
            if ds.tag(p, "type") == Some("route_master") {
                whole.extend(ds.relation(r).members.iter().filter(|m| matches!(m.prim, Prim::Relation(_))).map(|m| ds.osm_id(m.prim).id));
            }
            (whole, ids, then)
        })
        .filter(|(_, ids, _)| !ids.is_empty())
        .collect();
    wanted.sort_by_key(|(_, ids, _)| ids.len());
    let (mut ids, mut then, mut rels): (Vec<mapache_core::OsmId>, Vec<mapache_core::OsmId>, Vec<i64>) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen = std::collections::HashSet::new();
    let (mut done, mut left) = (0, 0);
    for (whole, want, routes) in wanted {
        if ids.len() + want.len() > MAX_COMPLETE {
            left += 1;
            continue;
        }
        done += 1;
        rels.extend(whole.into_iter().filter(|&id| id > 0));
        ids.extend(want.into_iter().filter(|id| seen.insert(*id)));
        then.extend(routes);
    }
    if let (true, Some(endpoint), false) = (overpass, server.overpass(), rels.is_empty()) {
        // The relations, their members and the nodes of member ways; if
        // Overpass is busy or down, the API below.
        match crate::overpass::download_ql(&endpoint, &complete_ql(&rels), progress) {
            Ok((part, _)) => {
                ds.merge(&part);
                return Ok((done, left));
            }
            Err(e) if progress.is_cancelled() => return Err(e),
            Err(_) => {}
        }
    }
    progress.check()?;
    if !ids.is_empty() {
        let (part, _) = download_missing(server, &ids, &then)?;
        ds.merge(&part);
    }
    Ok((done, left))
}

/// The Overpass query for relations whole: them, their members and the
/// nodes of member ways.
fn complete_ql(rels: &[i64]) -> String {
    let mut rels = rels.to_vec();
    rels.sort_unstable();
    rels.dedup();
    let list: Vec<String> = rels.iter().map(i64::to_string).collect();
    format!("[out:xml][timeout:120];rel(id:{})->.r;(.r;.r>;);out meta;", list.join(","))
}

/// The server's current version of objects, by id: nodes, ways with
/// their nodes, relations (members as placeholders), in a handful of
/// requests (as [`download_missing`]). Also the ids the server no longer
/// has (deleted there, or never there), for an update of the selection.
pub fn download_latest(server: &Server, ids: &[mapache_core::OsmId]) -> Result<(DataSet, Vec<mapache_core::OsmId>), String> {
    use mapache_core::OsmType;
    let api = server.api();
    let mut ds = DataSet::new();
    let of = |k: OsmType| -> Vec<i64> { ids.iter().filter(|i| i.kind == k).map(|i| i.id).collect() };
    let mut gone = fetch_many(&api, OsmType::Way, &of(OsmType::Way), &mut ds)?;
    // The nodes of those ways (not those of child relations: one level).
    let mut nodes = of(OsmType::Node);
    for id in placeholder_nodes(&ds) {
        if !nodes.contains(&id) {
            nodes.push(id);
        }
    }
    gone.extend(fetch_many(&api, OsmType::Relation, &of(OsmType::Relation), &mut ds)?);
    gone.extend(fetch_many(&api, OsmType::Node, &nodes, &mut ds)?);
    ds.server = Some(server.web.clone());
    Ok((ds, gone))
}

/// The ways and relations that use some objects (JOSM's "Download
/// parent ways/relations"): for a node its ways and relations, for a way
/// or relation the relations it is in (GET /node/{id}/ways, …/relations).
/// Ways come with their nodes; relations with their members as
/// placeholders. One request per object and kind, plus the nodes.
pub fn download_referrers(server: &Server, ids: &[mapache_core::OsmId]) -> Result<DataSet, String> {
    use mapache_core::OsmType;
    let api = server.api();
    let mut ds = DataSet::new();
    for id in ids.iter().filter(|i| i.id > 0) {
        let kinds: &[&str] = if id.kind == OsmType::Node { &["ways", "relations"] } else { &["relations"] };
        for k in kinds {
            if let Some(part) = fetch(&format!("{api}/{}/{}/{k}", id.kind.name(), id.id))? {
                ds.merge(&part);
            }
        }
    }
    let nodes = placeholder_nodes(&ds);
    fetch_many(&api, OsmType::Node, &nodes, &mut ds)?;
    ds.server = Some(server.web.clone());
    Ok(ds)
}

/// Objects of one type by id, merged into `ds`, a few hundred per request.
/// The API answers 404 to a whole list when one id never existed; such a
/// list is asked again in halves, down to the missing ids, so a few bad
/// ids among many cost a few requests, not one per id. Returns those
/// missing. (Deleted ones come, as their last version, deleted.)
fn fetch_many(api: &str, kind: mapache_core::OsmType, ids: &[i64], ds: &mut DataSet) -> Result<Vec<mapache_core::OsmId>, String> {
    let mut gone = Vec::new();
    for chunk in ids.chunks(200) {
        fetch_list(api, kind, chunk, ds, &mut gone)?;
    }
    Ok(gone)
}

fn fetch_list(api: &str, kind: mapache_core::OsmType, ids: &[i64], ds: &mut DataSet, gone: &mut Vec<mapache_core::OsmId>) -> Result<(), String> {
    let name = kind.name();
    let list: Vec<String> = ids.iter().map(i64::to_string).collect();
    match fetch(&format!("{api}/{name}s?{name}s={}", list.join(",")))? {
        Some(part) => {
            ds.merge(&part);
        }
        None if ids.len() == 1 => gone.push(mapache_core::OsmId { kind, id: ids[0] }),
        None => {
            let (a, b) = ids.split_at(ids.len() / 2);
            fetch_list(api, kind, a, ds, gone)?;
            fetch_list(api, kind, b, ds, gone)?;
        }
    }
    Ok(())
}

/// The objects at an API address; None when the server has none there
/// (404, or 410: deleted).
fn fetch(url: &str) -> Result<Option<DataSet>, String> {
    match crate::http::slow_agent().get(url).call() {
        Ok(resp) => Ok(Some(osm_xml::read_with(BufReader::new(resp.into_body().into_reader()), None)?.0)),
        Err(ureq::Error::StatusCode(404 | 410)) => Ok(None),
        Err(e) => Err(format!("download failed: {e}")),
    }
}

/// The ids of the nodes `ds`'s ways name but don't have, each once.
fn placeholder_nodes(ds: &DataSet) -> Vec<i64> {
    let mut nodes = Vec::new();
    for w in ds.way_indices() {
        for &n in &ds.way(w).nodes {
            let m = &ds.node(n).meta;
            if m.is_incomplete() && !nodes.contains(&m.id) {
                nodes.push(m.id);
            }
        }
    }
    nodes
}

fn no_overpass(server: &Server) -> String {
    format!("area too large for the API of the {} (at most {MAX_AREA} square degrees; it has no Overpass for larger ones); download a smaller area", server.name)
}

#[cfg(test)]
mod tests {

    #[test]
    fn user_agent_says_who_to_reach() {
        let contact = env!("MAPACHE_CONTACT_PART");
        let ua = user_agent();
        assert!(ua.starts_with("Mapache/") && ua.ends_with(&format!("(OpenStreetMap editor{contact})")), "{ua}");
        eprintln!("{ua}");
    }

    use super::*;

    #[test]
    fn only_openstreetmap_org_has_overpass() {
        assert!(Server::live().overpass().is_some());
        assert!(Server::dev().overpass().is_none());
    }

    #[test]
    fn large_areas_fail_on_the_dev_server_without_asking_it() {
        let big = BBox::from_degrees(19.0, -99.5, 20.0, -98.5);
        let Err(e) = download_area(&Server::dev(), &big, &Progress::new(0)) else { panic!("downloaded") };
        assert!(e.contains("development server") && e.contains("no Overpass"), "{e}");
        let ring = [big.min, LatLon::from_degrees(19.0, -98.5), big.max];
        let Err(e) = download_inside(&Server::dev(), &[&ring], &Progress::new(0)) else { panic!("downloaded") };
        assert!(e.contains("no Overpass"), "{e}");
    }

    #[test]
    fn referrers_of_a_node_with_the_ways_nodes() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            (200, xml(r#"<way id="10" version="2"><nd ref="1"/><nd ref="2"/><tag k="highway" v="footway"/></way>"#)),
            (200, xml(r#"<relation id="5" version="1"><member type="way" ref="10" role=""/></relation>"#)),
            (200, xml(r#"<node id="1" version="1" lat="1" lon="1"/><node id="2" version="1" lat="2" lon="2"/>"#)),
        ]);
        let ds = download_referrers(&server, &["n1".parse().unwrap()]).unwrap();
        let w = ds.find_way(10).unwrap();
        assert!(ds.way(w).nodes.iter().all(|&n| !ds.node(n).meta.is_incomplete()), "the way comes whole");
        assert!(ds.find_relation(5).is_some());
        let seen = h.join().unwrap();
        assert!(seen[0].starts_with("GET /api/0.6/node/1/ways") && seen[1].starts_with("GET /api/0.6/node/1/relations"), "{seen:?}");
        assert!(seen[2].starts_with("GET /api/0.6/nodes?nodes=1,2"), "{}", seen[2]);
    }

    #[test]
    fn whole_relations_in_one_overpass_query() {
        assert_eq!(complete_ql(&[7, 3, 7]), "[out:xml][timeout:120];rel(id:3,7)->.r;(.r;.r>;);out meta;");
    }

    #[test]
    fn relations_completed_after_an_area_but_not_boundaries() {
        use mapache_core::{Member, Meta, Prim};
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            (200, xml(r#"<way id="10" version="1"><nd ref="1"/><nd ref="2"/></way>"#)),
            (200, xml(r#"<node id="1" version="1" lat="0" lon="0"/><node id="2" version="1" lat="1" lon="1"/>"#)),
        ]);
        // What an area brought: a route lacking way 10, a boundary lacking way 20.
        let mut ds = DataSet::new();
        let w10 = ds.load_way_ref(10);
        let w20 = ds.load_way_ref(20);
        let route = ds.make_tags([("type", "route")]);
        let boundary = ds.make_tags([("type", "boundary")]);
        let role = ds.intern("");
        ds.load_relation(Meta { id: 5, version: 1, ..Default::default() }, route, vec![Member { prim: Prim::Way(w10), role }]);
        ds.load_relation(Meta { id: 6, version: 1, ..Default::default() }, boundary, vec![Member { prim: Prim::Way(w20), role }]);
        ds.finish_load();
        assert_eq!(complete_relations(&server, &mut ds, true, &Progress::new(0)).unwrap(), (1, 0), "no Overpass on this server: the API");
        let r5 = ds.find_relation(5).unwrap();
        assert!(ds.missing_members(r5).is_empty(), "the route came whole");
        let r6 = ds.find_relation(6).unwrap();
        assert_eq!(ds.missing_members(r6).len(), 1, "the boundary stays as it was");
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().to_string()).collect();
        assert_eq!(urls, ["GET /api/0.6/ways?ways=10 HTTP/1.1", "GET /api/0.6/nodes?nodes=1,2 HTTP/1.1"]);
    }

    #[test]
    fn a_route_masters_routes_then_their_members() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            (200, xml(r#"<relation id="21" version="1"><member type="way" ref="10" role=""/><member type="node" ref="3" role="stop"/></relation>"#)),
            (200, xml(r#"<way id="10" version="1"><nd ref="1"/><nd ref="2"/></way>"#)),
            (200, xml(r#"<node id="3" version="1" lat="0" lon="0"/><node id="1" version="1" lat="1" lon="1"/><node id="2" version="1" lat="2" lon="2"/>"#)),
        ]);
        let r21: mapache_core::OsmId = "r21".parse().unwrap();
        let (ds, gone) = download_missing(&server, &[r21], &[r21]).unwrap();
        assert!(gone.is_empty());
        let r = ds.find_relation(21).unwrap();
        assert!(ds.missing_members(r).is_empty(), "the route came whole");
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().to_string()).collect();
        assert_eq!(urls, ["GET /api/0.6/relations?relations=21 HTTP/1.1", "GET /api/0.6/ways?ways=10 HTTP/1.1", "GET /api/0.6/nodes?nodes=3,1,2 HTTP/1.1"]);
    }

    #[test]
    fn a_superrelation_whole_down_its_relations_and_a_loop_ends() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            (200, xml(r#"<relation id="1" version="1"><member type="relation" ref="2" role=""/><member type="relation" ref="3" role=""/></relation>"#)),
            // 3 has 1 among its members: a loop, looked at once.
            (200, xml(r#"<relation id="2" version="1"><member type="way" ref="10" role=""/></relation><relation id="3" version="1"><member type="relation" ref="1" role=""/><member type="node" ref="4" role=""/></relation>"#)),
            (200, xml(r#"<way id="10" version="1"><nd ref="1"/><nd ref="2"/></way>"#)),
            (200, xml(r#"<node id="4" version="1" lat="0" lon="0"/><node id="1" version="1" lat="1" lon="1"/><node id="2" version="1" lat="2" lon="2"/>"#)),
        ]);
        let ids: Vec<mapache_core::OsmId> = vec!["r1".parse().unwrap()];
        let got = download_objects(&server, &ids, true, 5, false).unwrap();
        let ds = &got.ds;
        for id in [1, 2, 3] {
            let r = ds.find_relation(id).unwrap();
            assert!(ds.missing_members(r).is_empty(), "r{id} came whole");
        }
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().to_string()).collect();
        assert_eq!(urls, ["GET /api/0.6/relations?relations=1 HTTP/1.1", "GET /api/0.6/relations?relations=2,3 HTTP/1.1", "GET /api/0.6/ways?ways=10 HTTP/1.1", "GET /api/0.6/nodes?nodes=4,1,2 HTTP/1.1"]);
    }

    #[test]
    fn sublevels_stop_where_asked() {
        // r1 > r2 > r3 > w10; one sublevel: r2's members (r3) come, r3's
        // stay placeholders.
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            (200, xml(r#"<relation id="1" version="1"><member type="relation" ref="2" role=""/></relation>"#)),
            (200, xml(r#"<relation id="2" version="1"><member type="relation" ref="3" role=""/></relation>"#)),
            (200, xml(r#"<relation id="3" version="1"><member type="way" ref="10" role=""/></relation>"#)),
        ]);
        let got = download_objects(&server, &["r1".parse().unwrap()], true, 1, false).unwrap();
        let ds = &got.ds;
        let r = |id| ds.find_relation(id).unwrap();
        assert!(ds.missing_members(r(1)).is_empty() && ds.missing_members(r(2)).is_empty());
        assert_eq!(ds.missing_members(r(3)), ["w10".parse().unwrap()], "one level down only");
        assert_eq!(h.join().unwrap().len(), 3);
    }

    #[test]
    fn objects_by_id_the_deleted_and_missing_said_not_stopping_the_rest() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            // /ways?ways=10,11: 11 never existed → in halves
            (404, String::new()),
            (200, xml(r#"<way id="10" version="1"><nd ref="1"/></way>"#)),
            (404, String::new()),
            // /relations?relations=5, then its member way and nodes
            (200, xml(r#"<relation id="5" version="1"><member type="way" ref="20" role=""/></relation>"#)),
            // /nodes?nodes=3,1: 3 deleted there, at version 2
            (200, xml(r#"<node id="3" version="2" visible="false"/><node id="1" version="1" lat="1" lon="1"/>"#)),
            (200, xml(r#"<way id="20" version="1"><nd ref="2"/></way>"#)),
            (200, xml(r#"<node id="2" version="1" lat="2" lon="2"/>"#)),
            // The way's parents: /way/10/relations
            (200, xml(r#"<relation id="6" version="1"><member type="way" ref="10" role=""/></relation>"#)),
            // The relation's: /relation/5/relations
            (200, xml("")),
        ]);
        let ids: Vec<mapache_core::OsmId> = ["w10", "w11", "r5", "n3"].iter().map(|s| s.parse().unwrap()).collect();
        let got = download_objects(&server, &ids, true, 0, true).unwrap();
        assert_eq!(got.missing, ["w11".parse().unwrap()], "never there");
        assert_eq!(got.deleted, [("n3".parse().unwrap(), 2)], "deleted there, with its last version");
        let ds = &got.ds;
        assert!(ds.find_node(3).is_none(), "a deleted one isn't added");
        let w20 = ds.find_way(20).unwrap();
        assert!(ds.way(w20).nodes.iter().all(|&n| ds.node(n).meta.is_live()), "the relation's members came");
        assert!(ds.find_relation(6).is_some_and(|r| ds.relation(r).meta.is_live()), "and the way's parent");
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().to_string()).collect();
        assert_eq!(urls[..3], ["GET /api/0.6/ways?ways=10,11 HTTP/1.1", "GET /api/0.6/ways?ways=10 HTTP/1.1", "GET /api/0.6/ways?ways=11 HTTP/1.1"]);
        assert_eq!(urls[7..], ["GET /api/0.6/way/10/relations HTTP/1.1", "GET /api/0.6/relation/5/relations HTTP/1.1"], "parents only of those found");
    }

    #[test]
    fn a_list_with_a_missing_id_is_asked_again_in_halves() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let nodes = |ids: &[i64]| xml(&ids.iter().map(|i| format!(r#"<node id="{i}" version="1" lat="0" lon="0"/>"#)).collect::<String>());
        // Node 6 never existed.
        let (server, h) = crate::upload::tests::fake_api(vec![(404, String::new()), (200, nodes(&[1, 2, 3, 4])), (404, String::new()), (404, String::new()), (200, nodes(&[5])), (404, String::new()), (200, nodes(&[7, 8]))]);
        let ids: Vec<mapache_core::OsmId> = (1..=8).map(|i| mapache_core::OsmId { kind: mapache_core::OsmType::Node, id: i }).collect();
        let (ds, gone) = download_latest(&server, &ids).unwrap();
        assert_eq!(gone, ["n6".parse().unwrap()]);
        assert!([1, 2, 3, 4, 5, 7, 8].iter().all(|&i| ds.find_node(i).is_some()));
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().trim_start_matches("GET /api/0.6/nodes?nodes=").trim_end_matches(" HTTP/1.1").to_string()).collect();
        assert_eq!(urls, ["1,2,3,4,5,6,7,8", "1,2,3,4", "5,6,7,8", "5,6", "5", "6", "7,8"], "7 requests, not 9");
    }

    #[test]
    fn missing_members_in_few_requests() {
        let xml = |body: &str| format!(r#"<osm version="0.6">{body}</osm>"#);
        let (server, h) = crate::upload::tests::fake_api(vec![
            // /ways?ways=10,11: 11 never existed → in halves
            (404, String::new()),
            (200, xml(r#"<way id="10" version="2"><nd ref="1"/><nd ref="2"/></way>"#)),
            (404, String::new()),
            // /relations?relations=5
            (200, xml(r#"<relation id="5" version="1"><member type="node" ref="99" role=""/></relation>"#)),
            // /nodes?nodes=3,1,2: the asked node, then the way's
            (200, xml(r#"<node id="3" version="1" lat="0" lon="0"/><node id="1" version="1" lat="1" lon="1"/><node id="2" version="1" lat="2" lon="2"/>"#)),
        ]);
        let ids: Vec<mapache_core::OsmId> = ["w10", "w11", "r5", "n3"].iter().map(|s| s.parse().unwrap()).collect();
        let (ds, gone) = download_missing(&server, &ids, &[]).unwrap();
        assert_eq!(gone, ["w11".parse().unwrap()]);
        let w = ds.find_way(10).unwrap();
        assert!(ds.way(w).nodes.iter().all(|&n| ds.node(n).meta.is_live()), "way nodes downloaded");
        assert!(ds.find_relation(5).is_some_and(|r| ds.relation(r).meta.is_live()));
        assert!(ds.node(ds.find_node(99).unwrap()).meta.is_incomplete(), "child relation members stay placeholders");
        let urls: Vec<String> = h.join().unwrap().iter().map(|r| r.lines().next().unwrap().to_string()).collect();
        assert_eq!(urls, [
            "GET /api/0.6/ways?ways=10,11 HTTP/1.1",
            "GET /api/0.6/ways?ways=10 HTTP/1.1",
            "GET /api/0.6/ways?ways=11 HTTP/1.1",
            "GET /api/0.6/relations?relations=5 HTTP/1.1",
            "GET /api/0.6/nodes?nodes=3,1,2 HTTP/1.1",
        ]);
    }
}
