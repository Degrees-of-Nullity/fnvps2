//! The yard of Kilnlight cut into squares, as the land outdoors is: the game must not notice.

mod squares;
mod walls;

use kilnlight::tale::{self, more};
use kilnlight::yard::{HALF_X, HALF_Y};
use squares::land;
use playcheck::playing::{errands, Files, Input, Playing, State, TRIANGLE};
use room::Room;
use story::small::id;
use story::{Kind, Package};

const PICTURE: f32 = 1.0 / 29.97;
const TOLD_BORDER: i32 = 9; // runtime/play/menu.h
const TOLD_OFF_DISC: i32 = 10;
/// The same tale, but the cat strolls about the yard.
fn tale() -> tale::Tale {
    let mut t = tale::make();
    let s = &mut t.story;
    let yard = s.form(id::YARD);
    let stroll = s.define(0x7001, Kind::Package, s.packages.len());
    s.packages.push(Package { form: stroll, kind: 5, r#where: 2, radius: 450.0, hour: 255, ..Default::default() });
    let (first_package, packages) = s.links([stroll]);
    let cat = s.form(id::CAT);
    let cat = s.forms[cat as usize].index as usize;
    (s.placed[cat].place, s.placed[cat].at, s.placed[cat].flags) = (yard, [-200.0, -200.0, 1500.0], 0);
    let kind = s.forms[s.placed[cat].base as usize].index as usize;
    (s.persons[kind].first_package, s.persons[kind].packages) = (first_package, packages as u16);
    s.persons[kind].flags |= 2; // it cannot die: whether a shot at somebody else hits it is chance
    t
}

fn files(whole: bool, slow: i32) -> (Files, story::Story) {
    files_of(tale(), whole, slow)
}

fn files_of(t: tale::Tale, whole: bool, slow: i32) -> (Files, story::Story) {
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let mut casts = t.casts.into_iter().map(Some);
    let first = casts.next().unwrap();
    let mut f = Files::new(&t.story.bytes(), &rooms[..1], &[first], &t.looks).unwrap().with_land(&land(&t.rooms[1], whole), casts.next().unwrap().as_deref()).unwrap();
    f.slow = slow;
    (f, t.story)
}

/// A room that an earlier disc left behind would push the land to a number that nobody goes to.
#[test]
fn a_room_too_many_is_refused() {
    let t = tale();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let with = |n: usize| Files::new(&t.story.bytes(), &rooms[..n], &casts[..n], &t.looks).unwrap().with_land(&land(&t.rooms[1], true), None);
    assert!(with(1).is_ok());
    assert!(with(2).is_err());
}

/// 10.5: the same deeds, however long the disc takes, and as in the yard in one piece (`a_player_of_code_lights_the_kiln`).
#[test]
fn the_kiln_is_lit_in_pieces_too() {
    let t = tale();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let list = errands(tale::ERRANDS);
    let play = |files: &Files| {
        let mut p = Playing::new(files, &list, None);
        let mut waited = 0;
        for _ in 0..30 * 400 {
            let s = p.step(None, PICTURE).unwrap();
            assert!(s.failed == 0 && s.feet[2] > -1.0 && (s.lost, s.faults, s.helped) == (0, 0, 0), "{s:?}");
            waited += s.waiting;
            if s.errand as usize == tale::ERRANDS.len() {
                break;
            }
        }
        let s = p.state();
        assert_eq!(s.errand as usize, tale::ERRANDS.len(), "{s:?}");
        (p.digest(), s.exchanges, waited)
    };
    let one = play(&Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap());
    for slow in [0, 20, 60] {
        let cut = play(&files(true, slow).0);
        println!("{slow} pictures to read a piece: {cut:08x?}");
        assert!(cut.1 >= 2 && cut.2 > 0, "the test sees too little");
        assert_eq!(cut.0, one.0);
    }
}

/// 10.5: wherever the player goes and however slow the disc is, everybody stays on the floor of the yard, those too who are where
/// none is loaded; and who waited goes on.
#[test]
fn nobody_falls_where_no_ground_is_loaded() {
    let (mut waiting, mut exchanges, mut kept, mut moved) = (0, 0, 0, 0.0f32);
    for seed in 0..48u32 {
        let (files, story) = files(false, [0, 10, 100, 100_000][seed as usize % 4]);
        let people: Vec<story::Form> = story.placed.iter().filter(|p| p.kind == 1).map(|p| p.form).collect();
        let mut r = u64::from(seed) * 7919 + 3;
        let mut random = || {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 40) as f32 / 16777216.0
        };
        let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
        let mut p = Playing::new(&files, &list, None);
        while p.step(None, PICTURE).unwrap().errand < 2 {}
        let mut input = Input::default();
        let mut before: Vec<Option<[f32; 3]>> = vec![None; people.len()];
        for i in 0..3000 {
            if i % 20 == 0 {
                input.walk = [random() * 1.4 - 0.7, random() * 1.6 - 0.4];
                input.look = [random() * 1.2 - 0.6, 0.0];
            }
            let s: State = p.step(Some(&input), PICTURE).unwrap();
            if s.room != 1 {
                break;
            }
            assert!(s.feet[2] > -1.0 && s.feet[0].abs() < HALF_X && s.feet[1].abs() < HALF_Y, "seed {seed}, picture {i}: {s:?}");
            assert_eq!(s.helped, 0);
            for (who, last) in people.iter().zip(&mut before) {
                let Some((feet, _, _)) = p.walker(*who) else { continue };
                assert!(feet[2] > -1.0, "seed {seed}, picture {i}: {who} falls: {feet:?}");
                if let Some(l) = last {
                    moved += (feet[0] - l[0]).hypot(feet[1] - l[1]);
                }
                *last = Some(feet);
            }
            waiting += s.waiting;
            (exchanges, kept) = (exchanges + i32::from(i == 2999) * s.exchanges, kept + i32::from(i == 2999) * s.kept);
        }
    }
    println!("waited {waiting} pictures, {exchanges} exchanges, {kept} steps taken back, people walked {moved:.0}");
    assert!(waiting > 1000 && exchanges > 50 && kept > 100 && moved > 1000.0, "the test sees too little");
}

/// 10.11: beyond the last square of the land there is ground for a while. Who saves there comes back to there.
#[test]
fn who_saves_beyond_the_last_square_can_go_on() {
    let t = tale();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let mut squares = land(&t.rooms[1], true);
    for i in (0..12).filter(|i| i % 4 == 0) {
        squares[96 + i * 32 + 4..][..4].fill(0); // nobody can be in these, says the file
    }
    let last = -HALF_X - 32.0 + 256.0;
    let mut files = Files::new(&t.story.bytes(), &rooms[..1], &[Some(t.casts[0].clone())], &t.looks).unwrap().with_land(&squares, Some(&t.casts[1])).unwrap();
    files.slow = 10;
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let mut beyond = 0;
    for y in [-250.0, -100.0, 0.0, 100.0, 250.0] {
        p.put([last + 60.0, y, 0.0]);
        for i in 0..240 {
            let s = p.state();
            let walk = [-s.yaw.sin(), -s.yaw.cos()]; // to the west, wherever one looks
            p.step(Some(&Input { walk, ..Default::default() }), PICTURE).unwrap();
            let Some(save) = p.save(1).filter(|_| i % 8 == 0) else { continue };
            let there = p.state();
            let mut q = Playing::new(&files, &[], None);
            q.take(&save, 1);
            for _ in 0..5 {
                let s = q.step(Some(&Input::default()), PICTURE).unwrap_or_else(|e| panic!("{e}: {there:?}"));
                assert!(s.room == 1 && s.feet[2] > -1.0 && (0..2).all(|k| (s.feet[k] - there.feet[k]).abs() < 0.1), "{s:?} and was {there:?}");
            }
            beyond += i32::from(there.feet[0] < last);
        }
    }
    assert!(beyond > 20, "{beyond}: the test sees too little");
}

/// 10.10: who is on the way to somewhere comes, though no ground is loaded where they are and the player does not go to them.
#[test]
fn who_has_no_ground_comes_all_the_same() {
    for kind in [6, 1, 7] { comes(kind); }
}
fn comes(kind: u8) {
    let mut t = tale();
    let s = &mut t.story;
    let cat = s.form(id::CAT);
    let cat = s.forms[cat as usize].index as usize;
    let to = s.form(more::DOOR_BACK);
    let goes = s.packages.iter_mut().find(|p| p.kind == 5 && p.radius == 450.0).unwrap();
    (goes.kind, goes.r#where, goes.at, goes.target, goes.radius) = (kind, 0, to, to, 0.0);
    let door = s.placed[s.forms[to as usize].index as usize].at;
    let far = [if door[0] > 0.0 { -430.0 } else { 430.0 }, if door[1] > 0.0 { -330.0 } else { 330.0 }, 0.0];
    s.placed[cat].at = far;
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let mut casts = t.casts.into_iter().map(Some);
    let first = casts.next().unwrap();
    let mut files = Files::new(&t.story.bytes(), &rooms[..1], &[first], &t.looks).unwrap().with_land(&land(&t.rooms[1], false), casts.next().unwrap().as_deref()).unwrap();
    files.slow = 100_000; // nothing is loaded but where the player came in
    let who = t.story.form(id::CAT);
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let (mut waited, mut left) = (0, f32::MAX);
    for _ in 0..30 * 40 {
        waited += p.step(Some(&Input::default()), PICTURE).unwrap().waiting;
        let at = p.walker(who).unwrap().0;
        assert!(at[2] > -1.0 && at[2] < 60.0, "{at:?}");
        left = (at[0] - door[0]).hypot(at[1] - door[1]);
    }
    println!("from {far:?} to {door:?}: {left:.0} are left, {waited} pictures without ground");
    assert!(waited > 30, "the test sees too little");
    assert!(left < 200.0, "kind {kind}: it has not come: {left:.0} are left");
}

/// The yard with the cat in one corner and `people` more, a package that sends the cat to the other corner, and a stroll that is its own.
fn sent(people: u32) -> (Files, story::Form, story::Form, [f32; 3], [f32; 3]) {
    let mut t = tale();
    let s = &mut t.story;
    let (cat, potter, yard) = (s.form(id::CAT), s.form(id::POTTER), s.form(id::YARD));
    let back = s.form(more::DOOR_BACK);
    let door = s.placed[s.forms[back as usize].index as usize].at;
    // Both corners are far from the door, and everybody else stands in front of it.
    let side = if door[0] > 0.0 { -1.0 } else { 1.0 };
    let (from, to) = ([430.0 * side, -330.0, 0.0], [430.0 * side, 330.0, 0.0]);
    let i = s.forms[cat as usize].index as usize;
    s.placed[i].at = from;
    let her = *s.placed.iter().find(|p| p.form == potter).unwrap();
    let base = *s.persons.iter().find(|p| p.form == her.base).unwrap();
    let kind = s.define(0x7100, Kind::Person, s.persons.len());
    s.persons.push(story::Person { form: kind, packages: 0, factions: 0, items: 0, flags: base.flags & !2, health: 1000, ..base });
    for k in 0..people + 1 {
        let form = s.define(0x7101 + k, Kind::Placed, s.placed.len());
        let at = if k == people { to } else { [door[0] + 40.0 * (k % 4) as f32 * side + 40.0 * side, door[1] - 60.0 + 40.0 * (k / 4) as f32, 0.0] };
        s.placed.push(story::Placed { form, base: kind, place: yard, instance: story::NO_INSTANCE, at, flags: 0, ..her });
    }
    let mark = s.form(0x7101 + people);
    let goes = s.define(0x7002, Kind::Package, s.packages.len());
    s.packages.push(Package { form: goes, kind: 6, r#where: 0, at: mark, hour: 255, ..Default::default() });
    (files_of(t, true, 0).0, cat, goes, from, to)
}
fn far(a: [f32; 3], b: [f32; 3]) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]) }
/// Sends the cat half a second before the player comes out of the hall.
fn sends<'a>(f: &'a Files, list: &'a [u8], cat: story::Form, goes: story::Form) -> Playing<'a> {
    let mut p = Playing::new(f, list, None);
    let mut pictures = 0;
    while p.step(None, PICTURE).unwrap().room != 1 { pictures += 1 }
    let mut p = Playing::new(f, list, None);
    for _ in 0..pictures - 15 { p.step(None, PICTURE).unwrap(); }
    p.order(cat, goes);
    while p.state().room != 1 { p.step(None, PICTURE).unwrap(); }
    p
}
const OUT: &[(u32, u32, i32)] = &[(1, more::DOOR, 0), (4, 0, 60)];

/// 10.47: whom a script has just sent is on the way when the player comes out of a door, not there already.
#[test]
fn who_was_just_sent_is_on_the_way() {
    let (f, cat, goes, from, to) = sent(0);
    let list = errands(OUT);
    let mut p = sends(&f, &list, cat, goes);
    let mut last = p.walker(cat).expect("it is here").0;
    assert!(far(last, from) < 150.0, "it began at {from:?} and is at {last:?} at once");
    for _ in 0..30 * 30 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let now = p.walker(cat).unwrap().0;
        assert!(far(now, last) < 30.0, "it jumps from {last:?} to {now:?}");
        last = now;
        if p.person_probe(cat).unwrap().1[4] == i32::from(goes) { break }
    }
    assert!(far(last, to) < 100.0, "it was sent to {to:?} and is at {last:?}");
}

/// 10.48: who has done what a script ordered stays with it for 14.4 seconds, and only then goes about their own.
#[test]
fn an_order_that_is_done_holds_for_a_while() {
    let (f, cat, goes, _, _) = sent(0);
    let list = errands(OUT);
    let mut p = sends(&f, &list, cat, goes);
    let plan = |p: &Playing| { let i = p.person_probe(cat).unwrap().1; (i[1] == i32::from(goes), i[4] == i32::from(goes)) };
    let mut waited = 0;
    while plan(&p) != (true, true) {
        assert!(plan(&p).0 && waited < 30 * 30, "after {waited} pictures: {:?}", plan(&p));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        waited += 1;
    }
    let mut held = 0;
    while plan(&p).0 {
        assert!(held < 30 * 30, "it never goes about its own");
        p.step(Some(&Input::default()), PICTURE).unwrap();
        held += 1;
    }
    let held = held as f32 * PICTURE;
    assert!((14.3..15.6).contains(&held), "{held} s");
}

/// 10.48: ordered once more while it still stands there, it is sent and done once more: nobody is left with an order for good.
#[test]
fn an_order_given_again_is_done_again() {
    let (f, cat, goes, _, to) = sent(0);
    let list = errands(OUT);
    let mut p = sends(&f, &list, cat, goes);
    let done = |p: &Playing| p.person_probe(cat).unwrap().1[4] == i32::from(goes);
    for round in 0..3 {
        for waited in 0.. {
            if done(&p) { break }
            assert!(waited < 30 * 30, "round {round}: never done");
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert!(far(p.walker(cat).unwrap().0, to) < 100.0);
        p.order(cat, goes);
        assert!(!done(&p));
    }
}

/// 10.49: whom nobody sees arrives one day, too, to the last step, and is done with it.
#[test]
fn who_travels_unseen_arrives() {
    let (f, cat, goes, from, to) = sent(14);
    let list = errands(OUT);
    let mut p = sends(&f, &list, cat, goes);
    for pictures in 0.. {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let (at, now) = p.person_probe(cat).unwrap();
        if pictures > 60 { assert!(p.walker(cat).is_none(), "somebody sees it: the test sees too little") }
        if now[4] == i32::from(goes) {
            assert!(far([at[3], at[4], 0.0], to) < 1.0, "done, but at {at:?}");
            break;
        }
        assert!(pictures < 30 * 60, "from {from:?} to {to:?}, and still at {at:?}");
    }
}

/// 10.12: who follows or accompanies somebody keeps near them, however these run, and stands when they do.
#[test]
fn who_accompanies_somebody_stays_with_them() {
    for kind in [7, 1] {
        let mut t = tale();
        let me = t.story.placed.iter().find(|p| p.kind == 1).unwrap().form;
        let goes = t.story.packages.iter_mut().find(|p| p.kind == 5 && p.radius == 450.0).unwrap();
        (goes.kind, goes.r#where, goes.target, goes.radius) = (kind, 255, me, 128.0);
        let cat = t.story.form(id::CAT);
        let cat = t.story.forms[cat as usize].index as usize;
        t.story.placed[cat].at = [-200.0, -200.0, 0.0];
        let (files, mut story) = files_of(t, true, 0);
        let who = story.form(id::CAT);
        let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
        let mut p = Playing::new(&files, &list, None);
        while p.step(None, PICTURE).unwrap().errand < 2 {}
        let apart = |p: &Playing| { let (at, me) = (p.walker(who).unwrap().0, p.state().feet); (at[0] - me[0]).hypot(at[1] - me[1]) };
        for _ in 0..30 * 12 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
        assert!(apart(&p) < 200.0, "kind {kind}: {:.0} away from who stands, {:?} from {:?}", apart(&p), p.walker(who), p.state().feet);
        // Then the player goes from corner to corner of the yard, and waits a little in each: whoever is with them comes along.
        let (mut far, mut went, mut before) = (0, 0.0, p.state().feet);
        for i in 0..30 * 160 {
            let [x, y] = [[-330.0, -230.0], [330.0, 230.0], [-330.0, 230.0], [330.0, -230.0]][i / 480 % 4];
            let s = p.state();
            let to = (y - s.feet[1]).atan2(x - s.feet[0]) - s.yaw;
            let turns = (-to.sin().atan2(to.cos()) * 3.0).clamp(-1.0, 1.0);
            let near = (x - s.feet[0]).hypot(y - s.feet[1]) < 60.0;
            let ahead = if near || to.cos() < 0.5 { 0.0 } else { 1.0 };
            let s = p.step(Some(&Input { walk: [0.0, ahead], look: [turns, 0.0], ..Default::default() }), PICTURE).unwrap();
            went += (s.feet[0] - before[0]).hypot(s.feet[1] - before[1]);
            before = s.feet;
            if i % 480 == 479 {
                println!("kind {kind}: {:.0} apart at {:.0?}", apart(&p), s.feet);
                far += i32::from(apart(&p) > 200.0);
            }
        }
        assert!(far == 0, "kind {kind}: left behind {far} times of 10");
        assert!(went > 3000.0, "the test sees too little: {went:.0}");
    }
}

/// 10.5: a door in the yard that leads to its far corner, where no piece has been read yet: whoever goes through it comes there when the ground does.
#[test]
fn a_door_outdoors_leads_to_ground() {
    const CORNER: [f32; 3] = [-400.0, -300.0, 0.0];
    let mut t = tale();
    let s = &mut t.story;
    let [hall, yard] = [more::DOOR, more::DOOR_BACK].map(|id| { let f = s.form(id); s.forms[f as usize].index as usize });
    (s.placed[yard].other, s.placed[yard].half) = (s.placed[hall].other, CORNER);
    let (files, _) = files_of(t, false, 40);
    let mut p = Playing::new(&files, &errands(&[(1, more::DOOR, 0), (1, more::DOOR_BACK, 0), (4, 0, 2)]), None);
    let (mut there, mut before) = (0, (0, 0));
    for i in 0..3000 {
        let s = p.step(None, PICTURE).unwrap();
        assert!(s.feet[2] > -1.0 && (s.failed, s.helped, s.lost) == (0, 0, 0), "picture {i}: {s:?}");
        if (s.feet[0] - CORNER[0]).hypot(s.feet[1] - CORNER[1]) < 100.0 && s.room == 1 {
            assert!(there > 0 || (s.loads, s.exchanges) != before, "picture {i}: there without another piece: {s:?}");
            there += 1;
        } else {
            before = (s.loads, s.exchanges);
        }
    }
    assert!(p.state().errand == 3 && there > 60, "{there} {:?}", p.state());
}

/// 10.7: a shot ends where the solids of the drawn piece do, so it never goes through a wall that only a piece farther on has.
#[test]
fn no_shot_goes_through_what_is_not_loaded() {
    let (files, story) = files(false, 100_000);
    let walls = tale().rooms[1].collision.triangles.clone();
    let me = story.placed.iter().find(|p| p.kind == 1).unwrap().form;
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let feet = p.state().feet;
    let mut r = 5u64;
    let mut random = || {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (r >> 40) as f32 / 16777216.0
    };
    let mut beyond = 0;
    for _ in 0..40_000 {
        let from = [feet[0] + random() * 60.0 - 30.0, feet[1] + random() * 60.0 - 30.0, 20.0 + random() * 100.0];
        let turn = random() * std::f32::consts::TAU;
        let dir = [turn.cos(), turn.sin(), 0.0];
        let (what, far, _) = p.strike(from, dir, 3000.0, me, 0.0);
        let wall = walls::first_wall(&walls, from, dir);
        assert!(far <= wall + 0.6, "from {from:?} along {dir:?}: meets {what} after {far}, but there is a wall at {wall}");
        beyond += i32::from(what == 0 && far < wall - 10.0);
    }
    println!("{beyond} shots ended before a wall that is not loaded");
    assert!(beyond > 1000);
}

/// The yard without the squares `gone`, so that the land ends before its walls do; one comes in at `from`.
fn cut(gone: &[usize], from: [f32; 3]) -> (Files, Vec<u8>) {
    let mut t = tale();
    let door = t.story.form(more::DOOR) as usize;
    let door = t.story.forms[door].index as usize;
    t.story.placed[door].half = from;
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let mut squares = land(&t.rooms[1], true);
    for i in gone {
        squares[96 + i * 32 + 4..][..4].fill(0); // nobody can be in these, says the file
    }
    let mut files = Files::new(&t.story.bytes(), &rooms[..1], &[Some(t.casts[0].clone())], &t.looks).unwrap().with_land(&squares, Some(&t.casts[1])).unwrap();
    files.slow = 10;
    (files, errands(&[(1, more::DOOR, 0), (4, 0, 5)]))
}

/// 10.20: at every side of the border one is told so, does not fall, goes on along it and back, comes down from a jump, and can save there and go on.
#[test]
fn the_border_says_so_and_holds_nobody() {
    // The land's squares: 4 across from -512, 3 down from -384, 256 each; the ground goes on for 208 more.
    let sides = [([-1.0f32, 0.0f32], &[0, 4, 8, 1, 5, 9][..], -208.0f32), ([1.0, 0.0], &[3, 7, 11, 2, 6, 10], 208.0), ([0.0, -1.0], &[0, 1, 2, 3], -336.0), ([0.0, 1.0], &[4, 5, 6, 7, 8, 9, 10, 11], 80.0)];
    for (out, gone, ends) in sides {
        let k = usize::from(out[0] == 0.0);
        let mut from = [0.0, 0.0, 0.0];
        from[k] = ends - out[k] * 268.0; // in the last square; one is only ever beyond it by walking out of it
        from[1 - k] = if k == 0 { -100.0 } else { 150.0 };
        let (files, list) = cut(gone, from);
        let mut p = Playing::new(&files, &list, None);
        while p.step(None, PICTURE).unwrap().errand < 2 {}
        let go = |p: &mut Playing, way: [f32; 2], pressed: u16| {
            let s = p.state();
            let walk = [way[0] * s.yaw.sin() - way[1] * s.yaw.cos(), way[0] * s.yaw.cos() + way[1] * s.yaw.sin()];
            let s = p.step(Some(&Input { walk, pressed, ..Default::default() }), PICTURE).unwrap();
            assert!(s.feet[2] > -1.0 && (s.feet[k] - ends) * out[k] < 0.01, "{out:?}: {s:?}");
            s
        };
        let mut told = 0;
        for _ in 0..300 {
            if go(&mut p, out, 0).kept > 0 { break }
        }
        for _ in 0..60 {
            go(&mut p, out, 0);
            told += i32::from(p.note_told() == TOLD_BORDER);
        }
        let at = p.state();
        assert!(at.kept > 0 && (at.feet[k] - ends).abs() < 10.0, "{out:?}: the test does not get there: {at:?}");
        assert!(told > 10, "{out:?}: nobody says why it does not go on");
        // Slantwise against it: along it.
        let slant = [out[0] * 0.7 + out[1].abs() * 0.7, out[1] * 0.7 + out[0].abs() * 0.7];
        for _ in 0..30 { go(&mut p, slant, 0); }
        assert!(p.state().feet[1 - k] - at.feet[1 - k] > 80.0, "{out:?}: sticks at the border: {:?} and then {:?}", at.feet, p.state().feet);
        // A jump against it goes up and comes down again.
        let mut high = 0.0f32;
        for i in 0..60 { high = high.max(go(&mut p, out, if i == 0 { TRIANGLE } else { 0 }).feet[2]); }
        assert!(high > 40.0 && p.state().feet[2] < 1.0, "{out:?}: up to {high}, and then {:?}", p.state().feet);
        // Saved right there.
        let there = p.state();
        let save = p.save(1).expect("a calm moment");
        let mut q = Playing::new(&files, &[], None);
        q.take(&save, 1);
        for _ in 0..10 {
            let s = q.step(Some(&Input::default()), PICTURE).unwrap();
            assert!(s.room == 1 && (0..3).all(|i| (s.feet[i] - there.feet[i]).abs() < 0.2), "{out:?}: {s:?} and was {there:?}");
        }
        for _ in 0..30 { go(&mut q, [-out[0], -out[1]], 0); }
        assert!((there.feet[k] - q.state().feet[k]) * out[k] > 100.0, "{out:?}: does not get away from the border");
    }
}

/// 10.20: the story knows of squares that are not on the disc, and they begin where the land ends. Who steps over that line is still where there is a room:
/// a save from there can be loaded, and who walks there with the player is not gone.
#[test]
fn beyond_the_border_one_is_still_on_the_disc() {
    let mut t = tale();
    let s = &mut t.story;
    let world = s.define(0x7098, Kind::World, 0);
    let yard = s.form(id::YARD);
    let yard = s.forms[yard as usize].index as usize;
    (s.places[yard].world, s.places[yard].x, s.places[yard].y) = (world, 0, 0);
    for (i, (x, y)) in [(-1, 0), (0, -1), (-1, -1)].into_iter().enumerate() {
        let form = s.define(0x7099 + i as u32, Kind::Place, s.places.len());
        s.places.push(story::Place { form, world, x, y, room: story::NO_ROOM, ..Default::default() });
    }
    let (files, _) = files_of(t, true, 0);
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let people = p.state().people;
    for _ in 0..300 {
        let s = p.state();
        if s.feet[0] < -100.0 && s.feet[1] < -100.0 { break }
        let way = [if s.feet[0] < -100.0 { 0.0 } else { -0.7f32 }, if s.feet[1] < -100.0 { 0.0 } else { -0.7f32 }];
        p.step(Some(&Input { walk: [way[0] * s.yaw.sin() - way[1] * s.yaw.cos(), way[0] * s.yaw.cos() + way[1] * s.yaw.sin()], ..Default::default() }), PICTURE).unwrap();
    }
    let there = p.state();
    assert!(there.feet[0] < -100.0 && there.feet[1] < -100.0, "the test does not get there: {there:?}");
    assert_eq!(there.people, people, "somebody is gone");
    let save = (0..90).find_map(|_| { p.step(Some(&Input::default()), PICTURE).unwrap(); p.save(1) }).expect("a calm moment");
    let there = p.state();
    let mut q = Playing::new(&files, &[], None);
    q.take(&save, 1);
    for _ in 0..10 {
        let s = q.step(Some(&Input::default()), PICTURE).unwrap();
        assert!(s.room == 1 && (0..3).all(|i| (s.feet[i] - there.feet[i]).abs() < 0.2), "{s:?} and was {there:?}");
    }
}

/// 10.20: along the border, beyond the last squares, one comes from the ground of one of them to that of the next.
#[test]
fn along_the_border_one_goes_on() {
    let (files, list) = cut(&[0, 4, 8, 1, 5, 9], [60.0, -250.0, 0.0]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let mut go = |to: [f32; 2]| {
        for _ in 0..400 {
            let s = p.state();
            let d = [to[0] - s.feet[0], to[1] - s.feet[1]];
            let far = d[0].hypot(d[1]);
            if far < 15.0 { return }
            let walk = [(d[0] * s.yaw.sin() - d[1] * s.yaw.cos()) / far, (d[0] * s.yaw.cos() + d[1] * s.yaw.sin()) / far];
            let s = p.step(Some(&Input { walk, ..Default::default() }), PICTURE).unwrap();
            assert!(s.feet[2] > -1.0, "{s:?}");
        }
        panic!("sticks on the way to {to:?}: {:?}", p.state());
    };
    for x in [-150.0, -200.0] {
        for y in [-250.0, 100.0, -250.0, 100.0] { go([x, y]) }
    }
}

/// 10.20: a slow disc hold inside valid squares is not misreported as the map border.
#[test]
fn slow_disc_hold_inside_map_is_not_a_border_note() {
    let t = tale();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let squares = land(&t.rooms[1], false);
    let mut files = Files::new(&t.story.bytes(), &rooms[..1], &[Some(t.casts[0].clone())], &t.looks).unwrap().with_land(&squares, Some(&t.casts[1])).unwrap();
    files.slow = 100_000;
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let mut held = 0;
    for _ in 0..30 * 20 {
        let s = p.state();
        let walk = [-s.yaw.sin(), -s.yaw.cos()]; // to the west, away from the only piece there is
        let st = p.step(Some(&Input { walk, ..Default::default() }), PICTURE).unwrap();
        held = held.max(st.kept);
        assert_ne!(p.note_told(), TOLD_BORDER, "slow disc hold inside map must not show TOLD_BORDER at {:?}", st.feet);
    }
    assert!(held > 0, "test never reached slow-disc boundary");
}

/// 10.21: an off-disc door shows "Not on this disc", does not open, shows TOLD_OFF_DISC when activated, and saves/loads right there.
#[test]
fn off_disc_door_says_so_without_opening_and_saves() {
    let mut t = tale();
    let s = &mut t.story;
    let missing = s.define(0x7099, Kind::Place, s.places.len());
    s.places.push(story::Place { form: missing, room: story::NO_ROOM, ..Default::default() });
    let door_form = s.form(more::DOOR_BACK);
    let door_idx = s.forms[door_form as usize].index as usize;
    s.placed[door_idx].other = missing;
    let door_at = s.placed[door_idx].middle;
    let (files, _) = files_of(t, true, 0);
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    // Stand facing the off-disc door.
    let mut saw_label = false;
    for _ in 0..30 * 5 {
        let st = p.state();
        let to = (door_at[1] - st.feet[1]).atan2(door_at[0] - st.feet[0]) - st.yaw;
        let turn = (-to.sin().atan2(to.cos()) * 4.0).clamp(-1.0, 1.0);
        let far = (door_at[0] - st.feet[0]).hypot(door_at[1] - st.feet[1]);
        let walk = if far > 110.0 && to.cos() > 0.7 { [0.0, 1.0] } else { [0.0, 0.0] };
        p.step(Some(&Input { walk, look: [turn, 0.0], ..Default::default() }), PICTURE).unwrap();
        if p.state().aim == i32::from(door_form) {
            saw_label = true;
            assert_eq!(p.verb(), Some("Not on this disc"));
            break;
        }
    }
    assert!(saw_label, "never aimed at off-disc door");
    // Wait HEARS and press CROSS.
    for _ in 0..15 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.step(Some(&Input { pressed: playcheck::playing::CROSS, ..Default::default() }), PICTURE).unwrap();
    assert!(!p.opened(door_form), "off-disc door must not toggle OPEN");
    assert_eq!(p.note_told(), TOLD_OFF_DISC, "expected TOLD_OFF_DISC note");
    let at_door = p.state();
    let save = p.save(1).expect("save right at off-disc door must succeed");
    let mut q = Playing::new(&files, &[], None);
    q.take(&save, 1);
    let loaded = q.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(loaded.room, at_door.room);
    assert!(!q.opened(door_form));
}
