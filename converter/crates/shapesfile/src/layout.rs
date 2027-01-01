//! What lies where on the disc. A drive that has to seek for everything comes too late (M4 of `docs/map.md`), so each region of the map has a copy of
//! all that its places name, in the order in which somebody who walks through it needs it: the coarsest levels first, then along Hilbert's curve.

use outdoors::pieces::curve;
use std::collections::{BTreeMap, HashMap, HashSet};

/// What the layout has to know of a unit: sectors that a copy takes, and the coarsest unit that stands for it, or itself.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub sectors: u32,
    pub root: u32,
}

fn at((x, y): (i32, i32)) -> u32 {
    curve((x + 32768) as u32 & 0xffff, (y + 32768) as u32 & 0xffff)
}

/// The units in the order of the disc, those with several copies several times. `side`: places along a side of a region; 0: everything lies there once,
/// near what it is used with. `most`: sectors that all together may take; what is dear to copy then lies only once. What no place names comes last.
#[must_use]
pub fn lay(items: &[Item], places: &[((i32, i32), Vec<u32>)], side: i32, most: u64) -> Vec<u32> {
    // Of each region and unit: a copy of the first need of it. The coarsest first.
    let mut regions: BTreeMap<u32, HashMap<u32, (u32, u32)>> = BTreeMap::new();
    if side <= 0 {
        let mut middle: BTreeMap<u32, (i64, i64, i64)> = BTreeMap::new();
        for (q, units) in places {
            for &u in units.iter().flat_map(|u| [u, &items[*u as usize].root]) {
                let m = middle.entry(u).or_default();
                *m = (m.0 + i64::from(q.0), m.1 + i64::from(q.1), m.2 + 1);
            }
        }
        let all = regions.entry(0).or_default();
        all.extend(middle.into_iter().map(|(u, m)| (u, (1, at((m.0.div_euclid(m.2) as i32, m.1.div_euclid(m.2) as i32))))));
    } else {
        for (q, units) in places {
            let r = regions.entry(at((q.0.div_euclid(side), q.1.div_euclid(side)))).or_default();
            for (u, own) in units.iter().flat_map(|&u| [(u, true), (items[u as usize].root, false)]) {
                let need = (u32::from(own && items[u as usize].root != u), at(*q));
                r.entry(u).and_modify(|n| *n = (*n).min(need)).or_insert(need);
            }
        }
    }
    let mut users: Vec<Vec<u32>> = vec![vec![]; items.len()];
    for (r, of) in &regions {
        of.keys().for_each(|&u| users[u as usize].push(*r));
    }
    let copies = |u: u32| (users[u as usize].len() as u64).saturating_sub(1) * u64::from(items[u as usize].sectors);
    let mut taken: u64 = items.iter().map(|i| u64::from(i.sectors)).sum();
    let mut dear: Vec<u32> = (0..items.len() as u32).filter(|&u| copies(u) > 0).collect();
    dear.sort_by_key(|&u| (items[u as usize].sectors, u));
    let mut once = HashSet::new();
    for u in dear {
        if taken + copies(u) <= most { taken += copies(u) } else { once.insert(u); }
    }
    let mut out = vec![];
    for (r, of) in regions {
        let mut of: Vec<_> = of.into_iter().filter(|(u, _)| !once.contains(u) || users[*u as usize][users[*u as usize].len() / 2] == r).map(|(u, need)| (need, u)).collect();
        of.sort_unstable();
        out.extend(of.into_iter().map(|u| u.1));
    }
    out.extend((0..items.len() as u32).filter(|&u| users[u as usize].is_empty()));
    out
}

/// How the units of a region lie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Those that at least this share of its places needs in one run, then by the first place along the curve that needs them.
    Common(f32),
    /// By how many of its places need them.
    Many,
    /// Those that several quarters of the region need before all others, then the same within each quarter, and so on.
    Quarters,
}

/// Like `lay`, but by worth: each unit lies once, in the region with most places that need it, and what is left of `most` sectors goes to those copies
/// in other regions that spare most places a way for each sector.
#[must_use]
pub fn spread(items: &[Item], places: &[((i32, i32), Vec<u32>)], side: i32, order: Order, most: u64) -> Vec<u32> {
    // Region, unit: how many places need it, the first along the curve, and the smallest square of places (its side as a power of two) with all of them.
    struct Need { count: u32, first: u32, low: (i32, i32), high: (i32, i32) }
    let mut regions: BTreeMap<u32, (u32, HashMap<u32, Need>)> = BTreeMap::new();
    for (q, units) in places {
        let r = regions.entry(at((q.0.div_euclid(side), q.1.div_euclid(side)))).or_default();
        r.0 += 1;
        let mut all: Vec<u32> = units.iter().flat_map(|&u| [u, items[u as usize].root]).collect();
        all.sort_unstable();
        all.dedup();
        for u in all {
            let n = r.1.entry(u).or_insert(Need { count: 0, first: u32::MAX, low: *q, high: *q });
            n.count += 1;
            n.first = n.first.min(at(*q));
            n.low = (n.low.0.min(q.0), n.low.1.min(q.1));
            n.high = (n.high.0.max(q.0), n.high.1.max(q.1));
        }
    }
    let mut home: Vec<Option<(u32, u32)>> = vec![None; items.len()];
    for (&r, (_, of)) in &regions {
        for (&u, n) in of {
            let h = &mut home[u as usize];
            if h.is_none_or(|h| (n.count, r) > (h.1, h.0)) { *h = Some((r, n.count)) }
        }
    }
    let mut left = most.saturating_sub(items.iter().map(|i| u64::from(i.sectors)).sum());
    let mut more: Vec<(u32, u32, u32)> = regions.iter().flat_map(|(&r, (_, of))| of.iter().map(move |(&u, n)| (n.count, r, u))).filter(|&(_, r, u)| home[u as usize].is_some_and(|h| h.0 != r)).collect();
    // Places a sector, without a fraction.
    more.sort_unstable_by(|a, b| (u64::from(b.0) * u64::from(items[a.2 as usize].sectors)).cmp(&(u64::from(a.0) * u64::from(items[b.2 as usize].sectors))).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut there: HashSet<(u32, u32)> = home.iter().enumerate().filter_map(|(u, h)| Some((h.as_ref()?.0, u as u32))).collect();
    for (_, r, u) in more {
        let s = u64::from(items[u as usize].sectors);
        if s <= left {
            left -= s;
            there.insert((r, u));
        }
    }
    let mut out = vec![];
    for (r, (count, of)) in &regions {
        let mut of: Vec<_> = of.iter().filter(|(u, _)| there.contains(&(*r, **u))).map(|(&u, n)| {
            let key = match order {
                Order::Common(share) => if n.count as f32 >= share * *count as f32 { (0, 0) } else { (1, n.first) },
                Order::Many => (u32::MAX - n.count, n.first),
                Order::Quarters => {
                    // The square of the curve that holds all of them: where it begins, the larger ones first.
                    let bits = (0..).find(|b| (n.low.0 >> b, n.low.1 >> b) == (n.high.0 >> b, n.high.1 >> b) || 1 << b >= side).expect("the region holds them");
                    (n.first >> (2 * bits) << (2 * bits), 32 - bits as u32)
                }
            };
            (key, u)
        }).collect();
        of.sort_unstable();
        out.extend(of.into_iter().map(|o| o.1));
    }
    out.extend((0..items.len() as u32).filter(|&u| home[u as usize].is_none()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two regions of 4 x 4 places that share a unit; one unit that nobody names.
    fn two() -> (Vec<Item>, Vec<((i32, i32), Vec<u32>)>) {
        let items = [(1, 1), (1, 1), (5, 2), (2, 3), (1, 4)].map(|(sectors, root)| Item { sectors, root }).to_vec();
        (items, vec![((0, 0), vec![0, 2]), ((3, 3), vec![0]), ((-1, 0), vec![0, 3])])
    }

    #[test]
    fn each_region_has_all_that_it_needs_and_the_coarsest_first() {
        let (items, places) = two();
        let order = lay(&items, &places, 4, u64::MAX);
        let mut parts: Vec<Vec<u32>> = vec![vec![]];
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 0, 1, 1, 2, 3, 4], "unit 1 is the coarse one of 0");
        assert_eq!(order.last(), Some(&4), "nobody names it");
        for &u in &order[..6] {
            if parts.last().unwrap().contains(&u) { parts.push(vec![]) }
            parts.last_mut().unwrap().push(u);
        }
        assert!(parts.len() == 2 && parts.iter().all(|p| p.iter().position(|&u| u == 1) < p.iter().position(|&u| u == 0)), "{parts:?}");
    }

    #[test]
    fn copies_go_where_they_spare_most_ways() {
        // Unit 0 is needed by both regions, twice in the second; 1 by both and large; 2 and 3 by one place each.
        let items = [1, 9, 1, 1, 1].iter().enumerate().map(|(i, &sectors)| Item { sectors, root: i as u32 }).collect::<Vec<_>>();
        let places = vec![((0, 0), vec![0, 1, 2]), ((8, 0), vec![0, 1]), ((9, 0), vec![0, 3])];
        for order in [Order::Common(0.75), Order::Many, Order::Quarters] {
            let count = |most: u64| { let o = spread(&items, &places, 8, order, most); [0, 1, 2, 3, 4].map(|u| o.iter().filter(|&&v| v == u).count()) };
            assert_eq!(count(13), [1; 5], "{order:?}: no room for a copy");
            assert_eq!(count(14), [2, 1, 1, 1, 1], "{order:?}: the one that is worth more for each sector");
            assert_eq!(count(23), [2, 2, 1, 1, 1], "{order:?}");
        }
        let order = spread(&items, &places, 8, Order::Many, u64::MAX);
        assert_eq!(order, [0, 1, 2, 0, 1, 3, 4], "in each region what most of its places need comes first; what nobody needs last of all");
        assert_eq!(order, spread(&items, &places, 8, Order::Common(0.75), u64::MAX));
    }

    #[test]
    fn what_is_dear_lies_once_when_there_is_no_room() {
        let (mut items, places) = two();
        items[0].sectors = 3;
        // Ten sectors for everything once; a copy of unit 1 has room, one of unit 0 has not.
        let order = lay(&items, &places, 4, 13);
        assert_eq!([0, 1].map(|u| order.iter().filter(|&&o| o == u).count()), [1, 2]);
        let mut once = lay(&items, &places, 0, u64::MAX);
        once.sort_unstable();
        assert_eq!(once, [0, 1, 2, 3, 4]);
    }
}
