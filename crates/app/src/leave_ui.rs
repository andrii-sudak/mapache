//! What to do with edits not saved nor uploaded when leaving them: on
//! quitting and on starting a new session. Save them (each layer to its
//! file), save the whole session, review and upload, or let them go.

use eframe::egui;

use crate::i18n::{tr, trnf};
use crate::{icons, theme};

/// What the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Each layer to its file (asking where for those without one), then go on.
    Save,
    /// Everything in a session file, then go on.
    SaveSession,
    /// Stay, with the review open to upload.
    Review,
    /// Go on without them.
    Discard,
    /// Stay.
    Cancel,
}

/// Why the edits would be left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Quit,
    NewSession,
}

/// The dialog, while open: `unsaved` the layers' names, `ask_where`
/// whether saving them asks where for some (no file of their own).
pub fn ask(ctx: &egui::Context, why: Leaving, unsaved: &[String], ask_where: bool) -> Option<Leave> {
    let mut answer = None;
    let (title, go) = match why {
        Leaving::Quit => (tr("Quit with unsaved edits?"), tr("Quit without saving")),
        Leaving::NewSession => (tr("Start a new session with unsaved edits?"), tr("Discard and start over")),
    };
    let modal = theme::modal(ctx, ("leave", why == Leaving::Quit), |ui| {
        ui.set_width(theme::ROW * 20.0);
        theme::dialog_title(ui, icons::with("triangle-alert", title));
        ui.label(trnf("This layer is not saved or uploaded ({names}).", "These layers are not saved or uploaded ({names}).", unsaved.len(), &[("names", &unsaved.join(", "))]));
        ui.label(egui::RichText::new(tr("A session keeps every layer with its edits, and the imagery and the view, in one file.")).weak());
        ui.add_space(theme::space::L);
        ui.horizontal(|ui| {
            let save = if ask_where { tr("Save…") } else { tr("Save") };
            if ui.button(egui::RichText::new(icons::with("save", save)).strong()).on_hover_text(tr("Each layer to its file (asked where for those without one)")).clicked() {
                answer = Some(Leave::Save);
            }
            if ui.button(icons::with("archive", tr("Save Session…"))).clicked() {
                answer = Some(Leave::SaveSession);
            }
            if ui.button(icons::with("cloud-upload", tr("Review & Upload Changes…"))).clicked() {
                answer = Some(Leave::Review);
            }
        });
        ui.add_space(theme::space::M);
        ui.horizontal(|ui| {
            if ui.button(egui::RichText::new(go).color(theme::error(ui))).clicked() {
                answer = Some(Leave::Discard);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("Cancel")).clicked() {
                    answer = Some(Leave::Cancel);
                }
            });
        });
    });
    answer.or_else(|| modal.should_close().then_some(Leave::Cancel))
}
