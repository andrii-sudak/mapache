//! The start window: shown when the app opens (unless turned off), and
//! from Help > Start Window. Edits a session that ended badly left
//! unsaved, picking up the last work again, recent files and downloads,
//! and a tip. Not modal: the map works behind it, and it
//! closes once something starts.

use std::path::PathBuf;

use eframe::egui;
use mapache_editor::config::{LastWork, Recent, RecentDownload};

use crate::autosave;
use crate::i18n::{tr, trf, trn, trnf};
use crate::{icons, theme};

/// What the window asks of the app.
pub enum StartOut {
    /// Recover the autosaves ticked; discard them.
    Recover,
    Discard,
    /// Open a file or a session.
    Open(PathBuf),
    /// Take one out of the recent files; all of them.
    Forget(PathBuf),
    ClearRecent,
    /// Ask for a recent download again.
    Download(RecentDownload),
    /// Open again what was open when the app last closed.
    Resume,
    ShowAtStart(bool),
    /// Settings at that section.
    Settings(&'static str),
    Url(String),
}

/// What it shows.
pub struct StartState<'a> {
    /// The version, as About says it.
    pub version: String,
    /// A version opened for the first time: its release page.
    pub new_version: Option<String>,
    /// A newer version out (GitHub says so): its release page.
    pub available: Option<String>,
    /// Not asking about newer versions: a link to the setting.
    pub updates_off: bool,
    /// Uploads go to the development server: its address.
    pub dev_server: Option<String>,
    /// Another map's mode (ADR 0028): its name and site.
    pub mode: Option<(String, String)>,
    pub recover: &'a mut Vec<(autosave::Found, bool)>,
    pub recent: &'a [Recent],
    pub downloads: &'a [RecentDownload],
    pub last: Option<&'a LastWork>,
    pub show_at_start: bool,
}

pub struct StartWindow {
    pub open: bool,
    /// The tip shown (it goes round the list).
    pub tip: usize,
    /// The app icon beside the version, once loaded.
    logo: Option<egui::TextureHandle>,
}

impl StartWindow {
    pub fn new(open: bool, tip: usize) -> Self {
        StartWindow { open, tip, logo: None }
    }

    pub fn ui(&mut self, ctx: &egui::Context, st: StartState) -> Vec<StartOut> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.egui_wants_keyboard_input() {
            self.open = false;
            return out;
        }
        let mut open = true;
        egui::Window::new(tr("Welcome to Mapache"))
            .id(egui::Id::unique("start_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            // Centered when it opens, then where it is dragged (an anchored
            // window can't be moved).
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .default_width(theme::ROW * 26.0)
            .show(ctx, |ui| {
                ui.set_width(theme::ROW * 26.0);
                // Blocks a group apart, as settings' groups.
                let logo = self.logo.get_or_insert_with(|| ui.ctx().load_texture("start_logo", crate::icons::logo(96), egui::TextureOptions::LINEAR)).clone();
                header(ui, &st, &logo, &mut out);
                if !st.recover.is_empty() {
                    theme::group_gap(ui);
                    recover(ui, st.recover, &mut out);
                }
                if let Some(last) = st.last.filter(|l| !l.is_empty()) {
                    theme::group_gap(ui);
                    resume(ui, last, &mut out);
                }
                theme::group_gap(ui);
                // Two lists side by side, a line between them with
                // space::L on each side (as between groups).
                ui.spacing_mut().item_spacing.x = theme::space::L * 2.0;
                let lists = ui.scope(|ui| {
                    ui.columns(2, |cols| {
                        for c in cols.iter_mut() {
                            c.spacing_mut().item_spacing.x = theme::space::M;
                        }
                        // Left-aligned text (columns justify it, spreading the letters).
                        cols[0].with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| recent_files(ui, st.recent, &mut out));
                        cols[1].with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| recent_downloads(ui, st.downloads, &mut out));
                    });
                });
                // A line down the middle of the room between them, as the
                // lines between groups.
                let r = lists.response.rect;
                ui.painter().vline(r.center().x, r.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
                ui.spacing_mut().item_spacing.x = theme::space::M;
                // The tip has its own border: room above it, no line.
                ui.add_space(theme::space::L);
                self.tip_box(ui);
                theme::group_gap(ui);
                footer(ui, st.show_at_start, &mut out);
            });
        // Something started (not just a setting or a link): it gives way.
        let started = out.iter().any(|o| matches!(o, StartOut::Recover | StartOut::Open(_) | StartOut::Download(_) | StartOut::Resume));
        if !open || started {
            self.open = false;
        }
        out
    }

    fn tip_box(&mut self, ui: &mut egui::Ui) {
        theme::block_frame(ui).inner_margin(theme::MARGIN).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::strong(icons::with("lightbulb", tr("Tip")), theme::size::TITLE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, "chevron-right").on_hover_text(tr("Next tip")).clicked() {
                        self.tip += 1;
                    }
                    if theme::icon_button(ui, "chevron-left").on_hover_text(tr("Previous tip")).clicked() {
                        self.tip = self.tip.checked_sub(1).unwrap_or(crate::tips::TIPS.len() - 1);
                    }
                });
            });
            ui.label(crate::tips::tip(self.tip));
        });
    }
}

/// The app icon and the version; on the right, a newer version out,
/// else what's new in this one (opened for the first time), else (not
/// asking) the way to be told of newer ones.
fn header(ui: &mut egui::Ui, st: &StartState, logo: &egui::TextureHandle, out: &mut Vec<StartOut>) {
    let release = |v: &str| StartOut::Url(format!("https://github.com/oxcar/mapache/releases/tag/v{v}"));
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(theme::ROW, theme::ROW)));
        ui.label(egui::RichText::new(&st.version).weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(v) = &st.available {
                if ui.link(icons::with("download", &trf("Mapache {version} is out", &[("version", v)]))).clicked() {
                    out.push(release(v));
                }
            } else if let Some(v) = &st.new_version {
                if ui.link(icons::with("sparkles", &trf("What's new in {version}", &[("version", v)]))).clicked() {
                    out.push(release(v));
                }
            } else if st.updates_off && ui.link(tr("Tell me about new versions")).on_hover_text(tr("Settings > General > Updates")).clicked() {
                out.push(StartOut::Settings("general"));
            }
        });
    });
    if let Some((map, host)) = &st.mode {
        ui.add_space(theme::space::S);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(icons::with("map", &trf("In {map} mode, what you upload goes to {host}, a fictional world shared with other mappers, not to OpenStreetMap.", &[("map", map), ("host", host)]))).color(theme::warning(ui)));
            if ui.link(tr("Change")).clicked() {
                out.push(StartOut::Settings("services"));
            }
        });
    }
    if let Some(host) = &st.dev_server {
        ui.add_space(theme::space::S);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(icons::with("flask-conical", &trf("Development server. What you upload goes to {host}, for trying things out, not to OpenStreetMap.", &[("host", host)]))).color(theme::warning(ui)));
            if ui.link(tr("Change")).clicked() {
                out.push(StartOut::Settings("services"));
            }
        });
    }
}

/// A block's title, as a group's (`theme::group_title`), with its icon.
fn section(ui: &mut egui::Ui, icon: &str, title: &str) {
    ui.label(theme::strong(icons::with(icon, title), theme::size::TITLE));
    ui.add_space(theme::space::M);
}

fn recover(ui: &mut egui::Ui, list: &mut [(autosave::Found, bool)], out: &mut Vec<StartOut>) {
    egui::Frame::new().stroke(egui::Stroke::new(1.0, theme::warning(ui))).corner_radius(theme::ROW_RADIUS * 1.5).inner_margin(theme::MARGIN).show(ui, |ui| {
        ui.set_width(ui.available_width());
        section(ui, "life-buoy", tr("Recover unsaved edits"));
        ui.label(egui::RichText::new(tr("Mapache closed without saving these layers. Their last autosave can be reopened.")).weak());
        for (f, on) in list.iter_mut() {
            let source = f.meta.source.as_ref().and_then(|p| p.file_name()).map(|n| trf(" · from {file}", &[("file", &n.to_string_lossy())])).unwrap_or_default();
            ui.checkbox(on, trnf("{name} — {n} change, {ago}{source}", "{name} — {n} changes, {ago}{source}", f.meta.changes, &[("name", &f.meta.name), ("ago", &autosave::ago(f.meta.saved)), ("source", &source)]));
        }
        let any = list.iter().any(|(_, on)| *on);
        ui.horizontal(|ui| {
            if ui.add_enabled(any, egui::Button::new(egui::RichText::new(icons::with("rotate-ccw", tr("Recover"))).strong())).clicked() {
                out.push(StartOut::Recover);
            }
            if ui.add_enabled(any, egui::Button::new(icons::with("trash-2", tr("Discard")))).on_hover_text(tr("Delete the selected autosaves for good")).clicked() {
                out.push(StartOut::Discard);
            }
        });
    });
}

fn resume(ui: &mut egui::Ui, last: &LastWork, out: &mut Vec<StartOut>) {
    ui.horizontal(|ui| {
        let mut what = Vec::new();
        if !last.files.is_empty() {
            what.push(trn("{n} file", "{n} files", last.files.len()));
        }
        if !last.downloads.is_empty() {
            what.push(trn("{n} download", "{n} downloads", last.downloads.len()));
        }
        if ui.button(egui::RichText::new(icons::with("history", tr("Pick up where you left off"))).strong()).on_hover_text(tr("Open the files again and download the same areas again (fresh data), with the imagery and the view; edits left unsaved are offered above")).clicked() {
            out.push(StartOut::Resume);
        }
        ui.label(egui::RichText::new(what.join(" · ")).weak());
    });
}

/// A file's icon by its kind.
fn file_icon(path: &std::path::Path) -> &'static str {
    let name = path.to_string_lossy().to_lowercase();
    if name.ends_with(".mapache") {
        "archive"
    } else if name.ends_with(".gpx") {
        "route"
    } else if [".geojson", ".json", ".kml", ".kmz", ".shp"].iter().any(|e| name.ends_with(e)) {
        "map"
    } else {
        "file"
    }
}

fn recent_files(ui: &mut egui::Ui, list: &[Recent], out: &mut Vec<StartOut>) {
    ui.horizontal(|ui| {
        ui.label(theme::strong(icons::with("clock", tr("Recent")), theme::size::TITLE));
        if !list.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.link(egui::RichText::new(tr("Clear")).small()).on_hover_text(tr("Empty the list (the files stay)")).clicked() {
                    out.push(StartOut::ClearRecent);
                }
            });
        }
    });
    ui.add_space(theme::space::M);
    if list.is_empty() {
        ui.label(theme::hint(tr("Files and sessions you open or save show here.")));
        return;
    }
    for r in list.iter().take(8) {
        let name = r.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let there = r.path.exists();
        ui.horizontal(|ui| {
            let b = ui.add_enabled(there, egui::Button::new(icons::with(file_icon(&r.path), &name)).frame(false).truncate());
            let tip = if there { format!("{}\n{}", r.path.display(), autosave::ago(r.at)) } else { trf("{path} isn't there any more", &[("path", &r.path.display().to_string())]) };
            if b.on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                out.push(StartOut::Open(r.path.clone()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !there && theme::icon_button(ui, "x").on_hover_text(tr("Take it out of the list")).clicked() {
                    out.push(StartOut::Forget(r.path.clone()));
                }
                ui.label(egui::RichText::new(autosave::ago(r.at)).weak().small());
            });
        });
    }
}

fn recent_downloads(ui: &mut egui::Ui, list: &[RecentDownload], out: &mut Vec<StartOut>) {
    ui.horizontal(|ui| {
        ui.label(theme::strong(icons::with("cloud-download", tr("Recent downloads")), theme::size::TITLE));
    });
    ui.add_space(theme::space::M);
    if list.is_empty() {
        ui.label(theme::hint(tr("Areas and queries you download show here, to download them again.")));
        return;
    }
    for d in list.iter().take(8) {
        let icon = if d.action == "osm.download_query" { "search" } else { "square-dashed" };
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(icons::with(icon, &d.label)).frame(false).truncate()).on_hover_text(tr("Download it again")).clicked() {
                out.push(StartOut::Download(d.clone()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(autosave::ago(d.at)).weak().small());
            });
        });
    }
}

fn footer(ui: &mut egui::Ui, show: bool, out: &mut Vec<StartOut>) {
    ui.horizontal(|ui| {
        let mut on = show;
        if ui.checkbox(&mut on, tr("Show when Mapache opens")).on_hover_text(tr("Also in Settings > General > At start, and Help > Start Window")).changed() {
            out.push(StartOut::ShowAtStart(on));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.link(tr("Report a problem")).clicked() {
                out.push(StartOut::Url("https://github.com/oxcar/mapache/issues".into()));
            }
            ui.label(egui::RichText::new("·").weak());
            if ui.link(tr("User guide")).clicked() {
                out.push(StartOut::Url(guide_url()));
            }
        });
    });
}

/// The user guide's first page, in the app's language where there is one.
pub fn guide_url() -> String {
    let page = if crate::i18n::current() == "es" { "es/getting-started.md" } else { "getting-started.md" };
    format!("https://github.com/oxcar/mapache/blob/main/docs/guide/{page}")
}
