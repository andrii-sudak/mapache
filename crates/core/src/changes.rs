//! What would be uploaded: the local changes of a data set, in the order
//! the OSM API needs them, and applying the server's answer afterwards.

use crate::dataset::{flags, DataSet, NodeIdx, OsmType, Prim, RelIdx, WayIdx};

/// Local changes, each list in upload order.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Changes {
    /// New objects: nodes, then ways, then relations (referenced new
    /// relations before the relations that contain them).
    pub created: Vec<Prim>,
    pub modified: Vec<Prim>,
    /// Deleted objects that exist on the server: relations, ways, nodes.
    pub deleted: Vec<Prim>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.created.is_empty() && self.modified.is_empty() && self.deleted.is_empty()
    }
    pub fn len(&self) -> usize {
        self.created.len() + self.modified.len() + self.deleted.len()
    }
}

/// One entry of the API's `diffResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadResult {
    pub kind: OsmType,
    pub old_id: i64,
    /// `None` for deletions.
    pub new_id: Option<i64>,
    pub new_version: Option<u32>,
}

impl DataSet {
    /// What an upload would send, in its order. Worked out once per
    /// generation (see `changes_cache`); a copy of it.
    pub fn changes(&self) -> Changes {
        self.with_changes(Changes::clone)
    }

    /// `f` on what an upload would send, worked out first when the data
    /// changed since.
    pub(crate) fn with_changes<R>(&self, f: impl FnOnce(&Changes) -> R) -> R {
        let mut cache = self.changes_cache.lock().unwrap_or_else(|e| e.into_inner());
        match &*cache {
            Some((g, c)) if *g == self.generation => f(c),
            _ => f(&cache.insert((self.generation, self.work_out_changes())).1),
        }
    }

    fn work_out_changes(&self) -> Changes {
        let mut c = Changes::default();
        let all = self
            .node_indices()
            .map(Prim::Node)
            .chain(self.way_indices().map(Prim::Way))
            .chain(self.relation_indices().map(Prim::Relation));
        let mut new_rels = Vec::new();
        for p in all {
            let m = self.meta(p);
            if !m.is_to_upload() {
                continue;
            }
            match (m.is_new(), m.is_deleted()) {
                (true, _) => match p {
                    Prim::Relation(r) => new_rels.push(r),
                    _ => c.created.push(p),
                },
                (false, true) => c.deleted.push(p),
                (false, false) => c.modified.push(p),
            }
        }
        c.created.extend(self.children_first(new_rels).into_iter().map(Prim::Relation));
        // Deletions: relations first, then ways, then nodes.
        c.deleted.sort_by_key(|p| match p {
            Prim::Relation(_) => 0,
            Prim::Way(_) => 1,
            Prim::Node(_) => 2,
        });
        // Among relations, parents before the relations they contain: the
        // server refuses to delete a relation another one still uses, and
        // an upload in parts can put the parent in a later part.
        let rels = c.deleted.iter().take_while(|p| matches!(p, Prim::Relation(_))).count();
        let deleted_rels: Vec<RelIdx> = c.deleted[..rels].iter().filter_map(|p| p.relation()).collect();
        let mut ordered = self.children_first(deleted_rels);
        ordered.reverse();
        for (slot, r) in c.deleted[..rels].iter_mut().zip(ordered) {
            *slot = Prim::Relation(r);
        }
        c
    }

    /// The changes among `prims` (an upload of the selection), with the
    /// new objects they refer to: a new way's or a modified way's new
    /// nodes, a relation's new members, and so on down. The server needs
    /// those to accept them. Same order as [`DataSet::changes`]; other
    /// changes stay pending.
    pub fn changes_of(&self, prims: impl IntoIterator<Item = Prim>) -> Changes {
        let mut need = std::collections::HashSet::new();
        let mut stack: Vec<Prim> = prims.into_iter().collect();
        while let Some(p) = stack.pop() {
            if !need.insert(p) {
                continue;
            }
            let new = |q: &Prim| self.meta(*q).is_new() && !need.contains(q);
            match p {
                Prim::Way(w) => stack.extend(self.way(w).nodes.iter().map(|&n| Prim::Node(n)).filter(new)),
                Prim::Relation(r) => stack.extend(self.relation(r).members.iter().map(|m| m.prim).filter(new)),
                Prim::Node(_) => {}
            }
        }
        let mut c = self.changes();
        for list in [&mut c.created, &mut c.modified, &mut c.deleted] {
            list.retain(|p| need.contains(p));
        }
        c
    }

    /// `rels` ordered so that those of them a relation contains come
    /// before it (cycles, which OSM allows, keep their original order).
    /// New relations go in this order, deleted ones in the reverse.
    fn children_first(&self, rels: Vec<RelIdx>) -> Vec<RelIdx> {
        let set: std::collections::HashSet<RelIdx> = rels.iter().copied().collect();
        let mut done = std::collections::HashSet::with_capacity(rels.len());
        let mut out: Vec<RelIdx> = Vec::with_capacity(rels.len());
        let mut pending = rels;
        while !pending.is_empty() {
            let before = pending.len();
            pending.retain(|&r| {
                let ready = self.relation(r).members.iter().all(|m| match m.prim {
                    Prim::Relation(child) => child == r || !set.contains(&child) || done.contains(&child),
                    _ => true,
                });
                if ready {
                    out.push(r);
                    done.insert(r);
                }
                !ready
            });
            if pending.len() == before {
                out.append(&mut pending); // cycle
            }
        }
        out
    }

    /// Apply the server's answer to an upload: new objects get their real
    /// ids, versions are updated, and nothing is marked modified anymore.
    pub fn apply_upload(&mut self, results: &[UploadResult]) {
        for r in results {
            let prim = match r.kind {
                OsmType::Node => self.find_node(r.old_id).map(Prim::Node),
                OsmType::Way => self.find_way(r.old_id).map(Prim::Way),
                OsmType::Relation => self.find_relation(r.old_id).map(Prim::Relation),
            };
            let Some(p) = prim else { continue };
            match r.new_id {
                Some(id) => {
                    if id != r.old_id {
                        self.reassign_id(p, r.old_id, id);
                    }
                    let version = r.new_version;
                    self.update_meta(p, |m| {
                        if let Some(v) = version {
                            m.version = v;
                        }
                        m.flags &= !flags::MODIFIED;
                    });
                }
                None => {
                    // Deleted on the server: stays deleted locally, no
                    // longer a change to upload.
                    self.update_meta(p, |m| m.flags = flags::DELETED);
                }
            }
            self.changed.insert(p);
        }
        self.generation += 1;
    }

    fn reassign_id(&mut self, p: Prim, old: i64, new: i64) {
        self.update_meta(p, |m| m.id = new);
        match p {
            Prim::Node(NodeIdx(i)) => self.node_ids.rekey(old, new, i, |j| self.nodes[j as usize].meta.id),
            Prim::Way(WayIdx(i)) => self.way_ids.rekey(old, new, i, |j| self.ways[j as usize].meta.id),
            Prim::Relation(RelIdx(i)) => self.rel_ids.rekey(old, new, i, |j| self.relations[j as usize].meta.id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edit, LatLon, Meta, Tags};

    /// Asked again at the same generation: the same answer, worked out
    /// once; after an edit, the new one. A trial's edits, undone, leave
    /// nothing behind, though a later edit takes their generation again.
    #[test]
    fn changes_follow_edits_and_trials() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 3, ..Default::default() };
        let a = ds.load_node(m(1), Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let b = ds.load_node(m(2), Tags::default(), LatLon::from_degrees(0.0, 0.001));
        ds.finish_load();
        assert!(ds.changes().is_empty() && !ds.has_changes_to_upload());
        let undo = ds.apply_all(vec![Edit::Coord { node: a, coord: LatLon::from_degrees(0.0, 0.0005) }]);
        assert_eq!(ds.changes().modified, vec![Prim::Node(a)]);
        assert!(ds.has_changes_to_upload());
        ds.apply_all(undo);
        assert!(!ds.has_changes_to_upload(), "undone: nothing to upload");
        let kept = ds.changes_cache.lock().unwrap().as_ref().map(|c| c.0);
        assert_eq!(kept, Some(ds.generation()), "what it found is kept, not searched again next time");
        // A trial: b moved, seen, undone.
        let t = ds.trial_start();
        let undo = ds.apply_all(vec![Edit::Coord { node: b, coord: LatLon::from_degrees(0.0, 0.002) }]);
        assert!(ds.changes().modified.contains(&Prim::Node(b)));
        ds.apply_all(undo);
        ds.trial_end(t);
        // A real edit of a: its generation is the trial's.
        ds.apply_all(vec![Edit::Coord { node: a, coord: LatLon::from_degrees(0.0, 0.0007) }]);
        assert!(!ds.changes().modified.contains(&Prim::Node(b)), "nothing of the trial: {:?}", ds.changes());
    }

    #[test]
    fn changes_are_ordered_and_upload_results_apply() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 3, ..Default::default() };
        let a = ds.load_node(m(1), Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let b = ds.load_node(m(2), Tags::default(), LatLon::from_degrees(0.0, 0.001));
        let gone = ds.load_node(m(3), Tags::default(), LatLon::from_degrees(0.0, 0.002));
        let w = ds.load_way(m(10), Tags::default(), vec![a, b]);
        ds.finish_load();

        // New node + new way, a moved node, a deleted node.
        let c = ds.alloc_node(LatLon::from_degrees(0.001, 0.0));
        let nw = ds.alloc_way();
        ds.apply_all(vec![
            ds.create_edit(Prim::Node(c)),
            ds.create_edit(Prim::Way(nw)),
            Edit::WayNodes { way: nw, nodes: vec![a, c] },
            Edit::Coord { node: b, coord: LatLon::from_degrees(0.0, 0.0015) },
            ds.delete_edit(Prim::Node(gone)),
        ]);
        let ch = ds.changes();
        assert_eq!(ch.created, vec![Prim::Node(c), Prim::Way(nw)]);
        assert_eq!(ch.modified, vec![Prim::Node(b)]);
        assert_eq!(ch.deleted, vec![Prim::Node(gone)]);
        let _ = w;

        let (cid, wid) = (ds.node(c).meta.id, ds.way(nw).meta.id);
        ds.apply_upload(&[
            UploadResult { kind: OsmType::Node, old_id: cid, new_id: Some(500), new_version: Some(1) },
            UploadResult { kind: OsmType::Way, old_id: wid, new_id: Some(600), new_version: Some(1) },
            UploadResult { kind: OsmType::Node, old_id: 2, new_id: Some(2), new_version: Some(4) },
            UploadResult { kind: OsmType::Node, old_id: 3, new_id: None, new_version: None },
        ]);
        assert!(ds.changes().is_empty(), "{:?}", ds.changes());
        assert_eq!(ds.find_node(500), Some(c));
        assert_eq!(ds.find_node(cid), None);
        assert_eq!(ds.find_way(600), Some(nw));
        assert_eq!(ds.node(b).meta.version(), 4);
        assert!(ds.node(gone).meta.is_deleted());
    }

    #[test]
    fn new_relations_put_children_first() {
        let mut ds = DataSet::new();
        let parent = ds.alloc_relation();
        let child = ds.alloc_relation();
        let pm = crate::Member { prim: Prim::Relation(child), role: crate::Sym::EMPTY };
        ds.apply_all(vec![
            ds.create_edit(Prim::Relation(parent)),
            ds.create_edit(Prim::Relation(child)),
            Edit::Members { rel: parent, members: vec![pm] },
        ]);
        assert_eq!(ds.changes().created, vec![Prim::Relation(child), Prim::Relation(parent)]);
    }

    #[test]
    fn deleted_relations_put_parents_first() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 1, ..Default::default() };
        let member = |r| crate::Member { prim: Prim::Relation(r), role: crate::Sym::EMPTY };
        let a = ds.load_node(m(1), Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let w = ds.load_way(m(10), Tags::default(), vec![a]);
        // In file order the children come first.
        let child = ds.load_relation(m(20), Tags::default(), vec![crate::Member { prim: Prim::Way(w), role: crate::Sym::EMPTY }]);
        let parent = ds.load_relation(m(21), Tags::default(), vec![member(child)]);
        let top = ds.load_relation(m(22), Tags::default(), vec![member(parent), member(child)]);
        ds.finish_load();
        ds.apply_all([Prim::Relation(child), Prim::Relation(parent), Prim::Relation(top), Prim::Way(w), Prim::Node(a)].iter().map(|&p| ds.delete_edit(p)).collect());
        assert_eq!(
            ds.changes().deleted,
            vec![Prim::Relation(top), Prim::Relation(parent), Prim::Relation(child), Prim::Way(w), Prim::Node(a)]
        );
    }

    #[test]
    fn changes_of_a_selection_bring_the_new_objects_they_need() {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, version: 1, ..Default::default() };
        let a = ds.load_node(m(1), Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let b = ds.load_node(m(2), Tags::default(), LatLon::from_degrees(0.0, 0.001));
        let w = ds.load_way(m(10), Tags::default(), vec![a, b]);
        ds.finish_load();

        // The existing way gets a new node; elsewhere, a node moves and a
        // new way is drawn with new nodes.
        let c = ds.alloc_node(LatLon::from_degrees(0.001, 0.0));
        let (d, e) = (ds.alloc_node(LatLon::from_degrees(0.002, 0.0)), ds.alloc_node(LatLon::from_degrees(0.002, 0.001)));
        let other = ds.alloc_way();
        ds.apply_all(vec![
            ds.create_edit(Prim::Node(c)),
            Edit::WayNodes { way: w, nodes: vec![a, b, c] },
            Edit::Coord { node: a, coord: LatLon::from_degrees(0.0, 0.0001) },
            ds.create_edit(Prim::Node(d)),
            ds.create_edit(Prim::Node(e)),
            ds.create_edit(Prim::Way(other)),
            Edit::WayNodes { way: other, nodes: vec![d, e] },
        ]);
        let only = ds.changes_of([Prim::Way(w)]);
        assert_eq!(only.created, vec![Prim::Node(c)], "the way's new node comes along, the moved one doesn't");
        assert_eq!(only.modified, vec![Prim::Way(w)]);
        let drawn = ds.changes_of([Prim::Way(other)]);
        assert_eq!(drawn.created, vec![Prim::Node(d), Prim::Node(e), Prim::Way(other)]);
        assert!(ds.changes_of([Prim::Node(b)]).is_empty(), "an unchanged object adds nothing");
    }
}
