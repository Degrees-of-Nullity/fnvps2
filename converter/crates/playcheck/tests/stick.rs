//! 37.1 to 37.4: aiming by hand, and walking: `runtime/core/stick.h`, the cross while L1 is held, R3, and a little help without the
//! lock. In the yard with its three rats.

use kilnlight::aim;
use kilnlight::rats::more::{BOMB, BREAD, PEGS, PEG_GUN, POKER, RATS, RAT_KIND};
use story::small::id::COAL;
use story::small::{call, id, n};
use kilnlight::tale;
use playcheck::aimed::{event, now, Event, CHOOSES, LOOKS, OFF};
use playcheck::menus::Page;
use playcheck::Aligned;
use playcheck::playing::{
    errands, stick_shares, stick_way, the_pad::{self, Told}, Files, Input, Playing, State, CIRCLE, DOWN, L1, L2, L3, LEFT, R1, R3, RIGHT, SELECT,
    SQUARE, UP,
};

/// `PLAYER_TURN` of `runtime/core/player.h`, in degrees a second.
const TURN: f32 = 137.5;
const P30: f32 = 1.0 / 30.0;
const P60: f32 = 1.0 / 60.0;

struct Set {
    files: Files,
    story: story::Story,
}
fn set_with(story: &[u8], t: tale::Tale) -> Set {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(story, &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
fn set_of(t: tale::Tale) -> Set {
    set_with(&t.story.bytes(), t)
}
fn set() -> Set {
    set_of(tale::make())
}
/// The yard with a floor 4,000 units wide and nothing else in the way, as the tests of the lock have it, and with the table of aimed
/// fire: the lock can be on.
fn wide() -> Set {
    let mut t = tale::make();
    let v = |x: f32, y: f32, z: f32| [x, y, z];
    let tris = [[v(-2000.0, -600.0, 0.0), v(2000.0, -600.0, 0.0), v(2000.0, 600.0, 0.0)], [v(-2000.0, -600.0, 0.0), v(2000.0, 600.0, 0.0), v(-2000.0, 600.0, 0.0)]];
    let mut yard = t.rooms[1].clone();
    yard.collision = room::Collision::build(&tris).unwrap();
    t.rooms[1] = yard;
    set_with(&aim::table().behind(t.story.bytes()), t)
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
    /// Plays to where the rats are awake and the player has just come into the yard.
    fn yard(&self) -> Playing<'_> {
        let list = errands(tale::ERRANDS);
        let mut p = Playing::new(&self.files, &list, None);
        while p.step(None, P30).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), P30).unwrap().room == 0 {}
        for _ in 0..30 {
            p.step(Some(&Input::default()), P30).unwrap();
        }
        p
    }
    /// The yard with the three rats dead: nobody there fights.
    fn calm(&self) -> Playing<'_> {
        let mut p = self.yard();
        for r in RATS {
            p.kill(self.f(r));
        }
        p
    }
}

/// How far the view turned while `input` was given for `pictures` of `dt` seconds: to the right, and up, in degrees.
fn turned(p: &mut Playing, input: &Input, dt: f32, pictures: usize) -> (f32, f32) {
    let before = p.state();
    for _ in 0..pictures {
        p.step(Some(input), dt).unwrap();
    }
    went_since(before, p.state())
}

/// How far the view went from `before` to `after`: to the right, and up, in degrees.
fn went_since(before: State, after: State) -> (f32, f32) {
    let wrap = |mut a: f32| {
        while a > std::f32::consts::PI {
            a -= 2.0 * std::f32::consts::PI;
        }
        while a < -std::f32::consts::PI {
            a += 2.0 * std::f32::consts::PI;
        }
        a
    };
    (wrap(before.yaw - after.yaw).to_degrees(), (after.pitch - before.pitch).to_degrees())
}

/// One axis from rest, pushed `push`, for `pictures` of `dt` seconds: what it gave in each.
fn shares(push: f32, dt: f32, pictures: usize) -> Vec<f64> {
    stick_shares(&vec![push; pictures], dt).iter().map(|s| f64::from(*s)).collect()
}

/// 37.1: up to 0.25 nothing, as ever, and just behind it the turn begins at nothing. Up to 0.9 the share of the push is squared, at once.
#[test]
fn the_look_begins_at_nothing_and_small_pushes_are_squared() {
    let as_pad = |byte: i32| (byte as f32 - 127.5) / 127.5;
    // All that the pad can give for one axis.
    for byte in 0..=255 {
        let push = as_pad(byte);
        if push.abs() <= 0.25 {
            assert_eq!(stick_way(&[push; 40], P60), 0.0, "byte {byte}");
        }
    }
    // Just behind the dead zone: today it turns with 0.26 of the speed, 34 degrees a second.
    for byte in [95, 160] {
        let share = stick_way(&[as_pad(byte)], P60);
        assert!(share.abs() > 0.0 && share.abs() < 0.0005, "byte {byte}: {share}");
    }
    // Small pushes: the square of their share of the way from 0.25 to 1, the first picture and the hundredth alike.
    for push in [0.3f32, 0.4, 0.5, 0.6, 0.75, 0.89] {
        let square = f64::from((push - 0.25) / 0.75) * f64::from((push - 0.25) / 0.75);
        for dt in [P60, P30, 1.0 / 50.0, 0.2] {
            let all = shares(push, dt, 100);
            assert!(all.iter().all(|s| (s - square).abs() < 2e-6 * square), "push {push}: {all:?}");
            let back = shares(-push, dt, 100);
            assert!(back.iter().all(|s| (s + square).abs() < 2e-6 * square), "push {}:{back:?}", -push);
        }
    }
    let half = stick_way(&[0.5], P60);
    assert!((half - 1.0 / 9.0).abs() < 1e-6, "half of the stick gives a ninth: {half}");
}

/// 37.1: a push of more than 0.9 begins at a twelfth of its speed and rises to the whole of it in 0.4 s. Let go, turned back, or back
/// to under 0.8: it begins again. A push that stays over 0.8 goes on rising where it was.
#[test]
fn a_whole_push_begins_slowly_and_rises_to_the_whole_in_four_tenths() {
    // Rates at which the rise is a whole number of pictures.
    for dt in [P60, P30, 1.0 / 50.0, 1.0 / 40.0, 1.0 / 120.0] {
        let rise = (0.4 / dt) as usize;
        let all = shares(1.0, dt, rise + 12);
        assert!(all[0] > 0.083 && all[0] < 0.086, "the first picture of {dt} s begins at {:?}; a twelfth is 0.0833", [all[0]]);
        assert!(all.windows(2).all(|w| w[1] >= w[0]), "the rise never goes back: {all:?}");
        assert!(all[rise - 2] < 0.9999 && all[rise] == 1.0 && all[rise + 11] == 1.0, "whole after 0.4 s ({rise} pictures): {all:?}");
        // What the rise gives over its 0.4 s: the twelfth, and the half of the other eleven.
        let whole = stick_way(&vec![1.0; rise], dt) * f64::from(dt);
        assert!((whole - 0.4 * (1.0 / 12.0 + 11.0 / 24.0)).abs() < 1e-5, "over the rise: {whole} seconds");
    }
    let whole = [1.0; 24];
    // What came after the first 24 pictures.
    let then = |before: usize, tail: &[f32]| stick_way(&[whole[..before].to_vec(), tail.to_vec()].concat(), P60) - stick_way(&whole[..before], P60);
    let again = then(24, &[0.0, 1.0]);
    assert!(again > 0.083 && again < 0.086, "let go for a picture, and it begins again: {again}");
    let back = then(24, &[-1.0]);
    assert!(back < -0.083 && back > -0.086, "turned back, and it begins again: {back}");
    // Under 0.8 it is a small push, at once; whole again, it begins again.
    let soft = then(24, &[0.7]);
    let anew = then(24, &[0.7, 1.0]);
    assert!((soft - 0.36).abs() < 0.001 && anew - soft > 0.083 && anew - soft < 0.086, "under 0.8: {soft}, whole again: {anew}");
    // 0.85 after twelve pictures of a whole push (the rise half way): no jump to 0.64, and no beginning again: it goes on rising as the
    // whole push does, at 0.64 of it, to 0.64.
    let all = shares(1.0, P60, 36);
    let on = then(12, &[0.85]);
    let end = then(12, &[0.85; 12]);
    assert!((on - 0.64 * all[12]).abs() < 1e-5 && (end - 0.64 * all[12..24].iter().sum::<f64>()).abs() < 1e-4, "0.85 after whole: {on}, then {end}");
    let last = then(12, &[0.85; 24]) - then(12, &[0.85; 23]);
    assert!((last - 0.64).abs() < 1e-6, "0.85 a second after whole: {last}");
    // No time, or time that goes back: nothing rises.
    let one = stick_way(&[1.0], 0.0);
    assert!(one > 0.083 && one < 0.086 && (stick_way(&[1.0; 3], 0.0) - 3.0 * one).abs() < 1e-6 && (stick_way(&[1.0; 3], -0.1) - 3.0 * one).abs() < 1e-6);
}

/// 37.1: one press of 0.07 s turns at most 1 degree, on both axes and both ways. In whole pictures: two at 30 a second, four at 60,
/// three at 50, one at 24; and one picture that lasts 0.07 s.
#[test]
fn a_tap_of_the_look_turns_at_most_one_degree() {
    let set = set();
    for (dt, pictures) in [(P30, 2), (P60, 4), (1.0 / 50.0, 3), (1.0 / 24.0, 1), (0.07, 1)] {
        let mut p = set.calm();
        for push in [[1.0f32, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            p.pad(true);
            // The push is as the pad reads the stick: a positive byte is down, and the view goes down for it.
            let (right, up) = turned(&mut p, &Input { look: push, ..Default::default() }, dt, pictures);
            let far = right * push[0] - up * push[1];
            assert!(far <= 1.0 && far >= 0.4, "{pictures} pictures of {dt:.4} s, {push:?}: {far:.3} degrees");
        }
    }
    // Today one picture of 1/60 s turns 2.3 degrees.
    let mut p = set.calm();
    assert!(turned(&mut p, &Input { look: [1.0, 0.0], ..Default::default() }, P60, 1).0 > 2.0);
}

/// 37.1: a push of 1 s turns at least 80 % of what it does today, at every speed of turning, with a gun out and L1 held too. The
/// option of turning counts as before.
#[test]
fn a_push_of_a_second_turns_four_fifths_of_what_a_key_turned_before() {
    let set = set();
    let (pegs, gun) = (set.f(PEGS), set.f(PEG_GUN));
    let push = Input { look: [1.0, 0.0], ..Default::default() };
    let speed = |p: &mut Playing, turning: u8| {
        let mut o = p.options(None);
        o[0] = turning;
        p.options(Some(o));
    };
    let mut old = set.calm();
    let mut new = set.calm();
    new.pad(true);
    let mut seen = vec![];
    for turning in [1u8, 3, 5] {
        speed(&mut old, turning);
        speed(&mut new, turning);
        // What a key does today: the whole speed at once.
        let was = turned(&mut old, &push, P60, 60).0;
        // `pad` begins with the stick at rest.
        new.pad(true);
        let now = turned(&mut new, &push, P60, 60).0;
        seen.push((turning, was, now));
    }
    let usual = seen[2].1;
    assert!((usual - TURN).abs() < 0.5, "today a second turns {TURN}: {usual}");
    for (turning, was, now) in seen {
        // The option counts as before: each step of it is a fifth more.
        assert!((was - usual * f32::from(turning) / 5.0).abs() < 0.01 * usual, "option {turning}: today {was}");
        assert!(now / was >= 0.80 && now / was <= 0.83, "option {turning}: {now} of {was}");
    }
    // With a gun out and L1 held the hand is steady (0.55 of the speed): the same share.
    let aimed = |by_pad: bool| {
        let mut p = set.calm();
        p.give(pegs, 100);
        p.step(Some(&Input { pressed: R1, held: R1, ..Default::default() }), P60).unwrap();
        for _ in 0..40 {
            p.step(Some(&Input::default()), P60).unwrap();
        }
        assert_eq!(p.fight().weapon, i32::from(gun), "the gun is out");
        let hold = Input { held: L1, ..Default::default() };
        for _ in 0..60 {
            p.step(Some(&hold), P60).unwrap();
        }
        p.pad(by_pad);
        turned(&mut p, &Input { held: L1, look: [1.0, 0.0], ..Default::default() }, P60, 60).0
    };
    let (was, now) = (aimed(false), aimed(true));
    assert!((was - TURN * 0.55).abs() < 0.5 && now / was >= 0.80 && now / was <= 0.83, "L1 held: today {was}, now {now}");
}

/// 37.1: 30 and 60 pictures a second turn the same, within 5 %: the same time in whole pictures, and over a second at any rate.
#[test]
fn the_look_turns_the_same_at_30_and_at_60_pictures() {
    let set = set();
    let push = Input { look: [1.0, 0.0], ..Default::default() };
    let (mut slow, mut quick) = (set.calm(), set.calm());
    let mut sixty = set.calm();
    sixty.pad(true);
    let whole = turned(&mut sixty, &push, P60, 60).0;
    for pictures in [1usize, 2, 3, 5, 8, 12, 17, 24, 30] {
        slow.pad(true);
        quick.pad(true);
        let a = turned(&mut slow, &push, P30, pictures).0;
        let b = turned(&mut quick, &push, P60, 2 * pictures).0;
        assert!((a - b).abs() <= 0.05 * b, "{pictures} pictures: {a} against {b}");
        // The console's own rates.
        slow.pad(true);
        quick.pad(true);
        let a = turned(&mut slow, &push, 1.0 / 29.97, pictures).0;
        let b = turned(&mut quick, &push, 1.0 / 59.94, 2 * pictures).0;
        assert!((a - b).abs() <= 0.05 * b, "{pictures} pictures at 29.97 and 59.94: {a} against {b}");
    }
    // A second in pictures of other lengths.
    let mut other = set.calm();
    for (dt, pictures) in [(1.0 / 24.0, 24usize), (1.0 / 50.0, 50), (1.0 / 75.0, 75), (1.0 / 120.0, 120)] {
        other.pad(true);
        let now = turned(&mut other, &push, dt, pictures).0;
        assert!((now - whole).abs() <= 0.05 * whole, "{pictures} pictures of {dt}: {now} against {whole}");
    }
}

/// 37.1: in a page the right stick turns nothing, as before.
#[test]
fn in_a_page_the_right_stick_turns_nothing() {
    let set = set();
    let mut p = set.calm();
    p.step(Some(&Input { pressed: SELECT, held: SELECT, ..Default::default() }), P60).unwrap();
    assert_ne!(p.state().page, 0, "SELECT opens the book");
    let before = p.state();
    p.pad(true);
    for _ in 0..60 {
        p.step(Some(&Input { look: [1.0, 1.0], ..Default::default() }), P60).unwrap();
    }
    let after = p.state();
    assert_eq!((after.page, after.yaw.to_bits(), after.pitch.to_bits()), (before.page, before.yaw.to_bits(), before.pitch.to_bits()), "{before:?}");
    assert_eq!(after.feet, before.feet);
    p.step(Some(&Input { pressed: CIRCLE, ..Default::default() }), P60).unwrap();
    assert_eq!(p.state().page, 0);
}

/// 37.1: the look of a pad begins slowly, but where nothing turns the stick is read as a push, as before: a flick of the right stick while L1 is held goes to the
/// next enemy on that side in the picture it is pushed (62.1), a small push is no flick, and one push is one enemy.
#[test]
fn a_flick_of_the_stick_while_l1_is_held_switches_at_once() {
    let set = wide();
    let [mid, right, left] = RATS.map(|r| set.f(r));
    let mut p = set.yard();
    for r in [mid, right, left] {
        p.enemies(r);
    }
    // The three stand 300 units on: one under the crosshair, one 60 to its right, one 60 to its left.
    let stand = |p: &mut Playing| {
        p.put([0.0, 0.0, 0.0]);
        for (who, y) in [(mid, 0.0f32), (right, -60.0), (left, 60.0)] {
            p.hold_yaw(who, [300.0, y, 0.0], 0.0);
        }
    };
    // Look straight on, crosshair level.
    for _ in 0..90 {
        let s = p.state();
        let look = [(s.yaw * 20.0).clamp(-1.0, 1.0), (-s.pitch * 20.0).clamp(-1.0, 1.0)];
        stand(&mut p);
        p.step(Some(&Input { look, ..Default::default() }), P60).unwrap();
    }
    p.set_value(16, 100_000.0);
    p.give(set.f(PEGS), 100);
    for (held, pressed) in [(R1, R1), (0, 0)] {
        for _ in 0..if held == R1 { 1 } else { 40 } {
            stand(&mut p);
            p.step(Some(&Input { held, pressed, ..Default::default() }), P60).unwrap();
        }
    }
    assert_eq!((p.fight().out, p.fight().weapon), (1, i32::from(set.f(PEG_GUN))), "the gun is out");
    for (held, pressed) in [(L1, L1), (L1, 0)] {
        for _ in 0..if pressed == L1 { 1 } else { 30 } {
            stand(&mut p);
            p.step(Some(&Input { held, pressed, ..Default::default() }), P60).unwrap();
        }
    }
    assert_eq!(p.lock_state().0, i32::from(mid), "L1 locks the one under the crosshair: {:?}", p.state());
    // From here the right stick is a pad's: its look begins slowly.
    p.pad(true);
    let push = |p: &mut Playing, x: f32, pictures: usize| {
        stand(p);
        p.step(Some(&Input { held: L1, look: [x, 0.0], ..Default::default() }), P60).unwrap();
        let at_once = p.lock_state().0;
        for _ in 1..pictures {
            stand(p);
            p.step(Some(&Input { held: L1, look: [x, 0.0], ..Default::default() }), P60).unwrap();
        }
        (at_once, p.lock_state().0)
    };
    assert_eq!(push(&mut p, 1.0, 12), (i32::from(right), i32::from(right)), "a flick to the right: the next enemy on the right, at once; held on, it stays there");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, 1.0, 3), (i32::from(right), i32::from(right)), "nobody further right: the lock stays");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, -1.0, 1).0, i32::from(mid), "a flick to the left: past the one under the crosshair");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, -1.0, 1).0, i32::from(left), "and again");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, 0.5, 12), (i32::from(left), i32::from(left)), "half the stick is no flick, as before");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, 0.75, 1).0, i32::from(mid), "three quarters of it is, as before");
    // What a bot writes is not a pad's and is not slowed: its look is read as the push, as before (the errands flick so).
    p.pad(false);
    p.not_pad(true);
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, 1.0, 1).0, i32::from(right), "what a bot writes: a flick to the right goes to the next enemy, as before");
    push(&mut p, 0.0, 3);
    assert_eq!(push(&mut p, -1.0, 1).0, i32::from(mid), "and one to the left past the one under the crosshair, as before");
}

/// The story of the page of looks (9.33): the potter's end opens it, and the other sex has a body too. With a page to draw it.
fn looking() -> (Set, story::Form, Aligned) {
    let mut t = tale::make();
    let asks = t.story.place(&call(n(), None, "ShowRaceMenu", &[]));
    let hears = story::small::script(&mut t.story, 0, 1, &[(story::Event::OnDeath, 0, asks)]);
    let potter = t.story.known_form(id::POTTER).unwrap();
    let i = t.story.forms[potter as usize].index as usize;
    let own = usize::from(t.story.placed[i].instance);
    t.story.instances[own].script = hears;
    t.looks.push(t.looks[0].clone());
    (set_of(t), potter, Aligned::new(&roomtool::style::ours().write().unwrap()))
}

/// 37.1: the page of looks is a menu, and menus do not change. There the right stick turns the body and comes near its face by the push (9.33): a pad turns it picture
/// for picture as the old reading did, though its look begins slowly.
#[test]
fn in_the_page_of_looks_the_right_stick_turns_the_body_as_before() {
    let (set, potter, font) = looking();
    let turns = |by_pad: bool| {
        let mut p = Playing::new(&set.files, &[], Some(&font));
        for _ in 0..200 {
            p.step(Some(&Input::default()), P30).unwrap(); // the story moves the eyes by itself at first
        }
        p.kill(potter);
        while p.state().page != Page::Looks as i32 {
            p.step(Some(&Input::default()), P30).unwrap();
        }
        let rest = p.mirror().unwrap_or_else(|| panic!("the body is not in the picture: {:?}", p.state()));
        p.pad(by_pad);
        let mut seen = vec![];
        for (look, pictures) in [([1.0f32, 0.0], 20), ([0.0, 0.0], 6), ([-0.5, 0.0], 20), ([0.0, 1.0], 30), ([0.0, -1.0], 40), ([1.0, 0.2], 30)] {
            for _ in 0..pictures {
                p.step(Some(&Input { look, ..Default::default() }), P30).unwrap();
            }
            seen.push(p.mirror().unwrap_or_else(|| panic!("the body is not in the picture: {:?}", p.state())));
        }
        (rest, seen, p.state().page)
    };
    let was = turns(false);
    assert_eq!(was.2, Page::Looks as i32, "still on the page of looks");
    // The body turned, and came near: where it stands on the page and which way it faces.
    assert!((was.1[0][4] - was.0[4]).abs() > 0.3 && (was.1[3][1] - was.1[2][1]).abs() > 100.0, "the body turned and came near: {was:?}");
    assert_eq!(turns(true), was, "by a pad: each picture the same place and the same facing of the body as before");
}

/// 37.1: the pad itself reads the right stick through the look: `runtime/ee/pad.cpp`, the console's file, here over a fake of the
/// console's library of the pad. A second from rest turns the same at 30, at 50 and at 60 pictures a second, for it goes by the clock;
/// the left stick, the buttons and a pad without sticks are as before.
#[test]
fn the_pad_reads_the_stick_through_the_look() {
    let _alone = the_pad::alone(); // the pad is one for all tests
    const SPEED: f32 = 137.5;
    let byte = |push: f32| (127.5 + 127.5 * push).round() as u8;
    let whole = Told { right: [byte(1.0), 128], ..Default::default() };
    let rest = Told::default();
    the_pad::open(true);
    // A second from rest at each rate, the console's own included: what it turned in each picture.
    let mut seconds = vec![];
    for hz in [30.0f32, 50.0, 60.0, 29.97, 59.94] {
        let (step, pictures) = (Told::cycles(1.0 / hz), hz.round() as usize);
        let mut clock = 0;
        for _ in 0..4 {
            clock += step;
            assert_eq!(the_pad::read(&rest, clock).look, [0.0, 0.0]);
        }
        let mut turned = vec![];
        for _ in 0..pictures {
            clock += step;
            let read = the_pad::read(&whole, clock);
            assert!(read.connected && read.look[1] == 0.0, "{read:?}");
            turned.push(read.look[0] * SPEED / hz);
        }
        seconds.push((hz, turned));
    }
    for (hz, turned) in &seconds {
        let all: f32 = turned.iter().sum();
        assert!((all - 112.29).abs() < 0.2, "{hz} a second: {all} degrees in a second; 112.29 are four fifths of 137.5");
        assert!(turned[0] > 0.08 && turned[0] < 0.40, "{hz} a second: the first picture turns {}: a twelfth of it, 0.08 to 0.39 degrees", turned[0]);
    }
    // Two pictures of 1/30 s turn what four of 1/60 s do, at the console's own rates too: under a degree.
    let of = |hz: f32, pictures: usize| seconds.iter().find(|s| s.0 == hz).unwrap().1[..pictures].iter().sum::<f32>();
    assert!((of(30.0, 2) - of(60.0, 4)).abs() < 0.01 && (of(29.97, 2) - of(59.94, 4)).abs() < 0.01, "two pictures of 1/30 s, four of 1/60 s: {}", of(30.0, 2));
    assert!(of(60.0, 4) > 0.8 && of(60.0, 4) < 1.0, "four pictures of 1/60 s turn {}", of(60.0, 4));

    // The other way, and up and down: byte 0 is left, and up. At rest first, so that the rise begins again.
    let mut clock = 0;
    let first = |clock: &mut u32, told: &Told| {
        for _ in 0..4 {
            *clock += 1000;
            the_pad::read(&rest, *clock);
        }
        *clock += Told::cycles(P60);
        the_pad::read(told, *clock).look
    };
    let (right, left) = (first(&mut clock, &whole), first(&mut clock, &Told { right: [0, 128], ..Default::default() }));
    assert!(right[0] > 0.08 && (right[0] + left[0]).abs() < 1e-6 && right[1] == 0.0 && left[1] == 0.0, "{right:?} {left:?}");
    let (down, up) = (first(&mut clock, &Told { right: [128, 255], ..Default::default() }), first(&mut clock, &Told { right: [128, 0], ..Default::default() }));
    assert!(down[1] < -0.08 && (down[1] + up[1]).abs() < 1e-6 && down[0] == 0.0 && up[0] == 0.0, "{down:?} {up:?}");

    // Small pushes: the square of the push, and nothing just behind the dead zone.
    let at_once = |clock: &mut u32, push: f32| first(clock, &Told { right: [byte(push), 128], ..Default::default() })[0];
    let half = at_once(&mut clock, 0.5);
    assert!((half - 1.0 / 9.0).abs() < 0.003, "half of the stick gives a ninth: {half}");
    // Today the first byte behind the dead zone turns with a quarter of the speed, 35 degrees a second.
    assert!(first(&mut clock, &Told { right: [160, 128], ..Default::default() })[0].abs() < 0.001, "just behind the dead zone the turn begins at nothing");
    assert_eq!(first(&mut clock, &Told { right: [159, 128], ..Default::default() }), [0.0, 0.0], "as far as 0.25 is nothing, as before");

    // The left stick and the buttons are as before: the dead zone cuts, and what is behind it is whole; a button is told once.
    let left = Told { left: [160, 0], held: R3 | L1, ..Default::default() };
    clock += Told::cycles(P60);
    let was = the_pad::read(&left, clock);
    assert!((was.walk[0] - (160.0 - 127.5) / 127.5).abs() < 1e-6 && was.walk[1] == 1.0, "the left stick is read as before: whole behind the dead zone, and up is positive: {:?}", was.walk);
    assert_eq!((was.held, was.pressed), (R3 | L1, R3 | L1), "R3 is a button of the engine");
    clock += Told::cycles(P60);
    assert_eq!((the_pad::read(&left, clock).held, the_pad::read(&left, clock).pressed), (R3 | L1, 0), "held is not pressed again");

    // A pad without sticks, no pad at all, and one that was gone: nothing, and when it is back the rise begins again.
    assert_eq!(the_pad::read(&Told { lost: 2, ..whole }, clock).look, [0.0, 0.0], "a pad without sticks looks nowhere");
    the_pad::open(false);
    assert!(!the_pad::read(&whole, clock).connected, "no pad: not connected");
    the_pad::open(true);
    for _ in 0..60 {
        clock += Told::cycles(P60);
        the_pad::read(&whole, clock);
    }
    assert!(!the_pad::read(&Told { lost: 1, ..whole }, clock).connected, "the pad is gone");
    clock += Told::cycles(P60);
    let back = the_pad::read(&whole, clock);
    assert!(back.connected && back.look[0] > 0.083 && back.look[0] < 0.086, "back with the stick still pushed: it begins again, {:?}", back.look);
}

/// 37.1: the pad tells the stick as it is pushed apart from the look, which begins slowly: where nothing turns, the push is read as the game read the
/// stick before, whole at once and nothing within the dead zone. A pad that was gone for a second and comes back with the stick still pushed begins the rise
/// again, at a twelfth: the time it was away is not the first picture of the rise.
#[test]
fn the_pad_gives_the_push_of_the_stick_apart_from_the_look() {
    let _alone = the_pad::alone(); // the pad is one for all tests
    let byte = |push: f32| (127.5 + 127.5 * push).round() as u8;
    // What the game read of a byte of the stick before: nothing within 0.25, and the byte itself behind it.
    let as_ever = |b: u8| {
        let was = (f32::from(b) - 127.5) / 127.5;
        if was > -0.25 && was < 0.25 { 0.0 } else { was }
    };
    let whole = Told { right: [byte(1.0), 128], ..Default::default() };
    let rest = Told::default();
    the_pad::open(true);
    let mut clock = 0;
    // One reading a picture of P60 seconds after the one before, or `after` seconds later.
    let mut read = |told: &Told, after: f32| {
        clock += Told::cycles(P60 + after);
        the_pad::read(told, clock)
    };
    for _ in 0..4 {
        assert_eq!(read(&rest, 0.0).push, [0.0, 0.0], "at rest: no push");
    }
    // Pushed whole: the look begins at a twelfth of the speed; the push is the whole stick, at once.
    let first = read(&whole, 0.0);
    assert!(first.look[0] > 0.083 && first.look[0] < 0.086 && first.push == [1.0, 0.0], "the first picture: the look begins slowly and the push is whole: {first:?}");
    // Every byte of one axis: the push is what the game read before, and the look is behind it. Up is positive, as the look.
    for b in 0..=255u8 {
        let r = read(&Told { right: [b, 128], ..Default::default() }, 0.0);
        assert!((r.push[0] - as_ever(b)).abs() < 1e-6 && r.push[1] == 0.0, "byte {b}: the push is {r:?}; before it was {}", as_ever(b));
        assert!((r.look[0] == 0.0 && r.push[0] == 0.0) || (r.look[0] > 0.0) == (r.push[0] > 0.0), "byte {b}: {r:?}");
    }
    for b in [0u8, 128, 255] {
        let r = read(&Told { right: [128, b], ..Default::default() }, 0.0);
        assert!((r.push[1] + as_ever(b)).abs() < 1e-6 && r.push[0] == 0.0 && r.look[0] == 0.0, "byte {b} up or down: {r:?}");
    }
    // A pad without sticks: no look, and no push.
    let digital = read(&Told { lost: 2, ..whole }, 0.0);
    assert!(digital.connected && digital.look == [0.0, 0.0] && digital.push == [0.0, 0.0], "a pad without sticks: {digital:?}");
    // Gone for a second, and back with the stick still pushed whole: the rise begins again, at a twelfth, and the push is whole.
    assert!(!read(&Told { lost: 1, ..whole }, 0.0).connected, "the pad is gone");
    let back = read(&whole, 1.0); // gone for a second in between
    assert!(back.connected && back.look[0] > 0.083 && back.look[0] < 0.086 && back.push == [1.0, 0.0], "back after a second, the stick still pushed: it begins again, at a twelfth: {back:?}");
}

// --- 37.2: the cross aims while L1 is held and a gun is out ---

/// The yard with nobody fighting, the peg gun out, and L1 held until the aim is up: the cross aims from here.
fn aimed(set: &Set) -> Playing<'_> {
    let mut p = set.calm();
    p.give(set.f(PEGS), 100);
    p.step(Some(&Input { pressed: R1, held: R1, ..Default::default() }), P60).unwrap();
    for _ in 0..40 {
        p.step(Some(&Input::default()), P60).unwrap();
    }
    assert_eq!((p.fight().out, p.fight().weapon), (1, i32::from(set.f(PEG_GUN))), "the gun is out");
    for _ in 0..60 {
        p.step(Some(&Input { held: L1, ..Default::default() }), P60).unwrap();
    }
    p
}

/// `pressed` in the first picture, `held` in all: how far the view went, to the right and up, in degrees.
fn went(p: &mut Playing, held: u16, pressed: u16, pictures: usize) -> (f32, f32) {
    turned(p, &Input { held, pressed, ..Default::default() }, P60, pictures)
}

/// 37.2: while L1 is held and a gun is out, the cross moves the crosshair: 6 degrees a second, and after 0.4 s, 20, whatever the
/// option says of turning; at 30 pictures a second as at 60; let go, and it begins again at 6. A tap turns a tenth of a degree.
#[test]
fn while_l1_is_held_the_cross_aims_without_a_lock() {
    let set = set();
    // Each way with what it turns in a second while slow: to the right, and up.
    let ways = [(RIGHT, 6.0f32, 0.0f32), (LEFT, -6.0, 0.0), (UP, 0.0, 6.0), (DOWN, 0.0, -6.0)];
    let near = |got: (f32, f32), x: f32, y: f32, what: &str| assert!((got.0 - x).abs() < 0.04 && (got.1 - y).abs() < 0.04, "{what}: {got:?}, not {x} and {y}");
    for turning in [1u8, 5, 10] {
        for (way, right, up) in ways {
            let mut p = aimed(&set);
            let mut o = p.options(None);
            o[0] = turning;
            p.options(Some(o));
            let down = Input { held: L1 | way, pressed: way, ..Default::default() };
            let hold = Input { held: L1 | way, ..Default::default() };
            let said = |what: &str| format!("option {turning}, way {way}: {what}");
            let before = p.state();
            p.step(Some(&down), P60).unwrap();
            near(went_since(before, p.state()), right / 60.0, up / 60.0, &said("a tap turns a tenth of a degree"));
            for _ in 0..22 {
                p.step(Some(&hold), P60).unwrap();
            }
            near(went_since(before, p.state()), 23.0 * right / 60.0, 23.0 * up / 60.0, &said("0.38 s at 6 degrees a second"));
            for _ in 0..7 {
                p.step(Some(&hold), P60).unwrap();
            }
            let settled = p.state();
            for _ in 0..30 {
                p.step(Some(&hold), P60).unwrap();
            }
            near(went_since(settled, p.state()), right * 10.0 / 6.0, up * 10.0 / 6.0, &said("from half a second on at 20 degrees a second"));
            let whole = went_since(before, p.state());
            assert!((whole.0 - right * 2.4).abs() < 0.3 && (whole.1 - up * 2.4).abs() < 0.3, "{}: a second turns {whole:?}", said(""));
            // Let go for a moment, and pressed anew: it begins again at 6.
            for _ in 0..6 {
                p.step(Some(&Input { held: L1, ..Default::default() }), P60).unwrap();
            }
            let anew = p.state();
            for _ in 0..20 {
                p.step(Some(&down), P60).unwrap();
            }
            near(went_since(anew, p.state()), right * 2.0 / 6.0, up * 2.0 / 6.0, &said("let go, it begins again at 6"));
        }
    }
    // 30 pictures a second: the same in the same time.
    let hold = Input { held: L1 | RIGHT, ..Default::default() };
    let mut p = aimed(&set);
    let before = p.state();
    for _ in 0..10 {
        p.step(Some(&hold), P30).unwrap();
    }
    let first = went_since(before, p.state());
    for _ in 0..5 {
        p.step(Some(&hold), P30).unwrap();
    }
    let settled = p.state();
    for _ in 0..15 {
        p.step(Some(&hold), P30).unwrap();
    }
    let second = went_since(settled, p.state());
    assert!((first.0 - 2.0).abs() < 0.07 && (second.0 - 10.0).abs() < 0.07 && first.1.abs() < 0.01, "at 30 a second: 0.33 s {first:?}, half a second on {second:?}");
    // With the sticks swapped in the options, up and down of the cross are swapped too.
    let mut p = aimed(&set);
    let mut o = p.options(None);
    o[1] = 1;
    p.options(Some(o));
    let gone = went(&mut p, L1 | UP, UP, 20);
    assert!(gone.1 < -1.96 && gone.1 > -2.04 && gone.0.abs() < 0.01, "swapped: UP looks down: {gone:?}");
}

/// 37.2: with a lock the cross goes to the next enemy on that side, and up and down along the body: one way, one enemy, however
/// long it is held; let go and press anew, and it goes on.
#[test]
fn with_a_lock_the_cross_goes_to_the_next_enemy_and_along_the_body() {
    let set = wide();
    let [mid, right, left] = RATS.map(|r| set.f(r));
    let mut p = set.yard();
    for r in [mid, right, left] {
        p.enemies(r);
    }
    // The three stand 300 units on: one under the crosshair, one 60 to its right, one 60 to its left.
    let stand = |p: &mut Playing| {
        p.put([0.0, 0.0, 0.0]);
        for (who, y) in [(mid, 0.0f32), (right, -60.0), (left, 60.0)] {
            p.hold_yaw(who, [300.0, y, 0.0], 0.0);
        }
    };
    let give = |p: &mut Playing, held: u16, pressed: u16| {
        stand(p);
        p.step(Some(&Input { held, pressed, ..Default::default() }), P60).unwrap();
    };
    // Look straight on, crosshair level.
    for _ in 0..90 {
        let s = p.state();
        let look = [(s.yaw * 20.0).clamp(-1.0, 1.0), (-s.pitch * 20.0).clamp(-1.0, 1.0)];
        stand(&mut p);
        p.step(Some(&Input { look, ..Default::default() }), P60).unwrap();
    }
    p.set_value(16, 100_000.0);
    p.give(set.f(PEGS), 100);
    give(&mut p, R1, R1);
    for _ in 0..40 {
        give(&mut p, 0, 0);
    }
    assert_eq!((p.fight().out, p.fight().weapon), (1, i32::from(set.f(PEG_GUN))), "the gun is out");
    give(&mut p, L1, L1);
    for _ in 0..30 {
        give(&mut p, L1, 0);
    }
    assert_eq!(p.lock_state().0, i32::from(mid), "L1 locks the one under the crosshair: {:?}", p.state());
    // Right: the next enemy on the right. Held on: one enemy, not two.
    give(&mut p, L1 | RIGHT, RIGHT);
    assert_eq!(p.lock_state().0, i32::from(right), "the cross to the right: the next enemy on that side");
    for _ in 0..60 {
        give(&mut p, L1 | RIGHT, 0);
    }
    assert_eq!(p.lock_state().0, i32::from(right), "held on: it stays there");
    // Let go, and pressed anew: on to the left, past the one under the crosshair.
    give(&mut p, L1, 0);
    give(&mut p, L1 | LEFT, LEFT);
    assert_eq!(p.lock_state().0, i32::from(mid), "left: the next enemy on the left");
    give(&mut p, L1, 0);
    give(&mut p, L1 | LEFT, LEFT);
    assert_eq!(p.lock_state().0, i32::from(left), "and again");
    // With nothing on that side: the lock stays.
    give(&mut p, L1, 0);
    give(&mut p, L1 | LEFT, LEFT);
    assert_eq!(p.lock_state().0, i32::from(left), "nobody further left: it stays");

    // Up and down: along the body, from the chest to the head and to the belly; the view follows.
    let part = |p: &mut Playing, held: u16, pressed: u16, pictures: usize| {
        give(p, held, pressed);
        for _ in 1..pictures {
            give(p, held, 0);
        }
        p.cursor().3
    };
    let (.., chest) = p.cursor();
    assert!(chest > 0.2 && chest < 0.3, "a lock begins at the chest: {chest}");
    let head = part(&mut p, L1 | UP, UP, 40);
    assert!(head > 0.99999, "up: the head, and it stays there: {head}");
    let belly = part(&mut p, L1 | DOWN, DOWN, 40);
    assert!(belly < 0.00001, "down: the belly, and it stays there: {belly}");
    let half_way = part(&mut p, L1 | UP, UP, 20);
    assert!((half_way - 0.5).abs() < 0.002, "half way up again: {half_way}");
    // The pitch of the view: from the eyes to that place of the body.
    give(&mut p, L1, 0);
    let s = p.state();
    let (feet, height) = (p.walker(left).unwrap().0, p.walkers().into_iter().find(|w| w.0 == left).unwrap().3);
    let (low, high) = (0.45f32, 0.92f32);
    let place = |of: f32| (feet[2] + height * (low + of * (high - low)) - s.head[2]).atan2((300.0f32 * 300.0 + 60.0 * 60.0).sqrt());
    let half = s.pitch.to_degrees();
    assert!((half - place(0.5).to_degrees()).abs() < 0.6, "half way: {half} against {}", place(0.5).to_degrees());
    part(&mut p, L1 | UP, UP, 40);
    give(&mut p, L1, 0);
    let whole = p.state().pitch.to_degrees();
    assert!((whole - place(1.0).to_degrees()).abs() < 0.6 && whole > half, "the head: {whole} against {}", place(1.0).to_degrees());
    part(&mut p, L1 | DOWN, DOWN, 40);
    give(&mut p, L1, 0);
    let under = p.state().pitch.to_degrees();
    assert!((under - place(0.0).to_degrees()).abs() < 0.6 && under < half, "the belly: {under} against {}", place(0.0).to_degrees());
    // And the cross changes no weapon under a lock either.
    assert_eq!(p.fight().weapon, i32::from(set.f(PEG_GUN)));
}

/// 37.2: while L1 is held the cross changes no weapon, eats nothing and waits for nothing. Without L1 all is as before; and if L1 is
/// let go while the cross is still held, nothing comes of it until the cross is let go, too.
#[test]
fn while_l1_is_held_the_cross_changes_no_weapon_eats_nothing_and_waits_for_nothing() {
    let set = set();
    let (gun, poker, bread, me) = (set.f(PEG_GUN), set.f(POKER), set.f(BREAD), set.files.player());
    // A weapon: RIGHT or LEFT, then the time it takes to lower one and draw the other. `held` all the while.
    let borne = |held: u16, way: u16| {
        let mut p = aimed(&set);
        p.give(poker, 1);
        p.choose(poker);
        went(&mut p, held | way, way, 3);
        went(&mut p, held, 0, 60);
        p.fight().weapon
    };
    // Something to eat, and how health and loaves stand after five pictures of UP.
    let eats = |held: u16| {
        let mut p = aimed(&set);
        p.hurt(20.0);
        p.give(bread, 1);
        p.quick().aid = bread;
        let (was, loaves) = (p.fight().health, p.count(me, bread));
        went(&mut p, held | UP, UP, 5);
        (p.fight().health - was, loaves - p.count(me, bread))
    };
    // DOWN: which page is up after three pictures.
    let waits = |held: u16| {
        let mut p = aimed(&set);
        went(&mut p, held | DOWN, DOWN, 3);
        p.state().page
    };
    // As before, without L1: the cross changes the weapon, eats, and asks to wait.
    let gun = i32::from(gun);
    assert!([borne(0, RIGHT), borne(0, LEFT)].iter().all(|w| *w != gun), "without L1 the cross changes the weapon, as ever: {}", borne(0, RIGHT));
    let as_ever = eats(0);
    assert!(as_ever.0 > 0.0 && as_ever.1 == 1, "without L1 the cross eats, as ever: {as_ever:?}");
    assert_ne!(waits(0), 0, "without L1 the cross asks to wait, as ever");
    // Under L1: none of it.
    assert_eq!((borne(L1, RIGHT), borne(L1, LEFT)), (gun, gun), "with L1 held the cross changes no weapon");
    assert_eq!(eats(L1), (0.0, 0), "with L1 held the cross eats nothing");
    assert_eq!(waits(L1), 0, "with L1 held the cross waits for nothing");
    // Without a gun out the cross is the old one under L1 too: SQUARE held puts the gun away.
    let mut p = aimed(&set);
    for _ in 0..60 {
        p.step(Some(&Input { held: L1 | SQUARE, ..Default::default() }), P60).unwrap();
    }
    for _ in 0..60 {
        p.step(Some(&Input { held: L1, ..Default::default() }), P60).unwrap();
    }
    assert_eq!(p.fight().out, 0, "the gun is put away");
    p.hurt(20.0);
    p.give(bread, 1);
    p.quick().aid = bread;
    let was = p.fight().health;
    went(&mut p, L1 | UP, UP, 5);
    assert!(p.fight().health > was, "no gun out: UP eats under L1, as before");

    // L1 let go while the cross is still held: nothing, neither the one nor the other. L1 anew: it aims again, from 6 degrees a second,
    // and eats nothing. Only when the cross was let go too does a press count as ever.
    let mut p = aimed(&set);
    p.hurt(20.0);
    p.give(bread, 1);
    p.quick().aid = bread;
    let (was, loaves) = (p.fight().health, p.count(me, bread));
    let up = went(&mut p, L1 | UP, UP, 5).1;
    assert!(up > 0.45 && p.fight().health == was, "UP under L1 aims: {up} degrees up, and eats nothing");
    let aimed_to = p.state().pitch;
    for _ in 0..30 {
        p.step(Some(&Input { held: UP, ..Default::default() }), P60).unwrap();
    }
    assert_eq!((p.fight().health, p.count(me, bread)), (was, loaves), "L1 let go, UP still held: it eats nothing");
    assert!((p.state().pitch - aimed_to).abs() < 1e-6, "L1 let go, UP still held: it does not aim");
    let anew = went(&mut p, L1 | UP, L1, 20).1;
    assert!(anew > 1.96 && anew < 2.04 && p.fight().health == was, "L1 anew, UP still held: it aims again, from 6 degrees a second: {anew}; and eats nothing");
    went(&mut p, 0, 0, 3);
    went(&mut p, UP, UP, 5);
    assert!(p.fight().health > was && p.count(me, bread) == loaves - 1, "the cross let go too, and UP anew without L1: it eats, as ever");
}

/// 37.2: in a page the cross is the page's, L1 held or not: it turns the pages of the book, and aims nowhere.
#[test]
fn in_a_page_the_cross_is_the_page_s() {
    let set = set();
    let mut p = aimed(&set);
    p.step(Some(&Input { pressed: SELECT, held: SELECT | L1, ..Default::default() }), P60).unwrap();
    assert_ne!(p.state().page, 0, "SELECT opens the book");
    let (page, tab, ..) = p.cursor();
    let before = p.state();
    went(&mut p, L1 | RIGHT, RIGHT, 10);
    let now = p.cursor();
    assert_eq!((now.0, now.1), (page, tab + 1), "the cross turns the pages of the book");
    assert!(p.state().yaw.to_bits() == before.yaw.to_bits() && p.state().pitch.to_bits() == before.pitch.to_bits(), "and aims nowhere: {:?}", p.state());
}

/// 37.2: the time a way of the cross has been held counts only while the cross aims. L1 and a way held on through a page, the cross aims again when the
/// page is gone as if pressed anew: from 6 degrees a second, not at 20, though it was held for more than 0.4 s before the page.
#[test]
fn the_time_a_way_of_the_cross_is_held_counts_only_while_it_aims() {
    let set = set();
    // L1 and RIGHT held for two thirds of a second: it turns at 20 degrees a second now. The book is opened and closed with both held on all the while.
    let mut p = aimed(&set);
    went(&mut p, L1 | RIGHT, RIGHT, 40);
    let fast = went(&mut p, L1 | RIGHT, 0, 30).0;
    assert!(fast > 9.5 && fast < 10.5, "held for two thirds of a second: 20 degrees a second, half a second turns {fast}");
    p.step(Some(&Input { pressed: SELECT, held: SELECT | L1 | RIGHT, ..Default::default() }), P60).unwrap();
    assert_ne!(p.state().page, 0, "SELECT opens the book");
    went(&mut p, L1 | RIGHT, 0, 30);
    p.step(Some(&Input { pressed: CIRCLE, held: L1 | RIGHT, ..Default::default() }), P60).unwrap();
    assert_eq!(p.state().page, 0, "the book is closed");
    let anew = went(&mut p, L1 | RIGHT, 0, 20).0;
    assert!(anew > 1.96 && anew < 2.04, "the book closed, L1 and RIGHT held on all the while: it aims again from 6 degrees a second: {anew}");
    // L1 let go in play: RIGHT held on does not aim; L1 anew: from 6, as the law says.
    went(&mut p, L1 | RIGHT, 0, 40);
    let still = went(&mut p, RIGHT, 0, 10);
    assert!(still.0.abs() < 1e-4 && still.1.abs() < 1e-4, "RIGHT held on without L1: it does not aim: {still:?}");
    let anew = went(&mut p, L1 | RIGHT, L1, 20).0;
    assert!(anew > 1.96 && anew < 2.04, "L1 anew with RIGHT held on: it aims again from 6 degrees a second: {anew}");
}

// --- 37.3: R3 changes between running and walking ---

/// How fast the player goes along the floor while the stick is pushed `stick` ([right, ahead]) along the open way of the yard, in
/// units a second: a second of it from where they are put.
fn speed(p: &mut Playing, stick: [f32; 2], dt: f32) -> f32 {
    for _ in 0..(0.5 / dt) as usize {
        p.step(Some(&Input::default()), dt).unwrap();
    }
    p.put([300.0, -200.0, 0.0]);
    let from = p.state();
    // The way in the player's own frame: forward is (cos yaw, sin yaw), and right is (sin yaw, -cos yaw). Toward the place, and to
    // the right of that way; then the stick along them: [right, ahead].
    let (far, wide, c, s) = (-400.0 - from.feet[0], -200.0 - from.feet[1], from.yaw.cos(), from.yaw.sin());
    let whole = far.hypot(wide);
    let (on_it, beside) = ((far * c + wide * s) / whole, (far * s - wide * c) / whole);
    let on = [beside * stick[1] - on_it * stick[0], on_it * stick[1] + beside * stick[0]];
    let pictures = (1.0 / dt) as usize;
    for _ in 0..pictures {
        p.step(Some(&Input { walk: on, ..Default::default() }), dt).unwrap();
    }
    let to = p.state();
    (to.feet[0] - from.feet[0]).hypot(to.feet[1] - from.feet[1]) / (pictures as f32 * dt)
}

/// Nothing pressed for `seconds`.
fn still(p: &mut Playing, dt: f32, seconds: f32) {
    for _ in 0..(seconds / dt) as usize {
        p.step(Some(&Input::default()), dt).unwrap();
    }
}

/// 37.3: R3 changes between running and walking. Walking is as with the stick pushed half way: half as fast, whatever the stick
/// says; a smaller push stays as it is; crouched, the half of that; who carries too much is not slower still. The look is as it was,
/// and R3 held on changes nothing more.
#[test]
fn r3_changes_between_running_and_walking() {
    let set = set();
    let near = |got: f32, want: f32, what: &str| assert!((got - want).abs() < 1.5, "{what}: {got} units a second, not {want}");
    let whole = [0.0, 1.0];
    for dt in [P60, P30] {
        let mut p = set.calm();
        let (runs, half, little) = (speed(&mut p, whole, dt), speed(&mut p, [0.0, 0.5], dt), speed(&mut p, [0.0, 0.25], dt));
        near(runs, 230.0, "running");
        near(half, 115.0, "the stick half way");
        near(little, 57.5, "the stick a quarter of the way");
        near(speed(&mut p, [1.0, 1.0], dt), runs, "two ways at once run");
        let look = |p: &mut Playing| turned(p, &Input { look: [1.0, 0.0], ..Default::default() }, P60, 60).0;
        let as_ever = look(&mut p);
        // R3: walking.
        p.step(Some(&Input { pressed: R3, ..Default::default() }), dt).unwrap();
        near(speed(&mut p, whole, dt), half, "R3: walking is as with the stick pushed half way");
        near(speed(&mut p, [0.0, 0.5], dt), half, "half way stays half way");
        near(speed(&mut p, [0.0, 0.25], dt), little, "a smaller push stays as it is");
        near(speed(&mut p, [1.0, 1.0], dt), half, "two ways at once are no faster");
        near(speed(&mut p, [1.0, 0.0], dt), half, "sideways");
        assert!((look(&mut p) - as_ever).abs() < 0.01, "the look is as it was: {} and {as_ever}", look(&mut p));
        still(&mut p, dt, 5.0);
        near(speed(&mut p, whole, dt), half, "nothing pressed: it goes on walking");
        // R3 again: running. Held on, it changes nothing more.
        p.step(Some(&Input { pressed: R3, held: R3, ..Default::default() }), dt).unwrap();
        for _ in 0..(0.5 / dt) as usize {
            p.step(Some(&Input { held: R3, ..Default::default() }), dt).unwrap();
        }
        near(speed(&mut p, whole, dt), runs, "R3 again: running, held on or not");
        p.step(Some(&Input { pressed: R3, ..Default::default() }), dt).unwrap();
        near(speed(&mut p, whole, dt), half, "and walking again");
    }
    // Crouched: the half of the crouch, as with the stick pushed half way.
    let mut p = set.calm();
    p.step(Some(&Input { pressed: L3, ..Default::default() }), P60).unwrap();
    let (crouch, crouch_half) = (speed(&mut p, whole, P60), speed(&mut p, [0.0, 0.5], P60));
    assert!(crouch < 150.0 && (crouch_half / crouch - 0.5).abs() < 0.02, "crouched: {crouch}, half way {crouch_half}");
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    near(speed(&mut p, whole, P60), crouch_half, "crouched and walking: the half of the crouch");
    // Who carries too much walks anyway, 86.8: R3 does not make them slower still, standing or crouched. The crouch slows as ever.
    let (coal, bread) = (set.f(COAL), set.f(BREAD));
    let [now, most, _] = p.carried();
    p.give(coal, (most - now).floor() as i32);
    while p.carried()[0] < most + 1.0 {
        p.give(bread, 1); // a whole number more than can be carried: so much that they are burdened (`Story::burdened`)
    }
    still(&mut p, P60, 0.1); // what they carry is looked at twice a second
    let low = speed(&mut p, whole, P60);
    assert!((low - 86.8 * 0.57).abs() < 1.5, "too much carried, crouched and walking: {low} units a second, the crouch's share of 86.8");
    p.step(Some(&Input { pressed: L3, ..Default::default() }), P60).unwrap();
    near(speed(&mut p, whole, P60), 86.8, "too much carried and walking: no slower still");
    // R3 back to running changes nothing for them either, standing or crouched.
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    near(speed(&mut p, whole, P60), 86.8, "too much carried and running: the same");
    p.step(Some(&Input { pressed: L3, ..Default::default() }), P60).unwrap();
    near(speed(&mut p, whole, P60), low, "too much carried, crouched, and running: the crouch's share, as with R3");
}

/// 37.3: one short line says which it is: walking, as long as it is; running, for two seconds after R3 turned it back. Hints off
/// hide it, as they hide the sign of sneaking; R3 works all the same. In a page R3 is not heard.
#[test]
fn a_short_line_says_whether_it_is_running_or_walking() {
    let set = set();
    let mut p = set.calm();
    assert_eq!(p.walks(), (0, 0), "running: nothing is said, as ever");
    p.step(Some(&Input { pressed: SELECT, held: SELECT, ..Default::default() }), P60).unwrap();
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    assert_eq!(p.walks(), (0, 0), "in a page R3 is not heard");
    p.step(Some(&Input { pressed: CIRCLE, ..Default::default() }), P60).unwrap();
    assert_eq!(p.state().page, 0, "the book is closed");
    still(&mut p, P60, 0.1);
    assert_eq!(p.walks(), (0, 0), "the book is closed: nothing is said");
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    assert_eq!(p.walks(), (1, 1), "R3: it walks, and the line says so");
    still(&mut p, P60, 4.0);
    assert_eq!(p.walks(), (1, 1), "and says it as long as it walks");
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    assert_eq!(p.walks(), (0, 2), "R3 again: it runs, and the line says so");
    still(&mut p, P60, 105.0 / 60.0);
    assert_eq!(p.walks(), (0, 2), "one second and three quarters later: still");
    still(&mut p, P60, 0.5);
    assert_eq!(p.walks(), (0, 0), "two seconds, and nothing more is said");
    // Hints off: no line, as the sign of sneaking; R3 works all the same.
    p.hints_option(Some(false));
    p.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    assert_eq!(p.walks(), (1, 0), "hints off: it walks, and nothing is said");
    p.hints_option(Some(true));
    p.step(Some(&Input::default()), P60).unwrap(); // what is said is made anew at every picture
    assert_eq!(p.walks(), (1, 1), "hints on again: the line is back");
    // Crouched and walking: both are said.
    p.step(Some(&Input { pressed: L3, ..Default::default() }), P60).unwrap();
    assert!(p.sneak() > 0 && p.walks() == (1, 1), "crouched and walking: both are said: {} and {:?}", p.sneak(), p.walks());
}

/// 37.3: walking ends when somebody loads a game or a new one begins, and nothing of it is in a save.
#[test]
fn walking_ends_with_a_load_and_a_new_game_and_is_in_no_save() {
    let set = set();
    let mut p = set.calm();
    still(&mut p, P60, 0.5);
    let first = p.save(1).expect("a calm moment");
    // Two games from one save: one presses R3, the other nothing. Their saves are the same.
    let (mut runs, mut walks) = (Playing::new(&set.files, &errands(tale::ERRANDS), None), Playing::new(&set.files, &errands(tale::ERRANDS), None));
    runs.take(&first, 1);
    walks.take(&first, 1);
    assert_eq!((runs.walks().0, walks.walks().0), (0, 0), "loaded: running");
    runs.step(Some(&Input::default()), P60).unwrap();
    walks.step(Some(&Input { pressed: R3, ..Default::default() }), P60).unwrap();
    assert_eq!(walks.walks().0, 1, "R3 after a load is heard");
    still(&mut runs, P60, 0.5);
    still(&mut walks, P60, 0.5);
    let (saved_runs, saved_walks) = (runs.save(1).expect("calm"), walks.save(1).expect("calm"));
    assert_eq!(saved_runs, saved_walks, "the save is the same whether it runs or walks");
    // The one that was saved while walking, loaded: running.
    walks.take(&saved_walks, 1);
    still(&mut walks, P60, 0.5);
    assert_eq!(walks.walks(), (0, 0), "loaded while it walked: it runs, and nothing is said");
    near_speed(&mut walks);
    // A new game begins: running.
    assert_eq!(Playing::new(&set.files, &errands(tale::ERRANDS), None).walks().0, 0, "a new game runs");
}

/// After a load the player runs: 230 units a second with the stick whole.
fn near_speed(p: &mut Playing) {
    let got = speed(p, [0.0, 1.0], P60);
    assert!((got - 230.0).abs() < 1.5, "loaded: {got} units a second, not 230");
}

// --- 37.4: a little help without the lock ---

const DEG: f32 = std::f32::consts::PI / 180.0;
const PI: f32 = std::f32::consts::PI;
const HEALTH: i32 = 16; // `story::HEALTH`
const STRENGTH: i32 = 5; // `story::STRENGTH`
const SOMEBODY: i32 = 3; // `Struck::PERSON`: what a line meets first is somebody
const SPARE: f32 = 3.0; // how far a single pellet may pass by a point of the skin and hit it

/// A quad `a b c d` (in order round it) as two triangles.
fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> Vec<[[f32; 3]; 3]> {
    vec![[a, b, c], [a, c, d]]
}

/// A wall across the way of x at `x`: from `low` to `high` along y, from the floor up to `top`.
fn wall(x: f32, low: f32, high: f32, top: f32) -> Vec<[[f32; 3]; 3]> {
    quad([x, low, 0.0], [x, high, 0.0], [x, high, top], [x, low, top])
}

/// A thing of the yard that has a body of its own (the one whose model is `model`) stands at `at`.
fn thing_at(model: u16, at: [f32; 3]) -> impl FnOnce(&mut story::Story) {
    move |s| {
        let p = s.placed.iter_mut().find(|p| p.model == model).expect("a thing with this model");
        let up = p.middle[2] - p.at[2];
        p.at = at;
        p.middle = [at[0], at[1], at[2] + up];
    }
}

/// The yard with a floor 104 m along the way of x and 12 m wide, `more` in it, and `change` done to the story before it is written; the table of
/// aimed fire, that the lock can be on. The peg gun reaches 100 m and is loaded with 200 rounds, and a rat has all the health there is, that it
/// lives through a thousand shots.
fn helped_set(more: &[[[f32; 3]; 3]], change: impl FnOnce(&mut story::Story)) -> Set {
    let mut t = tale::make();
    change(&mut t.story);
    let s = &mut t.story;
    let (rat, gun) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap());
    s.persons.iter_mut().find(|p| p.form == rat).unwrap().health = 65_535;
    s.weapons.iter_mut().find(|w| w.item == gun).unwrap().range = 10_000;
    s.items.iter_mut().find(|i| i.form == gun).unwrap().rounds = 200;
    let v = |x: f32, y: f32, z: f32| [x, y, z];
    let mut solid = vec![];
    for x in [-5200.0f32, 0.0, 5200.0].windows(2) {
        solid.extend(quad(v(x[0], -600.0, 0.0), v(x[1], -600.0, 0.0), v(x[1], 600.0, 0.0), v(x[0], 600.0, 0.0)));
    }
    solid.extend_from_slice(more);
    let mut yard = t.rooms[1].clone();
    yard.collision = room::Collision::build(&solid).unwrap();
    t.rooms[1] = yard;
    set_with(&aim::table().behind(t.story.bytes()), t)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// From `from` to `to`: the way, and how far.
fn way(from: [f32; 3], to: [f32; 3]) -> ([f32; 3], f32) {
    let w = std::array::from_fn(|k| to[k] - from[k]);
    let far = dot(w, w).sqrt();
    (w.map(|d| d / far), far)
}

/// The middle of the points of the skin of `who`: what the crosshair is put beside.
fn middle(p: &Playing, who: story::Form) -> [f32; 3] {
    let pts = p.points(who);
    let n = pts.len() as f32;
    std::array::from_fn(|k| pts.iter().map(|q| q[k]).sum::<f32>() / n)
}

/// Whether `at` is a point of the skin of `who`.
fn on_skin(p: &Playing, who: story::Form, at: [f32; 3]) -> bool {
    p.points(who).iter().any(|q| (0..3).all(|k| q[k] == at[k]))
}

/// Of the skin of `who`: the point nearest to the line from `eye` along `ahead`, and how far it is from the line, in degrees.
fn nearest(p: &Playing, who: story::Form, eye: [f32; 3], ahead: [f32; 3]) -> (f32, [f32; 3]) {
    let mut best = (1.0f32, [0.0f32; 3]);
    for q in p.points(who) {
        let at = [q[0], q[1], q[2]];
        let v = std::array::from_fn(|k| at[k] - eye[k]);
        let (all, along) = (dot(v, v), dot(v, ahead));
        let s = ((all - along * along) / all).max(0.0);
        if s < best.0 {
            best = (s, at);
        }
    }
    (best.0.sqrt().asin().to_degrees(), best.1)
}

/// The way `u` looks, turned `left` degrees to its left and `up` degrees up: an angle from `u`, not a turn about the upright.
fn turned_way(u: [f32; 3], left: f32, up: f32) -> [f32; 3] {
    let side = [u[1], -u[0], 0.0];
    let n = (side[0] * side[0] + side[1] * side[1]).sqrt();
    let right = [side[0] / n, side[1] / n, 0.0];
    let raised = [right[1] * u[2] - right[2] * u[1], right[2] * u[0] - right[0] * u[2], right[0] * u[1] - right[1] * u[0]];
    let (l, r) = (left * DEG, up * DEG);
    std::array::from_fn(|k| u[k] * l.cos() * r.cos() - right[k] * l.sin() * r.cos() + raised[k] * r.sin())
}

/// The crosshair `left` degrees to the left of the middle of `who` and `up` degrees above it: the eye and the way of the crosshair then.
fn aimed_at(p: &mut Playing, who: story::Form, left: f32, up: f32) -> ([f32; 3], [f32; 3]) {
    let c = middle(p, who);
    let (eye, _) = p.line(10_000.0);
    let d = std::array::from_fn(|k| c[k] - eye[k]);
    let far = dot(d, d).sqrt();
    let way = turned_way(d.map(|x| x / far), left, up);
    p.turn_to(way[1].atan2(way[0]), way[2].asin());
    p.line(10_000.0)
}

impl Set {
    /// The player at [0, 0, 0] with the peg gun out and all their health; the first rat held at `at`, turned `yaw` (pi: facing the player);
    /// nobody else there but the second rat, if `other` gives where it stands and how it is turned.
    fn shooter(&self, at: [f32; 3], yaw: f32, other: Option<([f32; 3], f32)>) -> Playing<'_> {
        let [rat0, rat1, rat2] = RATS.map(|r| self.f(r));
        let mut p = self.yard();
        if other.is_none() {
            p.kill(rat1);
        }
        p.kill(rat2);
        p.set_value(HEALTH, 100_000.0);
        p.give(self.f(PEGS), 3000);
        let hold = |p: &mut Playing, input: &Input| {
            p.put([0.0, 0.0, 0.0]);
            p.hold_yaw(rat0, at, yaw);
            if let Some((feet, turned)) = other {
                p.hold_yaw(rat1, feet, turned);
            }
            p.step(Some(input), P60).unwrap();
        };
        for _ in 0..30 {
            hold(&mut p, &Input::default());
        }
        hold(&mut p, &Input { pressed: R1, held: R1, ..Default::default() });
        for _ in 0..40 {
            hold(&mut p, &Input::default());
        }
        assert_eq!(p.fight().out, 1, "the gun is out");
        p
    }

    /// A game of `shooter` with the rat `far` away and an enemy, the player's form, and the eye and the way of the crosshair.
    fn against(&self, far: f32, left: f32, up: f32) -> (Playing<'_>, story::Form, story::Form, [f32; 3], [f32; 3]) {
        let rat0 = self.f(RATS[0]);
        let mut p = self.shooter([far, 0.0, 0.0], PI, None);
        p.enemies(rat0);
        p.put([0.0, 0.0, 0.0]);
        let (eye, ahead) = aimed_at(&mut p, rat0, left, up);
        (p, self.files.player(), rat0, eye, ahead)
    }
}

/// 37.4: without the lock, with the option of it on, the crosshair beside a living enemy who can be seen: the middle of the shot goes to the nearest
/// place of their body, a point of the skin that the eye can see; left or right of them, above them, 10 m away or 40.
#[test]
fn the_middle_of_a_shot_goes_to_the_nearest_place_of_an_enemy() {
    let set = helped_set(&[], |_| {});
    for (far, left, up) in [(1000.0, 1.0, 0.0), (1000.0, -1.0, 0.0), (1000.0, 1.4, 0.0), (1000.0, 0.0, 1.4), (1000.0, -1.0, 0.6), (2000.0, -1.1, 0.3), (4000.0, 1.0, 0.0)] {
        let (mut p, me, rat0, eye, ahead) = set.against(far, left, up);
        assert_ne!(p.strike(eye, ahead, 10_000.0, me, SPARE).0, SOMEBODY, "{far} away, {left} left, {up} up: the crosshair is off them");
        let (angle, nearest) = nearest(&p, rat0, eye, ahead);
        // The lines cast to find the place are the shot's own (11.38): they are not among the 24 of a step.
        let rays = p.fight().rays;
        let to = p.helped(10_000.0).unwrap_or_else(|| panic!("{far} away, {left} left and {up} up: the middle stays where the crosshair is"));
        assert_eq!(p.fight().rays, rays, "{far} away, {left} left and {up} up: {} lines before, {} after", rays, p.fight().rays);
        assert!(on_skin(&p, rat0, to) && to == nearest, "{far} away, {left} left and {up} up: {to:?}, and the nearest place of their body is {nearest:?}");
        assert!(angle > 0.0 && angle < 1.5, "{far} away, {left} left and {up} up: the nearest place of their body is {angle} degrees from the line");
        // It is their body, and it can be seen: the line to it meets them first.
        let (on, far_to) = way(eye, to);
        let met = p.strike(eye, on, far_to + 1.0, me, SPARE);
        assert_eq!((met.0, met.2), (SOMEBODY, i32::from(rat0)), "{far} away: the line to {to:?} meets {met:?} first");
    }
}

/// 37.4: the crosshair on them already: the middle stays where the player put it. And nothing beyond a degree and a half: 20 m away the help
/// is given exactly while the nearest place of their body is within 1.5 degrees of the line.
#[test]
fn nothing_is_done_on_them_or_beyond_a_degree_and_a_half() {
    let set = helped_set(&[], |_| {});
    for (far, left, up) in [(1000.0, 0.0, 0.0), (1000.0, 0.3, 0.0), (1000.0, 0.0, 1.0), (1000.0, 0.0, -1.0), (500.0, 0.9, 0.0), (300.0, 0.8, 0.0)] {
        let (mut p, me, rat0, eye, ahead) = set.against(far, left, up);
        let met = p.strike(eye, ahead, 10_000.0, me, SPARE);
        assert_eq!((met.0, met.2), (SOMEBODY, i32::from(rat0)), "{far} away, {left} left, {up} up: the crosshair is on them");
        assert_eq!(p.helped(10_000.0), None, "{far} away, {left} left and {up} up: the crosshair is on them, and the middle stays");
    }
    let (mut p, me, rat0, ..) = set.against(2000.0, 1.0, 0.0);
    let mut seen = vec![];
    for left in [1.0f32, 1.2, 1.4, 1.6, 1.7, 1.8, 2.0, -1.7, -1.8] {
        p.put([0.0, 0.0, 0.0]);
        let (eye, ahead) = aimed_at(&mut p, rat0, left, 0.0);
        assert_ne!(p.strike(eye, ahead, 10_000.0, me, SPARE).0, SOMEBODY, "20 m away, {left} degrees: the crosshair is off them");
        let (angle, nearest) = nearest(&p, rat0, eye, ahead);
        let got = p.helped(10_000.0);
        seen.push((left, angle, got.is_some()));
        assert_eq!(got, if angle < 1.5 { Some(nearest) } else { None }, "20 m away, {left} degrees: the nearest place of their body is {angle} degrees from the line");
    }
    println!("20 m away, the crosshair so many degrees beside, the nearest place of their body so many degrees from the line, helped: {seen:?}");
    // Both sides of the line: given while it is 1.49, not from 1.54.
    assert!(seen[..5].iter().all(|s| s.2) && seen[5..7].iter().all(|s| !s.2) && seen[7].2 && !seen[8].2, "{seen:?}");
}

/// 37.4: never to a friend, never to somebody who is no enemy yet, never to a body, nor to who cannot be seen.
#[test]
fn never_to_a_friend_to_who_is_no_enemy_or_to_a_body() {
    let set = helped_set(&[], |_| {});
    let rat0 = set.f(RATS[0]);
    let me = set.files.player();
    let mut p = set.shooter([1000.0, 0.0, 0.0], PI, None);
    assert_eq!(p.enemy(rat0).0, 0, "the rat is no enemy yet");
    p.put([0.0, 0.0, 0.0]);
    let (eye, ahead) = aimed_at(&mut p, rat0, 1.0, 0.0);
    assert_ne!(p.strike(eye, ahead, 10_000.0, me, SPARE).0, SOMEBODY, "the crosshair is off them");
    p.mate(rat0);
    assert_eq!(p.helped(10_000.0), None, "a friend, and who is no enemy yet: nothing is done for them");
    p.enemies(rat0);
    assert!(p.helped(10_000.0).is_some(), "an enemy: the middle goes to them");
    p.peace(rat0);
    assert_eq!(p.helped(10_000.0), None, "they make peace: nothing is done for them");
    p.enemies(rat0);
    p.show(rat0, false);
    assert_eq!(p.helped(10_000.0), None, "who cannot be seen: nothing is done for them");
    p.show(rat0, true);
    p.kill(rat0);
    assert_eq!(p.helped(10_000.0), None, "a body: nothing is done for it");
}

/// 37.4: a shot of many pellets. None of them has the spare that lets a pellet pass by a point of the skin and hit, and the line to the nearest place
/// of the skin only grazes it: the middle goes half of the way from a place of the skin to the middle of the body, where a pellet is met. Measured
/// with three pellets of a shot.
#[test]
fn of_many_pellets_the_middle_goes_a_little_into_the_body() {
    let set = helped_set(&[], |s| {
        let gun = s.known_form(PEG_GUN).unwrap();
        s.weapons.iter_mut().find(|w| w.item == gun).unwrap().pellets = 3;
    });
    let rat0 = set.f(RATS[0]);
    let me = set.files.player();
    for (far, left) in [(1000.0, 1.0), (1000.0, -1.0), (2000.0, -1.0)] {
        let mut p = set.shooter([far, 0.0, 0.0], PI, None);
        p.enemies(rat0);
        p.put([0.0, 0.0, 0.0]);
        let (eye, ahead) = aimed_at(&mut p, rat0, left, 0.0);
        assert_ne!(p.strike(eye, ahead, 10_000.0, me, 0.0).0, SOMEBODY, "{far} away, {left} degrees: the crosshair is off them");
        let (aside, _) = nearest(&p, rat0, eye, ahead);
        assert!(aside < 1.5 && aside > 0.0, "{far} away, {left} degrees: the nearest place of their body is {aside} degrees from the line");
        let to = p.helped(10_000.0).unwrap_or_else(|| panic!("{far} away, {left} degrees: the middle stays where the crosshair is"));
        assert!(!on_skin(&p, rat0, to), "not on the skin, where a pellet would only graze it: {to:?}");
        let (on, far_to) = way(eye, to);
        let met = p.strike(eye, on, far_to, me, 0.0);
        assert_eq!((met.0, met.2), (SOMEBODY, i32::from(rat0)), "{far} away, {left} degrees: a pellet sent to {to:?} meets {met:?}");
        // Half of the way from a place of their body to the middle of it.
        let c = middle(&p, rat0);
        let from = std::array::from_fn::<f32, 3, _>(|k| 2.0 * to[k] - c[k]);
        assert!(p.points(rat0).iter().any(|q| (0..3).map(|k| (q[k] - from[k]).abs()).fold(0.0, f32::max) < 1e-3), "{far} away, {left} degrees: {to:?} is not half of the way from a place of their skin to {c:?}: {from:?}");
    }
    // What it gives: 200 shots of three pellets at 10 m, the crosshair a degree beside them, before (the option of the lock off) and after.
    let at = [1000.0, 0.0, 0.0];
    let mut made = [0i32; 2];
    for (li, lock) in [false, true].into_iter().enumerate() {
        let mut p = set.shooter(at, PI, None);
        p.enemies(rat0);
        assert_eq!(p.lock_option(Some(lock)), lock);
        let fire = Input { pressed: R1, held: R1, ..Default::default() };
        let (mut shots, mut hits) = (0, 0);
        while shots < 200 {
            p.put([0.0, 0.0, 0.0]);
            aimed_at(&mut p, rat0, -1.0, 0.0);
            if p.enemy(rat0).0 == 0 {
                p.enemies(rat0);
            }
            let before = p.fight();
            p.hold_yaw(rat0, at, PI);
            p.step(Some(&fire), P60).unwrap();
            if p.fight().shots == before.shots + 1 {
                shots += 1;
                hits += p.fight().hits - before.hits;
            }
            for _ in 0..27 {
                p.hold_yaw(rat0, at, PI);
                p.step(Some(&Input::default()), P60).unwrap();
            }
        }
        made[li] = hits;
    }
    println!("200 shots of three pellets at 10 m, the crosshair a degree beside the rat: {} pellets hit before, {} after", made[0], made[1]);
    assert!(made[1] >= made[0] + 100, "{} pellets hit before, {} after", made[0], made[1]);
}

/// 37.4: never through a wall. The crosshair on a wall or on a thing: nothing is done for who is behind it. The nearest place of their body
/// hidden behind a beam: the middle goes to the next place that can be seen, past the beam. A thing nearer to the line than they are: nothing.
#[test]
fn never_through_a_wall_or_past_what_is_nearer_to_the_line() {
    // The crosshair on a wall that stands before them.
    let side = wall(500.0, -600.0, 8.0, 300.0);
    let set = helped_set(&side, |_| {});
    let (mut p, me, _, eye, ahead) = set.against(1000.0, -1.0, 0.0);
    let met = p.strike(eye, ahead, 10_000.0, me, SPARE);
    assert_eq!(met.0, 1, "the crosshair is on the wall: {met:?}");
    assert_eq!(p.helped(10_000.0), None, "a wall under the crosshair: the middle stays");
    // A low wall before them, and the crosshair on it: their head can be seen over it, and nothing is done.
    let set = helped_set(&wall(900.0, -600.0, 600.0, 20.0), |_| {});
    let (mut p, me, _, eye, ahead) = set.against(1000.0, 0.0, -1.0);
    let met = p.strike(eye, ahead, 10_000.0, me, SPARE);
    assert_eq!(met.0, 1, "the crosshair is on the low wall: {met:?}");
    assert_eq!(p.helped(10_000.0), None, "the low wall under the crosshair: the middle stays");
    // A beam across the way, 8 high at x = 500, hides the nearest place of their body (the tip of an ear) from the eye; the crosshair passes
    // over it.
    let beam = quad([500.0, -600.0, 72.0], [500.0, 600.0, 72.0], [500.0, 600.0, 80.0], [500.0, -600.0, 80.0]);
    let open = helped_set(&[], |_| {});
    let (p, _, rat0, eye, ahead) = open.against(1000.0, 0.0, 1.4);
    let (angle, ear) = nearest(&p, rat0, eye, ahead);
    assert!(angle < 1.5 && on_skin(&p, rat0, ear), "the nearest place of their body: {ear:?}, {angle} degrees from the crosshair");
    let set = helped_set(&beam, |_| {});
    let (mut p, me, rat0, eye, ahead) = set.against(1000.0, 0.0, 1.4);
    let met = p.strike(eye, ahead, 10_000.0, me, SPARE);
    assert_eq!(met.0, 1, "the crosshair goes over the beam, and on to the floor far behind: {met:?}");
    let (on, far_to) = way(eye, ear);
    let hidden = p.strike(eye, on, far_to, me, SPARE);
    assert!(hidden.0 == 1 && hidden.1 < 600.0, "the beam hides {ear:?}: {hidden:?}");
    let to = p.helped(10_000.0).expect("their head can be seen over the beam: the middle goes to it");
    assert!(on_skin(&p, rat0, to) && to != ear, "not through the beam: {to:?}, and not the ear {ear:?}");
    let (on, far_to) = way(eye, to);
    let over = eye[2] + on[2] / on[0] * 500.0;
    assert!(over > 80.0, "the line to {to:?} passes over the beam: {over:.2} high where the beam is 80");
    let met = p.strike(eye, on, far_to, me, SPARE);
    assert_eq!((met.0, met.2), (SOMEBODY, i32::from(rat0)), "and meets them: {met:?}");
    // The crosshair on a thing.
    let set = helped_set(&[], thing_at(5, [500.0, -8.0, 60.0]));
    let (mut p, me, _, eye, ahead) = set.against(1000.0, -1.0, 0.0);
    let met = p.strike(eye, ahead, 10_000.0, me, SPARE);
    assert_eq!(met.0, 2, "the crosshair is on the thing: {met:?}");
    assert_eq!(p.helped(10_000.0), None, "a thing under the crosshair: the middle stays");
    // A thing 30 m before them whose ball comes nearer to the line than they do: nothing is done for them, though the crosshair is not on it.
    let set = helped_set(&[], thing_at(7, [500.0, -60.0, 20.0]));
    let (mut p, me, _, eye, ahead) = set.against(1000.0, -1.0, 0.0);
    assert_eq!(p.strike(eye, ahead, 10_000.0, me, SPARE).0, 1, "the crosshair is not on the thing");
    assert_eq!(p.helped(10_000.0), None, "a thing nearer to the line than they are: nothing is done for them");
    // The same thing farther from the line than they are: the middle goes to them.
    let set = helped_set(&[], thing_at(7, [500.0, -80.0, 20.0]));
    let (mut p, ..) = set.against(1000.0, -1.0, 0.0);
    assert!(p.helped(10_000.0).is_some(), "a thing farther from the line than they are: the middle goes to them");
}

/// 37.4: nobody else nearer to the line in front of them: not a friend, not who is no enemy yet. Behind them, or farther from the line: the
/// middle goes to them. Two enemies: to the one nearest to the line.
#[test]
fn nobody_else_is_nearer_to_the_line_in_front_of_them() {
    let set = helped_set(&[], |_| {});
    let [rat0, rat1] = [RATS[0], RATS[1]].map(|r| set.f(r));
    let me = set.files.player();
    // Where the second rat stands; whether it is an enemy too; how far its body is from the line beside the first one's (nearer, or not); what
    // is done: nothing, or the middle goes to the first or to the second.
    for (feet, enemy1, nearer, goes) in [(800.0, false, true, 0), (1500.0, false, false, 1), (1500.0, true, false, 1), (500.0, false, false, 1)] {
        let mut p = set.shooter([1000.0, 0.0, 0.0], PI, Some(([feet, if feet == 800.0 { -0.5 } else if feet == 1500.0 { -26.1 } else { 12.0 }, 0.0], PI)));
        p.enemies(rat0);
        if enemy1 {
            p.enemies(rat1);
        } else {
            p.peace(rat1);
        }
        p.put([0.0, 0.0, 0.0]);
        let (eye, ahead) = aimed_at(&mut p, rat0, -1.0, 0.0);
        if !enemy1 {
            p.peace(rat1); // a rat that lives so near makes itself an enemy: they are a friend again, as a script would say
        }
        assert_ne!(p.strike(eye, ahead, 10_000.0, me, SPARE).0, SOMEBODY, "rat 1 at {feet}: the crosshair is off both");
        let (a0, near0) = nearest(&p, rat0, eye, ahead);
        let (a1, near1) = nearest(&p, rat1, eye, ahead);
        let got = p.helped(10_000.0);
        let said = if got == Some(near0) {
            1
        } else if got == Some(near1) {
            2
        } else {
            0
        };
        assert_eq!((a1 < a0, said), (nearer, goes), "rat 1 at {feet}, {}: rat 0's body is {a0} and rat 1's {a1} degrees from the line", if enemy1 { "an enemy too" } else { "no enemy" });
    }
    // The second rat an enemy too and nearer to the line: the middle goes to it.
    let mut p = set.shooter([1000.0, 0.0, 0.0], PI, Some(([800.0, -0.5, 0.0], PI)));
    p.enemies(rat0);
    p.enemies(rat1);
    p.put([0.0, 0.0, 0.0]);
    let (eye, ahead) = aimed_at(&mut p, rat0, -1.0, 0.0);
    let (a0, _) = nearest(&p, rat0, eye, ahead);
    let (a1, near1) = nearest(&p, rat1, eye, ahead);
    assert!(a1 < a0 && p.helped(10_000.0) == Some(near1), "two enemies, rat 1 nearer to the line: {a1} and {a0}");
}

/// 37.4: only what is in reach of the gun, and only if the option of the lock is on. What is thrown is not turned.
#[test]
fn only_what_is_in_reach_and_only_if_the_option_says_so() {
    let set = helped_set(&[], |_| {});
    let (mut p, ..) = set.against(4000.0, 0.6, 0.0);
    assert_eq!(p.helped(3000.0), None, "40 m away, and the gun reaches 30 m: out of reach");
    assert!(p.helped(10_000.0).is_some(), "the gun reaches 100 m");
    assert!(!p.lock_option(Some(false)), "the option is off now");
    assert_eq!(p.helped(10_000.0), None, "the option of the lock off: nothing is done");
    assert!(p.lock_option(Some(true)), "the option is on again");
    assert!(p.helped(10_000.0).is_some(), "the option on again");
    // What is thrown goes where the crosshair points, the option on or off.
    let pot = set.f(BOMB);
    let mut flights = vec![];
    for lock in [true, false] {
        let at = [500.0, 0.0, 0.0];
        let rat0 = set.f(RATS[0]);
        let mut p = set.shooter(at, PI, None);
        p.enemies(rat0);
        assert_eq!(p.lock_option(Some(lock)), lock, "the option of the lock is set");
        p.give(pot, 3);
        event(&mut p, Event::Wear, pot);
        let hold = |p: &mut Playing, input: &Input| {
            p.put([0.0, 0.0, 0.0]);
            p.hold_yaw(rat0, at, PI);
            p.step(Some(input), P60).unwrap();
        };
        for _ in 0..40 {
            hold(&mut p, &Input::default());
        }
        assert_eq!((p.fight().weapon, p.fight().out), (i32::from(pot), 1), "the pot is in the hand");
        p.put([0.0, 0.0, 0.0]);
        aimed_at(&mut p, rat0, -2.0, 0.0);
        let wind = Input { pressed: R1, held: R1, ..Default::default() };
        let none = Input::default();
        let mut pictures = 0;
        while p.flying().is_empty() && pictures < 200 {
            hold(&mut p, if pictures < 30 { &wind } else { &none });
            pictures += 1;
        }
        let flying = p.flying();
        assert_eq!(flying.len(), 1, "the pot was thrown, after {pictures} pictures");
        flights.push(flying[0].1);
    }
    assert_eq!(flights[0], flights[1], "the option of the lock turns nothing that is thrown");
}

/// 37.4: not while the lock has them, and not in the aiming with the world standing still.
#[test]
fn not_while_the_lock_has_them_and_not_in_the_aiming() {
    let set = helped_set(&[], |_| {});
    let rat0 = set.f(RATS[0]);
    let at = [1000.0, 0.0, 0.0];
    let mut p = set.shooter(at, PI, None);
    p.enemies(rat0);
    let hold = |p: &mut Playing, input: &Input| {
        p.put([0.0, 0.0, 0.0]);
        p.hold_yaw(rat0, at, PI);
        p.step(Some(input), P60).unwrap();
    };
    aimed_at(&mut p, rat0, 1.0, 0.0);
    assert!(p.helped(10_000.0).is_some());
    let l1 = Input { held: L1, ..Default::default() };
    for _ in 0..60 {
        hold(&mut p, &l1);
    }
    assert_eq!(p.lock_state().0, i32::from(rat0), "L1 held: the lock has them");
    assert_eq!(p.helped(10_000.0), None, "while the lock has them: nothing is done");
    // L1 let go: the crosshair is where the lock put it, on them.
    for _ in 0..10 {
        hold(&mut p, &Input::default());
    }
    assert_eq!(p.lock_state().0, 0, "L1 let go: the lock has nobody");
    assert_eq!(p.helped(10_000.0), None, "and the crosshair is on them, where the lock left it");
    aimed_at(&mut p, rat0, 1.0, 0.0);
    assert!(p.helped(10_000.0).is_some(), "the crosshair beside them again: the middle goes to them");

    // L2 once: the world stands still, and they are chosen in a page.
    let near = [500.0, 0.0, 0.0];
    let mut p = set.shooter(near, PI, None);
    p.enemies(rat0);
    let hold = |p: &mut Playing, input: &Input| {
        p.put([0.0, 0.0, 0.0]);
        p.hold_yaw(rat0, near, PI);
        p.step(Some(input), P60).unwrap();
    };
    aimed_at(&mut p, rat0, 1.5, 0.0);
    assert!(p.helped(10_000.0).is_some());
    hold(&mut p, &Input { pressed: L2, held: L2, ..Default::default() });
    assert_eq!(now(&p).state, LOOKS, "L2 pressed once: it looks");
    assert_eq!(p.helped(10_000.0), None, "the world begins to stand still: nothing is done");
    for _ in 0..80 {
        hold(&mut p, &Input::default());
        if now(&p).state == CHOOSES {
            break;
        }
    }
    assert_eq!((now(&p).state, p.state().page), (CHOOSES, 18), "the page of the aiming");
    assert_eq!(p.helped(10_000.0), None, "in the page of the aiming: nothing is done");
    let shots = p.fight().shots;
    hold(&mut p, &Input { pressed: R1, held: R1, ..Default::default() });
    assert_eq!(p.fight().shots, shots, "in the page R1 makes no shot by hand");
    hold(&mut p, &Input { pressed: L2, held: L2, ..Default::default() });
    for _ in 0..20 {
        hold(&mut p, &Input::default());
        if now(&p).state == OFF && p.state().page == 0 {
            break;
        }
    }
    assert_eq!((now(&p).state, p.state().page), (OFF, 0), "L2 again: the page is gone");
    assert!(p.helped(10_000.0).is_some(), "the page is gone and the world goes on: the crosshair is beside them, and the middle goes to them");
}

/// 37.4: only for a pad. What a bot writes is not helped: asked for it, nothing; and the same 200 shots, the crosshair 2 degrees beside a rat
/// 5 m away, hit as seldom as ever by a bot, and often by a pad.
#[test]
fn not_for_what_a_bot_writes() {
    let set = helped_set(&[], |_| {});
    let at = [500.0, 0.0, 0.0];
    let (mut p, ..) = set.against(1000.0, 1.0, 0.0);
    assert!(p.helped(10_000.0).is_some(), "asked for a pad");
    assert_eq!(p.helped_as(false, 10_000.0), None, "asked for what a bot writes: nothing is done");
    let mut made = vec![];
    for pad in [true, false] {
        let rat0 = set.f(RATS[0]);
        let mut p = set.shooter(at, PI, None);
        p.enemies(rat0);
        p.not_pad(!pad);
        let fire = Input { pressed: R1, held: R1, ..Default::default() };
        let (mut shots, mut hits) = (0, 0);
        while shots < 200 {
            p.put([0.0, 0.0, 0.0]);
            aimed_at(&mut p, rat0, -2.0, 0.0);
            if p.enemy(rat0).0 == 0 {
                p.enemies(rat0);
            }
            let before = p.fight();
            p.hold_yaw(rat0, at, PI);
            p.step(Some(&fire), P60).unwrap();
            if p.fight().shots == before.shots + 1 {
                shots += 1;
                hits += i32::try_from(p.fight().hits - before.hits).unwrap();
            }
            for _ in 0..27 {
                p.hold_yaw(rat0, at, PI);
                p.step(Some(&Input::default()), P60).unwrap();
            }
        }
        made.push(hits);
    }
    println!("200 shots at 5 m, the crosshair 2 degrees beside the rat: {} hits by a pad, {} by a bot", made[0], made[1]);
    assert!(made[0] >= 100, "a pad: {} hits of 200", made[0]);
    assert!(made[1] <= 40, "a bot: {} hits of 200", made[1]);
}

/// 37.4: what it gives, measured. Hits of 1,000 shots at 5, 10, 20 and 40 m with the crosshair 0, 0.5, 1 and 2 degrees beside a rat that faces
/// the player: before (the same input taken as what a bot writes, for which nothing is helped: the shot of the old code, to the pellet) and after,
/// standing and walking (R3, sideways), by somebody who has just begun, with the option of the lock on. How many of the thousand were helped is
/// counted by the engine (`Battle::helped`). The table is printed; what is held to: the crosshair was where it was meant to be; where no shot
/// was helped the thousand are the same to one (nothing else is touched); where all were, never fewer by more than the shot's own noise, and
/// alike whatever way the crosshair is beside them; and at 5 and 10 m, where a beginner needs it, many more hit.
#[test]
fn a_thousand_shots_before_and_after_standing_and_walking() {
    const SHOTS: u32 = 1000;
    let set = helped_set(&[], |_| {});
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let pegs = set.f(PEGS);
    // [standing, walking][5, 10, 20, 40 m][0, 0.5, 1, 2 degrees beside][before, after]; `helped`: of the thousand after, how many were.
    let mut hits = [[[[0u32; 2]; 4]; 4]; 2];
    let mut helped = [[[[0u32; 2]; 4]; 4]; 2];
    let (mut worst, mut drifted, mut made_peace, mut beginner) = (0.0f32, 0.0f32, 0, [0.0f32; 2]);
    let (mut worst_at, mut drift_at) = ([0usize; 4], [0usize; 4]);
    for (wi, walking) in [false, true].into_iter().enumerate() {
        for (di, far) in [500.0f32, 1000.0, 2000.0, 4000.0].into_iter().enumerate() {
            for (oi, beside) in [0.0f32, 0.5, 1.0, 2.0].into_iter().enumerate() {
                for (li, pad) in [false, true].into_iter().enumerate() {
                    let mut p = set.yard();
                    p.kill(rat1);
                    p.kill(rat2);
                    p.set_value(HEALTH, 100_000.0);
                    p.give(pegs, 3000);
                    p.not_pad(!pad); // before: what a bot writes, for which nothing is helped
                    let at = [far, 0.0, 0.0];
                    let still = Input::default();
                    let walk = Input { walk: [1.0, 0.0], ..Default::default() };
                    let fire = Input { pressed: R1, held: R1, walk: if walking { [1.0, 0.0] } else { [0.0, 0.0] }, ..Default::default() };
                    let going = if walking { &walk } else { &still };
                    let hold = |p: &mut Playing, input: &Input| {
                        p.put([0.0, 0.0, 0.0]);
                        p.hold_yaw(rat0, at, PI);
                        p.step(Some(input), P60).unwrap();
                    };
                    for _ in 0..30 {
                        hold(&mut p, &still);
                    }
                    hold(&mut p, &fire);
                    for _ in 0..40 {
                        hold(&mut p, &still);
                    }
                    if walking {
                        hold(&mut p, &Input { pressed: R3, ..Default::default() });
                    }
                    if [wi, di, oi, li] == [0, 0, 0, 0] {
                        let gun = set.f(PEG_GUN);
                        let skill = i32::from(set.story.items.iter().find(|i| i.form == gun).unwrap().skill);
                        beginner = [p.value(skill), p.value(STRENGTH)];
                    }
                    // The player goes before they shoot. One stride from [0, 0, 0] is how far; at the shot it is to the right of the way the
                    // player looks then.
                    p.turn_to(0.0, 0.0);
                    hold(&mut p, going);
                    let stride = p.state().feet;
                    let stride_len = (stride[0] * stride[0] + stride[1] * stride[1]).sqrt();
                    assert!((stride_len - if walking { 115.0 * P60 } else { 0.0 }).abs() < 2e-3 && stride[2].abs() < 1e-4, "one stride: {stride:?}");
                    let (mut pace, mut lost, mut shots) = ([f32::MAX, f32::MIN], 0, 0);
                    while shots < SHOTS {
                        p.put([0.0, 0.0, 0.0]);
                        let c = middle(&p, rat0);
                        // The eye is the head, and it goes with the way the player looks: asked again after every turn.
                        let (mut set_to, mut turn) = ([0.0f32; 2], [0.0f32; 3]);
                        for _ in 0..3 {
                            turn = if walking { [stride_len * set_to[0].sin(), -stride_len * set_to[0].cos(), 0.0] } else { [0.0f32; 3] };
                            let now = p.line(10_000.0).0;
                            let d = std::array::from_fn(|k| c[k] - now[k] - turn[k]);
                            let far_c = dot(d, d).sqrt();
                            let way = turned_way(d.map(|x| x / far_c), beside, 0.0);
                            set_to = [way[1].atan2(way[0]), way[2].asin()];
                            p.turn_to(set_to[0], set_to[1]);
                        }
                        if p.enemy(rat0).0 == 0 {
                            p.enemies(rat0);
                            lost += 1;
                        }
                        let (eye, aimed) = p.line(10_000.0);
                        let there: [f32; 3] = std::array::from_fn(|k| eye[k] + turn[k]);
                        let d = std::array::from_fn(|k| c[k] - there[k]);
                        let far_c = dot(d, d).sqrt();
                        // How far the crosshair is from the rat's middle: by the sine, that a small angle keeps its digits.
                        let sine = (d[1] * aimed[2] - d[2] * aimed[1], d[2] * aimed[0] - d[0] * aimed[2], d[0] * aimed[1] - d[1] * aimed[0]);
                        let err = (((sine.0 / far_c).powi(2) + (sine.1 / far_c).powi(2) + (sine.2 / far_c).powi(2)).sqrt().asin() / DEG - beside).abs();
                        if err > worst {
                            worst = err;
                            worst_at = [wi, di, oi, li];
                        }
                        let before = p.fight();
                        hold(&mut p, &fire);
                        if p.fight().shots == before.shots + 1 {
                            shots += 1;
                            helped[wi][di][oi][li] += u32::try_from(p.fight().helped - before.helped).unwrap();
                            hits[wi][di][oi][li] += u32::try_from(p.fight().hits - before.hits).unwrap();
                            let drift = (0..3).map(|k| (p.state().feet[k] - turn[k]).abs()).fold(0.0, f32::max);
                            if drift > drifted {
                                drifted = drift;
                                drift_at = [wi, di, oi, li];
                            }
                            pace = [pace[0].min(p.pace()), pace[1].max(p.pace())];
                        }
                        for _ in 0..27 {
                            hold(&mut p, going);
                        }
                    }
                    made_peace += lost;
                    assert!((pace[0] - if walking { 115.0 } else { 0.0 }).abs() < 0.01 && pace[1] - pace[0] < 0.01, "how fast the player went at the shot: {pace:?}");
                }
            }
        }
    }
    assert!(worst < 2e-4, "the crosshair was {worst} degrees from where it was meant to be in {worst_at:?}");
    assert!(drifted < 1e-3, "the eye was {drifted} from where it was thought to be at the shot in {drift_at:?}");
    println!("somebody who has just begun: {beginner:?}, the skill of the gun and their strength; the rat made peace and was made an enemy again {made_peace} times");
    println!("| | 0 degrees beside | 0.5 | 1 | 2 |");
    println!("|---|---|---|---|---|");
    for (wi, how) in ["standing", "walking"].into_iter().enumerate() {
        for (di, m) in [5, 10, 20, 40].into_iter().enumerate() {
            let cells = (0..4).map(|oi| format!("{} → {}", hits[wi][di][oi][0], hits[wi][di][oi][1])).collect::<Vec<_>>().join(" | ");
            println!("| {how}, {m} m | {cells} |");
        }
    }
    println!("of 1,000 shots, helped: {:?}", helped.map(|w| w.map(|d| d.map(|o| o[1]))));
    // What is held, of the 32 cells: where no shot was helped, the thousand are the same to one; where all but a stray one were, never fewer by
    // more than the shot's own noise.
    let (mut all, mut same, mut stray, mut helped_all) = ([0u32; 2], 0, 0, 0);
    for wi in 0..2 {
        for di in 0..4 {
            for oi in 0..4 {
                let (before, after, many) = (hits[wi][di][oi][0], hits[wi][di][oi][1], helped[wi][di][oi][1]);
                (all[0], all[1]) = (all[0] + before, all[1] + after);
                if many == 0 {
                    // The shot of the old code, to the pellet.
                    same += 1;
                    assert_eq!(before, after, "[{wi}][{di}][{oi}]: no shot was helped, and the thousand must be the same to one");
                } else if many >= SHOTS - 20 {
                    helped_all += 1;
                    assert!(after + 10 >= before, "[{wi}][{di}][{oi}]: {after} after, {before} before, and every shot was helped");
                } else {
                    stray += 1;
                }
            }
        }
    }
    for wi in 0..2 {
        // 2 degrees beside them at 5 m, and 1 degree at 10 m: where a beginner needs it. Every shot but a stray one is helped, and of the
        // thousand at least 100 more hit.
        for (di, oi, m, degree) in [(0, 3, 5, 2), (1, 2, 10, 1)] {
            assert!(helped[wi][di][oi][1] >= SHOTS - 20, "[{wi}] {m} m, {degree} degrees beside: {} of the thousand helped", helped[wi][di][oi][1]);
            assert!(hits[wi][di][oi][1] >= hits[wi][di][oi][0] + 100, "[{wi}] {m} m, {degree} degrees beside: {} after, {} before", hits[wi][di][oi][1], hits[wi][di][oi][0]);
        }
        // 2 degrees beside them at 10 m: there the nearest place of their body is more than 1.5 degrees from the line. A stray one at most.
        assert!(helped[wi][1][3][1] <= 20, "[{wi}] 10 m, 2 degrees beside: {} of the thousand helped", helped[wi][1][3][1]);
        // 20 m and 40 m, 0.5 and 1 degree beside: every shot but a stray one is helped, and the two are alike: where the crosshair is within
        // 1.5 degrees of them no longer matters.
        for (di, m) in [(2, 20), (3, 40)] {
            for (oi, degree) in [(1, 0.5), (2, 1.0)] {
                assert!(helped[wi][di][oi][1] >= SHOTS - 20, "[{wi}] {m} m, {degree} degrees beside: {} of the thousand helped", helped[wi][di][oi][1]);
            }
            let (half, whole) = (hits[wi][di][1][1], hits[wi][di][2][1]);
            assert!((half as i32 - whole as i32).abs() <= 40, "[{wi}] {m} m, 0.5 and 1 degree beside: {half} and {whole} hit");
        }
    }
    // 20 cells nothing is done in (the crosshair on them, or they beyond 1.5 degrees), 12 where every shot is helped, none with a stray one
    // (two before shots were decided on the old clock of the animations, #165).
    assert_eq!((same, helped_all, stray), (20, 12, 0), "cells where nothing, all, or a stray shot is helped");
    println!("all together, of 32,000 shots: {} hit before, {} after", all[0], all[1]);
    assert!(all[1] >= all[0] + 1500, "of 32,000 shots: {all:?}, hits before and after");
}

/// 37.4, measured: what the shot of a beginner does around the middle of a body when nothing is helped. The crosshair is put so many degrees
/// from the middle of the rat: beside it (to the left: positive) or below or above it (up: positive is above): how many of 600 hit. A degree
/// and a half beside the middle costs more than half of the shots at every distance, and left is as right; the body is tall, so a degree and
/// a half under or over its middle still hits at 5 m and at 10 m.
#[test]
fn hits_fall_as_the_crosshair_leaves_the_middle_of_the_body() {
    let set = helped_set(&[], |_| {});
    let [rat0, rat1, rat2] = RATS.map(|r| set.f(r));
    let pegs = set.f(PEGS);
    let offsets = [
        (0.0f32, 0.0f32),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.75, 0.0),
        (1.0, 0.0),
        (-0.25, 0.0),
        (-0.5, 0.0),
        (-1.0, 0.0),
        (0.0, 0.25),
        (0.0, 0.5),
        (0.0, -0.25),
        (0.0, -0.5),
        (0.0, -1.0),
        (1.5, 0.0),
        (-1.5, 0.0),
        (0.0, 1.0),
        (0.0, -1.5),
    ];
    let mut table = vec![];
    for (far, m) in [(500.0f32, 5), (1000.0, 10), (2000.0, 20), (4000.0, 40)] {
        for (beside, up) in offsets {
            let mut p = set.yard();
            p.kill(rat1);
            p.kill(rat2);
            p.set_value(HEALTH, 100_000.0);
            p.give(pegs, 3000);
            p.not_pad(true);
            let at = [far, 0.0, 0.0];
            let still = Input::default();
            let fire = Input { pressed: R1, held: R1, ..Default::default() };
            let hold = |p: &mut Playing, input: &Input| {
                p.put([0.0, 0.0, 0.0]);
                p.hold_yaw(rat0, at, PI);
                p.step(Some(input), P60).unwrap();
            };
            for _ in 0..30 {
                hold(&mut p, &still);
            }
            hold(&mut p, &fire);
            for _ in 0..40 {
                hold(&mut p, &still);
            }
            let (mut hits, mut shots) = (0u32, 0u32);
            while shots < 600 {
                p.put([0.0, 0.0, 0.0]);
                let c = middle(&p, rat0);
                for _ in 0..3 {
                    let now = p.line(10_000.0).0;
                    let d = std::array::from_fn(|k| c[k] - now[k]);
                    let far_c = dot(d, d).sqrt();
                    let way = turned_way(d.map(|x| x / far_c), beside, up);
                    p.turn_to(way[1].atan2(way[0]), way[2].asin());
                }
                if p.enemy(rat0).0 == 0 {
                    p.enemies(rat0);
                }
                let before = p.fight();
                hold(&mut p, &fire);
                if p.fight().shots == before.shots + 1 {
                    shots += 1;
                    hits += u32::try_from(p.fight().hits - before.hits).unwrap();
                }
                for _ in 0..27 {
                    hold(&mut p, &still);
                }
            }
            assert!(shots == 600 && p.fight().helped == 0, "{m} m: {shots} shots, {} helped", p.fight().helped);
            table.push((m, beside, up, hits));
            println!("{m} m, {beside} beside, {up} up: {hits} of {shots}");
        }
    }
    let hits = |m: i32, beside: f32, up: f32| table.iter().find(|t| t.0 == m && t.1 == beside && t.2 == up).unwrap().3;
    // From the middle to a degree and a half beside it: more than half of the shots are lost, at every distance.
    for m in [5, 10, 20, 40] {
        let (on, off) = (hits(m, 0.0, 0.0), hits(m, 1.5, 0.0));
        assert!(on >= 25 && off <= on / 2, "{m} m: {on} on the middle, {off} a degree and a half beside it");
    }
    // Left is as right.
    for (m, beside) in [(5, 0.5f32), (10, 0.5), (10, 1.0), (20, 1.0)] {
        let (left, right) = (hits(m, beside, 0.0), hits(m, -beside, 0.0));
        assert!(left.abs_diff(right) <= 60, "{m} m, {beside} degrees: {left} to the left, {right} to the right");
    }
    // The body is tall: a degree and a half over its middle, and so much under it, still hits near by.
    for up in [1.0f32, -1.5] {
        assert!(hits(5, 0.0, up) >= 400 && hits(10, 0.0, up) >= 120, "{up} up: {} at 5 m and {} at 10 m", hits(5, 0.0, up), hits(10, 0.0, up));
    }
    // A degree beside the middle: two thirds are lost at 10 m, and five sixths at 20 m.
    assert!(hits(5, 1.0, 0.0) >= 300 && hits(10, 1.0, 0.0) <= 200 && hits(20, 1.0, 0.0) <= 75, "a degree beside: {}, {} and {}", hits(5, 1.0, 0.0), hits(10, 1.0, 0.0), hits(20, 1.0, 0.0));
}
