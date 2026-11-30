//! Accounts on both servers, kept in a config folder of their own (this
//! test's process only): the single account.json of before is read,
//! signing in to the other server keeps it, several accounts on one
//! server in the order added with one marked the default, the editor
//! picking one by name, signing out of one leaving the rest.

use mapache_editor::config::{self, Settings};
use mapache_editor::{Account, Editor};
use mapache_io::osm_auth::Server;

fn account(server: &Server, uid: u64, user: &str) -> Account {
    Account { server: server.web.clone(), uid, user: user.into(), token: format!("token-{user}"), permissions: Vec::new(), default: false }
}

fn users() -> Vec<String> {
    config::load_accounts().into_iter().map(|a| a.user).collect()
}

#[test]
fn accounts_on_each_server_kept_apart() {
    let dir = std::env::temp_dir().join(format!("mapache-accounts-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: this test is alone in its process (an integration test).
    unsafe { std::env::set_var("MAPACHE_CONFIG_DIR", &dir) };
    let (dev, live) = (Server::dev(), Server::live());

    // The single account of before (kept without an id).
    std::fs::write(dir.join("account.json"), serde_json::to_string(&account(&dev, 0, "dev_user")).unwrap()).unwrap();
    assert_eq!(users(), ["dev_user"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("dev_user"));

    // Signing in on openstreetmap.org keeps the development one.
    assert!(config::save_account(&account(&live, 10, "live_user")).unwrap());
    assert!(!dir.join("account.json").exists());
    assert_eq!(users(), ["dev_user", "live_user"]);

    // The configured server's account is the one used.
    let mut s = Settings::load();
    s.server = "live".into();
    s.save().unwrap();
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user"));

    // Another account on the same server is added; the first stays the
    // default.
    assert!(config::save_account(&account(&live, 11, "bot")).unwrap());
    assert_eq!(users(), ["dev_user", "live_user", "bot"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user"));

    // Signing in again as someone already there (renamed since) replaces
    // their token in place; an account kept without an id is found by
    // name and gets one.
    assert!(!config::save_account(&account(&live, 10, "live_user_renamed")).unwrap());
    assert!(!config::save_account(&account(&dev, 5, "dev_user")).unwrap());
    assert_eq!(users(), ["dev_user", "live_user_renamed", "bot"]);
    assert_eq!(config::load_accounts()[0].uid, 5);

    // Making one the default marks it; the order stays as added.
    config::make_default_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(users(), ["dev_user", "live_user_renamed", "bot"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("bot"));
    // Signing in again as the default keeps it the default.
    config::save_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("bot"));

    // The editor picks the default, or the one named (by name or id);
    // a name not signed in is an error, never another account.
    let mut ed = Editor::new();
    ed.server = live.clone();
    ed.accounts = config::load_accounts();
    assert_eq!(ed.account(None).unwrap().user, "bot");
    assert_eq!(ed.account(Some("live_user_renamed")).unwrap().uid, 10);
    assert_eq!(ed.account(Some("10")).unwrap().user, "live_user_renamed");
    assert!(ed.account(Some("dev_user")).is_err(), "another server's account isn't this one's");

    // Signing out of the default leaves the rest; the first left becomes
    // the default.
    config::remove_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(users(), ["dev_user", "live_user_renamed"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user_renamed"));

    // SAFETY: as above.
    unsafe { std::env::remove_var("MAPACHE_CONFIG_DIR") };
    let _ = std::fs::remove_dir_all(&dir);
}
