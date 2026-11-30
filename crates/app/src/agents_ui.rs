//! The AI agents window (`app.agents`, Automation menu): whether agents may
//! work on the open data, the ones connected (each can be cut off, as in
//! the status bar), and what to put in an MCP client's config to connect
//! one: `mapache-cli mcp` with the path of the `mapache-cli` beside this
//! build and the access chosen here. The path of `mapache-cli` closes it,
//! for scripts.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::i18n::tr;
use crate::icons;

/// What the user did in the window, for the app to apply.
pub enum Out {
    /// Let agents work on the open data, or not.
    SetOn(bool),
    /// Cut this connection off.
    Disconnect(u64),
    /// What agents may do besides the open data, and whether to ask
    /// before letting one in.
    SetAccess { files: bool, network: bool, ask: bool },
    /// Ask again before letting this client in.
    Untrust(String),
}

/// An agent's call as the window lists it.
pub struct ActivityRow {
    pub at: std::time::SystemTime,
    pub client: String,
    /// The action's name as menus show it.
    pub label: String,
    pub error: Option<String>,
}

/// What the window shows of the app.
pub struct State {
    pub on: bool,
    /// What agents may do besides the open data: open and save files, use
    /// the network (also the `--allow` of the client config).
    pub files: bool,
    pub network: bool,
    /// Ask before letting each agent in (with that access, which the
    /// dialog lets change for that one).
    pub ask: bool,
    /// Another Mapache window serves agents.
    pub elsewhere: bool,
    /// Connections allowed: (conn, client).
    pub connected: Vec<(u64, String)>,
    /// Clients let in without asking.
    pub trusted: Vec<String>,
    /// What agents did lately, newest first.
    pub activity: Vec<ActivityRow>,
}

#[derive(Default)]
pub struct AgentsWindow {
    pub open: bool,
}

/// The `mapache-cli` handed out with this build: beside the executable
/// (Linux, Windows; inside the bundle on macOS).
pub fn cli_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(format!("mapache-cli{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then_some(p)
}

/// The `--allow` value for the access chosen.
fn allow(files: bool, network: bool) -> &'static str {
    match (files, network) {
        (true, true) => "files,network",
        (true, false) => "files",
        (false, true) => "network",
        (false, false) => "none",
    }
}

/// An MCP client's config entry for Mapache, laid out by hand: the
/// command before its arguments, and these on one line.
fn client_config(command: &str, allow: &str) -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    format!(
        "{{\n  \"mcpServers\": {{\n    \"mapache\": {{\n      \"command\": {},\n      \"args\": [\"mcp\", \"--allow\", {}]\n    }}\n  }}\n}}",
        q(command),
        q(allow)
    )
}

/// A block of text to copy: shown in monospace, with a Copy button.
fn copy_block(ui: &mut egui::Ui, text: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).monospace());
    });
    if ui.button(icons::with("copy", tr("Copy"))).clicked() {
        ui.ctx().copy_text(text.to_string());
    }
}

impl AgentsWindow {
    pub fn ui(&mut self, ctx: &egui::Context, st: &State) -> Vec<Out> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        let cli = cli_path();
        let mut open = self.open;
        egui::Window::new(tr("AI agents")).id(egui::Id::unique("agents_window")).open(&mut open).default_width(480.0).max_height(ctx.content_rect().height() * 0.85).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
            let mut on = st.on;
            if ui.checkbox(&mut on, tr("Let AI agents work on the open data")).changed() {
                out.push(Out::SetOn(on));
            }
            ui.label(crate::theme::hint(tr("Their edits are marked as theirs, and they never upload.")));

            ui.add_space(crate::theme::space::L);
            ui.label(crate::theme::strong(tr("What agents may do"), crate::theme::size::TITLE));
            ui.add_space(crate::theme::space::S);
            let (mut files, mut network, mut ask) = (st.files, st.network, st.ask);
            let mut changed = ui.checkbox(&mut files, tr("Also open and save files")).changed();
            changed |= ui.checkbox(&mut network, tr("Also use the network (download data, look things up)")).changed();
            changed |= ui.checkbox(&mut ask, tr("Ask before letting each agent in")).changed();
            if changed {
                out.push(Out::SetAccess { files, network, ask });
            }
            if !ask {
                ui.label(crate::theme::hint(tr("Any program on this computer that runs mapache-cli mcp gets in, with this access.")));
            }
            if ask && !st.trusted.is_empty() {
                ui.label(crate::theme::hint(tr("Let in without asking:")));
                for c in &st.trusted {
                    ui.horizontal(|ui| {
                        ui.label(icons::with("bot", c));
                        if ui.small_button(icons::icon("x")).on_hover_text(tr("Ask again before letting it in")).clicked() {
                            out.push(Out::Untrust(c.clone()));
                        }
                    });
                }
            }

            ui.add_space(crate::theme::space::L);
            ui.label(crate::theme::strong(tr("Connected"), crate::theme::size::TITLE));
            ui.add_space(crate::theme::space::S);
            if st.on && st.elsewhere {
                ui.label(crate::theme::hint(tr("AI agents connect to the other Mapache window; this one takes over when it closes")));
            } else if st.connected.is_empty() {
                ui.label(crate::theme::hint(tr("No AI agent is connected.")));
            }
            for (conn, client) in &st.connected {
                ui.horizontal(|ui| {
                    ui.label(icons::with("bot", client));
                    if ui.small_button(tr("Disconnect")).on_hover_text(tr("Stop this AI agent: its edits stay, and can be undone")).clicked() {
                        out.push(Out::Disconnect(*conn));
                    }
                });
            }

            ui.add_space(crate::theme::space::L);
            ui.label(crate::theme::strong(tr("Recent activity"), crate::theme::size::TITLE));
            ui.add_space(crate::theme::space::S);
            if st.activity.is_empty() {
                ui.label(crate::theme::hint(tr("Nothing yet: what agents do shows here.")));
            } else {
                egui::ScrollArea::vertical().id_salt("agent_activity").max_height(180.0).show(ui, |ui| {
                    for a in &st.activity {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(crate::theme::hint(crate::history_list::ago(a.at)));
                            ui.label(RichText::new(&a.client).weak());
                            ui.label(&a.label);
                        });
                        if let Some(e) = &a.error {
                            ui.label(RichText::new(icons::with("triangle-alert", &crate::i18n::tr_msg(e))).color(crate::theme::warning(ui)).size(crate::theme::size::SMALL));
                        }
                    }
                });
            }

            ui.add_space(crate::theme::space::L);
            egui::CollapsingHeader::new(crate::theme::strong(tr("Connect an MCP client"), crate::theme::size::TITLE)).id_salt("agents_connect").default_open(st.connected.is_empty() && st.activity.is_empty()).show(ui, |ui| {
            ui.label(crate::theme::hint(tr("Copy this into your client's config (with Mapache closed, the agent works on a session of its own, with the same access):")));
            let command = cli.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "mapache-cli".into());
            copy_block(ui, &client_config(&command, allow(st.files, st.network)));
            // Clients that ask for a command and its arguments instead.
            ui.add_space(crate::theme::space::S);
            ui.label(crate::theme::hint(tr("Or, where the client asks for a command and its arguments:")));
            ui.label(tr("Command"));
            copy_block(ui, &command);
            ui.label(tr("Arguments"));
            copy_block(ui, &format!("mcp --allow {}", allow(st.files, st.network)));
            });

            ui.add_space(crate::theme::space::L);
            ui.label(crate::theme::strong(tr("For scripts"), crate::theme::size::TITLE));
            ui.add_space(crate::theme::space::S);
            match &cli {
                Some(p) => {
                    ui.label(crate::theme::hint(tr("mapache-cli runs actions from the command line and your own programs. It is here:")));
                    copy_block(ui, &p.display().to_string());
                }
                None => {
                    ui.label(crate::theme::hint(tr("This build has no mapache-cli beside it: the builds handed out carry one.")));
                }
            }
            });
        });
        self.open = open;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_asks_for_the_access_chosen() {
        assert_eq!(allow(true, true), "files,network");
        assert_eq!(allow(false, false), "none");
        let c: serde_json::Value = serde_json::from_str(&client_config("/x/mapache-cli", "files")).unwrap();
        assert_eq!(c["mcpServers"]["mapache"]["command"], "/x/mapache-cli");
        assert_eq!(c["mcpServers"]["mapache"]["args"], serde_json::json!(["mcp", "--allow", "files"]));
    }
}
