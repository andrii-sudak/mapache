//! Merge into: an object's tags go onto another, which takes its place in
//! its relations, and the object goes (issue #50: a shelter mapped as a
//! point, drawn again as its outline). The tool is the entry in the menus:
//! the app then asks for the object to merge into, and the action
//! `edit.merge_into` does the merge (the editor checks it first).

use mapache_core::{Command, DataSet, Edit, Member, Prim};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use crate::{Category, Output, Tool, ToolInfo};

pub struct MergeInto;

impl Tool for MergeInto {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "merge_into",
            icon: "merge",
            name: "Merge into…",
            description: "Put the selected object's tags onto another one, which takes its place in its relations; the selected object goes",
            category: Category::Edit,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        match sel {
            [p] => source_ok(ds, *p),
            _ => Err("Select one object to merge into another".into()),
        }
    }

    /// The object to merge into is picked on the map (the app asks for
    /// it); run alone, the tool says so.
    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        Err("Pick the object to merge into (edit.merge_into with \"target\")".into())
    }
}

/// Whether `p` can be merged into another object: a point (a node no way
/// uses: one of a way's nodes would leave a dent in it) or a way.
pub fn source_ok(ds: &DataSet, p: Prim) -> Result<(), String> {
    if !ds.is_live(p) {
        return Err("That object isn't there".into());
    }
    match p {
        Prim::Node(n) if !ds.parent_ways(n).is_empty() => Err("A node of a way can't be merged into another object".into()),
        Prim::Relation(_) => Err("A relation can't be merged into another object".into()),
        _ => Ok(()),
    }
}

/// The keys `source` and `target` both have with other values: (key,
/// the target's value, the source's).
pub fn tag_collisions(ds: &DataSet, source: Prim, target: Prim) -> Vec<(String, String, String)> {
    ds.tag_pairs(source)
        .filter_map(|(k, v)| ds.tag(target, k).filter(|&t| t != v).map(|t| (k.to_string(), t.to_string(), v.to_string())))
        .collect()
}

/// The merge of `source` into `target`, as one command: the source's tags
/// onto the target (its values win), the target in the source's place in
/// its relations (once: where the target is already a member, or is the
/// relation, the source just goes), and the source deleted as Delete
/// deletes it (a way with its nodes nothing else uses).
pub fn merge_into(ds: &mut DataSet, source: Prim, target: Prim) -> Result<Command, String> {
    source_ok(ds, source)?;
    if !ds.is_live(target) {
        return Err("The object to merge into isn't there".into());
    }
    if target == source {
        return Err("Pick another object to merge into".into());
    }
    if let (Prim::Way(w), Prim::Node(n)) = (source, target) {
        if ds.way(w).nodes.contains(&n) {
            return Err("A way can't be merged into one of its own nodes".into());
        }
    }
    let mut cmd = Command::new("Merge into");
    let tags: Vec<(String, Option<String>)> = ds.tag_pairs(source).map(|(k, v)| (k.to_string(), Some(v.to_string()))).collect();
    let tags = ds.tags_with(target, tags.iter());
    cmd.push(Edit::Tags { prim: target, tags });
    // The relations it is in, with the target in its place.
    let mut lists: FxHashMap<mapache_core::RelIdx, Vec<Member>> = FxHashMap::default();
    for &r in ds.relations_of(source) {
        let members = &ds.relation(r).members;
        let has_target = Prim::Relation(r) == target || members.iter().any(|m| m.prim == target);
        let mut put = has_target;
        let list = members
            .iter()
            .filter_map(|m| match m.prim == source {
                false => Some(*m),
                true if put => None,
                true => {
                    put = true;
                    Some(Member { prim: target, role: m.role })
                }
            })
            .collect();
        lists.insert(r, list);
    }
    // The source deleted as Delete does it; where Delete takes it out of
    // a relation, the list above (with the target) is what goes, less
    // anything else Delete takes out.
    let deleted = crate::delete::Delete.run(ds, &[source], &Value::Null)?.command;
    for e in deleted.edits {
        match e {
            Edit::Members { rel, members: left } if lists.contains_key(&rel) => {
                let kept: FxHashSet<Prim> = left.iter().map(|m| m.prim).collect();
                let gone: FxHashSet<Prim> = ds.relation(rel).members.iter().map(|m| m.prim).filter(|p| !kept.contains(p) && *p != source).collect();
                let list = lists.remove(&rel).unwrap_or_default().into_iter().filter(|m| !gone.contains(&m.prim)).collect();
                cmd.push(Edit::Members { rel, members: list });
            }
            e => {
                cmd.push(e);
            }
        }
    }
    for (rel, members) in lists {
        cmd.push(Edit::Members { rel, members });
    }
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{n, w, B};

    fn tags(ds: &DataSet, p: Prim) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = ds.tag_pairs(p).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        v.sort();
        v
    }

    #[test]
    fn a_point_goes_onto_its_outline() {
        let mut b = B::new();
        let shelter = b.node(0.00005, 0.00005, &[("amenity", "shelter"), ("name", "Collado")]);
        let c: Vec<_> = [(0.0, 0.0), (0.0, 0.0001), (0.0001, 0.0001), (0.0001, 0.0)].iter().map(|&(a, o)| b.point(a, o)).collect();
        let outline = b.way(&[c[0], c[1], c[2], c[3], c[0]], &[("building", "yes")]);
        let stop = b.node(0.001, 0.001, &[]);
        let route = b.rel(&[(n(stop), "stop"), (n(shelter), "platform")], &[("type", "route")]);
        let mut ds = b.done();
        assert!(tag_collisions(&ds, n(shelter), w(outline)).is_empty());
        let cmd = merge_into(&mut ds, n(shelter), w(outline)).unwrap();
        let undo = ds.apply_all(cmd.edits);
        assert_eq!(tags(&ds, w(outline)), [("amenity".into(), "shelter".into()), ("building".into(), "yes".into()), ("name".into(), "Collado".into())]);
        assert!(!ds.is_live(n(shelter)));
        let members: Vec<(Prim, &str)> = ds.relation(route).members.iter().map(|m| (m.prim, ds.str(m.role))).collect();
        assert_eq!(members, [(n(stop), "stop"), (w(outline), "platform")], "the outline in the shelter's place");
        // All of it one step back.
        ds.apply_all(undo);
        assert!(ds.is_live(n(shelter)) && tags(&ds, w(outline)) == [("building".into(), "yes".into())]);
    }

    #[test]
    fn collisions_and_what_cant_be_merged() {
        let mut b = B::new();
        let a = b.node(0.0, 0.0, &[("name", "A"), ("amenity", "bench")]);
        let p = b.point(0.0, 0.001);
        let q = b.point(0.0, 0.002);
        let road = b.way(&[p, q], &[("name", "B")]);
        let r = b.rel(&[(n(a), ""), (w(road), "")], &[("type", "site")]);
        let mut ds = b.done();
        assert_eq!(tag_collisions(&ds, n(a), w(road)), [("name".to_string(), "B".to_string(), "A".to_string())]);
        assert!(source_ok(&ds, n(p)).is_err(), "a way's node");
        assert!(source_ok(&ds, Prim::Relation(r)).is_err());
        assert!(merge_into(&mut ds, n(a), n(a)).is_err());
        assert!(merge_into(&mut ds, w(road), n(p)).is_err(), "into its own node");
        // The target already in the relation: there once.
        let cmd = merge_into(&mut ds, n(a), w(road)).unwrap();
        ds.apply_all(cmd.edits);
        assert_eq!(ds.relation(r).members.iter().map(|m| m.prim).collect::<Vec<_>>(), [w(road)]);
        assert_eq!(ds.tag(w(road), "name"), Some("A"), "the source's value wins");
    }

    #[test]
    fn a_way_goes_with_its_nodes_nothing_else_uses() {
        let mut b = B::new();
        let c: Vec<_> = (0..3).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let old = b.way(&[c[0], c[1]], &[("highway", "path")]);
        let new = b.way(&[c[1], c[2]], &[]);
        let mut ds = b.done();
        let cmd = merge_into(&mut ds, w(old), w(new)).unwrap();
        ds.apply_all(cmd.edits);
        assert!(!ds.is_live(w(old)) && !ds.is_live(n(c[0])) && ds.is_live(n(c[1])));
        assert_eq!(ds.tag(w(new), "highway"), Some("path"));
    }
}
