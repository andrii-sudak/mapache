//! Preset packs through the editor's actions, kept in a config folder of
//! their own (this test's process only): a JOSM presets file added, kept
//! for the next session and another language, turned off, removed.

use mapache_editor::Editor;
use serde_json::{json, Value};

#[test]
fn josm_preset_packs_added_turned_off_and_removed() {
    let dir = std::env::temp_dir().join(format!("mapache-presets-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: this test is alone in its process (an integration test).
    unsafe { std::env::set_var("MAPACHE_CONFIG_DIR", &dir) };
    let file = dir.join("Town presets.xml");
    std::fs::write(&file, r#"<presets shortdescription="Town"><group name="Shops"><item name="Bakery shop" type="node"><key key="shop" value="bakery"/><text key="name" text="Name"/></item></group></presets>"#).unwrap();
    let mut e = Editor::new();
    e.load_user_presets();
    let r = e.run_id("preset.add_pack", json!({"path": file.to_str().unwrap()})).unwrap();
    assert_eq!((r["id"].as_str(), r["presets"].as_u64()), (Some("town-presets"), Some(1)));
    assert!(e.presets.find("josm/town-presets/shops/bakery_shop").is_some());
    // Kept: a new session (another language too) has it.
    let mut e2 = Editor::new();
    e2.load_user_presets();
    e2.set_language("es");
    assert!(e2.presets.find("josm/town-presets/shops/bakery_shop").is_some());
    // Off stays off.
    e2.run_id("preset.set_pack_enabled", json!({"id": "town-presets", "enabled": false})).unwrap();
    let mut e3 = Editor::new();
    e3.load_user_presets();
    let packs = e3.run_id("preset.packs", Value::Null).unwrap();
    let town = packs.as_array().unwrap().iter().find(|p| p["id"] == "town-presets").unwrap().clone();
    assert_eq!(town["enabled"], false);
    e3.run_id("preset.remove_pack", json!({"id": "town-presets"})).unwrap();
    assert!(e3.run_id("preset.remove_pack", json!({"id": "id-tagging-schema"})).is_err());
    let mut e4 = Editor::new();
    e4.load_user_presets();
    assert!(e4.presets.find("josm/town-presets/shops/bakery_shop").is_none());
    unsafe { std::env::remove_var("MAPACHE_CONFIG_DIR") };
    let _ = std::fs::remove_dir_all(&dir);
}
