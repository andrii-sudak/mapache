//! Properties panel: preset header with a form, plus the raw tags as live
//! text (`key=value` per line). Works on multiple selected objects: common
//! values are shown, differing ones as ‹mixed›, and edits apply to all.

use std::collections::BTreeMap;

use crate::icons;
use eframe::egui::{self, Color32, RichText};
use mapache_core::{DataSet, Prim};
use mapache_editor::{ActionCall, Editor};
use mapache_presets::{geometries_for, geometry_of, FieldKind, PresetRef};
use rustc_hash::FxHashMap;
use serde_json::{json, Map, Value};
use crate::i18n::{tr, tr_msg, trf, trn};

const MIXED: &str = "‹mixed›";

/// A selection told apart cheaply, to work things out for it once: the
/// data's generation, how many objects and a hash of them (no copy of a
/// selection that may be half a million objects).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelKey(u64, usize, u64);

impl SelKey {
    pub fn of(generation: u64, sel: &[Prim]) -> SelKey {
        use std::hash::{Hash, Hasher};
        let mut h = rustc_hash::FxHasher::default();
        sel.hash(&mut h);
        SelKey(generation, sel.len(), h.finish())
    }
}

/// What the panel shows for one selection of one state of the data.
struct Shown {
    key: SelKey,
    tags: BTreeMap<String, Option<String>>,
    measured: Option<String>,
}

#[derive(Default)]
pub struct Props {
    /// A left drag on empty map moves it (Settings > Keyboard and mouse), for the hints
    /// shown with nothing selected.
    pub drag_pans: bool,
    /// Two fingers on a trackpad move the map (else they zoom), for the
    /// same hints.
    pub pad_pans: bool,
    /// The selection shown, and what is worked out for it.
    shown: Option<Shown>,
    /// What the panel button under the pointer would do, on the map.
    button_marks: Vec<mapache_editor::module::Mark>,
    text: String,
    fields: FxHashMap<String, String>,
    pub(crate) search: Option<String>,
    /// Tags as `key=value` text instead of the table.
    text_mode: bool,
    /// Table edit buffers: original key -> (key, value) being edited.
    rows: FxHashMap<String, (String, String)>,
    new_row: (String, String),
    /// Member role being edited: (relation, index, text).
    role_edit: Option<(Prim, usize, String)>,
    /// A member just moved: the relation, where it went, where it was, and
    /// when (its row flashes, the one it swapped with too, more faintly).
    moved: Option<(Prim, usize, usize, std::time::Instant)>,
    /// "Add to relation" search and role.
    add_rel: Option<(String, String)>,
    /// The relations that search finds, per (layer, data, language,
    /// text): each relation's name and kind is worked out to match it, too
    /// much to do every frame with thousands.
    rel_found: Option<RelFound>,
    /// The History button was pressed (the app fetches it).
    pub wants_history: bool,
    /// "Show only this" was pressed (the app runs view.isolate).
    pub wants_isolate: bool,
    /// The panel's scrolling part is longer than it (has a scroll bar),
    /// as of the last frame.
    pub scrolls: bool,
    /// A panel asks to preview this tool call on the map (set each frame).
    pub preview_call: Option<ActionCall>,
    /// Field showing suggestions: ("v:<key>" for a value, "k:new" for the
    /// new row's key, "v:new"), and where to show them.
    /// The tag suggestions open: for which field (and its widget), where.
    suggest: Option<(String, egui::Rect, egui::Id)>,
    /// The suggestion picked with the arrow keys (Enter takes it).
    suggest_sel: Option<usize>,
    /// Tab pressed in a tag's value: the row whose key takes the focus
    /// next (past the row's buttons; the last row: the new tag's key).
    tab_to: Option<usize>,
    /// Counts from the data, per data generation: key → values, "" → keys.
    counts: Option<(u64, FxHashMap<String, Vec<(String, usize)>>)>,
    /// Preset ids starred by the user, and the ones used lately (newest
    /// first); kept in settings by the app.
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    /// Favorites or recents changed: the app saves them.
    pub prefs_changed: bool,
    /// What the modules say about the selection, per selection and data
    /// generation (a route's analysis isn't free).
    inspectors: Option<((Vec<Prim>, u64), Vec<mapache_editor::module::Inspector>)>,
    /// The inspectors are showing (their map marks apply).
    inspecting: bool,
    /// A key or tag whose wiki card was asked for (the app shows it).
    pub wiki_request: Option<(String, Option<String>)>,
    /// Objects of the list item under the pointer (the map highlights
    /// them), and of one clicked (the map goes to them).
    pub hover: Vec<Prim>,
    pub focus: Option<Vec<Prim>>,
    /// A module's map editing mode is on for this selection.
    /// The map mode on: for which selection, which inspector, which mode.
    map_mode_for: Option<(Vec<Prim>, usize, usize)>,
    /// The selection a mode last turned itself on for (once only: after
    /// Esc it stays off).
    auto_mode_for: Option<Vec<Prim>>,
    /// While on: the action a map click runs, the hint to show, whether
    /// a click anywhere counts (previewed under the pointer), and params
    /// of its own for the action.
    pub click: Option<(String, String, bool, Value)>,
    /// Pointing a direction field at the map: its key, for that selection.
    aiming: Option<(String, Vec<Prim>)>,
    /// That mode ends after one click.
    pub click_once: bool,
    /// Street photos along the selected street (set by the app): their
    /// index and a description; whether a photo layer is on; the one
    /// clicked (the app opens it).
    pub photos_near: Vec<(usize, String)>,
    pub photo_layers: bool,
    pub open_photo: Option<usize>,
    /// Keys and values used across OSM (taginfo), outdated tags (wiki).
    pub hints: crate::tag_hints::TagHints,
    /// Wikidata lookups for the Wikidata fields.
    wikidata: crate::wikidata::Wikidata,
}

/// A key or value offered while typing: how many use it across OSM (when
/// taginfo knows) and what it means.
struct Suggestion {
    text: String,
    count: Option<String>,
    about: Option<String>,
}

/// How many recently used presets are remembered.
const RECENT: usize = 12;

impl Props {
    /// What the modules said is asked again (a setting they read changed).
    pub fn refresh_inspectors(&mut self) {
        self.inspectors = None;
    }
    /// Open the preset search ("Change type…").
    pub fn open_type_search(&mut self) {
        self.search = Some(String::new());
    }

    /// A preset was applied (from here, the palette, a script…).
    pub fn note_used(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(RECENT);
        self.prefs_changed = true;
    }

    fn toggle_favorite(&mut self, id: &str) {
        if self.favorites.iter().any(|f| f == id) {
            self.favorites.retain(|f| f != id);
        } else {
            self.favorites.push(id.to_string());
        }
        self.prefs_changed = true;
    }
}

/// key -> Some(value) if all selected share it, None if they differ.
fn common_tags(ds: &DataSet, sel: &[Prim]) -> BTreeMap<String, Option<String>> {
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (i, &p) in sel.iter().enumerate() {
        for (k, v) in ds.tag_pairs(p) {
            match out.get_mut(k) {
                Some(slot) => {
                    if slot.as_deref() != Some(v) {
                        *slot = None;
                    }
                }
                None => {
                    out.insert(k.to_string(), if i == 0 { Some(v.to_string()) } else { None });
                }
            }
        }
        // Keys missing on this object differ too.
        for (k, slot) in out.iter_mut() {
            if ds.tag(p, k).is_none() {
                *slot = None;
            }
        }
    }
    out
}

fn tags_text(tags: &BTreeMap<String, Option<String>>) -> String {
    tags.iter()
        .map(|(k, v)| format!("{k}={}", v.as_deref().unwrap_or(MIXED)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Under a tag the wiki marks as outdated: what it says, and a button per
/// replacement; returns the changes of the one clicked.
/// Tags shown at most under "Often with".
const OFTEN: usize = 10;

/// From the offline wiki: for each tag that another one implies with the
/// same value, that other tag ("oneway" → "highway=motorway"); and the
/// tags or keys the object's tags are often used with that it lacks (its
/// first tags' lists first).
fn wiki_relations(p: &mapache_io::wiki_pack::Pack, tags: &BTreeMap<String, Option<String>>) -> (BTreeMap<String, String>, Vec<String>) {
    let mut implied = BTreeMap::new();
    let mut often: Vec<String> = Vec::new();
    for (k, v) in tags {
        let Some(v) = v else { continue };
        for t in p.implies(k, Some(v)) {
            if let Some((ik, iv)) = t.split_once('=')
                && tags.get(ik).is_some_and(|x| x.as_deref() == Some(iv))
            {
                implied.entry(ik.to_string()).or_insert_with(|| format!("{k}={v}"));
            }
        }
        for t in p.combination(k, Some(v)) {
            let key = t.split_once('=').map_or(t.as_str(), |(k, _)| k);
            if !tags.contains_key(key) && !often.contains(t) && often.len() < OFTEN {
                often.push(t.clone());
            }
        }
    }
    (implied, often)
}

fn outdated_note(ui: &mut egui::Ui, key: &str, value: Option<&str>, o: &mapache_io::wiki::Outdated) -> Option<Map<String, Value>> {
    let mut picked = None;
    let status = tr(&o.status);
    let text = if o.whole_key {
        trf("The wiki marks the key {key} as {status}", &[("key", &key), ("status", &status)])
    } else {
        trf("The wiki marks {tag} as {status}", &[("tag", &format!("{key}={}", value.unwrap_or(""))), ("status", &status)])
    };
    ui.label(RichText::new(crate::icons::with("triangle-alert", &text)).color(crate::theme::warning(ui)).size(crate::theme::size::SMALL));
    if o.replaced_by.is_empty() {
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::theme::hint(tr("Use instead:")));
        for r in o.replaced_by.iter().take(4) {
            // "a=b + c=d": all of them. A bare key takes the value when the
            // whole key is outdated; otherwise it's only a pointer.
            let parts: Vec<(&str, Option<&str>)> = r.split(" + ").map(|t| t.trim()).map(|t| t.split_once('=').map_or((t, None), |(k, v)| (k, Some(v)))).collect();
            let doable = value.is_some() && parts.iter().all(|(_, v)| v.is_some() || o.whole_key);
            if !doable {
                ui.label(RichText::new(r).monospace().weak());
                continue;
            }
            if ui.small_button(RichText::new(r).monospace()).on_hover_text(tr("Replace it")).clicked() {
                let mut c = Map::new();
                c.insert(key.to_string(), Value::Null);
                for (nk, nv) in &parts {
                    c.insert(nk.to_string(), json!(nv.or(value)));
                }
                picked = Some(c);
            }
        }
    });
    picked
}

fn set_tags(changes: Map<String, Value>) -> Option<ActionCall> {
    (!changes.is_empty()).then(|| ActionCall::new("edit.set_tags", json!({ "tags": changes })))
}

impl Props {
    /// Suggestions for a value of `key` (or for keys when `key` is None):
    /// what the loaded data uses most, then what all of OSM uses most
    /// (taginfo), then the presets' options.
    fn suggestions(&mut self, ctx: &egui::Context, editor: &Editor, ds: &DataSet, key: Option<&str>, typed: &str) -> Vec<Suggestion> {
        const MAX: usize = 10;
        /// At most this many from the open data, so OSM's own show too.
        const LOCAL: usize = 5;
        let generation = ds.generation();
        if self.counts.as_ref().is_none_or(|(g, _)| *g != generation) {
            self.counts = Some((generation, FxHashMap::default()));
        }
        let cache = &mut self.counts.as_mut().unwrap().1;
        let id = key.unwrap_or("").to_string();
        let used = cache
            .entry(id)
            .or_insert_with(|| match key {
                Some(k) => ds.value_counts(k),
                None => ds.key_counts(),
            })
            .clone();
        let osm = match key {
            Some(k) => self.hints.values(ctx, k),
            None => self.hints.keys(ctx, typed),
        };
        let t = typed.trim().to_lowercase();
        let q = crate::i18n::Search::new(typed);
        let wanted = |s: &str| s.to_lowercase() != t && q.finds(s);
        let mut out: Vec<Suggestion> = Vec::new();
        for (v, _) in used.iter().filter(|(v, _)| wanted(v)).take(LOCAL) {
            out.push(Suggestion { text: v.clone(), count: None, about: None });
        }
        for u in osm.iter().filter(|u| wanted(&u.text)) {
            let count = Some(mapache_io::taginfo::short_count(u.count));
            if let Some(o) = out.iter_mut().find(|o| o.text == u.text) {
                o.count = count;
                o.about = u.description.clone();
            } else if out.len() < MAX {
                out.push(Suggestion { text: u.text.clone(), count, about: u.description.clone() });
            }
        }
        if let Some(k) = key {
            for v in editor.presets.options_for_key(k) {
                if out.len() < MAX && wanted(&v) && !out.iter().any(|o| o.text == v) {
                    out.push(Suggestion { text: v, count: None, about: None });
                }
            }
        }
        out
    }

    /// The suggestion list under a field; returns the picked one.
    fn suggestion_popup(&mut self, ui: &egui::Ui, id: &str, items: &[Suggestion]) -> Option<String> {
        let (sid, rect, field) = self.suggest.clone()?;
        if sid != id || items.is_empty() {
            return None;
        }
        let mut picked = None;
        // Up and down move through the list, Enter takes the one picked.
        let n = items.len();
        let (down, up, enter) = ui.ctx().input_mut(|i| {
            (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), self.suggest_sel.is_some() && i.key_pressed(egui::Key::Enter))
        });
        if down {
            self.suggest_sel = Some(self.suggest_sel.map_or(0, |k| (k + 1).min(n - 1)));
        }
        if up {
            self.suggest_sel = self.suggest_sel.and_then(|k| k.checked_sub(1));
        }
        let sel = self.suggest_sel.filter(|&k| k < n);
        if enter {
            picked = sel.map(|k| items[k].text.clone());
        }
        // As wide as its longest line needs (at least the field), within
        // the window.
        let pad = crate::theme::space::S;
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let small = egui::FontId::proportional(crate::theme::size::SMALL);
        let need = ui.ctx().fonts_mut(|f| {
            items
                .iter()
                .map(|s| {
                    let t = f.layout_no_wrap(s.text.clone(), font.clone(), egui::Color32::WHITE).size().x;
                    let c = s.count.as_ref().map_or(0.0, |c| f.layout_no_wrap(c.clone(), small.clone(), egui::Color32::WHITE).size().x + 2.0 * pad);
                    t + c + 2.0 * pad
                })
                .fold(0.0f32, f32::max)
        });
        let screen = ui.ctx().content_rect();
        let w = need.max(rect.width() - 8.0).min(screen.width() - 16.0);
        let x = rect.left().min(screen.right() - w - 16.0).max(screen.left());
        let r = egui::Area::new(egui::Id::unique(("suggest", id))).fixed_pos(egui::pos2(x, rect.bottom() + 2.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(4.0).show(ui, |ui| {
                ui.set_min_width(w);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, s) in items.iter().enumerate() {
                    let (row, resp) = crate::theme::row_sized(ui, egui::vec2(w, crate::theme::ROW), sel == Some(k), false);
                    if sel == Some(k) {
                        resp.scroll_to_me(None);
                    }
                    ui.painter().text(row.left_center() + egui::vec2(pad, 0.0), egui::Align2::LEFT_CENTER, &s.text, font.clone(), ui.visuals().text_color());
                    if let Some(c) = &s.count {
                        ui.painter().text(row.right_center() - egui::vec2(pad, 0.0), egui::Align2::RIGHT_CENTER, c, small.clone(), ui.visuals().weak_text_color());
                    }
                    let resp = match &s.about {
                        Some(a) => resp.on_hover_text(a),
                        None => resp,
                    };
                    if resp.clicked() {
                        picked = Some(s.text.clone());
                    }
                }
            });
        });
        // Keep it open while the pointer is over it (the field has just lost
        // focus to the click); closed by Escape, or once the focus is
        // anywhere but its field (a click elsewhere, the preset search).
        let elsewhere = ui.ctx().memory(|m| m.focused() != Some(field));
        if picked.is_some() || ui.input(|i| i.key_pressed(egui::Key::Escape)) || (!r.response.hovered() && elsewhere) {
            self.suggest = None;
            self.suggest_sel = None;
        }
        picked
    }

    /// Whether the pointer is over the suggestion list of `id` (a press on
    /// it takes the focus from its field a frame before the click).
    fn over_suggestions(ctx: &egui::Context, id: &str) -> bool {
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(("suggest", id)));
        ctx.pointer_latest_pos().is_some_and(|p| ctx.layer_id_at(p) == Some(layer))
    }

    fn tags_table_ui(&mut self, ui: &mut egui::Ui, editor: &Editor, ds: &DataSet, tags: &BTreeMap<String, Option<String>>, out: &mut Vec<ActionCall>) {
        let edited = edited_tags(editor, ds);
        const ROW: f32 = crate::theme::ROW;
        let gap = crate::theme::space::S;
        let full = ui.available_width();
        // key | value | ×, with the × column as wide as a row is tall so
        // its right edge lines up with the fields above. The key column is
        // as wide as the longest key needs (within limits): values, often
        // longer (names, addresses), get the rest.
        let mono = egui::TextStyle::Monospace;
        let char_w = {
            let font = mono.resolve(ui.style());
            ui.fonts_mut(|f| f.glyph_width(&font, 'm'))
        };
        let longest = tags.keys().map(|k| k.chars().count()).max().unwrap_or(0).max(4) as f32;
        let key_w = (longest * char_w + 16.0).clamp(full * 0.26, full * 0.42).floor();
        let val_w = (full - key_w - 2.0 * ROW - 3.0 * gap).max(60.0);
        // Text longer than its field: the whole of it on hover.
        let fits = |text: &str, w: f32| text.chars().count() as f32 * char_w + 14.0 <= w;
        // Real text fields (sunken background, border on hover/focus), just
        // tighter than the default so the table stays compact.
        let margin = egui::Margin::symmetric(6, 0);
        let mut changes = Map::new();
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        // Outdated tags: iD's list (with the upgrade) and the OSM wiki.
        let known: BTreeMap<&str, &str> = tags.iter().filter_map(|(k, v)| Some((k.as_str(), v.as_deref()?))).collect();
        let upgrade = mapache_validator::upgrade_tags(&known);
        if let Some(u) = &upgrade {
            ui.horizontal_wrapped(|ui| {
                let what = match (u.removed.is_empty(), u.added.is_empty()) {
                    (false, false) => format!("{} → {}", u.removed.join(", "), u.added.join(", ")),
                    (false, true) => u.removed.join(", "),
                    _ => format!("+ {}", u.added.join(", ")),
                };
                ui.label(RichText::new(crate::icons::with("triangle-alert", &trf("Outdated: {tags}", &[("tags", &what)]))).color(crate::theme::warning(ui)).size(crate::theme::size::SMALL));
                if ui.small_button(tr("Upgrade tags")).clicked() {
                    changes.extend(u.changes.clone());
                }
            });
        }
        let covered: Vec<&str> = upgrade.iter().flat_map(|u| u.removed.iter()).filter_map(|t| t.split('=').next()).collect();
        let listed: Vec<(String, Option<String>)> = tags.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let wiki = self.hints.outdated(ui.ctx(), &listed);
        // With the offline wiki: tags another one implies already, and
        // what the tags are often used with.
        let pack = crate::tag_hints::pack();
        let (implied, often) = pack.as_deref().map(|p| wiki_relations(p, tags)).unwrap_or_default();
        let tab = ui.input(|i| i.key_pressed(egui::Key::Tab) && !i.modifiers.any());
        for (i, (k, v)) in tags.iter().enumerate() {
            let shown_v = v.clone().unwrap_or_default();
            let (kb, vb) = self.rows.entry(k.clone()).or_insert_with(|| (k.clone(), shown_v.clone()));
            // Added or changed in this session: the review's colors.
            let state = edited.get(k.as_str());
            let row = ui.horizontal(|ui| {
                let (key_color, value_color) = match state {
                    Some(Edited::Added) => (Some(crate::review::ink(ui, crate::review::CREATED)), Some(crate::review::ink(ui, crate::review::CREATED))),
                    Some(Edited::Changed(_)) => (None, Some(crate::review::ink(ui, crate::review::MODIFIED))),
                    None => (None, None),
                };
                let key_fits = fits(kb, key_w);
                let kr = ui
                    .add_sized([key_w, ROW], egui::TextEdit::singleline(kb).font(mono.clone()).margin(margin).align(egui::Align2::LEFT_CENTER).text_color(key_color.unwrap_or(ui.visuals().weak_text_color())))
                    .on_hover_cursor(egui::CursorIcon::Text);
                let kr = if key_fits || kr.has_focus() { kr } else { kr.on_hover_text(k.as_str()) };
                let hint = if v.is_none() { MIXED } else { "" };
                let value_fits = fits(vb, val_w);
                let mut value_edit = egui::TextEdit::singleline(vb).font(mono.clone()).margin(margin).align(egui::Align2::LEFT_CENTER).hint_text(hint);
                if let Some(c) = value_color {
                    value_edit = value_edit.text_color(c);
                }
                let vr = ui.add_sized([val_w, ROW], value_edit).on_hover_cursor(egui::CursorIcon::Text);
                let vr = if value_fits || vr.has_focus() { vr } else { vr.on_hover_text(shown_v.as_str()) };
                let vr = match state {
                    Some(Edited::Added) if !vr.has_focus() => vr.on_hover_text(tr("Added in this session")),
                    Some(Edited::Changed(old)) if !vr.has_focus() => vr.on_hover_text(trf("Changed in this session; it was “{old}”", &[("old", old)])),
                    _ => vr,
                };
                let info = ui.add_sized([ROW, ROW], egui::Button::new(RichText::new(crate::icons::icon("book-open")).size(crate::theme::size::ROW_ICON).weak()).frame(false)).on_hover_text(tr("What the OSM wiki says about it"));
                let del = ui.add_sized([ROW, ROW], egui::Button::new(RichText::new(crate::icons::icon("x")).size(crate::theme::size::ROW_ICON)).frame(false)).on_hover_text(tr("Delete tag"));
                (kr, vr, del, info)
            });
            let (kr, vr, del, info) = row.inner;
            // Tab from a value: on to the next tag's key, not its buttons.
            if self.tab_to == Some(i) {
                kr.request_focus();
                self.tab_to = None;
            }
            if tab && (vr.has_focus() || vr.lost_focus()) {
                self.tab_to = Some(i + 1);
            }
            if info.clicked() {
                self.wiki_request = Some((k.clone(), v.clone()));
            }
            if let Some(by) = implied.get(k) {
                ui.label(crate::theme::hint(trf("{by} already implies it, says the wiki", &[("by", by)])));
            }
            if let Some(o) = wiki[i].as_ref().filter(|_| !covered.contains(&k.as_str())) {
                if let Some(c) = outdated_note(ui, k, v.as_deref(), o) {
                    changes.extend(c);
                    continue;
                }
            }
            if del.clicked() {
                changes.insert(k.clone(), Value::Null);
                continue;
            }
            // Value suggestions while editing it.
            let sid = format!("v:{k}");
            if vr.gained_focus() || (vr.has_focus() && vr.changed()) {
                self.suggest = Some((sid.clone(), vr.rect, vr.id));
                self.suggest_sel = None;
            }
            if let Some(sg) = self.suggest.as_mut().filter(|sg| sg.2 == vr.id) {
                sg.1 = vr.rect;
            }
            if self.suggest.as_ref().is_some_and(|(s, ..)| *s == sid) {
                let typed = self.rows.get(k).map(|r| r.1.clone()).unwrap_or_default();
                let items = self.suggestions(ui.ctx(), editor, ds, Some(k), &typed);
                if let Some(v) = self.suggestion_popup(ui, &sid, &items) {
                    if let Some(row) = self.rows.get_mut(k) {
                        row.1 = v.clone();
                    }
                    changes.insert(k.clone(), json!(v));
                    continue;
                }
            }
            let Some((kb, vb)) = self.rows.get_mut(k) else { continue };
            if kr.lost_focus() || vr.lost_focus() {
                let (nk, nv) = (kb.trim().to_string(), vb.trim().to_string());
                if nk != *k {
                    // Renamed key: the value moves to the new key.
                    changes.insert(k.clone(), Value::Null);
                    if !nk.is_empty() && !(v.is_none() && nv.is_empty()) {
                        changes.insert(nk, json!(if nv.is_empty() { shown_v.clone() } else { nv }));
                    }
                } else if v.as_deref() != Some(nv.as_str()) && !(v.is_none() && nv.is_empty()) {
                    changes.insert(nk, if nv.is_empty() { Value::Null } else { json!(nv) });
                }
            }
        }
        // New tag row.
        let (nk, nv) = &mut self.new_row;
        let (kr, vr) = ui
            .horizontal(|ui| {
                let kr = ui.add_sized([key_w, ROW], egui::TextEdit::singleline(nk).font(mono.clone()).margin(margin).align(egui::Align2::LEFT_CENTER).hint_text(tr("+ key")));
                let vr = ui.add_sized([val_w, ROW], egui::TextEdit::singleline(nv).font(mono.clone()).margin(margin).align(egui::Align2::LEFT_CENTER).hint_text(tr("value")));
                (kr, vr)
            })
            .inner;
        if self.tab_to.is_some_and(|i| i >= tags.len()) {
            kr.request_focus();
            self.tab_to = None;
        }
        // Suggestions for the new row: keys, then values of that key.
        if kr.gained_focus() || (kr.has_focus() && kr.changed()) {
            self.suggest = Some(("k:new".into(), kr.rect, kr.id));
            self.suggest_sel = None;
        }
        if vr.gained_focus() || (vr.has_focus() && vr.changed()) {
            self.suggest = Some(("v:new".into(), vr.rect, vr.id));
            self.suggest_sel = None;
        }
        let (typed_k, typed_v) = (self.new_row.0.clone(), self.new_row.1.clone());
        if self.suggest.as_ref().is_some_and(|(s, ..)| s == "k:new") {
            let items = self.suggestions(ui.ctx(), editor, ds, None, &typed_k);
            if let Some(k) = self.suggestion_popup(ui, "k:new", &items) {
                self.new_row.0 = k;
                vr.request_focus();
            }
        }
        if self.suggest.as_ref().is_some_and(|(s, ..)| s == "v:new") && !typed_k.trim().is_empty() {
            let items = self.suggestions(ui.ctx(), editor, ds, Some(typed_k.trim()), &typed_v);
            if let Some(v) = self.suggestion_popup(ui, "v:new", &items) {
                self.new_row.1 = v;
            }
        }
        let (nk, nv) = &mut self.new_row;
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (vr.lost_focus() || (kr.lost_focus() && !nv.trim().is_empty()) || enter) && !nk.trim().is_empty() && !nv.trim().is_empty() {
            changes.insert(nk.trim().to_string(), json!(nv.trim()));
            *nk = String::new();
            *nv = String::new();
            // Keep typing: focus returns to the new row.
            kr.request_focus();
        }
        if !often.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::theme::hint(tr("Often with:")));
                for t in &often {
                    let b = ui.small_button(RichText::new(t).monospace()).on_hover_text(if t.contains('=') { tr("Add this tag") } else { tr("Add this key, then type its value") });
                    if b.clicked() {
                        match t.split_once('=') {
                            Some((k, v)) => {
                                changes.insert(k.to_string(), json!(v));
                            }
                            None => {
                                self.new_row = (t.clone(), String::new());
                                vr.request_focus();
                            }
                        }
                    }
                }
            });
        }
        out.extend(set_tags(changes));
    }

    /// Tags as `key=value` lines, applied when leaving the field.
    fn tags_text_ui(&mut self, ui: &mut egui::Ui, tags: &BTreeMap<String, Option<String>>, out: &mut Vec<ActionCall>) {
        let r = ui.add(
            egui::TextEdit::multiline(&mut self.text)
                .code_editor()
                .desired_rows(6)
                .desired_width(f32::INFINITY)
                .hint_text(tr("highway=residential\nname=Main Street")),
        );
        let mut problems = Vec::new();
        let parsed: Vec<(String, String)> = self
            .text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| match l.split_once('=') {
                Some((k, v)) if !k.trim().is_empty() => Some((k.trim().to_string(), v.trim().to_string())),
                _ => {
                    problems.push(trf("Missing \"=\" in: {line}", &[("line", &l)]));
                    None
                }
            })
            .collect();
        for p in &problems {
            let c = crate::theme::warning(ui);
            ui.label(RichText::new(p).color(c).small());
        }
        if r.lost_focus() && problems.is_empty() {
            let mut changes = Map::new();
            for (k, v) in &parsed {
                if v == MIXED {
                    continue;
                }
                if tags.get(k) != Some(&Some(v.clone())) {
                    changes.insert(k.clone(), if v.is_empty() { Value::Null } else { json!(v) });
                }
            }
            for k in tags.keys() {
                if !parsed.iter().any(|(pk, _)| pk == k) {
                    changes.insert(k.clone(), Value::Null);
                }
            }
            out.extend(set_tags(changes));
        }
    }

    /// One form row for a preset field.
    /// `label_w`: width of the label column, the same for every row.
    #[allow(clippy::too_many_arguments)]
    fn field_row(&mut self, ui: &mut egui::Ui, editor: &Editor, ds: &DataSet, f: &mapache_presets::Field, tags: &BTreeMap<String, Option<String>>, label_w: f32, out: &mut Vec<ActionCall>) {
        ui.horizontal_top(|ui| {
            // The label sits on the first line of the field, cut to the
            // column; the field takes the rest of the width.
            let tip = if f.keys.is_empty() { f.key.clone() } else { f.keys.join(", ") };
            ui.allocate_ui_with_layout(egui::vec2(label_w, crate::theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_size(egui::vec2(label_w, crate::theme::ROW));
                // Click: the key's (or the tag's, with a value) wiki card.
                let label = ui.add(egui::Label::new(&f.label).truncate().selectable(false).sense(egui::Sense::click())).on_hover_text(format!("{}\n{tip}\n{}", f.label, tr("Click: what the OSM wiki says")));
                if label.clicked() && !f.key.is_empty() {
                    let value = tags.get(&f.key).cloned().flatten();
                    self.wiki_request = Some((f.key.clone(), value));
                }
            });
            ui.vertical(|ui| self.field_input(ui, editor, ds, f, tags, out));
        });
    }

    fn field_input(&mut self, ui: &mut egui::Ui, editor: &Editor, ds: &DataSet, f: &mapache_presets::Field, tags: &BTreeMap<String, Option<String>>, out: &mut Vec<ActionCall>) {
        let set = |out: &mut Vec<ActionCall>, key: &str, v: Option<&str>| {
            let mut m = Map::new();
            m.insert(key.to_string(), v.filter(|v| !v.trim().is_empty()).map_or(Value::Null, |v| json!(v.trim())));
            out.extend(set_tags(m));
        };
        let current = |key: &str| tags.get(key).cloned();
        let cur = current(&f.key);
        let shown = cur.clone().flatten().unwrap_or_default();
        let mixed = matches!(cur, Some(None));
        let hint = if mixed { MIXED.to_string() } else { f.placeholder.clone() };
        match f.kind {
            FieldKind::Address => {
                ui.vertical(|ui| {
                    for k in &f.keys {
                        let label = match k.as_str() {
                            "addr:street" => tr("Street"),
                            "addr:housenumber" => tr("Number"),
                            "addr:unit" => tr("Unit"),
                            "addr:place" => tr("Place"),
                            "addr:postcode" => tr("Postcode"),
                            "addr:city" => tr("City"),
                            other => other,
                        };
                        let now = current(k);
                        let shown = now.clone().flatten().unwrap_or_default();
                        let hint = if matches!(now, Some(None)) { MIXED } else { label };
                        if let Some(v) = tag_field(&mut self.fields, ui, k, &shown, hint, 1) {
                            set(out, k, Some(&v));
                        }
                    }
                });
            }
            // Bridge / Tunnel / …: one of the keys yes, the others gone.
            FieldKind::Structure => {
                let on = |k: &str| current(k).flatten().is_some_and(|v| v != "no");
                let any_mixed = f.keys.iter().any(|k| matches!(current(k), Some(None)));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                    let none = !any_mixed && !f.keys.iter().any(|k| on(k));
                    if ui.selectable_label(none, "—").clicked() && !none {
                        let m: Map<String, Value> = f.keys.iter().filter(|k| current(k).is_some()).map(|k| (k.clone(), Value::Null)).collect();
                        out.extend(set_tags(m));
                    }
                    for k in &f.keys {
                        let sel = on(k);
                        if ui.selectable_label(sel, f.option_label(k)).clicked() {
                            let mut m = Map::new();
                            for other in f.keys.iter().filter(|o| *o != k && current(o).is_some()) {
                                m.insert(other.clone(), Value::Null);
                            }
                            // Clicking the one on takes it away.
                            m.insert(k.clone(), if sel { Value::Null } else { json!("yes") });
                            out.extend(set_tags(m));
                        }
                    }
                });
            }
            FieldKind::Check => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                    for (label, val) in [(tr("Yes"), Some("yes")), (tr("No"), Some("no")), ("—", None)] {
                        let on = match val {
                            Some(v) => shown == v,
                            None => shown.is_empty() && !mixed,
                        };
                        if ui.selectable_label(on, label).clicked() && !on {
                            set(out, &f.key, val);
                        }
                    }
                });
            }
            FieldKind::Radio if !f.options.is_empty() && f.options.len() <= 4 => {
                let facing = facing_field(f, editor);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                    for o in &f.options {
                        let on = &shown == o;
                        if ui.selectable_label(on, f.option_label(o)).clicked() {
                            set(out, &f.key, if on { None } else { Some(o) });
                        }
                    }
                    // Along the way or not, or degrees (a sign beside the
                    // road): where it faces now, a compass and the map.
                    if facing {
                        let way = match editor.selection() {
                            [Prim::Node(n)] => mapache_core::facing::way_bearing(ds, *n),
                            _ => None,
                        };
                        let now = mapache_core::facing::parse(&shown, way).first().map(|f| f.from);
                        if let Some(v) = self.direction_tools(ui, editor, &f.key, now) {
                            set(out, &f.key, Some(&v));
                        }
                    }
                });
            }
            // Who may go: everyone, then each mode, one value each. A mode
            // without one shows in grey what everyone's says (only shown:
            // nothing is tagged for it).
            FieldKind::Access => {
                let everyone = current("access").flatten();
                egui::Grid::new(("access", &f.key)).num_columns(2).spacing([crate::theme::space::M, crate::theme::space::XS]).show(ui, |ui| {
                    for k in &f.keys {
                        ui.label(f.key_labels.get(k).map_or(k.as_str(), String::as_str)).on_hover_text(k);
                        let now = current(k);
                        let shown = now.clone().flatten().unwrap_or_default();
                        let text = if matches!(now, Some(None)) {
                            RichText::new(MIXED).weak()
                        } else if !shown.is_empty() {
                            RichText::new(f.option_label(&shown))
                        } else {
                            match everyone.as_deref().filter(|_| k != "access") {
                                Some(v) => RichText::new(f.option_label(v)).weak(),
                                None => RichText::new(&f.placeholder).weak(),
                            }
                        };
                        egui::ComboBox::from_id_salt(("access", k)).selected_text(text).width(ui.available_width().max(160.0)).truncate().height(320.0).show_ui(ui, |ui| {
                            if ui.selectable_label(shown.is_empty(), "—").clicked() {
                                set(out, k, None);
                            }
                            for o in &f.options {
                                let r = ui.selectable_label(shown == *o, f.option_label(o));
                                let r = match f.option_descriptions.get(o) {
                                    Some(d) => r.on_hover_text(d),
                                    None => r,
                                };
                                if r.clicked() {
                                    set(out, k, Some(o));
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
            }
            FieldKind::Combo | FieldKind::Radio if !f.options.is_empty() => {
                let text = if shown.is_empty() { hint } else { f.option_label(&shown).to_string() };
                egui::ComboBox::from_id_salt(("field", &f.key)).selected_text(text).width(ui.available_width()).truncate().height(320.0).show_ui(ui, |ui| {
                    if ui.selectable_label(shown.is_empty(), "—").clicked() {
                        set(out, &f.key, None);
                    }
                    for o in &f.options {
                        if ui.selectable_label(&shown == o, f.option_label(o)).clicked() {
                            set(out, &f.key, Some(o));
                        }
                    }
                });
            }
            FieldKind::MultiCombo => {
                let values: Vec<String> = shown.split(';').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
                // Without options of its own: what the data and OSM use
                // (each value of a list on its own), and one's own typed.
                let used: Vec<String> = if f.options.is_empty() {
                    let mut v: Vec<String> = Vec::new();
                    for s in self.suggestions(ui.ctx(), editor, ds, Some(&f.key), "") {
                        for part in s.text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
                            if !values.iter().any(|x| x == part) && !v.iter().any(|x| x == part) {
                                v.push(part.to_string());
                            }
                        }
                    }
                    v
                } else {
                    Vec::new()
                };
                // One chip per line, then "+ Add": the row grows with its
                // values and never spills over the next field.
                ui.vertical(|ui| {
                    let mut new = values.clone();
                    for v in &values {
                        if ui.button(format!("{} ×", f.option_label(v))).on_hover_text(tr("Remove")).clicked() {
                            new.retain(|x| x != v);
                        }
                    }
                    ui.menu_button(crate::icons::with("plus", tr("Add")), |ui| {
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for o in f.options.iter().filter(|o| !values.contains(o)).chain(&used) {
                                if ui.button(f.option_label(o)).clicked() {
                                    new.push(o.clone());
                                    ui.close();
                                }
                            }
                        });
                        if f.options.is_empty() {
                            let buf = self.fields.entry(format!("semi:{}", f.key)).or_default();
                            let r = ui.add(egui::TextEdit::singleline(buf).hint_text(tr("Other…")).desired_width(160.0));
                            let typed = buf.trim().to_string();
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !typed.is_empty() && !typed.contains(';') {
                                new.push(typed);
                                buf.clear();
                                ui.close();
                            }
                        }
                    });
                    if new != values {
                        let joined = new.join(";");
                        set(out, &f.key, Some(&joined));
                    }
                });
            }
            // Several yes/no keys: the ones on as chips (× takes one off),
            // the others to add; under a prefix, any other typed too.
            FieldKind::Checks => {
                let entries = f.check_keys(tags.keys().map(String::as_str));
                let label = |opt: &str| f.option_label(opt).to_string();
                ui.vertical(|ui| {
                    let mut off = Vec::new();
                    for (k, opt) in &entries {
                        let (text, tip) = match current(k) {
                            Some(Some(v)) if v != "no" => (if v == "yes" { label(opt) } else { format!("{} ({v})", label(opt)) }, format!("{k}={v}")),
                            Some(None) => (format!("{} ({MIXED})", label(opt)), k.clone()),
                            _ => {
                                off.push((k, opt));
                                continue;
                            }
                        };
                        if ui.button(format!("{text} ×")).on_hover_text(format!("{tip}\n{}", tr("Remove"))).clicked() {
                            set(out, k, None);
                        }
                    }
                    ui.menu_button(crate::icons::with("plus", tr("Add")), |ui| {
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (k, opt) in &off {
                                if ui.button(label(opt)).on_hover_text(format!("{k}=yes")).clicked() {
                                    set(out, k, Some("yes"));
                                    ui.close();
                                }
                            }
                        });
                        // Under a prefix: one of one's own (currency:EUR).
                        if f.keys.is_empty() && !f.key.is_empty() {
                            let buf = self.fields.entry(format!("checks:{}", f.key)).or_default();
                            let r = ui.add(egui::TextEdit::singleline(buf).hint_text(tr("Other…")).desired_width(160.0));
                            let typed = buf.trim().to_string();
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !typed.is_empty() && !typed.contains(|c: char| c.is_whitespace() || c == '=') {
                                set(out, &format!("{}{typed}", f.key), Some("yes"));
                                buf.clear();
                                ui.close();
                            }
                        }
                    });
                });
            }
            // A name, then the same name in other languages (name:fr…):
            // those it has, and those being added (written once typed).
            FieldKind::Localized => {
                ui.vertical(|ui| {
                    if let Some(v) = tag_field(&mut self.fields, ui, &f.key, &shown, hint, 1) {
                        set(out, &f.key, Some(&v));
                    }
                    let have = mapache_presets::languages::translations(&f.key, tags.keys().map(String::as_str));
                    let pending_id = format!("lang+:{}", f.key);
                    let mut pending: Vec<String> = self.fields.get(&pending_id).map(|p| p.split(',').filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default();
                    pending.retain(|l| !have.iter().any(|(h, _)| h == l));
                    let rows: Vec<(String, String)> = have.into_iter().chain(pending.iter().map(|l| (l.clone(), format!("{}:{l}", f.key)))).collect();
                    let code_w = ui.painter().layout_no_wrap("zh-Hans".into(), egui::TextStyle::Monospace.resolve(ui.style()), Color32::WHITE).size().x;
                    for (lang, key) in &rows {
                        let now = current(key);
                        let value = now.clone().flatten().unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                            let name = mapache_presets::languages::language_name(lang).unwrap_or(lang);
                            ui.add_sized([code_w, crate::theme::ROW], egui::Label::new(RichText::new(lang.as_str()).monospace().weak())).on_hover_text(name);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::theme::icon_button(ui, "x").on_hover_text(tr("Remove")).clicked() {
                                    if now.is_some() {
                                        set(out, key, None);
                                    }
                                    pending.retain(|l| l != lang);
                                }
                                let hint = if matches!(now, Some(None)) { MIXED.to_string() } else { name.to_string() };
                                if let Some(v) = tag_field(&mut self.fields, ui, key, &value, hint, 1).filter(|v| !(v.trim().is_empty() && now.is_none())) {
                                    set(out, key, Some(&v));
                                }
                            });
                        });
                    }
                    ui.menu_button(crate::icons::with("plus", tr("Language")), |ui| {
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (code, name) in mapache_presets::languages::LANGUAGES.iter().filter(|(c, _)| !rows.iter().any(|(l, _)| l == c)) {
                                if ui.button(format!("{name}  ·  {code}")).clicked() {
                                    pending.push(code.to_string());
                                    ui.close();
                                }
                            }
                        });
                        let buf = self.fields.entry(format!("lang?:{}", f.key)).or_default();
                        let r = ui.add(egui::TextEdit::singleline(buf).hint_text(tr("Other code (sr-Latn…)")).desired_width(160.0));
                        let code = buf.trim().to_string();
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && mapache_presets::languages::is_language_code(&code) {
                            if !rows.iter().any(|(l, _)| *l == code) {
                                pending.push(code);
                            }
                            buf.clear();
                            ui.close();
                        }
                    });
                    self.fields.insert(pending_id, pending.join(","));
                });
            }
            // A Wikidata item: shown by its label, found by a search (the
            // object's name by default) or typed as an id. Its Wikipedia
            // article is offered on its own, not written with it.
            // (Not on a map of other places than the Earth's, ADR 0027:
            // there it is a plain text field.)
            FieldKind::Wikidata if self.hints.on && !f.key.is_empty() && editor.on_earth() => {
                use mapache_io::wikidata::is_item_id;
                let wp_key = f.keys.iter().find(|k| k.ends_with("wikipedia")).cloned();
                // What it is the item of: `brand` for brand:wikidata, else the name.
                let named = f.key.strip_suffix(":wikidata").and_then(|k| current(k).flatten()).or_else(|| current("name").flatten()).unwrap_or_default();
                ui.vertical(|ui| {
                    if mixed {
                        ui.label(crate::theme::hint(MIXED));
                    } else if !shown.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                            let item = is_item_id(&shown).then(|| self.wikidata.item(ui.ctx(), &shown)).flatten();
                            let label = match &item {
                                Some(Ok(it)) if !it.label.is_empty() => it.label.clone(),
                                _ => shown.clone(),
                            };
                            ui.label(RichText::new(label).strong());
                            if is_item_id(&shown) {
                                ui.hyperlink_to(RichText::new(format!("{shown} ↗")).size(crate::theme::size::SMALL), format!("https://www.wikidata.org/wiki/{shown}"));
                            }
                            if crate::theme::icon_button(ui, "x").on_hover_text(tr("Remove")).clicked() {
                                set(out, &f.key, None);
                            }
                            ui.end_row();
                            match &item {
                                _ if !is_item_id(&shown) => {
                                    ui.label(crate::theme::hint(tr("Not a Wikidata item id (Q and a number)")));
                                }
                                None => {
                                    ui.label(crate::theme::hint(tr("Looking it up…")));
                                }
                                Some(Err(e)) => {
                                    ui.label(crate::theme::hint(e.as_str()));
                                }
                                Some(Ok(it)) => {
                                    if !it.description.is_empty() {
                                        ui.label(crate::theme::hint(it.description.as_str()));
                                    }
                                    if let (Some(wp), Some(v)) = (&wp_key, it.wikipedia_tag())
                                        && current(wp).is_none()
                                    {
                                        ui.end_row();
                                        if ui.small_button(crate::icons::with("plus", &trf("Also {key}={value}", &[("key", wp), ("value", &v)]))).on_hover_text(tr("Its Wikipedia article")).clicked() {
                                            set(out, wp, Some(&v));
                                        }
                                    }
                                }
                            }
                        });
                    }
                    // Find one: typed text (or the object's name), or an id.
                    let buf_id = format!("wd?:{}", f.key);
                    let buf = self.fields.entry(buf_id.clone()).or_default();
                    let hint = if named.is_empty() { tr("Search Wikidata, or type its id").to_string() } else { trf("Search Wikidata ({name})", &[("name", &named)]) };
                    let r = ui.add(egui::TextEdit::singleline(buf).hint_text(hint).desired_width(f32::INFINITY));
                    let typed = buf.trim().to_string();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let q = if typed.is_empty() { named.clone() } else { typed.clone() };
                        if is_item_id(&q) {
                            set(out, &f.key, Some(&q));
                            self.fields.insert(buf_id.clone(), String::new());
                        } else if !q.is_empty() {
                            self.wikidata.find(ui.ctx(), &q);
                            self.fields.insert("wd@".into(), f.key.clone());
                        }
                    }
                    if self.fields.get("wd@") == Some(&f.key)
                        && let Some((_, answer)) = self.wikidata.found()
                    {
                        match answer {
                            None => {
                                ui.label(crate::theme::hint(tr("Searching…")));
                            }
                            Some(Err(e)) => {
                                ui.label(crate::theme::hint(e));
                            }
                            Some(Ok(items)) if items.is_empty() => {
                                ui.label(crate::theme::hint(tr("Nothing found")));
                            }
                            Some(Ok(items)) => {
                                for it in &items {
                                    let text = if it.description.is_empty() { it.label.clone() } else { format!("{} — {}", it.label, it.description) };
                                    let pick = ui.add(egui::Button::new(RichText::new(text)).frame(false).wrap()).on_hover_text(it.id.as_str());
                                    if pick.clicked() {
                                        set(out, &f.key, Some(&it.id));
                                        self.wikidata.clear_search();
                                        self.fields.remove("wd@");
                                        self.fields.insert(buf_id.clone(), String::new());
                                    }
                                }
                            }
                        }
                    }
                });
            }
            // A date, with today's a click away (check_date: seen today).
            FieldKind::Date => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                    // The user's day, in their time zone.
                    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(shown != today, egui::Button::new(tr("Today"))).on_hover_text(today.as_str()).clicked() {
                            self.fields.insert(f.key.clone(), today.clone());
                            set(out, &f.key, Some(&today));
                        }
                        let buf = self.fields.entry(f.key.clone()).or_insert_with(|| shown.clone());
                        let r = ui.add(egui::TextEdit::singleline(buf).hint_text(if hint.is_empty() { "YYYY-MM-DD".to_string() } else { hint.clone() }).desired_width(f32::INFINITY));
                        if left_changed(ui, &r, buf, &shown) {
                            set(out, &f.key, Some(buf));
                        }
                    });
                });
            }
            // A colour, with a swatch of each one it names (red;white).
            FieldKind::Colour => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                    let side = crate::theme::ROW - 6.0;
                    for part in shown.split(';') {
                        if let Some([r, g, b]) = mapache_mod_buildings::model::colour(part) {
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(r, g, b));
                            ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Inside);
                            resp.on_hover_text(part.trim());
                        }
                    }
                    if let Some(v) = tag_field(&mut self.fields, ui, &f.key, &shown, hint, 1) {
                        set(out, &f.key, Some(&v));
                    }
                });
            }
            // An id in an outside service: a link to see it there, a word
            // when it doesn't look like one, and the id of a pasted address.
            FieldKind::Identifier => {
                if let Some(v) = tag_field(&mut self.fields, ui, &f.key, &shown, hint, 1) {
                    set(out, &f.key, Some(&v));
                }
                if !shown.is_empty() && !mixed {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                        let pasted = f.id_in_url(&shown);
                        let valid = pasted.is_some() || f.valid(&shown);
                        if let Some(id) = pasted {
                            if ui.small_button(trf("Keep only the id: {id}", &[("id", &id)])).on_hover_text(tr("The address names it; the tag takes the id alone")).clicked() {
                                self.fields.insert(f.key.clone(), id.clone());
                                set(out, &f.key, Some(&id));
                            }
                        } else if !valid {
                            ui.label(RichText::new(icons::with("triangle-alert", tr("Doesn't look like a valid one"))).color(crate::theme::warning(ui)).size(crate::theme::size::SMALL));
                        }
                        if let Some(url) = f.link(&shown).filter(|_| valid) {
                            ui.hyperlink_to(RichText::new(tr("Open ↗")).size(crate::theme::size::SMALL), url);
                        }
                    });
                }
            }
            FieldKind::Textarea => {
                if let Some(v) = tag_field(&mut self.fields, ui, &f.key, &shown, hint, 3) {
                    set(out, &f.key, Some(&v));
                }
            }
            // A direction in degrees: typed, set on a compass, or pointed at
            // a place on the map.
            FieldKind::Number if facing_field(f, editor) => {
                // The compass and the button first, from the right, the
                // field in what is left: never wider than the panel (it
                // would widen it, frame after frame).
                // (A band one row high: centred in the panel's whole height
                // otherwise.)
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), crate::theme::ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let typed = self.fields.get(&f.key).cloned().unwrap_or_else(|| shown.clone());
                    let now = mapache_core::facing::parse(&typed, None).first().map(|f| f.from);
                    if let Some(v) = self.direction_tools(ui, editor, &f.key, now) {
                        set(out, &f.key, Some(&v));
                    }
                    let buf = self.fields.entry(f.key.clone()).or_insert_with(|| shown.clone());
                    let r = ui.add(egui::TextEdit::singleline(buf).hint_text(hint).desired_width(ui.available_width()));
                    let typed = buf.clone();
                    if r.lost_focus() && typed != shown {
                        set(out, &f.key, Some(&typed));
                    }
                });
            }
            // Text, Number, Url, Tel, Email, and combos without options
            // (those with what the data and OSM use, as the tag table).
            _ => {
                let buf = self.fields.entry(f.key.clone()).or_insert_with(|| shown.clone());
                let r = ui.add(egui::TextEdit::singleline(buf).hint_text(hint).desired_width(f32::INFINITY));
                let typed = buf.clone();
                let combo = matches!(f.kind, FieldKind::Combo | FieldKind::Radio) && !f.key.is_empty();
                let sid = format!("f:{}", f.key);
                if combo && (r.gained_focus() || (r.has_focus() && r.changed())) {
                    self.suggest = Some((sid.clone(), r.rect, r.id));
                    self.suggest_sel = None;
                }
                if let Some(sg) = self.suggest.as_mut().filter(|sg| sg.2 == r.id) {
                    sg.1 = r.rect;
                }
                if combo && self.suggest.as_ref().is_some_and(|(s, ..)| *s == sid) {
                    let items = self.suggestions(ui.ctx(), editor, ds, Some(&f.key), &typed);
                    if let Some(v) = self.suggestion_popup(ui, &sid, &items) {
                        self.fields.insert(f.key.clone(), v.clone());
                        if v != shown {
                            set(out, &f.key, Some(&v));
                        }
                        return;
                    }
                }
                if r.lost_focus() && typed != shown && !(combo && Self::over_suggestions(ui.ctx(), &sid)) {
                    set(out, &f.key, Some(&typed));
                }
            }
        }
    }

    /// A direction's compass (where it faces now: `now`) and the button to
    /// point it at the map. The degrees the compass was set to, if it was.
    fn direction_tools(&mut self, ui: &mut egui::Ui, editor: &Editor, key: &str, now: Option<f64>) -> Option<String> {
        let side = crate::theme::ROW;
        let aim = |ui: &mut egui::Ui, me: &mut Self| {
            let on = me.aiming.as_ref().is_some_and(|a| a.0 == key);
            let b = egui::Button::selectable(on, RichText::new(icons::icon("crosshair")).size(crate::theme::size::ICON)).min_size(egui::vec2(side, side));
            if ui.add(b).on_hover_text(tr("Point it on the map (click where it faces)")).clicked() {
                me.aiming = if on { None } else { Some((key.to_string(), editor.selection().to_vec())) };
            }
        };
        // Laid right to left (beside a field): the button outermost.
        let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
        if rtl {
            aim(ui, self);
        }
        let set = compass(ui, key, now).map(|d| d.to_string());
        if let Some(v) = &set {
            self.fields.insert(key.to_string(), v.clone());
        }
        if !rtl {
            aim(ui, self);
        }
        set
    }

    /// Leave a module's map editing mode; false if it wasn't on.
    pub fn stop_map_mode(&mut self) -> bool {
        self.click = None;
        let aimed = self.aiming.take().is_some();
        self.map_mode_for.take().is_some() || aimed
    }

    /// Is a module's map editing mode on?
    pub fn map_mode_on(&self) -> bool {
        self.map_mode_for.is_some() || self.aiming.is_some()
    }

    /// What the shown inspectors draw on the map, and the button the
    /// pointer is on.
    pub fn marks(&self) -> Vec<mapache_editor::module::Mark> {
        match &self.inspectors {
            Some((_, list)) if self.inspecting => list.iter().flat_map(|i| i.marks.iter().cloned()).chain(self.button_marks.iter().cloned()).collect(),
            _ => Vec::new(),
        }
    }

    /// Focus mode (only some objects on the map, to work with them):
    /// how many, and buttons to select them all or show everything again.
    /// Above the panel's scrolling part, so it stays in sight.
    pub fn isolated(&self, ui: &mut egui::Ui, editor: &Editor) -> Vec<ActionCall> {
        let mut out = Vec::new();
        let only = &editor.view.filters.only;
        if only.is_empty() {
            return out;
        }
        // As wide as the cards under it, which leave room for a scroll bar
        // when there is one.
        if self.scrolls {
            ui.set_max_width(ui.available_width() - ui.spacing().scroll.allocated_width());
        }
        crate::theme::header_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::icon("focus")).size(crate::theme::size::ICON));
                ui.label(crate::theme::strong(tr("Focus mode"), crate::theme::size::SECTION));
            });
            ui.label(crate::theme::hint(trn("{n} object in focus", "{n} objects in focus", only.len())));
            // One: which.
            if let [id] = only.as_slice() {
                let name = editor.layer().and_then(|l| l.ds.find(*id).map(|p| l.ds.label(p))).unwrap_or_else(|| id.to_string());
                ui.label(crate::theme::hint(name));
            }
            ui.add_space(crate::theme::space::XS);
            ui.columns(2, |c| {
                let w = c[0].available_width();
                if c[0].add_sized([w, crate::theme::ROW], egui::Button::new(icons::with("scan", tr("Select all")))).clicked() {
                    let ids: Vec<String> = only.iter().map(|i| i.to_string()).filter(|i| editor.resolve(i).is_ok()).collect();
                    out.push(ActionCall::new("selection.set", json!({ "ids": ids })));
                }
                if c[1].add_sized([w, crate::theme::ROW], egui::Button::new(icons::with("eye", tr("Focus mode off")))).clicked() {
                    out.push(ActionCall::new("filter.only", json!({})));
                }
            });
        });
        ui.add_space(crate::theme::space::S);
        out
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, editor: &Editor) -> Vec<ActionCall> {
        let mut out = Vec::new();
        self.inspecting = false;
        self.preview_call = None;
        self.button_marks.clear();
        self.hover.clear();
        self.click = None;
        let Some(l) = editor.layer() else {
            crate::theme::panel_title(ui, tr("No data open"), |_| {});
            crate::theme::block_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (cmd, alt) = if cfg!(target_os = "macos") { ("⌘", "⌥") } else { ("Ctrl", "Alt") };
                gesture_rows(ui, "start_hints", &[
                    (&[Gesture::Key(cmd), Gesture::Plus, Gesture::Key("K")], "Command Palette"),
                    (&[Gesture::Key(cmd), Gesture::Plus, Gesture::Key("K"), Gesture::Plus, Gesture::Typed("place")], "Search a location"),
                    (&[Gesture::Key(cmd), Gesture::Plus, Gesture::Key("N")], "New layer to draw on"),
                    (&[Gesture::Key(cmd), Gesture::Plus, Gesture::Key("O")], "Open a file"),
                    (&[Gesture::Key("D")], "Download an area"),
                    (&[Gesture::Key(alt), Gesture::Plus, Gesture::Key("D")], "Download what you see"),
                ]);
            });
            return out;
        };
        let ds = &l.ds;
        let sel = &l.selection;
        // Pointing a direction field at the map: a click there sets it
        // (once), for the selection it was asked for.
        if self.aiming.as_ref().is_some_and(|a| a.1 != *sel) {
            self.aiming = None;
        }
        if let Some((key, _)) = &self.aiming {
            let hint = trf("Click where it faces · {shift} snaps to 45° · Esc cancels", &[("shift", &icons::shortcut("Shift"))]);
            self.click = Some(("tool.aim_direction".into(), hint, true, json!({ "key": key })));
            self.click_once = true;
        }
        if sel.is_empty() {
            self.shown = None;
            // In focus mode the focus block above says it all.
            if !editor.view.filters.only.is_empty() {
                return out;
            }
            // How to start, in boxes: each gesture drawn (keys as keys, the
            // mouse button pressed), what it does beside it. The map and
            // selecting first, then adding to the map.
            crate::theme::block_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                gesture_hints(ui, self.drag_pans, self.pad_pans);
            });
            ui.add_space(crate::theme::space::M);
            crate::theme::block_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                adding_hints(ui);
            });
            return out;
        }

        // Worked out again only when the data or the selection changes
        // (a big selection costs every frame otherwise).
        let key = SelKey::of(ds.generation(), sel);
        if self.shown.as_ref().is_none_or(|s| s.key != key) {
            let tags = common_tags(ds, sel);
            self.text = tags_text(&tags);
            self.fields.clear();
            self.rows.clear();
            self.shown = Some(Shown { key, tags, measured: measure_line(ds, sel) });
        }
        let (tags, measured) = self.shown.as_ref().map(|s| (s.tags.clone(), s.measured.clone())).unwrap_or_default();

        // ---- header: preset or kind
        let preset: Option<PresetRef> = {
            let first = editor.presets.match_prim(ds, sel[0]);
            // Checking a few hundred is enough to tell a uniform selection.
            first.filter(|&r| sel.iter().take(300).all(|&p| editor.presets.match_prim(ds, p) == Some(r)))
        };
        let geom = geometry_of(ds, sel[0]);
        // The types it can take (a closed way: areas too).
        let geoms = geometries_for(ds, sel[0]);
        let title = match preset {
            Some(r) => editor.presets.get(r).name.clone(),
            None if sel.len() > 1 && sel.iter().take(300).all(|&p| editor.presets.match_prim(ds, p).is_none()) => tr("Untyped").to_string(),
            None if sel.len() > 1 => tr("Mixed types").to_string(),
            None if geoms.len() > 1 => tr("Untyped (area or line)").to_string(),
            None => trf("Untyped ({geometry})", &[("geometry", &tr(geom.label()))]),
        };
        // ---- header card: what it is, and (one object) id, version,
        // state, last editor, history
        let mut toggle_search = false;
        let mut history = false;
        let mut isolate = false;
        let mut search_button = egui::Rect::NOTHING;
        // Focus on the selection: only it on the map, to work with it
        // (unless it has the focus already: the block above offers all
        // again).
        let solo = sel.len() == editor.view.filters.only.len() && {
            let mut a: Vec<_> = sel.iter().map(|&p| ds.osm_id(p)).collect();
            let mut b = editor.view.filters.only.clone();
            a.sort();
            b.sort();
            a == b
        };
        if !solo {
            let text = trn("Focus on this object", "Focus on these objects", sel.len());
            if ui.add_sized([ui.available_width(), crate::theme::ROW], egui::Button::new(icons::with("focus", &text))).clicked() {
                isolate = true;
            }
            ui.add_space(crate::theme::space::S);
        }
        crate::theme::header_card(ui, |ui| {
            crate::theme::panel_title(ui, title, |ui| {
                let r = ui.button(if self.search.is_some() { tr("Cancel") } else { tr("Change type…") });
                search_button = r.rect;
                toggle_search = r.clicked();
            });
            // What it measures on the ground (a point: where it is).
            let measured = measured.clone();
            if sel.len() > 1 {
                // How many, right under what they are, whatever they are.
                ui.label(crate::theme::hint(trn("{n} object selected", "{n} objects selected", sel.len())));
                if let Some(line) = measured {
                    ui.label(crate::theme::hint(line));
                }
                return;
            }
            let p = sel[0];
            let m = ds.meta(p);
            let state = if m.is_new() {
                tr("new")
            } else if m.is_modified() {
                tr("modified")
            } else {
                tr("unchanged")
            };
            let w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(w, crate::theme::ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if m.id > 0 && ui.small_button(icons::with("history", tr("History"))).on_hover_text(tr("Every version of this object on the server")).clicked() {
                    history = true;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} · v{} · {}", ds.osm_id(p), m.version, state)).weak());
                });
            });
            if let Some(line) = measured {
                ui.label(crate::theme::hint(line));
            }
            if m.user != mapache_core::Sym::EMPTY {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                    ui.label(crate::theme::hint(tr("Last edited by")));
                    let web = editor.data_server().web;
                    crate::theme::user_link(ui, &web, ds.str(m.user));
                });
            }
        });
        self.wants_history |= history;
        if isolate {
            self.wants_isolate = true;
        }
        let mut search_opened = false;
        if toggle_search {
            self.search = if self.search.is_some() { None } else { Some(String::new()) };
            search_opened = self.search.is_some();
            // One list open at a time: the tag suggestions go.
            self.suggest = None;
        }
        let search_top = ui.cursor().top();
        if let Some(q) = &mut self.search {
            let r = ui.add(egui::TextEdit::singleline(q).hint_text(tr("Search presets: building, bus stop, street…")).desired_width(f32::INFINITY));
            // Focused when opened (and while typing in it): a click
            // elsewhere is free to take the focus, and closes it (below).
            if search_opened {
                r.request_focus();
            }
            // Nothing typed: favorites, the presets usual on this vertex's
            // ways (a power line's towers), then recently used (those that
            // fit this geometry). Typed: the matches, the usual ones first,
            // then favorites.
            let fits = |r: &mapache_presets::PresetRef| editor.presets.get(*r).geometry.iter().any(|g| geoms.contains(g));
            let by_id = |ids: &[String]| -> Vec<mapache_presets::PresetRef> { ids.iter().filter_map(|id| editor.presets.find(id)).filter(|r| fits(r)).collect() };
            let (usual, usual_on) = match sel[..] {
                [Prim::Node(n)] if geoms.contains(&mapache_presets::Geometry::Vertex) => editor.presets.expected_vertices(ds, n),
                _ => Default::default(),
            };
            let usual_title = match usual_on[..] {
                [on] => trf("Usual on {name}", &[("name", &editor.presets.get(on).name)]),
                _ => tr("Usual on these ways").to_string(),
            };
            let mut groups: Vec<(Option<&str>, Vec<mapache_presets::PresetRef>)> = Vec::new();
            if q.trim().is_empty() {
                let favs = by_id(&self.favorites);
                let recent = by_id(&self.recent);
                // Those used lately first (as lately), the rest as listed.
                let mut here: Vec<_> = usual.iter().copied().filter(|r| !favs.contains(r)).collect();
                here.sort_by_key(|r| recent.iter().position(|x| x == r).unwrap_or(usize::MAX));
                let recent: Vec<_> = recent.into_iter().filter(|r| !favs.contains(r) && !here.contains(r)).collect();
                groups.push((Some(tr("Favorites")), favs));
                groups.push((Some(&usual_title), here));
                groups.push((Some(tr("Recent")), recent));
            } else {
                let mut hits: Vec<_> = editor.presets.search(q, None).into_iter().filter(|r| fits(r)).collect();
                let is_fav = |r: &mapache_presets::PresetRef| self.favorites.contains(&editor.presets.get(*r).id);
                hits.sort_by_key(|r| (usual.iter().position(|x| x == r).unwrap_or(usize::MAX), !is_fav(r)));
                hits.truncate(30);
                groups.push((None, hits));
            }
            // Typed: what matches but only as another geometry (Building
            // for a point), apart and greyed, not to pick: why it isn't
            // above.
            let others: Vec<PresetRef> = if q.trim().is_empty() { Vec::new() } else { editor.presets.search(q, None).into_iter().filter(|r| !fits(r)).take(5).collect() };
            let first = groups.iter().flat_map(|(_, v)| v.first()).next().copied();
            let mut chosen = None;
            let mut star = None;
            // No scroll of its own: the panel scrolls.
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = crate::theme::space::XS;
                for (title, list) in &groups {
                    if list.is_empty() {
                        continue;
                    }
                    if let Some(t) = title {
                        ui.label(crate::theme::hint(*t));
                    }
                    for h in list {
                        let p = editor.presets.get(*h);
                        let pack = editor.presets.pack_of(*h).short_name();
                        let fav = self.favorites.contains(&p.id);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                            let icon = RichText::new(crate::icons::icon("star")).size(crate::theme::size::ROW_ICON);
                            let icon = if fav { icon.color(crate::theme::warning(ui)) } else { icon.weak() };
                            if ui.add(egui::Button::new(icon).frame(false)).on_hover_text(if fav { tr("Remove from favorites") } else { tr("Add to favorites") }).clicked() {
                                star = Some(p.id.clone());
                            }
                            if crate::theme::list_row(ui, false, &format!("{}  ·  {pack}", p.name), false).clicked() {
                                chosen = Some(p.id.clone());
                            }
                        });
                    }
                }
                if groups.iter().all(|(_, v)| v.is_empty()) {
                    ui.label(crate::theme::hint(if q.trim().is_empty() { tr("Type to search. Star presets to keep them here.") } else { tr("No preset matches") }));
                }
                if !others.is_empty() {
                    ui.add_space(crate::theme::space::S);
                    ui.label(crate::theme::hint(tr("Only for other geometries:")));
                    let mine = geoms.iter().map(|g| tr(g.label()).to_string()).collect::<Vec<_>>().join(", ");
                    for r in &others {
                        let p = editor.presets.get(*r);
                        let theirs = p.geometry.iter().map(|g| tr(g.label()).to_string()).collect::<Vec<_>>().join(", ");
                        ui.label(RichText::new(format!("{}  ·  {theirs}", p.name)).weak()).on_hover_text(trf("Only as {theirs}, not for this {mine}", &[("theirs", &theirs), ("mine", &mine)]));
                    }
                }
            });
            if let (Some(first), true) = (first, ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                chosen = Some(editor.presets.get(first).id.clone());
            }
            if let Some(id) = star {
                self.toggle_favorite(&id);
            }
            if let Some(id) = chosen {
                out.push(ActionCall::new("preset.apply", json!({ "preset": id })));
                self.search = None;
            }
            // A click outside it (the field and its list) or Escape: closed.
            let area = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), search_top..=ui.cursor().top());
            let outside = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.contains(p) && !search_button.contains(p)));
            if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.search = None;
            }
        }
        // ---- what modules say (a route's stops, gaps, order…)
        let key = (sel.clone(), ds.generation());
        if self.inspectors.as_ref().map(|c| &c.0) != Some(&key) {
            self.inspectors = Some((key, editor.inspectors()));
        }
        let mut replaces_members = false;
        // Packs on: the sidewalks panel says what they expect.
        let onto = editor.modules().any(|(m, on)| m.id == "ontology" && on);
        if let Some((_, list)) = &self.inspectors {
            let (mut hover, mut focus) = (Vec::new(), None);
            let mut mode_on: Option<(usize, usize)> = self.map_mode_for.as_ref().filter(|m| m.0 == *sel).map(|m| (m.1, m.2));
            // A mode that starts by itself (a new route to trace).
            if mode_on.is_none() && self.auto_mode_for.as_ref() != Some(sel) {
                mode_on = list.iter().enumerate().find_map(|(k, ins)| ins.map_modes.iter().position(|m| m.start).map(|i| (k, i)));
                if mode_on.is_some() {
                    self.auto_mode_for = Some(sel.clone());
                }
            }
            for (k, ins) in list.iter().enumerate() {
                // This inspector's mode on, if one is.
                let mut mine = mode_on.filter(|m| m.0 == k).map(|m| m.1);
                inspector(ui, k, ins, ds, &mut out, &mut hover, &mut focus, &mut mine, &mut self.preview_call, &mut self.button_marks, onto);
                match mine {
                    Some(i) => mode_on = Some((k, i)),
                    None if mode_on.is_some_and(|m| m.0 == k) => mode_on = None,
                    None => {}
                }
                replaces_members |= ins.replaces_members;
                // A street's profile: the street photos along it, to check
                // (only when a photo layer has some).
                if ins.profile.is_some() && self.photo_layers && !self.photos_near.is_empty() {
                    ui.add_space(crate::theme::space::S);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                        for (n, (i, about)) in self.photos_near.iter().enumerate() {
                            if ui.small_button(icons::with("camera", &(n + 1).to_string())).on_hover_text(about).clicked() {
                                self.open_photo = Some(*i);
                            }
                        }
                    });
                }
                if let Some(m) = mode_on.filter(|m| m.0 == k).and_then(|m| ins.map_modes.get(m.1)) {
                    self.click = Some((m.action.clone(), m.hint.clone(), m.anywhere, Value::Null));
                    self.click_once = m.once;
                }
            }
            self.map_mode_for = mode_on.map(|(k, i)| (sel.clone(), k, i));
            self.hover = hover;
            if focus.is_some() {
                self.focus = focus;
            }
            self.inspecting = !list.is_empty();
        }
        // A panel's "Add this key": into the tag table's new row, to type
        // its value there.
        if let Some(i) = out.iter().position(|c| c.action == "app.add_key") {
            let c = out.remove(i);
            if let Some(k) = c.params.get("key").and_then(Value::as_str) {
                self.new_row = (k.to_string(), String::new());
            }
        }

        // ---- preset form: main fields, then "More fields" (those with a
        // value are shown with the main ones). Each block below is a
        // collapsible section, remembered across selections.
        if let Some(r) = preset.filter(|_| crate::theme::collapsible(ui, "props.fields", tr("Fields"), None, |_| {})) {
            let has_value = |f: &&mapache_presets::Field| f.in_use(tags.keys().map(String::as_str));
            let label_w = (ui.available_width() * 0.36).clamp(88.0, 132.0).floor();
            // Fields that need a tag the object lacks (a tunnel's name on a
            // street with no tunnel) stay out; a mixed value counts as there.
            let tag = |k: &str| tags.get(k).map(|v| v.as_deref().unwrap_or("*"));
            let mut main = editor.presets.fields(r);
            main.retain(|f| f.applies(tag));
            let mut more = editor.presets.more_fields(r);
            more.retain(|f| f.applies(tag));
            let (used, unused): (Vec<_>, Vec<_>) = more.into_iter().partition(has_value);
            main.extend(used);
            if !main.is_empty() {
                for f in &main {
                    self.field_row(ui, editor, ds, f, &tags, label_w, &mut out);
                }
            }
            if !unused.is_empty() {
                let open = crate::theme::is_open("props.more_fields", false);
                let r = egui::CollapsingHeader::new(trf("More fields ({n})", &[("n", &unused.len())])).id_salt("more_fields").open(Some(open)).show(ui, |ui| {
                    for f in &unused {
                        self.field_row(ui, editor, ds, f, &tags, label_w, &mut out);
                    }
                });
                if r.header_response.clicked() {
                    crate::theme::set_open("props.more_fields", !open);
                }
            }
        }

        // ---- tags: a compact two-column table (or key=value text)
        let tags_open = crate::theme::collapsible(ui, "props.tags", tr("Tags"), Some(tags.len()), |ui| {
                let t = ui.selectable_label(self.text_mode, crate::icons::icon("file-text")).on_hover_text(tr("Edit as text (key=value)"));
                let g = ui.selectable_label(!self.text_mode, crate::icons::icon("table")).on_hover_text(tr("Table"));
                if t.clicked() {
                    self.text_mode = true;
                    self.text = tags_text(&tags);
                }
                if g.clicked() {
                    self.text_mode = false;
                }
        });
        if tags_open {
            if self.text_mode {
                self.tags_text_ui(ui, &tags, &mut out);
            } else {
                self.tags_table_ui(ui, editor, ds, &tags, &mut out);
            }
        }

        // ---- details
        if sel.len() == 1 {
            let p = sel[0];
            // ---- relations it belongs to
            let rels = ds.relations_of(p);
            let mut toggle_add = false;
            let mut parents = false;
            let on_server = ds.server.is_some() && ds.osm_id(p).id > 0;
            let member_of_open = crate::theme::collapsible(ui, "props.member_of", tr("Member of"), Some(rels.len()), |ui| {
                if ui.small_button(icons::with("plus", tr("Add to relation…"))).clicked() {
                    toggle_add = true;
                }
                if on_server && crate::theme::icon_button(ui, "cloud-download").on_hover_text(tr("Download the ways and relations that use it")).clicked() {
                    parents = true;
                }
            });
            if parents {
                out.push(ActionCall::new("osm.download_referrers", json!({ "ids": [ds.osm_id(p).to_string()] })));
            }
            if toggle_add {
                self.add_rel = if self.add_rel.is_some() { None } else { Some((String::new(), String::new())) };
            }
            for &r in rels.iter().filter(|_| member_of_open) {
                let rp = Prim::Relation(r);
                let positions: Vec<usize> = ds.relation(r).members.iter().enumerate().filter(|(_, mm)| mm.prim == p).map(|(i, _)| i).collect();
                for i in positions {
                    // ✕ at the right first; the relation and role share the
                    // rest, cut with "…".
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(egui::vec2(w, crate::theme::ROW), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::icon_button(ui, "x").on_hover_text(tr("Remove from this relation")).clicked() {
                            out.push(ActionCall::new("relation.remove_member", json!({ "relation": ds.osm_id(rp).to_string(), "index": i })));
                        }
                        let role = ds.str(ds.relation(r).members[i].role);
                        let role = if role.is_empty() { tr("no role").to_string() } else { role.to_string() };
                        let rest = ui.available_width().max(0.0);
                        ui.allocate_ui_with_layout(egui::vec2(rest, crate::theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_max_width(rest);
                            let name = relation_label(editor, ds, r);
                            ui.label(RichText::new(icons::icon(icons::relation(ds, rp))).weak());
                            let link = egui::Label::new(RichText::new(&name).color(ui.visuals().hyperlink_color)).truncate().selectable(false).sense(egui::Sense::click());
                            if ui.add(link).on_hover_text(format!("{name}\n{}", tr("Select the relation"))).clicked() {
                                out.push(crate::map::select(ds, &[rp]));
                            }
                            ui.add(egui::Label::new(RichText::new(role).weak()).truncate());
                        });
                    });
                }
            }
            if let (Some((q, role)), true) = (&mut self.add_rel, member_of_open) {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(q).hint_text(tr("Find a relation by name, ref or type")).desired_width(ui.available_width() - 90.0));
                        ui.add(egui::TextEdit::singleline(role).hint_text(tr("role")).desired_width(80.0));
                    });
                    let ql = crate::i18n::Search::new(q);
                    // Relations nearby first: those of the selection's neighbours.
                    let mut near: Vec<mapache_core::RelIdx> = Vec::new();
                    for &sp in sel.iter().take(50) {
                        let ns: Vec<_> = match sp {
                            Prim::Way(w) => ds.way(w).nodes.clone(),
                            Prim::Node(n) => vec![n],
                            _ => vec![],
                        };
                        for n in ns {
                            for w in ds.ways_of(n) {
                                near.extend(ds.relations_of(Prim::Way(w)).iter().copied());
                            }
                        }
                    }
                    near.sort_unstable();
                    near.dedup();
                    let mut list: Vec<mapache_core::RelIdx> = near;
                    if !ql.is_empty() {
                        // Every relation that matches (the nearby ones among them).
                        list = relations_found(&mut self.rel_found, editor, l, q).to_vec();
                    }
                    list.retain(|r| !sel.contains(&Prim::Relation(*r)));
                    ui.scope(|ui| {
                        if list.is_empty() {
                            ui.label(RichText::new(if ql.is_empty() { tr("Type to search all relations") } else { tr("No relation matches") }).weak());
                        }
                        for r in list.into_iter().take(60) {
                            if ui.selectable_label(false, relation_label(editor, ds, r)).clicked() {
                                let ids: Vec<String> = ds.id_strings(sel.iter().copied());
                                out.push(ActionCall::new(
                                    "relation.add_member",
                                    json!({ "relation": ds.osm_id(Prim::Relation(r)).to_string(), "ids": ids, "role": role.trim() }),
                                ));
                            }
                        }
                    });
                });
            }
            if let Prim::Relation(r) = p {
                self.members_ui(ui, editor, ds, r, !replaces_members, &mut out);
            }
        }
        out
    }
}

/// The layer's relations whose label has `q` in it, kept in `found` until
/// the text, the data or the language changes.
fn relations_found<'a>(found: &'a mut Option<RelFound>, editor: &Editor, l: &mapache_editor::Layer, q: &str) -> &'a [mapache_core::RelIdx] {
    let ds = &l.ds;
    let key = (l.uid, ds.generation(), crate::i18n::current(), q.to_string());
    if found.as_ref().is_none_or(|c| c.0 != key) {
        let ql = crate::i18n::Search::new(q);
        let list = ds.relation_indices().filter(|&r| ds.is_live(Prim::Relation(r)) && ql.finds(&relation_label(editor, ds, r))).collect();
        *found = Some((key, list));
    }
    found.as_ref().map_or(&[], |c| &c.1)
}

/// What `relations_found` found: for (layer, data, language, text).
type RelFound = ((u64, u64, &'static str, String), Vec<mapache_core::RelIdx>);

/// "Bus 42 · route" style label for a relation.
/// What kind of relation it is, for people: its preset, else its type,
/// else "Relation".
pub(crate) fn relation_kind(editor: &Editor, ds: &DataSet, p: Prim) -> String {
    editor.presets.match_prim(ds, p).map(|x| editor.presets.get(x).name.clone()).or_else(|| ds.tag(p, "type").map(str::to_string)).unwrap_or_else(|| tr("Relation").to_string())
}

fn relation_label(editor: &Editor, ds: &DataSet, r: mapache_core::RelIdx) -> String {
    let rp = Prim::Relation(r);
    let kind = relation_kind(editor, ds, rp);
    match ds.name_or_ref(rp) {
        Some(n) => format!("{n} · {kind}"),
        None => format!("{kind} {}", ds.osm_id(rp)),
    }
}

impl Props {
    /// A relation's members: role, order, remove; click selects one.
    fn members_ui(&mut self, ui: &mut egui::Ui, editor: &Editor, ds: &DataSet, r: mapache_core::RelIdx, open: bool, out: &mut Vec<ActionCall>) {
        let rp = Prim::Relation(r);
        let rid = ds.osm_id(rp).to_string();
        let members = &ds.relation(r).members;
        // Folded when a module shows the members its own way (a route's
        // stops and ways); its own id, so folding one doesn't fold the other.
        let id = if open { "props.members" } else { "props.members.raw" };
        // Members not loaded yet (a route master's: also those of its
        // routes): offered in the section's header, so it shows even when
        // the list is folded (e.g. under a route editor).
        let missing = ds.members_to_download(r).0.len();
        // Sort them (points, ways end to end, relations) when that changes
        // something.
        let can_sort = editor.selection() == [rp] && editor.check("tool.sort_members").is_ok();
        let mut sort = false;
        let mut download = false;
        let shown = crate::theme::collapsible_with(ui, id, tr("Members"), Some(members.len()), open, |ui| {
            if missing > 0 {
                let hover = crate::i18n::trn("{n} member not downloaded. Download it (ways with their nodes; a route master's routes whole)", "{n} members not downloaded. Download them (ways with their nodes; a route master's routes whole)", missing);
                // TRANSLATORS: button in the Members header: members still to download.
                if ui.small_button(icons::with("cloud-download", &crate::i18n::trn("{n} not downloaded", "{n} not downloaded", missing))).on_hover_text(hover).clicked() {
                    download = true;
                }
            }
            if can_sort && ui.small_button(icons::with("arrow-down-wide-narrow", tr("Sort"))).on_hover_text(tr("Points first, then the ways end to end, then relations")).clicked() {
                sort = true;
            }
        });
        if sort {
            out.push(ActionCall::new("tool.sort_members", json!({})));
        }
        if download {
            out.push(ActionCall::new("relation.download_members", json!({ "ids": [rid] })));
        }
        if !shown {
            return;
        }
        // How the ways follow each other (JOSM's continuity column), in
        // relations whose ways make a path or rings; in the others (a
        // route master, a stop area, a turn restriction…) order means none.
        let chained = matches!(ds.tag(rp, "type"), Some("route" | "superroute" | "waterway" | "multipolygon" | "boundary" | "multilinestring"));
        let rings = matches!(ds.tag(rp, "type"), Some("multipolygon" | "boundary"));
        let links = match (chained, rings) {
            (true, true) => crate::continuity::rings(ds, members),
            (true, false) => crate::continuity::continuity(ds, members),
            _ => Vec::new(),
        };
        let wide = crate::continuity::wide(&links);
        if chained && !rings {
            use crate::continuity::Break;
            let gaps = links.iter().filter(|l| matches!(l.brk, Break::Gap { .. })).count();
            let branches = links.iter().filter(|l| l.branch_out.is_some()).count();
            let forks = links.iter().filter(|l| matches!(l.brk, Break::Fork { .. })).count();
            let warn = |ui: &mut egui::Ui, text: String| ui.label(RichText::new(text).color(crate::theme::warning(ui)).size(crate::theme::size::SMALL));
            if gaps > 0 {
                warn(ui, crate::i18n::trn("⚠ {n} gap between ways (red cut)", "⚠ {n} gaps between ways (red cuts)", gaps));
            }
            if branches > 0 {
                warn(ui, crate::i18n::trn("⚠ {n} branch that leads nowhere (orange, on the side)", "⚠ {n} branches that lead nowhere (orange, on the side)", branches));
            }
            if forks > 0 {
                warn(ui, crate::i18n::trn("⚠ {n} way starts in the middle of another (orange dot)", "⚠ {n} ways start in the middle of others (orange dots)", forks));
            }
            if gaps + branches + forks > 0 {
                ui.label(crate::theme::hint(tr("Click a mark in the line to see it on the map and fix it")));
            }
        }
        // A route's gaps can be closed by routing (the transport module):
        // the member after each gap → its number among the route's gaps.
        let fillable: Vec<usize> = if editor.selection() == [rp] && editor.check("tool.pt_fill_gaps").is_ok() {
            let a = mapache_mod_transit::route::analyze(ds, r);
            mapache_mod_transit::edit::gaps(&a).iter().map(|g| g.after.0).collect()
        } else {
            Vec::new()
        };
        // The flash of a member just moved fades in under a second.
        const FLASH: f32 = 0.9;
        let flash = self.moved.filter(|(p, ..)| *p == rp).map(|(_, to, from, at)| (to, from, at.elapsed().as_secs_f32())).filter(|(.., t)| *t < FLASH);
        if flash.is_some() {
            ui.ctx().request_repaint();
        } else {
            self.moved = None;
        }
        let accent = ui.visuals().selection.bg_fill;
        if mapache_core::multipolygon::is_multipolygon(ds, r) {
            let rings = mapache_core::multipolygon::rings(ds, r);
            let text = if rings.unclosed.is_empty() {
                trf("{outer} outer, {inner} inner rings", &[("outer", &rings.outer.len()), ("inner", &rings.inner.len())])
            } else {
                crate::i18n::trn("⚠ {n} way doesn't close into a ring", "⚠ {n} ways don't close into rings", rings.unclosed.len())
            };
            ui.label(crate::theme::hint(text));
        }
        let n = members.len();
        // All members, in the panel's own scroll (only the rows on screen
        // are drawn, so long routes stay fast).
        crate::theme::virtual_rows(ui, crate::theme::ROW, n, |ui, i| {
                let m = members[i];
                let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), crate::theme::ROW));
                // The member under the pointer lights up on the map (a mark
                // in the continuity column, below, shows its own place).
                if ui.rect_contains_pointer(row) && ds.is_live(m.prim) {
                    ui.painter().rect_filled(row, crate::theme::ROW_RADIUS, ui.visuals().widgets.hovered.weak_bg_fill);
                    self.hover = vec![m.prim];
                }
                if let Some((to, from, t)) = flash {
                    let k = 1.0 - t / FLASH;
                    let strength = if i == to { 0.55 } else if i == from { 0.2 } else { 0.0 };
                    if strength > 0.0 {
                        ui.painter().rect_filled(row, 3.0, accent.gamma_multiply(strength * k * k));
                    }
                }
                ui.horizontal(|ui| {
                    let c = if chained { crate::continuity::cell(ui, ds, members, &links, i, wide, fillable.contains(&i)) } else { Default::default() };
                    if !c.hover.is_empty() {
                        self.hover = c.hover;
                    }
                    if c.focus.is_some() {
                        self.focus = c.focus;
                    }
                    match c.fix {
                        Some(crate::continuity::Fix::Remove(ix)) => out.push(ActionCall::new("relation.remove_members", json!({ "relation": rid, "indices": ix }))),
                        Some(crate::continuity::Fix::MoveHere(from)) => {
                            out.push(ActionCall::new("relation.move_member", json!({ "relation": rid, "from": from, "to": i })));
                            self.moved = Some((rp, i, from, std::time::Instant::now()));
                        }
                        None => {}
                    }
                    if c.fill {
                        let g = fillable.iter().position(|&m| m == i).unwrap_or(0);
                        out.push(ActionCall::new("tool.pt_fill_gaps", json!({ "gaps": [g] })));
                    }
                    let icon = icons::prim(ds, m.prim);
                    ui.label(RichText::new(icons::icon(icon)).weak());
                    // Role: edited in place, saved on Enter or leaving the field.
                    let editing = matches!(&self.role_edit, Some((p, j, _)) if *p == rp && *j == i);
                    if !editing {
                        let role = ds.str(m.role).to_string();
                        let resp = ui.add(egui::TextEdit::singleline(&mut role.clone()).desired_width(70.0).hint_text(tr("role")));
                        if resp.gained_focus() || resp.has_focus() {
                            self.role_edit = Some((rp, i, role));
                        }
                    } else if let Some((_, _, text)) = &mut self.role_edit {
                        let resp = ui.add(egui::TextEdit::singleline(text).desired_width(70.0).hint_text(tr("role")));
                        if resp.lost_focus() {
                            if text.trim() != ds.str(m.role) {
                                out.push(ActionCall::new("relation.set_role", json!({ "relation": rid, "index": i, "role": text.trim() })));
                            }
                            self.role_edit = None;
                        }
                    }
                    let label = if ds.is_live(m.prim) {
                        let name = ds.tag(m.prim, "name").map(str::to_string);
                        let kind = editor.presets.match_prim(ds, m.prim).map(|x| editor.presets.get(x).name.clone()).unwrap_or_else(|| ds.osm_id(m.prim).to_string());
                        name.map(|nm| format!("{nm} · {kind}")).unwrap_or(kind)
                    } else {
                        ds.osm_id(m.prim).to_string()
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let b = |s: &str| egui::Button::new(icons::icon(s)).frame(false);
                        if ui.add(b("x")).on_hover_text(tr("Remove member")).clicked() {
                            out.push(ActionCall::new("relation.remove_member", json!({ "relation": rid, "index": i })));
                        }
                        if ui.add_enabled(i + 1 < n, b("chevron-down")).on_hover_text(tr("Move down")).clicked() {
                            out.push(ActionCall::new("relation.move_member", json!({ "relation": rid, "from": i, "to": i + 1 })));
                            self.moved = Some((rp, i + 1, i, std::time::Instant::now()));
                        }
                        if ui.add_enabled(i > 0, b("chevron-up")).on_hover_text(tr("Move up")).clicked() {
                            out.push(ActionCall::new("relation.move_member", json!({ "relation": rid, "from": i, "to": i - 1 })));
                            self.moved = Some((rp, i - 1, i, std::time::Instant::now()));
                        }
                        // The name gets exactly the room left of the buttons,
                        // cut with "…" (whole on hover).
                        let w = ui.available_width().max(0.0);
                        let live = ds.is_live(m.prim);
                        let color = if live { ui.visuals().hyperlink_color } else { ui.visuals().weak_text_color() };
                        ui.allocate_ui_with_layout(egui::vec2(w, crate::theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_max_width(w);
                            let text = egui::Label::new(RichText::new(&label).color(color)).truncate();
                            if live {
                                if ui.add(text.selectable(false).sense(egui::Sense::click())).on_hover_text(format!("{label}\n{}", tr("Select this member"))).clicked() {
                                    out.push(crate::map::select(ds, &[m.prim]));
                                }
                            } else {
                                ui.add(text).on_hover_text(tr("Not downloaded. Use Download above the members, or download the area"));
                            }
                        });
                    });
                });
        });
    }
}


/// A module's text: whole if it has a translation, else phrase by phrase
/// ("2 ways, 340 m · against a one-way street").
fn tr_parts(s: &str) -> String {
    if !s.contains(" · ") {
        return tr_msg(s);
    }
    // Piece by piece ("Levels: 3 · 9 m · Starts above its top": a
    // template for the first piece would take in the rest), unless a
    // piece isn't a text of its own and the whole is.
    let pieces: Vec<(String, bool)> = s.split(" · ").map(|p| (tr_msg(p), tr_msg(p) != p || !p.chars().any(char::is_alphabetic) || p.ends_with(" m"))).collect();
    if pieces.iter().all(|(_, ok)| *ok) {
        return pieces.into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(" · ");
    }
    let whole = tr_msg(s);
    if whole != s { whole } else { pieces.into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(" · ") }
}

fn status_look(ui: &egui::Ui, status: mapache_editor::module::Status, icon: &'static str) -> (&'static str, egui::Color32) {
    use mapache_editor::module::Status;
    match status {
        Status::Ok => ("circle-check", crate::theme::good(ui)),
        Status::Warning => ("triangle-alert", crate::theme::warning(ui)),
        Status::Error => ("circle-x", crate::theme::error(ui)),
        Status::Info => (icon, ui.visuals().weak_text_color()),
    }
}

/// One status row of a module's panel: its icon, its text (a click
/// selects what it's about) and its detail.
fn panel_row(ui: &mut egui::Ui, row: &mapache_editor::module::Row, ds: &mapache_core::DataSet, out: &mut Vec<ActionCall>, hover: &mut Vec<Prim>) {
    let (icon, color) = status_look(ui, row.status, row.icon);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = crate::theme::space::S;
        ui.label(RichText::new(crate::icons::icon(icon)).color(color).size(crate::theme::size::ROW_ICON));
        let text = tr_msg(&row.text);
        if row.prims.is_empty() {
            ui.add(egui::Label::new(text).truncate());
        } else {
            let r = ui.add(egui::Label::new(text).truncate().selectable(false).sense(egui::Sense::click())).on_hover_text(tr("Select them"));
            if r.hovered() {
                *hover = row.prims.clone();
                // Underlined under the pointer, as a link.
                let y = r.rect.bottom() - 1.0;
                ui.painter().line_segment([egui::pos2(r.rect.left(), y), egui::pos2(r.rect.right(), y)], egui::Stroke::new(1.0, ui.visuals().text_color()));
            }
            if r.clicked() {
                out.push(crate::map::select(ds, &row.prims));
            }
        }
    });
    if !row.detail.is_empty() {
        ui.label(crate::theme::hint(tr_parts(&row.detail)));
    }
}

/// A module's panel: status rows (click: select what they're about),
/// buttons, and lists whose items show on the map on hover and click
/// (double-click selects them).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn inspector(ui: &mut egui::Ui, k: usize, ins: &mapache_editor::module::Inspector, ds: &mapache_core::DataSet, out: &mut Vec<ActionCall>, hover: &mut Vec<Prim>, focus: &mut Option<Vec<Prim>>, mode_on: &mut Option<usize>, preview: &mut Option<ActionCall>, marks: &mut Vec<mapache_editor::module::Mark>, onto: bool) {
    // The title like any other section's; once open, its panel and its
    // lists framed as one block.
    let open = crate::theme::collapsible(ui, &format!("props.inspector.{k}"), tr_msg(&ins.title), None, |ui| {
        if let Some(b) = &ins.corner {
            if ui.add_enabled(b.enabled, egui::Button::new(crate::icons::with(b.icon, &tr(&b.label))).small()).clicked() {
                out.push(ActionCall::new(&b.action, b.params.clone()));
            }
        }
    });
    if !open {
        // Folded: its map mode can't be seen, so it isn't on.
        *mode_on = None;
        return;
    }
    ui.add_space(crate::theme::space::XS);
    crate::theme::block_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        inspector_body(ui, ins, ds, out, hover, focus, mode_on, preview, marks, onto);
    });
}

#[allow(clippy::too_many_arguments)]
fn inspector_body(ui: &mut egui::Ui, ins: &mapache_editor::module::Inspector, ds: &mapache_core::DataSet, out: &mut Vec<ActionCall>, hover: &mut Vec<Prim>, focus: &mut Option<Vec<Prim>>, mode_on: &mut Option<usize>, preview: &mut Option<ActionCall>, marks: &mut Vec<mapache_editor::module::Mark>, onto: bool) {
    if !ins.summary.is_empty() {
        ui.label(crate::theme::hint(tr_msg(&ins.summary)));
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = crate::theme::space::XS;
        for (i, row) in ins.rows.iter().enumerate() {
            if row.indent {
                // A little in, under the row it belongs to.
                ui.spacing_mut().indent = crate::theme::space::L;
                ui.indent(("row_indent", i), |ui| panel_row(ui, row, ds, out, hover));
            } else {
                panel_row(ui, row, ds, out, hover);
            }
        }
    });
    if !ins.buttons.is_empty() || !ins.map_modes.is_empty() {
        ui.add_space(crate::theme::space::S);
        // Map modes (one on at a time; again turns it off) first, then
        // the buttons, in rows: a row starts at a button that asks for one.
        enum Item {
            Mode(usize),
            Button(usize),
        }
        let mut rows: Vec<Vec<Item>> = vec![(0..ins.map_modes.len()).map(Item::Mode).collect()];
        for (k, b) in ins.buttons.iter().enumerate() {
            if b.new_row && !rows.last().unwrap().is_empty() {
                rows.push(Vec::new());
            }
            rows.last_mut().unwrap().push(Item::Button(k));
        }
        // Test hook: the button running this action pointed at.
        let pointed = std::env::var("MAPACHE_BUTTON_HOVER").ok();
        let mut item = |ui: &mut egui::Ui, it: &Item, width: Option<f32>| {
            // Across a row: as wide as its share, framed even when off.
            let fit = |b: egui::Button<'static>| match width {
                Some(w) => b.min_size(egui::Vec2::new(w, 0.0)).frame_when_inactive(true),
                None => b,
            };
            match *it {
                Item::Mode(i) => {
                    let m = &ins.map_modes[i];
                    let on = *mode_on == Some(i);
                    if ui.add(fit(egui::Button::selectable(on, crate::icons::with(m.icon, &tr(&m.label))))).on_hover_text(tr_msg(&m.hint)).clicked() {
                        *mode_on = if on { None } else { Some(i) };
                    }
                }
                Item::Button(k) => {
                    let b = &ins.buttons[k];
                    let r = ui.add_enabled(b.enabled, fit(egui::Button::new(crate::icons::with(b.icon, &tr_msg(&b.label)))));
                    if r.hovered() || pointed.as_deref() == Some(b.action.as_str()) {
                        marks.extend(b.marks.iter().cloned());
                        // What its tool would do, on the map.
                        if b.preview && b.enabled && b.action.starts_with("tool.") {
                            *preview = Some(ActionCall::new(&b.action, b.params.clone()));
                        }
                    }
                    let r = if b.hint.is_empty() { r } else { r.on_hover_text(tr_msg(&b.hint)) };
                    if r.clicked() {
                        out.push(ActionCall::new(&b.action, b.params.clone()));
                    }
                }
            }
        };
        if ins.buttons.iter().any(|b| b.new_row) {
            // Rows given: each across the panel, its items sharing it
            // (short labels: less padding, so they keep to one line).
            ui.spacing_mut().item_spacing.x = crate::theme::space::S;
            ui.spacing_mut().button_padding.x = crate::theme::space::S;
            for row in rows.iter().filter(|r| !r.is_empty()) {
                ui.columns(row.len(), |cols| {
                    for (c, it) in cols.iter_mut().zip(row) {
                        let w = c.available_width();
                        item(c, it, Some(w));
                    }
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::space::S;
                for it in rows.iter().flatten() {
                    item(ui, it, None);
                }
            });
        }
    }
    if let Some(j) = &ins.junction {
        ui.add_space(crate::theme::space::S);
        crate::junction_ui::show(ui, j, out, hover);
    }
    if let Some(p) = &ins.profile {
        ui.add_space(crate::theme::space::S);
        if let Some(c) = crate::profile_ui::show(ui, p, ds, onto, out, hover) {
            *preview = Some(c);
        }
    }
    if let Some(c) = &ins.crossings {
        ui.add_space(crate::theme::space::S);
        crate::crossings_ui::show(ui, c, out, hover);
    }
    if let Some(b) = &ins.building {
        ui.add_space(crate::theme::space::S);
        if let Some(c) = crate::building_ui::show(ui, b, out) {
            *preview = Some(c);
        }
    }
    if let Some(l) = &ins.lanes {
        ui.add_space(crate::theme::space::S);
        crate::lanes_ui::show(ui, l, ds, out);
    }
    if let Some(c) = &ins.connectivity {
        ui.add_space(crate::theme::space::S);
        crate::lanes_ui::show_connectivity(ui, c, out);
    }
    if let Some(h) = &ins.hours {
        ui.add_space(crate::theme::space::S);
        crate::hours_ui::show(ui, h, out);
    }
    if let Some(b) = &ins.brand {
        ui.add_space(crate::theme::space::S);
        crate::brands_ui::show(ui, b, out);
    }
    if let Some(g) = &ins.generate {
        ui.add_space(crate::theme::space::S);
        if let Some(c) = crate::profile_ui::show_generate(ui, g, out) {
            *preview = Some(c);
        }
    }
    for list in &ins.lists {
        if !crate::theme::collapsible(ui, list.id, tr_msg(&list.title), Some(list.count), |_| {}) {
            continue;
        }
        if list.items.is_empty() {
            ui.label(crate::theme::hint(tr("None yet")));
        }
        for item in &list.items {
            list_item(ui, item, ds, out, hover, focus, list.opens);
        }
    }
}

/// One list entry: badge, icon, text with its detail below, and icon
/// buttons at the right.
/// `opens`: a click selects the item (else it shows it on the map, and a
/// double-click selects it).
fn list_item(ui: &mut egui::Ui, item: &mapache_editor::module::Item, ds: &mapache_core::DataSet, out: &mut Vec<ActionCall>, hover: &mut Vec<Prim>, focus: &mut Option<Vec<Prim>>, opens: bool) {
    let (icon, color) = status_look(ui, item.status, item.icon);
    let h = crate::theme::ROW * 1.6;
    let (rect, resp) = crate::theme::row(ui, h, false);
    if resp.hovered() {
        *hover = item.prims.clone();
    }
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(crate::theme::space::XS, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    row.spacing_mut().item_spacing.x = crate::theme::space::M;
    let mut pressed = false;
    for b in item.buttons.iter().rev() {
        let r = row.add_enabled(b.enabled, egui::Button::new(crate::icons::icon(b.icon)).frame(false)).on_hover_text(tr(&b.label));
        if r.hovered() {
            *hover = item.prims.clone();
        }
        if r.clicked() {
            out.push(ActionCall::new(&b.action, b.params.clone()));
            pressed = true;
        }
    }
    let left = row.available_rect_before_wrap();
    let mut text = row.new_child(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::left_to_right(egui::Align::Center)));
    text.spacing_mut().item_spacing.x = crate::theme::space::S;
    let badge_w = 22.0;
    text.allocate_ui_with_layout(egui::vec2(badge_w, h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(crate::theme::hint(&item.badge).monospace());
    });
    text.label(RichText::new(crate::icons::icon(icon)).color(color).size(crate::theme::size::ROW_ICON));
    let tw = text.available_width().max(0.0);
    // One line (centred like the buttons), or the text over its detail.
    let layout = if item.detail.is_empty() { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::top_down(egui::Align::Min) };
    text.allocate_ui_with_layout(egui::vec2(tw, h), layout, |ui| {
        ui.set_max_width(tw);
        ui.spacing_mut().item_spacing.y = 0.0;
        if !item.detail.is_empty() {
            ui.add_space(2.0);
        }
        ui.add(egui::Label::new(tr_msg(&item.text)).truncate().selectable(false));
        if !item.detail.is_empty() {
            ui.add(egui::Label::new(crate::theme::hint(tr_parts(&item.detail))).truncate().selectable(false));
        }
    });
    if pressed || item.prims.is_empty() {
        return;
    }
    if opens {
        if resp.on_hover_text(tr("Click: open it")).clicked() {
            out.push(crate::map::select(ds, &item.prims));
        }
        return;
    }
    let resp = resp.on_hover_text(tr("Click: show on the map · double-click: select"));
    if resp.double_clicked() {
        out.push(crate::map::select(ds, &item.prims));
    } else if resp.clicked() {
        *focus = Some(item.prims.clone());
    }
}

use mapache_core::measure::{format_area as fmt_area, format_length as fmt_length};

/// The selection's length, area and perimeter on the ground (one point:
/// its coordinates), for the header card.
fn measure_line(ds: &DataSet, sel: &[Prim]) -> Option<String> {
    if let [Prim::Node(n)] = sel {
        let c = ds.coord(*n);
        return Some(format!("{:.7}, {:.7}", c.lat(), c.lon()));
    }
    let m = mapache_core::measure::measure(ds, sel);
    let mut parts = Vec::new();
    if m.length > 0.0 {
        parts.push(trf("Length {len}", &[("len", &fmt_length(m.length))]));
    }
    if m.area > 0.0 {
        parts.push(trf("Area {area} · perimeter {len}", &[("area", &fmt_area(m.area)), ("len", &fmt_length(m.perimeter))]));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// A piece of a gesture as drawn in the hints.
#[derive(Clone)]
enum Gesture {
    Key(&'static str),
    /// A command's key as the keymap has it now (as shown: ⌘⇧U).
    Shortcut(String),
    Left,
    Right,
    Plus,
    Drag,
    Twice,
    /// Two fingers moving on a trackpad.
    Fingers,
    /// Something typed (in the search), shown as a word.
    Typed(&'static str),
}

/// A key as a keycap: its name in a rounded box with a shadow below.
/// A field for where points face (a direction key, not a roundabout's
/// clockwise), with points selected: it gets a compass and the map.
fn facing_field(f: &mapache_presets::Field, editor: &Editor) -> bool {
    mapache_core::facing::KEYS.contains(&f.key.as_str()) && !f.options.iter().any(|o| o.contains("clockwise")) && editor.selection().iter().any(|p| p.node().is_some())
}

/// A compass to set a direction: an arrow where it faces now (`now`,
/// degrees from north), a click or a drag sets it (whole degrees; with
/// Shift, to the nearest 45°). The degrees once set, on letting go.
fn compass(ui: &mut egui::Ui, id: &str, now: Option<f64>) -> Option<i64> {
    let side = crate::theme::ROW;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
    let r = r.on_hover_text(trf("Click or drag to set where it faces (by 45° with {shift})", &[("shift", &icons::shortcut("Shift"))]));
    let key = egui::Id::unique(("compass", id));
    let c = rect.center();
    let pointed = |ui: &egui::Ui| {
        let p = ui.input(|i| i.pointer.interact_pos())? - c;
        if p.length() < 1.0 {
            return None;
        }
        let d = (p.x as f64).atan2(-p.y as f64).to_degrees().rem_euclid(360.0);
        let snap = ui.input(|i| i.modifiers.shift);
        Some(if snap { (d / 45.0).round() * 45.0 } else { d.round() } as i64 % 360)
    };
    // While dragged: the arrow follows the pointer.
    let dragging = (r.dragged() || r.is_pointer_button_down_on()).then(|| pointed(ui)).flatten();
    if let Some(d) = dragging {
        ui.data_mut(|m| m.insert_temp(key, d));
    }
    let set = if r.clicked() || r.drag_stopped() { pointed(ui).or_else(|| ui.data(|m| m.get_temp::<i64>(key))) } else { None };
    if set.is_some() || !(r.dragged() || r.is_pointer_button_down_on()) {
        ui.data_mut(|m| m.remove::<i64>(key));
    }
    let v = ui.visuals();
    let (rim, ink, weak) = (v.widgets.inactive.bg_stroke.color, v.strong_text_color(), v.weak_text_color());
    let radius = side / 2.0 - 2.0;
    let p = ui.painter();
    p.circle_stroke(c, radius, egui::Stroke::new(1.0, if r.hovered() { ink } else { rim }));
    // North, a tick at the top.
    p.line_segment([c + egui::vec2(0.0, -radius), c + egui::vec2(0.0, -radius + 3.0)], egui::Stroke::new(1.5, weak));
    if let Some(d) = dragging.map(|d| d as f64).or(now) {
        let a = (d as f32).to_radians();
        let tip = c + egui::vec2(a.sin(), -a.cos()) * (radius - 1.5);
        p.line_segment([c, tip], egui::Stroke::new(2.0, ink));
        p.circle_filled(tip, 2.0, ink);
    }
    set
}

fn keycap(ui: &mut egui::Ui, text: &str) {
    let font = egui::FontId::proportional(crate::theme::size::SMALL);
    let ink = ui.visuals().text_color();
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, ink);
    let size = galley.size() + egui::vec2(10.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size.x.max(20.0), size.y), egui::Sense::hover());
    let p = ui.painter();
    let edge = ui.visuals().weak_text_color().gamma_multiply(0.7);
    p.rect_filled(rect.translate(egui::vec2(0.0, 1.5)), 4.0, edge);
    p.rect(rect, 4.0, ui.visuals().widgets.inactive.bg_fill, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    p.galley(rect.center() - galley.size() / 2.0, galley, ink);
}

/// A mouse with its left (or right) button pressed: that button filled
/// with the outline's ink (the highlight is black in both themes, unseen
/// on a dark panel).
fn mouse(ui: &mut egui::Ui, left: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(14.0, 20.0), egui::Sense::hover());
    let body = egui::Rect::from_center_size(rect.center(), egui::vec2(12.0, 18.0));
    let p = ui.painter();
    let ink = ui.visuals().text_color().gamma_multiply(0.8);
    let stroke = egui::Stroke::new(1.3, ink);
    let r = egui::CornerRadius::same(6);
    // The pressed button: the top left or right quarter, filled.
    let split = body.top() + body.height() * 0.42;
    let half = if left {
        egui::Rect::from_min_max(body.left_top(), egui::pos2(body.center().x, split))
    } else {
        egui::Rect::from_min_max(egui::pos2(body.center().x, body.top()), egui::pos2(body.right(), split))
    };
    let corner = if left { egui::CornerRadius { nw: 6, ..Default::default() } } else { egui::CornerRadius { ne: 6, ..Default::default() } };
    p.rect_filled(half, corner, ink);
    p.rect_stroke(body, r, stroke, egui::StrokeKind::Inside);
    p.line_segment([egui::pos2(body.left(), split), egui::pos2(body.right(), split)], stroke);
    p.line_segment([egui::pos2(body.center().x, body.top()), egui::pos2(body.center().x, split)], stroke);
    resp
}

/// A trackpad with two fingers on it: a rounded pad, two dots side by
/// side, in the mouse's ink.
fn fingers(ui: &mut egui::Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 16.0), egui::Sense::hover());
    let pad = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 14.0));
    let p = ui.painter();
    let ink = ui.visuals().text_color().gamma_multiply(0.8);
    p.rect_stroke(pad, egui::CornerRadius::same(3), egui::Stroke::new(1.3, ink), egui::StrokeKind::Inside);
    for dx in [-3.5, 3.5] {
        p.circle_filled(pad.center() + egui::vec2(dx, 0.0), 2.2, ink);
    }
    resp
}

/// The ways to start with nothing selected, drawn; a drag on empty map
/// as the setting has it (`drag_pans`: it moves the map, Shift + drag
/// selects), and two fingers on a trackpad (`pad_pans`: they move it,
/// Cmd/Ctrl + two fingers zoom; else they zoom).
fn gesture_hints(ui: &mut egui::Ui, drag_pans: bool, pad_pans: bool) {
    use Gesture::*;
    let mac = cfg!(target_os = "macos");
    let (shift, cmd) = if mac { ("⇧ Shift", "⌘") } else { ("Shift", "Ctrl") };
    let (search, place, add, shift_drag) = (
        [Key(cmd), Plus, Key("K")],
        [Key(cmd), Plus, Key("K"), Plus, Typed("place")],
        [Key(shift), Plus, Left],
        [Key(shift), Plus, Left, Plus, Drag],
    );
    // Search first, then what the left button does, then the right.
    let mut rows: Vec<(&[Gesture], &str)> = vec![(&search, "Command Palette"), (&place, "Search a location"), (&[Left], "Select"), (&add, "Add to the selection")];
    if drag_pans {
        rows.push((&[Left, Plus, Drag], "Move the map"));
        rows.push((&shift_drag, "Select an area (on empty space)"));
    } else {
        rows.push((&[Left, Plus, Drag], "Select an area (on empty space)"));
    }
    rows.extend([
        (&[Right][..], "Radial menu (tools)"),
        (&[Right, Plus, Drag], "Move the map"),
    ]);
    if !drag_pans {
        rows.push((&[Key("Space"), Plus, Left, Plus, Drag], "Move the map"));
    }
    let (pad, pad_zoom) = ([Fingers, Plus, Drag], [Key(cmd), Plus, Fingers, Plus, Drag]);
    if pad_pans {
        rows.push((&pad, "Move the map"));
        rows.push((&pad_zoom, "Zoom"));
    } else {
        rows.push((&pad, "Zoom"));
    }
    gesture_rows(ui, "gesture_hints", &rows);
}

/// How to add to the map: draw, a building, a note, copy and paste. The keys as
/// the keymap has them now (a command without one is left out).
fn adding_hints(ui: &mut egui::Ui) {
    use Gesture::*;
    let cmd = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
    let key = |id: &str| crate::keymap::display(id).map(|k| vec![Shortcut(crate::icons::shortcut(&k))]);
    let mut rows: Vec<(Vec<Gesture>, &str)> = vec![(vec![Left, Twice], "Draw (on empty space)")];
    rows.extend(key("app.building_mode").map(|k| (k, "Draw buildings")));
    rows.extend(key("app.new_note").map(|k| (k, "New note")));
    rows.push((vec![Key(cmd), Plus, Key("C")], "Copy"));
    rows.push((vec![Key(cmd), Plus, Key("V")], "Paste at the pointer"));
    let rows: Vec<(&[Gesture], &str)> = rows.iter().map(|(g, w)| (&g[..], *w)).collect();
    gesture_rows(ui, "adding_hints", &rows);
}

/// Rows of a drawn gesture and what it does, in two columns; the
/// gestures' column as wide in every box of them (the widest gesture
/// yet), so the boxes' texts line up.
fn gesture_rows(ui: &mut egui::Ui, id: &str, rows: &[(&[Gesture], &str)]) {
    use Gesture::*;
    let weak = ui.visuals().weak_text_color();
    let col = egui::Id::unique("gesture_rows_column");
    let wide: f32 = ui.data(|d| d.get_temp(col)).unwrap_or(0.0);
    let mut widest = wide;
    egui::Grid::new(id).num_columns(2).spacing([crate::theme::space::M, crate::theme::space::S]).show(ui, |ui| {
        for (parts, what) in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::space::XS;
                for g in parts.iter() {
                    match g {
                        // Named keys ("Space") read in the interface's language.
                        Key(k) => keycap(ui, tr(k)),
                        Shortcut(k) => keycap(ui, k),
                        Left => {
                            mouse(ui, true).on_hover_text(tr("Left click"));
                        }
                        Right => {
                            mouse(ui, false).on_hover_text(tr("Right click"));
                        }
                        Plus => {
                            ui.label(RichText::new("+").color(weak));
                        }
                        Drag => {
                            ui.label(RichText::new(icons::icon("move")).size(crate::theme::size::ROW_ICON).color(weak)).on_hover_text(tr("Drag"));
                        }
                        Fingers => {
                            fingers(ui).on_hover_text(tr("Two fingers on a trackpad"));
                        }
                        Twice => {
                            ui.label(RichText::new("×2").color(weak).size(crate::theme::size::SMALL)).on_hover_text(tr("Double-click"));
                        }
                        Typed(word) => {
                            ui.label(RichText::new(tr(word)).italics().color(weak)).on_hover_text(tr("Type it"));
                        }
                    }
                }
                let w = ui.min_rect().width();
                widest = widest.max(w);
                ui.add_space((wide - w).max(0.0));
            });
            ui.label(RichText::new(tr(what)).weak());
            ui.end_row();
        }
    });
    if widest > wide {
        ui.data_mut(|d| d.insert_temp(col, widest));
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{NodeIdx, WayIdx};

    #[test]
    fn implied_and_often_with_from_the_wiki() {
        use mapache_io::wiki_pack::{Entry, Pack};
        let mut p = Pack::default();
        p.entries.insert("highway=motorway".into(), Entry { implies: vec!["oneway=yes".into(), "foot=no".into()], combination: vec!["ref".into(), "lanes".into(), "toll=yes".into(), "name".into()], ..Default::default() });
        p.entries.insert("oneway".into(), Entry { combination: vec!["ref".into(), "oneway:bicycle".into()], ..Default::default() });
        let tags: BTreeMap<String, Option<String>> = [("highway", "motorway"), ("oneway", "yes"), ("foot", "yes"), ("name", "A-6")].iter().map(|(k, v)| (k.to_string(), Some(v.to_string()))).collect();
        let (implied, often) = wiki_relations(&p, &tags);
        assert_eq!(implied.get("oneway").map(String::as_str), Some("highway=motorway"));
        assert!(!implied.contains_key("foot"), "foot=yes isn't what it implies");
        assert_eq!(often, ["ref", "lanes", "toll=yes", "oneway:bicycle"]);
    }

    #[test]
    fn a_selection_is_told_apart_without_copying_it() {
        let sel: Vec<Prim> = (0..500).map(|i| Prim::Node(NodeIdx(i))).collect();
        assert_eq!(SelKey::of(7, &sel), SelKey::of(7, &sel.clone()));
        // Other data, another object, another order, one more: another key.
        assert_ne!(SelKey::of(7, &sel), SelKey::of(8, &sel));
        let mut other = sel.clone();
        other[10] = Prim::Way(WayIdx(10));
        assert_ne!(SelKey::of(7, &sel), SelKey::of(7, &other));
        other = sel.clone();
        other.swap(0, 1);
        assert_ne!(SelKey::of(7, &sel), SelKey::of(7, &other));
        assert_ne!(SelKey::of(7, &sel), SelKey::of(7, &sel[..499]));
    }

    /// The search of "add to relation": what matches, worked out again
    /// only when the text or the data changes.
    #[test]
    fn relations_are_found_once_per_text_and_data() {
        use mapache_core::{Edit, LatLon, Member, Meta, Tags};
        let mut ds = DataSet::new();
        let n = ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let role = ds.intern("");
        let rels: Vec<_> = ["Línea 1", "Línea 2", "Ronda"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let t = ds.make_tags([("type", "route"), ("route", "bus"), ("name", name)]);
                ds.load_relation(Meta { id: i as i64 + 10, version: 1, ..Default::default() }, t, vec![Member { prim: Prim::Node(n), role }])
            })
            .collect();
        ds.finish_load();
        let mut l = mapache_editor::Layer::new("data", ds, None);
        let editor = Editor::new();
        let mut found = None;
        assert_eq!(relations_found(&mut found, &editor, &l, "linea"), &rels[..2], "without accents too");
        let first = found.as_ref().unwrap().1.as_ptr();
        relations_found(&mut found, &editor, &l, "linea");
        assert_eq!(found.as_ref().unwrap().1.as_ptr(), first, "the same text and data: not searched again");
        assert_eq!(relations_found(&mut found, &editor, &l, "ronda"), &rels[2..]);
        let t = l.ds.make_tags([("type", "route"), ("route", "bus"), ("name", "Línea 3")]);
        l.ds.apply_all(vec![Edit::Tags { prim: Prim::Relation(rels[2]), tags: t }]);
        assert_eq!(relations_found(&mut found, &editor, &l, "linea"), &rels[..], "an edit: searched again");
    }
}

/// A field of the panel left changed (Enter, Tab, a click elsewhere):
/// Escape undoes the typing instead.
/// A tag's text field, what is typed kept in `fields` by key until left:
/// Some(text) when left changed (Escape puts the value back).
fn tag_field(fields: &mut FxHashMap<String, String>, ui: &mut egui::Ui, key: &str, shown: &str, hint: impl Into<egui::WidgetText>, rows: usize) -> Option<String> {
    let buf = fields.entry(key.to_string()).or_insert_with(|| shown.to_string());
    let edit = if rows > 1 { egui::TextEdit::multiline(buf).desired_rows(rows) } else { egui::TextEdit::singleline(buf) };
    let r = ui.add(edit.hint_text(hint).desired_width(f32::INFINITY));
    left_changed(ui, &r, buf, shown).then(|| buf.clone())
}

fn left_changed(ui: &egui::Ui, r: &egui::Response, buf: &mut String, shown: &str) -> bool {
    if !r.lost_focus() {
        return false;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *buf = shown.to_string();
        return false;
    }
    buf.trim() != shown
}

/// How a tag of the selection was edited in this session.
enum Edited {
    Added,
    /// Changed: what it was.
    Changed(String),
}

/// The tags the selection's objects got or changed in this session, by
/// key: all of a new object's, and against what an object had before the
/// first step still in the history that retagged it. Only for a few
/// objects (it reads the history).
fn edited_tags(editor: &Editor, ds: &DataSet) -> FxHashMap<String, Edited> {
    let mut out: FxHashMap<String, Edited> = FxHashMap::default();
    let (Some(l), sel) = (editor.layer(), editor.selection()) else { return out };
    if sel.len() > 20 {
        return out;
    }
    for &p in sel {
        let now: Vec<(&str, &str)> = ds.tags(p).iter().map(|(k, v)| (ds.str(*k), ds.str(*v))).collect();
        if ds.meta(p).is_new() {
            for (k, _) in &now {
                out.insert(k.to_string(), Edited::Added);
            }
            continue;
        }
        let Some(before) = l.history.original_tags(p) else { continue };
        for (k, v) in &now {
            match before.iter().find(|(bk, _)| ds.str(*bk) == *k) {
                None => {
                    out.insert(k.to_string(), Edited::Added);
                }
                Some((_, bv)) if ds.str(*bv) != *v => {
                    out.entry(k.to_string()).or_insert_with(|| Edited::Changed(ds.str(*bv).to_string()));
                }
                _ => {}
            }
        }
    }
    out
}
