use std::collections::BTreeMap;

use mapache_presets as mp;
use serde::Deserialize;

use crate::pack::{Pack, Text, FORMAT};
use crate::presets::Field;

pub const ID: &str = "tag2link";

const REVISION: u32 = 1;

#[derive(Deserialize)]
struct Entry {
    key: String,
    url: String,
    source: String,
    rank: String,
}

pub fn import(version: &str, index_json: &str) -> Result<(Pack, usize), String> {
    let entries: Vec<Entry> = serde_json::from_str(index_json).map_err(|e| format!("index.json: {e}"))?;
    let named = entries.iter().map(|e| &e.key).collect::<std::collections::BTreeSet<_>>().len();
    let order = |e: &Entry| {
        let source = ["osmwiki:P8", "wikidata:P1630", "wikidata:P3303"].iter().position(|s| *s == e.source).unwrap_or(3);
        (e.rank != "preferred", source)
    };
    let mut best: BTreeMap<&str, &Entry> = BTreeMap::new();
    for e in &entries {
        let Some(key) = e.key.strip_prefix("Key:") else { continue };
        let scheme = e.url.split(':').next().unwrap_or_default();
        if e.rank == "deprecated" || !e.url.contains("$1") || !(e.url == "$1" || ["http", "https", "tel", "mailto"].contains(&scheme)) {
            continue;
        }
        if best.get(key).is_none_or(|b| order(e) < order(b)) {
            best.insert(key, e);
        }
    }
    let fields: Vec<Field> = best
        .into_iter()
        .map(|(key, e)| {
            let (kind, url_format) = match e.url.as_str() {
                "$1" => (Some(mp::FieldKind::Url), None),
                "tel:$1" => (Some(mp::FieldKind::Tel), None),
                "mailto:$1" => (Some(mp::FieldKind::Email), None),
                u => (None, Some(u.replace("$1", "{value}"))),
            };
            Field { id: key.to_string(), key: key.to_string(), kind, url_format, ..Default::default() }
        })
        .collect();
    let pack = Pack {
        format: FORMAT.to_string(),
        id: ID.to_string(),
        name: Text(BTreeMap::from([("en".to_string(), "Tag links (tag2link)".to_string()), ("es".to_string(), "Enlaces de etiquetas (tag2link)".to_string())])),
        description: Text(BTreeMap::from([
            ("en".to_string(), "Where a tag's value is seen on another site (a website, a Wikipedia article, an id in an outside service): the link under its value in the Tags table, as osm.org and JOSM make it".to_string()),
            ("es".to_string(), "Dónde se ve el valor de una etiqueta en otro sitio (una web, un artículo de Wikipedia, un id en un servicio externo): el enlace bajo su valor en la tabla de etiquetas, como lo hacen osm.org y JOSM".to_string()),
        ])),
        version: format!("{version}+{REVISION}"),
        licence: "ISC".to_string(),
        attribution: "tag2link contributors (Simon Legner), from the OSM wiki and Wikidata".to_string(),
        source: "https://github.com/JOSM/tag2link".to_string(),
        homepage: "https://github.com/JOSM/tag2link".to_string(),
        fields,
        ..Default::default()
    };
    pack.validate()?;
    Ok((pack, named))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/tag2link/");

    fn made() -> (Pack, usize) {
        let read = |f: &str| std::fs::read_to_string(format!("{DATA}{f}")).unwrap();
        let source = read("SOURCE.txt");
        let version = source.split_whitespace().nth(1).unwrap();
        import(version, &read("index.json")).unwrap()
    }

    #[test]
    fn tag2link_pack_is_up_to_date() {
        let (pack, named) = made();
        let text = crate::import_id::one_file(&pack).unwrap();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/tag2link/pack.json");
        if std::env::var_os("MAPACHE_UPDATE_TAG2LINK").is_some() {
            std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
            std::fs::write(path, &text).unwrap();
            eprintln!("{} of {named} keys linked", pack.fields.len());
        }
        assert!(std::fs::read_to_string(path).is_ok_and(|t| t == text), "packs/tag2link/pack.json is out of date: MAPACHE_UPDATE_TAG2LINK=1 cargo test -p mapache-packs tag2link");
        assert_eq!(Pack::parse(&text).unwrap(), pack);
    }

    #[test]
    fn one_link_per_key() {
        let (pack, _) = made();
        let field = |k: &str| pack.fields.iter().find(|f| f.key == k).map(|f| f.in_lang("en"));
        let web = field("contact:website").unwrap();
        assert_eq!(web.link("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(field("contact:phone").unwrap().link("+34 600 000 000").as_deref(), Some("tel:+34600000000"));
        assert_eq!(field("website").unwrap().url_format, None);
        let wp = field("wikipedia").unwrap();
        assert_eq!(wp.link("es:Puerta del Sol").as_deref(), Some("https://wikipedia.org/wiki/es:Puerta%20del%20Sol"));
        assert!(field("contact:instagram").unwrap().link("mapache").is_some_and(|u| u.starts_with("https://") && u.contains("mapache")));
        assert!(pack.fields.iter().all(|f| f.url_format.as_deref().is_none_or(|u| u.starts_with("http"))));
    }

    #[test]
    fn presets_fields_before_links() {
        let mut packs = crate::manage::bundled_presets("en");
        for _ in 0..2 {
            let idx = mp::PresetIndex::new(packs.clone());
            assert!(idx.value_field("panoramax").is_some_and(|f| f.pattern.is_some()), "iD's, with its pattern");
            assert!(idx.value_field("wikipedia").is_some_and(|f| f.url_format.as_deref() == Some("https://wikipedia.org/wiki/{value}")));
            assert!(idx.value_field("url").is_some_and(|f| f.kind == mp::FieldKind::Url));
            assert!(idx.value_field("contact:email").is_some_and(|f| f.kind == mp::FieldKind::Email));
            assert!(idx.value_field("contact:website").is_some_and(|f| f.link("example.com").is_some()));
            packs.reverse();
        }
        let without_id: Vec<_> = packs.into_iter().filter(|p| p.id != mp::BUILT_IN).collect();
        let idx = mp::PresetIndex::new(without_id);
        assert!(idx.value_field("url").is_some_and(|f| f.link("example.org").is_some()));
        assert!(idx.value_field("panoramax").is_none_or(|f| f.pattern.is_none()), "iD's off: no pattern");
    }
}
