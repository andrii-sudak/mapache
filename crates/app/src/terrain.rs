//! Elevation for the 3D view, downloaded in the background while the
//! view shows it: the sources, sampling and laying the meshes on it are
//! `mapache_mod_view3d::terrain`'s (re-exported here); this is the loader
//! (two threads, a repaint when pieces come) and the credits shown.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

pub use mapache_mod_view3d::terrain::*;
use rustc_hash::FxHashMap;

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
    pub late: Vec<mapache_core::BBox>,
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

    /// Ask for the tiles under a box (those not loaded nor on their way).
    pub fn want(&mut self, b: &mapache_core::BBox) {
        let now = std::time::Instant::now();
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
                            self.late.push(mapache_core::BBox::from_degrees(s, w, s + 0.01, w + 0.01));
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

