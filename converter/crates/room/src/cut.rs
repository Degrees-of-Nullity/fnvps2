//! Batches cut by who sees them.
//!
//! A batch is sent when any of its triangles can be seen from where one stands. Neighbours are often seen by different places: the two sides
//! of a wall, a house and what stands behind it. So every triangle comes with the places that see it, and the triangles of a texture are
//! divided where that makes the sum of all batches cheapest: *(triangles + `FIXED`) times the places, each times the chance that the batch
//! is in the look from there*.

use crate::file::{Loose, Run, BATCH_VERTICES};
use crate::{Batch, Room};
use std::collections::BTreeMap;

/// A set of places, one bit each.
pub type Places = u128;

/// What a batch costs the engine beside its triangles, in triangles: 400 EE cycles (docs/cost-model.md).
const FIXED: f32 = 5.0;
/// The part of a whole turn that one sees at once.
const LOOK: f32 = 75.0 / 360.0;
/// So many cuts are tried along each of the orders.
const TRIES: usize = 15;
const MOST: usize = BATCH_VERTICES / 3;

/// Triangles together: how many, where, and who sees one of them.
#[derive(Clone, Copy)]
struct Sum {
    count: usize,
    low: [f32; 2],
    high: [f32; 2],
    seen: Places,
}

impl Sum {
    const NONE: Sum = Sum { count: 0, low: [f32::MAX; 2], high: [f32::MIN; 2], seen: 0 };

    fn with(self, o: &Sum) -> Sum {
        let side = |a: [f32; 2], b: [f32; 2], f: fn(f32, f32) -> f32| [f(a[0], b[0]), f(a[1], b[1])];
        Sum { count: self.count + o.count, low: side(self.low, o.low, f32::min), high: side(self.high, o.high, f32::max), seen: self.seen | o.seen }
    }

    fn cost(&self, places: &[[f32; 2]]) -> f32 {
        let middle: [f32; 2] = std::array::from_fn(|i| (self.low[i] + self.high[i]) / 2.0);
        let radius = (self.high[0] - middle[0]).hypot(self.high[1] - middle[1]);
        let (mut left, mut chance) = (self.seen, 0.0);
        while left != 0 {
            let p = places[left.trailing_zeros() as usize];
            left &= left - 1;
            let far = (p[0] - middle[0]).hypot(p[1] - middle[1]);
            chance += if far <= radius { 1.0 } else { (LOOK + (radius / far).asin() / std::f32::consts::PI).min(1.0) };
        }
        (self.count as f32 + FIXED * self.count.div_ceil(MOST) as f32) * chance
    }
}

struct One {
    sum: Sum,
    /// Orders to cut along: where it is, the middle of the places that see it, and how many they are.
    keys: [f32; 6],
}

fn sum(all: &[One], of: &[u32]) -> Sum {
    of.iter().fold(Sum::NONE, |s, &i| s.with(&all[i as usize].sum))
}

fn divide(all: &[One], mine: Vec<u32>, places: &[[f32; 2]], out: &mut Vec<Vec<u32>>) {
    let n = mine.len();
    let now = if n > MOST { f32::MAX } else { sum(all, &mine).cost(places) };
    let mut best: Option<(f32, Vec<u32>, usize)> = None;
    for key in 0..6 {
        let mut order = mine.clone();
        order.sort_by(|&a, &b| all[a as usize].keys[key].total_cmp(&all[b as usize].keys[key]).then(a.cmp(&b)));
        let mut at: Vec<usize> = (1..=TRIES).map(|k| n * k / (TRIES + 1)).filter(|&k| k > 0).collect();
        at.dedup();
        // What lies before each cut, and behind it.
        let part = |from: usize, to: usize| sum(all, &order[from..to]);
        let mut before = Vec::with_capacity(at.len());
        let mut s = Sum::NONE;
        for (k, &to) in at.iter().enumerate() {
            s = s.with(&part(if k == 0 { 0 } else { at[k - 1] }, to));
            before.push(s);
        }
        let mut behind = Sum::NONE;
        let mut found = None;
        for k in (0..at.len()).rev() {
            behind = behind.with(&part(at[k], at.get(k + 1).copied().unwrap_or(n)));
            let cost = before[k].cost(places) + behind.cost(places);
            if cost < found.map_or(best.as_ref().map_or(now, |b| b.0), |f: (f32, usize)| f.0) {
                found = Some((cost, at[k]));
            }
        }
        if let Some((cost, at)) = found {
            best = Some((cost, order, at));
        }
    }
    match best {
        None => out.push(mine),
        Some((_, order, at)) => {
            divide(all, order[..at].to_vec(), places, out);
            divide(all, order[at..].to_vec(), places, out);
        }
    }
}

/// Two batches become one where that is cheaper.
fn join(all: &[One], batches: &mut Vec<Vec<u32>>, places: &[[f32; 2]]) {
    let mut sums: Vec<(Sum, f32)> = batches.iter().map(|b| { let s = sum(all, b); (s, s.cost(places)) }).collect();
    let mut order: Vec<usize> = (0..batches.len()).collect();
    order.sort_by_key(|&i| (sums[i].0.count, i));
    for i in order {
        if batches[i].is_empty() || batches[i].len() == MOST {
            continue;
        }
        let gain = |k: usize| {
            let s = sums[i].0.with(&sums[k].0);
            (s.count <= MOST).then(|| sums[i].1 + sums[k].1 - s.cost(places))
        };
        let best = (0..batches.len()).filter(|&k| k != i && !batches[k].is_empty()).filter_map(|k| Some((gain(k)?, k))).filter(|g| g.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, k)) = best {
            let mine = std::mem::take(&mut batches[i]);
            batches[k].extend(mine);
            let s = sum(all, &batches[k]);
            sums[k] = (s, s.cost(places));
        }
    }
    batches.retain(|b| !b.is_empty());
}

/// Cuts all batches of a room anew. `seen`: who sees each triangle, in the order of the vertices; what nobody sees is left out. `places`: where
/// they are. The answer: who sees each of the new batches. A thing that can be taken has one run in each batch again.
pub fn by_places(room: &mut Room, seen: &[Places], places: &[[f32; 2]]) -> Vec<Places> {
    let mut owners = vec![0; seen.len()];
    for l in &room.loose {
        for r in &l.runs {
            let first = room.batches[usize::from(r.batch)].first as usize / 3 + usize::from(r.from);
            owners[first..first + usize::from(r.count)].fill(l.id);
        }
    }
    let mut loose: BTreeMap<u32, Vec<Run>> = BTreeMap::new();
    let old = std::mem::take(&mut room.batches);
    let vertices = std::mem::take(&mut room.vertices);
    let opaque = std::mem::take(&mut room.opaque) as usize;
    let mut out = vec![];
    let mut runs: Vec<(u32, bool, Vec<u32>)> = vec![];
    for (i, b) in old.iter().enumerate() {
        if runs.last().is_none_or(|r| r.0 != b.texture) {
            runs.push((b.texture, i < opaque, vec![]));
        }
        let mine = (b.first / 3..(b.first + b.count) / 3).filter(|&t| seen[t as usize] != 0);
        runs.last_mut().expect("there is one").2.extend(mine);
    }
    for (texture, solid, triangles) in runs {
        let all: Vec<One> = triangles.iter().map(|&t| {
            let v = &vertices[t as usize * 3..][..3];
            let end = |i: usize, f: fn(f32, f32) -> f32| f(f(v[0].position[i], v[1].position[i]), v[2].position[i]);
            let seen = seen[t as usize];
            let (mut left, mut middle) = (seen, [0.0; 2]);
            while left != 0 {
                let p = places[left.trailing_zeros() as usize];
                left &= left - 1;
                middle = [middle[0] + p[0], middle[1] + p[1]];
            }
            let many = seen.count_ones() as f32;
            let at: [f32; 3] = std::array::from_fn(|i| v.iter().map(|v| v.position[i]).sum::<f32>() / 3.0);
            One { sum: Sum { count: 1, low: [end(0, f32::min), end(1, f32::min)], high: [end(0, f32::max), end(1, f32::max)], seen }, keys: [at[0], at[1], at[2], middle[0] / many, middle[1] / many, many] }
        }).collect();
        let mut batches = vec![];
        if !all.is_empty() {
            divide(&all, (0..all.len() as u32).collect(), places, &mut batches);
        }
        join(&all, &mut batches, places);
        let owner = |i: u32| owners[triangles[i as usize] as usize];
        batches.iter_mut().for_each(|b| b.sort_unstable_by_key(|&i| (owner(i), i)));
        batches.sort_unstable();
        for b in batches {
            let mut from = 0;
            for of in b.chunk_by(|&a, &b| owner(a) == owner(b)) {
                if owner(of[0]) != 0 {
                    loose.entry(owner(of[0])).or_default().push(Run { batch: room.batches.len() as u16, from, count: of.len() as u8 });
                }
                from += of.len() as u8;
            }
            let first = room.vertices.len();
            b.iter().for_each(|&i| room.vertices.extend_from_slice(&vertices[triangles[i as usize] as usize * 3..][..3]));
            let v = &room.vertices[first..];
            let bound = |f: fn(f32, f32) -> f32| std::array::from_fn(|i| v.iter().map(|v| v.position[i]).reduce(f).expect("not empty"));
            room.batches.push(Batch { texture, first: first as u32, count: v.len() as u32, min: bound(f32::min), max: bound(f32::max) });
            out.push(sum(&all, &b).seen);
        }
        if solid {
            room.opaque = room.batches.len() as u32;
        }
    }
    room.loose = loose.into_iter().map(|(id, runs)| Loose { id, runs }).collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{visible, Alpha, Collision, Indexed, Mesh, Point};

    /// A plate that can be taken lies close before a wall of small leaves and hides most of it from the only eye. The wall is all kept, seen from
    /// there as if the plate were gone, and after the cut the plate's runs name its triangles and nothing else.
    #[test]
    fn what_can_be_taken_hides_nothing_and_keeps_its_runs() {
        let mesh = |x: f32, side: f32, n: usize| {
            let step = side / n as f32;
            let leaf = |k: usize| { let (y, z) = ((k % n) as f32 * step - side / 2.0, (k / n) as f32 * step - side / 2.0); [[x, y, z], [x, y + step, z], [x, y, z + step]] };
            let points = (0..n * n).flat_map(leaf).map(|position| Point { position, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }).collect();
            Mesh { texture: 0, points, triangles: (0..(n * n) as u32).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect() }
        };
        let blank = Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha: Alpha::Opaque };
        // Three plates, one behind the other, so that no gap is left between leaves.
        let meshes = [mesh(200.0, 200.0, 8), mesh(50.0, 400.0, 1), mesh(51.0, 600.0, 1)];
        let mut room = Room::build_loose([0.0; 3], 0.0, vec![blank], &meshes, &[0, 7, 7], Collision::build(&[]).unwrap());
        let eyes = [([0.0; 3], 1)];
        let seen = visible::triangles(&room, &eyes);
        assert_eq!(seen.iter().filter(|s| **s != 0).count(), 66, "the wall behind the plates counts as seen");
        let mut hidden = room.clone();
        hidden.loose.clear();
        assert!(visible::triangles(&hidden, &eyes).iter().filter(|s| **s != 0).count() < 50, "else this says nothing");
        by_places(&mut room, &seen, &[[0.0, 0.0]]);
        assert_eq!((room.triangles(), room.loose.len()), (66, 1));
        let mut named = vec![false; 66];
        for r in &room.loose[0].runs {
            let first = room.batches[usize::from(r.batch)].first as usize / 3 + usize::from(r.from);
            assert!(!named[first..][..usize::from(r.count)].contains(&true), "in two runs");
            named[first..first + usize::from(r.count)].fill(true);
        }
        for (t, named) in room.vertices.chunks(3).zip(named) {
            assert_eq!(t[0].position[0] < 100.0, named);
        }
    }

    fn blank(alpha: Alpha) -> Indexed {
        Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha }
    }

    /// Any triangles that anybody sees: each that is seen is there once more, with its own picture, in a batch that says who sees it.
    #[test]
    fn nothing_that_is_seen_is_lost_and_nothing_is_twice() {
        let mut x = 5u64;
        let mut dice = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
        for round in 0..30 {
            let mut unit = || (dice() % 10_000) as f32 / 10_000.0;
            let places: Vec<[f32; 2]> = (0..100).map(|i| [(i % 10) as f32 * 256.0, (i / 10) as f32 * 256.0]).collect();
            let meshes: Vec<Mesh> = (0..3).map(|texture| {
                let at: Vec<[f32; 3]> = (0..1 + 60 * round).map(|_| [unit() * 2560.0, unit() * 2560.0, unit() * 300.0]).collect();
                let points = at.iter().flat_map(|p| (0..3).map(|k| Point { position: [p[0] + k as f32 * 20.0, p[1] + (k % 2) as f32 * 30.0, p[2]], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] })).collect();
                Mesh { texture, points, triangles: (0..at.len() as u32).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect() }
            }).collect();
            let mut room = Room::build([0.0; 3], 0.0, vec![blank(Alpha::Opaque), blank(Alpha::Blend), blank(Alpha::Cutout)], &meshes, Collision::build(&[]).unwrap());
            let key = |t: &[crate::Vertex]| t.iter().flat_map(|v| v.position.map(f32::to_bits)).collect::<Vec<u32>>();
            // Who sees a triangle is seen from: those within some distance, but nobody sees one in eight.
            let far = 200.0 + unit() * 900.0;
            let who = |t: &[crate::Vertex]| -> Places {
                let p = t[0].position;
                if p[2] < 40.0 { return 0; }
                places.iter().enumerate().filter(|(_, q)| (q[0] - p[0]).hypot(q[1] - p[1]) < far).fold(0, |s, (i, _)| s | 1 << i)
            };
            let all = |room: &Room| -> Vec<(u32, Vec<u32>)> {
                let mut a: Vec<_> = room.batches.iter().flat_map(|b| room.vertices[b.first as usize..(b.first + b.count) as usize].chunks(3).filter(|t| who(t) != 0).map(|t| (b.texture, key(t)))).collect();
                a.sort();
                a
            };
            let before = all(&room);
            let seen: Vec<Places> = room.vertices.chunks(3).map(who).collect();
            let sets = by_places(&mut room, &seen, &places);
            assert_eq!((all(&room), room.triangles(), sets.len()), (before.clone(), before.len(), room.batches.len()));
            let mut next = 0;
            for (i, (b, s)) in room.batches.iter().zip(sets).enumerate() {
                assert_eq!((b.first, b.count as usize <= BATCH_VERTICES && b.count % 3 == 0), (next, true));
                next += b.count;
                let v = &room.vertices[b.first as usize..next as usize];
                assert_eq!(v.chunks(3).fold(0, |s, t| s | who(t)), s, "who sees a batch is who sees any of it");
                assert!(v.iter().all(|v| (0..3).all(|i| b.min[i] <= v.position[i] && v.position[i] <= b.max[i])));
                assert_eq!(room.textures[b.texture as usize].alpha <= Alpha::Cutout, i < room.opaque as usize, "what one looks through comes last");
            }
        }
    }

    /// Everybody sees all of it from afar, so one batch would be cheapest; but VU1 has no place for more than so many.
    #[test]
    fn no_batch_is_too_large() {
        for n in [1, MOST - 1, MOST, MOST + 1, MOST + 4, 2 * MOST, 2 * MOST + 5, 10 * MOST] {
            let points = (0..n * 3).map(|k| Point { position: [(k % 7) as f32, (k / 3) as f32 / 10.0, (k % 2) as f32], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }).collect();
            let mesh = Mesh { texture: 0, points, triangles: (0..n as u32).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect() };
            let mut room = Room::build([0.0; 3], 0.0, vec![blank(Alpha::Opaque)], &[mesh], Collision::build(&[]).unwrap());
            by_places(&mut room, &vec![0b11; n], &[[-9000.0, 0.0], [9000.0, 0.0]]);
            assert_eq!(room.triangles(), n);
            assert!(room.batches.iter().all(|b| b.count as usize <= BATCH_VERTICES), "{n} triangles");
            assert!(room.batches.len() <= 2 * n.div_ceil(MOST) - 1, "{} batches for {n} triangles", room.batches.len());
        }
    }

    /// 40 pairs of leaves back to back: one of each pair is seen from the west only, the other from the east, and a third behind them by nobody.
    #[test]
    fn what_the_same_places_see_lies_together() {
        let leaf = |x: f32, y: f32| [[x, y, 0.0], [x, y + 10.0, 0.0], [x, y, 10.0]];
        let corners: Vec<[[f32; 3]; 3]> = (0..40).flat_map(|k| [leaf(0.0, k as f32 * 10.0), leaf(1.0, k as f32 * 10.0), leaf(0.5, k as f32 * 10.0)]).collect();
        let points = corners.iter().flatten().map(|p| Point { position: *p, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }).collect();
        let mesh = Mesh { texture: 0, points, triangles: (0..120).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect() };
        let mut room = Room::build([0.0; 3], 0.0, vec![blank(Alpha::Opaque)], &[mesh], Collision::build(&[]).unwrap());
        let who = |t: &[crate::Vertex]| match t[0].position[0] { 0.0 => 0b0011, 1.0 => 0b1100, _ => 0 };
        let seen: Vec<Places> = room.vertices.chunks(3).map(who).collect();
        let places = [[-900.0, 0.0], [-900.0, 400.0], [900.0, 0.0], [900.0, 400.0]];
        let sets = by_places(&mut room, &seen, &places);
        assert_eq!((room.triangles(), room.opaque as usize, sets.len()), (80, room.batches.len(), room.batches.len()));
        assert!(room.batches.len() <= 6, "{} batches", room.batches.len());
        for (b, s) in room.batches.iter().zip(sets) {
            assert!(b.count as usize <= BATCH_VERTICES);
            let v = &room.vertices[b.first as usize..(b.first + b.count) as usize];
            assert!(v.chunks(3).all(|t| who(t) == s), "a batch for both sides");
            assert!(v.iter().all(|v| (0..3).all(|i| b.min[i] <= v.position[i] && v.position[i] <= b.max[i])));
        }
    }
}
