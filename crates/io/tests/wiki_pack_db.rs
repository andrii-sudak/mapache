//! A wiki pack built from taginfo's wiki database (MAPACHE_TAGINFO_WIKI_DB
//! = taginfo-wiki.db): `cargo test -p mapache-io --test wiki_pack_db -- --ignored`.

use std::path::Path;

use mapache_io::wiki_pack::read_db;

use mapache_io::wiki::is_outdated as outdated;

#[test]
#[ignore]
fn taginfo_wiki_db() {
    let Some(f) = std::env::var_os("MAPACHE_TAGINFO_WIKI_DB") else { return };
    let t = std::time::Instant::now();
    let p = read_db(Path::new(&f)).unwrap();
    let json = serde_json::to_vec(&p).unwrap();
    eprintln!("{} entries, {} KB, {:?}", p.entries.len(), json.len() / 1024, t.elapsed());
    let ford = p.outdated("highway", Some("ford")).unwrap();
    assert_eq!(ford.status, "obsolete");
    let res = p.lookup("highway", Some("residential"), "es").unwrap();
    assert_eq!(res.status.as_deref(), Some("de facto"));
    assert!(res.page.contains("ES:Tag:highway"), "{res:?}");
    let n = p.entries.values().filter(|e| outdated(e.status.as_deref())).count();
    let with = p.entries.values().filter(|e| outdated(e.status.as_deref()) && !e.replaced_by.is_empty()).count();
    eprintln!("{n} outdated, {with} with a replacement");
    // Where tags go, what they imply and go with.
    assert_eq!(p.geometry("highway", Some("motorway")), Some([false, true, false, false]));
    assert_eq!(p.geometry("natural", Some("tree")), Some([true, false, false, false]));
    assert!(p.implies("highway", Some("motorway")).iter().any(|t| t == "oneway=yes"));
    let bench = p.combination("amenity", Some("bench"));
    assert!(bench.iter().any(|t| t == "backrest") && bench.iter().any(|t| t == "covered=yes"), "{bench:?}");
    assert!(!p.combination("building", None).iter().any(|t| t == "addr"), "addr:* is a namespace, not a key");
    let motorway = p.combination("highway", Some("motorway"));
    assert!(motorway.iter().any(|t| t == "lanes"), "lanes has a page beside lanes:*: {motorway:?}");
    let on = p.entries.values().filter(|e| e.on.is_some()).count();
    eprintln!("{on} with where they go");
}

#[test]
#[ignore]
fn footway_is_not_deprecated() {
    let Some(f) = std::env::var_os("MAPACHE_TAGINFO_WIKI_DB") else { return };
    let p = read_db(Path::new(&f)).unwrap();
    eprintln!("footway: {:?}", p.entries.get("footway").and_then(|e| e.status.clone()));
    eprintln!("highway=ford: {:?}", p.outdated("highway", Some("ford")));
    assert!(p.outdated("footway", Some("sidewalk")).is_none());
}
