//! Who has a body when there are more people than bodies: laws N1 to N9 of proofs/tla/Bodies.tla on the engine itself. Sixteen people stand about in
//! the yard and eleven can be there. By chance they are hurt, die, fight, are switched off and on, the player is elsewhere, goes in and out, saves and loads.

use kilnlight::tale::{self, more};
use playcheck::playing::{errands, Files, Input, Playing};
use room::{Collision, Room};
use story::small::id;
use story::Form;
use std::collections::BTreeMap;

const PICTURE: f32 = 1.0 / 30.0;
const MANY: u32 = 16;
const BODIES: usize = 11;
/// After so many pictures it has been looked anew who is near.
const LOOKED: u32 = 33;

struct Crowd {
    files: Files,
    who: Vec<Form>,
    yard: Form,
    hall: Form,
}

fn crowd() -> Crowd {
    crowd_on(None, &|i| [-390.0 + 260.0 * (i % 4) as f32, -290.0 + 190.0 * (i / 4) as f32, 0.0])
}
fn crowd_on(ground: Option<Collision>, at: &dyn Fn(usize) -> [f32; 3]) -> Crowd {
    let mut t = tale::make();
    let s = &mut t.story;
    let [potter, yard, hall] = [id::POTTER, id::YARD, id::HALL].map(|i| s.known_form(i).unwrap());
    let her = *s.placed.iter().find(|p| p.form == potter).unwrap();
    let base = *s.persons.iter().find(|p| p.form == her.base).unwrap();
    let kind = s.define(9000, story::Kind::Person, s.persons.len());
    s.persons.push(story::Person { form: kind, packages: 0, factions: 0, items: 0, flags: base.flags & !2, health: 1000, ..base });
    let who = (0..MANY)
        .map(|i| {
            let form = s.define(9001 + i, story::Kind::Placed, s.placed.len());
            s.placed.push(story::Placed { form, base: kind, place: yard, instance: story::NO_INSTANCE, at: at(i as usize), flags: 0, ..her });
            form
        })
        .collect();
    if let Some(g) = ground { t.rooms[1].collision = g }
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Crowd { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), who, yard, hall }
}

fn wait(p: &mut Playing, pictures: u32) {
    for _ in 0..pictures {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
}
fn in_the_yard(c: &Crowd) -> Playing<'_> {
    let list = errands(&[(1, more::DOOR, 0)]);
    let mut p = Playing::new(&c.files, &list, None);
    while p.state().errand < 1 || p.state().room != 1 {
        p.step(None, PICTURE).unwrap();
    }
    p.set_value(16, 1e6);
    wait(&mut p, LOOKED);
    p
}

/// What can be told of one of them from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
struct One {
    there: bool,
    lies: bool,
    health: f32,
    on: bool,
    fights: bool,
    /// Certainly on the screen, but for walls; and certainly not.
    seen: bool,
    unseen: bool,
}
type Now = BTreeMap<Form, One>;

/// How it looks from a place `behind` the player, within an angle: less or more than the engine takes.
fn before(p: &Playing, at: [f32; 3], behind: f32, wide: f32) -> bool {
    let s = p.state();
    let (ax, ay) = (s.yaw.cos(), s.yaw.sin());
    let (dx, dy) = (at[0] - s.feet[0] + ax * behind, at[1] - s.feet[1] + ay * behind);
    dx * ax + dy * ay > wide * dx.hypot(dy)
}

fn now(p: &Playing, c: &Crowd) -> Now {
    let there = p.walkers();
    let one = |f: &Form| {
        let w = there.iter().find(|w| w.0 == *f);
        let at = w.map_or_else(|| p.place(*f), |w| w.1);
        let (enemy, health) = p.enemy(*f);
        (*f, One { there: w.is_some(), lies: w.is_some_and(|w| w.5 > 0.9), health, on: p.visible(*f), fights: enemy != 0 && health > 0.0, seen: before(p, at, 200.0, 0.8), unseen: !before(p, at, 420.0, 0.5) })
    };
    c.who.iter().map(one).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event { Nothing, Moved, Wounded, Killed, Fights, Off(Form), On, Door, Loaded }

struct Random(u64);
impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % u64::from(n)) as u32
    }
}

/// `look` is shown every picture: the one before and this one, what happened between them, pictures since something last did, and what was so when it was saved.
fn by_chance(mut look: impl FnMut(&Playing, &Now, &Now, Event, u32, &Now)) {
    let c = crowd();
    for seed in 1..=6u64 {
        let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut p = in_the_yard(&c);
        let (mut was, mut since) = (now(&p, &c), 0);
        let (mut saved, mut save) = (was.clone(), None);
        for _ in 0..120 {
            let who = c.who[r.below(MANY) as usize];
            let event = match r.below(14) {
                0..=3 => {
                    p.put([r.below(800) as f32 - 400.0, r.below(600) as f32 - 300.0, 0.0]);
                    Event::Moved
                }
                4 | 5 => { p.wound(who, 60.0); Event::Wounded }
                6 if was.values().filter(|o| o.health <= 0.0).count() < 6 => { p.kill(who); Event::Killed }
                7 => { p.enemies(who); Event::Fights }
                8 => { p.show(who, false); Event::Off(who) }
                9 | 10 => { p.show(who, true); Event::On }
                11 => {
                    // Out and in again; meanwhile nobody of the yard is there.
                    assert!(p.go(c.hall));
                    wait(&mut p, 10);
                    assert!(now(&p, &c).values().all(|o| !o.there), "the yard's people are in the hall");
                    assert!(p.go(c.yard));
                    Event::Door
                }
                12 => {
                    if let Some(s) = p.save(1) { (save, saved) = (Some(s), now(&p, &c)) }
                    Event::Nothing
                }
                _ => match &save {
                    Some(s) => { p.take(s, 1); Event::Loaded }
                    None => Event::Nothing,
                },
            };
            if event != Event::Nothing { since = 0 }
            for i in 0..[1, 7, 40, 75][r.below(4) as usize] {
                wait(&mut p, 1);
                since += 1;
                let is = now(&p, &c);
                look(&p, &was, &is, if i == 0 { event } else { Event::Nothing }, since, &saved);
                was = is;
            }
        }
    }
}

#[test]
fn n1_nobody_is_there_twice() {
    let mut full = 0;
    by_chance(|p, _, _, _, _, _| {
        let mut all: Vec<Form> = p.walkers().iter().map(|w| w.0).collect();
        full += u32::from(all.len() == BODIES);
        all.sort_unstable();
        assert!(all.windows(2).all(|w| w[0] != w[1]), "{all:?}");
    });
    assert!(full > 2000, "{full}: the test sees too little");
}

#[test]
fn n2_nobody_who_is_dead_comes_back_alive() {
    let (mut came, mut lay) = (0, 0);
    by_chance(|_, was, is, event, since, saved| {
        for (f, o) in is {
            if o.health <= 0.0 && o.there && since > 60 {
                assert!(o.lies, "{f} is dead and has got up");
                lay += 1;
            }
            if event != Event::Loaded { assert!(was[f].health > 0.0 || o.health <= 0.0, "{f} lives again") }
            if event == Event::Loaded { assert_eq!(o.health > 0.0, saved[f].health > 0.0, "{f}") }
            if o.health <= 0.0 && o.there && !was[f].there {
                assert!(o.lies, "{f} comes back on its feet, dead");
                came += 1;
            }
        }
    });
    assert!(came > 10 && lay > 100, "{came} {lay}: the test sees too little");
}

#[test]
fn n3_nobody_disappears_while_seen() {
    let (mut watched, mut loads) = (0, 0);
    by_chance(|_, was, is, event, _, saved| {
        for (f, o) in is {
            match event {
                Event::Loaded => { assert!(!saved[f].there || o.there, "{f} was there when it was saved"); loads += 1 }
                Event::Door => {}
                Event::Off(who) if who == *f => {}
                // The player is suddenly elsewhere, in this test: what was seen from there does not count, what is seen from here does.
                _ if was[f].there && o.seen && (was[f].seen || event == Event::Moved) && o.on => { assert!(o.there, "{f} is gone: {:?}, {o:?}", was[f]); watched += 1 }
                _ => {}
            }
        }
    });
    assert!(watched > 10_000 && loads > 100, "{watched} {loads}: the test sees too little");
}

#[test]
fn n4_hurt_stays_hurt() {
    let mut hurt = 0;
    by_chance(|_, was, is, event, _, saved| {
        for (f, o) in is {
            if event == Event::Loaded { assert_eq!(o.health, saved[f].health, "{f}") } else { assert!(o.health <= was[f].health, "{f}: {} and was {}", o.health, was[f].health) }
            hurt += u32::from(o.health < 1000.0 && o.there != was[f].there);
        }
    });
    assert!(hurt > 20, "{hurt}: the test sees too little");
}

#[test]
fn n5_who_fights_has_a_body() {
    let mut fight = 0;
    by_chance(|_, _, is, _, since, _| {
        if since < LOOKED { return }
        for (f, _) in is.iter().filter(|o| o.1.fights && o.1.on) {
            fight += 1;
            let idle = is.iter().find(|o| o.1.there && o.1.unseen && !o.1.fights);
            assert!(is[f].there || idle.is_none(), "{f} fights and has none, but {idle:?}");
        }
    });
    assert!(fight > 1000, "{fight}: the test sees too little");
}

#[test]
fn n6_a_body_given_back_is_free() {
    let mut off = 0;
    by_chance(|p, _, is, _, since, _| {
        if since < LOOKED { return }
        let here = p.walkers().len();
        assert!(is.values().all(|o| o.on || !o.there), "somebody switched off keeps a body");
        assert!(here == BODIES || is.values().all(|o| o.there || !o.on), "{here} there, and somebody waits: {is:?}");
        off += u32::from(is.values().any(|o| !o.on));
    });
    assert!(off > 1000, "{off}: the test sees too little");
}

#[test]
fn n7_whoever_stays_near_gets_one_at_last() {
    let c = crowd();
    let mut p = in_the_yard(&c);
    let mut waited = 0;
    for _ in 0..3 {
        for &f in &c.who {
            let there = now(&p, &c)[&f].there;
            let at = p.place(f);
            p.put([at[0] + 45.0, at[1], 0.0]);
            // Everybody else is out of sight now and then.
            let mut turns = 0;
            while !now(&p, &c)[&f].there && turns < 30 * 12 {
                p.step(Some(&Input { look: [0.6, 0.0], ..Default::default() }), PICTURE).unwrap();
                turns += 1;
            }
            waited += u32::from(!there);
            assert!(turns < 30 * 12, "{f} is next to the player and gets none");
        }
    }
    assert!(waited > 5, "{waited}: the test sees too little");
}

/// Open ground for thousands of units around, and everybody stands where `at` says: so far ahead of the player who has just come, and so far to the left.
fn open_ground(at: impl Fn(usize) -> [f32; 2]) -> (Crowd, impl Fn([f32; 2]) -> [f32; 3]) {
    let c = crowd();
    let s = in_the_yard(&c).state();
    let (sin, cos) = s.yaw.sin_cos();
    let place = move |[ahead, left]: [f32; 2]| [s.feet[0] + ahead * cos - left * sin, s.feet[1] + ahead * sin + left * cos, 0.0];
    let floor: Vec<_> = (0..1600)
        .flat_map(|i| {
            let [x, y] = [(i % 40) as f32 * 400.0 - 8000.0, (i / 40) as f32 * 400.0 - 8000.0];
            let [a, b, c, d] = [[x, y, 0.0], [x + 400.0, y, 0.0], [x + 400.0, y + 400.0, 0.0], [x, y + 400.0, 0.0]];
            [[a, b, c], [a, c, d]]
        })
        .collect();
    let places: Vec<_> = (0..MANY as usize).map(|i| place(at(i))).collect();
    (crowd_on(Some(Collision::build(&floor).unwrap()), &|i| places[i]), place)
}
/// The player looks the same way all the time.
fn stares(p: &mut Playing, pictures: u32) {
    let yaw = p.state().yaw;
    wait(p, pictures);
    assert!((p.state().yaw - yaw).abs() < 0.01);
}

#[test]
fn n8_who_fights_gets_a_body_though_nobody_looks_away() {
    // Eleven stand about in front of the player, too far to be near; whoever attacks comes from farther away, from before or from behind.
    for from in [[5600.0, 0.0], [-5600.0, 0.0]] {
        let (c, _) = open_ground(|i| if i < BODIES { [2700.0 + 90.0 * i as f32, 200.0 * i as f32 - 1000.0] } else { [from[0], 100.0 * i as f32] });
        let mut p = in_the_yard(&c);
        let who = c.who[BODIES + 1];
        let there = |p: &Playing| p.walkers().iter().any(|w| w.0 == who);
        assert!(p.walkers().len() == BODIES && !there(&p), "the test needs all bodies lent");
        p.enemies(who);
        stares(&mut p, 2 * LOOKED);
        assert!(there(&p), "from {from:?}: it fights, and stands there without a body as long as the player looks this way");
    }
}

#[test]
fn n9_who_comes_near_in_front_has_a_body_before() {
    // Eleven are nearer all the time, behind the player's back. Then the same with eleven in front, who are far.
    for idle in [[-300.0, 0.0], [4200.0, 0.0]] {
        let (c, place) = open_ground(|i| if i < BODIES { [idle[0] - 20.0 * i as f32, 120.0 * i as f32 - 600.0] } else { [-7000.0, 100.0 * i as f32] });
        let mut p = in_the_yard(&c);
        assert_eq!(p.walkers().len(), BODIES);
        let (who, mut far) = (c.who[BODIES], 6500.0);
        let mut first = 0.0;
        while far > 600.0 {
            far -= 300.0 * PICTURE; // nobody runs faster
            p.moves(who, place([far, 0.0]));
            stares(&mut p, 1);
            let there = p.walkers().iter().any(|w| w.0 == who);
            assert!(there || far > 2500.0, "{far:.0} units before the player, and has no body");
            if there && first == 0.0 { first = far }
            assert!(there || first == 0.0, "it had a body from {first:.0} on, and has none at {far:.0}");
        }
        assert!(first > 3000.0, "it appears {first:.0} units before the player");
    }
}
