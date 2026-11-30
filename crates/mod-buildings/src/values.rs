//! Tag values the module reads and offers: roof shapes' misspellings,
//! compass points, materials, keys used by mistake. (Tag values, not
//! texts to translate.)

use crate::ROOF_SHAPES;

/// The shape a roof:shape value means: a shape drawn, "many" (several
/// shapes: drawn flat), or a known misspelling's shape. None for values
/// nobody documents.
pub fn roof_shape(v: &str) -> Option<&'static str> {
    let t = v.trim();
    if let Some(s) = ROOF_SHAPES.iter().find(|s| s.eq_ignore_ascii_case(t)) {
        return Some(s);
    }
    roof_alias(t).or((t == "many").then_some("many"))
}

/// Values used for roof:shape that mean a documented one.
pub fn roof_alias(v: &str) -> Option<&'static str> {
    Some(match v.trim().to_lowercase().as_str() {
        "pitched" | "gable" | "2 faces (pitched)" | "2 face (pitched)" | "double_pitched" | "dual_pitched" => "gabled",
        "lean_to" | "monopitch" | "mono_pitched" | "mono-pitched" | "sloped" | "shed" | "single_pitched" => "skillion",
        "hip" | "4 faces (hipped)" | "4 face (hipped)" => "hipped",
        "half_hipped" | "halfhipped" => "half-hipped",
        "pyramid" | "pyramidical" => "pyramidal",
        "side-hipped" => "side_hipped",
        "mixed" | "mix" | "multi" | "multiple" | "complex" | "combination" => "many",
        "conical" => "cone",
        "onion_dome" => "onion",
        "barrel" | "arched" | "curved" => "round",
        _ => return None,
    })
}

/// building:material values documented (the walls' outer surface), the
/// common ones first.
pub const WALL_MATERIALS: &[&str] = &[
    "brick", "plaster", "concrete", "stone", "wood", "glass", "metal", "cement_block", "timber_framing", "steel", "mirror", "sandstone", "limestone", "marble", "clay", "loam", "adobe", "mud", "rammed_earth", "reed", "bamboo", "copper", "slate", "tiles", "pebbledash", "metal_plates", "tin", "plastic", "vinyl", "solar_panels", "tyres", "masonry",
];

/// roof:material values documented, the common ones first.
pub const ROOF_MATERIALS: &[&str] = &["roof_tiles", "concrete", "metal", "tar_paper", "slate", "glass", "copper", "gravel", "grass", "plants", "thatch", "wood", "stone", "asbestos", "eternit", "metal_sheet", "plastic", "solar_panels"];

/// Keys used for 3D tags by mistake, and the key meant.
pub const KEY_MISTAKES: &[(&str, &str)] = &[
    ("roof:type", "roof:shape"),
    ("roof_shape", "roof:shape"),
    ("building:roof:shape", "roof:shape"),
    ("roof:form", "roof:shape"),
    ("building:height", "height"),
    ("building:min_height", "min_height"),
    ("roof:color", "roof:colour"),
    ("building:color", "building:colour"),
    ("building:roof:colour", "roof:colour"),
    ("roof_colour", "roof:colour"),
    ("building:roof:material", "roof:material"),
    ("building:levels:aboveground", "building:levels"),
    ("levels", "building:levels"),
    ("roof:slope", "roof:angle"),
    ("roof:pitch", "roof:angle"),
];

/// The 16 compass points roof:direction takes, from north clockwise.
const COMPASS: [&str; 16] = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];

/// A roof:direction value as degrees clockwise from north (where the
/// roof's main slope faces): a number, or N, NNE, NE…
pub fn direction(v: &str) -> Option<f64> {
    let t = v.trim().trim_end_matches('°').trim();
    if let Ok(d) = t.parse::<f64>() {
        return d.is_finite().then(|| d.rem_euclid(360.0));
    }
    COMPASS.iter().position(|c| c.eq_ignore_ascii_case(t)).map(|i| i as f64 * 22.5)
}

/// A roof:angle value: degrees between 0 and 90 (not included).
pub fn angle(v: &str) -> Option<f64> {
    let t = v.trim().trim_end_matches('°').trim();
    t.parse::<f64>().ok().filter(|a| *a > 0.0 && *a < 90.0)
}
