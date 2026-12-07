fn main() {
    emit_contact();
    emit_client_ids();
}

fn emit_client_ids() {
    for server in ["LIVE", "DEV"] {
        let var = format!("MAPACHE_OSM_CLIENT_ID_{server}");
        println!("cargo:rerun-if-env-changed={var}");
        let id: String = std::env::var(&var).unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
        println!("cargo:rustc-env=MAPACHE_BUILT_CLIENT_ID_{server}={id}");
    }
}

fn emit_contact() {
    println!("cargo:rerun-if-env-changed=MAPACHE_CONTACT");
    let contact: String = std::env::var("MAPACHE_CONTACT").unwrap_or_default().chars().filter(|c| !c.is_control() && !matches!(c, '(' | ')')).collect();
    let contact = contact.trim();
    let part = if contact.is_empty() { String::new() } else { format!("; {contact}") };
    println!("cargo:rustc-env=MAPACHE_CONTACT_PART={part}");
}
