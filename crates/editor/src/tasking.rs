//! Tasking Manager tasks met through remote control. The Tasking
//! Manager's JOSM button sends a task's boundary as an import of
//! `…/api/v2/projects/{project}/tasks/queries/xml/?tasks={ids}`
//! (marked never to upload): that layer opens as a reference layer and
//! knows its task, so the review can point out edits outside it and the
//! task's page is a click away. Nothing here talks to the Tasking
//! Manager's API: the task is locked, marked and validated on its site.

use mapache_core::{DataSet, LatLon, Prim};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TaskArea {
    /// The API's base, up to `/projects/` (`https://…/api/v2`).
    pub api: String,
    pub project: u64,
    pub tasks: Vec<u64>,
    /// The Tasking Manager's site (`https://tasks.hotosm.org`), from the
    /// request's origin, when the browser sent it.
    pub site: Option<String>,
}

impl TaskArea {
    /// The task an import URL is about, if it is a Tasking Manager task's
    /// boundary.
    pub fn from_url(url: &str, site: Option<&str>) -> Option<TaskArea> {
        let at = url.find("/projects/")?;
        let (api, rest) = (&url[..at], &url[at + "/projects/".len()..]);
        if !(api.starts_with("https://") || api.starts_with("http://")) {
            return None;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let project: u64 = rest[..digits].parse().ok()?;
        let rest = &rest[digits..];
        if !(rest.starts_with("/tasks/queries/xml") || rest.starts_with("/tasks/queries/gpx")) {
            return None;
        }
        let query = rest.split_once('?')?.1;
        let ids = query.split('&').find_map(|kv| kv.strip_prefix("tasks="))?;
        let tasks: Vec<u64> = ids.split([',', ' ']).filter(|t| !t.is_empty()).map(|t| t.parse().ok()).collect::<Option<_>>()?;
        if tasks.is_empty() {
            return None;
        }
        Some(TaskArea { api: api.to_string(), project, tasks, site: site.and_then(origin) })
    }

    /// The boundary's URL again (to reopen it, e.g. from a session).
    pub fn boundary_url(&self) -> String {
        format!("{}/projects/{}/tasks/queries/xml/?tasks={}", self.api, self.project, self.tasks.iter().map(u64::to_string).collect::<Vec<_>>().join(","))
    }

    /// The project's task page on the Tasking Manager's site.
    pub fn page(&self) -> Option<String> {
        Some(format!("{}/projects/{}/tasks", self.site.as_ref()?, self.project))
    }

    /// The task numbers, `12` or `12, 13`.
    pub fn task_list(&self) -> String {
        self.tasks.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
    }
}

/// A site's origin (`https://host[:port]`), or nothing for anything else.
fn origin(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/');
    let host = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"))?;
    let ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    ok.then(|| s.to_string())
}

/// Changed objects (created or modified, not deleted) none of whose
/// points is inside any of the areas.
pub fn outside(ds: &DataSet, areas: &[&[LatLon]]) -> Vec<Prim> {
    let inside = |p: LatLon| areas.iter().any(|r| mapache_core::geo::ring_contains(r, p));
    let mut out = Vec::new();
    let changes = ds.changes();
    for p in changes.created.iter().chain(&changes.modified).copied() {
        if !ds.is_live(p) {
            continue;
        }
        // A way's untagged points go with their way.
        if let Prim::Node(n) = p
            && ds.tags(p).is_empty()
            && ds.ways_of(n).next().is_some()
        {
            continue;
        }
        let any_in = match p {
            Prim::Node(n) => inside(ds.coord(n)),
            Prim::Way(w) => ds.way(w).nodes.iter().any(|&n| inside(ds.coord(n))),
            Prim::Relation(r) => ds.relation(r).members.iter().any(|m| match m.prim {
                Prim::Node(n) => inside(ds.coord(n)),
                Prim::Way(w) => ds.way(w).nodes.iter().any(|&n| inside(ds.coord(n))),
                // Relations of relations: not looked into.
                Prim::Relation(_) => true,
            }),
        };
        if !any_in {
            out.push(p);
        }
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_task_boundary_url() {
        let t = TaskArea::from_url("https://tasking-manager-production-api.hotosm.org/api/v2/projects/17232/tasks/queries/xml/?tasks=1", Some("https://tasks.hotosm.org")).unwrap();
        assert_eq!(t.api, "https://tasking-manager-production-api.hotosm.org/api/v2");
        assert_eq!((t.project, t.tasks.clone()), (17232, vec![1]));
        assert_eq!(t.page().as_deref(), Some("https://tasks.hotosm.org/projects/17232/tasks"));
        assert_eq!(TaskArea::from_url(&t.boundary_url(), t.site.as_deref()), Some(t));
        let t = TaskArea::from_url("https://tm.example.org/api/v2/projects/5/tasks/queries/gpx/?as_file=false&tasks=12,13", None).unwrap();
        assert_eq!(t.tasks, [12, 13]);
        assert_eq!(t.task_list(), "12, 13");
        assert_eq!(t.page(), None);
    }

    #[test]
    fn changes_outside_the_boundary() {
        // A square task, -1..1 degrees.
        let area = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(a, b)| LatLon::from_degrees(a, b));
        let xml = r#"<osm version="0.6">
            <node id="-1" lat="0.5" lon="0.5"><tag k="amenity" v="bench"/></node>
            <node id="-2" lat="3" lon="3"><tag k="amenity" v="bench"/></node>
            <node id="-3" lat="0.5" lon="0"/><node id="-4" lat="0.5" lon="2"/>
            <node id="-5" lat="5" lon="5"/><node id="-6" lat="5" lon="6"/>
            <way id="-7"><nd ref="-3"/><nd ref="-4"/><tag k="highway" v="path"/></way>
            <way id="-8"><nd ref="-5"/><nd ref="-6"/><tag k="highway" v="path"/></way>
            <node id="7" version="1" lat="4" lon="4"><tag k="amenity" v="bench"/></node>
        </osm>"#;
        let (ds, _) = mapache_io::osm_xml::read(xml.as_bytes()).unwrap();
        let out: Vec<String> = ds.id_strings(outside(&ds, &[&area]));
        // The bench outside and the path outside; a path half in is in;
        // a way's untagged points go with it; unchanged objects don't count.
        assert_eq!(out, ["n-2", "w-8"]);
    }

    #[test]
    fn other_urls_are_not_tasks() {
        for u in [
            "https://example.org/data.osm",
            "https://tm.example.org/api/v2/projects/5/",
            "https://tm.example.org/api/v2/projects/x/tasks/queries/xml/?tasks=1",
            "https://tm.example.org/api/v2/projects/5/tasks/queries/xml/",
            "https://tm.example.org/api/v2/projects/5/tasks/queries/xml/?tasks=a",
            "file:///api/v2/projects/5/tasks/queries/xml/?tasks=1",
        ] {
            assert!(TaskArea::from_url(u, None).is_none(), "{u}");
        }
        // A site that isn't an origin is left out.
        let t = TaskArea::from_url("https://tm.example.org/api/v2/projects/5/tasks/queries/xml/?tasks=1", Some("javascript:alert(1)")).unwrap();
        assert_eq!(t.site, None);
    }
}
