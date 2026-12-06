//! Modules: optional bundles of functionality (public transport, …) that
//! plug into the editor without it depending on them. A module brings
//!
//! - tools (they join the toolbox: menus, radial menu, palette, keys,
//!   scripts — run as `tool.<id>`),
//! - validator checks (run with the built-in ones),
//! - inspectors: panels for the selection described as data (rows with a
//!   status and objects to jump to, buttons that run actions), drawn by
//!   the app — the same contract scripts and WASM plugins will use.
//!
//! The app (or CLI) registers modules; users turn them on and off.

use mapache_core::{DataSet, Prim};
use mapache_tools::Tool;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize)]
pub struct ModuleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Off until the user turns it on (Settings → Modules).
    pub opt_in: bool,
    /// In early development: it works, but much is still missing or will
    /// change (Settings → Modules says so).
    pub early: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Warning,
    Error,
    Info,
}

/// One line of an inspector.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub icon: &'static str,
    pub text: String,
    pub detail: String,
    pub status: Status,
    /// Objects this row is about: clicking selects them.
    #[serde(skip)]
    pub prims: Vec<Prim>,
    /// Drawn a little in, under the row before it (what it belongs to).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub indent: bool,
}

impl Row {
    /// A row without a detail.
    pub fn new(icon: &'static str, text: impl Into<String>, status: Status, prims: Vec<Prim>) -> Row {
        Row { icon, text: text.into(), detail: String::new(), status, prims, indent: false }
    }
}

/// A button: an action with parameters. In list items only the icon
/// shows; the label is its tooltip.
#[derive(Clone, Debug, Serialize)]
pub struct Button {
    pub label: String,
    pub icon: &'static str,
    pub action: String,
    pub params: Value,
    /// Shown greyed out (e.g. "move up" on the first item, so the
    /// buttons of every row line up).
    pub enabled: bool,
    /// Shown on hover (empty: none): what a short label means.
    pub hint: String,
    /// Starts a new row of buttons. A panel whose buttons are given in
    /// rows lays each row across its whole width, its buttons sharing it.
    pub new_row: bool,
    /// Drawn on the map while the pointer is on the button (what it
    /// would do: where it cuts).
    pub marks: Vec<Mark>,
    /// While the pointer is on it, the map previews what its tool
    /// (`tool.*`) would do.
    pub preview: bool,
}

/// One entry of a list (a stop, a stretch of road, a gap…).
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub icon: &'static str,
    /// Short text before it, e.g. the stop number.
    pub badge: String,
    pub text: String,
    pub detail: String,
    pub status: Status,
    /// Objects it is about: hovering highlights them on the map, clicking
    /// shows them.
    #[serde(skip)]
    pub prims: Vec<Prim>,
    pub buttons: Vec<Button>,
}

/// A titled list in the panel (its own collapsible section).
#[derive(Clone, Debug, Serialize)]
pub struct List {
    pub id: &'static str,
    pub title: String,
    /// The number shown by the title (may count more than the items).
    pub count: usize,
    pub items: Vec<Item>,
    /// A click on an item opens it (selects it); else a click shows it on
    /// the map and a double-click selects it (items of what is being
    /// edited, as a route's stops).
    pub opens: bool,
}

/// Something to draw on the map while the inspector shows. Coordinates
/// are `[lat, lon]`.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Mark {
    /// A path travelled in this direction (drawn with arrows).
    Path { points: Vec<[f64; 2]> },
    /// A numbered (or labelled) spot.
    Spot { at: [f64; 2], label: String, status: Status },
    /// A break: from where something ends to where it goes on.
    Gap { from: [f64; 2], to: [f64; 2] },
    /// Where a way would be cut: a short stroke across it, at `at`, the
    /// way running towards `along` there (east, north), and a dashed line
    /// on to what makes the cut there (`to`: a building's corner).
    Cut { at: [f64; 2], along: [f64; 2], to: Option<[f64; 2]> },
}

/// A way of editing on the map: while on, a click on the map runs
/// `action` with the clicked object (`"target": "w123"`) and the place
/// (`"at": [lat, lon]`) instead of selecting.
#[derive(Clone, Debug, Serialize)]
pub struct MapMode {
    pub label: String,
    pub icon: &'static str,
    /// Shown on the map while the mode is on.
    pub hint: String,
    pub action: String,
    /// A click anywhere counts (inside an area, not only on an object:
    /// `"at"` without `"target"` there), and the action is previewed
    /// under the pointer; with ⇧ held the call has `"shift": true`.
    pub anywhere: bool,
    /// Turn it on by itself when the object is selected (a new route,
    /// still to trace).
    pub start: bool,
    /// Off after one click (a single placement: put it here, cut it
    /// there); else it stays on for more (stops one after another).
    pub once: bool,
}

/// A road junction drawn as a diagram: the streets around a node (arms)
/// and the turns between them, each with its state and what a click on
/// it does.
#[derive(Clone, Debug, Serialize)]
pub struct Junction {
    pub arms: Vec<Arm>,
    pub turns: Vec<Turn>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Arm {
    /// Stable reference ("w12/n34": the way and its next node).
    pub id: String,
    pub label: String,
    /// Direction from the junction, degrees clockwise from north.
    pub bearing: f32,
    /// Traffic can come in along it, and go out along it (one-ways).
    pub enter: bool,
    pub exit: bool,
    #[serde(skip)]
    pub prims: Vec<Prim>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnState {
    Allowed,
    /// Forbidden by a no_* restriction.
    No,
    /// The only way to go from its arm (only_*).
    Only,
    /// Forbidden because another turn is the only one allowed.
    NotOnly,
    /// One-way streets make it impossible.
    Impossible,
}

#[derive(Clone, Debug, Serialize)]
pub struct Turn {
    /// Indices into `arms`; `from == to` is a U-turn.
    pub from: usize,
    pub to: usize,
    /// left, right, straight, u
    pub kind: &'static str,
    pub state: TurnState,
    /// More about it (restrictions for some vehicles or hours…).
    pub detail: String,
    /// What a click on it does (the next state), if it can change.
    pub next: Option<Button>,
    #[serde(skip)]
    pub prims: Vec<Prim>,
}

/// A street seen across (sidewalks module): the road and what lies on
/// each side, left and right as seen along the way's direction. Edits
/// run `action` with {way, side: left|right|both, key, value}.
#[derive(Clone, Debug, Serialize)]
pub struct StreetProfile {
    pub way: String,
    pub label: String,
    /// 1: one-way along the way, -1: against it, 0: both ways.
    pub oneway: i8,
    pub lanes: Option<u32>,
    /// Left, right.
    pub sides: [StreetSide; 2],
    pub action: String,
    /// Where a sidewalk drawn apart goes by default: meters from the
    /// street's axis (half its width + 1.5).
    pub default_offset: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct StreetSide {
    /// yes, no, separate, or "" when unknown.
    pub presence: String,
    pub surface: Option<String>,
    pub width: Option<String>,
    pub smoothness: Option<String>,
    /// A separately drawn sidewalk runs along this side.
    pub separate_nearby: bool,
    /// Those sidewalks' ids ("w12").
    pub separate: Vec<String>,
}

/// A junction's crossings (sidewalks module): its roads as arms, and for
/// each whether there is a crossing over it, what kind and its kerbs.
/// Edits run `action` with {node, arm, key: type|kerb|tactile, value}.
#[derive(Clone, Debug, Serialize)]
pub struct Crossings {
    pub node: String,
    pub arms: Vec<CrossingArm>,
    pub action: String,
    /// The arm to show first (a crossing was selected): its id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CrossingArm {
    /// "w12/n34": the road and its next node from the junction.
    pub id: String,
    pub label: String,
    /// Degrees clockwise from north, as seen from the junction.
    pub bearing: f32,
    /// crossing=* (unmarked, marked, traffic_signals…), "" when none.
    pub crossing: String,
    /// crossing:markings=* (zebra, lines, no…), "" unknown.
    pub markings: String,
    /// Drawn as a footway=crossing way (else only a node on the road).
    pub drawn: bool,
    /// kerb=* of its kerbs (lowered, raised, flush…), "" unknown, and
    /// tactile_paving=*.
    pub kerb: String,
    pub tactile: String,
    #[serde(skip)]
    pub prims: Vec<Prim>,
}

/// Generating sidewalks for several streets (sidewalks module): how many,
/// and the call to run with the form's choices ({ways, beyond_kerb,
/// crossings, unknown}).
#[derive(Clone, Debug, Serialize)]
pub struct GenerateForm {
    pub ways: Vec<String>,
    /// Of them, how many have both sides drawn apart already.
    pub drawn: usize,
    pub action: String,
}

/// A building's (or several's) 3D tags as a form (buildings module):
/// each field's value when the selected agree, else `mixed`. Edits run
/// `action` with {key, value} (null or "" removes) on the selection.
#[derive(Clone, Debug, Serialize)]
pub struct BuildingForm {
    /// Building parts (building:part=*) rather than buildings.
    pub parts: bool,
    /// One building drawn as a way (it can be split into houses).
    pub splittable: bool,
    pub count: usize,
    pub fields: Vec<BuildingField>,
    /// Height worked out from the levels (and roof levels) when no
    /// height=* says it, in meters.
    pub estimated_height: Option<f64>,
    /// One object: where it is drawn in 3D, [start, eaves, top] in meters
    /// from the ground, and whether it is a roof alone (no walls).
    pub drawn: Option<[f64; 3]>,
    pub roof_only: bool,
    /// The building a part is in: its [start, eaves, top].
    pub host: Option<[f64; 3]>,
    pub action: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuildingField {
    pub key: &'static str,
    pub value: Option<String>,
    /// The selected objects disagree.
    pub mixed: bool,
}

impl BuildingForm {
    pub fn value(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|f| f.key == key).and_then(|f| f.value.as_deref())
    }
    pub fn mixed(&self, key: &str) -> bool {
        self.fields.iter().any(|f| f.key == key && f.mixed)
    }
}

/// A road's lanes seen from above (lanes module): each way's, left to
/// right as a driver going that way sees them, with their turn arrows.
/// Edits run `action` with {way, direction: forward|backward|both_ways,
/// key: count|turns, lane, value}.
#[derive(Clone, Debug, Serialize)]
pub struct LanesPanel {
    pub way: String,
    pub label: String,
    /// 1: one-way along the way, -1: against it, 0: both ways.
    pub oneway: i8,
    /// Along the way, and against it, left to right as driven.
    pub forward: Vec<PanelLane>,
    pub backward: Vec<PanelLane>,
    /// Centre lanes both ways use (a turn lane).
    pub both_ways: u32,
    /// The count is tagged, not guessed.
    pub tagged: bool,
    /// `cycleway` on the way's left and right (lane, track…).
    pub cycle: [Option<String>; 2],
    /// Which way each side's bike lane is ridden: None as usual, 1 along
    /// the way, -1 against it, 0 both ways.
    pub cycle_oneway: [Option<i8>; 2],
    /// Each side's parking.
    pub parking: [PanelParking; 2],
    /// Traffic drives on the left here.
    pub left_hand: bool,
    /// A lane's width where its own isn't said (m).
    pub lane_width: f32,
    /// Where on the road its way runs (`placement`): the lanes' direction,
    /// the lane (from the left as driven) and where on it (-1 its left
    /// edge as driven, 0 middle, 1 right edge); None: the road's middle.
    pub placement: Option<(String, usize, i8)>,
    /// The line between the two ways (`divider`), when said.
    pub divider: Option<String>,
    pub action: String,
}

/// A junction's lane connections: pick a road coming in, then which of its
/// lanes go on to which lanes of each road going out. `action` takes
/// {node, from, to, value} (value null: as usual).
#[derive(Clone, Debug, Serialize)]
pub struct ConnectivityPanel {
    pub node: String,
    pub arms: Vec<ConnArm>,
    /// Roads going through the junction (they need splitting there first).
    pub through: usize,
    /// The relations there: (from way, to way, connectivity value).
    pub links: Vec<(String, String, String)>,
    pub action: String,
}

/// A road at a junction, ending there.
#[derive(Clone, Debug, Serialize)]
pub struct ConnArm {
    pub way: String,
    pub label: String,
    /// Lanes driven toward the junction and away from it.
    pub lanes_in: usize,
    pub lanes_out: usize,
    /// A centre lane both ways use.
    pub bw: bool,
    /// The arrows of the lanes coming in, left to right as driven.
    pub turns_in: Vec<Vec<String>>,
    /// Which way it leaves the junction: unit vector, east and north.
    pub dir: [f32; 2],
    /// Its width in lanes, and where each lane coming in, going out and
    /// its centre lane is across it (lanes right of its middle, looking out
    /// from the junction along it).
    pub width: f32,
    pub x_in: Vec<f32>,
    pub x_out: Vec<f32>,
    pub x_bw: Option<f32>,
}

/// A side's parking in the lanes panel (`parking:<side>` and its
/// sub-keys).
#[derive(Clone, Debug, Default, Serialize)]
pub struct PanelParking {
    pub kind: Option<String>,
    pub orientation: Option<String>,
    pub restriction: Option<String>,
    pub fee: Option<String>,
    pub maxstay: Option<String>,
    pub access: Option<String>,
}

/// One lane in the lanes panel: its arrows (through, left…) and whether
/// it is a bus lane.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PanelLane {
    pub turns: Vec<String>,
    pub bus: bool,
    /// Its width in metres, when said (`width:lanes`).
    pub width: Option<f32>,
    /// Whether it may be left for the lane beside it (`change:lanes`: yes,
    /// no, not_left, not_right; empty: unsaid).
    pub change: String,
    /// Who else may use it, by mode (as the module lists them; empty:
    /// unsaid).
    pub access: Vec<String>,
}

/// Opening hours as a week (hours module): one field per key
/// (`opening_hours`, `opening_hours:kitchen`…).
#[derive(Clone, Debug, Serialize)]
pub struct HoursForm {
    pub count: usize,
    /// The objects it is about ("n1"), to tell one selection from another.
    pub ids: Vec<String>,
    pub fields: Vec<HoursField>,
    /// The tool that writes a field: {key, week} or {key, value}.
    pub action: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct HoursField {
    pub key: String,
    pub value: Option<String>,
    /// The selected objects disagree.
    pub mixed: bool,
    /// Monday to Sunday, then public holidays (the rest of the year when
    /// there are seasons); `None` when the value says more than weeks can
    /// show (sunrise, school holidays, comments…) or the objects disagree.
    pub week: Option<Vec<DayHours>>,
    /// Seasons: months (`Jun-Sep`) with a week of their own, whose days
    /// left unset follow `week`.
    pub seasons: Vec<HoursSeason>,
}

/// A season of opening hours: its months as written, and its week.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoursSeason {
    pub months: String,
    pub week: Vec<DayHours>,
}

/// One day of a week of opening hours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum DayHours {
    /// Not in the value (a weekday left out is closed; holidays left out
    /// follow their weekday).
    Unset,
    /// Said closed (`off`), with the rule's comment if it has one.
    Closed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
    /// Open in these spans, minutes from the day's midnight; an end past
    /// 1440 runs into the next day; times from 60000 are the sun's
    /// (`mapache_mod_hours::syntax::SUNRISE`…), 65535 an end not said. With
    /// the rule's comment if it has one.
    Open {
        spans: Vec<[u16; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
}

impl DayHours {
    /// Closed, no comment.
    pub const CLOSED: DayHours = DayHours::Closed { comment: None };

    /// Open in `spans`, no comment.
    pub fn open(spans: Vec<[u16; 2]>) -> DayHours {
        DayHours::Open { spans, comment: None }
    }

    /// The rule's comment.
    pub fn comment(&self) -> Option<&str> {
        match self {
            DayHours::Open { comment, .. } | DayHours::Closed { comment } => comment.as_deref(),
            DayHours::Unset => None,
        }
    }
}

/// A place's brand, operator or network from the Name Suggestion Index
/// (brands module).
#[derive(Clone, Debug, Serialize)]
pub struct BrandForm {
    /// Empty once the index is there; else what it is doing ("Loading
    /// the brand index…") or why it isn't.
    pub status: String,
    /// The entry the place's names say it is…
    pub matched: Option<BrandChoice>,
    /// …and the tags it would set.
    pub changes: Vec<BrandChange>,
    /// The entries for this kind of place where it is, to pick one.
    pub options: Vec<BrandChoice>,
    /// The tool that sets an entry's tags: {id}.
    pub action: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrandChoice {
    pub id: String,
    pub name: String,
    /// brand, operator, network or flag.
    pub kind: String,
    pub wikidata: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrandChange {
    pub key: String,
    /// The place's value now (none: added).
    pub from: Option<String>,
    pub to: String,
}

/// A panel about the selection: the parts it has, the rest left out
/// (`Inspector { title, summary, rows, ..Default::default() }`).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Inspector {
    pub title: String,
    pub summary: String,
    pub rows: Vec<Row>,
    pub buttons: Vec<Button>,
    pub lists: Vec<List>,
    pub marks: Vec<Mark>,
    /// The panel shows the selected relation's members its own way: the
    /// plain member list starts folded.
    pub replaces_members: bool,
    pub map_modes: Vec<MapMode>,
    /// A junction diagram (turn restrictions).
    pub junction: Option<Junction>,
    /// A street cross-section (sidewalks).
    pub profile: Option<StreetProfile>,
    /// A junction's crossings (sidewalks).
    pub crossings: Option<Crossings>,
    /// Sidewalks for several streets at once (sidewalks).
    pub generate: Option<GenerateForm>,
    /// Buildings' height, levels and roof (buildings).
    pub building: Option<BuildingForm>,
    /// A road's lanes and their arrows (lanes).
    pub lanes: Option<LanesPanel>,
    /// How a junction's lanes connect (lanes).
    pub connectivity: Option<ConnectivityPanel>,
    /// Opening hours as a week (hours).
    pub hours: Option<HoursForm>,
    /// A place's brand, operator or network (brands).
    pub brand: Option<BrandForm>,
    /// A button in the panel's header, at the right (an action on the
    /// whole thing, such as viewing it in 3D).
    pub corner: Option<Button>,
    /// Shown before the other modules' panels, right under the object's
    /// type (ontologies: what the object is comes first).
    pub first: bool,
}

/// What a module's own action works on: the active layer's data and
/// selection (none without a layer) and the presets in use.
pub struct ActionContext<'a> {
    pub ds: Option<&'a DataSet>,
    pub selection: &'a [Prim],
    pub presets: &'a mapache_presets::PresetIndex,
    /// Issues the user set aside (keys of `crate::issue_key`), so reports
    /// count what the Issues tab shows.
    pub ignored: &'a std::collections::BTreeSet<String>,
    /// The reference layers (GeoJSON, Shapefile… opened beside the data).
    pub references: &'a [crate::ReferenceLayer],
    /// The 3D layers' mesh jobs of every module on (`Editor::mesh_jobs`),
    /// for a module that exports the 3D view.
    pub meshes: Option<&'a MeshSource<'a>>,
}

/// What gives the mesh jobs of an area, for the layers a test says.
pub type MeshSource<'a> = dyn Fn(&Area3d, &dyn Fn(&str) -> bool) -> Vec<MeshJob> + 'a;

/// What a module's own action returns.
pub struct ActionOutput {
    pub value: Value,
    /// What its checks or panels show changed (a pack turned on): the
    /// data is checked again and panels are redrawn.
    pub refresh: bool,
    /// The action asks the app to show something (open the 3D view,
    /// move its camera): the editor passes `value` on as
    /// `Event::Show`. Without a window (the CLI) nothing happens.
    pub show: bool,
}

impl ActionOutput {
    pub fn value(value: Value) -> Self {
        ActionOutput { value, refresh: false, show: false }
    }
    pub fn refresh(value: Value) -> Self {
        ActionOutput { value, refresh: true, show: false }
    }
    pub fn show(value: Value) -> Self {
        ActionOutput { value, refresh: false, show: true }
    }
}

/// A layer of the 3D view (ADR 0015): what a module draws there.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Layer3d {
    /// "buildings", "roads"…: the same id from two modules is one layer.
    pub id: &'static str,
    pub name: &'static str,
    /// A plain version of what another module draws better (buildings as
    /// boxes, roads as ribbons): made only when no module on gives the
    /// same layer without being a fallback.
    pub fallback: bool,
}

/// A piece of the 3D view (a tile): the square from `min` to `max`, in
/// metres east and north of `origin`, which every tile of the view
/// shares and its meshes are measured from. Things belong to the tile
/// holding their first point (`holds`, the same sum for every tile), so
/// neighbours never draw them twice; areas are cut at its sides, and
/// lines go by their segments' middles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area3d {
    pub origin: mapache_core::LatLon,
    pub min: [f64; 2],
    pub max: [f64; 2],
    /// With what is below ground (levels underground, parts and tunnels).
    pub below: bool,
    /// Far from the eye: small things can be left out, shapes simplified.
    pub far: bool,
    /// Laid on the ground's elevation afterwards: what follows the ground
    /// all along (a wall) has points where its surface bends
    /// (`mapache_mod_view3d::terrain::along_ground`).
    pub relief: bool,
}

impl Area3d {
    /// One square reaching `half` metres each way around `center`.
    pub fn around(center: mapache_core::LatLon, half: f64, below: bool) -> Area3d {
        Area3d { origin: center, min: [-half, -half], max: [half, half], below, far: false, relief: false }
    }

    /// Does this point (metres from the origin) belong here? Half-open,
    /// so a point on the side between two tiles belongs to one.
    pub fn holds(&self, p: [f64; 2]) -> bool {
        (self.min[0]..self.max[0]).contains(&p[0]) && (self.min[1]..self.max[1]).contains(&p[1])
    }

    /// The metres of the view about `origin`: the one conversion every
    /// module, the terrain, the imagery and the camera share, so they
    /// line up.
    pub fn frame(&self) -> mapache_core::geodesy::Flat {
        mapache_core::geodesy::Flat::new(self.origin)
    }

    /// Its box in degrees, `margin` metres wider each way.
    pub fn bbox(&self, margin: f64) -> mapache_core::BBox {
        let f = self.frame();
        let (s, w) = f.to_deg([self.min[0] - margin, self.min[1] - margin]);
        let (n, e) = f.to_deg([self.max[0] + margin, self.max[1] + margin]);
        mapache_core::BBox::from_degrees(s, w, n, e)
    }
}

/// How a triangle is coloured in the view's modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face3d {
    /// A wall: one clay colour when shaded, its own in Colour mode.
    Wall,
    /// A roof: a shade apart from walls when shaded.
    Roof,
    /// Ground, water, roads, trees: their own colour in every mode.
    Plain,
}

/// A triangle in metres from the area's centre (x east, y north, z up),
/// counter-clockwise seen from its front.
#[derive(Clone, Debug)]
pub struct Tri3d {
    pub p: [[f32; 3]; 3],
    pub color: [u8; 3],
    /// What it belongs to (pointing at it names it, clicking selects it).
    pub prim: Prim,
    pub face: Face3d,
    /// Below ground (drawn faint, as seen through the ground).
    pub under: bool,
    /// Drawn with a usual value because one isn't tagged (a building's
    /// height, a road's width): tinted when the view shows guesses.
    pub guessed: bool,
}

/// A line along a solid's edge, in the same metres.
#[derive(Clone, Debug)]
pub struct Edge3d {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub prim: Prim,
    /// A floor's line along a wall (drawn faint), not an edge.
    pub floor: bool,
}

/// A name shown over a point (a place's pin), in the same metres.
#[derive(Clone, Debug)]
pub struct Label3d {
    pub at: [f32; 3],
    /// Whose name.
    pub prim: Prim,
}

/// One layer's geometry.
#[derive(Clone, Debug, Default)]
pub struct Mesh3d {
    pub layer: &'static str,
    /// Lies on the ground (landuse, water, roads): drawn under everything
    /// that stands, without depth, in the order of `order` and then of
    /// its triangles (later ones on top), so flat things never flicker
    /// against each other.
    pub flat: bool,
    pub order: i32,
    /// On uneven ground, each object keeps its shape and sits on the
    /// lowest ground under its foot (a building, a tree); otherwise each
    /// corner follows the ground (a road, a wall).
    pub rigid: bool,
    pub tris: Vec<Tri3d>,
    pub edges: Vec<Edge3d>,
    /// How many objects it draws.
    pub objects: usize,
    /// Names to show over points.
    pub labels: Vec<Label3d>,
    /// Rigid objects that sit on uneven ground together (a building's
    /// parts, by the building): (object, its group).
    pub seat_with: Vec<(Prim, Prim)>,
    /// A group's footprint (its building's outline, metres from the
    /// origin): it sits on the lowest ground under these points, the same
    /// in every tile holding some of its parts.
    pub feet: Vec<(Prim, Vec<[f32; 2]>)>,
    /// A normal at each corner of each triangle (as `tris`), for light
    /// that changes smoothly across them (the ground's slopes); empty:
    /// each face lit by its own.
    pub normals: Vec<[[f32; 3]; 3]>,
}

/// A module's meshes made away from the editor's data: the module copies
/// what it needs (`Module::meshes`, on the editor's thread), this makes
/// the geometry (on any thread).
pub type MeshJob = Box<dyn FnOnce() -> Vec<Mesh3d> + Send>;

/// A background map a module adds (`Module::imagery`): tiles
/// `{z}/{x}/{y}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Imagery {
    pub id: &'static str,
    pub name: &'static str,
    /// The tiles' address, with `{z}`, `{x}` and `{y}`.
    pub url: &'static str,
    pub max_zoom: u8,
    /// What it credits, shown on the map.
    pub attribution: &'static str,
}

pub trait Module: Send + Sync {
    fn info(&self) -> ModuleInfo;
    /// Servers it adds to the table while it is on (ADR 0027): another
    /// map run with OpenStreetMap's software. Only modules built into
    /// Mapache can: a server added elsewhere could take a token.
    fn servers(&self) -> Vec<mapache_io::osm_auth::ServerInfo> {
        Vec::new()
    }
    /// Background maps it adds while it is on.
    fn imagery(&self) -> Vec<Imagery> {
        Vec::new()
    }
    /// It works with real places only (brands…): on a map that isn't of
    /// the Earth it does nothing, and Settings says so (ADR 0027).
    fn earth_only(&self) -> bool {
        false
    }
    fn tools(&self) -> Vec<Box<dyn Tool>> {
        Vec::new()
    }
    /// Actions of its own (`<module>.<name>`) besides its tools: queries,
    /// reports and the module's own settings. They never edit the data
    /// (edits are tools, undoable), so they aren't journaled.
    fn actions(&self) -> Vec<crate::ActionSpec> {
        Vec::new()
    }
    /// Run one of `actions()`.
    fn run_action(&self, id: &str, _params: &Value, _cx: &ActionContext) -> Result<ActionOutput, String> {
        Err(format!("unknown action: {id}"))
    }
    fn checks(&self) -> Vec<mapache_validator::Check> {
        Vec::new()
    }
    /// The codes and titles of the issues its checks report (to turn
    /// them on and off).
    fn check_catalog(&self) -> Vec<(&'static str, &'static str)> {
        Vec::new()
    }
    /// Codes of its checks that are off until the user turns them on.
    fn off_by_default(&self) -> Vec<&'static str> {
        Vec::new()
    }
    /// A panel for this selection, if the module has something to say.
    fn inspect(&self, _ds: &DataSet, _sel: &[Prim]) -> Option<Inspector> {
        None
    }
    /// The layers it draws in the 3D view.
    fn layers_3d(&self) -> Vec<Layer3d> {
        Vec::new()
    }
    /// Its meshes for these layers (ids of `layers_3d()`) in this area:
    /// what they need copied now, the geometry made by the job.
    fn meshes(&self, _ds: &DataSet, _area: &Area3d, _layers: &[&'static str]) -> Option<MeshJob> {
        None
    }
    /// The user's settings, at start and when they change
    /// (`Editor::apply_settings`): what the module reads from them.
    fn apply_settings(&self, _settings: &crate::config::Settings) {}
    /// The interface's language changed (`Editor::set_language`).
    fn set_language(&self, _lang: &str) {}
}
