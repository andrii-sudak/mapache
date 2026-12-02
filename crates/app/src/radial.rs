//! The radial menu's rules, apart from its drawing (main.rs): when it
//! closes, and on which side of a button its tool's name goes.

use eframe::egui::{self, Align2, Color32, Vec2};
use mapache_core::{EastNorth, Prim};

/// The shadow under the menu's buttons and its labels, to stand apart
/// from the map: small, as a button's.
pub const SHADOW: egui::epaint::Shadow = egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(150) };

/// The frame of a label beside a button (its tool's name, why it can't
/// apply): the bars' frame with the buttons' shadow.
pub fn label_frame(style: &egui::Style) -> egui::Frame {
    crate::theme::bar_frame(style).shadow(SHADOW)
}

/// What the menu was shown for: the selection and the view then.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub selection: Vec<Prim>,
    pub center: EastNorth,
    pub scale: f64,
}

/// Whether the menu closes this frame: a button pressed anywhere but on
/// one of its own (on the map, a panel, the toolbar; a right click
/// elsewhere opens it again there), the view moved (zoom, pan, arrow
/// keys: the menu would stand over something else) or the selection
/// changed since it showed (the list, a search, a key). Esc and choosing
/// a tool close it too, where they are handled.
pub fn closes(pressed: bool, on_button: bool, shown: &Shown, now: &Shown) -> bool {
    (pressed && !on_button) || shown != now
}

/// Where a button's name goes, on the side away from the circle's middle
/// (`dir`: from the middle to the button): above the buttons at the top,
/// below those at the bottom, and beside the rest, right or left (a name
/// under a button on a slant would cover its neighbour). The name's
/// anchor, and the direction to push it out by (half the button and a
/// gap).
pub fn label_side(dir: Vec2) -> (Align2, Vec2) {
    // Within about 22° of straight up or down: above or below.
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
        // Nothing happening: it stays.
        assert!(!closes(false, false, &at, &at));
        // Pressing one of its buttons (to choose a tool): it stays.
        assert!(!closes(true, true, &at, &at));
        // Pressing anywhere else (the map, a panel): it closes.
        assert!(closes(true, false, &at, &at));
        // The map moved or zoomed under it.
        assert!(closes(false, false, &at, &shown(way.clone(), 5.0, 2.0)));
        assert!(closes(false, false, &at, &shown(way, 0.0, 1.0)));
        // Something else selected (from the list, a search).
        assert!(closes(false, false, &at, &shown(vec![Prim::Node(NodeIdx(3))], 0.0, 2.0)));
    }

    #[test]
    fn names_go_outside_the_circle() {
        // Screen directions: y grows down.
        assert_eq!(label_side(Vec2::new(1.0, 0.0)).0, Align2::LEFT_CENTER, "right: name on its right");
        assert_eq!(label_side(Vec2::new(-1.0, 0.2)).0, Align2::RIGHT_CENTER, "left: name on its left");
        assert_eq!(label_side(Vec2::new(0.1, -1.0)).0, Align2::CENTER_BOTTOM, "top: name above");
        assert_eq!(label_side(Vec2::new(-0.3, 1.0)).0, Align2::CENTER_TOP, "bottom: name below");
        // On a slant (bottom left), beside it: below it would cover the
        // next button.
        assert_eq!(label_side(Vec2::new(-0.66, 0.75)).0, Align2::RIGHT_CENTER);
        assert_eq!(label_side(Vec2::new(0.5, -0.86)).0, Align2::LEFT_CENTER);
        // Pushed out, away from the middle.
        assert_eq!(label_side(Vec2::new(0.0, -1.0)).1, Vec2::new(0.0, -1.0));
        assert_eq!(label_side(Vec2::new(-1.0, 0.0)).1, Vec2::new(-1.0, 0.0));
    }
}
