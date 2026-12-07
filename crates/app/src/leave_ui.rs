use eframe::egui;

use crate::i18n::{tr, trnf};
use crate::{icons, theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Save,
    SaveSession,
    Review,
    Discard,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Quit,
    NewSession,
}

pub fn ask(ctx: &egui::Context, why: Leaving, unsaved: &[String], ask_where: bool) -> Option<Leave> {
    let mut answer = None;
    let (title, go) = match why {
        Leaving::Quit => (tr("Quit with unsaved edits?"), tr("Quit without saving")),
        Leaving::NewSession => (tr("Start a new session with unsaved edits?"), tr("Discard and start over")),
    };
    let modal = theme::modal(ctx, ("leave", why == Leaving::Quit), |ui| {
        ui.set_width(theme::ROW * 28.0);
        theme::dialog_title(ui, "triangle-alert", title);
        ui.label(trnf("This layer is not saved or uploaded ({names}).", "These layers are not saved or uploaded ({names}).", unsaved.len(), &[("names", &unsaved.join(", "))]));
        ui.label(egui::RichText::new(tr("A session keeps every layer with its edits, and the imagery and the view, in one file.")).weak());
        if theme::dialog_buttons(
            ui,
            |ui| ui.button(tr("Cancel")).clicked(),
            |ui| {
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
                if ui.button(egui::RichText::new(go).color(theme::error(ui))).clicked() {
                    answer = Some(Leave::Discard);
                }
            },
        ) {
            answer = Some(Leave::Cancel);
        }
    });
    answer.or_else(|| modal.should_close().then_some(Leave::Cancel))
}
