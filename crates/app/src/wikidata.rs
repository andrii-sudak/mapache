//! Wikidata lookups for the Wikidata fields, in the background: a search
//! by name (on request, one at a time) and items described by id, kept
//! for the session. Off with the other outside lookups (Settings →
//! Interface).

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;
use mapache_io::wikidata::Item;

const RESULTS: usize = 8;

/// A search's text and its answer (None while on the way).
pub type Search = (String, Option<Result<Vec<Item>, String>>);

enum Msg {
    Search(String, Result<Vec<Item>, String>),
    Item(String, Result<Item, String>),
}

pub struct Wikidata {
    /// The last search: its text, and the answer (None while on the way).
    search: Option<Search>,
    /// Items by "lang\tid"; None while on the way.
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

/// The interface's language without its region (`pt` of `pt-BR`).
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

    /// Search for `text` (a new search replaces the last one).
    pub fn find(&mut self, ctx: &egui::Context, text: &str) {
        let text = text.trim().to_string();
        if text.is_empty() || self.search.as_ref().is_some_and(|(t, _)| *t == text) {
            return;
        }
        self.search = Some((text.clone(), None));
        let lang = lang();
        crate::loader::reply(&self.tx, ctx, move || Msg::Search(text.clone(), mapache_io::wikidata::search(&text, &lang, RESULTS)));
    }

    /// The last search: its text and its answer (None while on the way).
    pub fn found(&mut self) -> Option<Search> {
        self.receive();
        self.search.clone()
    }

    pub fn clear_search(&mut self) {
        self.search = None;
    }

    /// An item described (None while on the way, or not asked yet: asked
    /// now).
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
