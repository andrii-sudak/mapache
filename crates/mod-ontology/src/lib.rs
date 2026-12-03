//! Ontology module (opt-in): packs describing kinds of things (classes,
//! with a hierarchy) and what each should carry; the loaded data
//! classified and checked against the packs the user turns on.
//!
//! Packs use Mapache's own format (`pack`), compiled for checking
//! (`compile`); standard formats will be imported into it, not run
//! (ADR 0010). The validator reports what enabled packs find on the
//! objects you edit (`checks`); `ontology.check` looks at all the data;
//! the panel shows an object's classes and what doesn't fit. Nothing is
//! written unless the user accepts a fix or picks a value.
//!
//! Installed packs live in the config folder (`store`); the enabled ones
//! are compiled on first use and kept in a global (checks are plain
//! functions), as the brand index is.
//!
//! Where things are: values read for comparing only (`value`); packs
//! generated from the offline wiki and the presets (`generate`);
//! `ontology.*` actions (`actions`, ADR 0009); importers of OWL + SHACL
//! (Turtle, OWL/XML) and OpenSidewalks JSON Schema with a conversion
//! report (`import`); the catalog of the repository's `ontologies/`
//! compiled in by `build.rs`, `main`'s copy preferred (`catalog`, ADR
//! 0011; `mapache:` terms in `ontologies/README.md`); the conformance
//! report (`report`; the app's Conformance tab is `ontology_ui.rs`); graph
//! rules in `checks` (ISO 19157 elements; age, implied and unknown keys
//! only on request); export to OWL + SHACL Turtle that reads back into the
//! same pack (`export`); spatial rules (`spatial`); accessibility ratings
//! that never make issues (`assess`, ADR 0012; drawn by
//! `MapView::draw_ratings`).

pub mod actions;
pub mod assess;
pub mod catalog;
pub mod checks;
pub mod export;
pub mod compile;
pub mod generate;
pub mod import;
pub mod report;
pub mod spatial;
pub mod pack;
pub mod store;
pub mod value;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput, Button, Inspector, Module, ModuleInfo, Row, Status};
use mapache_editor::ActionSpec;
use mapache_validator::Severity;
use serde_json::{json, Value};

pub use compile::Compiled;
pub use pack::Pack;

pub struct Ontology;

pub(crate) type Packs = Arc<Vec<Arc<Compiled>>>;

/// The enabled packs, compiled (None: not read yet).
static PACKS: RwLock<Option<Packs>> = RwLock::new(None);
/// One load at a time.
static LOADING: Mutex<()> = Mutex::new(());
/// Language of pack texts.
static LANG: RwLock<String> = RwLock::new(String::new());
/// Where packs are installed, when not the config folder's (tests).
static ROOT: RwLock<Option<PathBuf>> = RwLock::new(None);

/// The language pack texts are shown in (falling back to English).
pub fn set_language(lang: &str) {
    if let Ok(mut l) = LANG.write() {
        *l = lang.to_string();
    }
}

pub fn language() -> String {
    LANG.read().map(|l| if l.is_empty() { "en".to_string() } else { l.clone() }).unwrap_or_else(|_| "en".into())
}

/// What is being installed in the background (its id, address or
/// file), while it is.
static INSTALLING: RwLock<Option<String>> = RwLock::new(None);

pub fn installing() -> Option<String> {
    INSTALLING.read().ok().and_then(|i| i.clone())
}

/// `ontology.install` on a thread of its own, so a download doesn't hold
/// the window up; `done` gets what the action returns. One at a time:
/// while one runs, another is refused.
pub fn install_in_background(params: Value, done: impl FnOnce(Result<Value, String>) + Send + 'static) -> Result<(), String> {
    let what = ["id", "url", "path"].iter().find_map(|k| params.get(*k).and_then(Value::as_str)).unwrap_or("?").to_string();
    {
        let mut i = INSTALLING.write().map_err(|e| e.to_string())?;
        if let Some(other) = i.as_ref() {
            return Err(format!("{other} is still being installed"));
        }
        *i = Some(what);
    }
    std::thread::spawn(move || {
        let r = actions::install(&params).map(|o| o.value);
        if let Ok(mut i) = INSTALLING.write() {
            *i = None;
        }
        done(r);
    });
    Ok(())
}

/// Install packs here instead of the config folder (tests, scripts).
pub fn set_root(dir: Option<PathBuf>) {
    if let Ok(mut r) = ROOT.write() {
        *r = dir;
    }
    reload();
}

pub(crate) fn root() -> Result<PathBuf, String> {
    ROOT.read().ok().and_then(|r| r.clone()).or_else(store::dir).ok_or_else(|| "no config folder".to_string())
}

/// Read the packs again when next needed.
pub fn reload() {
    if let Ok(mut p) = PACKS.write() {
        *p = None;
    }
    if let Ok(mut l) = LISTED.write() {
        *l = None;
    }
}

/// An installed pack, for lists.
#[derive(Clone, Debug)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub licence: String,
    pub attribution: String,
    /// A file, or `generated:wiki` / `generated:presets`.
    pub source: String,
    pub classes: usize,
    pub enabled: bool,
    /// The catalog entry it came from.
    pub catalog: Option<String>,
    /// What its conversion didn't understand.
    pub report: Vec<String>,
}

static LISTED: RwLock<Option<Arc<Vec<Listed>>>> = RwLock::new(None);

/// The installed packs (read once until something changes them).
pub fn listed() -> Arc<Vec<Listed>> {
    if let Some(l) = LISTED.read().ok().and_then(|l| l.clone()) {
        return l;
    }
    let lang = language();
    let list: Vec<Listed> = match root() {
        Ok(dir) => {
            let on = store::enabled(&dir);
            store::installed(&dir)
                .0
                .into_iter()
                .map(|(p, m)| Listed {
                    name: p.name.get(&lang).unwrap_or(&p.id).to_string(),
                    version: p.version.clone(),
                    licence: p.licence.clone(),
                    attribution: p.attribution.clone(),
                    source: m.source,
                    catalog: m.catalog,
                    report: m.report,
                    classes: p.classes.len(),
                    enabled: on.contains(&p.id),
                    id: p.id,
                })
                .collect()
        }
        Err(_) => Vec::new(),
    };
    let list = Arc::new(list);
    if let Ok(mut l) = LISTED.write() {
        *l = Some(list.clone());
    }
    list
}

/// The enabled packs, compiled (read from the install folder the first
/// time).
pub fn enabled() -> Packs {
    if let Some(p) = PACKS.read().ok().and_then(|p| p.clone()) {
        return p;
    }
    let _one = LOADING.lock();
    if let Some(p) = PACKS.read().ok().and_then(|p| p.clone()) {
        return p;
    }
    let packs: Packs = Arc::new(match root() {
        Ok(dir) => {
            let on = store::enabled(&dir);
            let (installed, _) = store::installed(&dir);
            installed.into_iter().filter(|(p, _)| on.contains(&p.id)).map(|(p, _)| Arc::new(Compiled::new(p))).collect()
        }
        Err(_) => Vec::new(),
    });
    if let Ok(mut p) = PACKS.write() {
        *p = Some(packs.clone());
    }
    packs
}

/// A pack's ratings as panel rows: per profile its level (0 green: no
/// rule matched what is mapped), whether it can't be passed, and why.
fn rating_rows(c: &Compiled, ratings: &[assess::Rating], lang: &str, rows: &mut Vec<Row>) {
    let Some(a) = &c.assessment else { return };
    for r in ratings {
        let profile = a.profiles[r.profile].label.get(lang).unwrap_or(&a.profiles[r.profile].id).to_string();
        let level = a.level(r.level).and_then(|l| l.label.get(lang)).map(str::to_string).unwrap_or_else(|| r.level.to_string());
        let mut detail: Vec<String> = Vec::new();
        if r.impassable {
            detail.push("can't be passed".to_string());
        }
        detail.extend(r.said.iter().filter(|s| s.level > 0).take(3).map(|s| s.impact.clone()));
        let st = match r.level {
            0 => Status::Ok,
            1 => Status::Info,
            2 => Status::Warning,
            _ => Status::Error,
        };
        rows.push(Row { icon: "accessibility", text: format!("{profile}: {level}"), detail: detail.join(" · "), status: st, prims: vec![] });
    }
}

fn status(s: Severity) -> Status {
    match s {
        Severity::Error => Status::Error,
        Severity::Warning => Status::Warning,
        Severity::Info => Status::Info,
    }
}

/// Missing keys whose list of values is this short offer each value.
const OFFER_VALUES: usize = 6;

/// The panel for one selected object: per enabled pack it belongs to,
/// its classes and what doesn't fit, with the fixes and the values to
/// pick.
pub fn inspect(ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
    let [p] = sel else { return None };
    let packs = enabled();
    if packs.is_empty() || ds.tags(*p).is_empty() {
        return None;
    }
    let lang = language();
    let mut rows = Vec::new();
    let mut buttons = Vec::new();
    for c in packs.iter() {
        let (classes, found) = checks::evaluate(c, ds, *p, &lang);
        let ratings = assess::rate(c, ds, *p, &lang);
        if classes.all.is_empty() && classes.wrong_geometry.is_empty() {
            rating_rows(c, &ratings, &lang, &mut rows);
            continue;
        }
        let worst = found.iter().map(|f| f.severity).min();
        let text = if classes.best.is_empty() { c.name(&lang) } else { classes.best.iter().map(|&i| c.chain(i, &lang)).collect::<Vec<_>>().join(" · ") };
        // The pack by name; its licence shows with it in Settings.
        rows.push(Row { icon: "clipboard-check", text, detail: c.name(&lang), status: worst.map_or(Status::Ok, status), prims: vec![] });
        for f in &found {
            rows.push(Row { icon: "info", text: f.message.clone(), detail: f.detail.clone(), status: status(f.severity), prims: vec![] });
            if let Some(fix) = &f.fix {
                buttons.push(Button { label: fix.label.clone(), icon: "wand-sparkles", action: fix.action.clone(), params: fix.params.clone(), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
            }
            if matches!(f.code, "onto_required" | "onto_expected")
                && let Some(key) = &f.key
            {
                let values = c.classes[f.class].props.get(key).map(|p| p.values.clone()).unwrap_or_default();
                // Alternatives: the first is offered; a prefix names no key.
                let key = &key.split('|').next().unwrap_or(key).trim().to_string();
                if key.ends_with('*') {
                    continue;
                }
                if !values.is_empty() && values.len() <= OFFER_VALUES {
                    for v in values {
                        buttons.push(Button { label: format!("{key}={v}"), icon: "plus", action: "edit.set_tags".into(), params: json!({ "tags": { key.as_str(): v } }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
                    }
                } else {
                    // The key in the tag table's new row, to type its value.
                    buttons.push(Button { label: format!("Add {key}"), icon: "plus", action: "app.add_key".into(), params: json!({ "key": key }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
                }
            }
        }
        rating_rows(c, &ratings, &lang, &mut rows);
    }
    if rows.is_empty() {
        return None;
    }
    Some(Inspector {
        title: "Ontologies".into(),
        summary: String::new(),
        rows,
        buttons,
        ..Default::default()
    })
}

impl Module for Ontology {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "ontology", name: "Ontologies", description: "Packs that describe kinds of things and what each should carry, to classify objects and check them against the packs you turn on", opt_in: true, early: true }
    }
    fn set_language(&self, lang: &str) {
        set_language(lang);
    }

    fn checks(&self) -> Vec<mapache_validator::Check> {
        vec![checks::check]
    }

    fn check_catalog(&self) -> Vec<(&'static str, &'static str)> {
        checks::CATALOG.to_vec()
    }

    fn off_by_default(&self) -> Vec<&'static str> {
        checks::ON_REQUEST.to_vec()
    }

    fn inspect(&self, ds: &DataSet, sel: &[Prim]) -> Option<Inspector> {
        inspect(ds, sel)
    }

    fn actions(&self) -> Vec<ActionSpec> {
        actions::specs()
    }

    fn run_action(&self, id: &str, p: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
        actions::run(id, p, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pack installed on a thread of its own: one at a time, and the
    /// result handed over when done.
    #[test]
    fn installs_in_the_background() {
        let root = std::env::temp_dir().join(format!("mapache-onto-bg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        set_root(Some(root.join("packs")));
        let file = root.join("example.json");
        std::fs::write(&file, crate::pack::tests::EXAMPLE).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        install_in_background(json!({ "path": file }), move |r| tx.send(r).unwrap()).unwrap();
        // While it runs a second is refused, or it has already finished
        // (then the second runs too, and is waited for: nothing may still
        // be writing once the folder is put back).
        let (tx2, rx2) = std::sync::mpsc::channel();
        let second = install_in_background(json!({ "path": file }), move |r| tx2.send(r).unwrap());
        let r = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap().unwrap();
        assert_eq!(r["id"], "example-pedestrian");
        match second {
            Ok(()) => assert!(rx2.recv_timeout(std::time::Duration::from_secs(20)).unwrap().is_ok()),
            Err(e) => assert!(e.contains("still being installed"), "{e}"),
        }
        assert!(installing().is_none());
        assert!(listed().iter().any(|p| p.id == "example-pedestrian"));
        set_root(None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
