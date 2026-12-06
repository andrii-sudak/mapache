//! New orders of a relation's members, for the members list's actions on
//! a selection of members: each gives the order (`order[k]` is the old
//! position of the member that goes to `k`), so the action applies it and
//! the list follows its selection with `positions`.

use mapache_core::{DataSet, Member};

/// The members at `sel` moved one place up (`up`) or down: each block of
/// selected members swaps with the member next to it, the room between
/// blocks kept (JOSM). `None` when a block is at that end already, or
/// nothing is selected.
pub fn shifted(n: usize, sel: &[usize], up: bool) -> Option<Vec<usize>> {
    let mut picked = vec![false; n];
    for &i in sel.iter().filter(|&&i| i < n) {
        picked[i] = true;
    }
    let end = if up { 0 } else { n.checked_sub(1)? };
    if !picked.contains(&true) || picked[end] {
        return None;
    }
    let mut order: Vec<usize> = (0..n).collect();
    // Up: a selected member past an unselected one swaps with it, from the
    // top down, so a block moves whole; down, the same from the bottom up.
    let steps: Box<dyn Iterator<Item = usize>> = if up { Box::new(1..n) } else { Box::new((0..n - 1).rev()) };
    for i in steps {
        let j = if up { i - 1 } else { i + 1 };
        if picked[i] && !picked[j] {
            order.swap(i, j);
            picked.swap(i, j);
        }
    }
    Some(order)
}

/// The members at `sel` (all of them when empty) in the opposite order,
/// each into a slot of the ones reversed. Stops and platforms (PTv2 roles)
/// go among their own slots and the rest among theirs, so a route's stops
/// stay in front of its ways.
pub fn reversed(ds: &DataSet, members: &[Member], sel: &[usize]) -> Vec<usize> {
    let n = members.len();
    let slots: Vec<usize> = if sel.is_empty() {
        (0..n).collect()
    } else {
        let mut s: Vec<usize> = sel.iter().copied().filter(|&i| i < n).collect();
        s.sort_unstable();
        s.dedup();
        s
    };
    let mut order: Vec<usize> = (0..n).collect();
    for stops in [true, false] {
        let mine: Vec<usize> = slots.iter().copied().filter(|&i| crate::relations::stop_or_platform(ds.str(members[i].role)) == stops).collect();
        for (k, &slot) in mine.iter().enumerate() {
            order[slot] = mine[mine.len() - 1 - k];
        }
    }
    order
}

/// The members at `sel` at the top (`top`) or the bottom, in their order;
/// the others after (or before) them, in theirs.
pub fn to_end(n: usize, sel: &[usize], top: bool) -> Vec<usize> {
    let mut picked = vec![false; n];
    for &i in sel.iter().filter(|&&i| i < n) {
        picked[i] = true;
    }
    let (chosen, rest): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| picked[i]);
    if top { [chosen, rest].concat() } else { [rest, chosen].concat() }
}

/// The members in a new order.
pub fn apply(members: &[Member], order: &[usize]) -> Vec<Member> {
    order.iter().map(|&i| members[i]).collect()
}

/// Where each member went: `at[old] = new`.
pub fn positions(order: &[usize]) -> Vec<usize> {
    let mut at = vec![0; order.len()];
    for (new, &old) in order.iter().enumerate() {
        at[old] = new;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::Prim;

    #[test]
    fn blocks_move_one_place_keeping_the_room_between() {
        // Members 0..6, selected 1 and 3-4: up, each block past the member above.
        assert_eq!(shifted(6, &[1, 3, 4], true), Some(vec![1, 0, 3, 4, 2, 5]));
        assert_eq!(shifted(6, &[1, 3, 4], false), Some(vec![0, 2, 1, 5, 3, 4]));
        assert_eq!(shifted(6, &[0, 3], true), None, "a block at the top already");
        assert_eq!(shifted(6, &[5], false), None);
        assert_eq!(shifted(6, &[], true), None);
        let at = positions(&shifted(6, &[1, 3, 4], true).unwrap());
        assert_eq!([at[1], at[3], at[4]], [0, 2, 3], "the selection follows");
    }

    #[test]
    fn to_the_top_or_the_bottom_in_order() {
        assert_eq!(to_end(5, &[3, 1], true), [1, 3, 0, 2, 4]);
        assert_eq!(to_end(5, &[3, 1], false), [0, 2, 4, 1, 3]);
    }

    #[test]
    fn reversed_in_their_slots_stops_apart() {
        let mut b = mapache_core::testkit::Builder::new();
        let n: Vec<_> = (0..5).map(|i| b.node(0.0, i as f64 * 0.001, &[])).collect();
        let ways: Vec<Prim> = (0..4).map(|i| Prim::Way(b.way(&[n[i], n[i + 1]], &[]))).collect();
        let (s1, s2) = (Prim::Node(n[0]), Prim::Node(n[4]));
        let route = b.rel(&[(s1, "stop"), (s2, "platform_entry_only"), (ways[0], ""), (ways[1], ""), (ways[2], "forward"), (ways[3], "")], &[("type", "route")]);
        let ds = b.done();
        let members = &ds.relation(route).members;
        let all = reversed(&ds, members, &[]);
        assert_eq!(all, [1, 0, 5, 4, 3, 2], "stops first still, roles kept with their members");
        assert_eq!(ds.str(apply(members, &all)[3].role), "forward");
        // Some, not together: each takes another's slot.
        assert_eq!(reversed(&ds, members, &[2, 5]), [0, 1, 5, 3, 4, 2]);
    }
}
