//! Tags written as a JSON object (`{"highway": "residential"}`), as
//! scripts, the OSM API's JSON answers and bundled data give them.

use serde_json::Value;

/// The text values of a JSON object as (key, value) pairs, in its order;
/// values that aren't text are left out, as is anything not an object.
pub fn string_pairs(v: &Value) -> Vec<(String, String)> {
    v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn text_values_only() {
        let v = serde_json::json!({ "name": "Sol", "levels": 3, "shop": "bakery" });
        let mut got = super::string_pairs(&v);
        got.sort();
        assert_eq!(got, [("name".to_string(), "Sol".to_string()), ("shop".to_string(), "bakery".to_string())]);
        assert!(super::string_pairs(&serde_json::json!([1])).is_empty());
    }
}
