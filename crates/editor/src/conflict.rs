//! Upload conflicts: someone changed on the server what you changed here.
//!
//! For each such object we compare three states — the version your edit
//! started from (base), the server's current one (theirs) and yours
//! (mine) — part by part: each tag, a node's position, a way's node list,
//! a relation's members, and whether it exists. A part changed on one side
//! only takes that side; changed on both to different values it is a real
//! conflict and you choose. Then the object is rebased on the server's
//! version so the next upload goes through.

use std::collections::{BTreeMap, BTreeSet};

use mapache_core::{DataSet, Edit, LatLon, OsmId, OsmType, Prim};
use serde::Serialize;

/// One object's state, independent of a data set.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snap {
    pub exists: bool,
    pub version: u32,
    pub tags: BTreeMap<String, String>,
    pub coord: Option<LatLon>,
    pub nodes: Option<Vec<i64>>,
    pub members: Option<Vec<(OsmType, i64, String)>>,
}

pub fn snap(ds: &DataSet, p: Prim) -> Snap {
    let m = ds.meta(p);
    Snap {
        exists: !m.is_deleted(),
        version: m.version,
        tags: ds.tag_vec(p).into_iter().collect(),
        coord: match p {
            Prim::Node(n) => Some(ds.coord(n)),
            _ => None,
        },
        nodes: match p {
            Prim::Way(w) => Some(ds.way(w).nodes.iter().map(|&n| ds.node(n).meta.id).collect()),
            _ => None,
        },
        members: match p {
            Prim::Relation(r) => Some(
                ds.relation(r).members.iter().map(|m| (ds.osm_id(m.prim).kind, ds.meta(m.prim).id, ds.str(m.role).to_string())).collect(),
            ),
            _ => None,
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", content = "key", rename_all = "lowercase")]
pub enum Part {
    Existence,
    Tag(String),
    Position,
    Nodes,
    Members,
}

impl Part {
    pub fn parse(s: &str) -> Option<Part> {
        Some(match s {
            "existence" => Part::Existence,
            "position" => Part::Position,
            "nodes" => Part::Nodes,
            "members" => Part::Members,
            t => Part::Tag(t.strip_prefix("tag:")?.to_string()),
        })
    }
    pub fn name(&self) -> String {
        match self {
            Part::Existence => "existence".into(),
            Part::Tag(k) => format!("tag:{k}"),
            Part::Position => "position".into(),
            Part::Nodes => "nodes".into(),
            Part::Members => "members".into(),
        }
    }
    pub fn label(&self) -> String {
        match self {
            Part::Existence => "Exists".into(),
            Part::Tag(k) => k.clone(),
            Part::Position => "Position".into(),
            Part::Nodes => "Nodes".into(),
            Part::Members => "Members".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Mine,
    Theirs,
}

/// A part changed on both sides.
#[derive(Clone, Debug, Serialize)]
pub struct Clash {
    pub part: Part,
    pub mine: String,
    pub theirs: String,
    pub choice: Option<Side>,
}

#[derive(Clone, Debug)]
pub struct Conflict {
    pub prim: Prim,
    pub id: OsmId,
    pub mine: Snap,
    pub theirs: Snap,
    /// Non-clashing parts merged; clashing ones still as mine.
    pub merged: Snap,
    pub clashes: Vec<Clash>,
}

impl Conflict {
    pub fn decided(&self) -> bool {
        self.clashes.iter().all(|c| c.choice.is_some())
    }
}

fn show_tag(v: Option<&String>) -> String {
    v.cloned().unwrap_or_else(|| "(none)".into())
}

fn show_coord(c: Option<LatLon>) -> String {
    c.map(|c| format!("{:.7}, {:.7}", c.lat(), c.lon())).unwrap_or_default()
}

fn show_list<T>(v: &Option<Vec<T>>, what: &str) -> String {
    v.as_ref().map(|l| format!("{} {what}", l.len())).unwrap_or_default()
}

/// Merge one object. `base` is None when unknown (then any difference
/// between mine and theirs is a clash).
pub fn merge(base: Option<&Snap>, mine: &Snap, theirs: &Snap) -> (Snap, Vec<Clash>) {
    let mut merged = mine.clone();
    merged.version = theirs.version;
    let mut clashes = Vec::new();
    // Existence first: if one side deleted, the rest hardly matters.
    if mine.exists != theirs.exists {
        // Any change counts here: editing what the other side deleted is a
        // clash, not something to drop quietly.
        let same = |a: &Snap, b: &Snap| Snap { version: 0, ..a.clone() } == Snap { version: 0, ..b.clone() };
        let changed_mine = base.is_none_or(|b| !same(b, mine));
        let changed_theirs = base.is_none_or(|b| !same(b, theirs));
        if changed_mine && changed_theirs {
            clashes.push(Clash {
                part: Part::Existence,
                mine: if mine.exists { "kept (edited)".into() } else { "deleted".into() },
                theirs: if theirs.exists { "kept (edited)".into() } else { "deleted".into() },
                choice: None,
            });
            return (merged, clashes);
        } else if changed_theirs {
            return (theirs.clone(), clashes);
        } else {
            return (merged, clashes);
        }
    }
    if !mine.exists {
        return (merged, clashes); // both deleted
    }
    // Generic three-way rule for one part.
    fn pick<T: PartialEq + Clone>(base: Option<&T>, mine: &T, theirs: &T) -> Result<T, ()> {
        if mine == theirs {
            Ok(mine.clone())
        } else if base == Some(mine) {
            Ok(theirs.clone())
        } else if base == Some(theirs) {
            Ok(mine.clone())
        } else {
            Err(())
        }
    }
    let keys: BTreeSet<&String> = mine.tags.keys().chain(theirs.tags.keys()).collect();
    for k in keys {
        let (m, t) = (mine.tags.get(k), theirs.tags.get(k));
        let b = base.map(|b| b.tags.get(k));
        match pick(b.as_ref(), &m, &t) {
            Ok(v) => match v {
                Some(v) => {
                    merged.tags.insert(k.clone(), v.clone());
                }
                None => {
                    merged.tags.remove(k);
                }
            },
            Err(()) => clashes.push(Clash { part: Part::Tag(k.clone()), mine: show_tag(m), theirs: show_tag(t), choice: None }),
        }
    }
    match pick(base.map(|b| &b.coord), &mine.coord, &theirs.coord) {
        Ok(c) => merged.coord = c,
        Err(()) => clashes.push(Clash { part: Part::Position, mine: show_coord(mine.coord), theirs: show_coord(theirs.coord), choice: None }),
    }
    match pick(base.map(|b| &b.nodes), &mine.nodes, &theirs.nodes) {
        Ok(n) => merged.nodes = n,
        Err(()) => clashes.push(Clash { part: Part::Nodes, mine: show_list(&mine.nodes, "nodes"), theirs: show_list(&theirs.nodes, "nodes"), choice: None }),
    }
    match pick(base.map(|b| &b.members), &mine.members, &theirs.members) {
        Ok(m) => merged.members = m,
        Err(()) => clashes.push(Clash { part: Part::Members, mine: show_list(&mine.members, "members"), theirs: show_list(&theirs.members, "members"), choice: None }),
    }
    (merged, clashes)
}

/// The final state of a conflict with the choices made.
pub fn resolved(c: &Conflict) -> Snap {
    let mut s = c.merged.clone();
    for cl in &c.clashes {
        let from = match cl.choice {
            Some(Side::Theirs) => &c.theirs,
            _ => &c.mine,
        };
        match &cl.part {
            Part::Existence => {
                if cl.choice == Some(Side::Theirs) {
                    return c.theirs.clone();
                }
                let mut m = c.mine.clone();
                m.version = c.theirs.version;
                return m;
            }
            Part::Tag(k) => match from.tags.get(k) {
                Some(v) => {
                    s.tags.insert(k.clone(), v.clone());
                }
                None => {
                    s.tags.remove(k);
                }
            },
            Part::Position => s.coord = from.coord,
            Part::Nodes => s.nodes = from.nodes.clone(),
            Part::Members => s.members = from.members.clone(),
        }
    }
    s
}

/// Find conflicts between local edits and what the server returned, and
/// bring in what the server added (e.g. nodes of changed ways).
pub fn find(ds: &mut DataSet, current: &DataSet, base: &DataSet) -> Vec<Conflict> {
    let find_in = |d: &DataSet, kind: OsmType, id: i64| match kind {
        OsmType::Node => d.find_node(id).map(Prim::Node),
        OsmType::Way => d.find_way(id).map(Prim::Way),
        OsmType::Relation => d.find_relation(id).map(Prim::Relation),
    };
    let changes = ds.changes();
    let mut out = Vec::new();
    let candidates: Vec<Prim> = changes.modified.iter().chain(&changes.deleted).copied().collect();
    let mut found = Vec::new();
    for p in candidates {
        let id = ds.osm_id(p);
        let Some(sp) = find_in(current, id.kind, id.id) else { continue };
        if current.meta(sp).version <= ds.meta(p).version {
            continue;
        }
        let bp = find_in(base, id.kind, id.id);
        found.push((p, id, snap(current, sp), bp.map(|b| snap(base, b))));
    }
    // Objects the merged results may refer to.
    ds.merge(current);
    for (p, id, theirs, base_snap) in found {
        let mine = snap(ds, p);
        let (merged, clashes) = merge(base_snap.as_ref(), &mine, &theirs);
        out.push(Conflict { prim: p, id, mine, theirs, merged, clashes });
    }
    out
}

/// Edits that turn the local object into `target`, plus whether anything
/// of ours is left to upload.
pub fn edits_for(ds: &mut DataSet, p: Prim, target: &Snap, theirs: &Snap) -> (Vec<Edit>, bool) {
    let mut edits = Vec::new();
    let flags = ds.meta(p).flags;
    let deleted = mapache_core::flags::DELETED;
    if !target.exists {
        // Deleted: nothing of it to take (a deleted node has no position;
        // the server's says 0, 0). Its local parents are seen to apart
        // (`detach`).
        if flags & deleted == 0 {
            edits.push(Edit::Flags { prim: p, flags: flags | deleted });
        }
        let ours_left = theirs.exists;
        return (edits, ours_left);
    }
    let tags = ds.make_tags(target.tags.iter());
    edits.push(Edit::Tags { prim: p, tags });
    match p {
        Prim::Node(n) => {
            if let Some(c) = target.coord {
                edits.push(Edit::Coord { node: n, coord: c });
            }
        }
        Prim::Way(w) => {
            if let Some(ids) = &target.nodes {
                let nodes: Option<Vec<_>> = ids.iter().map(|&id| ds.find_node(id)).collect();
                if let Some(nodes) = nodes {
                    edits.push(Edit::WayNodes { way: w, nodes });
                }
            }
        }
        Prim::Relation(r) => {
            if let Some(ms) = &target.members {
                let members: Vec<mapache_core::Member> = ms
                    .iter()
                    .filter_map(|(k, id, role)| {
                        let prim = match k {
                            OsmType::Node => ds.find_node(*id).map(Prim::Node),
                            OsmType::Way => ds.find_way(*id).map(Prim::Way),
                            OsmType::Relation => ds.find_relation(*id).map(Prim::Relation),
                        }?;
                        Some(mapache_core::Member { prim, role: ds.intern(role) })
                    })
                    .collect();
                edits.push(Edit::Members { rel: r, members });
            }
        }
    }
    if flags & deleted != 0 {
        edits.push(Edit::Flags { prim: p, flags: flags & !deleted });
    }
    // Same as the server: nothing of ours to upload.
    let mut same = target.clone();
    same.version = theirs.version;
    let ours_left = same != *theirs;
    (edits, ours_left)
}

/// Edits that take `gone` (objects now deleted, as on the server) out of
/// the local ways and relations that still hold them: the server took
/// them out of its own, and a parent still listing them would be refused
/// on upload. One edit per parent, for all of `gone` in it; a closed way
/// that lost its first node stays closed, and a way left with too few
/// nodes to be one is deleted (and taken out of its relations) as the
/// server would refuse it.
pub fn detach(ds: &DataSet, gone: &[Prim]) -> Vec<Edit> {
    let mut set: BTreeSet<Prim> = gone.iter().copied().collect();
    let mut ways: Vec<mapache_core::WayIdx> = gone.iter().filter_map(|&p| if let Prim::Node(n) = p { Some(ds.parent_ways(n)) } else { None }).flatten().collect();
    ways.sort_unstable();
    ways.dedup();
    let mut edits = Vec::new();
    ways.retain(|&w| ds.is_live(Prim::Way(w)) && !set.contains(&Prim::Way(w)));
    for w in ways {
        match mapache_core::edit::remove_nodes_from_way(&ds.way(w).nodes, &|n| set.contains(&Prim::Node(n))) {
            Some(nodes) => edits.push(Edit::WayNodes { way: w, nodes }),
            None => {
                edits.push(ds.delete_edit(Prim::Way(w)));
                set.insert(Prim::Way(w));
            }
        }
    }
    let mut rels: Vec<mapache_core::RelIdx> = set.iter().flat_map(|&p| ds.relations_of(p).iter().copied()).collect();
    rels.sort_unstable();
    rels.dedup();
    for r in rels.into_iter().filter(|&r| ds.is_live(Prim::Relation(r)) && !set.contains(&Prim::Relation(r))) {
        let members = ds.relation(r).members.iter().copied().filter(|m| !set.contains(&m.prim)).collect();
        edits.push(Edit::Members { rel: r, members });
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detach_deletes_a_way_left_too_short() {
        let mut b = mapache_core::testkit::Builder::new();
        let (x, y, z) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.001, 0.0));
        let short = b.way(&[x, y], &[("highway", "path")]);
        let long = b.way(&[x, y, z], &[("highway", "path")]);
        let r = b.rel(&[(Prim::Way(short), "")], &[("type", "route")]);
        let ds = b.done();
        let edits = detach(&ds, &[Prim::Node(x)]);
        // The one with a node left goes, and leaves its relation; the
        // other keeps its two.
        assert!(edits.iter().any(|e| matches!(e, Edit::Flags { prim, flags } if *prim == Prim::Way(short) && flags & mapache_core::flags::DELETED != 0)));
        assert!(edits.iter().any(|e| matches!(e, Edit::WayNodes { way, nodes } if *way == long && *nodes == vec![y, z])));
        assert!(edits.iter().any(|e| matches!(e, Edit::Members { rel, members } if *rel == r && members.is_empty())));
    }

    fn s(tags: &[(&str, &str)]) -> Snap {
        Snap { exists: true, version: 1, tags: tags.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() }
    }

    #[test]
    fn three_way_tags() {
        let base = s(&[("name", "A"), ("shop", "bakery")]);
        let mut mine = s(&[("name", "A"), ("shop", "bakery"), ("opening_hours", "Mo-Fr 08:00-18:00")]);
        let mut theirs = s(&[("name", "A2"), ("shop", "bakery")]);
        theirs.version = 2;
        let (m, clashes) = merge(Some(&base), &mine, &theirs);
        assert!(clashes.is_empty());
        assert_eq!(m.tags["name"], "A2");
        assert_eq!(m.tags["opening_hours"], "Mo-Fr 08:00-18:00");
        assert_eq!(m.version, 2);

        mine.tags.insert("name".into(), "A3".into());
        let (_, clashes) = merge(Some(&base), &mine, &theirs);
        assert_eq!(clashes.len(), 1);
        assert_eq!(clashes[0].part, Part::Tag("name".into()));
    }

    #[test]
    fn deleted_on_the_server() {
        let base = s(&[("amenity", "bench")]);
        let mine = s(&[("amenity", "bench"), ("backrest", "yes")]);
        let theirs = Snap { exists: false, version: 2, ..Default::default() };
        let (_, clashes) = merge(Some(&base), &mine, &theirs);
        assert_eq!(clashes[0].part, Part::Existence);
        // Unchanged here and deleted there: just take the deletion.
        let (m, clashes) = merge(Some(&base), &base, &theirs);
        assert!(clashes.is_empty() && !m.exists);
    }
}
