//! Elevation for the 3D view, downloaded in the background while the
//! view shows it: the sources, sampling and laying the meshes on it are
//! `mapache_mod_view3d::terrain`'s (re-exported here); this is the loader
//! (two threads, a repaint when pieces come) and the credits shown.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

pub use mapache_mod_view3d::terrain::*;
use mapache_core::BBox;
use rustc_hash::{FxHashMap, FxHashSet};

/// How far around what the view asks for the pieces loaded are kept
/// (degrees, about 2 km): going back and forth along its edge doesn't load
/// them again and again.
const KEEP: f64 = 0.02;

/// Short credit shown with the view, and the dataset's full list.
pub const CREDIT: &str = "Elevation: Terrain Tiles (AWS Open Data) · SRTM, GMTED2010, 3DEP: U.S. Geological Survey · EU-DEM: Copernicus · and others";
pub const CREDITS: &str = "ArcticDEM terrain data DEM(s) were created from DigitalGlobe, Inc., imagery and funded under National Science Foundation awards 1043681, 1559691, and 1542736;
Australia terrain data © Commonwealth of Australia (Geoscience Australia) 2017;
Austria terrain data © offene Daten Österreichs – Digitales Geländemodell (DGM) Österreich;
Canada terrain data contains information licensed under the Open Government Licence – Canada;
Europe terrain data produced using Copernicus data and information funded by the European Union - EU-DEM layers;
Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration
Mexico terrain data source: INEGI, Continental relief, 2016;
New Zealand terrain data Copyright 2011 Crown copyright (c) Land Information New Zealand and the New Zealand Government (All rights reserved);
Norway terrain data © Kartverket;
United Kingdom terrain data © Environment Agency copyright and/or database right 2015. All rights reserved;
United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey.";

pub const IGN_CREDIT: &str = "Elevation from MDT © Instituto Geográfico Nacional de España (CC BY 4.0 scne.es) · elsewhere from Terrain Tiles (AWS Open Data)";

/// What a worker fetches: a Terrain Tile or an IGN cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Piece {
    Tile(Key),
    Cell(Cell),
}

enum Got {
    Tile(Dem),
    Cell(Grid),
}

/// The loader: pieces asked for, loaded, failed.
pub struct Terrain {
    tiles: FxHashMap<Key, Arc<Dem>>,
    cells: FxHashMap<Cell, Option<Arc<Grid>>>,
    asked: HashSet<Piece>,
    /// Pieces that failed, and when they may be asked again.
    failed: HashMap<Piece, std::time::Instant>,
    jobs: Sender<Piece>,
    done: Receiver<(Piece, Result<Got, String>)>,
    pub source: Source,
    sampler: Sampler,
    /// Grows when tiles come (the view lays tiles on the ground again).
    pub version: u64,
    pub last_error: Option<String>,
    /// Where IGN cells came after failing (the Terrain Tiles were used
    /// there meanwhile): taken by the view, which lays those tiles again.
    pub late: Vec<BBox>,
}

impl Terrain {
    pub fn new(ctx: eframe::egui::Context) -> Terrain {
        let agent = mapache_io::http::timed(std::time::Duration::from_secs(10), std::time::Duration::from_secs(30));
        let (jobs, done) = crate::loader::workers(&ctx, 2, move |key: Piece| {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match key {
                Piece::Tile(k) => fetch(&agent, k).map(Got::Tile),
                Piece::Cell(c) => fetch_cell(&agent, c).map(Got::Cell),
            }))
            .unwrap_or_else(|_| Err("elevation: a piece could not be read".into()));
            (key, r)
        });
        Terrain { tiles: Default::default(), cells: Default::default(), asked: HashSet::new(), failed: HashMap::new(), jobs, done, source: Source::default(), sampler: Sampler::default(), version: 0, last_error: None, late: Vec::new() }
    }

    /// Use this source from now on.
    pub fn set_source(&mut self, source: Source) {
        if source != self.source {
            self.source = source;
            self.version += 1;
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        self.sampler = Sampler::new(Arc::new(self.tiles.clone()), Arc::new(self.cells.clone()), self.source);
    }

    fn ask(&mut self, piece: Piece, now: std::time::Instant) {
        if self.asked.contains(&piece) || self.failed.get(&piece).is_some_and(|t| now < *t) {
            return;
        }
        if self.jobs.send(piece).is_ok() {
            self.asked.insert(piece);
        }
    }

    /// Ask for the pieces under these boxes (those not loaded nor on their
    /// way), and let go of those loaded farther than `KEEP` from all of
    /// them: what the view needs stays, and the rest doesn't grow as it
    /// goes on (one that is needed again comes back from the disk cache).
    pub fn want(&mut self, boxes: &[BBox]) {
        let now = std::time::Instant::now();
        for b in boxes {
            for k in tiles_of(b) {
                if !self.tiles.contains_key(&k) {
                    self.ask(Piece::Tile(k), now);
                }
            }
            if self.source == Source::Ign {
                for c in cells_of(b) {
                    if !self.cells.get(&c).is_some_and(Option::is_some) {
                        self.ask(Piece::Cell(c), now);
                    }
                }
            }
        }
        self.let_go(boxes, now);
    }

    /// Let go of every piece loaded (the view closed).
    pub fn release(&mut self) {
        self.let_go(&[], std::time::Instant::now());
    }

    /// Let go of the pieces loaded farther than `KEEP` from all of these
    /// boxes, and of their failures.
    fn let_go(&mut self, boxes: &[BBox], now: std::time::Instant) {
        let near: Vec<BBox> = boxes.iter().map(|b| BBox::from_degrees(b.min.lat() - KEEP, b.min.lon() - KEEP, b.max.lat() + KEEP, b.max.lon() + KEEP)).collect();
        let tiles: FxHashSet<Key> = near.iter().flat_map(tiles_of).collect();
        let cells: FxHashSet<Cell> = near.iter().flat_map(cells_of).collect();
        let had = self.tiles.len() + self.cells.len();
        self.tiles.retain(|k, _| tiles.contains(k));
        self.cells.retain(|c, _| cells.contains(c));
        // A failure is forgotten with its time, or with its piece let go.
        self.failed.retain(|k, t| {
            now < *t
                && match k {
                    Piece::Tile(k) => tiles.contains(k),
                    Piece::Cell(c) => cells.contains(c),
                }
        });
        if self.tiles.len() + self.cells.len() < had {
            self.refresh();
        }
    }

    /// Tiles that came; true if any did.
    pub fn receive(&mut self) -> bool {
        let mut any = false;
        while let Ok((k, r)) = self.done.try_recv() {
            self.asked.remove(&k);
            match r {
                Ok(Got::Tile(h)) => {
                    if let Piece::Tile(t) = k {
                        self.tiles.insert(t, Arc::new(h));
                    }
                    any = true;
                }
                Ok(Got::Cell(g)) => {
                    if let Piece::Cell(c) = k {
                        // Come after failing: what was laid on the tiles
                        // there is to be laid again.
                        if self.cells.insert(c, Some(Arc::new(g))).is_some() {
                            let (s, w) = (c.0 as f64 * 0.01, c.1 as f64 * 0.01);
                            self.late.push(BBox::from_degrees(s, w, s + 0.01, w + 0.01));
                        }
                    }
                    any = true;
                }
                Err(e) => {
                    self.failed.insert(k, std::time::Instant::now() + std::time::Duration::from_secs(30));
                    // A cell that failed: Terrain Tiles there until it comes.
                    if let Piece::Cell(c) = k {
                        self.cells.entry(c).or_insert(None);
                        any = true;
                    }
                    self.last_error = Some(e);
                }
            }
        }
        if any {
            self.version += 1;
            self.refresh();
        }
        any
    }

    pub fn sampler(&self) -> Sampler {
        self.sampler.clone()
    }

    /// Tiles on their way.
    pub fn busy(&self) -> bool {
        !self.asked.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::LatLon;

    #[test]
    fn pieces_far_from_the_view_are_let_go() {
        let mut t = Terrain::new(eframe::egui::Context::default());
        let (here, far) = (LatLon::from_degrees(40.0, -3.0), LatLon::from_degrees(40.5, -3.0));
        let view = BBox::from_degrees(39.99, -3.01, 40.01, -2.99);
        for p in [here, far] {
            for k in tiles_of(&BBox::point(p)) {
                t.tiles.insert(k, Arc::new(Dem::level(600.0)));
            }
            t.cells.insert(cell_of(p), None);
        }
        let later = std::time::Instant::now() + std::time::Duration::from_secs(30);
        t.failed.insert(Piece::Cell(cell_of(here)), later);
        t.failed.insert(Piece::Cell(cell_of(far)), later);
        t.refresh();
        assert!(t.sampler().elevation(far).is_some());
        t.let_go(&[view], std::time::Instant::now());
        // What the view needs stays, and the sampler has let go too.
        assert!(tiles_of(&view).iter().all(|k| t.tiles.contains_key(k)));
        assert!(t.cells.contains_key(&cell_of(here)) && !t.cells.contains_key(&cell_of(far)));
        assert!(t.failed.contains_key(&Piece::Cell(cell_of(here))) && !t.failed.contains_key(&Piece::Cell(cell_of(far))));
        assert_eq!(t.sampler().elevation(here), Some(600.0));
        assert_eq!(t.sampler().elevation(far), None);
        // Only what is near: a few tiles, not every one ever loaded.
        assert!(t.tiles.keys().all(|k| tiles_of(&BBox::from_degrees(39.97, -3.03, 40.03, -2.97)).contains(k)));
    }
}
