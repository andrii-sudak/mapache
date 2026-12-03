//! Every request Mapache makes goes out through here: one User-Agent
//! (with `MAPACHE_CONTACT`, see `api::user_agent`), and time limits, so a
//! server that stops answering gives an error instead of holding a thread
//! (and the app's one background job) for ever.
//!
//! The limit is on silence, not on the whole download: `READ` without a
//! byte ends the request, however long a big download takes while data
//! keeps coming. The OSM API and Overpass think before answering a big
//! area (Overpass for as long as its `[timeout:]`), so they get
//! `SLOW_READ`. A caller that wants a total limit too (map tiles: an old
//! tile is worth nothing) adds `timeout_global` to [`config`].

use std::sync::OnceLock;
use std::time::Duration;

use crate::api::user_agent;

/// How long a server may stay silent (no byte) before the request fails.
pub const READ: Duration = Duration::from_secs(60);
/// The same for servers that work out a big answer before sending any of
/// it (the OSM API's map call, Overpass, uploads).
pub const SLOW_READ: Duration = Duration::from_secs(300);
/// How long finding and connecting to a server may take.
pub const CONNECT: Duration = Duration::from_secs(20);

/// An agent's settings: the User-Agent, connecting within [`CONNECT`],
/// and `read` of silence at most. Callers add theirs (status codes as
/// answers, a total limit) and build it.
pub fn config(read: Duration) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder().user_agent(user_agent()).timeout_connect(Some(CONNECT)).timeout_per_read(Some(read)).timeout_per_write(Some(read))
}

/// The shared agent (its connections are reused): [`READ`]; an HTTP error
/// status is an `Err`.
pub fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| config(READ).build().into())
}

/// As [`agent`], with [`SLOW_READ`].
pub fn slow_agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| config(SLOW_READ).build().into())
}

/// As [`slow_agent`], with answers whatever their status (Overpass says
/// why it refused a query in the body).
pub fn slow_status_agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| config(SLOW_READ).http_status_as_error(false).build().into())
}

/// An agent whose answers come whatever their status (the API's refusals
/// carry their reason in the body): [`READ`], shared.
pub fn status_agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| config(READ).http_status_as_error(false).build().into())
}

/// An answer's status and body (at most `limit` bytes); errors (not
/// reaching the server, a body too big) start with `what`.
pub fn status_body(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, limit: u64, what: &str) -> Result<(u16, String), String> {
    let mut r = r.map_err(|e| format!("{what}: {e}"))?;
    let status = r.status().as_u16();
    let body = r.body_mut().with_config().limit(limit).read_to_string().map_err(|e| format!("{what}: {e}"))?;
    Ok((status, body))
}

/// The body of an answer of 200 (at most `limit` bytes), else a refusal
/// in `known`'s words ([`refused`]); errors start with `what`.
pub fn ok_body(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, limit: u64, what: &str, known: &[(u16, &str)]) -> Result<String, String> {
    let (status, body) = status_body(r, limit, what)?;
    if status == 200 { Ok(body) } else { Err(refused(what, status, &body, known)) }
}

/// A refusal said for people: what `known` says for this status, else the
/// status and the start of the server's reason.
pub fn refused(what: &str, status: u16, body: &str, known: &[(u16, &str)]) -> String {
    match known.iter().find(|(s, _)| *s == status) {
        Some((_, said)) => said.to_string(),
        None => format!("{what}: the server answered {status}: {}", body.chars().take(200).collect::<String>()),
    }
}

/// As [`agent`], also giving up after 30 s in all: small answers that
/// shouldn't take long (the offsets database, a pack from an address).
pub fn brief_agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| config(READ).timeout_global(Some(Duration::from_secs(30))).build().into())
}

/// An agent of its own (held by its caller, connections reused): [`READ`],
/// at most `connect` to connect and `total` in all (map tiles, terrain
/// pieces: late is worth nothing, the next one is asked meanwhile).
pub fn timed(connect: Duration, total: Duration) -> ureq::Agent {
    config(READ).timeout_connect(Some(connect)).timeout_global(Some(total)).build().into()
}

/// The text at `url` (at most 10 MB); errors start with `what`.
pub fn get_text(url: &str, what: &str) -> Result<String, String> {
    get_text_with(agent(), url, 10 << 20, what)
}

/// The text at `url` through `agent`, at most `limit` bytes; errors start
/// with `what`.
pub fn get_text_with(agent: &ureq::Agent, url: &str, limit: u64, what: &str) -> Result<String, String> {
    agent.get(url).call().map_err(|e| format!("{what}: {e}"))?.into_body().with_config().limit(limit).read_to_string().map_err(|e| format!("{what}: {e}"))
}

/// The JSON at `url` (at most 10 MB); errors start with `what`.
pub fn get_json(url: &str, what: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(&get_text(url, what)?).map_err(|e| format!("{what}: bad answer: {e}"))
}

/// The bytes at `url`, at most `limit`; errors start with `what`.
pub fn get_bytes(url: &str, limit: u64, what: &str) -> Result<Vec<u8>, String> {
    agent().get(url).call().map_err(|e| format!("{what}: {e}"))?.into_body().with_config().limit(limit).read_to_vec().map_err(|e| format!("{what}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn refusals_in_words() {
        let known = [(404, "no such changeset on this server")];
        assert_eq!(refused("changesets", 404, "", &known), "no such changeset on this server");
        assert_eq!(refused("changesets", 409, "Changeset 7 is closed", &known), "changesets: the server answered 409: Changeset 7 is closed", "an unknown status says the server's reason");
    }

    /// A server that answers the headers, then says nothing: the request
    /// ends with an error after the silence limit, not never.
    #[test]
    fn a_silent_server_is_an_error() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nhalf");
                std::thread::sleep(Duration::from_secs(5));
            }
        });
        let agent: ureq::Agent = config(Duration::from_millis(300)).build().into();
        let started = std::time::Instant::now();
        let got = agent.get(&format!("http://{addr}/")).call().and_then(|r| r.into_body().read_to_string());
        assert!(got.is_err(), "{got:?}");
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    }
}
