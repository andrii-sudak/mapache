//! Shared style vocabulary: colors, draw layers and their levels of
//! detail. The styles themselves are MapCSS (see `mapcss`).

pub type Rgba = [u8; 4];

pub const fn rgb(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub const fn with_alpha(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// Draw layers, bottom to top. Segments are drawn layer by layer across
/// all chunks so z-order holds globally.
pub const LAYERS: usize = 11;
pub mod layer {
    pub const LANDUSE: u8 = 0;
    /// Streams, ditches, drains: countless at country scale.
    pub const STREAM: u8 = 1;
    /// Rivers, canals, lakes.
    pub const WATER: u8 = 2;
    pub const BUILDING: u8 = 3;
    pub const OTHER: u8 = 4;
    pub const PATH: u8 = 5;
    pub const MINOR: u8 = 6;
    pub const RAIL: u8 = 7;
    /// Secondary and tertiary roads.
    pub const SECONDARY: u8 = 8;
    /// Motorways, trunks, primaries: visible at any zoom.
    pub const MAJOR: u8 = 9;
    /// Over everything: crossings (a footpath or cycleway across a road
    /// is drawn over the road), and styles' highest z-index.
    pub const TOP: u8 = 10;
}

/// Level of detail: largest scale (meters per point) at which a layer is
/// still drawn. Zoomed out to a country, buildings and footpaths are
/// sub-pixel noise that would cost millions of draws.
pub fn layer_max_scale(layer: usize) -> f32 {
    match layer as u8 {
        layer::LANDUSE => 80.0,
        layer::STREAM => 40.0,
        layer::WATER => 400.0,
        layer::BUILDING => 15.0,
        layer::OTHER => 15.0,
        layer::PATH => 20.0,
        layer::MINOR => 60.0,
        layer::RAIL => 200.0,
        layer::SECONDARY => 300.0,
        _ => f32::INFINITY,
    }
}

/// Everything that decides how data looks: the style and the view
/// filters. Scenes rebuild when it changes.
#[derive(Clone)]
pub struct Look {
    pub style: std::sync::Arc<crate::mapcss::Style>,
    pub filters: std::sync::Arc<mapache_core::filter::FilterSet>,
    /// The zoom level, for styles with zoom ranges (None: the style has
    /// none, scenes needn't rebuild when zooming).
    pub zoom: Option<u8>,
    /// Ways not yet uploaded get a halo in the style's "new" color (they
    /// keep their own color).
    pub highlight_new: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { style: std::sync::Arc::new(crate::mapcss::Style::dark()), filters: Default::default(), zoom: None, highlight_new: true }
    }
}

impl Look {
    pub fn same(&self, o: &Look) -> bool {
        std::sync::Arc::ptr_eq(&self.style, &o.style) && std::sync::Arc::ptr_eq(&self.filters, &o.filters) && self.zoom == o.zoom && self.highlight_new == o.highlight_new
    }
}

/// Faded color for dimmed (filtered) objects.
pub fn dim(c: Rgba) -> Rgba {
    [c[0], c[1], c[2], (c[3] as u16 * 3 / 10) as u8]
}
