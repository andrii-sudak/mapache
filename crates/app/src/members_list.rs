//! The members picked in a relation's members list (properties panel):
//! rows by position, as a member can be in a relation twice. The list's
//! own actions say where the members go, so the pick follows them; any
//! other change of the data (an undo, an edit elsewhere) clears it.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use mapache_core::Prim;

/// Picked rows of one relation's list.
#[derive(Clone, Debug)]
pub struct Picked {
    pub rel: Prim,
    generation: u64,
    pub rows: BTreeSet<usize>,
    /// Where a Shift-click or Shift+arrow range starts.
    anchor: usize,
    /// The row the arrow keys move from.
    pub cursor: usize,
    /// Where the list's own action sends each row (`None`: removed), and
    /// when it was sent: applied when the data changes next, if soon (an
    /// action that failed changes nothing).
    pending: Option<(Vec<Option<usize>>, Instant)>,
    /// How many members there were.
    n: usize,
    /// A member may come in at this row (editing on the map): if the
    /// data's next change is one member more, the pick goes onto it. Set
    /// again every frame it applies.
    insert: Option<usize>,
}

impl Picked {
    pub fn new(rel: Prim, generation: u64) -> Self {
        Picked { rel, generation, rows: BTreeSet::new(), anchor: 0, cursor: 0, pending: None, n: 0, insert: None }
    }

    /// Kept up with the data: the same relation, `n` members now.
    pub fn sync(&mut self, rel: Prim, generation: u64, n: usize) {
        if rel != self.rel {
            *self = Picked::new(rel, generation);
            return;
        }
        let insert = self.insert.take();
        if generation != self.generation {
            self.generation = generation;
            match self.pending.take().filter(|(_, at)| at.elapsed() < Duration::from_secs(2)) {
                _ if insert.is_some() && n == self.n + 1 => {
                    let at = insert.unwrap_or_default();
                    self.rows = BTreeSet::from([at]);
                    (self.anchor, self.cursor) = (at, at);
                }
                Some((to, _)) => {
                    let go = |i: usize| to.get(i).copied().flatten();
                    self.rows = self.rows.iter().filter_map(|&i| go(i)).collect();
                    self.anchor = go(self.anchor).unwrap_or(0);
                    self.cursor = go(self.cursor).or_else(|| self.rows.first().copied()).unwrap_or(self.cursor);
                }
                None => self.rows.clear(),
            }
        }
        self.n = n;
        self.rows.retain(|&i| i < n);
        self.cursor = self.cursor.min(n.saturating_sub(1));
        self.anchor = self.anchor.min(n.saturating_sub(1));
    }

    /// The list's own action is about to send row `i` to `to[i]`.
    pub fn expect(&mut self, to: Vec<Option<usize>>) {
        self.pending = Some((to, Instant::now()));
    }

    /// A member may come in at row `at` before the next frame (a click on
    /// the map): the pick goes onto it.
    pub fn expect_insert(&mut self, at: usize) {
        self.insert = Some(at);
    }

    /// A click on row `i`: alone; with Shift, the range from the anchor;
    /// with Ctrl/Cmd, added or taken out.
    pub fn click(&mut self, i: usize, range: bool, toggle: bool) {
        if range {
            self.rows = span(self.anchor, i);
        } else if toggle {
            if !self.rows.remove(&i) {
                self.rows.insert(i);
            }
            self.anchor = i;
        } else {
            self.rows = BTreeSet::from([i]);
            self.anchor = i;
        }
        self.cursor = i;
    }

    /// The arrow keys: the cursor one row up or down (of `n`), alone or,
    /// with Shift, the range from the anchor to it.
    pub fn step(&mut self, up: bool, extend: bool, n: usize) {
        if n == 0 {
            return;
        }
        let at = if self.rows.is_empty() { self.cursor } else if up { self.cursor.saturating_sub(1) } else { (self.cursor + 1).min(n - 1) };
        self.cursor = at;
        if extend {
            self.rows = span(self.anchor, at);
        } else {
            self.rows = BTreeSet::from([at]);
            self.anchor = at;
        }
    }

    pub fn all(&mut self, n: usize) {
        self.rows = (0..n).collect();
    }

    pub fn indices(&self) -> Vec<usize> {
        self.rows.iter().copied().collect()
    }
}

fn span(a: usize, b: usize) -> BTreeSet<usize> {
    (a.min(b)..=a.max(b)).collect()
}

/// Where each row goes when the members are put in `order` (`order[k]`:
/// the old row of the member that goes to `k`).
pub fn sent_by_order(order: &[usize]) -> Vec<Option<usize>> {
    mapache_tools::members::positions(order).into_iter().map(Some).collect()
}

/// Where each of `n` rows goes when the rows `gone` are removed.
pub fn sent_by_removing(n: usize, gone: &[usize]) -> Vec<Option<usize>> {
    let mut k = 0;
    (0..n)
        .map(|i| {
            if gone.contains(&i) {
                None
            } else {
                k += 1;
                Some(k - 1)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::RelIdx;

    const R: Prim = Prim::Relation(RelIdx(0));

    #[test]
    fn clicks_and_keys_pick_rows() {
        let mut p = Picked::new(R, 1);
        p.click(2, false, false);
        p.click(5, true, false);
        assert_eq!(p.indices(), [2, 3, 4, 5], "Shift: the range from the anchor");
        p.click(3, false, true);
        assert_eq!(p.indices(), [2, 4, 5], "Ctrl/Cmd: one taken out");
        p.step(false, false, 8);
        assert_eq!((p.indices(), p.cursor), (vec![4], 4));
        p.step(false, true, 8);
        p.step(false, true, 8);
        assert_eq!(p.indices(), [4, 5, 6]);
        p.step(true, false, 8);
        assert_eq!(p.indices(), [5]);
    }

    #[test]
    fn the_pick_follows_its_own_actions_and_goes_on_others() {
        let mut p = Picked::new(R, 1);
        p.click(1, false, false);
        p.click(3, false, true);
        // Moved up one place: rows 1 and 3 go to 0 and 2.
        p.expect(sent_by_order(&mapache_tools::members::shifted(5, &[1, 3], true).unwrap()));
        p.sync(R, 2, 5);
        assert_eq!(p.indices(), [0, 2]);
        // Row 0 removed: row 2 is row 1 now.
        p.expect(sent_by_removing(5, &[0]));
        p.sync(R, 3, 4);
        assert_eq!(p.indices(), [1]);
        // An undo (no action of the list's): the pick goes.
        p.sync(R, 4, 5);
        assert!(p.rows.is_empty());
        // Edited on the map, a member in after the picked row: the pick
        // goes onto it, to go on from there; one taken out: the pick goes.
        p.click(0, false, false);
        p.expect_insert(1);
        p.sync(R, 5, 6);
        assert_eq!(p.indices(), [1]);
        p.expect_insert(2);
        p.sync(R, 6, 5);
        assert!(p.rows.is_empty());
        // Another relation: a new pick.
        p.click(1, false, false);
        p.sync(Prim::Relation(RelIdx(1)), 4, 3);
        assert!(p.rows.is_empty());
    }
}
