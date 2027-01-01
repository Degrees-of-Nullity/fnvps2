//! Coming back to a moment of the story: after death, and from a save (docs/invariants.md, 12).

use kilnlight::tale::{self, more};
use playcheck::menus::button::{CIRCLE, DOWN, SELECT, START};
use playcheck::playing::{CROSS, errands, good, numbered, one_save_each, Files, Input, Playing, State, UP};
use playcheck::sever::{self, SEVER_CUT, SEVER_HEAD};
use story::Op;
use story::small::{call, id, n};

const PICTURE: f32 = 1.0 / 29.97;
/// `Page::Title`.
const TITLE: i32 = 1;

struct Set {
    files: Files,
    story: story::Story,
}
fn set() -> Set {
    set_with(|_| ())
}
/// The tale with something changed in it.
fn set_with(change: impl FnOnce(&mut story::Story)) -> Set {
    let mut t = tale::make();
    change(&mut t.story);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
}
fn stand(p: &mut Playing, pictures: usize) -> State {
    (0..pictures).fold(p.state(), |_, _| p.step(Some(&Input::default()), PICTURE).unwrap())
}

/// 12.1: what had begun before the moment that one comes back to does not begin again: here the tile that the player stands on.
#[test]
fn who_comes_back_onto_the_tile_did_not_step_on_it_again() {
    let set = set();
    let step = set.f(id::STEP);
    let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
    while p.step(None, PICTURE).unwrap().errand < 5 {} // it has gone there
    stand(&mut p, 30);
    let there = p.state().feet;
    assert_eq!(p.own(step, 0), 1.0, "it stands on the tile: {:?}", p.state());
    p.keep();
    stand(&mut p, 8);
    // From somewhere else, and from the tile itself.
    for away in [150.0, 0.0] {
        p.put([there[0] + away, there[1], there[2]]);
        stand(&mut p, 8);
        p.hurt(1e6);
        let s = stand(&mut p, 90);
        assert!(p.fight().health > 0.0 && (s.feet[0] - there[0]).abs() < 2.0, "back on the tile: {s:?}");
        assert_eq!(p.own(step, 0), 1.0, "told again after it came back from {away} away");
    }
    assert_eq!(p.deaths(), 2);
    p.put([there[0] + 150.0, there[1], there[2]]);
    stand(&mut p, 8);
    p.put(there);
    stand(&mut p, 8);
    assert_eq!(p.own(step, 0), 2.0, "but who really steps on it again is noticed");
}

const STORY: u32 = 0x1234_5678; // the checksum of a story file; which one does not matter here

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}

/// 12.2: whoever saves at a calm moment and goes on from there after a new start comes to the same end. 12.3: at once everything is as it was.
#[test]
fn a_saved_game_comes_to_the_same_end() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let everybody = everybody(&set);
    let play = |every: usize| {
        let mut p = Playing::new(&set.files, &list, None);
        let (mut saves, mut largest, mut refused, mut pictures) = (0, 0, 0, 0);
        let (mut stood, mut moved) = (vec![], 0);
        while (p.state().errand as usize) < tale::ERRANDS.len() {
            pictures += 1;
            assert!(pictures < 60_000, "it never ends: {:?}", p.state());
            let s = p.step(None, PICTURE).unwrap();
            assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "a save every {every} pictures, picture {pictures}: {s:?}");
            for (who, was, sat) in gone_on(&p, &std::mem::take(&mut stood)) {
                // Whoever would have sat down or got up in this very picture, or the next, may: the same game without the last save says so.
                let now = p.walker(who).unwrap();
                let mut twin = Playing::new(&set.files, &list, None);
                let too = (1..=pictures + 1).any(|i| {
                    twin.step(None, PICTURE).unwrap();
                    if i % every == 0 && i + 1 < pictures {
                        twin.save(STORY).into_iter().for_each(|s| twin.take(&s, STORY));
                    }
                    let (at, _, sits) = twin.walker(who).unwrap_or(([1e6; 3], 0.0, 0));
                    i >= pictures && sits == now.2 && (at[0] - now.0[0]).hypot(at[1] - now.0[1]) < 15.0
                });
                moved += 1;
                assert!(too, "{who} should be at {was:?} ({sat}), and is at {now:?} after loading: a save every {every} pictures, picture {pictures}");
            }
            if pictures % every != 0 {
                continue;
            }
            let Some(save) = p.save(STORY) else {
                refused += 1;
                continue;
            };
            saves += 1;
            largest = largest.max(save.len());
            let (state, digest, arms) = (p.story_state().to_vec(), p.digest(), p.fight());
            stood = where_they_are(&p, &everybody);
            p.take(&save, STORY);
            assert_eq!(p.digest(), digest);
            let other = p.story_state().iter().zip(&state).filter(|(a, b)| a != b).count();
            assert!(other <= 1, "{other} bytes of the state are different"); // a door that somebody would have shut
            // Within the third of a second in which one weapon is lowered for another, the other one is up at once: the rounds of both are in the state.
            assert_eq!(p.fight().out, arms.out);
            assert!(p.fight().loaded == arms.loaded || p.fight().weapon != arms.weapon);
        }
        (p.digest(), saves, refused, largest, pictures, moved)
    };
    let without = play(usize::MAX);
    println!("without: {without:?}");
    // Not more often: a way that is being looked for is not saved, so the player of code would never get one.
    for every in [11, 17, 29, 47, 100, 333] {
        let with = play(every);
        println!("every {every}: {with:?}");
        assert_eq!(with.0, without.0);
        assert!(with.1 > 0 && with.3 < 8192 && with.5 <= 1, "hardly ever does somebody get up just then");
    }
}
type There = (story::Form, [f32; 3], i32); // who, where, and whether they sit
fn everybody(set: &Set) -> Vec<story::Form> {
    [id::POTTER, id::CAT].iter().chain(&kilnlight::rats::more::RATS).map(|&i| set.f(i)).collect()
}
fn where_they_are(p: &Playing, who: &[story::Form]) -> Vec<There> {
    who.iter().filter_map(|&w| p.walker(w).map(|(at, _, sits)| (w, at, sits))).collect()
}
/// Nobody has gone on by more than a step.
fn still_there(p: &Playing, before: &[There], when: &str) {
    if let Some((who, was, sat)) = gone_on(p, before).into_iter().next() {
        panic!("{who} should be at {was:?} ({sat}), and is at {:?} after loading: {when}", p.walker(who));
    }
}
fn gone_on(p: &Playing, before: &[There]) -> Vec<There> {
    let on = |&&(who, was, sat): &&There| {
        let (now, _, sits) = p.walker(who).expect("still there");
        (now[0] - was[0]).hypot(now[1] - was[1]) >= 15.0 || sits != sat
    };
    before.iter().filter(on).copied().collect()
}

/// 4.7: whoever comes to a map knows nothing of it yet, also when the game was loaded meanwhile and only the player of code lives on.
#[test]
fn no_map_has_the_number_of_an_earlier_one() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &list, None);
    let (mut last, mut seen, mut saves) = (0, vec![], 0);
    for picture in 1.. {
        let s = p.step(None, PICTURE).unwrap();
        if s.loads != last {
            last = s.loads;
            assert!(!seen.contains(&s.map), "picture {picture}, room {}: the map {} after {seen:?}", s.room, s.map);
            seen.push(s.map);
        }
        if s.errand as usize == tale::ERRANDS.len() {
            break;
        }
        if picture % 60 == 0 {
            if let Some(save) = p.save(STORY) {
                p.take(&save, STORY);
                saves += 1;
            }
        }
    }
    assert!(saves > 10 && seen.len() > saves, "{saves}, {seen:?}");
}

/// 12.11: the page of a lock is in no save, so there is none while it is open.
#[test]
fn nobody_saves_while_a_lock_is_picked() {
    let set = set();
    let orders = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &orders, None);
    let mut picking = 0;
    while (p.state().errand as usize) < tale::ERRANDS.len() {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!(s.failed, 0, "{s:?}");
        if s.page == playcheck::menus::Page::Lock as i32 {
            picking += 1;
            assert!(p.save(STORY).is_none(), "the page is in no save");
        }
    }
    assert!(picking > 10, "{picking}");
}

/// 12.2 at every single moment: the story is played once for each picture at which one can save, with one save there.
#[test]
fn one_save_at_any_moment_leads_to_the_same_end() {
    let set = set();
    let everybody = everybody(&set);
    let (mut saves, mut seated) = (0, 0);
    // With the trade and without: she sits longer when nobody buys.
    let all = tale::ERRANDS;
    for list in [all.to_vec(), [&all[..5], &all[10..25], &all[5..6], &all[25..]].concat()] {
        // The player waits first, else all is done before she has sat down.
        let list = [vec![(4, 0, 90)], list].concat();
        let orders = errands(&list);
        // Without a save: where everybody is in each picture.
        let mut usual = vec![];
        let mut p = Playing::new(&set.files, &orders, None);
        while (p.state().errand as usize) < list.len() {
            assert_eq!(p.step(None, PICTURE).unwrap().failed, 0, "{:?}", p.state());
            usual.push(where_they_are(&p, &everybody));
        }
        let (without, ends) = one_save_each(&set.files, &orders, PICTURE, 1, |p, picture, at| {
            if picture == at.wrapping_add(1) {
                // To sit down or get up takes one picture, and may come one later.
                let was = |i: usize| usual.get(i).map_or(&[][..], |v| v);
                let same = |&(who, was, sat): &There| p.walker(who).is_some_and(|(now, _, sits)| sits == sat && (now[0] - was[0]).hypot(now[1] - was[1]) < 15.0);
                let other: Vec<_> = was(picture).iter().filter(|w| !same(w)).filter(|w| !was(at).iter().any(|v| v.0 == w.0 && same(v))).copied().collect();
                still_there(p, &other, &format!("saved in picture {at}"));
            }
        });
        let bad: Vec<_> = ends.iter().filter(|e| (e.errand, e.digest) != (list.len() as i32, without.digest)).collect();
        assert!(bad.is_empty(), "{} do not come to the same end: {bad:?}", bad.len());
        saves += ends.len();
        seated += ends.iter().filter(|e| usual[e.at].iter().any(|s| s.2 != 0)).count();
    }
    println!("{saves} pictures with a save, in {seated} of them somebody sits");
    assert!(saves > 1000 && seated > 50);
}

/// Whether somebody stands in a trigger is first asked roughly, for most are far away. That changes nothing: worked out here from its size and how it is
/// turned, for the player all around it.
#[test]
fn a_trigger_is_as_large_as_it_says_however_it_is_turned() {
    let (mut inside, mut outside, mut far) = (0, 0, 0);
    for seed in 0..12u64 {
        let mut r = seed * 7919 + 1;
        let mut between = |a: f32, b: f32| a + (b - a) * random(&mut r);
        let half = [between(10.0, 50.0), between(10.0, 50.0), between(30.0, 220.0)];
        let turn = [between(-1.5, 1.5), between(-1.5, 1.5), between(-3.0, 3.0)];
        let mut middle = [0.0; 3];
        let set = set_with(|s| {
            let me = s.known_form(id::ME).unwrap();
            let at = s.placed.iter().find(|p| p.form == me).unwrap().at;
            middle = [at[0], at[1], at[2] + between(-40.0, 160.0)];
            tile_at(s, id::ME, middle, id::ME);
            let step = s.known_form(id::STEP).unwrap();
            let tile = s.placed.iter_mut().find(|p| p.form == step).unwrap();
            (tile.half, tile.turn) = (half, turn);
        });
        let axes = playcheck::playing::standing(turn);
        let mut p = Playing::new(&set.files, &[], None);
        stand(&mut p, 5);
        for _ in 0..500 {
            p.put([middle[0] + between(-250.0, 250.0), middle[1] + between(-250.0, 250.0), 1.0]);
            let feet = stand(&mut p, 1).feet;
            let Some(told) = p.inside(set.f(id::STEP)) else { continue };
            let truly = [10.0, 62.0, 114.0].iter().any(|up| {
                let to = [feet[0] - middle[0], feet[1] - middle[1], feet[2] + up - middle[2]];
                (0..3).all(|k| (0..3).map(|i| to[i] * axes[k][i]).sum::<f32>().abs() < half[k] + [18.0, 18.0, 5.0][k])
            });
            assert_eq!(told, truly, "{feet:?}, a box of {half:?} turned by {turn:?} at {middle:?}");
            inside += i32::from(told);
            outside += i32::from(!told);
            far += i32::from(told && (0..2).any(|k| (feet[k] - middle[k]).abs() > half[0] + half[1]));
        }
    }
    println!("{inside} times inside, {far} of them farther than two sides are long, {outside} times outside");
    assert!(inside > 300 && outside > 1000 && far > 30);
}

/// 12.1 the other way round: what begins just after the moment that one comes back to does begin: here somebody steps onto the tile.
#[test]
fn who_steps_onto_it_just_after_is_noticed() {
    // The player on the way to it, and the potter who goes to the kiln from the beginning.
    let to_the_kiln = set_with(|s| {
        tile_at(s, id::POTTER, [150.0, -5.0, 0.0], id::POTTER);
        let [kiln, day] = [id::KILN, id::IDLE].map(|i| s.known_form(i).unwrap());
        let p = s.packages.iter_mut().find(|p| p.form == day).unwrap();
        (p.kind, p.r#where, p.at) = (6, 0, kiln);
        let potter = s.known_form(id::POTTER).unwrap();
        s.placed.iter_mut().find(|p| p.form == potter).unwrap().at = [-250.0, 100.0, 0.0]; // so she comes there when the first words are over
    });
    for (who, set, list) in [("the player", set(), &tale::ERRANDS[..5]), ("the potter", to_the_kiln, &[])] {
        let list = errands(&[list, &[(4, 0, 120)]].concat());
        let step = set.f(id::STEP);
        // The picture at which the tile told of it, and how often it had at the end.
        let play = |save_at: usize| {
            let mut p = Playing::new(&set.files, &list, None);
            let mut first = usize::MAX;
            for picture in 0.. {
                let s = p.step(None, PICTURE).unwrap();
                if p.own(step, 0) > 0.0 {
                    first = first.min(picture);
                }
                if s.failed != 0 || s.errand as usize == list.len() / 12 {
                    break;
                }
                if picture == save_at {
                    let save = p.save(STORY)?;
                    p.take(&save, STORY);
                }
            }
            Some((first, p.own(step, 0)))
        };
        let (first, times) = play(usize::MAX).unwrap();
        assert_eq!(times, 1.0, "{who}, without a save");
        let mut tried = 0;
        for at in first - 12..first + 3 {
            let Some((_, times)) = play(at) else { continue };
            assert_eq!(times, 1.0, "{who} steps onto it in picture {first}, saved in picture {at}");
            tried += 1;
        }
        println!("{who} steps onto it in picture {first}, {tried} saves around it");
        assert!(tried > 10);
    }
}

/// Who comes when somebody else has gone did not stand where that one stood. Here the potter goes as soon as she is on the tile, and the cat comes,
/// far from it; the tile listens for the cat to leave.
#[test]
fn who_comes_did_not_stand_where_another_one_stood() {
    let set = set_with(|s| {
        tile_at(s, id::POTTER, [-60.0, -20.0, 0.0], id::CAT);
        s.blocks.iter_mut().find(|b| b.event == story::Event::OnTriggerEnter as u16).unwrap().event = story::Event::OnTriggerLeave as u16;
        let [potter, cat, step, day] = [id::POTTER, id::CAT, id::STEP, id::IDLE].map(|i| s.known_form(i).unwrap());
        s.placed.iter_mut().find(|p| p.form == cat).unwrap().flags |= 1; // not there yet
        let change = s.place(&call(call(n(), Some(potter), "Disable", &[]), Some(cat), "Enable", &[]));
        let p = s.packages.iter_mut().find(|p| p.form == day).unwrap();
        (p.kind, p.r#where, p.at, p.end) = (6, 0, step, change);
    });
    let mut p = Playing::new(&set.files, &[], None);
    stand(&mut p, 60);
    assert!(p.walker(set.f(id::POTTER)).is_none() && p.walker(set.f(id::CAT)).is_some());
    assert_eq!(p.own(set.f(id::STEP), 0), 0.0, "the cat has never been there");
}

/// 12.1, once more the other way round: who comes just after the moment of the save was not there before, and nobody stood in what was not there. Here a
/// script lets the cat come, onto the tile, or the tile, under the player.
#[test]
fn what_comes_just_after_is_noticed() {
    for (who, comes) in [(id::CAT, id::CAT), (id::ME, id::STEP)] {
        let set = set_with(|s| {
            let [who_, comes, day] = [who, comes, id::IDLE].map(|i| s.known_form(i).unwrap());
            let at = |f: story::Form, s: &story::Story| s.placed.iter().find(|p| p.form == f).unwrap().at;
            let wheel = s.placed.iter().find(|p| p.kind == 2 && p.at == tale::AT_THE_WHEEL).unwrap().form;
            let there = at(who_, s);
            tile_at(s, who, there, who);
            s.placed.iter_mut().find(|p| p.form == comes).unwrap().flags |= 1; // not there yet
            let comes = s.place(&call(n(), Some(comes), "Enable", &[]));
            let p = s.packages.iter_mut().find(|p| p.form == day).unwrap(); // when the potter has come to her wheel
            (p.kind, p.r#where, p.at, p.end) = (6, 0, wheel, comes);
        });
        let step = set.f(id::STEP);
        let play = |save_at: usize| {
            let mut p = Playing::new(&set.files, &[], None);
            let mut first = usize::MAX;
            for picture in 0..400 {
                stand(&mut p, 1);
                if p.own(step, 0) > 0.0 {
                    first = first.min(picture);
                }
                if picture == save_at {
                    let save = p.save(STORY)?;
                    p.take(&save, STORY);
                }
            }
            Some((first, p.own(step, 0)))
        };
        let (first, times) = play(usize::MAX).unwrap();
        assert_eq!(times, 1.0, "{who}, without a save");
        let saves: Vec<_> = (first - 6..first + 3).filter_map(|at| play(at).map(|p| (at, p.1))).collect();
        println!("{who} is noticed in picture {first}; saved at, and how often it was: {saves:?}");
        assert!(saves.len() > 6 && saves.iter().all(|s| s.1 == 1.0), "{who}: {saves:?}");
    }
}

/// More people than there is room for: who is among them stays while nobody else is much nearer, also after loading. Here they stand in a circle, and the
/// player walks up and down in its middle.
#[test]
fn who_is_here_does_not_change_all_the_time() {
    const MANY: u32 = 14;
    let middle = [0.0, 0.0, 0.0];
    let set = set_with(|s| {
        let [potter, back] = [id::POTTER, more::DOOR_BACK].map(|i| s.known_form(i).unwrap());
        let her = *s.placed.iter().find(|p| p.form == potter).unwrap();
        let place = s.placed.iter().find(|p| p.form == back).unwrap().place;
        let kind = s.define(9000, story::Kind::Person, s.persons.len());
        let base = *s.persons.iter().find(|p| p.form == her.base).unwrap();
        s.persons.push(story::Person { form: kind, packages: 0, ..base });
        for i in 0..MANY {
            let a = i as f32 * std::f32::consts::TAU / MANY as f32;
            let form = s.define(9001 + i, story::Kind::Placed, s.placed.len());
            s.placed.push(story::Placed { form, base: kind, place, instance: story::NO_INSTANCE, at: [middle[0] + 200.0 * a.cos(), middle[1] + 200.0 * a.sin(), 0.0], ..her });
        }
    });
    let mut p = Playing::new(&set.files, &errands(&[(1, more::DOOR, 0)]), None);
    while p.state().errand < 1 || p.state().room != 1 { p.step(None, PICTURE).unwrap(); }
    p.put(middle);
    stand(&mut p, 40);
    let here = |p: &Playing| (0..MANY).filter(|i| p.walker(set.f(9001 + i)).is_some()).collect::<Vec<_>>();
    let first = here(&p);
    assert!(first.len() < MANY as usize && first.len() > 8, "{first:?}");
    for i in 0..20 {
        p.put([middle[0] + if i % 2 == 0 { 9.0 } else { -9.0 }, middle[1], middle[2]]);
        stand(&mut p, 40);
        if i % 5 == 4 {
            let save = p.save(STORY).expect("a calm moment");
            p.take(&save, STORY);
            stand(&mut p, 1);
        }
        assert_eq!(here(&p), first, "after {i} times");
    }
}

/// 12.11: while a severed part flies, nothing is saved.
#[test]
fn nobody_saves_while_a_severed_part_flies() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    stand(&mut p, 120);
    let her = set.f(id::POTTER);
    p.kill(her);
    stand(&mut p, 420);
    assert!(p.save(STORY).is_some(), "a settled corpse is a calm moment");
    assert!(sever::hit(&mut p, her, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.4], false), "the head comes off");
    assert!(p.save(STORY).is_none(), "a flying severed part must block saving");
}

/// 12.2 for those far away, who are looked after one by one: the last of them gets a turn, however often one saves.
#[test]
fn those_far_away_get_their_turn() {
    let set = set_with(|s| {
        let last = s.placed.iter().rposition(|p| p.kind == 1).unwrap();
        let base = s.placed[last].base;
        let [gate, day] = [more::GATE, id::IDLE].map(|i| s.known_form(i).unwrap());
        let (first_package, packages) = s.links([day]);
        let kind = s.persons.iter_mut().find(|p| p.form == base).unwrap();
        (kind.first_package, kind.packages) = (first_package, packages as u16);
        let p = s.packages.iter_mut().find(|p| p.form == day).unwrap();
        (p.kind, p.r#where, p.at) = (6, 0, gate);
        s.placed[last].flags = 0;
        let looks = s.place(&call(n(), Some(s.placed[last].form), "EvaluatePackage", &[]));
        s.blocks.iter_mut().find(|b| b.event == story::Event::GameMode as u16).unwrap().code = looks;
    });
    let last = set.story.placed.iter().rev().find(|p| p.kind == 1).unwrap();
    let [gate_x, gate_y, _] = set.story.placed.iter().find(|p| p.form == set.f(more::GATE)).unwrap().at;
    for every in [usize::MAX, 3, 2] {
        let mut p = Playing::new(&set.files, &[], None);
        let mut saves = 0;
        for picture in 1..1200 {
            stand(&mut p, 1);
            if let Some(save) = (picture % every == 0).then(|| p.save(STORY)).flatten() {
                p.take(&save, STORY);
                saves += 1;
            }
        }
        let at = p.place(last.form);
        assert!((at[0] - gate_x).hypot(at[1] - gate_y) < 5.0, "with {saves} saves it is at {at:?}, was at {:?}", last.at);
    }
}

/// 12.1 for plans: what is done is not done again, neither after loading nor when the player comes back into the room. Here who reaches the kiln
/// gives the player a peg.
#[test]
fn a_plan_that_is_done_is_not_done_again() {
    let pegs = kilnlight::rats::more::PEGS;
    let set = set_with(|s| {
        let [me, pegs, stoke] = [id::ME, pegs, id::STOKE].map(|i| s.known_form(i).unwrap());
        let gives = s.place(&call(n(), Some(me), "AddItem", &[i32::from(pegs), 1]));
        s.packages.iter_mut().find(|p| p.form == stoke).unwrap().end = gives;
    });
    let (me, pegs) = (set.f(id::ME), set.f(pegs));
    let burns = tale::ERRANDS.iter().position(|e| e.0 == 3 && e.2 == 30).unwrap() + 1;
    let list = [&tale::ERRANDS[..burns], &[(4, 0, 40), (1, more::DOOR, 0), (1, more::DOOR_BACK, 0), (4, 0, 5)]].concat();
    let mut p = Playing::new(&set.files, &errands(&list), None);
    while (p.state().errand as usize) < burns { p.step(None, PICTURE).unwrap(); }
    let before = p.count(me, pegs);
    while (p.state().errand as usize) < burns + 1 { p.step(None, PICTURE).unwrap(); }
    let had = p.count(me, pegs);
    println!("{before}, then {had} pegs");
    let save = p.save(STORY).expect("a calm moment");
    p.take(&save, STORY);
    stand(&mut p, 300);
    assert_eq!(p.count(me, pegs), had, "done again after loading");
    while (p.state().errand as usize) < list.len() { p.step(None, PICTURE).unwrap(); }
    assert_eq!(p.count(me, pegs), had, "done again after leaving and coming back");
}

/// 12.1 for a plan to talk to the player: once it is over it does not begin again after loading.
#[test]
fn nobody_comes_again_to_say_what_was_said() {
    let set = set_with(|s| {
        let [day, greet] = [id::IDLE, id::TOPICS[0]].map(|i| s.known_form(i).unwrap());
        let p = s.packages.iter_mut().find(|p| p.form == day).unwrap();
        (p.kind, p.topic) = (15, greet);
    });
    let mut p = Playing::new(&set.files, &errands(&[(4, 0, 300)]), None);
    let mut pages = 0;
    while p.state().errand < 1 {
        pages += i32::from(p.step(None, PICTURE).unwrap().page != 0);
    }
    assert!(pages > 20, "she never came: {pages}");
    let quiet = |p: &mut Playing| (0..600).all(|_| stand(p, 1).page == 0);
    assert!(quiet(&mut p), "it is over");
    let save = p.save(STORY).expect("a calm moment");
    p.take(&save, STORY);
    assert!(quiet(&mut p), "she has come again");
}

/// Somebody sits in the hall while the player is in the yard, and gets up without being seen: because a script puts them somewhere else, or because
/// they have something else to do now.
#[test]
fn nobody_takes_a_seat_along() {
    for moved in [true, false] {
        let mut wheel = 0;
        let set = set_with(|s| {
            tile_at(s, more::DOOR_BACK, [396.0, 0.0, 0.0], id::ME);
            let [potter, step, quest, stool, day, stoke] = [id::POTTER, id::STEP, id::QUEST, more::HER_STOOL, id::IDLE, id::STOKE].map(|i| s.known_form(i).unwrap());
            wheel = s.placed.iter().find(|p| p.kind == 2 && p.at == tale::AT_THE_WHEEL).unwrap().form;
            let mut code = if moved { call(n(), Some(potter), "MoveTo", &[i32::from(step)]) } else { call(call(n(), None, "SetStage", &[i32::from(quest), 30]), Some(potter), "EvaluatePackage", &[]) };
            code.append(&n().int(i32::from(potter)).call("GetSitting", 0, true).with(Op::SetOwn, 0)); // what scripts are told about her
            let code = s.place(&code);
            let steps = s.blocks.iter_mut().find(|b| b.event == story::Event::OnTriggerEnter as u16).unwrap();
            (steps.code, steps.event) = (code, if moved { steps.event } else { story::Event::OnTrigger as u16 });
            for (plan, to) in [(day, stool), (stoke, wheel)] {
                let p = s.packages.iter_mut().find(|p| p.form == plan).unwrap();
                (p.kind, p.r#where, p.at) = (6, 0, to);
            }
        });
        let potter = set.f(id::POTTER);
        let list = [(4, 0, 100), (1, more::DOOR, 0), (4, 0, 100), (1, more::DOOR_BACK, 0), (4, 0, 2)];
        let mut p = Playing::new(&set.files, &errands(&list), None);
        while p.state().errand < 1 { p.step(None, PICTURE).unwrap(); }
        let (stool, _, sits) = p.walker(potter).unwrap();
        assert_eq!(sits, 1, "she sits: {stool:?}");
        while p.state().room != 1 { p.step(None, PICTURE).unwrap(); }
        let near = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[1] - b[1]) < 100.0;
        if moved {
            p.step(None, PICTURE).unwrap();
            p.step(None, PICTURE).unwrap();
            let (at, _, sits) = p.walker(potter).expect("she is in the yard now");
            assert!(sits == 0 && near(at, [396.0, 0.0, 0.0]), "{at:?} {sits}");
        } else {
            p.step(None, PICTURE).unwrap();
            assert_ne!(p.own(set.f(id::STEP), 0), 0.0, "she still sits when the player comes into the yard");
            while p.state().errand < 3 { p.step(None, PICTURE).unwrap(); }
            assert_eq!(p.own(set.f(id::STEP), 0), 0.0, "and has got up");
            while p.state().errand < 5 { p.step(None, PICTURE).unwrap(); }
            let (at, _, sits) = p.walker(potter).expect("she is in the hall");
            assert!(sits == 0 && near(at, tale::AT_THE_WHEEL), "{at:?} {sits}, the wheel is {wheel}");
        }
    }
}

/// 12.3: the options too, which are not a part of the story.
#[test]
fn the_options_come_back() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
    let usual = p.options(None);
    let other = [usual[0] + 3, 1 - usual[1], 1 - usual[2], 0, usual[4] + 4];
    p.options(Some(other));
    let save = p.save(STORY).unwrap();
    let mut p = Playing::new(&set.files, &[], None);
    assert_eq!(p.options(None), usual);
    p.take(&save, STORY);
    stand(&mut p, 3);
    assert_eq!(p.options(None), other);

    // A save from before one could choose how loud sounds and music are has nothing there, and is as good.
    let mut old = save.clone();
    old[52..54].fill(0);
    let mut sum = !0u32;
    for b in &old[12..] {
        sum ^= u32::from(*b);
        (0..8).for_each(|_| sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 });
    }
    sum = !sum;
    old[8..12].copy_from_slice(&sum.to_le_bytes());
    let mut p = Playing::new(&set.files, &[], None);
    p.take(&old, STORY);
    assert_eq!(p.options(None), [other[0], other[1], other[2], usual[3], usual[4]]);
}

/// 49.1: a new game over another, as the console begins it after Leave to the title: exactly the options that the title showed, the view
/// among them; and a new game besides, as the first was.
#[test]
fn a_new_game_over_another_begins_with_what_the_title_showed() {
    let set = set();
    let still = |p: &mut Playing, n: usize| {
        (0..n).for_each(|_| _ = p.step(Some(&Input::default()), PICTURE).unwrap());
    };
    let press = |p: &mut Playing, b: u16| {
        p.step(Some(&Input { held: b, pressed: b, ..Input::default() }), PICTURE).unwrap();
        still(p, 10); // the page hears, and the button is up
    };
    // The story's own beginning comes first: while its first look holds the eyes, the view is its. The first picture after it.
    let after_the_look = |p: &mut Playing| {
        (0..600).find_map(|_| {
            let s = p.step(Some(&Input::default()), PICTURE).unwrap();
            (s.led == 0).then_some(s)
        }).expect("the story's first look ends")
    };
    let mut fresh = Playing::new(&set.files, &[], None);
    let usual = fresh.options(None);
    let first = fresh.story_state().to_vec();

    // Somebody played, and chose otherwise at the title.
    let mut p = Playing::new(&set.files, &[], None);
    still(&mut p, 90);
    p.options(Some([usual[0] + 3, 1 - usual[1], 1 - usual[2], 0, usual[4] + 4]));
    let other = p.options(None);
    assert_ne!(other, usual);
    p.title();
    still(&mut p, 10);
    assert_eq!(p.cursor().0, TITLE, "the title is shown");
    press(&mut p, UP); // round to Options
    press(&mut p, CROSS);
    (0..3).for_each(|_| press(&mut p, DOWN));
    press(&mut p, CROSS); // View: from behind
    assert_eq!(p.state().behind, 1, "the page shows from behind");
    press(&mut p, CIRCLE);
    assert_eq!((p.cursor().0, p.cursor().2), (TITLE, 3), "back at the title, the mark on Options");

    // New game: exactly what the title showed.
    p.again();
    assert_eq!(p.options(None), other, "the options of the title");
    let begun = p.story_state().to_vec();
    let differs: Vec<usize> = begun.iter().zip(&first).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
    assert_eq!(differs.len(), 1, "a new game as the first, but for the view: {differs:?}");
    let s = after_the_look(&mut p);
    assert_eq!((s.behind, s.page), (1, 0), "seen from behind, and no page");
    assert_eq!(p.options(None), other);

    // The first game of all begins as ever: the usual options, and from the first person.
    let mut first = Playing::new(&set.files, &[], None);
    assert_eq!(after_the_look(&mut first).behind, 0);
    assert_eq!((fresh.options(None), first.options(None)), (usual, usual));
}

/// 24.4: pad shake option persists in SaveHeader::zero[0] and legacy zero bytes default to on.
#[test]
fn shake_option_persists_across_saves() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
    assert!(p.shake_option(None), "default on");
    p.shake_option(Some(false));
    let save = p.save(STORY).unwrap();
    let mut p2 = Playing::new(&set.files, &[], None);
    p2.take(&save, STORY);
    stand(&mut p2, 2);
    assert!(!p2.shake_option(None), "saved off stays off");

    let mut old = save;
    old[54] = 0; // SaveHeader::zero[0] == 0 in saves from before 24.4
    let mut sum = !0u32;
    for b in &old[12..] {
        sum ^= u32::from(*b);
        (0..8).for_each(|_| sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 });
    }
    old[8..12].copy_from_slice(&(!sum).to_le_bytes());
    let mut p3 = Playing::new(&set.files, &[], None);
    p3.take(&old, STORY);
    assert!(p3.shake_option(None), "legacy save defaults shake to on");
}

/// 24.9: Hints option and learned bits persist in SaveHeader::zero[2..3], and legacy zero bytes default Hints to on.
#[test]
fn hints_option_and_learned_persist_across_saves() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
    assert!(p.hints_option(None), "Hints default on");
    assert_eq!(p.hints_state().0, 0);
    p.hints_option(Some(false));
    p.step(Some(&Input { pressed: 512, ..Default::default() }), PICTURE).unwrap(); // R1 draws weapon -> learns bit 0
    assert_eq!(p.hints_state().0 & 1, 1, "drawing learns Hint 1");
    let save = p.save(STORY).unwrap();
    let mut p2 = Playing::new(&set.files, &[], None);
    p2.take(&save, STORY);
    stand(&mut p2, 2);
    assert!(!p2.hints_option(None), "saved off stays off");
    assert_eq!(p2.hints_state().0 & 1, 1, "learned bit persists across save/load");

    let mut old = save;
    old[56] = 0; // SaveHeader::zero[2] == 0 in saves from before 24.9
    old[57] = 0; // SaveHeader::zero[3] == 0
    let mut sum = !0u32;
    for b in &old[12..] {
        sum ^= u32::from(*b);
        (0..8).for_each(|_| sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 });
    }
    old[8..12].copy_from_slice(&(!sum).to_le_bytes());
    let mut p3 = Playing::new(&set.files, &[], None);
    p3.take(&old, STORY);
    assert!(p3.hints_option(None), "legacy save defaults Hints to on");
    assert_eq!(p3.hints_state().0, 0, "legacy save starts with no learned hints");
}

/// 24.6: "Aim: lock / free" persists in SaveHeader::zero[4] and legacy zero defaults to lock (on).
#[test]
fn lock_option_persists_across_saves() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
    assert!(p.lock_option(None), "lock defaults on");
    p.lock_option(Some(false));
    let save = p.save(STORY).unwrap();
    let mut p2 = Playing::new(&set.files, &[], None);
    p2.take(&save, STORY);
    stand(&mut p2, 2);
    assert!(!p2.lock_option(None), "saved free aim stays free");

    let mut old = save;
    old[58] = 0; // SaveHeader::zero[4] == 0 in saves from before 24.6
    let mut sum = !0u32;
    for b in &old[12..] {
        sum ^= u32::from(*b);
        (0..8).for_each(|_| sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 });
    }
    old[8..12].copy_from_slice(&(!sum).to_le_bytes());
    let mut p3 = Playing::new(&set.files, &[], None);
    p3.take(&old, STORY);
    assert!(p3.lock_option(None), "legacy save defaults Aim to lock");
}

/// 24.11: closing page opens once after 20 s calm when 00104EAE or 0015EC5B is won (not failed), restarts on taking an item or opening the bag, and persists in SaveHeader::zero[1].
#[test]
fn ending_page_opens_once_after_20s_calm_and_persists() {
    let set = set_with(|s| {
        let q = s.define(0x0010_4eae, story::Kind::Quest, s.quests.len());
        s.quests.push(story::Quest { form: q, ..Default::default() });
    });
    let q = set.f(0x0010_4eae);
    let pegs = set.f(kilnlight::rats::more::PEGS);
    let mut p = Playing::new(&set.files, &[], None);
    stand(&mut p, 10);
    // Failed completion (COMPLETED | FAILED = 6) must never open the closing page.
    p.set_quest_flags(q, 6);
    let s = stand(&mut p, 660); // 22 s
    assert!(!p.ended() && s.page == 0, "failed quest must not end: {s:?}");
    // Won completion (COMPLETED = 2): still closed at 15 s.
    p.set_quest_flags(q, 2);
    let s_early = stand(&mut p, 450); // 15 s
    assert!(!p.ended() && s_early.page == 0, "must wait 20 s calm: {s_early:?}");
    // Taking an item restarts the full 20 s countdown.
    p.give(pegs, 1);
    let s_item = stand(&mut p, 540); // 18 s after item (33 s after win)
    assert!(!p.ended() && s_item.page == 0, "taking an item must restart 20 s wait: {s_item:?}");
    // Opening and closing the bag restarts the 20 s countdown too.
    let s_bag = p.step(Some(&Input { pressed: SELECT, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(s_bag.page, 3, "SELECT opens Page::BOOK (3): {s_bag:?}");
    let s_closed = p.step(Some(&Input { pressed: CIRCLE, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(s_closed.page, 0, "CIRCLE closes Page::BOOK: {s_closed:?}");
    let s_after_bag = stand(&mut p, 540); // 18 s after closing bag
    assert!(!p.ended() && s_after_bag.page == 0, "open bag must restart 20 s wait: {s_after_bag:?}");
    let s_end = stand(&mut p, 90); // 21 s after closing bag
    assert!(p.ended() && s_end.page == 17, "Page::ENDING (17) expected: {s_end:?}");
    // Close with CROSS; world remains open and page never opens again.
    p.step(Some(&Input { pressed: CROSS, ..Default::default() }), PICTURE).unwrap();
    let s_after = stand(&mut p, 660);
    assert!(p.ended() && s_after.page == 0, "world stays open and page shows once: {s_after:?}");
    // Save persists ended bit in SaveHeader::zero[1].
    let save = p.save(STORY).expect("calm save");
    let mut p2 = Playing::new(&set.files, &[], None);
    p2.take(&save, STORY);
    let s_loaded = stand(&mut p2, 660);
    assert!(p2.ended() && s_loaded.page == 0, "loaded game must not reopen closing page: {s_loaded:?}");
}

/// The tale with the tile of its trigger somewhere else, listening to somebody else.
fn with_the_tile_at(place: u32, at: [f32; 3], who: u32) -> Set {
    set_with(|s| tile_at(s, place, at, who))
}
fn tile_at(s: &mut story::Story, place: u32, at: [f32; 3], who: u32) {
    {
        let [step, who, there] = [id::STEP, who, place].map(|i| s.known_form(i).unwrap());
        let of = s.placed.iter().find(|p| p.form == there).unwrap().place;
        let tile = s.placed.iter_mut().find(|p| p.form == step).unwrap();
        (tile.place, tile.at) = (of, at);
        let mut steps: Vec<_> = s.blocks.iter_mut().filter(|b| b.event == story::Event::OnTriggerEnter as u16).collect();
        assert_eq!(steps.len(), 1);
        steps[0].filter = who;
    }
}

/// 12.1 for everybody else: here the potter stands on the tile.
#[test]
fn who_else_stood_there_does_not_step_on_it_again() {
    let set = with_the_tile_at(id::POTTER, [-60.0, -20.0, 0.0], id::POTTER);
    let step = set.f(id::STEP);
    let mut p = Playing::new(&set.files, &[], None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.own(step, 0) == 1.0 && p.save(STORY).is_some() }));
    let ([x, y, _], ..) = p.walker(set.f(id::POTTER)).unwrap();
    assert!((x + 60.0).abs() < 40.0 && (y + 20.0).abs() < 40.0, "she stands on it from the beginning: {x} {y}");
    let save = p.save(STORY).unwrap();
    p.take(&save, STORY);
    stand(&mut p, 200);
    assert_eq!(p.own(step, 0), 1.0, "told again");
}

/// 12.1 is for the one arrival after loading: who then goes through a door, and stands on something there, is noticed.
#[test]
fn the_next_room_is_entered_as_ever() {
    let set = with_the_tile_at(more::DOOR_BACK, [396.0, 0.0, 0.0], id::ME);
    let step = set.f(id::STEP);
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 10)]);
    for load in [false, true] {
        let mut p = Playing::new(&set.files, &list, None);
        assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
        if load {
            let save = p.save(STORY).unwrap();
            p.take(&save, STORY);
        }
        while p.state().errand < 2 { p.step(None, PICTURE).unwrap(); }
        assert_eq!((p.state().room, p.own(step, 0)), (1, 1.0), "loaded: {load}");
    }
}

/// 12.11: only in a calm moment: what is not in a save is not going on. Not in a page, a talk or a scene, not on a seat or in a fight.
#[test]
fn one_saves_only_in_a_calm_moment() {
    let set = set();
    let mut seen = [0; 5]; // pages, scenes, seats, fights, calm ones
    let mut late = 0;
    for (behind, picture) in [(false, PICTURE), (true, 1.0 / 25.0)] {
        let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
        if behind {
            p.from_behind();
        }
        let mut before = (false, 0); // whether one could save, and the page
        while (p.state().errand as usize) < tale::ERRANDS.len() {
            let s = p.step(None, picture).unwrap();
            let f = p.fight();
            // A page whose talk is over is still up for one picture.
            assert!(!before.0 || before.1 == 0 || s.page != before.1, "saved behind page {}: {s:?}", s.page);
            let hot = [s.page != 0, s.led != 0, s.seat != 0, f.foes != 0];
            (0..4).for_each(|i| seen[i] += i32::from(hot[i]));
            let can = p.save(STORY).is_some();
            assert!(!can || !hot[1..3].contains(&true), "{hot:?} {s:?}");
            // A rat that has just died counts as one that fights until its next thought (11.5).
            late = if can && hot[3] { late + 1 } else { 0 };
            assert!(late <= 17, "saved in a fight: {s:?}");
            seen[4] += i32::from(can);
            before = (can, s.page);
        }
    }
    println!("pages, scenes, seats, fights, saves: {seen:?}");
    assert!(seen.iter().all(|&n| n > 20));
}

/// 12.11 and 20.4: the book is a page, with its pages for a new level: one who saves has left it. Nothing goes on while it is open, but a
/// load closes it, and the game that was read there is not the game that comes back.
#[test]
fn nobody_saves_with_the_book_open() {
    let set = set();
    for page in [playcheck::menus::Page::Book, playcheck::menus::Page::Learn, playcheck::menus::Page::Perks] {
        let mut p = Playing::new(&set.files, &[], None);
        assert!((0..900).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }), "a calm moment comes");
        assert_eq!(p.state().page, 0);
        p.open_page(page, 0);
        let s = stand(&mut p, 4);
        assert_eq!(s.page, page as i32, "the page is up: {s:?}");
        assert!(p.save(STORY).is_none(), "a save behind {page:?}");
        p.open_page(playcheck::menus::Page::None, 0);
        assert_eq!(stand(&mut p, 2).page, 0, "closed");
        assert!(p.save(STORY).is_some(), "one who has left the book can save again");
    }
}

/// 12.11 again: not in the air, not dead, and not while something flies about that was hit: it would hang where it was.
#[test]
fn nobody_saves_what_is_still_falling() {
    let set = set_with(|s| {
        let jar = s.known_form(kilnlight::rats::more::JAR).unwrap();
        s.placed.iter_mut().find(|p| p.form == jar).unwrap().kind = 5; // now it is loose
    });
    let jar = set.f(kilnlight::rats::more::JAR);
    let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);

    // In the hall, at the first calm moment.
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }));
    let [x, y, _] = p.state().feet;
    p.put([x, y, 100.0]);
    let mut falls = 0;
    while stand(&mut p, 1).feet[2] > 0.0 {
        falls += 1;
        assert!(p.save(STORY).is_none(), "saved in the air: {:?}", p.state());
    }
    stand(&mut p, 2);
    assert!(falls > 5 && p.save(STORY).is_some(), "{falls}");

    // The jar is hit, and flies until it lies.
    let mut flies = 0;
    let mut was = p.place(jar);
    while (p.state().errand as usize) < tale::OUT + 3 {
        p.step(None, PICTURE).unwrap();
        let now = p.place(jar);
        if now != was {
            flies += 1;
            assert!(p.save(STORY).is_none() || p.place(jar)[2] == 0.0, "saved while it flies: {now:?}");
        }
        was = now;
    }
    assert!(flies > 5, "it never flew: {flies}");
    assert_eq!(p.place(jar)[2], 0.0, "it lies on the floor");

    // Dead, until the story is as it was before the fight.
    let (mut dead, deaths) = (0, p.deaths());
    p.hurt(10_000.0);
    while p.deaths() == deaths {
        dead += 1;
        assert!(dead < 200 && p.save(STORY).is_none(), "saved dead: {:?}", p.fight());
        stand(&mut p, 1);
    }
    assert!(dead > 5);
}

/// 12.3 has one exception: a door that somebody opened and has not shut yet is shut for who comes back, as it would be soon anyway.
#[test]
fn the_gate_behind_somebody_is_shut() {
    let set = set();
    let list = [&tale::ERRANDS[..tale::HUNTED], &[(1, more::GATE, 0), (4, 0, 5)]].concat();
    let mut p = Playing::new(&set.files, &errands(&list), None);
    while (p.state().errand as usize) < tale::HUNTED { p.step(None, PICTURE).unwrap(); } // the rats are dead
    let open = p.save(STORY).expect("a calm moment");
    assert!(p.state().open > 0.5, "the player has opened the gate: {:?}", p.state());
    while (p.state().errand as usize) < list.len() { p.step(None, PICTURE).unwrap(); }
    assert_eq!(p.state().open, 0.0, "and shut it");
    let [gx, gy, _] = kilnlight::yard::GATE;
    let middle = gx + kilnlight::yard::GATE_WIDE * 0.5;
    let through = |p: &mut Playing| {
        let there = playcheck::trips::trip(p, 1, [middle, gy - 250.0, 0.0], [middle, gy + 60.0, 0.0], 22.0);
        assert!(there.how == 0 && p.state().open > 0.5, "{:?}", p.state());
    };
    through(&mut p);
    let save = p.save(STORY).expect("a calm moment");
    let before = p.story_state().to_vec();
    p.take(&save, STORY);
    let other: Vec<_> = p.story_state().iter().zip(&before).filter(|(a, b)| a != b).collect();
    assert_eq!(other.len(), 1, "one flag: {other:?}");
    assert_eq!(stand(&mut p, 3).open, 0.0);
    // What was open for good in a save, or when the player came back from death, stays so, whoever has just opened it.
    through(&mut p);
    p.take(&open, STORY);
    assert_eq!(stand(&mut p, 3).open, 1.0);
}
/// The same after death, which does not load the room again: somebody has opened the gate that was open for good, and the potter, put there by a script,
/// keeps it open until the player is back and she is where she was.
#[test]
fn a_gate_that_was_open_is_open_again_after_death() {
    let set = set_with(|s| {
        tile_at(s, more::DOOR_BACK, [150.0, 250.0, 0.0], id::ME);
        let [gate, potter] = [more::GATE, id::POTTER].map(|i| s.known_form(i).unwrap());
        let puts = s.place(&call(n(), Some(potter), "MoveTo", &[i32::from(gate)]));
        s.blocks.iter_mut().find(|b| b.event == story::Event::OnTriggerEnter as u16).unwrap().code = puts;
    });
    let list = [(4, 0, 100), (1, more::DOOR, 0), (1, more::GATE, 0), (4, 0, 60), (4, 0, 5), (1, more::GATE, 0), (4, 0, 60), (0, id::STEP, 0)];
    let mut p = Playing::new(&set.files, &errands(&list), None);
    while p.state().errand < 4 { p.step(None, PICTURE).unwrap(); }
    assert_eq!(p.state().open, 1.0, "the player has opened it");
    p.keep();
    while p.state().errand < 7 { p.step(None, PICTURE).unwrap(); }
    assert_eq!(p.state().open, 0.0, "and shut it");
    while (p.state().errand as usize) < list.len() { p.step(None, PICTURE).unwrap(); }
    stand(&mut p, 5);
    let [gx, gy, _] = kilnlight::yard::GATE;
    let middle = gx + kilnlight::yard::GATE_WIDE * 0.5;
    assert_eq!(playcheck::trips::trip(&mut p, 1, [middle, gy - 250.0, 0.0], [middle, gy + 60.0, 0.0], 22.0).how, 0);
    p.hurt(1e6);
    while p.deaths() == 0 {
        assert!(p.state().open > 0.5, "somebody has opened it, and she keeps it open: {:?}, she is at {:?}", p.state(), p.walker(set.f(id::POTTER)));
        stand(&mut p, 1);
    }
    let s = stand(&mut p, 60);
    assert!(s.open == 1.0 && p.walker(set.f(id::POTTER)).is_none(), "{s:?}");
}

/// 12.10: the same with the buttons: saved in the pause to a card, played on for a while, and then either loaded in the pause, or the console
/// was off and it is loaded in the title.
#[test]
fn saved_and_loaded_with_the_buttons() {
    const SAVE: (u32, u32, i32) = (9, 0, 0);
    const LOAD: (u32, u32, i32) = (10, 0, 0);
    let set = set();
    let all = tale::ERRANDS;
    let run = |list: &[(u32, u32, i32)], card: Option<[Option<Vec<u8>>; 4]>| {
        let mut p = Playing::new(&set.files, &errands(list), None);
        if let Some(c) = card {
            p.insert(&c);
            p.title();
        }
        for i in 0.. {
            let s = p.step(None, PICTURE).unwrap();
            assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "picture {i}: {s:?}, {list:?}");
            if s.errand as usize == list.len() {
                break;
            }
            assert!(i < 60_000, "it never ends: {s:?}");
        }
        (p.digest(), p.card())
    };
    let plain = run(all, None).0;
    let (mut sizes, mut state) = (vec![], 0);
    // Not in the middle of a talk or a trade: nobody saves there.
    for at in (0..=all.len()).filter(|&i| all.get(i).is_none_or(|e| ![2, 12, 13].contains(&e.0))) {
        let lost = &all[at..(at + 3).min(all.len())];
        let (_, card) = run(&[&all[..at], &[SAVE], lost].concat(), None);
        assert_eq!(card.each_ref().map(Option::is_some), [true, false, true, true], "one save, and what the console's list shows");
        let save = card[0].as_ref().unwrap();
        sizes.push(save.len());
        state = u32::from_le_bytes(save[24..28].try_into().unwrap());
        assert_eq!(run(&[&[LOAD], &all[at..]].concat(), Some(card)).0, plain, "the console was off after errand {at}");
        assert_eq!(run(&[&all[..at], &[SAVE], lost, &[LOAD], &all[at..]].concat(), None).0, plain, "loaded in the pause, after errand {at}");
    }
    println!("saves of {sizes:?} bytes, for a state of {state}");
}

/// 12.20, 12.21, with the buttons: a card as it comes from the shop is formatted when the player says yes, and the save on it is good.
#[test]
fn a_new_card_with_the_buttons() {
    let set = set();
    for yes in [1, 0] {
        let mut p = Playing::new(&set.files, &errands(&[(9, 0, yes)]), None);
        p.new_card();
        let s = (0..600).fold(p.state(), |_, _| p.step(None, PICTURE).unwrap());
        assert_eq!((s.errand, s.failed), if yes == 1 { (1, 0) } else { (0, 1) }, "{s:?}");
        assert_eq!((p.card_is_raw(), p.card()[0].is_some()), (yes == 0, yes == 1));
    }
}

/// 12.25: who dies after a save by hand is back at it, or at a later calm moment; and hears which of the two (12.26). Then loading works, from the page.
#[test]
fn who_dies_after_a_save_by_hand_is_back_at_it() {
    let set = set();
    let until = |p: &mut Playing, errand: i32| {
        for i in 0.. {
            let s = p.step(None, PICTURE).unwrap();
            assert!(s.failed == 0 && i < 20_000, "{s:?}");
            if s.errand >= errand { break; }
        }
    };
    let dies = |p: &mut Playing| {
        let before = p.deaths();
        p.hurt(1e6);
        while p.deaths() == before { stand(p, 1); }
        stand(p, 3)
    };
    let list = [&tale::ERRANDS[..5], &[(9, 0, 0)]].concat();
    for loads in [false, true] {
        let mut p = Playing::new(&set.files, &errands(&list), None);
        stand(&mut p, 5);
        p.keep(); // a moment before the save
        until(&mut p, list.len() as i32);
        let there = p.state().feet;
        let away = |p: &mut Playing| {
            p.put([there[0] + 150.0, there[1], there[2]]);
            stand(p, 8);
        };
        let near = |s: &State| (s.feet[0] - there[0]).hypot(s.feet[1] - there[1]) < 5.0;
        away(&mut p);
        let s = dies(&mut p);
        assert!(near(&s), "{there:?}, {s:?}");
        assert_eq!(p.said_dead(), 2);
        stand(&mut p, 150);
        assert_eq!(p.said_dead(), 2, "five seconds later");
        if loads {
            away(&mut p);
            let before = p.state().loads;
            for b in [START, DOWN, DOWN, DOWN, CROSS, CROSS] {
                p.step(Some(&Input { pressed: b, held: b, ..Default::default() }), PICTURE).unwrap();
                stand(&mut p, 30);
            }
            let s = p.state();
            assert!(near(&s) && s.loads > before, "loaded after a death: {there:?}, {s:?}");
            away(&mut p);
            assert!(near(&dies(&mut p)));
            assert_eq!(p.said_dead(), 2, "what was loaded is what one saved");
        }
        // A calm moment after it is a later one.
        away(&mut p);
        p.keep();
        stand(&mut p, 5);
        p.put(there);
        let s = dies(&mut p);
        assert!((s.feet[0] - there[0] - 150.0).abs() < 5.0, "{s:?}");
        assert_eq!(p.said_dead(), 1);
    }
}

/// 12.4: a save that is not whole, or not of this story, is never taken for a good one.
#[test]
fn no_damaged_save_is_good() {
    let set = set();
    let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
    let mut at = |errand| loop {
        p.step(None, PICTURE).unwrap();
        if let (true, Some(save)) = (p.state().errand >= errand, p.save(STORY)) {
            break (save, p.story_state().len() as u32);
        }
    };
    let ((old, state), (new, _)) = (at(5), at(tale::OUT as i32));
    let (old, new) = (numbered(&old, 7), numbered(&new, 8));
    let is = |save: &[u8]| good(save, STORY, state);
    assert!(is(&old) && is(&new) && old != new);
    let mut r = 3;
    for i in 0..new.len() {
        let mut other = new.clone();
        other[i] ^= 1 << (random(&mut r) * 8.0) as usize;
        assert!(!is(&other), "byte {i} is another");
        assert!(!is(&new[..i]), "only {i} bytes");
        // The power went off while it was written over the old one.
        let torn: Vec<_> = new[..i].iter().chain(old.get(i..).unwrap_or_default()).copied().collect();
        assert!(!is(&torn) || torn == old || torn.starts_with(&new), "{i} bytes of the new one, then the old one");
    }
    let longer: Vec<_> = new.iter().copied().chain((0..500).map(|i| i as u8)).collect();
    assert!(is(&longer), "what is left of a longer one behind it does not matter");
    assert!(!good(&new, STORY + 1, state) && !good(&new, STORY, state + 16) && !is(&[]) && !is(&vec![0; 4096]));
}

/// Outdoors everybody is in the square of the land they stand in, as the player is, also when they walk from one into the next: scripts ask how far
/// somebody is, and for squares that lie apart they are told: too far to say. Here the borders of four squares meet in the middle of the yard.
#[test]
fn everybody_is_in_the_square_where_they_stand() {
    let set = set_with(|s| {
        let yard = s.places[1];
        let world = s.define(5000, story::Kind::World, 0);
        (s.places[1].world, s.places[1].x, s.places[1].y) = (world, 0, 0);
        for (i, (x, y)) in [(-1, 0), (0, -1), (-1, -1)].into_iter().enumerate() {
            let form = s.define(5001 + i as u32, story::Kind::Place, s.places.len());
            s.places.push(story::Place { form, world, x, y, ..yard });
        }
        // As a converter would write it.
        for p in s.placed.iter_mut().filter(|p| p.place == yard.form) {
            let at = [p.at[0], p.at[1]].map(|v| (v / 4096.0).floor() as i8);
            p.place = s.places.iter().find(|q| q.world == world && [q.x, q.y] == at).unwrap().form;
        }
    });
    let everybody = everybody(&set);
    let mut p = Playing::new(&set.files, &errands(&tale::ERRANDS[..tale::HUNTED]), None);
    let (mut last, mut crossed) = (vec![0; everybody.len()], 0);
    while (p.state().errand as usize) < tale::HUNTED {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!(s.failed, 0, "{s:?}");
        for (i, &who) in everybody.iter().enumerate() {
            let Some((at, ..)) = p.walker(who) else { continue };
            let (now, square) = (p.square(who), [at[0], at[1]].map(|v| (v / 4096.0).floor() as i8));
            let place = set.story.places.iter().find(|q| q.form == now).unwrap();
            assert!(s.room == 0 || [place.x, place.y] == square, "{who} at {at:?} is in {:?}", [place.x, place.y]);
            let outdoors = if place.world == 0 { 0 } else { now };
            crossed += i32::from(last[i] != 0 && outdoors != 0 && last[i] != outdoors);
            last[i] = outdoors;
        }
    }
    assert!(crossed >= 2, "{crossed}");
}

/// 21.17 with saves as they go to the card: the bread of this tale heals by the second, makes stronger and dulls the wits for a while. Whoever saves in that
/// time, at any picture, and comes back after a new start is at every later moment as whoever did not.
#[test]
fn what_works_goes_on_from_the_card() {
    let set = set_with(|s| {
        let bread = s.known_form(kilnlight::rats::more::BREAD).unwrap();
        let first_dose = s.doses.len() as u16;
        let dose = story::Dose { amount: 1, ..Default::default() };
        s.doses.extend([
            story::Dose { seconds: 40, value: 16, ..dose },
            story::Dose { amount: 2, seconds: 30, value: 5, how: story::DOSE_LENT, ..dose },
            story::Dose { seconds: 20, value: 9, how: story::DOSE_LENT | story::DOSE_TAKES, ..dose },
        ]);
        let i = s.items.iter().position(|i| i.form == bread).unwrap();
        (s.items[i].first_dose, s.items[i].doses) = (first_dose, 3);
    });
    let (bread, me, bytes) = (set.f(kilnlight::rats::more::BREAD), set.files.player(), set.story.bytes());
    // All values of the player, and how many things work.
    let now = |p: &Playing| {
        let mut look = storycheck::Play::new(&bytes).unwrap();
        look.load(p.story_state()).unwrap();
        ((0..77).map(|v| look.value(me, v)).collect::<Vec<_>>(), look.working().len())
    };
    let mut p = Playing::new(&set.files, &errands(&[]), None);
    stand(&mut p, 60);
    p.give(bread, 1);
    p.hurt(60.0);
    p.quick().aid = bread;
    let hurt = now(&p).0;
    for i in 0.. { // she may still be talking to the player
        p.step(Some(&Input { pressed: playcheck::menus::button::UP * (i % 2), ..Default::default() }), PICTURE).unwrap();
        if p.count(me, bread) == 0 {
            break;
        }
        assert!(i < 900);
    }
    let (mut all, mut saves, mut next) = (vec![], vec![], 5);
    for i in 0..1300 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        all.push(now(&p));
        if let (true, Some(save)) = (i >= next, p.save(STORY)) {
            saves.push((i, save));
            next = i + 97;
        }
    }
    assert_eq!((all[0].1, all[1299].1), (3, 0));
    assert_eq!((all[0].0[5], all[0].0[9]), (hurt[5] + 2.0, hurt[9] - 1.0));
    assert_eq!((all[1299].0[5], all[1299].0[9], all[1299].0[16]), (hurt[5], hurt[9], hurt[16] + 40.0));
    assert!(saves.len() > 9 && all[saves[4].0].1 == 3, "{:?}", saves.iter().map(|s| (s.0, all[s.0].1)).collect::<Vec<_>>());
    for (at, save) in saves {
        let mut p = Playing::new(&set.files, &errands(&[]), None);
        p.take(&save, STORY);
        assert_eq!(now(&p), all[at]);
        for (i, then) in all.iter().enumerate().skip(at + 1) {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            assert_eq!(&now(&p), then, "saved at picture {at}, picture {i}");
        }
    }
}

/// 12.27: matching NVForever `Game::player_in_combat` (`awareness.rs:1673`) and `fight_reaches_player` (`awareness.rs:1811`), only
/// active loaded living walkers (`!w.waits`, visible, not `DEAD`/`GHOST`/`ASLEEP`, health > 0) block saving.
#[test]
fn inactive_or_unloaded_enemies_do_not_block_saving() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let rat = set.f(kilnlight::rats::more::RATS[0]);
    let mut p = Playing::new(&set.files, &list, None);
    assert!((0..200).any(|_| { stand(&mut p, 1); p.save(STORY).is_some() }), "calm hall");
    // Rat is in room 1 (yard) while player is in room 0 (hall): not in g.people.list.
    assert!(p.walker(rat).is_none());
    p.enemies(rat);
    assert!(p.save(STORY).is_some(), "unloaded enemy in another room must not block saving");

    // Move into the yard where the rat is loaded and active.
    let mut p = Playing::new(&set.files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    stand(&mut p, 30);
    assert!(p.walker(rat).is_some());
    p.enemies(rat);
    assert!(p.save(STORY).is_none(), "active loaded enemy blocks saving");

    p.wait(rat, true);
    assert!(p.save(STORY).is_some(), "enemy without loaded ground (waits) must not block saving");
    p.wait(rat, false);
    assert!(p.save(STORY).is_none());

    for (flag, name) in [(1, "OFF"), (128, "GHOST"), (512, "ASLEEP")] {
        p.flags(rat, flag, 0);
        assert!(p.save(STORY).is_some(), "{name} enemy must not block saving");
        p.flags(rat, 0, flag);
        assert!(p.save(STORY).is_none(), "restored enemy blocks saving again");
    }

    p.kill(rat);
    assert!(p.save(STORY).is_some(), "dead enemy must not block saving");
}

/// 12.27: nobody can save while somebody shoots at them.
#[test]
fn nobody_saves_while_somebody_shoots_at_them() {
    const FIRES_THERE: u8 = 7;
    let set = set_with(|s| {
        let [kind, gun, pegs] = [kilnlight::rats::more::RAT_KIND, kilnlight::rats::more::PEG_GUN, kilnlight::rats::more::PEGS].map(|i| s.known_form(i).unwrap());
        let (first_item, _) = s.links([gun, 1, pegs, 60]);
        let rat = s.persons.iter_mut().find(|p| p.form == kind).unwrap();
        (rat.first_item, rat.items, rat.confidence) = (first_item, 2, 4);
        s.weapons.iter_mut().find(|w| w.item == gun).unwrap().spread = 5.0;
    });
    let list = errands(tale::ERRANDS);
    let who = set.f(kilnlight::rats::more::RATS[0]);
    let mut p = Playing::new(&set.files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    stand(&mut p, 30);
    kilnlight::rats::more::RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
    p.put([380.0, -250.0, 0.0]);
    p.enemies(who);
    let mut shots = 0;
    for _ in 0..600 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if p.foe(who).0 == 2 {
            assert!(p.save(STORY).is_none(), "saved while being shot at");
            if p.happens().iter().any(|h| !h.2 && h.0 == FIRES_THERE) {
                shots += 1;
                // Even without loaded ground (outdoor 1488..1536 land_sees band), an active attacker still blocks saving.
                p.wait(who, true);
                assert!(p.save(STORY).is_none(), "saved while a waiting enemy actively shoots at player");
                p.wait(who, false);
            }
        }
        if shots >= 2 {
            break;
        }
    }
    assert!(shots >= 2, "never got shot at: {shots}");
}

/// 12.27: nobody can save while somebody runs at them.
#[test]
fn nobody_saves_while_somebody_runs_at_them() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let who = set.f(kilnlight::rats::more::RATS[0]);
    let mut p = Playing::new(&set.files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    stand(&mut p, 30);
    kilnlight::rats::more::RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
    p.put([380.0, -250.0, 0.0]);
    p.enemies(who);
    let mut closer = 0;
    let mut last = None;
    for _ in 0..300 {
        let s = p.step(Some(&Input::default()), PICTURE).unwrap();
        if let Some((at, ..)) = p.walker(who) {
            let d = (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]);
            if p.foe(who).0 == 1 {
                assert!(p.save(STORY).is_none(), "saved while enemy runs at player (dist {d})");
                if last.is_some_and(|l| d < l - 0.1) {
                    closer += 1;
                }
            }
            last = Some(d);
        }
        if closer >= 10 {
            break;
        }
    }
    assert!(closer >= 10, "enemy never closed in: {closer}");
}

/// 12.28: who runs away from the player keeps them from saving for 20 s after the fight began and after their last blow, however well they see the player, and no longer;
/// for who fights nothing changes.
#[test]
fn who_runs_away_keeps_nobody_from_saving() {
    const HEALTH: i32 = 16;
    const STRUCK: usize = 25 * 30; // a rat that fights first is struck after so many pictures
    let list = errands(tale::ERRANDS);
    for (confidence, fights) in [(0, false), (1, true), (4, false)] {
        let set = set_with(|s| {
            let kind = s.known_form(kilnlight::rats::more::RAT_KIND).unwrap();
            let rat = s.persons.iter_mut().find(|p| p.form == kind).unwrap();
            (rat.confidence, rat.health, rat.aggression) = (confidence, if fights { 45 } else { 30_000 }, 0);
        });
        let [me, who, hands] = [id::ME, kilnlight::rats::more::RATS[0], kilnlight::rats::more::HANDS].map(|i| set.f(i));
        let mut p = Playing::new(&set.files, &list, None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        kilnlight::rats::more::RATS[1..].iter().for_each(|&r| p.kill(set.f(r)));
        stand(&mut p, 25 * 30); // it has struck nobody for long
        if fights { p.enemies(who) } else { p.hits(who, me, hands) }
        let from = if fights { STRUCK } else { 0 };
        let (mut first, mut near) = (None, 0);
        for k in 0..from + 50 * 30 {
            if fights && k == from {
                p.hits(who, me, hands);
            }
            // The player stays within sight of it.
            if let (0, Some((at, ..))) = (k % 60, p.walker(who)) {
                p.put([at[0] * 0.6, at[1] * 0.6, 0.0]);
            }
            p.step(Some(&Input::default()), PICTURE).unwrap();
            p.set_value(HEALTH, 100_000.0);
            if p.enemy(who).0 == 0 {
                break; // it has given up
            }
            near += 1;
            if confidence == 4 || k < from + 30 {
                assert!(p.save(STORY).is_none(), "picture {k}, confidence {confidence}: {:?}", p.foe(who));
            } else {
                assert_eq!(p.foe(who).0, 4, "it runs");
                first = first.or(p.save(STORY).map(|_| (k - from) as f32 * PICTURE));
            }
        }
        // Who fights and does not get near enough to strike is no less an enemy after half a minute.
        if confidence == 4 {
            p.put([-120.0, -300.0, 0.0]);
            p.enemies(who);
            for k in 0..30 * 30 {
                p.hold(who, [-320.0, -300.0, 0.0]);
                p.set_value(HEALTH, 100_000.0);
                p.step(Some(&Input::default()), PICTURE).unwrap();
                assert!(p.save(STORY).is_none(), "picture {k} of who cannot get near: {:?}", p.foe(who));
            }
            assert_eq!(p.foe(who).0, 1);
        }
        println!("confidence {confidence}: an enemy for {near} pictures, first saved after {first:?} s");
        assert!(near > from + 40 * 30, "it is no enemy any more: this trial says nothing");
        assert!(confidence == 4 || first.is_some_and(|s| (17.0..21.0).contains(&s)), "{first:?}");
    }
}

/// 12.29: who dies after loading, before there was a calm moment, is back at what was loaded.
#[test]
fn who_dies_right_after_loading_is_back_at_it() {
    let set = set();
    let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
    while p.step(None, PICTURE).unwrap().errand < 5 {}
    let save = (0..400).find_map(|_| { stand(&mut p, 1); p.save(STORY) }).expect("a calm moment");
    let there = p.state().feet;
    p.take(&save, STORY);
    p.hurt(1e6);
    let s = stand(&mut p, 90);
    assert!(p.deaths() == 1 && p.fight().health > 0.0, "{} deaths, {:?}", p.deaths(), p.fight());
    assert!((s.feet[0] - there[0]).hypot(s.feet[1] - there[1]) < 2.0, "{s:?}, saved at {there:?}");
}

/// 12.29: who dies in a new game before there was a calm moment begins it again. Nothing is kept in the first picture, for the player
/// falls in it.
#[test]
fn who_dies_before_any_calm_moment_begins_again() {
    let set = set();
    let mut whole = Playing::new(&set.files, &[], None);
    let began = stand(&mut whole, 1);
    let mut p = Playing::new(&set.files, &[], None);
    p.hurt(1e6);
    let s = stand(&mut p, 120);
    assert!(p.deaths() == 1 && p.fight().health == whole.fight().health, "{} deaths, {:?}", p.deaths(), p.fight());
    assert_eq!((s.room, s.feet), (began.room, began.feet), "where a new game begins");
}

/// 12.32: the last calm moment can be one right after a fight, with hardly any health left. Who dies next would be back with that, again and again.
#[test]
fn who_was_nearly_dead_is_back_with_a_quarter_of_the_health() {
    let set = set();
    for (left, back) in [(0.03, 0.25), (0.25, 0.25), (0.6, 0.6)] {
        let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
        while p.step(None, PICTURE).unwrap().errand < 5 {} // it has gone there, and nobody is at odds with it
        stand(&mut p, 30);
        let whole = p.fight().health;
        p.hurt(whole * (1.0 - left));
        p.keep();
        stand(&mut p, 5);
        assert!((p.fight().health - whole * left).abs() < 0.01, "{left}: {:?}", p.fight());
        p.hurt(1e6);
        stand(&mut p, 120);
        assert!(p.deaths() == 1 && (p.fight().health - whole * back).abs() < 0.01, "{left}: back with {} of {whole}", p.fight().health);
    }
}

/// 12.33: what slowly takes the health works on in the calm moment that was kept. Who died of it would die of it again after each coming back.
#[test]
fn who_died_of_slow_harm_does_not_die_of_it_again() {
    use kilnlight::rats::more::BREAD;
    let set = set_with(|s| {
        let bread = s.known_form(BREAD).unwrap();
        let first_dose = s.doses.len() as u16;
        s.doses.extend([
            story::Dose { amount: 20, seconds: 30, value: 16, how: story::DOSE_TAKES, ..Default::default() },
            story::Dose { amount: 1, seconds: 600, value: 9, how: story::DOSE_LENT | story::DOSE_TAKES, ..Default::default() },
            story::Dose { amount: 1, seconds: 600, value: 16, how: story::DOSE_LENT | story::DOSE_TAKES, ..Default::default() },
            story::Dose { amount: 1, seconds: 600, value: 16, ..Default::default() },
        ]);
        let i = s.items.iter().position(|i| i.form == bread).unwrap();
        (s.items[i].first_dose, s.items[i].doses) = (first_dose, 4);
    });
    let (bread, me, bytes) = (set.f(BREAD), set.files.player(), set.story.bytes());
    let works = |p: &Playing| {
        let mut look = storycheck::Play::new(&bytes).unwrap();
        look.load(p.story_state()).unwrap();
        look.working().len()
    };
    let mut p = Playing::new(&set.files, &errands(&[]), None);
    stand(&mut p, 60);
    p.give(bread, 1);
    p.quick().aid = bread;
    for i in 0.. { // she may still be talking to the player
        p.step(Some(&Input { pressed: playcheck::menus::button::UP * (i % 2), ..Default::default() }), PICTURE).unwrap();
        if p.count(me, bread) == 0 { break }
        assert!(i < 900);
    }
    let whole = p.fight().most;
    p.keep();
    assert_eq!(works(&p), 4);
    let died = (0..900).find(|_| { stand(&mut p, 1); p.deaths() == 1 }).expect("nobody dies of it: the test shows nothing");
    let back = (0..300).find(|_| { stand(&mut p, 1); p.fight().health > 0.0 }).expect("nobody comes back");
    stand(&mut p, 40 * 30);
    assert!(p.deaths() == 1 && p.fight().health >= 0.25 * whole, "back {back} pictures after {died}, and then {} deaths, {:?}", p.deaths(), p.fight());
    assert_eq!(works(&p), 3, "only the harm is over; what is lent is given back by itself");
}

/// 12.32: a new level gives health, so that whoever gains one as they die has some again. They are dead all the same, and are taken back like everybody else.
#[test]
fn a_level_gained_in_death_keeps_nobody_from_coming_back() {
    let set = set();
    for late in [0, 1, 20] { // in the same picture, in the next, and while they lie there, as when what they threw goes off
        let mut p = Playing::new(&set.files, &errands(&[]), None);
        stand(&mut p, 60);
        p.keep();
        let most = p.fight().most;
        p.hurt(1e6);
        stand(&mut p, late);
        p.award(1000.0);
        assert!(p.fight().health > 0.0 && p.fight().most > most, "no level, so the test shows nothing: {:?}", p.fight());
        stand(&mut p, 90);
        assert_eq!(p.deaths(), 1, "{late} pictures after: nobody takes them back, {:?}", p.fight());
        let has = p.fight().health;
        p.hurt(10.0);
        assert!((p.fight().health - has + 10.0).abs() < 0.01, "{late} pictures after: nothing can hurt them, {:?}", p.fight());
    }
}

/// 12.27: saved while an enemy is far away, and loaded: the enemy does the same as without the save.
#[test]
fn a_distant_enemy_is_the_same_after_loading() {
    let run = |load: bool| {
        let set = set();
        let rat = set.f(kilnlight::rats::more::RATS[0]);
        let list = errands(tale::ERRANDS);
        let mut p = Playing::new(&set.files, &list, None);
        let save = (0..400).find_map(|_| { p.step(Some(&Input::default()), PICTURE).unwrap(); p.save(1) });
        assert!(save.is_some() && p.walker(rat).is_none());
        p.enemies(rat);
        let save = p.save(1).expect("with an enemy far away one can save");
        if load {
            let state = p.story_state().to_vec();
            p.take(&save, 1);
            assert_eq!(p.story_state().iter().zip(&state).filter(|(a, b)| a != b).count(), 0);
        }
        let mut n = 0;
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 { n += 1; assert!(n < 60_000) }
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 { n += 1; assert!(n < 60_000) }
        let mut fights = 0;
        let mut told = vec![];
        for i in 0..600 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            fights += i32::from(p.foe(rat).0 > 0);
            if i % 60 == 0 { told.push((p.foe(rat).0, p.walker(rat).map(|w| w.0.map(|x| (x / 20.0).round() as i32)))) }
        }
        (fights, told)
    };
    let (without, with) = (run(false), run(true));
    println!("without {without:?}\nwith    {with:?}");
    assert!(without.0 > 0, "it never fights: this trial says nothing");
    assert!((without.0 - with.0).abs() < 60, "{without:?} against {with:?}");
}

/// 12.2: a thing switched on by a script is not told ON_LOAD again when loaded from a save.
#[test]
fn what_a_script_switches_on_is_not_loaded_again_from_a_save() {
    let set = set();
    let cat = set.f(id::CAT);
    let mut p = Playing::new(&set.files, &[], None);
    stand(&mut p, 120);
    assert_eq!(p.own(cat, 0), 0.0, "not here yet");
    p.show(cat, true);
    stand(&mut p, 2);
    assert_eq!(p.own(cat, 0), 1.0, "it came once");
    let save = p.save(STORY).expect("a calm moment");
    let mut q = Playing::new(&set.files, &[], None);
    q.take(&save, STORY);
    stand(&mut q, 1);
    assert_eq!(q.own(cat, 0), 1.0, "it came again when the game was loaded");
}
