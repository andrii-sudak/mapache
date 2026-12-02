//! JOSM tagging presets (`<presets>` XML, the format of JOSM's own
//! defaultpresets.xml and of the presets on its wiki) as a Mapache pack.
//!
//! Read: groups (their names become search terms), items with their
//! geometries (`type`), identifying `<key>`s, fields (`text`, `combo`,
//! `multiselect`, `check`; values, display values and `<list_entry>`s),
//! `<optional>` fields (offered as "more fields"), `<roles>`, chunks
//! (`<chunk id>` + `<reference ref>`), and translated names and labels
//! (`es.name`, `es.text`…). Not read: icons (JOSM image paths), `values_from`
//! (Java code), links and layout elements (`label`, `space`, separators).

use std::collections::BTreeMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::{Field, FieldKind, Geometry, Pack, Preset, Role};

/// An XML element, read whole: presets files are small.
#[derive(Clone, Debug)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<El>,
}

impl El {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
    }

    /// An attribute in `lang` (`es.text`) if the file has it, else as is.
    fn text(&self, k: &str, lang: &str) -> Option<&str> {
        self.attr(&format!("{lang}.{k}")).or_else(|| self.attr(k)).filter(|s| !s.is_empty())
    }
}

fn parse(xml: &str) -> Result<El, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<El> = vec![El { name: String::new(), attrs: vec![], kids: vec![] }];
    loop {
        let ev = reader.read_event().map_err(|e| format!("XML error at byte {}: {e}", reader.buffer_position()))?;
        let (e, empty) = match &ev {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(_) => {
                let done = stack.pop().ok_or("unbalanced XML")?;
                stack.last_mut().ok_or("unbalanced XML")?.kids.push(done);
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let name = e.local_name().as_ref().to_string();
        let mut attrs = Vec::new();
        for a in e.attributes().with_checks(false) {
            let a = a.map_err(|e| e.to_string())?;
            let k = a.key.as_ref().to_string();
            let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|e| e.to_string())?.into_owned();
            attrs.push((k, v));
        }
        let el = El { name, attrs, kids: vec![] };
        if empty {
            stack.last_mut().ok_or("unbalanced XML")?.kids.push(el);
        } else {
            stack.push(el);
        }
    }
    let root = stack.pop().ok_or("empty XML")?;
    root.kids.into_iter().find(|k| k.name == "presets").ok_or_else(|| "not a JOSM presets file (no <presets>)".to_string())
}

/// What a file turned into: the pack, and how many items had nothing to
/// recognise objects by (no `<key>`), left out.
pub struct Imported {
    pub pack: Pack,
    pub skipped: usize,
}

/// A JOSM presets file as a pack with id `id`; names and labels in `lang`
/// where the file translates them.
pub fn import(xml: &str, id: &str, lang: &str) -> Result<Imported, String> {
    let root = parse(xml)?;
    let mut chunks: BTreeMap<String, El> = BTreeMap::new();
    collect_chunks(&root, &mut chunks);
    let name = root.text("shortdescription", lang).unwrap_or(id).to_string();
    let mut b = Builder { id: id.to_string(), lang: lang.to_string(), chunks, fields: BTreeMap::new(), presets: Vec::new(), skipped: 0 };
    b.walk(&root, &[]);
    if b.presets.is_empty() {
        return Err("no presets in the file".into());
    }
    Ok(Imported {
        pack: Pack {
            id: id.to_string(),
            name,
            version: root.attr("version").unwrap_or("").to_string(),
            description: root.text("description", lang).unwrap_or("").to_string(),
            fields: b.fields,
            presets: b.presets,
        },
        skipped: b.skipped,
    })
}

fn collect_chunks(e: &El, out: &mut BTreeMap<String, El>) {
    for k in &e.kids {
        if k.name == "chunk" {
            if let Some(id) = k.attr("id") {
                out.insert(id.to_string(), k.clone());
            }
        } else {
            collect_chunks(k, out);
        }
    }
}

struct Builder {
    id: String,
    lang: String,
    chunks: BTreeMap<String, El>,
    fields: BTreeMap<String, Field>,
    presets: Vec<Preset>,
    skipped: usize,
}

/// What an item's elements add up to.
#[derive(Default)]
struct Parts {
    tags: BTreeMap<String, String>,
    fields: Vec<String>,
    more: Vec<String>,
    roles: Vec<Role>,
}

impl Builder {
    fn walk(&mut self, e: &El, groups: &[String]) {
        for k in &e.kids {
            match k.name.as_str() {
                "group" => {
                    let mut g = groups.to_vec();
                    g.extend(k.text("name", &self.lang).map(str::to_string));
                    self.walk(k, &g);
                }
                "item" => self.item(k, groups),
                _ => {}
            }
        }
    }

    fn item(&mut self, e: &El, groups: &[String]) {
        let Some(name) = e.text("name", &self.lang).map(str::to_string) else { return };
        let mut parts = Parts::default();
        self.elements(e, &mut parts, false, 0);
        if parts.tags.is_empty() {
            self.skipped += 1;
            return;
        }
        let geometry = geometries(e.attr("type"));
        // A stable id: pack, group path and name.
        let path: Vec<String> = groups.iter().chain(std::iter::once(&name)).map(|s| slug(s)).collect();
        let mut id = format!("josm/{}/{}", self.id, path.join("/"));
        let mut n = 2;
        while self.presets.iter().any(|p| p.id == id) {
            id = format!("josm/{}/{}-{n}", self.id, path.join("/"));
            n += 1;
        }
        let add_tags = parts.tags.iter().map(|(k, v)| (k.clone(), if v == "*" { "yes".to_string() } else { v.clone() })).collect();
        self.presets.push(Preset {
            id,
            name,
            terms: groups.iter().map(|g| g.to_lowercase()).collect(),
            geometry,
            tags: parts.tags,
            add_tags,
            fields: parts.fields,
            more_fields: parts.more,
            remove_tags: BTreeMap::new(),
            aliases: vec![],
            searchable: true,
            match_score: 1.0,
            roles: parts.roles,
            icon: None,
            expected_vertices: Vec::new(),
        });
    }

    /// An item's (or chunk's, or optional block's) elements, in order.
    fn elements(&mut self, e: &El, parts: &mut Parts, optional: bool, depth: u8) {
        if depth > 8 {
            return; // a chunk referring to itself
        }
        for k in &e.kids {
            match k.name.as_str() {
                "key" => {
                    if let (Some(key), Some(value)) = (k.attr("key"), k.attr("value")) {
                        parts.tags.insert(key.to_string(), value.to_string());
                    }
                }
                "optional" => self.elements(k, parts, true, depth + 1),
                // Checkboxes laid out together: their checks.
                "checkgroup" => self.elements(k, parts, optional, depth + 1),
                "reference" => {
                    if let Some(chunk) = k.attr("ref").and_then(|r| self.chunks.get(r)).cloned() {
                        self.elements(&chunk, parts, optional, depth + 1);
                    }
                }
                "roles" => {
                    for r in k.kids.iter().filter(|r| r.name == "role") {
                        if let Some(role) = r.attr("key") {
                            let types = r.attr("type").map(|t| t.split(',').filter_map(member_type).map(str::to_string).collect()).unwrap_or_default();
                            parts.roles.push(Role { role: role.to_string(), label: r.text("text", &self.lang).unwrap_or(role).to_string(), types });
                        }
                    }
                }
                "text" | "combo" | "multiselect" | "check" => {
                    let Some(field) = self.field(k) else { continue };
                    // match="key!"/"keyvalue!": the field also says what it is.
                    match k.attr("match") {
                        Some("key!") => {
                            parts.tags.insert(field.key.clone(), "*".to_string());
                        }
                        Some("keyvalue!") => {
                            if let Some(v) = k.attr("default").filter(|v| !v.is_empty()) {
                                parts.tags.insert(field.key.clone(), v.to_string());
                            }
                        }
                        _ => {}
                    }
                    let id = self.add_field(field);
                    let list = if optional { &mut parts.more } else { &mut parts.fields };
                    if !list.contains(&id) {
                        list.push(id);
                    }
                }
                _ => {}
            }
        }
    }

    fn field(&self, e: &El) -> Option<Field> {
        let key = e.attr("key")?.to_string();
        let label = e.text("text", &self.lang).unwrap_or(&key).to_string();
        let (kind, delimiter) = match e.name.as_str() {
            "check" => (FieldKind::Check, ','),
            "multiselect" => (FieldKind::MultiCombo, ';'),
            "combo" => (FieldKind::Combo, ','),
            _ => (text_kind(&key), ','),
        };
        let delimiter = e.attr("delimiter").and_then(|d| d.chars().next()).unwrap_or(delimiter);
        let mut options = Vec::new();
        let mut option_labels = BTreeMap::new();
        if matches!(kind, FieldKind::Combo | FieldKind::MultiCombo) {
            let split = |s: &str| s.split(delimiter).map(|v| v.trim().to_string()).collect::<Vec<_>>();
            let values = e.attr("values").map(split).unwrap_or_default();
            let shown = e.text("display_values", &self.lang).map(split).unwrap_or_default();
            for (i, v) in values.iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                options.push(v.clone());
                if let Some(d) = shown.get(i).filter(|d| !d.is_empty() && *d != v) {
                    option_labels.insert(v.clone(), d.clone());
                }
            }
            for le in e.kids.iter().filter(|k| k.name == "list_entry") {
                let Some(v) = le.attr("value").filter(|v| !v.is_empty()) else { continue };
                if !options.iter().any(|o| o == v) {
                    options.push(v.to_string());
                }
                if let Some(d) = le.text("display_value", &self.lang).filter(|d| d != &v) {
                    option_labels.insert(v.to_string(), d.to_string());
                }
            }
        }
        Some(Field { key, keys: vec![], label, kind, options, option_labels, option_descriptions: BTreeMap::new(), key_labels: BTreeMap::new(), placeholder: String::new(), universal: false, requires: None, regional: false, url_format: None, pattern: None })
    }

    /// The field's id in the pack: its key, or key + a number when the
    /// same key comes with another label or other options.
    fn add_field(&mut self, f: Field) -> String {
        let same = |g: &Field| g.key == f.key && g.label == f.label && g.kind == f.kind && g.options == f.options;
        if let Some((id, _)) = self.fields.iter().find(|(_, g)| same(g)) {
            return id.clone();
        }
        let mut id = f.key.clone();
        let mut n = 2;
        while self.fields.contains_key(&id) {
            id = format!("{}~{n}", f.key);
            n += 1;
        }
        self.fields.insert(id.clone(), f);
        id
    }
}

/// JOSM's `type` (node,way,closedway,multipolygon,relation) as geometries;
/// none said: all.
fn geometries(t: Option<&str>) -> Vec<Geometry> {
    let mut out = Vec::new();
    let mut add = |g: Geometry| {
        if !out.contains(&g) {
            out.push(g);
        }
    };
    match t {
        None | Some("") => {
            for g in [Geometry::Point, Geometry::Vertex, Geometry::Line, Geometry::Area, Geometry::Relation] {
                add(g);
            }
        }
        Some(t) => {
            for part in t.split(',').map(str::trim) {
                match part {
                    "node" => {
                        add(Geometry::Point);
                        add(Geometry::Vertex);
                    }
                    "way" => add(Geometry::Line),
                    "closedway" | "multipolygon" => add(Geometry::Area),
                    "relation" => add(Geometry::Relation),
                    _ => {}
                }
            }
        }
    }
    out
}

fn member_type(t: &str) -> Option<&'static str> {
    match t.trim() {
        "node" => Some("node"),
        "way" | "closedway" => Some("way"),
        "relation" | "multipolygon" => Some("relation"),
        _ => None,
    }
}

/// A text field's kind from its key (JOSM has one `<text>` for all).
fn text_kind(key: &str) -> FieldKind {
    match key {
        "website" | "url" | "contact:website" => FieldKind::Url,
        "phone" | "contact:phone" | "fax" => FieldKind::Tel,
        "email" | "contact:email" => FieldKind::Email,
        "description" | "note" | "inscription" => FieldKind::Textarea,
        k if k.ends_with("width") || k.ends_with("height") || k == "ele" || k == "lanes" || k.ends_with("levels") || k == "capacity" => FieldKind::Number,
        _ => FieldKind::Text,
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in crate::fold(s).chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<presets xmlns="http://josm.openstreetmap.de/tagging-preset-1.0" shortdescription="Town" es.shortdescription="Pueblo" version="3">
  <chunk id="contact">
    <text key="phone" text="Phone" es.text="Teléfono"/>
    <text key="website" text="Website"/>
  </chunk>
  <group name="Transport" es.name="Transporte">
    <item name="Bus stop" es.name="Parada de autobús" type="node,way" icon="presets/bus.svg">
      <label text="Edit bus stop"/>
      <key key="highway" value="bus_stop"/>
      <text key="name" text="Name" es.text="Nombre"/>
      <combo key="shelter" text="Shelter" values="yes,no" display_values="With shelter,Without"/>
      <check key="bench" text="Bench"/>
      <checkgroup columns="2"><check key="bin" text="Bin"/><check key="lit" text="Lit"/></checkgroup>
      <optional>
        <multiselect key="route_ref" text="Routes" values="1;2;3"/>
        <reference ref="contact"/>
      </optional>
    </item>
    <item name="Bus route" type="relation">
      <key key="type" value="route"/>
      <key key="route" value="bus"/>
      <roles>
        <role key="stop" text="Stop" type="node"/>
        <role key="platform" text="Platform" type="node,way"/>
      </roles>
    </item>
    <item name="Just a label">
      <label text="nothing to recognise"/>
    </item>
  </group>
  <item name="Shop" type="node,closedway">
    <combo key="shop" text="Kind" match="key!">
      <list_entry value="bakery" display_value="Bakery" es.display_value="Panadería"/>
      <list_entry value="butcher"/>
    </combo>
  </item>
</presets>"#;

    #[test]
    fn reads_items_fields_chunks_roles() {
        let i = import(XML, "town", "en").unwrap();
        let p = &i.pack;
        assert_eq!((p.name.as_str(), p.version.as_str(), p.presets.len(), i.skipped), ("Town", "3", 3, 1));
        let stop = p.presets.iter().find(|x| x.name == "Bus stop").unwrap();
        assert_eq!(stop.id, "josm/town/transport/bus_stop");
        assert_eq!(stop.tags.get("highway").map(String::as_str), Some("bus_stop"));
        assert_eq!(stop.geometry, vec![Geometry::Point, Geometry::Vertex, Geometry::Line]);
        assert_eq!(stop.fields, ["name", "shelter", "bench", "bin", "lit"]);
        assert_eq!(stop.more_fields, ["route_ref", "phone", "website"]);
        assert_eq!(stop.terms, ["transport"]);
        let shelter = &p.fields["shelter"];
        assert_eq!(shelter.option_label("yes"), "With shelter");
        assert_eq!(p.fields["route_ref"].options, ["1", "2", "3"]);
        assert_eq!(p.fields["phone"].kind, FieldKind::Tel);
        let route = p.presets.iter().find(|x| x.name == "Bus route").unwrap();
        assert_eq!(route.roles.len(), 2);
        assert_eq!(route.roles[1].types, ["node", "way"]);
        // match="key!" makes the field identify the preset.
        let shop = p.presets.iter().find(|x| x.name == "Shop").unwrap();
        assert_eq!(shop.tags.get("shop").map(String::as_str), Some("*"));
        assert_eq!(shop.add_tags.get("shop").map(String::as_str), Some("yes"));
        assert_eq!(p.fields["shop"].options, ["bakery", "butcher"]);
    }

    #[test]
    fn translated_where_the_file_says() {
        let p = import(XML, "town", "es").unwrap().pack;
        assert_eq!(p.name, "Pueblo");
        let stop = p.presets.iter().find(|x| x.name == "Parada de autobús").unwrap();
        assert_eq!(stop.terms, ["transporte"]);
        assert_eq!(p.fields["name"].label, "Nombre");
        assert_eq!(p.fields["shop"].option_label("bakery"), "Panadería");
    }

    #[test]
    fn not_presets() {
        assert!(import("<osm/>", "x", "en").is_err());
        assert!(import("<presets><item name='a'/></presets>", "x", "en").is_err());
    }
}

