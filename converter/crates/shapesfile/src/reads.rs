//! What the drive has to do with a file: the reads for a place from nothing, and for a step to the next one, as the console plans them
//! (`runtime/core/roam.cpp`): first what the place needs, always the copy that lies next, up to `SPAN` sectors at a time, and at most `GAP`
//! between two units read along.

use crate::check::{Bytes, Read};
use crate::layout::Item;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const SPAN: u32 = 64;
pub const GAP: u32 = 16;
/// Units in one read.
const AT_ONCE: usize = 64;
/// Going back costs as much as going so many sectors further ahead.
const BACK: u32 = 32;

/// Where each unit lies: the first sector of each of its copies.
#[must_use]
pub fn lie(items: &[Item], order: &[u32]) -> (Vec<Vec<u32>>, u32) {
    let mut of = vec![vec![]; items.len()];
    let mut next = 0;
    for &u in order {
        of[u as usize].push(next);
        next += items[u as usize].sectors;
    }
    (of, next)
}

/// Reads and sectors to get these units, and where the drive is then.
#[must_use]
pub fn fetch(items: &[Item], lies: &[Vec<u32>], wanted: &[u32], mut head: u32) -> (u32, u32, u32) {
    let mut missing: Vec<u32> = wanted.to_vec();
    missing.sort_unstable();
    missing.dedup();
    let (mut reads, mut sectors) = (0, 0);
    while !missing.is_empty() {
        let far = |s: u32| if s >= head { s - head } else { head - s + BACK };
        let (_, at, best) = missing.iter().flat_map(|&u| lies[u as usize].iter().map(move |&s| (s, u))).map(|(s, u)| (far(s), s, u)).min().expect("each lies somewhere");
        // The first copy that lies within the read, as the console takes it.
        let fits = |u: u32| lies[u as usize].iter().copied().find(|&s| s >= at && (u == best && s == at || s + items[u as usize].sectors <= at + SPAN));
        let mut found: Vec<(u32, u32)> = missing.iter().filter_map(|&u| Some((fits(u)?, u))).collect();
        found.sort_unstable();
        found.truncate(AT_ONCE);
        let mut end = at;
        let mut came = HashSet::new();
        for (s, u) in found {
            if s > end + GAP {
                break;
            }
            end = end.max(s + items[u as usize].sectors);
            came.insert(u);
        }
        reads += 1;
        sectors += end - at;
        head = end;
        missing.retain(|u| !came.contains(u));
    }
    (reads, sectors, head)
}

/// Units with their sectors, and what each place names, out of a file; without solids, which are not read for looking. The list of a place comes with it.
/// And the order in which they lie there.
pub fn of_file(file: &Bytes) -> Result<Needs, String> {
    all_of_file(file, false)
}

/// The same, and the solids too if they are wanted.
pub fn all_of_file(file: &Bytes, solids: bool) -> Result<Needs, String> {
    let r = Read::new(file)?;
    let items: Vec<Item> = r.units.iter().enumerate().map(|(i, u)| Item { sectors: if u.made { 0 } else { r.copies[u.first as usize].1.div_ceil(2048) }, root: r.root(i as u32) }).collect();
    let mut places = vec![];
    for (i, _) in r.units.iter().enumerate().filter(|u| u.1.kind == 6) {
        for e in Read::entries(&r.payload(i as u32, 0)?) {
            let mut units: Vec<u32> = e.units.into_iter().filter(|&u| (solids || r.units[u as usize].kind != 4) && !r.units[u as usize].made).collect();
            units.push(i as u32);
            places.push((e.square, units));
        }
    }
    let mut lies: Vec<(u32, u32)> = r.units.iter().enumerate().flat_map(|(i, u)| r.copies[u.first as usize..(u.first + u.copies) as usize].iter().map(move |c| (c.0, i as u32))).collect();
    lies.sort_unstable();
    Ok(Needs { items, places, order: lies.into_iter().map(|l| l.1).collect() })
}

pub struct Needs {
    pub items: Vec<Item>,
    /// The last unit of each is its list.
    pub places: Vec<((i32, i32), Vec<u32>)>,
    pub order: Vec<u32>,
}

/// The same out of a book of measured sizes (`outdoors shared`): count of units; kind, bytes in memory, bytes on the disc and coarsest of each; count
/// of places; of each x, y, how many units, and which. It has a list for each place; in a file `LISTS` x `LISTS` of them are one unit.
#[must_use]
pub fn of_book(bytes: &[u8]) -> Option<Needs> {
    const LISTS: i32 = 16;
    let mut words = bytes.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")));
    let mut next = || words.next();
    let count = next()?;
    let mut kinds = vec![];
    let mut items = vec![];
    for _ in 0..count {
        let [kind, _, disc, root] = [next()?, next()?, next()?, next()?];
        // The console makes the ground from the heights in the cells.
        let disc = if kind == 3 { 0 } else { disc };
        kinds.push((kind, disc));
        items.push(Item { sectors: disc.div_ceil(2048), root });
    }
    let mut places: Vec<((i32, i32), Vec<u32>)> = vec![];
    let mut blocks: BTreeMap<(i32, i32), (u32, u32)> = BTreeMap::new();
    for _ in 0..next()? {
        let q = (next()? as i32, next()? as i32);
        let all = (0..next()?).map(|_| next()).collect::<Option<Vec<u32>>>()?;
        let block = blocks.entry((q.0.div_euclid(LISTS), q.1.div_euclid(LISTS))).or_insert_with(|| {
            items.push(Item { sectors: 0, root: items.len() as u32 });
            (items.len() as u32 - 1, 0)
        });
        block.1 += all.iter().map(|&u| kinds[u as usize]).filter(|k| k.0 == 6).map(|k| k.1).sum::<u32>();
        let mut units: Vec<u32> = all.into_iter().filter(|&u| ![4, 6].contains(&kinds[u as usize].0)).collect();
        units.push(block.0);
        places.push((q, units));
    }
    blocks.values().for_each(|b| items[b.0 as usize].sectors = b.1.div_ceil(2048));
    // The lists of single places are not there any more.
    kinds.iter().zip(&mut items).filter(|k| k.0 .0 == 6).for_each(|k| k.1.sectors = 0);
    Some(Needs { order: vec![], items, places })
}

/// Half have less, one in twenty more, the most.
fn three(mut v: Vec<u32>) -> [u32; 3] {
    v.sort_unstable();
    if v.is_empty() { [0; 3] } else { [v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]] }
}

/// What an order costs: for a place from nothing, and for a step to a place beside it when the store holds what the first needs: reads, sectors read,
/// and sectors wanted, each for half of the places, 95 of 100 and at most. Of the places only one of `every`.
#[must_use]
pub fn cost(items: &[Item], places: &[((i32, i32), Vec<u32>)], order: &[u32], every: usize) -> [[[u32; 3]; 3]; 2] {
    use rayon::prelude::*;
    let (lies, _) = lie(items, order);
    let of: HashMap<(i32, i32), &Vec<u32>> = places.iter().map(|p| (p.0, &p.1)).collect();
    let size = |v: &[u32]| v.iter().map(|&u| items[u as usize].sectors).sum::<u32>();
    let some: Vec<_> = places.iter().step_by(every).collect();
    // Nothing is known of a place before its list is there: it is the last of the units.
    let get = |lies: &[Vec<u32>], units: &[u32], list: u32, head: u32| {
        let first = if units.contains(&list) { fetch(items, lies, &[list], head) } else { (0, 0, head) };
        let rest: Vec<u32> = units.iter().copied().filter(|&u| u != list).collect();
        let then = fetch(items, lies, &rest, first.2);
        (first.0 + then.0, first.1 + then.1, then.2)
    };
    let list = |units: &[u32]| *units.last().expect("a place has a list");
    let new: Vec<(u32, u32, u32)> = some.par_iter().map(|(_, units)| { let f = get(&lies, units, list(units), 0); (f.0, f.1, size(units)) }).collect();
    let step: Vec<(u32, u32, u32)> = some.par_iter().flat_map_iter(|(q, units)| {
        let (_, _, head) = get(&lies, units, list(units), 0);
        let has: HashSet<u32> = units.iter().copied().collect();
        let (of, lies, get) = (&of, &lies, &get);
        [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)].into_iter().filter_map(move |d| {
            let beside = of.get(&(q.0 + d.0, q.1 + d.1))?;
            let more: Vec<u32> = beside.iter().copied().filter(|u| !has.contains(u)).collect();
            let f = get(lies, &more, list(beside), head);
            Some((f.0, f.1, size(&more)))
        }).collect::<Vec<_>>()
    }).collect();
    [new, step].map(|v| [three(v.iter().map(|f| f.0).collect()), three(v.iter().map(|f| f.1).collect()), three(v.iter().map(|f| f.2).collect())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(sectors: &[u32]) -> Vec<Item> {
        sectors.iter().enumerate().map(|(i, &sectors)| Item { sectors, root: i as u32 }).collect()
    }

    #[test]
    fn a_small_gap_is_read_along_and_a_large_one_is_not() {
        let items = items(&[1, GAP, 1, GAP + 1, 1]);
        let (lies, all) = lie(&items, &[0, 1, 2, 3, 4]);
        assert_eq!(all, 36);
        assert_eq!(fetch(&items, &lies, &[0, 2], 0), (1, 18, 18));
        assert_eq!(fetch(&items, &lies, &[2, 4], 0), (2, 2, 36));
        assert_eq!(fetch(&items, &lies, &[4, 0, 2, 4], 0), (2, 19, 36), "each only once");
    }

    #[test]
    fn a_read_ends_after_its_span_but_a_large_unit_comes_whole() {
        let items = items(&[40, 24, 1, 100]);
        let (lies, _) = lie(&items, &[0, 1, 2, 3]);
        assert_eq!(fetch(&items, &lies, &[0, 1, 2], 0), (2, 65, 65));
        assert_eq!(fetch(&items, &lies, &[3], 0), (1, 100, 165));
    }

    #[test]
    fn of_two_copies_the_one_that_lies_next_is_read() {
        let items = items(&[2, 200, 3]);
        let (lies, _) = lie(&items, &[0, 1, 2, 0]);
        assert_eq!(lies[0], [0, 205]);
        assert_eq!(fetch(&items, &lies, &[0], 180), (1, 2, 207));
        assert_eq!(fetch(&items, &lies, &[0], 10), (1, 2, 2));
        // From the beginning the first copy is nearer, though the other lies beside what else is wanted.
        assert_eq!(fetch(&items, &lies, &[0, 2], 0), (2, 5, 205));
    }
}
