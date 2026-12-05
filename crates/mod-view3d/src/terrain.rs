//! Elevation for the 3D view (ADR 0017 and 0018): its
//! sources, read and sampled, and the view's meshes laid on it. The app
//! downloads it in the background (`mapache-app`'s `terrain.rs`);
//! `view3d.export` here, blocking. Both keep it in the disk cache:
//!
//! - AWS Terrain Tiles in the Terrarium format (Web Mercator PNG tiles
//!   whose colours say metres: `(r·256 + g + b/256) − 32768`), worldwide.
//!   At zoom 13 a pixel is about 15 m at mid latitudes; the data
//!   underneath is mostly ~30 m (SRTM) and a surface model in places: in
//!   towns it partly includes buildings.
//! - Spain's IGN MDT (`Source::Ign`): a bare-earth model at 5 m (LiDAR),
//!   from the IGN's WCS as ASCII grids in cells of 0.01°. It answers 0
//!   where it has nothing (the sea, other countries): there the Terrain
//!   Tiles are used.
//!
//! The view's meshes are laid on it (`apply`): what lies flat is cut into
//! small triangles that follow the ground; a rigid object (a building, a
//! tree, a pin) sits whole on the lowest ground under its foot; anything
//! else (roads on bridges, walls) follows it vertex by vertex.

use std::path::PathBuf;
use std::sync::Arc;

use mapache_core::plane::signed_area;
use mapache_core::space;
use mapache_core::{LatLon, NodeIdx, Prim};
use mapache_editor::module::{Area3d, Face3d, Mesh3d, Tri3d};
use rustc_hash::FxHashMap;

pub const URL: &str = "https://elevation-tiles-prod.s3.amazonaws.com/terrarium";
/// The zoom asked for (the dataset goes to 15; its sources are coarser).
const ZOOM: u8 = 13;
const SIZE: usize = 256;

/// The IGN's elevation service (WCS 2.0.1) and its 5 m coverage (ETRS89
/// latitude and longitude).
pub const IGN: &str = "https://servicios.idee.es/wcs-inspire/mdt";
const IGN_COVERAGE: &str = "Elevacion4258_5";
/// The cells asked of it, in degrees.
const CELL: f64 = 0.01;
/// Where elevation comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Source {
    /// AWS Terrain Tiles, worldwide.
    #[default]
    Tiles,
    /// Spain's IGN MDT (5 m, bare earth), Terrain Tiles elsewhere.
    Ign,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Tiles => "tiles",
            Source::Ign => "ign",
        }
    }
    pub fn parse(s: &str) -> Option<Source> {
        Some(match s {
            "tiles" => Source::Tiles,
            "ign" => Source::Ign,
            _ => return None,
        })
    }
}

/// A cell of the IGN's grid: its south-west corner in hundredths of a
/// degree (latitude, longitude).
pub type Cell = (i32, i32);

pub fn cell_of(p: LatLon) -> Cell {
    ((p.lat() / CELL).floor() as i32, (p.lon() / CELL).floor() as i32)
}

pub fn cells_of(b: &mapache_core::BBox) -> Vec<Cell> {
    let (a, z) = (cell_of(b.min), cell_of(b.max));
    (a.0..=z.0).flat_map(|i| (a.1..=z.1).map(move |j| (i, j))).collect()
}

/// An ASCII grid's heights: its south-west corner, its spacing (degrees),
/// rows from the north.
pub struct Grid {
    west: f64,
    south: f64,
    dx: f64,
    dy: f64,
    cols: usize,
    rows: usize,
    z: Vec<f32>,
}

impl Grid {
    /// Between the four nearest points; None outside, or where the
    /// service had nothing (0).
    fn at(&self, p: LatLon) -> Option<f32> {
        let x = (p.lon() - self.west) / self.dx - 0.5;
        let y = (self.south + self.rows as f64 * self.dy - p.lat()) / self.dy - 0.5;
        let (cx, cy) = (x.clamp(0.0, (self.cols - 1) as f64), y.clamp(0.0, (self.rows - 1) as f64));
        if x < -1.0 || y < -1.0 || x > self.cols as f64 || y > self.rows as f64 {
            return None;
        }
        let (x0, y0) = ((cx.floor() as usize).min(self.cols.saturating_sub(2)), (cy.floor() as usize).min(self.rows.saturating_sub(2)));
        let (fx, fy) = ((cx - x0 as f64).clamp(0.0, 1.0) as f32, (cy - y0 as f64).clamp(0.0, 1.0) as f32);
        let v = |c: usize, r: usize| self.z.get(r.min(self.rows - 1) * self.cols + c.min(self.cols - 1)).copied().filter(|v| *v != 0.0);
        let (a, b, c, d) = (v(x0, y0)?, v(x0 + 1, y0)?, v(x0, y0 + 1)?, v(x0 + 1, y0 + 1)?);
        Some(bilinear([a, b, c, d], fx, fy))
    }
}

/// Bilinear between four corners (top-left, top-right, bottom-left,
/// bottom-right) at `fx`, `fy` (0…1).
fn bilinear([a, b, c, d]: [f32; 4], fx: f32, fy: f32) -> f32 {
    (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
}

/// An ESRI ASCII grid (as the IGN's service answers, perhaps inside a
/// multipart answer): its header (`ncols`, `nrows`, `xllcorner` and
/// `yllcorner`, or `xllcenter` and `yllcenter`, `cellsize` or `dx`/`dy`,
/// maybe `nodata_value`), then its rows from the north. Kept by its
/// south-west corner (a centre given: half a cell from it).
fn parse_asc(text: &str) -> Result<Grid, String> {
    let start = text.find("ncols").ok_or("elevation (IGN): not an ASCII grid")?;
    let mut words = text[start..].split_whitespace().peekable();
    let (mut cols, mut rows, mut west, mut south, mut dx, mut dy, mut nodata) = (0usize, 0usize, None, None, None, None, None);
    while let Some(&w) = words.peek() {
        if w.parse::<f64>().is_ok() {
            break;
        }
        let key = words.next().unwrap_or_default().to_ascii_lowercase();
        let v: f64 = words.next().and_then(|v| v.parse().ok()).ok_or_else(|| format!("elevation (IGN): no value for {key}"))?;
        match key.as_str() {
            "ncols" => cols = v as usize,
            "nrows" => rows = v as usize,
            "xllcorner" => west = Some((v, false)),
            "yllcorner" => south = Some((v, false)),
            "xllcenter" => west = Some((v, true)),
            "yllcenter" => south = Some((v, true)),
            "cellsize" => (dx, dy) = (Some(v), Some(v)),
            "dx" => dx = Some(v),
            "dy" => dy = Some(v),
            "nodata_value" => nodata = Some(v as f32),
            _ => {}
        }
    }
    let (Some(west), Some(south), Some(dx), Some(dy)) = (west, south, dx, dy) else { return Err("elevation (IGN): a grid without its place".into()) };
    let corner = |(v, centre): (f64, bool), d: f64| if centre { v - d / 2.0 } else { v };
    let (west, south) = (corner(west, dx), corner(south, dy));
    if cols < 2 || rows < 2 {
        return Err("elevation (IGN): a grid too small".into());
    }
    let z: Vec<f32> = words.take(cols * rows).map(|w| w.parse::<f32>().map(|v| if Some(v) == nodata { 0.0 } else { v })).collect::<Result<_, _>>().map_err(|e| format!("elevation (IGN): {e}"))?;
    if z.len() != cols * rows {
        return Err("elevation (IGN): a grid cut short".into());
    }
    Ok(Grid { west, south, dx, dy, cols, rows, z })
}

/// How far over the ground things lying flat are drawn (m).
pub const LIFT: f32 = 0.3;

pub type Key = (u32, u32);

/// One tile's heights (m), row by row from the north-west.
pub struct Dem(Vec<f32>);

impl Dem {
    /// A tile at one height all over.
    pub fn level(h: f32) -> Dem {
        Dem(vec![h; SIZE * SIZE])
    }
}

/// Elevation read from the tiles loaded (a snapshot: cheap to clone, to
/// use on other threads).
#[derive(Clone, Default)]
pub struct Sampler {
    tiles: Arc<FxHashMap<Key, Arc<Dem>>>,
    /// The IGN's cells (None: it failed; Terrain Tiles there).
    cells: Arc<FxHashMap<Cell, Option<Arc<Grid>>>>,
    source: Source,
}

/// A point's pixel on the zoom's whole grid (fractional).
fn pixel(p: LatLon) -> [f64; 2] {
    mapache_core::geo::tile_xy(p.project(), ZOOM).map(|v| v * SIZE as f64)
}

impl Sampler {
    pub fn new(tiles: Arc<FxHashMap<Key, Arc<Dem>>>, cells: Arc<FxHashMap<Cell, Option<Arc<Grid>>>>, source: Source) -> Sampler {
        Sampler { tiles, cells, source }
    }

    fn at(&self, gx: i64, gy: i64) -> Option<f32> {
        let n = 1i64 << ZOOM;
        let (tx, ty) = (gx.div_euclid(SIZE as i64), gy.div_euclid(SIZE as i64));
        if !(0..n).contains(&tx) || !(0..n).contains(&ty) {
            return None;
        }
        let d = self.tiles.get(&(tx as u32, ty as u32))?;
        Some(d.0[gy.rem_euclid(SIZE as i64) as usize * SIZE + gx.rem_euclid(SIZE as i64) as usize])
    }

    /// The elevation (m) at a place: the IGN's where it is the source and
    /// has some, else the Terrain Tiles' between the four nearest pixels;
    /// None where what is needed isn't loaded yet.
    pub fn elevation(&self, p: LatLon) -> Option<f32> {
        if self.source == Source::Ign {
            match self.cells.get(&cell_of(p)) {
                // Not come yet: wait for it (its heights differ).
                None => return None,
                Some(Some(g)) => {
                    if let Some(v) = g.at(p) {
                        return Some(v);
                    }
                }
                Some(None) => {}
            }
        }
        let [x, y] = pixel(p);
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor() as i64, y.floor() as i64);
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        // Smooth between the sixteen nearest pixels (the slope goes on
        // across pixels, no creases at them); between four where the
        // sixteen aren't all loaded.
        let mut grid = [[0.0f32; 4]; 4];
        let all = (0..4).all(|r| (0..4).all(|c| self.at(x0 - 1 + c as i64, y0 - 1 + r as i64).map(|v| grid[r][c] = v).is_some()));
        if all {
            let rows = grid.map(|row| catmull_rom(row, fx));
            return Some(catmull_rom(rows, fy));
        }
        let (a, b, c, d) = (self.at(x0, y0)?, self.at(x0 + 1, y0)?, self.at(x0, y0 + 1)?, self.at(x0 + 1, y0 + 1)?);
        Some(bilinear([a, b, c, d], fx, fy))
    }

    /// Are the tiles under this box all loaded?
    pub fn covers(&self, b: &mapache_core::BBox) -> bool {
        tiles_of(b).iter().all(|k| self.tiles.contains_key(k)) && (self.source != Source::Ign || cells_of(b).iter().all(|c| self.cells.contains_key(c)))
    }
}

/// The curve through four values a step apart at `t` (0–1) between the
/// middle two: it passes through them, and keeps a straight slope
/// straight.
fn catmull_rom(v: [f32; 4], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * v[1] + (v[2] - v[0]) * t + (2.0 * v[0] - 5.0 * v[1] + 4.0 * v[2] - v[3]) * t2 + (3.0 * v[1] - v[0] - 3.0 * v[2] + v[3]) * t3)
}

/// The zoom's tiles under a box (a pixel around it too).
pub fn tiles_of(b: &mapache_core::BBox) -> Vec<Key> {
    let (p, q) = (pixel(b.min), pixel(b.max));
    let n = (1u32 << ZOOM) as i64;
    let t = |v: f64| ((v / SIZE as f64).floor() as i64).clamp(0, n - 1) as u32;
    let (x0, x1) = (t(p[0].min(q[0]) - 1.0), t(p[0].max(q[0]) + 1.0));
    let (y0, y1) = (t(p[1].min(q[1]) - 1.0), t(p[1].max(q[1]) + 1.0));
    (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (x, y))).collect()
}

/// Everything under a box from `source` (and the Terrain Tiles under
/// it), waiting for it: from the cache, else downloaded a few at a time.
/// All of it or an error: a piece missing would leave its ground at the
/// origin's height. The first failure stops the rest (offline, every
/// piece would wait its time out).
pub fn load(b: &mapache_core::BBox, source: Source) -> Result<Sampler, String> {
    use std::sync::Mutex;
    let agent = mapache_io::http::timed(std::time::Duration::from_secs(10), std::time::Duration::from_secs(60));
    let tiles = tiles_of(b);
    let cells = if source == Source::Ign { cells_of(b) } else { Vec::new() };
    if tiles.len() + cells.len() > 400 {
        return Err("elevation: too big an area to load at once".into());
    }
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let failed_now = || failed.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    let fail = |e: String| {
        failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
    };
    let (got_tiles, got_cells) = std::thread::scope(|s| {
        let t: Vec<_> = tiles
            .chunks(tiles.len().div_ceil(4).max(1))
            .map(|ch| {
                s.spawn(|| {
                    ch.iter()
                        .map_while(|&k| (!failed_now()).then_some(k))
                        .filter_map(|k| fetch(&agent, k).map_err(fail).ok().map(|d| (k, Arc::new(d))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let c: Vec<_> = cells
            .chunks(cells.len().div_ceil(4).max(1))
            .map(|ch| {
                s.spawn(|| {
                    ch.iter()
                        .map_while(|&c| (!failed_now()).then_some(c))
                        .filter_map(|c| fetch_cell(&agent, c).map_err(fail).ok().map(|g| (c, Some(Arc::new(g)))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (t.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect::<FxHashMap<_, _>>(), c.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect::<FxHashMap<_, _>>())
    });
    if let Some(e) = failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    let s = Sampler::new(Arc::new(got_tiles), Arc::new(got_cells), source);
    if !s.covers(b) {
        return Err("elevation: some of the area couldn't be had".into());
    }
    Ok(s)
}

/// The ground's height in a view's metres: elevation less `datum` (the
/// elevation at the origin), so the origin's ground is at 0.
#[derive(Clone)]
pub struct Ground {
    pub sampler: Sampler,
    pub origin: LatLon,
    pub datum: f32,
}

impl Ground {
    /// Does the ground rise between two points over it (a hill between
    /// the eye and a name)? Looked at every 10 m along the line, not at
    /// its ends.
    pub fn blocks(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = (((d[0] * d[0] + d[1] * d[1]).sqrt() / 10.0).ceil() as usize).clamp(2, 200);
        // Where the elevation isn't loaded, nothing is known to block.
        (1..n).any(|k| {
            let t = k as f32 / n as f32;
            let p = [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
            self.known_height(p[0], p[1]).is_some_and(|h| p[2] < h - 0.5)
        })
    }

    /// The height where the elevation is loaded.
    pub fn known_height(&self, x: f32, y: f32) -> Option<f32> {
        self.sampler.elevation(self.at(x, y)).map(|e| e - self.datum)
    }

    pub fn height(&self, x: f32, y: f32) -> f32 {
        self.sampler.elevation(self.at(x, y)).map_or(0.0, |e| e - self.datum)
    }

    /// Where a point of the view is: by the same frame as the meshes
    /// (`Area3d::frame`), or the ground slides under what stands on it.
    fn at(&self, x: f32, y: f32) -> LatLon {
        mapache_core::geodesy::Flat::new(self.origin).to_map([x as f64, y as f64])
    }
}

/// Elevation kept on disk at most (oldest written go first).
const DISK_CACHE_BYTES: u64 = 256 << 20;

/// Keep the elevation on disk within its limit: once a run, off the UI
/// thread, the first time elevation is asked for.
fn prune_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Some(root) = mapache_editor::config::cache_dir().map(|d| d.join("terrain")) {
            std::thread::spawn(move || mapache_io::atomic::prune(&root, DISK_CACHE_BYTES));
        }
    });
}

fn cache_path(k: Key) -> Option<PathBuf> {
    mapache_editor::config::cache_dir().map(|d| d.join("terrain").join(ZOOM.to_string()).join(k.0.to_string()).join(format!("{}.png", k.1)))
}

fn cell_path(c: Cell) -> Option<PathBuf> {
    mapache_editor::config::cache_dir().map(|d| d.join("terrain").join("ign5").join(format!("{}_{}.asc", c.0, c.1)))
}

/// An IGN cell's heights: from the disk cache, else asked of its service
/// (and cached).
pub fn fetch_cell(agent: &ureq::Agent, c: Cell) -> Result<Grid, String> {
    prune_once();
    let read = |b: &[u8]| parse_asc(&String::from_utf8_lossy(b));
    mapache_io::atomic::cached(cell_path(c).as_deref(), None, read, || {
        let (s, w) = (c.0 as f64 * CELL, c.1 as f64 * CELL);
        let url = format!("{IGN}?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID={IGN_COVERAGE}&SUBSET=Lat({s:.2},{:.2})&SUBSET=Long({w:.2},{:.2})&FORMAT=application/asc", s + CELL, w + CELL);
        let mut resp = agent.get(&url).call().map_err(|e| format!("elevation (IGN): {e}"))?;
        let text = resp.body_mut().read_to_string().map_err(|e| format!("elevation (IGN): {e}"))?;
        // The grid alone (not the multipart around it) goes into the cache.
        let body = text.find("ncols").map_or(&text[..], |start| text[start..].split("\n--").next().unwrap_or_default());
        Ok(body.as_bytes().to_vec())
    })
}

/// A tile's heights: from the disk cache, else downloaded (and cached).
pub fn fetch(agent: &ureq::Agent, k: Key) -> Result<Dem, String> {
    prune_once();
    let h = mapache_io::atomic::cached(cache_path(k).as_deref(), None, decode, || {
        let url = format!("{URL}/{ZOOM}/{}/{}.png", k.0, k.1);
        let mut resp = agent.get(&url).call().map_err(|e| format!("elevation: {e}"))?;
        resp.body_mut().read_to_vec().map_err(|e| format!("elevation: {e}"))
    })?;
    Ok(Dem(h))
}

/// A Terrarium PNG's heights.
fn decode(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("elevation: {e}"))?.to_rgb8();
    if img.width() as usize != SIZE || img.height() as usize != SIZE {
        return Err("elevation: a tile of an unexpected size".into());
    }
    Ok(img.pixels().map(|p| p[0] as f32 * 256.0 + p[1] as f32 + p[2] as f32 / 256.0 - 32768.0).collect())
}

/// The ground surface's grid spacing for a tile's detail level (m).
pub fn step_for(level: u8) -> f64 {
    [10.0, 20.0, 40.0][level.min(2) as usize]
}

/// The ground's surface as drawn: a grid `step` metres apart anchored at
/// the origin (so every tile's grid lines up), each cell cut along its
/// south-west to north-east diagonal into two flat triangles. Heights at
/// its corners are kept once worked out.
pub struct Lattice<'a> {
    g: &'a Ground,
    step: f64,
    corners: FxHashMap<(i64, i64), f32>,
}

impl<'a> Lattice<'a> {
    pub fn new(g: &'a Ground, step: f64) -> Self {
        Lattice { g, step, corners: FxHashMap::default() }
    }

    fn corner(&mut self, i: i64, j: i64) -> f32 {
        let (g, step) = (self.g, self.step);
        *self.corners.entry((i, j)).or_insert_with(|| g.height((i as f64 * step) as f32, (j as f64 * step) as f32))
    }

    /// The ground's normal at a point, from its slope a grid step each way
    /// (so light changes smoothly across the surface's triangles).
    pub fn normal(&mut self, x: f64, y: f64) -> [f32; 3] {
        let s = self.step;
        let dx = (self.height(x + s, y) - self.height(x - s, y)) / (2.0 * s as f32);
        let dy = (self.height(x, y + s) - self.height(x, y - s)) / (2.0 * s as f32);
        let l = (dx * dx + dy * dy + 1.0).sqrt();
        [-dx / l, -dy / l, 1.0 / l]
    }

    /// The surface's height at a point (metres from the origin): on the
    /// triangle of the grid it falls in, as the surface draws it.
    pub fn height(&mut self, x: f64, y: f64) -> f32 {
        let (fi, fj) = ((x / self.step).floor(), (y / self.step).floor());
        let (u, v) = ((x / self.step - fi) as f32, (y / self.step - fj) as f32);
        let (i, j) = (fi as i64, fj as i64);
        let (a, b, c, d) = (self.corner(i, j), self.corner(i + 1, j), self.corner(i + 1, j + 1), self.corner(i, j + 1));
        if u >= v { a + u * (b - a) + v * (c - b) } else { a + v * (d - a) + u * (c - d) }
    }
}

type P2 = [f64; 2];

/// A convex polygon cut along the lines where `f` is a multiple of
/// `every`, swept from the lowest: each line cuts only what is left
/// beyond the last (not every piece made so far). The pieces each still
/// convex and turning as the polygon did; slivers dropped.
fn sweep(poly: Vec<P2>, f: &dyn Fn(P2) -> f64, every: f64, out: &mut Vec<Vec<P2>>) {
    let (lo, hi) = poly.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &p| (lo.min(f(p)), hi.max(f(p))));
    let mut rest = poly;
    for k in ((lo / every).ceil() as i64)..=((hi / every).floor() as i64) {
        let at = k as f64 * every;
        let g = |p: P2| f(p) - at;
        // Only a line through it (not along a side, nor at a corner).
        if rest.iter().all(|&p| g(p) >= -1e-9) || rest.iter().all(|&p| g(p) <= 1e-9) {
            continue;
        }
        let below = mapache_core::plane::clip_half(&rest, g);
        rest = mapache_core::plane::clip_half(&rest, |p| -g(p));
        if below.len() >= 3 && signed_area(&below).abs() > 1e-9 {
            out.push(below);
        }
    }
    if rest.len() >= 3 && signed_area(&rest).abs() > 1e-9 {
        out.push(rest);
    }
}

/// A convex polygon cut along lines of `every` metres: east–west and
/// north–south ones, and, with `diagonals`, the grid cells' diagonals —
/// so each piece lies on one of the surface's triangles. In strips, then
/// cells, then each cell by the diagonal through it.
pub fn cut(poly: Vec<P2>, every: f64, diagonals: bool) -> Vec<Vec<P2>> {
    let (mut strips, mut cells) = (Vec::new(), Vec::new());
    sweep(poly, &|p| p[0], every, &mut strips);
    for strip in strips {
        sweep(strip, &|p| p[1], every, &mut cells);
    }
    if !diagonals {
        return cells;
    }
    let mut pieces = Vec::with_capacity(cells.len() * 2);
    for cell in cells {
        sweep(cell, &|p| p[0] - p[1], every, &mut pieces);
    }
    pieces
}

/// A segment's points where it crosses the surface's grid lines and
/// cells' diagonals (its ends included), in order.
fn cut_line(a: P2, b: P2, every: f64) -> Vec<P2> {
    let mut ts = vec![0.0, 1.0];
    let fams: [&dyn Fn(P2) -> f64; 3] = [&|p| p[0], &|p| p[1], &|p| p[0] - p[1]];
    for f in fams {
        let (fa, fb) = (f(a) / every, f(b) / every);
        if (fb - fa).abs() < 1e-12 {
            continue;
        }
        for k in (fa.min(fb).ceil() as i64)..=(fa.max(fb).floor() as i64) {
            let t = (k as f64 - fa) / (fb - fa);
            if t > 0.0 && t < 1.0 {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    ts.into_iter().map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]).collect()
}

/// A line with a point wherever it crosses the ground's grid lines (the
/// finest grid's: every coarser one's lines are among them), its heights
/// in between as along it: laid on the ground, it follows the surface
/// all along rather than going straight between its own points.
pub fn along_ground(line: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let every = step_for(0);
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(line.len());
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        for q in cut_line([a[0], a[1]], [b[0], b[1]], every) {
            let t = if d > 0.0 { (q[0] - a[0]).hypot(q[1] - a[1]) / d } else { 0.0 };
            out.push([q[0], q[1], a[2] + (b[2] - a[2]) * t]);
        }
        // The next segment starts at this one's end.
        out.pop();
    }
    out.extend(line.last());
    out
}

/// Lay a tile's meshes on the ground, whose surface is drawn with
/// `step`: what lies flat is cut along that surface's grid and lifted
/// over it exactly (it can never sink under it).
pub fn apply(meshes: &mut [Mesh3d], g: &Ground, step: f64) {
    let mut lat = Lattice::new(g, step);
    for m in meshes.iter_mut() {
        if m.flat {
            let mut tris = Vec::with_capacity(m.tris.len() * 4);
            let mut normals = Vec::with_capacity(m.tris.len() * 4);
            for t in m.tris.drain(..) {
                let poly: Vec<P2> = t.p.iter().map(|q| [q[0] as f64, q[1] as f64]).collect();
                // Keep the triangle's turn (cutting keeps each piece's).
                for piece in cut(poly, step, true) {
                    let v: Vec<[f32; 3]> = piece.iter().map(|q| [q[0] as f32, q[1] as f32, lat.height(q[0], q[1]) + LIFT]).collect();
                    let n: Vec<[f32; 3]> = piece.iter().map(|q| lat.normal(q[0], q[1])).collect();
                    for k in 1..v.len() - 1 {
                        tris.push(Tri3d { p: [v[0], v[k], v[k + 1]], ..t.clone() });
                        normals.push([n[0], n[k], n[k + 1]]);
                    }
                }
            }
            m.tris = tris;
            m.normals = normals;
        } else if m.rigid {
            // Each object on the lowest ground under its foot (its lowest
            // corners).
            let mut low: FxHashMap<Prim, f32> = FxHashMap::default();
            let mut high: FxHashMap<Prim, f32> = FxHashMap::default();
            for t in &m.tris {
                let z = t.p.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
                let e = low.entry(t.prim).or_insert(f32::MAX);
                *e = e.min(z);
                let z = t.p.iter().map(|q| q[2]).fold(f32::MIN, f32::max);
                let e = high.entry(t.prim).or_insert(f32::MIN);
                *e = e.max(z);
            }
            // An object with no height (a building whose height isn't
            // known lies flat): laid on the ground as flat things are,
            // its outline too, else the slope would hide it.
            let flat_obj = |p: Prim| high.get(&p).zip(low.get(&p)).is_some_and(|(h, l)| h - l < 0.05);
            let mut tris = Vec::with_capacity(m.tris.len());
            // Smooth normals on what lies on the ground; the rest its own
            // faces' (filled once anything here lies flat).
            let mut normals: Vec<Option<[[f32; 3]; 3]>> = Vec::with_capacity(m.tris.len());
            for t in m.tris.drain(..) {
                if !flat_obj(t.prim) {
                    tris.push(t);
                    normals.push(None);
                    continue;
                }
                let poly: Vec<P2> = t.p.iter().map(|q| [q[0] as f64, q[1] as f64]).collect();
                let turn = signed_area(&poly);
                for piece in cut(poly, step, true) {
                    let v: Vec<[f32; 3]> = piece.iter().map(|q| [q[0] as f32, q[1] as f32, lat.height(q[0], q[1]) + LIFT]).collect();
                    let n: Vec<[f32; 3]> = piece.iter().map(|q| lat.normal(q[0], q[1])).collect();
                    for k in 1..v.len() - 1 {
                        // Facing up as it did (a roof seen from above).
                        let (p, nn) = if turn >= 0.0 { ([v[0], v[k], v[k + 1]], [n[0], n[k], n[k + 1]]) } else { ([v[0], v[k + 1], v[k]], [n[0], n[k + 1], n[k]]) };
                        tris.push(Tri3d { p, ..t.clone() });
                        normals.push(Some(nn));
                    }
                }
            }
            m.tris = tris;
            if normals.iter().any(Option::is_some) {
                m.normals = m.tris.iter().zip(normals).map(|(t, n)| n.unwrap_or_else(|| [face_normal(&t.p); 3])).collect();
            }
            let mut edges = Vec::with_capacity(m.edges.len());
            for e in m.edges.drain(..) {
                if !flat_obj(e.prim) {
                    edges.push(e);
                    continue;
                }
                let pts = cut_line([e.a[0] as f64, e.a[1] as f64], [e.b[0] as f64, e.b[1] as f64], step);
                for w in pts.windows(2) {
                    let z = |q: P2, lat: &mut Lattice| [q[0] as f32, q[1] as f32, lat.height(q[0], q[1]) + LIFT];
                    edges.push(mapache_editor::module::Edge3d { a: z(w[0], &mut lat), b: z(w[1], &mut lat), ..e.clone() });
                }
            }
            m.edges = edges;
            // Objects seated together (a building's parts) by one key: the
            // ground under the feet of the lowest of them.
            let together: FxHashMap<Prim, Prim> = m.seat_with.iter().copied().collect();
            let key = |p: Prim| together.get(&p).copied().unwrap_or(p);
            let mut group_low: FxHashMap<Prim, f32> = FxHashMap::default();
            for (&p, &z) in &low {
                let e = group_low.entry(key(p)).or_insert(f32::MAX);
                *e = e.min(z);
            }
            let mut seat: FxHashMap<Prim, f32> = FxHashMap::default();
            for t in &m.tris {
                let base = group_low[&key(t.prim)];
                for q in t.p.iter().filter(|q| q[2] <= base + 0.01) {
                    let h = lat.height(q[0] as f64, q[1] as f64);
                    let e = seat.entry(key(t.prim)).or_insert(f32::MAX);
                    *e = e.min(h);
                }
            }
            // A group with its footprint: under it, whichever of its parts
            // this tile holds.
            for (k, feet) in &m.feet {
                if let Some(h) = feet.iter().map(|q| lat.height(q[0] as f64, q[1] as f64)).reduce(f32::min) {
                    seat.insert(*k, h);
                }
            }
            let up = |p: Prim| seat.get(&key(p)).copied().filter(|h| h.is_finite() && *h < f32::MAX).unwrap_or(0.0);
            m.tris.iter_mut().filter(|t| !flat_obj(t.prim)).for_each(|t| {
                let h = up(t.prim);
                t.p.iter_mut().for_each(|q| q[2] += h);
            });
            m.edges.iter_mut().filter(|e| !flat_obj(e.prim)).for_each(|e| {
                let h = up(e.prim);
                e.a[2] += h;
                e.b[2] += h;
            });
            m.labels.iter_mut().for_each(|l| l.at[2] += up(l.prim));
        } else {
            for t in m.tris.iter_mut() {
                for q in t.p.iter_mut() {
                    q[2] += lat.height(q[0] as f64, q[1] as f64);
                }
            }
            for e in m.edges.iter_mut() {
                e.a[2] += lat.height(e.a[0] as f64, e.a[1] as f64);
                e.b[2] += lat.height(e.b[0] as f64, e.b[1] as f64);
            }
            for l in m.labels.iter_mut() {
                l.at[2] += lat.height(l.at[0] as f64, l.at[1] as f64);
            }
        }
    }
}

/// How far a tile's ground hangs down its sides (m).
const SKIRT: f32 = 6.0;

/// The ground's own colour (the app draws it in its theme's).
pub const GROUND: [u8; 3] = [0xa8, 0xae, 0x96];

/// A triangle's own normal (its face, counter-clockwise outwards).
fn face_normal(p: &[[f32; 3]; 3]) -> [f32; 3] {
    space::unit(space::normal(p)).unwrap_or_default()
}

/// What the ground's own triangles belong to (nothing to select).
pub const SURFACE: Prim = Prim::Node(NodeIdx(u32::MAX));

/// The ground of a tile: its part of the grid `step` metres apart,
/// facing up (cells cut south-west to north-east, as `Lattice` reads).
pub fn surface(area: &Area3d, g: &Ground, step: f64) -> Mesh3d {
    let mut lat = Lattice::new(g, step);
    // Whole cells covering the area (past it, when it isn't on the grid).
    let (i0, j0) = ((area.min[0] / step).floor() as i64, (area.min[1] / step).floor() as i64);
    let (i1, j1) = ((area.max[0] / step).ceil() as i64, (area.max[1] / step).ceil() as i64);
    let mut at = |i: i64, j: i64| [(i as f64 * step) as f32, (j as f64 * step) as f32, lat.corner(i, j)];
    let mut tris = Vec::with_capacity(((i1 - i0) * (j1 - j0) * 2).max(0) as usize);
    for i in i0..i1 {
        for j in j0..j1 {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            let tri = |p| Tri3d { p, color: GROUND, prim: SURFACE, face: Face3d::Plain, under: false, guessed: false };
            tris.push(tri([a, b, c]));
            tris.push(tri([a, c, d]));
        }
    }
    let grid = tris.len();
    // Skirts down its sides, both ways: a neighbour on another grid
    // (other detail) meets it at points of its own, and the crack between
    // would show the sky.
    let mut border: Vec<[f32; 3]> = Vec::new();
    border.extend((i0..=i1).map(|i| at(i, j0)));
    border.extend((j0 + 1..=j1).map(|j| at(i1, j)));
    border.extend((i0..i1).rev().map(|i| at(i, j1)));
    border.extend((j0..j1).rev().map(|j| at(i0, j)));
    for w in border.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (a2, b2) = ([a[0], a[1], a[2] - SKIRT], [b[0], b[1], b[2] - SKIRT]);
        let tri = |p| Tri3d { p, color: GROUND, prim: SURFACE, face: Face3d::Plain, under: false, guessed: false };
        tris.extend([tri([a, a2, b2]), tri([a, b2, b]), tri([a, b2, a2]), tri([a, b, b2])]);
    }
    // Smooth light on the grid; the skirts their own faces'.
    let normals = tris.iter().enumerate().map(|(k, t)| if k < grid { t.p.map(|q| lat.normal(q[0] as f64, q[1] as f64)) } else { [face_normal(&t.p); 3] }).collect();
    Mesh3d { layer: "terrain", tris, normals, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ground whose height (m) eastwards `f` says, at a place.
    fn ground_by(f: impl Fn(f64) -> f64) -> Ground {
        let origin = LatLon::from_degrees(40.0, -3.0);
        let [x, y] = pixel(origin);
        let (tx, ty) = ((x / SIZE as f64) as u32, (y / SIZE as f64) as u32);
        let mut tiles = FxHashMap::default();
        // Each pixel's height from its east-west place (pixels ~14.6 m here).
        let mpp = mapache_core::geo::WORLD / ((1u64 << ZOOM) as f64 * SIZE as f64) * mapache_core::geodesy::mercator_scales(origin.lat()).0;
        for dx in 0..2u32 {
            for dy in 0..2u32 {
                let mut h = vec![0.0f32; SIZE * SIZE];
                for r in 0..SIZE {
                    for c in 0..SIZE {
                        let gx = ((tx + dx) as usize * SIZE + c) as f64 + 0.5;
                        h[r * SIZE + c] = (f((gx - x) * mpp) + 600.0) as f32;
                    }
                }
                tiles.insert((tx + dx, ty + dy), Arc::new(Dem(h)));
            }
        }
        let sampler = Sampler { tiles: Arc::new(tiles), ..Default::default() };
        let datum = sampler.elevation(origin).unwrap();
        Ground { sampler, origin, datum }
    }

    /// A ground rising 1 m every 10 m eastwards.
    fn slope() -> Ground {
        ground_by(|x| x / 10.0)
    }

    #[test]
    fn the_smooth_curve_passes_through_its_points_and_keeps_slopes_straight() {
        assert_eq!(catmull_rom([0.0, 5.0, 9.0, 2.0], 0.0), 5.0);
        assert!((catmull_rom([0.0, 5.0, 9.0, 2.0], 1.0) - 9.0).abs() < 1e-5);
        assert!((catmull_rom([1.0, 2.0, 3.0, 4.0], 0.25) - 2.25).abs() < 1e-5);
    }

    #[test]
    fn terrarium_colours_say_metres() {
        // The format's own example: rgb(137, 219, 68) is 2523.265625 m.
        let mut img = image::RgbImage::new(256, 256);
        img.put_pixel(0, 0, image::Rgb([137, 219, 68]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let h = decode(&png).unwrap();
        assert!((h[0] - 2523.2656).abs() < 1e-3);
    }

    #[test]
    fn an_ign_grid_is_read_and_its_gaps_fall_to_the_tiles() {
        // As the service answers: multipart, a header with dx/dy, rows
        // from the north, 0 where it has nothing.
        let text = "--wcs\nContent-Type: application/asc\n\nncols 3\nnrows 2\nxllcorner -3.0\nyllcorner 40.0\ndx 0.001\ndy 0.001\n 700 710 720\n 600 610 0\n--wcs--\n";
        let g = parse_asc(text).unwrap();
        assert_eq!((g.cols, g.rows, g.z.len()), (3, 2, 6));
        // The north-west point's centre, and the middle of four.
        assert!((g.at(LatLon::from_degrees(40.0015, -2.9995)).unwrap() - 700.0).abs() < 0.5);
        assert!((g.at(LatLon::from_degrees(40.001, -2.999)).unwrap() - 655.0).abs() < 0.5);
        // Next to the 0: nothing from the IGN.
        assert!(g.at(LatLon::from_degrees(40.0005, -2.9975)).is_none());
        // The same grid placed by its south-west point's centre: the same
        // heights at the same places.
        let by_centre = parse_asc(&text.replace("xllcorner -3.0\nyllcorner 40.0", "xllcenter -2.9995\nyllcenter 40.0005")).unwrap();
        assert!((by_centre.west + 3.0).abs() < 1e-12 && (by_centre.south - 40.0).abs() < 1e-12);
        assert!((by_centre.at(LatLon::from_degrees(40.0015, -2.9995)).unwrap() - 700.0).abs() < 0.5);
        // A sampler with the IGN as source: its value; a gap: the tiles'
        // (none loaded here: nothing); a cell not come: wait.
        let mut cells = FxHashMap::default();
        cells.insert(cell_of(LatLon::from_degrees(40.0005, -2.9995)), Some(Arc::new(g)));
        let s = Sampler { cells: Arc::new(cells), source: Source::Ign, ..Default::default() };
        assert!(s.elevation(LatLon::from_degrees(40.0015, -2.9995)).is_some());
        assert!(s.elevation(LatLon::from_degrees(40.0005, -2.9975)).is_none());
        assert!(s.elevation(LatLon::from_degrees(41.5, -2.0)).is_none());
        assert!(parse_asc("<html>no</html>").is_err());
    }

    #[test]
    fn the_ground_rises_as_the_tiles_say() {
        let g = slope();
        assert!(g.height(0.0, 0.0).abs() < 0.05);
        assert!((g.height(100.0, 0.0) - 10.0).abs() < 0.2, "{}", g.height(100.0, 0.0));
        assert!((g.height(-50.0, 30.0) + 5.0).abs() < 0.2);
    }

    #[test]
    fn meshes_are_laid_on_the_ground() {
        let g = slope();
        let w = |p: [[f32; 3]; 3], prim: u32| Tri3d { p, color: [0; 3], prim: Prim::Way(mapache_core::WayIdx(prim)), face: Face3d::Wall, under: false, guessed: false };
        // A flat square 40 m wide, a building from x = 50 to 70, a wall along x.
        let flat = Mesh3d { layer: "ground", flat: true, tris: vec![w([[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [40.0, 40.0, 0.0]], 1)], ..Default::default() };
        let building = Mesh3d { layer: "buildings", rigid: true, tris: vec![w([[50.0, 0.0, 0.0], [70.0, 0.0, 0.0], [70.0, 0.0, 12.0]], 2), w([[50.0, 0.0, 12.0], [70.0, 0.0, 12.0], [60.0, 10.0, 12.0]], 2)], ..Default::default() };
        let wall = Mesh3d { layer: "barriers", tris: vec![w([[0.0, 0.0, 2.0], [100.0, 0.0, 2.0], [100.0, 0.0, 0.0]], 3)], ..Default::default() };
        let mut meshes = vec![flat, building, wall];
        apply(&mut meshes, &g, 10.0);
        // Flat: cut along the surface's grid, each piece over its surface.
        assert!(meshes[0].tris.len() > 8);
        let mut lat = Lattice::new(&g, 10.0);
        for t in &meshes[0].tris {
            for q in t.p {
                assert!((q[2] - lat.height(q[0] as f64, q[1] as f64) - LIFT).abs() < 1e-3);
            }
            // Its middle too: no piece crosses a crease of the surface.
            let c = [0, 1].map(|i| (t.p[0][i] + t.p[1][i] + t.p[2][i]) as f64 / 3.0);
            let z = (t.p[0][2] + t.p[1][2] + t.p[2][2]) / 3.0;
            assert!((z - lat.height(c[0], c[1]) - LIFT).abs() < 1e-3);
        }
        // Rigid: moved whole to its lowest corner's ground (x = 50: 5 m), shape kept.
        let zs: Vec<f32> = meshes[1].tris.iter().flat_map(|t| t.p).map(|q| q[2]).collect();
        assert!((zs.iter().copied().fold(f32::MAX, f32::min) - 5.0).abs() < 0.2);
        assert!((zs.iter().copied().fold(f32::MIN, f32::max) - 17.0).abs() < 0.2);
        // Not rigid: each corner on its own ground.
        assert!((meshes[2].tris[0].p[1][2] - 12.0).abs() < 0.2);
    }

    #[test]
    fn a_building_s_parts_sit_together() {
        let g = slope();
        let part = |p: [[f32; 3]; 3], way: u32| Tri3d { p, color: [0; 3], prim: Prim::Way(mapache_core::WayIdx(way)), face: Face3d::Wall, under: false, guessed: false };
        // Part 1 low on the slope from 0 to 10 m; part 2 over the high side
        // from 10 m up: one building, so part 2 stays on part 1's ground.
        let mut m = Mesh3d { layer: "buildings", rigid: true, ..Default::default() };
        m.tris.push(part([[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 0.0, 10.0]], 1));
        m.tris.push(part([[60.0, 0.0, 10.0], [80.0, 0.0, 10.0], [80.0, 0.0, 14.0]], 2));
        m.seat_with = vec![(Prim::Way(mapache_core::WayIdx(1)), Prim::Way(mapache_core::WayIdx(9))), (Prim::Way(mapache_core::WayIdx(2)), Prim::Way(mapache_core::WayIdx(9)))];
        let mut meshes = vec![m];
        apply(&mut meshes, &g, 10.0);
        let shift = |k: usize| meshes[0].tris[k].p[0][2] - [0.0, 10.0][k];
        assert!((shift(0) - shift(1)).abs() < 1e-3, "{} {}", shift(0), shift(1));
    }

    #[test]
    fn a_line_along_the_ground_follows_it_between_its_points() {
        // A hill: up 10 m and down again over 100 m eastwards.
        let g = ground_by(|x| 10.0 * (std::f64::consts::PI * x / 100.0).sin().max(0.0));
        let mut lat = Lattice::new(&g, step_for(0));
        let line = along_ground(&[[3.0, 2.0, 1.5], [97.0, 13.0, 1.5]]);
        assert_eq!((line[0], line[line.len() - 1]), ([3.0, 2.0, 1.5], [97.0, 13.0, 1.5]));
        // Between each two points the drawn ground is straight: a wall's
        // foot laid on it touches it all along.
        for w in line.windows(2) {
            let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
            let (ha, hb, hm) = (lat.height(w[0][0], w[0][1]), lat.height(w[1][0], w[1][1]), lat.height(mid[0], mid[1]));
            assert!((hm - (ha + hb) / 2.0).abs() < 1e-3, "{w:?}: {hm} {ha} {hb}");
            assert_eq!(w[0][2], 1.5);
        }
        // Without those points, its middle would float well off the hill.
        let mut straight = Lattice::new(&g, step_for(0));
        let (ha, hb, hm) = (straight.height(3.0, 2.0), straight.height(97.0, 13.0), straight.height(50.0, 7.5));
        assert!(hm - (ha + hb) / 2.0 > 5.0, "{hm} {ha} {hb}");
    }

    #[test]
    fn a_building_s_parts_in_two_tiles_sit_together() {
        let g = slope();
        let part = |p: [[f32; 3]; 3], way: u32| Tri3d { p, color: [0; 3], prim: Prim::Way(mapache_core::WayIdx(way)), face: Face3d::Wall, under: false, guessed: false };
        // Each tile holds one part of building 9, whose outline runs from
        // -5 to 85 m on the slope: both on the ground under its low end.
        let tile = |t: Tri3d| {
            let mut m = Mesh3d { layer: "buildings", rigid: true, ..Default::default() };
            m.seat_with = vec![(t.prim, Prim::Way(mapache_core::WayIdx(9)))];
            m.feet = vec![(Prim::Way(mapache_core::WayIdx(9)), vec![[-5.0, -5.0], [85.0, -5.0], [85.0, 5.0], [-5.0, 5.0]])];
            m.tris.push(t);
            let mut meshes = vec![m];
            apply(&mut meshes, &g, 10.0);
            meshes[0].tris[0].p[0][2]
        };
        let low = tile(part([[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 0.0, 10.0]], 1));
        let high = tile(part([[60.0, 0.0, 0.0], [80.0, 0.0, 0.0], [80.0, 0.0, 14.0]], 2));
        assert!((low - high).abs() < 1e-3, "{low} {high}");
        assert!((low - g.height(-5.0, 0.0)).abs() < 0.2, "{low} {}", g.height(-5.0, 0.0));
    }

    #[test]
    fn an_object_without_height_lies_on_the_slope() {
        let g = slope();
        let w = |p: [[f32; 3]; 3]| Tri3d { p, color: [0; 3], prim: Prim::Way(mapache_core::WayIdx(7)), face: Face3d::Roof, under: false, guessed: true };
        // A flat roof 40 m across the slope (no height: at z = 0).
        let edge = mapache_editor::module::Edge3d { a: [0.0, 0.0, 0.0], b: [40.0, 0.0, 0.0], prim: Prim::Way(mapache_core::WayIdx(7)), floor: false };
        let mut meshes = vec![Mesh3d { layer: "buildings", rigid: true, tris: vec![w([[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [40.0, 30.0, 0.0]])], edges: vec![edge], ..Default::default() }];
        apply(&mut meshes, &g, 10.0);
        let mut lat = Lattice::new(&g, 10.0);
        assert!(meshes[0].tris.len() > 4);
        for t in &meshes[0].tris {
            for q in t.p {
                assert!((q[2] - lat.height(q[0] as f64, q[1] as f64) - LIFT).abs() < 1e-3);
            }
            // Still facing up.
            let n = (t.p[1][0] - t.p[0][0]) * (t.p[2][1] - t.p[0][1]) - (t.p[1][1] - t.p[0][1]) * (t.p[2][0] - t.p[0][0]);
            assert!(n > 0.0);
        }
        // Its outline cut where the grid is, on the ground too.
        assert!(meshes[0].edges.len() >= 4);
        for e in &meshes[0].edges {
            assert!((e.b[2] - lat.height(e.b[0] as f64, e.b[1] as f64) - LIFT).abs() < 1e-3);
        }
    }

    #[test]
    fn a_ridge_between_hides_what_is_behind() {
        // A ridge 40 m high 150 m east, flat ground beyond it at 300 m:
        // from 2 m up at x = 0, a point 2 m over the ground beyond is
        // behind it; one 100 m up is seen, as is one before the ridge.
        let g = ground_by(|x| (40.0 - (x - 150.0).abs() * 0.4).max(0.0));
        let eye = [0.0, 0.0, 2.0];
        let over = |x: f32, up: f32| [x, 0.0, g.height(x, 0.0) + up];
        assert!(g.blocks(eye, over(300.0, 2.0)));
        assert!(!g.blocks(eye, over(300.0, 100.0)));
        assert!(!g.blocks(eye, over(60.0, 2.0)));
        // Where the elevation isn't loaded: nothing known to block.
        assert!(!g.blocks([20_000.0, 0.0, -100.0], [21_000.0, 0.0, -100.0]));
    }

    #[test]
    fn the_ground_s_light_is_smooth() {
        // Over a ridge, every triangle meeting at a corner has the same
        // normal there, leaning as the slope does; flat things laid on it
        // carry the same normals.
        let g = ground_by(|x| (40.0 - (x - 150.0).abs() * 0.4).max(0.0));
        let area = Area3d { origin: g.origin, min: [0.0, 0.0], max: [200.0, 200.0], below: false, far: false, relief: false };
        let s = surface(&area, &g, 10.0);
        assert_eq!(s.normals.len(), s.tris.len());
        let mut at: std::collections::HashMap<(i32, i32), [f32; 3]> = std::collections::HashMap::new();
        for (t, ns) in s.tris.iter().zip(&s.normals).take(800) {
            for (q, n) in t.p.iter().zip(ns) {
                let k = (q[0].round() as i32, q[1].round() as i32);
                if let Some(o) = at.insert(k, *n) {
                    assert!((0..3).all(|i| (o[i] - n[i]).abs() < 1e-5), "{k:?}");
                }
            }
        }
        // West of the ridge the ground rises eastwards: normals lean west.
        assert!(at[&(100, 100)][0] < -0.1);
        let flat = Mesh3d { layer: "ground", flat: true, tris: vec![Tri3d { p: [[100.0, 0.0, 0.0], [120.0, 0.0, 0.0], [120.0, 20.0, 0.0]], color: [0; 3], prim: SURFACE, face: Face3d::Plain, under: false, guessed: false }], ..Default::default() };
        let mut meshes = vec![flat];
        apply(&mut meshes, &g, 10.0);
        assert_eq!(meshes[0].normals.len(), meshes[0].tris.len());
        assert!(meshes[0].normals.iter().flatten().all(|n| n[0] < -0.1));
    }

    #[test]
    fn a_tile_s_ground_is_a_grid_facing_up() {
        let g = slope();
        let area = Area3d { origin: g.origin, min: [0.0, 0.0], max: [200.0, 200.0], below: false, far: false, relief: false };
        let s = surface(&area, &g, 10.0);
        // The grid, and skirts round its 80 border segments (4 triangles each).
        assert_eq!(s.tris.len(), 20 * 20 * 2 + 80 * 4);
        for t in &s.tris[..800] {
            let (a, b, c) = (t.p[0], t.p[1], t.p[2]);
            let n = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            assert!(n > 0.0);
        }
    }

    #[test]
    fn cut_pieces_cover_the_polygon_each_on_one_of_the_ground_s_triangles() {
        let tri = vec![[3.0, 2.0], [197.0, 11.0], [90.0, 193.0]];
        let whole = signed_area(&tri);
        for diagonals in [false, true] {
            let pieces = cut(tri.clone(), 10.0, diagonals);
            let sum: f64 = pieces.iter().map(|p| signed_area(p)).sum();
            assert!((sum - whole).abs() < 1e-6, "{sum} {whole}");
            for p in &pieces {
                // Turning as the polygon does.
                assert!(signed_area(p) > 0.0);
                // In one cell, and with diagonals on one side of its own.
                let c = p.iter().fold([0.0, 0.0], |s, q| [s[0] + q[0] / p.len() as f64, s[1] + q[1] / p.len() as f64]);
                let (i, j) = ((c[0] / 10.0).floor(), (c[1] / 10.0).floor());
                let d = (c[0] - c[1]) / 10.0 - (i - j);
                for q in p {
                    assert!(q[0] >= i * 10.0 - 1e-9 && q[0] <= (i + 1.0) * 10.0 + 1e-9 && q[1] >= j * 10.0 - 1e-9 && q[1] <= (j + 1.0) * 10.0 + 1e-9, "{p:?}");
                    if diagonals {
                        let dq = (q[0] - q[1]) / 10.0 - (i - j);
                        assert!(dq * d >= -1e-9, "{p:?} crosses its cell's diagonal");
                    }
                }
            }
        }
    }
}
