//! JOSM's own tag-checker rule files (GPL, never shipped) from a JOSM
//! checkout: `cargo test -p mapache-validator --test josm_rules -- --ignored`
//! (MAPACHE_JOSM_DIR, or a checkout next to this repository).

use mapache_validator::mapcss::RuleSet;

#[test]
#[ignore]
fn josm_rule_files() {
    // MAPACHE_JOSM_DIR, or a JOSM checkout next to this repository or in _Sandbox.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = std::env::var("MAPACHE_JOSM_DIR")
        .map(std::path::PathBuf::from)
        .ok()
        .into_iter()
        .chain([root.join("josm"), root.join("_Sandbox/josm")])
        .map(|d| d.join("resources/data/validator"))
        .find(|d| d.is_dir())
        .expect("a JOSM checkout (set MAPACHE_JOSM_DIR)");
    // The examples are of real places (`inside("US")`).
    mapache_mapcss::matching::set_real_places(|_| true);
    let mut total = (0, 0, 0, 0);
    for e in std::fs::read_dir(&dir).expect("JOSM checkout").flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "mapcss") {
            let rs = RuleSet::parse(&p.display().to_string(), &std::fs::read_to_string(&p).unwrap());
            let (pass, fail, why) = rs.self_test();
            eprintln!("{}: {} rules, {} skipped, asserts {pass} ok / {fail} failed {:?}", p.file_name().unwrap().to_string_lossy(), rs.len(), rs.skipped, why.first());
            total.0 += rs.len();
            total.1 += rs.skipped;
            total.2 += pass;
            total.3 += fail;
        }
    }
    eprintln!("total: {} rules, {} skipped, asserts {} ok / {} failed", total.0, total.1, total.2, total.3);
    assert!(total.2 > total.3 * 10);
}
