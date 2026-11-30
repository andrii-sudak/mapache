include!("../../build/version.rs");

fn main() {
    emit_version();
    embed_locales();
}

/// `locales/*.po` built into the app: `LOCALES`, (language code, PO text).
fn embed_locales() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    println!("cargo:rerun-if-changed=locales");
    let mut files: Vec<_> = std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "po")).collect()).unwrap_or_default();
    files.sort();
    let mut out = String::from("/// The translations: (language code of the file, its PO text).\nconst LOCALES: &[(&str, &str)] = &[\n");
    for path in files {
        let code = path.file_stem().unwrap().to_string_lossy();
        out.push_str(&format!("    ({code:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    out.push_str("];\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("locales.rs"), out).unwrap();
}
