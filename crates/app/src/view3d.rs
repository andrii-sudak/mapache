//! The 3D view (ADR 0015): a window with the data around a place in 3D,
//! in layers that the modules on give (`Module::layers_3d`,
//! `Module::meshes`): the buildings module its buildings with their roofs
//! and parts, the 3D view module the ground, water, roads, railways,
//! barriers, trees and named places.
//!
//! The view is made of 200 m tiles around the point looked at (ADR
//! 0016), measured from one origin: the nearest first, a few at a time
//! on other threads, kept in a cache; an edit makes again only the tiles
//! it touched, the old ones shown meanwhile. Far tiles leave out small
//! things and roof shapes. Drag turns the view, right-drag (or ⇧-drag)
//! moves it, scroll zooms; walking, drag looks around and W A S D move.
//! Pointing at something names it in the status line (a building part
//! by its building), a click selects it. Lit from the
//! south-west.

use std::collections::BTreeMap;
use std::time::Instant;

use eframe::egui::{self, pos2, Color32, Pos2, Sense, Vec2};
use mapache_core::geodesy::Flat;
use mapache_core::space::{cross, dot, normal, sub, unit};
use mapache_core::{BBox, LatLon, Prim};
use mapache_editor::module::{Area3d, Edge3d, Face3d, Layer3d, Mesh3d, Tri3d};
use mapache_editor::{ActionCall, Editor};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::{json, Value};

use crate::i18n::{tr, trf};
use crate::view3d_gpu::{rgba, TileId, Vert};

/// A tile's side, in metres.
const TILE: f64 = 200.0;
/// How far (m) tiles are shown around the point looked at: the choices,
/// and the usual one.
pub const REACHES: [u32; 4] = [500, 1000, 2000, 3000];
pub const REACH: u32 = 1000;
/// Beyond this (m), tiles leave out small things and roof shapes; beyond
/// `DISTANT`, railways and every edge too.
const NEAR: f64 = 450.0;
const DISTANT: f64 = 1500.0;
/// What far tiles leave out, and distant ones besides.
const SMALL: &[&str] = &["trees", "barriers", "places"];
const DISTANT_OUT: &[&str] = &["railways"];

/// How much a tile shows: all, less (far), the least (distant).
fn detail(d: f64) -> u8 {
    if d <= NEAR {
        0
    } else if d <= DISTANT {
        1
    } else {
        2
    }
}
/// Tiles being made at once, and how long (ms) a frame may spend copying
/// data for new ones.
const IN_FLIGHT: usize = 6;
const COPY_BUDGET_MS: f64 = 6.0;
/// Tiles kept made besides those shown (the farthest forgotten first).
const KEEP: usize = 200;
/// How long a closed view keeps its tiles and elevation in memory: opened
/// again meanwhile, it shows them at once; later, it makes them again.
const KEPT_CLOSED: std::time::Duration = std::time::Duration::from_secs(60);
/// Beyond this (m) from the origin, the view starts again from a new one.
const ORIGIN_REACH: f32 = 20_000.0;
/// Names shown over places: at most so many, so near (m).
const LABELS: usize = 50;
const LABEL_REACH: f32 = 350.0;
/// Walking: the eye's height and speed (m, m/s).
const EYE: f32 = 1.7;
const WALK_SPEED: f32 = 6.0;

/// Layers in the order they are listed (others after, as modules give them).
const ORDER: &[&str] = &["ground", "water", "roads", "railways", "barriers", "buildings", "trees", "places"];

/// What is selected, in 3D: yellow.
const SELECTED: Color32 = Color32::from_rgb(0xff, 0xdc, 0x00);

/// What the pointer is on in the panels: cyan, as on the map.
const HOVER: Color32 = Color32::from_rgb(0x4f, 0xd8, 0xff);

/// What is drawn with a usual value because it isn't tagged: orange.
const GUESS: Color32 = Color32::from_rgb(0xff, 0x7a, 0x2e);

/// How the view is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    /// Greys only, each kind of thing its own tone (`shade`), lit, with
    /// edges; what is selected, pointed at or guessed is still tinted.
    #[default]
    Shaded,
    /// Everything in its colours (building:colour, roof:colour…), lit.
    Color,
    /// Edges only.
    Wireframe,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Shaded => "shaded",
            Mode::Color => "color",
            Mode::Wireframe => "wireframe",
        }
    }
    fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "shaded" => Mode::Shaded,
            "color" => Mode::Color,
            "wireframe" => Mode::Wireframe,
            _ => return None,
        })
    }
}

/// A piece of imagery on the ground: its texture, its square (metres from
/// the origin: west, south, east, north) and the part of the texture on it.
type GroundPiece = (egui::TextureId, [f32; 4], [[f32; 2]; 2]);

/// A tile's vertices: what lies flat by drawing order, what stands, lines.
/// A tile's vertices: the ground, what lies flat by order, what stands,
/// lines, and what stands that is lit (pointed at or selected) again, to
/// draw over the rest.
type Geometry = (Vec<Vert>, Vec<(i32, Vec<Vert>)>, Vec<Vert>, Vec<Vert>, Vec<Vert>);

/// A tile made.
struct Tile {
    meshes: Vec<Mesh3d>,
    /// How much it shows (`detail`): made again when it comes nearer.
    level: u8,
    /// Out of date (an edit touched it, a setting changed): shown until
    /// made again.
    stale: bool,
    /// What it draws (to recolour it only when one is selected or lit).
    prims: FxHashSet<Prim>,
    /// Its box, to skip it when pointing.
    lo: [f32; 3],
    hi: [f32; 3],
    /// Each building's box: what hides the names behind it.
    blocks: Vec<([f32; 3], [f32; 3])>,
    /// Made anew (its GPU geometry too).
    version: u64,
    /// Laid on the ground's elevation, all of it loaded.
    grounded: bool,
}

impl Tile {
    fn new(mut meshes: Vec<Mesh3d>, level: u8, stale: bool, version: u64, grounded: bool) -> Tile {
        // Distant: no edges (lines too thin to see, many to draw).
        if level >= 2 {
            meshes.iter_mut().for_each(|m| m.edges.clear());
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        let mut prims = FxHashSet::default();
        let mut blocks: FxHashMap<Prim, ([f32; 3], [f32; 3])> = FxHashMap::default();
        for m in meshes.iter().filter(|m| m.layer == "buildings" && !m.flat) {
            for t in m.tris.iter().filter(|t| !t.under) {
                let b = blocks.entry(t.prim).or_insert(([f32::MAX; 3], [f32::MIN; 3]));
                for p in t.p {
                    b.0 = [0, 1, 2].map(|i| b.0[i].min(p[i]));
                    b.1 = [0, 1, 2].map(|i| b.1[i].max(p[i]));
                }
            }
        }
        for m in &meshes {
            for t in &m.tris {
                prims.insert(t.prim);
                for p in t.p {
                    for i in 0..3 {
                        lo[i] = lo[i].min(p[i]);
                        hi[i] = hi[i].max(p[i]);
                    }
                }
            }
        }
        Tile { meshes, level, stale, prims, lo, hi, blocks: blocks.into_values().collect(), version, grounded }
    }
}

/// What F framed in the 3D view, in metres from the origin.
struct Framing {
    lo: [f32; 2],
    hi: [f32; 2],
    sel: FxHashSet<Prim>,
    /// Where it put the camera (target, distance) the last time.
    set: Option<([f32; 3], f32)>,
    /// The tiles it was measured on (which, and how many times made).
    tiles: u64,
    since: Instant,
}

impl Framing {
    /// Lowest and highest points of what it takes in: the selection's
    /// triangles, and the buildings standing on its area (a building's
    /// parts, which are other objects).
    fn heights<'a>(&self, tiles: impl Iterator<Item = &'a Tile>) -> Option<(f32, f32)> {
        let inside = |p: [f32; 3]| (self.lo[0]..=self.hi[0]).contains(&p[0]) && (self.lo[1]..=self.hi[1]).contains(&p[1]);
        let mut z: Option<(f32, f32)> = None;
        let mut add = |a: f32, b: f32| z = Some(z.map_or((a, b), |(lo, hi)| (lo.min(a), hi.max(b))));
        for t in tiles {
            let apart = t.hi[0] < self.lo[0] || t.lo[0] > self.hi[0] || t.hi[1] < self.lo[1] || t.lo[1] > self.hi[1];
            if apart && !self.sel.iter().any(|p| t.prims.contains(p)) {
                continue;
            }
            for (lo, hi) in &t.blocks {
                let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0];
                if inside(mid) {
                    add(lo[2], hi[2]);
                }
            }
            for tri in t.meshes.iter().flat_map(|m| &m.tris).filter(|tri| !tri.under && self.sel.contains(&tri.prim)) {
                for p in tri.p {
                    add(p[2], p[2]);
                }
            }
        }
        z
    }
}

/// A tile being made on other threads.
struct TileJob {
    id: TileId,
    level: u8,
    grounded: bool,
    /// The data or a setting changed since it started.
    outdated: bool,
    rx: std::sync::mpsc::Receiver<Vec<Mesh3d>>,
}

pub struct View3d {
    pub open: bool,
    mode: Mode,
    /// Where metres are counted from (all tiles share it).
    origin: Option<LatLon>,
    tiles: FxHashMap<TileId, Tile>,
    jobs: Vec<TileJob>,
    /// The data the tiles show: (layer uid, generation, steps applied).
    data: Option<(u64, u64, usize)>,
    /// The settings they were made with (below ground, the layers).
    settings: u64,
    /// Tiles shown in the last frame, and since when tiles are being made.
    shown: Vec<TileId>,
    since: Option<Instant>,
    versions: u64,
    /// Camera: turned around the target, looking down at `pitch`.
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: [f32; 3],
    /// The ground's height the target's is measured over (0 with no
    /// elevation): when the ground under it changes, the target moves by
    /// as much, keeping its height above it.
    ground_h: f32,
    /// Where it was opened: `view3d.camera`'s target is measured from
    /// there (a place, not metres: the origin may move on since).
    opened: LatLon,
    /// Walking: where the eye is, and how far up or down it looks.
    walk: bool,
    /// Walking with the pointer on the view (last frame): W A S D are its
    /// (`takes_key`).
    walk_hovered: bool,
    eye: [f32; 3],
    look: f32,
    /// The GPU drawing; each tile's geometry and what it was coloured for.
    gpu: Option<crate::view3d_gpu::Gpu>,
    gpu_tiles: FxHashMap<TileId, u64>,
    /// What the backdrop was made of (its colours, middle and size).
    back_key: Option<u64>,
    /// What F framed, while its height is still being measured (see
    /// [`View3d::look_at`]).
    framing: Option<Framing>,
    /// Objects the pointer is on in the panels.
    hover: Vec<Prim>,
    /// What is under the pointer in the window.
    pointed: Option<Prim>,
    /// Show what is below ground (levels below ground, parts underground,
    /// tunnels).
    below: bool,
    /// Layers turned off or on by id (on unless set).
    layers: BTreeMap<String, bool>,
    /// Go where the 2D map's middle goes, and take it where the view goes.
    follow: bool,
    /// Following: the map's middle and the view's focus when last in step
    /// (which of them moved since says which follows the other).
    followed: Option<(LatLon, [f32; 2])>,
    /// Following, the view moved (walking, dragged): the 2D map's middle
    /// goes here (the app takes it).
    pub map_to: Option<LatLon>,
    /// Tint what is drawn with a usual value (not tagged).
    guessed: bool,
    /// How far (m) it reaches around where it looks (settings.json
    /// `view3d_reach`).
    pub reach: u32,
    /// Shown in the last frame (to tell a reopening).
    was_open: bool,
    /// Closed since then (`KEPT_CLOSED`).
    closed_since: Option<Instant>,
    /// In a window of its own (another screen or desktop, full screen)
    /// rather than inside the main one (settings.json `view3d_window`).
    pub separate: bool,
    /// Inside Mapache's window, filling `room` (below the top bar, above
    /// the status bar); again, back as it was.
    pub maximized: bool,
    pub room: egui::Rect,
    /// That window's place: left, top (outside), width, height (inside),
    /// in points (`view3d_window_rect`).
    pub window_rect: Option<[f32; 4]>,
    /// Where its window opened this time (moving it doesn't ask again).
    window_start: Option<Option<[f32; 4]>>,
    /// Always inside the main window (scripted screenshots see only it).
    embed_only: bool,
    /// Pointing at things names and lights them, a click selects them;
    /// off, the pointer only moves the view.
    select: bool,
    /// The map's imagery on the ground (instead of the Ground and Water
    /// layers), and what the GPU's ground was made from.
    imagery: bool,
    /// Laid this frame: asked for, an imagery layer shown on the map, and
    /// a GPU to draw it (what `drawn` goes by).
    imagery_laid: bool,
    ground_key: Option<u64>,
    /// The ground's elevation (AWS Terrain Tiles): asked for, the loader,
    /// the elevation at the origin (heights are measured from it) and the
    /// loader's version the tiles were checked against.
    relief: bool,
    /// Where elevation comes from (Terrain Tiles, or Spain's IGN MDT).
    terrain_source: crate::terrain::Source,
    terrain: Option<crate::terrain::Terrain>,
    datum: Option<f32>,
    terrain_seen: u64,
    /// The data is of real places (ADR 0027): elsewhere no elevation is
    /// asked for, the ground is flat.
    earth: bool,
}

impl Default for View3d {
    fn default() -> Self {
        View3d {
            open: false,
            // Test hook: MAPACHE_3D_MODE=color|wireframe.
            mode: std::env::var("MAPACHE_3D_MODE").ok().and_then(|m| Mode::parse(&m)).unwrap_or_default(),
            origin: None,
            tiles: Default::default(),
            jobs: Vec::new(),
            data: None,
            settings: 0,
            shown: Vec::new(),
            since: None,
            versions: 0,
            yaw: 0.6,
            pitch: 0.55,
            dist: 350.0,
            target: [0.0; 3],
            ground_h: 0.0,
            opened: LatLon::default(),
            walk: false,
            walk_hovered: false,
            eye: [0.0, 0.0, EYE],
            look: 0.0,
            gpu: None,
            gpu_tiles: Default::default(),
            back_key: None,
            framing: None,
            hover: Vec::new(),
            pointed: None,
            below: std::env::var("MAPACHE_3D_BELOW").is_ok_and(|v| !v.is_empty()),
            // Test hook: MAPACHE_3D_LAYERS=roads,trees (only those on).
            layers: std::env::var("MAPACHE_3D_LAYERS").map(|v| ORDER.iter().map(|&id| (id.to_string(), v.split(',').any(|x| x.trim() == id))).collect()).unwrap_or_default(),
            // Test hooks: MAPACHE_3D_FOLLOW=1, MAPACHE_3D_GUESSED=1.
            follow: std::env::var("MAPACHE_3D_FOLLOW").is_ok_and(|v| !v.is_empty()),
            followed: None,
            map_to: None,
            guessed: std::env::var("MAPACHE_3D_GUESSED").is_ok_and(|v| !v.is_empty()),
            reach: REACH,
            // Test hook: MAPACHE_3D_IMAGERY=1.
            imagery: std::env::var("MAPACHE_3D_IMAGERY").is_ok_and(|v| !v.is_empty()),
            imagery_laid: false,
            ground_key: None,
            was_open: false,
            closed_since: None,
            separate: false,
            maximized: false,
            room: egui::Rect::NOTHING,
            window_rect: None,
            window_start: None,
            embed_only: std::env::var_os("MAPACHE_SCREENSHOT").is_some(),
            select: true,
            // Test hook: MAPACHE_3D_TERRAIN=1.
            relief: std::env::var("MAPACHE_3D_TERRAIN").is_ok_and(|v| !v.is_empty()),
            // Test hook: MAPACHE_3D_TERRAIN_SOURCE=ign.
            terrain_source: std::env::var("MAPACHE_3D_TERRAIN_SOURCE").ok().and_then(|v| crate::terrain::Source::parse(&v)).unwrap_or_default(),
            terrain: None,
            datum: None,
            terrain_seen: 0,
            earth: true,
        }
    }
}

/// The layers as listed: the usual ones in their order, then others.
fn listed(mut layers: Vec<Layer3d>) -> Vec<Layer3d> {
    layers.sort_by_key(|l| ORDER.iter().position(|&o| o == l.id).unwrap_or(ORDER.len()));
    layers
}

/// Metres east and north of `o`, by the frame the modules' meshes and
/// the terrain use (`Area3d::frame`), so the camera and imagery agree.
fn local(o: LatLon, p: LatLon) -> [f32; 2] {
    Flat::new(o).to_xy(p).map(|v| v as f32)
}

/// The place `m` metres east and north of `o`.
fn place(o: LatLon, m: [f32; 2]) -> LatLon {
    Flat::new(o).to_map(m.map(f64::from))
}

/// The tile holding a point (metres from the origin), and its square.
/// Where the light comes from (above, the north-west).
const LIGHT: [f32; 3] = [-0.45, -0.6, 0.65];

fn tile_of(p: [f64; 2]) -> TileId {
    ((p[0] / TILE).floor() as i32, (p[1] / TILE).floor() as i32)
}
fn square(id: TileId) -> ([f64; 2], [f64; 2]) {
    let min = [id.0 as f64 * TILE, id.1 as f64 * TILE];
    (min, [min[0] + TILE, min[1] + TILE])
}

/// How far a tile's middle is from `f` (metres): which to load first, at
/// what detail, and which to let go.
fn tile_distance(id: TileId, f: [f32; 2]) -> f64 {
    let (min, _) = square(id);
    (min[0] + TILE / 2.0 - f[0] as f64).hypot(min[1] + TILE / 2.0 - f[1] as f64)
}

impl View3d {
    /// Open looking at this place.
    pub fn show_at(&mut self, at: LatLon) {
        self.open = true;
        self.place_origin(at);
        let o = self.origin.expect("an origin");
        let t = local(o, at);
        self.opened = at;
        self.place_target(t, 0.0);
        self.eye = [t[0], t[1], self.ground_h + EYE];
        (self.yaw, self.pitch, self.dist) = (0.6, 0.55, 350.0);
        // Test hook: MAPACHE_3D_CAMERA=yaw,pitch,dist (radians, meters).
        if let Ok(v) = std::env::var("MAPACHE_3D_CAMERA") {
            if let Some([yaw, pitch, dist]) = crate::debug::numbers::<f32, 3>(&v) {
                (self.yaw, self.pitch, self.dist) = (yaw, pitch, dist);
            }
        }
    }

    /// The origin near `at`: kept while it is near enough (its tiles too),
    /// else a new one there.
    fn place_origin(&mut self, at: LatLon) {
        let near = self.origin.is_some_and(|o| {
            let d = local(o, at);
            d[0].hypot(d[1]) < ORIGIN_REACH
        });
        if !near {
            self.origin = Some(at);
            self.forget();
        }
    }

    /// Every tile forgotten (another place, other data).
    fn forget(&mut self) {
        self.datum = None;
        self.tiles.clear();
        self.jobs.clear();
        self.gpu_tiles.clear();
        if let Some(g) = self.gpu.as_mut() {
            g.tiles_clear();
        }
    }

    /// Closed: what it made and loaded is let go once it has been closed
    /// `KEPT_CLOSED`; the time left until then, if any.
    fn closed(&mut self, now: Instant) -> Option<std::time::Duration> {
        let since = *self.closed_since.get_or_insert(now);
        let left = KEPT_CLOSED.saturating_sub(now - since);
        if !left.is_zero() {
            return Some(left);
        }
        if !self.tiles.is_empty() || !self.jobs.is_empty() {
            self.forget();
        }
        if let Some(t) = self.terrain.as_mut() {
            t.release();
        }
        None
    }

    fn layer_on(&self, id: &str) -> bool {
        self.layers.get(id).copied().unwrap_or(true)
    }

    /// A layer's meshes drawn as they are, and so pointed at: on, and not
    /// the terrain (its surface is drawn apart) nor the areas the imagery
    /// lies in place of.
    fn drawn(&self, id: &str) -> bool {
        self.layer_on(id) && id != "terrain" && !(self.imagery_laid && matches!(id, "ground" | "water"))
    }

    /// Turn a layer on or off.
    pub fn set_layer(&mut self, id: &str, on: bool) {
        self.layers.insert(id.to_string(), on);
    }

    /// Where the view looks, on the ground (metres from the origin).
    fn focus(&self) -> [f32; 2] {
        if self.walk { [self.eye[0], self.eye[1]] } else { [self.target[0], self.target[1]] }
    }

    fn set_focus(&mut self, p: [f32; 2]) {
        if self.walk {
            (self.eye[0], self.eye[1]) = (p[0], p[1]);
        } else {
            (self.target[0], self.target[1]) = (p[0], p[1]);
        }
    }

    /// Walk at eye height from where the view looks, or stop walking and
    /// look down at where the eye was.
    fn set_walk(&mut self, on: bool) {
        if on == self.walk {
            return;
        }
        if on {
            self.eye = [self.target[0], self.target[1], self.ground_at([self.target[0], self.target[1]]) + EYE];
            self.look = 0.0;
        } else {
            let (s, c) = self.yaw.sin_cos();
            self.place_target([self.eye[0] - s * 25.0, self.eye[1] + c * 25.0], 0.0);
            (self.pitch, self.dist) = (0.5, 80.0);
        }
        self.walk = on;
    }

    /// What a `view3d.*` action asked for (`Event::Show`); `here` is
    /// where it opens when the action named no place.
    pub fn apply(&mut self, action: &str, v: &Value, here: LatLon) {
        match action {
            "view3d.open" => {
                let at = v["at"].as_array().and_then(|a| LatLon::checked(a.first()?.as_f64()?, a.get(1)?.as_f64()?)).unwrap_or(here);
                self.show_at(at);
            }
            "view3d.camera" => {
                let f = |k: &str| v[k].as_f64().map(|x| x as f32);
                self.yaw = f("yaw").unwrap_or(self.yaw);
                self.pitch = f("pitch").unwrap_or(self.pitch);
                self.dist = f("dist").unwrap_or(self.dist);
                if let Some((t, o)) = v["target"].as_array().filter(|t| t.len() == 3).zip(self.origin) {
                    let t = [0, 1, 2].map(|i| t[i].as_f64().unwrap_or(0.0) as f32);
                    let at = local(o, self.opened);
                    self.target = [at[0] + t[0], at[1] + t[1], t[2]];
                    self.ground_h = self.ground_at([self.target[0], self.target[1]]);
                }
            }
            "view3d.layers" => {
                for (k, on) in v.as_object().into_iter().flatten() {
                    self.set_layer(k, on.as_bool().unwrap_or(true));
                }
            }
            "view3d.mode" => {
                if let Some(m) = v["mode"].as_str().and_then(Mode::parse) {
                    self.mode = m;
                }
            }
            "view3d.options" => {
                let set = |k: &str, to: &mut bool| {
                    if let Some(b) = v[k].as_bool() {
                        *to = b;
                    }
                };
                set("below", &mut self.below);
                set("follow", &mut self.follow);
                set("guessed", &mut self.guessed);
                if let Some(w) = v["walk"].as_bool() {
                    self.set_walk(w);
                }
                if let Some(r) = v["reach"].as_u64() {
                    self.reach = r as u32;
                }
                if let Some(b) = v["imagery"].as_bool() {
                    self.imagery = b;
                }
                if let Some(b) = v["terrain"].as_bool() {
                    self.relief = b;
                }
                if let Some(b) = v["select"].as_bool() {
                    self.select = b;
                }
                if let Some(b) = v["maximized"].as_bool() {
                    self.maximized = b;
                }
                if let Some(s) = v["terrain_source"].as_str().and_then(crate::terrain::Source::parse) {
                    self.terrain_source = s;
                }
            }
            _ => {}
        }
    }

    /// Look at this area (the selection, `sel`, framed with F): the view
    /// turns to it, nearer or farther to take it in, its height too (a
    /// tower whole, not cut at the top). The height comes from the tiles
    /// shown: measured again each frame while tiles are still coming,
    /// until the camera is moved.
    pub fn look_at(&mut self, b: &BBox, sel: &[Prim]) {
        if !self.open {
            return;
        }
        self.place_origin(b.center());
        let o = self.origin.expect("an origin");
        let (lo, hi) = (local(o, b.min), local(o, b.max));
        if self.walk {
            self.set_walk(false);
        }
        let mut f = Framing { lo: [lo[0], lo[1]], hi: [hi[0], hi[1]], sel: sel.iter().copied().collect(), set: None, tiles: 0, since: Instant::now() };
        self.frame(&mut f);
        self.framing = Some(f);
    }

    /// The camera on a framing: at the middle of what it takes in, as far
    /// as its size asks.
    fn frame(&mut self, f: &mut Framing) {
        f.tiles = self.shown_key();
        let (z0, z1) = f.heights(self.shown.iter().filter_map(|id| self.tiles.get(id))).unwrap_or((0.0, 10.0));
        let size = (f.hi[0] - f.lo[0]).hypot(f.hi[1] - f.lo[1]).hypot(z1 - z0);
        // (The tiles' heights stand on the ground already.)
        self.target = [(f.lo[0] + f.hi[0]) / 2.0, (f.lo[1] + f.hi[1]) / 2.0, (z0 + z1) / 2.0];
        self.ground_h = self.ground_at([self.target[0], self.target[1]]);
        self.dist = (size * 2.2).clamp(30.0, 2000.0);
        f.set = Some((self.target, self.dist));
    }

    /// A framing measured again (tiles came in): kept while the camera
    /// stays where it put it, for some seconds.
    fn reframe(&mut self) {
        let Some(mut f) = self.framing.take() else { return };
        if f.set != Some((self.target, self.dist)) || f.since.elapsed().as_secs() > 10 || self.walk {
            return;
        }
        if f.tiles != self.shown_key() {
            self.frame(&mut f);
        }
        self.framing = Some(f);
    }

    /// Which tiles are shown and how many times each was made, in a number
    /// that changes when they do.
    fn shown_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = rustc_hash::FxHasher::default();
        for id in &self.shown {
            id.hash(&mut h);
            self.tiles.get(id).map(|t| t.version).hash(&mut h);
        }
        h.finish()
    }

    /// Where it looks from, to keep in a session (when open).
    pub fn state(&self) -> Option<crate::session::View3dState> {
        let o = self.origin.filter(|_| self.open)?;
        let at = place(o, self.focus());
        let target = [0.0, 0.0, self.target[2]];
        let lift = Some(self.target[2] - self.ground_h);
        Some(crate::session::View3dState { lift, center: (at.lat(), at.lon()), yaw: self.yaw, pitch: self.pitch, dist: self.dist, target, mode: self.mode.name().into(), below: self.below, layers: self.layers.clone(), follow: self.follow, guessed: self.guessed, walk: self.walk, look: self.look, imagery: self.imagery, terrain: self.relief, terrain_source: self.terrain_source.name().into(), no_select: !self.select })
    }

    /// Open again as a session kept it.
    pub fn restore(&mut self, s: &crate::session::View3dState) {
        self.show_at(LatLon::from_degrees(s.center.0, s.center.1));
        (self.yaw, self.pitch, self.dist) = (s.yaw, s.pitch, s.dist);
        // Sessions kept before it had the height above the ground only
        // without elevation (with it the target was on the ground).
        let lift = s.lift.unwrap_or(if s.terrain { 0.0 } else { s.target[2] });
        self.target[2] = self.ground_h + lift;
        self.mode = Mode::parse(&s.mode).unwrap_or_default();
        self.below = s.below;
        self.layers = s.layers.clone();
        (self.follow, self.guessed) = (s.follow, s.guessed);
        self.set_walk(s.walk);
        self.look = s.look;
        self.imagery = s.imagery;
        self.relief = s.terrain;
        self.select = !s.no_select;
        self.terrain_source = crate::terrain::Source::parse(&s.terrain_source).unwrap_or_default();
    }

    /// Tiles still being made (screenshots wait for them).
    pub fn busy(&self) -> bool {
        self.open && (!self.jobs.is_empty() || self.since.is_some() || (self.relief_on() && self.terrain.as_ref().is_some_and(|t| t.busy())))
    }

    /// Elevation is on, and the data is of real places.
    fn relief_on(&self) -> bool {
        self.relief && self.earth
    }

    /// The ground's heights, when elevation is on and known here.
    fn ground(&self) -> Option<crate::terrain::Ground> {
        let (t, o, datum) = (self.terrain.as_ref().filter(|_| self.relief_on())?, self.origin?, self.datum?);
        Some(crate::terrain::Ground { sampler: t.sampler(), origin: o, datum })
    }

    /// Elevation asked for around where the view looks; what came lays
    /// the tiles under it on the ground again; the camera kept over it.
    fn follow_terrain(&mut self, ctx: &egui::Context) {
        if !self.relief_on() {
            // Back on the flat ground.
            self.settle(0.0);
            return;
        }
        let Some(o) = self.origin else { return };
        let f = self.focus();
        // As far as any tile shown reaches (its centre up to reach + ¾
        // tile, its corner half a tile on), and the 30 m a tile's copy
        // looks around itself.
        let r = self.reach as f32 + 1.25 * TILE as f32 + 30.0;
        let b = BBox::around([place(o, [f[0] - r, f[1] - r]), place(o, [f[0] + r, f[1] + r])]);
        let t = self.terrain.get_or_insert_with(|| crate::terrain::Terrain::new(ctx.clone()));
        // Another source: its heights differ, measured again from the origin.
        if t.source != self.terrain_source {
            t.set_source(self.terrain_source);
            self.datum = None;
        }
        // The origin's ground too while its height isn't known: it is
        // what heights are measured from (the view may be far from it).
        let boxes = [b, BBox::point(o)];
        t.want(&boxes[..if self.datum.is_none() { 2 } else { 1 }]);
        t.receive();
        let (s, version, late) = (t.sampler(), t.version, std::mem::take(&mut t.late));
        if self.datum.is_none()
            && let Some(e) = s.elevation(o)
        {
            self.datum = Some(e);
            // Made flat before: laid on the ground now.
            self.all_stale();
        }
        if version != self.terrain_seen {
            self.terrain_seen = version;
            self.reground(o, &s, &late);
        }
        if let Some(g) = self.ground() {
            self.settle(g.height(f[0], f[1]));
        }
    }

    /// The ground under the camera is at `h` now: the eye at eye height on
    /// it, or the target as high above it as it was (a framing kept).
    fn settle(&mut self, h: f32) {
        if self.walk {
            self.eye[2] = h + EYE;
        } else if h != self.ground_h {
            let was = (self.target, self.dist);
            self.target[2] += h - self.ground_h;
            if let Some(f) = self.framing.as_mut().filter(|f| f.set == Some(was)) {
                f.set = Some((self.target, self.dist));
            }
        }
        self.ground_h = h;
    }

    /// The ground's height here (0 with no elevation, or none known yet).
    fn ground_at(&self, p: [f32; 2]) -> f32 {
        self.ground().map_or(0.0, |g| g.height(p[0], p[1]))
    }

    /// The target at `p`, `lift` above the ground there.
    fn place_target(&mut self, p: [f32; 2], lift: f32) {
        self.ground_h = self.ground_at(p);
        self.target = [p[0], p[1], self.ground_h + lift];
    }

    /// The meshes of the tiles shown, of the layers on.
    fn shown_meshes(&self) -> impl Iterator<Item = &Mesh3d> {
        self.shown.iter().filter_map(|id| self.tiles.get(id)).flat_map(|t| &t.meshes).filter(|m| self.layer_on(m.layer))
    }

    /// `view3d.export`'s params for what the view shows: where it looks,
    /// how far it reaches, the layers on (the terrain too when on), below
    /// ground, and the terrain's source.
    fn export_params(&self, layers: &[Layer3d], path: &str) -> Value {
        let at = self.origin.map(|o| place(o, self.focus()));
        let mut ids: Vec<&str> = layers.iter().filter(|l| self.layer_on(l.id)).map(|l| l.id).collect();
        let terrain = self.relief_on().then(|| self.terrain_source.name());
        if terrain.is_some() {
            ids.push("terrain");
        }
        let mut p = json!({ "path": path, "reach": self.reach, "layers": ids, "below": self.below });
        if let Some(at) = at {
            p["at"] = json!([at.lat(), at.lon()]);
        }
        if let Some(t) = terrain {
            p["terrain"] = json!(t);
        }
        p
    }

    /// Following the map, both ways (issue #49): the map moved, the view
    /// looks at its middle; the view moved (walking, dragged), the map's
    /// middle goes where it looks (`map_to`).
    fn follow_map(&mut self, map: LatLon) {
        if !self.follow || !self.open {
            self.followed = None;
            return;
        }
        // Closer than this, it didn't move (the map's middle comes back
        // through its own projection, a hair off).
        const STILL: f32 = 0.05;
        let apart = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) > STILL;
        let o = self.origin;
        let map_moved = match (self.followed, o) {
            (Some((m, _)), Some(o)) => apart(local(o, m), local(o, map)),
            _ => true,
        };
        let at = match (self.followed, o) {
            (Some((_, f)), Some(o)) if !map_moved && apart(f, self.focus()) => {
                let at = place(o, self.focus());
                self.map_to = Some(at);
                at
            }
            _ if map_moved => map,
            _ => return,
        };
        self.place_origin(at);
        let o = self.origin.expect("an origin");
        self.set_focus(local(o, at));
        self.followed = Some((at, self.focus()));
    }

    /// The data changed: what it touched made again (all of it when
    /// that can't be told: a download, another layer…).
    fn follow_data(&mut self, l: &mapache_editor::Layer) {
        let now = (l.uid, l.ds.generation(), l.history.len_done());
        let Some(was) = self.data.replace(now) else { return };
        if was == now {
            return;
        }
        if was.0 != now.0 {
            self.forget();
            return;
        }
        let steps = now.2 as i64 - was.2 as i64;
        let (prims, places) = match steps {
            0 => {
                self.all_stale();
                return;
            }
            k if k > 0 => l.history.recent_changes(k as usize, true),
            k => l.history.recent_changes((-k) as usize, false),
        };
        let Some(o) = self.origin else { return };
        let ds = &l.ds;
        let mut b = BBox::EMPTY;
        // Deleted ones too: where they were must be redrawn.
        let add = |p: Prim, b: &mut BBox| b.union(&ds.bbox_of_any(&[p]));
        let mut dirty: Vec<BBox> = Vec::new();
        for &p in &prims {
            let mut one = BBox::EMPTY;
            add(p, &mut one);
            // A node: the ways through it; it and those: the relations
            // holding them that shapes are drawn from (an area's rings, a
            // building's parts), with their members. Not a bus route or a
            // boundary: nothing here is drawn from them, and they reach far.
            let mut holders = vec![p];
            if let Prim::Node(n) = p {
                for w in ds.ways_of(n) {
                    add(Prim::Way(w), &mut one);
                    holders.push(Prim::Way(w));
                }
            }
            for h in holders {
                for &r in ds.relations_of(h).iter().filter(|&&r| shapes(ds, r)) {
                    for m in &ds.relation(r).members {
                        add(m.prim, &mut one);
                    }
                }
            }
            if let Prim::Relation(r) = p {
                for m in &ds.relation(r).members {
                    add(m.prim, &mut one);
                }
            }
            if !one.is_empty() {
                dirty.push(one);
            }
        }
        for &c in &places {
            b.extend(c);
        }
        if !b.is_empty() {
            dirty.push(b);
        }
        // Tiles under each box (and a little around: a road's width).
        let margin = 30.0;
        let mut ids: FxHashSet<TileId> = FxHashSet::default();
        for bb in dirty {
            let (lo, hi) = (local(o, bb.min), local(o, bb.max));
            let (a, z) = (tile_of([(lo[0] - margin) as f64, (lo[1] - margin) as f64]), tile_of([(hi[0] + margin) as f64, (hi[1] + margin) as f64]));
            if (z.0 - a.0 + 1) as i64 * (z.1 - a.1 + 1) as i64 > 2000 {
                self.all_stale();
                return;
            }
            for i in a.0..=z.0 {
                for j in a.1..=z.1 {
                    ids.insert((i, j));
                }
            }
        }
        for id in ids {
            if let Some(t) = self.tiles.get_mut(&id) {
                t.stale = true;
            }
            for j in self.jobs.iter_mut().filter(|j| j.id == id) {
                j.outdated = true;
            }
        }
    }

    /// Elevation came: the tiles it lays on the ground made again — those
    /// made flat where it now covers, and any under heights that came
    /// late — and those being made too (with the heights there were when
    /// they started).
    fn reground(&mut self, o: LatLon, s: &crate::terrain::Sampler, late: &[BBox]) {
        let changed = |id: TileId, grounded: bool| {
            let (min, max) = square(id);
            let b = Area3d { origin: o, min, max, below: false, far: false, relief: false }.bbox(30.0);
            (!grounded && s.covers(&b)) || late.iter().any(|l| l.intersects(&b))
        };
        for (id, tile) in self.tiles.iter_mut() {
            if changed(*id, tile.grounded) {
                tile.stale = true;
            }
        }
        for j in self.jobs.iter_mut() {
            if changed(j.id, j.grounded) {
                j.outdated = true;
            }
        }
    }

    fn all_stale(&mut self) {
        self.tiles.values_mut().for_each(|t| t.stale = true);
        self.jobs.iter_mut().for_each(|j| j.outdated = true);
    }

    /// Tiles made: kept. Then the tiles around the focus that are missing,
    /// stale or too coarse for where they are now, nearest first, started
    /// while a frame's copying time lasts.
    fn make_tiles(&mut self, ctx: &egui::Context, editor: &Editor) {
        let mut i = 0;
        while i < self.jobs.len() {
            match self.jobs[i].rx.try_recv() {
                Ok(meshes) => {
                    let j = self.jobs.swap_remove(i);
                    self.versions += 1;
                    self.tiles.insert(j.id, Tile::new(meshes, j.level, j.outdated, self.versions, j.grounded));
                }
                // A module's thread failed: not tried again until it is stale.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let j = self.jobs.swap_remove(i);
                    self.versions += 1;
                    self.tiles.insert(j.id, Tile::new(Vec::new(), j.level, false, self.versions, j.grounded));
                }
                Err(_) => i += 1,
            }
        }
        let Some(o) = self.origin else { return };
        let f = self.focus();
        let reach = self.reach as f64 + TILE * 0.75;
        let (a, z) = (tile_of([(f[0] as f64) - reach, (f[1] as f64) - reach]), tile_of([(f[0] as f64) + reach, (f[1] as f64) + reach]));
        let mut wanted: Vec<(f64, TileId, u8)> = Vec::new();
        for x in a.0..=z.0 {
            for y in a.1..=z.1 {
                let d = tile_distance((x, y), f);
                if d <= reach {
                    wanted.push((d, (x, y), detail(d)));
                }
            }
        }
        wanted.sort_by(|p, q| p.0.total_cmp(&q.0));
        self.shown = wanted.iter().map(|w| w.1).filter(|id| self.tiles.contains_key(id)).collect();
        let need: Vec<(TileId, u8)> = wanted
            .iter()
            .filter(|(_, id, level)| !self.jobs.iter().any(|j| j.id == *id) && self.tiles.get(id).is_none_or(|t| t.stale || t.level > *level))
            .map(|(_, id, level)| (*id, *level))
            .collect();
        self.since = if need.is_empty() && self.jobs.is_empty() { None } else { self.since.or(Some(Instant::now())) };
        let t0 = Instant::now();
        for (id, level) in need {
            if self.jobs.len() >= IN_FLIGHT || t0.elapsed().as_secs_f64() * 1000.0 > COPY_BUDGET_MS {
                break;
            }
            let (min, max) = square(id);
            let ground = self.ground();
            let area = Area3d { origin: o, min, max, below: self.below, far: level > 0, relief: ground.is_some() };
            let left_out = |l: &str| (level > 0 && SMALL.contains(&l)) || (level > 1 && DISTANT_OUT.contains(&l));
            let jobs = editor.mesh_jobs(&area, |l| self.layer_on(l) && !left_out(l));
            let grounded = ground.as_ref().is_some_and(|g| g.sampler.covers(&area.bbox(30.0)));
            let step = crate::terrain::step_for(level);
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                // A module's job that fails leaves its layer out.
                let meshes: Vec<Mesh3d> = std::thread::scope(|s| {
                    let handles: Vec<_> = jobs.into_iter().map(|j| s.spawn(j)).collect();
                    handles.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
                });
                let mut meshes = meshes;
                if let Some(g) = ground {
                    crate::terrain::apply(&mut meshes, &g, step);
                    meshes.push(crate::terrain::surface(&area, &g, step));
                }
                if tx.send(meshes).is_ok() {
                    ctx2.request_repaint();
                }
            });
            self.jobs.push(TileJob { id, level, grounded, outdated: false, rx });
        }
        // Too many kept: the farthest that aren't shown go.
        let keep = self.shown.len().max(wanted.len()) + KEEP;
        if self.tiles.len() > keep {
            let mut far: Vec<(f64, TileId)> = self.tiles.keys().filter(|id| !self.shown.contains(id)).map(|&id| (tile_distance(id, f), id)).collect();
            far.sort_by(|p, q| q.0.total_cmp(&p.0));
            for (_, id) in far.into_iter().take(self.tiles.len() - keep) {
                self.tiles.remove(&id);
                self.gpu_tiles.remove(&id);
                if let Some(g) = self.gpu.as_mut() {
                    g.drop_tile(id);
                }
            }
        }
        if !self.jobs.is_empty() || self.since.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// The window; returns calls to run (selecting what was clicked).
    /// `hover`: objects the pointer is on in the panels (lit in cyan);
    /// `map`: the 2D map's middle (followed when asked).
    /// `imagery`: the map's, laid on the ground when asked.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(&mut self, ctx: &egui::Context, editor: &Editor, rs: Option<&egui_wgpu::RenderState>, hover: &[Prim], map: LatLon, imagery: &mut crate::imagery::Imagery) -> Vec<ActionCall> {
        // What the panels point at, and what is under the pointer here:
        // lit (a building with parts through its parts).
        let mut lit: Vec<Prim> = hover.to_vec();
        lit.extend(self.pointed);
        if let Some(l) = editor.layer() {
            lit = with_parts(&l.ds, &lit);
        }
        if self.hover != lit {
            self.hover = lit;
            ctx.request_repaint();
        }
        let mut out = Vec::new();
        self.earth = editor.on_earth();
        if self.open {
            self.reframe();
        }
        if !self.open {
            // Closed: its GPU textures and buffers go (the pipelines are small).
            if let (Some(gpu), Some(rs)) = (self.gpu.as_mut(), rs) {
                gpu.release(rs);
                self.gpu_tiles.clear();
                self.back_key = None;
                self.ground_key = None;
            }
            self.was_open = false;
            if let Some(left) = self.closed(Instant::now()) {
                ctx.request_repaint_after(left);
            }
            return out;
        }
        self.closed_since = None;
        // No data open: shown all the same, over an empty layer of its own
        // (the ground, and the terrain and imagery when on), as an area
        // with nothing downloaded is.
        thread_local! {
            static BLANK: &'static mapache_editor::Layer = Box::leak(Box::new(mapache_editor::Layer::new("", mapache_core::DataSet::new(), None)));
        }
        let l = editor.layer().unwrap_or_else(|| BLANK.with(|b| *b));
        // Open again: what changed meanwhile can't be told step by step
        // (the history went back and forth unseen), so every tile kept is
        // made again if the data moved on (shown until then).
        if !std::mem::replace(&mut self.was_open, true) {
            if self.data.is_some_and(|d| d.0 == l.uid && d.1 != l.ds.generation()) {
                self.all_stale();
            }
            if self.data.is_some_and(|d| d.0 == l.uid) {
                self.data = Some((l.uid, l.ds.generation(), l.history.len_done()));
            }
        }
        self.follow_map(map);
        self.follow_data(l);
        self.follow_terrain(ctx);
        let layers = listed(editor.layers_3d());
        let settings = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for x in &layers {
                (x.id, x.fallback, self.layer_on(x.id)).hash(&mut h);
            }
            self.below.hash(&mut h);
            self.relief_on().hash(&mut h);
            self.terrain_source.hash(&mut h);
            h.finish()
        };
        if settings != self.settings {
            self.settings = settings;
            self.all_stale();
        }
        self.make_tiles(ctx, editor);
        // In a window of its own when asked (it can go to another screen
        // or desktop, or full screen), else inside the main one.
        if self.separate && !self.embed_only && !ctx.embed_viewports() {
            let start = *self.window_start.get_or_insert(self.window_rect);
            let builder = egui::ViewportBuilder::default().with_title(tr("3D view")).with_min_inner_size([480.0, 320.0]);
            let builder = match start {
                Some(r) => builder.with_position([r[0], r[1]]).with_inner_size([r[2], r[3]]),
                None => builder.with_inner_size([1000.0, 700.0]),
            };
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("view3d"), builder, |ui, _| {
                egui::CentralPanel::default().show(ui, |ui| self.contents(ui, &layers, l, rs, imagery, &mut out));
                let (close, whole, outer, inner) = ui.input(|i| {
                    let v = i.viewport();
                    (v.close_requested(), v.fullscreen == Some(true) || v.maximized == Some(true), v.outer_rect, v.inner_rect)
                });
                if close {
                    self.open = false;
                }
                // Where it is, unless it fills the screen.
                if let (false, Some(o), Some(i)) = (whole, outer, inner) {
                    self.window_rect = Some([o.min.x, o.min.y, i.width(), i.height()]);
                }
            });
        } else {
            self.window_start = None;
            let mut open = true;
            // Maximized: another window (id) filling the room, so the one
            // it was keeps its place and size to go back to.
            let id = egui::Id::unique("view3d");
            let max = self.maximized && self.room.is_positive();
            // Its own title bar: maximize beside close, as the system's.
            // Maximized, it fills its room (not placed as windows are).
            let w = if max { egui::Window::new(tr("3D view")).id(id.with("max")).frame(crate::theme::window_frame(&ctx.global_style())) } else { crate::theme::plain_window(ctx, tr("3D view"), id) }.title_bar(false).collapsible(false);
            let w = if max { w.fixed_rect(self.room) } else { w.default_size([1000.0, 640.0]) };
            w.show(ctx, |ui| {
                crate::theme::window_bar(ui, &crate::icons::with("box", tr("3D view")), &mut self.maximized, &mut open);
                self.contents(ui, &layers, l, rs, imagery, &mut out);
            });
            if !open {
                self.open = false;
            }
        }
        if !self.open {
            self.window_start = None;
        }
        out
    }

    /// The window's contents: its bar, notes and the view.
    #[allow(clippy::too_many_arguments)]
    fn contents(&mut self, ui: &mut egui::Ui, layers: &[Layer3d], l: &mapache_editor::Layer, rs: Option<&egui_wgpu::RenderState>, imagery: &mut crate::imagery::Imagery, out: &mut Vec<ActionCall>) {
        // The bar, in groups: how it is drawn; what is drawn and how far;
        // how the pointer and the view behave; then, on the right, what
        // takes it elsewhere.
        let right_w = ui.data(|d| d.get_temp::<f32>(egui::Id::unique("view3d_bar_right"))).unwrap_or(240.0);
        let mut wrapped = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
            for (m, icon, name) in [(Mode::Shaded, "box", tr("Shaded")), (Mode::Color, "palette", tr("Colour")), (Mode::Wireframe, "scan", tr("Wireframe"))] {
                if ui.add(egui::Button::selectable(self.mode == m, crate::icons::with(icon, name))).clicked() {
                    self.mode = m;
                }
            }
            ui.separator();
            ui.menu_button(crate::icons::with("layers", tr("Layers")), |ui| {
                for x in layers {
                    let mut on = self.layer_on(x.id);
                    if ui.checkbox(&mut on, tr(x.name)).changed() {
                        self.set_layer(x.id, on);
                    }
                }
                ui.separator();
                ui.checkbox(&mut self.below, tr("Below ground")).on_hover_text(tr("Levels below ground, parts underground and tunnels, under the ground"));
                ui.add_enabled_ui(imagery.has_visible(), |ui| {
                    ui.checkbox(&mut self.imagery, tr("Imagery on the ground")).on_hover_text(tr("The map's top imagery under the 3D view, in place of the Ground and Water layers")).on_disabled_hover_text(tr("Show an imagery layer on the map first"));
                });
                ui.add_enabled_ui(self.earth, |ui| {
                    ui.checkbox(&mut self.relief, tr("Terrain")).on_hover_text(tr("The ground's elevation, downloaded while on")).on_disabled_hover_text(tr("Elevation is only for real places. This map has none, so its ground is flat"));
                });
                ui.add_enabled_ui(self.relief_on(), |ui| {
                    ui.indent("terrain_source", |ui| {
                        use crate::terrain::Source;
                        ui.radio_value(&mut self.terrain_source, Source::Tiles, tr("Worldwide: Terrain Tiles")).on_hover_text(tr("Terrain Tiles from AWS, about 30 m apart, and in towns partly the tops of buildings and trees"));
                        ui.radio_value(&mut self.terrain_source, Source::Ign, tr("Spain: IGN MDT")).on_hover_text(tr("The IGN's bare-earth model, 5 m apart (LiDAR); Terrain Tiles outside Spain and at sea"));
                    });
                });
                ui.checkbox(&mut self.guessed, tr("Show guesses")).on_hover_text(tr("Tint in orange what is drawn with a usual value because it isn't tagged, such as a building's height, a road's width, a tree's height or a bridge's layer"));
            });
            let km = |r: u32| if r < 1000 { format!("{r} m") } else { format!("{} km", r / 1000) };
            ui.menu_button(crate::icons::with("radius", &km(self.reach)), |ui| {
                ui.label(crate::theme::hint(tr("How far the view reaches around where it looks")));
                for r in REACHES {
                    ui.radio_value(&mut self.reach, r, km(r));
                }
                ui.label(crate::theme::hint(tr("Farther means more to make and to draw; a big area of dense data needs a good GPU")));
            })
            .response
            .on_hover_text(tr("How far the view reaches"));
            ui.separator();
            ui.spacing_mut().item_spacing.x = crate::theme::space::M;
            ui.checkbox(&mut self.select, tr("Select")).on_hover_text(tr("Point at things to light and name them, click to select them; off, the pointer only moves the view"));
            ui.checkbox(&mut self.follow, tr("Follow the map")).on_hover_text(tr("The view and the 2D map move together: each goes where the other goes"));
            let mut walk = self.walk;
            if ui.add(egui::Button::selectable(walk, crate::icons::with("footprints", tr("Walk")))).on_hover_text(crate::i18n::trf("Walk at eye height. Drag to look around, W A S D to move ({shift} faster)", &[("shift", &crate::icons::shortcut("Shift"))])).clicked() {
                walk = !walk;
                self.set_walk(walk);
            }
            if self.since.is_some_and(|s| s.elapsed().as_millis() > 150) {
                ui.spinner();
            }
            // What takes it elsewhere, on the right; on a row of its own
            // when there is no room (its width as last drawn).
            if ui.available_width() >= right_w + crate::theme::space::L {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.bar_right(ui, layers, out));
            } else {
                wrapped = true;
            }
        });
        if wrapped {
            let h = ui.spacing().interact_size.y;
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), h), egui::Layout::right_to_left(egui::Align::Center), |ui| self.bar_right(ui, layers, out));
        }
        // Notes under the bar: how much it shows, the terrain's source.
        let n: usize = self.shown_meshes().map(|m| m.objects).sum();
        let hint = crate::i18n::trnf("{n} object within {r} m", "{n} objects within {r} m", n, &[("n", &n), ("r", &self.reach)]);
        ui.horizontal(|ui| {
            ui.label(crate::theme::hint(hint));
            if self.relief_on() {
                let note = match self.terrain.as_ref().and_then(|t| t.last_error.clone()).filter(|_| self.datum.is_none()) {
                    Some(e) => e,
                    None if self.terrain_source == crate::terrain::Source::Ign => tr(crate::terrain::IGN_CREDIT).to_string(),
                    None => tr(crate::terrain::CREDIT).to_string(),
                };
                ui.label(crate::theme::hint("·"));
                ui.add(egui::Label::new(crate::theme::hint(note)).truncate()).on_hover_text(crate::terrain::CREDITS);
            }
        });
        if layers.is_empty() {
            ui.add_space(crate::theme::space::L);
            ui.label(crate::theme::hint(tr("Nothing to draw. Turn on the 3D view or Buildings module in Settings → Modules")));
        }
        // The view, with a status line under it.
        let line = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
        let size = (ui.available_size() - Vec2::new(0.0, line)).max(Vec2::new(200.0, 160.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        self.camera(ui, &resp);
        let selection: Vec<Prim> = with_parts(&l.ds, &l.selection);
        // Not selecting: nothing under the pointer is looked for.
        let picked = self.paint(ui, rect, &selection, resp.hover_pos().filter(|_| self.select), rs, &l.ds, imagery);
        if picked != self.pointed {
            self.pointed = picked;
            ui.ctx().request_repaint();
        }
        // What the pointer is on: its name (a building part's building's)
        // and how tall it stands.
        let what = picked.map(|p| {
            let name = pointed_name(&l.ds, p);
            let top = self.shown_meshes().filter(|m| !m.flat).flat_map(|m| &m.tris).filter(|t| t.prim == p).flat_map(|t| t.p).map(|q| q[2]).fold(0.0f32, f32::max);
            if top > 0.5 { trf("{name} · {h} m", &[("name", &name), ("h", &format!("{top:.0}"))]) } else { name }
        });
        ui.add(egui::Label::new(crate::theme::hint(what.unwrap_or_default())).truncate());
        if let Some(p) = picked {
            if resp.clicked() {
                out.push(ActionCall::new("selection.set", json!({ "ids": [l.ds.osm_id(p).to_string()] })));
            }
        }
    }

    /// The bar's right end, laid right to left: its own window (another
    /// screen or desktop) and full screen there, Export. Its width is kept
    /// for the next frame's layout.
    fn bar_right(&mut self, ui: &mut egui::Ui, layers: &[Layer3d], out: &mut Vec<ActionCall>) {
        ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
        // Its own window (another screen or desktop), full screen there
        // (right to left: the last first).
        if !self.embed_only && !ui.ctx().embed_viewports() {
            if self.separate {
                let full = ui.input(|i| i.viewport().fullscreen == Some(true));
                if ui.add(egui::Button::selectable(full, crate::icons::with("fullscreen", tr("Full screen")))).on_hover_text(tr("The 3D view's window over the whole screen; again to leave it")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                }
                if ui.button(crate::icons::with("picture-in-picture", tr("Into the main window"))).on_hover_text(tr("Show the 3D view inside Mapache's window again")).clicked() {
                    self.separate = false;
                }
            } else if ui.button(crate::icons::with("external-link", tr("Own window"))).on_hover_text(tr("Show the 3D view in a window of its own, to move it to another screen or desktop or make it full screen")).clicked() {
                self.separate = true;
            }
        }
        if ui.button(crate::icons::with("download", tr("Export…"))).on_hover_text(tr("Write what the view shows as glTF (.glb) or OBJ, around where it looks and as far as it reaches, with its layers and terrain")).clicked() {
            if let Some(path) = rfd::FileDialog::new().set_file_name("3d-view.glb").add_filter("glTF", &["glb"]).add_filter("OBJ", &["obj"]).save_file() {
                out.push(ActionCall::new("view3d.export", self.export_params(layers, &path.to_string_lossy())));
            }
        }
        let w = ui.min_rect().width();
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("view3d_bar_right"), w));
    }

    /// Walking with the pointer on it: W A S D (alone or with Shift)
    /// move the eye, so the app's shortcuts on them (D downloads, Shift+D
    /// duplicates) wait; with ⌘ or Alt they are the app's.
    pub fn takes_key(&self, k: &egui::KeyboardShortcut) -> bool {
        self.open && self.walk && self.walk_hovered && matches!(k.logical_key, egui::Key::W | egui::Key::A | egui::Key::S | egui::Key::D) && !k.modifiers.command && !k.modifiers.alt
    }

    fn camera(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        let d = resp.drag_delta();
        self.walk_hovered = self.walk && resp.hovered();
        if self.walk {
            if resp.dragged() {
                // Look where the pointer goes.
                self.yaw -= d.x * 0.004;
                self.look = (self.look + d.y * 0.004).clamp(-1.3, 1.3);
            }
            // Not while typing in a field (the keys are its letters).
            if resp.hovered() && !ui.ctx().egui_wants_keyboard_input() {
                let (dt, fast, keys) = ui.input(|i| {
                    let k = |key| i.key_down(key);
                    (i.stable_dt.min(0.1), i.modifiers.shift, [k(egui::Key::W), k(egui::Key::S), k(egui::Key::A), k(egui::Key::D)])
                });
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                let ahead = (keys[0] as i32 - keys[1] as i32) as f32 + scroll * 0.02 / (WALK_SPEED * dt.max(1e-3));
                let side = (keys[3] as i32 - keys[2] as i32) as f32;
                if ahead != 0.0 || side != 0.0 {
                    let step = WALK_SPEED * if fast { 4.0 } else { 1.0 } * dt;
                    let (s, c) = self.yaw.sin_cos();
                    // Ahead: as the eye faces; aside: to its right.
                    self.eye[0] += (-s * ahead + c * side) * step;
                    self.eye[1] += (c * ahead + s * side) * step;
                    ui.ctx().request_repaint();
                }
            }
            return;
        }
        let moving = resp.dragged_by(egui::PointerButton::Secondary) || (resp.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift));
        if moving {
            // Move the target across the ground, as the view faces.
            let k = self.dist / 400.0;
            let (s, c) = self.yaw.sin_cos();
            // The ground follows the pointer.
            self.target[0] -= (d.x * c + d.y * s) * k;
            self.target[1] += (-d.x * s + d.y * c) * k;
        } else if resp.dragged_by(egui::PointerButton::Primary) {
            // The scene turns with the pointer, as if grabbed.
            self.yaw -= d.x * 0.008;
            self.pitch = (self.pitch + d.y * 0.006).clamp(0.05, 1.5);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.dist = (self.dist * (1.0 - scroll * 0.0015)).clamp(10.0, 3000.0);
            }
            // Pinch (trackpad, touch).
            let pinch = ui.input(|i| i.zoom_delta());
            if (pinch - 1.0).abs() > 1e-4 {
                self.dist = (self.dist / pinch).clamp(10.0, 3000.0);
            }
        }
        // A double-click off everything: the usual view of where it looks
        // (on something it selects it, as a click).
        if resp.double_clicked() && self.pointed.is_none() {
            (self.yaw, self.pitch, self.dist) = (0.6, 0.55, 350.0);
        }
    }

    /// The camera for this view rectangle: the eye turned around the
    /// target, or walking.
    fn cam(&self, rect: egui::Rect) -> Cam {
        let (sy, cy) = self.yaw.sin_cos();
        let (eye, f) = if self.walk {
            let (sp, cp) = self.look.sin_cos();
            (self.eye, [-cp * sy, cp * cy, -sp])
        } else {
            let (sp, cp) = self.pitch.sin_cos();
            let t = self.target;
            let eye = [t[0] + self.dist * cp * sy, t[1] - self.dist * cp * cy, t[2] + self.dist * sp];
            (eye, norm(sub(t, eye)))
        };
        let right = norm(cross(f, [0.0, 0.0, 1.0]));
        let up = cross(right, f);
        Cam { eye, f, right, up, focal: rect.height().min(rect.width()) * 0.9, rect }
    }

    /// A triangle's colour: lit from the south-west and above, what is
    /// selected or pointed at tinted.
    /// `layer`: the triangle's (Shaded gives each kind its grey).
    fn color(&self, t: &Tri3d, layer: &str, selection: &[Prim], accent: Color32) -> Color32 {
        self.color_lit(t, layer, selection, accent, norm(normal(&t.p)))
    }

    /// `color` with the light falling as on a surface facing `n` (a
    /// corner's normal, for smooth light across the ground).
    fn color_lit(&self, t: &Tri3d, layer: &str, selection: &[Prim], accent: Color32, n: [f32; 3]) -> Color32 {
        let light = norm(LIGHT);
        let base = match self.mode {
            Mode::Shaded => shade(layer, t.face, t.color),
            _ => Color32::from_rgb(t.color[0], t.color[1], t.color[2]),
        };
        let col = scale(base, 0.55 + 0.45 * dot(n, light).abs());
        let col = if self.guessed && t.guessed { col.lerp_to_gamma(GUESS, 0.55) } else { col };
        let col = if self.hover.contains(&t.prim) {
            col.lerp_to_gamma(HOVER, 0.55)
        } else if selection.contains(&t.prim) {
            col.lerp_to_gamma(accent, 0.45)
        } else {
            col
        };
        // Below ground: faint, as seen through it.
        if t.under { col.lerp_to_gamma(Color32::from_rgb(0x40, 0x46, 0x50), 0.6) } else { col }
    }

    /// An edge's colour.
    fn edge_color(&self, e: &Edge3d, selection: &[Prim], ink: Color32, floor_ink: Color32) -> Color32 {
        if e.floor {
            floor_ink
        } else if self.mode == Mode::Wireframe && self.hover.contains(&e.prim) {
            HOVER
        } else if self.mode == Mode::Wireframe && selection.contains(&e.prim) {
            SELECTED
        } else {
            ink
        }
    }

    /// A tile's vertices: what lies flat by order, what stands, lines.
    fn tile_geometry(&self, t: &Tile, selection: &[Prim], ink: Color32, floor_ink: Color32, ground_colour: Color32) -> Geometry {
        let v = Vert::new;
        // The ground's surface: its colour, lit by its slope.
        let light = norm(LIGHT);
        let ground: Vec<Vert> = t
            .meshes
            .iter()
            .filter(|m| m.layer == "terrain")
            .flat_map(|m| m.tris.iter().enumerate().map(move |(k, tr)| (m, k, tr)))
            .flat_map(|(m, k, tr)| {
                // Each corner lit by its own normal: light changes smoothly.
                let face = norm(normal(&tr.p));
                let ns = m.normals.get(k).copied().unwrap_or([face; 3]);
                [0, 1, 2].map(|i| v(tr.p[i], scale(ground_colour, 0.45 + 0.75 * dot(ns[i], light).max(0.0))))
            })
            .collect();
        let mut flat: Vec<(i32, Vec<Vert>)> = Vec::new();
        let mut tris = Vec::new();
        let mut lines = Vec::new();
        let mut lit = Vec::new();
        // With the imagery on the ground: not the areas that would cover it.
        for m in t.meshes.iter().filter(|m| self.drawn(m.layer)) {
            if self.mode != Mode::Wireframe {
                let vs = m.tris.iter().enumerate().flat_map(|(k, t)| match m.normals.get(k) {
                    Some(ns) => [0, 1, 2].map(|i| v(t.p[i], self.color_lit(t, m.layer, selection, SELECTED, ns[i]))),
                    None => {
                        let c = self.color(t, m.layer, selection, SELECTED);
                        t.p.map(|p| v(p, c))
                    }
                });
                if m.flat {
                    match flat.iter_mut().find(|f| f.0 == m.order) {
                        Some(f) => f.1.extend(vs),
                        None => flat.push((m.order, vs.collect())),
                    }
                } else {
                    let start = tris.len();
                    tris.extend(vs);
                    // Lit triangles again, drawn last a little nearer: where
                    // two objects share a wall (overlapping building parts),
                    // the lit one shows whole instead of in patches.
                    for (k, tr) in m.tris.iter().enumerate() {
                        if self.hover.contains(&tr.prim) || selection.contains(&tr.prim) {
                            lit.extend_from_slice(&tris[start + 3 * k..start + 3 * k + 3]);
                        }
                    }
                }
            }
            // Edges, and floors (faint lines along the walls), in every
            // mode: outlines keep neighbours apart, flat ones above all.
            lines.extend(m.edges.iter().flat_map(|e| {
                let c = self.edge_color(e, selection, ink, floor_ink);
                [v(e.a, c), v(e.b, c)]
            }));
        }
        (ground, flat, tris, lines, lit)
    }

    /// Draws the view (on the GPU when there is one); returns what is
    /// under the pointer.
    #[allow(clippy::too_many_arguments)]
    fn paint(&mut self, ui: &egui::Ui, rect: egui::Rect, selection: &[Prim], pointer: Option<Pos2>, rs: Option<&egui_wgpu::RenderState>, ds: &mapache_core::DataSet, imagery: &mut crate::imagery::Imagery) -> Option<Prim> {
        self.imagery_laid = self.imagery && imagery.has_visible() && rs.is_some();
        let painter = ui.painter_at(rect);
        let dark = ui.visuals().dark_mode;
        let sky = if dark { Color32::from_rgb(0x1c, 0x20, 0x26) } else { Color32::from_rgb(0xdc, 0xe6, 0xf0) };
        // Shaded: greys only, the same in either theme (a model in
        // clay: water darker than any ground); otherwise the ground a
        // little green.
        let grey = self.mode != Mode::Color;
        // Wireframe in the dark theme: light lines on a dark ground (a
        // light one would swallow them).
        let wire_dark = dark && self.mode == Mode::Wireframe;
        let ground = match (dark, grey) {
            _ if wire_dark => Color32::from_rgb(0x26, 0x2a, 0x31),
            (_, true) => Color32::from_gray(0xb0),
            (true, false) => Color32::from_rgb(0x2c, 0x31, 0x2b),
            (false, false) => Color32::from_rgb(0xd6, 0xd8, 0xcc),
        };
        let grid = match (dark, grey) {
            _ if wire_dark => Color32::from_rgb(0x33, 0x38, 0x41),
            (_, true) => Color32::from_gray(0xa2),
            (true, false) => Color32::from_rgb(0x3a, 0x40, 0x39),
            (false, false) => Color32::from_rgb(0xc4, 0xc6, 0xba),
        };
        let cam = self.cam(rect);
        let relief = self.ground().is_some();
        // The ground with elevation: lighter than the backdrop, so slopes show.
        let terrain_colour = match (dark, grey) {
            _ if wire_dark => Color32::from_rgb(0x30, 0x35, 0x3d),
            (_, true) => Color32::from_gray(0xb8),
            (true, false) => Color32::from_rgb(0x62, 0x6b, 0x5a),
            (false, false) => Color32::from_rgb(0xd8, 0xdb, 0xcc),
        };
        let ink = self.edge_ink(dark);
        // Floors: fainter than the edges, towards the ground they're seen on.
        let floor_ink = if self.mode == Mode::Wireframe { ink.lerp_to_gamma(ground, 0.6) } else { Color32::from_rgb(0x8a, 0x88, 0x82) };
        // The ground: a square around where the view looks, with a 50 m grid.
        let f = self.focus();
        let g = (self.reach as f64 + TILE) as f32;
        let (cx, cy) = ((f[0] / 50.0).round() * 50.0, (f[1] / 50.0).round() * 50.0);
        match rs {
            Some(rs) => {
                let gpu = self.gpu.get_or_insert_with(|| crate::view3d_gpu::Gpu::new(&rs.device));
                // The backdrop again when what it is made of changed: its
                // colours (theme, mode), where it is, how far it reaches.
                let back_key = crate::cache::hash_of(&(ground, grid, cx.to_bits(), cy.to_bits(), g.to_bits()));
                if self.back_key != Some(back_key) {
                    let v = Vert::new;
                    let back = [[-g, -g], [g, -g], [g, g], [-g, -g], [g, g], [-g, g]].map(|p| v([cx + p[0], cy + p[1], 0.0], ground));
                    let n = (2.0 * g / 50.0) as i32;
                    let mut lines = Vec::new();
                    for i in 0..=n {
                        let k = -g + 50.0 * i as f32;
                        lines.extend([v([cx + k, cy - g, 0.0], grid), v([cx + k, cy + g, 0.0], grid), v([cx - g, cy + k, 0.0], grid), v([cx + g, cy + k, 0.0], grid)]);
                    }
                    gpu.set_back(&rs.device, &back, &lines);
                    self.back_key = Some(back_key);
                }
                // Each shown tile's geometry again when it was made anew or
                // what colours it changed (selection, pointing, mode…).
                let look = crate::cache::hash_of(&(dark, self.mode, self.guessed, self.imagery_laid, self.layers.iter().collect::<Vec<_>>()));
                let mut updates = Vec::new();
                for id in &self.shown {
                    let Some(t) = self.tiles.get(id) else { continue };
                    let key = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        (t.version, look).hash(&mut h);
                        selection.iter().filter(|p| t.prims.contains(p)).for_each(|p| p.hash(&mut h));
                        1u8.hash(&mut h);
                        self.hover.iter().filter(|p| t.prims.contains(p)).for_each(|p| p.hash(&mut h));
                        h.finish()
                    };
                    if self.gpu_tiles.get(id) != Some(&key) {
                        updates.push((*id, key, self.tile_geometry(t, selection, ink, floor_ink, terrain_colour)));
                    }
                }
                let pieces = if self.imagery_laid { self.ground_pieces(imagery) } else { Vec::new() };
                let key = self.imagery_key(&pieces, relief);
                let new_ground = (self.ground_key != Some(key)).then(|| self.ground_verts(&pieces));
                let gpu = self.gpu.as_mut().expect("a GPU");
                for (id, key, (surface, flat, tris, lines, lit)) in updates {
                    gpu.set_tile(&rs.device, id, &surface, &flat, &tris, &lines, &lit);
                    self.gpu_tiles.insert(id, key);
                }
                let ppp = ui.ctx().pixels_per_point();
                let size = [(rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32];
                if let Some(quads) = new_ground {
                    // A texture egui hasn't uploaded yet: tried again soon.
                    if gpu.set_ground(rs, &quads) {
                        self.ground_key = Some(key);
                    } else {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    }
                }
                let id = gpu.render(rs, size, cam.mvp(), rgba(sky), &self.shown, relief);
                painter.image(id, rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                self.paint_cpu(&painter, &cam, selection, sky, ground, grid, [cx, cy], g);
                // Edges over it all (no depth without a GPU).
                for e in self.shown_meshes().flat_map(|m| &m.edges) {
                    if let (Some(a), Some(b)) = (cam.project(e.a), cam.project(e.b)) {
                        painter.line_segment([a.0, b.0], egui::Stroke::new(1.0, self.edge_color(e, selection, ink, ink.lerp_to_gamma(sky, 0.6))));
                    }
                }
            }
        }
        self.labels(&painter, &cam, ds);
        // North.
        let t = f;
        if let (Some(a), Some(b)) = (cam.project([t[0], t[1], 0.0]), cam.project([t[0], t[1] + 20.0, 0.0])) {
            let dir = (b.0 - a.0).normalized();
            if dir.x.is_finite() {
                let at = rect.right_top() + Vec2::new(-26.0, 26.0);
                painter.circle_filled(at, 14.0, Color32::from_black_alpha(90));
                painter.arrow(at - dir * 9.0, dir * 18.0, egui::Stroke::new(2.0, Color32::WHITE));
                painter.text(at + dir * 18.0, egui::Align2::CENTER_CENTER, "N", egui::FontId::proportional(crate::theme::size::SMALL), Color32::WHITE);
            }
        }
        // What is under the pointer: the first face the ray from the eye
        // through it meets; something standing before the flat ground
        // under it. Tiles the ray misses are skipped.
        let p = pointer.filter(|p| rect.contains(*p))?;
        let c = rect.center();
        let ray = norm([0, 1, 2].map(|i| cam.f[i] + cam.right[i] * (p.x - c.x) / cam.focal - cam.up[i] * (p.y - c.y) / cam.focal));
        let mut best: Option<(bool, f32, Prim)> = None;
        for t in self.shown.iter().filter_map(|id| self.tiles.get(id)).filter(|t| meets_box(cam.eye, ray, t.lo, t.hi)) {
            for m in t.meshes.iter().filter(|m| self.drawn(m.layer)) {
                for tr in &m.tris {
                    if tr.under && !self.below {
                        continue;
                    }
                    if let Some(d) = hit(cam.eye, ray, &tr.p) {
                        // Flat things: the last drawn (on top) of those hit.
                        let better = match best {
                            None => true,
                            Some((flat, bd, _)) => match (flat, m.flat) {
                                (true, false) => true,
                                (false, true) => false,
                                (false, false) => d < bd,
                                (true, true) => true,
                            },
                        };
                        if better {
                            best = Some((m.flat, d, tr.prim));
                        }
                    }
                }
            }
        }
        best.map(|(_, _, prim)| prim)
    }

    /// The imagery's pieces under the view: a coarse level over all of
    /// it, a fine one near where it looks (drawn after, over the coarse):
    /// each a texture, its square (metres from the origin: west, south,
    /// east, north) and the part of the texture on it.
    fn ground_pieces(&self, imagery: &mut crate::imagery::Imagery) -> Vec<GroundPiece> {
        let Some(o) = self.origin else { return Vec::new() };
        let f = self.focus();
        // Ground metres east per world (Web Mercator) metre.
        let east = mapache_core::geodesy::mercator_scales(o.lat()).0.max(0.01);
        let mut out = Vec::new();
        let far = self.reach as f32 + TILE as f32;
        for (half, mpp) in [(far, (2.0 * far as f64) / (8.0 * 256.0)), (300.0, 0.3)] {
            let tl = place(o, [f[0] - half, f[1] + half]).project();
            let br = place(o, [f[0] + half, f[1] - half]).project();
            let Some((tiles, off)) = imagery.ground(tl, br, mpp / east) else { continue };
            let off = [off[0] as f32, off[1] as f32];
            for t in tiles {
                let sw = local(o, LatLon::from_en(t.world[0]));
                let ne = local(o, LatLon::from_en(t.world[1]));
                out.push((t.texture, [sw[0] + off[0], sw[1] + off[1], ne[0] + off[0], ne[1] + off[1]], t.uv));
            }
        }
        out
    }

    /// The imagery's triangles. On uneven ground each piece is cut along
    /// the surface's grid of the tile under it and laid just over it, as
    /// flat things are (never under the surface).
    /// What the imagery laid on the ground depends on: its pieces, the
    /// heights (the datum, the elevation loaded), and the detail of the
    /// view's tiles under it (their grids' spacing) — not the tiles being
    /// made again, else it would be made anew with each one.
    fn imagery_key(&self, pieces: &[GroundPiece], relief: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (id, r, uv) in pieces {
            id.hash(&mut h);
            bytemuck::cast_slice::<f32, u8>(r).hash(&mut h);
            bytemuck::cast_slice::<[f32; 2], u8>(uv).hash(&mut h);
        }
        (self.datum.map(f32::to_bits), relief).hash(&mut h);
        if relief {
            self.terrain_seen.hash(&mut h);
            for [x0, y0, x1, y1] in pieces.iter().map(|p| p.1) {
                let (a, b) = (tile_of([x0 as f64, y0 as f64]), tile_of([x1 as f64, y1 as f64]));
                for i in a.0.min(b.0)..=a.0.max(b.0) {
                    for j in a.1.min(b.1)..=a.1.max(b.1) {
                        self.tiles.get(&(i, j)).map(|t| t.level).hash(&mut h);
                    }
                }
            }
        }
        h.finish()
    }

    fn ground_verts(&self, pieces: &[GroundPiece]) -> Vec<(egui::TextureId, Vec<crate::view3d_gpu::TexVert>)> {
        use crate::view3d_gpu::TexVert;
        let ground = self.ground();
        let f = self.focus();
        let mut lattices: Vec<(f64, crate::terrain::Lattice)> = Vec::new();
        let mut out = Vec::with_capacity(pieces.len());
        for (tex, [x0, y0, x1, y1], [[u0, v0], [u1, v1]]) in pieces.iter().copied() {
            let uv = |x: f64, y: f64| {
                let (a, b) = (((x as f32 - x0) / (x1 - x0)).clamp(0.0, 1.0), ((y as f32 - y0) / (y1 - y0)).clamp(0.0, 1.0));
                [u0 + (u1 - u0) * a, v1 + (v0 - v1) * b]
            };
            let Some(g) = ground.as_ref() else {
                let v = |x: f32, y: f32| TexVert { pos: [x, y, 0.0], uv: uv(x as f64, y as f64) };
                out.push((tex, vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y0), v(x1, y1), v(x0, y1)]));
                continue;
            };
            let rect = vec![[x0 as f64, y0 as f64], [x1 as f64, y0 as f64], [x1 as f64, y1 as f64], [x0 as f64, y1 as f64]];
            let mut verts = Vec::new();
            // By the view's tiles first: each has its own grid's spacing.
            for part in crate::terrain::cut(rect, TILE, false) {
                let c = part.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0] / part.len() as f64, s[1] + p[1] / part.len() as f64]);
                let id = tile_of(c);
                let level = self.tiles.get(&id).map_or_else(|| detail((c[0] - f[0] as f64).hypot(c[1] - f[1] as f64)), |t| t.level);
                let step = crate::terrain::step_for(level);
                let i = match lattices.iter().position(|l| l.0 == step) {
                    Some(i) => i,
                    None => {
                        lattices.push((step, crate::terrain::Lattice::new(g, step)));
                        lattices.len() - 1
                    }
                };
                for piece in crate::terrain::cut(part, step, true) {
                    let lat = &mut lattices[i].1;
                    let v: Vec<TexVert> = piece.iter().map(|q| TexVert { pos: [q[0] as f32, q[1] as f32, lat.height(q[0], q[1]) + crate::terrain::LIFT * 0.5], uv: uv(q[0], q[1]) }).collect();
                    for k in 1..v.len() - 1 {
                        verts.extend([v[0], v[k], v[k + 1]]);
                    }
                }
            }
            out.push((tex, verts));
        }
        out
    }

    /// Is something standing (a building) or the ground (a hill, with
    /// elevation) between the eye and this point?
    fn hidden(&self, eye: [f32; 3], at: [f32; 3], ground: Option<&crate::terrain::Ground>) -> bool {
        let d = sub(at, eye);
        let dist = dot(d, d).sqrt();
        let dir = norm(d);
        if ground.is_some_and(|g| g.blocks(eye, at)) {
            return true;
        }
        // Up to just before it (its own pin's building is under it).
        let before = |t: Option<f32>| t.is_some_and(|t| t < dist - 1.0);
        self.shown
            .iter()
            .filter_map(|id| self.tiles.get(id))
            .filter(|t| before(box_hit(eye, dir, t.lo, t.hi)))
            .any(|t| t.blocks.iter().any(|b| before(box_hit(eye, dir, b.0, b.1))))
    }

    /// Names over the nearest places in front of the eye, those not
    /// hidden behind buildings.
    fn labels(&self, painter: &egui::Painter, cam: &Cam, ds: &mapache_core::DataSet) {
        let ground = self.ground();
        let mut near: Vec<(f32, Pos2, &str, [f32; 3])> = self
            .shown_meshes()
            .flat_map(|m| &m.labels)
            .filter_map(|l| {
                let d = sub(l.at, cam.eye);
                let dist = dot(d, d).sqrt();
                if dist > LABEL_REACH {
                    return None;
                }
                let (at, _) = cam.project(l.at)?;
                cam.rect.contains(at).then_some((dist, at, ds.tag(l.prim, "name")?, l.at))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let font = egui::FontId::proportional(crate::theme::size::SMALL);
        let mut taken: Vec<egui::Rect> = Vec::new();
        for (_, at, name, spot) in near.into_iter().take(LABELS * 2) {
            if taken.len() >= LABELS || self.hidden(cam.eye, spot, ground.as_ref()) {
                continue;
            }
            let galley = painter.layout_no_wrap(name.to_string(), font.clone(), Color32::WHITE);
            let r = egui::Rect::from_center_size(at - Vec2::new(0.0, galley.size().y), galley.size() + Vec2::new(8.0, 4.0));
            // Nearer names first; one that would cover them is left out.
            if taken.iter().any(|t| t.intersects(r)) {
                continue;
            }
            painter.rect_filled(r, 3.0, Color32::from_black_alpha(150));
            painter.galley(r.min + Vec2::new(4.0, 2.0), galley, Color32::WHITE);
            taken.push(r);
        }
    }

    /// The edges' colour: dark on the shaded faces, light lines alone.
    fn edge_ink(&self, dark: bool) -> Color32 {
        match (self.mode, dark) {
            (Mode::Wireframe, true) => Color32::from_rgb(0xc8, 0xcc, 0xd2),
            (Mode::Wireframe, false) => Color32::from_rgb(0x3a, 0x3e, 0x44),
            // Over colours: softer, outlines without hiding them.
            (Mode::Color, _) => Color32::from_rgb(0x48, 0x4a, 0x4e),
            _ => Color32::from_rgb(0x30, 0x32, 0x36),
        }
    }

    /// Without a GPU: the flat layers in their order, then what stands
    /// far to near, with the painter.
    #[allow(clippy::too_many_arguments)]
    fn paint_cpu(&self, painter: &egui::Painter, cam: &Cam, selection: &[Prim], sky: Color32, ground: Color32, grid: Color32, at: [f32; 2], g: f32) {
        painter.rect_filled(cam.rect, 4.0, sky);
        let n = 16;
        let step = 2.0 * g / n as f32;
        for i in 0..n {
            for j in 0..n {
                let (x0, y0) = (at[0] - g + i as f32 * step, at[1] - g + j as f32 * step);
                let quad = [[x0, y0, 0.0], [x0 + step, y0, 0.0], [x0 + step, y0 + step, 0.0], [x0, y0 + step, 0.0]];
                if let Some(pts) = quad.iter().map(|&p| cam.project(p).map(|q| q.0)).collect::<Option<Vec<_>>>() {
                    painter.add(egui::Shape::convex_polygon(pts, ground, egui::Stroke::new(0.5, grid)));
                }
            }
        }
        if self.mode == Mode::Wireframe {
            return;
        }
        let mut flat: Vec<(i32, [Pos2; 3], Color32)> = Vec::new();
        let mut tris: Vec<(f32, [Pos2; 3], Color32)> = Vec::new();
        for m in self.shown_meshes() {
            for tr in &m.tris {
                let (Some(a), Some(b), Some(c)) = (cam.project(tr.p[0]), cam.project(tr.p[1]), cam.project(tr.p[2])) else { continue };
                let col = self.color(tr, m.layer, selection, SELECTED);
                if m.flat {
                    flat.push((m.order, [a.0, b.0, c.0], col));
                    continue;
                }
                let n = normal(&tr.p);
                if dot(n, sub(cam.eye, tr.p[0])) <= 0.0 {
                    continue;
                }
                tris.push(((a.1 + b.1 + c.1) / 3.0, [a.0, b.0, c.0], col));
            }
        }
        flat.sort_by_key(|f| f.0);
        tris.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut mesh = egui::Mesh::default();
        for (p, col) in flat.iter().map(|f| (f.1, f.2)).chain(tris.iter().map(|t| (t.1, t.2))) {
            let i = mesh.vertices.len() as u32;
            for q in p {
                mesh.colored_vertex(q, col);
            }
            mesh.add_triangle(i, i + 1, i + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// Where the eye is and how it looks.
struct Cam {
    eye: [f32; 3],
    f: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    /// Pixels (points) per unit of view-space slope.
    focal: f32,
    rect: egui::Rect,
}

impl Cam {
    /// Screen position and depth of a point in front of the eye.
    fn project(&self, p: [f32; 3]) -> Option<(Pos2, f32)> {
        let v = sub(p, self.eye);
        let z = dot(v, self.f);
        let c = self.rect.center();
        (z > 0.5).then(|| (pos2(c.x + self.focal * dot(v, self.right) / z, c.y - self.focal * dot(v, self.up) / z), z))
    }

    /// The same projection as a view-projection matrix (column-major),
    /// for the GPU. Depth reversed and without a far end (1 at the near
    /// plane, towards 0 far away): floats keep their precision where it
    /// matters, so a flat roof and the ground just below it don't flicker.
    fn mvp(&self) -> [[f32; 4]; 4] {
        let (s, u, f, e) = (self.right, self.up, self.f, self.eye);
        let view = [[s[0], u[0], -f[0], 0.0], [s[1], u[1], -f[1], 0.0], [s[2], u[2], -f[2], 0.0], [-dot(s, e), -dot(u, e), dot(f, e), 1.0]];
        let near = 0.5f32;
        let sx = self.focal / (self.rect.width() / 2.0);
        let sy = self.focal / (self.rect.height() / 2.0);
        let proj = [[sx, 0.0, 0.0, 0.0], [0.0, sy, 0.0, 0.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, near, 0.0]];
        let mut m = [[0.0f32; 4]; 4];
        for (c, col) in m.iter_mut().enumerate() {
            for (r, cell) in col.iter_mut().enumerate() {
                *cell = (0..4).map(|k| proj[k][r] * view[c][k]).sum();
            }
        }
        m
    }
}

/// `a` made 1 long, nothing for nothing.
fn norm(a: [f32; 3]) -> [f32; 3] {
    unit(a).unwrap_or_default()
}
fn scale(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// A triangle's grey in Shaded: each kind of thing its own tone, so they
/// stay apart (water darker than the ground, streets darker still), and
/// within a kind a little of its colour's lightness (a main road darker
/// than a path, a park apart from houses).
fn shade(layer: &str, face: Face3d, own: [u8; 3]) -> Color32 {
    let grey = |v: f32| {
        let v = v.clamp(0.0, 255.0) as u8;
        Color32::from_rgb(v, v, v)
    };
    match face {
        Face3d::Wall => grey(220.0),
        Face3d::Roof => grey(194.0),
        Face3d::Plain => {
            let base = match layer {
                "ground" => 208.0,
                "water" => 96.0,
                "roads" => 148.0,
                "railways" => 128.0,
                "barriers" => 176.0,
                "trees" => 150.0,
                "places" => 108.0,
                "buildings" => 200.0,
                _ => 184.0,
            };
            let lum = 0.2126 * own[0] as f32 + 0.7152 * own[1] as f32 + 0.0722 * own[2] as f32;
            grey(base + (lum - 200.0) * 0.25)
        }
    }
}

/// Does a ray from `o` along `d` meet the box from `lo` to `hi`?
fn meets_box(o: [f32; 3], d: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> bool {
    box_hit(o, d, lo, hi).is_some()
}

/// Where a ray from `o` along `d` enters the box from `lo` to `hi` (0 if
/// it starts inside), as the distance along it.
fn box_hit(o: [f32; 3], d: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// Where a ray from `o` along `d` meets triangle `t` (front or back),
/// as the distance along it (Möller–Trumbore).
fn hit(o: [f32; 3], d: [f32; 3], t: &[[f32; 3]; 3]) -> Option<f32> {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, t[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let dist = dot(e2, q) * inv;
    (dist > 0.5).then_some(dist)
}

/// These objects, and the parts of the buildings among them (a building
/// with parts is drawn by them).
/// What something pointed at is called (here and on the 2D map's status
/// line): a building part by its building's name (else its own),
/// anything else by its name or ref, else its id.
pub(crate) fn pointed_name(ds: &mapache_core::DataSet, p: Prim) -> String {
    let building = match p {
        Prim::Way(w) if mapache_mod_buildings::kind(ds, p) == Some(mapache_mod_buildings::Kind::Part) => mapache_mod_buildings::building_of(ds, w),
        _ => None,
    };
    building.and_then(|b| ds.tag(b, "name")).map_or_else(|| ds.label(p), str::to_string)
}

/// A relation the 3D view's shapes are drawn from: an area (its rings),
/// or a building (its outline and parts).
fn shapes(ds: &mapache_core::DataSet, r: mapache_core::RelIdx) -> bool {
    mapache_core::multipolygon::is_multipolygon(ds, r) || ds.tag(Prim::Relation(r), "type") == Some("building")
}

fn with_parts(ds: &mapache_core::DataSet, prims: &[Prim]) -> Vec<Prim> {
    let mut out = prims.to_vec();
    for &p in prims {
        if mapache_mod_buildings::kind(ds, p) == Some(mapache_mod_buildings::Kind::Building) {
            out.extend(mapache_mod_buildings::parts_of(ds, p).into_iter().map(Prim::Way));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imagery_is_laid_again_only_when_the_ground_under_it_changes() {
        let mut v = View3d::default();
        let tile = |level: u8, version: u64| Tile::new(Vec::new(), level, false, version, true);
        v.tiles.insert((0, 0), tile(0, 1));
        v.tiles.insert((5, 5), tile(0, 2));
        // One image over the first tile.
        let pieces: Vec<GroundPiece> = vec![(egui::TextureId::Managed(7), [10.0, 10.0, 150.0, 150.0], [[0.0, 0.0], [1.0, 1.0]])];
        let key = v.imagery_key(&pieces, true);
        // Tiles made again with the same detail: the same ground.
        v.tiles.insert((0, 0), tile(0, 3));
        v.tiles.insert((5, 5), tile(2, 4));
        assert_eq!(v.imagery_key(&pieces, true), key);
        // Coarser under the image, or other heights: laid again.
        v.tiles.insert((0, 0), tile(1, 5));
        assert_ne!(v.imagery_key(&pieces, true), key);
        let key = v.imagery_key(&pieces, true);
        v.terrain_seen += 1;
        assert_ne!(v.imagery_key(&pieces, true), key);
    }

    #[test]
    fn what_the_imagery_lies_in_place_of_is_neither_drawn_nor_pointed_at() {
        let mut v = View3d::default();
        assert!(v.drawn("ground") && v.drawn("water") && v.drawn("roads") && !v.drawn("terrain"));
        // Asked for, but no imagery shown on the map (or no GPU): the
        // areas stay.
        v.imagery = true;
        assert!(v.drawn("ground") && v.drawn("water"));
        v.imagery_laid = true;
        assert!(!v.drawn("ground") && !v.drawn("water") && v.drawn("roads"));
        v.set_layer("roads", false);
        assert!(!v.drawn("roads"));
    }

    #[test]
    fn the_camera_s_target_is_measured_from_where_it_opened_after_the_origin_moved() {
        let mut v = View3d::default();
        let at = LatLon::from_degrees(40.0, -3.0);
        v.show_at(at);
        // Far away (over 20 km): another origin.
        v.place_origin(LatLon::from_degrees(40.3, -3.0));
        let o = v.origin.unwrap();
        assert_ne!(o, at);
        v.apply("view3d.camera", &json!({ "target": [10.0, 20.0, 5.0] }), at);
        let want = local(o, at);
        assert!((v.target[0] - (want[0] + 10.0)).abs() < 0.01 && (v.target[1] - (want[1] + 20.0)).abs() < 0.01, "{:?} {want:?}", v.target);
        assert_eq!(v.target[2], 5.0);
    }

    #[test]
    fn walking_takes_w_a_s_d_from_the_app_s_shortcuts() {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let mut v = View3d::default();
        v.show_at(LatLon::from_degrees(40.0, -3.0));
        let (d, shift_d, cmd_s, f) = (KeyboardShortcut::new(Modifiers::NONE, Key::D), KeyboardShortcut::new(Modifiers::SHIFT, Key::D), KeyboardShortcut::new(Modifiers::COMMAND, Key::S), KeyboardShortcut::new(Modifiers::NONE, Key::F));
        // Looking around: none.
        v.walk_hovered = true;
        assert!(!v.takes_key(&d));
        // Walking, the pointer on it: D and Shift+D, not ⌘S nor F.
        v.set_walk(true);
        assert!(v.takes_key(&d) && v.takes_key(&shift_d));
        assert!(!v.takes_key(&cmd_s) && !v.takes_key(&f));
        // The pointer elsewhere, or the window closed: the app's.
        v.walk_hovered = false;
        assert!(!v.takes_key(&d));
        v.walk_hovered = true;
        v.open = false;
        assert!(!v.takes_key(&d));
    }

    #[test]
    fn the_camera_keeps_its_height_above_the_ground() {
        let mut v = View3d::default();
        v.show_at(LatLon::from_degrees(40.0, -3.0));
        // Framed at a tower's middle, 75 m up, with no elevation yet.
        v.target[2] = 75.0;
        v.framing = Some(Framing { lo: [0.0; 2], hi: [1.0; 2], sel: Default::default(), set: Some((v.target, v.dist)), tiles: 0, since: Instant::now() });
        // The ground there comes, 600 m up: as high above it.
        v.settle(600.0);
        assert_eq!(v.target[2], 675.0);
        assert!(v.framing.as_ref().is_some_and(|f| f.set == Some((v.target, v.dist))), "the framing kept");
        v.settle(600.0);
        assert_eq!(v.target[2], 675.0, "not raised again");
        // Elevation off: down on the flat ground, as high above it.
        v.settle(0.0);
        assert_eq!(v.target[2], 75.0);
        // Walking: the eye at eye height on the ground.
        v.set_walk(true);
        v.settle(600.0);
        assert_eq!(v.eye[2], 600.0 + EYE);
        v.settle(0.0);
        assert_eq!(v.eye[2], EYE);
    }

    #[test]
    fn a_session_kept_with_elevation_before_lift_looks_from_the_ground() {
        let mut v = View3d::default();
        v.show_at(LatLon::from_degrees(40.0, -3.0));
        let mut s = v.state().unwrap();
        // Kept by an earlier version with elevation on: the target was on
        // the ground then (660 m), the height above it unknown.
        (s.lift, s.terrain, s.target) = (None, true, [0.0, 0.0, 660.0]);
        v.restore(&s);
        assert_eq!(v.target[2], 0.0);
        // Without elevation, the height kept was above the flat ground.
        (s.terrain, s.target) = (false, [0.0, 0.0, 30.0]);
        v.restore(&s);
        assert_eq!(v.target[2], 30.0);
        // Now: the height above the ground.
        s.lift = Some(12.0);
        v.restore(&s);
        assert_eq!(v.target[2], 12.0);
    }

    #[test]
    fn a_vertex_is_its_place_and_its_colour_s_bytes() {
        // 16 bytes (28 with the colour in floats); the shader reads 0–1.
        assert_eq!(std::mem::size_of::<Vert>(), 16);
        assert_eq!(Vert::new([1.0, 2.0, 3.0], Color32::from_rgb(10, 200, 255)).color, [10, 200, 255, 255]);
    }

    #[test]
    fn a_closed_view_lets_its_tiles_go_after_a_while() {
        let mut v = View3d::default();
        v.tiles.insert((0, 0), Tile::new(Vec::new(), 0, false, 1, false));
        v.jobs = vec![TileJob { id: (1, 0), level: 0, grounded: false, outdated: false, rx: std::sync::mpsc::channel().1 }];
        let t0 = Instant::now();
        // Just closed: kept, to show at once if opened again.
        assert_eq!(v.closed(t0), Some(KEPT_CLOSED));
        assert_eq!(v.closed(t0 + KEPT_CLOSED / 2), Some(KEPT_CLOSED / 2));
        assert_eq!((v.tiles.len(), v.jobs.len()), (1, 1));
        // Closed long enough: let go.
        assert_eq!(v.closed(t0 + KEPT_CLOSED), None);
        assert!(v.tiles.is_empty() && v.jobs.is_empty());
    }

    #[test]
    fn heights_coming_while_a_tile_is_made_make_it_again() {
        let mut v = View3d::default();
        let o = LatLon::from_degrees(40.0, -3.0);
        let job = |id: TileId| TileJob { id, level: 0, grounded: true, outdated: false, rx: std::sync::mpsc::channel().1 };
        v.jobs = vec![job((0, 0)), job((40, 40))];
        // Heights come late over the first one only.
        let late = BBox::around([place(o, [10.0, 10.0]), place(o, [20.0, 20.0])]);
        v.reground(o, &crate::terrain::Sampler::default(), &[late]);
        assert!(v.jobs[0].outdated, "the tile being made where heights came");
        assert!(!v.jobs[1].outdated, "a tile far from them");
    }

    #[test]
    fn following_the_map_looks_at_its_middle() {
        let mut v = View3d::default();
        let o = LatLon::from_degrees(40.0, -3.0);
        v.show_at(o);
        v.follow = true;
        v.follow_map(place(o, [0.0, 300.0]));
        assert!((v.target[1] - 300.0).abs() < 0.5 && v.origin == Some(o));
        // Walking, the eye goes there.
        v.set_walk(true);
        v.follow_map(place(o, [0.0, 500.0]));
        assert!((v.eye[1] - 500.0).abs() < 0.5 && v.eye[2] == EYE);
        // Not following: nothing moves.
        v.follow = false;
        v.follow_map(LatLon::from_degrees(41.0, -3.0));
        assert!((v.eye[1] - 500.0).abs() < 0.5);
        // Very far: a new origin.
        v.follow = true;
        v.follow_map(LatLon::from_degrees(41.0, -3.0));
        assert_eq!(v.origin, Some(LatLon::from_degrees(41.0, -3.0)));
    }

    #[test]
    fn following_the_map_takes_it_where_the_view_goes() {
        // Issue #49: walking (or dragging the view) with Follow on.
        let mut v = View3d::default();
        let o = LatLon::from_degrees(40.0, -3.0);
        v.show_at(o);
        v.follow = true;
        v.set_walk(true);
        v.follow_map(o);
        // A step ahead: the view stays there, and the map goes there.
        v.eye[1] += 20.0;
        v.follow_map(o);
        assert!((v.eye[1] - 20.0).abs() < 0.01, "the walk isn't undone");
        let to = v.map_to.take().expect("the map follows");
        assert!((local(o, to)[1] - 20.0).abs() < 0.01);
        // The map there next frame (through its projection): nothing more.
        v.follow_map(LatLon::from_en(to.project()));
        assert!(v.map_to.is_none() && (v.eye[1] - 20.0).abs() < 0.01);
        // The map moved: the view follows it again.
        v.follow_map(place(o, [0.0, 100.0]));
        assert!((v.eye[1] - 100.0).abs() < 0.5 && v.map_to.is_none());
    }

    #[test]
    fn view3d_paths_share_one_frame() {
        use mapache_core::{DataSet, Meta};
        // A building's corners from the 3D view's boxes, the buildings
        // module's solids and the camera's metres: the same points.
        let o = LatLon::from_degrees(45.0, 7.0);
        let area = Area3d::around(o, 200.0, false);
        let mut ds = DataSet::new();
        let corners = [[20.0, 30.0], [60.0, 30.0], [60.0, 70.0], [20.0, 70.0]];
        let mut nodes: Vec<_> = corners
            .iter()
            .enumerate()
            .map(|(i, &m)| {
                let p = mapache_core::geodesy::direct(mapache_core::geodesy::direct(o, 0.0, m[1]), 90.0, m[0]);
                ds.load_node(Meta { id: i as i64 + 1, version: 1, ..Default::default() }, Default::default(), p)
            })
            .collect();
        nodes.push(nodes[0]);
        let tags = ds.make_tags([("building", "yes")]);
        ds.load_way(Meta { id: 1, version: 1, ..Default::default() }, tags, nodes.clone());
        ds.finish_load();
        let boxes = mapache_mod_view3d::build(&ds, &area, &["buildings"]);
        let solids = mapache_mod_buildings::model::snapshot_in(&ds, &area.bbox(50.0)).mesh(&area, 100);
        let has = |tris: &[Tri3d], m: [f32; 2]| tris.iter().flat_map(|t| t.p).any(|q| (q[0] - m[0]).abs() < 1e-3 && (q[1] - m[1]).abs() < 1e-3);
        for (&n, c) in nodes.iter().zip(corners) {
            let m = local(o, ds.coord(n));
            // Geodesic metres to the E7 grid (about a centimetre).
            assert!((m[0] - c[0] as f32).abs() < 0.02 && (m[1] - c[1] as f32).abs() < 0.02, "{m:?}");
            assert!(has(&boxes[0].tris, m) && has(&solids.tris, m), "{m:?}");
        }
    }

    #[test]
    fn an_edit_makes_again_only_the_tiles_it_touched() {
        use mapache_core::{Command, DataSet, Edit, Meta};
        let o = LatLon::from_degrees(40.0, -3.0);
        let mut ds = DataSet::new();
        let near = ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, Default::default(), place(o, [50.0, 50.0]));
        let _far = ds.load_node(Meta { id: 2, version: 1, ..Default::default() }, Default::default(), place(o, [650.0, 50.0]));
        ds.finish_load();
        let mut l = mapache_editor::Layer::new("t", ds, None);
        let mut v = View3d::default();
        v.show_at(o);
        v.follow_data(&l);
        for id in [(0, 0), (3, 0), (-3, -3)] {
            v.tiles.insert(id, Tile::new(Vec::new(), 0, false, 0, false));
        }
        let stale = |v: &View3d| -> Vec<TileId> {
            let mut s: Vec<TileId> = v.tiles.iter().filter(|t| t.1.stale).map(|t| *t.0).collect();
            s.sort();
            s
        };
        // The near node moved within its tile: that tile only.
        let mut c = Command::new("Move");
        c.push(Edit::Coord { node: near, coord: place(o, [80.0, 60.0]) });
        l.history.commit(&mut l.ds, c);
        v.follow_data(&l);
        assert_eq!(stale(&v), [(0, 0)]);
        // Undone: the same tile again, nothing else.
        v.tiles.values_mut().for_each(|t| t.stale = false);
        l.history.undo(&mut l.ds);
        v.follow_data(&l);
        assert_eq!(stale(&v), [(0, 0)]);
    }

    #[test]
    fn an_edit_makes_again_far_tiles_only_through_relations_shapes_come_from() {
        use mapache_core::{Command, DataSet, Edit, Member, Meta};
        let o = LatLon::from_degrees(40.0, -3.0);
        // A way here and one 600 m east, both in a relation of `kind`;
        // the near one retagged, or a node of it moved.
        let stale_after_edit = |kind: &str, retag: bool| -> Vec<TileId> {
            let mut ds = DataSet::new();
            let m = |id| Meta { id, version: 1, ..Default::default() };
            let pts = [[50.0, 50.0], [60.0, 50.0], [650.0, 50.0], [660.0, 50.0]];
            let n: Vec<_> = pts.iter().enumerate().map(|(i, p)| ds.load_node(m(i as i64 + 1), Default::default(), place(o, *p))).collect();
            let near = ds.load_way(m(10), Default::default(), vec![n[0], n[1]]);
            let far = ds.load_way(m(11), Default::default(), vec![n[2], n[3]]);
            let role = ds.intern("outer");
            let t = ds.make_tags([("type", kind)]);
            ds.load_relation(m(20), t, vec![Member { prim: Prim::Way(near), role }, Member { prim: Prim::Way(far), role }]);
            ds.finish_load();
            let mut l = mapache_editor::Layer::new("t", ds, None);
            let mut v = View3d::default();
            v.show_at(o);
            v.follow_data(&l);
            for id in [(0, 0), (3, 0)] {
                v.tiles.insert(id, Tile::new(Vec::new(), 0, false, 0, false));
            }
            let mut c = Command::new("Edit");
            if retag {
                let tags = l.ds.make_tags([("highway", "residential")]);
                c.push(Edit::Tags { prim: Prim::Way(near), tags });
            } else {
                c.push(Edit::Coord { node: n[0], coord: place(o, [55.0, 60.0]) });
            }
            l.history.commit(&mut l.ds, c);
            v.follow_data(&l);
            let mut s: Vec<TileId> = v.tiles.iter().filter(|t| t.1.stale).map(|t| *t.0).collect();
            s.sort();
            s
        };
        for retag in [true, false] {
            // A bus route through it: nothing far is drawn from it.
            assert_eq!(stale_after_edit("route", retag), [(0, 0)], "{retag}");
            // An area's ring, a building's part: the whole of it.
            assert_eq!(stale_after_edit("multipolygon", retag), [(0, 0), (3, 0)], "{retag}");
            assert_eq!(stale_after_edit("building", retag), [(0, 0), (3, 0)], "{retag}");
        }
    }

    #[test]
    fn selecting_can_be_turned_off_and_is_kept() {
        let mut v = View3d::default();
        assert!(v.select);
        v.show_at(LatLon::from_degrees(40.0, -3.0));
        v.apply("view3d.options", &json!({ "select": false }), LatLon::from_degrees(40.0, -3.0));
        assert!(!v.select);
        let kept = v.state().unwrap();
        let mut w = View3d::default();
        w.restore(&kept);
        assert!(!w.select);
    }

    #[test]
    fn exporting_takes_what_the_view_shows() {
        let mut v = View3d::default();
        v.show_at(LatLon::from_degrees(40.0, -3.0));
        v.set_layer("trees", false);
        v.relief = true;
        v.terrain_source = crate::terrain::Source::Ign;
        let layers = vec![Layer3d { id: "buildings", name: "Buildings", fallback: false }, Layer3d { id: "trees", name: "Trees", fallback: false }];
        let p = v.export_params(&layers, "/tmp/a.glb");
        assert_eq!(p["layers"], json!(["buildings", "terrain"]));
        assert_eq!((p["terrain"].as_str(), p["reach"].as_u64()), (Some("ign"), Some(REACH as u64)));
        assert!((p["at"][0].as_f64().unwrap() - 40.0).abs() < 1e-6);
    }

    #[test]
    fn tiles_split_the_plane_once() {
        assert_eq!(tile_of([0.0, 0.0]), (0, 0));
        assert_eq!(tile_of([-0.01, 199.99]), (-1, 0));
        assert_eq!(tile_of([200.0, -200.0]), (1, -1));
        let (min, max) = square((-1, 2));
        assert_eq!((min, max), ([-200.0, 400.0], [0.0, 600.0]));
    }

    /// F on a tower takes it in whole: the camera aims at its middle
    /// height and stands back by its height too, not only its footprint.
    #[test]
    fn framing_a_tower_takes_in_its_height() {
        let mut v = View3d::default();
        let o = LatLon::from_degrees(40.0, -3.0);
        v.show_at(o);
        let tower = Prim::Way(mapache_core::WayIdx(1));
        // Its part, another object, standing on its footprint.
        let part = Prim::Way(mapache_core::WayIdx(2));
        let wall = |x: f32, top: f32, prim| Tri3d { p: [[x, -5.0, 0.0], [x, 5.0, 0.0], [x, 0.0, top]], color: [0; 3], prim, face: Face3d::Wall, under: false, guessed: false };
        let m = Mesh3d { layer: "buildings", tris: vec![wall(-5.0, 40.0, tower), wall(0.0, 150.0, part)], ..Default::default() };
        v.tiles.insert((0, 0), Tile::new(vec![m], 0, false, 1, false));
        v.shown = vec![(0, 0)];
        let b = BBox { min: place(o, [-5.0, -5.0]), max: place(o, [5.0, 5.0]) };
        v.look_at(&b, &[tower]);
        assert!((v.target[2] - 75.0).abs() < 1.0, "{:?}", v.target);
        assert!(v.dist > 150.0 * 2.0, "{}", v.dist);
        // Tiles coming later measure it again, until the camera is moved.
        let short = v.dist;
        v.tiles.insert((0, 0), Tile::new(vec![Mesh3d { layer: "buildings", tris: vec![wall(0.0, 300.0, part)], ..Default::default() }], 0, false, 2, false));
        v.reframe();
        assert!(v.dist > short);
        v.dist += 1.0;
        let moved = v.dist;
        v.tiles.insert((0, 0), Tile::new(Vec::new(), 0, false, 3, false));
        v.reframe();
        assert_eq!(v.dist, moved);
    }

    #[test]
    fn a_name_behind_a_building_is_hidden() {
        let mut v = View3d::default();
        let wall = |x: f32| Tri3d { p: [[x, -5.0, 0.0], [x, 5.0, 0.0], [x, 0.0, 20.0]], color: [0; 3], prim: Prim::Way(mapache_core::WayIdx(1)), face: Face3d::Wall, under: false, guessed: false };
        let m = Mesh3d { layer: "buildings", tris: vec![wall(10.0), wall(14.0)], ..Default::default() };
        v.tiles.insert((0, 0), Tile::new(vec![m], 0, false, 1, false));
        v.shown = vec![(0, 0)];
        let eye = [0.0, 0.0, 5.0];
        assert!(v.hidden(eye, [30.0, 0.0, 5.0], None));
        // Over it, or before it: seen.
        assert!(!v.hidden(eye, [30.0, 0.0, 60.0], None));
        assert!(!v.hidden(eye, [5.0, 0.0, 5.0], None));
    }

    #[test]
    fn shaded_is_grey_with_kinds_apart() {
        let is_grey = |c: Color32| c.r() == c.g() && c.g() == c.b();
        let water = shade("water", Face3d::Plain, [0xaa, 0xd3, 0xdf]);
        let park = shade("ground", Face3d::Plain, [0xc8, 0xfa, 0xcc]);
        let main = shade("roads", Face3d::Plain, [0x5f, 0x62, 0x69]);
        let path = shade("roads", Face3d::Plain, [0xc4, 0xb8, 0x9e]);
        for c in [water, park, main, path, shade("buildings", Face3d::Wall, [0xb8, 0x3a, 0x2e])] {
            assert!(is_grey(c));
        }
        // Water darker than any ground (the backdrop and the terrain's
        // grey included), streets apart from it.
        assert!(water.r() < 0xb0 && water.r() < park.r() && main.r() < path.r());
        assert!(main.r().abs_diff(water.r()) >= 16);
    }

    #[test]
    fn a_ray_meets_a_box() {
        assert!(meets_box([0.0, 0.0, 10.0], [0.0, 0.0, -1.0], [-1.0, -1.0, 0.0], [1.0, 1.0, 1.0]));
        assert!(!meets_box([5.0, 0.0, 10.0], [0.0, 0.0, -1.0], [-1.0, -1.0, 0.0], [1.0, 1.0, 1.0]));
        assert!(!meets_box([0.0, 0.0, 10.0], [0.0, 0.0, 1.0], [-1.0, -1.0, 0.0], [1.0, 1.0, 1.0]));
    }

    #[test]
    fn a_part_is_named_by_its_building() {
        use mapache_core::{DataSet, Meta};
        let mut ds = DataSet::new();
        let mut id = 0;
        let mut square = |ds: &mut DataSet, wid: i64, a: f64, b: f64, tags: &[(&str, &str)]| {
            let ns: Vec<_> = [(a, a), (a, b), (b, b), (b, a)]
                .iter()
                .map(|&(lat, lon)| {
                    id += 1;
                    ds.load_node(Meta { id, version: 1, ..Default::default() }, Default::default(), LatLon::from_degrees(lat, lon))
                })
                .collect();
            let t = ds.make_tags(tags.iter().copied());
            ds.load_way(Meta { id: wid, version: 1, ..Default::default() }, t, vec![ns[0], ns[1], ns[2], ns[3], ns[0]])
        };
        let b = square(&mut ds, 10, 0.0, 0.001, &[("building", "church"), ("name", "El Pilar")]);
        let part = square(&mut ds, 11, 0.0002, 0.0004, &[("building:part", "yes"), ("name", "Torre")]);
        let lone = square(&mut ds, 12, 0.002, 0.003, &[("building", "yes")]);
        ds.finish_load();
        assert_eq!(pointed_name(&ds, Prim::Way(part)), "El Pilar");
        assert_eq!(pointed_name(&ds, Prim::Way(b)), "El Pilar");
        assert_eq!(pointed_name(&ds, Prim::Way(lone)), "w12");
    }
}
