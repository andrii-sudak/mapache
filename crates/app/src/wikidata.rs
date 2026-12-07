use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;
use mapache_io::wikidata::Item;

const RESULTS: usize = 8;

pub type Search = (String, Option<Result<Vec<Item>, String>>);

enum Msg {
    Search(String, Result<Vec<Item>, String>),
    Item(String, Result<Item, String>),
}

pub struct Wikidata {
    search: Option<Search>,
    items: HashMap<String, Option<Result<Item, String>>>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Default for Wikidata {
    fn default() -> Self {
        let (tx, rx) = channel();
        Wikidata { search: None, items: HashMap::new(), tx, rx }
    }
}

fn lang() -> String {
    crate::i18n::current().split('-').next().unwrap_or("en").to_string()
}

impl Wikidata {
    fn receive(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Search(text, r) => {
                    if let Some((t, answer)) = &mut self.search
                        && *t == text
                    {
                        *answer = Some(r);
                    }
                }
                Msg::Item(key, r) => {
                    self.items.insert(key, Some(r));
                }
            }
        }
    }

    pub fn find(&mut self, ctx: &egui::Context, text: &str) {
        let text = text.trim().to_string();
        if text.is_empty() || self.search.as_ref().is_some_and(|(t, _)| *t == text) {
            return;
        }
        self.search = Some((text.clone(), None));
        let lang = lang();
        crate::loader::reply(&self.tx, ctx, move || Msg::Search(text.clone(), mapache_io::wikidata::search(&text, &lang, RESULTS)));
    }

    pub fn found(&mut self) -> Option<Search> {
        self.receive();
        self.search.clone()
    }

    pub fn clear_search(&mut self) {
        self.search = None;
    }

    pub fn item(&mut self, ctx: &egui::Context, id: &str) -> Option<Result<Item, String>> {
        self.receive();
        let key = format!("{}\t{id}", lang());
        if !self.items.contains_key(&key) {
            self.items.insert(key.clone(), None);
            let (id, lang, k) = (id.to_string(), lang(), key.clone());
            crate::loader::reply(&self.tx, ctx, move || Msg::Item(k, mapache_io::wikidata::item(&id, &lang)));
        }
        self.items.get(&key).cloned().flatten()
    }
}
