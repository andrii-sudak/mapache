/// The OAuth 2 client id of Mapache's app registration on OpenGeofiction,
/// built in from MAPACHE_OSM_CLIENT_ID_OGF, as `io`'s build.rs does for
/// the built-in servers: not a secret (a public client with PKCE), but
/// kept out of the code. Unset or empty: this build can't sign in there.
/// Only the characters an id has are kept.
fn main() {
    let var = "MAPACHE_OSM_CLIENT_ID_OGF";
    println!("cargo:rerun-if-env-changed={var}");
    let id: String = std::env::var(var).unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    println!("cargo:rustc-env=MAPACHE_BUILT_CLIENT_ID_OGF={id}");
}
