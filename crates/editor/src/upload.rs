//! The upload as a plan, as downloads are (`download.rs`): `osm.upload`'s
//! checks on the session (`Editor::plan_upload`), the sending apart
//! (`Upload::send`, which may run on another thread and also checks the
//! changeset to upload into, a question to the server), and the server's
//! answer applied (`Editor::upload_done`). `Editor::run` does the three in
//! a row; the app sends on its loader thread. Never journaled: replaying
//! a script must not upload again.

use mapache_io::upload::{Prepared, Tags, Target, Uploaded};
use serde_json::{json, Value};

use crate::{Account, Editor};

/// Changes ready to send.
pub struct Upload {
    pub account: Account,
    pub osc: Prepared,
    pub tags: Tags,
    /// An open changeset of the mapper's to upload into, checked when
    /// sent.
    pub into: Option<u64>,
    pub keep_open: bool,
    /// How many changes.
    pub total: usize,
}

impl Upload {
    /// Send it (blocks: off the interface's thread). `progress` hears
    /// (changes sent, total) after each part.
    pub fn send(&self, progress: &mut dyn FnMut(usize, usize)) -> Result<Uploaded, String> {
        let server = self.account.server();
        // Into an open changeset of the mapper's, when given: it must be
        // theirs and open; its size counts against the limit.
        let into = match self.into {
            Some(id) => {
                let (cs, _) = mapache_io::changesets::discussion(&server, id)?;
                if !cs.open || !self.account.is(cs.uid, &cs.user) {
                    return Err(format!("changeset {id} isn't an open changeset of yours"));
                }
                Some((id, cs.changes as usize))
            }
            None => None,
        };
        mapache_io::upload::upload_prepared(&server, &self.account.token, &self.osc, &self.tags, Target { into, keep_open: self.keep_open }, progress)
    }
}

/// What an upload did.
pub struct UploadOutcome {
    pub changesets: Vec<u64>,
    /// Changes that went through, of `total`.
    pub uploaded: usize,
    pub total: usize,
    /// Why it stopped before the end (what went through is applied).
    pub error: Option<String>,
    pub server: String,
}

impl UploadOutcome {
    /// As `osm.upload` answers.
    pub fn into_result(self) -> Result<Value, String> {
        match self.error {
            Some(e) => {
                let (n, total) = (self.uploaded, self.total);
                let list = self.changesets.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
                Err(format!("uploaded {n} of {total} changes (changesets {list}), then stopped ({e})"))
            }
            None => Ok(json!({ "changesets": self.changesets, "uploaded": self.uploaded, "server": self.server })),
        }
    }
}

impl Editor {
    /// `osm.upload`'s checks, and its changes ready to send: a comment, no
    /// conflicts waiting, an account, changes (all of the active layer's,
    /// or of `ids`), a server they may go to, no validation errors.
    pub fn plan_upload(&self, p: &Value) -> Result<Upload, String> {
        let comment = crate::actions::str_param(p, "comment").unwrap_or("").trim().to_string();
        if comment.is_empty() {
            return Err("a changeset comment is required".into());
        }
        // What clashed with the server last time would clash again (or,
        // uploaded over, undo someone's edit): decided first.
        if !self.conflicts.is_empty() {
            return Err("resolve the conflicts with the server first (conflict.choose, conflict.apply)".into());
        }
        let source = p.get("source").and_then(Value::as_str).unwrap_or("").to_string();
        let account = self.account_param(p)?;
        let only = match p.get("ids") {
            Some(_) => Some(self.ids_param(p, false)?),
            None => None,
        };
        let l = self.layer().ok_or("no layer")?;
        let changes = match &only {
            Some(ids) => l.ds.changes_of(ids.iter().copied()),
            None => l.ds.changes(),
        };
        if changes.is_empty() {
            return Err(if only.is_some() { "none of these objects has changes to upload" } else { "there are no changes to upload" }.into());
        }
        if let Some(why) = l.upload_blocker(&account.server()) {
            return Err(why);
        }
        let errors = crate::upload_errors(&l.ds, &changes);
        if errors > 0 {
            return Err(format!("{errors} validation errors; fix them before uploading"));
        }
        let review = p.get("review").and_then(Value::as_bool).unwrap_or(false);
        let extra: Vec<(String, String)> = p.get("tags").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect()).unwrap_or_default();
        let tags = mapache_io::upload::with_extra(mapache_io::upload::default_tags(&comment, &source, review), &extra);
        Ok(Upload {
            account,
            osc: mapache_io::upload::prepare(&l.ds, &changes),
            tags,
            into: p.get("changeset").and_then(Value::as_u64),
            keep_open: p.get("keep_open").and_then(Value::as_bool).unwrap_or(false),
            total: changes.len(),
        })
    }

    /// The server's answer applied to the active layer: what went through
    /// first (kept or not, the unsure part mustn't cost the parts before
    /// it their ids), then an unsure part noted, so uploads stop until it
    /// is checked.
    pub fn upload_done(&mut self, total: usize, up: Uploaded, server: &str) -> UploadOutcome {
        self.finish_upload(&up.changesets, &up.results);
        let kept = up.unsure.clone().map(crate::config::keep_unsure).transpose();
        let error = up.error.map(|e| match kept {
            Err(k) => format!("{e} (and it couldn't be noted to stop uploads until checked: {k}; check the changeset before uploading again)"),
            Ok(_) => e,
        });
        UploadOutcome { changesets: up.changesets, uploaded: up.results.len(), total, error, server: server.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_by_id_when_known_else_by_name() {
        let a = Account { server: Server::dev().web, uid: 7, user: "ana".into(), token: "t".into(), permissions: Vec::new(), default: false };
        assert!(a.is(7, "ana_renamed"), "a new display name is still them");
        assert!(!a.is(8, "ana"), "another user who took the old name isn't");
        let old = Account { uid: 0, ..a };
        assert!(old.is(8, "ana") && !old.is(7, "bo"), "an account kept before ids: by name");
    }
    use mapache_io::osm_auth::Server;

    #[test]
    fn a_plan_has_the_checks_and_the_changes() {
        let mut e = Editor::new();
        e.run_id("file.new", json!({})).unwrap();
        e.run_id("draw.node", json!({ "lat": 0.0, "lon": 0.0, "tags": { "amenity": "bench" } })).unwrap();
        let p = json!({ "comment": "A bench", "changeset": 42, "keep_open": true, "tags": { "hashtags": "#x" } });
        assert!(e.plan_upload(&p).err().unwrap().contains("sign in"), "an account first");
        e.server = Server::dev();
        e.accounts = vec![Account { server: Server::dev().web, uid: 1, user: "ana".into(), token: "t".into(), permissions: Vec::new(), default: false }];
        let named = json!({ "comment": "A bench", "account": "bo" });
        assert!(e.plan_upload(&named).err().unwrap().contains("no account \"bo\""), "a name not signed in is an error, never the default");
        assert!(e.plan_upload(&json!({ "comment": " " })).err().unwrap().contains("comment"));
        let Ok(u) = e.plan_upload(&p) else { panic!("a plan") };
        assert_eq!((u.total, u.into, u.keep_open), (1, Some(42), true), "the changeset to go into is checked when sent");
        assert!(u.tags.iter().any(|(k, v)| k == "hashtags" && v == "#x"));
        // What came back, all through: the answer as osm.upload gives it.
        let up = Uploaded { changesets: vec![7], results: Vec::new(), error: None, unsure: None };
        let v = e.upload_done(1, up, &Server::dev().web).into_result().unwrap();
        assert_eq!(v["changesets"], json!([7]));
    }
}
