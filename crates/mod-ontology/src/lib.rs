pub mod actions;
pub mod assess;
pub mod checks;
pub mod export;
pub mod generate;
pub mod import;
pub mod report;

pub use mapache_packs::{catalog, compile, extend, pack, spatial, store, value};

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput, Button, Inspector, Module, ModuleInfo, Row, Status};
use mapache_editor::ActionSpec;
use mapache_validator::Severity;
use serde_json::{json, Value};

pub use compile::Compiled;
pub use pack::Pack;

pub struct Ontology;

pub use mapache_packs::manage::{changed_sources, enabled, install_in_background, installing, language, listed, reload, root, set_language, set_root, Listed, Packs, Sources};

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
        rows.push(Row { icon: "accessibility", text: format!("{profile}: {level}"), detail: detail.join(" · "), status: st, prims: vec![], indent: true });
    }
}

fn near_rows(c: &Compiled, ds: &DataSet, p: Prim, near: &[compile::Near], lang: &str, rows: &mut Vec<Row>) {
    for n in near {
        let class = &c.classes[n.class];
        let missing: Vec<&compile::Condition> = n.failing.iter().map(|&j| &class.conditions[j]).collect();
        let needs = missing.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
        let detail: Vec<String> = missing
            .iter()
            .map(|x| {
                let Some(key) = x.key() else { return format!("not {x}") };
                match ds.tag(p, key) {
                    Some(v) => {
                        let tag = format!("{key}={v}");
                        format!("has {tag}")
                    }
                    None => format!("has no {key}"),
                }
            })
            .collect();
        let name = class.name(lang);
        rows.push(Row { icon: "circle-dashed", text: format!("Not {name}: needs {needs}"), detail: detail.join(" · "), status: Status::Info, prims: vec![], indent: true });
    }
}

fn status(s: Severity) -> Status {
    match s {
        Severity::Error => Status::Error,
        Severity::Warning => Status::Warning,
        Severity::Info => Status::Info,
    }
}

const OFFER_VALUES: usize = 6;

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
        let near = c.near(ds, *p, &classes);
        if classes.all.is_empty() && classes.wrong_geometry.is_empty() {
            if !near.is_empty() {
                rows.push(Row { icon: "clipboard-check", text: c.name(&lang), detail: "In none of its classes".into(), status: Status::Info, prims: vec![], indent: false });
                near_rows(c, ds, *p, &near, &lang, &mut rows);
            }
            rating_rows(c, &ratings, &lang, &mut rows);
            continue;
        }
        let worst = found.iter().map(|f| f.severity).min();
        rows.push(Row { icon: "clipboard-check", text: c.name(&lang), detail: String::new(), status: worst.map_or(Status::Ok, status), prims: vec![], indent: false });
        for &i in &classes.best {
            rows.push(Row { icon: "shapes", text: c.chain(i, &lang), detail: String::new(), status: Status::Info, prims: vec![], indent: true });
        }
        for f in &found {
            rows.push(Row { icon: "info", text: f.message.clone(), detail: f.detail.clone(), status: status(f.severity), prims: vec![], indent: true });
            if let Some(fix) = &f.fix {
                buttons.push(Button { label: fix.label.clone(), icon: "wand-sparkles", action: fix.action.clone(), params: fix.params.clone(), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
            }
            if matches!(f.code, "onto_required" | "onto_expected")
                && let (Some(key), Some(class)) = (&f.key, f.class)
            {
                let values = c.classes[class].props.get(key).map(|p| p.values.clone()).unwrap_or_default();
                let key = &key.split('|').next().unwrap_or(key).trim().to_string();
                if key.ends_with('*') {
                    continue;
                }
                if !values.is_empty() && values.len() <= OFFER_VALUES {
                    for v in values {
                        buttons.push(Button { label: format!("{key}={v}"), icon: "plus", action: "edit.set_tags".into(), params: json!({ "tags": { key.as_str(): v } }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
                    }
                } else {
                    buttons.push(Button { label: format!("Add {key}"), icon: "plus", action: "app.add_key".into(), params: json!({ "key": key }), enabled: true, hint: String::new(), new_row: false, marks: Vec::new(), preview: false });
                }
            }
        }
        near_rows(c, ds, *p, &near, &lang, &mut rows);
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
        first: true,
        ..Default::default()
    })
}

impl Module for Ontology {
    fn info(&self) -> ModuleInfo {
        ModuleInfo { id: "ontology", name: "Ontologies", description: "Packs that describe kinds of things and what each should carry, to classify objects and check them against the packs you turn on", opt_in: true, early: true }
    }
    fn set_on(&self, on: bool) {
        mapache_packs::manage::set_importer(on.then_some(import::importer as mapache_packs::manage::Importer));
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
    use mapache_packs::manage;

    #[test]
    fn repository_ontologies_convert() {
        for e in &catalog::bundled().entries {
            if e.url.starts_with("http") || e.format == "native" {
                continue;
            }
            let text = catalog::bundled_file(&e.url).unwrap_or_else(|| panic!("{}: no {}", e.id, e.url));
            let mapping = e.mapping.as_ref().map(|m| catalog::bundled_file(m).unwrap_or_else(|| panic!("{}: no {m}", e.id)));
            let format = import::Format::parse(&e.format).unwrap_or_else(|| panic!("{}: format {}", e.id, e.format));
            let (pack, report) = import::import(text, format, &e.id, mapping).unwrap_or_else(|err| panic!("{}: {err}", e.id));
            assert!(report.is_empty(), "{}: {report:?}", e.id);
            assert_eq!(pack.licence, e.licence, "{}: the catalog and the ontology agree on the licence", e.id);
            assert_eq!(pack.version, e.version, "{}: and on the version", e.id);
            pack.validate().unwrap_or_else(|err| panic!("{}: {err}", e.id));
        }
    }

    #[test]
    fn an_extension_comes_with_its_base_and_runs_it() {
        let root = std::env::temp_dir().join(format!("mapache-onto-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        set_root(Some(root.join("packs")));
        manage::set_importer(Some(import::importer));
        manage::defaults_off();
        let file = root.join("mine.json");
        std::fs::write(&file, r#"{"format":"mapache-ontology/1","id":"mine","name":"Mine","version":"1","licence":"CC0-1.0","extends":"example-pedestrian",
          "classes":[{"id":"Sidewalk","properties":{"width":{"need":"required"}}},{"id":"Bench","match":["amenity=bench"]}]}"#).unwrap();
        let r = manage::install(&json!({ "path": file })).unwrap();
        assert_eq!(r.value["base"], "example-pedestrian");
        let mine = listed().iter().find(|p| p.id == "mine").cloned().unwrap();
        assert_eq!((mine.extends.as_deref(), mine.problem.as_deref()), (Some("example-pedestrian"), None));
        let dir = root.join("packs");
        store::set_enabled(&dir, "example-pedestrian", true).unwrap();
        store::set_enabled(&dir, "mine", true).unwrap();
        reload();
        let on = enabled();
        assert_eq!(on.iter().map(|c| c.id().to_string()).collect::<Vec<_>>(), ["mine"]);
        assert!(on[0].classes.iter().any(|c| c.id == "Crossing"), "the base's classes inside");
        assert_eq!(listed().iter().find(|p| p.id == "example-pedestrian").unwrap().inside.as_deref(), Some("mine"));
        std::fs::write(&file, r#"{"format":"mapache-ontology/1","id":"mine","name":"Mine","extends":"example-pedestrian","classes":[{"id":"Sidewalks","properties":{"width":{"need":"required"}}}]}"#).unwrap();
        assert!(manage::install(&json!({ "path": file })).err().unwrap().contains("not in example-pedestrian"));
        assert!(manage::remove("example-pedestrian", false).err().unwrap().contains("extends example-pedestrian"));
        manage::remove("example-pedestrian", true).unwrap();
        assert!(listed().iter().find(|p| p.id == "mine").unwrap().problem.as_deref().unwrap().contains("isn't installed"));
        assert!(enabled().is_empty());
        manage::set_importer(None);
        set_root(None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
