//! Sidewalks module (opt-in): a selected street seen across — the road
//! and what lies on each side — to tell whether there is a sidewalk, how
//! it is paved, how wide and in what state. Writes the road's
//! `sidewalk:*` tags.
//!
//! The editor doesn't know about it: the app registers it as a module,
//! off until the user turns it on (Settings → Modules).
//!
//! Built since: crossings and kerbs (`crossings`), sidewalks drawn as
//! their own ways and moved apart (`draw`, `shift`), generation for many
//! streets (`generate`), sidewalks split by the facades in front of them
//! (`facades`), checks (`checks`), tag reading (`tags`). The app draws
//! the profile (`profile_ui.rs`) and crossings (`crossings_ui.rs`). It
//! uses the turns module's junction analysis (`mapache-mod-turns`), the
//! one dependency between modules.

pub mod checks;
pub mod crossings;
pub mod draw;
pub mod facades;
pub mod generate;
pub mod shift;
pub mod tags;
pub mod tools;

use mapache_core::{BBox, DataSet, Prim, WayIdx};
use mapache_editor::module::{Inspector, Module, ModuleInfo, StreetProfile, StreetSide};

use crate::tags::{Presence, LEFT, RIGHT};

pub struct Sidewalks;

/// Pavement materials offered (OSM surface=* values, as in the Deep
/// Pavements classes), with a color each for chips and the map.
pub const SURFACES: &[(&str, [u8; 3])] = &[
    ("asphalt", [0x8a, 0x8f, 0x98]),
    ("concrete", [0xcf, 0xc9, 0xb8]),
    ("concrete:plates", [0xa3, 0xb6, 0xc9]),
    ("paving_stones", [0xd9, 0x8a, 0x55]),
    ("sett", [0xb8, 0x86, 0x5c]),
    ("cobblestone", [0x96, 0x6a, 0x4e]),
    ("compacted", [0xcf, 0xb5, 0x78]),
    ("gravel", [0xa8, 0xa0, 0x8c]),
    ("ground", [0x8f, 0x6c, 0x48]),
    ("grass", [0x6f, 0xb0, 0x5a]),
    ("unpaved", [0xb8, 0x9c, 0x68]),
];

/// The color for a surface (light grey when it isn't one of the list).
pub fn surface_color(s: Option<&str>) -> [u8; 3] {
    s.and_then(|s| SURFACES.iter().find(|x| x.0 == s)).map_or([0xe6, 0xe6, 0xe6], |x| x.1)
}

pub const SMOOTHNESS: &[&str] = &["excellent", "good", "intermediate", "bad", "very_bad", "horrible", "very_horrible", "impassable"];


/// Service ways that never have sidewalks of their own: a driveway, a
/// parking aisle, a drive-through, an emergency access.
const NO_SIDEWALK_SERVICE: &[&str] = &["driveway", "parking_aisle", "drive-through", "emergency_access"];

/// Streets that may have sidewalks: roads cars drive on but motorways
/// and busways (their sidewalks belong to the street beside them), nor
/// service ways that never have them.
pub fn is_street(ds: &DataSet, w: WayIdx) -> bool {
    let p = Prim::Way(w);
    mapache_core::highway::is_car_road(ds, w)
        && !matches!(ds.tag(p, "highway"), Some("motorway" | "motorway_link" | "busway"))
        && !(ds.tag(p, "highway") == Some("service") && ds.tag(p, "service").is_some_and(|s| NO_SIDEWALK_SERVICE.contains(&s)))
}

/// Streets that cut a sidewalk and make corners with it: not service
/// ways (driveways, parking aisles), which a sidewalk runs past.
pub fn cuts(ds: &DataSet, w: WayIdx) -> bool {
    is_street(ds, w) && ds.tag(Prim::Way(w), "highway") != Some("service")
}

impl Module for Sidewalks {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "sidewalks", name: "Sidewalks", description: "A street seen across, showing whether each side has a sidewalk, and its pavement, width and state", opt_in: true, early: false }
    }
    fn apply_settings(&self, s: &mapache_editor::config::Settings) {
        crossings::set_road_widths(s.sidewalk_road_widths.clone());
    }

    fn tools(&self) -> Vec<Box<dyn mapache_tools::Tool>> {
        vec![Box::new(tools::SetSidewalk), Box::new(crossings::SetCrossing), Box::new(draw::DrawSidewalk), Box::new(generate::Generate), Box::new(shift::ShiftSidewalk), Box::new(shift::ParallelSidewalk), Box::new(facades::SplitFacades)]
    }

    fn checks(&self) -> Vec<mapache_validator::Check> {
        vec![checks::check]
    }

    fn check_catalog(&self) -> Vec<(&'static str, &'static str)> {
        checks::CATALOG.to_vec()
    }

    fn inspect(&self, ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
        match sel {
            // A crossing (its node on the road, or its way): its
            // junction's crossings, at this one.
            [p] if is_crossing(ds, *p) => match crossing_home(ds, *p) {
                Some((j, arm)) => {
                    let mut i = crossings_inspector(ds, j);
                    i.title = "Crossing".into();
                    if let Some(c) = &mut i.crossings {
                        c.pick = Some(arm);
                    }
                    Some(i)
                }
                // Mid-block: no junction to show, its own tags.
                None => lone_crossing(ds, *p),
            },
            [Prim::Way(w)] if is_street(ds, *w) => Some(inspect(ds, *w)),
            // A sidewalk drawn apart: moved sideways.
            [Prim::Way(w)] if shift::is_sidewalk(ds, *w) => Some(sidewalk_inspector(ds, *w)),
            // Several streets: generate their sidewalks at once.
            many if many.iter().filter(|p| matches!(p, Prim::Way(w) if generate::generates(ds, *w))).count() >= 2 => Some(generate_inspector(ds, many)),
            // A junction of streets: its crossings.
            [Prim::Node(n)] if ds.is_live(Prim::Node(*n)) && mapache_mod_turns::junction::arms(ds, *n).iter().filter(|a| is_street(ds, a.way)).count() >= 3 => Some(crossings_inspector(ds, *n)),
            _ => None,
        }
    }
}

/// Separately drawn sidewalks along the road: on its left, on its right.
/// A sidewalk way counts for a side when it runs alongside (within 25 m,
/// roughly parallel) on that side.
pub fn separate_nearby(ds: &DataSet, w: WayIdx) -> [bool; 2] {
    separate_spans(ds, w).map(|s| !s.is_empty())
}

/// Where along the road (meters from its start, on its left, on its
/// right) separately drawn sidewalks run beside it, as in
/// [`separate_nearby`].
pub(crate) fn separate_spans(ds: &DataSet, w: WayIdx) -> [Vec<(f64, f64)>; 2] {
    spans(alongside(ds, w, 25.0, false, &|o| ds.tag(Prim::Way(o), "footway") == Some("sidewalk")))
}

/// The sidewalks drawn apart along the road, as [`separate_nearby`]
/// finds them: on its left, on its right.
pub fn separate_ways(ds: &DataSet, w: WayIdx) -> [Vec<WayIdx>; 2] {
    alongside(ds, w, 25.0, false, &|o| ds.tag(Prim::Way(o), "footway") == Some("sidewalk")).map(|v| {
        let mut ways: Vec<WayIdx> = v.into_iter().map(|(o, ..)| o).collect();
        ways.dedup();
        ways
    })
}

fn spans(v: [Vec<(WayIdx, f64, f64)>; 2]) -> [Vec<(f64, f64)>; 2] {
    v.map(|s| s.into_iter().map(|(_, a, b)| (a, b)).collect())
}

/// Another street running alongside within 20 m (a dual carriageway's
/// other half): on the left, on the right. No sidewalk in the median.
pub fn street_alongside(ds: &DataSet, w: WayIdx) -> [bool; 2] {
    street_alongside_spans(ds, w).map(|s| !s.is_empty())
}

/// Where along the road another street runs beside it, as in
/// [`street_alongside`].
pub(crate) fn street_alongside_spans(ds: &DataSet, w: WayIdx) -> [Vec<(f64, f64)>; 2] {
    // Both ends of a piece away from the street: a side street leaving
    // the junction at a sharp angle isn't the other half.
    spans(alongside(ds, w, 20.0, true, &|o| cuts(ds, o)))
}

/// How far along road `w` (meters from its start, measured as
/// [`alongside`] does) its point nearest `p` lies.
pub(crate) fn along_road(ds: &DataSet, w: WayIdx, p: mapache_core::LatLon) -> f64 {
    let Some(bbox) = ds.way_bbox(w) else { return 0.0 };
    let f = ground_frame(bbox);
    let at = |q: mapache_core::LatLon| {
        let [x, y] = f.to_xy(q);
        mapache_core::EastNorth::new(x, y)
    };
    let road: Vec<mapache_core::EastNorth> = ds.way(w).nodes.iter().map(|&n| at(ds.coord(n))).collect();
    road_along(&road, at(p))
}

/// Meters along polyline `road` to its point nearest `p`.
fn road_along(road: &[mapache_core::EastNorth], p: mapache_core::EastNorth) -> f64 {
    let line: Vec<[f64; 2]> = road.iter().map(|q| [q.x, q.y]).collect();
    mapache_core::plane::nearest_on_line(&line, [p.x, p.y]).map_or(0.0, |n| n.along)
}

/// Metres about a street's middle (x east, y north): for measuring along
/// and beside it at street scale, where [`mapache_core::geodesy::Flat`]
/// is exact to well under a centimetre.
fn ground_frame(b: BBox) -> mapache_core::geodesy::Flat {
    mapache_core::geodesy::Flat::new(b.center())
}

/// Ways matching `pred` running alongside `w` (within `max` meters,
/// roughly parallel): where along it (meters from its start), on its
/// left, on its right. With `apart`, only pieces whose both ends keep at
/// least a meter from it.
fn alongside(ds: &DataSet, w: WayIdx, max: f64, apart: bool, pred: &dyn Fn(WayIdx) -> bool) -> [Vec<(WayIdx, f64, f64)>; 2] {
    let mut out: [Vec<(WayIdx, f64, f64)>; 2] = [Vec::new(), Vec::new()];
    let Some(bbox) = ds.way_bbox(w) else { return out };
    let f = ground_frame(bbox);
    let at = |n: mapache_core::NodeIdx| {
        let [x, y] = f.to_xy(ds.coord(n));
        mapache_core::EastNorth::new(x, y)
    };
    let road: Vec<mapache_core::EastNorth> = ds.way(w).nodes.iter().map(|&n| at(n)).collect();
    for o in ds.ways_in(&mapache_core::geodesy::grown(&bbox, max)) {
        let op = Prim::Way(o);
        if o == w || !ds.is_live(op) || !pred(o) {
            continue;
        }

        let ns = &ds.way(o).nodes;
        for s in ns.windows(2) {
            let (a, b) = (at(s[0]), at(s[1]));
            if apart {
                let off = |p: mapache_core::EastNorth| {
                    road.windows(2)
                        .map(|r| mapache_core::plane::segment_distance([p.x, p.y], [r[0].x, r[0].y], [r[1].x, r[1].y]))
                        .fold(f64::MAX, f64::min)
                };
                if off(a) < 1.0 || off(b) < 1.0 {
                    continue;
                }
            }
            let mid = mapache_core::EastNorth::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let (sx, sy) = (b.x - a.x, b.y - a.y);
            let slen = (sx * sx + sy * sy).sqrt();
            if slen < 1.0 {
                continue;
            }
            // The road segment nearest to this piece of sidewalk.
            let best = road
                .windows(2)
                .map(|r| {
                    let (rx, ry) = (r[1].x - r[0].x, r[1].y - r[0].y);
                    let l2 = (rx * rx + ry * ry).max(1e-9);
                    let raw = ((mid.x - r[0].x) * rx + (mid.y - r[0].y) * ry) / l2;
                    let t = raw.clamp(0.0, 1.0);
                    let (px, py) = (r[0].x + rx * t, r[0].y + ry * t);
                    // Beyond the segment's ends: not beside it.
                    let d = if (0.0..=1.0).contains(&raw) { ((mid.x - px).powi(2) + (mid.y - py).powi(2)).sqrt() } else { f64::MAX };
                    (d, rx, ry, px, py)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((d, rx, ry, px, py)) = best else { continue };
            let rlen = (rx * rx + ry * ry).sqrt().max(1e-9);
            let cos = ((sx * rx + sy * ry) / (slen * rlen)).abs();
            if d > max || d < 1.0 || cos < 0.85 {
                continue;
            }
            // Left of the road's direction: positive cross product.
            let cross = rx * (mid.y - py) - ry * (mid.x - px);
            let (x, y) = (road_along(&road, a), road_along(&road, b));
            out[if cross > 0.0 { LEFT } else { RIGHT }].push((o, x.min(y), x.max(y)));
        }
    }
    out
}

pub fn generate_inspector(ds: &DataSet, sel: &[Prim]) -> Inspector {
    let streets: Vec<WayIdx> = sel.iter().filter_map(|p| p.way()).filter(|&w| generate::generates(ds, w)).collect();
    let drawn = streets.iter().filter(|&&w| tags::read(ds, w).iter().all(|s| s.presence == Presence::Separate)).count();
    Inspector {
        title: "Sidewalks".into(),
        summary: format!("{n} streets selected, {drawn} with their sidewalks drawn apart", n = streets.len()),
        generate: Some(mapache_editor::module::GenerateForm { ways: streets.iter().map(|&w| ds.osm_id(Prim::Way(w)).to_string()).collect(), drawn, action: "tool.sidewalks_generate".into() }),
        ..Default::default()
    }
}

/// A pedestrian crossing: highway=crossing on a street, or a
/// footway=crossing way.
fn is_crossing(ds: &DataSet, p: Prim) -> bool {
    match p {
        Prim::Node(n) => ds.tag(p, "highway") == Some("crossing") && ds.parent_ways(n).into_iter().any(|w| is_street(ds, w)),
        Prim::Way(_) => ds.tag(p, "footway") == Some("crossing"),
        _ => false,
    }
}

/// The junction a crossing belongs to (the first one along its street,
/// either way, within 40 m) and the id of its arm there.
pub fn crossing_home(ds: &DataSet, p: Prim) -> Option<(mapache_core::NodeIdx, String)> {
    let on_road: Vec<mapache_core::NodeIdx> = match p {
        Prim::Node(n) => vec![n],
        Prim::Way(w) => ds.way(w).nodes.iter().copied().filter(|&m| ds.parent_ways(m).into_iter().any(|o| is_street(ds, o))).collect(),
        _ => return None,
    };
    let junction = |m: mapache_core::NodeIdx| mapache_mod_turns::junction::arms(ds, m).iter().filter(|a| is_street(ds, a.way)).count() >= 3;
    for m in on_road {
        for s in ds.parent_ways(m).into_iter().filter(|&o| is_street(ds, o)) {
            let ns = &ds.way(s).nodes;
            for i in (0..ns.len()).filter(|&i| ns[i] == m) {
                for step in [-1isize, 1] {
                    let (mut k, mut along) = (i as isize, 0.0);
                    loop {
                        let next = k + step;
                        if next < 0 || next as usize >= ns.len() {
                            break;
                        }
                        along += crossings::meters(ds.coord(ns[k as usize]), ds.coord(ns[next as usize]));
                        k = next;
                        if along > 40.0 {
                            break;
                        }
                        let j = ns[k as usize];
                        if junction(j) {
                            if let Some(a) = crossings::panel(ds, j).arms.into_iter().find(|a| a.prims.contains(&Prim::Node(m))) {
                                return Some((j, a.id));
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
    None
}

/// A crossing with no junction near (mid-block): its kind and kerbs, set
/// with a click on the node and the way together.
fn lone_crossing(ds: &DataSet, p: Prim) -> Option<Inspector> {
    use mapache_editor::module::{Button, Row, Status};
    let (node, way) = match p {
        Prim::Node(n) => (Some(n), crossings::crossing_way_at(ds, n)),
        Prim::Way(w) => (ds.way(w).nodes.iter().copied().find(|&m| ds.parent_ways(m).into_iter().any(|o| is_street(ds, o))), Some(w)),
        _ => return None,
    };
    let both: Vec<Prim> = node.map(Prim::Node).into_iter().chain(way.map(Prim::Way)).collect();
    let ids: Vec<String> = ds.id_strings(both.iter().copied());
    let kind = node.and_then(|n| mapache_core::highway::crossing_kind(ds, Prim::Node(n))).or_else(|| way.and_then(|w| mapache_core::highway::crossing_kind(ds, Prim::Way(w))));
    let kerbs: Vec<mapache_core::NodeIdx> = way.map(|w| crossings::kerbs(ds, w)).unwrap_or_default();
    let kerb = kerbs.iter().find_map(|&k| ds.tag(Prim::Node(k), "kerb"));
    let mut rows = vec![match kind {
        Some(k) => Row::new("check", format!("Kind: {k}"), Status::Ok, both.clone()),
        None => Row::new("circle-help", "Its kind isn't said yet", Status::Warning, both.clone()),
    }];
    rows.push(match (kerbs.len(), kerb) {
        (0, _) => Row::new("minus", "No kerb nodes", Status::Info, vec![]),
        (n, Some(k)) => Row::new("check", mapache_editor::trnf("{n} kerb: {k}", "{n} kerbs: {k}", n, &[("k", &k)]), Status::Ok, kerbs.iter().map(|&k| Prim::Node(k)).collect()),
        (n, None) => Row::new("circle-help", mapache_editor::trn("{n} kerb of unknown kind", "{n} kerbs of unknown kind", n), Status::Info, kerbs.iter().map(|&k| Prim::Node(k)).collect()),
    });
    let set = |label: &str, icon: &'static str, tags: serde_json::Value| Button { label: label.into(), icon, action: "edit.set_tags".into(), params: serde_json::json!({ "ids": ids, "tags": tags }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false };
    // The kind's tags as the node says them now (else the way).
    let kind = |v: &str| {
        let t = both.first().map(|&x| crossings::kind_tags(ds, x, Some(v))).unwrap_or_default();
        serde_json::Value::Object(t.into_iter().map(|(k, v)| (k.to_string(), v.map_or(serde_json::Value::Null, serde_json::Value::String))).collect())
    };
    let mut buttons = vec![
        set("Unmarked", "minus", kind("unmarked")),
        set("Zebra / marked", "align-justify", kind("marked")),
        set("Traffic lights", "traffic-cone", kind("traffic_signals")),
    ];
    if !kerbs.is_empty() {
        let kerb_ids: Vec<String> = kerbs.iter().map(|&k| ds.osm_id(Prim::Node(k)).to_string()).collect();
        for (label, icon, v) in [("Kerbs lowered", "arrow-down-to-line", "lowered"), ("Kerbs flush", "equal", "flush"), ("Kerbs raised", "arrow-up-to-line", "raised"), ("Kerbs rolled", "waves", "rolled"), ("No kerb", "x", "no")] {
            buttons.push(Button { label: label.into(), icon, action: "edit.set_tags".into(), params: serde_json::json!({ "ids": kerb_ids, "tags": { "kerb": v } }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
        }
    }
    Some(Inspector {
        title: "Crossing".into(),
        summary: "Not at a junction: its own tags".into(),
        rows,
        buttons,
        ..Default::default()
    })
}

pub fn crossings_inspector(ds: &DataSet, n: mapache_core::NodeIdx) -> Inspector {
    let c = crossings::panel(ds, n);
    let drawn = c.arms.iter().filter(|a| !a.crossing.is_empty()).count();
    Inspector {
        title: "Crossings".into(),
        summary: format!("{drawn} of {n} roads with a crossing", n = c.arms.len()),
        crossings: Some(c),
        ..Default::default()
    }
}

/// A sidewalk drawn as its own way: how far it is from its street, and
/// buttons (and a click on the map) to move it sideways.
pub fn sidewalk_inspector(ds: &DataSet, w: WayIdx) -> Inspector {
    let id = ds.osm_id(Prim::Way(w)).to_string();
    let beside = shift::street_beside(ds, w);
    let summary = match beside {
        Some((s, d, _)) => {
            let p = Prim::Way(s);
            let name = ds.label(p);
            format!("{d:.1} m from the middle of {name}")
        }
        None => String::new(),
    };
    // Moving it: the arrows point where it goes on the map.
    let further = shift::further_direction(ds, w);
    let by = |label: &str, hint: &str, m: f64| {
        let d = further.map_or((0.0, 1.0), |f| if m < 0.0 { (-f.0, -f.1) } else { f });
        mapache_editor::module::Button { label: label.into(), icon: shift::arrow(d), action: "tool.sidewalk_shift".into(), params: serde_json::json!({ "way": id, "by": m }), enabled: true, hint: hint.into(), new_row: false, marks: Vec::new(), preview: true }
    };
    // In rows across the panel: Free move, the moves, Parallel, Split.
    let mut buttons = if further.is_some() {
        let mut v = vec![
            by("1 m", "1 m closer to the street", -1.0),
            by("25 cm", "25 cm closer to the street", -0.25),
            by("25 cm", "25 cm further from the street", 0.25),
            by("1 m", "1 m further from the street", 1.0),
            mapache_editor::module::Button { label: "Parallel to the street".into(), icon: "equal", action: "tool.sidewalk_parallel".into(), params: serde_json::json!({ "way": id }), enabled: true, hint: String::new(), new_row: true, marks: Vec::new(), preview: true },
        ];
        v[0].new_row = true;
        v
    } else {
        vec![]
    };
    // Where it would be split by facades, shown while the pointer is on
    // the button: a stroke across it at each cut.
    let cuts = facades::cuts(ds, w, facades::REACH, facades::MIN_LENGTH);
    let nodes = &ds.way(w).nodes;
    let marks = cuts
        .iter()
        .map(|c| {
            let (a, b) = (ds.coord(nodes[c.seg]).project(), ds.coord(nodes[(c.seg + 1).min(nodes.len() - 1)]).project());
            mapache_editor::module::Mark::Cut { at: [c.at.lat(), c.at.lon()], along: [b.x - a.x, b.y - a.y], to: c.facade.map(|f| [f.lat(), f.lon()]) }
        })
        .collect();
    buttons.push(mapache_editor::module::Button { label: "Split by facades".into(), icon: "scissors", action: "tool.sidewalk_split_facades".into(), params: serde_json::json!({ "way": id }), enabled: !cuts.is_empty(), hint: String::new(), new_row: true, marks, preview: true });
    Inspector {
        title: "Sidewalk".into(),
        summary,
        buttons,
        map_modes: vec![mapache_editor::module::MapMode {
            label: "Free move".into(),
            icon: "move-horizontal",
            hint: "Click where the sidewalk should run. It moves sideways there, its crossings and footways sliding along".into(),
            action: "tool.sidewalk_shift".into(),
            anywhere: true,
            start: false,
            once: true,
        }],
        ..Default::default()
    }
}

pub fn inspect(ds: &DataSet, w: WayIdx) -> Inspector {
    let p = Prim::Way(w);
    let sides = tags::read(ds, w);
    let near = separate_ways(ds, w);
    let side = |i: usize| {
        let s = &sides[i];
        StreetSide { presence: s.presence.as_str().into(), surface: s.surface.clone(), width: s.width.clone(), smoothness: s.smoothness.clone(), separate_nearby: !near[i].is_empty(), separate: near[i].iter().map(|&o| ds.osm_id(Prim::Way(o)).to_string()).collect() }
    };
    let label = mapache_core::highway::road_label(ds, w);
    let oneway = mapache_core::highway::oneway(ds, w);
    let known = sides.iter().filter(|s| s.presence != Presence::Unknown).count();
    let summary = match known {
        0 => "Sidewalks not mapped yet".to_string(),
        1 => "One side mapped".to_string(),
        _ => String::new(),
    };
    Inspector {
        title: "Sidewalks".into(),
        summary,
        profile: Some(StreetProfile {
            way: ds.osm_id(p).to_string(),
            label,
            oneway,
            lanes: ds.tag(p, "lanes").and_then(|l| l.parse().ok()),
            sides: [side(LEFT), side(RIGHT)],
            action: "tool.sidewalk_set".into(),
            default_offset: (crossings::road_width(ds, w) / 2.0 + draw::BEYOND_KERB) as f32,
        }),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
