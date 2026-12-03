//! OSM notes: read the notes of an area, open new ones, comment, close
//! and reopen (writing needs a token with the write_notes permission).


use mapache_core::{BBox, LatLon};
use serde_json::Value;

use crate::url::encode;

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub date: String,
    pub user: String,
    /// opened, commented, closed, reopened…
    pub action: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: i64,
    pub at: LatLon,
    pub open: bool,
    pub comments: Vec<Comment>,
}

fn parse_note(f: &Value) -> Option<Note> {
    let c = f["geometry"]["coordinates"].as_array()?;
    let p = &f["properties"];
    Some(Note {
        id: p["id"].as_i64()?,
        at: LatLon::from_degrees(c.get(1)?.as_f64()?, c.first()?.as_f64()?),
        open: p["status"].as_str() == Some("open"),
        comments: p["comments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| Comment {
                date: c["date"].as_str().unwrap_or("").chars().take(16).collect(),
                user: c["user"].as_str().unwrap_or("anonymous").to_string(),
                action: c["action"].as_str().unwrap_or("").to_string(),
                text: c["text"].as_str().unwrap_or("").to_string(),
            })
            .collect(),
    })
}

pub fn parse_list(json: &str) -> Result<Vec<Note>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("notes: {e}"))?;
    Ok(v["features"].as_array().into_iter().flatten().filter_map(parse_note).collect())
}

/// The body of an answer of 200, else a refusal in `known`'s words.
fn answer(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, known: &[(u16, &str)]) -> Result<String, String> {
    crate::http::ok_body(r, 10 << 20, "notes", known)
}

/// Notes in an area: open ones and those closed in the last week. Blocks.
pub fn fetch(api: &str, b: &BBox) -> Result<Vec<Note>, String> {
    let url = format!("{api}/notes.json?bbox={:.6},{:.6},{:.6},{:.6}&limit=500&closed=7", b.min.lon(), b.min.lat(), b.max.lon(), b.max.lat());
    parse_list(&answer(crate::http::status_agent().get(&url).call(), &[])?)
}

fn write(api: &str, token: &str, path: &str) -> Result<Note, String> {
    let r = crate::http::status_agent().post(&format!("{api}{path}")).header("Authorization", &format!("Bearer {token}")).send_empty();
    let permission = "the server refused, so sign in again (notes need the \"modify notes\" permission)";
    let body = answer(r, &[(401, permission), (403, permission), (404, "no such note on this server"), (409, "the note was already closed or reopened")])?;
    let v: Value = serde_json::from_str(&body).map_err(|e| format!("notes: {e}"))?;
    parse_note(&v).ok_or_else(|| "notes: unexpected answer".into())
}

impl Note {
    /// As the editor's note actions answer: `{id, lat, lon, open,
    /// comments: [{date, user, action, text}]}`.
    pub fn to_json(&self) -> Value {
        let comments: Vec<Value> = self.comments.iter().map(|c| serde_json::json!({ "date": c.date, "user": c.user, "action": c.action, "text": c.text })).collect();
        serde_json::json!({ "id": self.id, "lat": self.at.lat(), "lon": self.at.lon(), "open": self.open, "comments": comments })
    }

    /// Back from [`Note::to_json`].
    pub fn from_json(v: &Value) -> Option<Note> {
        let s = |c: &Value, k: &str| c[k].as_str().unwrap_or("").to_string();
        Some(Note {
            id: v["id"].as_i64()?,
            at: LatLon::from_degrees(v["lat"].as_f64()?, v["lon"].as_f64()?),
            open: v["open"].as_bool()?,
            comments: v["comments"].as_array()?.iter().map(|c| Comment { date: s(c, "date"), user: s(c, "user"), action: s(c, "action"), text: s(c, "text") }).collect(),
        })
    }
}

pub fn create(api: &str, token: &str, at: LatLon, text: &str) -> Result<Note, String> {
    write(api, token, &format!("/notes.json?lat={:.7}&lon={:.7}&text={}", at.lat(), at.lon(), encode(text)))
}

/// Comment on a note; `close`/`reopen` change its state with the text.
pub fn act(api: &str, token: &str, id: i64, text: &str, what: &str) -> Result<Note, String> {
    let verb = match what {
        "close" => "close",
        "reopen" => "reopen",
        _ => "comment",
    };
    let q = if text.trim().is_empty() { String::new() } else { format!("?text={}", encode(text.trim())) };
    write(api, token, &format!("/notes/{id}/{verb}.json{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_as_json_and_back() {
        let n = Note { id: 7, at: LatLon::from_degrees(19.43, -99.13), open: false, comments: vec![Comment { date: "2026-11-27 10:00".into(), user: "ana".into(), action: "closed".into(), text: "fixed".into() }] };
        assert_eq!(Note::from_json(&n.to_json()), Some(n));
    }

    #[test]
    fn parses_notes() {
        let json = r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[2.34,48.85]},
          "properties":{"id":5638886,"status":"open","comments":[{"date":"2026-11-18 15:13:43 UTC","action":"opened","text":"73 bis boulevard"},{"date":"2026-11-18 16:00:00 UTC","user":"ana","action":"commented","text":"fixed?"}]}}]}"#;
        let n = &parse_list(json).unwrap()[0];
        assert_eq!((n.id, n.open, n.comments.len()), (5638886, true, 2));
        assert_eq!(n.comments[0].user, "anonymous");
        assert_eq!(n.comments[1].date, "2026-11-18 16:00");
    }
}

