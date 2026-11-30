//! Application menus, described once and shown natively on macOS (the
//! system menu bar, via `muda`) or as an in-window menu bar elsewhere.
//! Every item is an action id, so menus stay in sync with the palette.

use eframe::egui;
use mapache_editor::Editor;
use crate::i18n::tr;

pub enum Entry {
    /// `toggle`: an on/off item, shown with a check mark while on.
    Item { id: String, label: String, shortcut: Option<String>, icon: Option<String>, toggle: bool },
    Separator,
}

/// Menu items that switch something on and off.
pub const TOGGLES: &[&str] = &["ui.toggle_left", "ui.toggle_right", "ui.toggle_download_bounds", "ui.toggle_way_direction", "ui.toggle_oneway_arrows", "ui.toggle_new_highlight", "ui.toggle_wireframe"];

pub struct Menu {
    pub title: &'static str,
    pub entries: Vec<Entry>,
}

/// Menus show the configured shortcuts (see `keymap`); the shortcut
/// written next to each item is only documentation of its default.
pub fn spec(editor: &Editor, keys: &crate::keymap::Keymap) -> Vec<Menu> {
    let item = |id: &str, label: &str, _default: Option<&str>, icon: Option<&str>| Entry::Item {
        id: id.into(),
        label: label.into(),
        shortcut: keys.menu_accelerator(id).or_else(|| if cfg!(target_os = "macos") { None } else { keys.get(id) }),
        icon: icon.map(Into::into),
        toggle: TOGGLES.contains(&id),
    };
    let mut tools = Vec::new();
    let mut last_cat = None;
    for t in editor.tools() {
        let i = t.info();
        if i.category == mapache_tools::Category::Panel {
            continue;
        }
        if last_cat.is_some_and(|c| c != i.category) {
            tools.push(Entry::Separator);
        }
        last_cat = Some(i.category);
        let id = format!("tool.{}", i.id);
        tools.push(Entry::Item {
            shortcut: keys.menu_accelerator(&id).or_else(|| if cfg!(target_os = "macos") { None } else { keys.get(&id) }),
            id,
            label: tr(i.name).into(),
            icon: Some(i.icon.into()),
            toggle: false,
        });
    }
    vec![
        Menu {
            title: tr("File"),
            entries: vec![
                item("app.open_dialog", tr("Open…"), Some("Cmd+O"), Some("folder-open")),
                item("file.new", tr("New Layer"), Some("Cmd+N"), Some("file-plus")),
                item("session.reset", tr("New Session"), None, Some("rotate-ccw")),
                item("app.open_reference", tr("Open Reference Layer…"), Some("Cmd+Shift+O"), Some("map")),
                Entry::Separator,
                item("app.download_area", tr("Download Area…"), Some("D"), Some("cloud-download")),
                item("app.download_view", tr("Download Visible Area"), Some("Alt+D"), Some("cloud-download")),
                item("app.query_download", tr("Download with a Query…"), None, Some("search")),
                item("app.download_selected_polygon", tr("Download Inside Selected Polygon"), None, Some("cloud-download")),
                item("app.download_along_selected", tr("Download Along Selected Line"), None, Some("route")),
                Entry::Separator,
                item("osm.update_areas", tr("Update Data"), None, Some("refresh-cw")),
                item("osm.update", tr("Update Selection"), None, Some("refresh-cw")),
                item("osm.download_referrers", tr("Download Parent Ways and Relations"), None, Some("cloud-download")),
                Entry::Separator,
                item("app.review", tr("Review & Upload Changes…"), Some("Cmd+Shift+U"), Some("cloud-upload")),
                item("app.review_selection", tr("Upload Selection…"), None, Some("cloud-upload")),
                item("app.changesets", tr("Your Changesets…"), None, Some("git-commit-horizontal")),
                item("app.export_changes", tr("Export Changes (.osc)…"), None, Some("file-down")),
                Entry::Separator,
                item("app.save", tr("Save"), Some("Cmd+S"), Some("save")),
                item("app.save_as", tr("Save As…"), Some("Cmd+Shift+S"), None),
                Entry::Separator,
                item("app.open_session", tr("Open Session…"), None, Some("folder-open")),
                item("app.save_session", tr("Save Session…"), None, Some("archive")),
                Entry::Separator,
                item("layer.close", tr("Close Layer"), Some("Cmd+W"), None),
            ],
        },
        Menu {
            title: tr("Edit"),
            entries: vec![
                item("edit.undo", tr("Undo"), Some("Cmd+Z"), Some("undo-2")),
                item("edit.redo", tr("Redo"), Some("Cmd+Shift+Z"), Some("redo-2")),
                Entry::Separator,
                // No native shortcuts: ⌘C/⌘V must keep working in text fields;
                // on the map the app handles them.
                item("app.copy", tr("Copy Objects  (⌘C)"), None, Some("clipboard-copy")),
                item("app.paste", tr("Paste Objects  (⌘V)"), None, Some("clipboard-paste")),
                item("app.paste_in_place", tr("Paste at Original Position  (⌥⌘V)"), None, Some("clipboard-paste")),
                Entry::Separator,
                item("tool.delete", tr("Delete"), None, Some("trash-2")),
                item("app.replace_tags", tr("Find and Replace in Tags…"), Some("Cmd+Shift+F"), Some("replace")),
                item("selection.clear", tr("Deselect All"), None, Some("x")),
                // macOS has Settings in the app menu.
                Entry::Separator,
                item("app.settings", tr("Settings…"), Some("Cmd+,"), Some("settings")),
            ],
        },
        Menu {
            title: tr("View"),
            entries: vec![
                item("ui.palette", tr("Command Palette…"), Some("Cmd+K"), Some("command")),
                Entry::Separator,
                item("view.zoom_data", tr("Zoom to All Data  (Home)"), Some("Cmd+0"), Some("maximize")),
                item("view.zoom_selection", tr("Zoom to Selection  (F)"), Some("Cmd+E"), Some("scan")),
                item("view.zoom_area", tr("Zoom to an Area…  (Z)"), None, Some("zoom-in")),
                item("view.isolate", tr("Show Only the Selection"), None, Some("focus")),
                Entry::Separator,
                item("ui.toggle_download_bounds", tr("Shade Areas Not Downloaded"), None, Some("square-dashed")),
                item("ui.toggle_way_direction", tr("Direction of Selected Ways"), None, Some("move-right")),
                item("ui.toggle_oneway_arrows", tr("One-Way Arrows"), None, Some("triangle")),
                item("ui.toggle_new_highlight", tr("Highlight New Objects"), None, Some("sparkles")),
                item("ui.toggle_wireframe", tr("Wireframe"), None, Some("scan")),
                Entry::Separator,
                item("ui.toggle_left", tr("Left Panel"), Some("Cmd+B"), Some("panel-left")),
                item("ui.toggle_right", tr("Right Panel"), Some("Cmd+Alt+B"), Some("panel-right")),
                item("ui.toggle_panels", tr("Show/Hide Both Panels"), Some("Cmd+\\"), Some("columns-3")),
            ],
        },
        Menu { title: tr("Tools"), entries: tools },
        Menu {
            title: tr("Automation"),
            entries: vec![
                item("app.agents", tr("AI Agents…"), None, Some("bot")),
                Entry::Separator,
                item("app.export_journal", tr("Save Steps as Script…"), None, Some("file-code")),
                item("app.run_script", tr("Run Script…"), None, Some("play")),
                Entry::Separator,
                item("app.automation_guide", tr("Automation Guide"), None, Some("book-open")),
            ],
        },
    ]
}

/// In-window menu bar (Windows/Linux). Returns the clicked item id.
/// `checked`: whether a toggle item is on.
pub fn egui_bar(ui: &mut egui::Ui, menus: &[Menu], enabled: impl Fn(&str) -> bool, checked: impl Fn(&str) -> Option<bool>) -> Option<String> {
    let mut clicked = None;
    egui::MenuBar::new().ui(ui, |ui| {
        for m in menus {
            ui.menu_button(m.title, |ui| {
                for e in &m.entries {
                    match e {
                        Entry::Separator => {
                            ui.separator();
                        }
                        Entry::Item { id, label, shortcut, icon, toggle } => {
                            // Toggles show a check while on, in place of their icon.
                            let icon = match (toggle, checked(id)) {
                                (true, Some(true)) => "check",
                                (true, _) => "",
                                _ => icon.as_deref().unwrap_or(""),
                            };
                            let text = crate::icons::with(icon, label);
                            let mut b = egui::Button::new(text);
                            if let Some(s) = shortcut {
                                b = b.shortcut_text(crate::icons::shortcut(s));
                            }
                            if ui.add_enabled(enabled(id), b).clicked() {
                                clicked = Some(id.clone());
                            }
                        }
                    }
                }
            });
        }
        ui.menu_button(tr("Help"), |ui| {
            if ui.button(tr("About Mapache")).clicked() {
                clicked = Some("app.about".into());
            }
            if ui.button(tr("Third-party licenses")).clicked() {
                clicked = Some("app.licenses".into());
            }
        });
    });
    clicked
}

#[cfg(target_os = "macos")]
pub mod native {
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Mutex;

    use eframe::egui;
    use muda::{AboutMetadata, CheckMenuItem, Menu as NsMenu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

    /// A plain item, or one with a check mark (toggles).
    enum Item {
        Plain(MenuItem),
        Check(CheckMenuItem),
    }

    impl Item {
        fn set_enabled(&self, on: bool) {
            match self {
                Item::Plain(i) => i.set_enabled(on),
                Item::Check(i) => i.set_enabled(on),
            }
        }
    }

    use super::{Entry, Menu};
    use crate::i18n::tr;

    /// The macOS menu bar. Shortcuts with Cmd are bound natively here;
    /// single-key tool shortcuts stay in the app (a native binding would
    /// swallow those keys while typing).
    pub struct NativeMenu {
        _menu: NsMenu,
        items: Vec<(String, Item)>,
        enabled: HashMap<String, bool>,
        rx: Receiver<String>,
    }

    impl NativeMenu {
        pub fn install(menus: &[Menu], ctx: egui::Context) -> Self {
            let bar = NsMenu::new();
            let about = AboutMetadata {
                name: Some("Mapache".into()),
                version: Some(crate::version_label()),
                comments: Some(tr("An accessible desktop OpenStreetMap editor, focused on data quality and ease of use.").into()),
                credits: Some("Fonts: Inter, JetBrains Mono (SIL OFL 1.1). Icons: Lucide (ISC).".into()),
                icon: {
                    let (rgba, w, h) = crate::icons::app_icon();
                    muda::Icon::from_rgba(rgba, w, h).ok()
                },
                ..Default::default()
            };
            let app = Submenu::new("Mapache", true);
            let settings_accel = menus
                .iter()
                .flat_map(|m| &m.entries)
                .find_map(|e| match e {
                    Entry::Item { id, shortcut, .. } if id == "app.settings" => shortcut.as_deref().and_then(|s| s.parse().ok()),
                    _ => None,
                });
            let settings = MenuItem::with_id("app.settings", tr("Settings…"), true, settings_accel);
            let licenses = MenuItem::with_id("app.licenses", tr("Third-party licenses"), true, None);
            let _ = app.append_items(&[
                &PredefinedMenuItem::about(Some(tr("About Mapache")), Some(about)),
                &licenses,
                &PredefinedMenuItem::separator(),
                &settings,
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(Some(tr("Services"))),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(Some(tr("Hide Mapache"))),
                &PredefinedMenuItem::hide_others(Some(tr("Hide Others"))),
                &PredefinedMenuItem::show_all(Some(tr("Show All"))),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(Some(tr("Quit Mapache"))),
            ]);
            let _ = bar.append(&app);
            let mut items = Vec::new();
            for m in menus {
                let sub = Submenu::new(m.title, true);
                let entries: Vec<&Entry> = m
                    .entries
                    .iter()
                    .filter(|e| !matches!(e, Entry::Item { id, .. } if id == "app.settings"))
                    .collect();
                // Drop a separator left dangling at the end.
                let entries: Vec<&Entry> = match entries.last() {
                    Some(Entry::Separator) => entries[..entries.len() - 1].to_vec(),
                    _ => entries,
                };
                for e in entries {
                    match e {
                        Entry::Separator => {
                            let _ = sub.append(&PredefinedMenuItem::separator());
                        }
                        Entry::Item { id, label, shortcut, toggle, .. } => {
                            let accel = shortcut.as_deref().filter(|s| s.contains("Cmd")).and_then(|s| s.parse().ok());
                            if *toggle {
                                let it = CheckMenuItem::with_id(id.as_str(), label, true, false, accel);
                                let _ = sub.append(&it);
                                items.push((id.clone(), Item::Check(it)));
                            } else {
                                let it = MenuItem::with_id(id.as_str(), label, true, accel);
                                let _ = sub.append(&it);
                                items.push((id.clone(), Item::Plain(it)));
                            }
                        }
                    }
                }
                let _ = bar.append(&sub);
            }
            let window = Submenu::new(tr("Window"), true);
            let _ = window.append_items(&[&PredefinedMenuItem::minimize(Some(tr("Minimize"))), &PredefinedMenuItem::fullscreen(Some(tr("Enter Full Screen")))]);
            let _ = bar.append(&window);
            bar.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();

            let (tx, rx) = channel();
            let tx = Mutex::new(tx);
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(e.id.0);
                ctx.request_repaint();
            }));
            NativeMenu { _menu: bar, items, enabled: HashMap::new(), rx }
        }

        pub fn poll(&self) -> Vec<String> {
            self.rx.try_iter().collect()
        }

        /// Check marks follow the real state (macOS flips a check item on
        /// click by itself; this puts it back if the click changed nothing).
        pub fn sync_checked(&self, checked: impl Fn(&str) -> Option<bool>) {
            for (id, it) in &self.items {
                if let (Item::Check(c), Some(on)) = (it, checked(id)) {
                    if c.is_checked() != on {
                        c.set_checked(on);
                    }
                }
            }
        }

        /// Grey out items whose action cannot run now.
        pub fn sync_enabled(&mut self, enabled: impl Fn(&str) -> bool) {
            for (id, it) in &self.items {
                let on = enabled(id);
                if self.enabled.get(id) != Some(&on) {
                    it.set_enabled(on);
                    self.enabled.insert(id.clone(), on);
                }
            }
        }
    }
}
