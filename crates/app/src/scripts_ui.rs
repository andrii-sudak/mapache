//! Scripts from the Automation menu: Save Steps as Macro… picks which of
//! the session's actions go in the file (opening and saving files, and
//! downloads, left out unless asked: a script to run elsewhere edits what
//! is open), and Run Macro… shows what a script does and what it reaches
//! before running it, then how it went.

use eframe::egui::{self, RichText};
use mapache_editor::ActionCall;

use crate::i18n::{tr, trf, trn};
use crate::icons;

/// Whether an action goes in a saved script unless the user says
/// otherwise: edits, tools and selections do; opening, saving, downloads
/// and the app's own don't.
fn kept_by_default(id: &str) -> bool {
    !["file.", "session.", "app.", "ui.", "layer.", "reference.", "osm.", "view.", "note.", "changeset."].iter().any(|p| id.starts_with(p))
}

/// An action's params, short, for a list.
fn params_brief(p: &serde_json::Value) -> String {
    if p.is_null() || p.as_object().is_some_and(|o| o.is_empty()) {
        return String::new();
    }
    let s = p.to_string();
    if s.chars().count() > 60 { format!("{}…", s.chars().take(60).collect::<String>()) } else { s }
}

/// Save Steps as Macro…: the session's actions, each with a checkbox.
#[derive(Default)]
pub struct SaveWindow {
    pub open: bool,
    /// Which of the journal's calls go in (as long as the journal when
    /// opened; new ones join kept by default).
    picks: Vec<bool>,
}

impl SaveWindow {
    pub fn show(&mut self) {
        self.open = true;
        self.picks.clear();
    }

    /// The calls to save, when the user chose Save.
    pub fn ui(&mut self, ctx: &egui::Context, journal: &[ActionCall], label: &dyn Fn(&str) -> String) -> Option<Vec<ActionCall>> {
        if !self.open {
            return None;
        }
        while self.picks.len() < journal.len() {
            let i = self.picks.len();
            self.picks.push(kept_by_default(&journal[i].action));
        }
        let mut save = None;
        let mut open = self.open;
        crate::theme::window(ctx, tr("Save Steps as Macro"), egui::Id::unique("save_script")).open(&mut open).default_width(520.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::theme::strong(tr("Steps of this session"), crate::theme::size::SECTION));
                crate::theme::info(ui, tr("The actions you ran in this session. Opening and saving files and downloads are left out, so the macro works on whatever is open where it runs; tick them to keep them."));
            });
            ui.add_space(crate::theme::space::S);
            if journal.is_empty() {
                ui.label(crate::theme::hint(tr("Nothing done yet in this session.")));
                return;
            }
            ui.horizontal(|ui| {
                if ui.small_button(tr("All")).clicked() {
                    self.picks.iter_mut().for_each(|p| *p = true);
                }
                if ui.small_button(tr("None")).clicked() {
                    self.picks.iter_mut().for_each(|p| *p = false);
                }
            });
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (i, c) in journal.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.picks[i], label(&c.action));
                        let brief = params_brief(&c.params);
                        if !brief.is_empty() {
                            ui.label(RichText::new(brief).monospace().weak().size(crate::theme::size::SMALL));
                        }
                    });
                }
            });
            ui.add_space(crate::theme::space::S);
            let n = self.picks.iter().filter(|p| **p).count();
            if ui.add_enabled(n > 0, egui::Button::new(icons::with("file-code", &trn("Save {n} action…", "Save {n} actions…", n)))).clicked() {
                save = Some(journal.iter().zip(&self.picks).filter(|(_, p)| **p).map(|(c, _)| c.clone()).collect());
            }
        });
        self.open = open && save.is_none();
        save
    }
}

/// Run Macro…: what a script does and reaches, Run or Cancel; then how
/// it went.
#[derive(Default)]
pub struct RunWindow {
    script: Option<Script>,
}

/// A script shown before running it.
struct Script {
    name: String,
    calls: Vec<ActionCall>,
    /// What its actions reach ("files", "network").
    access: Vec<String>,
    /// How running it went.
    result: Option<String>,
    /// How many objects it changed at once.
    changed: usize,
}

impl RunWindow {
    pub fn is_open(&self) -> bool {
        self.script.is_some()
    }

    pub fn show(&mut self, name: String, calls: Vec<ActionCall>, access: Vec<String>) {
        self.script = Some(Script { name, calls, access, result: None, changed: 0 });
    }

    /// How running it went, shown in the window, and how many objects
    /// it changed at once.
    pub fn ran(&mut self, said: String, changed: usize) {
        if let Some(s) = self.script.as_mut() {
            s.result = Some(said);
            s.changed = changed;
        }
    }

    /// The script to run, when the user chose Run.
    pub fn ui(&mut self, ctx: &egui::Context, label: &dyn Fn(&str) -> String) -> Option<(String, Vec<ActionCall>)> {
        let Script { name, calls, access, result, changed } = self.script.as_ref()?;
        let mut run = false;
        let mut close = false;
        let mut open = true;
        crate::theme::window(ctx, trf("Macro {name}", &[("name", name)]), egui::Id::unique("run_script")).open(&mut open).default_width(480.0).show(ctx, |ui| {
            ui.label(trn("{n} action", "{n} actions", calls.len()));
            let reach = match (access.iter().any(|a| a == "files"), access.iter().any(|a| a == "network")) {
                (true, true) => Some(tr("It opens or saves files and uses the network.")),
                (true, false) => Some(tr("It opens or saves files.")),
                (false, true) => Some(tr("It uses the network.")),
                (false, false) => None,
            };
            match reach {
                Some(r) => ui.label(RichText::new(icons::with("triangle-alert", r)).color(crate::theme::warning(ui))),
                None => ui.label(crate::theme::hint(tr("It only works on the data you have open."))),
            };
            ui.add_space(crate::theme::space::S);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (i, c) in calls.iter().enumerate().take(500) {
                    ui.label(RichText::new(format!("{}. {}", i + 1, label(&c.action))).size(crate::theme::size::SMALL));
                }
            });
            ui.add_space(crate::theme::space::S);
            match result {
                Some(said) => {
                    let bad = said.starts_with('⚠');
                    let color = if bad { crate::theme::warning(ui) } else { crate::theme::good(ui) };
                    ui.label(RichText::new(said).color(color));
                    if *changed >= crate::review::MANY_AT_ONCE {
                        crate::review::automated_edit_hint(ui);
                    }
                    if ui.button(tr("Close")).clicked() {
                        close = true;
                    }
                }
                None => {
                    if crate::theme::dialog_buttons(
                        ui,
                        |ui| ui.button(tr("Cancel")).clicked(),
                        |ui| {
                            if ui.button(icons::with("play", tr("Run"))).clicked() {
                                run = true;
                            }
                        },
                    ) {
                        close = true;
                    }
                }
            }
        });
        if close || !open {
            self.script = None;
            return None;
        }
        run.then(|| (name.clone(), calls.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_are_kept_files_and_downloads_left_out() {
        assert!(kept_by_default("tool.orthogonalize"));
        assert!(kept_by_default("edit.set_tags"));
        assert!(kept_by_default("selection.query"));
        assert!(!kept_by_default("file.open"));
        assert!(!kept_by_default("osm.download"));
        assert!(!kept_by_default("app.run_script"));
    }
}
