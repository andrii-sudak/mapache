//! How tall a building is, as its tags say: read once for the buildings
//! module (its panel, checks and 3D model) and the 3D view.

use crate::dataset::{DataSet, Prim};
use crate::measure::metres;

/// A level's height (m) when only levels are tagged.
pub const LEVEL_HEIGHT: f64 = 3.0;

/// Heights past this (m) are typos (`height=1e300`), kept at it.
const TALLEST: f64 = 1000.0;

/// A building: tagged `building` other than `no`.
pub fn is_building(ds: &DataSet, p: Prim) -> bool {
    ds.tag(p, "building").is_some_and(|v| v != "no")
}

/// A building's outline as a way: live, closed (three corners at least)
/// and a building.
pub fn is_outline(ds: &DataSet, w: crate::WayIdx) -> bool {
    let p = Prim::Way(w);
    ds.is_live(p) && ds.way(w).is_ring() && is_building(ds, p)
}

/// A whole number of levels.
pub fn levels(v: &str) -> Option<u32> {
    v.trim().parse::<u32>().ok()
}

/// Height from the levels: levels × 3 m, plus the roof (its height, or
/// its levels × 3 m).
pub fn estimate(levels_tag: Option<&str>, roof_levels: Option<&str>, roof_height: Option<&str>) -> Option<f64> {
    let l = levels(levels_tag?)? as f64 * LEVEL_HEIGHT;
    let roof = roof_height.and_then(metres).or_else(|| roof_levels.and_then(levels).map(|r| r as f64 * LEVEL_HEIGHT)).unwrap_or(0.0);
    Some((l + roof).min(TALLEST))
}

/// The height of `p` (m): `height`, else worked out from its levels and
/// roof. None when it says neither.
pub fn height(ds: &DataSet, p: Prim) -> Option<f64> {
    ds.tag(p, "height").and_then(metres).map(|m| m.min(TALLEST)).or_else(|| estimate(ds.tag(p, "building:levels"), ds.tag(p, "roof:levels"), ds.tag(p, "roof:height")))
}

/// Below the ground (`layer` < 0, `location=underground`): a car park,
/// a part that is a cellar. Drawn only when what is below ground is.
pub fn underground(ds: &DataSet, p: Prim) -> bool {
    ds.layer(p).is_some_and(|l| l < 0) || ds.tag(p, "location") == Some("underground")
}

/// How far under the ground what is below ground stops (m): at the
/// ground it would be level with whatever lies there, and the two would
/// flicker in turns.
pub const UNDER_GAP: f64 = 0.1;

/// Where `p` starts above the ground (m): `min_height`, else its
/// `building:min_level` × 3 m, else 0.
pub fn base(ds: &DataSet, p: Prim) -> f64 {
    ds.tag(p, "min_height").and_then(metres).map(|m| m.min(TALLEST)).or_else(|| ds.tag(p, "building:min_level").and_then(levels).map(|l| l.min(300) as f64 * LEVEL_HEIGHT)).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LatLon, Meta, Tags};

    #[test]
    fn heights_as_tagged() {
        let mut ds = DataSet::new();
        let n = ds.load_node(Meta { id: 1, ..Default::default() }, Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let way = |ds: &mut DataSet, id: i64, tags: &[(&str, &str)]| {
            let t = ds.make_tags(tags.iter().copied());
            Prim::Way(ds.load_way(Meta { id, ..Default::default() }, t, vec![n]))
        };
        let roofed = way(&mut ds, 10, &[("building:levels", "3"), ("roof:height", "4")]);
        let tall = way(&mut ds, 11, &[("height", "1e9"), ("min_height", "40'")]);
        let bare = way(&mut ds, 12, &[("building:min_level", "2")]);
        assert_eq!(height(&ds, roofed), Some(13.0), "the roof counts");
        assert_eq!((height(&ds, tall), (base(&ds, tall) * 1000.0).round()), (Some(1000.0), 12192.0));
        assert_eq!((height(&ds, bare), base(&ds, bare)), (None, 6.0));
    }
}
