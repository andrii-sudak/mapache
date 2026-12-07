use mapache_core::{DataSet, Member};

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

pub fn to_end(n: usize, sel: &[usize], top: bool) -> Vec<usize> {
    let mut picked = vec![false; n];
    for &i in sel.iter().filter(|&&i| i < n) {
        picked[i] = true;
    }
    let (chosen, rest): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| picked[i]);
    if top { [chosen, rest].concat() } else { [rest, chosen].concat() }
}

pub fn moved_to(n: usize, sel: &[usize], to: usize) -> Vec<usize> {
    let mut picked = vec![false; n];
    for &i in sel.iter().filter(|&&i| i < n) {
        picked[i] = true;
    }
    let (chosen, mut rest): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| picked[i]);
    let to = to.min(rest.len());
    rest.splice(to..to, chosen);
    rest
}

pub fn apply(members: &[Member], order: &[usize]) -> Vec<Member> {
    order.iter().map(|&i| members[i]).collect()
}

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
    fn moved_together_to_a_place_of_the_rest() {
        assert_eq!(moved_to(5, &[3, 1], 2), [0, 2, 1, 3, 4]);
        assert_eq!(moved_to(3, &[0], 9), [1, 2, 0]);
        assert_eq!(moved_to(3, &[1], 1), [0, 1, 2], "where it was");
    }

    #[test]
    fn blocks_move_one_place_keeping_the_room_between() {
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
        assert_eq!(reversed(&ds, members, &[2, 5]), [0, 1, 5, 3, 4, 2]);
    }
}
