//! How things are worn out, by the rules alone (`runtime/story/wear.cpp`), on the small story: docs/invariants.md, chapter 26.

use story::small::*;
use story::*;
use storycheck::{check, Play};

const LESS: i32 = 1;
const BROKEN: i32 = 2;
const GUN: usize = 0;
const HELMET: usize = 1;
const COAT: usize = 2;
const PEGS: usize = 3;

/// The small story with a weapon, a helmet, a coat and rounds, and thirty-two more weapons.
fn things() -> (Small, Vec<Form>) {
    let mut g = small();
    let mut item = |id: u32, i: Item| {
        let form = g.s.define(id, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, instance: NO_INSTANCE, ..i });
        form
    };
    let mut all = vec![
        item(900, Item { kind: 1, damage: 10, seconds: 0.5, ..Default::default() }), item(901, Item { kind: 2, slots: 1, armour: 40, seconds: 10.0, ..Default::default() }),
        item(902, Item { kind: 2, slots: 4, armour: 100, ..Default::default() }), item(903, Item { kind: 4, ..Default::default() }),
    ];
    all.extend((0..32).map(|i| item(910 + i, Item { kind: 1, damage: 5, seconds: 0.5, ..Default::default() })));
    for &f in all.iter().filter(|f| **f != all[HELMET] && **f != all[COAT] && **f != all[PEGS]) {
        g.s.weapons.push(Weapon { item: f, kind: 4, pellets: 1, uses: 1, reach: 100, part: NO_BODY, ..Default::default() });
        g.s.wears.push(Wear { item: f, health: 80, costs: [1.0, 0.2], ..Default::default() });
    }
    g.s.wears.push(Wear { item: all[HELMET], health: 100, covers: COVERS_HEAD, costs: [1.0, 0.0], ..Default::default() });
    g.s.wears.push(Wear { item: all[COAT], health: 200, covers: COVERS_BODY, costs: [1.0, 0.0], ..Default::default() });
    g.s.wears.push(Wear { item: all[PEGS], costs: [1.5, 0.1], ..Default::default() });
    g.bytes = g.s.bytes();
    (g, all)
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// 26.3: at zero, and not before, a weapon leaves the hand and cannot be taken again until it is mended with another one; that one is used up. So many shots are in it.
#[test]
fn what_is_broken_leaves_the_hand_until_it_is_mended() {
    let (g, all) = things();
    let mut p = Play::new(&g.bytes).unwrap();
    let (me, gun) = (g.f(id::ME), all[GUN]);
    p.give(me, gun, 1);
    p.use_item(gun);
    assert!(p.worn(me, gun) && p.condition_of(me, gun) == 1.0 && p.worn_rows() == 0);
    assert!(near(p.shot_costs(gun, 0), 0.2) && near(p.shot_costs(gun, all[PEGS]), 0.4));
    let (mut shots, mut told) = (0, vec![]);
    while p.condition_of(me, gun) > 0.0 {
        assert!(p.worn(me, gun), "{shots}");
        let said = p.wear_out(me, gun, 0.2);
        shots += 1;
        if said != 0 {
            told.push((said, shots));
        }
        assert!(shots < 500);
    }
    // 80 points and 0.2 for each: 400, and one hundred of them until it does less. Adding up may be one off.
    assert!(told.len() == 2 && told[0].0 == LESS && (100..=102).contains(&told[0].1) && told[1].0 == BROKEN && (399..=401).contains(&told[1].1), "{told:?}");
    assert!(!p.worn(me, gun));
    p.use_item(gun);
    assert!(!p.worn(me, gun), "it cannot be taken into the hand");
    assert_eq!(p.wear_out(me, gun, 0.2), 0, "it breaks once");
    assert_eq!((p.mend(gun), p.count(me, gun)), (0, 1), "there is no other one");
    p.give(me, gun, 2);
    assert_eq!((p.mend(gun), p.count(me, gun), p.condition_of(me, gun)), (1, 2, 1.0));
    assert_eq!((p.mend(gun), p.count(me, gun)), (0, 2), "a new one needs none");
    p.use_item(gun);
    assert!(p.worn(me, gun));
}

/// 26.2: a hit on the head wears what covers the head, one on the trunk the coat, a blast both by halves; and what is worn stops less, never less than 60 %.
#[test]
fn a_hit_wears_what_it_hits() {
    let (g, all) = things();
    let mut p = Play::new(&g.bytes).unwrap();
    let me = g.f(id::ME);
    let bare = p.protection(me);
    for i in [HELMET, COAT] {
        p.give(me, all[i], 1);
        p.use_item(all[i]);
    }
    let [threshold, resistance] = p.protection(me);
    assert!(near(threshold - bare[0], 14.0) && near(resistance - bare[1], 10.0));
    // 0.35 of what came through, but of no more than the armour stops.
    p.armour_struck(me, 10.0, 14.0, 1);
    assert!(near(p.condition_of(me, all[HELMET]), 0.965) && p.condition_of(me, all[COAT]) == 1.0);
    p.armour_struck(me, 100.0, 14.0, 2);
    assert!(near(p.condition_of(me, all[COAT]), 1.0 - 4.9 / 200.0) && near(p.condition_of(me, all[HELMET]), 0.965));
    p.armour_struck(me, 100.0, 14.0, 3);
    assert!(near(p.condition_of(me, all[COAT]), 1.0 - 7.35 / 200.0) && near(p.condition_of(me, all[HELMET]), 0.965 - 0.0245));
    let mut said = vec![];
    for _ in 0..2000 {
        let was = p.protection(me)[0] - bare[0];
        said.extend(Some(p.armour_struck(me, 100.0, 14.0, 1)).filter(|s| *s != 0));
        let now = p.protection(me)[0] - bare[0];
        assert!(now <= was + 1e-4 && now > 12.399, "{now}");
        assert!(p.condition_of(me, all[HELMET]) < 0.5 || near(now, 14.0), "above one half it stops all");
    }
    assert_eq!(said, [LESS, BROKEN]);
    assert!(p.worn(me, all[HELMET]) && near(p.protection(me)[0] - bare[0], 12.4), "what is broken still covers");
    p.give(me, all[COAT], -1);
    assert_eq!(p.armour_struck(me, 100.0, 14.0, 2), 0, "nothing is there");
}

/// 26.4: of each kind one is the used one; it leaves last and keeps its condition with whoever has it, and nothing makes it better but mending. Whatever is done, there
/// are never more rows than kinds in use, none of what nobody has, and none for what is as new.
#[test]
fn the_used_one_leaves_last_and_stays_as_it_is() {
    let (g, all) = things();
    let mut p = Play::new(&g.bytes).unwrap();
    let (me, shelf, gun) = (g.f(id::ME), g.f(id::SHELF), all[GUN]);
    let mut s = g.s;
    let to_shelf = s.place(&call(n(), Some(me), "RemoveAllItems", &[shelf.into()]));
    let back = s.place(&call(n(), Some(shelf), "RemoveAllItems", &[me.into()]));
    let bytes = s.bytes();
    let mut p2 = Play::new(&bytes).unwrap();
    std::mem::swap(&mut p, &mut p2);
    p.give(me, gun, 3);
    p.wear_out(me, gun, 32.0);
    p.give(me, gun, -2);
    assert!(near(p.condition_of(me, gun), 0.6), "the new ones go first");
    p.run(to_shelf, me);
    assert!(near(p.condition_of(shelf, gun), 0.6) && p.condition_of(me, gun) == 1.0 && p.worn_rows() == 1);
    p.give(me, gun, 1);
    p.wear_out(me, gun, 8.0);
    p.run(back, me);
    assert!(near(p.condition_of(me, gun), 0.6) && p.count(me, gun) == 2 && p.worn_rows() == 1, "the worse of two");
    p.give(me, gun, -2);
    p.give(me, gun, 1);
    assert!(p.condition_of(me, gun) == 1.0 && p.worn_rows() == 0, "another one than the one that is gone");
}

/// 26.5: there are 30 places: a thing at each of the twenty places of the body, a weapon and nine others. When they are full what is nearest to new is forgotten, never what
/// is worn most.
#[test]
fn the_nearest_to_new_is_forgotten() {
    let (g, all) = things();
    let mut p = Play::new(&g.bytes).unwrap();
    let me = g.f(id::ME);
    let many = &all[4..];
    for (i, &f) in many.iter().enumerate() {
        p.give(me, f, 1);
        p.wear_out(me, f, 10.0 + ((i * 7) % 20) as f32); // each another number
        assert!(p.worn_rows() == (i as i32 + 1).min(30), "{i}");
    }
    let kept = many.iter().filter(|f| p.condition_of(me, **f) < 1.0).count();
    let worst = many.iter().map(|f| p.condition_of(me, *f)).fold(1.0, f32::min);
    assert!(kept == 30 && near(worst, 1.0 - 29.0 / 80.0), "{kept} {worst}");
}

/// The file's check refuses what the rules could not live with.
#[test]
fn a_table_of_wear_that_cannot_be_is_refused() {
    let (mut g, all) = things();
    assert_eq!(check(&g.s.bytes()), Ok(()));
    let good = g.s.wears[0];
    for bad in [Wear { item: 0, ..good }, Wear { covers: 4, ..good }, Wear { costs: [f32::NAN, 0.0], ..good }, Wear { costs: [1.0, f32::INFINITY], ..good }, Wear { costs: [-1.0, 0.0], ..good }, Wear { item: all[1], ..good }] {
        g.s.wears[0] = bad;
        assert!(check(&g.s.bytes()).is_err(), "{bad:?}");
    }
    g.s.wears[0] = good;
    for bad in [-0.1, 1.5, f32::NAN] {
        g.s.settings.armour_wears = bad;
        assert!(check(&g.s.bytes()).is_err(), "{bad}");
    }
}

/// 21.20: mending uses one up, so what a task needs is not mended with another one of it.
#[test]
fn what_a_task_needs_is_not_used_up_for_mending() {
    let (mut g, all) = things();
    let gun = all[GUN];
    g.s.items.iter_mut().find(|i| i.form == gun).unwrap().sold_as = 1 | NEEDED;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    let me = g.f(id::ME);
    p.give(me, gun, 2);
    p.wear_out(me, gun, 40.0);
    assert_eq!((p.mend(gun), p.count(me, gun), p.condition_of(me, gun)), (0, 2, 0.5));
}

/// 21.38: POINT_ITEM_DMG (68) scales weapon wear from Story::shot_costs and clamps negative results to zero; armour wear is unaffected.
#[test]
fn perk_changes_weapon_wear() {
    let (mut g, all) = things();
    let (gun, pegs, helmet, me) = (all[GUN], all[PEGS], all[HELMET], g.f(id::ME));
    let more_wear = g.s.define(980, Kind::Perk, g.s.perks.len());
    g.s.perks.push(Perk { form: more_wear, ..Default::default() });
    g.s.odds.push(Odd { perk: more_wear, point: 68, doing: 3, number: 1.15, ..Default::default() });
    let less_zero = g.s.define(981, Kind::Perk, g.s.perks.len());
    g.s.perks.push(Perk { form: less_zero, ..Default::default() });
    g.s.odds.push(Odd { perk: less_zero, point: 68, doing: 2, number: -5.0, ..Default::default() });
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.give(me, helmet, 1);
    p.use_item(helmet);
    assert!(near(p.shot_costs(gun, 0), 0.2) && near(p.shot_costs(gun, pegs), 0.4));
    p.set_perk(more_wear, 1);
    assert!(near(p.shot_costs(gun, 0), 0.23) && near(p.shot_costs(gun, pegs), 0.46), "{}", p.shot_costs(gun, 0));
    assert_eq!(p.shot_costs(helmet, 0), 0.0, "zero-wear item stays zero");
    p.armour_struck(me, 10.0, 14.0, 1);
    assert!(near(p.condition_of(me, helmet), 0.965), "armour wear unchanged");
    p.set_perk(less_zero, 1);
    assert_eq!(p.shot_costs(gun, 0), 0.0, "clamped at zero");
}

/// Only what somebody has, and what can wear, wears out, and only by a number above nothing. What was not in the hand is not taken out of it.
#[test]
fn nothing_else_wears_out() {
    let (g, all) = things();
    let mut p = Play::new(&g.bytes).unwrap();
    let [me, potter] = [id::ME, id::POTTER].map(|i| g.f(i));
    p.give(me, all[GUN], 1);
    p.give(me, all[PEGS], 1);
    for (who, what, points) in [(me, all[GUN], 0.0), (me, all[GUN], -5.0), (me, all[GUN], f32::NAN), (me, all[PEGS], 500.0), (me, g.f(id::COAL), 500.0), (me, all[COAT], 500.0), (potter, all[GUN], 500.0)] {
        assert_eq!((p.wear_out(who, what, points), p.worn_rows(), p.condition_of(me, all[GUN])), (0, 0, 1.0), "{who} {what} {points}");
    }
    let other = all[GUN + 4];
    p.give(me, other, 1);
    p.use_item(other);
    assert_eq!(p.wear_out(me, all[GUN], 80.0), BROKEN);
    assert!(p.worn(me, other) && !p.worn(me, all[GUN]), "the one that is in the hand stays there");
    // A hit through which nothing came wears nothing, nor one where nothing covers.
    p.give(me, all[HELMET], 1);
    p.use_item(all[HELMET]);
    for (through, covers) in [(0.0, 1), (-3.0, 1), (100.0, 2), (100.0, 0)] { assert_eq!((p.armour_struck(me, through, 14.0, covers), p.condition_of(me, all[HELMET])), (0, 1.0)) }
    // Somebody else's helmet is not mine.
    p.give(potter, all[HELMET], 1);
    p.armour_struck(me, 100.0, 14.0, 1);
    assert!(p.condition_of(me, all[HELMET]) < 1.0 && p.condition_of(potter, all[HELMET]) == 1.0);
}
