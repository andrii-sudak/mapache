pub type Rgba = [u8; 4];

pub const fn rgb(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub const fn with_alpha(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

pub const LAYERS: usize = 11;
pub mod layer {
    pub const LANDUSE: u8 = 0;
    pub const STREAM: u8 = 1;
    pub const WATER: u8 = 2;
    pub const BUILDING: u8 = 3;
    pub const OTHER: u8 = 4;
    pub const PATH: u8 = 5;
    pub const MINOR: u8 = 6;
    pub const RAIL: u8 = 7;
    pub const SECONDARY: u8 = 8;
    pub const MAJOR: u8 = 9;
    pub const TOP: u8 = 10;
}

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

#[derive(Clone)]
pub struct Look {
    pub style: std::sync::Arc<crate::mapcss::Style>,
    pub filters: std::sync::Arc<mapache_core::filter::FilterSet>,
    pub zoom: Option<u8>,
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

pub fn dim(c: Rgba) -> Rgba {
    [c[0], c[1], c[2], (c[3] as u16 * 3 / 10) as u8]
}
