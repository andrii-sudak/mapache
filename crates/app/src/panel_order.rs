//! The order of the properties panel's sections (the modules' panels,
//! Fields, Tags, Member of, Members): the user moves one by dragging the
//! grip at the right of its header. Kept in the settings as the sections'
//! ids; a section never moved goes after the one before it by default, so
//! a new module's panel finds a place.

use eframe::egui;

use crate::i18n::tr;

/// The settings' key of the order.
const PREF: &str = "props.sections";

/// The sections in the saved order: `shown` (the ones there now, in their
/// default order) with the others ever saved, which keep their places for
/// when they show again.
fn arrange(shown: &[String], saved: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in saved {
        if !out.contains(s) {
            out.push(s.clone());
        }
    }
    for (i, s) in shown.iter().enumerate() {
        if out.contains(s) {
            continue;
        }
        // After the nearest section before it by default; first if none.
        let at = shown[..i].iter().rev().find_map(|p| out.iter().position(|o| o == p)).map_or(0, |p| p + 1);
        out.insert(at, s.clone());
    }
    out
}

/// `full` with section `id` moved to place `to` among those `shown`; the
/// others keep their places.
fn moved(full: &[String], shown: &[String], id: &str, to: usize) -> Vec<String> {
    let mut seen: Vec<String> = full.iter().filter(|f| shown.contains(f)).cloned().collect();
    let Some(from) = seen.iter().position(|s| s == id) else { return full.to_vec() };
    let s = seen.remove(from);
    seen.insert(to.min(seen.len()), s);
    let mut next = seen.into_iter();
    full.iter().map(|f| if shown.contains(f) { next.next().unwrap_or_else(|| f.clone()) } else { f.clone() }).collect()
}

/// The order to draw the sections `shown` (their ids, in the default
/// order) in: indices into `shown`.
pub fn order(shown: &[String]) -> Vec<usize> {
    let saved: Vec<String> = crate::theme::pref(PREF).unwrap_or_default();
    arrange(shown, &saved).iter().filter_map(|f| shown.iter().position(|s| s == f)).collect()
}

fn grip_id(section: &str) -> egui::Id {
    egui::Id::unique(("section-grip", section))
}

/// The grip that moves section `section`, in its header (first in the
/// header's buttons, so at its right end).
pub fn grip(ui: &mut egui::Ui, section: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, crate::theme::ROW), egui::Sense::hover());
    let r = ui.interact(rect, grip_id(section), egui::Sense::drag());
    let color = if r.hovered() || r.dragged() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, crate::icons::icon("grip-vertical"), egui::FontId::proportional(crate::theme::size::ROW_ICON), color);
    r.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tr("Drag to move this panel"));
}

/// After the sections are drawn (`spans`: each one's id and height, in
/// the order drawn; `shown`: the ids in the default order): while a grip
/// is dragged, where the section would go; let go, it goes there.
pub fn drop(ui: &egui::Ui, shown: &[String], spans: &[(String, egui::Rangef)]) {
    let ctx = ui.ctx();
    let stopped = ctx.drag_stopped_id();
    let Some((dragged, span)) = spans.iter().find(|(id, _)| ctx.is_being_dragged(grip_id(id)) || stopped == Some(grip_id(id))) else { return };
    let Some(y) = ctx.pointer_latest_pos().map(|p| p.y) else { return };
    let others: Vec<&egui::Rangef> = spans.iter().filter(|(id, _)| id != dragged).map(|(_, r)| r).collect();
    let to = others.iter().filter(|r| r.center() < y).count();
    if stopped.is_some() {
        let saved: Vec<String> = crate::theme::pref(PREF).unwrap_or_default();
        crate::theme::set_pref(PREF, &moved(&arrange(shown, &saved), shown, dragged, to));
        return;
    }
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let x = ui.max_rect().x_range();
    let p = ui.painter();
    // The section dimmed, and a line where it would go.
    p.rect_filled(egui::Rect::from_x_y_ranges(x, *span), crate::theme::ROW_RADIUS, ui.visuals().panel_fill.gamma_multiply(0.6));
    let at = match to {
        0 => others.first().map_or(span.min, |r| r.min),
        _ => others[to - 1].max,
    };
    p.hline(x, at, egui::Stroke::new(2.0, ui.visuals().selection.bg_fill));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn saved_order_first_new_sections_after_their_neighbour() {
        let shown = ids(&["module:Ontologies", "module:Brand", "fields", "tags", "members"]);
        // Nothing saved: the default order.
        assert_eq!(arrange(&shown, &[]), shown);
        // Tags moved up once; Lanes (not shown now) keeps its place; Brand,
        // never saved, goes after Ontologies, its neighbour by default.
        let saved = ids(&["tags", "module:Lanes", "module:Ontologies", "fields", "members"]);
        assert_eq!(arrange(&shown, &saved), ids(&["tags", "module:Lanes", "module:Ontologies", "module:Brand", "fields", "members"]));
    }

    #[test]
    fn a_move_keeps_the_hidden_ones_in_place() {
        let shown = ids(&["a", "b", "c"]);
        let full = ids(&["a", "x", "b", "c"]);
        assert_eq!(moved(&full, &shown, "c", 0), ids(&["c", "x", "a", "b"]));
        assert_eq!(moved(&full, &shown, "a", 2), ids(&["b", "x", "c", "a"]));
        assert_eq!(moved(&full, &shown, "b", 1), full, "to where it is: no change");
    }
}
