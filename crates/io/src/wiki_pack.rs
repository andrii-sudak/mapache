//! The OSM wiki's tag documentation for use offline: descriptions (English
//! and Spanish), status, what replaces outdated tags, image and page,
//! where each goes (points, lines, areas, relations), what it implies and
//! what it is often used with, for every key and tag with a wiki page. Built on request from
//! taginfo's wiki database (CC BY-SA, like the wiki), never shipped:
//! taginfo-wiki.db.bz2 (≈26 MB) is downloaded, read and thrown away;
//! only the pack is kept (a few MB of JSON).

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::wiki::{Outdated, TagWiki};

/// Packs before 2 took a value's deprecation box on a key's page for the
/// key's own (Key:footway "deprecated"); before 3 they had no geometry,
/// implied tags or combinations.
pub const VERSION: u32 = 3;

const SOURCE: &str = "https://taginfo.openstreetmap.org/download/taginfo-wiki.db.bz2";
/// Languages kept (the interface's).
const LANGS: &[&str] = &["en", "es"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Alternatives; one alternative may need several tags ("a=b + c=d").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced_by: Vec<String>,
    /// The image's file name ("File:Residential.jpg").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Language → description, and → page title.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub desc: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub page: BTreeMap<String, String>,
    /// Points, lines, areas, relations (None: the page doesn't say).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<[bool; 4]>,
    /// Tags ("k=v") or keys it implies, and often goes with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combination: Vec<String>,
    /// Where the page's status is explained (its `statuslink`, often the
    /// proposal): a page title or an address. Packs built before it have
    /// none; that alone is no reason to build them again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_link: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pack {
    /// How it was built (packs older than VERSION are built again).
    #[serde(default)]
    pub version: u32,
    /// When taginfo read the wiki ("2026-11-19 07:12:35").
    pub data_until: String,
    /// "key" or "key=value" → what the wiki says.
    pub entries: HashMap<String, Entry>,
}

use crate::wiki::is_outdated as outdated_status;

impl Pack {
    pub fn load(path: &Path) -> Result<Pack, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| format!("bad wiki pack: {e}"))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        crate::atomic::write_bytes(path, crate::atomic::Keep::Cache, &json)
    }

    fn get(&self, key: &str, value: Option<&str>) -> Option<&Entry> {
        match value {
            Some(v) => self.entries.get(&format!("{key}={v}")),
            None => self.entries.get(key),
        }
    }

    /// What the wiki says about a key or tag, as a live lookup would
    /// (without usage counts). None when the wiki has no page for it.
    pub fn lookup(&self, key: &str, value: Option<&str>, lang: &str) -> Option<TagWiki> {
        let tag = value.and_then(|v| self.get(key, Some(v)));
        let from_key = value.is_some() && tag.is_none();
        let e = tag.or_else(|| self.get(key, None))?;
        let pick = |m: &BTreeMap<String, String>| m.get(lang).map(|t| (lang, t.clone())).or_else(|| m.get("en").map(|t| ("en", t.clone())));
        let (page_lang, title) = pick(&e.page).unwrap_or(("en", if from_key || value.is_none() { format!("Key:{key}") } else { format!("Tag:{key}={}", value.unwrap()) }));
        Some(TagWiki {
            key: key.into(),
            value: value.map(str::to_string),
            description: pick(&e.desc).map(|(_, d)| d),
            from_key,
            status: e.status.clone(),
            replaced_by: e.replaced_by.clone(),
            image: e.image.as_deref().map(crate::wiki::image_url),
            page: crate::wiki::page_url(&title),
            page_lang: page_lang.to_string(),
            on: e.on,
            implies: e.implies.clone(),
            combination: e.combination.clone(),
            status_link: e.status_link.as_deref().map(crate::wiki::link_url),
            count: None,
        })
    }

    /// Where the wiki says a tag goes (points, lines, areas, relations):
    /// its own page's answer, else its key's. None when neither says.
    pub fn geometry(&self, key: &str, value: Option<&str>) -> Option<[bool; 4]> {
        value.and_then(|v| self.get(key, Some(v))).and_then(|e| e.on).or_else(|| self.get(key, None).and_then(|e| e.on))
    }

    /// What a tag implies (its own page's list; a key's page for a key).
    pub fn implies(&self, key: &str, value: Option<&str>) -> &[String] {
        self.get(key, value).map_or(&[], |e| &e.implies)
    }

    /// What a tag is often used with: its page's list, else its key's.
    pub fn combination(&self, key: &str, value: Option<&str>) -> &[String] {
        value.and_then(|v| self.get(key, Some(v))).filter(|e| !e.combination.is_empty()).or_else(|| self.get(key, None)).map_or(&[], |e| &e.combination)
    }

    /// Whether the wiki marks a tag (or its key) as outdated.
    pub fn outdated(&self, key: &str, value: Option<&str>) -> Option<Outdated> {
        let make = |e: &Entry, whole_key| Outdated { status: e.status.clone().unwrap_or_default(), whole_key, replaced_by: e.replaced_by.clone() };
        if let Some(e) = value.and_then(|v| self.get(key, Some(v))).filter(|e| outdated_status(e.status.as_deref())) {
            return Some(make(e, false));
        }
        self.get(key, None).filter(|e| outdated_status(e.status.as_deref())).map(|e| make(e, true))
    }
}

/// Download taginfo's wiki database and build the pack. `progress` gets
/// the bytes downloaded and the total (when known).
pub fn build(work_dir: &Path, progress: &dyn Fn(u64, Option<u64>)) -> Result<Pack, String> {
    std::fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;
    let db = work_dir.join("taginfo-wiki.db");
    let r = (|| {
        let resp = crate::http::agent().get(SOURCE).call().map_err(|e| format!("download failed: {e}"))?;
        let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok());
        let mut body = resp.into_body();
        let mut reader = Counting { inner: body.with_config().limit(200 << 20).reader(), n: 0, total, progress };
        let mut bz = bzip2::read::MultiBzDecoder::new(&mut reader);
        crate::atomic::write(&db, crate::atomic::Keep::Cache, |w| std::io::copy(&mut bz, w).map(drop).map_err(|e| format!("download failed: {e}")))?;
        read_db(&db)
    })();
    let _ = std::fs::remove_file(&db);
    r
}

struct Counting<'a, R> {
    inner: R,
    n: u64,
    total: Option<u64>,
    progress: &'a dyn Fn(u64, Option<u64>),
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let k = self.inner.read(buf)?;
        let before = self.n >> 20;
        self.n += k as u64;
        if self.n >> 20 != before {
            (self.progress)(self.n, self.total);
        }
        Ok(k)
    }
}

/// Read taginfo's wiki database into a pack.
pub fn read_db(path: &Path) -> Result<Pack, String> {
    let c = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| format!("bad wiki database: {e}"))?;
    let err = |e: rusqlite::Error| format!("bad wiki database: {e}");
    let data_until: String = c.query_row("SELECT data_until FROM source LIMIT 1", [], |r| r.get(0)).unwrap_or_default();
    let mut pack = Pack { version: VERSION, data_until, entries: HashMap::new() };
    // Namespaces (`addr:*`): not keys to add, unless they have a page too.
    let mut prefixes: std::collections::HashSet<String> = Default::default();
    // English pages first: their status and image win.
    let mut q = c
        .prepare(
            "SELECT lang, key, value, title, description, image, approval_status, body, on_node, on_way, on_area, on_relation, tags_implies, tags_combination \
             FROM wikipages WHERE redirect_target IS NULL OR redirect_target = '' ORDER BY lang != 'en'",
        )
        .map_err(err)?;
    let mut rows = q.query([]).map_err(err)?;
    while let Some(r) = rows.next().map_err(err)? {
        let get = |i: usize| r.get::<_, Option<String>>(i).ok().flatten().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let (Some(lang), Some(key)) = (get(0), get(1)) else { continue };
        let id = match get(2) {
            Some(v) => format!("{key}={v}"),
            None => key,
        };
        let id_text = id.clone();
        let e = pack.entries.entry(id).or_default();
        let body = get(7).unwrap_or_default();
        let dep = deprecation_for(&body, &key_of(&id_text), value_of(&id_text));
        if e.status.is_none() {
            e.status = dep.as_ref().map(|(s, _)| s.clone()).or_else(|| get(6).map(|s| s.to_lowercase()).filter(|s| KNOWN.contains(&s.as_str())));
        }
        if e.replaced_by.is_empty() {
            if let Some((_, alts)) = dep {
                e.replaced_by = alts.into_iter().filter(|a| *a != id_text).collect();
            }
        }
        if e.status_link.is_none() {
            e.status_link = status_link(&body);
        }
        if e.image.is_none() {
            e.image = get(5).filter(|i| i.len() > 5);
        }
        if e.on.is_none() {
            let flag = |i: usize| r.get::<_, Option<i64>>(i).ok().flatten().unwrap_or(0) != 0;
            let on = [flag(8), flag(9), flag(10), flag(11)];
            e.on = on.iter().any(|&b| b).then_some(on);
        }
        if e.implies.is_empty() {
            e.implies = tag_list(&get(12).unwrap_or_default());
        }
        if e.combination.is_empty() {
            e.combination = tag_list(&get(13).unwrap_or_default());
        }
        if let Some(prefix) = key_of(&id_text).strip_suffix(":*") {
            prefixes.insert(prefix.to_string());
        }
        if LANGS.contains(&lang.as_str()) {
            if let Some(d) = get(4) {
                e.desc.insert(lang.clone(), d);
            }
            if let Some(t) = get(3) {
                e.page.insert(lang, t);
            }
        }
    }
    // Pages in other languages only: keep the status, not the rest.
    pack.entries.retain(|_, e| e.status.is_some() || !e.desc.is_empty() || !e.page.is_empty());
    // Keys with a page of their own stay (lanes, beside lanes:*).
    prefixes.retain(|k| !pack.entries.contains_key(k));
    for e in pack.entries.values_mut() {
        for list in [&mut e.implies, &mut e.combination] {
            list.retain(|t| !prefixes.contains(&key_of(t)));
        }
    }
    Ok(pack)
}

/// A page's list of tags as taginfo keeps it ("covered=yes,name,
/// seats:separated==yes/no,ref==CR *"): tags with one plain value as
/// "k=v", the rest as keys; patterns (`generator:output:*`) left out.
fn tag_list(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in s.split(',') {
        let (k, v) = match item.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v.trim_start_matches('=').trim())),
            None => (item.trim(), None),
        };
        if k.is_empty() || k.ends_with(':') || !k.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')) {
            continue;
        }
        let plain = |v: &&str| !v.is_empty() && v.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-' | ';'));
        let t = match v.filter(plain) {
            Some(v) => format!("{k}={v}"),
            None => k.to_string(),
        };
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

const KNOWN: &[&str] = &crate::wiki::STATUSES;

/// Where the next `{{Deprecated…` box starts in `body`, from byte `from`
/// (any case; ASCII folding keeps the offsets `body`'s).
fn deprecated_at(body: &str, from: usize) -> Option<usize> {
    let lower = body[from..].to_ascii_lowercase();
    ["{{deprecated", "{{ deprecated"].iter().filter_map(|p| lower.find(p)).min().map(|i| from + i)
}

/// A page's `{{Deprecated …}}` / `{{Deprecated feature …}}` box: status
/// and what to use instead.
fn key_of(id: &str) -> String {
    id.split_once('=').map_or(id, |x| x.0).to_string()
}

fn value_of(id: &str) -> Option<&str> {
    id.split_once('=').map(|x| x.1)
}

/// The page's own deprecation box, if any: not one in a table row about
/// some value ("| {{Deprecated feature|…|nocat=yes}}" on Key:footway is
/// about footway=both/left/right…), and one naming oldkey/oldvalue only
/// when they are this page's.
fn deprecation_for(body: &str, key: &str, value: Option<&str>) -> Option<(String, Vec<String>)> {
    let mut from = 0;
    while let Some(at) = deprecated_at(body, from) {
        from = at + 2;
        let line_start = body[..at].rfind('\n').map_or(0, |i| i + 1);
        if body[line_start..at].trim_start().starts_with('|') {
            continue;
        }
        let Some(inner) = template_at(body, at) else { continue };
        let params: Vec<(String, String)> = split_top(inner).into_iter().skip(1).filter_map(|p| p.split_once('=').map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))).collect();
        let param = |k: &str| params.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
        if param("nocat") == Some("yes") {
            continue;
        }
        if let Some(k) = param("oldkey").filter(|k| !k.is_empty()) {
            if !k.eq_ignore_ascii_case(key) {
                continue;
            }
        }
        let old_value = param("oldvalue").filter(|v| !v.is_empty() && *v != "*");
        if old_value != value {
            // A value's box on the key's page, or the key's on a value's.
            if old_value.is_some() || value.is_none() {
                continue;
            }
        }
        return deprecation(&body[at..]);
    }
    None
}

fn deprecation(body: &str) -> Option<(String, Vec<String>)> {
    let start = deprecated_at(body, 0)?;
    let inner = template_at(body, start)?;
    let mut parts = split_top(inner).into_iter();
    let name = parts.next()?.trim().to_lowercase().replace('_', " ");
    if !(name == "deprecated" || name == "deprecated feature") {
        return None;
    }
    let mut status = "deprecated".to_string();
    let mut texts: Vec<String> = Vec::new();
    let (mut newkey, mut newvalue) = (None, None);
    for p in parts {
        match p.split_once('=').map(|(k, v)| (k.trim().to_lowercase(), v.trim())) {
            Some((k, v)) if k == "status" => {
                if KNOWN.contains(&v.to_lowercase().as_str()) {
                    status = v.to_lowercase();
                }
            }
            Some((k, v)) if k == "newtext" => texts.push(v.to_string()),
            Some((k, v)) if k == "newkey" => newkey = Some(v.to_string()),
            Some((k, v)) if k == "newvalue" => newvalue = Some(v.to_string()),
            Some((k, _)) if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.is_empty() => {}
            // Positional: the text of {{Deprecated feature|…}}.
            _ => texts.push(p.to_string()),
        }
    }
    let mut alts = Vec::new();
    if let Some(k) = newkey.filter(|k| !k.is_empty()) {
        alts.push(match newvalue.filter(|v| !v.is_empty()) {
            Some(v) => format!("{k}={v}"),
            None => k,
        });
    }
    for t in texts {
        for a in tag_refs(&t) {
            if !alts.contains(&a) {
                alts.push(a);
            }
        }
    }
    Some((status, alts))
}

/// Where the page's description box (`{{KeyDescription}}`,
/// `{{ValueDescription}}`, also a language's `{{ES:…}}`) says its status
/// is explained (`statuslink`): a page title or an address, without the
/// `[[…]]` of a link.
pub(crate) fn status_link(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let at = ["keydescription", "valuedescription"].iter().filter_map(|name| {
        lower.match_indices(name).find_map(|(m, _)| {
            let at = lower[..m].rfind("{{")?;
            // Only a language prefix ("es:") between the braces and the name.
            lower[at + 2..m].trim().chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ':' | '-')).then_some(at)
        })
    }).min()?;
    let inner = template_at(body, at)?;
    split_top(inner).into_iter().skip(1).find_map(|p| {
        let (k, v) = p.split_once('=')?;
        if !k.trim().eq_ignore_ascii_case("statuslink") {
            return None;
        }
        let v = v.trim().trim_start_matches("[[").trim_end_matches("]]");
        let v = v.split('|').next().unwrap_or(v).trim();
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// The text inside the template starting at `at` ("{{" … matching "}}").
fn template_at(s: &str, at: usize) -> Option<&str> {
    let b = s.as_bytes();
    let mut depth = 0;
    let mut i = at;
    while i + 1 < b.len() {
        if b[i] == b'{' && b[i + 1] == b'{' {
            depth += 1;
            i += 2;
        } else if b[i] == b'}' && b[i + 1] == b'}' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return s.get(at + 2..i - 2);
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Split at `|` outside nested templates and links.
fn split_top(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut depth, mut from, mut out) = (0i32, 0, Vec::new());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' | b'[' if b.get(i + 1) == Some(&b[i]) => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' if b.get(i + 1) == Some(&b[i]) => {
                depth -= 1;
                i += 1;
            }
            b'|' if depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[from..]);
    out
}

/// Keys and tags a text names ({{Tag|k|v}}, {{Key|k}}, [[Key:k]],
/// [[Tag:k=v]], key:k, tag:k=v), as alternatives: names joined by a "+"
/// in the text go together ("a=b + c=d").
fn tag_refs(text: &str) -> Vec<String> {
    // (start, end, name) of every mention.
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].find("{{") {
        let at = i + off;
        let Some(inner) = template_at(text, at) else { break };
        let end = at + inner.len() + 4;
        let parts: Vec<&str> = split_top(inner).iter().map(|p| p.trim()).collect();
        let name = parts[0].to_lowercase();
        let r = match (name.as_str(), parts.get(1), parts.get(2)) {
            ("tag" | "key" | "tagvalue", Some(k), Some(v)) if !k.is_empty() && !v.is_empty() && !v.contains('=') => Some(format!("{k}={v}")),
            ("tag" | "key", Some(k), _) if !k.is_empty() => Some(k.to_string()),
            _ => None,
        };
        if let Some(r) = r {
            found.push((at, end, r));
        }
        i = end;
    }
    let mut pos = 0;
    for word in text.split(|c: char| c.is_whitespace() || c == '[' || c == ']' || c == '|' || c == '"' || c == '\'') {
        let at = pos + text[pos..].find(word).unwrap_or(0);
        pos = at + word.len();
        let w = word.trim_end_matches(['.', ',', ';', ')']);
        let wl = w.to_lowercase();
        let r = if wl.starts_with("key:") {
            Some(w[4..].to_string())
        } else if wl.starts_with("tag:") && w.contains('=') {
            Some(w[4..].to_string())
        } else {
            None
        };
        if let Some(r) = r {
            found.push((at, pos, r));
        }
    }
    found.sort();
    let mut out: Vec<String> = Vec::new();
    let mut group: Vec<String> = Vec::new();
    let mut last_end = None;
    for (start, end, r) in found {
        let r = r.trim().to_string();
        if r.is_empty() || r.contains(' ') || r == "*" {
            continue;
        }
        let joined = last_end.is_some_and(|e: usize| text.get(e..start).is_some_and(|between| between.trim() == "+"));
        if !joined && !group.is_empty() {
            out.push(std::mem::take(&mut group).join(" + "));
        }
        if !group.contains(&r) {
            group.push(r);
        }
        last_end = Some(end);
    }
    if !group.is_empty() {
        out.push(group.join(" + "));
    }
    let mut seen = Vec::new();
    out.retain(|a| {
        let new = !seen.contains(a);
        seen.push(a.clone());
        new
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deprecation_boxes() {
        let ford = "{{deprecated|oldkey=highway|oldvalue=ford|newtext=key:ford\n|status=obsolete}}\n\nTo tag a point… use {{Tag|ford}} instead";
        assert_eq!(deprecation(ford), Some(("obsolete".into(), vec!["ford".into()])));
        let office = "{{Deprecated feature\n| {{Tag|office|government}} + {{Tag|government|register_office}}\n}}";
        assert_eq!(deprecation(office), Some(("deprecated".into(), vec!["office=government + government=register_office".into()])));
        let alt = "{{KeyDescription\n|key=altitude\n|status=deprecated\n}}\n{{Deprecated feature|{{key|ele}}}}";
        assert_eq!(deprecation(alt), Some(("deprecated".into(), vec!["ele".into()])));
        let src = "{{Deprecated\n|oldkey=Source\n|newtext=key:source\n|statuslink=Proposed_features/X\n|group=annotations\n}}";
        assert_eq!(deprecation(src), Some(("deprecated".into(), vec!["source".into()])));
        let nk = "{{deprecated|oldkey=a|newkey=b|newvalue=c}}";
        assert_eq!(deprecation(nk), Some(("deprecated".into(), vec!["b=c".into()])));
        assert_eq!(deprecation("{{KeyDescription|key=highway|status=de facto}}"), None);
        // Key:footway: a table row about old values isn't the key's status.
        let footway = "{{KeyDescription|key=footway}}\n{|\n|-\n| <del>{{Key|footway}}</del>\n| {{Deprecated feature|{{Key|sidewalk}}|nocat=yes}}\n|}";
        assert_eq!(deprecation_for(footway, "footway", None), None);
        // A value's box seen from the key's page, and the other way round.
        assert_eq!(deprecation_for(ford, "highway", None), None);
        assert!(deprecation_for(ford, "highway", Some("ford")).is_some());
        assert!(deprecation_for(src, "Source", None).is_some());
        // Text whose lower case is longer (İ → i̇) before the box: found
        // where it is.
        let turkish = "İİİİ İstanbul\n{{Deprecated|oldkey=a|newkey=b}}";
        assert_eq!(deprecation_for(turkish, "a", None), Some(("deprecated".into(), vec!["b".into()])));
        let either = "{{Deprecated feature|Use {{Tag|landuse|orchard}}, {{Tag|landuse|forest}} or {{Tag|landuse|farmland}}}}";
        assert_eq!(deprecation(either).unwrap().1, ["landuse=orchard", "landuse=forest", "landuse=farmland"]);
    }

    #[test]
    fn status_links() {
        assert_eq!(status_link("{{ValueDescription\n|key=highway\n|statuslink=Proposal:Tag:highway=busway\n|status=approved}}").as_deref(), Some("Proposal:Tag:highway=busway"));
        assert_eq!(status_link("{{ES:KeyDescription|key=x|statuslink=[[Simple 3D Buildings|S3DB]]}}").as_deref(), Some("Simple 3D Buildings"));
        assert_eq!(status_link("{{KeyDescription|key=x|status=in use|statuslink=}}"), None);
        // Another template's statuslink (a deprecation box) isn't the page's.
        assert_eq!(status_link("{{Deprecated|oldkey=x|statuslink=Proposed_features/X}}"), None);
    }

    #[test]
    fn tag_lists() {
        assert_eq!(
            tag_list("armrest==yes/no,covered=yes,name,seats:separated==yes/no,ref==CR *,generator:output:*,layer==1,,stećak:format=,name"),
            ["armrest", "covered=yes", "name", "seats:separated", "ref", "layer=1", "stećak:format"]
        );
    }

    #[test]
    fn pack_answers_like_the_wiki() {
        let mut p = Pack::default();
        p.entries.insert("highway".into(), Entry { status: Some("de facto".into()), desc: [("en".into(), "Roads".into())].into(), page: [("en".into(), "Key:highway".into())].into(), ..Default::default() });
        p.entries.insert(
            "highway=ford".into(),
            Entry { status: Some("obsolete".into()), replaced_by: vec!["ford".into()], page: [("en".into(), "Tag:highway=ford".into())].into(), ..Default::default() },
        );
        p.entries.insert("altitude".into(), Entry { status: Some("deprecated".into()), replaced_by: vec!["ele".into()], ..Default::default() });
        let o = p.outdated("highway", Some("ford")).unwrap();
        assert!(!o.whole_key && o.replaced_by == ["ford"]);
        assert!(p.outdated("highway", Some("residential")).is_none());
        assert!(p.outdated("altitude", Some("12")).unwrap().whole_key);
        let w = p.lookup("highway", Some("nope"), "es").unwrap();
        assert!(w.from_key && w.description.as_deref() == Some("Roads") && w.page.ends_with("Key:highway"), "{w:?}");
        assert!(p.lookup("nokey", None, "en").is_none());
        p.entries.get_mut("highway").unwrap().on = Some([true, true, true, false]);
        p.entries.insert("highway=motorway".into(), Entry { on: Some([false, true, false, false]), implies: vec!["oneway=yes".into()], combination: vec!["ref".into()], ..Default::default() });
        assert_eq!(p.geometry("highway", Some("motorway")), Some([false, true, false, false]));
        assert_eq!(p.geometry("highway", Some("ford")), Some([true, true, true, false]), "the key's when the tag's page doesn't say");
        assert_eq!(p.implies("highway", Some("motorway")), ["oneway=yes"]);
        assert!(p.implies("highway", Some("residential")).is_empty());
        assert_eq!(p.combination("highway", Some("motorway")), ["ref"]);
    }

}
