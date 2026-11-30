//! The real Name Suggestion Index, downloaded (network: run with
//! `--ignored live_`).

use mapache_core::{DataSet, LatLon, Meta, Prim};

#[test]
#[ignore]
fn live_nsi_download_and_match() {
    let dir = std::env::temp_dir().join(format!("mapache-nsi-test-{}", std::process::id()));
    mapache_mod_brands::data::update(&dir, mapache_mod_brands::data::MAX_AGE).unwrap();
    let t = std::time::Instant::now();
    let idx = mapache_mod_brands::data::load(&dir).unwrap();
    eprintln!("{} entries, version {}, read in {:.2} s", idx.items.len(), idx.version, t.elapsed().as_secs_f64());
    assert!(idx.items.len() > 30_000);
    let mut ds = DataSet::new();
    let t = ds.make_tags([("shop", "supermarket"), ("name", "Mercadona")]);
    let n = Prim::Node(ds.load_node(Meta { id: 1, version: 1, ..Default::default() }, t, LatLon::from_degrees(40.42, -3.70)));
    let m = idx.matches(&ds, n);
    assert_eq!(m.first().and_then(|i| i.wikidata()), Some("Q377705"));
    assert!(idx.options(&ds, n).iter().any(|i| i.name == "Lidl"));
    let _ = std::fs::remove_dir_all(&dir);
}
