//! What must hold while people fight (docs/invariants.md, 11.4 to 11.14), in the yard of Kilnlight with its three rats.

mod walls;

use kilnlight::rats::more::{BREAD, HANDS, HUNT, PEGS, PEG_GUN, QUIET, RATS, RAT_KIND, SLY};
use kilnlight::tale;
use playcheck::playing::{errands, Files, Input, Playing, State, CIRCLE, CROSS, L1, L3, LEFT, R1, R2, RIGHT, SELECT, SQUARE, TRIANGLE, UP};
use story::small::id;

const PICTURE: f32 = 1.0 / 29.97;
/// GIVES_UP of `runtime/play/battle.h`, the time until everybody has had a thought, and a moment.
const GIVES_UP: f32 = 14.0 + 16.0 * PICTURE + 1.0;

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}

struct Set {
    files: Files,
    story: story::Story,
    walls: Vec<[[f32; 3]; 3]>,
}
fn set() -> Set {
    set_with(&[])
}
/// With more solids in the yard.
fn set_with(more: &[[[f32; 3]; 3]]) -> Set {
    set_of(tale::make(), more)
}
fn set_of(mut t: tale::Tale, more: &[[[f32; 3]; 3]]) -> Set {
    let mut solid = t.rooms[1].collision.triangles.clone();
    solid.extend(more);
    t.rooms[1].collision = room::Collision::build(&solid).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let walls = t.rooms[1].collision.triangles.clone();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story, walls }
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
    /// Plays to where the rats are awake and the player has just come into the yard.
    fn yard(&self, list: &[u8]) -> Playing<'_> {
        let mut p = Playing::new(&self.files, list, None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p
    }
    fn rats(&self, p: &Playing) -> [(i32, f32); 3] {
        RATS.map(|r| p.enemy(self.f(r)))
    }
}

fn towards(s: &State, x: f32, y: f32) -> [f32; 2] {
    let a = (y - s.feet[1]).atan2(x - s.feet[0]) - s.yaw;
    [-a.sin(), a.cos()]
}

/// 11.4: rounds never below none, and never more in the gun than there are. 11.5: nobody fights who is dead, the dead fight nobody.
/// 11.7: who dies comes back alive.
#[test]
fn a_fight_with_any_input_keeps_the_laws() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let (me, pegs) = (set.f(id::ME), set.f(PEGS));
    let (mut shots, mut deaths, mut dead_rats, mut empty, mut fought) = (0, 0, 0, 0, 0);
    for seed in 0..64u64 {
        let mut r = seed * 6151 + 3;
        let mut p = set.yard(&list);
        p.choose(0);
        p.quick().aid = set.f(kilnlight::rats::more::BREAD);
        let mut input = Input::default();
        let (mut had, mut died, mut dead_for) = (p.count(me, pegs), 0, 0);
        for i in 0..5000 {
            if i % 20 == 0 {
                let s = p.state();
                let target = p.walker(set.f(RATS[(random(&mut r) * 3.0) as usize]));
                // Every other time at a rat, or it would seldom hit one.
                input.walk = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 1.6 - 0.8];
                input.look = match target {
                    Some((at, ..)) if random(&mut r) < 0.6 => {
                        let a = (at[1] - s.feet[1]).atan2(at[0] - s.feet[0]) - s.yaw;
                        [(-a.sin() * 1.2).clamp(-1.0, 1.0), ((-0.25 - s.pitch) * 2.0).clamp(-1.0, 1.0)]
                    }
                    _ => [random(&mut r) * 1.6 - 0.8, random(&mut r) * 0.6 - 0.3],
                };
                input.held = [SQUARE, L1, L1 | R1, R1, 0, 0][(random(&mut r) * 6.0) as usize];
            }
            input.pressed = if random(&mut r) < 0.08 { [R1, SQUARE, UP, LEFT, RIGHT, CROSS, R1, R1, R2][(random(&mut r) * 9.0) as usize] } else { 0 };
            let s = p.step(Some(&Input { held: input.held | input.pressed, ..input }), if random(&mut r) < 0.02 { 0.2 } else { PICTURE }).unwrap();
            assert_eq!((s.lost, s.faults), (0, 0), "{s:?}");
            let (f, now) = (p.fight(), p.count(me, pegs));
// While a bag is open the gun waits.
            let gun = f.weapon == i32::from(set.f(PEG_GUN)) && s.page == 0;
            assert!(now >= 0 && f.loaded >= 0 && (!gun || f.loaded <= now), "seed {seed}, picture {i}: {now} pegs, {f:?}");
            // From a dead rat's bag one can take back what one put there.
            assert!(now <= had || s.page == 4 || (died < p.deaths() || died > 0) && now <= 30, "pegs from nowhere: {had}, then {now}");
            had = now;
            empty += i32::from(now == 0);
            died = p.deaths();
            // Pictures of the world: while a bag is open it stands still, and one can die in the picture that opens it.
            dead_for = if f.health <= 0.0 { dead_for + i32::from(s.page == 0) } else { 0 };
            assert!(dead_for < 80, "nobody stays dead: {f:?}");
            for (enemy, health) in set.rats(&p) {
                assert!(health > 0.0 || enemy == 0, "a dead rat fights {enemy}");
                // One thought for each: then they know.
                assert!(dead_for <= 17 || enemy == 0, "a rat still fights a dead player");
                fought += i32::from(enemy != 0);
            }
        }
        shots += p.fight().shots;
        deaths += died;
        dead_rats += set.rats(&p).iter().filter(|r| r.1 <= 0.0).count();
    }
    println!("{shots} shots, {deaths} deaths, {dead_rats} rats dead at the end, {empty} pictures without pegs, {fought} with a fight");
    assert!(shots > 500 && deaths > 5 && dead_rats > 20 && empty > 100 && fought > 10_000, "the test sees too little");
}

/// Presses a button and waits.
fn press(p: &mut Playing, pressed: u16, pictures: i32) -> playcheck::playing::Fight {
    for i in 0..pictures {
        let pressed = if i == 0 { pressed } else { 0 };
        p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
    }
    p.fight()
}
/// Changes weapons until the gun is in the hand, or something else is.
fn change(p: &mut Playing, gun: i32, to: bool) {
    p.choose(gun as story::Form);
    assert!((0..8).any(|_| (press(p, RIGHT, 40).weapon == gun) == to), "no other weapon");
}

/// Triangle is to jump, once for each press; and with a page open it is for the page.
#[test]
fn the_player_jumps() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let ground = p.state().feet[2];
    let mut top = |buttons: &[u16]| {
        let mut top = f32::MIN;
        for &pressed in buttons.iter().chain(&[0; 60]) {
            top = top.max(p.step(Some(&Input { pressed, held: TRIANGLE, ..Default::default() }), PICTURE).unwrap().feet[2] - ground);
        }
        (top, p.state().feet[2] - ground)
    };
    let (high, after) = top(&[TRIANGLE]);
    assert!(high > 61.0 && high < 61.7 && after == 0.0, "{high}, then {after}");
    assert_eq!(top(&[SELECT, 0, 0, TRIANGLE, 0, CIRCLE]), (0.0, 0.0));
    assert!(top(&[TRIANGLE, 0, 0, 0, TRIANGLE, 0, 0, 0, TRIANGLE]).0 < 61.7);
}

/// Kilnlight with one more perk, which does this: where, with weapons of which skills, how, by how much.
fn with_perk(does: &[(u8, u16, u8, f32)]) -> (Set, story::Form) {
    with_perk_and(does, |_| ())
}
fn with_perk_and(does: &[(u8, u16, u8, f32)], change: impl FnOnce(&mut story::Story)) -> (Set, story::Form) {
    let mut t = tale::make();
    let s = &mut t.story;
    let perk = s.define(9001, story::Kind::Perk, s.perks.len());
    s.perks.push(story::Perk { form: perk, ..Default::default() });
    s.odds.extend(does.iter().map(|&(point, skills, doing, number)| story::Odd { perk, point, doing, skills, number, ..Default::default() }));
    change(s);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story, walls: vec![] }, perk)
}

/// 21.1: a perk counts for the player's own hits, and the one for the armour for hits on the player.
#[test]
fn a_perk_counts_for_whom_it_should() {
    let (set, perk) = with_perk(&[(0, 0, 3, 2.0), (56, 0, 2, 3.0)]);
    let list = errands(tale::ERRANDS);
    let (me, rat, gun) = (set.f(id::ME), set.f(RATS[0]), set.f(PEG_GUN));
    let lost = |perks: bool, critical: f32| {
        let mut p = set.yard(&list);
        p.set_value(14, critical);
        if perks {
            p.give_perk(perk);
        }
        let (health, own) = (p.enemy(rat).1, p.fight().health);
        p.hits(rat, me, gun);
        let took = health - p.enemy(rat).1;
        p.hits(me, rat, gun);
        (took, own - p.fight().health)
    };
    let ((plain, own), (twice, less)) = (lost(false, 0.0), lost(true, 0.0));
    assert!(plain > 0.0 && (twice - 2.0 * plain).abs() < 0.01, "{plain}, then {twice}");
    assert!((own - less - 3.0).abs() < 0.01, "{own}, then {less}");
    let (sure, _) = lost(false, 100.0);
    assert!(sure > plain, "always critical: {sure}, not more than {plain}");
}

/// 21.9: a perk against one kind of creature counts against no other.
#[test]
fn a_perk_against_one_kind_of_creature() {
    let list = errands(tale::ERRANDS);
    let took = |kind: Option<i32>| {
        let (set, perk) = with_perk_and(&[(0, 0, 3, 2.0)], |s| {
            let rat = s.forms[s.known_form(RATS[0]).unwrap() as usize].index as usize;
            let base = s.forms[s.placed[rat].base as usize].index as usize;
            assert!(s.persons[base].flags & 4 != 0, "a rat is a creature");
            s.persons[base].flags |= 3 << 5;
            if let Some(kind) = kind {
                let whom = s.place(&story::Piece::new().int(kind).call("GetIsCreatureType", 1, false));
                s.odds.last_mut().unwrap().whom = whom;
            }
        });
        let (me, rat, gun) = (set.f(id::ME), set.f(RATS[0]), set.f(PEG_GUN));
        let mut p = set.yard(&list);
        p.set_value(14, 0.0);
        p.give_perk(perk);
        let health = p.enemy(rat).1;
        p.hits(rat, me, gun);
        health - p.enemy(rat).1
    };
    let (all, its, other) = (took(None), took(Some(3)), took(Some(2)));
    assert!(all > 0.0 && its == all && (other - all / 2.0).abs() < 0.01, "{all} {its} {other}");
}

/// 21.3: the same for blows.
#[test]
fn a_perk_makes_blows_come_faster() {
    let (set, quick) = with_perk(&[(43, 1 << 6, 3, 2.0)]);
    let list = errands(tale::ERRANDS);
    let poker = i32::from(set.f(kilnlight::rats::more::POKER));
    let blows = |perk: bool| {
        let mut p = set.yard(&list);
        p.choose(poker as story::Form);
        assert!((0..8).any(|_| p.fight().weapon == poker || press(&mut p, RIGHT, 40).weapon == poker), "no poker");
        if perk {
            p.give_perk(quick);
        }
        (0..300).filter(|_| {
            p.step(Some(&Input { held: R1, pressed: R1, ..Default::default() }), PICTURE).unwrap();
            p.happens().iter().any(|h| h.0 == 14 && h.2)
        }).count()
    };
    let (slow, fast) = (blows(false), blows(true));
    assert!(slow > 5 && (2 * slow).abs_diff(fast) < 4, "{slow}, then {fast}");
}

/// 21.3: agility says how fast one loads and draws, and a perk how fast one shoots: as many pictures as NVForever's rates make of it.
#[test]
fn quick_hands_load_draw_and_shoot_faster() {
    let (set, quick) = with_perk(&[(43, 1 << 9 | 1 << 6, 3, 2.0), (37, 0, 3, 1.25)]);
    let gun = set.f(PEG_GUN);
    let (loads, waits) = (set.story.weapons.iter().find(|w| w.item == gun).unwrap().reload, set.story.items.iter().find(|i| i.form == gun).unwrap().seconds);
    let list = errands(tale::ERRANDS);
    let mut draws = vec![];
    for agility in [1, 5, 10] {
        for perk in [false, true] {
            let mut p = set.yard(&list);
            if p.fight().weapon != i32::from(gun) {
                change(&mut p, gun.into(), true);
            }
            p.set_value(10, agility as f32);
            if perk {
                p.give_perk(quick);
            }
            press(&mut p, SQUARE, 200);
            let pictures = |p: &mut Playing, held: u16, until: &dyn Fn(playcheck::playing::Fight) -> bool| {
                (1..400).find(|i| {
                    p.step(Some(&Input { pressed: if *i == 1 { held } else { 0 }, held: if *i == 1 { held } else { 0 }, ..Default::default() }), PICTURE).unwrap();
                    until(p.fight())
                }).expect("it never came") as f32 * PICTURE
            };
            let rate = 0.5 + 0.1 * agility as f32;
            // Two shots right after each other.
            let shots = p.fight().shots;
            while p.fight().shots == shots {
                press(&mut p, R1, 1);
            }
            let mut between = 0;
            while p.fight().shots < shots + 2 {
                press(&mut p, R1, 1);
                between += 1;
                assert!(between < 100);
            }
            let theirs = waits / if perk { 2.0 } else { 1.0 };
            assert!((between as f32 * PICTURE - theirs).abs() < 3.0 * PICTURE, "agility {agility}, perk {perk}: {between} pictures between shots, {theirs} s");
            press(&mut p, 0, 30);
            let left = p.fight().loaded;
            let took = pictures(&mut p, SQUARE, &|f| f.loaded > left);
            let theirs = loads / rate / if perk { 1.25 } else { 1.0 };
            assert!((took - theirs).abs() < 3.0 * PICTURE, "agility {agility}, perk {perk}: {took} s to load, not {theirs}");
            // Put away, then a shot is asked for: it comes when the weapon is up.
            for i in 0..90 {
                p.step(Some(&Input { held: if i < 25 { SQUARE } else { 0 }, ..Default::default() }), PICTURE).unwrap();
            }
            assert_eq!(p.fight().out, 0);
            let shots = p.fight().shots;
            draws.push(((1..200).find(|_| { press(&mut p, R1, 1); p.fight().shots > shots }).expect("no shot") as f32 * PICTURE, rate));
        }
    }
    println!("{draws:?}");
    let once = draws[2].0;
    for (took, rate) in draws {
        assert!((took - once / rate).abs() < 3.0 * PICTURE, "{took} s to draw at {rate}, {once} at 1");
    }
}

/// 11.11: a weapon that is changed for another and back has as many rounds in it as before.
#[test]
fn a_change_of_weapons_loads_none() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let gun = i32::from(set.f(PEG_GUN));
    let mut f = p.fight();
    if f.weapon != gun {
        change(&mut p, gun, true);
    }
    press(&mut p, SQUARE, 90);
    for left in (1..5).rev() {
        while p.fight().loaded > left {
            f = press(&mut p, R1, 30);
        }
        assert_eq!(f.loaded, left, "{f:?}");
        change(&mut p, gun, false);
        change(&mut p, gun, true);
        let now = p.fight();
        assert_eq!((now.loaded, now.spare), (f.loaded, f.spare), "{now:?}");
    }
}

/// 11.11 and 12.3: a save knows what is in each weapon, in the hand or not.
#[test]
fn a_save_knows_what_is_in_each_weapon() {
    const STORY: u32 = 5;
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    RATS.iter().for_each(|r| p.kill(set.f(*r))); // nobody saves in a fight
    let gun = i32::from(set.f(PEG_GUN));
    if press(&mut p, 0, 90).weapon != gun {
        change(&mut p, gun, true);
    }
    press(&mut p, SQUARE, 90);
    let mut again = Playing::new(&set.files, &list, None);
    for left in (1..5).rev() {
        while p.fight().loaded > left {
            press(&mut p, R1, 30);
        }
        for away in [false, true] {
            if away {
                change(&mut p, gun, false);
            }
            let before = press(&mut p, 0, 60);
            let save = p.save(STORY).expect("a calm moment");
            again.take(&save, STORY);
            let after = press(&mut again, 0, 1);
            assert_eq!((after.weapon, after.loaded, after.spare, after.out), (before.weapon, before.loaded, before.spare, before.out), "{left} left, {away}");
            if away {
                change(&mut again, gun, true);
                assert_eq!(again.fight().loaded, left, "it was away, with {left} in it");
                change(&mut p, gun, true);
            }
        }
    }
}

/// Walks up to the rats until one attacks.
fn fight(set: &Set, p: &mut Playing) -> State {
    let me = i32::from(set.f(id::ME));
    for _ in 0..600 {
        let s = p.state();
        let s = p.step(Some(&Input { walk: towards(&s, 0.0, -250.0), ..Default::default() }), PICTURE).unwrap();
        if set.rats(p).iter().any(|r| r.0 == me) {
            return s;
        }
    }
    panic!("they do not come");
}

/// Rats that have a gun, or nothing but their teeth, and are more or less brave.
fn rats_with(gun: bool, confidence: u8) -> Set {
    let mut t = tale::make();
    let [kind, gun_form, pegs] = [RAT_KIND, PEG_GUN, PEGS].map(|i| t.story.known_form(i).unwrap());
    let (first_item, _) = t.story.links([gun_form, 1, pegs, 60]);
    let rat = t.story.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (rat.first_item, rat.items, rat.confidence) = (first_item, if gun { 2 } else { 0 }, confidence);
    t.story.weapons.iter_mut().find(|w| w.item == gun_form).unwrap().spread = 5.0; // or none would miss in so small a yard
    set_of(t, &[])
}

/// 11.18: who has a gun shoots with it, from where they stand and as fast as it can: so many shots, then it is loaded; some hit, some do not, and
/// nothing but a shot costs the player anything.
#[test]
fn who_has_a_gun_shoots() {
    const FIRES_THERE: u8 = 7;
    const RELOADS: u8 = 9;
    let set = rats_with(true, 4);
    let list = errands(tale::ERRANDS);
    let who = set.f(RATS[0]);
    let (mut shots, mut hits, mut reloads) = ([0; 2], [0; 2], 0);
    for (round, at) in [[-100.0, 0.0], [380.0, -250.0], [-250.0, 60.0], [380.0, -320.0]].into_iter().enumerate() {
        let mut p = set.yard(&list);
        RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        p.put([at[0], at[1], 0.0]);
        p.hits(who, set.f(id::ME), set.f(HANDS));
        let (mut time, mut last, mut in_it, mut loads) = (0.0f32, -9.0f32, 0, 0);
        while time < 60.0 && p.fight().health > 0.0 {
            let had = p.fight().health;
            let s = p.step(Some(&Input::default()), PICTURE).unwrap();
            time += PICTURE;
            let cues: Vec<u8> = p.happens().iter().filter(|h| !h.2).map(|h| h.0).collect();
            let lost = had - p.fight().health;
            if cues.contains(&RELOADS) {
                assert!(in_it == if loads == 0 { 0 } else { 6 }, "loads after {in_it} shots");
                (in_it, loads, last) = (0, loads + 1, time + 1.3 - 0.45);
            }
            if cues.contains(&FIRES_THERE) {
                assert!(time - last > 0.45 - 2.0 * PICTURE, "{} s after the last, {in_it} in this load", time - last);
                (in_it, last) = (in_it + 1, time);
                shots[round % 2] += 1;
                hits[round % 2] += i32::from(lost > 0.0);
                assert_eq!(p.foe(who).0, 2);
                let at = p.walker(who).unwrap().0;
                assert!((at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) > 200.0, "it need not come near");
            } else {
                assert!(lost <= 0.0, "{lost} for nothing");
            }
        }
        reloads += loads;
    }
    println!("{shots:?} shots from near and far, {hits:?} hit, {reloads} times loaded");
    assert!(shots.iter().all(|&s| s > 20) && reloads > 8);
    // Who shoots steps aside between shots and aims anew, so near by they miss, too, but less often than from afar.
    let share = [0, 1].map(|i| hits[i] as f32 / shots[i] as f32);
    assert!(share[0] > 0.35 && share[1] > 0.05 && share[1] < share[0] - 0.1, "{shots:?} {hits:?}");
}

/// 11.6: who strikes also gets at somebody who stands a step beside the map of the walking, as behind a counter that nobody drew it for.
#[test]
fn who_strikes_goes_on_where_the_map_ends() {
    const END: f32 = 20.0;
    let mut t = tale::make();
    let kind = t.story.known_form(RAT_KIND).unwrap();
    let rat = t.story.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (rat.items, rat.confidence, rat.reach) = (0, 4, 40);
    let begins = std::mem::replace(&mut t.rooms[1].spawn, [-100.0, 0.0, 0.0]);
    let mut map = playcheck::squares(&playcheck::Aligned::new(&t.rooms[1].write()));
    t.rooms[1].spawn = begins;
    let column = |x: usize| map.origin[0] + (x as f32 + 0.5) * map.side;
    let last = (0..map.across).rfind(|&x| column(x) < END).unwrap();
    for i in 0..map.links.len() {
        match i % map.across {
            x if x > last => (map.links[i], map.height[i]) = (0, None),
            x if x == last => map.links[i] &= !1,
            _ => {}
        }
    }
    t.casts[1] = story::with_ways(std::mem::take(&mut t.casts[1]), &map.map().bytes().unwrap());
    let set = set_of(t, &[]);
    let list = errands(tale::ERRANDS);
    let who = set.f(RATS[0]);
    for beside in [60.0, 100.0, 120.0, 140.0] {
        let mut p = set.yard(&list);
        RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        p.put([END + beside, 0.0, 0.0]);
        p.hits(who, set.f(id::ME), set.f(HANDS));
        let had = p.fight().health;
        for _ in 0..20 * 30 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
        assert!(p.fight().health < had, "{beside} beside the map: no blow in 20 s, the rat is at {:?}", p.walker(who).map(|w| w.0));
    }
}

/// 11.18: also at who runs round them at arm's length, or is pushed to and fro there: a step aside is a large turn from so near.
#[test]
fn who_has_a_gun_shoots_at_who_runs_round_them() {
    const FIRES_THERE: u8 = 7;
    let set = rats_with(true, 4);
    let list = errands(tale::ERRANDS);
    let who = set.f(RATS[0]);
    for (far, step, round) in [(35.0f32, 0.0f32, true), (35.0, 0.2, true), (35.0, 0.18, false), (45.0, 0.17, true)] {
        let mut p = set.yard(&list);
        RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        p.put([-100.0, 0.0, 0.0]);
        p.hits(who, set.f(id::ME), set.f(HANDS));
        let (mut turn, mut shots) = (0.0f32, 0);
        for i in 0..600 {
            turn = if round { turn + step } else { step * (i % 2) as f32 };
            let at = p.walker(who).unwrap().0;
            p.put([at[0] + far * turn.cos(), at[1] + far * turn.sin(), at[2]]);
            p.step(Some(&Input::default()), PICTURE).unwrap();
            shots += p.happens().iter().filter(|h| !h.2 && h.0 == FIRES_THERE).count();
        }
        assert!(shots >= 5, "{shots} shots in 20 s, {far} away, {step} each picture, round {round}");
    }
}

/// 11.19: a shot of somebody else meets the player where their body is, standing or crouching, unless something stands before; the uppermost part is
/// the head.
#[test]
fn a_shot_meets_the_player_where_they_stand() {
    /// PLAYER_HEIGHT and PLAYER_LOW of `runtime/core/player.h`.
    const TALL: [f64; 2] = [124.0, 77.0];
    let set = set();
    let list = errands(tale::ERRANDS);
    let me = set.f(id::ME);
    let by = set.f(RATS[0]);
    let (mut met, mut heads, mut missed, mut hidden, mut seed) = (0, 0, 0, 0, 91);
    for low in [false, true] {
        let mut p = set.yard(&list);
        RATS.iter().for_each(|&r| p.kill(set.f(r)));
        for i in 0..60 {
            p.step(Some(&Input { pressed: if low && i == 5 { L3 } else { 0 }, ..Default::default() }), PICTURE).unwrap();
        }
        assert_eq!(p.fight().low != 0, low);
        let s = p.state();
        for _ in 0..20_000 {
            let from = [random(&mut seed) * 940.0 - 470.0, random(&mut seed) * 740.0 - 370.0, 5.0 + random(&mut seed) * 170.0];
            let aim: [f32; 3] = std::array::from_fn(|k| s.feet[k] + if k == 2 { random(&mut seed) * 150.0 } else { random(&mut seed) * 60.0 - 30.0 });
            let to: [f32; 3] = std::array::from_fn(|k| aim[k] - from[k]);
            let long = to.iter().map(|v| v * v).sum::<f32>().sqrt();
            if long < 60.0 {
                continue;
            }
            let dir = to.map(|v| v / long);
            let (what, far, form) = p.strike(from, dir, 4000.0, by, 0.0);
            // Into the box and out again;
            let mut span = [0.0f64, 4000.0];
            for k in 0..3 {
                let (d, o, f) = (f64::from(dir[k]), f64::from(from[k]), f64::from(s.feet[k]));
                let (a, b) = if k == 2 { (f, f + TALL[usize::from(low)]) } else { (f - 15.0, f + 15.0) };
                let (a, b) = ((a - o) / d, (b - o) / d);
                span = [span[0].max(a.min(b)), span[1].min(a.max(b))];
            }
            let through = span[1] - span[0];
            if what == 3 && form == i32::from(me) {
                assert!(through > -0.05 && (f64::from(far) - span[0]).abs() < 0.05, "{far}, not {span:?}");
                met += 1;
                let up = from[2] + dir[2] * far - s.feet[2];
                let is = p.head(from, dir, by);
                assert!(is == (f64::from(up) > TALL[usize::from(low)] * 0.85) || (f64::from(up) - TALL[usize::from(low)] * 0.85).abs() < 0.1, "{up}: {is}");
                heads += i32::from(is);
            } else if through > 0.05 {
                assert!(f64::from(far) <= span[0] + 0.05, "went through the player at {}, to {what} at {far}", span[0]);
                hidden += 1;
            } else {
                missed += 1;
            }
        }
        // Not by themself.
        let up = [s.feet[0], s.feet[1], s.feet[2] - 5.0];
        assert!(p.strike([up[0] - 100.0, up[1], up[2] + 60.0], [1.0, 0.0, 0.0], 200.0, me, 0.0).2 != i32::from(me));
    }
    println!("{met} met the player, {heads} of them the head, {missed} went past, {hidden} ended before");
    assert!(met > 10_000 && heads > 500 && missed > 5_000 && hidden > 100);
}

/// 11.20: who was hurt flees when they are weaker than so much of the other, by health times what their weapon does; the brave never do.
#[test]
fn the_weaker_flee() {
    const LEAST: [f32; 5] = [1e6, 0.375, 0.1875, 0.0375, 0.0];
    let list = errands(tale::ERRANDS);
    let (mut fled, mut stood) = ([0; 5], [0; 5]);
    for gun in [false, true] {
        for confidence in 0..5u8 {
            let set = rats_with(gun, confidence);
            let [me, who, hands] = [id::ME, RATS[0], HANDS].map(|i| set.f(i));
            for mine in [200.0f32, 60.0, 20.0] {
                let mut p = set.yard(&list);
                RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
                for _ in 0..200 {
                    p.hits(who, me, hands);
                    let health = p.enemy(who).1;
                    if health <= 0.0 {
                        break;
                    }
                    let mut hit = false; // then the other's strength was not `mine` in every thought
                    for _ in 0..34 {
                        p.hurt(p.fight().health - mine);
                        p.step(Some(&Input::default()), PICTURE).unwrap();
                        hit |= (p.fight().health - mine).abs() > 0.01;
                    }
                    let (whom, _) = p.enemy(who);
                    if hit || whom != i32::from(me) || p.fight().weapon != i32::from(set.f(PEG_GUN)) {
                        continue;
                    }
                    // The gun does 14, their teeth 7.
                    let (his, yours) = (health * if gun { 14.0 } else { 7.0 }, mine * 14.0 * LEAST[usize::from(confidence)]);
                    if (his - yours).abs() < 0.05 * yours {
                        continue;
                    }
                    let flees = p.foe(who).0 == 4;
                    assert_eq!(flees, his < yours, "confidence {confidence}, gun {gun}: {health} against {mine}, {:?} {:?} {:?}", p.foe(who), p.enemy(who), p.fight());
                    (if flees { &mut fled } else { &mut stood })[usize::from(confidence)] += 1;
                }
            }
        }
    }
    println!("fled {fled:?}, stood {stood:?}");
    assert!(fled[0] > 0 && stood[0] == 0 && fled[4] == 0 && stood[4] > 0);
    assert!((1..4).all(|c| fled[c] > 0 && stood[c] > 0));
}

/// 11.6: whoever fights stops within some seconds when the other is gone, through a door or behind a gate.
#[test]
fn a_fight_ends_when_the_other_is_gone() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut left = 0;
    for wait in 0..12 {
        let mut p = set.yard(&list);
        let mut s = self::fight(&set, &mut p);
        for _ in 0..wait * 8 {
            s = p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        // Out by the door it came through.
        for i in 0..400 {
            let input = Input { walk: towards(&s, 474.0, 0.0), look: [(s.yaw.sin() * 3.0).clamp(-1.0, 1.0), -0.3 - s.pitch], pressed: if i % 10 == 9 { CROSS } else { 0 }, ..Default::default() };
            s = p.step(Some(&input), PICTURE).unwrap();
            if s.room == 0 {
                break;
            }
        }
        if s.room != 0 {
            continue; // they were quicker
        }
        left += 1;
        let mut time = 0.0;
        while set.rats(&p).iter().any(|r| r.0 != 0) {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            time += PICTURE;
            assert!(time < GIVES_UP, "still at it after {time} s");
        }
    }
    assert!(left > 8, "{left}");
}

/// 11.6 again: here the wall of the yard stands between.
#[test]
fn who_is_not_seen_is_given_up() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut longest = 0.0f32;
    for wait in 0..12 {
        let mut p = set.yard(&list);
        fight(&set, &mut p);
        for _ in 0..wait * 8 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let mut time = 0.0;
        while set.rats(&p).iter().any(|r| r.0 != 0) {
            p.put([-620.0, 0.0, 0.0]);
            p.step(Some(&Input::default()), PICTURE).unwrap();
            time += PICTURE;
            assert!(time < GIVES_UP, "still at it after {time} s");
        }
        longest = longest.max(time);
    }
    println!("at most {longest:.1} s");
    assert!(longest > 5.0, "they search before they give up");
}

/// 11.12: nobody looks through a closed door, and animals do not open one. In the coal shed, behind its gate.
#[test]
fn a_closed_door_hides_and_keeps_animals_out() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut near = 0;
    for wait in 0..8 {
        let mut p = set.yard(&list);
        fight(&set, &mut p);
        p.put([-290.0, 205.0, 0.0]);
        let mut s = p.state();
        // Shuts the gate, if it stands open: its leaf is to the left then, over the place beside.
        for i in 0..200 {
            let input = Input { look: [((s.yaw + 2.6).sin() * 2.0).clamp(-1.0, 1.0), (-0.3 - s.pitch).clamp(-1.0, 1.0)], pressed: if i % 40 == 39 && s.open > 0.9 { CROSS } else { 0 }, ..Default::default() };
            s = p.step(Some(&input), PICTURE).unwrap();
            if s.open == 0.0 && i > 40 {
                break;
            }
        }
        assert_eq!(s.open, 0.0, "the gate stays open: {s:?}");
        for _ in 0..wait * 5 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let inside = |p: &Playing, r: u32| p.walker(set.f(r)).is_some_and(|(at, ..)| at[1] > 165.0 && at[0] < -200.0);
        let began = RATS.map(|r| inside(&p, r));
        let mut time = 0.0;
        for i in 0..900 {
            s = p.step(Some(&Input::default()), PICTURE).unwrap();
            assert_eq!(s.open, 0.0, "somebody has opened it after {i} pictures");
            for (k, r) in RATS.into_iter().enumerate() {
                assert!(began[k] || !inside(&p, r), "a rat came through the gate");
                near += i32::from(p.walker(set.f(r)).is_some_and(|(at, ..)| (at[0] + 290.0).hypot(at[1] - 150.0) < 80.0));
            }
            if set.rats(&p).iter().zip(began).any(|(r, b)| r.0 != 0 && !b) {
                time += PICTURE;
            }
        }
        assert!(time < GIVES_UP, "seen through the gate for {time} s");
    }
    println!("{near} pictures of rats at the gate");
    assert!(near > 50, "none came near");
}

/// 11.13: the dead lie on the slope that is under them: no part of them is farther above or below it than on even ground.
#[test]
fn the_dead_lie_on_the_slope() {
    let list = errands(tale::ERRANDS);
    // Where the first rat is when the player comes, and there a board that rises by `x` and `y`.
    let lie = |[x, y]: [f32; 2]| {
        let (rat, middle) = ([-400.0f32, -250.0], 12.0);
        let corner = |a: f32, b: f32| [rat[0] + a, rat[1] + b, middle + a * x + b * y];
        let r = 70.0;
        let board = [[corner(-r, -r), corner(r, -r), corner(r, r)], [corner(-r, -r), corner(r, r), corner(-r, r)]];
        let set = set_with(&board);
        let who = set.f(RATS[0]);
        let mut p = Playing::new(&set.files, &list, None);
        while p.walker(who).is_none() {
            p.step(None, PICTURE).unwrap();
        }
        p.kill(who);
        for _ in 0..60 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let long = (1.0 + x * x + y * y).sqrt();
        let above = p.points(who).iter().map(|q| (q[2] - middle - (q[0] - rat[0]) * x - (q[1] - rat[1]) * y) / long).fold([f32::MAX, f32::MIN], |m, h| [m[0].min(h), m[1].max(h)]);
        println!("{x} {y}: {above:?}");
        above
    };
    let even = lie([0.0, 0.0]);
    assert!(even[1] - even[0] > 5.0, "{even:?}");
    for slope in [[0.4, 0.0], [-0.4, 0.0], [0.0, 0.5], [0.0, -0.5], [0.3, 0.3]] {
        let on = lie(slope);
        assert!((on[0] - even[0]).abs() < 1.0 && (on[1] - even[1]).abs() < 1.0, "{slope:?}: {on:?}, {even:?} on even ground");
    }
}

/// 11.14: a shot meets the skin that is seen, and nobody else: what is left out for speed would not have been met.
#[test]
fn a_shot_meets_the_skin_that_is_seen() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let me = set.f(id::ME);
    let (mut seed, mut met, mut near) = (5, 0, 0);
    for run in 0..6 {
        let mut p = set.yard(&list);
        fight(&set, &mut p);
        if run % 2 == 1 {
            p.kill(set.f(RATS[run / 2]));
        }
        for _ in 0..60 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let eye = p.state().eye;
            for k in 0..60 {
                let Some((at, ..)) = p.walker(set.f(RATS[k % 3])) else { continue };
                // Towards a rat, more or less; one in four from its side, where others stand behind.
                let from = if k % 4 == 0 { [at[0] + 300.0 * (random(&mut seed) - 0.5), at[1] + 200.0, 5.0 + 60.0 * random(&mut seed)] } else { eye };
                let mut d: [f32; 3] = std::array::from_fn(|a| at[a] + [0.0, 0.0, 12.0][a] + (random(&mut seed) - 0.5) * 60.0 - from[a]);
                let l = d.iter().map(|v| v * v).sum::<f32>().sqrt();
                d.iter_mut().for_each(|v| *v /= l);
                let (what, far, _) = p.strike(from, d, 4000.0, me, 0.0);
                match p.skins(from, d, me) {
                    Some(skin) if what == 3 => {
                        assert!((skin - far).abs() < 0.05, "{far}, but the nearest skin is at {skin}");
                        met += 1;
                    }
                    Some(skin) => {
                        assert!(skin > far - 0.05, "ends at {far} on {what}, but there is a skin at {skin}");
                        near += 1;
                    }
                    None => assert_ne!(what, 3, "nobody is there"),
                }
            }
        }
    }
    println!("{met} met somebody, {near} a wall before");
    assert!(met > 3000);
}

/// 11.8: a shot never goes through a wall: it ends at the first one or before, and who is hit is on this side of it.
#[test]
fn no_shot_goes_through_a_wall() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let me = set.f(id::ME);
    let mut met = [0; 4];
    let mut hidden = 0;
    let mut r = 11;
    for i in 0..60_000 {
        if i % 200 == 0 {
            for _ in 0..20 {
                p.step(Some(&Input::default()), PICTURE).unwrap();
            }
        }
        let from = [random(&mut r) * 940.0 - 470.0, random(&mut r) * 740.0 - 370.0, 5.0 + random(&mut r) * 140.0];
        // Half of them at somebody.
        let at = if i % 2 == 0 { p.walker(set.f(RATS[i / 2 % 3])).map(|w| w.0) } else { None };
        let any: [f32; 3] = std::array::from_fn(|_| random(&mut r));
        let to = at.map_or_else(|| any.map(|v| v - 0.5), |at| [at[0] - from[0], at[1] - from[1], at[2] + any[0] * 45.0 - from[2]]);
        let long = to.iter().map(|v: &f32| v * v).sum::<f32>().sqrt().max(1e-3);
        let dir = to.map(|v| v / long);
        let (what, far, _) = p.strike(from, dir, 3000.0, me, 3.0);
        let wall = walls::first_wall(&set.walls, from, dir);
        assert!(far <= wall + 0.6, "from {from:?} along {dir:?}: meets {what} after {far}, but there is a wall at {wall}");
        met[what as usize] += 1;
        hidden += i32::from(at.is_some() && wall < long - 60.0);
    }
    println!("{met:?}: nothing, the room, things, somebody; {hidden} times a wall stood before who was meant");
    assert!(met[1] > 10_000 && met[2] > 20 && met[3] > 3_000 && hidden > 1_000);
}

/// 11.10: a shot begins at the player's head and goes to what lies under the cross, also when the player is seen from behind.
#[test]
fn a_shot_goes_to_what_lies_under_the_cross() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let me = set.f(id::ME);
    let (mut walls, mut people, mut covered, mut near) = (0, 0, 0, 0);
    for seed in 0..12u64 {
        let mut r = seed * 977 + 5;
        let mut p = set.yard(&list);
        p.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
        let mut input = Input::default();
        for i in 0..1500 {
            if i % 25 == 0 {
                input.walk = [random(&mut r) * 2.0 - 1.0, random(&mut r) * 2.0 - 1.0];
                input.look = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 0.5 - 0.25];
            }
            let s = p.step(Some(&input), PICTURE).unwrap();
            if s.behind == 0 {
                continue; // the player died and is not back yet
            }
            let (from, dir) = p.line(3000.0);
            assert_eq!(from, s.head);
            let ahead = [s.yaw.cos() * s.pitch.cos(), s.yaw.sin() * s.pitch.cos(), s.pitch.sin()];
            let past: f32 = (0..3).map(|k| (s.head[k] - s.eye[k]) * ahead[k]).sum();
            let start: [f32; 3] = std::array::from_fn(|k| s.eye[k] + ahead[k] * past.max(0.0));
            let (what, far, who) = p.strike(start, ahead, 3000.0, me, 0.0);
            let point: [f32; 3] = std::array::from_fn(|k| start[k] + ahead[k] * far);
            let long = (0..3).map(|k| (point[k] - from[k]).powi(2)).sum::<f32>().sqrt();
            // How far the line passes by it.
            let along: f32 = (0..3).map(|k| (point[k] - from[k]) * dir[k]).sum();
            let aside = (0..3).map(|k| (point[k] - from[k] - dir[k] * along).powi(2)).sum::<f32>().sqrt();
            assert!(along > 0.0 && aside < 0.5, "seed {seed}, picture {i}: {aside} beside {what} at {point:?}: {s:?}");
            if what == 1 {
                let wall = walls::first_wall(&set.walls, start, ahead);
                assert!((far - wall).abs() < 1.0 || wall == f32::INFINITY || far < wall, "{far} but the wall is at {wall}");
                walls += 1;
            }
            let (met, at, whom) = p.strike(from, dir, 3000.0, me, 0.0);
            // Met is that, or something before it.
            assert!(at < long + 1.0 || what == 0, "seed {seed}, picture {i}: {met} at {at} is behind {what} at {long}");
            covered += i32::from(at < long - 1.0);
            near += i32::from(long < 60.0);
            if what == 3 {
                people += 1;
                assert!(at < long - 1.0 || whom == who, "seed {seed}, picture {i}: {whom} instead of {who}");
            }
        }
    }
    println!("{walls} times a wall under the cross, {people} times somebody; {covered} times something stood before it, {near} times it was nearer than 60");
    assert!(walls > 8_000 && people > 50 && covered > 20 && near > 20);
}

/// 11.9: the hunt is won by a player of code, and what the story comes to does not hang on the length of a picture.
#[test]
fn the_hunt_ends_the_same_at_any_speed() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let ends: Vec<_> = [PICTURE, PICTURE * 1.5, 1.0 / 60.0, 0.04].into_iter().map(|dt| {
        let mut p = Playing::new(&set.files, &list, None);
        while (p.state().errand as usize) < tale::ERRANDS.len() {
            let s = p.step(None, dt).unwrap();
            assert_eq!(s.failed, 0, "{s:?}");
        }
        (p.stage(set.f(HUNT)), p.digest(), p.fight().shots)
    }).collect();
    println!("{ends:?}");
    assert!(ends.iter().all(|e| (e.0, e.1) == (20, ends[0].1)));
}

/// Goes to the sly rat, who looks at the wall, and strikes it by hand. Returns the fight then, how far off the rat was when it began to fight (none:
/// not before it was struck), and the words that were on the screen.
fn creep(set: &Set, low: bool, dt: f32) -> (playcheck::playing::Fight, Option<f32>, Vec<i32>) {
    let begins = tale::ERRANDS.iter().position(|e| e.1 == QUIET).unwrap() + 1;
    let mut list = tale::ERRANDS[..begins].to_vec();
    if !low {
        list.push((15, 0, 0));
    }
    list.extend(&tale::ERRANDS[begins..begins + 2]);
    let list_bytes = errands(&list);
    let mut p = Playing::new(&set.files, &list_bytes, None);
    let (mut fought, mut words) = (None, vec![]);
    while (p.state().errand as usize) < list.len() {
        let s = p.step(None, dt).unwrap();
        assert_eq!(s.failed, 0, "{s:?}");
        let f = p.fight();
        if words.last() != Some(&f.known) {
            words.push(f.known);
        }
        if let Some((at, ..)) = p.walker(set.f(SLY)).filter(|_| fought.is_none() && f.hidden == 0 && p.enemy(set.f(SLY)).0 != 0) {
            fought = Some((at[0] - s.feet[0]).hypot(at[1] - s.feet[1]));
        }
    }
    (p.fight(), fought, words)
}
/// 11.16: a blow from hiding is one that somebody gets who does not know of the player, and who crouches; who comes upright is noticed on the way.
#[test]
fn who_creeps_up_from_behind_strikes_from_hiding() {
    let set = set();
    for dt in [PICTURE, 1.0 / 25.0, 1.0 / 60.0] {
        let (low, seen, words) = creep(&set, true, dt);
        println!("crouched: {low:?}, fought at {seen:?}, words {words:?}");
        assert!(low.low == 1 && low.hidden == 1 && seen.is_none(), "{low:?}, {seen:?}");
        assert!(words.contains(&1) && words.contains(&2), "alone, and then somebody is there: {words:?}");
        let (up, seen, words) = creep(&set, false, dt);
        println!("upright: {up:?}, fought at {seen:?}, words {words:?}");
        assert!(up.low == 0 && up.hidden == 0 && seen.is_some_and(|far| far > 150.0), "{up:?}, {seen:?}");
    }
}
/// 11.17: a body that crouches is slower, and stands up where it may.
#[test]
fn the_button_makes_the_player_crouch_and_stand() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let walk = |p: &mut Playing| {
        p.put([300.0, -200.0, 0.0]);
        let from = p.state();
        let on = towards(&from, -400.0, -200.0);
        for _ in 0..30 {
            p.step(Some(&Input { walk: on, ..Default::default() }), PICTURE).unwrap();
        }
        let to = p.state();
        ((to.feet[0] - from.feet[0]).hypot(to.feet[1] - from.feet[1]), to.eye[2] - to.feet[2])
    };
    let up = walk(&mut p);
    p.step(Some(&Input { pressed: L3, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.fight().low, 1);
    let low = walk(&mut p);
    p.step(Some(&Input { pressed: L3, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.fight().low, 0);
    println!("{up:?} upright, {low:?} crouched");
    assert!((low.0 / up.0 - 0.57).abs() < 0.03 && up.1 - low.1 > 40.0, "{up:?} {low:?}");
}

/// 21.21: who carries more than they can walks, as in NVForever: at 86.8 units a second, and what is over by less than one is not over.
#[test]
fn who_carries_too_much_walks() {
    /// `NOTE_HEAVY` of `runtime/play/menu_inner.h`.
    const HEAVY: f32 = 15.0;
    let set = set();
    let list = errands(tale::ERRANDS);
    for picture in [1.0 / 60.0, 1.0 / 25.0] {
        let mut p = set.yard(&list);
        RATS.iter().for_each(|&r| p.kill(set.f(r)));
        let (coal, bread) = (set.f(id::COAL), set.f(BREAD));
        let walk = |p: &mut Playing, ahead: f32| {
            for _ in 0..(0.7 / picture) as i32 {
                p.step(Some(&Input::default()), picture).unwrap();
            }
            p.put([300.0, -200.0, 0.0]);
            let from = p.state();
            let on = towards(&from, -400.0, -200.0).map(|v| v * ahead);
            let n = (1.0 / picture) as i32;
            for _ in 0..n {
                p.step(Some(&Input { walk: on, ..Default::default() }), picture).unwrap();
            }
            let to = p.state();
            (to.feet[0] - from.feet[0]).hypot(to.feet[1] - from.feet[1]) / (n as f32 * picture)
        };
        let runs = walk(&mut p, 1.0);
        let [now, most, _] = p.carried();
        p.give(coal, (most - now).floor() as i32);
        while p.carried()[0] < most + 0.5 {
            p.give(bread, 1);
        }
        assert!(p.carried()[0] < most + 1.0, "{:?} of {most}", p.carried());
        let nearly = walk(&mut p, 1.0);
        assert!((nearly - runs).abs() < 1.0, "{nearly} instead of {runs}");
        p.give(coal, 1);
        let mut told = 0;
        for _ in 0..(6.0 / picture) as i32 {
            let before = p.carried()[2];
            p.step(Some(&Input::default()), picture).unwrap();
            told += i32::from(p.carried()[2] == HEAVY && before != HEAVY);
        }
        let (walks, slowly) = (walk(&mut p, 1.0), walk(&mut p, 0.25));
        p.step(Some(&Input { pressed: L3, ..Default::default() }), picture).unwrap();
        let low = walk(&mut p, 1.0);
        p.step(Some(&Input { pressed: L3, ..Default::default() }), picture).unwrap();
        println!("{runs} units a second, {walks} with too much, {low} crouched, {slowly} with the stick a little");
        assert!((walks - 86.8).abs() < 1.0 && (low / walks - 0.57).abs() < 0.02 && (slowly - 0.25 * runs).abs() < 1.0);
        assert_eq!(told, 1, "it is said once, when it begins");
        p.give(coal, -1);
        assert!((walk(&mut p, 1.0) - runs).abs() < 1.0);
    }
}

/// 21.22: who falls deeper than 600 is hurt, the player and people, at any rate of pictures; who is put into the air is not, nor who comes back to a moment.
#[test]
fn who_falls_deep_is_hurt() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let rest = |p: &mut Playing, picture: f32, seconds: f32| (0..(seconds / picture) as i32).for_each(|_| { p.step(Some(&Input::default()), picture).unwrap(); });
    for picture in [1.0 / 60.0, 1.0 / 30.0, 1.0 / 25.0] {
        let mut p = set.yard(&list);
        RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        let rat = set.f(RATS[0]);
        let had = p.enemy(rat).1;
        p.drop_from(rat, [-300.0, 100.0, 640.0]);
        rest(&mut p, picture, 1.6);
        let lost = had - p.enemy(rat).1;
        assert!((lost - 11.1).abs() < 0.5, "a rat of {had} lost {lost}");
        p.kill(rat);
        for (deep, expected) in [(590.0, 0.0), (650.0, 16.0), (700.0, 50.3)] {
            let mut p = set.yard(&list);
            RATS.iter().for_each(|&r| p.kill(set.f(r)));
            let had = p.fight().health;
            p.put([300.0, -200.0, deep]);
            rest(&mut p, picture, 1.6);
            let lost = had - p.fight().health;
            println!("{deep} at {picture}: {lost} of {had}");
            assert!((lost - expected).abs() < 1.0 && p.state().feet[2] < 1.0, "{lost} instead of {expected}");
        }
        let had = p.fight().health;
        assert!(p.arrive(set.f(id::YARD), [300.0, -200.0, 900.0]));
        rest(&mut p, picture, 2.0);
        assert!(p.state().feet[2] < 1.0 && p.fight().health.to_bits() == had.to_bits(), "{:?}", p.fight().health);
        p.put([300.0, -200.0, 1000.0]);
        rest(&mut p, picture, 1.8);
        assert!(p.fight().health <= 0.0);
        rest(&mut p, picture, 10.0);
        assert!(p.deaths() == 1 && p.fight().health > 0.5 * had, "{} deaths, {:?}", p.deaths(), p.fight().health);
    }
}

/// 11.16 again, with a shot from right behind: it is from hiding only if the player crouches, and only if the rat does not fight them already.
#[test]
fn a_shot_from_hiding_needs_both() {
    let set = set();
    let begins = tale::ERRANDS.iter().position(|e| e.1 == QUIET).unwrap() + 1;
    for (low, known) in [(true, false), (false, false), (true, true)] {
        let mut list = tale::ERRANDS[..begins + 1].to_vec();
        if !low {
            list.push((15, 0, 0));
        }
        list.push((7, SLY, 0));
        let bytes = errands(&list);
        let mut p = Playing::new(&set.files, &bytes, None);
        while (p.state().errand as usize) < list.len() - 1 || p.state().room == 0 {
            p.step(None, PICTURE).unwrap();
        }
        let enemy = |p: &Playing| p.enemy(set.f(SLY)).0 != 0;
        if known {
            // Before its nose, until it turns on the player.
            while !enemy(&p) {
                p.put([-440.0, -200.0, 0.0]);
                p.step(Some(&Input::default()), PICTURE).unwrap();
            }
        } else {
            p.put([-330.0, -200.0, 0.0]);
        }
        let (hits, mut before) = (p.fight().hits, enemy(&p));
        while p.fight().hits == hits {
            before = enemy(&p);
            assert_eq!(p.step(None, PICTURE).unwrap().failed, 0);
        }
        println!("low {low}, known {known}: {:?}, it fought before: {before}", p.fight());
        assert_eq!((before, p.fight().hidden), (known, i32::from(low && !known)));
    }
}

/// Three people of clay who begin nothing: the first is hit and stands so to the player, the second fights them, the third is a mate of the player's or
/// fights the player, or is of the player's side (`sides`).
fn friends(attitude: u16, sides: bool) -> Set {
    use story::{Kind, Relation};
    let mut t = tale::make();
    let s = &mut t.story;
    let index = |s: &story::Story, f: story::Form| s.forms[f as usize].index as usize;
    let (me, rat) = (s.known_form(id::ME).unwrap(), s.known_form(RATS[0]).unwrap());
    let (me, rat) = (index(s, s.placed[index(s, me)].base), index(s, s.placed[index(s, rat)].base));
    let (his, theirs) = (s.define(910, Kind::Faction, 0), s.define(911, Kind::Faction, 1));
    s.persons[me].first_faction = s.links([his]).0;
    s.persons[me].factions = 1;
    s.relations = if attitude == 0 { vec![] } else { vec![Relation { a: theirs, b: his, attitude, zero: 0 }] };
    let (first_faction, _) = s.links([theirs, his]);
    for (i, r) in RATS.iter().enumerate() {
        let form = s.define(920 + i as u32, Kind::Person, s.persons.len());
        let kind = s.persons[rat];
        s.persons.push(story::Person { form, flags: 0, body: 1, health: 30_000, aggression: 0, assistance: 0, confidence: 4, items: 0, factions: u16::from(i == 0 || (sides && i == 2)), first_faction: first_faction + u16::from(i == 2), ..kind });
        let k = index(s, s.known_form(*r).unwrap());
        (s.placed[k].base, s.placed[k].at) = (form, [-300.0 + 60.0 * i as f32, 100.0, 0.0]);
    }
    set_of(t, &[])
}
#[derive(Clone, Copy, PartialEq)]
enum Fights {
    /// Nobody does.
    No,
    /// Who is hit fights somebody else, and nobody fights the player.
    Other,
    /// And somebody else fights the player.
    Both,
}
/// The third, a mate of the player's or not, hits the first, who fights somebody else, so many times by mistake, and then the player does. Whom they fight in the end.
fn after_others(set: &Set, is_mate: bool, first: i32, then: i32) -> i32 {
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let (who, other, mate, me, hands) = (set.f(RATS[0]), set.f(RATS[1]), set.f(RATS[2]), set.f(id::ME), set.f(HANDS));
    if is_mate {
        p.mate(mate);
    }
    p.hits(who, other, hands);
    for (by, times) in [(mate, first), (me, then)] {
        for _ in 0..times {
            p.hits(who, by, hands);
            if p.enemy(who).0 != i32::from(other) {
                return p.enemy(who).0;
            }
            for _ in 0..(0.6 / PICTURE).ceil() as i32 {
                p.set_value(16, 100_000.0);
                p.put([-200.0, 0.0, 0.0]);
                for (f, x) in [(who, -300.0), (other, -240.0), (mate, -180.0)] {
                    p.hold(f, [x, 100.0, 0.0]);
                }
                p.step(Some(&Input::default()), PICTURE).unwrap();
            }
        }
    }
    p.enemy(who).0
}
/// The first is hit by the player again and again, `at_once` times each. After which one they fight the player; 0: never.
fn turns(set: &Set, fights: Fights, apart: f32, at_once: i32, hits: i32) -> i32 {
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let (who, other, third, me, hands) = (set.f(RATS[0]), set.f(RATS[1]), set.f(RATS[2]), set.f(id::ME), set.f(HANDS));
    if fights != Fights::No {
        p.hits(who, other, hands);
    }
    if fights == Fights::Both {
        p.enemies(third);
    }
    let step = |p: &mut Playing| {
        p.set_value(16, 100_000.0);
        p.put([-200.0, 0.0, 0.0]);
        p.hold(who, [-300.0, 100.0, 0.0]);
        p.hold(other, [-240.0, 100.0, 0.0]);
        p.hold(third, [-180.0, 100.0, 0.0]);
        p.step(Some(&Input::default()), PICTURE).unwrap();
    };
    for _ in 0..5 {
        step(&mut p);
    }
    let first = p.enemy(who).0;
    assert_eq!(first, if fights == Fights::No { 0 } else { i32::from(other) });
    for i in 1..=hits {
        (0..at_once).for_each(|_| p.hits(who, me, hands));
        if p.enemy(who).0 == i32::from(me) {
            return i;
        }
        assert_eq!(p.enemy(who).0, first);
        for _ in 0..(apart / PICTURE).ceil() as i32 {
            step(&mut p);
        }
    }
    0
}

/// 11.39: so many hits by the player are let pass as the settings say, each at least so long after the one before, and not for ever. Kilnlight
/// has the numbers of `story::FRIENDS`: 10 s, 0.5 s; of a friend 3 in a fight and none out of it, of an ally any number and 3.
#[test]
fn friends_let_some_hits_pass() {
    const ALLY: u16 = 2;
    const FRIEND: u16 = 3;
    let (ally, friend) = (friends(ALLY, false), friends(FRIEND, false));
    assert_eq!(turns(&ally, Fights::Other, 0.6, 1, 40), 0, "an ally in a fight");
    assert_eq!(turns(&ally, Fights::Both, 0.6, 5, 10), 0, "an ally in the player's fight");
    assert_eq!(turns(&ally, Fights::No, 0.6, 1, 10), 4, "an ally out of a fight");
    assert_eq!(turns(&friend, Fights::Other, 0.6, 1, 10), 4, "a friend in a fight");
    assert_eq!(turns(&friend, Fights::Both, 0.6, 12, 10), 4, "the pellets of one shot are one hit");
    assert_eq!(turns(&friend, Fights::Other, 0.3, 1, 20), 7, "every other one comes too soon after the last");
    assert_eq!(turns(&friend, Fights::Other, 3.6, 1, 20), 0, "three are remembered at a time");
    assert_eq!(turns(&friend, Fights::No, 0.6, 1, 10), 1, "a friend out of a fight");
    // For each who hits: what the others of the player's side did costs the player nothing.
    let [other, me, mate] = [RATS[1], id::ME, RATS[2]].map(|i| i32::from(friend.f(i)));
    assert_eq!([after_others(&friend, true, 3, 3), after_others(&friend, true, 3, 4), after_others(&friend, true, 4, 0), after_others(&ally, true, 20, 20)], [other, me, mate, other]);
    // Another friend who is no mate hits as often as they like.
    assert_eq!([after_others(&friends(FRIEND, true), false, 9, 3), after_others(&friends(FRIEND, true), false, 9, 4)], [other, me]);
}

/// 11.40: who is nobody's friend and fights somebody else does not turn on the player for a stray hit while somebody fights the player, too.
#[test]
fn a_stray_hit_is_no_new_enemy() {
    let set = friends(0, false);
    assert_eq!(turns(&set, Fights::Both, 0.6, 1, 20), 0);
    assert_eq!(turns(&set, Fights::Other, 0.6, 1, 5), 1, "the player fights nobody");
    assert_eq!(turns(&set, Fights::No, 0.6, 1, 5), 1);
}

/// 11.45: who fights with a gun and is bitten by two in turn keeps to one of them, and shoots. Who is far better to notice, and nearer than half as
/// far, is the next enemy also within the first five seconds; who is better, but not so near, is it after them (11.46).
#[test]
fn between_two_who_bite_one_still_shoots() {
    for enemies in [true, false] {
        keeps_to_one_of_two(enemies);
    }
}
/// `enemies`: they are of a side that this one fights anyway; else it only fights them for what they did.
fn keeps_to_one_of_two(enemies: bool) {
    use story::{Kind, Relation};
    let mut t = tale::make();
    let s = &mut t.story;
    let index = |s: &story::Story, f: story::Form| s.forms[f as usize].index as usize;
    let (his, theirs) = (s.define(910, Kind::Faction, 0), s.define(911, Kind::Faction, 1));
    s.relations = if enemies { vec![Relation { a: theirs, b: his, attitude: 1, zero: 0 }] } else { vec![] };
    let [gun, pegs, rat] = [PEG_GUN, PEGS, RATS[0]].map(|i| s.known_form(i).unwrap());
    let rat = index(s, s.placed[index(s, rat)].base);
    let (first_faction, _) = s.links([theirs, his]);
    let (first_item, _) = s.links([gun, 1, pegs, 60]);
    for (i, r) in RATS.iter().enumerate() {
        let form = s.define(920 + i as u32, Kind::Person, s.persons.len());
        let kind = s.persons[rat];
        let shooter = i == 0;
        s.persons.push(story::Person { form, flags: 0, body: 1, health: 30_000, aggression: u8::from(shooter && enemies), assistance: 0, confidence: 4, factions: 1, first_faction: first_faction + u16::from(!shooter), items: if shooter { 2 } else { 0 }, first_item, ..kind });
        let k = index(s, s.known_form(*r).unwrap());
        (s.placed[k].base, s.placed[k].at) = (form, [-300.0 + 60.0 * i as f32, 100.0, 0.0]);
    }
    let set = set_of(t, &[]);
    let list = errands(tale::ERRANDS);
    let shots = |each: i32, near: f32, first: f32, seconds: f32| {
        const FIRES_THERE: u8 = 7;
        let mut p = set.yard(&list);
        let [who, one, two] = RATS.map(|r| set.f(r));
        p.hits(who, one, set.f(HANDS));
        let (mut shots, mut turned, mut last, mut at) = (0, 0, p.enemy(who).0, 0.0);
        for i in 0..(seconds / PICTURE) as i32 { // it has seen the first of them for a second
            for (f, x) in [(who, -300.0), (one, -300.0 + first), (two, -300.0 + near)] {
                p.hold(f, [x, 100.0, 0.0]);
            }
            p.put([-200.0, -300.0, 0.0]);
            if i > 0 && i % each == 0 {
                p.hits(who, if i / each % 2 == 1 { two } else { one }, set.f(HANDS));
            }
            p.step(Some(&Input::default()), PICTURE).unwrap();
            shots += p.happens().iter().filter(|h| !h.2 && h.0 == FIRES_THERE).count();
            if p.enemy(who).0 != last {
                (turned, at) = (turned + 1, i as f32 * PICTURE);
            }
            last = p.enemy(who).0;
        }
        (shots, turned, last == i32::from(two), at)
    };
    let (alone, both, nearer) = (shots(1000, 150.0, 150.0, 4.0), shots(12, 150.0, 150.0, 4.0), shots(12, 60.0, 680.0, 4.0));
    println!("enemies {enemies}: bitten once {alone:?}, by two in turn {both:?}, by one who is much nearer {nearer:?}");
    assert!(both.1 == 0 && both.0 >= alone.0 && both.0 >= 2, "{alone:?} {both:?}");
    assert!(nearer.2 && nearer.1 == 1, "it turns to who is much nearer: {nearer:?}");
    if enemies {
        let better = shots(1000, 300.0, 590.0, 8.0);
        println!("one who is better, but farther than half as far: {better:?}");
        assert!(better.2 && better.1 == 1 && (3.9..6.0).contains(&better.3), "five seconds, one of them before the first picture: {better:?}");
    }
}

/// 9.44: switching weapons with d-pad left/right while holstered immediately updates HUD rounds/spare, R1 draws the chosen weapon,
/// and an empty ammo weapon while holstered suppresses hud.spare so menu_draw.cpp:636 does not show a false Reload prompt.
#[test]
fn holstered_weapon_choice_updates_hud_and_draws_on_r1() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    RATS.iter().for_each(|r| p.kill(set.f(*r)));
    let gun = i32::from(set.f(PEG_GUN));
    let poker = i32::from(set.f(kilnlight::rats::more::POKER));
    if p.fight().weapon != gun {
        change(&mut p, gun, false);
    } else {
        press(&mut p, 0, 2);
    }
    let f = p.fight();
    assert_eq!((f.out, f.weapon), (0, gun), "{f:?}");
    assert!(f.loaded > 0 && p.hud_rounds() == f.loaded && f.spare >= 0, "holstered loaded gun shows counts: hud={} {f:?}", p.hud_rounds());
    // Switch right while holstered to the poker (no ammo).
    p.choose(poker as story::Form);
    let mut switched = false;
    for _ in 0..8 {
        p.step(Some(&Input { pressed: RIGHT, held: RIGHT, ..Default::default() }), PICTURE).unwrap();
        let now = p.step(Some(&Input::default()), PICTURE).unwrap();
        assert_eq!(now.failed, 0);
        if p.fight().weapon == poker {
            switched = true;
            break;
        }
    }
    assert!(switched, "did not cycle to poker: {:?}", p.fight());
    assert_eq!((p.fight().out, p.hud_rounds(), p.fight().spare), (0, -1, -1));
    // Switch left back while holstered: gun is immediately selected and shown on the HUD.
    let mut back = false;
    for _ in 0..8 {
        p.step(Some(&Input { pressed: LEFT, held: LEFT, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if p.fight().weapon == gun {
            back = true;
            break;
        }
    }
    assert!(back, "did not cycle back to gun: {:?}", p.fight());
    let f = p.fight();
    assert_eq!((f.out, p.hud_rounds()), (0, f.loaded), "holstered gun count shown immediately: {f:?}");
    assert!(f.spare >= 0, "{f:?}");
    // R1 draws the weapon that was chosen and shown.
    let drawn = press(&mut p, R1, 30);
    assert_eq!((drawn.out, drawn.weapon), (1, gun), "{drawn:?}");
    // Shoot the last loaded round so auto-reload starts, then immediately holster (HOLD = 0.45 s < reload) so loaded stays 0 with spare ammo available.
    while p.fight().loaded > 1 {
        press(&mut p, R1, 20);
    }
    while p.fight().loaded > 0 {
        press(&mut p, R1, 1);
    }
    for _ in 0..16 {
        p.step(Some(&Input { held: SQUARE, ..Default::default() }), PICTURE).unwrap();
    }
    let empty = press(&mut p, 0, 2);
    assert_eq!((empty.out, empty.weapon, empty.loaded), (0, gun, 0), "{empty:?}");
    assert_eq!((p.hud_rounds(), empty.spare), (0, -1), "empty holstered gun must not prompt Reload: {empty:?}");
    // Drawing the empty gun re-enables spare ammo display so Reload can be shown when SQUARE works.
    let drawn_empty = press(&mut p, R1, 1);
    assert!(drawn_empty.out == 1 && drawn_empty.spare >= 0, "{drawn_empty:?}");
    // Hand-thrown weapon (ammo == 0): count is shown immediately while holstered, spare stays -1, and R1 draws it.
    let bomb = set.f(kilnlight::rats::more::BOMB);
    p.give(bomb, 3);
    for _ in 0..16 {
        p.step(Some(&Input { held: SQUARE, ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(press(&mut p, 0, 2).out, 0);
    p.choose(bomb);
    let mut found_bomb = false;
    for _ in 0..8 {
        p.step(Some(&Input { pressed: RIGHT, held: RIGHT, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if p.fight().weapon == i32::from(bomb) {
            found_bomb = true;
            break;
        }
    }
    assert!(found_bomb, "did not cycle to bomb: {:?}", p.fight());
    assert_eq!((p.fight().out, p.hud_rounds(), p.fight().spare), (0, 3, -1), "holstered thrown weapon shows count");
    let drawn_bomb = press(&mut p, R1, 30);
    assert_eq!((drawn_bomb.out, drawn_bomb.weapon), (1, i32::from(bomb)), "{drawn_bomb:?}");
}

/// 24.2: target bar tracks only hits dealt by the player (3 s alive, 1 s dead) and ignores hits dealt by others.
#[test]
fn hit_target_only_tracks_player_hits_and_times_out() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let (me, gun) = (set.f(id::ME), set.f(PEG_GUN));
    let (rat0, rat1) = (set.f(RATS[0]), set.f(RATS[1]));
    // Hit by another NPC must not populate the player's hit bar.
    p.strike_as(rat1, rat0, gun);
    assert_eq!(p.hit_info().0, 0, "hit by another NPC must not show hit bar");
    // Hit by the player sets target for 3 s.
    p.strike_as(me, rat0, gun);
    let (who, hp, left, dead) = p.hit_info();
    assert_eq!(who, i32::from(rat0));
    assert!(!dead && (0.0..1.0).contains(&hp) && left > 2.9, "{who} {hp} {left} {dead}");
    // After > 3 s it clears.
    for _ in 0..95 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(p.hit_info().0, 0, "hit bar must clear after 3 s");
    // Kill: bar empties and lasts 1 s.
    for _ in 0..40 {
        if p.hit_info().3 {
            break;
        }
        p.strike_as(me, rat0, gun);
    }
    let (who, hp, left, dead) = p.hit_info();
    assert!(dead && who == i32::from(rat0) && hp == 0.0 && left <= 1.0 && left > 0.9, "{who} {hp} {left} {dead}");
    for _ in 0..35 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(p.hit_info().0, 0, "dead target bar must clear after 1 s");
}

/// 24.2 / 24.3 (#192.2, #192.3): weapon drawn shows living enemy under the cross immediately (0-frame lag on switch),
/// throttles sight rays to 1 per 0.1 s (immediate on switch), ignores walls/holstered/dead, never migrates tags,
/// keeps Battle::rays untouched, and switches name in the exact same picture as a held-L1 lock flick.
#[test]
fn enemy_under_cross_bar_priority_throttle_and_lock_switch() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let (me, gun) = (set.f(id::ME), set.f(PEG_GUN));
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat2);
    p.enemies(rat0);
    p.enemies(rat1);
    p.give(set.f(PEGS), 100);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-400.0, 0.0, 0.0], 0.0);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);

    // Kilnlight rat is ~45-55 u tall while PLAYER_EYE is 114 u; aim straight at its torso (~25 u).
    let pitch0 = (25.0f32 - 114.0).atan2(400.0);
    let pitch1 = (25.0f32 - 114.0).atan2((400.0f32 * 400.0 + 120.0 * 120.0).sqrt());
    let pitch_wall = (25.0f32 - 114.0).atan2(300.0);

    // Holstered: un-hit enemy under cross does NOT show bar.
    p.aim_view(std::f32::consts::PI, pitch0, false);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let b0 = p.hud_bar();
    assert!(b0.0.is_empty(), "holstered weapon must not show un-hit enemy: {b0:?}");

    // Drawn: rat0 appears at once without having been hit.
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-400.0, 0.0, 0.0], 0.0);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p.aim_view(std::f32::consts::PI, pitch0, true);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let b1 = p.hud_bar();
    assert!(!b1.0.is_empty() && b1.1 > 0.0 && !b1.2, "drawn weapon must show rat0 immediately: {b1:?}");
    let name0 = b1.0.clone();
    assert!(b1.7 >= 1, "first look casts a sight ray: {}", b1.7);

    // 0.1 s ray throttle while holding cross on same enemy for 1.0 s (30 frames at 30 Hz).
    let cross_before = b1.7;
    for _ in 0..30 {
        p.put([0.0, 0.0, 0.0]);
        p.hold_yaw(rat0, [-400.0, 0.0, 0.0], 0.0);
        p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
        p.aim_view(std::f32::consts::PI, pitch0, true);
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let delta = p.hud_bar().7 - cross_before;
    assert!(delta <= 12, "expected <= 1 ray per 0.1 s over 1 s (<= 12), got {delta}");

    // Give rat0 a tag (broken Left leg + Critical), verify it stays on rat0 and NEVER moves onto rat1.
    p.strike_as(me, rat0, gun);
    p.set_hit_tag(5, 29, 1.5);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-400.0, 0.0, 0.0], 0.0);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p.aim_view(std::f32::consts::PI, pitch0, true);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let bt = p.hud_bar();
    assert_eq!((bt.0.as_str(), bt.3, bt.4), (name0.as_str(), 5u8, 29u8), "tag belongs to rat0: {bt:?}");

    // Turn cross to rat1: switches in the EXACT same step, casts 1 immediate ray, tag clears to 0!
    let yaw1 = 120.0f32.atan2(-400.0);
    let rays_sw = p.hud_bar().7;
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-400.0, 0.0, 0.0], 0.0);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p.aim_view(yaw1, pitch1, true);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let bs = p.hud_bar();
    assert!(bs.7 > rays_sw, "switching enemy casts sight ray immediately");
    assert_eq!((bs.3, bs.4, bs.5), (0u8, 0u8, 0.0f32), "tag must never move onto another enemy: {bs:?}");
    let name1 = bs.0.clone();

    // Dead rat0 (1 s empty bar) yields immediately when living rat1 is under the cross.
    p.strike_as(me, rat0, gun);
    p.kill(rat0);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p.aim_view(0.0, 0.0, true);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(p.hud_bar().2 && p.hud_bar().1 == 0.0, "dead rat0 shows empty bar when looking away: {:?}", p.hud_bar());
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p.aim_view(yaw1, pitch1, true);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!p.hud_bar().2 && p.hud_bar().1 > 0.0, "living rat1 under cross replaces dead rat0: {:?}", p.hud_bar());

    // Wall occlusion: wall in lock_aim_set sits at x = -150, y = [300, 500].
    for _ in 0..35 {
        p.put([0.0, 400.0, 0.0]);
        p.hold_yaw(rat1, [-300.0, 400.0, 0.0], 0.0);
        p.aim_view(std::f32::consts::PI, pitch_wall, true);
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert!(p.hud_bar().0.is_empty(), "wall blocks enemy bar under cross: {:?}", p.hud_bar());

    // Priority (2) lock > (3) cross, AND #192.3 same-picture name+health switch on flick.
    let mut p2 = set.yard(&list);
    p2.kill(rat2);
    p2.enemies(rat0);
    p2.enemies(rat1);
    p2.give(set.f(PEGS), 100);
    // Damage rat0 substantially so rat0 and rat1 have clearly distinct HP bars even if they share a name.
    for _ in 0..50 {
        p2.strike_as(me, rat0, gun);
    }
    p2.put([0.0, 0.0, 0.0]);
    p2.hold_yaw(rat0, [-400.0, -40.0, 0.0], 0.0);
    p2.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    p2.aim_view((-40.0f32).atan2(-400.0), pitch0, true);
    p2.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    let bl0 = p2.hud_bar();
    assert!(bl0.6 && bl0.0 == name0 && bl0.1 < 0.999, "L1 locks damaged rat0 immediately: {bl0:?}");
    p2.put([0.0, 0.0, 0.0]);
    p2.hold_yaw(rat0, [-400.0, -40.0, 0.0], 0.0);
    p2.hold_yaw(rat1, [-400.0, 120.0, 0.0], 0.0);
    // From yaw ~PI looking -X, right vector is +Y, so rat1 (+120 Y) is to the RIGHT (+1.0).
    p2.step(Some(&Input { held: L1, look: [1.0, 0.0], ..Default::default() }), PICTURE).unwrap();
    let bl1 = p2.hud_bar();
    assert_eq!(p2.lock_state().0, i32::from(rat1), "flick switches lock to rat1");
    assert!(bl1.6 && bl1.0 == name1 && bl1.1 > bl0.1 + 0.01, "name+bar update in the exact same picture as lock flick: {bl0:?} -> {bl1:?}");
}

/// 24.3 (#214): a new broken limb replaces the old one at once with its whole 1.5 s timer (fading
/// in the last 0.3 s); a blast reports every limb it broke together in one encoded bitmask;
/// hitting another person clears the box.
#[test]
fn limb_one_replaces_with_full_timer_and_blast_lists_all() {
    use kilnlight::rats::more::BOMB;
    let mut table = kilnlight::aim::table();
    table.weapons.iter_mut().for_each(|w| w.limbs = 150);
    let mut t = tale::make();
    let s = &mut t.story;
    let rat_kind = s.known_form(RAT_KIND).unwrap();
    let kind = s.persons.iter_mut().find(|p| p.form == rat_kind).unwrap();
    kind.health = 5000;
    let bomb_form = s.known_form(BOMB).unwrap();
    s.throws.iter_mut().find(|t| t.item == bomb_form).unwrap().damage = 3600;
    let bytes = s.bytes();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&table.behind(bytes), &rooms, &casts, &t.looks).unwrap();
    let set = Set { files, story: t.story, walls: Vec::new() };
    let list = errands(tale::ERRANDS);
    let (me, gun, bomb) = (set.f(id::ME), set.f(PEG_GUN), set.f(BOMB));
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat2);
    p.enemies(rat0);
    p.enemies(rat1);

    let step_s = |p: &mut Playing, secs: f32| {
        let n = (secs / PICTURE).round() as usize;
        for _ in 0..n {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
    };

    // 1. Break limb 25, wait 1.1 s, break limb 29 -> 29 replaces 25 immediately with full 1.5 s.
    assert!(p.limb_strike_as(me, rat0, 25, 5000.0), "limb 25 must break");
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let b0 = p.hud_bar();
    assert_eq!((b0.3 & 4, b0.4, b0.5), (4, 25, 0.0), "limb 25 shown opaque: {b0:?}");
    step_s(&mut p, 1.1);
    assert!(p.limb_strike_as(me, rat0, 29, 5000.0), "limb 29 must break");
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let b1 = p.hud_bar();
    assert_eq!((b1.3 & 4, b1.4, b1.5), (4, 29, 0.0), "limb 29 replaces 25 opaque: {b1:?}");
    step_s(&mut p, 1.05);
    let b2 = p.hud_bar();
    assert_eq!((b2.3 & 4, b2.4, b2.5), (4, 29, 0.0), "limb 29 still opaque 1.05 s later: {b2:?}");
    step_s(&mut p, 0.27);
    let b3 = p.hud_bar();
    assert!(b3.3 & 4 != 0 && b3.4 == 29 && b3.5 > 0.15 && b3.5 < 0.95, "limb 29 fades in last 0.3 s: {b3:?}");
    step_s(&mut p, 0.30);
    let b4 = p.hud_bar();
    assert_eq!((b4.3 & 4, b4.4), (0, 0), "limb 29 expires after 1.5 s: {b4:?}");

    // 2. Real blast breaking Body (26), Left leg (29), Right leg (30) reports all 3 in one encoded mask.
    let at = p.walker(rat1).unwrap().0;
    p.burst(bomb, me, [at[0] - 20.0, at[1], at[2] + 10.0]);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let bb = p.hud_bar();
    let expected_mask = 0x80u8 | (1u8 << 1) | (1u8 << 4) | (1u8 << 5);
    assert_eq!((bb.3 & 4, bb.4, bb.5), (4, expected_mask, 0.0), "blast must encode all 3 broken limbs: {bb:?}");

    // 3. Switching to another person (rat0) clears rat1's blast box.
    p.strike_as(me, rat0, gun);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let bs = p.hud_bar();
    assert_eq!((bs.3, bs.4), (0, 0), "switching person must clear limb box: {bs:?}");
}

/// 24.4: vibration responds to fire, hit loss, and blast nearness, and respects the option (default on).
#[test]
fn shake_responds_to_events_and_respects_option() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    assert!(p.shake_option(None), "pad shake defaults to on");
    assert_eq!(p.shake(), (0, 0, 0.0));
    p.shake_fire();
    let fire = p.shake();
    assert!(fire.0 == 1 && fire.1 > 0 && fire.1 < 120 && fire.2 <= 0.1, "{fire:?}");
    p.step(Some(&Input::default()), 0.2).unwrap();
    assert_eq!(p.shake(), (0, 0, 0.0));
    p.shake_hit(0.05);
    let light = p.shake();
    p.shake_hit(0.5);
    let heavy = p.shake();
    assert!(heavy.1 > light.1 && heavy.2 > light.2, "hit scales with HP loss: {light:?} vs {heavy:?}");
    p.step(Some(&Input::default()), 0.6).unwrap();
    p.shake_blast(0.2);
    let far = p.shake();
    p.shake_blast(0.95);
    let near = p.shake();
    assert!(near.1 > far.1 && near.2 <= 0.6, "blast scales with nearness: {far:?} vs {near:?}");
    p.shake_option(Some(false));
    p.step(Some(&Input::default()), PICTURE).unwrap();
    p.shake_hit(1.0);
    assert_eq!(p.shake(), (0, 0, 0.0), "disabled option blocks shake");
}

/// 24.5: motor stops at 0.6 s without a new event, on open pages/pause, and before every load.
#[test]
fn shake_stops_after_timeout_pages_and_load() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    // Timeout cap at 0.6 s even for an extreme event duration.
    p.shake_event(1, 200, 10.0);
    assert!(p.shake().2 <= 0.6, "{:?}", p.shake());
    for _ in 0..19 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!((p.shake().0, p.shake().1), (0, 0), "stopped after 0.6 s: {:?}", p.shake());
    // Silenced immediately on opening pause (START).
    p.shake_event(1, 255, 0.5);
    assert!(p.shake().1 == 255);
    p.step(Some(&Input { pressed: 16384, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.shake(), (0, 0, 0.0), "silenced on pause");
    // Close pause, then trigger a room travel while shaking and confirm load saw (0, 0).
    p.step(Some(&Input { pressed: 16384, ..Default::default() }), PICTURE).unwrap();
    p.shake_event(1, 255, 0.5);
    p.go(set.f(id::HALL));
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.load_shake_max(), (0, 0), "motor must be off before every load");
    assert_eq!(p.shake(), (0, 0, 0.0));
}

/// 24.9: randomized table test over all 6 rows of FightHints (no two at once, never over blocked, caps, gaps, lock/learned gates, 20-min reminder).
#[test]
fn fight_hints_table_randomized_rules() {
    use playcheck::playing::FightHintsTable;
    // Deterministic checks first:
    // 1. Row 3 (VATS) waits for lock (row 1) to be learned, then shows after 4 s.
    let mut t = FightHintsTable::new();
    t.set_flags(true, true, 0);
    for _ in 0..50 {
        assert_eq!(t.step(0.1, true, false, 1 << 3, 0, 0), 0, "VATS hint must wait until lock is learned");
    }
    t.set_flags(true, true, 1 << 1);
    let mut saw_vats = false;
    for k in 1..=45 {
        let s = t.step(0.1, true, false, 1 << 3, 0, 0);
        if s == 4 {
            assert!(k >= 40, "VATS hint appeared too early at {k}");
            saw_vats = true;
            break;
        }
    }
    assert!(saw_vats, "VATS hint must show after 4 s once lock is learned");
    // 2. Lock option off silences rows 1 and 2, and Hint 4 falls back to waiting for Hint 1 (#79.4).
    let mut t2 = FightHintsTable::new();
    t2.set_flags(true, false, 0);
    for _ in 0..100 {
        assert_eq!(t2.step(0.1, true, false, (1 << 1) | (1 << 2) | (1 << 3), 0, 0), 0, "lock off silences rows 1/2 and waits for row 0 before VATS");
    }
    t2.set_flags(true, false, 1); // Hint 1 learned
    let mut saw_fallback = false;
    for _ in 0..45 {
        if t2.step(0.1, true, false, 1 << 3, 0, 0) == 4 { saw_fallback = true; break; }
    }
    assert!(saw_fallback, "VATS hint must follow Hint 1 when lock is absent");
    // 3. Learned row 0 stays silent until 20 min (1200 s) unused, then reminds ONCE at fight start.
    let mut t3 = FightHintsTable::new();
    t3.set_flags(true, true, 1);
    t3.set_idle(0, 1190.0);
    for _ in 0..50 {
        assert_eq!(t3.step(0.1, true, false, 1, 0, 0), 0, "learned hint must stay silent before 20 min");
    }
    t3.set_idle(0, 1200.0);
    let mut shows = 0;
    for _ in 0..1000 {
        let s = t3.step(0.1, true, false, 1, 0, 0);
        if s == 1 { shows += 1; }
    }
    assert!(shows > 0 && t3.state().1[0] == 1 && (t3.state().2 & 1) == 1, "expected exactly 1 reminder in fight: {shows}, {:?}", t3.state());
    // 4. Row 1 (lock) needs two completions to learn.
    let mut t4 = FightHintsTable::new();
    t4.set_flags(true, true, 0);
    t4.step(0.1, true, false, 0, 0, 1 << 1);
    assert_eq!(t4.state().0 & (1 << 1), 0, "one lock does not learn row 1");
    t4.step(0.1, true, false, 0, 0, 1 << 1);
    assert_eq!(t4.state().0 & (1 << 1), 1 << 1, "two locks learn row 1");
    // 4b. Blocked holds hints back while waiting and hides an active hint immediately.
    let mut t5 = FightHintsTable::new();
    t5.set_flags(true, true, 0);
    for _ in 0..50 {
        assert_eq!(t5.step(0.1, true, true, 1, 0, 0), 0, "blocked must suppress waiting hint");
    }
    assert_eq!(t5.step(2.0, true, false, 1, 0, 0), 1, "shows once unblocked");
    assert_eq!(t5.step(0.1, true, true, 1, 0, 0), 0, "blocked hides active hint immediately");

    // 4c. The two for calm: to wait after 20 s standing still, once per start/load however many fights there are, and never again once it was done; to sleep after a second.
    let mut t6 = FightHintsTable::new();
    t6.set_flags(true, true, 0);
    let mut begins = Vec::new();
    let mut last = 0;
    for k in 0..6000 {
        let fights = k % 1500 < 20;
        let s = t6.step(0.1, fights, false, if fights { 0 } else { 1 << 4 }, 0, 0);
        if s != last && s != 0 { begins.push((s, k)); }
        last = s;
    }
    assert!(begins.len() == 1 && begins[0].0 == 5 && (265..275).contains(&begins[0].1), "{begins:?}");
    assert_eq!((t6.step(1.1, false, false, 1 << 5, 0, 0), t6.step(0.1, false, false, 1 << 5, 1 << 5, 1 << 5)), (6, 0));
    t6.set_idle(5, 1200.0);
    assert!((0..100).all(|_| t6.step(0.1, true, false, 1 << 5, 0, 0) == 0), "learned: nobody is reminded");

    // 5. Randomized fuzzing across 40 fresh scenarios x 500 steps = 20,000 steps covering all rows but the one that waits for a minute.
    let mut seed: u32 = 0x1357_9bdf;
    let mut next = || -> u32 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut ever_shown = 0u32;
    let mut saw_rows = 0u8;
    for trial in 0..40u32 {
        let mut h = FightHintsTable::new();
        let init_learned = ((trial % 5) as u8) & 0x0F;
        h.set_flags(true, true, init_learned);
        if trial % 4 == 0 {
            h.set_idle((trial % 4) as i32, 1200.0);
        }
        let mut prev_shown = 0u8;
        let mut shown_for = 0.0f32;
        let mut last_hide = [-100.0f32; 6];
        let mut time = 0.0f32;
        let (mut fighting, mut blocked, mut enabled, mut lock_on, mut cond) = (true, false, true, true, 0x3Fu8);
        for _ in 0..500 {
            let r = next();
            let dt = 0.1f32;
            time += dt;
            if (r & 63) == 0 { fighting = !fighting; }
            if ((r >> 6) & 31) == 0 { blocked = (r & 1024) != 0 && ((r >> 11) & 3) == 0; }
            if ((r >> 13) & 63) == 0 { enabled = (r & 0x80000) != 0; }
            if ((r >> 14) & 31) == 0 { lock_on = (r & 0x100000) != 0; }
            if ((r >> 15) & 31) == 0 { cond ^= 1u8 << ((r >> 20) % 6); }
            let used = if ((r >> 22) & 63) == 0 { 1u8 << ((r >> 28) % 6) } else { 0 };
            let done = if ((r >> 22) & 127) == 0 { 1u8 << ((r >> 29) % 6) } else { 0 };
            let (learned_before, counts_before, reminded_before, _) = h.state();
            h.set_flags(enabled, lock_on, learned_before);
            let s = h.step(dt, fighting, blocked, cond, used, done);
            let (learned, counts, reminded, _) = h.state();
            assert!(s <= 6);
            if s > 0 {
                ever_shown += 1;
                let i = (s - 1) as usize;
                saw_rows |= 1u8 << i;
                assert!(enabled && !blocked, "shown while disabled or blocked");
                assert!((cond & (1 << i)) != 0, "shown without condition");
                if i == 1 || i == 2 { assert!(lock_on, "lock hint shown with lock off"); }
                if i == 3 {
                    let req = if lock_on { 1 << 1 } else { 1 << 0 };
                    assert!((learned & req) != 0, "VATS hint shown before prerequisite learned (lock_on={lock_on}, learned={learned:#x})");
                }
                assert!((done & (1 << i)) == 0, "hint must clear immediately on action");
                if prev_shown != s {
                    if (learned_before & (1 << i)) != 0 {
                        assert!(counts_before[i] == 0 && (reminded_before & (1 << i)) == 0 && (reminded & (1 << i)) != 0, "learned hint reminded more than once");
                    } else {
                        assert!(counts_before[i] < 3, "shown >3 times in one fight");
                    }
                    if counts_before[i] > 0 {
                        assert!(time - last_hide[i] >= 19.99, "gap < 20 s: {}", time - last_hide[i]);
                    }
                    shown_for = 0.0;
                } else {
                    shown_for += dt;
                    assert!(shown_for <= 6.01, "shown > 6 s: {shown_for}");
                }
                assert!(counts[i] <= 3, "per-fight count exceeded 3: {counts:?}");
            }
            if prev_shown > 0 && s != prev_shown {
                last_hide[(prev_shown - 1) as usize] = time;
                shown_for = 0.0;
            }
            for i in 0..6 {
                if counts[i] == 0 { last_hide[i] = -100.0; }
            }
            prev_shown = s;
        }
    }
    assert!(ever_shown > 200 && saw_rows == 0x2F, "fuzz must exercise all rows but one (ever_shown={ever_shown}, saw_rows={saw_rows:#x})");
}

/// 24.9: Hint 1 (R1 draw weapon) shows after 2 s in a real fight with weapon holstered, clears & learns when drawn, and obeys option off.
#[test]
fn fight_hint_draw_weapon_shows_after_2s_and_learns() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    // Wait for any entry story note to finish so Hint 1 is not suppressed by MENU_NOTES.
    for _ in 0..400 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if p.notes() == 0 { break; }
    }
    assert_eq!(p.fight().out, 0, "starts holstered");
    assert_eq!(p.notes(), 0, "entry notes cleared");
    // Start a real fight with a rat while keeping the weapon holstered.
    p.enemies(set.f(RATS[0]));
    let mut saw_hint = false;
    let mut frame_shown = 0;
    for k in 1..=90 {
        let s = p.step(Some(&Input::default()), PICTURE).unwrap();
        let (_, shown, _) = p.hints_state();
        if shown == 1 {
            saw_hint = true;
            frame_shown = k;
            break;
        }
        if k == 90 {
            panic!("Hint 1 never appeared: state={s:?} notes={} fight={:?} hints={:?}", p.notes(), p.fight(), p.hints_state());
        }
    }
    assert!(saw_hint && frame_shown >= 58, "Hint 1 must appear after ~2 s (frame {frame_shown})");
    // Option off silences it immediately.
    p.hints_option(Some(false));
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.hints_state().1, 0, "Hints option off must silence Hint 1");
    p.hints_option(Some(true));
    // Press R1 to draw: clears immediately and marks learned.
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    let (learned, shown, idle0) = p.hints_state();
    assert!((learned & 1) == 1 && shown == 0 && idle0 == 0.0, "drawing learns Hint 1: learned={learned} shown={shown} idle0={idle0}");
}

/// 24.6: randomized PC law test driving real `play::lock_update` with random presses, stick flicks,
/// reloads, VATS entries, pages, deaths, loads, and recycled body slots. Asserts LockOn.tla laws after every step.
#[test]
fn lock_law_fuzz_and_mutants() {
    use playcheck::playing::{LockSlotRaw, LockTable};
    // Deterministic checks for every MC/DC edge first:
    let enemy = |who: u16, side: f32, angle: f32| LockSlotRaw {
        who, alive: true, enemy: true, in_reach: true, seen: true, in_cone: true, angle, dist2: 100.0, side,
    };
    let friend = |who: u16, side: f32| LockSlotRaw {
        who, alive: true, enemy: false, in_reach: true, seen: true, in_cone: true, angle: 0.0, dist2: 50.0, side,
    };
    // Flags: bit0 opt_lock, bit1 gun_ok, bit2 reloading, bit3 alive, bit4 page, bit5 vats, bit6 l1, bit7 l2, bit8 load.
    let base = 1u32 | 2 | 8;
    // 1. Initial acquisition ignores friend, picks least angle then least distance.
    let mut l = LockTable::new();
    let s = [friend(10, 0.0), enemy(20, 0.2, 0.1), LockSlotRaw { dist2: 80.0, ..enemy(21, -0.2, 0.1) }];
    l.update(0.1, base | 64, 0.0, &s);
    assert_eq!((l.state().0, l.state().1), (21, 2), "picks nearest enemy on tie angle, never friend");
    // 2. Reload keeps lock (#62.2).
    l.update(0.1, base | 64 | 4, 0.0, &s);
    assert_eq!(l.state().0, 21, "reloading keeps active lock");
    // 3. Flick hysteresis: >0.7 switches once; holding >0.7 does not double-switch; <0.3 rearms.
    assert!(l.update(0.1, base | 64, 0.9, &s));
    assert_eq!(l.state().0, 20, "right flick switches to next enemy on right");
    assert!(!l.update(0.1, base | 64, 0.9, &s), "must return below 0.3 before next flick");
    l.update(0.1, base | 64, 0.1, &s);
    assert!(l.update(0.1, base | 64, -0.9, &s));
    assert_eq!(l.state().0, 21, "left flick switches back after stick return");
    // 4. Body slot recycled to another form drops lock to WORLD grace.
    let recycled = [friend(10, 0.0), enemy(20, 0.2, 0.1), enemy(99, -0.2, 0.1)];
    l.update(0.1, base | 64, 0.0, &recycled);
    assert_eq!((l.state().0, l.state().3), (0, 1), "recycled slot drops to WORLD grace");
    // 5. Flick inside 2 s WORLD grace may reacquire; after 2 s expiry, free aim stays free (#62.1).
    l.update(2.1, base | 64, 0.0, &recycled);
    assert_eq!(l.state().3, 0, "WORLD grace expires to NONE after 2 s");
    l.update(0.1, base | 64, 0.9, &recycled);
    assert_eq!(l.state().0, 0, "free aim flick never grabs anyone");
    // 6. Sight lost for 1 s drops lock; transient <1 s keeps it.
    let mut l2 = LockTable::new();
    l2.update(0.1, base | 64, 0.0, &s);
    let unseen = [friend(10, 0.0), enemy(20, 0.2, 0.1), LockSlotRaw { seen: false, ..enemy(21, -0.2, 0.1) }];
    l2.update(0.5, base | 64, 0.0, &unseen);
    assert_eq!((l2.state().0, l2.state().4), (21, 1), "unseen <1 s keeps lock");
    l2.update(0.6, base | 64, 0.0, &unseen);
    assert_eq!((l2.state().0, l2.state().3), (0, 1), "unseen >=1 s drops lock to WORLD");
    // 7. L2 while locked passes vats_who and drops HARD; flick cannot reacquire after VATS (#62.3).
    let mut l3 = LockTable::new();
    l3.update(0.1, base | 64, 0.0, &s);
    l3.update(0.1, base | 64 | 128, 0.0, &s);
    assert_eq!((l3.state().0, l3.state().3, l3.state().5), (0, 2, 21), "L2 captures vats_who and drops HARD");
    l3.update(0.1, base | 64, 0.9, &s);
    assert_eq!(l3.state().0, 0, "flick refused while after_drop == HARD");
    // 8. Release L1 drops lock and clears HARD; pressing L1 while blocked sets HARD.
    let mut l4 = LockTable::new();
    l4.update(0.1, (base | 64 | 16) & !0, 0.0, &s); // page open while pressing L1
    assert_eq!((l4.state().0, l4.state().3), (0, 2), "L1 pressed while page open sets HARD");
    l4.update(0.1, base | 64, 0.9, &s);
    assert_eq!(l4.state().0, 0, "closing page while holding L1 must not allow flick");
    l4.update(0.1, base, 0.0, &s);
    assert_eq!(l4.state().3, 0, "releasing L1 clears HARD");
    // 9. Load while holding L1 drops lock HARD.
    let mut l5 = LockTable::new();
    l5.update(0.1, base | 64, 0.0, &s);
    l5.update(0.1, base | 64 | 256, 0.0, &s);
    assert_eq!((l5.state().0, l5.state().3), (0, 2), "load drops lock HARD");
    // 9b. Holding L1 while raising (bit 9 = raising, bit 1 = gun_ok cleared) waits without setting HARD, then locks once raised (#91.2).
    let mut l6 = LockTable::new();
    l6.update(0.1, (1 | 8) | 64 | 512, 0.0, &s);
    assert_eq!((l6.state().0, l6.state().2 & 1, l6.state().3), (0, 0, 0), "raising waits without consuming L1 or setting HARD");
    l6.update(0.1, base | 64, 0.0, &s);
    assert_eq!((l6.state().0, l6.state().3), (21, 0), "locks as soon as gun finishes raising");

    // 10. Randomized fuzz across 40 trials x 500 steps = 20,000 steps checking ALL LockOn.tla laws after EVERY step.
    let mut seed = 0x2460_1357u32;
    let mut next = || -> u32 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let (mut locks, mut flicks, mut reloads_kept, mut vats_hits, mut raises_waited) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for _ in 0..40 {
        let mut lt = LockTable::new();
        let mut slots = [LockSlotRaw::default(); 2];
        let mut next_id = 1u16;
        let (mut opt_lock, mut gun_ok, mut raising, mut reloading, mut alive, mut page, mut vats, mut l1) = (true, true, false, false, true, false, false, false);
        let mut stick_x = 0.0f32;
        for _ in 0..500 {
            let r = next();
            if r & 7 == 0 {
                let si = ((r >> 3) & 1) as usize;
                let act = (r >> 4) & 7;
                match act {
                    0 => slots[si] = LockSlotRaw::default(), // SlotClear
                    1..=3 => { // SlotFill / SlotReplace biased toward valid living enemies so lock/flick/reload/VATS fire often
                        next_id = next_id.wrapping_add(1).max(1);
                        slots[si] = LockSlotRaw {
                            who: next_id,
                            alive: ((r >> 7) & 3) != 0,
                            enemy: ((r >> 9) & 3) != 0,
                            in_reach: ((r >> 11) & 3) != 0,
                            seen: ((r >> 13) & 3) != 0,
                            in_cone: ((r >> 15) & 3) != 0,
                            angle: ((r >> 17) & 7) as f32 * 0.05,
                            dist2: 100.0 + ((r >> 20) & 15) as f32 * 10.0,
                            side: (si as f32 - 0.5) * 0.8 + ((r >> 24) & 3) as f32 * 0.05,
                        };
                    }
                    4 => slots[si].alive = (r & 0x80) != 0,
                    5 => slots[si].enemy = !slots[si].enemy,
                    6 => slots[si].in_reach = !slots[si].in_reach,
                    _ => slots[si].seen = !slots[si].seen,
                }
            }
            if (r >> 22) & 7 == 0 { l1 = (r & 0x2000_0000) == 0; }
            if (r >> 26) & 3 == 0 { stick_x = match (r >> 28) & 3 { 0 => 0.0, 1 => 0.9, 2 => -0.9, _ => 0.1 }; }
            if (r >> 27) & 15 == 0 {
                match (r >> 1) & 7 {
                    0 => opt_lock = (r & 0x100) != 0 || (r & 0x200) != 0,
                    1 => { gun_ok = (r & 0x100) != 0 || (r & 0x200) != 0; raising = !gun_ok && (r & 0x400) != 0; },
                    2 => reloading = !reloading,
                    3 => alive = (r & 0x100) != 0 || (r & 0x200) != 0,
                    4 => page = (r & 0x300) == 0,
                    5 => vats = (r & 0x300) == 0,
                    _ => {}
                }
            }
            let l2_press = (r & 0x7f) == 1 && !vats && alive && !page;
            let load = (r & 0x1ff) == 2;
            let (prev_who, _, prev_fl, prev_ad, _, _) = lt.state();
            let prev_l1 = (prev_fl & 1) != 0;
            let prev_armed = (prev_fl & 2) != 0;
            let flags = u32::from(opt_lock) | (u32::from(gun_ok) << 1) | (u32::from(reloading) << 2) | (u32::from(alive) << 3)
                | (u32::from(page) << 4) | (u32::from(vats) << 5) | (u32::from(l1) << 6) | (u32::from(l2_press) << 7) | (u32::from(load) << 8)
                | (u32::from(raising) << 9);
            let switched = lt.update(0.1, flags, stick_x, &slots);
            let (who, slot, fl, ad, seen_stage, vats_who) = lt.state();
            let now_l1 = (fl & 1) != 0;
            if who != 0 { locks += 1; }
            if switched { flicks += 1; }
            // HeldOnly & OffWhenBlocked
            if who != 0 {
                assert!(now_l1 && opt_lock && gun_ok && alive && !page && !vats && !l2_press && !load, "HeldOnly/OffWhenBlocked violated");
                // ValidTarget
                assert!(slot >= 0 && (slot as usize) < slots.len(), "bad slot {slot}");
                let s = slots[slot as usize];
                assert!(s.who == who as u16 && s.who != 0 && s.alive && s.enemy && s.in_reach, "ValidTarget violated: who={who} slot={s:?}");
                // SightCurrent
                assert!(seen_stage < 2, "SightCurrent violated");
            }
            if !load {
                // LockStaysOrAsked
                if who != 0 && who != prev_who {
                    assert!((!prev_l1 && now_l1) || (prev_l1 && now_l1 && prev_armed && switched), "LockStaysOrAsked violated");
                }
                // HardDropRespected (and HARD never carries a target)
                if prev_ad == 2 { assert_eq!(who, 0, "HardDropRespected violated"); }
                if ad == 2 { assert_eq!(who, 0, "HARD after_drop must have no target"); }
                // FreeAimStaysFree
                if prev_l1 && now_l1 && prev_who == 0 && prev_ad == 0 {
                    assert_eq!(who, 0, "FreeAimStaysFree violated");
                }
                // ReloadKeepsLock (when L1 remains held and no world/blocker invalidated the slot)
                if reloading && l1 && prev_who != 0 && opt_lock && gun_ok && alive && !page && !vats && !l2_press {
                    let prev_slot_ok = slots.iter().any(|s| s.who == prev_who as u16 && s.alive && s.enemy && s.in_reach && s.seen);
                    if prev_slot_ok && !switched {
                        assert_eq!(who, prev_who, "ReloadKeepsLock violated");
                        reloads_kept += 1;
                    }
                }
                // Raise < 1 waits without consuming L1 or setting HARD (#91.2).
                if raising && !prev_l1 && l1 && opt_lock && alive && !page && !vats && !l2_press {
                    assert!(!now_l1 && who == 0 && ad != 2, "raise < 1 violated");
                    raises_waited += 1;
                }
                // VatsTakesLocked
                if l2_press {
                    assert_eq!(vats_who, prev_who, "VatsTakesLocked violated");
                    assert_eq!(who, 0, "L2 must drop lock");
                    if prev_who != 0 { vats_hits += 1; }
                }
            } else {
                assert_eq!(who, 0, "Load must drop lock");
            }
            let _ = ad;
        }
    }
    assert!(locks > 100 && flicks > 0 && reloads_kept > 0 && vats_hits > 0 && raises_waited > 0, "fuzz coverage: locks={locks} flicks={flicks} reloads={reloads_kept} vats={vats_hits} raises={raises_waited}");
}

/// 24.6 (#8): optional two-sided town fight test driven strictly via L1 + R1 + right-stick flick (no manual turning).
/// Skips cleanly unless `FNVPS2_FILES` points at a converted disc folder (no hardcoded drive paths per #66.1).
#[test]
#[ignore = "needs FNVPS2_FILES with AIMD STORY.DAT"]
fn lock_two_sided_town_fights() {
    let dir = std::env::var_os("FNVPS2_FILES").expect("set FNVPS2_FILES to a folder with AIMD STORY.DAT");
    let folder = std::path::Path::new(&dir);
    let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let story = read("STORY.DAT");
    assert!(
        story.len() >= 12 && story.len() > u32::from_le_bytes(story[8..12].try_into().unwrap()) as usize,
        "FNVPS2_FILES STORY.DAT has no AIMD tail"
    );
    let mut rooms = vec![];
    let mut casts = vec![];
    for n in 0.. {
        let rp = folder.join(format!("ROOM{n:02}.DAT"));
        if !rp.exists() { break; }
        rooms.push(read(&format!("ROOM{n:02}.DAT")));
        let cp = folder.join(format!("CAST{n:02}.DAT"));
        casts.push(if cp.exists() { Some(read(&format!("CAST{n:02}.DAT"))) } else { None });
    }
    let looks: Vec<Vec<u8>> = (0..8).map(|i| read(&format!("ME{i:02}.DAT"))).collect();
    let mut files = Files::new(&story, &rooms, &casts, &looks).unwrap();
    if let Ok(land) = std::fs::read(folder.join("LAND00.DAT")) {
        let land_cast = std::fs::read(folder.join(format!("CAST{:02}.DAT", rooms.len()))).ok();
        files = files.with_land(&land, land_cast.as_deref()).unwrap();
    }
    let mut failures = vec![];
    for list_name in ["tools/town.errands", "tools/raid.errands"] {
        let list_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(list_name);
        let text = std::fs::read_to_string(&list_path).unwrap();
        let list_bytes = playcheck::playing::read_errands(&text).unwrap();
        let total = list_bytes.len() as i32 / 12;
        for (view, behind) in [("eyes", false), ("behind", true)] {
            // Baseline: ordinary bot with lock off (free aim).
            let mut base = Playing::new(&files, &list_bytes, None);
            base.lock_option(Some(false));
            if behind { base.from_behind(); }
            for _ in 0..(1800 * 30) {
                let s = base.step(None, 1.0 / 30.0).unwrap();
                if s.failed != 0 || s.errand == total { break; }
            }
            let (b_err, b_fail, b_deaths, b_shots, b_dig) = (base.state().errand, base.state().failed, base.deaths(), base.fight().shots, base.digest());

            // Lock-only bot (L1 + R1 + flick, zero manual turning while locked or switching).
            let mut p = Playing::new(&files, &list_bytes, None);
            assert!(p.lock_option(None), "lock defaults on");
            if behind { p.from_behind(); }
            let (mut locks, mut flicks, mut stripped) = (0u32, 0u32, 0u32);
            for _ in 0..(1800 * 30) {
                let s = p.step_lock_only(1.0 / 30.0, &mut locks, &mut flicks, &mut stripped).unwrap();
                if s.failed != 0 || s.errand == total { break; }
            }
            let (l_err, l_fail, l_deaths, l_shots, l_dig) = (p.state().errand, p.state().failed, p.deaths(), p.fight().shots, p.digest());
            println!("{list_name} {view}: free=({b_err}/{total}, fail={b_fail}, deaths={b_deaths}, shots={b_shots}, {b_dig:08x}) lock=({l_err}/{total}, fail={l_fail}, deaths={l_deaths}, shots={l_shots}, locks={locks}, flicks={flicks}, stripped={stripped}, {l_dig:08x})");
            if l_err != total || l_fail != 0 || locks == 0 || stripped == 0 {
                failures.push(format!("{list_name} {view}: {l_err}/{total} fail={l_fail} deaths={l_deaths} locks={locks} stripped={stripped}"));
            }
        }
    }
    assert!(failures.is_empty(), "lock-only town fights failed:\n{}", failures.join("\n"));
}

/// 24.6 (#8): verifies `step_lock_only` (zero manual turning while locked or switching) wins Kilnlight with AIMD.
#[test]
fn lock_only_fight_wins_kilnlight() {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let story = kilnlight::aim::table().behind(t.story.bytes());
    let files = Files::new(&story, &rooms, &casts, &t.looks).unwrap();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&files, &list, None);
    let (mut locks, mut flicks, mut stripped) = (0u32, 0u32, 0u32);
    let total = tale::ERRANDS.len() as i32;
    for _ in 0..(1800 * 30) {
        let s = p.step_lock_only(1.0 / 30.0, &mut locks, &mut flicks, &mut stripped).unwrap();
        assert_eq!(s.failed, 0, "kilnlight lock-only failed: {s:?} locks={locks} flicks={flicks} stripped={stripped}");
        if s.errand == total { break; }
    }
    assert_eq!(p.state().errand, total, "kilnlight lock-only did not finish");
    assert!(locks > 0 && stripped > 0, "kilnlight lock-only never engaged lock: locks={locks} stripped={stripped}");
    println!("kilnlight lock-only: errand={}/{total} locks={locks} flicks={flicks} stripped={stripped}", p.state().errand);
}

/// Helper: builds a Kilnlight set with `AIMD` and long-range peaceful/enemy yard rats (`health = 30_000`, `range = 2500`).
fn lock_aim_set() -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let rat_kind = s.known_form(kilnlight::rats::more::RAT_KIND).unwrap();
    s.persons.iter_mut().find(|p| p.form == rat_kind).unwrap().health = 30_000;
    let gun = s.known_form(PEG_GUN).unwrap();
    s.weapons.iter_mut().find(|w| w.item == gun).unwrap().range = 2500;
    let mut tbl = kilnlight::aim::table();
    tbl.rules.far = 2500.0;
    // Extend yard collision box? Keep open space inside yard: put player near +X wall, rat far -X (up to 900 u inside yard).
    // For 1,500 u test, expand yard room floor & ceiling by shifting a copy of yard? Wait: build a flat arena via set_with?
    let mut r = t.rooms[1].clone();
    // Build a large open floor at z = 0 spanning [-2000, 2000] x [-600, 600] so 300/800/1500 u have nothing behind the target.
    let v = |x: f32, y: f32, z: f32| [x, y, z];
    let mut tris = vec![
        [v(-2000.0, -600.0, 0.0), v(2000.0, -600.0, 0.0), v(2000.0, 600.0, 0.0)],
        [v(-2000.0, -600.0, 0.0), v(2000.0, 600.0, 0.0), v(-2000.0, 600.0, 0.0)],
        // Low back wall behind player (+X = 1800) for shortened `behind.far` check.
        [v(1800.0, -600.0, 0.0), v(1800.0, 600.0, 0.0), v(1800.0, 600.0, 240.0)],
        [v(1800.0, -600.0, 0.0), v(1800.0, 600.0, 240.0), v(1800.0, -600.0, 240.0)],
        // Side occluder wall at y=[300, 500] (keeps y=0 range checks clear) for sight-loss flick test.
        [v(-150.0, 300.0, 0.0), v(-150.0, 500.0, 0.0), v(-150.0, 500.0, 240.0)],
        [v(-150.0, 300.0, 0.0), v(-150.0, 500.0, 240.0), v(-150.0, 300.0, 240.0)],
    ];
    let _ = &mut tris;
    r.collision = room::Collision::build(&tris).unwrap();
    t.rooms[1] = r;
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let story_bytes = tbl.behind(t.story.bytes());
    let walls = t.rooms[1].collision.triangles.clone();
    Set { files: Files::new(&story_bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story, walls }
}

/// 24.6 (#91.1): once locked and settled, `weapon_line` hits the locked target at 300, 800 and 1,500 u
/// in both eye view and behind view (including wall-shortened `behind.far`).
#[test]
fn lock_behind_view_line_hits_target_at_range() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let me = set.f(id::ME);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    for (label, behind, px) in [("eyes", false, 0.0f32), ("behind", true, 0.0f32), ("behind_wall", true, 1755.0f32)] {
        for dist in [300.0f32, 800.0, 1500.0] {
            let mut p = set.yard(&list);
            p.kill(rat1);
            p.kill(rat2);
            p.enemies(rat0);
            p.give(set.f(PEGS), 100);
            p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
            for _ in 0..40 {
                p.step(Some(&Input::default()), PICTURE).unwrap();
            }
            if behind {
                p.step(Some(&Input { pressed: R2, ..Default::default() }), PICTURE).unwrap();
            }
            p.put([px, 0.0, 0.0]);
            p.hold_yaw(rat0, [px - dist, 0.0, 0.0], 0.0);
            // Face roughly toward -X (yaw = PI) before holding L1.
            for _ in 0..45 {
                let s = p.state();
                let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
                p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
            }
            p.set_value(16, 100_000.0);
            p.put([px, 0.0, 0.0]);
            p.hold_yaw(rat0, [px - dist, 0.0, 0.0], 0.0);
            if label == "behind_wall" {
                assert!(p.state().far > 0.0 && p.state().far < 100.0, "expected shortened behind.far: {}", p.state().far);
            }
            for _ in 0..45 {
                p.put([px, 0.0, 0.0]);
                p.hold_yaw(rat0, [px - dist, 0.0, 0.0], 0.0);
                p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
            }
            assert_eq!(p.lock_state().0, i32::from(rat0), "{label} dist={dist}: not locked: {:?}", p.lock_state());
            let (from, dir) = p.line(2500.0);
            let hit = p.strike(from, dir, 2500.0, me, 0.0);
            assert_eq!((hit.0, hit.2), (3, i32::from(rat0)), "{label} dist={dist} far={}: weapon_line missed locked target: hit={hit:?} state={:?}", p.state().far, p.state());
        }
    }
}

/// 24.6 (#91.2): pressing and holding L1 while the weapon is still raising (`raise < 1`) waits instead of setting HARD,
/// and locks as soon as `raise` reaches `1.0`.
#[test]
fn lock_waits_while_weapon_raising() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-300.0, 0.0, 0.0], 0.0);
    // Face -X (yaw = PI) while gun is still holstered.
    for _ in 0..45 {
        let s = p.state();
        let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.set_value(16, 100_000.0);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-300.0, 0.0, 0.0], 0.0);
    assert_eq!(p.fight().out, 0, "must start holstered");
    // Press R1 to draw, then hold L1 immediately on the next frame while raise < 1.0.
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.fight().out, 1);
    for _ in 0..45 {
        p.put([0.0, 0.0, 0.0]);
        p.hold_yaw(rat0, [-300.0, 0.0, 0.0], 0.0);
        p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
        assert_ne!(p.lock_state().2, 2, "L1 pressed while raising must not set HARD");
    }
    assert_eq!((p.lock_state().0, p.lock_state().2), (i32::from(rat0), 0), "L1 held across raise must lock once raised");
}

/// 24.6 (#91 small): flicking with nobody on that side keeps the locked target even if it sits outside `aiming_gather`.
#[test]
fn lock_flick_keeps_target_when_none_on_that_side() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.give(set.f(PEGS), 100);
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    for _ in 0..40 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-300.0, 0.0, 0.0], 0.0);
    for _ in 0..45 {
        let s = p.state();
        let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.set_value(16, 100_000.0);
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-300.0, 0.0, 0.0], 0.0);
    p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.lock_state().0, i32::from(rat0), "must lock rat0 initially");
    // Move rat0 to arm's length slightly behind the camera plane (ahead < 0, still in reach) so aiming_gather excludes it, then flick right.
    p.hold_yaw(rat0, [20.0, 60.0, 0.0], 0.0);
    p.step(Some(&Input { held: L1, look: [0.9, 0.0], ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.lock_state().0, i32::from(rat0), "flick with nobody on that side must keep locked target outside gather view");
}

/// 24.6 (#97.1 Must 1): inside close range (< 28 u horizontally), behind-view shoulder offset fades smoothly
/// instead of clamping `fwd2 = 1.0f` and whipping yaw sideways (~+88 deg).
#[test]
fn lock_close_range_behind_does_not_whip() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.give(set.f(PEGS), 100);
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    for _ in 0..40 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.step(Some(&Input { pressed: R2, ..Default::default() }), PICTURE).unwrap();
    p.put([0.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [-20.0, 0.0, 0.0], 0.0);
    for _ in 0..45 {
        let s = p.state();
        let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.set_value(16, 100_000.0);
    for _ in 0..20 {
        p.put([0.0, 0.0, 0.0]);
        p.hold_yaw(rat0, [-20.0, 0.0, 0.0], 0.0);
        p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(p.lock_state().0, i32::from(rat0));
    let s = p.state();
    // Facing -X is yaw = +-PI (sin = 0, cos = -1); a +88 deg whip drives |sin(yaw)| near 1.0.
    assert!(s.yaw.cos() < -0.8 && s.yaw.sin().abs() < 0.45, "close behind lock whipped sideways: yaw={} pitch={}", s.yaw, s.pitch);
}

/// 24.6 (#97.1 Must 2): locked target just inside `reach` at `height * 0.6` stays locked on frame 2.
#[test]
fn lock_reach_boundary_matches_acquire_and_hold() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.give(set.f(PEGS), 100);
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    for _ in 0..40 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.put([1000.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [0.0, 0.0, 0.0], 0.0);
    for _ in 0..45 {
        let s = p.state();
        let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    let eye_z = p.state().head[2];
    let h = p.walkers().into_iter().find(|w| w.0 == rat0).unwrap().3;
    let reach = 2500.0f32;
    let dz_mid = eye_z - h * 0.6;
    let dx = (reach * reach - dz_mid * dz_mid).sqrt() - 0.15;
    assert!(dx * dx + dz_mid * dz_mid < reach * reach && dx * dx + eye_z * eye_z > reach * reach, "bad boundary setup: eye_z={eye_z} h={h} dx={dx}");
    p.set_value(16, 100_000.0);
    // Step with dt = 0.001 s so the enemy cannot walk across the ~1 u gap between height*0.6 and height*0.0 reach spheres.
    p.put([1000.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [1000.0 - dx, 0.0, 0.0], 0.0);
    p.step(Some(&Input { held: L1, ..Default::default() }), 0.001).unwrap();
    assert_eq!(p.lock_state().0, i32::from(rat0), "frame 1 must acquire inside reach at height*0.6");
    p.put([1000.0, 0.0, 0.0]);
    p.hold_yaw(rat0, [1000.0 - dx, 0.0, 0.0], 0.0);
    p.step(Some(&Input { held: L1, ..Default::default() }), 0.001).unwrap();
    assert_eq!(p.lock_state().0, i32::from(rat0), "frame 2 must not drop target at same reach boundary");
}

/// 24.6 (#97.1 Must 3): repeated flicks with nobody on that side while locked target is occluded must NOT reset unseen timer.
#[test]
fn lock_flick_does_not_reset_unseen_timer() {
    let set = lock_aim_set();
    let list = errands(tale::ERRANDS);
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let mut p = set.yard(&list);
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.give(set.f(PEGS), 100);
    p.step(Some(&Input { pressed: R1, ..Default::default() }), PICTURE).unwrap();
    for _ in 0..40 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.put([0.0, 400.0, 0.0]);
    p.hold_yaw(rat0, [-100.0, 400.0, 0.0], 0.0);
    for _ in 0..45 {
        let s = p.state();
        let turn = if s.yaw.cos() > 0.0 { 1.0 } else { (s.yaw.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-s.pitch * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.set_value(16, 100_000.0);
    p.put([0.0, 400.0, 0.0]);
    p.hold_yaw(rat0, [-100.0, 400.0, 0.0], 0.0);
    p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.lock_state().0, i32::from(rat0), "must lock rat0 in front of occluder wall");
    // Move rat0 behind x=-150 wall (still in gather frustum/reach) and flick right every 12 frames (0.4 s) for 2 s.
    for k in 0..60 {
        p.put([0.0, 400.0, 0.0]);
        p.hold_yaw(rat0, [-250.0, 400.0, 0.0], 0.0);
        let stick = if k >= 10 && k % 12 == 0 { 0.9 } else { 0.0 };
        p.step(Some(&Input { held: L1, look: [stick, 0.0], ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(p.lock_state().0, 0, "occluded target must still drop after UNSEEN_DROP despite repeated flicks");
}
