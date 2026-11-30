//! Just enough map projection support for reference layers and imagery:
//! the projected coordinate systems found in most shapefiles (given by
//! their `.prj`, ESRI WKT) and WMS servers (by EPSG code), both ways:
//! projected meters ↔ WGS84 degrees.
//!
//! Supported: geographic (lat/lon), Web Mercator, Transverse Mercator
//! (all UTM zones and many national grids) and Lambert Conformal Conic
//! 2SP/1SP (e.g. INEGI's Mexico LCC). Datums are treated as WGS84, which
//! is right within ~1 m for WGS84/NAD83/ITRF/SIRGAS; others are refused.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

#[derive(Clone, Debug, PartialEq)]
pub enum Crs {
    Geographic,
    WebMercator,
    TransverseMercator(Params),
    LambertConic(Params),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Params {
    pub a: f64,
    pub inv_f: f64,
    pub lat0: f64,
    pub lon0: f64,
    pub k0: f64,
    pub fe: f64,
    pub fn_: f64,
    pub sp1: f64,
    pub sp2: f64,
    /// Meters per unit of the projected coordinates.
    pub unit: f64,
}

/// `NAME["text",num,num...]` entries anywhere in a WKT string.
fn entries<'a>(wkt: &'a str, name: &str) -> Vec<(String, Vec<f64>)> {
    let mut out = Vec::new();
    let upper = wkt.to_ascii_uppercase();
    let pat = format!("{}[", name.to_ascii_uppercase());
    let mut from = 0;
    while let Some(i) = upper[from..].find(&pat) {
        let start = from + i + pat.len();
        let Some(end) = wkt[start..].find(']') else { break };
        let body = &wkt[start..start + end];
        let mut parts = body.split(',');
        let label = parts.next().unwrap_or("").trim().trim_matches('"').to_string();
        let nums = parts.filter_map(|p| p.trim().parse::<f64>().ok()).collect();
        out.push((label, nums));
        from = start + end;
    }
    out
}

fn param(wkt: &str, names: &[&str]) -> Option<f64> {
    entries(wkt, "PARAMETER").into_iter().find_map(|(n, v)| {
        let n = n.to_ascii_lowercase();
        names.iter().any(|x| n == *x).then(|| v.first().copied()).flatten()
    })
}

/// Parse an ESRI/OGC WKT coordinate system.
pub fn parse_wkt(wkt: &str) -> Result<Crs, String> {
    let up = wkt.to_ascii_uppercase();
    if up.contains("1927") || up.contains("ED50") || up.contains("_1950") {
        return Err("this layer uses an older datum (e.g. NAD27/ED50) that needs a datum shift; reproject it to WGS84 (EPSG:4326) first".into());
    }
    if !up.trim_start().starts_with("PROJCS") && !up.trim_start().starts_with("PROJCRS") {
        return Ok(Crs::Geographic);
    }
    let projection = entries(wkt, "PROJECTION").first().map(|(n, _)| n.to_ascii_lowercase()).unwrap_or_default();
    let spheroid = entries(wkt, "SPHEROID").into_iter().next().or_else(|| entries(wkt, "ELLIPSOID").into_iter().next());
    let (a, inv_f) = spheroid.map(|(_, v)| (v.first().copied().unwrap_or(6_378_137.0), v.get(1).copied().unwrap_or(298.257_223_563))).unwrap_or((6_378_137.0, 298.257_223_563));
    // The projected unit is the last UNIT in a PROJCS.
    let unit = entries(wkt, "UNIT").last().and_then(|(_, v)| v.first().copied()).unwrap_or(1.0);
    let p = Params {
        a,
        inv_f,
        lat0: param(wkt, &["latitude_of_origin", "latitude_of_center"]).unwrap_or(0.0),
        lon0: param(wkt, &["central_meridian", "longitude_of_center", "longitude_of_origin"]).unwrap_or(0.0),
        k0: param(wkt, &["scale_factor"]).unwrap_or(1.0),
        fe: param(wkt, &["false_easting"]).unwrap_or(0.0),
        fn_: param(wkt, &["false_northing"]).unwrap_or(0.0),
        sp1: param(wkt, &["standard_parallel_1"]).unwrap_or(f64::NAN),
        sp2: param(wkt, &["standard_parallel_2"]).unwrap_or(f64::NAN),
        unit,
    };
    if projection.contains("mercator_auxiliary_sphere") || up.contains("PSEUDO") && up.contains("MERCATOR") || up.contains("WEB_MERCATOR") {
        Ok(Crs::WebMercator)
    } else if projection.contains("transverse_mercator") {
        Ok(Crs::TransverseMercator(p))
    } else if projection.contains("lambert_conformal_conic") {
        Ok(Crs::LambertConic(p))
    } else {
        Err(format!("unsupported projection \"{projection}\"; reproject the layer to WGS84 (EPSG:4326)"))
    }
}

/// GRS 1980 (ETRS89, NAD83, ITRF, SIRGAS, GDA…): as WGS84 within a meter.
const GRS80: (f64, f64) = (6_378_137.0, 298.257_222_101);
const WGS84: (f64, f64) = (6_378_137.0, 298.257_223_563);

fn tm(e: (f64, f64), lon0: f64, k0: f64, fe: f64, fn_: f64) -> Crs {
    Crs::TransverseMercator(Params { a: e.0, inv_f: e.1, lat0: 0.0, lon0, k0, fe, fn_, sp1: f64::NAN, sp2: f64::NAN, unit: 1.0 })
}

/// UTM zone `z` (north, or south with its 10 000 km false northing).
fn utm(e: (f64, f64), z: u32, south: bool) -> Crs {
    tm(e, z as f64 * 6.0 - 183.0, 0.9996, 500_000.0, if south { 10_000_000.0 } else { 0.0 })
}

fn lcc(e: (f64, f64), lat0: f64, lon0: f64, sp1: f64, sp2: f64, fe: f64, fn_: f64) -> Crs {
    Crs::LambertConic(Params { a: e.0, inv_f: e.1, lat0, lon0, k0: 1.0, fe, fn_, sp1, sp2, unit: 1.0 })
}

/// A coordinate system by its EPSG code ("EPSG:25830", "CRS:84", or the
/// number), for the ones WMS servers commonly offer: geographic, Web
/// Mercator, UTM (WGS84, ETRS89, NAD83, Mexico ITRF2008, GDA), and some
/// national grids. None when not supported (or on an old datum).
pub fn from_epsg(code: &str) -> Option<Crs> {
    let c = code.trim().to_ascii_uppercase();
    if c == "CRS:84" || c == "OGC:CRS84" {
        return Some(Crs::Geographic);
    }
    let n: u32 = c.strip_prefix("EPSG:").unwrap_or(&c).parse().ok()?;
    Some(match n {
        // Geographic: WGS84, ETRS89, NAD83, SIRGAS 2000, Mexico ITRF2008,
        // GDA94, GDA2020, NZGD2000, RGF93, SWEREF99.
        4326 | 4258 | 4269 | 4674 | 6365 | 4283 | 7844 | 4167 | 4171 | 4619 => Crs::Geographic,
        3857 | 900913 | 3785 | 102100 | 102113 => Crs::WebMercator,
        32601..=32660 => utm(WGS84, n - 32600, false),
        32701..=32760 => utm(WGS84, n - 32700, true),
        25828..=25838 => utm(GRS80, n - 25800, false),
        26901..=26923 => utm(GRS80, n - 26900, false),
        // Mexico ITRF2008 / UTM zones 11N–16N, and its LCC (INEGI).
        6366..=6371 => utm(GRS80, n - 6355, false),
        6372 => lcc(GRS80, 12.0, -102.0, 17.5, 29.5, 2_500_000.0, 0.0),
        // GDA94 / MGA zones 48–58, GDA2020 / MGA zones 46–59.
        28348..=28358 => utm(GRS80, n - 28300, true),
        7846..=7859 => utm(GRS80, n - 7800, true),
        // RGF93 / Lambert-93 (France), SWEREF99 TM, NZTM2000.
        2154 => lcc(GRS80, 46.5, 3.0, 49.0, 44.0, 700_000.0, 6_600_000.0),
        3006 => tm(GRS80, 15.0, 0.9996, 500_000.0, 0.0),
        2193 => tm(GRS80, 173.0, 0.9996, 1_600_000.0, 10_000_000.0),
        _ => return None,
    })
}

impl Crs {
    /// (lat, lon) degrees → projected (x, y) in layer units.
    pub fn from_latlon(&self, lat: f64, lon: f64) -> (f64, f64) {
        match self {
            Crs::Geographic => (lon, lat),
            Crs::WebMercator => {
                let e = mapache_core::geo::project(lat, lon);
                (e.x, e.y)
            }
            Crs::TransverseMercator(p) => {
                let (x, y) = tm_forward(p, lat, lon);
                (x / p.unit, y / p.unit)
            }
            Crs::LambertConic(p) => {
                let (x, y) = lcc_forward(p, lat, lon);
                (x / p.unit, y / p.unit)
            }
        }
    }

    /// Projected (x, y) in layer units → (lat, lon) degrees.
    pub fn to_latlon(&self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Crs::Geographic => (y, x),
            Crs::WebMercator => mapache_core::geo::unproject(mapache_core::EastNorth::new(x, y)),
            Crs::TransverseMercator(p) => tm_inverse(p, x * p.unit, y * p.unit),
            Crs::LambertConic(p) => lcc_inverse(p, x * p.unit, y * p.unit),
        }
    }
}

fn eccentricity_sq(p: &Params) -> f64 {
    let f = 1.0 / p.inv_f;
    2.0 * f - f * f
}

/// Meridian arc length (Snyder 3-21).
fn meridian(a: f64, e2: f64, phi: f64) -> f64 {
    let (e4, e6) = (e2 * e2, e2 * e2 * e2);
    a * ((1.0 - e2 / 4.0 - 3.0 * e4 / 64.0 - 5.0 * e6 / 256.0) * phi
        - (3.0 * e2 / 8.0 + 3.0 * e4 / 32.0 + 45.0 * e6 / 1024.0) * (2.0 * phi).sin()
        + (15.0 * e4 / 256.0 + 45.0 * e6 / 1024.0) * (4.0 * phi).sin()
        - (35.0 * e6 / 3072.0) * (6.0 * phi).sin())
}

/// Transverse Mercator inverse (Snyder 8-18 .. 8-25).
fn tm_inverse(p: &Params, x: f64, y: f64) -> (f64, f64) {
    let (a, k0) = (p.a, p.k0);
    let e2 = eccentricity_sq(p);
    let ep2 = e2 / (1.0 - e2);
    let m = meridian(a, e2, p.lat0.to_radians()) + (y - p.fn_) / k0;
    let mu = m / (a * (1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * e2 * e2 * e2 / 256.0));
    let e1 = (1.0 - (1.0 - e2).sqrt()) / (1.0 + (1.0 - e2).sqrt());
    let phi1 = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1 * e1 / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin()
        + (1097.0 * e1.powi(4) / 512.0) * (8.0 * mu).sin();
    let (s, c, t) = (phi1.sin(), phi1.cos(), phi1.tan());
    let c1 = ep2 * c * c;
    let t1 = t * t;
    let n1 = a / (1.0 - e2 * s * s).sqrt();
    let r1 = a * (1.0 - e2) / (1.0 - e2 * s * s).powf(1.5);
    let d = (x - p.fe) / (n1 * k0);
    let lat = phi1
        - (n1 * t / r1)
            * (d * d / 2.0 - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * ep2) * d.powi(4) / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * ep2 - 3.0 * c1 * c1) * d.powi(6) / 720.0);
    let lon = p.lon0.to_radians()
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1 + 8.0 * ep2 + 24.0 * t1 * t1) * d.powi(5) / 120.0)
            / c;
    (lat.to_degrees(), lon.to_degrees())
}

/// Transverse Mercator forward (Snyder 8-5 .. 8-10).
fn tm_forward(p: &Params, lat: f64, lon: f64) -> (f64, f64) {
    let (a, k0) = (p.a, p.k0);
    let e2 = eccentricity_sq(p);
    let ep2 = e2 / (1.0 - e2);
    let phi = lat.to_radians();
    let (s, c) = phi.sin_cos();
    let n = a / (1.0 - e2 * s * s).sqrt();
    let t = phi.tan().powi(2);
    let cc = ep2 * c * c;
    let aa = (lon - p.lon0).to_radians() * c;
    let m = meridian(a, e2, phi) - meridian(a, e2, p.lat0.to_radians());
    let x = k0 * n * (aa + (1.0 - t + cc) * aa.powi(3) / 6.0 + (5.0 - 18.0 * t + t * t + 72.0 * cc - 58.0 * ep2) * aa.powi(5) / 120.0) + p.fe;
    let y = k0 * (m + n * phi.tan() * (aa * aa / 2.0 + (5.0 - t + 9.0 * cc + 4.0 * cc * cc) * aa.powi(4) / 24.0 + (61.0 - 58.0 * t + t * t + 600.0 * cc - 330.0 * ep2) * aa.powi(6) / 720.0)) + p.fn_;
    (x, y)
}

/// The constants of a Lambert Conformal Conic: n, F, ρ0, k0 and t(φ).
fn lcc_setup(p: &Params) -> (f64, f64, f64, f64, impl Fn(f64) -> f64) {
    let e2 = eccentricity_sq(p);
    let e = e2.sqrt();
    let m = move |phi: f64| phi.cos() / (1.0 - e2 * phi.sin().powi(2)).sqrt();
    let t = move |phi: f64| (FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - e * phi.sin()) / (1.0 + e * phi.sin())).powf(e / 2.0);
    let phi0 = p.lat0.to_radians();
    let (phi1, phi2) = if p.sp1.is_nan() { (phi0, phi0) } else { (p.sp1.to_radians(), p.sp2.to_radians()) };
    let n = if (phi1 - phi2).abs() < 1e-10 { phi1.sin() } else { (m(phi1).ln() - m(phi2).ln()) / (t(phi1).ln() - t(phi2).ln()) };
    let k0 = if p.sp1.is_nan() { p.k0 } else { 1.0 };
    let f = m(phi1) / (n * t(phi1).powf(n));
    let rho0 = p.a * k0 * f * t(phi0).powf(n);
    (n, f, rho0, k0, t)
}

/// Lambert Conformal Conic forward (Snyder 15-1 .. 15-4).
fn lcc_forward(p: &Params, lat: f64, lon: f64) -> (f64, f64) {
    let (n, f, rho0, k0, t) = lcc_setup(p);
    let rho = p.a * k0 * f * t(lat.to_radians()).powf(n);
    let theta = n * (lon - p.lon0).to_radians();
    (rho * theta.sin() + p.fe, rho0 - rho * theta.cos() + p.fn_)
}

/// Lambert Conformal Conic inverse (Snyder 15-*), 2SP, or 1SP when the
/// standard parallels are missing.
fn lcc_inverse(p: &Params, x: f64, y: f64) -> (f64, f64) {
    let e2 = eccentricity_sq(p);
    let e = e2.sqrt();
    let m = |phi: f64| phi.cos() / (1.0 - e2 * phi.sin().powi(2)).sqrt();
    let t = |phi: f64| (FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - e * phi.sin()) / (1.0 + e * phi.sin())).powf(e / 2.0);
    let phi0 = p.lat0.to_radians();
    let (phi1, phi2) = if p.sp1.is_nan() { (phi0, phi0) } else { (p.sp1.to_radians(), p.sp2.to_radians()) };
    let n = if (phi1 - phi2).abs() < 1e-10 { phi1.sin() } else { (m(phi1).ln() - m(phi2).ln()) / (t(phi1).ln() - t(phi2).ln()) };
    let k0 = if p.sp1.is_nan() { p.k0 } else { 1.0 };
    let f = m(phi1) / (n * t(phi1).powf(n));
    let rho0 = p.a * k0 * f * t(phi0).powf(n);
    let dx = x - p.fe;
    let dy = rho0 - (y - p.fn_);
    let rho = n.signum() * (dx * dx + dy * dy).sqrt();
    let theta = (n.signum() * dx).atan2(n.signum() * dy);
    let tt = (rho / (p.a * k0 * f)).powf(1.0 / n);
    let mut phi = FRAC_PI_2 - 2.0 * tt.atan();
    for _ in 0..8 {
        let es = e * phi.sin();
        phi = FRAC_PI_2 - 2.0 * (tt * ((1.0 - es) / (1.0 + es)).powf(e / 2.0)).atan();
    }
    let lon = theta / n + p.lon0.to_radians();
    (phi.to_degrees(), lon.to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UTM14N: &str = r#"PROJCS["WGS_1984_UTM_Zone_14N",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-99.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#;

    // INEGI's "Mexico ITRF2008 / LCC" (EPSG:6372).
    const MX_LCC: &str = r#"PROJCS["MEXICO_ITRF_2008_LCC",GEOGCS["GCS_ITRF_2008",DATUM["D_ITRF_2008",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["False_Easting",2500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-102.0],PARAMETER["Standard_Parallel_1",17.5],PARAMETER["Standard_Parallel_2",29.5],PARAMETER["Latitude_Of_Origin",12.0],UNIT["Meter",1.0]]"#;

    #[test]
    fn utm_inverse_matches_reference() {
        // Reference from PROJ: `cs2cs EPSG:4326 EPSG:32614` of 19.4326, -99.1332.
        let crs = parse_wkt(UTM14N).unwrap();
        let (lat, lon) = crs.to_latlon(486_017.3309, 2_148_700.2198);
        assert!((lat - 19.4326).abs() < 1e-7 && (lon + 99.1332).abs() < 1e-7, "{lat} {lon}");
    }

    #[test]
    fn lcc_inverse_matches_reference() {
        // At the projection origin the inverse must give (lat0, lon0).
        let crs = parse_wkt(MX_LCC).unwrap();
        let (lat, lon) = crs.to_latlon(2_500_000.0, 0.0);
        assert!((lat - 12.0).abs() < 1e-7 && (lon + 102.0).abs() < 1e-7, "{lat} {lon}");
        // Reference from PROJ: `cs2cs EPSG:4326 EPSG:6372` of 19.4326, -99.1332.
        let (lat, lon) = crs.to_latlon(2_800_163.3258, 829_057.5194);
        assert!((lat - 19.4326).abs() < 1e-7 && (lon + 99.1332).abs() < 1e-7, "{lat} {lon}");
    }

    #[test]
    fn forward_matches_reference_and_inverse() {
        // The same references from PROJ, the other way.
        let (x, y) = parse_wkt(UTM14N).unwrap().from_latlon(19.4326, -99.1332);
        assert!((x - 486_017.3309).abs() < 0.01 && (y - 2_148_700.2198).abs() < 0.01, "{x} {y}");
        let (x, y) = from_epsg("EPSG:6372").unwrap().from_latlon(19.4326, -99.1332);
        assert!((x - 2_800_163.3258).abs() < 0.01 && (y - 829_057.5194).abs() < 0.01, "{x} {y}");
        // Round trips through every kind.
        for code in ["EPSG:4326", "EPSG:3857", "EPSG:25830", "EPSG:32719", "EPSG:2154", "EPSG:6369", "EPSG:2193", "EPSG:7856"] {
            let crs = from_epsg(code).unwrap();
            let (lat, lon) = match code {
                "EPSG:25830" => (40.4168, -3.7038),
                "EPSG:32719" => (-33.4489, -70.6693),
                "EPSG:2154" => (48.8566, 2.3522),
                "EPSG:2193" => (-41.2865, 174.7762),
                "EPSG:7856" => (-33.8688, 151.2093),
                _ => (19.4326, -99.1332),
            };
            let (x, y) = crs.from_latlon(lat, lon);
            let (la, lo) = crs.to_latlon(x, y);
            assert!((la - lat).abs() < 1e-7 && (lo - lon).abs() < 1e-7, "{code}: {la} {lo}");
        }
        // Paris in Lambert-93, near its published value.
        let (x, y) = from_epsg("2154").unwrap().from_latlon(48.8566, 2.3522);
        assert!((x - 652_000.0).abs() < 2_000.0 && (y - 6_862_000.0).abs() < 2_000.0, "{x} {y}");
        assert!(from_epsg("EPSG:27700").is_none(), "old datum, not offered");
        assert_eq!(from_epsg("CRS:84"), Some(Crs::Geographic));
    }

    #[test]
    fn rejects_old_datums_and_unknown_projections() {
        assert!(parse_wkt(r#"PROJCS["NAD_1927_UTM_Zone_14N",GEOGCS["GCS_North_American_1927"]]"#).is_err());
        assert!(parse_wkt(r#"PROJCS["x",PROJECTION["Albers"]]"#).is_err());
        assert_eq!(parse_wkt(r#"GEOGCS["GCS_WGS_1984"]"#).unwrap(), Crs::Geographic);
    }
}
