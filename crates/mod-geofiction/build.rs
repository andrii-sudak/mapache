fn main() {
    let var = "MAPACHE_OSM_CLIENT_ID_OGF";
    println!("cargo:rerun-if-env-changed={var}");
    let id: String = std::env::var(var).unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    println!("cargo:rustc-env=MAPACHE_BUILT_CLIENT_ID_OGF={id}");
}
