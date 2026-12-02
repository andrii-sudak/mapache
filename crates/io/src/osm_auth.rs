//! Signing in to an OSM server with OAuth 2 (authorization code + PKCE).
//!
//! Mapache is a public client: it has a client id but no secret. The flow:
//! open the server's authorize page in the browser, receive the code on a
//! loopback address (`http://127.0.0.1:8765/callback`), exchange it for a
//! token. Nothing but the token is ever stored, and no password passes
//! through the app.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::url::{decode_form, encode};

/// An OSM server: the website (for OAuth) and its API. What it is (its
/// world, its Overpass…) is in the table of servers ([`ServerInfo`],
/// ADR 0027), looked up by its web address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    pub web: String,
}

/// Where a server's Overpass is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverpassAt {
    None,
    /// OpenStreetMap's: the instance chosen in Settings, with the public
    /// ones to fall back on ([`crate::overpass::endpoint`]).
    Chosen,
    /// Its own, alone (no other instance has its data).
    At(String),
}

/// A server as the table describes it (ADR 0027): the two built in, and
/// those modules add while on ([`set_servers`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    /// How settings, actions and journals name it ("dev", "live", …).
    pub key: String,
    pub name: String,
    /// The website (OAuth, profiles), without a trailing slash.
    pub web: String,
    /// The API, ending in /api/0.6.
    pub api: String,
    /// Whose data it holds: servers of one world share it ("osm": the
    /// development server and openstreetmap.org); data never moves
    /// between worlds (invariant U10).
    pub world: String,
    /// Its coordinates are real places: services of the real world
    /// (brands, Wikidata, photos, terrain…) make sense there.
    pub on_earth: bool,
    /// A map people use: switching to it asks first, uploads say where
    /// they go.
    pub real: bool,
    pub overpass: OverpassAt,
    /// Its Nominatim's search address, if it has one.
    pub nominatim: Option<String>,
    /// The background shown on it unless the user chose one (an imagery
    /// id); None: the usual.
    pub background: Option<String>,
    /// The sites (host names, subdomains included) whose "Edit" links
    /// mean its data (remote control).
    pub sites: Vec<String>,
    /// The OAuth client id of the app's registration there, if the build
    /// has one.
    pub client_id: Option<String>,
    /// What to say before switching to it, beside the usual (its own
    /// rules), if anything.
    pub warning: Option<String>,
}

impl ServerInfo {
    /// A real server of `world`, on Earth, its API at `web`/api/0.6, with
    /// nothing else (no Overpass, Nominatim, sites nor client id): fill
    /// in the rest.
    pub fn new(key: &str, name: &str, web: &str, world: &str) -> ServerInfo {
        let web = web.trim_end_matches('/');
        ServerInfo {
            key: key.into(),
            name: name.into(),
            web: web.into(),
            api: format!("{web}/api/0.6"),
            world: world.into(),
            on_earth: true,
            real: true,
            overpass: OverpassAt::None,
            nominatim: None,
            background: None,
            sites: Vec::new(),
            client_id: None,
            warning: None,
        }
    }
}

/// The built-in servers' websites.
const DEV_WEB: &str = "https://master.apis.dev.openstreetmap.org";
const LIVE_WEB: &str = "https://www.openstreetmap.org";

/// The world of OpenStreetMap's data.
pub const OSM_WORLD: &str = "osm";

/// The servers built in: the development server and openstreetmap.org.
fn built_in() -> [ServerInfo; 2] {
    let id = |s: &'static str| (!s.is_empty()).then(|| s.to_string());
    [
        ServerInfo {
            key: "dev".into(),
            name: "OSM development server".into(),
            web: DEV_WEB.into(),
            api: format!("{DEV_WEB}/api/0.6"),
            world: OSM_WORLD.into(),
            on_earth: true,
            real: false,
            overpass: OverpassAt::None,
            nominatim: Some(crate::geocode::NOMINATIM.into()),
            background: None,
            sites: Vec::new(),
            client_id: id(env!("MAPACHE_BUILT_CLIENT_ID_DEV")),
            warning: None,
        },
        ServerInfo {
            key: "live".into(),
            name: "OpenStreetMap".into(),
            web: LIVE_WEB.into(),
            api: crate::api::DEFAULT_API.into(),
            world: OSM_WORLD.into(),
            on_earth: true,
            real: true,
            overpass: OverpassAt::Chosen,
            nominatim: Some(crate::geocode::NOMINATIM.into()),
            background: None,
            // Every site that isn't another server's sends links to it.
            sites: Vec::new(),
            client_id: id(env!("MAPACHE_BUILT_CLIENT_ID_LIVE")),
            warning: None,
        },
    ]
}

/// Servers added, by who added them (a module's id): each sets its own.
static ADDED: std::sync::RwLock<Vec<(String, Vec<ServerInfo>)>> = std::sync::RwLock::new(Vec::new());

/// The servers `owner` (a module) adds to the table, replacing what it
/// added before; empty: none (the module turned off). A key or web
/// address already in the table is left out: the built-in ones can't be
/// replaced.
pub fn set_servers(owner: &str, servers: Vec<ServerInfo>) {
    let mut added = ADDED.write().unwrap_or_else(|e| e.into_inner());
    added.retain(|(o, _)| o != owner);
    if !servers.is_empty() {
        added.push((owner.to_string(), servers));
    }
}

/// The table: the built-in servers, then those modules added, each key
/// and web address once.
pub fn servers() -> Vec<ServerInfo> {
    let mut out: Vec<ServerInfo> = built_in().into();
    let added = ADDED.read().unwrap_or_else(|e| e.into_inner());
    for s in added.iter().flat_map(|(_, v)| v) {
        if !out.iter().any(|o| o.key == s.key || o.web == s.web) {
            out.push(s.clone());
        }
    }
    out
}

/// The sites of the servers each module adds, kept whether the module is
/// on or not (its id, its name, the sites): a link from one of them while
/// it is off is another map's, not openstreetmap.org's (ADR 0027).
static SITES: std::sync::RwLock<Vec<(String, String, Vec<String>)>> = std::sync::RwLock::new(Vec::new());

/// The sites of the servers module `owner` (named `name`) adds.
pub fn set_sites(owner: &str, name: &str, sites: Vec<String>) {
    let mut all = SITES.write().unwrap_or_else(|e| e.into_inner());
    all.retain(|(o, _, _)| o != owner);
    if !sites.is_empty() {
        all.push((owner.to_string(), name.to_string(), sites));
    }
}

/// The host of an address (`https://host:port/…`), in lower case.
fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    Some(rest.split(['/', ':', '?', '#']).next().unwrap_or("").to_ascii_lowercase())
}

/// Whether `host` is `site` or one of its subdomains.
fn host_is(host: &str, site: &str) -> bool {
    host == site || host.ends_with(&format!(".{site}"))
}

/// The module (its id and name) whose server's sites sent a request from
/// `origin`, on or off.
pub fn module_of_site(origin: &str) -> Option<(String, String)> {
    let host = host_of(origin)?;
    SITES.read().unwrap_or_else(|e| e.into_inner()).iter().find(|(_, _, sites)| sites.iter().any(|s| host_is(&host, s))).map(|(o, n, _)| (o.clone(), n.clone()))
}

/// The OAuth client id to sign in to `server` with: its registration's
/// (the built-in servers' from `MAPACHE_OSM_CLIENT_ID_LIVE`/`_DEV`,
/// `build.rs`; a module's from its own). None for a server outside the
/// table, or a build made without one: it can't sign in there.
pub fn client_id(server: &Server) -> Option<String> {
    server.info().client_id
}

impl Server {
    /// The development server: a sandbox where test edits do no harm.
    pub fn dev() -> Self {
        let [dev, _] = built_in();
        Server { name: dev.name, web: dev.web }
    }
    pub fn live() -> Self {
        let [_, live] = built_in();
        Server { name: live.name, web: live.web }
    }
    /// Every server in the table, in its order.
    pub fn known() -> Vec<Server> {
        servers().into_iter().map(|s| Server { name: s.name, web: s.web }).collect()
    }
    /// What the table says of it. A server outside it (a module turned
    /// off, an address) is a world of its own, real, with no Overpass nor
    /// Nominatim: nothing of another world reaches it.
    pub fn info(&self) -> ServerInfo {
        servers().into_iter().find(|s| s.web == self.web).unwrap_or_else(|| ServerInfo { key: self.web.clone(), ..ServerInfo::new(&self.web, &self.name, &self.web, &self.web) })
    }
    pub fn api(&self) -> String {
        self.info().api
    }
    pub fn is_live(&self) -> bool {
        self.web == Server::live().web
    }
    /// A map people use ([`ServerInfo::real`]).
    pub fn is_real(&self) -> bool {
        self.info().real
    }
    /// Whose data it holds ([`ServerInfo::world`]).
    pub fn world(&self) -> String {
        self.info().world
    }
    /// Whether its coordinates are real places ([`ServerInfo::on_earth`]).
    pub fn on_earth(&self) -> bool {
        self.info().on_earth
    }
    /// By its web address: one in the table, or another one named by its
    /// address.
    pub fn by_web(web: &str) -> Server {
        let web = web.trim_end_matches('/');
        servers().into_iter().find(|s| s.web == web).map_or_else(|| Server { name: web.to_string(), web: web.to_string() }, |s| Server { name: s.name, web: s.web })
    }
    /// How actions, journals and settings name it: its key in the table
    /// ("live", "dev"…), or its web address for any other (never taken
    /// for a key).
    pub fn key(&self) -> String {
        self.info().key
    }
    /// The server a key names ([`key`](Self::key)): a key in the table
    /// or a web address (http or https).
    pub fn from_key(k: &str) -> Option<Server> {
        if k.starts_with("https://") || k.starts_with("http://") {
            return Some(Server::by_web(k));
        }
        Server::in_table(k)
    }
    /// The server a key of the table names, and only that (no address).
    pub fn in_table(k: &str) -> Option<Server> {
        servers().into_iter().find(|s| s.key == k).map(|s| Server { name: s.name, web: s.web })
    }
    /// The server whose sites sent a remote control request (its origin
    /// or referer, `https://host/…`), if a server in the table claims it.
    pub fn of_site(origin: &str) -> Option<Server> {
        let host = host_of(origin)?;
        servers().into_iter().find(|s| s.sites.iter().any(|site| host_is(&host, site))).map(|s| Server { name: s.name, web: s.web })
    }
    /// The Overpass endpoint with this server's data, if there is one: on
    /// openstreetmap.org the instance chosen in Settings
    /// ([`crate::overpass::endpoint`]), elsewhere the server's own.
    pub fn overpass(&self) -> Option<String> {
        match self.info().overpass {
            OverpassAt::None => None,
            OverpassAt::Chosen => Some(crate::overpass::endpoint()),
            OverpassAt::At(url) => Some(url),
        }
    }
    /// Its Nominatim's search address, if it has one.
    pub fn nominatim(&self) -> Option<String> {
        self.info().nominatim
    }
}

/// The server in use (downloads, uploads), as the editor last set it.
static IN_USE: std::sync::RwLock<Option<Server>> = std::sync::RwLock::new(None);

/// The server in use changed (`Editor::use_server`).
pub fn set_in_use(server: &Server) {
    *IN_USE.write().unwrap_or_else(|e| e.into_inner()) = Some(server.clone());
}

/// Whether data of the server at `web` (a layer's, `DataSet::server`;
/// None: the server in use) is of real places, where services of the
/// real world (brands, Wikidata, photos, terrain…) make sense (ADR 0027).
/// The one check they all go through.
pub fn on_earth(web: Option<&str>) -> bool {
    // Asked for every object by checks: OpenStreetMap's servers without
    // looking at the table.
    let earth = |w: &str| w == LIVE_WEB || w == DEV_WEB || Server::by_web(w).on_earth();
    match web {
        Some(w) => earth(w),
        None => IN_USE.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|s| earth(&s.web)),
    }
}

/// Whether data of the server at `a` may go to the one at `b` (web
/// addresses): the same world (invariant U10).
pub fn same_world(a: &str, b: &str) -> bool {
    Server::by_web(a).world() == Server::by_web(b).world()
}

/// Not 8111/8112: JOSM's remote control listens there, and people often
/// run both editors.
pub const REDIRECT_PORT: u16 = 8765;
pub const REDIRECT_URI: &str = "http://127.0.0.1:8765/callback";
/// Asked at sign-in: user details and editing the map. The app
/// registration on the server must allow both, or the server refuses the
/// whole sign-in (with its own error page: "The requested scope is
/// invalid").
pub const SCOPES: &str = "read_prefs write_api";
/// Asked by "Sign in to write notes…": also writing notes, which the
/// registration must allow too ("Modify notes").
pub const SCOPES_WITH_NOTES: &str = "read_prefs write_api write_notes";
/// Asked by "Sign in to comment…": also commenting on changesets, which
/// the registration must allow ("Comment on changesets").
pub const SCOPES_WITH_COMMENTS: &str = "read_prefs write_api write_changeset_comments";
/// Notes and changeset comments both.
pub const SCOPES_ALL: &str = "read_prefs write_api write_notes write_changeset_comments";
/// Reading the mapper's GPS traces (theirs, private ones too), which the
/// registration must allow ("Read your GPS traces").
pub const READ_GPX: &str = "read_gpx";

/// The scopes to ask for to add `scope` to an account's `permissions`
/// (as the server lists them: `allow_write_notes`…), so signing in again
/// for one doesn't lose the others.
pub fn scopes_adding(permissions: &[String], scope: &str) -> String {
    let mut out: Vec<&str> = SCOPES.split(' ').collect();
    for p in permissions.iter().filter_map(|p| p.strip_prefix("allow_")).chain([scope]) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out.join(" ")
}

fn b64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        let chars = c.len() + 1;
        for i in 0..chars {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

fn random_token() -> Result<String, String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| format!("no random source: {e}"))?;
    Ok(b64url(&b))
}


/// One sign-in attempt: the URL to open and what is needed to finish it.
pub struct Pending {
    pub server: Server,
    pub client_id: String,
    pub url: String,
    state: String,
    verifier: String,
}

pub fn start(server: &Server, client_id: &str) -> Result<Pending, String> {
    start_with(server, client_id, SCOPES)
}

pub fn start_with(server: &Server, client_id: &str, scopes: &str) -> Result<Pending, String> {
    let verifier = random_token()?;
    let state = random_token()?;
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let url = format!(
        "{}/oauth2/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        server.web,
        encode(client_id),
        encode(REDIRECT_URI),
        encode(scopes),
        state,
        challenge
    );
    Ok(Pending { server: server.clone(), client_id: client_id.into(), url, state, verifier })
}

/// Parse `GET /callback?code=…&state=… HTTP/1.1` into (code, state), or
/// the server's error.
pub fn parse_callback(request_line: &str) -> Result<(String, String), String> {
    let target = request_line.split_whitespace().nth(1).ok_or("malformed request")?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != "/callback" {
        return Err(format!("unexpected path {path}"));
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "code" => code = Some(decode_form(v)),
            "state" => state = Some(decode_form(v)),
            "error" | "error_description" => error = Some(decode_form(v)),
            _ => {}
        }
    }
    if let Some(e) = error {
        if e.contains("invalid_scope") || e.contains("scope") {
            return Err("sign-in refused: the app registration this build uses doesn't allow every permission Mapache asks for (its owner can allow them in OAuth 2 applications on the server)".into());
        }
        return Err(format!("sign-in refused: {e}"));
    }
    Ok((code.ok_or("no code in the callback")?, state.ok_or("no state in the callback")?))
}

const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Signed in</title>\
<body style='font:16px system-ui;background:#2b2b2b;color:#ddd;display:grid;place-items:center;height:90vh'>\
<div><h2>MSG</h2><p>You can close this tab and return to the editor.</p></div>";

/// Wait for the browser to come back with the code (blocking; call it off
/// the UI thread). Gives up after `timeout` or when `cancel` is set.
pub fn wait_for_code(p: &Pending, timeout: Duration, cancelled: impl Fn() -> bool) -> Result<String, String> {
    let listener = TcpListener::bind(("127.0.0.1", REDIRECT_PORT)).map_err(|e| format!("cannot listen on port {REDIRECT_PORT}: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let t0 = Instant::now();
    loop {
        if cancelled() {
            return Err("cancelled".into());
        }
        if t0.elapsed() > timeout {
            return Err("sign-in timed out".into());
        }
        let (mut stream, _) = match listener.accept() {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        stream.set_nonblocking(false).ok();
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok();
        // Browsers also ask for /favicon.ico; ignore anything but the callback.
        if !line.contains("/callback") {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let result = callback_result(&p.state, &line);
        let msg = match &result {
            Some(Ok(_)) => "Signed in".to_string(),
            Some(Err(e)) => format!("Sign-in failed: {e}"),
            None => "This is not the answer to the sign-in in progress".to_string(),
        };
        let body = PAGE.replace("MSG", &crate::osm_xml::esc(&msg));
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        if let Some(result) = result {
            return result;
        }
    }
}

/// What a request to the callback means for the sign-in waiting with
/// `state`: the code, the server's refusal, or None when it isn't the
/// answer to this sign-in (another state: an old tab, another sign-in; or
/// a code without state, which could be forged), which mustn't end it.
///
/// A refusal with no state at all ends it: some servers leave the state
/// out of their error answers, and waiting for the timeout instead tells
/// the user nothing. The price: a page poking at the port can end a
/// sign-in in progress (never complete one), and the user signs in again.
fn callback_result(state: &str, request_line: &str) -> Option<Result<String, String>> {
    let target = request_line.split_whitespace().nth(1)?;
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let theirs = query.split('&').find_map(|kv| kv.strip_prefix("state=")).map(decode_form);
    let refusal = query.split('&').any(|kv| kv.starts_with("error="));
    match theirs.as_deref() {
        Some(s) if s == state => Some(parse_callback(request_line).map(|(code, _)| code)),
        None if refusal => Some(Err(parse_callback(request_line).err().unwrap_or_else(|| "refused".into()))),
        _ => None,
    }
}

/// Status codes are answers here (the server's reason is in the body).
use crate::http::status_agent as agent;

/// Exchange the code for an access token.
pub fn finish(p: &Pending, code: &str) -> Result<String, String> {
    let r = agent()
        .post(&format!("{}/oauth2/token", p.server.web))
        .send_form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("client_id", p.client_id.as_str()),
            ("code_verifier", p.verifier.as_str()),
        ])
        ;
    let body = crate::http::ok_body(r, 1 << 20, "token request", &[])?;
    let v: Value = serde_json::from_str(&body).map_err(|e| format!("token answer: {e}"))?;
    v["access_token"].as_str().map(str::to_string).ok_or_else(|| "no access token in the answer".into())
}

/// Who the token is: the user's id (the same for good) and display name
/// (which they may change). Also checks the token works.
pub fn user_details(server: &Server, token: &str) -> Result<(u64, String), String> {
    let r = agent()
        .get(&format!("{}/user/details.json", server.api()))
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    let (status, body) = crate::http::status_body(r, 1 << 20, "user details")?;
    if status != 200 {
        return Err(format!("the server refused the token ({status})"));
    }
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    match (v["user"]["id"].as_u64(), v["user"]["display_name"].as_str()) {
        (Some(id), Some(name)) => Ok((id, name.to_string())),
        _ => Err("no user in the answer".into()),
    }
}

/// The whole sign-in: `open` shows the URL to the user (a browser), then
/// waits up to `timeout` for the callback. Returns the token (who it is:
/// [`user_details`]).
pub fn sign_in(server: &Server, client_id: &str, scopes: &str, open: impl FnOnce(&str), timeout: Duration, cancelled: impl Fn() -> bool) -> Result<String, String> {
    let pending = start_with(server, client_id, scopes)?;
    open(&pending.url);
    let code = wait_for_code(&pending, timeout, cancelled)?;
    finish(&pending, &code)
}

/// What the token may do: allow_read_prefs, allow_write_api,
/// allow_write_notes…
pub fn permissions(server: &Server, token: &str) -> Result<Vec<String>, String> {
    let r = agent()
        .get(&format!("{}/permissions.json", server.api()))
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    let (status, body) = crate::http::status_body(r, 1 << 20, "permissions")?;
    // A refused token has no permissions: say so, don't keep "none".
    if status != 200 {
        return Err(format!("the server refused the token ({status})"));
    }
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(v["permissions"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_string)).collect())
}

/// For uploads: the server may think for minutes over a big part before
/// it answers ([`crate::http::SLOW_READ`]); a total limit would cut an
/// upload that is going well and leave it unsure.
pub(crate) fn authed_agent() -> ureq::Agent {
    crate::http::config(crate::http::SLOW_READ).http_status_as_error(false).build().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_come_from_the_table() {
        // The built-in ones, by key and by address.
        assert_eq!(Server::from_key("live"), Some(Server::live()));
        assert_eq!(Server::in_table("dev"), Some(Server::dev()));
        assert_eq!(Server::by_web("https://www.openstreetmap.org/"), Server::live());
        assert_eq!((Server::live().key(), Server::dev().key()), ("live".to_string(), "dev".to_string()));
        assert!(Server::live().is_real() && !Server::dev().is_real());
        assert!(same_world(&Server::live().web, &Server::dev().web), "both OpenStreetMap's data");
        assert_eq!(Server::dev().overpass(), None);
        assert_eq!(Server::live().overpass(), Some(crate::overpass::endpoint()));
        // One a module adds: in the table while it is there.
        let mut fic = ServerInfo::new("fic-t", "Fictionland", "https://fic-t.example.org/", "fic-t");
        fic.on_earth = false;
        fic.overpass = OverpassAt::At("https://overpass.fic-t.example.org/api/interpreter".into());
        fic.sites = vec!["fic-t.example.org".into()];
        set_servers("test-table", vec![fic]);
        let s = Server::from_key("fic-t").expect("added");
        assert_eq!((s.web.as_str(), s.key()), ("https://fic-t.example.org", "fic-t".to_string()));
        assert!(!s.on_earth() && s.is_real() && !same_world(&s.web, &Server::live().web));
        // The one check of services of the real world, by a layer's server.
        assert!(!on_earth(Some(&s.web)) && on_earth(Some(&Server::live().web)) && on_earth(Some(&Server::dev().web)));
        assert_eq!(s.api(), "https://fic-t.example.org/api/0.6");
        assert_eq!(s.overpass().as_deref(), Some("https://overpass.fic-t.example.org/api/interpreter"));
        // Its sites and their subdomains are its; look-alikes aren't.
        assert_eq!(Server::of_site("https://wiki.fic-t.example.org/page"), Some(s.clone()));
        assert_eq!(Server::of_site("https://fic-t.example.org"), Some(s.clone()));
        assert_eq!(Server::of_site("https://notfic-t.example.org"), None);
        assert_eq!(Server::of_site("https://www.openstreetmap.org/edit"), None);
        // A module can't replace a built-in one.
        set_servers("test-table-2", vec![ServerInfo::new("live", "Not OSM", "https://evil.example.org", "evil")]);
        assert_eq!(Server::from_key("live"), Some(Server::live()));
        set_servers("test-table-2", Vec::new());
        // Gone with its module: a world of its own, nothing in the table.
        set_servers("test-table", Vec::new());
        assert_eq!(Server::in_table("fic-t"), None);
        let gone = Server::by_web("https://fic-t.example.org");
        assert_eq!(gone.key(), "https://fic-t.example.org");
        assert!(gone.is_real() && gone.overpass().is_none() && !same_world(&gone.web, &Server::live().web));
    }

    #[test]
    fn scopes_added_keep_the_others() {
        let had = vec!["allow_read_prefs".to_string(), "allow_write_api".into(), "allow_write_notes".into()];
        assert_eq!(scopes_adding(&had, READ_GPX), "read_prefs write_api write_notes read_gpx");
        assert_eq!(scopes_adding(&[], READ_GPX), "read_prefs write_api read_gpx");
    }

    #[test]
    fn a_client_id_for_the_two_servers_only() {
        assert!(client_id(&Server::by_web("https://osm.example.org")).is_none());
        assert_eq!(client_id(&Server::live()).is_some(), !env!("MAPACHE_BUILT_CLIENT_ID_LIVE").is_empty());
    }

    #[test]
    fn servers_by_key() {
        for s in [Server::live(), Server::dev(), Server::by_web("https://osm.example.org")] {
            assert_eq!(Server::from_key(&s.key()).map(|x| x.web), Some(s.web.clone()), "{}", s.key());
        }
        assert_eq!(Server::by_web("https://osm.example.org").key(), "https://osm.example.org", "not \"dev\"");
        assert_eq!(Server::from_key("https://osm.example.org/").unwrap().web, "https://osm.example.org");
        assert!(Server::from_key("staging").is_none());
    }

    #[test]
    fn pkce_and_urls() {
        // RFC 7636 appendix B.
        let challenge = b64url(&Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"));
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(b64url(b"f"), "Zg");
        assert_eq!(b64url(b"fo"), "Zm8");
        assert_eq!(b64url(b"foo"), "Zm9v");
        let p = start(&Server::dev(), "abc123").unwrap();
        assert!(p.url.starts_with("https://master.apis.dev.openstreetmap.org/oauth2/authorize?response_type=code&client_id=abc123"));
        assert!(p.url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8765%2Fcallback"));
        assert!(p.url.contains("scope=read_prefs%20write_api&"), "notes only when asked for: apps registered without them can sign in");
        assert_eq!(Server::dev().api(), "https://master.apis.dev.openstreetmap.org/api/0.6");
        assert_eq!(Server::live().api(), "https://api.openstreetmap.org/api/0.6");
    }

    #[test]
    fn callback_parsing() {
        assert_eq!(parse_callback("GET /callback?code=a%2Bb&state=xyz HTTP/1.1").unwrap(), ("a+b".into(), "xyz".into()));
        assert!(parse_callback("GET /callback?error=access_denied HTTP/1.1").unwrap_err().contains("access_denied"));
        assert!(parse_callback("GET /other HTTP/1.1").is_err());
    }

    /// An answer carrying this sign-in's state ends it, and so does a
    /// refusal carrying no state; a code needs the state.
    #[test]
    fn callbacks_for_other_sign_ins_are_ignored() {
        let r = |line: &str| callback_result("s1", line);
        assert_eq!(r("GET /callback?code=abc&state=s1 HTTP/1.1"), Some(Ok("abc".into())));
        assert!(r("GET /callback?error=access_denied&state=s1 HTTP/1.1").unwrap().unwrap_err().contains("access_denied"));
        assert_eq!(r("GET /callback?code=abc&state=other HTTP/1.1"), None);
        assert_eq!(r("GET /callback?code=abc HTTP/1.1"), None);
        assert!(r("GET /callback?error=access_denied HTTP/1.1").unwrap().unwrap_err().contains("access_denied"), "a refusal without state ends it");
        assert_eq!(r("GET /callback?error=x&state=s0 HTTP/1.1"), None);
        assert_eq!(r("garbage"), None);
    }

}
