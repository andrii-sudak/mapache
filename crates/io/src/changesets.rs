//! Changesets of the signed-in mapper (JOSM's Changeset manager): list
//! them, read one with its discussion, close an open one, comment on it
//! (that needs the write_changeset_comments permission).


use mapache_core::{BBox, LatLon};
use serde_json::Value;

use crate::osm_auth::Server;
use crate::url::encode;

#[derive(Clone, Debug, PartialEq)]
pub struct Changeset {
    pub id: u64,
    pub open: bool,
    pub user: String,
    /// The user's id (0: not known).
    pub uid: u64,
    /// "2026-11-20 14:05" (UTC).
    pub created_at: String,
    pub closed_at: Option<String>,
    pub changes: u64,
    pub comments: u64,
    pub tags: Vec<(String, String)>,
    /// Where its edits are; none for an empty one.
    pub bbox: Option<BBox>,
}

impl Changeset {
    pub fn tag(&self, k: &str) -> Option<&str> {
        self.tags.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
    }

    /// As the editor's changeset actions answer: `{id, open, user, uid,
    /// created_at, closed_at, changes, comments, tags, bbox}` (`bbox`
    /// `[min_lat, min_lon, max_lat, max_lon]` or null).
    pub fn to_json(&self) -> Value {
        let tags: serde_json::Map<String, Value> = self.tags.iter().map(|(k, v)| (k.clone(), Value::from(v.as_str()))).collect();
        let bbox = self.bbox.map(|b| serde_json::json!(b.swne()));
        serde_json::json!({ "id": self.id, "open": self.open, "user": self.user, "uid": self.uid, "created_at": self.created_at, "closed_at": self.closed_at, "changes": self.changes, "comments": self.comments, "tags": tags, "bbox": bbox })
    }

    /// Back from [`Changeset::to_json`].
    pub fn from_json(v: &Value) -> Option<Changeset> {
        let mut tags = mapache_core::json::string_pairs(Some(&v["tags"]).filter(|t| t.is_object())?);
        tags.sort();
        let bbox = v["bbox"].as_array().and_then(|a| Some(BBox::from_degrees(a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?)));
        Some(Changeset {
            id: v["id"].as_u64()?,
            open: v["open"].as_bool()?,
            user: v["user"].as_str()?.to_string(),
            uid: v["uid"].as_u64().unwrap_or(0),
            created_at: v["created_at"].as_str()?.to_string(),
            closed_at: v["closed_at"].as_str().map(str::to_string),
            changes: v["changes"].as_u64()?,
            comments: v["comments"].as_u64()?,
            tags,
            bbox,
        })
    }
}

impl Comment {
    pub fn to_json(&self) -> Value {
        serde_json::json!({ "date": self.date, "user": self.user, "text": self.text })
    }

    pub fn from_json(v: &Value) -> Option<Comment> {
        Some(Comment { date: v["date"].as_str()?.to_string(), user: v["user"].as_str()?.to_string(), text: v["text"].as_str()?.to_string() })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub date: String,
    pub user: String,
    pub text: String,
}

/// "2026-11-20T14:05:31Z" → "2026-11-20 14:05" (anything else as it is).
fn when(v: &Value) -> Option<String> {
    v.as_str().map(|s| mapache_core::timestamp::parse(s).map_or_else(|| s.to_string(), mapache_core::timestamp::minutes))
}

fn parse(c: &Value) -> Option<Changeset> {
    let num = |k: &str| c[k].as_f64();
    let bbox = match (num("min_lat"), num("min_lon"), num("max_lat"), num("max_lon")) {
        (Some(a), Some(b), Some(cc), Some(d)) => Some(BBox::from_degrees(a, b, cc, d)),
        _ => None,
    };
    let mut tags = mapache_core::json::string_pairs(&c["tags"]);
    tags.sort();
    Some(Changeset {
        id: c["id"].as_u64()?,
        open: c["open"].as_bool().unwrap_or(false),
        user: c["user"].as_str().unwrap_or("").to_string(),
        uid: c["uid"].as_u64().unwrap_or(0),
        created_at: when(&c["created_at"]).unwrap_or_default(),
        closed_at: when(&c["closed_at"]),
        changes: c["changes_count"].as_u64().unwrap_or(0),
        comments: c["comments_count"].as_u64().unwrap_or(0),
        tags,
        bbox,
    })
}

pub fn parse_list(json: &str) -> Result<Vec<Changeset>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("changesets: {e}"))?;
    Ok(v["changesets"].as_array().into_iter().flatten().filter_map(parse).collect())
}

pub fn parse_one(json: &str) -> Result<(Changeset, Vec<Comment>), String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("changesets: {e}"))?;
    let c = &v["changeset"];
    let cs = parse(c).ok_or("changesets: unexpected answer")?;
    let comments = c["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["visible"].as_bool() != Some(false))
        .map(|x| Comment { date: when(&x["date"]).unwrap_or_default(), user: x["user"].as_str().unwrap_or("").to_string(), text: x["text"].as_str().unwrap_or("").to_string() })
        .collect();
    Ok((cs, comments))
}

/// The body of an answer of 200, else a refusal in `known`'s words.
fn answer(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, known: &[(u16, &str)]) -> Result<String, String> {
    crate::http::ok_body(r, 10 << 20, "changesets", known)
}

const SIGN_IN: (u16, &str) = (401, "the server refused, so sign in again");
const NO_CHANGESET: (u16, &str) = (404, "no such changeset on this server");

/// A mapper's latest changesets (open ones too), newest first. Blocks.
/// By the user's id when known (`uid` not 0: a renamed account still
/// finds its own), else by display name.
pub fn mine(server: &Server, uid: u64, user: &str, limit: usize) -> Result<Vec<Changeset>, String> {
    let who = if uid != 0 { format!("user={uid}") } else { format!("display_name={}", encode(user)) };
    let url = format!("{}/changesets.json?{who}&limit={}", server.api(), limit.clamp(1, 100));
    parse_list(&answer(crate::http::status_agent().get(&url).call(), &[(404, "no such user on this server")])?)
}

/// One changeset with its discussion. Blocks.
pub fn discussion(server: &Server, id: u64) -> Result<(Changeset, Vec<Comment>), String> {
    let url = format!("{}/changeset/{id}.json?include_discussion=true", server.api());
    parse_one(&answer(crate::http::status_agent().get(&url).call(), &[NO_CHANGESET])?)
}

/// Close an open changeset of the token's owner. Blocks.
pub fn close(server: &Server, token: &str, id: u64) -> Result<(), String> {
    let r = crate::http::status_agent().put(&format!("{}/changeset/{id}/close", server.api())).header("Authorization", &format!("Bearer {token}")).send_empty();
    answer(r, &[SIGN_IN, (403, "the server refused, so sign in again"), NO_CHANGESET, (409, "only an open changeset of yours can be closed")]).map(|_| ())
}

/// Add a comment to a changeset's discussion. Blocks.
pub fn comment(server: &Server, token: &str, id: u64, text: &str) -> Result<(), String> {
    let r = crate::http::status_agent()
        .post(&format!("{}/changeset/{id}/comment", server.api()))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(format!("text={}", encode(text.trim())));
    let permission = "the server refused, so sign in again (commenting needs the \"comment on changesets\" permission)";
    answer(r, &[(401, permission), (403, permission), NO_CHANGESET]).map(|_| ())
}

/// Where a changeset's edits are, to frame them.
pub fn center(c: &Changeset) -> Option<LatLon> {
    c.bbox.map(|b| b.center())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changeset_as_json_and_back() {
        let c = Changeset { id: 9, open: true, user: "ana".into(), uid: 1, created_at: "2026-11-27 10:00".into(), closed_at: None, changes: 3, comments: 1, tags: vec![("comment".into(), "Benches".into())], bbox: Some(BBox::from_degrees(19.4, -99.2, 19.5, -99.1)) };
        assert_eq!(Changeset::from_json(&c.to_json()), Some(c));
        let m = Comment { date: "2026-11-27 10:05".into(), user: "bo".into(), text: "thanks".into() };
        assert_eq!(Comment::from_json(&m.to_json()), Some(m));
    }

    #[test]
    fn parses_changesets_and_a_discussion() {
        let list = r#"{"version":"0.6","changesets":[
          {"id":712,"created_at":"2026-11-20T14:05:31Z","open":true,"comments_count":0,"changes_count":3,"user":"ana","uid":1,"tags":{"comment":"Added benches","created_by":"Mapache"}},
          {"id":700,"created_at":"2026-11-19T10:00:00Z","closed_at":"2026-11-19T10:01:00Z","open":false,"comments_count":2,"changes_count":12,"min_lat":19.4,"min_lon":-99.2,"max_lat":19.5,"max_lon":-99.1,"user":"ana","uid":1,"tags":{}}]}"#;
        let v = parse_list(list).unwrap();
        assert_eq!(v.len(), 2);
        assert!(v[0].open && v[0].bbox.is_none() && v[0].tag("comment") == Some("Added benches"));
        assert_eq!(v[0].created_at, "2026-11-20 14:05");
        assert_eq!((v[1].changes, v[1].comments, v[1].closed_at.as_deref()), (12, 2, Some("2026-11-19 10:01")));
        assert!(center(&v[1]).is_some());
        let one = r#"{"changeset":{"id":700,"open":false,"user":"ana","created_at":"2026-11-19T10:00:00Z","comments_count":2,"changes_count":12,"tags":{},
          "comments":[{"id":1,"visible":true,"date":"2026-11-19T12:00:00Z","uid":2,"user":"bo","text":"Is this right?"},{"id":2,"visible":false,"date":"x","user":"spam","text":"hidden"}]}}"#;
        let (c, comments) = parse_one(one).unwrap();
        assert_eq!(c.id, 700);
        assert_eq!(comments, [Comment { date: "2026-11-19 12:00".into(), user: "bo".into(), text: "Is this right?".into() }]);
    }

    /// The development server answers for a mapper's changesets without
    /// signing in.
    #[test]
    #[ignore]
    fn live_changesets_of_a_mapper() {
        let v = mine(&Server::dev(), 0, "mapache_does_not_exist_test", 5);
        assert!(v.is_err() || v.unwrap().is_empty());
    }
}
