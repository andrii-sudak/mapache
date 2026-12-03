//! Lines (route masters): creating one for routes, the return route of a
//! route, the routes that could join a line.

use mapache_core::{Command, DataSet, Edit, Member, Prim, RelIdx};

use crate::route;

/// What the routes have in common: the start of their names ("Línea 2"
/// from "Línea 2 Oriente → Poniente" and "Línea 2 Poniente → Oriente").
pub fn line_name(ds: &DataSet, routes: &[RelIdx]) -> Option<String> {
    let names: Vec<&str> = routes.iter().filter_map(|&r| ds.tag(Prim::Relation(r), "name")).collect();
    let first = *names.first()?;
    if names.len() == 1 {
        // One route: its name up to the arrow or bracket of its direction.
        let cut = first.find([':', '(', '[']).or_else(|| first.find(" → ")).unwrap_or(first.len());
        let s = first[..cut].trim().to_string();
        return (!s.is_empty()).then_some(s);
    }
    let mut end = first.len();
    for n in &names[1..] {
        end = first.char_indices().zip(n.chars()).take_while(|((_, a), b)| a == b).last().map_or(0, |((i, c), _)| i + c.len_utf8()).min(end);
    }
    // Whole words, without trailing separators.
    let mut s = &first[..end];
    if end < first.len() && !s.ends_with(' ') {
        s = s.rfind(' ').map_or("", |i| &s[..i]);
    }
    let s = s.trim_end_matches(|c: char| c.is_whitespace() || "-–—:(→>".contains(c)).to_string();
    (!s.is_empty()).then_some(s)
}

/// A value all the routes share.
fn shared(ds: &DataSet, routes: &[RelIdx], key: &str) -> Option<String> {
    let v = ds.tag(Prim::Relation(routes[0]), key)?;
    routes.iter().all(|&r| ds.tag(Prim::Relation(r), key) == Some(v)).then(|| v.to_string())
}

/// A new line with these routes, its tags from what they share.
pub fn create_master(ds: &mut DataSet, routes: &[RelIdx]) -> Result<(Command, RelIdx), String> {
    if routes.is_empty() {
        return Err("Select the routes of the line".into());
    }
    let mode = shared(ds, routes, "route").ok_or("The routes are of different kinds (bus, tram…)")?;
    if routes.iter().any(|&r| ds.relations_of(Prim::Relation(r)).iter().any(|&m| route::is_route_master(ds, m))) {
        return Err("A route already belongs to a line, so add the others to it from its panel".into());
    }
    let mut tags: Vec<(String, String)> = vec![("type".into(), "route_master".into()), ("route_master".into(), mode)];
    if let Some(n) = line_name(ds, routes) {
        tags.push(("name".into(), n));
    }
    for k in ["ref", "network", "operator", "colour", "network:wikidata", "operator:wikidata"] {
        if let Some(v) = shared(ds, routes, k) {
            tags.push((k.into(), v));
        }
    }
    let mut cmd = Command::new("Create line");
    let role = ds.intern("");
    let m = cmd.add_relation(ds, routes.iter().map(|&r| Member { prim: Prim::Relation(r), role }).collect());
    let t = ds.make_tags(tags.iter());
    cmd.push(Edit::Tags { prim: Prim::Relation(m), tags: t });
    Ok((cmd, m))
}

/// A new route: `r` driven the other way round, in the same lines.
pub fn create_return(ds: &mut DataSet, r: RelIdx) -> Result<(Command, RelIdx), String> {
    if ds.relation(r).members.iter().any(|m| !ds.is_live(m.prim)) {
        return Err("Download the route's members first".into());
    }
    let (members, tags) = crate::edit::reversed(ds, r)?;
    let mut cmd = Command::new("Create return route");
    let back = cmd.add_relation(ds, members);
    let t = ds.make_tags(tags.iter());
    cmd.push(Edit::Tags { prim: Prim::Relation(back), tags: t });
    let role = ds.intern("");
    let masters: Vec<RelIdx> = ds.relations_of(Prim::Relation(r)).iter().copied().filter(|&m| route::is_route_master(ds, m)).collect();
    for m in masters {
        let mut ms = ds.relation(m).members.clone();
        let at = ms.iter().position(|x| x.prim == Prim::Relation(r)).map_or(ms.len(), |i| i + 1);
        ms.insert(at, Member { prim: Prim::Relation(back), role });
        cmd.push(Edit::Members { rel: m, members: ms });
    }
    Ok((cmd, back))
}

/// Does a line of route `r` already have a route the other way (from and
/// to swapped)?
pub fn has_return(ds: &DataSet, r: RelIdx) -> bool {
    let rp = Prim::Relation(r);
    let (Some(from), Some(to)) = (ds.tag(rp, "from"), ds.tag(rp, "to")) else { return false };
    ds.relations_of(rp).iter().filter(|&&m| route::is_route_master(ds, m)).any(|&m| {
        ds.relation(m).members.iter().any(|x| x.prim != rp && ds.is_live(x.prim) && ds.tag(x.prim, "from") == Some(to) && ds.tag(x.prim, "to") == Some(from))
    })
}

/// Routes that look like they belong to line `m` but aren't in it: the
/// same kind and ref (and network, when both have one).
pub fn candidates(ds: &DataSet, m: RelIdx) -> Vec<RelIdx> {
    let mp = Prim::Relation(m);
    let Some(rf) = ds.tag(mp, "ref") else { return Vec::new() };
    let mode = ds.tag(mp, "route_master");
    let inside: Vec<Prim> = ds.relation(m).members.iter().map(|x| x.prim).collect();
    ds.relation_indices()
        .filter(|&r| {
            let p = Prim::Relation(r);
            ds.is_live(p)
                && route::is_route(ds, r)
                && !inside.contains(&p)
                && ds.tag(p, "ref") == Some(rf)
                && (mode.is_none() || ds.tag(p, "route") == mode)
                && match (ds.tag(mp, "network"), ds.tag(p, "network")) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                }
        })
        .collect()
}
