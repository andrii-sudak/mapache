//! Lanes module (opt-in): a selected road seen from above, lane by lane —
//! how many each way, a centre turn lane, and each lane's turn arrows —
//! written as the road's `lanes*` and `turn:lanes*` tags in one tidy form.
//! Checks keep those tags consistent.
//!
//! The editor doesn't know about it: the app registers it as a module, off
//! until the user turns it on (Settings → Modules).
//!
//! Where things are: reading any form of the tags and writing one tidy
//! form (`tags`), with bus lanes, access and widths by lane and the sides'
//! bike lanes and parking; driving side by place (`side`, country-coder
//! data); `lanes_set` / `lanes_split` and kerb tools (`tools`); lane
//! connectivity relations at junctions (`connectivity`); junctions shaped
//! by angular order (`junction`: corners, cuts, kerbs; each node its own
//! junction); checks (`checks`). Lane changes (`change:lanes`),
//! `placement` and `divider` are tags the panel sets.
//!
//! The app draws the road from above in its panel (`lanes_ui.rs`) and on
//! the map as GPU meshes in 200 m tiles: `app/src/lanes_mesh.rs` builds
//! one, a few per frame within a time budget (where lanes change, the
//! narrower piece widens to the wider, nothing narrows; forks and slip
//! roads are tapers, not junctions, unless the branch keeping the lanes
//! turns more than the other; roads without lanes never stop a road with
//! lanes); `render/src/lanes.rs` draws them pass by pass; arrows, BUS and
//! bikes are paint in the mesh (`lanes_marks.rs`).

pub mod checks;
pub mod connectivity;
pub mod junction;
pub mod side;
pub mod tags;
pub mod tools;

use mapache_core::{DataSet, NodeIdx, Prim, WayIdx};
use mapache_editor::module::{ConnArm, ConnectivityPanel, Inspector, LanesPanel, MapMode, Module, ModuleInfo, PanelLane};

pub struct Lanes;

/// Roads that have lanes: those cars drive on.
pub use mapache_core::highway::is_car_road as is_road;

/// A roundabout's ring: tagged so (`junction=roundabout` or `circular`),
/// or a road closed on itself one way round.
pub fn is_ring(ds: &DataSet, w: WayIdx) -> bool {
    let closed = ds.way(w).is_closed() && ds.way(w).nodes.len() > 3;
    matches!(ds.tag(Prim::Way(w), "junction"), Some("roundabout" | "circular")) || (closed && mapache_core::highway::oneway(ds, w) != 0 && is_road(ds, w))
}

impl Module for Lanes {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "lanes", name: "Lanes", description: "A road seen from above, with its lanes each way and each lane's turn arrows", opt_in: true, early: false }
    }
    fn apply_settings(&self, s: &mapache_editor::config::Settings) {
        side::set_driving_side(&s.driving_side);
    }

    fn tools(&self) -> Vec<Box<dyn mapache_tools::Tool>> {
        vec![Box::new(tools::SetLanes), Box::new(tools::SplitLanes), Box::new(tools::SnapKerbs), Box::new(connectivity::ConnectLanes), Box::new(connectivity::SplitAtJunction)]
    }

    fn checks(&self) -> Vec<mapache_validator::Check> {
        vec![checks::check, connectivity::check]
    }

    fn check_catalog(&self) -> Vec<(&'static str, &'static str)> {
        checks::CATALOG.iter().chain(connectivity::CATALOG).copied().collect()
    }

    fn inspect(&self, ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
        match sel {
            [Prim::Way(w)] if is_road(ds, *w) => Some(inspect(ds, *w)),
            [Prim::Node(n)] => inspect_junction(ds, *n),
            _ => None,
        }
    }
}

fn panel(lanes: &[tags::Lane]) -> Vec<PanelLane> {
    lanes.iter().map(|l| PanelLane { turns: l.turns.clone(), bus: l.is_bus(), width: l.metres(), change: l.change.clone(), access: l.access.to_vec() }).collect()
}

/// How wide a lane whose own width isn't said is taken to be (m): the
/// road's `width` shared out, else a usual lane.
pub fn lane_width(ds: &DataSet, w: WayIdx, lanes: usize) -> f32 {
    let width = mapache_core::highway::width_tag(ds, w).map(|m| m as f32);
    width.map_or(mapache_core::highway::LANE_WIDTH as f32, |m| (m / lanes.max(1) as f32).clamp(2.2, 5.0))
}

/// A junction's lane connections: where roads with lanes meet (or a
/// connectivity relation is).
pub fn inspect_junction(ds: &DataSet, n: NodeIdx) -> Option<Inspector> {
    let (arms, through) = connectivity::arms(ds, n);
    let links = connectivity::at(ds, n);
    if arms.len() + through < 2 || (links.is_empty() && !arms.iter().any(|a| a.tagged)) {
        return None;
    }
    let id = |w: WayIdx| ds.osm_id(Prim::Way(w)).to_string();
    let label = |w: WayIdx| {
        let p = Prim::Way(w);
        ds.name_or_ref(p).map(str::to_string).unwrap_or_else(|| format!("{} {}", ds.tag(p, "highway").unwrap_or("road").replace('_', " "), id(w)))
    };
    let panel = ConnectivityPanel {
        node: ds.osm_id(Prim::Node(n)).to_string(),
        arms: arms
            .iter()
            .map(|a| ConnArm { way: id(a.way), label: label(a.way), lanes_in: a.lanes_in, lanes_out: a.lanes_out, bw: a.bw, turns_in: a.turns_in.clone(), dir: [a.dir.0 as f32, a.dir.1 as f32], width: a.width, x_in: a.x_in.clone(), x_out: a.x_out.clone(), x_bw: a.x_bw })
            .collect(),
        through,
        links: links.iter().map(|(f, t, v)| (id(*f), id(*t), v.clone())).collect(),
        action: "tool.lanes_connect".into(),
    };
    let summary = if links.is_empty() { "Lanes connect as usual".to_string() } else { format!("Connectivity relations: {}", links.len()) };
    Some(Inspector {
        title: "Lane connections".into(),
        summary,
        marks: connectivity::paths(ds, n).into_iter().map(|points| mapache_editor::module::Mark::Path { points }).collect(),
        connectivity: Some(panel),
        ..Default::default()
    })
}

pub fn inspect(ds: &DataSet, w: WayIdx) -> Inspector {
    let p = Prim::Way(w);
    let l = tags::read(ds, w);
    let label = mapache_core::highway::road_label(ds, w);
    let summary = if !l.tagged {
        "Lanes not mapped yet".to_string()
    } else if l.oneway != 0 {
        format!("{} lanes, one way", l.total())
    } else if l.both_ways > 0 {
        format!("{} lanes: {} + {} and a centre lane", l.total(), l.forward.len(), l.backward.len())
    } else {
        format!("{} lanes: {} + {}", l.total(), l.forward.len(), l.backward.len())
    };
    let lane_width = lane_width(ds, w, l.total());
    Inspector {
        title: "Lanes".into(),
        summary,
        buttons: {
            let n = tools::kerbs_to_snap(ds, w).len();
            if n > 0 {
                vec![mapache_editor::module::Button { label: "Snap kerbs to the road's edges".into(), icon: "magnet", action: "tool.lanes_snap_kerbs".into(), params: serde_json::json!({ "way": ds.osm_id(p).to_string() }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false }]
            } else {
                vec![]
            }
        },
        map_modes: if ds.way(w).is_closed() {
            vec![]
        } else {
            vec![MapMode {
                label: "Change lanes from here".into(),
                icon: "scissors",
                hint: "Click the road where its lanes change. It is cut there and the piece after is selected".into(),
                action: "tool.lanes_split".into(),
                anywhere: true,
                start: false,
            once: true,
            }]
        },
        lanes: Some(LanesPanel { way: ds.osm_id(p).to_string(), label, oneway: l.oneway, forward: panel(&l.forward), backward: panel(&l.backward), both_ways: l.both_ways, tagged: l.tagged, cycle: l.cycle, cycle_oneway: l.cycle_oneway, parking: l.parking.clone().map(|p| mapache_editor::module::PanelParking { kind: p.kind, orientation: p.orientation, restriction: p.restriction, fee: p.fee, maxstay: p.maxstay, access: p.access }), left_hand: l.left_hand, lane_width, placement: l.placement.map(|p| (p.dir.to_string(), p.lane, p.at)), divider: l.divider.clone(), action: "tool.lanes_set".into() }),
        ..Default::default()
    }
}

/// A test road w100 from n1 to n2 (about 110 m east), with `tags`.
#[cfg(test)]
pub(crate) fn test_road(tags: &[(&str, &str)]) -> (DataSet, WayIdx) {
    use mapache_core::{LatLon, Meta};
    let mut ds = DataSet::new();
    let a = ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, 0.0));
    let b = ds.load_node(Meta { id: 2, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(0.0, 0.001));
    let t = ds.make_tags(tags.iter().copied());
    let w = ds.load_way(Meta { id: 100, version: 1, ..Default::default() }, t, vec![a, b]);
    ds.finish_load();
    (ds, w)
}
