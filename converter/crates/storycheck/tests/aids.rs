//! What is eaten, drunk and injected over time (docs/invariants.md, 21.12 to 21.19), on the small story. Whether it is as much as in the game is
//! asked in `gamedata/src/story/aids.rs`.

use story::small::*;
use story::*;
use storycheck::{check, Given, Play};
use story::{DOSE_LENT as LENT, DOSE_LIMBS as LIMBS, DOSE_TAKES as TAKES};
use storycheck::{HELD_BACK, WANTING};

const FRAME: f32 = 1.0 / 60.0;
const STRENGTH: u8 = 5; const ENDURANCE: u8 = 7; const INTELLIGENCE: u8 = 9; const AGILITY: u8 = 10; const HEALTH: u8 = 16;
const LOCKS: u8 = 36; const GUNS: u8 = 41;
/// The parts of the clock in a second.
const TICKS: u32 = 8192;

/// An aid with these parts: how much, seconds, value, how.
fn aid(g: &mut Small, id: u32, parts: &[(u16, u16, u8, u8)]) -> Form {
    let first_dose = g.s.doses.len() as u16;
    g.s.doses.extend(parts.iter().map(|&(amount, seconds, value, how)| Dose { amount, seconds, value, how, ..Default::default() }));
    let form = g.s.define(id, Kind::Item, g.s.items.len());
    g.s.items.push(Item { form, kind: 3, first_dose, doses: parts.len() as u8, instance: NO_INSTANCE, ..Default::default() });
    form
}
fn begin(g: &Small) -> (Play, Form) {
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    (p, g.f(id::ME))
}
fn take(p: &mut Play, me: Form, item: Form) {
    p.give(me, item, 1);
    p.use_item(item);
    assert_eq!(p.count(me, item), 0, "it is gone");
}
fn values(p: &Play, me: Form) -> Vec<u32> {
    (0..77).map(|v| p.value(me, v).to_bits()).collect()
}

/// 21.12: at once, by the second and never past what was lost, or lent for its time; the limbs' share.
#[test]
fn an_aid_gives_at_once_by_the_second_or_for_a_while() {
    let mut g = small();
    let salve = aid(&mut g, 3000, &[(12, 0, HEALTH, LIMBS)]);
    let broth = aid(&mut g, 3001, &[(3, 10, HEALTH, 0)]);
    let tonic = aid(&mut g, 3002, &[(2, 60, STRENGTH, LENT), (1, 60, AGILITY, LENT | TAKES), (40, 30, HEALTH, LENT)]);
    let (mut p, me) = begin(&g);
    let full = p.value(me, 16);
    p.hurt(me, 60.0, 0);
    for limb in 25..=31 {
        p.call("DamageActorValue", Some(me), &[limb as f32, 10.0], storycheck::For { me, other: 0, instance: NO_INSTANCE });
    }
    take(&mut p, me, salve);
    assert_eq!((p.value(me, 16), p.value(me, 25), p.value(me, 31)), (full - 48.0, 92.0, 92.0));
    take(&mut p, me, broth);
    assert_eq!((p.value(me, 16), p.still_heals()), (full - 48.0, 30.0), "nothing at once");
    p.tick(2.5);
    assert_eq!((p.value(me, 16), p.still_heals()), (full - 40.5, 22.5));
    p.tick(100.0);
    assert_eq!((p.value(me, 16), p.still_heals(), p.working().len()), (full - 18.0, 0.0, 0), "no more than all of it");
    take(&mut p, me, broth);
    p.tick(9.0);
    assert_eq!(p.value(me, 16), full, "never past the whole");
    p.tick(1.0);
    let (skill, load) = (p.value(me, 41), p.value(me, 13));
    take(&mut p, me, tonic);
    assert_eq!((p.value(me, 5), p.value(me, 10), p.value(me, 16)), (7.0, 4.0, full + 40.0));
    assert_eq!((p.value(me, 41), p.value(me, 13)), (skill - 2.0, load + 20.0), "what follows from an attribute follows it");
    p.tick(30.0);
    assert_eq!((p.value(me, 5), p.value(me, 16)), (7.0, full));
    p.tick(29.9);
    assert_eq!(p.value(me, 5), 7.0);
    p.tick(0.11);
    assert_eq!((p.value(me, 5), p.value(me, 10), p.value(me, 41), p.value(me, 13)), (5.0, 5.0, skill, load));
}

/// 21.27: a sixth for each limb, all of it for the one it is used on. What is for limbs themselves is not divided. What takes from the health, comes
/// second by second or is not for limbs mends none, and a page is told so before.
#[test]
fn medicine_for_limbs_goes_to_each_or_to_one() {
    const HEAD: u8 = 25;
    let mut g = small();
    let salve = aid(&mut g, 3000, &[(30, 0, HEALTH, LIMBS)]);
    let bandage = aid(&mut g, 3001, &[(20, 0, HEAD, LIMBS)]);
    let bad = aid(&mut g, 3002, &[(30, 0, HEALTH, LIMBS | TAKES), (30, 0, HEALTH, 0)]);
    let slow = aid(&mut g, 3003, &[(3, 10, HEALTH, LIMBS)]);
    // After it: the health, the head, the left arm and the last limb, of 50 lost each; and what the page says of one limb and of each.
    let after = |item: Form, limb: i32, seconds: f32| {
        let (mut p, me) = begin(&g);
        let full = p.value(me, 16);
        p.hurt(me, 50.0, 0);
        for v in 25..=31 {
            p.call("DamageActorValue", Some(me), &[v as f32, 50.0], storycheck::For { me, other: 0, instance: NO_INSTANCE });
        }
        p.give(me, item, 1);
        let told = (p.mends(item, 1), p.mends(item, 0));
        p.use_on(item, limb);
        p.tick(seconds);
        assert_eq!(p.count(me, item), 0);
        ([p.value(me, 16) - full, p.value(me, 25) - 50.0, p.value(me, 27) - 50.0, p.value(me, 31) - 50.0], told)
    };
    assert_eq!(after(salve, 0, 0.0), ([-20.0, 5.0, 5.0, 5.0], (30.0, 5.0)));
    assert_eq!(after(salve, 27, 0.0), ([-20.0, 0.0, 30.0, 0.0], (30.0, 5.0)));
    assert_eq!(after(bandage, 0, 0.0), ([-50.0, 20.0, 20.0, 20.0], (20.0, 20.0)));
    assert_eq!(after(bandage, 31, 0.0), ([-50.0, 0.0, 0.0, 20.0], (20.0, 20.0)));
    assert_eq!(after(bad, 0, 0.0), ([-50.0, 0.0, 0.0, 0.0], (0.0, 0.0)));
    assert_eq!(after(bad, 27, 0.0), ([-50.0, 0.0, 0.0, 0.0], (0.0, 0.0)));
    assert_eq!(after(slow, 0, 10.0).1, (0.0, 0.0));
}

/// Nobody learns more for good, and no script takes for the player's own, what is only lent.
#[test]
fn what_is_lent_is_not_ones_own() {
    let mut g = small();
    g.s.settings.level_first = 100.0;
    let wits = aid(&mut g, 3000, &[(4, 60, INTELLIGENCE, LENT), (3, 60, ENDURANCE, LENT), (25, 60, HEALTH, LENT)]);
    let (mut p, me) = begin(&g);
    let on = storycheck::For { me, other: 0, instance: NO_INSTANCE };
    let full = p.value(me, 16);
    take(&mut p, me, wits);
    for (value, own, now) in [(9, 5.0, 9.0), (7, 5.0, 8.0), (16, full, full + 25.0)] {
        assert_eq!((p.call("GetPermanentActorValue", Some(me), &[value as f32], on).0, p.value(me, value)), (own, now));
    }
    p.award(100.0);
    assert_eq!((p.level(), p.points()), (2, 13), "half of 5, and the half point of a second level");
}

/// 21.13: under a page, in a talk and while a message waits, nothing goes on; and no frame of play is lost.
#[test]
fn time_is_the_time_of_play() {
    let mut g = small();
    let tonic = aid(&mut g, 3000, &[(2, 60, STRENGTH, LENT), (1, 60, HEALTH, 0)]);
    let (mut p, me) = begin(&g);
    p.hurt(me, 100.0, 0);
    take(&mut p, me, tonic);
    for _ in 0..90 { p.tick(FRAME) }
    let left = |p: &Play| p.working().iter().map(|w| w.left).collect::<Vec<_>>();
    let (then, health) = (left(&p), p.value(me, 16));
    assert!(then.iter().all(|&l| l.abs_diff(60 * TICKS - 90 * TICKS / 60) <= 1), "{then:?}");
    let on = storycheck::For { me, other: 0, instance: NO_INSTANCE };
    p.call("ShowNameMenu", None, &[], on);
    assert!(p.halted());
    for _ in 0..600 { p.tick(FRAME) }
    assert_eq!((left(&p), p.value(me, 16)), (then.clone(), health), "a page is open");
    p.close_menu();
    p.talk_to(g.f(id::POTTER), 0);
    assert!(p.halted());
    for _ in 0..30 { p.tick(FRAME) }
    assert!(p.halted());
    assert_eq!((left(&p), p.value(me, 16)), (then.clone(), health), "somebody talks with the player");
    p.end_talk();
    assert!(!p.halted());
    for _ in 0..58 * 60 { p.tick(FRAME) }
    assert_eq!((p.working().len(), p.value(me, 5)), (2, 7.0));
    for _ in 0..31 { p.tick(FRAME) }
    assert_eq!((p.working().len(), p.value(me, 5), p.value(me, 16)), (0, 5.0, health + 58.5));
}

/// 21.14: twice the same lasts twice as long, its parts that act at once act again; two different things add up.
#[test]
fn the_same_again_works_longer_not_stronger() {
    let mut g = small();
    let tonic = aid(&mut g, 3000, &[(2, 60, STRENGTH, LENT), (5, 0, HEALTH, 0), (1, 10, HEALTH, 0)]);
    let ale = aid(&mut g, 3001, &[(1, 90, STRENGTH, LENT)]);
    let (mut p, me) = begin(&g);
    p.hurt(me, 100.0, 0);
    let health = p.value(me, 16);
    take(&mut p, me, tonic);
    p.tick(4.0);
    take(&mut p, me, tonic);
    assert_eq!((p.value(me, 5), p.value(me, 16), p.still_heals(), p.working().len()), (7.0, health + 14.0, 16.0, 2));
    take(&mut p, me, ale);
    assert_eq!(p.value(me, 5), 8.0);
    p.tick(90.0);
    assert_eq!((p.value(me, 5), p.value(me, 16)), (7.0, health + 30.0));
    p.tick(25.0);
    assert_eq!(p.value(me, 5), 7.0);
    p.tick(1.0);
    assert_eq!((p.value(me, 5), p.working().len()), (5.0, 0));
    // However often: the clock's number does not turn over.
    p.give(me, ale, 10_000);
    for _ in 0..10_000 { p.use_item(ale) }
    assert_eq!((p.value(me, 5), p.working()[0].left), (6.0, u32::MAX));
}

/// 21.15: things that lend, taken in any order, with new levels, wounds, things put on and off, perks and pages in between. When the last has
/// worn off, every value is to the last bit what it is for somebody who did all but take them.
#[test]
fn a_thousand_orders_leave_nothing_behind() {
    let mut dice = 2115u32;
    let mut below = |n: u32| {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        dice % n
    };
    let (mut most, mut longer) = (0, 0);
    for order in 0..1000 {
        let mut g = small();
        g.s.settings.level_first = 100.0;
        g.s.settings.skill_per_luck = 0.3;
        let values = [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, HEALTH, 18, 32, 36, LOCKS, GUNS, 45, 49, 76];
        let things: Vec<Form> = (0..8).map(|i| {
            let parts: Vec<_> = (0..1 + below(3)).map(|_| (1 + below(40) as u16, 1 + below(20) as u16, values[below(values.len() as u32) as usize], LENT | [0, 0, TAKES][below(3) as usize])).collect();
            aid(&mut g, 3000 + i, &parts)
        }).collect();
        let coat = g.s.define(3100, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form: coat, kind: 2, slots: 1, armour: 33, seconds: 0.7, instance: NO_INSTANCE, ..Default::default() });
        let first_effect = g.s.effects.len() as u16;
        g.s.effects.extend([Effect { value: 5, amount: 1 }, Effect { value: 41, amount: -7 }, Effect { value: 16, amount: 11 }]);
        let perk = g.s.define(3101, Kind::Perk, g.s.perks.len());
        g.s.perks.push(Perk { form: perk, first_effect, effects: 3, ..Default::default() });
        let bytes = g.s.bytes();
        let (me, hall) = (g.f(id::ME), g.f(id::HALL));
        let [mut p, mut plain] = [0, 1].map(|_| {
            let mut p = Play::new(&bytes).unwrap();
            p.enter(hall);
            p.give(me, coat, 1);
            p
        });
        for _ in 0..30 {
            match below(9) {
                0..=3 => {
                    let had = p.working().len();
                    take(&mut p, me, things[below(8) as usize]);
                    longer += u32::from(p.working().len() == had);
                }
                4 => for p in [&mut p, &mut plain] { p.use_item(coat) },
                5 => for p in [&mut p, &mut plain] { p.award(90.0) },
                6 => {
                    let on = i32::from(below(2) == 0);
                    for p in [&mut p, &mut plain] { p.set_perk(perk, on) }
                }
                7 => {
                    let value = [5.0, 41.0, 13.0][below(3) as usize];
                    let of = storycheck::For { me, other: 0, instance: NO_INSTANCE };
                    for p in [&mut p, &mut plain] { p.call("DamageActorValue", Some(me), &[value, 1.0], of); }
                }
                _ => {
                    let seconds = below(300) as f32 / 37.0;
                    for p in [&mut p, &mut plain] { p.tick(seconds) }
                }
            }
            most = most.max(p.working().len());
            if p.value(me, 16) <= 0.0 { break }
        }
        for p in [&mut p, &mut plain] { for _ in 0..9000 { p.tick(0.1) } }
        assert!(p.working().is_empty());
        assert_eq!(self::values(&p, me), self::values(&plain, me), "order {order}");
        assert_eq!(p.points(), plain.points());
    }
    assert!(most >= 12 && longer > 1000, "{most} {longer}");
}

/// 21.16: what is taken from an attribute or a skill for a while is no more than there is, and no more comes back. Who has more health than their own
/// when it goes back stays alive.
#[test]
fn no_more_is_taken_and_given_back_than_there_is() {
    let mut g = small();
    let spirits = aid(&mut g, 3000, &[(3, 60, INTELLIGENCE, LENT | TAKES), (60, 60, LOCKS, LENT | TAKES)]);
    let worse = aid(&mut g, 3001, &[(9, 20, INTELLIGENCE, LENT | TAKES), (90, 20, LOCKS, LENT | TAKES), (90, 90, AGILITY, LENT | TAKES)]);
    let courage = aid(&mut g, 3002, &[(50, 30, HEALTH, LENT)]);
    let poison = aid(&mut g, 3003, &[(20, 30, HEALTH, TAKES)]);
    let (mut p, me) = begin(&g);
    p.set_value(me, 36, 70.0);
    take(&mut p, me, spirits);
    take(&mut p, me, worse);
    let amounts = |p: &Play| p.working().iter().map(|w| w.amount).collect::<Vec<_>>();
    // The skill for locks does not hang on wits.
    assert_eq!(amounts(&p), [-3.0, -60.0, -2.0, -10.0, -5.0]);
    assert_eq!((p.value(me, 9), p.value(me, 36), p.value(me, 10)), (1.0, 0.0, 1.0), "an attribute counts as 1 at least");
    p.tick(20.0);
    assert_eq!((p.value(me, 9), p.value(me, 36)), (2.0, 10.0));
    p.tick(40.0);
    assert_eq!((p.value(me, 9), p.value(me, 36), p.value(me, 10)), (5.0, 70.0, 1.0));
    p.tick(30.0);
    assert_eq!(p.value(me, 10), 5.0);
    let full = p.value(me, 16);
    take(&mut p, me, courage);
    p.hurt(me, full + 20.0, 0);
    assert_eq!(p.value(me, 16), 30.0);
    p.tick(30.0);
    assert_eq!((p.value(me, 16), p.flags(me) & 4), (1.0, 0), "alive");
    take(&mut p, me, courage);
    take(&mut p, me, poison);
    p.tick(2.0);
    assert_eq!((p.value(me, 16), p.flags(me) & 4), (11.0, 0));
    p.tick(1.0);
    assert_eq!((p.value(me, 16), p.flags(me) & 4), (0.0, 4), "poison kills");
    // And what heals comes too late for the dead, in that moment and after it.
    let herbs = aid(&mut g, 3004, &[(10, 30, HEALTH, 0)]);
    let (mut p, me) = begin(&g);
    take(&mut p, me, poison);
    take(&mut p, me, herbs);
    p.hurt(me, p.value(me, 16) - 5.0, 0);
    for _ in 0..3 {
        p.tick(1.0);
        assert_eq!((p.value(me, 16), p.flags(me) & 4), (0.0, 4), "dead is dead");
    }
}

/// 21.17: a game that is saved and loaded at any moment while things work goes on as the one that was not.
#[test]
fn what_works_goes_on_from_a_save() {
    let mut g = small();
    let tonic = aid(&mut g, 3000, &[(2, 7, STRENGTH, LENT), (30, 7, HEALTH, LENT)]);
    let broth = aid(&mut g, 3001, &[(3, 9, HEALTH, 0)]);
    let ale = aid(&mut g, 3002, &[(1, 5, STRENGTH, LENT), (9, 5, INTELLIGENCE, LENT | TAKES)]);
    let bytes = g.s.bytes();
    let me = g.f(id::ME);
    let step = |p: &mut Play, i: u32| {
        match i {
            0 => { p.hurt(me, 50.0, 0); take(p, me, tonic) }
            20 => take(p, me, broth),
            50 | 200 => take(p, me, ale),
            _ => {}
        }
        p.tick(FRAME);
        values(p, me)
    };
    let (mut p, _) = begin(&g);
    let (mut all, mut saves) = (vec![], vec![]);
    for i in 0..800 {
        all.push(step(&mut p, i));
        saves.push(p.save());
    }
    assert!(p.working().is_empty());
    for (i, saved) in saves.iter().enumerate().step_by(3) {
        let mut p = Play::new(&bytes).unwrap();
        p.load(saved).unwrap();
        for k in i + 1..800 {
            assert_eq!(step(&mut p, k as u32), all[k], "saved after step {i}, step {k}");
        }
        assert_eq!(p.save(), saves[799], "saved after step {i}");
    }
}

/// 21.17: what finds no room is still there, and what works goes on as before. What works already needs no new room.
#[test]
fn what_finds_no_room_is_not_taken() {
    let mut g = small();
    let pairs: Vec<Form> = (0..30).map(|i| aid(&mut g, 3000 + i, &[(1, 60, STRENGTH, LENT), (1, 60, HEALTH, 0), (1, 0, HEALTH, 0)])).collect();
    let salve = aid(&mut g, 3100, &[(20, 0, HEALTH, 0)]);
    let (mut p, me) = begin(&g);
    p.hurt(me, 80.0, 0);
    let fit = pairs.iter().take_while(|&&f| {
        p.give(me, f, 2);
        let room = p.has_room(f);
        p.use_item(f);
        assert_eq!(p.count(me, f), if room { 1 } else { 2 });
        room
    }).count();
    assert_eq!((fit, p.working().len()), (24, 48));
    let before = p.save();
    p.use_item(pairs[fit]);
    assert!(p.save() == before, "not one byte is changed");
    let health = p.value(me, 16);
    assert!(p.has_room(pairs[3]) && p.has_room(salve));
    p.use_item(pairs[3]);
    take(&mut p, me, salve);
    assert_eq!((p.count(me, pairs[3]), p.value(me, 16), p.working().len(), p.faults()), (0, health + 21.0, 48, 0));
    p.tick(60.0);
    assert!(p.has_room(pairs[fit]));
}

/// 21.18: what a page is told: what taking it now would do, its parts for one value added up, with the skill for it, and only those whose
/// condition holds.
#[test]
fn a_page_is_told_what_an_aid_would_do_now() {
    let mut g = small();
    let [soft, hard] = [0, 1].map(|x| g.s.place(&Piece::new().call("IsHardcore", 0, false).int(x).op(Op::Eq)));
    let food = aid(&mut g, 3000, &[(2, 5, HEALTH, 0), (1, 5, HEALTH, 0), (4, 0, HEALTH, 0), (1, 120, STRENGTH, LENT), (1, 120, STRENGTH, LENT), (1, 120, ENDURANCE, LENT | TAKES | 4), (7, 9, 76, LENT), (6, 9, 76, LENT)]);
    g.s.items.last_mut().unwrap().aid = 1;
    let last = g.s.doses.len();
    g.s.doses[last - 2].condition = soft;
    g.s.doses[last - 1].condition = hard;
    let (mut p, me) = begin(&g);
    p.set_value(me, 44, 75.0); // 1 + 2 * 0.75
    let told = |value, how, seconds, amount| Given { value, how, seconds, amount };
    let all = [told(HEALTH, 0, 5, 35.0), told(HEALTH, 0, 0, 10.0), told(STRENGTH, LENT, 120, 4.0), told(ENDURANCE, LENT, 120, -1.0), told(76, LENT, 9, 17.0)];
    assert_eq!(p.gives(food), all);
    assert_eq!(p.heals(food), 45.0);
    p.hurt(me, 90.0, 0);
    let before = p.value(me, 16);
    take(&mut p, me, food);
    assert_eq!((p.value(me, 16), p.value(me, 5), p.value(me, 7), p.value(me, 76)), (before + 10.0, 9.0, 4.0, 17.0));
    p.tick(5.0);
    assert_eq!(p.value(me, 16), before + 45.0);
}

/// A damaged file is refused.
#[test]
fn a_dose_that_does_something_unknown_is_refused() {
    let mut g = small();
    let last = g.s.doses.len();
    aid(&mut g, 3000, &[(1, 60, STRENGTH, LENT)]);
    assert_eq!(check(&g.s.bytes()), Ok(()));
    let good = g.s.doses[last];
    for bad in [Dose { value: 77, ..good }, Dose { how: 32, ..good }, Dose { how: DOSE_COUNTS, ..good }, Dose { how: DOSE_COUNTS | DOSE_FIXED | LENT, ..good }, Dose { seconds: 0, ..good }, Dose { condition: 0xff_ffff, ..good }] {
        g.s.doses[last] = bad;
        assert!(check(&g.s.bytes()).is_err(), "{bad:?}");
    }
    g.s.doses[last] = good;
    let item = g.s.items.len() - 1;
    let (_, row) = habit(&mut g, 3200, &[(1, AGILITY, 0)]);
    g.s.items[item].habit = row;
    assert_eq!(check(&g.s.bytes()), Ok(()));
    g.s.items[item].habit = row + 1;
    assert!(check(&g.s.bytes()).is_err(), "a habit that is not there");
    g.s.items[item].habit = row;
    let good = g.s.habits[0];
    for bad in [Habit { form: 0, ..good }, Habit { doses: 2, ..good }, Habit { first_dose: 0xffff, ..good }, Habit { name: 0xffff, ..good }] {
        g.s.habits[0] = bad;
        assert!(check(&g.s.bytes()).is_err(), "{bad:?}");
    }
    g.s.habits[0] = good;
    g.s.doses.last_mut().unwrap().how = TAKES | DOSE_FIXED;
    assert!(check(&g.s.bytes()).is_err(), "a habit that would take without lending");
}

/// A habit of which these are the parts: how much is taken of which value.
fn habit(g: &mut Small, id: u32, parts: &[(u16, u8, Code)]) -> (Form, u8) {
    let first_dose = g.s.doses.len() as u16;
    g.s.doses.extend(parts.iter().map(|&(amount, value, condition)| Dose { amount, seconds: 0xffff, value, how: LENT | TAKES | DOSE_FIXED, condition, ..Default::default() }));
    let form = g.s.define(id, Kind::Habit, g.s.habits.len());
    g.s.habits.push(Habit { form, first_dose, doses: parts.len() as u8, ..Default::default() });
    (form, g.s.habits.len() as u8)
}
fn brings(g: &mut Small, aid: Form, habit: u8, chance: u8) {
    let i = g.s.items.iter_mut().find(|i| i.form == aid).unwrap();
    (i.habit, i.chance) = (habit, chance);
}

/// 21.19: how likely it is that somebody comes to need an aid: as its record says each time, or by how often it was taken within some time.
#[test]
fn who_takes_much_comes_to_need_it() {
    let mut g = small();
    let (craving, row) = habit(&mut g, 3200, &[(1, AGILITY, 0)]);
    let ale = aid(&mut g, 3000, &[(1, 10, STRENGTH, LENT)]);
    let powder = aid(&mut g, 3001, &[(1, 10, STRENGTH, LENT), (30, 600, 0, DOSE_COUNTS | DOSE_FIXED)]);
    brings(&mut g, ale, row, 10);
    brings(&mut g, powder, row, 80);
    let (mut p, me) = begin(&g);
    let times = |p: &mut Play, item: Form, before: u32| {
        (0..4000).filter(|_| {
            p.set_habit(craving, 0);
            while !p.working().is_empty() {
                p.tick(601.0);
            }
            for i in 0..before {
                take(p, me, item);
                assert!(i > 1 || !p.has_habit(craving));
                p.set_habit(craving, 0);
            }
            take(p, me, item);
            p.has_habit(craving)
        }).count()
    };
    assert!((320..480).contains(&times(&mut p, ale, 0)));
    let chances: Vec<_> = (0..7).map(|before| times(&mut p, powder, before)).collect();
    assert_eq!(chances[..2], [0, 0]);
    for (before, n) in chances.iter().enumerate().skip(2) {
        let wanted = 4000 * (30 * (before + 1) - 70).min(100) / 100;
        assert!(n.abs_diff(wanted) < 140, "{before} before: {n}, not {wanted}");
    }
    assert_eq!(chances[5], 4000);
    // After its time it counts anew.
    p.set_habit(craving, 0);
    (0..8).for_each(|_| p.tick(601.0));
    take(&mut p, me, powder);
    take(&mut p, me, powder);
    assert_eq!((p.habit_chance(powder), p.working().iter().map(|w| w.amount).fold(0.0, f32::max)), (0.0, 60.0));
}

/// 21.19: what is missing is missing while nothing of such an aid works, no more than there is, never for one's own; until somebody cures it, and
/// then nothing is left of it. Saved like all that works; and what might bring it needs room for it.
#[test]
fn what_is_missing_waits_until_nothing_works() {
    let mut g = small();
    let hard = g.s.place(&Piece::new().call("IsHardcore", 0, false));
    let (craving, row) = habit(&mut g, 3200, &[(1, AGILITY, 0), (9, INTELLIGENCE, 0), (2, ENDURANCE, hard)]);
    let ale = aid(&mut g, 3000, &[(2, 60, AGILITY, LENT)]);
    let gin = aid(&mut g, 3001, &[(1, 90, STRENGTH, LENT), (30, 1500, 0, DOSE_COUNTS | DOSE_FIXED)]);
    let tea = aid(&mut g, 3002, &[(1, 90, STRENGTH, LENT)]);
    [ale, gin].iter().for_each(|&i| brings(&mut g, i, row, 100));
    let bytes = g.s.bytes();
    let (mut p, me) = begin(&g);
    let now = |p: &Play| (p.value(me, 10), p.value(me, 9), p.value(me, 7));
    let plain = values(&p, me);
    take(&mut p, me, ale);
    assert!(p.has_habit(craving) && p.orders().iter().any(|o| o.what == i32::from(craving)));
    assert_eq!(now(&p), (7.0, 5.0, 5.0));
    assert!(p.working()[1..].iter().all(|w| w.item == craving && w.left == HELD_BACK));
    take(&mut p, me, tea); // which has nothing to do with it
    p.tick(60.0);
    p.tick(0.1);
    assert_eq!(now(&p), (4.0, 1.0, 5.0));
    let on = storycheck::For { me, other: 0, instance: NO_INSTANCE };
    assert_eq!(p.call("GetPermanentActorValue", Some(me), &[9.0], on).0, 5.0);
    p.call("SetHardcore", None, &[1.0], on);
    p.tick(0.1);
    assert_eq!(now(&p), (4.0, 1.0, 3.0), "a condition that holds only now");
    assert!(p.working().iter().filter(|w| w.item == craving).all(|w| w.left == WANTING));
    let saved = p.save();
    let mut other = Play::new(&bytes).unwrap();
    other.load(&saved).unwrap();
    for p in [&mut p, &mut other] {
        take(p, me, gin); // the other one that brings it
        p.tick(0.1);
        assert_eq!(now(p), (5.0, 5.0, 5.0));
        p.tick(1000.0);
        p.tick(0.1);
        assert_eq!((now(p), p.working().len()), ((4.0, 1.0, 3.0), 4), "that it is counted holds nothing back");
        p.tick(1000.0);
        assert_eq!((now(p), p.working().len()), ((4.0, 1.0, 3.0), 3), "it does not go by itself");
        p.call("RemoveSpell", Some(me), &[craving.into()], on);
        assert!(!p.has_habit(craving) && p.working().is_empty());
        assert_eq!(values(p, me), plain);
    }
    assert_eq!(p.save(), other.save());
    // With 48 places: 15 things of three parts leave three, of which the ale needs one, and its habit three.
    let mut g = small();
    let (_, row) = habit(&mut g, 3200, &[(1, AGILITY, 0); 3]);
    let ale = aid(&mut g, 3000, &[(2, 60, AGILITY, LENT)]);
    brings(&mut g, ale, row, 1);
    let things: Vec<_> = (0..15).map(|i| aid(&mut g, 3001 + i, &[(1, 60, STRENGTH, LENT); 3])).collect();
    let (mut p, me) = begin(&g);
    things.iter().for_each(|&i| take(&mut p, me, i));
    p.give(me, ale, 1);
    p.use_item(ale);
    assert_eq!((p.working().len(), p.has_room(ale), p.count(me, ale)), (45, false, 1));
}
