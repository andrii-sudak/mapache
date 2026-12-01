//! Progress reporting and cancellation for long reads, shared with a UI
//! thread through atomics.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Reading,
    /// Building referrers and the spatial index.
    Indexing,
    Done,
}

#[derive(Default, Debug)]
pub struct Progress {
    /// Bytes of the file consumed so far (compressed bytes for .bz2).
    pub read: AtomicU64,
    pub total: AtomicU64,
    phase: AtomicU8,
    cancel: AtomicBool,
    /// The service being asked now (an Overpass instance's host) and
    /// since when, for the user; and their wish to leave it for another.
    source: std::sync::Mutex<Option<(String, std::time::Instant)>>,
    skip: AtomicBool,
}

impl Progress {
    pub fn new(total: u64) -> Arc<Self> {
        let p = Progress::default();
        p.total.store(total, Ordering::Relaxed);
        Arc::new(p)
    }
    /// Fraction of the file read, 0..=1.
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed).max(1);
        (self.read.load(Ordering::Relaxed) as f64 / t as f64).min(1.0) as f32
    }
    pub fn phase(&self) -> Phase {
        match self.phase.load(Ordering::Relaxed) {
            0 => Phase::Reading,
            1 => Phase::Indexing,
            _ => Phase::Done,
        }
    }
    pub fn set_phase(&self, p: Phase) {
        self.phase.store(p as u8, Ordering::Relaxed);
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    /// Now asking `host` (from now on).
    pub fn set_source(&self, host: &str) {
        *self.source.lock().unwrap_or_else(|e| e.into_inner()) = Some((host.to_string(), std::time::Instant::now()));
        self.skip.store(false, Ordering::Relaxed);
    }
    /// The service being asked and for how long, if one was named.
    pub fn source(&self) -> Option<(String, std::time::Duration)> {
        self.source.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(h, t)| (h.clone(), t.elapsed()))
    }
    /// Leave the service being waited for and ask another (Overpass).
    pub fn skip(&self) {
        self.skip.store(true, Ordering::Relaxed);
    }
    /// Whether a skip was asked (and forget it).
    pub fn take_skip(&self) -> bool {
        self.skip.swap(false, Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    }
}

/// Counts bytes read through it into a `Progress`.
pub struct CountingReader<R> {
    inner: R,
    progress: Arc<Progress>,
}

impl<R> CountingReader<R> {
    pub fn new(inner: R, progress: Arc<Progress>) -> Self {
        CountingReader { inner, progress }
    }
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Cancelled: stop receiving now rather than at the end.
        if self.progress.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = self.inner.read(buf)?;
        self.progress.read.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}
