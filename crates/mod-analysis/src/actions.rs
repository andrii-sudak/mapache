//! The module's actions (`analysis.*`): an area measured, and the
//! objects of a class lacking keys.

use mapache_core::{DataSet, Prim};
use mapache_editor::module::{ActionContext, ActionOutput};
use mapache_editor::ActionSpec;
use serde_json::{json, Map, Value};

use crate::{all_issues, ignored_by, in_bbox, measure, Summary};

fn spec(id: &str, name: &str, desc: &str, params: &[(&str, &str, bool)]) -> ActionSpec {
    let access = if id == "analysis.export" { vec!["files".into()] } else { Vec::new() };
    // The summary is an answer for scripts (the Analysis tab shows it).
    ActionSpec { access, scripts_only: id == "analysis.summary", ..ActionSpec::new(id, name, "Analysis", "gauge", desc, params) }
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
    let measure = crate::grid::Measure::parse(m, p.get("pack").and_then(Value::as_str), p.get("class").and_then(Value::as_str)).ok_or_else(|| format!("unknown measure \"{m}\" (objects, problems, incomplete, untagged, age, editors)"))?;
    let zoom = p.get("zoom").and_then(Value::as_u64).unwrap_or(16) as u8;
    let issues = if measure == crate::grid::Measure::Problems { all_issues(ds) } else { Vec::new() };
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
        "reference" => H::Reference {
            layer: mapache_editor::u64_param(p, "layer")? as usize,
            query: mapache_editor::str_param(p, "query")?.to_string(),
            within: within(10.0),
        },
        h => return Err(format!("unknown heuristic \"{h}\" (empty_residential, buildings_without_address, streets_without_addresses, reference)")),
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
    })
}

pub fn specs() -> Vec<ActionSpec> {
    vec![
        spec("analysis.summary", "Analyse the data", "Measure an area: objects, issues by code (the whole data checked), objects with problems, each ontology class's completeness and key coverage, untagged ways and relations, age, editors", &[("area", "\"all\" (default), \"selection\", [min_lat, min_lon, max_lat, max_lon] or {\"inside\": an area's id, such as a boundary relation's}", false), ("issues", "false: leave the validator's issues out (faster)", false)]),
        spec("analysis.grid", "Analysis grid", "One measure per map tile (z15–z17) for the map's grid: each non-empty tile's z/x/y, box, objects, value and step 0–4 (darker: more to do)", &[("measure", "objects, problems, incomplete, untagged, age or editors", true), ("zoom", "15, 16 (default) or 17", false), ("pack", "with incomplete: one pack's classes", false), ("class", "with incomplete: one class", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.export", "Export the analysis", "Write the measures of an area to a file: json (the summary, and the grid with measure), csv (the grid with measure, else completeness per class and key) or geojson (the grid's cells as polygons; needs measure)", &[("path", "the file to write", true), ("format", "json, csv or geojson (default: from the file's extension)", false), ("measure", "for the grid: objects, problems, incomplete, untagged, age or editors", false), ("zoom", "15, 16 (default) or 17", false), ("pack", "with incomplete: one pack", false), ("class", "with incomplete: one class", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.coverage", "Coverage gaps", "Places where something is probably not mapped yet, to check (never issues): residential areas without buildings, buildings without an address near a named street, named streets without addresses near, or a reference layer's features with no matching OSM object near", &[("heuristic", "empty_residential, buildings_without_address, streets_without_addresses or reference", true), ("within", "metres (defaults 50, 100, 10)", false), ("layer", "reference: the reference layer's index", false), ("query", "reference: the OSM objects that answer a feature (search syntax: building, highway…)", false), ("area", "as analysis.summary's", false)]),
        spec("analysis.missing", "Objects missing keys", "Ids of an ontology class's objects lacking a key (or any key they should carry)", &[("pack", "pack id", true), ("class", "class id", true), ("key", "a key of the class; default: any that counts", false), ("area", "as analysis.summary's", false)]),
    ]
}

pub fn run(id: &str, p: &Value, cx: &ActionContext) -> Result<ActionOutput, String> {
    let ds = cx.ds.ok_or("Open or create a layer first")?;
    let objects = area(p, ds, cx.selection)?;
    let packs = mapache_mod_ontology::enabled();
    match id {
        "analysis.summary" => {
            let issues = if p.get("issues").and_then(Value::as_bool) == Some(false) { Vec::new() } else { all_issues(ds) };
            let s = measure::summary(ds, &objects, &packs, &issues, |i| ignored_by(ds, cx.ignored, i));
            Ok(ActionOutput::value(summary_json(ds, &s)))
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
                ("geojson", None) => return Err("a GeoJSON export is the grid: give \"measure\"".into()),
                ("csv", Some(g)) => grid_csv(g),
                ("csv", None) => {
                    let s = measure::summary(ds, &objects, &packs, &all_issues(ds), |i| ignored_by(ds, cx.ignored, i));
                    summary_csv(&s)
                }
                ("json", g) => {
                    let s = measure::summary(ds, &objects, &packs, &all_issues(ds), |i| ignored_by(ds, cx.ignored, i));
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
