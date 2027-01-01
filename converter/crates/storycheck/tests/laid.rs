//! What the player puts down, by the rules alone (`runtime/story/laid.cpp`): docs/invariants.md, chapter 27; the model is proofs/tla/Drop.tla.

use story::small::*;
use story::*;
use storycheck::Play;

const PLACES: usize = 16;
/// Five hours of the story: ten minutes at the usual speed of its clock.
const LIES_FOR: f32 = 5.0 / 24.0;

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

/// The small story with twenty things, each worth its place in the list, the first ones weapons that wear; and one more that a task needs.
fn things() -> (Small, Vec<Form>, Form) {
    let mut g = small();
    let mut item = |id: u32, value: i32, sold_as: u16| {
        let form = g.s.define(id, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, instance: NO_INSTANCE, kind: 1, value: value.try_into().unwrap(), sold_as, ..Default::default() });
        g.s.weapons.push(Weapon { item: form, kind: 4, pellets: 1, uses: 1, reach: 100, part: NO_BODY, ..Default::default() });
        g.s.wears.push(Wear { item: form, health: 100, costs: [1.0, 1.0], ..Default::default() });
        form
    };
    let all = (0..20).map(|i| item(900 + i, 10 + i as i32, 1)).collect();
    let needed = item(950, 5, 1 | NEEDED);
    g.bytes = g.s.bytes();
    (g, all, needed)
}
struct Day(u32, f32);
impl Day {
    fn new(g: &Small, p: &mut Play) -> Day {
        let d = Day(g.s.forms[g.f(id::DAYS) as usize].index.into(), 1.0);
        p.set_global(d.0, d.1);
        d
    }
    fn wait(&mut self, p: &mut Play, days: f32) {
        self.1 += days;
        p.set_global(self.0, self.1);
    }
}

/// 27.1, 27.2, 27.4: whatever is put down, taken up, waited, saved and loaded, there is as much of everything as before but for what the rules say is gone: a second
/// set of books, kept here, says for each pile when that is, and which one goes for the seventeenth.
#[test]
fn nothing_is_lost_or_doubled() {
    let (g, all, _) = things();
    let [me, hall, yard] = [id::ME, id::HALL, id::YARD].map(|i| g.f(i));
    #[derive(Clone, Debug, PartialEq)]
    struct Pile { item: Form, count: i32, place: Form, spot: i32, seen: f32 }
    #[derive(Clone)]
    struct Books { bag: Vec<i32>, piles: Vec<Pile>, here: Form, day: f32 }
    let (mut full, mut timed, mut loads, mut merged) = (0, 0, 0, 0);
    for seed in 1..40u64 {
        let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut p = Play::new(&g.bytes).unwrap();
        let mut day = Day::new(&g, &mut p);
        p.enter(hall);
        p.stands(true);
        all.iter().for_each(|&f| _ = p.give(me, f, 5));
        let mut b = Books { bag: vec![5; all.len()], piles: vec![], here: hall, day: day.1 };
        let mut saved = (p.save(), b.clone());
        for step in 0..400 {
            match d.below(12) {
                0..=5 => {
                    let (i, n, spot) = (d.below(all.len() as u64) as usize, 1 + d.below(3) as i32, d.below(8) as i32);
                    p.is_at(me, spot as f32 * 200.0, -4000.0, 96.0);
                    let went = p.lay(all[i], n);
                    assert_eq!(went, n.min(b.bag[i]));
                    if went > 0 {
                        b.bag[i] -= went;
                        if let Some(q) = b.piles.iter_mut().find(|q| (q.item, q.place, q.spot) == (all[i], b.here, spot)) {
                            q.count += went;
                            merged += 1;
                        } else {
                            if b.piles.len() == PLACES {
                                full += 1;
                                let worth = |q: &Pile| (10 + all.iter().position(|f| *f == q.item).unwrap() as i32) * q.count;
                                let goes = b.piles.iter().position(|q| q.place != b.here).unwrap_or_else(|| (0..PLACES).min_by_key(|&i| worth(&b.piles[i])).unwrap());
                                b.piles.remove(goes);
                            }
                            b.piles.push(Pile { item: all[i], count: went, place: b.here, spot, seen: 0.0 });
                        }
                    }
                }
                6 | 7 if !b.piles.is_empty() => {
                    let i = d.below(b.piles.len() as u64) as usize;
                    assert!(p.take_laid(i));
                    let q = b.piles.remove(i);
                    b.bag[all.iter().position(|f| *f == q.item).unwrap()] += q.count;
                }
                8 | 9 => {
                    let to = if b.here == hall { yard } else { hall };
                    let from = b.here;
                    p.enter(to);
                    let before = b.piles.len();
                    b.piles.iter_mut().filter(|q| q.place == from).for_each(|q| q.seen = b.day);
                    b.piles.retain(|q| q.place == from || b.day - q.seen < LIES_FOR);
                    timed += before - b.piles.len();
                    b.here = to;
                }
                10 => {
                    // Never so near to the limit that the clock's steps would matter.
                    let by = [0.01, 0.05, 0.13, 0.3][d.below(4) as usize];
                    day.wait(&mut p, by);
                    b.day = day.1;
                }
                11 if step % 3 == 0 => saved = (p.save(), b.clone()),
                11 => {
                    p.load(&saved.0).unwrap();
                    b = saved.1.clone();
                    day.1 = b.day;
                    loads += 1;
                }
                _ => {}
            }
            let has: Vec<i32> = all.iter().map(|&f| p.count(me, f)).collect();
            let lies: Vec<_> = p.laid().iter().map(|(n, at)| (n[0], n[1], n[2], at[0] as i32 / 200)).collect();
            assert_eq!(has, b.bag, "seed {seed}, step {step}");
            assert_eq!(lies, b.piles.iter().map(|q| (i32::from(q.item), q.count, i32::from(q.place), q.spot)).collect::<Vec<_>>(), "seed {seed}, step {step}");
        }
    }
    println!("{full} for want of a place, {timed} for the time, {loads} loads, {merged} on a pile of their own kind");
    assert!(full > 100 && timed > 100 && loads > 100 && merged > 100);
}

/// 27.2: near by nothing goes, however long; away it goes after ten minutes, and short ways do not add up.
#[test]
fn only_a_long_time_away_takes_it() {
    let (g, all, _) = things();
    let [me, hall, yard] = [id::ME, id::HALL, id::YARD].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    let mut day = Day::new(&g, &mut p);
    p.enter(hall);
    p.stands(true);
    p.give(me, all[0], 1);
    assert_eq!(p.lay(all[0], 1), 1);
    day.wait(&mut p, 9.0);
    p.enter(hall);
    assert_eq!(p.laid().len(), 1, "one was there all the time");
    for _ in 0..5 {
        p.enter(yard);
        day.wait(&mut p, 0.9 * LIES_FOR);
        p.enter(hall);
        assert_eq!(p.laid().len(), 1);
    }
    p.enter(yard);
    day.wait(&mut p, 1.1 * LIES_FOR);
    p.enter(hall);
    assert_eq!((p.laid().len(), p.count(me, all[0])), (0, 0));
}

/// 27.2 on whatever day it is: a script sets the calendar as it likes, and the count of the days then needs more than 32 bits.
#[test]
fn a_late_day_is_a_day_like_any_other() {
    let (g, all, _) = things();
    let [me, hall, yard] = [id::ME, id::HALL, id::YARD].map(|i| g.f(i));
    let days = g.s.forms[g.f(id::DAYS) as usize].index.into();
    let goes_after = |from: f32, to: f32| {
        let mut p = Play::new(&g.bytes).unwrap();
        p.set_global(days, from);
        p.enter(hall);
        p.stands(true);
        p.give(me, all[0], 1);
        assert_eq!(p.lay(all[0], 1), 1);
        p.enter(yard);
        p.set_global(days, to);
        p.enter(hall);
        p.laid().is_empty()
    };
    for day in [1.0, 40.0, 100_000.0, 2_097_152.0, 3_000_000.0, 4_000_000.0] {
        assert!(!goes_after(day, day) && goes_after(day, day + 0.25), "day {day}");
    }
    for day in [3e9, 1e30, f32::MAX, f32::INFINITY, f32::NAN, -1.0, -3e9] {
        assert!(!goes_after(day, day), "day {day}");
    }
}

/// 27.3 and 21.20: not what a task needs, not more than there is, and not in the air. 27.5: the used one goes last and comes back as worn.
#[test]
fn what_may_be_put_down_and_how_it_comes_back() {
    let (g, all, needed) = things();
    let [me, hall] = [id::ME, id::HALL].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(hall);
    p.give(me, needed, 1);
    p.give(me, all[0], 3);
    assert_eq!((p.lay(all[0], 1), p.laid().len()), (0, 0), "in the air");
    p.stands(true);
    assert_eq!((p.lay(needed, 1), p.lay(all[1], 1), p.lay(all[0], 0), p.count(me, needed)), (0, 0, 0, 1));
    p.wear_out(me, all[0], 60.0);
    p.is_at(me, 1003.0, -71_766.0, 8352.0);
    assert_eq!(p.lay(all[0], 2), 2);
    assert_eq!((p.laid()[0].0[3], (p.condition_of(me, all[0]) * 100.0).round()), (0xffff, 40.0), "the new ones first");
    assert_eq!(p.laid()[0].1, [1004.0, -71_768.0, 8352.0], "to four units, anywhere on the map");
    p.is_at(me, 1003.0, -71_000.0, 8352.0);
    assert_eq!((p.lay(all[0], 9), p.laid().len()), (1, 2));
    assert!((p.laid()[1].0[3] - 26_214).abs() < 3 && p.worn_rows() == 0);
    assert!(p.take_laid(0) && p.condition_of(me, all[0]) == 1.0);
    assert!(p.take_laid(0) && (p.condition_of(me, all[0]) - 0.4).abs() < 1e-3 && p.count(me, all[0]) == 3);
    assert!(!p.take_laid(0));
    // Broken stays broken, and hardly worn is not new.
    for (points, left) in [(0.001, 0.999), (100.0, 0.0)] {
        p.give(me, all[2], 1);
        p.wear_out(me, all[2], points);
        p.lay(all[2], 1);
        assert!(p.take_laid(0));
        let now = p.condition_of(me, all[2]);
        assert!((now - left).abs() < 1.1e-3 && (now == 0.0) == (left == 0.0) && now < 1.0, "{now}");
        p.give(me, all[2], -1);
    }
}

/// 27.4: the cheapest goes for the seventeenth when all lie near, and that is said; what lies far away goes without a word.
#[test]
fn it_is_said_when_a_pile_near_by_goes() {
    const FULL: i32 = 30;
    let (g, all, _) = things();
    let [me, hall, yard] = [id::ME, id::HALL, id::YARD].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    let lays = |p: &mut Play, at: usize| {
        p.give(me, all[at], 1);
        p.orders();
        assert_eq!(p.lay(all[at], 1), 1);
        p.orders().iter().filter(|o| o.what_to_do == FULL && o.what == 3 && o.who == me.into()).count()
    };
    p.enter(yard);
    p.stands(true);
    assert_eq!(lays(&mut p, 0), 0);
    p.enter(hall);
    p.stands(true);
    for at in 1..16 {
        assert_eq!(lays(&mut p, at), 0);
    }
    assert_eq!((lays(&mut p, 16), p.laid().len()), (0, 16), "the one in the yard");
    assert_eq!((lays(&mut p, 17), p.laid().len(), p.faults()), (1, 16, 0));
}

/// 27.1: a pile holds as many as its number can say. What does not fit any more stays in the bag, and a pile that is not there gives nothing.
#[test]
fn a_full_pile_takes_no_more() {
    let (g, all, _) = things();
    let [me, hall] = [id::ME, id::HALL].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(hall);
    p.stands(true);
    p.give(me, all[3], 65_000);
    assert_eq!(p.lay(all[3], 65_000), 65_000);
    p.give(me, all[3], 1_000);
    assert_eq!((p.lay(all[3], 535), p.lay(all[3], 1), p.lay(all[3], 465)), (535, 0, 0));
    assert_eq!((p.laid().len(), p.laid()[0].0[1], p.count(me, all[3])), (1, 65_535, 465));
    for not in [usize::MAX, 1, 99] { assert!(!p.take_laid(not)) }
    assert_eq!(p.count(me, all[3]), 465);
    // Beside it, but another thing or farther away: a pile of its own.
    p.give(me, all[4], 1);
    p.lay(all[4], 1);
    p.is_at(me, 500.0, 0.0, 0.0);
    assert_eq!((p.lay(all[3], 400), p.laid().len()), (400, 3));
}
