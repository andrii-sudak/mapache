//! What the OSM wiki says about a key or tag: description, status, image,
//! where it goes (points, lines…), what it implies and goes with, and the
//! page in the user's language (from the wiki's data items), and how much
//! it is used (taginfo). Only the key and value are sent.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::url::encode;

const WIKI: &str = "https://wiki.openstreetmap.org";

/// A status the wiki gives what shouldn't be used any more.
pub fn is_outdated(status: Option<&str>) -> bool {
    matches!(status, Some("deprecated" | "obsolete" | "rejected" | "abandoned"))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TagWiki {
    pub key: String,
    pub value: Option<String>,
    /// In the asked language, else English.
    pub description: Option<String>,
    /// The description is the key's (the tag has no page of its own).
    pub from_key: bool,
    /// approved, de facto, in use, proposed, voting, deprecated, obsolete,
    /// rejected, draft, abandoned.
    pub status: Option<String>,
    /// Tags to use instead (when deprecated).
    pub replaced_by: Vec<String>,
    /// A thumbnail of the page's image.
    pub image: Option<String>,
    /// The wiki page, in the asked language when there is one.
    pub page: String,
    pub page_lang: String,
    /// What it may be on: points, lines, areas, relations (None: the wiki
    /// doesn't say).
    #[serde(default)]
    pub on: Option<[bool; 4]>,
    /// Tags (or keys) it implies (`highway=motorway`: `oneway=yes`…).
    #[serde(default)]
    pub implies: Vec<String>,
    /// Tags (or keys) often used with it.
    #[serde(default)]
    pub combination: Vec<String>,
    /// Where its status is explained (often its proposal).
    #[serde(default)]
    pub status_link: Option<String>,
    /// Objects with it on openstreetmap.org: all, nodes, ways, relations.
    pub count: Option<[u64; 4]>,
}

impl TagWiki {
    pub fn tag(&self) -> String {
        match &self.value {
            Some(v) => format!("{}={v}", self.key),
            None => self.key.clone(),
        }
    }
    pub fn deprecated(&self) -> bool {
        is_outdated(self.status.as_deref())
    }
}

fn get(url: &str) -> Result<Value, String> {
    crate::http::get_json(url, "download failed")
}

/// A thumbnail of a wiki image ("File:x.jpg" or "x.jpg").
pub fn image_url(file: &str) -> String {
    let file = file.strip_prefix("File:").or_else(|| file.strip_prefix("Image:")).unwrap_or(file);
    format!("{WIKI}/w/index.php?title=Special:Redirect/file/{}&width=480", encode(&file.replace(' ', "_")))
}

/// A data item's "applies to" (P33 nodes, P34 ways, P35 areas, P36
/// relations): Q8000 yes, Q8001 no. None when it says nothing.
fn applies_to(e: &Value) -> Option<[bool; 4]> {
    let mut on = [false; 4];
    let mut said = false;
    for (i, p) in ["P33", "P34", "P35", "P36"].iter().enumerate() {
        match claims(e, p).find_map(|v| v["id"].as_str()) {
            Some("Q8000") => {
                on[i] = true;
                said = true;
            }
            Some("Q8001") => said = true,
            _ => {}
        }
    }
    (said && on.iter().any(|&b| b)).then_some(on)
}

/// The wiki's status items.
fn status_name(item: &str) -> Option<&'static str> {
    let i = ["Q15", "Q13", "Q14", "Q20", "Q17", "Q5061", "Q5060", "Q16", "Q18", "Q19"].iter().position(|&q| q == item)?;
    Some(STATUSES[i])
}

/// The statuses a key or tag can have on the wiki, in its order.
pub(crate) const STATUSES: [&str; 10] = ["approved", "de facto", "in use", "proposed", "voting", "deprecated", "obsolete", "rejected", "draft", "abandoned"];

pub fn page_url(title: &str) -> String {
    format!("{WIKI}/wiki/{}", title.replace(' ', "_").split('/').map(encode).collect::<Vec<_>>().join("/").replace("%3A", ":"))
}

/// A wiki link's target as an address: a page title on the wiki, or an
/// address as it is.
pub fn link_url(target: &str) -> String {
    if target.starts_with("https://") || target.starts_with("http://") {
        target.to_string()
    } else {
        page_url(target)
    }
}

/// A data item's statements for a property (deprecated ones left out).
use crate::wikidata::values as claims;

/// Look a key (or key=value) up, in `lang` ("es", "en"…).
pub fn lookup(key: &str, value: Option<&str>, lang: &str) -> Result<TagWiki, String> {
    let key_title = format!("Key:{key}");
    let tag_title = value.map(|v| format!("Tag:{key}={v}"));
    let titles: Vec<&str> = tag_title.iter().map(String::as_str).chain([key_title.as_str()]).collect();
    let url = format!(
        "{WIKI}/w/api.php?action=wbgetentities&sites=wiki&props=labels|descriptions|claims|sitelinks&languages={}|en&languagefallback=1&format=json&titles={}",
        encode(lang),
        titles.iter().map(|t| encode(t)).collect::<Vec<_>>().join("|")
    );
    let answer = get(&url)?;
    let by_title = |title: &str| {
        answer["entities"].as_object().and_then(|m| m.values().find(|e| e["sitelinks"]["wiki"]["title"].as_str() == Some(title)).cloned())
    };
    let tag_item = tag_title.as_deref().and_then(by_title);
    let key_item = by_title(&key_title);
    let from_key = value.is_some() && tag_item.is_none();
    let item = tag_item.or(key_item);
    let mut w = TagWiki { key: key.into(), value: value.map(str::to_string), from_key, page_lang: "en".into(), ..Default::default() };
    // The page: this language's, else English; a tag without a page of its
    // own links to the key's.
    let default_title = if from_key || value.is_none() { key_title.clone() } else { tag_title.clone().unwrap() };
    w.page = page_url(&default_title);
    if let Some(e) = &item {
        let desc = |l: &str| e["descriptions"][l]["value"].as_str().map(str::to_string).filter(|d| !d.is_empty());
        w.description = desc(lang).or_else(|| desc("en"));
        w.status = claims(e, "P6").find_map(|v| v["id"].as_str()).and_then(status_name).map(str::to_string);
        if let Some(file) = claims(e, "P28").find_map(Value::as_str) {
            w.image = Some(image_url(file));
        }
        let pages: Vec<(String, String)> = claims(e, "P31").filter_map(|v| Some((v["language"].as_str()?.to_string(), v["text"].as_str()?.to_string()))).collect();
        if let Some((l, t)) = pages.iter().find(|(l, _)| l == lang).or_else(|| pages.iter().find(|(l, _)| l == "en")) {
            w.page = page_url(t);
            w.page_lang = l.clone();
        }
        w.on = applies_to(e);
        // Where the status is explained: the item's "proposal discussion"
        // (P11), else the page's description box (not essential).
        if w.status.is_some() {
            let link = claims(e, "P11").find_map(Value::as_str).map(str::to_string).or_else(|| {
                let url = format!("{WIKI}/w/api.php?action=parse&prop=wikitext&section=0&format=json&formatversion=2&page={}", encode(&default_title));
                get(&url).ok().and_then(|a| a["parse"]["wikitext"].as_str().and_then(crate::wiki_pack::status_link))
            });
            w.status_link = link.as_deref().map(link_url);
        }
        // What replaces it (P17), what it implies (P45) and goes with
        // (P46): items for tags (named by P19) or keys (P16).
        let ids = |p: &str| -> Vec<String> { claims(e, p).filter_map(|v| v["id"].as_str().map(str::to_string)).collect() };
        let (replaced, implies, combination) = (ids("P17"), ids("P45"), ids("P46"));
        let all: Vec<&str> = replaced.iter().chain(&implies).chain(&combination).map(String::as_str).collect();
        let mut names: std::collections::HashMap<String, String> = Default::default();
        for chunk in all.chunks(50) {
            let url = format!("{WIKI}/w/api.php?action=wbgetentities&props=claims&format=json&ids={}", chunk.join("|"));
            if let Ok(a) = get(&url) {
                for id in chunk {
                    if let Some(n) = claims(&a["entities"][*id], "P19").chain(claims(&a["entities"][*id], "P16")).find_map(Value::as_str) {
                        names.insert(id.to_string(), n.to_string());
                    }
                }
            }
        }
        let named = |ids: &[String]| -> Vec<String> { ids.iter().filter_map(|i| names.get(i).cloned()).collect() };
        w.replaced_by = named(&replaced);
        w.implies = named(&implies);
        w.combination = named(&combination);
    }
    // Usage, from taginfo (not essential).
    w.count = crate::taginfo::usage(key, value);
    Ok(w)
}

/// A key or tag the wiki marks as outdated.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Outdated {
    /// deprecated, obsolete, rejected or abandoned.
    pub status: String,
    /// The whole key is outdated (not only this value).
    pub whole_key: bool,
    /// Tags or keys to use instead.
    pub replaced_by: Vec<String>,
}

fn outdated_status(item: &str) -> bool {
    is_outdated(status_name(item))
}

/// Which of these tags (key, value) the wiki marks as outdated, looked up
/// together (a few requests for the lot). One answer per tag, in order.
pub fn outdated(tags: &[(String, Option<String>)]) -> Result<Vec<Option<Outdated>>, String> {
    let mut titles: Vec<String> = Vec::new();
    for (k, v) in tags {
        for t in [Some(format!("Key:{k}")), v.as_ref().map(|v| format!("Tag:{k}={v}"))].into_iter().flatten() {
            if !titles.contains(&t) {
                titles.push(t);
            }
        }
    }
    // Title → (status item, replacement item ids).
    let mut found: std::collections::HashMap<String, (String, Vec<String>)> = Default::default();
    for chunk in titles.chunks(50) {
        let url = format!(
            "{WIKI}/w/api.php?action=wbgetentities&sites=wiki&props=claims|sitelinks&format=json&titles={}",
            chunk.iter().map(|t| encode(t)).collect::<Vec<_>>().join("|")
        );
        let answer = get(&url)?;
        for e in answer["entities"].as_object().into_iter().flat_map(|m| m.values()) {
            let Some(title) = e["sitelinks"]["wiki"]["title"].as_str() else { continue };
            let status = claims(e, "P6").find_map(|v| v["id"].as_str()).unwrap_or("").to_string();
            let ids = claims(e, "P17").filter_map(|v| v["id"].as_str().map(str::to_string)).collect();
            found.insert(title.to_string(), (status, ids));
        }
    }
    // What the outdated ones point to.
    let wanted: Vec<String> = found.values().filter(|(s, _)| outdated_status(s)).flat_map(|(_, ids)| ids.clone()).collect();
    let mut names: std::collections::HashMap<String, String> = Default::default();
    for chunk in wanted.chunks(50) {
        let url = format!("{WIKI}/w/api.php?action=wbgetentities&props=claims&format=json&ids={}", chunk.join("|"));
        if let Ok(a) = get(&url) {
            for id in chunk {
                if let Some(n) = claims(&a["entities"][id.as_str()], "P19").chain(claims(&a["entities"][id.as_str()], "P16")).find_map(Value::as_str) {
                    names.insert(id.clone(), n.to_string());
                }
            }
        }
    }
    let make = |(status, ids): &(String, Vec<String>), whole_key: bool| Outdated {
        status: status_name(status).unwrap_or_default().to_string(),
        whole_key,
        replaced_by: ids.iter().filter_map(|i| names.get(i).cloned()).collect(),
    };
    Ok(tags
        .iter()
        .map(|(k, v)| {
            let tag = v.as_ref().and_then(|v| found.get(&format!("Tag:{k}={v}")));
            let key = found.get(&format!("Key:{k}"));
            match (tag, key) {
                (Some(t), _) if outdated_status(&t.0) => Some(make(t, false)),
                (_, Some(k)) if outdated_status(&k.0) => Some(make(k, true)),
                _ => None,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_urls() {
        assert_eq!(page_url("ES:Tag:highway=residential"), "https://wiki.openstreetmap.org/wiki/ES:Tag:highway%3Dresidential");
        assert_eq!(page_url("Key:name:es"), "https://wiki.openstreetmap.org/wiki/Key:name:es");
        assert_eq!(page_url("Tag:shop=doityourself"), "https://wiki.openstreetmap.org/wiki/Tag:shop%3Ddoityourself");
    }

}
