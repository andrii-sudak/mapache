use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::pack::{Class, Pack, Rule};

fn content(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = TOP.iter().map(|f| dir.join(f)).filter(|p| p.is_file()).collect();
    for sub in ["classes", "rules", "presets", "fields", "mapcss"] {
        walk(&dir.join(sub), &mut out);
    }
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for p in rd.filter_map(|e| e.ok().map(|e| e.path())) {
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "json" || x == "mapcss") {
            out.push(p);
        }
    }
}

fn parse(path: &str, text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("{path}: {e}"))
}

fn items<T: serde::de::DeserializeOwned>(path: &str, v: Value) -> Result<Vec<T>, String> {
    let list = match v {
        Value::Array(a) => a,
        one => vec![one],
    };
    list.into_iter().map(|x| serde_json::from_value(x).map_err(|e| format!("{path}: {e}"))).collect()
}

const TOP: [&str; 5] = ["pack.json", "properties.json", "rules.json", "assessments.json", "deprecated.json"];

pub fn is_content(rel: &str) -> bool {
    TOP.contains(&rel) || (["classes/", "rules/", "presets/", "fields/"].iter().any(|d| rel.starts_with(d)) && rel.ends_with(".json")) || (rel.starts_with("mapcss/") && rel.ends_with(".mapcss"))
}

pub fn from_files(files: &[(String, String)]) -> Result<Pack, String> {
    let pack = read_files(files)?;
    pack.validate()?;
    Ok(pack)
}

pub(crate) fn read_files(files: &[(String, String)]) -> Result<Pack, String> {
    let mut files: Vec<&(String, String)> = files.iter().filter(|(p, _)| is_content(p)).collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let (_, manifest) = files.iter().find(|(p, _)| p == "pack.json").ok_or("no pack.json")?;
    let mut pack: Pack = serde_json::from_str(manifest).map_err(|e| if e.is_data() { format!("pack.json: not a pack: {e}") } else { format!("pack.json: {e}") })?;
    let (mut classes, mut rules, mut presets, mut fields) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (path, text) in files {
        let first = path.split('/').next().unwrap_or_default();
        match first {
            "classes" => classes.extend(items::<Class>(path, parse(path, text)?)?),
            "rules" | "rules.json" => rules.extend(items::<Rule>(path, parse(path, text)?)?),
            "presets" => presets.extend(items::<crate::presets::Preset>(path, parse(path, text)?)?),
            "fields" => fields.extend(items::<crate::presets::Field>(path, parse(path, text)?)?),
            "deprecated.json" => pack.deprecated.extend(items::<crate::presets::Deprecation>(path, parse(path, text)?)?),
            "properties.json" => {
                let more: std::collections::BTreeMap<String, crate::pack::Constraint> = serde_json::from_value(parse(path, text)?).map_err(|e| format!("{path}: {e}"))?;
                pack.properties.extend(more);
            }
            "assessments.json" => pack.assessments = Some(serde_json::from_value(parse(path, text)?).map_err(|e| format!("{path}: {e}"))?),
            "mapcss" => {
                if let Some(m) = pack.mapcss.iter_mut().find(|m| m.file == *path) {
                    m.text = text.clone();
                }
            }
            _ => {}
        }
    }
    if let Some(m) = pack.mapcss.iter().find(|m| m.text.is_empty()) {
        return Err(format!("no {}", m.file));
    }
    pack.classes.extend(classes);
    pack.rules.extend(rules);
    pack.presets.extend(presets);
    pack.fields.extend(fields);
    Ok(pack)
}

pub fn files(dir: &Path) -> Result<Vec<(String, String)>, String> {
    content(dir)
        .into_iter()
        .map(|p| {
            let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            std::fs::read_to_string(&p).map(|t| (rel, t)).map_err(|e| format!("{}: {e}", p.display()))
        })
        .collect()
}

pub fn read(dir: &Path) -> Result<Pack, String> {
    from_files(&files(dir)?).map_err(|e| format!("{}: {e}", dir.display()))
}

fn write_json(p: &Path, v: &impl Serialize) -> Result<(), String> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let mut text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    text.push('\n');
    mapache_io::atomic::write_bytes(p, mapache_io::atomic::Keep::Durable, text.as_bytes())
}

fn item_file(sub: &str, id: &str) -> PathBuf {
    let mut p = PathBuf::from(sub);
    let parts: Vec<&str> = id.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let mut name: String = part.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c.to_string() } else { format!("%{:02X}", c as u32) }).collect();
        if name.is_empty() || name.starts_with('.') {
            name = format!("%2E{}", name.trim_start_matches('.'));
        }
        if i + 1 == parts.len() {
            name.push_str(".json");
        }
        p.push(name);
    }
    p
}

fn clear(dir: &Path) {
    for f in content(dir) {
        let _ = std::fs::remove_file(f);
    }
    for sub in ["classes", "rules", "presets", "fields", "mapcss"] {
        let _ = std::fs::remove_dir_all(dir.join(sub));
    }
}

pub fn write_files(dir: &Path, files: &[(String, String)]) -> Result<(), String> {
    clear(dir);
    for (rel, text) in files.iter().filter(|(p, _)| is_content(p)) {
        if rel.split('/').any(|part| part.is_empty() || part == "..") {
            return Err(format!("{rel}: not a path in a pack"));
        }
        let p = dir.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        mapache_io::atomic::write_bytes(&p, mapache_io::atomic::Keep::Durable, text.as_bytes())?;
    }
    Ok(())
}

pub fn write(dir: &Path, pack: &Pack) -> Result<(), String> {
    clear(dir);
    let mut manifest = pack.clone();
    manifest.classes.clear();
    manifest.properties.clear();
    manifest.rules.clear();
    manifest.assessments = None;
    manifest.presets.clear();
    manifest.fields.clear();
    manifest.deprecated.clear();
    write_json(&dir.join("pack.json"), &manifest)?;
    for c in &pack.classes {
        write_json(&dir.join(item_file("classes", &c.id)), c)?;
    }
    for p in &pack.presets {
        write_json(&dir.join(item_file("presets", &p.id)), p)?;
    }
    for f in &pack.fields {
        write_json(&dir.join(item_file("fields", &f.id)), f)?;
    }
    if !pack.deprecated.is_empty() {
        write_json(&dir.join("deprecated.json"), &pack.deprecated)?;
    }
    if !pack.properties.is_empty() {
        write_json(&dir.join("properties.json"), &pack.properties)?;
    }
    if !pack.rules.is_empty() {
        write_json(&dir.join("rules.json"), &pack.rules)?;
    }
    if let Some(a) = &pack.assessments {
        write_json(&dir.join("assessments.json"), a)?;
    }
    write_mapcss(dir, pack)
}

pub fn write_whole(dir: &Path, pack: &Pack) -> Result<(), String> {
    clear(dir);
    write_json(&dir.join("pack.json"), pack)?;
    write_mapcss(dir, pack)
}

fn write_mapcss(dir: &Path, pack: &Pack) -> Result<(), String> {
    for m in &pack.mapcss {
        let p = dir.join(&m.file);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        mapache_io::atomic::write_bytes(&p, mapache_io::atomic::Keep::Durable, m.text.as_bytes())?;
    }
    Ok(())
}

pub fn fingerprint(dir: &Path) -> String {
    let mut h = Fnv::default();
    for p in content(dir) {
        h.file(&p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/"), &std::fs::read(&p).unwrap_or_default());
    }
    h.done()
}

pub fn fingerprint_of(files: &[(String, String)]) -> String {
    let mut h = Fnv::default();
    for (rel, text) in files {
        h.file(rel, text.as_bytes());
    }
    h.done()
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn eat(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn file(&mut self, rel: &str, bytes: &[u8]) {
        self.eat(rel.as_bytes());
        self.eat(&[0]);
        self.eat(bytes);
        self.eat(&[0]);
    }

    fn done(&self) -> String {
        format!("{:016x}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_and_read_back() {
        let dir = std::env::temp_dir().join(format!("mapache-pack-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut pack = crate::testkit::example();
        pack.pack.classes.push(serde_json::from_str(r#"{"id":"amenity/bench","match":["amenity=bench"]}"#).unwrap());
        pack.pack.classes.push(serde_json::from_str(r#"{"id":"a:b c","match":["x"]}"#).unwrap());
        let mut pack = pack.pack;
        pack.name_rules();
        write(&dir, &pack).unwrap();
        assert!(dir.join("classes/amenity/bench.json").is_file() && dir.join("classes/a%3Ab%20c.json").is_file() && dir.join("rules.json").is_file());
        let back = read(&dir).unwrap();
        let sorted = |mut p: Pack| {
            p.classes.sort_by(|a, b| a.id.cmp(&b.id));
            p
        };
        assert_eq!(sorted(back), sorted(pack.clone()));
        let before = fingerprint(&dir);
        assert_eq!(fingerprint_of(&files(&dir).unwrap()), before, "the same, of the files read");
        std::fs::write(dir.join("installed.json"), "{}").unwrap();
        assert_eq!(fingerprint(&dir), before);
        std::fs::write(dir.join("rules.json"), "[]").unwrap();
        assert_ne!(fingerprint(&dir), before);
        let one = std::env::temp_dir().join(format!("mapache-pack-one-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&one);
        std::fs::create_dir_all(one.join("classes")).unwrap();
        std::fs::write(one.join("pack.json"), crate::testkit::EXAMPLE).unwrap();
        std::fs::write(one.join("classes/more.json"), r#"[{"id":"x","match":["x"]},{"id":"y","match":["y"]}]"#).unwrap();
        assert_eq!(read(&one).unwrap().classes.len(), crate::testkit::example().classes.len() + 2);
        std::fs::write(one.join("classes/more.json"), "[{").unwrap();
        assert!(read(&one).err().unwrap().contains("classes/more.json"));
        let files = vec![("pack.json".to_string(), crate::testkit::EXAMPLE.to_string()), ("notes.txt".to_string(), "x".to_string())];
        write_files(&one, &files).unwrap();
        assert!(!one.join("classes").exists() && !one.join("notes.txt").exists());
        assert_eq!(read(&one).unwrap(), from_files(&files).unwrap());
        assert!(write_files(&one, &[("classes/../../x.json".to_string(), "{}".to_string())]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&one);
    }
}
