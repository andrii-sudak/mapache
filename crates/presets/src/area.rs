use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[cfg(test)]
const LINE_KEYS: &[&str] = &["aerialway", "barrier", "highway", "footway", "railway", "junction", "type"];

const EXCEPTIONS: &[(&str, &str, bool)] = &[
    ("aerialway", "station", true),
    ("highway", "elevator", true),
    ("highway", "rest_area", true),
    ("highway", "services", true),
    ("public_transport", "platform", true),
    ("railway", "platform", true),
    ("railway", "roundhouse", true),
    ("railway", "station", true),
    ("railway", "traverser", true),
    ("railway", "turntable", true),
    ("railway", "wash", true),
    ("railway", "ventilation_shaft", true),
    ("waterway", "dam", true),
    ("amenity", "bicycle_parking", true),
    ("emergency", "yes", false),
    ("emergency", "no", false),
    ("emergency", "private", false),
    ("emergency", "designated", false),
    ("emergency", "destination", false),
    ("emergency", "official", false),
];

const LIFECYCLE: &[&str] = &["proposed", "planned", "construction", "disused", "abandoned", "was", "dismantled", "razed", "demolished", "destroyed", "removed", "intermittent"];

fn area_keys() -> &'static HashMap<String, HashSet<String>> {
    static K: OnceLock<HashMap<String, HashSet<String>>> = OnceLock::new();
    K.get_or_init(|| serde_json::from_str(include_str!("../data/area-keys.json")).expect("area-keys.json reads"))
}

#[cfg(test)]
fn from_presets(text: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    use serde::de::{Deserializer, MapAccess, Visitor};
    use serde::Deserialize;
    use std::collections::{BTreeMap, BTreeSet};

    struct Ordered(Vec<(String, String)>);

    impl<'de> Deserialize<'de> for Ordered {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = Ordered;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("an object of strings")
                }
                fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Ordered, A::Error> {
                    let mut out = Vec::new();
                    while let Some((k, v)) = m.next_entry::<String, String>()? {
                        out.push((k, v));
                    }
                    Ok(Ordered(out))
                }
            }
            d.deserialize_map(V)
        }
    }

    #[derive(Deserialize)]
    struct Raw {
        #[serde(default)]
        geometry: Vec<String>,
        tags: Option<Ordered>,
        #[serde(rename = "addTags")]
        add_tags: Option<Ordered>,
        replacement: Option<serde_json::Value>,
        #[serde(default)]
        suggestion: bool,
    }

    let raw: HashMap<String, Raw> = serde_json::from_str(text).expect("iD's presets");
    let presets: Vec<&Raw> = raw.values().filter(|p| !p.suggestion && p.replacement.is_none()).collect();
    let mut keys: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in &presets {
        let Some((key, _)) = p.tags.as_ref().and_then(|t| t.0.first()) else { continue };
        if !LINE_KEYS.contains(&key.as_str()) && p.geometry.iter().any(|g| g == "area") {
            keys.entry(key.clone()).or_default();
        }
    }
    for p in &presets {
        if !p.geometry.iter().any(|g| g == "line") {
            continue;
        }
        let add = p.add_tags.as_ref().or(p.tags.as_ref()).map(|t| t.0.as_slice()).unwrap_or(&[]);
        for (k, v) in add {
            if v != "*"
                && let Some(lines) = keys.get_mut(k)
            {
                lines.insert(v.clone());
            }
        }
    }
    keys
}

fn without_lifecycle(key: &str) -> &str {
    match key.split_once(':') {
        Some((pre, rest)) if LIFECYCLE.contains(&pre) => rest,
        _ => key,
    }
}

pub fn tag_suggesting_area<'a>(tags: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<(&'a str, &'a str)> {
    let tags: Vec<(&str, &str)> = tags.into_iter().collect();
    match tags.iter().find(|(k, _)| *k == "area").map(|(_, v)| *v) {
        Some("yes") => return Some(("area", "yes")),
        Some("no") => return None,
        _ => {}
    }
    let keys = area_keys();
    tags.into_iter().find(|&(real, v)| {
        let k = without_lifecycle(real);
        let exception = EXCEPTIONS.iter().find(|(ek, ev, _)| *ek == k && *ev == v).map(|e| e.2);
        exception != Some(false) && (keys.get(k).is_some_and(|lines| !lines.contains(v)) || exception == Some(true))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(tags: &[(&str, &str)]) -> bool {
        tag_suggesting_area(tags.iter().copied()).is_some()
    }

    #[test]
    fn as_id_decides() {
        for t in [[("building", "yes")], [("power", "substation")], [("waterway", "dock")], [("amenity", "parking")], [("playground", "sandpit")], [("railway", "platform")], [("disused:shop", "bakery")], [("area", "yes")]] {
            assert!(area(&t), "{t:?}");
        }
        for t in [[("natural", "tree_row")], [("natural", "cliff")], [("natural", "coastline")], [("man_made", "pier")], [("man_made", "embankment")], [("power", "line")], [("highway", "pedestrian")], [("barrier", "fence")], [("emergency", "yes")], [("name", "x")]] {
            assert!(!area(&t), "{t:?}");
        }
        assert!(!area(&[("building", "yes"), ("area", "no")]));
        assert!(area(&[("highway", "pedestrian"), ("area", "yes")]));
        assert_eq!(area_keys().len(), 53, "first tags in the order written, not sorted");
    }

    #[test]
    fn area_keys_are_up_to_date() {
        let keys = from_presets(include_str!("../data/id-tagging-schema/presets.min.json"));
        let mut text = String::from("{\n");
        for (i, (k, lines)) in keys.iter().enumerate() {
            let comma = if i + 1 < keys.len() { "," } else { "" };
            text.push_str(&format!("  {}: {}{comma}\n", serde_json::to_string(k).unwrap(), serde_json::to_string(lines).unwrap()));
        }
        text.push_str("}\n");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/area-keys.json");
        if std::env::var_os("MAPACHE_UPDATE_ID").is_some() {
            std::fs::write(path, &text).unwrap();
        }
        assert!(std::fs::read_to_string(path).is_ok_and(|t| t == text), "data/area-keys.json is out of date: MAPACHE_UPDATE_ID=1 cargo test -p mapache-presets area_keys");
    }
}
