//! Every service of the real world goes through the one check of whether
//! the data is of real places (`mapache_io::osm_auth::on_earth`,
//! `Editor::on_earth`; ADR 0027). A new one is added here, and to the
//! list in the ADR: this fails if one of them stops asking.

const SERVICES: &[(&str, &str)] = &[
    ("brand suggestions", "crates/mod-brands/src/lib.rs"),
    ("brand checks", "crates/mod-brands/src/checks.rs"),
    ("the driving side by place", "crates/mod-lanes/src/side.rs"),
    ("Wikidata's facts for the validator", "crates/editor/src/wikidata_facts.rs"),
    ("countries in validator rules (`inside(\"FR\")`)", "crates/editor/src/lib.rs"),
    ("the Wikidata field", "crates/app/src/props.rs"),
    ("street-level photos", "crates/app/src/main.rs"),
    ("the 3D view's terrain", "crates/app/src/view3d.rs"),
    ("the 3D export's terrain", "crates/mod-view3d/src/actions.rs"),
    ("imagery of real places", "crates/app/src/main.rs"),
];

#[test]
fn real_world_services_ask_whether_the_data_is_of_real_places() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (what, file) in SERVICES {
        let src = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(src.contains("on_earth("), "{what} ({file}) doesn't ask whether the data is of real places");
    }
}
