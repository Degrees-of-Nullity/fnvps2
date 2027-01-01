//! What of the recordings goes into a bank, and in which quality.

use crate::take::{Take, RATES};
use std::collections::{BTreeMap, BTreeSet};

/// A sound that should be in a bank.
pub struct Wish<'a> {
    pub sound: usize,
    /// Its recordings by path.
    pub takes: Vec<(&'a str, &'a Take)>,
    /// Below 1: only where there is space left once every other has its first recording.
    pub weight: f32,
    pub longest: f32,
    /// Enough recordings of it.
    pub most: usize,
    /// None: heard everywhere.
    pub rooms: Option<BTreeSet<usize>>,
}

/// What a bank holds: for each sound the places of its recordings in `packed`.
#[derive(Debug, Default)]
pub struct Choice {
    pub of: BTreeMap<usize, Vec<usize>>,
    /// Samples a second, and blocks.
    pub packed: Vec<(u32, Vec<u8>)>,
    missing: usize,
    /// How many of its sounds are loops.
    pub told_loops: usize,
}

impl Choice {
    /// A recording that is there whatever else is wished for.
    pub fn add(&mut self, sound: usize, rate: u32, packed: Vec<u8>) {
        self.packed.push((rate, packed));
        self.of.insert(sound, vec![self.packed.len() - 1]);
    }
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.packed.iter().map(|p| p.1.len()).sum()
    }
    pub fn sounds(&self) -> impl Iterator<Item = usize> + '_ {
        self.of.keys().copied()
    }
    #[must_use]
    pub fn told(&self) -> String {
        let seconds: f32 = self.packed.iter().map(|p| p.1.len() as f32 * 1.75 / p.0 as f32).sum();
        let rates: Vec<String> = RATES.iter().map(|r| format!("{} at {r}", self.packed.iter().filter(|p| p.0 == *r).count())).collect();
        let rates = rates.join(", ");
        let again = self.of.values().map(Vec::len).sum::<usize>();
        format!("{} sounds with {again} recordings, {seconds:.1} s in {} KiB, of them {} loops, {} left out; {rates}", self.of.len(), self.bytes().div_ceil(1024), self.told_loops, self.missing)
    }
}

/// Decibels below the whole that a lower rate may lose, and the highest rate, worst first.
const GRADES: [(f32, u32); 5] = [(-14.0, 8000), (-20.0, 11025), (-24.0, 16000), (-30.0, 22050), (-36.0, 22050)];
/// Of the space, what the first recording of every sound may take; the rest makes them differ from time to time.
const FIRST: f32 = 0.75;

/// Every sound once, as good as there is space for, what matters most first; then a second recording, and so on.
#[must_use]
pub fn choose(wishes: &[&Wish], space: usize) -> Choice {
    let ordered: Vec<Vec<(&str, &Take)>> = wishes.iter().map(|w| in_order(&w.takes)).collect();
    let mut order: Vec<usize> = (0..wishes.len()).filter(|i| !ordered[*i].is_empty()).collect();
    order.sort_by(|a, b| wishes[*b].weight.total_cmp(&wishes[*a].weight));

    // All begin with the worst grade. What matters more is two steps ahead of what matters least.
    let mut grades = vec![0; wishes.len()];
    let size = |i: usize, grade: usize| ordered[i][0].1.size(ordered[i][0].1.rate(GRADES[grade]), wishes[i].longest);
    let mut seen = BTreeSet::new();
    let first: Vec<usize> = order.iter().copied().filter(|i| seen.insert(ordered[*i][0].0)).collect();
    let mut taken = 0;
    // Those that matter little get better only from what is left when all others have become as good as they can.
    for little in [false, true] {
        let group: Vec<usize> = first.iter().copied().filter(|i| (wishes[*i].weight < 1.0) == little).collect();
        taken += group.iter().map(|&i| size(i, 0)).sum::<usize>();
        let behind = |i: usize| match wishes[i].weight { w if w >= 4.0 => 0, w if w >= 2.0 => 1, _ => 2 };
        for round in 1..GRADES.len() + 2 {
            for &i in group.iter().filter(|i| (1..GRADES.len() + behind(**i)).contains(&round) && round > behind(**i)) {
                let next = round - behind(i);
                let more = size(i, next) - size(i, next - 1).min(size(i, next));
                if grades[i] + 1 == next && (taken + more) as f32 <= space as f32 * FIRST {
                    (grades[i], taken) = (next, taken + more);
                }
            }
        }
    }

    // One recording that several sounds have is there once, as long as the first of them needs it.
    let mut out = Choice::default();
    let mut known: BTreeMap<&str, usize> = BTreeMap::new();
    let mut left = space;
    for turn in 0..wishes.iter().map(|w| w.most).max().unwrap_or(0) {
        for &i in order.iter().filter(|i| turn < wishes[**i].most) {
            let Some((path, take)) = ordered[i].get(turn) else { continue };
            let at = known.get(path).copied().or_else(|| {
                let (rate, longest) = (take.rate(GRADES[grades[i]]), wishes[i].longest);
                let packed = (take.size(rate, longest) <= left).then(|| take.packed(rate, longest)).filter(|p| p.len() <= left)?;
                left -= packed.len();
                out.packed.push((rate, packed));
                known.insert(path, out.packed.len() - 1);
                Some(out.packed.len() - 1)
            });
            out.of.entry(wishes[i].sound).or_default().extend(at);
        }
    }
    out.of.retain(|_, r| !r.is_empty());
    out.missing = wishes.len() - out.of.len();
    out
}

/// The shortest first, but none that is much shorter than the others: that is another sound.
fn in_order<'a>(takes: &[(&'a str, &'a Take)]) -> Vec<(&'a str, &'a Take)> {
    let mut t = takes.to_vec();
    t.sort_by(|a, b| a.1.sound.seconds().total_cmp(&b.1.sound.seconds()).then(a.0.cmp(b.0)));
    let usual = t.get(t.len() / 2).map_or(0.0, |m| m.1.sound.seconds() * 0.6);
    let short = t.iter().take_while(|t| t.1.sound.seconds() < usual).count();
    t.rotate_left(short);
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use speech::sound::Sound;

    fn take(seconds: f32) -> Take {
        let samples = (0..(seconds * 22050.0) as usize).map(|i| 0.5 * (i as f32 * 0.1).sin()).collect();
        Take::of(&Sound { rate: 22050, samples }).unwrap()
    }
    fn wish<'a>(sound: usize, takes: &[(&'a str, &'a Take)], weight: f32) -> Wish<'a> {
        Wish { sound, takes: takes.to_vec(), weight, longest: 2.0, most: 3, rooms: None }
    }

    #[test]
    fn what_matters_little_takes_nothing_from_the_others() {
        let (a, b) = (take(0.5), take(0.6));
        let main = [wish(1, &[("a", &a)], 1.0)];
        let both = [wish(1, &[("a", &a)], 1.0), wish(2, &[("b", &b)], 0.5)];
        for space in [a.size(8000, 2.0), a.size(8000, 2.0) + b.size(8000, 2.0), 1 << 20] {
            let (alone, with) = (choose(&main.iter().collect::<Vec<_>>(), space), choose(&both.iter().collect::<Vec<_>>(), space));
            assert_eq!(alone.packed[0], with.packed[0], "{space}");
            assert_eq!(with.of.contains_key(&2), space > a.size(8000, 2.0));
        }
    }

    #[test]
    fn every_sound_comes_before_a_second_recording() {
        let (a, b, c) = (take(0.5), take(0.6), take(0.7));
        let all = [wish(4, &[("a", &a), ("b", &b), ("c", &c)], 9.0), wish(7, &[("b", &b)], 1.0)];
        let every: Vec<&Wish> = all.iter().collect();
        let one = a.size(8000, 2.0) + b.size(8000, 2.0);
        let small = choose(&every, one + 100);
        assert_eq!((small.of[&4].len(), small.of[&7].len(), small.missing), (2, 1, 0), "b is there anyway");
        assert_eq!(small.of[&4][1], small.of[&7][0]);
        assert!(small.bytes() <= one + 100);
        let large = choose(&every, 1 << 20);
        assert_eq!((large.of[&4].len(), large.packed.len()), (3, 3));
        // With space for one only, what matters more is there.
        let least = choose(&every, a.size(8000, 2.0));
        assert_eq!((least.of.keys().copied().collect::<Vec<_>>(), least.missing), (vec![4], 1));
        assert_eq!(choose(&[], 1000).bytes(), 0);
    }
}
