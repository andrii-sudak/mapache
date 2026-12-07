use std::collections::BTreeMap;

use mapache_presets as mp;

use crate::pack::{Pack, Text, FORMAT};

pub fn is_josm_presets(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    t.starts_with('<') && t.contains("<presets")
}

pub fn import(xml: &str, id: &str) -> Result<(Pack, Vec<String>), String> {
    let en = mp::josm::import(xml, id, "en")?;
    let langs = mp::josm::languages(xml)?;
    let others: Vec<(&str, mp::Pack)> = langs.iter().filter(|l| *l != "en").map(|l| mp::josm::import(xml, id, l).map(|i| (l.as_str(), i.pack))).collect::<Result<_, _>>()?;
    let (fields, presets) = crate::presets::from_languages(&en.pack, &others);
    let text = |of: &dyn Fn(&mp::Pack) -> &str| {
        let first = of(&en.pack);
        let mut m = BTreeMap::new();
        if !first.is_empty() {
            m.insert("en".to_string(), first.to_string());
        }
        for (l, p) in &others {
            if !of(p).is_empty() && of(p) != first {
                m.insert(l.to_string(), of(p).to_string());
            }
        }
        Text(m)
    };
    let mut report = Vec::new();
    if en.skipped > 0 {
        report.push(format!("{} items with nothing to recognise objects by (no <key>) left out", en.skipped));
    }
    report.push("icons, values_from, links and layout elements aren't kept".to_string());
    let pack = Pack {
        format: FORMAT.to_string(),
        id: id.to_string(),
        name: text(&|p| &p.name),
        description: text(&|p| &p.description),
        version: if en.pack.version.is_empty() { "1".to_string() } else { en.pack.version.clone() },
        fields,
        presets,
        ..Default::default()
    };
    pack.validate()?;
    Ok((pack, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<presets xmlns="http://josm.openstreetmap.de/tagging-preset-1.0" shortdescription="Town" es.shortdescription="Pueblo" version="3">
  <group name="Street furniture" es.name="Mobiliario">
    <item name="Bench" es.name="Banca" type="node">
      <key key="amenity" value="bench"/>
      <combo key="material" text="Material" es.text="Material" values="wood,metal" display_values="Wood,Metal" es.display_values="Madera,Metal"/>
    </item>
    <item name="No key"/>
  </group>
</presets>"#;

    #[test]
    fn a_josm_file_in_its_languages() {
        assert!(is_josm_presets(XML) && !is_josm_presets("{}"));
        let (pack, report) = import(XML, "town").unwrap();
        assert_eq!(pack.name.get("es"), Some("Pueblo"));
        assert_eq!(pack.version, "3");
        let bench = &pack.presets[0];
        assert_eq!(bench.id, "josm/town/street_furniture/bench");
        assert_eq!((bench.name.get("en"), bench.name.get("es")), (Some("Bench"), Some("Banca")));
        let material = pack.fields.iter().find(|f| f.key == "material").unwrap();
        assert_eq!(material.option_labels["wood"].get("es"), Some("Madera"));
        assert!(report[0].starts_with("1 items"));
        let es = crate::presets::presets_in(&pack, "es").unwrap();
        assert_eq!(es.presets[0].name, "Banca");
        assert_eq!(es.presets[0].terms, ["mobiliario", "street furniture"]);
    }
}
