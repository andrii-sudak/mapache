//! "Download with a query": the objects matching a query in an area, from
//! openstreetmap.org through Overpass. The query is written in the same
//! syntax as search and filters (`building -addr:housenumber`) or directly
//! in Overpass QL, with `{{bbox}}` for the area.

use eframe::egui::{self, RichText};
use mapache_core::BBox;

use crate::i18n::{tr, trf};
use crate::icons;

/// Example queries, one click away.
const EXAMPLES: &[&str] = &["highway=bus_stop", "building -addr:housenumber", "amenity -name", "fixme | FIXME", "shop type:node"];

#[derive(Default)]
pub struct QueryWindow {
    pub open: bool,
    text: String,
    new_layer: bool,
    focus: bool,
}

/// What to run: Overpass QL, a short label, into a new layer.
pub struct Run {
    /// What was typed: search syntax or Overpass QL (`osm.download_query`).
    pub query: String,
    pub new_layer: bool,
}

impl QueryWindow {
    pub fn show(&mut self) {
        self.open = true;
        self.focus = true;
    }

    /// `area`: where the query looks, and whether it is the drawn download
    /// rectangle (else the visible map).
    pub fn ui(&mut self, ctx: &egui::Context, area: BBox, from_rectangle: bool) -> Option<Run> {
        if !self.open {
            return None;
        }
        let mut run = None;
        let mut open = true;
        egui::Window::new(tr("Download with a query")).id(egui::Id::unique("query_download_window")).open(&mut open).collapsible(false).default_width(460.0).show(ctx, |ui| {
            let size = mapache_core::measure::format_box(&area);
            let where_ = if from_rectangle { trf("In the download rectangle ({size})", &[("size", &size)]) } else { trf("In the visible map ({size})", &[("size", &size)]) };
            ui.label(icons::with("square-dashed", &where_));
            ui.add_space(crate::theme::space::S);
            let r = ui.add(
                egui::TextEdit::multiline(&mut self.text)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("building -addr:housenumber"),
            );
            if std::mem::take(&mut self.focus) {
                r.request_focus();
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                ui.label(crate::theme::hint(tr("Examples:")));
                for ex in EXAMPLES {
                    if ui.small_button(RichText::new(*ex).monospace()).clicked() {
                        self.text = ex.to_string();
                    }
                }
            });
            ui.label(crate::theme::hint(tr("Search syntax (key, key=value, -key, key~text, type:way, a | b) or Overpass QL with {{bbox}} for the area. Only matching objects come (with what they need), from openstreetmap.org.")));
            ui.add_space(crate::theme::space::S);
            let ql = if self.text.trim().is_empty() { Err(String::new()) } else { mapache_io::overpass::ql_for(&self.text, &area) };
            if let Ok(q) = &ql {
                egui::CollapsingHeader::new(tr("Overpass QL")).id_salt("query_ql").show(ui, |ui| {
                    ui.label(crate::theme::hint(q).monospace());
                });
            }
            if let Err(e) = &ql {
                if !e.is_empty() {
                    ui.label(RichText::new(icons::with("triangle-alert", &crate::i18n::tr_msg(e))).color(crate::theme::error(ui)));
                }
            }
            if (area.max.lat() - area.min.lat()) * (area.max.lon() - area.min.lon()) > 1.0 {
                ui.label(RichText::new(icons::with("triangle-alert", tr("A large area: the query may take long or time out"))).color(crate::theme::warning(ui)));
            }
            ui.add_space(crate::theme::space::M);
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.new_layer, tr("Into a new layer"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = ql.is_ok();
                    let go = ui.add_enabled(ok, egui::Button::new(icons::with("cloud-download", tr("Download")))).clicked();
                    let enter = ok && r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
                    if go || enter {
                        if ql.is_ok() {
                            run = Some(Run { query: self.text.clone(), new_layer: self.new_layer });
                        }
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.open = false;
                    }
                });
            });
        });
        if !open || run.is_some() {
            self.open = false;
        }
        run
    }
}
