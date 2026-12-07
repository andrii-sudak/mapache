use eframe::egui::{self, Align2, Color32, Vec2};
use mapache_core::{EastNorth, Prim};

pub const SHADOW: egui::epaint::Shadow = egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(150) };

pub fn label_frame(style: &egui::Style) -> egui::Frame {
    crate::theme::bar_frame(style).shadow(SHADOW)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub selection: Vec<Prim>,
    pub center: EastNorth,
    pub scale: f64,
}

pub fn closes(pressed: bool, on_button: bool, shown: &Shown, now: &Shown) -> bool {
    (pressed && !on_button) || shown != now
}

pub fn label_side(dir: Vec2) -> (Align2, Vec2) {
    let dir = dir.normalized();
    if dir.x.abs() > 0.38 {
        if dir.x >= 0.0 { (Align2::LEFT_CENTER, Vec2::new(1.0, 0.0)) } else { (Align2::RIGHT_CENTER, Vec2::new(-1.0, 0.0)) }
    } else if dir.y < 0.0 {
        (Align2::CENTER_BOTTOM, Vec2::new(0.0, -1.0))
    } else {
        (Align2::CENTER_TOP, Vec2::new(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{NodeIdx, WayIdx};

    fn shown(sel: Vec<Prim>, x: f64, scale: f64) -> Shown {
        Shown { selection: sel, center: EastNorth::new(x, 0.0), scale }
    }

    #[test]
    fn what_closes_it() {
        let way = vec![Prim::Way(WayIdx(1))];
        let at = shown(way.clone(), 0.0, 2.0);
        assert!(!closes(false, false, &at, &at));
        assert!(!closes(true, true, &at, &at));
        assert!(closes(true, false, &at, &at));
        assert!(closes(false, false, &at, &shown(way.clone(), 5.0, 2.0)));
        assert!(closes(false, false, &at, &shown(way, 0.0, 1.0)));
        assert!(closes(false, false, &at, &shown(vec![Prim::Node(NodeIdx(3))], 0.0, 2.0)));
    }

    #[test]
    fn names_go_outside_the_circle() {
        assert_eq!(label_side(Vec2::new(1.0, 0.0)).0, Align2::LEFT_CENTER, "right: name on its right");
        assert_eq!(label_side(Vec2::new(-1.0, 0.2)).0, Align2::RIGHT_CENTER, "left: name on its left");
        assert_eq!(label_side(Vec2::new(0.1, -1.0)).0, Align2::CENTER_BOTTOM, "top: name above");
        assert_eq!(label_side(Vec2::new(-0.3, 1.0)).0, Align2::CENTER_TOP, "bottom: name below");
        assert_eq!(label_side(Vec2::new(-0.66, 0.75)).0, Align2::RIGHT_CENTER);
        assert_eq!(label_side(Vec2::new(0.5, -0.86)).0, Align2::LEFT_CENTER);
        assert_eq!(label_side(Vec2::new(0.0, -1.0)).1, Vec2::new(0.0, -1.0));
        assert_eq!(label_side(Vec2::new(-1.0, 0.0)).1, Vec2::new(-1.0, 0.0));
    }
}
