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
    unsafe { std::env::set_var("MAPACHE_CONFIG_DIR", &dir) };
    let (dev, live) = (Server::dev(), Server::live());

    std::fs::write(dir.join("account.json"), serde_json::to_string(&account(&dev, 0, "dev_user")).unwrap()).unwrap();
    assert_eq!(users(), ["dev_user"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("dev_user"));

    assert!(config::save_account(&account(&live, 10, "live_user")).unwrap());
    assert!(!dir.join("account.json").exists());
    assert_eq!(users(), ["dev_user", "live_user"]);

    let mut s = Settings::load();
    s.server = "live".into();
    s.save().unwrap();
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user"));

    assert!(config::save_account(&account(&live, 11, "bot")).unwrap());
    assert_eq!(users(), ["dev_user", "live_user", "bot"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user"));

    assert!(!config::save_account(&account(&live, 10, "live_user_renamed")).unwrap());
    assert!(!config::save_account(&account(&dev, 5, "dev_user")).unwrap());
    assert_eq!(users(), ["dev_user", "live_user_renamed", "bot"]);
    assert_eq!(config::load_accounts()[0].uid, 5);

    config::make_default_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(users(), ["dev_user", "live_user_renamed", "bot"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("bot"));
    config::save_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("bot"));

    let mut ed = Editor::new();
    ed.server = live.clone();
    ed.accounts = config::load_accounts();
    assert_eq!(ed.account(None).unwrap().user, "bot");
    assert_eq!(ed.account(Some("live_user_renamed")).unwrap().uid, 10);
    assert_eq!(ed.account(Some("10")).unwrap().user, "live_user_renamed");
    assert!(ed.account(Some("dev_user")).is_err(), "another server's account isn't this one's");

    config::remove_account(&account(&live, 11, "bot")).unwrap();
    assert_eq!(users(), ["dev_user", "live_user_renamed"]);
    assert_eq!(config::load_account().map(|a| a.user).as_deref(), Some("live_user_renamed"));

    let mapper = config::add_account(&live.web, " Mapper ").unwrap();
    assert!(!mapper.signed_in() && mapper.uid == 0 && mapper.user == "Mapper");
    assert!(config::add_account(&live.web, "mapper").is_err());
    assert!(config::add_account(&dev.web, "mapper").is_ok(), "another server's is another account");
    assert_eq!(users(), ["dev_user", "live_user_renamed", "Mapper", "mapper"]);
    config::make_default_account(&mapper).unwrap();
    let mut ed = Editor::new();
    ed.server = live.clone();
    ed.accounts = config::load_accounts();
    assert!(ed.account(None).unwrap_err().contains("sign in as Mapper first"));
    assert!(ed.account(Some("Mapper")).is_err());
    assert_eq!(config::load_account().map(|a| a.user), None);
    assert_eq!(mapache_editor::default_index(&ed.accounts, &live.web), None);
    assert!(!config::save_account(&account(&live, 12, "mapper")).unwrap());
    assert_eq!(users(), ["dev_user", "live_user_renamed", "mapper", "mapper"]);
    assert_eq!(config::load_account().map(|a| (a.uid, a.user)), Some((12, "mapper".to_string())));
    config::sign_out_account(&account(&live, 12, "mapper")).unwrap();
    let all = config::load_accounts();
    assert!(all.iter().any(|a| a.uid == 12 && !a.signed_in() && a.default));

    unsafe { std::env::remove_var("MAPACHE_CONFIG_DIR") };
    let _ = std::fs::remove_dir_all(&dir);
}
