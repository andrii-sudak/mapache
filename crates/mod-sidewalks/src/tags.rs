//! Sidewalks as tags on the road: `sidewalk=both|left|right|no|separate`,
//! `sidewalk:left|right|both=yes|no|separate`, and per side
//! `sidewalk:<side>:surface|width|smoothness`. Read in any of the usual
//! forms, written back in one tidy form: the `sidewalk:<side>=*` keys.

use mapache_core::{DataSet, Prim, WayIdx};

/// What a side has. Unknown: nothing tagged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Presence {
    #[default]
    Unknown,
    Yes,
    No,
    /// Drawn as its own way (highway=footway + footway=sidewalk).
    Separate,
}

impl Presence {
    pub fn as_str(self) -> &'static str {
        match self {
            Presence::Unknown => "",
            Presence::Yes => "yes",
            Presence::No => "no",
            Presence::Separate => "separate",
        }
    }
    pub fn parse(v: &str) -> Option<Presence> {
        Some(match v {
            "yes" => Presence::Yes,
            "no" | "none" => Presence::No,
            "separate" => Presence::Separate,
            "" => Presence::Unknown,
            _ => return None,
        })
    }
}

/// The attributes kept per side.
pub const ATTRS: &[&str] = &["surface", "width", "smoothness"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub presence: Presence,
    pub surface: Option<String>,
    pub width: Option<String>,
    pub smoothness: Option<String>,
}

impl Side {
    pub fn attr(&self, k: &str) -> Option<&String> {
        match k {
            "surface" => self.surface.as_ref(),
            "width" => self.width.as_ref(),
            "smoothness" => self.smoothness.as_ref(),
            _ => None,
        }
    }
    pub fn set_attr(&mut self, k: &str, v: Option<String>) {
        match k {
            "surface" => self.surface = v,
            "width" => self.width = v,
            "smoothness" => self.smoothness = v,
            _ => {}
        }
    }
}

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;
const NAMES: [&str; 2] = ["left", "right"];

/// The two sides of a road, left and right as seen along the way.
pub fn read(ds: &DataSet, w: WayIdx) -> [Side; 2] {
    let p = Prim::Way(w);
    let tag = |k: &str| ds.tag(p, k);
    // sidewalk=both|left|right|no|separate|yes
    let plain: [Presence; 2] = match tag("sidewalk") {
        Some("both" | "yes") => [Presence::Yes; 2],
        Some("left") => [Presence::Yes, Presence::No],
        Some("right") => [Presence::No, Presence::Yes],
        Some("no" | "none") => [Presence::No; 2],
        Some("separate") => [Presence::Separate; 2],
        _ => [Presence::Unknown; 2],
    };
    let both = tag("sidewalk:both").and_then(Presence::parse);
    let mut out: [Side; 2] = Default::default();
    for (i, side) in out.iter_mut().enumerate() {
        let name = NAMES[i];
        side.presence = tag(&format!("sidewalk:{name}")).and_then(Presence::parse).or(both).unwrap_or(plain[i]);
        for &k in ATTRS {
            // Most specific first: this side, both sides, the plain key.
            let v = tag(&format!("sidewalk:{name}:{k}")).or_else(|| tag(&format!("sidewalk:both:{k}"))).or_else(|| tag(&format!("sidewalk:{k}")));
            side.set_attr(k, v.map(str::to_string));
        }
    }
    out
}

/// Every key `write` may set or remove.
fn all_keys() -> Vec<String> {
    let mut v = vec!["sidewalk".to_string()];
    for s in ["left", "right", "both"] {
        v.push(format!("sidewalk:{s}"));
        for k in ATTRS {
            v.push(format!("sidewalk:{s}:{k}"));
        }
    }
    for k in ATTRS {
        v.push(format!("sidewalk:{k}"));
    }
    v
}

/// The tag changes that make a road say `sides` (None removes a key).
/// Same on both sides → `sidewalk:both=yes|no|separate` and
/// `sidewalk:both:<attr>`; else per side (`sidewalk:left=yes`,
/// `sidewalk:right=no`). Never the plain `sidewalk=*` (discouraged by the
/// OSM US pedestrian schema; it's read, and replaced when written). Attributes stay only where
/// there is a sidewalk on the road (a separate one carries its own).
pub fn write(ds: &DataSet, w: WayIdx, sides: &[Side; 2]) -> Vec<(String, Option<String>)> {
    let p = Prim::Way(w);
    let mut want: Vec<(String, String)> = Vec::new();
    let [l, r] = [&sides[LEFT], &sides[RIGHT]];
    use Presence::*;
    match (l.presence, r.presence) {
        (Unknown, Unknown) => {}
        (a, b) if a == b => want.push(("sidewalk:both".into(), a.as_str().into())),
        (a, b) => {
            for (i, x) in [a, b].into_iter().enumerate() {
                if x != Unknown {
                    want.push((format!("sidewalk:{}", NAMES[i]), x.as_str().into()));
                }
            }
        }
    }
    for k in ATTRS {
        let lv = l.attr(k).filter(|_| l.presence == Yes);
        let rv = r.attr(k).filter(|_| r.presence == Yes);
        match (lv, rv) {
            (Some(a), Some(b)) if a == b => want.push((format!("sidewalk:both:{k}"), a.clone())),
            _ => {
                for (i, v) in [lv, rv].into_iter().enumerate() {
                    if let Some(v) = v {
                        want.push((format!("sidewalk:{}:{k}", NAMES[i]), v.clone()));
                    }
                }
            }
        }
    }
    let mut changes = Vec::new();
    for k in all_keys() {
        let new = want.iter().find(|(wk, _)| *wk == k).map(|(_, v)| v.clone());
        if ds.tag(p, &k) != new.as_deref() {
            changes.push((k, new));
        }
    }
    changes
}
