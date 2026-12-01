//! What roads say about themselves that several crates read, read once:
//! which roads cars drive on, and which way traffic goes. So a road is a
//! road, and one-way, alike in the lanes panel, the turn diagram, the
//! sidewalks, a bus route's checks, the validator and the map's arrows.
//!
//! Each user states how its own question differs from the base
//! (restrictions also apply on tracks; motorways have no sidewalks).

use crate::{DataSet, Prim, WayIdx};

/// The `highway` values of roads cars and buses drive on, with lanes
/// (not tracks, paths, footways, nor raceways and other special ways).
pub const CAR_ROADS: &[&str] = &[
    "motorway", "motorway_link", "trunk", "trunk_link", "primary", "primary_link", "secondary", "secondary_link", "tertiary", "tertiary_link", "unclassified", "residential",
    "living_street", "service", "road", "busway",
];

/// `highway` values on a way that isn't a way to go along: not built yet
/// (proposed, under construction), or a platform, a corridor inside a
/// building, a lift, a stop drawn as a way.
pub const NOT_A_WAY: &[&str] = &["proposed", "construction", "platform", "corridor", "elevator", "bus_stop"];

/// A `highway` value of a way to go along ([`NOT_A_WAY`] aren't).
pub fn is_way_value(h: &str) -> bool {
    !NOT_A_WAY.contains(&h)
}

/// A highway to go along: `highway` set and not one of [`NOT_A_WAY`].
pub fn is_way(ds: &DataSet, w: WayIdx) -> bool {
    ds.tag(Prim::Way(w), "highway").is_some_and(is_way_value)
}

/// A road as a line, not deleted: `highway` one of `kinds` and not drawn
/// as an area (`area=yes`).
pub fn is_road_of(ds: &DataSet, w: WayIdx, kinds: &[&str]) -> bool {
    let p = Prim::Way(w);
    ds.is_live(p) && ds.tag(p, "highway").is_some_and(|h| kinds.contains(&h)) && ds.tag(p, "area") != Some("yes")
}

/// A road cars drive on ([`CAR_ROADS`], as a line, not deleted).
pub fn is_car_road(ds: &DataSet, w: WayIdx) -> bool {
    is_road_of(ds, w, CAR_ROADS)
}

/// A road's label: its name or ref, else its kind ("residential",
/// "living street").
pub fn road_label(ds: &DataSet, w: WayIdx) -> String {
    let p = Prim::Way(w);
    ds.name_or_ref(p).map(str::to_string).unwrap_or_else(|| ds.tag(p, "highway").unwrap_or("road").replace('_', " "))
}

/// A way that crosses a road: `footway`, `cycleway` or `path` =crossing.
pub fn is_crossing_way(ds: &DataSet, w: WayIdx) -> bool {
    let p = Prim::Way(w);
    ["footway", "cycleway", "path"].iter().any(|k| ds.tag(p, k) == Some("crossing"))
}

/// A crossing's kind: `crossing=*` as it says, else what the separate
/// keys say (many crossings carry only those): `crossing:signals=yes` is
/// `traffic_signals`; `crossing:markings` no or other is `unmarked` or
/// `marked`; `crossing:signals=no` alone, `uncontrolled`. None when
/// nothing says.
pub fn crossing_kind(ds: &DataSet, p: Prim) -> Option<&str> {
    if let Some(v) = ds.tag(p, "crossing") {
        return Some(v);
    }
    if ds.tag(p, "crossing:signals") == Some("yes") {
        return Some("traffic_signals");
    }
    match ds.tag(p, "crossing:markings") {
        Some("no") => return Some("unmarked"),
        Some(_) => return Some("marked"),
        None => {}
    }
    (ds.tag(p, "crossing:signals") == Some("no")).then_some("uncontrolled")
}

/// The live crossing ways ([`is_crossing_way`]) through node `n`, but
/// `except`.
pub fn crossings_at(ds: &DataSet, n: crate::NodeIdx, except: Option<WayIdx>) -> Vec<WayIdx> {
    ds.ways_of(n).filter(|&c| Some(c) != except && ds.is_live(Prim::Way(c)) && is_crossing_way(ds, c)).collect()
}

/// How wide a lane is taken to be where nothing says (m).
pub const LANE_WIDTH: f64 = 3.2;

/// A road's `width` (m; `3,5` read as `3.5`), when it says a believable
/// one (over 1, under 60).
pub fn width_tag(ds: &DataSet, w: WayIdx) -> Option<f64> {
    ds.tag(Prim::Way(w), "width").and_then(|v| crate::measure::metres(&v.replace(',', "."))).filter(|v| *v > 1.0 && *v < 60.0)
}

/// A road's width as its tags say it: [`width_tag`], else `lanes` (1 to
/// 11) × [`LANE_WIDTH`]; None when they say neither (the caller's usual
/// width for its kind then).
pub fn tagged_width(ds: &DataSet, w: WayIdx) -> Option<f64> {
    width_tag(ds, w).or_else(|| ds.tag(Prim::Way(w), "lanes").and_then(|l| l.trim().parse::<f64>().ok()).filter(|l| (1.0..12.0).contains(l)).map(|l| l * LANE_WIDTH))
}

/// Which way traffic goes on the road: along the way (1), against it
/// (-1), or both (0). `oneway` says it when it is yes/-1/no (and their
/// synonyms); otherwise roundabouts (`junction=roundabout` or
/// `circular`) and motorways with their links are one-way along the way.
/// Other `oneway` values (`reversible`, `alternating`) fall to the same
/// implied rules.
pub fn oneway(ds: &DataSet, w: WayIdx) -> i8 {
    let p = Prim::Way(w);
    match ds.tag(p, "oneway") {
        Some("yes" | "1" | "true") => 1,
        Some("-1" | "reverse") => -1,
        Some("no" | "false" | "0") => 0,
        _ if ds.tag(p, "junction").is_some_and(|j| j == "roundabout" || j == "circular") => 1,
        _ if ds.tag(p, "highway").is_some_and(|h| h == "motorway" || h == "motorway_link") => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LatLon, Meta, Tags};

    /// One two-node way for each set of tags.
    fn ways(cases: &[&[(&str, &str)]]) -> (DataSet, Vec<WayIdx>) {
        let mut ds = DataSet::new();
        let a = ds.load_node(Meta { id: 1, ..Default::default() }, Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let b = ds.load_node(Meta { id: 2, ..Default::default() }, Tags::default(), LatLon::from_degrees(0.0, 0.001));
        let ws = cases
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let tags = ds.make_tags(t.iter().copied());
                ds.load_way(Meta { id: 10 + i as i64, ..Default::default() }, tags, vec![a, b])
            })
            .collect();
        ds.finish_load();
        (ds, ws)
    }

    #[test]
    fn one_reading_of_oneway() {
        let cases: &[(&[(&str, &str)], i8)] = &[
            (&[("highway", "residential")], 0),
            (&[("highway", "residential"), ("oneway", "yes")], 1),
            (&[("highway", "residential"), ("oneway", "-1")], -1),
            (&[("highway", "primary"), ("junction", "roundabout")], 1),
            (&[("highway", "primary"), ("junction", "circular")], 1),
            (&[("highway", "motorway")], 1),
            (&[("highway", "motorway_link")], 1),
            (&[("highway", "motorway_link"), ("oneway", "no")], 0),
            (&[("highway", "primary"), ("oneway", "reversible")], 0),
        ];
        let (ds, ws) = ways(&cases.iter().map(|c| c.0).collect::<Vec<_>>());
        for ((tags, want), w) in cases.iter().zip(ws) {
            assert_eq!(oneway(&ds, w), *want, "{tags:?}");
        }
    }

    #[test]
    fn a_crossings_kind_from_either_scheme() {
        type Case = (&'static [(&'static str, &'static str)], Option<&'static str>);
        let cases: &[Case] = &[
            (&[("footway", "crossing")], None),
            (&[("footway", "crossing"), ("crossing", "zebra")], Some("zebra")),
            (&[("footway", "crossing"), ("crossing", "marked"), ("crossing:signals", "yes")], Some("marked")),
            (&[("footway", "crossing"), ("crossing:signals", "yes"), ("crossing:markings", "zebra")], Some("traffic_signals")),
            (&[("footway", "crossing"), ("crossing:signals", "no"), ("crossing:markings", "zebra")], Some("marked")),
            (&[("footway", "crossing"), ("crossing:markings", "no")], Some("unmarked")),
            (&[("footway", "crossing"), ("crossing:signals", "no")], Some("uncontrolled")),
            (&[("footway", "crossing"), ("crossing:island", "yes")], None),
        ];
        let (ds, ws) = ways(&cases.iter().map(|c| c.0).collect::<Vec<_>>());
        for ((tags, want), w) in cases.iter().zip(ws) {
            assert_eq!(crossing_kind(&ds, Prim::Way(w)), *want, "{tags:?}");
        }
    }

    #[test]
    fn car_roads() {
        let cases: &[(&[(&str, &str)], bool)] = &[
            (&[("highway", "residential")], true),
            (&[("highway", "busway")], true),
            (&[("highway", "residential"), ("area", "yes")], false),
            (&[("highway", "track")], false),
            (&[("highway", "footway")], false),
            (&[("highway", "raceway")], false),
            (&[("highway", "residental")], false),
        ];
        let (ds, ws) = ways(&cases.iter().map(|c| c.0).collect::<Vec<_>>());
        for ((tags, want), &w) in cases.iter().zip(&ws) {
            assert_eq!(is_car_road(&ds, w), *want, "{tags:?}");
        }
        assert!(is_road_of(&ds, ws[3], &[CAR_ROADS, &["track"]].concat()), "a list of one's own");
    }
}
