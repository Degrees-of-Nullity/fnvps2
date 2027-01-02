//! What left, right and up bring (24.16, 24.17): the engine against the rules of proofs/tla/Quick.tla, and how the bag shows and sets it.

use super::content::{with_things_for_limbs, with_weapons, Full};
use super::*;
use playcheck::menus::Quick;
use std::collections::BTreeSet;
use story::Form;

const N: usize = 5;

/// The model, step by step as it stands in Quick.tla; places from 0, a weapon 0 is none.
#[derive(Clone, Debug)]
struct Model {
    slot: [Form; N],
    has: BTreeSet<Form>,
    broken: BTreeSet<Form>,
    hand: Form,
    last: usize,
}
impl Model {
    fn at(&self, w: Form) -> Option<usize> {
        self.slot.iter().position(|&s| w != 0 && s == w)
    }
    fn usable(&self, i: usize) -> bool {
        self.slot[i] != 0 && self.has.contains(&self.slot[i]) && !self.broken.contains(&self.slot[i])
    }
    fn go(&self, from: usize, way: i32) -> Option<usize> {
        (1..=N as i32).map(|n| (from as i32 + n * way).rem_euclid(N as i32) as usize).find(|&i| self.usable(i))
    }
    fn goes(&self, way: i32) -> Option<usize> {
        match self.at(self.hand) {
            Some(i) => self.go(i, way),
            None if self.usable(self.last) => Some(self.last),
            None => self.go(self.last, way),
        }
    }
    /// Q1 to Q4 of the model.
    fn holds(&self) {
        let held: Vec<_> = self.slot.iter().filter(|&&s| s != 0).collect();
        assert_eq!(held.iter().collect::<BTreeSet<_>>().len(), held.len(), "Q1: a weapon has two places: {self:?}");
        for i in (0..N).filter(|&i| self.usable(i)) {
            assert_eq!(self.go(self.go(i, 1).unwrap(), -1), Some(i), "Q2: {self:?}");
            let mut seen = BTreeSet::new();
            let mut j = i;
            for _ in 0..N {
                j = self.go(j, 1).unwrap();
                seen.insert(j);
            }
            assert_eq!(seen, (0..N).filter(|&k| self.usable(k)).collect(), "Q3: {self:?}");
        }
        assert_eq!(self.goes(1).is_none(), !(0..N).any(|i| self.usable(i)), "Q4: {self:?}");
    }
}

fn weapons(f: &Full) -> Vec<Form> {
    [1, 2].into_iter().chain(11..17).map(|i| f.items[i]).collect()
}
fn empty(g: &mut Game, f: &Full) {
    let have: Vec<_> = g.all(story::Kind::Item).into_iter().map(|i| (i, g.count(f.me, i))).filter(|h| h.1 > 0).collect();
    have.into_iter().for_each(|(i, n)| _ = g.give(f.me, i, -n));
}

/// 24.16: eight weapons by chance found, lost, broken, mended, taken from the bag, given a place, taken from it; both ways are asked after every step.
#[test]
fn the_places_go_as_in_the_model() {
    let f = with_weapons();
    let file = Aligned::new(&f.bytes);
    let all = weapons(&f);
    let mut did = BTreeMap::new();
    for seed in 1..40 {
        let mut g = start(&file, &f);
        empty(&mut g, &f);
        let mut r = Random(seed * 77_777);
        let mut m = Model { slot: [0; N], has: BTreeSet::new(), broken: BTreeSet::new(), hand: 0, last: 0 };
        for step in 0..400 {
            let w = r.one(&all);
            let what = r.below(9);
            let done = match what {
                0 | 1 if !m.has.contains(&w) => {
                    g.give(f.me, w, 1);
                    m.has.insert(w)
                }
                2 if m.has.contains(&w) => {
                    g.give(f.me, w, -1);
                    m.broken.remove(&w);
                    if m.hand == w { m.hand = 0 }
                    m.has.remove(&w)
                }
                3 if m.has.contains(&w) && !m.broken.contains(&w) => {
                    g.wear_out(f.me, w, 100.0);
                    m.broken.insert(w)
                }
                4 if m.broken.contains(&w) => {
                    g.give(f.me, w, 1);
                    assert!(g.mend(w));
                    m.broken.remove(&w)
                }
                5 | 6 => {
                    let way = if what == 5 { 1 } else { -1 };
                    let to = m.goes(way);
                    assert_eq!(g.quick_goes(m.hand, way), to, "seed {seed}, step {step}: {m:?}");
                    if let Some(i) = to {
                        (m.hand, m.last) = (m.slot[i], i);
                        g.quick().last = i as u8;
                    }
                    to.is_some()
                }
                7 if m.has.contains(&w) => {
                    // The button of the bag: out if it is in, else into the first that is empty, else into the first that waits for something gone.
                    let free = m.slot.iter().position(|&s| s == 0).or_else(|| m.slot.iter().position(|s| !m.has.contains(s)));
                    let can = match (m.at(w), free) {
                        (Some(i), _) => { m.slot[i] = 0; true }
                        (None, Some(i)) => { m.slot[i] = w; true }
                        (None, None) => false,
                    };
                    assert_eq!(g.quick_choose(w), can, "{m:?}");
                    can
                }
                8 if m.has.contains(&w) && !m.broken.contains(&w) => {
                    m.hand = w;
                    if let Some(i) = m.at(w) { m.last = i }
                    g.quick_book(w);
                    true
                }
                _ => false,
            };
            *did.entry(what).or_insert(0) += i32::from(done);
            m.holds();
            assert_eq!(*g.quick(), Quick { weapon: m.slot, aid: 0, last: m.last as u8, told: 0 }, "seed {seed}, step {step}, {what}: {m:?}");
            for way in [1, -1] { assert_eq!(g.quick_goes(m.hand, way), m.goes(way), "seed {seed}, step {step}, {what}: {m:?}"); }
        }
    }
    println!("{did:?}");
    assert!(did.len() == 9 && did.values().all(|&n| n > 100), "every step was done often: {did:?}");
}

/// 24.18: what comes from a save cannot be anything that the bag could not have made.
#[test]
fn what_cannot_be_is_not_taken_from_a_save() {
    let f = with_weapons();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let (w, bread) = (weapons(&f), f.items[5]);
    let good = Quick { weapon: [w[3], 0, w[1], 0, w[7]], aid: bread, last: 4, told: 3 };
    *g.quick() = good;
    g.quick_right();
    assert_eq!(*g.quick(), good);
    for (bad, right) in [
        (Quick { weapon: [w[3], w[3], w[1], bread, 0xffff], ..good }, Quick { weapon: [w[3], 0, w[1], 0, 0], ..good }),
        (Quick { aid: w[0], ..good }, Quick { aid: 0, ..good }),
        (Quick { aid: 0xffff, last: 5, ..good }, Quick { aid: 0, last: 0, ..good }),
    ] {
        *g.quick() = bad;
        g.quick_right();
        assert_eq!(*g.quick(), right, "{bad:?}");
    }
}

/// 24.19: what was refused in the bag is said until the next press, and never beside another thing or after a place was freed.
#[test]
fn a_refusal_in_the_bag_ends_with_the_next_press() {
    let f = with_weapons();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    for next in [DOWN, R2] {
        let mut g = start(&file, &f);
        empty(&mut g, &f);
        weapons(&f).iter().take(6).for_each(|&i| _ = g.give(f.me, i, 1));
        g.press(SELECT);
        g.press(R1);
        for _ in 0..N { g.press(R2); g.press(DOWN); }
        g.press(R2);
        let said = |g: &Game| read(&g.draw(&letters, &Hud::default()), &bytes).iter().any(|w| w.replace(' ', "") == "Allfiveplacesaretaken.");
        assert!(said(&g), "six weapons and five places");
        if next == R2 { // one of the five is freed
            g.press(DOWN);
            let places = g.quick().weapon;
            while !places.contains(&g.selected()) { g.press(DOWN); }
        }
        g.press(next);
        assert!(!said(&g), "the place is free, or another thing is chosen");
    }
}

/// 24.16, 24.17: R2 in the bag gives and takes, the row says which key brings the thing, and a sixth weapon is refused in words.
#[test]
fn the_bag_gives_and_shows_the_places() {
    let f = with_weapons();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    empty(&mut g, &f);
    let (w, bread, honey) = (weapons(&f), f.items[5], f.items[7]);
    w.iter().take(6).chain([&bread, &honey]).for_each(|&i| _ = g.give(f.me, i, 1));
    g.quick().told = 3; // what is said the first time has its own test
    let said = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "bag");
        read(&q, &bytes)
    };
    let has = |words: &[String], w: &str| words.iter().any(|s| s == w);
    g.press(SELECT);
    g.press(R1);
    let mut seen = BTreeSet::new();
    let mut order = vec![];
    for _ in 0..8 {
        let at = g.selected();
        assert!(seen.insert(at), "{at} comes twice");
        order.push(at);
        g.press(DOWN);
    }
    while g.selected() != order[0] { g.press(DOWN); }
    let aids = [bread, honey];
    let mut given = vec![];
    for &at in &order {
        while g.selected() != at { g.press(DOWN); }
        let words = said(&g);
        assert!(words.iter().any(|w| w.ends_with("quick key")) && !words.iter().any(|w| w.ends_with("clear key")), "{words:?}");
        let before = *g.quick();
        g.press(R2);
        let words = said(&g);
        if aids.contains(&at) {
            assert_eq!(*g.quick(), Quick { aid: at, ..before }, "one thing only is on up");
            assert!(has(&words, "Up") && words.iter().any(|w| w.ends_with("clear key")), "{words:?}");
        } else if given.len() < N {
            assert_eq!(g.quick().weapon[given.len()], at);
            given.push(at);
            assert!(has(&words, &given.len().to_string()) && words.iter().any(|w| w.ends_with("clear key")), "{words:?}");
        } else {
            assert_eq!(*g.quick(), before, "nobody loses a place without the player");
            assert!(words.iter().any(|w| w.replace(' ', "") == "Allfiveplacesaretaken."), "{words:?}");
        }
    }
    assert_eq!(given.len(), N);
    // And away again; the others keep theirs.
    let third = given[2];
    while g.selected() != third { g.press(DOWN); }
    let before = *g.quick();
    g.press(R2);
    let mut left = before.weapon;
    left[2] = 0;
    assert_eq!(*g.quick(), Quick { weapon: left, ..before });
    // Taken into the hand from the bag, a press goes on from there.
    let last = given[4];
    while g.selected() != last { g.press(DOWN); }
    g.press(CROSS);
    assert_eq!(g.quick().last, 4);
}

/// 24.20: the first time that the bag is open it says what R2 is for: of weapons under a weapon, of up under a thing to take; later the line is free again.
#[test]
fn the_bag_says_once_what_the_key_is_for() {
    let f = with_weapons();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let (sling, bread, cones) = (f.items[1], f.items[5], f.items[18]);
    let said = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "bag");
        let words = read(&q, &bytes);
        let line: Vec<_> = words.iter().filter(|w| w.starts_with("R2: ")).cloned().collect();
        assert_eq!(line.is_empty(), words.iter().any(|w| w.starts_with("You carry")), "one of the two stands there: {words:?}");
        line
    };
    let all = [(sling, vec!["R2: left and right bring this weapon"]), (bread, vec!["R2: up on the d-pad takes this"]), (cones, vec![])];
    let open = |g: &mut Game| {
        g.press(SELECT);
        while g.get(Of::Tab) != 1 { g.press(R1); }
    };
    for chooses in [true, false] {
        let mut g = start(&file, &f);
        empty(&mut g, &f);
        [sling, bread, cones].into_iter().for_each(|i| _ = g.give(f.me, i, 1));
        open(&mut g);
        for (thing, wanted) in all.iter().chain(&all) {
            while g.selected() != *thing { g.press(DOWN); }
            assert_eq!(said(&g), if g.quick_has(*thing) { vec![] } else { wanted.clone() });
            if chooses && !g.quick_has(*thing) {
                g.press(R2);
                assert_eq!(said(&g), Vec::<String>::new(), "it is known now");
            }
        }
        let quick = *g.quick();
        assert_eq!((quick.weapon, quick.aid), if chooses { ([sling, 0, 0, 0, 0], bread) } else { ([0; 5], 0) }, "what is neither has no key");
        g.press(SELECT);
        open(&mut g);
        for (thing, _) in &all {
            while g.selected() != *thing { g.press(DOWN); }
            assert_eq!(said(&g), Vec::<String>::new(), "it was said the last time");
        }
    }
}

/// 24.20: seeing only one kind in the bag does not silence the other kind when it is seen later.
#[test]
fn each_kind_in_the_bag_is_told_once_on_its_own() {
    let f = with_weapons();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let (sling, bread) = (f.items[1], f.items[5]);
    let said = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "bag");
        read(&q, &bytes).into_iter().filter(|w| w.starts_with("R2: ")).collect::<Vec<_>>()
    };
    let open = |g: &mut Game| {
        g.press(SELECT);
        while g.get(Of::Tab) != 1 { g.press(R1); }
    };
    for (first, first_line, second, second_line) in [
        (sling, "R2: left and right bring this weapon", bread, "R2: up on the d-pad takes this"),
        (bread, "R2: up on the d-pad takes this", sling, "R2: left and right bring this weapon"),
    ] {
        let mut g = start(&file, &f);
        empty(&mut g, &f);
        g.give(f.me, first, 1);
        open(&mut g);
        assert_eq!(g.selected(), first);
        assert_eq!(said(&g), vec![first_line]);
        g.press(SELECT);
        g.give(f.me, second, 1);
        open(&mut g);
        while g.selected() != first { g.press(DOWN); }
        assert_eq!(said(&g), Vec::<String>::new(), "first kind was already told");
        while g.selected() != second { g.press(DOWN); }
        assert_eq!(said(&g), vec![second_line], "second kind has not been told yet");
        g.press(SELECT);
        open(&mut g);
        while g.selected() != second { g.press(DOWN); }
        assert_eq!(said(&g), Vec::<String>::new(), "second kind was told on the previous opening");
    }
}

/// 24.20: R2 is the bag's: on the other pages it chooses nothing, though a row's number may be a thing's, too (those of the limbs are 25 to 30).
#[test]
fn only_the_bag_gives_places() {
    let f = with_things_for_limbs();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.hurt(f.me, 50.0, 0);
    g.limb(f.me, 25, 30.0); // with the table for aimed fire there is a page of the limbs
    let things: BTreeSet<Form> = g.all(story::Kind::Item).into_iter().collect();
    g.press(SELECT);
    let (mut rows, mut alike) = (0, 0);
    for _ in 0..5 {
        for _ in 0..if g.get(Of::Tab) == 1 { 0 } else { g.get(Of::Listed) } {
            let (page, at, before) = (g.get(Of::Tab), g.selected(), *g.quick());
            g.press(R2);
            assert_eq!(*g.quick(), before, "row {at} of page {page}");
            (rows, alike) = (rows + 1, alike + i32::from(things.contains(&at)));
            g.press(DOWN);
        }
        g.press(R1);
    }
    assert_eq!((g.get(Of::Tab), rows, alike), (0, 6, 6), "all six limbs");
}
