#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LatLon {
    pub lat: i32,
    pub lon: i32,
}

pub const E7: f64 = 1e7;

impl LatLon {
    pub fn checked(lat: f64, lon: f64) -> Option<Self> {
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then(|| Self::from_degrees(lat, lon))
    }

    pub fn from_degrees(lat: f64, lon: f64) -> Self {
        Self {
            lat: (lat * E7).round() as i32,
            lon: (lon * E7).round() as i32,
        }
    }
    pub fn lat(self) -> f64 {
        self.lat as f64 / E7
    }
    pub fn lon(self) -> f64 {
        self.lon as f64 / E7
    }
    pub fn project(self) -> EastNorth {
        project(self.lat(), self.lon())
    }
    pub fn from_en(en: EastNorth) -> Self {
        let (lat, lon) = unproject(en);
        Self::from_degrees(lat, lon)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BBox {
    pub min: LatLon,
    pub max: LatLon,
}

impl BBox {
    pub const EMPTY: BBox = BBox {
        min: LatLon { lat: i32::MAX, lon: i32::MAX },
        max: LatLon { lat: i32::MIN, lon: i32::MIN },
    };

    pub fn is_empty(&self) -> bool {
        self.min.lat > self.max.lat || self.min.lon > self.max.lon
    }

    pub fn point(p: LatLon) -> Self {
        BBox { min: p, max: p }
    }

    pub fn from_degrees(min_lat: f64, min_lon: f64, max_lat: f64, max_lon: f64) -> Self {
        BBox {
            min: LatLon::from_degrees(min_lat, min_lon),
            max: LatLon::from_degrees(max_lat, max_lon),
        }
    }

    pub fn swne(&self) -> [f64; 4] {
        [self.min.lat(), self.min.lon(), self.max.lat(), self.max.lon()]
    }

    pub fn overpass(&self) -> String {
        format!("{:.7},{:.7},{:.7},{:.7}", self.min.lat(), self.min.lon(), self.max.lat(), self.max.lon())
    }

    pub fn extend(&mut self, p: LatLon) {
        self.min.lat = self.min.lat.min(p.lat);
        self.min.lon = self.min.lon.min(p.lon);
        self.max.lat = self.max.lat.max(p.lat);
        self.max.lon = self.max.lon.max(p.lon);
    }

    pub fn around(points: impl IntoIterator<Item = LatLon>) -> Self {
        let mut b = BBox::EMPTY;
        points.into_iter().for_each(|p| b.extend(p));
        b
    }

    pub fn center(&self) -> LatLon {
        LatLon::from_degrees((self.min.lat() + self.max.lat()) / 2.0, (self.min.lon() + self.max.lon()) / 2.0)
    }

    pub fn union(&mut self, o: &BBox) {
        if !o.is_empty() {
            self.extend(o.min);
            self.extend(o.max);
        }
    }

    pub fn intersects(&self, o: &BBox) -> bool {
        !self.is_empty()
            && !o.is_empty()
            && self.min.lat <= o.max.lat
            && o.min.lat <= self.max.lat
            && self.min.lon <= o.max.lon
            && o.min.lon <= self.max.lon
    }

    pub fn contains(&self, p: LatLon) -> bool {
        p.lat >= self.min.lat && p.lat <= self.max.lat && p.lon >= self.min.lon && p.lon <= self.max.lon
    }
}

pub fn ring_contains(ring: &[LatLon], p: LatLon) -> bool {
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a.lat > p.lat) != (b.lat > p.lat) {
            let x = a.lon as f64 + (p.lat as f64 - a.lat as f64) * (b.lon as f64 - a.lon as f64) / (b.lat as f64 - a.lat as f64);
            if (p.lon as f64) < x {
                inside = !inside;
            }
        }
    }
    inside
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EastNorth {
    pub x: f64,
    pub y: f64,
}

impl EastNorth {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn xy(self) -> [f64; 2] {
        [self.x, self.y]
    }
}

pub fn mean(pts: impl IntoIterator<Item = LatLon>) -> Option<LatLon> {
    let (n, lat, lon) = pts.into_iter().fold((0usize, 0.0, 0.0), |(n, a, b), q| (n + 1, a + q.lat(), b + q.lon()));
    (n > 0).then(|| LatLon::from_degrees(lat / n as f64, lon / n as f64))
}

pub const EARTH_RADIUS: f64 = 6_378_137.0;
const MAX_LAT: f64 = 85.051_128_779_806_59;

pub fn project(lat: f64, lon: f64) -> EastNorth {
    let lat = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    EastNorth {
        x: EARTH_RADIUS * lon.to_radians(),
        y: EARTH_RADIUS * (std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln(),
    }
}

pub const WORLD: f64 = 2.0 * std::f64::consts::PI * EARTH_RADIUS;

pub fn zoom_at(metres_per_pixel: f64) -> f64 {
    (WORLD / 256.0 / metres_per_pixel.max(1e-9)).log2()
}

pub fn tile_xy(e: EastNorth, z: u8) -> [f64; 2] {
    let n = f64::from(1u32 << z);
    [(e.x + WORLD / 2.0) / WORLD * n, (WORLD / 2.0 - e.y) / WORLD * n]
}

pub fn tile_en(x: f64, y: f64, z: u8) -> EastNorth {
    let m = WORLD / f64::from(1u32 << z);
    EastNorth::new(x * m - WORLD / 2.0, WORLD / 2.0 - y * m)
}

pub fn tile_of(p: LatLon, z: u8) -> (u32, u32) {
    let n = f64::from(1u32 << z);
    let [x, y] = tile_xy(p.project(), z).map(|v| v.floor().clamp(0.0, n - 1.0));
    (x as u32, y as u32)
}

pub fn tile_point(x: f64, y: f64, z: u8) -> LatLon {
    LatLon::from_en(tile_en(x, y, z))
}

pub fn tile_bbox(z: u8, x: u32, y: u32) -> BBox {
    let (nw, se) = (tile_point(f64::from(x), f64::from(y), z), tile_point(f64::from(x + 1), f64::from(y + 1), z));
    BBox::from_degrees(se.lat(), nw.lon(), nw.lat(), se.lon())
}

pub fn unproject(en: EastNorth) -> (f64, f64) {
    let lon = (en.x / EARTH_RADIUS).to_degrees();
    let lat = (2.0 * (en.y / EARTH_RADIUS).exp().atan() - std::f64::consts::FRAC_PI_2).to_degrees();
    (lat, lon)
}

pub fn ground_scale(lat_deg: f64) -> f64 {
    lat_deg.to_radians().cos()
}

#[cfg(test)]
mod tests {
    #[test]
    fn web_map_tiles() {
        let sol = LatLon::from_degrees(40.4168, -3.7038);
        let (x, y) = tile_of(sol, 16);
        assert_eq!((x, y), (32093, 24711));
        let b = tile_bbox(16, x, y);
        assert!(b.contains(sol));
        let nw = tile_point(f64::from(x), f64::from(y), 16);
        assert!((nw.lat() - b.max.lat()).abs() < 1e-7 && (nw.lon() - b.min.lon()).abs() < 1e-7);
        let [fx, fy] = tile_xy(tile_en(3.5, 2.25, 4), 4);
        assert!((fx - 3.5).abs() < 1e-9 && (fy - 2.25).abs() < 1e-9);
        assert_eq!((tile_en(0.0, 0.0, 0).x, tile_en(1.0, 1.0, 0).y), (-WORLD / 2.0, -WORLD / 2.0), "the world's north-west and south-east");
        assert!((zoom_at(WORLD / 256.0) - 0.0).abs() < 1e-12 && (zoom_at(WORLD / 256.0 / 1024.0) - 10.0).abs() < 1e-9);
    }

    use super::*;

    #[test]
    fn projection_roundtrip() {
        let en = project(53.5, 13.25);
        let (lat, lon) = unproject(en);
        assert!((lat - 53.5).abs() < 1e-9);
        assert!((lon - 13.25).abs() < 1e-9);
        let p = LatLon::from_degrees(40.4168, -3.7038);
        assert_eq!(LatLon::from_en(p.project()), p);
    }

    #[test]
    fn ring_contains_with_edges_across_the_world() {
        let ring = [
            LatLon::from_degrees(-1.0, -179.0),
            LatLon::from_degrees(-1.0, 179.0),
            LatLon::from_degrees(1.0, 179.0),
            LatLon::from_degrees(1.0, -179.0),
        ];
        assert!(ring_contains(&ring, LatLon::from_degrees(0.0, 0.0)));
        assert!(!ring_contains(&ring, LatLon::from_degrees(2.0, 0.0)));
        let tri = [LatLon::from_degrees(-80.0, -179.0), LatLon::from_degrees(80.0, 179.0), LatLon::from_degrees(80.0, -179.0)];
        assert!(ring_contains(&tri, LatLon::from_degrees(40.0, -100.0)));
        assert!(!ring_contains(&tri, LatLon::from_degrees(-40.0, 100.0)));
    }

    #[test]
    fn bbox_ops() {
        let mut b = BBox::EMPTY;
        assert!(b.is_empty());
        b.extend(LatLon { lat: 1, lon: 2 });
        b.extend(LatLon { lat: 5, lon: -3 });
        assert!(b.contains(LatLon { lat: 3, lon: 0 }));
        assert!(b.intersects(&BBox::point(LatLon { lat: 5, lon: 2 })));
        assert!(!b.intersects(&BBox::point(LatLon { lat: 6, lon: 2 })));
    }
}
