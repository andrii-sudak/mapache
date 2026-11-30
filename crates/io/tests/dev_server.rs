//! Writes to the OSM development server (never openstreetmap.org) with
//! MAPACHE_TEST_TOKEN: `cargo test -p mapache-io --test dev_server -- --ignored`.

use mapache_io::{notes, osm_auth::Server};

#[test]
#[ignore]
fn dev_notes_roundtrip() {
    let token = std::env::var("MAPACHE_TEST_TOKEN").expect("MAPACHE_TEST_TOKEN");
    let api = Server::dev().api();
    let at = mapache_core::LatLon::from_degrees(0.0161, 0.0491);
    let n = notes::create(&api, &token, at, "Mapache notes test: created").unwrap();
    assert!(n.open);
    let n = notes::act(&api, &token, n.id, "Mapache notes test: comment", "comment").unwrap();
    assert_eq!(n.comments.len(), 2);
    let n = notes::act(&api, &token, n.id, "Mapache notes test: resolved", "close").unwrap();
    assert!(!n.open);
    let n = notes::act(&api, &token, n.id, "", "reopen").unwrap();
    assert!(n.open);
    let n = notes::act(&api, &token, n.id, "Mapache notes test: done", "close").unwrap();
    assert!(!n.open);
    eprintln!("note {} · {} comments: {:?}", n.id, n.comments.len(), n.comments.iter().map(|c| (&c.user, &c.action)).collect::<Vec<_>>());
}
