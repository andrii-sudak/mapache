//! Where a brand exists: the Name Suggestion Index's `locationSet`s
//! (`{include: […], exclude: […]}`) checked at a place. Their entries are
//! country and region codes (`es`, `150` Europe, `eu`, `gb-eng`…, read
//! from country-coder's borders, `mapache_core::borders`), custom regions of
//! the index (`es-ca.geojson`, from its `featureCollection.json`) and
//! circles (`[lon, lat]`, 25 km, or `[lon, lat, km]`).

pub use mapache_core::borders::{Area, Borders};
use mapache_core::LatLon;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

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
        let madrid = Here::new(LatLon::from_degrees(40.42, -3.70), b, &regions);
        let lisbon = Here::new(LatLon::from_degrees(38.72, -9.14), b, &regions);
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
