//! Icons for points on the map: the icon of each tagged point's preset (as
//! iD shows them), or the one a user rule gives, from one atlas texture
//! (scripts/make-poi-icons.sh). Groups of them can be hidden.

use std::collections::HashMap;

use eframe::egui::{self, Rect, TextureHandle};
use mapache_core::query::Query;
use mapache_core::{DataSet, NodeIdx, Prim};
use rustc_hash::FxHashMap;

const ATLAS: &[u8] = include_bytes!("../assets/poi/poi-icons.png");
const INDEX: &str = include_str!("../assets/poi/poi-icons.txt");
const CELL: f32 = 32.0;
const COLS: usize = 32;

/// Groups of points that can be hidden: id, name, Lucide icon.
pub const GROUPS: &[(&str, &str, &str)] = &[
    ("food", "Food and drink", "utensils"),
    ("shop", "Shops", "shopping-cart"),
    ("transport", "Transport", "bus"),
    ("leisure", "Leisure and tourism", "trees"),
    ("services", "Services and health", "briefcase"),
    ("other", "Other", "circle-dot"),
];

/// Which group a point belongs to, from its main tags.
pub fn group_of(ds: &DataSet, p: Prim) -> u8 {
    let t = |k| ds.tag(p, k);
    let food = matches!(t("amenity"), Some("restaurant" | "cafe" | "fast_food" | "bar" | "pub" | "ice_cream" | "food_court" | "biergarten"));
    let transport = t("public_transport").is_some()
        || t("railway").is_some()
        || t("aeroway").is_some()
        || matches!(t("highway"), Some("bus_stop" | "traffic_signals" | "crossing" | "stop" | "give_way" | "street_lamp" | "speed_camera"))
        || matches!(t("amenity"), Some("parking" | "parking_entrance" | "fuel" | "bicycle_parking" | "bicycle_rental" | "charging_station" | "bus_station" | "taxi" | "ferry_terminal" | "car_rental" | "motorcycle_parking"));
    let i = if food {
        0
    } else if t("shop").is_some() {
        1
    } else if transport {
        2
    } else if t("tourism").is_some() || t("leisure").is_some() || t("historic").is_some() || t("sport").is_some() {
        3
    } else if t("amenity").is_some() || t("healthcare").is_some() || t("office").is_some() || t("craft").is_some() || t("emergency").is_some() {
        4
    } else {
        5
    };
    i
}

/// The atlas, loaded once (the map and the icon picker share it).
pub fn atlas(ctx: &egui::Context) -> &'static Atlas {
    static ATLAS_ONCE: std::sync::OnceLock<Atlas> = std::sync::OnceLock::new();
    ATLAS_ONCE.get_or_init(|| Atlas::load(ctx))
}

/// The icons texture and where each icon is in it.
pub struct Atlas {
    pub tex: TextureHandle,
    index: HashMap<String, u16>,
    size: egui::Vec2,
}

impl Atlas {
    pub fn load(ctx: &egui::Context) -> Atlas {
        let img = image::load_from_memory(ATLAS).map(|i| i.to_rgba8()).unwrap_or_default();
        let size = egui::vec2(img.width() as f32, img.height() as f32);
        let color = crate::pictures::color_image(&img);
        let tex = ctx.load_texture("poi-icons", color, egui::TextureOptions::LINEAR);
        let index = INDEX.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).enumerate().map(|(i, n)| (n.to_string(), i as u16)).collect();
        Atlas { tex, index, size }
    }

    pub fn find(&self, name: &str) -> Option<u16> {
        self.index.get(name).copied()
    }

    /// The icon's place in the texture (0..1).
    pub fn uv(&self, i: u16) -> Rect {
        let (c, r) = (i as usize % COLS, i as usize / COLS);
        let min = egui::pos2(c as f32 * CELL / self.size.x, r as f32 * CELL / self.size.y);
        Rect::from_min_size(min, egui::vec2(CELL / self.size.x, CELL / self.size.y))
    }

    /// Every icon name (for pickers).
    pub fn names(&self) -> Vec<&str> {
        let mut v: Vec<(&str, u16)> = self.index.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        v.sort_by_key(|x| x.1);
        v.into_iter().map(|x| x.0).collect()
    }
}

/// What the map shows of the icons.
#[derive(Clone, Default)]
pub struct PoiView {
    pub on: bool,
    /// Hidden group ids.
    pub hidden: Vec<String>,
    /// The user's rules: points matching a query get this icon (""
    /// none). The first matching wins over the preset's.
    pub rules: Vec<(Query, String)>,
    /// Grows when rules change (the cache follows).
    pub version: u64,
}

/// A point's icon (whether a rule of the user's decided it) and group.
pub type PoiLook = ((Option<u16>, bool), u8);

/// The icon and group of points, worked out as they come into view and
/// kept until the data or the rules change.
#[derive(Default)]
pub struct PoiCache {
    key: (u64, u64, u64),
    map: FxHashMap<NodeIdx, PoiLook>,
}

impl PoiCache {
    pub fn get(&mut self, key: (u64, u64, u64), n: NodeIdx, f: impl FnOnce() -> PoiLook) -> PoiLook {
        if self.key != key {
            self.key = key;
            self.map.clear();
        }
        *self.map.entry(n).or_insert_with(f)
    }
}

/// The icon a point gets: a user rule's (true: a rule decided, even on
/// none), else its preset's.
pub fn icon_for(ds: &DataSet, p: Prim, view: &PoiView, presets: &mapache_presets::PresetIndex, atlas: &Atlas) -> (Option<u16>, bool) {
    for (q, icon) in &view.rules {
        if q.matches(ds, p) {
            return (atlas.find(icon), true);
        }
    }
    let icon = presets.match_prim(ds, p).and_then(|r| presets.get(r).icon.as_deref().and_then(|i| atlas.find(i)));
    (icon, false)
}
