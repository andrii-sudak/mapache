//! 3D view module (opt-in, ADR 0015): the data around a place in 3D, to
//! look at and to check how tagging reads in space. It is a viewer: it
//! only reads, and what isn't tagged is drawn with a usual value (a
//! road's class width, a tree's usual height, one level for a building),
//! never written.
//!
//! The app's 3D view draws layers that modules give (`Module::layers_3d`,
//! `Module::meshes`): this module gives the ground, water, roads and
//! trees, railways and barriers (bridges and tunnels by `layer`), and
//! buildings as plain boxes when the buildings module (which
//! draws them with their roofs and parts) is off. Its actions
//! (`view3d.*`) open the view and set its camera, layers and mode.
//!
//! Where things are: ground and water (`ground`), roads as ribbons
//! (`roads`), railways, barriers, bridges and tunnels with ramps and slabs
//! (`lines`), trees, named places as pins over their building's roof
//! (`places`), plain buildings as a fallback layer (`boxes`), guesses
//! marked (`Tri3d::guessed`), export to glTF/OBJ with every module's meshes
//! (`export`, `ActionContext::meshes`), terrain from AWS Terrain Tiles or
//! Spain's IGN MDT laid under every module's meshes (`terrain`: sources,
//! `Lattice`, `apply`, `load`; ADR 0017–0019). `view3d.*` actions only
//! show (`ActionOutput::show` → `Event::Show`).
//!
//! The app's one 3D window is `view3d.rs`, drawn by `view3d_gpu.rs` (flat
//! layers without depth in order across tiles, then what stands): 200 m
//! tiles from one origin (`Area3d`, ADR 0016; metres through
//! `Area3d::frame`), made in the background, kept, stale ones made again
//! after edits (`History::recent_changes`), walk mode, the map's imagery on
//! the ground (`Imagery::ground`); `app/src/terrain.rs` loads terrain in
//! the background.

mod actions;
pub mod barriers;
pub mod export;
pub mod boxes;
pub mod geom;
pub mod ground;
pub mod lines;
pub mod places;
pub mod railways;
pub mod roads;
pub mod terrain;
pub mod trees;

use mapache_core::geodesy::Flat;
use mapache_core::{BBox, DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput, Area3d, Face3d, Layer3d, Mesh3d, MeshJob, Module, ModuleInfo, Tri3d};
use serde_json::Value;

pub struct View3d;

/// Its layers, in the order the view lists them.
pub const LAYERS: &[Layer3d] = &[
    Layer3d { id: "ground", name: "Ground", fallback: false },
    Layer3d { id: "water", name: "Water", fallback: false },
    Layer3d { id: "roads", name: "Roads", fallback: false },
    Layer3d { id: "railways", name: "Railways", fallback: false },
    Layer3d { id: "barriers", name: "Barriers", fallback: false },
    Layer3d { id: "buildings", name: "Buildings", fallback: true },
    Layer3d { id: "trees", name: "Trees", fallback: false },
    Layer3d { id: "places", name: "Places", fallback: false },
];

/// What a layer is made from: the area (a tile), and its box in degrees.
pub struct Scope {
    /// Where metres are counted from, and how (`Area3d::frame`).
    pub frame: Flat,
    pub bbox: BBox,
    pub below: bool,
    pub area: Area3d,
}

impl Scope {
    pub fn new(area: &Area3d) -> Scope {
        Scope { frame: area.frame(), bbox: area.bbox(0.0), below: area.below, area: *area }
    }

    /// A ring cut to the tile.
    pub fn clip(&self, ring: &[geom::V2]) -> Vec<geom::V2> {
        geom::clip(ring, self.area.min, self.area.max)
    }

    /// Does this point (metres from the centre) belong to the tile?
    pub fn holds(&self, p: geom::V2) -> bool {
        self.area.holds(p)
    }

    /// The live areas `want` takes in reach of the tile: ways in its box,
    /// multipolygons (other relations, a `type=building` grouping its
    /// parts, aren't areas of their own).
    pub fn areas<'a>(&self, ds: &'a mapache_core::DataSet, want: impl Fn(Prim) -> bool + 'a) -> impl Iterator<Item = Prim> + 'a {
        ds.ways_in(&self.bbox)
            .into_iter()
            .map(Prim::Way)
            .chain(ds.relation_indices().filter(|&r| mapache_core::multipolygon::is_multipolygon(ds, r)).map(Prim::Relation))
            .filter(move |&p| ds.is_live(p) && want(p))
    }

    /// Polygons cut to the tile, as triangles.
    pub fn fill(&self, polys: &[geom::Polygon]) -> Vec<[geom::V2; 3]> {
        let mut tris = Vec::new();
        for (outer, holes) in polys {
            let outer = self.clip(outer);
            if outer.len() < 3 {
                continue;
            }
            let holes: Vec<Vec<geom::V2>> = holes.iter().map(|h| self.clip(h)).filter(|h| h.len() >= 3).collect();
            tris.extend(geom::triangulate(&outer, &holes));
        }
        tris
    }

    /// A way's line in metres from the centre.
    pub fn line(&self, ds: &mapache_core::DataSet, w: mapache_core::WayIdx) -> Vec<geom::V2> {
        ds.way(w).nodes.iter().map(|&n| geom::local(&self.frame, ds.coord(n))).collect()
    }

    /// 1 when this tile counts the object of `line`: the tile holding its
    /// first point (each object is counted once, by one tile).
    pub fn owns(&self, line: &[geom::V2]) -> usize {
        usize::from(line.first().is_some_and(|&q| self.holds(q)))
    }
}

/// An empty layer lying on the ground.
fn flat(layer: &'static str, order: i32) -> Mesh3d {
    Mesh3d { layer, flat: true, order, ..Default::default() }
}

/// A triangle of the plane at height `z`.
fn tri(t: &[geom::V2; 3], z: f32, color: [u8; 3], prim: Prim) -> Tri3d {
    Tri3d { p: t.map(|q| [q[0] as f32, q[1] as f32, z]), color, prim, face: Face3d::Plain, under: false, guessed: false }
}

/// The meshes of these layers from `ds` (the copy made for them).
pub fn build(ds: &DataSet, area: &Area3d, layers: &[&str]) -> Vec<Mesh3d> {
    let s = Scope::new(area);
    layers
        .iter()
        .flat_map(|&l| match l {
            "ground" => vec![ground::ground(ds, &s)],
            "water" => vec![ground::water(ds, &s)],
            "roads" => roads::roads(ds, &s),
            "railways" => railways::railways(ds, &s),
            "barriers" => vec![barriers::barriers(ds, &s)],
            "buildings" => vec![boxes::boxes(ds, &s)],
            "trees" => vec![trees::trees(ds, &s)],
            "places" => vec![places::places(ds, &s)],
            _ => Vec::new(),
        })
        .collect()
}

impl Module for View3d {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "view3d", name: "3D view", description: "The data around a place in 3D (ground, water, roads, railways, barriers, buildings, trees and named places), as tagged", opt_in: true, early: false }
    }

    fn actions(&self) -> Vec<mapache_editor::ActionSpec> {
        actions::specs()
    }

    fn run_action(&self, id: &str, params: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
        actions::run(id, params, cx)
    }

    fn layers_3d(&self) -> Vec<Layer3d> {
        LAYERS.to_vec()
    }

    fn meshes(&self, ds: &DataSet, area: &Area3d, layers: &[&'static str]) -> Option<MeshJob> {
        let layers = layers.to_vec();
        let wants = |l: &str| layers.contains(&l);
        let (g, w, r, b, t) = (wants("ground"), wants("water"), wants("roads"), wants("buildings"), wants("trees"));
        let (rail, bar, pois) = (wants("railways"), wants("barriers"), wants("places"));
        let s = Scope::new(area);
        let copy = mapache_core::excerpt::Excerpt::new(ds, &s.bbox, |ds, p| {
            (g && ground::ground_colour(ds, p).is_some()) || (w && (ground::is_water_area(ds, p) || ground::waterway_width(ds, p).is_some())) || (r && roads::wanted(ds, p)) || (b && boxes::wanted(ds, p)) || (t && trees::wanted(ds, p)) || (rail && railways::wanted(ds, p)) || (bar && barriers::wanted(ds, p)) || (pois && (places::wanted(ds, p) || boxes::wanted(ds, p)))
        });
        let area = *area;
        Some(Box::new(move || {
            let mut meshes = build(&copy.ds, &area, &layers);
            for m in &mut meshes {
                m.tris.iter_mut().for_each(|t| t.prim = copy.original(t.prim));
                m.edges.iter_mut().for_each(|e| e.prim = copy.original(e.prim));
            }
            for m in &mut meshes {
                m.labels.iter_mut().for_each(|l| l.prim = copy.original(l.prim));
            }
            meshes
        }))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta, NodeIdx};

    pub fn node(ds: &mut DataSet, lat: f64, lon: f64, tags: &[(&str, &str)]) -> Prim {
        let id = ds.node_count() as i64 + 1;
        let t = ds.make_tags(tags.iter().copied());
        Prim::Node(ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(lat, lon)))
    }

    pub fn way(ds: &mut DataSet, nodes: &[Prim], tags: &[(&str, &str)]) -> Prim {
        let id = ds.way_count() as i64 + 1;
        let t = ds.make_tags(tags.iter().copied());
        let nodes: Vec<NodeIdx> = nodes.iter().map(|p| if let Prim::Node(n) = p { *n } else { unreachable!() }).collect();
        Prim::Way(ds.load_way(Meta { id, version: 1, ..Default::default() }, t, nodes))
    }

    pub fn scope(below: bool) -> Scope {
        Scope::new(&Area3d::around(LatLon::from_degrees(0.0, 0.0), 300.0, below))
    }

    #[test]
    fn meshes_point_at_the_editors_objects() {
        let mut ds = DataSet::new();
        let a = node(&mut ds, 0.0, 0.0, &[]);
        let b = node(&mut ds, 0.0, 0.001, &[]);
        let c = node(&mut ds, 0.001, 0.001, &[]);
        let road = way(&mut ds, &[a, b], &[("highway", "residential")]);
        let park = way(&mut ds, &[a, b, c, a], &[("leisure", "park")]);
        let pond = way(&mut ds, &[a, c, b, a], &[("natural", "water")]);
        let tree = node(&mut ds, 0.0004, 0.0006, &[("natural", "tree")]);
        let _far = node(&mut ds, 1.0, 1.0, &[("natural", "tree")]);
        ds.finish_load();
        let area = Area3d::around(LatLon::from_degrees(0.0, 0.0), 300.0, false);
        let job = View3d.meshes(&ds, &area, &["ground", "water", "roads", "trees"]).unwrap();
        let meshes = job();
        let of = |l: &str| meshes.iter().find(|m| m.layer == l && m.flat == (l != "trees")).unwrap();
        assert!(of("ground").tris.iter().all(|t| t.prim == park) && of("ground").objects == 1);
        assert!(of("water").tris.iter().all(|t| t.prim == pond) && of("water").objects == 1);
        assert!(of("roads").tris.iter().all(|t| t.prim == road));
        assert!(of("trees").tris.iter().all(|t| t.prim == tree) && of("trees").objects == 1);
        // Only the layers asked for.
        assert!(View3d.meshes(&ds, &area, &["roads"]).unwrap()().iter().all(|m| m.layer == "roads"));
    }

    #[test]
    fn neighbouring_tiles_draw_each_thing_once() {
        let mut ds = DataSet::new();
        // A road and a wall across the line between two tiles, a park over it.
        let a = node(&mut ds, 0.0002, -0.0012, &[]);
        let b = node(&mut ds, 0.0001, 0.0003, &[]);
        let c = node(&mut ds, -0.0003, 0.0011, &[]);
        let d = node(&mut ds, 0.0006, 0.0006, &[]);
        let road = way(&mut ds, &[a, b, c], &[("highway", "residential")]);
        let _wall = way(&mut ds, &[a, b, c], &[("barrier", "wall")]);
        let _park = way(&mut ds, &[a, d, c, a], &[("leisure", "park")]);
        let _tree = node(&mut ds, 0.0, 0.0, &[("natural", "tree")]);
        ds.finish_load();
        let origin = LatLon::from_degrees(0.0, 0.0);
        let at = |x: f64, half: f64| Area3d { origin, min: [x - half, -half], max: [x + half, half], below: false, far: false, relief: false };
        let layers = ["ground", "roads", "barriers", "trees"];
        let count = |areas: &[Area3d]| {
            let meshes: Vec<Mesh3d> = areas.iter().flat_map(|a| build(&ds, a, &layers)).collect();
            (meshes.iter().map(|m| m.tris.len()).sum::<usize>(), meshes.iter().map(|m| m.objects).sum::<usize>())
        };
        let whole = count(&[at(0.0, 400.0)]);
        let halves = count(&[at(-200.0, 200.0), at(200.0, 200.0)]);
        // The park is cut in two (a triangle or two more), the rest the same.
        assert_eq!(whole.1, halves.1);
        let tris = |areas: &[Area3d], l: &str| areas.iter().flat_map(|a| build(&ds, a, &[l])).map(|m| m.tris.len()).sum::<usize>();
        for l in ["roads", "barriers", "trees"] {
            assert_eq!(tris(&[at(0.0, 400.0)], l), tris(&[at(-200.0, 200.0), at(200.0, 200.0)], l), "{l}");
        }
        assert!(halves.0 >= whole.0);
        let _ = road;
    }

    #[test]
    fn overlapping_areas_lie_the_same_way_in_every_tile() {
        let mut ds = DataSet::new();
        // Farmland and a wood overlapping across the line between two
        // tiles: the farmland is the bigger one, but the right tile holds
        // more of the wood.
        let deg = |m: f64| m / 111_320.0;
        let mut rect = |x0: f64, x1: f64, tags: &[(&str, &str)]| {
            let c = [(x0, -50.0), (x1, -50.0), (x1, 50.0), (x0, 50.0)].map(|(x, y)| node(&mut ds, deg(y), deg(x), &[]));
            way(&mut ds, &[c[0], c[1], c[2], c[3], c[0]], tags)
        };
        let farm = rect(-500.0, 100.0, &[("landuse", "farmland")]);
        let wood = rect(-50.0, 300.0, &[("natural", "wood")]);
        ds.finish_load();
        let origin = LatLon::from_degrees(0.0, 0.0);
        for x in [-200.0, 200.0] {
            let area = Area3d { origin, min: [x - 200.0, -200.0], max: [x + 200.0, 200.0], below: false, far: false, relief: false };
            let m = build(&ds, &area, &["ground"]).into_iter().find(|m| m.layer == "ground").unwrap();
            let last_farm = m.tris.iter().rposition(|t| t.prim == farm).unwrap();
            let first_wood = m.tris.iter().position(|t| t.prim == wood).unwrap();
            assert!(last_farm < first_wood, "the wood over the farmland in the tile at {x}");
        }
    }
}
