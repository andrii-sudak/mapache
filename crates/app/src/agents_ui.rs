//! AI agents in Settings > Automation (also `app.agents`, Automation
//! menu): whether agents may work on the open data and with what access,
//! the ones connected (each can be cut off, as in the status bar), what
//! they did lately, and what to put in an MCP client's config to connect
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

/// A block of text to copy: in monospace, its lines unbroken (scrolling
/// sideways when wider), its copy button inside at the right (a check for
/// a moment once copied). `name` tells it apart from another block with
/// the same text (the command, and the path for scripts).
fn copy_block(ui: &mut egui::Ui, name: &str, text: &str) {
    let id = ui.make_persistent_id(("copy_block", name));
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let copied = ui.ctx().data(|d| d.get_temp::<f64>(id)).is_some_and(|t| ui.input(|i| i.time) - t < 1.5);
                let (icon, tip) = if copied { ("check", tr("Copied")) } else { ("copy", tr("Copy")) };
                if crate::theme::icon_button(ui, icon).on_hover_text(tip).clicked() {
                    ui.ctx().copy_text(text.to_string());
                    let now = ui.input(|i| i.time);
                    ui.ctx().data_mut(|d| d.insert_temp(id, now));
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(1600));
                }
                // Lines as they are (a path cut in two would be copied
                // right but read wrong): wider than the block, it scrolls.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    egui::ScrollArea::horizontal().id_salt(id.with("scroll")).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(text).monospace()).extend());
                    });
                });
            });
        });
    });
}

/// Whether AI agents may work on the open data, and with what access
/// (files, network, asking first; the clients let in without asking).
fn permissions(ui: &mut egui::Ui, st: &State, out: &mut Vec<Out>) {
    let mut on = st.on;
    ui.horizontal(|ui| {
        if ui.checkbox(&mut on, tr("Let AI agents work on the open data")).changed() {
            out.push(Out::SetOn(on));
        }
        crate::theme::info(ui, tr("Their edits are marked as theirs, and they never upload."));
    });

    crate::theme::group_gap(ui);
    crate::theme::group_title(ui, tr("What agents may do"), None);
    let (mut files, mut network, mut ask) = (st.files, st.network, st.ask);
    let mut changed = ui.checkbox(&mut files, tr("Also open and save files")).changed();
    changed |= ui.checkbox(&mut network, tr("Also use the network (download data, look things up)")).changed();
    ui.horizontal(|ui| {
        changed |= ui.checkbox(&mut ask, tr("Ask before letting each agent in")).changed();
        crate::theme::info(ui, tr("Any program on this computer that runs mapache-cli mcp gets in, with this access."));
    });
    if changed {
        out.push(Out::SetAccess { files, network, ask });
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
}

/// The AI agents part of Settings > Automation: what they may do, the
/// ones connected, what they did lately (folded), how to connect a client
/// (folded) and the path of `mapache-cli` for scripts.
pub fn section(ui: &mut egui::Ui, st: &State, out: &mut Vec<Out>) {
    let cli = cli_path();
    permissions(ui, st, out);

    crate::theme::group_gap(ui);
    crate::theme::group_title(ui, tr("Connected"), None);
    if st.on && st.elsewhere {
        ui.label(crate::theme::hint(tr("AI agents connect to the other Mapache window; this one takes over when it closes")));
    } else if st.connected.is_empty() {
        ui.label(crate::theme::hint(tr("No AI agent is connected.")));
    }
    for (conn, client) in &st.connected {
        ui.horizontal(|ui| {
            ui.label(icons::with("bot", client));
            if ui.small_button(tr("Disconnect")).on_hover_text(tr("Stop this AI agent (its edits stay, and can be undone)")).clicked() {
                out.push(Out::Disconnect(*conn));
            }
        });
    }

    crate::theme::group_gap(ui);
    if crate::theme::collapsible_with(ui, "settings.agents.activity", tr("Recent activity"), Some(st.activity.len()), false, |_| {}) {
        if st.activity.is_empty() {
            ui.label(crate::theme::hint(tr("Nothing yet. What agents do shows here.")));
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
    }

    crate::theme::group_gap(ui);
    // Open while nothing has connected yet: what to do first.
    let first = st.connected.is_empty() && st.activity.is_empty();
    if crate::theme::collapsible_with(ui, "settings.agents.connect", tr("Connect an MCP client"), None, first, |_| {}) {
        ui.horizontal(|ui| {
            ui.label(tr("Paste this into your MCP client's settings and restart it."));
            crate::theme::info(ui, tr("With the access chosen above. With Mapache closed, the agent works on a session of its own."));
        });
        ui.add_space(crate::theme::space::S);
        // As the client asks for it: a JSON config, or a command and its
        // arguments (one at a time; the choice kept while the app runs).
        let id = egui::Id::unique("agents_config_as_command");
        let mut as_command = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if crate::theme::switch(ui, &mut as_command, "JSON", tr("Command and arguments")).changed() {
            ui.ctx().data_mut(|d| d.insert_temp(id, as_command));
        }
        ui.add_space(crate::theme::space::S);
        let command = cli.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "mapache-cli".into());
        if as_command {
            ui.label(crate::theme::hint(tr("Command")));
            copy_block(ui, "mcp_command", &command);
            ui.add_space(crate::theme::space::S);
            ui.label(crate::theme::hint(tr("Arguments")));
            copy_block(ui, "mcp_arguments", &format!("mcp --allow {}", allow(st.files, st.network)));
        } else {
            copy_block(ui, "mcp_json", &client_config(&command, allow(st.files, st.network)));
        }
    }

    crate::theme::group_gap(ui);
    crate::theme::group_title(ui, tr("For scripts"), Some(tr("mapache-cli runs actions from the command line and your own programs.")));
    match &cli {
        Some(p) => copy_block(ui, "cli_path", &p.display().to_string()),
        None => {
            ui.label(crate::theme::hint(tr("This build has no mapache-cli beside it. The builds handed out carry one.")));
        }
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
