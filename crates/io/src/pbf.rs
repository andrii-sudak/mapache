//! OSM PBF reader (`.osm.pbf`).
//!
//! Blobs are decompressed and decoded in parallel (rayon), in batches to
//! bound memory; elements are then inserted in file order on one thread,
//! because string interning and id lookups are shared state.

use std::path::Path;

use mapache_core::{flags, BBox, DataSet, LatLon, Member, Meta, Prim, Sym, Tags};
use osmpbf::{BlobDecode, BlobReader, Element, RelMemberType};
use rayon::prelude::*;

use std::sync::Arc;

use crate::osm_xml::{check_version, ReadStats};
use crate::progress::{CountingReader, Phase, Progress};

const BATCH: usize = 16;

pub fn read_file(path: &Path) -> Result<(DataSet, ReadStats), String> {
    read_file_with(path, &Progress::new(0))
}

/// Read with progress (bytes of the file) and cancellation.
pub fn read_file_with(path: &Path, progress: &Arc<Progress>) -> Result<(DataSet, ReadStats), String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    progress.total.store(file.metadata().map(|m| m.len()).unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
    let counted = CountingReader::new(file, progress.clone());
    let reader = BlobReader::new(std::io::BufReader::with_capacity(1 << 20, counted));
    let t0 = std::time::Instant::now();
    let mut ds = DataSet::new();
    // PBF headers carry no counts. Extracts hold ~8-13 bytes per node and
    // ~5-8 nodes per way. Reserve for the dense end: untouched capacity is
    // only virtual memory, while growing a 5 GB vector copies it. Where the
    // system won't give that much at once, less (the rest grows as read).
    let bytes = progress.total.load(std::sync::atomic::Ordering::Relaxed) as usize;
    let mut nodes = bytes / 8;
    while !ds.reserve(nodes, nodes / 4, nodes / 300) && nodes > 1 << 20 {
        nodes /= 2;
    }
    let mut stats = ReadStats::default();
    let mut batch = Vec::with_capacity(BATCH);
    let mut blobs = reader.into_iter();
    loop {
        batch.clear();
        for b in blobs.by_ref().take(BATCH) {
            batch.push(b.map_err(|e| e.to_string())?);
        }
        if batch.is_empty() {
            break;
        }
        progress.check()?;
        let decoded: Vec<_> = batch.par_iter().map(|b| b.decode()).collect();
        for d in decoded {
            match d.map_err(|e| e.to_string())? {
                BlobDecode::OsmHeader(h) => {
                    if let Some(b) = h.bbox() {
                        ds.bounds.push(BBox::from_degrees(
                            b.top.min(b.bottom),
                            b.left,
                            b.top.max(b.bottom),
                            b.right,
                        ));
                    }
                    for f in h.required_features() {
                        if !matches!(f.as_str(), "OsmSchema-V0.6" | "DenseNodes" | "HistoricalInformation") {
                            return Err(format!("PBF uses an unsupported feature: {f}"));
                        }
                    }
                }
                BlobDecode::OsmData(block) => {
                    // Resolve way node refs on all cores first: nodes are
                    // complete by the time ways arrive, so lookups only read.
                    let ways: Vec<osmpbf::Way<'_>> = block
                        .elements()
                        .filter_map(|e| if let Element::Way(w) = e { Some(w) } else { None })
                        .collect();
                    let resolved: Vec<Vec<Option<mapache_core::NodeIdx>>> = {
                        let ds = &ds;
                        ways.par_iter().map(|w| w.refs().map(|r| ds.find_node(r)).collect()).collect()
                    };
                    let mut resolved = resolved.into_iter();
                    for el in block.elements() {
                        match el {
                            Element::Way(w) => {
                                let refs = resolved.next().unwrap_or_default();
                                insert_way(&mut ds, &mut stats, &w, refs)?;
                            }
                            other => insert(&mut ds, &mut stats, other)?,
                        }
                    }
                }
                BlobDecode::Unknown(_) => {}
            }
        }
    }
    if std::env::var_os("MAPACHE_TIMING").is_some() {
        eprintln!("  read {:?}", t0.elapsed());
    }
    progress.set_phase(Phase::Indexing);
    stats.incomplete = ds.node_indices().filter(|&n| ds.node(n).meta.is_incomplete()).count()
        + ds.way_indices().filter(|&w| ds.way(w).meta.is_incomplete()).count()
        + ds.relation_indices().filter(|&r| ds.relation(r).meta.is_incomplete()).count();
    ds.finish_load();
    Ok((ds, stats))
}

fn tags<'a>(ds: &mut DataSet, it: impl Iterator<Item = (&'a str, &'a str)>) -> Tags {
    it.map(|(k, v)| (ds.intern(k), ds.intern(v))).collect::<Vec<_>>().into_boxed_slice()
}

fn meta(ds: &mut DataSet, id: i64, info: Option<osmpbf::Info<'_>>) -> Result<Meta, String> {
    let mut m = Meta { id, ..Default::default() };
    if let Some(i) = info {
        m.version = check_version(id, i.version().unwrap_or(0).max(0) as u64)?;
        m.changeset = i.changeset().unwrap_or(0).max(0) as u32;
        m.timestamp = i.milli_timestamp().unwrap_or(0) / 1000;
        m.user = match i.user() {
            Some(Ok(u)) if !u.is_empty() => ds.intern(u),
            _ => Sym::EMPTY,
        };
        if let Some(uid) = i.uid().filter(|u| *u > 0) {
            ds.set_uid(m.user, uid as u32);
        }
        if !i.visible() {
            m.flags |= flags::DELETED;
        }
    }
    Ok(m)
}

fn insert(ds: &mut DataSet, stats: &mut ReadStats, el: Element<'_>) -> Result<(), String> {
    match el {
        Element::DenseNode(n) => {
            let mut m = Meta { id: n.id(), ..Default::default() };
            if let Some(i) = n.info() {
                m.version = check_version(m.id, i.version().max(0) as u64)?;
                m.changeset = i.changeset().max(0) as u32;
                m.timestamp = i.milli_timestamp() / 1000;
                m.user = match i.user() {
                    Ok(u) if !u.is_empty() => ds.intern(u),
                    _ => Sym::EMPTY,
                };
                if i.uid() > 0 {
                    ds.set_uid(m.user, i.uid() as u32);
                }
                if !i.visible() {
                    m.flags |= flags::DELETED;
                }
            }
            let t = tags(ds, n.tags());
            ds.load_node(m, t, LatLon { lat: n.decimicro_lat(), lon: n.decimicro_lon() });
            stats.nodes += 1;
        }
        Element::Node(n) => {
            let m = meta(ds, n.id(), Some(n.info()))?;
            let t = tags(ds, n.tags());
            ds.load_node(m, t, LatLon { lat: n.decimicro_lat(), lon: n.decimicro_lon() });
            stats.nodes += 1;
        }
        Element::Way(w) => {
            let refs = w.refs().map(|r| ds.find_node(r)).collect();
            insert_way(ds, stats, &w, refs)?;
        }
        Element::Relation(r) => {
            let m = meta(ds, r.id(), Some(r.info()))?;
            let t = tags(ds, r.tags());
            let members = r
                .members()
                .map(|mm| {
                    let prim = match mm.member_type {
                        RelMemberType::Node => Prim::Node(ds.load_node_ref(mm.member_id)),
                        RelMemberType::Way => Prim::Way(ds.load_way_ref(mm.member_id)),
                        RelMemberType::Relation => Prim::Relation(ds.load_relation_ref(mm.member_id)),
                    };
                    let role = ds.intern(mm.role().unwrap_or(""));
                    Member { prim, role }
                })
                .collect();
            ds.load_relation(m, t, members);
            stats.relations += 1;
        }
    }
    Ok(())
}

/// Insert a way whose refs were resolved (None = node not in the file,
/// which becomes an incomplete placeholder).
fn insert_way(ds: &mut DataSet, stats: &mut ReadStats, w: &osmpbf::Way<'_>, refs: Vec<Option<mapache_core::NodeIdx>>) -> Result<(), String> {
    let m = meta(ds, w.id(), Some(w.info()))?;
    let t = tags(ds, w.tags());
    let nodes = w
        .refs()
        .zip(refs)
        .map(|(id, r)| r.unwrap_or_else(|| ds.load_node_ref(id)))
        .collect();
    ds.load_way(m, t, nodes);
    stats.ways += 1;
    Ok(())
}
