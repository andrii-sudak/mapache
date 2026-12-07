pub use mapache_core::borders::{Area, Borders, Here, Loc, LocationSet};
#[cfg(test)]
use mapache_core::LatLon;
use rustc_hash::FxHashMap;
use serde_json::Value;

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
        let c = b.codes_at(-3.70, 40.42);
        for code in ["es", "esp", "724", "eu", "150", "001"] {
            assert!(c.contains(code), "{code} not in {c:?}");
        }
        assert!(!c.contains("pt"));
        assert!(b.codes_at(2.65, 39.57).contains("es-ib"));
        let c = b.codes_at(-0.12, 51.5);
        assert!(c.contains("gb") && c.contains("gb-eng"));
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
