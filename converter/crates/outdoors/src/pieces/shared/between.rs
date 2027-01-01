//! What two places on opposite sides of a third both have, the third has too. Each list is made by itself, from a few eyes of its own, so a door or a
//! pole could be in one list, not in the next and again in the one after it: who walks by sees it go and come back. The same is true of a finer level,
//! of the parts of a shape and of patches of the ground.

use super::give::{Given, Listed, Named};
use super::tight::EYES;
use super::*;

/// The four ways through a place, from one side to the other.
const THROUGH: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
/// As often this is done again, for what was put into one place can be missing in the next one.
const ROUNDS: usize = 3;
/// The heaviest look of a place becomes at most so much heavier by it.
const HEAVIER: f32 = 1.03;
/// What is only coarser for a while is seen less than what is gone.
const COARSER: f32 = 0.25;

/// The level and the parts of what one place draws, by thing and shape.
pub(super) type Has = BTreeMap<(u32, u8), (u8, u64)>;

/// What a place can draw: thing and shape, and whether it is its card.
#[derive(Clone, Copy)]
pub(super) struct Can {
    pub key: (u32, u8),
    pub card: bool,
}

/// What is missing in a place, or is coarser there than on both sides of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lacks {
    pub key: (u32, u8),
    pub level: u8,
    pub mask: u64,
    /// It is there, but coarser; or it is there as it should be, without some of its parts.
    pub was: Option<u8>,
}

/// A thing on one side as this place would draw it: its card for its card, and else the same shape.
fn beside(side: &Has, can: Can) -> Option<(u8, u64)> {
    let card = side.get(&(can.key.0, 0)).filter(|u| u.0 == CARDS);
    if can.card { side.range((can.key.0, 0)..=(can.key.0, u8::MAX)).next().map(|_| (CARDS, 1)) } else { side.get(&can.key).or(card).copied() }
}

/// What `here` lacks of what the two of one of these pairs both have. Of a card on both sides, for a place that would draw the shape, nothing is known.
pub(super) fn lacks(can: &[Can], here: &Has, pairs: &[(&Has, &Has)]) -> Vec<Lacks> {
    can.iter().filter_map(|&c| {
        let both = || pairs.iter().filter_map(|p| Some((beside(p.0, c)?, beside(p.1, c)?)));
        let there = here.get(&c.key);
        let coarser = |(a, b): ((u8, u64), (u8, u64))| match (a.0 == CARDS && !c.card, b.0 == CARDS && !c.card) {
            (true, true) => None,
            // (Between a card and a shape any level is right.)
            (true, _) | (_, true) if there.is_some() => None,
            (true, _) => Some(b),
            (_, true) => Some(a),
            _ if a.0 == b.0 => Some((a.0, a.1 | b.1)),
            _ => Some(if a.0 > b.0 { a } else { b }),
        };
        let want: Option<(u8, u64)> = both().filter_map(coarser).fold(None, |w: Option<(u8, u64)>, n| match w { Some(w) if w.0 < n.0 => Some(w), Some(w) if w.0 == n.0 => Some((w.0, w.1 | n.1)), _ => Some(n) });
        match (there, want) {
            (None, want) => want.map(|want| Lacks { key: c.key, level: want.0, mask: want.1, was: None }),
            (Some(h), Some(want)) if h.0 > want.0 => Some(Lacks { key: c.key, level: want.0, mask: want.1, was: Some(h.0) }),
            // The parts that both have at the level that is drawn here.
            (Some(h), _) => {
                let parts = both().filter(|(a, b)| a.0 == h.0 && b.0 == h.0).fold(0, |m, (a, b)| m | a.1 & b.1) & !h.1;
                (parts != 0).then_some(Lacks { key: c.key, level: h.0, mask: parts, was: Some(h.0) })
            }
        }
    }).collect()
}

/// The same for the ground: `all` that this place could draw. A whole cell on one side has each of its patches, and a cell of which a side has
/// a patch is there.
pub(super) fn bare(all: &[(Grid, u8, usize, f32)], here: &[(Grid, u8, u8)], pairs: &[(&[(Grid, u8, u8)], &[(Grid, u8, u8)])]) -> Vec<(Grid, u8, u8)> {
    let known: HashSet<(Grid, u8)> = here.iter().map(|g| (g.0, g.1)).collect();
    let sets: Vec<[HashSet<(Grid, u8)>; 2]> = pairs.iter().map(|p| [p.0, p.1].map(|s| s.iter().flat_map(|g| [(g.0, g.1), (g.0, 100 + u8::from(g.1 < 16))]).collect())).collect();
    let has = |s: &HashSet<(Grid, u8)>, g: &(Grid, u8, usize, f32)| s.contains(&(g.0, g.1)) || s.contains(&(g.0, if g.1 < 16 { 100 } else { 101 }));
    all.iter().filter(|g| !known.contains(&(g.0, g.1)) && sets.iter().any(|p| p.iter().all(|s| has(s, g)))).map(|g| (g.0, g.1, g.2 as u8)).collect()
}

/// What came of it.
#[derive(Debug, Default, Clone)]
pub struct Between {
    /// Ways through a place on which something goes and comes back, before and after: things or shapes, those that become coarser and finer again,
    /// parts, patches of the ground.
    pub back: [[usize; 4]; 2],
    /// Of these, before, the largest on the screen: dots, thing, file, what is wrong, and where.
    pub worst: Vec<(f32, u32, String, &'static str, (i32, i32))>,
    /// What was put in, and what did not fit.
    pub done: [usize; 4],
    pub left: usize,
    /// Triangles of the heaviest look, before and after: half of the places, 95 of 100, the most.
    pub heavy: [[u32; 3]; 2],
}

/// 0: it is not there; 1: it is coarser; 2: some parts are not there.
fn kind_of(w: &Lacks) -> usize {
    match w.was { None => 0, Some(l) if l > w.level => 1, _ => 2 }
}

/// How large the largest of these is on the screen, in dots.
fn large(spot: &Spot, boxes: &[([f32; 3], [f32; 3], u32)]) -> f32 {
    boxes.iter().map(|(low, high, _)| length(*low, *high) * FOCAL / spot.gap([low[0], low[1]], [high[0], high[1]]).max(300.0)).fold(0.0, f32::max)
}

fn of(l: &Listed) -> Has {
    l.uses.iter().map(|u| ((u.id, u.shape), (u.level, u.mask))).collect()
}

impl Given<'_> {
    /// The boxes of these parts of a use in the world, and their triangles, as they are in the file.
    fn boxes(&self, m: &May, level: u8, mask: u64) -> Vec<([f32; 3], [f32; 3], u32)> {
        let t = &self.s.things[m.thing as usize];
        if level == CARDS { return vec![(t.low, t.high, 4)] }
        let other = self.s.tight.read().unwrap();
        let l = other.get(&(m.model, m.shape, level)).unwrap_or(&self.s.models[m.model as usize].shapes[m.shape as usize].levels[level as usize]);
        l.groups.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|(_, g)| {
            let (low, high) = box_at(&t.at, g.2, g.3);
            (low, high, l.batches[g.0 as usize..(g.0 + g.1) as usize].iter().map(|b| b.count / 3).sum())
        }).collect()
    }

    /// The same of a patch of the ground.
    fn patch(&self, g: &(Grid, u8, u8)) -> Vec<([f32; 3], [f32; 3], u32)> {
        let t = self.s.corners_of(g.0, g.1, g.2.into());
        bounds(t.iter().flatten()).map(|(low, high)| (low, high, t.len() as u32)).into_iter().collect()
    }

    /// Gives each place what the places on both sides of it have. `most`: triangles of the heaviest look; where a place would come above that, what is
    /// largest on the screen comes first and the rest stays as it was. After `tighten`, for the parts are those of the file.
    pub fn between(&self, lists: &mut [Listed], most: u32) -> Between {
        let s = &self.s;
        let place: HashMap<(i32, i32), usize> = lists.iter().enumerate().map(|(i, l)| (l.square, i)).collect();
        let thirds = |lists: &[Listed]| {
            let mut v: Vec<u32> = lists.iter().map(|l| l.heavy[0]).collect();
            v.sort_unstable();
            if v.is_empty() { [0; 3] } else { [v[v.len() / 2], v[(v.len() * 95 / 100).min(v.len() - 1)], v[v.len() - 1]] }
        };
        let pairs = |at: (i32, i32)| THROUGH.iter().filter_map(|w| Some((*place.get(&(at.0 - w.0, at.1 - w.1))?, *place.get(&(at.0 + w.0, at.1 + w.1))?))).collect::<Vec<_>>();
        let mut said = Between { heavy: [thirds(lists); 2], ..Between::default() };
        // What was changed in a place: it is looked from there once more at the end.
        let mut changed: Vec<bool> = vec![false; lists.len()];
        let may_be: Vec<u32> = lists.iter().map(|l| ((l.heavy[0] as f32 * HEAVIER) as u32).min(most).max(l.heavy[0])).collect();
        for round in 0..=ROUNDS {
            let has: Vec<Has> = lists.par_iter().map(of).collect();
            let old: &[Listed] = lists;
            #[allow(clippy::type_complexity)]
            let new: Vec<(Vec<Lacks>, Vec<(Grid, u8, u8)>, Vec<May>, [usize; 4], Vec<(f32, u32, String, &'static str, (i32, i32))>)> = old.par_iter().enumerate().map(|(i, l)| {
                let ways = pairs(l.square);
                if ways.is_empty() { return Default::default() }
                let spot = spot_of(l.square);
                let may = s.may(&spot);
                let can: Vec<Can> = may.iter().map(|m| Can { key: (self.id_of(m.thing), m.shape), card: m.card }).collect();
                let all = s.patches(&spot, GROUND_PIXELS);
                let sides: Vec<(&Has, &Has)> = ways.iter().map(|w| (&has[w.0], &has[w.1])).collect();
                let grounds: Vec<(&[(Grid, u8, u8)], &[(Grid, u8, u8)])> = ways.iter().map(|w| (&old[w.0].ground[..], &old[w.1].ground[..])).collect();
                let (what, ground) = (lacks(&can, &has[i], &sides), bare(&all, &l.ground, &grounds));
                let mut count = [0, 0, 0, ground.len()];
                let mut worst = vec![];
                let by: HashMap<(u32, u8), &May> = can.iter().map(|c| c.key).zip(&may).collect();
                for w in &what {
                    let kind = kind_of(w);
                    count[kind] += 1;
                    if round == 0 { worst.push((large(&spot, &self.boxes(by[&w.key], w.level, w.mask)), w.key.0, s.path(by[&w.key].model).cloned().unwrap_or("merged".into()), ["gone", "coarser", "parts"][kind], l.square)) }
                }
                worst.sort_by(|a, b| b.0.total_cmp(&a.0));
                worst.truncate(20);
                (what, ground, may, count, worst)
            }).collect();
            let sums = new.iter().fold([0; 4], |s, n| std::array::from_fn(|i| s[i] + n.3[i]));
            if round == 0 {
                said.back = [sums; 2];
                said.worst = new.iter().flat_map(|n| n.4.iter().cloned()).collect();
                said.worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.4.cmp(&b.4)));
            }
            said.back[1] = sums;
            if round == ROUNDS || sums == [0; 4] { break }
            let put: Vec<([usize; 4], usize)> = lists.par_iter_mut().zip(&mut changed).zip(&may_be).zip(&new).map(|(((l, changed), most), (what, ground, may, ..))| self.put(l, changed, (what, ground, may), *most)).collect();
            said.left = 0;
            for (n, left) in put { said.done = std::array::from_fn(|i| said.done[i] + n[i]); said.left += left }
        }
        lists.par_iter_mut().zip(&changed).filter(|l| *l.1).for_each(|(l, _)| self.look_again(l));
        said.heavy[1] = thirds(lists);
        said
    }

    /// Puts what is missing into a list, the largest first, as long as it fits.
    fn put(&self, l: &mut Listed, changed: &mut bool, (what, ground, may): (&[Lacks], &[(Grid, u8, u8)], &[May]), most: u32) -> ([usize; 4], usize) {
        let (mut done, mut left) = ([0; 4], 0);
        let mut has = of(l);
        let by: HashMap<(u32, u8), &May> = may.iter().map(|m| ((self.id_of(m.thing), m.shape), m)).collect();
        if what.is_empty() && ground.is_empty() { return (done, left) }
        let spot = spot_of(l.square);
        // What each look of each eye draws now; what is put in counts only where one sees it.
        let (eyes, ways) = (self.s.eyes(&spot, 5), ways());
        let mut sums = vec![0u32; eyes.len() * LOOKS];
        let add = |sums: &mut [u32], boxes: &[([f32; 3], [f32; 3], u32)], more: bool| for (low, high, n) in boxes {
            for (k, e) in eyes.iter().enumerate() {
                let m = looks(e, low, high, &ways);
                (0..LOOKS).filter(|w| m >> w & 1 == 1).for_each(|w| { let s = &mut sums[k * LOOKS + w]; *s = if more { *s + n } else { s.saturating_sub(*n) } });
            }
        };
        l.uses.iter().for_each(|u| add(&mut sums, &self.boxes(by[&(u.id, u.shape)], u.level, u.mask), true));
        l.ground.iter().for_each(|g| add(&mut sums, &self.patch(g), true));
        let mut more: Vec<(f32, usize)> = what.iter().enumerate().map(|(i, w)| (large(&spot, &self.boxes(by[&w.key], w.level, w.mask)) * if kind_of(w) == 1 { COARSER } else { 1.0 }, i)).collect();
        more.extend(ground.iter().enumerate().map(|(i, g)| (large(&spot, &self.patch(g)), what.len() + i)));
        more.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, i) in more {
            let mut new = sums.clone();
            match what.get(i) {
                Some(w) => {
                    if kind_of(w) == 1 { add(&mut new, &self.boxes(by[&w.key], has[&w.key].0, has[&w.key].1), false) }
                    add(&mut new, &self.boxes(by[&w.key], w.level, w.mask), true);
                }
                None => add(&mut new, &self.patch(&ground[i - what.len()]), true),
            }
            // (Where nothing becomes heavier that is too heavy already it can always be put in.)
            if new.iter().zip(&sums).any(|(n, s)| n > s && *n > most) { left += 1; continue }
            sums = new;
            *changed = true;
            let Some(w) = what.get(i) else { l.ground.push(ground[i - what.len()]); done[3] += 1; continue };
            done[kind_of(w)] += 1;
            let e = has.entry(w.key).or_insert((w.level, 0));
            *e = (w.level, if e.0 == w.level { e.1 | w.mask } else { w.mask });
        }
        // In the order in which `Shared` has them.
        let mut may: Vec<May> = may.iter().filter(|m| has.contains_key(&(self.id_of(m.thing), m.shape))).map(|m| May { level: has[&(self.id_of(m.thing), m.shape)].0, seen: vec![], ..*m }).collect();
        self.s.follow(&mut may);
        l.uses = may.iter().map(|m| {
            let key = (self.id_of(m.thing), m.shape);
            // What lies on a wall that is finer now is laid on that.
            let mask = if has[&key].0 == m.level { has[&key].1 } else { self.all_parts(m) };
            Named { id: key.0, shape: key.1, level: m.level, mask }
        }).filter(|u| u.mask != 0).collect();
        let order: HashMap<(Grid, u8), usize> = self.s.patches(&spot_of(l.square), GROUND_PIXELS).iter().enumerate().map(|(i, g)| ((g.0, g.1), i)).collect();
        l.ground.sort_by_key(|g| order[&(g.0, g.1)]);
        (done, left)
    }

    /// All parts of a level.
    fn all_parts(&self, m: &May) -> u64 {
        let other = self.s.tight.read().unwrap();
        let l = other.get(&(m.model, m.shape, m.level)).unwrap_or(&self.s.models[m.model as usize].shapes[m.shape as usize].levels[m.level as usize]);
        if l.groups.is_empty() { 0 } else { u64::MAX >> (64 - l.groups.len()) }
    }

    /// The parts that one sees from a place with the levels that it has now, together with those that it names; and what it draws then.
    fn look_again(&self, l: &mut Listed) {
        let s = &self.s;
        let spot = spot_of(l.square);
        let (may, mut masks) = self.named(l);
        let there: HashSet<(Grid, u8, u8)> = l.ground.iter().copied().collect();
        let ground: Vec<_> = s.patches(&spot, GROUND_PIXELS).into_iter().filter(|g| there.contains(&(g.0, g.1, g.2 as u8))).collect();
        let stage = s.stage(&may, &ground, true);
        for e in s.eyes(&spot, EYES) {
            stage.of.iter().zip(stage.weigh(e)).filter(|o| o.1 > 0 && (o.0 .0 as usize) < may.len()).for_each(|(o, _)| masks[o.0 as usize] |= 1 << o.1);
        }
        l.uses.iter_mut().zip(&masks).for_each(|(u, m)| u.mask = *m);
        masks.extend(ground.iter().map(|_| 1));
        let parts = s.parts(&stage, &may, &masks);
        l.heavy = s.sums(&parts, &may, &s.eyes(&spot, 5), &ways()).into_iter().max().unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(of: &[(u32, u8, u8, u64)]) -> Has {
        of.iter().map(|u| ((u.0, u.1), (u.2, u.3))).collect()
    }

    /// A door that is in a list, not in the next, and in the one after that.
    #[test]
    fn what_both_sides_have_is_in_the_middle_too() {
        let can: Vec<Can> = [(1, 0, false), (2, 0, false), (2, 1, false), (3, 0, true), (4, 0, false)].map(|c| Can { key: (c.0, c.1), card: c.2 }).to_vec();
        let find = |here: &[(u32, u8, u8, u64)], a: &[(u32, u8, u8, u64)], b: &[(u32, u8, u8, u64)]| lacks(&can, &has(here), &[(&has(a), &has(b))]);
        // Gone: it comes with the coarser of the two levels, and the parts of that; of one level with the parts of both.
        assert_eq!(find(&[], &[(1, 0, 0, 0b01)], &[(1, 0, 1, 0b10)]), [Lacks { key: (1, 0), level: 1, mask: 0b10, was: None }]);
        assert_eq!(find(&[], &[(1, 0, 1, 0b01)], &[(1, 0, 1, 0b10)]), [Lacks { key: (1, 0), level: 1, mask: 0b11, was: None }]);
        assert_eq!(find(&[], &[(1, 0, 1, 1)], &[(4, 0, 1, 1)]), [], "one side alone says nothing");
        // Coarser than on both sides; finer or as one of them it stays.
        assert_eq!(find(&[(1, 0, 2, 1)], &[(1, 0, 0, 1)], &[(1, 0, 1, 7)]), [Lacks { key: (1, 0), level: 1, mask: 7, was: Some(2) }]);
        assert_eq!(find(&[(1, 0, 1, 1)], &[(1, 0, 0, 1)], &[(1, 0, 1, 7)]), []);
        assert_eq!(find(&[(1, 0, 0, 1)], &[(1, 0, 1, 1)], &[(1, 0, 1, 7)]), []);
        // Parts that both have.
        assert_eq!(find(&[(2, 1, 0, 0b001)], &[(2, 1, 0, 0b111)], &[(2, 1, 0, 0b110)]), [Lacks { key: (2, 1), level: 0, mask: 0b110, was: Some(0) }]);
        assert_eq!(find(&[(2, 1, 0, 0b111)], &[(2, 1, 0, 0b111)], &[(2, 1, 0, 0b110)]), []);
        // Cards: for a card any form is one; of a card and a shape the shape; of two cards nothing for a place that would draw the shape.
        assert_eq!(find(&[], &[(3, 0, CARDS, 1)], &[(3, 1, 0, 4)]), [Lacks { key: (3, 0), level: CARDS, mask: 1, was: None }]);
        assert_eq!(find(&[], &[(4, 0, CARDS, 1)], &[(4, 0, 2, 4)]), [Lacks { key: (4, 0), level: 2, mask: 4, was: None }]);
        assert_eq!(find(&[], &[(4, 0, CARDS, 1)], &[(4, 0, CARDS, 1)]), []);
        assert_eq!(find(&[(4, 0, 2, 1)], &[(4, 0, CARDS, 1)], &[(4, 0, 1, 4)]), [], "it only becomes finer");
        // Of several ways through the place the finest counts, with the parts of all that have it.
        let (a, b) = (has(&[(1, 0, 1, 1)]), has(&[(1, 0, 0, 2)]));
        assert_eq!(lacks(&can, &has(&[]), &[(&a, &a), (&b, &b), (&a, &b)]), [Lacks { key: (1, 0), level: 0, mask: 2, was: None }]);
    }

    #[test]
    fn a_patch_of_the_ground_that_both_sides_have_is_there() {
        let g = (0, 0);
        let all = [(g, 3, 2, 0.0), (g, 4, 1, 0.0), ((1, 0), 16, 16, 0.0), ((2, 0), 5, 1, 0.0)];
        let (a, b): (&[_], &[_]) = (&[(g, 3, 1), ((1, 0), 2, 4), ((2, 0), 16, 16)], &[(g, 3, 4), ((1, 0), 16, 32), ((2, 0), 5, 1)]);
        assert_eq!(bare(&all, &[], &[(a, b)]), [(g, 3, 2), ((1, 0), 16, 16), ((2, 0), 5, 1)], "with the step that this place has for it");
        assert_eq!(bare(&all, &[(g, 3, 2)], &[(a, b)]), [((1, 0), 16, 16), ((2, 0), 5, 1)]);
        assert_eq!(bare(&all, &[], &[(a, &[])]), []);
    }
}
