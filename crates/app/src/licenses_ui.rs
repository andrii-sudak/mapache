//! The third-party licenses window (`app.licenses`): the licenses file the
//! builds handed out carry (`scripts/third-party-licenses.sh`, ADR 0025),
//! beside the executable or in the macOS bundle's Resources, shown line by
//! line. A build made without it says so.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::i18n::tr;

const FILE: &str = "THIRD-PARTY-LICENSES.txt";

#[derive(Default)]
pub struct Licenses {
    pub open: bool,
    /// The file's lines, read the first time the window opens.
    lines: Option<Result<Vec<String>, String>>,
}

/// Where the licenses file of this build is: beside the executable
/// (Linux, Windows) or in the app bundle's Resources (macOS).
fn path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join(FILE), dir.join("../Resources").join(FILE)].into_iter().find(|p| p.is_file())
}

impl Licenses {
    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let lines = self.lines.get_or_insert_with(|| match path() {
            Some(p) => std::fs::read_to_string(&p).map(|t| t.lines().map(str::to_string).collect()).map_err(|e| e.to_string()),
            None => Err(tr("This build has no licenses file. The builds handed out carry one, made by scripts/third-party-licenses.sh.").to_string()),
        });
        crate::theme::window(ctx, tr("Third-party licenses"), egui::Id::unique("licenses_window")).open(&mut self.open).default_size([620.0, 520.0]).show(ctx, |ui| {
            ui.label(crate::theme::hint(tr("Mapache is free software under the GNU GPL, version 3 or later. It is built with the work of others, under the licenses below.")));
            ui.add_space(crate::theme::space::S);
            match lines {
                Ok(lines) => {
                    let row = ui.text_style_height(&egui::TextStyle::Monospace);
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        crate::theme::virtual_rows(ui, row, lines.len(), |ui, i| {
                            ui.label(RichText::new(&lines[i]).monospace());
                        });
                    });
                }
                Err(e) => {
                    crate::theme::problem(ui, e);
                }
            }
        });
    }
}
