//! Copy and paste of objects, also from one layer to another. Pasted
//! objects are always new (negative ids): they can be uploaded anywhere,
//! and pasting data back where it came from duplicates it, as in JOSM.

use mapache_core::{Command, DataSet, EastNorth, Edit, LatLon, Member, NodeIdx, Prim, RelIdx, WayIdx};
use rustc_hash::FxHashMap;

type TagList = Vec<(String, String)>;

/// A member of a copied relation: an index into the clip's lists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipRef {
    Node(usize),
    Way(usize),
    Relation(usize),
}

/// Copied objects, independent of any layer.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    /// The server of the layer they were copied from (its web address),
    /// if it had one: they go only into layers of its world (invariant
    /// U10).
    pub from: Option<String>,
    pub nodes: Vec<(LatLon, TagList)>,
    /// Indices into `nodes` (a closed way repeats its first).
    pub ways: Vec<(Vec<usize>, TagList)>,
    pub relations: Vec<(Vec<(ClipRef, String)>, TagList)>,
}

fn tag_list(ds: &DataSet, p: Prim) -> TagList {
    ds.tag_vec(p)
}

impl Clip {
    /// The selection, complete: ways with all their nodes, relations with
    /// their node and way members (sub-relations only if selected too).
    pub fn from_selection(ds: &DataSet, sel: &[Prim]) -> Clip {
        let live = |p: Prim| ds.is_live(p);
        let rels: Vec<RelIdx> = sel.iter().filter_map(|&p| p.relation()).filter(|&r| live(Prim::Relation(r))).collect();
        let mut ways: Vec<WayIdx> = sel.iter().filter_map(|&p| p.way()).collect();
        let mut nodes: Vec<NodeIdx> = sel.iter().filter_map(|&p| p.node()).collect();
        for &r in &rels {
            for m in &ds.relation(r).members {
                match m.prim {
                    Prim::Way(w) => ways.push(w),
                    Prim::Node(n) => nodes.push(n),
                    Prim::Relation(_) => {}
                }
            }
        }
        ways.retain(|&w| live(Prim::Way(w)));
        dedup_keep_order(&mut ways);
        for &w in &ways {
            nodes.extend(ds.way(w).nodes.iter().copied());
        }
        nodes.retain(|&n| live(Prim::Node(n)));
        dedup_keep_order(&mut nodes);

        let node_at: FxHashMap<NodeIdx, usize> = nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
        let way_at: FxHashMap<WayIdx, usize> = ways.iter().enumerate().map(|(i, &w)| (w, i)).collect();
        let rel_at: FxHashMap<RelIdx, usize> = rels.iter().enumerate().map(|(i, &r)| (r, i)).collect();
        Clip {
            from: ds.server.clone(),
            nodes: nodes.iter().map(|&n| (ds.coord(n), tag_list(ds, Prim::Node(n)))).collect(),
            ways: ways.iter().map(|&w| (ds.way(w).nodes.iter().filter_map(|n| node_at.get(n).copied()).collect(), tag_list(ds, Prim::Way(w)))).collect(),
            relations: rels
                .iter()
                .map(|&r| {
                    let members = ds
                        .relation(r)
                        .members
                        .iter()
                        .filter_map(|m| {
                            let at = match m.prim {
                                Prim::Node(n) => ClipRef::Node(*node_at.get(&n)?),
                                Prim::Way(w) => ClipRef::Way(*way_at.get(&w)?),
                                Prim::Relation(x) => ClipRef::Relation(*rel_at.get(&x)?),
                            };
                            Some((at, ds.str(m.role).to_string()))
                        })
                        .collect();
                    (members, tag_list(ds, Prim::Relation(r)))
                })
                .collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len() + self.ways.len() + self.relations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The middle of what was copied.
    pub fn center(&self) -> Option<LatLon> {
        let mut b = mapache_core::BBox::EMPTY;
        self.nodes.iter().for_each(|(p, _)| b.extend(*p));
        (!b.is_empty()).then(|| b.center())
    }

    /// New objects in `ds`, moved so the clip's center lands on `at`
    /// (None: where they were). Returns the command and what to select:
    /// the pasted objects that aren't just way vertices.
    pub fn paste(&self, ds: &mut DataSet, at: Option<LatLon>) -> (Command, Vec<Prim>) {
        let shift = match (at, self.center()) {
            (Some(to), Some(from)) => {
                let (a, b) = (from.project(), to.project());
                EastNorth::new(b.x - a.x, b.y - a.y)
            }
            _ => EastNorth::new(0.0, 0.0),
        };
        let mut cmd = Command::new(format!("Paste {} objects", self.len()));
        let mut new_nodes = Vec::with_capacity(self.nodes.len());
        for (p, tags) in &self.nodes {
            let e = p.project();
            let n = cmd.add_node(ds, LatLon::from_en(EastNorth::new(e.x + shift.x, e.y + shift.y)));
            if !tags.is_empty() {
                let t = ds.make_tags(tags.iter());
                cmd.push(Edit::Tags { prim: Prim::Node(n), tags: t });
            }
            new_nodes.push(n);
        }
        let mut new_ways = Vec::with_capacity(self.ways.len());
        for (ns, tags) in &self.ways {
            let w = cmd.add_way(ds, ns.iter().map(|&i| new_nodes[i]).collect());
            if !tags.is_empty() {
                let t = ds.make_tags(tags.iter());
                cmd.push(Edit::Tags { prim: Prim::Way(w), tags: t });
            }
            new_ways.push(w);
        }
        // Relations first allocated, then filled: they may refer to each other.
        let new_rels: Vec<RelIdx> = self.relations.iter().map(|_| ds.alloc_relation()).collect();
        for (i, (members, tags)) in self.relations.iter().enumerate() {
            let r = new_rels[i];
            cmd.push(ds.create_edit(Prim::Relation(r)));
            let members = members
                .iter()
                .map(|(m, role)| Member {
                    prim: match *m {
                        ClipRef::Node(j) => Prim::Node(new_nodes[j]),
                        ClipRef::Way(j) => Prim::Way(new_ways[j]),
                        ClipRef::Relation(j) => Prim::Relation(new_rels[j]),
                    },
                    role: ds.intern(role),
                })
                .collect();
            cmd.push(Edit::Members { rel: r, members });
            if !tags.is_empty() {
                let t = ds.make_tags(tags.iter());
                cmd.push(Edit::Tags { prim: Prim::Relation(r), tags: t });
            }
        }
        // Select what was copied at the top: relations, ways, and nodes that
        // aren't only vertices.
        let in_way: rustc_hash::FxHashSet<usize> = self.ways.iter().flat_map(|(ns, _)| ns.iter().copied()).collect();
        let mut select: Vec<Prim> = new_rels.iter().map(|&r| Prim::Relation(r)).collect();
        select.extend(new_ways.iter().map(|&w| Prim::Way(w)));
        select.extend(new_nodes.iter().enumerate().filter(|(i, _)| !in_way.contains(i) || !self.nodes[*i].1.is_empty()).map(|(_, &n)| Prim::Node(n)));
        (cmd, select)
    }
}

fn dedup_keep_order<T: Copy + Eq + std::hash::Hash>(v: &mut Vec<T>) {
    let mut seen = rustc_hash::FxHashSet::default();
    v.retain(|x| seen.insert(*x));
}
