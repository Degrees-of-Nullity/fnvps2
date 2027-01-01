//! The five levels of difficulty (docs/invariants.md, 24.7), in the yard of Kilnlight.

use kilnlight::rats::more::{BOMB, PEG_GUN, POKER, RATS, RAT_KIND};
use kilnlight::{aim, tale};
use playcheck::aimed::Limbs;
use playcheck::playing::{errands, Files, Input, Playing, CIRCLE, CROSS, DOWN, LEFT, RIGHT, START};
use story::small::id;
use story::Form;

const PICTURE: f32 = 1.0 / 30.0;
const HEALTH: i32 = 16;
/// What the player deals and bears, from very easy to very hard: NVForever's rows (`fnv-game/src/difficulty.rs`).
const DEALS: [f32; 5] = [2.0, 1.5, 1.0, 0.75, 0.5];
const BEARS: [f32; 5] = [0.5, 0.75, 1.0, 1.5, 2.0];

struct Set {
    files: Files,
    story: story::Story,
}
fn set() -> Set {
    let mut t = tale::make();
    let rat = t.story.known_form(RAT_KIND).unwrap();
    t.story.persons.iter_mut().find(|p| p.form == rat).unwrap().health = 20_000;
    let bytes = aim::table().behind(t.story.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// The same game to the last bit, but for the level.
    fn yard(&self, level: u8) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while press(&mut p, 0).room == 0 {}
        rest(&mut p, 30);
        p.set_value(HEALTH, 100_000.0);
        p.level(Some(level));
        press(&mut p, 0);
        p
    }
}
fn press(p: &mut Playing, pressed: u16) -> playcheck::playing::State {
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap()
}
fn rest(p: &mut Playing, pictures: i32) {
    for _ in 0..pictures {
        press(p, 0);
    }
}
fn health(p: &Playing, me: Form, who: Form) -> f32 {
    if who == me { p.fight().health } else { p.enemy(who).1 }
}

/// 24.7: what the player deals and what they bear is multiplied once, a hit, a blast and what a limb takes of them alike; the harm that others do each other is not touched.
#[test]
fn each_harm_is_multiplied_once() {
    let set = set();
    let (me, gun, poker, bomb) = (set.f(id::ME), set.f(PEG_GUN), set.f(POKER), set.f(BOMB));
    let [rat, other, _] = RATS.map(|r| set.f(r));
    type Does = fn(&mut Playing, Form, Form, Form);
    let hit: Does = |p, by, who, with| p.strike_as(by, who, with);
    let blast: Does = |p, by, who, with| {
        let at = if p.walker(who).is_some() { p.walker(who).unwrap().0 } else { p.state().feet };
        p.burst(with, by, [at[0], at[1], at[2] + 10.0]);
    };
    for (what, does, with, by, who, times) in [
        ("shot by the player", hit, gun, me, rat, DEALS), ("blow by the player", hit, poker, me, rat, DEALS), ("blast of the player's", blast, bomb, me, rat, DEALS),
        ("shot at the player", hit, gun, rat, me, BEARS), ("blow at the player", hit, poker, rat, me, BEARS), ("blast at the player", blast, bomb, rat, me, BEARS),
        ("the player's own blast", blast, bomb, me, me, BEARS), ("shot among others", hit, gun, other, rat, [1.0; 5]), ("blast among others", blast, bomb, other, rat, [1.0; 5]),
    ] {
        let lost = [0, 1, 2, 3, 4].map(|level| {
            let mut p = set.yard(level);
            let had = health(&p, me, who);
            let limbs = |p: &mut Playing| (25..31).map(|l| 100.0 - Limbs(p, who).value(l)).sum::<f32>();
            let whole = limbs(&mut p);
            does(&mut p, by, who, with);
            (had - health(&p, me, who), limbs(&mut p) - whole)
        });
        println!("{what}: {lost:?}");
        assert!(lost[2].0 > 1.0, "{what} does nothing");
        for (level, l) in lost.iter().enumerate() {
            assert!((l.0 - lost[2].0 * times[level]).abs() < 0.02 * lost[2].0, "{what}, level {level}: {} of {}", l.0, lost[2].0);
        }
        assert!(lost[2].1 == 0.0 || (lost[0].1 > lost[2].1) == (times[0] > 1.0), "{what}: the limbs {lost:?}");
    }
}

/// 24.7: a fall is borne like everything else by the player; whoever else falls is hurt as at every level.
#[test]
fn a_fall_is_borne_by_the_level() {
    let set = set();
    let rat = set.f(RATS[0]);
    let lost = [0, 1, 2, 3, 4].map(|level| {
        let mut p = set.yard(level);
        RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        let had = p.enemy(rat).1;
        p.drop_from(rat, [-300.0, 100.0, 640.0]);
        rest(&mut p, 48);
        let others = had - p.enemy(rat).1;
        p.kill(rat);
        let had = p.fight().health;
        p.put([300.0, -200.0, 700.0]);
        rest(&mut p, 48);
        (had - p.fight().health, others)
    });
    println!("{lost:?}");
    for (l, times) in lost.iter().zip(BEARS) {
        assert!((l.0 - lost[2].0 * times).abs() < 0.5 && lost[2].0 > 20.0 && (l.1 - lost[2].1).abs() < 0.1 && lost[2].1 > 5.0, "{lost:?}");
    }
}

/// 24.7: from the options at any time, it stops at both ends, and the next hit knows it; scripts are told it. A new game has the usual one, and so has a save from before.
#[test]
fn the_level_is_chosen_in_the_options_and_kept() {
    const STORY: u32 = 7;
    let set = set();
    let mut p = set.yard(2);
    let tap = |p: &mut Playing, b: u16| (0..12).for_each(|i| _ = press(p, if i == 0 { b } else { 0 }));
    let mut fresh = Playing::new(&set.files, &errands(tale::ERRANDS), None);
    assert_eq!((fresh.level(None), fresh.asks_level()), (2, 2));
    for b in [START, DOWN, CROSS].into_iter().chain([DOWN; 9]) {
        tap(&mut p, b);
    }
    let mut seen = vec![p.level(None)];
    for b in [RIGHT, RIGHT, RIGHT, LEFT, LEFT, LEFT, LEFT, LEFT, RIGHT] {
        tap(&mut p, b);
        seen.push(p.level(None));
    }
    assert_eq!(seen, [2, 3, 4, 4, 3, 2, 1, 0, 0, 1]);
    for b in [CIRCLE, CIRCLE] {
        tap(&mut p, b);
    }
    assert_eq!((p.state().page, p.asks_level()), (0, 1));

    RATS.iter().for_each(|&r| p.kill(set.f(r)));
    assert!((0..300).any(|_| { press(&mut p, 0); p.save(STORY).is_some() }));
    let save = p.save(STORY).unwrap();
    p.level(Some(4));
    p.take(&save, STORY);
    rest(&mut p, 2);
    assert_eq!((p.level(None), p.asks_level()), (1, 1), "a save brings its own");
    for wrong in [0, 6, 255] {
        let mut old = save.clone();
        old[59] = wrong; // SaveHeader::zero[5]
        let mut sum = !0u32;
        for b in &old[12..] {
            sum ^= u32::from(*b);
            (0..8).for_each(|_| sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 });
        }
        old[8..12].copy_from_slice(&(!sum).to_le_bytes());
        p.level(Some(4));
        p.take(&old, STORY);
        rest(&mut p, 2);
        assert_eq!(p.level(None), 2, "{wrong}");
    }
}

/// 24.7: whoever dies comes back at the level that they had chosen.
#[test]
fn death_does_not_change_the_level() {
    let set = set();
    let mut p = set.yard(3);
    p.set_value(HEALTH, 100.0);
    p.keep();
    RATS.iter().for_each(|&r| p.kill(set.f(r)));
    rest(&mut p, 60);
    p.hurt(10_000.0);
    rest(&mut p, 400);
    assert_eq!((p.deaths(), p.level(None), p.asks_level()), (1, 3, 3));
}
