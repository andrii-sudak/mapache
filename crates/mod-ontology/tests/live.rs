//! The real OpenSidewalks Schema 0.3, downloaded and converted (network:
//! run with `--ignored live_`). Not kept: its licence (CC BY-ND 4.0)
//! forbids sharing derivatives.

#[test]
#[ignore]
fn live_opensidewalks_converts() {
    let c = mapache_mod_ontology::catalog::bundled();
    let e = c.entry("opensidewalks-0.3").expect("in the catalog");
    let text = mapache_mod_ontology::catalog::download(&e.url).unwrap();
    let (pack, report) = mapache_mod_ontology::import::import(&text, e.format, &e.id, None).unwrap();
    let class = |id: &str| pack.classes.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id}"));
    assert_eq!(class("Sidewalk").conditions, ["footway=sidewalk", "highway=footway"]);
    assert_eq!(class("Crossing").conditions, ["footway=crossing", "highway=footway"]);
    assert_eq!(class("CurbRamp").conditions, ["barrier=kerb", "kerb=lowered"]);
    // Only the features without OSM tags are left out.
    assert_eq!(report.len(), 1, "{report:?}");
}
