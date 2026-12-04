//! OSM notes as a map layer: markers for the notes in view (open red,
//! recently closed green), a window per note with its thread, and
//! commenting, resolving, reopening and creating notes. Its work is the
//! editor's `note.*` actions, run on a thread (`loader::detached`).

use crate::loader::Pending;

use eframe::egui::{self, RichText};
use mapache_core::{BBox, LatLon};
use mapache_editor::Editor;
use mapache_io::notes::Note;
use serde_json::{json, Value};

use crate::icons;
use crate::i18n::{tr, trf};

pub const MAX_SCALE: f64 = 60.0;

#[derive(Default)]
pub struct Notes {
    /// The notes layer is in the layer list.
    pub added: bool,
    /// …and shown.
    pub enabled: bool,
    pub notes: Vec<Note>,
    loaded_for: Option<BBox>,
    wanted: crate::throttle::Settle,
    rx: Option<Pending<Result<Vec<Note>, String>>>,
    write_rx: Option<Pending<Result<Note, String>>>,
    pub error: Option<String>,
    /// Set when a load finished: how many notes came (for the status bar).
    pub loaded: Option<Result<usize, String>>,
    /// The note shown, by id; or a new one being written at a place.
    pub open: Option<i64>,
    pub new_at: Option<LatLon>,
    draft: String,
    /// Write notes as this account of the server's (its display name;
    /// else the default).
    pub as_user: Option<String>,
}

/// What the window asks the app for.
pub enum Ask {
    /// Sign in again with the notes permission.
    SignInForNotes,
    /// Click on the map again to put the new note elsewhere.
    MovePin,
}

impl Notes {
    pub fn tick(&mut self, editor: &Editor, ctx: &egui::Context, view: BBox, scale: f64) {
        if let Some(rx) = &self.rx {
            if let Some(r) = rx.take() {
                self.rx = None;
                match r {
                    Ok(n) => {
                        self.loaded = Some(Ok(n.len()));
                        self.notes = n;
                        self.error = None;
                    }
                    Err(e) => {
                        self.loaded = Some(Err(e.clone()));
                        self.error = Some(e);
                    }
                }
            }
        }
        if let Some(rx) = &self.write_rx {
            if let Some(r) = rx.take() {
                self.write_rx = None;
                match r {
                    Ok(note) => {
                        self.draft.clear();
                        self.new_at = None;
                        self.open = Some(note.id);
                        match self.notes.iter_mut().find(|n| n.id == note.id) {
                            Some(n) => *n = note,
                            None => self.notes.push(note),
                        }
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if !self.enabled || scale > MAX_SCALE || view.is_empty() || self.rx.is_some() {
            return;
        }
        if self.loaded_for.is_some_and(|l| l.contains(view.min) && l.contains(view.max)) {
            return;
        }
        if let Some(ask) = self.wanted.ready(view, ctx) {
            self.loaded_for = Some(ask);
            let bbox = json!(ask.swne());
            let rx = crate::loader::detached(editor, ctx, "note.list", json!({ "bbox": bbox }), |r| r.and_then(|v| v.as_array().map(|a| a.iter().filter_map(Note::from_json).collect()).ok_or_else(|| "an unexpected answer".to_string())));
            self.rx = Some(rx);
        }
    }

    /// Notes are on their way (for test screenshots).
    pub fn pending(&self) -> bool {
        self.enabled && (self.rx.is_some() || self.wanted.waiting())
    }

    /// A note action (`note.create`, `note.comment`, …) in the background;
    /// the note as it is then comes back.
    fn send(&mut self, editor: &Editor, ctx: &egui::Context, id: &str, params: Value) {
        self.write_rx = Some(crate::loader::detached(editor, ctx, id, params, |r| r.and_then(|v| Note::from_json(&v).ok_or_else(|| "an unexpected answer".to_string()))));
    }

    /// The note window. `accounts`: those signed in on the server, in the
    /// order added; `web`: the server's website for links.
    pub fn window(&mut self, editor: &Editor, ctx: &egui::Context, web: &str, accounts: &[mapache_editor::Account]) -> Option<Ask> {
        let default = accounts.first().map_or(0, |a| mapache_editor::default_index(accounts, &a.server));
        let account = self.as_user.as_deref().and_then(|u| accounts.iter().find(|a| a.user == u)).or(accounts.get(default)).cloned();
        let names: Vec<&str> = accounts.iter().map(|a| a.user.as_str()).collect();
        // Signed in, but without the notes permission: ask again.
        let token = account.as_ref().filter(|a| a.can("allow_write_notes") || a.permissions.is_empty()).map(|a| a.token.as_str());
        let as_user = account.as_ref().map(|a| a.user.clone()).unwrap_or_default();
        let mut ask = None;
        let busy = self.write_rx.is_some();
        // A new note.
        if let Some(at) = self.new_at {
            let mut open = true;
            crate::theme::window(ctx, tr("New note"), egui::Id::unique("new_note_window")).open(&mut open).default_width(360.0).collapsible(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trf("At {lat}, {lon} (the blue pin)", &[("lat", &format!("{:.6}", at.lat())), ("lon", &format!("{:.6}", at.lon()))])).weak());
                    if ui.small_button(icons::with("map-pin", tr("Move pin"))).on_hover_text(tr("Then click on the map where the note should go")).clicked() {
                        ask = Some(Ask::MovePin);
                    }
                    crate::theme::info(ui, tr("Describe what's wrong or missing so a mapper can fix it. Notes are public."));
                });
                ui.add(egui::TextEdit::multiline(&mut self.draft).desired_rows(4).desired_width(f32::INFINITY));
                if let Some(e) = &self.error {
                    crate::theme::problem(ui, e);
                }
                if names.len() > 1 {
                    // TRANSLATORS: the account a note is written as.
                    ui.horizontal(|ui| crate::review::account_picker(ui, "new_note_as", &tr("Write as"), &names, default, &mut self.as_user));
                }
                ui.horizontal(|ui| match token {
                    Some(_) => {
                        if ui.add_enabled(!busy && !self.draft.trim().is_empty(), egui::Button::new(icons::with("message-square-plus", tr("Create note")))).clicked() {
                            self.send(editor, ctx, "note.create", json!({ "lat": at.lat(), "lon": at.lon(), "text": self.draft, "account": as_user }));
                        }
                    }
                    None => {
                        if ui.button(icons::with("log-in", tr("Sign in to write notes…"))).on_hover_text(tr("Opens the server's page to allow Mapache to write notes")).clicked() {
                            ask = Some(Ask::SignInForNotes);
                        }
                    }
                });
            });
            if !open {
                self.new_at = None;
            }
        }
        // An existing note.
        let Some(id) = self.open else { return ask };
        let Some(note) = self.notes.iter().find(|n| n.id == id).cloned() else {
            self.open = None;
            return ask;
        };
        let mut open = true;
        crate::theme::window(ctx, trf("Note {id}", &[("id", &id)]), egui::Id::unique("note_window")).open(&mut open).default_size([380.0, 420.0]).collapsible(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (text, color) = if note.open { ("open", crate::theme::error(ui)) } else { ("resolved", crate::theme::good(ui)) };
                ui.label(RichText::new(text).color(color).strong());
                ui.hyperlink_to(icons::with("external-link", tr("Open on the website")), mapache_io::url::note_page(&web, id));
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for c in &note.comments {
                    ui.horizontal_wrapped(|ui| {
                        if c.user.is_empty() || c.user == "anonymous" {
                            ui.label(RichText::new(tr("anonymous")).weak());
                        } else {
                            crate::theme::user_link(ui, web, &c.user);
                        }
                        ui.label(crate::theme::hint(format!("{} · {}", c.action, c.date)));
                    });
                    if !c.text.is_empty() {
                        ui.label(&c.text);
                    }
                    ui.add_space(crate::theme::space::S);
                }
            });
            ui.separator();
            if let Some(e) = &self.error {
                crate::theme::problem(ui, e);
                if e.contains("sign in again") && ui.button(icons::with("log-in", tr("Sign in to write notes…"))).clicked() {
                    ask = Some(Ask::SignInForNotes);
                }
            }
            if names.len() > 1 {
                ui.horizontal(|ui| crate::review::account_picker(ui, "note_as", &tr("Write as"), &names, default, &mut self.as_user));
            }
            match token {
                None => {
                    ui.label(RichText::new(tr("Sign in to comment or resolve.")).weak());
                    if ui.button(icons::with("log-in", tr("Sign in to write notes…"))).clicked() {
                        ask = Some(Ask::SignInForNotes);
                    }
                }
                Some(_) => {
                    ui.add(egui::TextEdit::multiline(&mut self.draft).hint_text(tr("Comment")).desired_rows(2).desired_width(f32::INFINITY));
                    ui.horizontal(|ui| {
                        let has_text = !self.draft.trim().is_empty();
                        let mut act = None;
                        if note.open {
                            if ui.add_enabled(!busy && has_text, egui::Button::new(icons::with("message-square", tr("Comment")))).clicked() {
                                act = Some("comment");
                            }
                            if ui.add_enabled(!busy, egui::Button::new(icons::with("check", tr("Resolve")))).on_hover_text(tr("Close the note (with the comment, if any)")).clicked() {
                                act = Some("close");
                            }
                        } else if ui.add_enabled(!busy, egui::Button::new(icons::with("rotate-ccw", tr("Reopen")))).clicked() {
                            act = Some("reopen");
                        }
                        if let Some(what) = act {
                            self.send(editor, ctx, &format!("note.{what}"), json!({ "id": id, "text": self.draft, "account": as_user }));
                        }
                        if busy {
                            ui.add(egui::Spinner::new());
                        }
                    });
                }
            }
        });
        if !open {
            self.open = None;
            self.error = None;
        }
        ask
    }
}
