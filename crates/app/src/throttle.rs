//! Values that take a scan of the whole data set (counts, the changes to
//! upload), worked out again when the data changes but at most so often:
//! while a node is dragged the data changes every frame. And a view that
//! has stopped moving, before asking a server about it.

use std::time::{Duration, Instant};

/// How often a throttled value is worked out at most.
pub const EVERY: Duration = Duration::from_millis(250);

/// A value and the key (layer uid and data generation, say) it is for.
pub struct Throttled<K, V> {
    key: Option<K>,
    value: V,
    at: Option<Instant>,
}

impl<K, V: Default> Default for Throttled<K, V> {
    fn default() -> Self {
        Throttled { key: None, value: V::default(), at: None }
    }
}

impl<K: PartialEq, V> Throttled<K, V> {
    /// The key the value kept is for.
    pub fn key(&self) -> Option<&K> {
        self.key.as_ref()
    }

    /// The value kept, as worked out last.
    pub fn value(&self) -> &V {
        &self.value
    }

    /// The value for `key`: worked out with `f` when the key changed and
    /// the last time was `every` ago or more (or never); else the one
    /// kept, with how long until it may be worked out again (to look
    /// again then). None: it's up to date.
    pub fn get(&mut self, key: K, now: Instant, every: Duration, f: impl FnOnce() -> V) -> (&V, Option<Duration>) {
        if self.key.as_ref() == Some(&key) {
            return (&self.value, None);
        }
        let since = self.at.map(|t| now.saturating_duration_since(t));
        if let Some(since) = since.filter(|s| *s < every) {
            return (&self.value, Some(every - since));
        }
        self.value = f();
        self.key = Some(key);
        self.at = Some(now);
        (&self.value, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_out_at_most_every_so_often() {
        let mut t: Throttled<u64, usize> = Throttled::default();
        let mut runs = 0;
        let t0 = Instant::now();
        let mut at = |t: &mut Throttled<u64, usize>, g: u64, ms: u64| *t.get(g, t0 + Duration::from_millis(ms), EVERY, || { runs += 1; g as usize }).0;
        assert_eq!(at(&mut t, 1, 0), 1);
        // The same data: kept. New data every frame (a drag): kept until
        // a quarter second has passed, then worked out once.
        assert_eq!(at(&mut t, 1, 10), 1);
        assert_eq!(at(&mut t, 2, 16), 1);
        assert_eq!(at(&mut t, 3, 200), 1);
        assert_eq!(at(&mut t, 4, 250), 4);
        assert_eq!(at(&mut t, 4, 260), 4);
        drop(at);
        assert_eq!(runs, 2);
        // A stale value says when to look again.
        let (_, wait) = t.get(5, t0 + Duration::from_millis(300), EVERY, || 5);
        assert_eq!(wait, Some(Duration::from_millis(200)));
    }
}

/// Waiting for the view to settle before a download about it (notes,
/// photos): a pan asks nothing until it ends.
#[derive(Default)]
pub struct Settle(Option<(mapache_core::BBox, Instant)>);

impl Settle {
    /// Once `view` has stayed as it is for 600 ms: the box to ask about,
    /// half the view's size more each way so small pans need nothing.
    /// Before that None, and a repaint asked for to look again.
    pub fn ready(&mut self, view: mapache_core::BBox, ctx: &eframe::egui::Context) -> Option<mapache_core::BBox> {
        match self.0 {
            Some((b, t)) if b == view && t.elapsed() > Duration::from_millis(600) => {
                self.0 = None;
                let (dl, dn) = ((view.max.lat() - view.min.lat()) * 0.5, (view.max.lon() - view.min.lon()) * 0.5);
                Some(mapache_core::BBox::from_degrees(view.min.lat() - dl, view.min.lon() - dn, view.max.lat() + dl, view.max.lon() + dn))
            }
            Some((b, _)) if b == view => {
                ctx.request_repaint_after(Duration::from_millis(200));
                None
            }
            _ => {
                self.0 = Some((view, Instant::now()));
                ctx.request_repaint_after(Duration::from_millis(650));
                None
            }
        }
    }

    /// Whether a view is waiting to settle.
    pub fn waiting(&self) -> bool {
        self.0.is_some()
    }
}
