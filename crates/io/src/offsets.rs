//! The Imagery Offset Database (offsets.textual.ru, JOSM's plugin of the
//! same name): offsets other mappers measured for an imagery somewhere,
//! to line it up the same way. Read only.


use serde_json::Value;


pub const SERVER: &str = "https://offsets.textual.ru";

#[derive(Clone, Debug, PartialEq)]
pub struct Offset {
    pub id: String,
    /// Where it was measured (the true place)…
    pub lat: f64,
    pub lon: f64,
    /// …and where the imagery shows that place.
    pub imlat: f64,
    pub imlon: f64,
    pub author: String,
    pub description: String,
    pub date: String,
    /// Why it was withdrawn, if it was.
    pub deprecated: Option<String>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    /// The imagery it is for, as the database names it ("bing", an
    /// address without its scheme and tile part).
    pub imagery: String,
}

impl Offset {
    /// The shift to give the imagery, in meters east and north.
    pub fn meters(&self) -> (f64, f64) {
        let (north, east) = mapache_core::geodesy::degree_lengths(self.lat);
        ((self.lon - self.imlon) * east, (self.lat - self.imlat) * north)
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

pub fn parse(json: &str) -> Result<Vec<Offset>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("offsets: {e}"))?;
    if let Some(e) = v["error"].as_str() {
        return Err(format!("offsets: {e}"));
    }
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["type"].as_str() == Some("offset"))
        .filter_map(|x| {
            Some(Offset {
                id: x["id"].as_str().map(str::to_string).or_else(|| x["id"].as_u64().map(|n| n.to_string()))?,
                lat: num(&x["lat"])?,
                lon: num(&x["lon"])?,
                imlat: num(&x["imlat"])?,
                imlon: num(&x["imlon"])?,
                author: x["author"].as_str().unwrap_or("").to_string(),
                description: x["description"].as_str().unwrap_or("").to_string(),
                date: x["date"].as_str().unwrap_or("").to_string(),
                deprecated: x["deprecated"].is_object().then(|| x["deprecated"]["reason"].as_str().unwrap_or("").to_string()),
                min_zoom: num(&x["min-zoom"]).unwrap_or(0.0) as u8,
                max_zoom: num(&x["max-zoom"]).unwrap_or(30.0) as u8,
                imagery: x["imagery"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect())
}

/// Offsets within `radius_km` of a point (all imagery). Blocks.
pub fn near(lat: f64, lon: f64, radius_km: u32) -> Result<Vec<Offset>, String> {
    // The radius must be a whole number of kilometers.
    let url = format!("{SERVER}/get?lat={lat:.6}&lon={lon:.6}&radius={}&format=json", radius_km.max(1));
    parse(&crate::http::get_text_with(crate::http::brief_agent(), &url, 10 << 20, "offsets")?)
}

/// How the database names an imagery: "bing" for Bing, else its address
/// without the scheme, a mirror or placeholder first label, the query and
/// the tile part ("arcgisonline.com/arcgis/rest/services/world_imagery/
/// mapserver/tile"), lower case.
pub fn imagery_id(url: &str, bing: bool) -> String {
    let u = url.to_ascii_lowercase();
    if bing || u.contains("virtualearth.net") || u.contains("tiles.bing") {
        return "bing".into();
    }
    let u = u.split_once("://").map(|x| x.1).unwrap_or(&u);
    let u = u.split('?').next().unwrap_or(u);
    let path_start = u.find('/').unwrap_or(u.len());
    let (host, path) = u.split_at(path_start);
    let mut labels: Vec<&str> = host.split('.').collect();
    while labels.len() > 2 {
        let first = labels[0];
        if first.starts_with('{') || first.len() == 1 || first.chars().all(|c| c.is_ascii_digit()) || matches!(first, "www" | "server") {
            labels.remove(0);
        } else {
            break;
        }
    }
    let path = path.split('{').next().unwrap_or("").trim_end_matches('/');
    format!("{}{path}", labels.join("."))
}

/// Whether an offset is for this imagery (its id, either way a prefix of
/// the other).
pub fn same_imagery(offset: &Offset, id: &str) -> bool {
    let a = offset.imagery.to_ascii_lowercase();
    !a.is_empty() && (a == id || id.starts_with(&a) || a.starts_with(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_and_imagery_names() {
        let json = r#"[{"type":"meta"},{"type":"calibration","id":"1","lat":"1","lon":"1"},
          {"type":"offset","id":"22843","lat":"19.3942079","lon":"-99.1468797","author":"m","description":"Heliport","date":"2020-03-24",
           "deprecated":{"author":"m","reason":"Bad name","date":"2020-11-02"},"min-zoom":"0","max-zoom":"30","imagery":"bing","imlat":"19.394197","imlon":"-99.1468969"}]"#;
        let v = parse(json).unwrap();
        assert_eq!(v.len(), 1, "calibrations left out");
        let o = &v[0];
        assert_eq!(o.deprecated.as_deref(), Some("Bad name"));
        let (e, n) = o.meters();
        assert!((e - 1.8).abs() < 0.1 && (n - 1.2).abs() < 0.1, "{e} {n}");
        assert_eq!(imagery_id("https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{zoom}/{y}/{x}", false), "arcgisonline.com/arcgis/rest/services/world_imagery/mapserver/tile");
        assert_eq!(imagery_id("https://{switch:a,b,c,d}.tiles.mapbox.com/v4/mapbox.satellite/{zoom}/{x}/{y}.jpg?access_token=x", false), "tiles.mapbox.com/v4/mapbox.satellite");
        assert_eq!(imagery_id("https://ecn.t0.tiles.virtualearth.net/tiles/a{quadkey}.jpeg", false), "bing");
        let esri = Offset { imagery: "arcgisonline.com/arcgis/rest/services/World_Imagery/MapServer/tile".into(), ..o.clone() };
        assert!(same_imagery(&esri, &imagery_id("https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{zoom}/{y}/{x}", false)));
        assert!(!same_imagery(&esri, "bing"));
        assert!(parse(r#"{"error":"Parameter \"radius\" should be an integer number"}"#).unwrap_err().contains("radius"));
    }

    #[test]
    #[ignore]
    fn live_offsets_near_mexico_city() {
        let v = near(19.4326, -99.1332, 20).unwrap();
        assert!(v.iter().any(|o| o.imagery == "bing"), "{v:?}");
    }
}
