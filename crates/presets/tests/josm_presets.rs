//! JOSM's own defaultpresets.xml (GPL, not shipped) read as a pack: set
//! MAPACHE_JOSM_PRESETS to its path.
//! `cargo test -p mapache-presets --test josm_presets -- --ignored --nocapture`

use mapache_presets::{josm, PresetIndex};

#[test]
#[ignore]
fn josm_default_presets() {
    let Some(path) = std::env::var_os("MAPACHE_JOSM_PRESETS") else { return };
    let xml = std::fs::read_to_string(path).unwrap();
    let t = std::time::Instant::now();
    let i = josm::import(&xml, "josm", "es").unwrap();
    let p = &i.pack;
    let with_fields = p.presets.iter().filter(|x| !x.fields.is_empty()).count();
    eprintln!("{} presets ({} with fields), {} fields, {} left out, {:?}", p.presets.len(), with_fields, p.fields.len(), i.skipped, t.elapsed());
    assert!(p.presets.len() > 500);
    // It works as a pack.
    let mut idx = PresetIndex::new(vec![]);
    idx.add_pack(i.pack.clone());
    assert!(idx.packs().next().is_some_and(|(pk, on)| on && pk.presets.len() > 500));
}
