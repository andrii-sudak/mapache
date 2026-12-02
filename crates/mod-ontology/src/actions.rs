//! The module's own actions (`ontology.*`): packs listed, installed,
//! removed, turned on and off, made from the wiki or the presets; objects
//! classified and checked.

use std::sync::Arc;

use mapache_core::Prim;
use mapache_editor::module::{ActionContext, ActionOutput};
use mapache_editor::ActionSpec;
use serde_json::{json, Map, Value};

use crate::import::{self, Format};
use crate::{catalog, checks, enabled, generate, language, reload, report, root, store, Compiled, Packs};

fn spec(id: &str, name: &str, desc: &str, params: &[(&str, &str, bool)], access: &[&str]) -> ActionSpec {
    ActionSpec {
        access: access.iter().map(|s| s.to_string()).collect(),
        // Answers for scripts (the Ontologies tab shows them), or a pack
        // to name.
        scripts_only: matches!(id, "ontology.list" | "ontology.catalog" | "ontology.check" | "ontology.classify" | "ontology.install"),
        ..ActionSpec::new(id, name, "Ontologies", "clipboard-check", desc, params)
    }
}

use mapache_tools::str_param;

/// The objects named by `ids`, else the selection.
fn objects(p: &Value, cx: &ActionContext) -> Result<Vec<Prim>, String> {
    let ds = cx.ds.ok_or("Open or create a layer first")?;
    mapache_tools::prims_param(ds, cx.selection, p, "ids")
}

/// Packs asked for by id (installed ones, enabled or not), else the
/// enabled ones.
fn packs_param(p: &Value, name: &str) -> Result<Packs, String> {
    let ids: Vec<String> = match p.get(name) {
        None | Some(Value::Null) => return Ok(enabled()),
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        Some(_) => return Err(format!("\"{name}\" is a pack id or a list of them")),
    };
    let (installed, _) = store::installed(&root()?);
    ids.iter()
        .map(|id| installed.iter().find(|(pk, _)| &pk.id == id).map(|(pk, _)| Arc::new(Compiled::new(pk.clone()))).ok_or_else(|| format!("no ontology pack {id}")))
        .collect::<Result<Vec<_>, _>>()
        .map(Arc::new)
}

fn finding_json(f: &checks::Finding, c: &Compiled) -> Value {
    json!({ "code": f.code, "severity": f.severity, "element": f.element, "class": c.classes[f.class].id, "key": f.key, "message": f.message, "detail": f.detail, "fix": f.fix })
}

/// Issues `ontology.check` lists by default: a big area finds far more,
/// which its counts per class and element sum up.
const ISSUES_LIMIT: usize = 1000;

/// `ontology.check`: the issues and, per class, how many objects there
/// are, how many fit (nothing above information), and the keys at fault.
fn check_action(p: &Value, cx: &ActionContext) -> Result<Value, String> {
    let ds = cx.ds.ok_or("Open or create a layer first")?;
    let packs = packs_param(p, "packs")?;
    let objects: Vec<Prim> = match p.get("scope").and_then(Value::as_str) {
        None | Some("all") => report::tagged(ds, ds.prims()),
        Some("changes") => {
            let c = ds.changes();
            report::tagged(ds, c.created.into_iter().chain(c.modified))
        }
        Some("selection") => objects(p, cx)?,
        Some(s) => return Err(format!("unknown scope \"{s}\" (use \"all\", \"changes\" or \"selection\")")),
    };
    let lang = language();
    let r = report::report(ds, &objects, &packs, &lang);
    let ids = |v: &[Prim]| ds.id_strings(v.iter().copied());
    let limit = p.get("limit").and_then(Value::as_u64).map_or(ISSUES_LIMIT, |n| n as usize);
    let issues: Vec<Value> = r
        .findings
        .iter()
        .take(limit)
        .map(|(pack, q, f)| {
            let c = packs.iter().find(|c| c.id() == pack).expect("a pack of the report");
            let mut v = finding_json(f, c);
            v["pack"] = json!(pack);
            v["ids"] = json!([ds.osm_id(*q).to_string()]);
            v
        })
        .collect();
    let classes: Vec<Value> = r
        .classes
        .iter()
        .map(|c| {
            let keys: Map<String, Value> = c.keys.iter().map(|(k, v)| (k.clone(), json!(v.len()))).collect();
            json!({ "pack": c.pack, "class": c.class, "label": c.label, "objects": c.objects.len(), "fitting": c.fitting, "keys": keys })
        })
        .collect();
    let elements: Map<String, Value> = r
        .elements
        .iter()
        .map(|e| (serde_json::to_value(e.element).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(), json!({ "findings": e.findings, "objects": e.objects.len(), "label": e.element.label(), "ids": ids(&e.objects).into_iter().take(limit).collect::<Vec<_>>() })))
        .collect();
    let ratings: Vec<Value> = r
        .ratings
        .iter()
        .map(|x| json!({ "pack": x.pack, "profile": x.profile, "levels": x.levels.iter().map(|(l, v)| (l.to_string(), json!(v.len()))).collect::<Map<String, Value>>(), "impassable": x.impassable.len() }))
        .collect();
    Ok(json!({ "objects": r.objects, "issues": issues, "issues_total": r.findings.len(), "classes": classes, "elements": elements, "ratings": ratings }))
}

fn classify_action(p: &Value, cx: &ActionContext) -> Result<Value, String> {
    let ds = cx.ds.ok_or("Open or create a layer first")?;
    let prims = objects(p, cx)?;
    let packs = packs_param(p, "pack")?;
    let lang = language();
    Ok(Value::Array(
        prims
            .iter()
            .map(|&q| {
                let per: Vec<Value> = packs
                    .iter()
                    .filter_map(|c| {
                        let (cl, found) = checks::evaluate(c, ds, q, &lang);
                        let ratings = crate::assess::rate(c, ds, q, &lang);
                        if cl.all.is_empty() && cl.wrong_geometry.is_empty() && ratings.is_empty() {
                            return None;
                        }
                        let profiles = c.assessment.as_ref().map(|a| a.profiles.clone()).unwrap_or_default();
                        let ids = |v: &[usize]| v.iter().map(|&i| c.classes[i].id.clone()).collect::<Vec<_>>();
                        Some(json!({
                            "pack": c.id(),
                            "classes": ids(&cl.all),
                            "best": cl.best.iter().map(|&i| json!({ "id": c.classes[i].id, "chain": c.chain(i, &lang) })).collect::<Vec<_>>(),
                            "wrong_geometry": ids(&cl.wrong_geometry),
                            "findings": found.iter().map(|f| finding_json(f, c)).collect::<Vec<_>>(),
                            "ratings": ratings.iter().map(|r| json!({
                                "profile": profiles[r.profile].id, "level": r.level, "impassable": r.impassable,
                                "said": r.said.iter().map(|x| json!({ "rule": x.rule, "category": x.category, "level": x.level, "impassable": x.impassable, "impact": x.impact, "confidence": x.confidence })).collect::<Vec<_>>(),
                            })).collect::<Vec<_>>(),
                        }))
                    })
                    .collect();
                json!({ "id": ds.osm_id(q).to_string(), "packs": per })
            })
            .collect(),
    ))
}

fn installed_json() -> Result<Value, String> {
    let dir = root()?;
    let on = store::enabled(&dir);
    let lang = language();
    let (packs, errors) = store::installed(&dir);
    Ok(json!({
        "packs": packs.iter().map(|(p, m)| json!({
            "id": p.id, "name": p.name.get(&lang).unwrap_or(&p.id), "version": p.version, "licence": p.licence,
            "attribution": p.attribution, "source": m.source, "catalog": m.catalog, "classes": p.classes.len(),
            "enabled": on.contains(&p.id), "report": m.report,
        })).collect::<Vec<_>>(),
        "errors": errors,
    }))
}

/// `ontology.catalog`: its entries, with what is installed of each.
fn catalog_json(p: &Value) -> Result<Value, String> {
    let error = if p.get("refresh").and_then(Value::as_bool).unwrap_or(false) { catalog::refresh().err() } else { None };
    let (cat, origin) = catalog::current();
    let dir = root()?;
    let on = store::enabled(&dir);
    let (installed, _) = store::installed(&dir);
    let lang = language();
    let entries: Vec<Value> = cat
        .entries
        .iter()
        .map(|e| {
            let have = installed.iter().find(|(pk, m)| m.catalog.as_deref() == Some(&e.id) || pk.id == e.id);
            json!({
                "id": e.id, "name": e.name.get(&lang).unwrap_or(&e.id), "description": e.description.get(&lang),
                "licence": e.licence, "permissive": catalog::permissive(&e.licence), "attribution": e.attribution,
                "format": e.format, "version": e.version, "homepage": e.homepage,
                "installed": have.map(|(pk, _)| pk.version.clone()), "enabled": on.contains(&e.id),
                "update": have.is_some_and(|(pk, _)| pk.version != e.version),
            })
        })
        .collect();
    Ok(json!({ "origin": origin, "error": error, "entries": entries }))
}

/// A pack id from a file's name (`My Walks.ttl` → `my-walks`).
fn slug(name: &str) -> String {
    mapache_io::url::file_slug(name, &[".ttl", ".owl", ".rdf", ".xml", ".json", ".jsonld"], "ontology")
}

/// `ontology.install`: from the catalog (`id`), an address (`url`) or a
/// file (`path`); converted when it isn't a native pack. A licence that
/// isn't permissive needs `accept_licence` (a file of one's own doesn't).
pub fn install(p: &Value) -> Result<ActionOutput, String> {
    let accept = p.get("accept_licence").and_then(Value::as_bool).unwrap_or(false);
    let format_param = p.get("format").and_then(Value::as_str).map(|f| Format::parse(f).ok_or_else(|| format!("unknown format \"{f}\" (native, turtle, owl-xml, jsonschema-osw)"))).transpose()?;
    let read = |at: &str| -> Result<String, String> {
        if at.starts_with("https://") || at.starts_with("http://") { catalog::download(at) } else { std::fs::read_to_string(at).map_err(|e| format!("{at}: {e}")) }
    };
    let (text, format, mapping, id, entry, source, check_licence) = if let Some(id) = p.get("id").and_then(Value::as_str) {
        let (cat, origin) = catalog::current();
        let e = cat.entry(id).cloned().ok_or_else(|| format!("no ontology {id} in the catalog"))?;
        if !catalog::permissive(&e.licence) && !accept {
            return Err(format!("{} is under {}: pass accept_licence to download it for your own use", e.id, e.licence));
        }
        let text = catalog::fetch(&e.url, origin)?;
        let mapping = e.mapping.as_ref().map(|m| catalog::fetch(m, origin)).transpose()?;
        let source = if e.url.starts_with("http") { e.url.clone() } else { format!("catalog:{}", e.url) };
        (text, e.format, mapping, e.id.clone(), Some(e), source, false)
    } else {
        let (at, remote) = match (p.get("url").and_then(Value::as_str), p.get("path").and_then(Value::as_str)) {
            (Some(u), _) => (u, true),
            (None, Some(path)) => (path, false),
            _ => return Err("missing \"id\", \"url\" or \"path\"".into()),
        };
        let text = read(at)?;
        let format = format_param.or_else(|| import::detect(&text, at)).ok_or_else(|| format!("{at}: not a format Mapache reads (pass \"format\")"))?;
        let mapping = p.get("mapping").and_then(Value::as_str).map(read).transpose()?;
        (text, format, mapping, slug(at), None, at.to_string(), remote)
    };
    let (mut pack, report) = import::import(&text, format, &id, mapping.as_deref())?;
    if let Some(e) = &entry {
        pack.id = e.id.clone();
        pack.licence = e.licence.clone();
        pack.version = e.version.clone();
        if pack.name.is_empty() || pack.name.get("en") == Some(&e.id) || format == Format::JsonschemaOsw {
            pack.name = e.name.clone();
        }
        if pack.attribution.is_empty() {
            pack.attribution = e.attribution.clone();
        }
        if pack.homepage.is_empty() {
            pack.homepage = e.homepage.clone();
        }
    }
    if check_licence && !catalog::permissive(&pack.licence) && !accept {
        let l = if pack.licence.is_empty() { "no stated licence".to_string() } else { pack.licence.clone() };
        return Err(format!("{} is under {l}: pass accept_licence to download it for your own use", pack.id));
    }
    let dir = root()?;
    let mut files: Vec<(String, &str)> = Vec::new();
    if format != Format::Native {
        files.push((format!("original.{}", format.extension()), &text));
    }
    if let Some(m) = &mapping {
        files.push(("mapping.json".into(), m));
    }
    store::install(&dir, &pack, &source, store::Extra { catalog: entry.as_ref().map(|e| e.id.as_str()), files, report: report.clone() })?;
    let on = store::enabled(&dir).contains(&pack.id);
    reload();
    let v = json!({ "id": pack.id, "classes": pack.classes.len(), "licence": pack.licence, "enabled": on, "report": report });
    Ok(if on { ActionOutput::refresh(v) } else { ActionOutput::value(v) })
}

pub fn specs() -> Vec<ActionSpec> {
    vec![
        spec("ontology.get", "Ontology pack", "An installed pack as Mapache reads it (mapache-ontology/1): its classes, what matches each, the keys they need or should have, rules", &[("id", "pack id", true)], &[]),
        spec("ontology.list", "Ontology packs", "The installed ontology packs: id, name, version, licence, where from, how many classes, on or off", &[], &[]),
        spec("ontology.catalog", "Ontology catalog", "The ontologies Mapache offers (built in, or the repository's newest with refresh), with what is installed of each", &[("refresh", "true: fetch the newest catalog first", false)], &["network"]),
        spec("ontology.install", "Install an ontology pack", "Install an ontology from the catalog, an address or a file, converting OWL + SHACL (Turtle, OWL/XML) and OpenSidewalks-style JSON Schema into a pack; it starts off. Returns what the conversion didn't understand", &[("id", "a catalog entry", false), ("url", "an address", false), ("path", "a file", false), ("format", "native, turtle, owl-xml or jsonschema-osw (default: from the file)", false), ("mapping", "a mapping file (path or address) for url or path", false), ("accept_licence", "true: accept a licence that isn't permissive (no derivatives…)", false)], &["files", "network"]),
        spec("ontology.export", "Export an ontology pack", "An installed pack as OWL + SHACL in Turtle (mapache: terms for what neither says), written to a file or returned; not for packs whose licence forbids derivatives", &[("id", "pack id", true), ("path", "the file to write; default: the text is returned", false)], &["files"]),
        spec("ontology.remove", "Remove an ontology pack", "Remove an installed ontology pack", &[("id", "pack id", true)], &["files"]),
        spec("ontology.enable", "Turn an ontology pack on or off", "Check the data against a pack or not (kept for next time)", &[("id", "pack id", true), ("on", "true or false", true)], &["files"]),
        spec("ontology.generate", "Make an ontology pack", "Build a pack from the offline OSM wiki (\"wiki\") or the presets in use (\"presets\") and install it", &[("source", "\"wiki\" or \"presets\"", true)], &["files"]),
        spec("ontology.classify", "Classify with ontologies", "Which classes of each pack the objects belong to, and what doesn't fit", &[("ids", "list of ids (\"n1\", \"w-2\"); defaults to the selection", false), ("pack", "a pack id; default: the enabled packs", false)], &[]),
        spec("ontology.check", "Check against ontologies", "Check objects against packs: the issues, and per class how many objects there are, how many fit and the keys at fault", &[("scope", "\"all\" (default), \"changes\" or \"selection\"", false), ("ids", "with scope selection: list of ids; default the selection", false), ("packs", "pack ids; default: the enabled packs", false), ("limit", "issues listed at most (default 1000); the counts take in all", false)], &[]),
    ]
}

pub fn run(id: &str, p: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
    match id {
        "ontology.list" => installed_json().map(ActionOutput::value),
        "ontology.get" => {
            let id = str_param(p, "id")?;
            let (installed, _) = store::installed(&root()?);
            let pack = installed.into_iter().find(|(pk, _)| pk.id == id).map(|(pk, _)| pk).ok_or_else(|| format!("no ontology pack {id}"))?;
            serde_json::to_value(&pack).map(ActionOutput::value).map_err(|e| e.to_string())
        }
        "ontology.catalog" => catalog_json(p).map(ActionOutput::value),
        "ontology.install" => install(p),
        "ontology.export" => {
            let id = str_param(p, "id")?;
            let (installed, _) = store::installed(&root()?);
            let pack = installed.into_iter().find(|(pk, _)| pk.id == id).map(|(pk, _)| pk).ok_or_else(|| format!("no ontology pack {id}"))?;
            let ttl = crate::export::to_turtle(&pack)?;
            match p.get("path").and_then(Value::as_str) {
                Some(path) => {
                    mapache_io::atomic::write_bytes(std::path::Path::new(path), mapache_io::atomic::Keep::Durable, ttl.as_bytes())?;
                    Ok(ActionOutput::value(json!({ "path": path })))
                }
                None => Ok(ActionOutput::value(json!({ "text": ttl }))),
            }
        }
        "ontology.remove" => {
            store::remove(&root()?, str_param(p, "id")?)?;
            reload();
            Ok(ActionOutput::refresh(Value::Null))
        }
        "ontology.enable" => {
            let id = str_param(p, "id")?;
            let on = mapache_tools::bool_param(p, "on")?;
            let dir = root()?;
            if !store::installed(&dir).0.iter().any(|(pk, _)| pk.id == id) {
                return Err(format!("no ontology pack {id}"));
            }
            store::set_enabled(&dir, id, on)?;
            reload();
            Ok(ActionOutput::refresh(Value::Null))
        }
        "ontology.generate" => {
            let pack = match str_param(p, "source")? {
                "wiki" => generate::from_wiki(&mapache_editor::config::load_wiki_pack().ok_or("Download the OSM wiki for offline use first")?),
                "presets" => generate::from_presets(cx.presets),
                s => return Err(format!("unknown source \"{s}\" (use \"wiki\" or \"presets\")")),
            };
            let dir = root()?;
            store::install(&dir, &pack, &format!("generated:{}", str_param(p, "source")?), store::Extra::default())?;
            let on = store::enabled(&dir).contains(&pack.id);
            reload();
            let v = json!({ "id": pack.id, "classes": pack.classes.len(), "enabled": on });
            Ok(if on { ActionOutput::refresh(v) } else { ActionOutput::value(v) })
        }
        "ontology.classify" => classify_action(p, cx).map(ActionOutput::value),
        "ontology.check" => check_action(p, cx).map(ActionOutput::value),
        _ => Err(format!("unknown action: {id}")),
    }
}
