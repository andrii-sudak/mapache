//! Relation tools: multipolygons from closed ways, and plain relations
//! from the selection (their type comes from a preset or tags).

use mapache_core::multipolygon::{join, ring_inside};
use mapache_core::{Command, DataSet, Edit, Member, Prim, Sym, WayIdx};
use serde_json::Value;

use crate::{Category, Output, Tool, ToolInfo};

/// Tags that stay on a way when its area moves to a multipolygon: those
/// about the edit, not the area.
const KEEP_ON_WAY: &[&str] = mapache_core::edit::EDIT_NOTE_KEYS;

/// Each way's role in the rings they make together, by nesting: rings
/// inside an odd number of others are inner (true), the rest outer.
pub(crate) fn nested_roles(ds: &DataSet, ways: &[WayIdx]) -> Vec<(WayIdx, bool)> {
    let (rings, _) = join(ds, ways);
    let depth: Vec<usize> = rings.iter().map(|r| rings.iter().filter(|o| !std::ptr::eq(*o, r) && ring_inside(ds, r, o)).count()).collect();
    ways.iter()
        .map(|&w| {
            let nodes = &ds.way(w).nodes;
            let ring = rings.iter().position(|r| nodes.windows(2).all(|s| r.windows(2).any(|t| (t[0] == s[0] && t[1] == s[1]) || (t[0] == s[1] && t[1] == s[0]))));
            (w, ring.is_some_and(|i| depth[i] % 2 == 1))
        })
        .collect()
}

pub struct CreateMultipolygon;

impl Tool for CreateMultipolygon {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "create_multipolygon",
            icon: "square-square",
            name: "Create multipolygon",
            description: "An area with holes or several parts from the selected ways. Rings inside others become inner, and the area's tags move to the relation",
            category: Category::Relations,
            shortcut: Some("Shift+M"),
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let ways: Vec<WayIdx> = sel.iter().filter_map(|p| p.way()).collect();
        if ways.is_empty() || ways.len() != sel.len() {
            return Err("Select the ways that outline the area (outer and inner rings)".into());
        }
        let (rings, unclosed) = join(ds, &ways);
        if !unclosed.is_empty() {
            return Err("The selected ways don't form closed rings".into());
        }
        if rings.is_empty() {
            return Err("No closed ring in the selection".into());
        }
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let ways: Vec<WayIdx> = sel.iter().filter_map(|p| p.way()).collect();
        let (outer, inner) = (ds.intern("outer"), ds.intern("inner"));
        let members: Vec<Member> = nested_roles(ds, &ways).into_iter().map(|(w, is_inner)| Member { prim: Prim::Way(w), role: if is_inner { inner } else { outer } }).collect();
        // Tags: from the outer ways if they agree on their area tags.
        let outer_ways: Vec<WayIdx> = members.iter().filter(|m| m.role == outer).filter_map(|m| if let Prim::Way(w) = m.prim { Some(w) } else { None }).collect();
        let first = outer_ways.first().map(|&w| way_tags(ds, w).0).unwrap_or_default();
        let shared = !first.is_empty() && outer_ways.iter().all(|&w| way_tags(ds, w).0 == first);
        let mut cmd = Command::new("Create multipolygon");
        let r = cmd.add_relation(ds, members);
        let mut tags: Vec<(String, String)> = vec![("type".into(), "multipolygon".into())];
        if shared {
            tags.extend(first.clone());
            for &w in &outer_ways {
                let t = ds.make_tags(way_tags(ds, w).1.iter());
                cmd.push(Edit::Tags { prim: Prim::Way(w), tags: t });
            }
        }
        let t = ds.make_tags(tags.iter());
        cmd.push(Edit::Tags { prim: Prim::Relation(r), tags: t });
        Ok(Output { command: cmd, select: Some(vec![Prim::Relation(r)]) })
    }
}

// ------------------------------------------------- Update multipolygon

/// Add ways to a multipolygon and set every ring's role by nesting (with
/// only the relation selected: just the roles), as JOSM's Update
/// multipolygon.
pub struct UpdateMultipolygon;

impl UpdateMultipolygon {
    /// The relation, its way members and the ways to add.
    fn plan(ds: &DataSet, sel: &[Prim]) -> Result<(mapache_core::RelIdx, Vec<WayIdx>, Vec<WayIdx>), String> {
        let rels: Vec<mapache_core::RelIdx> = sel.iter().filter_map(|p| p.relation()).collect();
        let [r] = rels[..] else { return Err("Select one multipolygon, and the ways to add to it".into()) };
        if !mapache_core::multipolygon::is_multipolygon(ds, r) {
            return Err("The relation isn't a multipolygon".into());
        }
        if sel.iter().any(|p| matches!(p, Prim::Node(_))) {
            return Err("Select one multipolygon, and the ways to add to it".into());
        }
        let current: Vec<WayIdx> = ds.relation(r).members.iter().filter_map(|m| if let Prim::Way(w) = m.prim { ds.is_live(m.prim).then_some(w) } else { None }).collect();
        let added: Vec<WayIdx> = sel.iter().filter_map(|p| p.way()).filter(|w| !current.contains(w)).collect();
        let mut all = current.clone();
        all.extend(&added);
        let (rings, unclosed) = join(ds, &all);
        if !unclosed.is_empty() {
            return Err(if added.is_empty() { "Its ways don't all close into rings" } else { "The ways don't close into rings with the multipolygon's" }.into());
        }
        if rings.is_empty() {
            return Err("No closed ring in the multipolygon".into());
        }
        Ok((r, current, added))
    }
}

impl Tool for UpdateMultipolygon {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "update_multipolygon",
            icon: "square-plus",
            name: "Update multipolygon",
            description: "Add the selected ways to the selected multipolygon and give every ring its role by nesting (outer, inner); with only the multipolygon, fix its roles",
            category: Category::Relations,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let (r, current, added) = Self::plan(ds, sel)?;
        if added.is_empty() {
            let roles = nested_roles(ds, &current);
            let off = ds.relation(r).members.iter().filter_map(|m| if let Prim::Way(w) = m.prim { Some((w, ds.str(m.role))) } else { None }).any(|(w, role)| {
                let inner = roles.iter().any(|&(x, i)| x == w && i);
                role != if inner { "inner" } else { "outer" }
            });
            if !off {
                return Err("Its roles already fit; select ways to add to it".into());
            }
        }
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let (r, current, added) = Self::plan(ds, sel)?;
        let mut all = current;
        all.extend(&added);
        let roles = nested_roles(ds, &all);
        let (outer, inner) = (ds.intern("outer"), ds.intern("inner"));
        let role_of = |w: WayIdx| if roles.iter().any(|&(x, i)| x == w && i) { inner } else { outer };
        // Members in their order (other kinds kept), the new ways last.
        let mut members: Vec<Member> = ds
            .relation(r)
            .members
            .iter()
            .map(|m| match m.prim {
                Prim::Way(w) if ds.is_live(m.prim) => Member { prim: m.prim, role: role_of(w) },
                _ => *m,
            })
            .collect();
        members.extend(added.iter().map(|&w| Member { prim: Prim::Way(w), role: role_of(w) }));
        let mut cmd = Command::new(if added.is_empty() { "Fix multipolygon roles".to_string() } else { mapache_core::text::trn("Add {n} way to the multipolygon", "Add {n} ways to the multipolygon", added.len()) });
        cmd.push(Edit::Members { rel: r, members });
        // An added ring tagged like the multipolygon gives its area tags up
        // to it (what stays on ways: source, notes).
        let area: Vec<(String, String)> = ds.tag_pairs(Prim::Relation(r)).filter(|(k, _)| *k != "type").map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for &w in &added {
            let (own, keep) = way_tags(ds, w);
            if !own.is_empty() && own.iter().all(|t| area.contains(t)) {
                let t = ds.make_tags(keep.iter());
                cmd.push(Edit::Tags { prim: Prim::Way(w), tags: t });
            }
        }
        Ok(Output { command: cmd, select: Some(vec![Prim::Relation(r)]) })
    }
}

/// A ring's tags split: those that describe the area (for its
/// multipolygon), and those that stay on the way ([`KEEP_ON_WAY`]).
fn way_tags(ds: &DataSet, w: WayIdx) -> (Vec<(String, String)>, Vec<(String, String)>) {
    ds.tag_vec(Prim::Way(w)).into_iter().partition(|(k, _)| !KEEP_ON_WAY.contains(&k.as_str()))
}

// ------------------------------------------------------- Sort members

/// Put a relation's members in a sensible order (JOSM's sort in the
/// relation editor): a public transport route's stops and platforms first
/// (any kind, in their order), then points, then the ways chained end to
/// end (a multipolygon's outer rings before its inner ones), then
/// relations.
pub struct SortMembers;

/// A PTv2 stop or platform role (`stop`, `platform_entry_only`…).
fn stop_or_platform(role: &str) -> bool {
    role.starts_with("stop") || role.starts_with("platform")
}

impl SortMembers {
    fn sorted(ds: &DataSet, r: mapache_core::RelIdx) -> Vec<Member> {
        let all = &ds.relation(r).members;
        let mut out: Vec<Member> = all.iter().filter(|m| stop_or_platform(ds.str(m.role))).copied().collect();
        let members: Vec<Member> = all.iter().filter(|m| !stop_or_platform(ds.str(m.role))).copied().collect();
        out.extend(members.iter().filter(|m| matches!(m.prim, Prim::Node(_))));
        let ways: Vec<Member> = members.iter().filter(|m| matches!(m.prim, Prim::Way(_))).copied().collect();
        let groups: Vec<Vec<Member>> = if mapache_core::multipolygon::is_multipolygon(ds, r) {
            let (inner, outer): (Vec<Member>, Vec<Member>) = ways.into_iter().partition(|m| ds.str(m.role) == "inner");
            vec![outer, inner]
        } else {
            vec![ways]
        };
        for g in groups {
            out.extend(chain_members(ds, g));
        }
        out.extend(members.iter().filter(|m| matches!(m.prim, Prim::Relation(_))).copied());
        out
    }

    fn relation(sel: &[Prim]) -> Result<mapache_core::RelIdx, String> {
        match sel {
            [Prim::Relation(r)] => Ok(*r),
            _ => Err("Select one relation".into()),
        }
    }
}

/// Ways one after another where they meet: each chain starts at a way with
/// a free end (else the first left), and grows from its last way's far
/// end. Ways that meet nothing keep their order.
fn chain_members(ds: &DataSet, ways: Vec<Member>) -> Vec<Member> {
    let ends = |m: &Member| -> (mapache_core::NodeIdx, mapache_core::NodeIdx) {
        let Prim::Way(w) = m.prim else { unreachable!() };
        let n = &ds.way(w).nodes;
        (n[0], n[n.len() - 1])
    };
    let usable: Vec<Member> = ways.iter().filter(|m| matches!(m.prim, Prim::Way(w) if ds.is_live(m.prim) && ds.way(w).nodes.len() >= 2)).copied().collect();
    let mut rest: Vec<Member> = usable.clone();
    let mut out = Vec::with_capacity(ways.len());
    while !rest.is_empty() {
        // A way with an end no other remaining way touches starts a chain.
        let free_end = |m: &Member| {
            let (a, b) = ends(m);
            let touched = |n| rest.iter().any(|o| o.prim != m.prim && (ends(o).0 == n || ends(o).1 == n));
            !touched(a) || !touched(b)
        };
        let start = rest.iter().position(free_end).unwrap_or(0);
        let first = rest.remove(start);
        // Grow from the end that isn't free (the chain goes that way).
        let (a, b) = ends(&first);
        let mut tip = if rest.iter().any(|o| ends(o).0 == a || ends(o).1 == a) && !rest.iter().any(|o| ends(o).0 == b || ends(o).1 == b) { a } else { b };
        out.push(first);
        while let Some(i) = rest.iter().position(|o| ends(o).0 == tip || ends(o).1 == tip) {
            let next = rest.remove(i);
            let (s, e) = ends(&next);
            tip = if s == tip { e } else { s };
            out.push(next);
        }
    }
    // Deleted or empty ways stay, at the end, in their order.
    out.extend(ways.into_iter().filter(|m| !usable.contains(m)));
    out
}

impl Tool for SortMembers {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "sort_members",
            icon: "arrow-down-wide-narrow",
            name: "Sort members",
            description: "Order the selected relation's members with points first, then the ways chained end to end (a multipolygon's outer rings before its inner ones), then relations",
            category: Category::Relations,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let r = Self::relation(sel)?;
        if ds.relation(r).members.len() < 2 {
            return Err("The relation has fewer than two members".into());
        }
        if Self::sorted(ds, r) == ds.relation(r).members {
            return Err("Its members are already in order".into());
        }
        Ok(())
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let r = Self::relation(sel)?;
        let members = Self::sorted(ds, r);
        let mut cmd = Command::new("Sort relation members");
        cmd.push(Edit::Members { rel: r, members });
        Ok(Output { command: cmd, select: Some(vec![Prim::Relation(r)]) })
    }
}

pub struct CreateRelation;

impl Tool for CreateRelation {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "create_relation",
            icon: "network",
            name: "Create relation",
            description: "A new relation with the selection as members (then pick its type, e.g. a route)",
            category: Category::Relations,
            shortcut: None,
            params: vec![],
        }
    }

    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        if sel.iter().any(|&p| ds.is_live(p)) {
            Ok(())
        } else {
            Err("Select the members first".into())
        }
    }

    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let mut cmd = Command::new("Create relation");
        let members = sel.iter().filter(|&&p| ds.is_live(p)).map(|&prim| Member { prim, role: Sym::EMPTY }).collect();
        let r = cmd.add_relation(ds, members);
        Ok(Output { command: cmd, select: Some(vec![Prim::Relation(r)]) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{w, B};

    #[test]
    fn update_multipolygon_adds_rings_and_fixes_roles() {
        let mut b = B::new();
        let sq = |b: &mut B, lo: f64, hi: f64, tags: &[(&str, &str)]| {
            let c: Vec<_> = [(lo, lo), (lo, hi), (hi, hi), (hi, lo)].iter().map(|&(a, c)| b.point(a, c)).collect();
            b.way(&[c[0], c[1], c[2], c[3], c[0]], tags)
        };
        let outer = sq(&mut b, 0.0, 1.0, &[]);
        let hole = sq(&mut b, 0.4, 0.6, &[("landuse", "forest")]);
        let island = sq(&mut b, 0.45, 0.55, &[("natural", "water")]);
        // The outer ring was given the wrong role.
        let r = b.rel(&[(w(outer), "inner")], &[("type", "multipolygon"), ("landuse", "forest")]);
        let mut ds = b.done();
        let only = [Prim::Relation(r)];
        UpdateMultipolygon.check(&ds, &only).unwrap();
        let out = UpdateMultipolygon.run(&mut ds, &only, &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.str(ds.relation(r).members[0].role), "outer");
        assert!(UpdateMultipolygon.check(&ds, &only).unwrap_err().contains("already fit"));
        // Add a hole tagged like the multipolygon (its tags go) and an
        // island inside it (outer again; its own tags stay).
        let sel = [Prim::Relation(r), w(hole), w(island)];
        let out = UpdateMultipolygon.run(&mut ds, &sel, &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let roles: Vec<&str> = ds.relation(r).members.iter().map(|m| ds.str(m.role)).collect();
        assert_eq!(roles, ["outer", "inner", "outer"]);
        assert_eq!(ds.tag(w(hole), "landuse"), None, "the hole gave up the multipolygon's tags");
        assert_eq!(ds.tag(w(island), "natural"), Some("water"));
    }

    #[test]
    fn members_sort_into_chains() {
        let mut b = B::new();
        let n: Vec<_> = (0..5).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let post = b.point(0.001, 0.0);
        // Pieces of a hiking route, shuffled, and a guidepost at the end.
        let w1 = b.way(&[n[0], n[1]], &[]);
        let w2 = b.way(&[n[1], n[2]], &[]);
        let w3 = b.way(&[n[3], n[2]], &[]); // drawn the other way
        let w4 = b.way(&[n[3], n[4]], &[]);
        let r = b.rel(&[(w(w3), ""), (w(w1), ""), (w(w4), ""), (Prim::Node(post), "guidepost"), (w(w2), "")], &[("type", "route"), ("route", "hiking")]);
        let mut ds = b.done();
        let out = SortMembers.run(&mut ds, &[Prim::Relation(r)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let order: Vec<Prim> = ds.relation(r).members.iter().map(|m| m.prim).collect();
        assert_eq!(order[0], Prim::Node(post), "points first");
        let ways = &order[1..];
        let fwd = [w(w1), w(w2), w(w3), w(w4)];
        let back = [w(w4), w(w3), w(w2), w(w1)];
        assert!(ways == fwd || ways == back, "{ways:?}");
        assert!(SortMembers.check(&ds, &[Prim::Relation(r)]).unwrap_err().contains("already"));
    }

    #[test]
    fn route_stops_and_platforms_stay_in_front() {
        let mut b = B::new();
        let n: Vec<_> = (0..4).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let p: Vec<_> = (0..4).map(|i| b.point(0.0002, i as f64 * 0.001)).collect();
        let w1 = b.way(&[n[0], n[1]], &[("highway", "residential")]);
        let w2 = b.way(&[n[1], n[2]], &[("highway", "residential")]);
        let w3 = b.way(&[n[2], n[3]], &[("highway", "residential")]);
        // Platform ways touching the street's ends: not part of the chain.
        let plat1 = b.way(&[n[1], p[1]], &[("public_transport", "platform")]);
        let plat2 = b.way(&[n[2], p[2]], &[("public_transport", "platform")]);
        let stop = Prim::Node(n[0]);
        let r = b.rel(
            &[(stop, "stop"), (w(plat1), "platform"), (w(w2), ""), (Prim::Node(n[3]), "stop_exit_only"), (w(plat2), "platform_exit_only"), (w(w1), ""), (w(w3), "")],
            &[("type", "route"), ("route", "bus")],
        );
        let mut ds = b.done();
        let out = SortMembers.run(&mut ds, &[Prim::Relation(r)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let order: Vec<Prim> = ds.relation(r).members.iter().map(|m| m.prim).collect();
        assert_eq!(order[..4], [stop, w(plat1), Prim::Node(n[3]), w(plat2)], "stops and platforms first, in their order");
        let ways = &order[4..];
        assert!(ways == [w(w1), w(w2), w(w3)] || ways == [w(w3), w(w2), w(w1)], "{ways:?}");
    }

    #[test]
    fn multipolygon_roles_and_tags() {
        let mut b = B::new();
        let o: Vec<_> = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)].iter().map(|&(a, c)| b.point(a, c)).collect();
        let i: Vec<_> = [(0.4, 0.4), (0.4, 0.6), (0.6, 0.6), (0.6, 0.4)].iter().map(|&(a, c)| b.point(a, c)).collect();
        let outer = b.way(&[o[0], o[1], o[2], o[3], o[0]], &[("landuse", "forest"), ("source", "survey")]);
        let inner = b.way(&[i[0], i[1], i[2], i[3], i[0]], &[]);
        let mut ds = b.done();
        let sel = [w(inner), w(outer)];
        CreateMultipolygon.check(&ds, &sel).unwrap();
        let out = CreateMultipolygon.run(&mut ds, &sel, &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let Some(&[Prim::Relation(r)]) = out.select.as_deref() else { panic!() };
        let rp = Prim::Relation(r);
        assert_eq!(ds.tag(rp, "type"), Some("multipolygon"));
        assert_eq!(ds.tag(rp, "landuse"), Some("forest"));
        assert_eq!(ds.tag(w(outer), "landuse"), None, "area tags moved");
        assert_eq!(ds.tag(w(outer), "source"), Some("survey"));
        let roles: Vec<(Prim, &str)> = ds.relation(r).members.iter().map(|m| (m.prim, ds.str(m.role))).collect();
        assert!(roles.contains(&(w(outer), "outer")) && roles.contains(&(w(inner), "inner")));
    }

    #[test]
    fn open_ways_must_close() {
        let mut b = B::new();
        let (a, c) = (b.point(0.0, 0.0), b.point(0.0, 1.0));
        let x = b.way(&[a, c], &[]);
        let ds = b.done();
        assert!(CreateMultipolygon.check(&ds, &[w(x)]).is_err());
    }
}
