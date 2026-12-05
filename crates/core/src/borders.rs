//! Countries and regions by place: country-coder's borders
//! (`data/borders.json`, see `data/SOURCE.txt`), simplified shapes of
//! every country and of some of their parts (England, Hawaii, the Canary
//! Islands…), with their codes, the groups they belong to (`150` Europe,
//! `eu`) and the side traffic drives on. For where a brand exists, the
//! driving side of a road, a validator rule's `inside("FR")`.

use std::sync::OnceLock;

use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

/// A polygonal area: its rings (holes too; inside by the even-odd rule)
/// and their box.
#[derive(Debug, Default)]
pub struct Area {
    rings: Vec<Vec<[f64; 2]>>,
    min: [f64; 2],
    max: [f64; 2],
}

impl Area {
    /// From a GeoJSON Polygon or MultiPolygon.
    pub fn from_geometry(g: &Value) -> Option<Area> {
        let ring = |r: &Value| -> Vec<[f64; 2]> { r.as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect() };
        let polys: Vec<&Value> = match g["type"].as_str()? {
            "Polygon" => vec![&g["coordinates"]],
            "MultiPolygon" => g["coordinates"].as_array()?.iter().collect(),
            _ => return None,
        };
        let rings: Vec<Vec<[f64; 2]>> = polys.iter().flat_map(|p| p.as_array().into_iter().flatten().map(ring)).filter(|r| r.len() >= 3).collect();
        if rings.is_empty() {
            return None;
        }
        let mut a = Area { rings, min: [f64::MAX; 2], max: [f64::MIN; 2] };
        for p in a.rings.iter().flatten() {
            a.min = [a.min[0].min(p[0]), a.min[1].min(p[1])];
            a.max = [a.max[0].max(p[0]), a.max[1].max(p[1])];
        }
        Some(a)
    }

    /// Whether the place (degrees) is in it.
    pub fn contains(&self, lon: f64, lat: f64) -> bool {
        if lon < self.min[0] || lon > self.max[0] || lat < self.min[1] || lat > self.max[1] {
            return false;
        }
        // Even–odd over every ring's edges at once: holes and islands alike.
        self.rings.iter().fold(false, |c, r| c ^ crate::plane::ring_contains(r, [lon, lat]))
    }
}

/// country-coder's borders: the areas with a shape, and every code (ISO
/// 3166 alpha-2 and -3 and numeric, UN M49, Wikidata, aliases, English
/// name; lower case) of them, their countries and their groups.
pub struct Borders {
    areas: Vec<(Area, usize)>,
    /// Each feature's codes, its country's index and its groups' indices.
    codes: Vec<Vec<String>>,
    country: Vec<Option<usize>>,
    groups: Vec<Vec<usize>>,
    /// Each feature: traffic drives on the left there (its `driveSide`).
    left: Vec<bool>,
    world: Option<usize>,
}

impl Borders {
    /// The borders shipped (`data/borders.json`), read once, on first use.
    pub fn builtin() -> &'static Borders {
        static B: OnceLock<Borders> = OnceLock::new();
        B.get_or_init(|| Borders::parse(include_str!("../data/borders.json")).expect("bundled borders.json"))
    }

    /// country-coder's `borders.json` read; None if it isn't one.
    fn parse(json: &str) -> Option<Borders> {
        let v: Value = serde_json::from_str(json).ok()?;
        let features = v["features"].as_array()?;
        let mut codes: Vec<Vec<String>> = Vec::with_capacity(features.len());
        let mut by_code: FxHashMap<String, usize> = FxHashMap::default();
        for (i, f) in features.iter().enumerate() {
            let p = &f["properties"];
            let mut c: Vec<String> = ["iso1A2", "iso1A3", "iso1N3", "m49", "wikidata", "nameEn"].iter().filter_map(|k| p[*k].as_str()).map(str::to_lowercase).collect();
            c.extend(p["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_lowercase));
            for x in &c {
                by_code.entry(x.clone()).or_insert(i);
            }
            codes.push(c);
        }
        let find = |s: Option<&str>| s.and_then(|s| by_code.get(&s.to_lowercase()).copied());
        let mut areas = Vec::new();
        let mut country = Vec::with_capacity(features.len());
        let mut groups = Vec::with_capacity(features.len());
        let mut left = Vec::with_capacity(features.len());
        for (i, f) in features.iter().enumerate() {
            let p = &f["properties"];
            country.push(find(p["country"].as_str()));
            left.push(p["driveSide"].as_str() == Some("left"));
            groups.push(p["groups"].as_array().into_iter().flatten().filter_map(|g| find(g.as_str())).collect());
            if let Some(a) = Area::from_geometry(&f["geometry"]) {
                areas.push((a, i));
            }
        }
        Some(Borders { areas, codes, country, groups, left, world: find(Some("001")) })
    }

    /// Every code of the place: its area's, its country's, their groups'
    /// and the world's.
    pub fn codes_at(&self, lon: f64, lat: f64) -> FxHashSet<String> {
        let mut out = FxHashSet::default();
        let add = |i: usize, out: &mut FxHashSet<String>| out.extend(self.codes[i].iter().cloned());
        if let Some(w) = self.world {
            add(w, &mut out);
        }
        for (a, i) in &self.areas {
            if !a.contains(lon, lat) {
                continue;
            }
            let mut todo = vec![*i];
            todo.extend(self.country[*i]);
            let mut seen = FxHashSet::default();
            while let Some(j) = todo.pop() {
                if !seen.insert(j) {
                    continue;
                }
                add(j, &mut out);
                todo.extend(self.groups[j].iter().copied());
                todo.extend(self.country[j]);
            }
        }
        out
    }

    /// Whether the place is in the country or region of an ISO 3166 code
    /// (`FR`, `GB-ENG`; either case), as JOSM's `inside("FR")` asks: a
    /// part with a code of its own (Guadeloupe, `GP`) is in its country's
    /// too (`FR`).
    pub fn has_code_at(&self, code: &str, lon: f64, lat: f64) -> bool {
        self.codes_at(lon, lat).contains(&code.to_lowercase())
    }

    /// A place (lon, lat) in the country or region of `code`, the same
    /// each time: the first point of a grid over its largest part that is
    /// in it (to try a rule's example there, as JOSM does).
    pub fn place_in(&self, code: &str) -> Option<(f64, f64)> {
        let code = code.to_lowercase();
        let has = |i: usize| self.codes[i].contains(&code) || self.country[i].is_some_and(|c| self.codes[c].contains(&code));
        let size = |a: &Area| (a.max[0] - a.min[0]) * (a.max[1] - a.min[1]);
        let (a, _) = self.areas.iter().filter(|(_, i)| has(*i)).max_by(|x, y| size(&x.0).total_cmp(&size(&y.0)))?;
        (1..=6).find_map(|k| {
            let n = 1usize << k;
            (1..n).flat_map(|i| (1..n).map(move |j| (i, j))).map(|(i, j)| (a.min[0] + (a.max[0] - a.min[0]) * i as f64 / n as f64, a.min[1] + (a.max[1] - a.min[1]) * j as f64 / n as f64)).find(|&(lon, lat)| self.codes_at(lon, lat).contains(&code))
        })
    }

    /// Traffic drives on the left at the place: an area it is in says so.
    pub fn left_hand_at(&self, lon: f64, lat: f64) -> bool {
        self.areas.iter().any(|(a, i)| self.left[*i] && a.contains(lon, lat))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_driving_side_by_place() {
        let b = Borders::builtin();
        // London: the United Kingdom's codes and England's, Europe, the world.
        let london = b.codes_at(-0.1278, 51.5074);
        for c in ["gb", "gbr", "gb-eng", "england", "150", "001"] {
            assert!(london.contains(c), "{c}");
        }
        assert!(!b.codes_at(-99.1332, 19.4326).contains("gb"), "Mexico City");
        // By ISO code, as JOSM's inside(): a part is in its country too.
        assert!(b.has_code_at("GB", -0.1278, 51.5074) && b.has_code_at("gb-eng", -0.1278, 51.5074));
        assert!(b.has_code_at("GP", -61.55, 16.25) && b.has_code_at("FR", -61.55, 16.25), "Guadeloupe");
        assert!(!b.has_code_at("FR", -99.1332, 19.4326));
        for code in ["FR", "US", "DE", "LI", "BA", "DK"] {
            let (lon, lat) = b.place_in(code).unwrap_or_else(|| panic!("{code}"));
            assert!(b.has_code_at(code, lon, lat), "{code}");
            assert_eq!(b.place_in(code), Some((lon, lat)), "the same each time");
        }
        assert_eq!(b.place_in("XX"), None);
        // London, Tokyo, Sydney, Hong Kong, Mumbai, Nairobi: left.
        for (lat, lon) in [(51.5074, -0.1278), (35.6812, 139.7671), (-33.8688, 151.2093), (22.2819, 114.1582), (19.0760, 72.8777), (-1.2921, 36.8219)] {
            assert!(b.left_hand_at(lon, lat), "{lat},{lon}");
        }
        // Mexico City, Paris, New York, Shenzhen, Vientiane, the open sea: right.
        for (lat, lon) in [(19.4326, -99.1332), (48.8566, 2.3522), (40.7128, -74.006), (22.5431, 114.0579), (17.9757, 102.6331), (0.0, -30.0)] {
            assert!(!b.left_hand_at(lon, lat), "{lat},{lon}");
        }
    }
}
