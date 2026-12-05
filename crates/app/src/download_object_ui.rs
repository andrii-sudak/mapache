//! "Download objects": objects by id, as JOSM's Download object, from
//! free text: whatever is pasted (ids with their type, `way/45`, an
//! openstreetmap.org address) is read as it is typed (`OsmId::parse_list`),
//! and what it names is shown before downloading (`osm.download_object`).
//! It stays open while they come and, unless all came, says which didn't:
//! deleted on the server (with a way to its history) or never there.

use eframe::egui::{self, RichText};
use mapache_core::OsmId;
use serde_json::Value;

use crate::i18n::{tr, trf, trn};
use crate::icons;
use crate::theme::space;

pub struct ObjectWindow {
    pub open: bool,
    pub text: String,
    focus: bool,
    new_layer: bool,
    /// Relations with their members.
    members: bool,
    /// With members: how many levels of member relations come with their
    /// own members too (0: none; -1: all the way down).
    levels: i64,
    /// Also the ways and relations that use them.
    referrers: bool,
    /// The ids being downloaded, as the action has them.
    waiting: Option<Value>,
    /// How the last download went, until the text changes.
    outcome: Option<Outcome>,
    /// Download once, as if pressed (`MAPACHE_OBJECTS_RUN`, UI checks).
    pub press: bool,
}

impl Default for ObjectWindow {
    fn default() -> Self {
        ObjectWindow { open: false, text: String::new(), focus: false, new_layer: false, members: true, levels: 0, referrers: false, waiting: None, outcome: None, press: false }
    }
}

/// How a download went: what came, what the server has deleted (and at
/// which version), what it never had; or why it failed.
enum Outcome {
    Done { downloaded: Vec<OsmId>, deleted: Vec<(OsmId, u32)>, missing: Vec<OsmId> },
    Failed(String),
}

/// What the window asks for.
pub enum Ask {
    Download(Run),
    /// The history of an object the server has deleted.
    History(OsmId),
    /// Stop its download.
    Cancel,
}

/// What to download.
pub struct Run {
    pub ids: Vec<OsmId>,
    pub new_layer: bool,
    pub members: bool,
    /// As `osm.download_object` takes it: -1, all the way down.
    pub levels: i64,
    pub referrers: bool,
}

impl Run {
    /// The ids as `osm.download_object` takes them.
    pub fn ids_json(&self) -> Value {
        Value::Array(self.ids.iter().map(|i| Value::String(i.to_string())).collect())
    }
}

fn ids(v: &Value) -> Vec<OsmId> {
    v.as_array().into_iter().flatten().filter_map(|i| i.as_str()?.parse().ok()).collect()
}

impl ObjectWindow {
    /// Open, with `text` in the field (from the palette) if any.
    pub fn show(&mut self, text: Option<&str>) {
        if let Some(t) = text {
            self.text = t.to_string();
        }
        self.open = true;
        self.focus = true;
    }

    /// The ids of the download it waits for (`osm.download_object`'s
    /// "ids"), if any.
    pub fn waiting(&self) -> Option<&Value> {
        self.waiting.as_ref()
    }

    /// The download it asked for started (`ids`), or was refused (None).
    pub fn started(&mut self, ids: Option<Value>) {
        self.waiting = ids;
        self.outcome = None;
    }

    /// Its download came (the action's result): all of it closes the
    /// window; else it says which didn't.
    pub fn finished(&mut self, result: &Value) {
        self.waiting = None;
        let deleted: Vec<(OsmId, u32)> = result["deleted"].as_array().into_iter().flatten().filter_map(|d| Some((d["id"].as_str()?.parse().ok()?, d["version"].as_u64()? as u32))).collect();
        let (downloaded, missing) = (ids(&result["downloaded"]), ids(&result["missing"]));
        if deleted.is_empty() && missing.is_empty() {
            self.open = false;
            self.outcome = None;
        } else {
            self.outcome = Some(Outcome::Done { downloaded, deleted, missing });
        }
    }

    /// Its download failed (cancelled: nothing to say).
    pub fn failed(&mut self, why: &str) {
        self.waiting = None;
        self.outcome = (why != "cancelled").then(|| Outcome::Failed(why.to_string()));
    }

    /// `server`: where they come from (`Editor::data_server`), as shown.
    /// `stage`: how its download is coming, while it is the one loading
    /// (shown here, in place of the loading card).
    pub fn ui(&mut self, ctx: &egui::Context, server: &str, stage: Option<&str>) -> Option<Ask> {
        if !self.open {
            return None;
        }
        let mut ask = None;
        let mut open = true;
        crate::theme::window(ctx, tr("Download objects"), egui::Id::unique("download_object_window")).open(&mut open).collapsible(false).default_width(520.0).min_width(420.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(trf("Ids or addresses of objects on {server}", &[("server", &server)]));
                crate::theme::info(ui, tr("Each with its type: n123, w45, r6, node/123, way 45, or an openstreetmap.org address. Separated by commas, spaces or lines."));
            });
            ui.add_space(space::S);
            let r = ui.add(egui::TextEdit::multiline(&mut self.text).font(egui::TextStyle::Monospace).desired_rows(3).desired_width(f32::INFINITY).hint_text("w123, n456, https://www.openstreetmap.org/relation/789"));
            if std::mem::take(&mut self.focus) {
                r.request_focus();
            }
            if r.changed() {
                self.outcome = None;
            }
            // What the text names, read as it is typed.
            let (ids, bad) = OsmId::parse_list(&self.text);
            ui.add_space(space::S);
            if !ids.is_empty() {
                let mut list = ids.iter().take(12).map(ToString::to_string).collect::<Vec<_>>().join(", ");
                if ids.len() > 12 {
                    list.push_str(", …");
                }
                ui.label(crate::theme::hint(format!("{} · {list}", trn("{n} object", "{n} objects", ids.len()))));
            }
            if !bad.is_empty() {
                let c = crate::theme::warning(ui);
                ui.label(RichText::new(trf("Not understood (an id needs n, w or r before it): {text}", &[("text", &bad.join(", "))])).small().color(c));
            }
            ui.add_space(space::L);
            ui.checkbox(&mut self.members, tr("Relations with their members"));
            // Under it: further down, only with members.
            ui.spacing_mut().indent = crate::theme::space::L;
            ui.indent("levels", |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(self.members, |ui| {
                        ui.label(tr("Sublevels of member relations"));
                        // Below 0: all the way down, written ∞.
                        let n = crate::theme::Number::new(&mut self.levels)
                            .range(-1..=20)
                            .formatter(|v, _| if v < 0.0 { "∞".to_string() } else { format!("{v:.0}") })
                            .parser(|t| if matches!(t.trim(), "∞" | "-1" | "inf") { Some(-1.0) } else { t.trim().parse().ok() });
                        ui.add(n);
                    });
                    // Outside the greyed part, so it reads without members too.
                    crate::theme::info(ui, tr("How many levels deep to fetch nested members of relations:\n\n0: Direct members only (nested relations come without their members)\n\n1: Members of nested relations\n\n2: Members of the relations nested in those, and so on\n\n∞ (click the left arrow at 0): All levels\n\nClick the arrows to step by 1 (hold to repeat, or hold Shift to step by 10). You can also drag the number, or double-click to type a value. Loops are skipped automatically (each relation is fetched once). Requests exceeding 50,000 objects are blocked, so download the area instead."));
                });
            });
            ui.checkbox(&mut self.referrers, tr("Also the ways and relations that use them"));
            ui.checkbox(&mut self.new_layer, tr("Into a new layer"));
            if let Some(o) = &self.outcome {
                ui.add_space(space::L);
                if let Some(id) = outcome_ui(ui, o, server) {
                    ask = Some(Ask::History(id));
                }
            }
            ui.add_space(space::L);
            ui.horizontal(|ui| {
                if self.waiting.is_some() {
                    ui.spinner();
                    // Queued behind another download until it starts.
                    ui.label(crate::theme::hint(stage.map_or_else(|| tr("Waiting for another download to finish").to_string(), str::to_string)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if stage.is_some() {
                        if ui.button(tr("Cancel")).on_hover_text(icons::shortcut("Escape")).clicked() {
                            ask = Some(Ask::Cancel);
                        }
                    } else {
                        let ok = !ids.is_empty() && bad.is_empty() && self.waiting.is_none();
                        let go = ui.add_enabled(ok, egui::Button::new(icons::with("cloud-download", tr("Download")))).on_hover_text(trf("{keys} in the field", &[("keys", &icons::shortcut("Cmd+Enter"))])).clicked();
                        let enter = ok && r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
                        if go || enter || (ok && std::mem::take(&mut self.press)) {
                            ask = Some(Ask::Download(Run { ids: ids.clone(), new_layer: self.new_layer, members: self.members, levels: if self.members { self.levels } else { 0 }, referrers: self.referrers }));
                        }
                    }
                    if ui.button(tr("Close")).clicked() {
                        self.open = false;
                    }
                })
            });
        });
        if !open {
            self.open = false;
        }
        ask
    }
}

/// What came and what didn't, each one that didn't on its line; a deleted
/// one's history can be asked for (returned).
fn outcome_ui(ui: &mut egui::Ui, o: &Outcome, server: &str) -> Option<OsmId> {
    let mut history = None;
    match o {
        Outcome::Failed(why) => {
            crate::theme::problem(ui, &trf("Couldn't download them: {why}", &[("why", &crate::i18n::tr_msg(why))]));
        }
        Outcome::Done { downloaded, deleted, missing } => {
            let line = |ui: &mut egui::Ui, icon: &str, color: egui::Color32, id: Option<&OsmId>, text: String| {
                ui.label(RichText::new(icons::icon(icon)).color(color));
                if let Some(id) = id {
                    ui.label(RichText::new(id.to_string()).monospace());
                }
                ui.label(text);
            };
            egui::ScrollArea::vertical().max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
                if !downloaded.is_empty() {
                    let mut list = downloaded.iter().take(8).map(ToString::to_string).collect::<Vec<_>>().join(", ");
                    if downloaded.len() > 8 {
                        list.push_str(", …");
                    }
                    let good = crate::theme::good(ui);
                    ui.horizontal(|ui| line(ui, "check", good, None, format!("{} · {list}", trn("{n} downloaded and selected", "{n} downloaded and selected", downloaded.len()))));
                }
                let weak = ui.visuals().weak_text_color();
                for (id, version) in deleted {
                    ui.horizontal(|ui| {
                        line(ui, "trash-2", weak, Some(id), trf("deleted on {server} (version {version})", &[("server", &server), ("version", version)]));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(icons::with("history", tr("History"))).on_hover_text(trf("The versions of {id} on {server}, its deletion the last", &[("id", id), ("server", &server)])).clicked() {
                                history = Some(*id);
                            }
                        });
                    });
                }
                let error = crate::theme::error(ui);
                for id in missing {
                    ui.horizontal(|ui| line(ui, "circle-x", error, Some(id), trf("never on {server}", &[("server", &server)])));
                }
            });
        }
    }
    history
}
