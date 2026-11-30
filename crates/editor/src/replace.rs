//! Find and replace in tags, with regular expressions: in values (of the
//! keys a pattern matches), or in keys (renaming them). Actions
//! `tag.replace` (one undo step) and `tag.replace_preview` (what it would
//! change).

use mapache_core::{DataSet, Prim};
use regex::Regex;
use serde_json::{json, Value};

/// What to replace.
pub struct Replace {
    /// Only tags whose key matches this whole (values mode).
    pub key: Option<Regex>,
    pub find: Regex,
    /// With $1, ${name} for groups.
    pub replace: String,
    /// Rename keys instead of changing values.
    pub keys: bool,
}

impl Replace {
    pub fn from_params(p: &Value) -> Result<Replace, String> {
        let text = |k: &str| p.get(k).and_then(Value::as_str);
        let find = text("find").filter(|s| !s.is_empty()).ok_or("missing \"find\" (a regular expression)")?;
        let find = Regex::new(find).map_err(|e| bad("Find", &e))?;
        let key = match text("key").map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) => Some(Regex::new(&format!("^(?:{k})$")).map_err(|e| bad("Keys", &e))?),
            None => None,
        };
        let replace = text("replace").ok_or("missing \"replace\" (\"\" to remove what matches)")?.to_string();
        Ok(Replace { key, find, replace, keys: p.get("keys").and_then(Value::as_bool).unwrap_or(false) })
    }
}

/// A pattern that doesn't parse, in a line: which field, and why (the
/// regex crate's own reason, without its drawing of the pattern).
fn bad(field: &str, e: &regex::Error) -> String {
    let text = e.to_string();
    let why = text.lines().rev().find_map(|l| l.trim().strip_prefix("error: ")).unwrap_or("too big").to_string();
    if field == "Find" {
        format!("Find: not a valid regular expression ({why})")
    } else {
        format!("Keys: not a valid regular expression ({why})")
    }
}

/// One object's tag changes ((key, new value or None to remove)), and
/// what to show of them.
pub struct Plan {
    pub objects: Vec<(Prim, Vec<(String, Option<String>)>)>,
    /// {id, key, from, to} per changed tag (to: null when removed).
    pub changes: Vec<Value>,
    /// Keys not renamed: the object has the new key with another value.
    pub conflicts: Vec<Value>,
}

pub fn plan(ds: &DataSet, prims: &[Prim], r: &Replace) -> Plan {
    let mut out = Plan { objects: Vec::new(), changes: Vec::new(), conflicts: Vec::new() };
    for &p in prims {
        if !ds.is_live(p) {
            continue;
        }
        let id = ds.osm_id(p).to_string();
        let tags: Vec<(String, String)> = ds.tag_vec(p);
        let mut edits: Vec<(String, Option<String>)> = Vec::new();
        // Keys mode: each key's new name, to catch two keys renamed onto
        // one (name:en, name:es → name) with different values.
        let renamed: Vec<(&String, String)> = if r.keys { tags.iter().map(|(k, v)| (v, r.find.replace_all(k, r.replace.as_str()).trim().to_string())).collect() } else { Vec::new() };
        for (i, (k, v)) in tags.iter().enumerate() {
            if r.keys {
                let nk = renamed[i].1.clone();
                if nk == *k {
                    continue;
                }
                if nk.is_empty() {
                    edits.push((k.clone(), None));
                    out.changes.push(json!({ "id": id, "key": k, "from": k, "to": null }));
                    continue;
                }
                // The new key already there with another value (and not
                // itself renamed away): left alone.
                let taken = tags.iter().any(|(k2, v2)| *k2 == nk && v2 != v && r.find.replace_all(k2, r.replace.as_str()) == k2.as_str());
                // Another key renamed onto it with another value: neither
                // wins, so both are left alone.
                let clash = renamed.iter().zip(&tags).any(|((v2, nk2), (k2, _))| k2 != k && *nk2 == nk && *v2 != v);
                if taken || clash {
                    out.conflicts.push(json!({ "id": id, "key": k, "to": nk }));
                    continue;
                }
                edits.push((k.clone(), None));
                edits.push((nk.clone(), Some(v.clone())));
                out.changes.push(json!({ "id": id, "key": k, "from": k, "to": nk }));
            } else {
                if r.key.as_ref().is_some_and(|kr| !kr.is_match(k)) {
                    continue;
                }
                let nv = r.find.replace_all(v, r.replace.as_str()).trim().to_string();
                if nv == *v {
                    continue;
                }
                // An empty value isn't a value in OSM: the tag goes.
                let to = (!nv.is_empty()).then_some(nv);
                out.changes.push(json!({ "id": id, "key": k, "from": v, "to": to }));
                edits.push((k.clone(), to));
            }
        }
        if !edits.is_empty() {
            // Removals first, so a rename onto a key just freed holds.
            edits.sort_by_key(|(_, v)| v.is_some());
            out.objects.push((p, edits));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta};

    fn ds() -> (DataSet, Vec<Prim>) {
        let mut ds = DataSet::new();
        let mut v = Vec::new();
        for (i, tags) in [vec![("highway", "residential"), ("name", "C/ Mayor")], vec![("shop", "bakery"), ("name", "C/ no"), ("disused:amenity", "pub")], vec![("amenity", "pub"), ("disused:amenity", "cafe")]].into_iter().enumerate() {
            let t = ds.make_tags(tags);
            v.push(Prim::Node(ds.load_node(Meta { id: i as i64 + 1, version: 1, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0))));
        }
        ds.finish_load();
        (ds, v)
    }

    #[test]
    fn values_of_matching_keys() {
        let (ds, all) = ds();
        let r = Replace::from_params(&json!({ "key": "name", "find": "^C/\\s*", "replace": "Calle " })).unwrap();
        let p = plan(&ds, &all, &r);
        assert_eq!(p.objects.len(), 2);
        assert_eq!(p.changes[0]["to"], "Calle Mayor");
        // Emptied values go.
        let r = Replace::from_params(&json!({ "key": "name", "find": ".*", "replace": "" })).unwrap();
        assert!(plan(&ds, &all, &r).changes.iter().all(|c| c["to"].is_null()));
        let e = Replace::from_params(&json!({ "find": "(", "replace": "" })).err().unwrap();
        assert_eq!(e, "Find: not a valid regular expression (unclosed group)");
    }

    #[test]
    fn keys_renamed_unless_taken() {
        let (ds, all) = ds();
        let r = Replace::from_params(&json!({ "keys": true, "find": "^disused:", "replace": "" })).unwrap();
        let p = plan(&ds, &all, &r);
        // n2 gets amenity=pub; n3 already has amenity=pub, cafe would clash.
        assert_eq!(p.objects.len(), 1);
        assert_eq!(p.conflicts.len(), 1);
        assert_eq!(p.conflicts[0]["id"], "n3");
    }

    #[test]
    fn two_keys_renamed_onto_one() {
        let mut ds = DataSet::new();
        let mut all = Vec::new();
        for (i, tags) in [vec![("name:en", "Bridge St"), ("name:es", "Calle Puente")], vec![("name:en", "Park"), ("name:fr", "Park")]].into_iter().enumerate() {
            let t = ds.make_tags(tags);
            all.push(Prim::Node(ds.load_node(Meta { id: i as i64 + 1, version: 1, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0))));
        }
        ds.finish_load();
        let r = Replace::from_params(&json!({ "keys": true, "find": "^name:..$", "replace": "name" })).unwrap();
        let p = plan(&ds, &all, &r);
        // n1: two values for one key, neither kept; n2: the same value.
        let ids: Vec<&Value> = p.conflicts.iter().map(|c| &c["id"]).collect();
        assert_eq!(ids, ["n1", "n1"]);
        assert_eq!(p.objects.len(), 1);
        assert_eq!(p.objects[0].1, [("name:en".to_string(), None), ("name:fr".to_string(), None), ("name".to_string(), Some("Park".to_string())), ("name".to_string(), Some("Park".to_string()))]);
    }
}
