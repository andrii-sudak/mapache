//! The module's actions (`analysis.*`): an area measured, and the
//! objects of a class lacking keys.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput};
use mapache_editor::ActionSpec;
use serde_json::{json, Map, Value};

use crate::{all_issues, ignored_by, in_bbox, measure, Summary};

fn spec(id: &str, name: &str, desc: &str, params: &[(&str, &str, bool)]) -> ActionSpec {
    let access = if id == "analysis.export" { vec!["files".into()] } else { Vec::new() };
    // Comparing reads an earlier export.
    let access_if = if id == "analysis.summary" { vec![("compare".into(), "files".into())] } else { Vec::new() };
    // The summary is an answer for scripts (the Analysis tab shows it).
    ActionSpec { access, access_if, scripts_only: id == "analysis.summary", ..ActionSpec::new(id, name, "Analysis", "gauge", desc, params) }
}

/// The objects an `area` param names: "all" (default), "selection", or
/// a box `[min_lat, min_lon, max_lat, max_lon]`.
fn area(p: &Value, ds: &DataSet, selection: &[Prim]) -> Result<Vec<Prim>, String> {
    match p.get("area") {
        None | Some(Value::Null) => Ok(measure::all(ds)),
        Some(Value::String(s)) if s == "all" => Ok(measure::all(ds)),
        Some(Value::String(s)) if s == "selection" => Ok(measure::objects(ds, selection.iter().copied())),
        Some(v @ Value::Array(_)) => Ok(in_bbox(ds, &mapache_editor::bbox(v)?)),
        Some(Value::Object(o)) if o.contains_key("inside") => {
            let id = o["inside"].as_str().ok_or("\"inside\" is an id such as \"r123\"")?;
            let oid: mapache_core::OsmId = id.parse()?;
            let a = ds.find(oid).filter(|&p| ds.is_live(p)).ok_or_else(|| format!("{id} does not exist"))?;
            if !crate::is_area(ds, a) {
                return Err(format!("{id} is not an area (a closed way, a multipolygon or a boundary relation)"));
            }
            Ok(crate::inside(ds, a))
        }
        Some(_) => Err("\"area\" is \"all\", \"selection\", [min_lat, min_lon, max_lat, max_lon] or {\"inside\": \"r123\"}".into()),
    }
}

fn ids(ds: &DataSet, v: &[Prim]) -> Vec<String> {
    ds.id_strings(v.iter().copied())
}

/// The grid a call asks for (`measure`, `zoom`, `pack`, `class`), if it
/// does.
fn grid_param(p: &Value, ds: &DataSet, objects: &[Prim], packs: &[std::sync::Arc<mapache_mod_ontology::Compiled>], cx: &ActionContext) -> Result<Option<crate::grid::Grid>, String> {
    let Some(m) = p.get("measure").and_then(Value::as_str) else { return Ok(None) };
    let measure = crate::grid::Measure::parse(m, p.get("pack").and_then(Value::as_str), p.get("class").and_then(Value::as_str), p.get("profile").and_then(Value::as_str)).ok_or_else(|| format!("unknown measure \"{m}\" (objects, problems, incomplete, unfit, untagged, age, editors, rating with pack and profile)"))?;
    let zoom = p.get("zoom").and_then(Value::as_u64).unwrap_or(16) as u8;
    let issues = if measure == crate::grid::Measure::Problems { all_issues(ds, packs) } else { Vec::new() };
    crate::grid::grid(ds, objects, zoom, measure, packs, &issues, |i| ignored_by(ds, cx.ignored, i)).map(Some)
}

/// A coverage rule from its params.
pub fn heuristic(p: &Value) -> Result<crate::coverage::Heuristic, String> {
    use crate::coverage::Heuristic as H;
    let within = |d: f64| p.get("within").and_then(Value::as_f64).unwrap_or(d);
    Ok(match mapache_editor::str_param(p, "heuristic")? {
        "empty_residential" => H::EmptyResidential,
        "buildings_without_address" => H::BuildingsWithoutAddress { within: within(50.0) },
        "streets_without_addresses" => H::StreetsWithoutAddresses { within: within(100.0) },
        "streets_without_sidewalks" => H::StreetsWithoutSidewalks,
        "reference" => H::Reference {
            layer: mapache_editor::u64_param(p, "layer")? as usize,
            query: mapache_editor::str_param(p, "query")?.to_string(),
            within: within(10.0),
        },
        h => return Err(format!("unknown heuristic \"{h}\" (empty_residential, buildings_without_address, streets_without_addresses, streets_without_sidewalks, reference)")),
    })
}

fn grid_json(g: &crate::grid::Grid) -> Value {
    json!({
        "zoom": g.zoom, "breaks": g.breaks,
        "cells": g.cells.iter().map(|c| json!({
            "tile": format!("{}/{}/{}", c.zoom, c.x, c.y),
            "bbox": c.bbox.swne(),
            "objects": c.objects, "value": c.value, "step": c.step, "behind": c.behind.len(),
        })).collect::<Vec<_>>(),
    })
}

/// The grid as polygons (GeoJSON, lon/lat), a cell's measures as its
/// properties.
fn geojson(g: &crate::grid::Grid) -> Value {
    json!({
        "type": "FeatureCollection",
        "features": g.cells.iter().map(|c| {
            let (a, b) = (c.bbox.min, c.bbox.max);
            json!({
                "type": "Feature",
                "properties": { "tile": format!("{}/{}/{}", c.zoom, c.x, c.y), "objects": c.objects, "value": c.value, "step": c.step, "behind": c.behind.len() },
                "geometry": { "type": "Polygon", "coordinates": [[[a.lon(), a.lat()], [b.lon(), a.lat()], [b.lon(), b.lat()], [a.lon(), b.lat()], [a.lon(), a.lat()]]] },
            })
        }).collect::<Vec<_>>(),
    })
}

/// A CSV field: quoted when it needs to be.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn grid_csv(g: &crate::grid::Grid) -> String {
    let mut out = String::from("tile,min_lat,min_lon,max_lat,max_lon,objects,value,step,behind\n");
    for c in &g.cells {
        let [s, w, n, e] = c.bbox.swne();
        out.push_str(&format!("{}/{}/{},{s},{w},{n},{e},{},{},{},{}\n", c.zoom, c.x, c.y, c.objects, c.value, c.step, c.behind.len()));
    }
    out
}

/// The summary's completeness as a table: a row per class and key.
fn summary_csv(s: &Summary) -> String {
    let mut out = String::from("pack,class,label,objects,complete,completeness,key,counts,have,missing\n");
    for r in &s.profiles {
        for k in &r.keys {
            out.push_str(&[field(&r.pack), field(&r.class), field(&r.label), r.objects.len().to_string(), r.complete.len().to_string(), format!("{:.3}", r.completeness), field(&k.key), k.counts.to_string(), k.have.to_string(), k.missing.len().to_string()].join(","));
            out.push('\n');
        }
    }
    out
}

fn summary_json(ds: &DataSet, s: &Summary) -> Value {
    json!({
        "measured_at": mapache_core::timestamp::format(mapache_core::timestamp::now()),
        "objects": s.objects,
        "untagged": s.untagged.len(),
        "with_problems": s.with_problems.len(),
        "issue_rate": (s.issue_rate() * 10.0).round() / 10.0,
        "issues": s.issues.iter().map(|r| json!({ "code": r.code, "severity": r.severity, "title": r.title, "count": r.count, "objects": r.objects.len() })).collect::<Vec<_>>(),
        "profiles": s.profiles.iter().map(|r| json!({
            "pack": r.pack, "class": r.class, "label": r.label, "objects": r.objects.len(), "complete": r.complete.len(),
            "completeness": (r.completeness * 1000.0).round() / 1000.0,
            "keys": r.keys.iter().map(|k| json!({ "key": k.key, "counts": k.counts, "have": k.have, "missing": k.missing.len() })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "age": { "median_days": s.age.median_days, "p90_days": s.age.p90_days, "unknown": s.age.unknown },
        "editors": s.editors,
        "untagged_ids": ids(ds, &s.untagged),
        "conformance": mapache_mod_ontology::actions::report_json(ds, &s.conformance, IDS_LIMIT),
    })
}

/// What one pack says of one object, for the objects' GeoJSON.
#[derive(Default)]
struct Said {
    classes: Vec<String>,
    unfit: bool,
    /// Keys lacking or with a value that doesn't fit; optional ones
    /// lacking in parentheses.
    keys: Vec<String>,
    levels: Vec<(String, u8, bool)>,
}

/// The objects any enabled pack says something about (a class, a key at
/// fault, a rating), as GeoJSON: each with its tags and, per pack, its
/// classes, whether it fits, its keys at fault and its level per profile
/// (`@<pack>:classes`, `@<pack>:fits`, `@<pack>:keys`,
/// `@<pack>:<profile>`, `@<pack>:<profile>:impassable`). From the
/// summary, so the file says what the Analysis tab does.
fn objects_geojson(ds: &DataSet, s: &Summary) -> Value {
    let mut by: std::collections::BTreeMap<Prim, std::collections::BTreeMap<&str, Said>> = Default::default();
    for c in &s.conformance.classes {
        for &q in &c.objects {
            let said = by.entry(q).or_default().entry(c.pack.as_str()).or_default();
            said.classes.push(c.class.clone());
            said.unfit |= c.unfit.contains(&q);
        }
        for (k, objs) in &c.keys {
            for &q in objs {
                let said = by.entry(q).or_default().entry(c.pack.as_str()).or_default();
                if !said.keys.contains(k) {
                    said.keys.push(k.clone());
                }
            }
        }
    }
    for r in &s.profiles {
        for k in &r.keys {
            let name = if k.counts { k.key.clone() } else { format!("({})", k.key) };
            for &q in &k.missing {
                let said = by.entry(q).or_default().entry(r.pack.as_str()).or_default();
                if !said.keys.contains(&k.key) && !said.keys.contains(&name) {
                    said.keys.push(name.clone());
                }
            }
        }
    }
    for r in &s.conformance.ratings {
        for (level, objs) in &r.levels {
            for &q in objs {
                by.entry(q).or_default().entry(r.pack.as_str()).or_default().levels.push((r.profile.clone(), *level, r.impassable.contains(&q)));
            }
        }
    }
    let prims: Vec<Prim> = by.keys().copied().collect();
    let mut fc = mapache_editor::geojson(ds, &prims);
    if let Some(features) = fc["features"].as_array_mut() {
        for f in features {
            let Some(q) = f["properties"]["@id"].as_str().and_then(|id| id.parse().ok()).and_then(|id| ds.find(id)) else { continue };
            let (Some(packs), Some(props)) = (by.get(&q), f["properties"].as_object_mut()) else { continue };
            for (pack, said) in packs {
                if !said.classes.is_empty() {
                    props.insert(format!("@{pack}:classes"), json!(said.classes.join(";")));
                    props.insert(format!("@{pack}:fits"), json!(!said.unfit));
                }
                if !said.keys.is_empty() {
                    props.insert(format!("@{pack}:keys"), json!(said.keys.join(";")));
                }
                for (profile, level, impassable) in &said.levels {
                    props.insert(format!("@{pack}:{profile}"), json!(level));
                    if *impassable {
                        props.insert(format!("@{pack}:{profile}:impassable"), json!(true));
                    }
                }
            }
        }
    }
    fc
}

/// Ids listed per quality element at most (the counts take in all).
const IDS_LIMIT: usize = 1000;

pub fn specs() -> Vec<ActionSpec> {
    vec![
        spec("analysis.summary", "Analyse the data", "Measure an area: objects, issues by code (the whole data checked), objects with problems, each ontology class's completeness and key coverage, untagged ways and relations, age, editors", &[("area", "\"all\" (default), \"selection\", [min_lat, min_lon, max_lat, max_lon] or {\"inside\": an area's id, such as a boundary relation's}", false), ("issues", "false: leave the validator's issues out (faster)", false), ("compare", "the path of an earlier JSON export of the same area: adds \"compared\", what changed since (each count's change; per class and check those that changed)", false)]),
        spec("analysis.grid", "Analysis grid", "One measure per map tile (z15–z17) for the map's grid: each non-empty tile's z/x/y, box, objects, value and step 0–4 (darker: more to do)", &[("measure", "objects, problems, incomplete, unfit, untagged, age, editors or rating (the share of the objects a profile rates that it finds unfavorable or worse, level 2 up, or can't pass)", true), ("zoom", "15, 16 (default) or 17", false), ("pack", "with incomplete or unfit: one pack's classes; with rating: the pack", false), ("class", "with incomplete or unfit: one class", false), ("profile", "with rating: the pack's profile (wheelchair…)", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.export", "Export the analysis", "Write the measures of an area to a file: json (the summary, and the grid with measure), csv (the grid with measure, else completeness per class and key) or geojson (with measure the grid's cells as polygons, else the objects any enabled pack says something about, each with its tags and per pack its classes, whether it fits, its keys at fault and its level per profile: @<pack>:classes, @<pack>:fits, @<pack>:keys, @<pack>:<profile>)", &[("path", "the file to write", true), ("format", "json, csv or geojson (default: from the file's extension)", false), ("measure", "for the grid: objects, problems, incomplete, unfit, untagged, age, editors or rating", false), ("zoom", "15, 16 (default) or 17", false), ("pack", "with incomplete or unfit: one pack; with rating: the pack", false), ("class", "with incomplete or unfit: one class", false), ("profile", "with rating: the pack's profile", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.coverage", "Coverage gaps", "Places where something is probably not mapped yet, to check (never issues): residential areas without buildings, buildings without an address near a named street, named streets without addresses near, streets with a side without sidewalk information (no sidewalk tag for it, no sidewalk drawn along it), or a reference layer's features with no matching OSM object near", &[("heuristic", "empty_residential, buildings_without_address, streets_without_addresses, streets_without_sidewalks or reference", true), ("within", "metres (defaults 50, 100, 10)", false), ("layer", "reference: the reference layer's index", false), ("query", "reference: the OSM objects that answer a feature (search syntax: building, highway…)", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.missing", "Objects missing keys", "Ids of an ontology class's objects lacking a key (or any key they should carry)", &[("pack", "pack id", true), ("class", "class id", true), ("key", "a key of the class; default: any that counts", false), ("area", "as analysis.summary's", false)]),
    ]
}

pub fn run(id: &str, p: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
    let ds = cx.ds.ok_or("Open or create a layer first")?;
    let objects = area(p, ds, cx.selection)?;
    let packs = mapache_mod_ontology::enabled();
    match id {
        "analysis.summary" => {
            let issues = if p.get("issues").and_then(Value::as_bool) == Some(false) { Vec::new() } else { all_issues(ds, &packs) };
            let s = measure::summary(ds, &objects, &packs, &issues, |i| ignored_by(ds, cx.ignored, i));
            let mut v = summary_json(ds, &s);
            if let Some(path) = p.get("compare").and_then(Value::as_str) {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
                let before = crate::compare::Figures::read(&text)?;
                v["compared"] = crate::compare::compare(&crate::compare::Figures::of(&s), &before);
            }
            Ok(ActionOutput::value(v))
        }
        "analysis.grid" => {
            let g = grid_param(p, ds, &objects, &packs, cx)?.ok_or("missing \"measure\"")?;
            Ok(ActionOutput::value(grid_json(&g)))
        }
        "analysis.coverage" => {
            let h = heuristic(p)?;
            let found = crate::coverage::find(ds, &objects, &h, cx.references)?;
            Ok(ActionOutput::value(json!({
                "count": found.len(),
                "places": found.iter().map(|c| json!({
                    "at": [c.at.lat(), c.at.lon()],
                    "bbox": c.bbox.swne(),
                    "ids": ids(ds, &c.prims),
                    "feature": c.feature.map(|(l, f)| json!({ "layer": l, "feature": f })),
                })).collect::<Vec<_>>(),
            })))
        }
        "analysis.export" => {
            let path = mapache_editor::str_param(p, "path")?;
            let format = p.get("format").and_then(Value::as_str).unwrap_or_else(|| if path.ends_with(".csv") { "csv" } else if path.ends_with(".geojson") { "geojson" } else { "json" });
            let grid = grid_param(p, ds, &objects, &packs, cx)?;
            let text = match (format, &grid) {
                ("geojson", Some(g)) => serde_json::to_string_pretty(&geojson(g)).map_err(|e| e.to_string())?,
                ("geojson", None) => {
                    let s = measure::summary(ds, &objects, &packs, &[], |_| false);
                    let fc = objects_geojson(ds, &s);
                    if fc["features"].as_array().is_none_or(Vec::is_empty) {
                        return Err("no enabled ontology pack says anything about these objects".into());
                    }
                    serde_json::to_string_pretty(&fc).map_err(|e| e.to_string())?
                }
                ("csv", Some(g)) => grid_csv(g),
                ("csv", None) => {
                    let s = measure::summary(ds, &objects, &packs, &all_issues(ds, &packs), |i| ignored_by(ds, cx.ignored, i));
                    summary_csv(&s)
                }
                ("json", g) => {
                    let s = measure::summary(ds, &objects, &packs, &all_issues(ds, &packs), |i| ignored_by(ds, cx.ignored, i));
                    let mut v = summary_json(ds, &s);
                    if let Some(g) = g {
                        v["grid"] = grid_json(g);
                    }
                    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
                }
                (f, _) => return Err(format!("unknown format \"{f}\" (json, csv, geojson)")),
            };
            mapache_io::atomic::write_bytes(std::path::Path::new(path), mapache_io::atomic::Keep::Durable, text.as_bytes())?;
            Ok(ActionOutput::value(json!({ "path": path, "format": format })))
        }
        "analysis.missing" => {
            let pack = mapache_editor::str_param(p, "pack")?;
            let class = mapache_editor::str_param(p, "class")?;
            let c = packs.iter().find(|c| c.id() == pack).ok_or_else(|| format!("no enabled ontology pack {pack}"))?;
            let v = measure::missing(ds, &objects, c, class, p.get("key").and_then(Value::as_str))?;
            let mut out = Map::new();
            out.insert("ids".into(), json!(ids(ds, &v)));
            out.insert("count".into(), json!(v.len()));
            Ok(ActionOutput::value(Value::Object(out)))
        }
        _ => Err(format!("unknown action: {id}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};

    #[test]
    fn objects_with_what_packs_say() {
        let pack = mapache_mod_ontology::Pack::parse(r#"{"format":"mapache-ontology/1","id":"p","name":"P","classes":[{"id":"shop","match":["shop"],"properties":{"name":{"need":"required"}}}],
          "assessments":{"profiles":[{"id":"wheelchair","label":"Wheelchair"}],"rules":[{"id":"step","when":["step=yes"],"effects":{"wheelchair":{"level":4,"impassable":true}}}]}}"#).unwrap();
        let packs = [std::sync::Arc::new(mapache_mod_ontology::Compiled::new(pack))];
        let mut ds = DataSet::new();
        let node = |ds: &mut DataSet, id, tags: &[(&str, &str)]| {
            let t = ds.make_tags(tags.iter().copied());
            Prim::Node(ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(40.0, -3.0)))
        };
        let bare = node(&mut ds, 1, &[("shop", "bakery"), ("step", "yes")]);
        let named = node(&mut ds, 2, &[("shop", "bakery"), ("name", "Pan")]);
        node(&mut ds, 3, &[("amenity", "bench")]);
        ds.finish_load();
        let s = measure::summary(&ds, &measure::all(&ds), &packs, &[], |_| false);
        let fc = objects_geojson(&ds, &s);
        let f = fc["features"].as_array().unwrap();
        assert_eq!(f.len(), 2, "the bench: nothing said");
        let props = |p: Prim| f.iter().find(|x| x["properties"]["@id"] == ds.osm_id(p).to_string()).unwrap()["properties"].clone();
        let b = props(bare);
        assert_eq!((b["@p:classes"].as_str(), b["@p:fits"].as_bool(), b["@p:keys"].as_str()), (Some("shop"), Some(false), Some("name")));
        assert_eq!((b["@p:wheelchair"].as_u64(), b["@p:wheelchair:impassable"].as_bool()), (Some(4), Some(true)));
        assert_eq!(b["shop"], "bakery", "its tags too");
        let n = props(named);
        assert_eq!((n["@p:fits"].as_bool(), n.get("@p:keys")), (Some(true), None));
    }

    #[test]
    fn a_summary_compared_with_its_own_export_changed_nothing() {
        let pack = mapache_mod_ontology::Pack::parse(r#"{"format":"mapache-ontology/1","id":"p","name":"P","classes":[{"id":"shop","match":["shop"],"properties":{"name":{"need":"required"},"opening_hours":{"need":"expected"}}}]}"#).unwrap();
        let packs = [std::sync::Arc::new(mapache_mod_ontology::Compiled::new(pack))];
        let mut ds = DataSet::new();
        for (id, name) in [(1, None), (2, Some("Pan"))] {
            let t = ds.make_tags([("shop", "bakery")].into_iter().chain(name.map(|n| ("name", n))));
            ds.load_node(Meta { id, version: 1, ..Default::default() }, t, LatLon::from_degrees(40.0, -3.0));
        }
        ds.finish_load();
        let issues = all_issues(&ds, &packs);
        let s = measure::summary(&ds, &measure::all(&ds), &packs, &issues, |_| false);
        let text = summary_json(&ds, &s).to_string();
        let before = crate::compare::Figures::read(&text).unwrap();
        assert!(before.measured_at.is_some());
        let now = crate::compare::Figures::of(&s);
        assert_eq!((before.objects, before.with_problems, &before.issues), (now.objects, now.with_problems, &now.issues));
        assert_eq!(before.classes.keys().collect::<Vec<_>>(), now.classes.keys().collect::<Vec<_>>());
        let d = crate::compare::compare(&now, &before);
        assert_eq!((d["objects"].as_i64(), d["with_problems"].as_i64()), (Some(0), Some(0)));
        assert!(d["classes"].as_array().unwrap().iter().all(|c| c["objects"] == 0 && c["unfit"] == 0 && c["incomplete"] == 0), "{d}");
        assert_eq!(d["issues"], json!({}));
    }
}
