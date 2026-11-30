//! Where a brand exists: the Name Suggestion Index's `locationSet`s
//! (`{include: […], exclude: […]}`) checked at a place. Their entries are
//! country and region codes (`es`, `150` Europe, `eu`, `gb-eng`…, read
//! from country-coder's borders, `data/borders.json`), custom regions of
//! the index (`es-ca.geojson`, from its `featureCollection.json`) and
//! circles (`[lon, lat]`, 25 km, or `[lon, lat, km]`).

use mapache_core::LatLon;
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
    fn from_geometry(g: &Value) -> Option<Area> {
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

    pub fn contains(&self, lon: f64, lat: f64) -> bool {
        if lon < self.min[0] || lon > self.max[0] || lat < self.min[1] || lat > self.max[1] {
            return false;
        }
        // Even–odd over every ring's edges at once: holes and islands alike.
        self.rings.iter().fold(false, |c, r| c ^ mapache_core::plane::ring_contains(r, [lon, lat]))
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
    world: Option<usize>,
}

impl Borders {
    pub fn builtin() -> Borders {
        Borders::parse(include_str!("../data/borders.json")).expect("bundled borders.json")
    }

    pub fn parse(json: &str) -> Result<Borders, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("borders: {e}"))?;
        let features = v["features"].as_array().ok_or("borders: no features")?;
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
        for (i, f) in features.iter().enumerate() {
            let p = &f["properties"];
            country.push(find(p["country"].as_str()));
            groups.push(p["groups"].as_array().into_iter().flatten().filter_map(|g| find(g.as_str())).collect());
            if let Some(a) = Area::from_geometry(&f["geometry"]) {
                areas.push((a, i));
            }
        }
        Ok(Borders { areas, codes, country, groups, world: find(Some("001")) })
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
}

/// One entry of a location set.
#[derive(Clone, Debug, PartialEq)]
pub enum Loc {
    Code(String),
    /// A custom region of the index (`es-ca.geojson`).
    Region(String),
    /// Centre and radius in km.
    Circle(f64, f64, f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocationSet {
    pub include: Vec<Loc>,
    pub exclude: Vec<Loc>,
}

impl LocationSet {
    pub fn parse(v: &Value) -> LocationSet {
        let list = |k: &str| -> Vec<Loc> {
            v[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| match e {
                    Value::String(s) if s.ends_with(".geojson") => Some(Loc::Region(s.to_lowercase())),
                    Value::String(s) => Some(Loc::Code(s.to_lowercase())),
                    Value::Array(a) => Some(Loc::Circle(a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2).and_then(Value::as_f64).unwrap_or(25.0))),
                    _ => None,
                })
                .collect()
        };
        LocationSet { include: list("include"), exclude: list("exclude") }
    }
}

/// A place, with the codes it is in (worked out once, asked many times).
pub struct Here<'a> {
    pub at: LatLon,
    codes: FxHashSet<String>,
    regions: &'a FxHashMap<String, Area>,
}

impl<'a> Here<'a> {
    pub fn new(at: LatLon, borders: &Borders, regions: &'a FxHashMap<String, Area>) -> Here<'a> {
        Here { at, codes: borders.codes_at(at.lon(), at.lat()), regions }
    }

    fn is_in(&self, l: &Loc) -> bool {
        match l {
            Loc::Code(c) => self.codes.contains(c),
            Loc::Region(r) => self.regions.get(r).is_some_and(|a| a.contains(self.at.lon(), self.at.lat())),
            Loc::Circle(lon, lat, km) => {
                mapache_core::geodesy::distance_deg((self.at.lat(), self.at.lon()), (*lat, *lon)) <= *km * 1000.0
            }
        }
    }

    /// Does the set take in this place?
    pub fn within(&self, set: &LocationSet) -> bool {
        set.include.iter().any(|l| self.is_in(l)) && !set.exclude.iter().any(|l| self.is_in(l))
    }
}

/// The index's custom regions, by id (lower case).
pub fn parse_regions(json: &str) -> Result<FxHashMap<String, Area>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("regions: {e}"))?;
    Ok(v["features"]
        .as_array()
        .ok_or("regions: no features")?
        .iter()
        .filter_map(|f| Some((f["id"].as_str()?.to_lowercase(), Area::from_geometry(&f["geometry"])?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_their_codes() {
        let b = Borders::builtin();
        // Madrid: Spain, the EU, Europe, the world.
        let c = b.codes_at(-3.70, 40.42);
        for code in ["es", "esp", "724", "eu", "150", "001"] {
            assert!(c.contains(code), "{code} not in {c:?}");
        }
        assert!(!c.contains("pt"));
        // Mallorca: also its own code.
        assert!(b.codes_at(2.65, 39.57).contains("es-ib"));
        // London: England in Great Britain.
        let c = b.codes_at(-0.12, 51.5);
        assert!(c.contains("gb") && c.contains("gb-eng"));
        // At sea: the world only.
        let c = b.codes_at(-30.0, 30.0);
        assert!(c.contains("001") && !c.contains("150"));
    }

    #[test]
    fn location_sets() {
        let b = Borders::builtin();
        let regions = parse_regions(r#"{"features": [{"id": "x.geojson", "geometry": {"type": "Polygon", "coordinates": [[[-4, 40], [-3, 40], [-3, 41], [-4, 41], [-4, 40]]]}}]}"#).unwrap();
        let madrid = Here::new(LatLon::from_degrees(40.42, -3.70), &b, &regions);
        let lisbon = Here::new(LatLon::from_degrees(38.72, -9.14), &b, &regions);
        let set = |j: &str| LocationSet::parse(&serde_json::from_str(j).unwrap());
        let mercadona = set(r#"{"include": ["es", "pt"]}"#);
        assert!(madrid.within(&mercadona) && lisbon.within(&mercadona));
        let lidl = set(r#"{"include": ["001"], "exclude": ["bg", "rs"]}"#);
        assert!(madrid.within(&lidl));
        assert!(!madrid.within(&set(r#"{"include": ["001"], "exclude": ["es"]}"#)));
        assert!(madrid.within(&set(r#"{"include": ["x.geojson"]}"#)) && !lisbon.within(&set(r#"{"include": ["x.geojson"]}"#)));
        assert!(madrid.within(&set(r#"{"include": [[-3.7, 40.5]]}"#)) && !lisbon.within(&set(r#"{"include": [[-3.7, 40.5]]}"#)));
    }
}
