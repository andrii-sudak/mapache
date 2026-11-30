//! Keyboard shortcuts: one per command, defaults from the actions, tools,
//! app commands and menus, overridden by the user's settings. Everything
//! that shows or handles a shortcut (keys, the macOS menu bar, the search
//! palette, tool bars) reads it from here.

use std::collections::{BTreeMap, HashMap};
use std::sync::RwLock;

use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use mapache_editor::Editor;

use crate::palette::APP_COMMANDS;

/// A command that can have a shortcut.
#[derive(Clone, Debug)]
pub struct Binding {
    pub id: String,
    pub name: String,
    pub category: String,
    pub icon: String,
    pub default: Option<String>,
}

/// Extra fixed shortcuts (not shown, not configurable): a second key some
/// keyboards or habits need. Active while the command keeps its default.
const ALIASES: &[(&str, &str)] = &[("Backspace", "tool.delete")];

/// Shortcuts the macOS menu bar shows for commands whose own default is
/// a plain key (menus can only bind combinations with Cmd).
const MENU_ACCELERATORS: &[(&str, &str)] = &[("view.zoom_data", "Cmd+0"), ("view.zoom_selection", "Cmd+E"), ("app.download_area", "Cmd+Shift+D")];

/// Commands only reachable from menus.
const MENU_COMMANDS: &[(&str, &str, &str, &str, Option<&str>)] = &[
    ("ui.palette", "Command palette", "View", "command", Some("Cmd+K")),
    ("app.review", "Review & upload changes", "File", "cloud-upload", Some("Cmd+Shift+U")),
    ("app.review_selection", "Upload selection", "File", "cloud-upload", None),
    ("app.changesets", "Your changesets", "File", "git-commit-horizontal", None),
    ("app.open_session", "Open session", "File", "folder-open", None),
    ("app.save_session", "Save session", "File", "archive", None),
    ("app.export_changes", "Export changes (.osc)", "File", "file-down", None),
    ("app.settings", "Settings", "App", "settings", Some("Cmd+,")),
    ("layer.close", "Close layer", "Layers", "x", Some("Cmd+W")),
];

pub fn parse(s: &str) -> Option<KeyboardShortcut> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    // "Cmd++" style is not used; "," and "\\" are plain key names.
    for part in s.split('+') {
        match part {
            "Cmd" | "Ctrl" => mods = mods | Modifiers::COMMAND,
            "Shift" => mods = mods | Modifiers::SHIFT,
            "Alt" => mods = mods | Modifiers::ALT,
            k => key = Key::from_name(k),
        }
    }
    key.map(|k| KeyboardShortcut::new(mods, k))
}

/// "Cmd+Shift+K" for a pressed combination.
pub fn format(mods: Modifiers, key: Key) -> String {
    let mut s = String::new();
    if mods.command || mods.mac_cmd || mods.ctrl {
        s.push_str("Cmd+");
    }
    if mods.alt {
        s.push_str("Alt+");
    }
    if mods.shift {
        s.push_str("Shift+");
    }
    s.push_str(key.name());
    s
}

pub struct Keymap {
    pub bindings: Vec<Binding>,
    overrides: BTreeMap<String, String>,
}

static CURRENT: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// The shortcut to show for a command (as configured), if any.
pub fn display(id: &str) -> Option<String> {
    CURRENT.read().ok()?.as_ref()?.get(id).cloned()
}

impl Keymap {
    pub fn new(editor: &Editor, overrides: BTreeMap<String, String>) -> Self {
        let mut bindings: Vec<Binding> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut add = |b: Binding| {
            if seen.insert(b.id.clone()) {
                bindings.push(b);
            }
        };
        for c in APP_COMMANDS {
            let category = if c.id.starts_with("view.") || c.id.starts_with("ui.") { "View" } else { "File" };
            add(Binding { id: c.id.into(), name: c.name.into(), category: category.into(), icon: c.icon.into(), default: c.shortcut.map(Into::into) });
        }
        for (id, name, category, icon, default) in MENU_COMMANDS {
            add(Binding { id: (*id).into(), name: (*name).into(), category: (*category).into(), icon: (*icon).into(), default: default.map(Into::into) });
        }
        for a in editor.actions() {
            // Actions that need typed parameters can't run from a key.
            if a.params.iter().any(|p| p.required) || matches!(a.id.as_str(), "file.open" | "file.save" | "layer.close") {
                continue;
            }
            add(Binding { id: a.id.clone(), name: a.name.clone(), category: a.category.clone(), icon: a.icon.clone().unwrap_or_default(), default: a.shortcut.clone() });
        }
        let k = Keymap { bindings, overrides };
        k.publish();
        k
    }

    fn publish(&self) {
        let map: HashMap<String, String> = self.bindings.iter().filter_map(|b| Some((b.id.clone(), self.get(&b.id)?))).collect();
        if let Ok(mut c) = CURRENT.write() {
            *c = Some(map);
        }
    }

    pub fn overrides(&self) -> &BTreeMap<String, String> {
        &self.overrides
    }

    fn default_of(&self, id: &str) -> Option<String> {
        self.bindings.iter().find(|b| b.id == id).and_then(|b| b.default.clone())
    }

    /// The configured shortcut of a command.
    pub fn get(&self, id: &str) -> Option<String> {
        match self.overrides.get(id) {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(s.clone()),
            None => self.default_of(id),
        }
    }

    pub fn is_default(&self, id: &str) -> bool {
        !self.overrides.contains_key(id)
    }

    /// The command already using a shortcut, other than `except`.
    pub fn owner(&self, shortcut: &str, except: &str) -> Option<&Binding> {
        let k = parse(shortcut)?;
        self.bindings.iter().find(|b| b.id != except && self.get(&b.id).and_then(|s| parse(&s)) == Some(k))
    }

    /// Bind `shortcut` (None: unbind) to `id`; a command that had it loses
    /// it. Returns the name of that command.
    pub fn set(&mut self, id: &str, shortcut: Option<String>) -> Option<String> {
        let mut taken = None;
        if let Some(s) = &shortcut {
            if let Some(other) = self.owner(s, id).map(|b| (b.id.clone(), b.name.clone())) {
                self.overrides.insert(other.0, String::new());
                taken = Some(other.1);
            }
        }
        let value = shortcut.unwrap_or_default();
        if Some(&value) == self.default_of(id).as_ref() || (value.is_empty() && self.default_of(id).is_none()) {
            self.overrides.remove(id);
        } else {
            self.overrides.insert(id.into(), value);
        }
        self.publish();
        taken
    }

    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
        self.publish();
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
        self.publish();
    }

    /// Shortcut a menu item shows natively (macOS: only Cmd combinations).
    pub fn menu_accelerator(&self, id: &str) -> Option<String> {
        match self.get(id) {
            Some(s) if s.contains("Cmd") => Some(s),
            Some(_) if self.is_default(id) => MENU_ACCELERATORS.iter().find(|(i, _)| *i == id).map(|(_, s)| s.to_string()),
            Some(_) => None,
            None => None,
        }
    }

    /// What the app itself listens for. `menu_ids`: commands in the
    /// native menu bar, whose Cmd shortcuts the system delivers instead.
    pub fn key_bindings(&self, menu_ids: &[String]) -> Vec<(KeyboardShortcut, String)> {
        let mut out: Vec<(KeyboardShortcut, String)> = Vec::new();
        for b in &self.bindings {
            let Some(k) = self.get(&b.id).and_then(|s| parse(&s)) else { continue };
            if cfg!(target_os = "macos") && k.modifiers.command && menu_ids.contains(&b.id) {
                continue;
            }
            out.push((k, b.id.clone()));
        }
        if !cfg!(target_os = "macos") {
            for (id, s) in MENU_ACCELERATORS {
                if self.is_default(id) {
                    if let Some(k) = parse(s) {
                        out.push((k, id.to_string()));
                    }
                }
            }
        }
        for (s, id) in ALIASES {
            if self.is_default(id) {
                if let Some(k) = parse(s) {
                    out.push((k, id.to_string()));
                }
            }
        }
        // More modifiers first, so Shift+Y is not taken by Y.
        out.sort_by_key(|(k, _)| std::cmp::Reverse(k.modifiers.shift as u8 + k.modifiers.command as u8 + k.modifiers.alt as u8));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_conflicts_and_reset() {
        let ed = Editor::new();
        let mut k = Keymap::new(&ed, BTreeMap::new());
        assert_eq!(k.get("view.zoom_selection").as_deref(), Some("F"));
        assert_eq!(k.get("tool.orthogonalize").as_deref(), Some("Q"));
        // Taking Q for zoom unbinds orthogonalize.
        let taken = k.set("view.zoom_selection", Some("Q".into()));
        assert!(taken.is_some());
        assert_eq!(k.get("tool.orthogonalize"), None);
        assert_eq!(display("view.zoom_selection").as_deref(), Some("Q"));
        // Back to the default removes the override.
        k.set("view.zoom_selection", Some("F".into()));
        assert!(k.is_default("view.zoom_selection"));
        k.reset_all();
        assert_eq!(k.get("tool.orthogonalize").as_deref(), Some("Q"));
        assert_eq!(k.menu_accelerator("view.zoom_selection").as_deref(), Some("Cmd+E"));
        assert_eq!(format(Modifiers::COMMAND | Modifiers::SHIFT, Key::K), "Cmd+Shift+K");
        assert_eq!(parse("Cmd+,").map(|s| s.logical_key), Some(Key::Comma));
    }
}
