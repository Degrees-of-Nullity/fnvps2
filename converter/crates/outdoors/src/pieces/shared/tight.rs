//! The groups of a shape once more, when it is known what each place draws. A mask can only leave out whole groups, so a triangle that nobody sees
//! is drawn when one of its group is seen. Here those come together that are seen at the same places, in groups of one batch; and what no place
//! draws is not in the shape at all. The levels stay those of the lists, so nothing becomes coarser or finer: only less is drawn.
//!
//! Groups that fit so closely to the eyes also leave out what is seen from a point between them. So there are more eyes here than for the lists, of
//! which those are the first: as many that no more is missing between them than with the groups by place in the shape. The same eyes say which patches
//! of the ground are drawn: where one was missing, one saw what lies under the ground behind it, and once that is cut the sky.

use super::give::{Given, Listed};
use super::*;

/// Eyes in a place. The first five are those of its list.
pub const EYES: usize = 14;
/// Far tiles lose what is so far under the land.
const UNDER: f32 = 2.0;
/// Dots of the ground that are looked at lie no farther from each other, on a triangle that may be cut.
const APART: f32 = 64.0;

pub(super) type Key = (u32, u8, u8);

/// Which triangles of a level are seen from a place.
struct Seen {
    of: Key,
    bits: Vec<u64>,
}

/// A patch of the ground as some place draws it.
type Drawn = BTreeSet<(Grid, u8, u8)>;

fn bits(b: impl IntoIterator<Item = bool>) -> Vec<u64> {
    b.into_iter().collect::<Vec<_>>().chunks(64).map(|c| c.iter().enumerate().fold(0, |w, b| w | u64::from(*b.1) << b.0)).collect()
}

fn bit(b: &[u64], t: usize) -> bool {
    b[t / 64] >> (t % 64) & 1 == 1
}

/// The triangles `of` in the order in which they come into batches: those that are seen at the same places together, but none with one from another
/// eighth of the shape as long as there are others. `seen`: by triangle a bit for each place.
fn alike(of: &[usize], seen: &[Vec<u64>], eighth: &[u8]) -> Vec<usize> {
    const FULL: usize = room::file::BATCH_VERTICES / 3;
    let count = |t: usize| seen[t].iter().map(|w| w.count_ones()).sum::<u32>();
    let mut left: Vec<(usize, u32)> = of.iter().map(|&t| (t, count(t))).collect();
    let mut out = Vec::with_capacity(of.len());
    while let Some((i, _)) = left.iter().enumerate().max_by_key(|(i, t)| (t.1, std::cmp::Reverse(*i))) {
        let (first, _) = left.remove(i);
        let mut all = seen[first].clone();
        out.push(first);
        for _ in 1..FULL {
            let away = |(i, &(t, n)): &(usize, &(usize, u32))| {
                let (both, any) = seen[t].iter().zip(&all).fold((0u64, 0u64), |s, (a, b)| (s.0 + u64::from((a & b).count_ones()), s.1 + u64::from((a | b).count_ones())));
                // Of those that have nothing in common with it, what nobody sees first: it fills the batch for nothing.
                (eighth[t] != eighth[first], (any - both) * 1_000_000 / any.max(1), u64::from(n) - both, std::cmp::Reverse(n), *i)
            };
            let Some((i, _)) = left.iter().enumerate().min_by_key(away) else { break };
            let (t, _) = left.remove(i);
            all.iter_mut().zip(&seen[t]).for_each(|(a, s)| *a |= s);
            out.push(t);
        }
    }
    out
}

/// How high the ground is at a point as a patch draws it, with a corner at every so manieth point.
fn surface(heights: &[f32], g: Grid, step: usize, p: [f32; 2]) -> f32 {
    let at = [p[0] - g.0 as f32 * CELL, p[1] - g.1 as f32 * CELL].map(|v| v / (128.0 * step as f32));
    let low = at.map(|v| (v.floor() as usize).min((SIDE - 1) / step - 1));
    let [x, y] = [0, 1].map(|i| at[i] - low[i] as f32);
    let h = |i: usize, j: usize| heights[(low[1] + j) * step * SIDE + (low[0] + i) * step];
    // The two triangles of `Shared::corners_of`.
    if x >= y { h(0, 0) + x * (h(1, 0) - h(0, 0)) + y * (h(1, 1) - h(1, 0)) } else { h(0, 0) + y * (h(0, 1) - h(0, 0)) + x * (h(1, 1) - h(0, 1)) }
}

/// Whether nobody can miss a triangle of what never moves: its corners are more than `UNDER` below the land, and all of it is below the land and
/// below each patch as one of the places draws it, for what is coarse is lower than the land here and there.
fn buried(world: &World, drawn: &BTreeMap<Grid, BTreeSet<(u8, u8)>>, t: &[[f32; 3]; 3]) -> bool {
    if !t.iter().all(|p| world.ground(p[0], p[1]).is_some_and(|g| p[2] < g - UNDER)) {
        return false;
    }
    let long = (0..3).map(|i| length(t[i], t[(i + 1) % 3])).fold(0.0, f32::max);
    let n = (long / APART).ceil().max(1.0) as usize;
    (0..=n).flat_map(|a| (0..=n - a).map(move |b| (a, b))).all(|(a, b)| {
        let w = [a, b, n - a - b].map(|v| v as f32 / n as f32);
        let p: [f32; 3] = std::array::from_fn(|i| (0..3).map(|k| t[k][i] * w[k]).sum());
        let g = grid_of(p[0], p[1]);
        let Some(h) = world.cells.get(&g).and_then(|c| c.land.as_ref()?.heights.as_ref()) else { return false };
        let patch = [p[0] - g.0 as f32 * CELL, p[1] - g.1 as f32 * CELL].map(|v| ((v / CELL * 4.0) as u8).min(3));
        let patch = patch[1] * 4 + patch[0];
        p[2] < surface(h, g, 1, [p[0], p[1]]) && drawn.get(&g).into_iter().flatten().filter(|d| d.0 == 16 || d.0 == patch).all(|d| p[2] < surface(h, g, d.1.into(), [p[0], p[1]]))
    })
}

/// What is used, and of each shape of it the coarsest level in which there is something.
pub(super) fn wanted<'k>(models: &[Model], uses: impl Iterator<Item = &'k Key>) -> BTreeSet<Key> {
    uses.flat_map(|&k| [k, (k.0, k.1, models[k.0 as usize].shapes[k.1 as usize].coarsest() as u8)]).collect()
}

/// The triangles of a level with their picture.
fn split(l: &Level) -> Vec<(Kind, Vec<[Point; 3]>)> {
    let mut out: Vec<(Kind, Vec<[Point; 3]>)> = vec![];
    for b in &l.batches {
        let kind = Kind { texture: b.texture, own: b.own, whole: b.whole, lies: b.lies };
        let corners = l.corners[b.first as usize..(b.first + b.count) as usize].as_chunks::<3>().0;
        match out.last_mut().filter(|o| o.0 == kind) {
            Some(o) => o.1.extend(corners),
            None => out.push((kind, corners.to_vec())),
        }
    }
    out
}

/// What came of it.
#[derive(Default)]
pub struct Said {
    /// Triangles and batches that all places together draw: before, and after.
    pub drawn: [[u64; 2]; 2],
    /// Of far tiles.
    pub far: [[u64; 2]; 2],
    /// Triangles of far tiles, by level: under the land and cut; under the land but not under the ground as it is drawn; under both, but seen
    /// through a gap between two patches.
    pub cut: [[u64; 3]; 3],
    /// Shapes with groups that no place draws, and the bytes of these in memory.
    pub idle: (usize, u64),
    /// Patches of the ground of all places: before, and after.
    pub ground: [u64; 2],
    pub levels: usize,
}

impl Given<'_> {
    /// The shapes are again as `Shared::new` made them, and as lists that are not yet there need them.
    pub fn loosen(&self) {
        self.s.tight.write().unwrap().clear();
    }

    /// Puts the triangles of all shapes that these lists draw into other groups, and has the lists name those. From then on `level` and `units` give
    /// the shapes as they are here. The lists have to be those that were made with the groups of `Shared::new`.
    pub fn tighten(&self, lists: &mut [Listed]) -> Said {
        self.loosen();
        let s = &self.s;
        // From each place: what is seen of each use, in their order; how the ground is drawn where a tile stands; and its patches that are seen.
        let seen: Vec<(Vec<Option<Seen>>, Vec<(u32, Drawn)>, Vec<(Grid, u8, u8)>)> = lists.par_iter().map(|l| {
            let spot = spot_of(l.square);
            let (may, _) = self.named(l);
            let ground = s.patches(&spot, GROUND_PIXELS);
            let stage = s.stage(&may, &ground, false);
            let eyes: Vec<_> = s.eyes(&spot, EYES).into_iter().map(|e| (e, 1)).collect();
            let by = room::visible::triangles(&stage.room, &eyes);
            let mut out: Vec<Vec<bool>> = vec![vec![]; may.len()];
            let known: HashSet<(Grid, u8, u8)> = l.ground.iter().copied().collect();
            let mut patches = vec![];
            for (b, o) in stage.room.batches.iter().zip(&stage.of) {
                let by = &by[b.first as usize / 3..(b.first + b.count) as usize / 3];
                match out.get_mut(o.0 as usize) {
                    Some(out) => { let always = s.always(&may[o.0 as usize]); out.extend(by.iter().map(|p| always || *p != 0)) }
                    None => {
                        let g = ground[o.0 as usize - may.len()];
                        let g = (g.0, g.1, g.2 as u8);
                        if known.contains(&g) || by.iter().any(|p| *p != 0) { patches.push(g) }
                    }
                }
            }
            let tiles = may.iter().filter(|m| m.level != CARDS && s.models[m.model as usize].of.is_none()).map(|m| {
                let t = &s.things[m.thing as usize];
                let (low, high) = (grid_of(t.low[0], t.low[1]), grid_of(t.high[0], t.high[1]));
                (m.model, ground.iter().filter(|g| (low.0..=high.0).contains(&g.0 .0) && (low.1..=high.1).contains(&g.0 .1)).map(|g| (g.0, g.1, g.2 as u8)).collect())
            }).collect();
            let of = may.iter().zip(out).map(|(m, b)| (m.level != CARDS).then(|| Seen { of: (m.model, m.shape, m.level), bits: bits(b) })).collect();
            (of, tiles, patches)
        }).collect();
        let mut uses: BTreeMap<Key, Vec<&Seen>> = BTreeMap::new();
        seen.iter().flat_map(|p| &p.0).flatten().for_each(|u| uses.entry(u.of).or_default().push(u));
        let mut drawn: BTreeMap<u32, BTreeMap<Grid, BTreeSet<(u8, u8)>>> = BTreeMap::new();
        for (m, d) in seen.iter().flat_map(|p| &p.1) {
            let of = drawn.entry(*m).or_default();
            d.iter().for_each(|&(g, p, step)| { of.entry(g).or_default().insert((p, step)); });
        }
        // The coarsest level of what is used can be drawn for any other, so it goes through this too, and keeps what nobody sees.
        let all = wanted(&s.models, uses.keys());
        let none = vec![];
        // The level as it will be, and where in it each triangle went, by its old place.
        let made: Vec<(Key, Level, Vec<Option<u32>>, [u64; 3], u64)> = all.into_par_iter().map(|k| {
            let shape = &s.models[k.0 as usize].shapes[k.1 as usize];
            let old = &shape.levels[k.2 as usize];
            let (uses, tile) = (uses.get(&k).unwrap_or(&none), drawn.get(&k.0));
            let kinds = split(old);
            let all: Vec<[Point; 3]> = kinds.iter().flat_map(|k| &k.1).copied().collect();
            let (low, high) = bounds(all.iter().flatten().map(|p| &p.position)).expect("a level has triangles");
            let eighth: Vec<u8> = all.iter().map(|t| (0..3).fold(0, |e, i| e * 2 + u8::from(t.iter().map(|p| p.position[i]).sum::<f32>() / 3.0 > (low[i] + high[i]) / 2.0))).collect();
            let mut sign = vec![vec![0u64; uses.len().div_ceil(64)]; all.len()];
            for (n, u) in uses.iter().enumerate() {
                (0..all.len()).filter(|&t| bit(&u.bits, t)).for_each(|t| sign[t][n / 64] |= 1 << (n % 64));
            }
            let mut cut = [0; 3];
            let keep: Vec<bool> = all.iter().enumerate().map(|(n, t)| {
                let Some(drawn) = tile else { return true };
                let t = t.map(|p| p.position);
                let under = buried(s.world, drawn, &t);
                // Beside a patch with another step one looks under the ground here and there, and the sky would be brighter than what is there.
                let gone = under && !uses.iter().any(|u| bit(&u.bits, n));
                cut[0] += u64::from(gone);
                cut[2] += u64::from(under && !gone);
                cut[1] += u64::from(!under && t.iter().all(|p| s.world.ground(p[0], p[1]).is_some_and(|g| p[2] < g - UNDER)));
                !gone
            }).collect();
            let stays = k.2 as usize == shape.coarsest() && k.2 > 0;
            let (mut from, mut order, mut new) = (0, vec![], vec![]);
            for (kind, t) in &kinds {
                let of: Vec<usize> = (from..from + t.len()).filter(|&t| keep[t]).collect();
                from += t.len();
                let of = alike(&of, &sign, &eighth);
                // Batches of which nobody sees anything.
                let of: Vec<usize> = of.chunks(room::file::BATCH_VERTICES / 3).filter(|b| stays || b.iter().any(|&t| sign[t].iter().any(|w| *w != 0))).flatten().copied().collect();
                if of.is_empty() { continue }
                new.push((*kind, of.iter().map(|&t| all[t]).collect::<Vec<_>>()));
                order.extend(of);
            }
            let mut to = vec![None; all.len()];
            order.iter().enumerate().for_each(|(n, &t)| to[t] = Some(n as u32));
            // Everything under the ground: one triangle stays, for a shape cannot be empty.
            let level = grouped(old.error, new, 1).unwrap_or_else(|| {
                to[0] = Some(0);
                grouped(old.error, vec![(kinds[0].0, vec![all[0]])], 1).expect("one triangle")
            });
            let idle = u64::from(old.ram.saturating_sub(level.ram));
            (k, level, to, cut, idle)
        }).collect();
        let mut said = Said { levels: made.len(), ..Said::default() };
        let mut to = HashMap::new();
        {
            let mut tight = s.tight.write().unwrap();
            for (k, level, moved, cut, idle) in made {
                if s.models[k.0 as usize].of.is_none() {
                    let c = &mut said.cut[(k.2 as usize).min(2)];
                    *c = std::array::from_fn(|i| c[i] + cut[i]);
                } else if idle > 0 {
                    said.idle = (said.idle.0 + 1, said.idle.1 + idle);
                }
                to.insert(k, moved);
                tight.insert(k, level);
            }
        }
        said.ground = [lists.iter().map(|l| l.ground.len() as u64).sum(), seen.iter().map(|s| s.2.len() as u64).sum()];
        let sums: Vec<[[u64; 2]; 4]> = lists.par_iter_mut().zip(&seen).map(|(l, (seen, _, patches))| {
            l.ground.clone_from(patches);
            let tight = s.tight.read().unwrap();
            let mut n = [[0; 2]; 4];
            for (u, seen) in l.uses.iter_mut().zip(seen) {
                let Some(seen) = seen else { continue };
                let (old, new) = (&s.models[seen.of.0 as usize].shapes[seen.of.1 as usize].levels[seen.of.2 as usize], &tight[&seen.of]);
                let far = 2 * usize::from(s.models[seen.of.0 as usize].of.is_none());
                let mut count = |to: usize, l: &Level, mask: u64| l.groups.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).flat_map(|g| &l.batches[g.1 .0 as usize..(g.1 .0 + g.1 .1) as usize]).for_each(|b| { n[to + far][0] += u64::from(b.count / 3); n[to + far][1] += 1 });
                count(0, old, u.mask);
                // By its place in the new level: the batch, and the group of that.
                let batches: Vec<u32> = new.batches.iter().enumerate().flat_map(|(i, b)| std::iter::repeat_n(i as u32, b.count as usize / 3)).collect();
                let group: Vec<u32> = new.groups.iter().enumerate().flat_map(|(i, g)| std::iter::repeat_n(i as u32, g.1 as usize)).collect();
                u.mask = to[&seen.of].iter().enumerate().filter(|t| bit(&seen.bits, t.0)).filter_map(|t| *t.1).fold(0, |m, t| m | 1 << group[batches[t as usize] as usize]);
                count(1, new, u.mask);
            }
            // What was only seen where it lies under the ground is not drawn at all.
            l.uses.retain(|u| u.mask != 0);
            n
        }).collect();
        for n in sums {
            for (to, from) in said.drawn.iter_mut().chain(&mut said.far).flatten().zip(n.iter().flatten()) { *to += from }
        }
        let heavy: Vec<[u32; 5]> = lists.par_iter().map(|l| {
            let spot = spot_of(l.square);
            let (may, masks) = self.named(l);
            let there: HashSet<(Grid, u8, u8)> = l.ground.iter().copied().collect();
            let ground: Vec<_> = s.patches(&spot, GROUND_PIXELS).into_iter().filter(|g| there.contains(&(g.0, g.1, g.2 as u8))).collect();
            let stage = s.stage(&may, &ground, true);
            let masks: Vec<u64> = masks.into_iter().chain(ground.iter().map(|_| 1)).collect();
            let parts = s.parts(&stage, &may, &masks);
            s.sums(&parts, &may, &s.eyes(&spot, 5), &ways()).into_iter().max().unwrap_or_default()
        }).collect();
        lists.iter_mut().zip(heavy).for_each(|(l, h)| l.heavy = h);
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Cell;

    #[test]
    fn what_is_seen_together_comes_together() {
        // Every third triangle is seen from the first places, every third from the last ones, the others from nowhere.
        let seen: Vec<Vec<u64>> = (0..150).map(|t| vec![[0xffff, 0, 0xffff_0000][t % 3]]).collect();
        let order = alike(&(0..150).collect::<Vec<_>>(), &seen, &[0; 150]);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..150).collect::<Vec<_>>(), "each is there once");
        let drawn = |place: u32| order.chunks(24).filter(|b| b.iter().any(|&t| seen[t][0] >> place & 1 == 1)).map(<[usize]>::len).sum::<usize>();
        assert!(drawn(0) <= 72 && drawn(20) <= 72, "{} {}", drawn(0), drawn(20));
        assert_eq!(order.chunks(24).filter(|b| b.iter().all(|&t| seen[t][0] == 0)).count(), 1, "and what nobody sees is by itself as far as it fills a batch");
        assert_eq!(order, alike(&(0..150).collect::<Vec<_>>(), &seen, &[0; 150]));
        // The eighths stay apart.
        let eighth: Vec<u8> = (0..150).map(|t| u8::from(t >= 96)).collect();
        let order = alike(&(0..150).collect::<Vec<_>>(), &vec![vec![1]; 150], &eighth);
        assert!(order.chunks(24).take(4).all(|b| b.iter().all(|&t| t < 96)), "{order:?}");
    }

    /// A land with a ridge between two points of a coarse patch: what lies in the ridge is under the land, but in the open where the patch is drawn
    /// without it.
    #[test]
    fn what_the_coarse_ground_would_show_is_not_cut() {
        let heights: Vec<f32> = (0..SIDE * SIDE).map(|n| if (n % SIDE) == 9 { 400.0 } else { 0.0 }).collect();
        let land = gamedata::Land { heights: Some(heights), ..Default::default() };
        let world = World { name: String::new(), cells: BTreeMap::from([((0, 0), Cell { land: Some(land), ..Default::default() })]), models: vec![], lit: vec![], trees: HashMap::new(), grounds: HashMap::new() };
        let x = 9.0 * 128.0;
        let up = |z: f32| [[x, 500.0, z], [x + 10.0, 700.0, z], [x - 10.0, 700.0, z + 20.0]];
        let drawn = |step: u8| BTreeMap::from([((0, 0), BTreeSet::from([(16u8, step)]))]);
        assert!(buried(&world, &BTreeMap::new(), &up(100.0)), "it lies in the ridge");
        assert!(buried(&world, &drawn(1), &up(100.0)));
        assert!(!buried(&world, &drawn(8), &up(100.0)), "and that is not drawn from far away");
        assert!(buried(&world, &drawn(8), &up(-100.0)));
        assert!(!buried(&world, &BTreeMap::new(), &up(390.0)), "one corner is in the open");
        // All three corners in ridges, and what is between them in the open.
        let heights: Vec<f32> = (0..SIDE * SIDE).map(|n| if n % SIDE == 9 || n % SIDE == 17 { 400.0 } else { 0.0 }).collect();
        let land = gamedata::Land { heights: Some(heights), ..Default::default() };
        let world = World { name: String::new(), cells: BTreeMap::from([((0, 0), Cell { land: Some(land), ..Default::default() })]), models: vec![], lit: vec![], trees: HashMap::new(), grounds: HashMap::new() };
        assert!(!buried(&world, &BTreeMap::new(), &[[x, 500.0, 100.0], [x + 8.0 * 128.0, 500.0, 100.0], [x, 700.0, 100.0]]));
    }

    #[test]
    fn a_patch_is_as_high_as_its_triangles() {
        let heights: Vec<f32> = (0..SIDE * SIDE).map(|n| ((n * 7919) % 501) as f32).collect();
        for step in [1, 2, 4, 8, 16, 32] {
            for (x, y) in [(100.0, 200.0), (4095.0, 4095.0), (0.0, 0.0), (2048.0, 1000.5), (3000.0, 3500.0)] {
                let wide = 128.0 * step as f32;
                let (i, j) = (((x / wide) as usize).min(32 / step - 1), ((y / wide) as usize).min(32 / step - 1));
                let at = |i: usize, j: usize| [i as f32 * wide, j as f32 * wide, heights[j * step * SIDE + i * step]];
                let on = |t: [[f32; 3]; 3]| {
                    let area = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                    let p = [x, y, 0.0];
                    let w = [area(t[1], t[2], p), area(t[2], t[0], p), area(t[0], t[1], p)].map(|w| w / area(t[0], t[1], t[2]));
                    w.iter().all(|w| *w > -1e-4).then(|| (0..3).map(|k| w[k] * t[k][2]).sum::<f32>())
                };
                let there = on([at(i, j), at(i + 1, j), at(i + 1, j + 1)]).or(on([at(i, j), at(i + 1, j + 1), at(i, j + 1)])).unwrap();
                assert!((surface(&heights, (0, 0), step, [x, y]) - there).abs() < 0.1, "{step} {x} {y}");
            }
        }
    }
}
