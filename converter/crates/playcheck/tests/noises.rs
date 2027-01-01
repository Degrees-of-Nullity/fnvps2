//! What happens is told once, by who does it and when it is done (docs/invariants.md, 14): the small game of Kilnlight.

use kilnlight::rats::more::{BOMB, NEST, OLD, PEG_GUN, RATS as THREE, SLY};
use kilnlight::tale::{self, more};
use playcheck::playing::{errands, Files, Input, Playing};
use std::collections::BTreeMap;
use story::small::id;

const PICTURE: f32 = 1.0 / 29.97;
const RATS: [u32; 7] = [THREE[0], THREE[1], THREE[2], SLY, OLD, NEST[0], NEST[1]];
// Cue in runtime/core/bank.h.
const OPENS: u8 = 1;
const CLOSES: u8 = 2;
const TAKEN: u8 = 4;
const FIRES: u8 = 6;
const RELOADS: u8 = 9;
const DRAWN: u8 = 10;
const IDLES: u8 = 12;
const ATTACKS: u8 = 14;
const HURT: u8 = 15;
const DIES: u8 = 16;
const BURSTS: u8 = 18;
const FEET: std::ops::Range<u8> = 20..24;
const HITS: u8 = 32;
const STEPS: [u8; 2] = [48, 64];
const BODY: u32 = 0xff00_0000;
const MY_BODY: u32 = 0xff00_ffff;

fn files() -> (Files, story::Story) {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), t.story)
}

#[test]
fn what_happens_is_told_once() {
    let (files, story) = files();
    let f = |id: u32| story.known_form(id).unwrap();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&files, &list, None);
    let lying: Vec<u16> = story.placed.iter().filter(|p| p.base == f(id::COAL)).map(|p| p.form).collect();
    assert!(!lying.is_empty() && lying.iter().all(|c| p.there(*c)) && !p.there(f(id::COAL)), "what is no thing in the world is nowhere");
    let mut told: BTreeMap<(u8, u32, bool), i32> = BTreeMap::new();
    let (mut walked, mut last, mut dead, mut coal) = (0.0, p.state(), 0, 0);
    let mut others: BTreeMap<u32, ([f32; 3], f32)> = BTreeMap::new();
    for i in 0..30 * 400 {
        let s = p.step(None, PICTURE).unwrap();
        let now = p.happens();
        assert!(now.len() <= 32);
        assert!(now.iter().filter(|h| h.0 == HITS).count() <= 3, "the pellets of one shot are few");
        now.iter().for_each(|h| *told.entry(*h).or_default() += 1);
        for who in [id::POTTER, id::CAT].iter().chain(&RATS) {
            if let Some((at, ..)) = p.walker(f(*who)) {
                let o = others.entry(*who).or_insert((at, 0.0));
                let gone = (at[0] - o.0[0]).hypot(at[1] - o.0[1]);
                *o = (at, o.1 + if gone < 100.0 { gone } else { 0.0 });
            }
        }
        let more = p.count(f(id::ME), f(id::COAL));
        assert_eq!(now.iter().any(|h| h.0 == TAKEN && h.1 == id::COAL), more > coal, "picture {i}: what one gets is heard when one has it");
        coal = more;
        let died = RATS.iter().filter(|r| p.enemy(f(**r)).1 <= 0.0).count() as i32;
        assert_eq!(now.iter().filter(|h| h.0 == DIES).count() as i32, died - dead, "picture {i}: each dies once");
        dead = died;
        if s.room == last.room {
            walked += (s.feet[0] - last.feet[0]).hypot(s.feet[1] - last.feet[1]);
        }
        last = s;
        if s.errand as usize == tale::ERRANDS.len() {
            break;
        }
    }
    assert_eq!(last.errand as usize, tale::ERRANDS.len(), "{last:?}");
    assert!(lying.iter().any(|c| !p.there(*c)), "what was taken lets nothing be heard any more");
    println!("{told:?}, {walked:.0} units");
    let count = |cue: u8, what: Option<u32>, mine: Option<bool>| told.iter().filter(|(k, _)| k.0 == cue && what.is_none_or(|w| w == k.1) && mine.is_none_or(|m| m == k.2)).map(|(_, n)| n).sum::<i32>();
    assert_eq!(count(OPENS, Some(more::DOOR_KIND), Some(true)), last.loads - 1, "a door for every way into another room");
    assert_eq!(count(FIRES, Some(PEG_GUN), Some(true)) + count(ATTACKS, Some(BOMB), Some(true)), p.fight().shots);
    assert_eq!((count(BURSTS, Some(BOMB), None), count(BURSTS, None, None)), (p.blasts() as i32, p.blasts() as i32));
    assert!(count(ATTACKS, None, Some(true)) >= 1, "a blow is heard, and is no shot");
    assert!(count(DRAWN, None, Some(true)) >= 1 && count(HITS, None, None) >= 4);
    assert_eq!(count(OPENS, Some(more::GATE_KIND), Some(false)), 1, "the gate, once while it swings");
    assert_eq!(count(CLOSES, Some(more::GATE_KIND), None), 0, "it stays open");
    assert_eq!((count(DIES, None, None), count(HURT, None, None)), (7, p.fight().hits - 7), "who dies does not cry out as well");
    assert!(count(HURT, None, None) >= 1 && count(IDLES, None, Some(false)) >= 1);
    assert!(told.keys().filter(|k| [DIES, IDLES, HURT].contains(&k.0)).all(|k| k.1 & BODY == BODY && k.1 != MY_BODY), "creatures alone say so by themselves");
    assert!(count(RELOADS, None, None) <= p.fight().shots, "nobody loads what is full");
    let steps = STEPS.map(|s| count(s, None, Some(true)));
    assert!((steps[0] - steps[1]).abs() <= 1, "one foot after the other: {steps:?}");
    let (gone, heard) = (others.values().map(|o| o.1).sum::<f32>(), told.iter().filter(|(k, _)| !k.2 && (FEET.contains(&k.0) || STEPS.contains(&k.0))).map(|(_, n)| n).sum::<i32>());
    println!("the others: {heard} steps on {gone:.0} units");
    assert!(heard > 10 && heard as f32 * 20.0 <= gone, "{heard} steps on {gone} units: feet that come down where they stand");
    let each = walked / (steps[0] + steps[1]) as f32;
    assert!((40.0..140.0).contains(&each), "{each} units a step");
}

#[test]
fn who_stands_still_is_not_heard() {
    let (files, story) = files();
    let mut p = Playing::new(&files, &[], None);
    let potter = story.known_form(id::POTTER).unwrap();
    let (mut last, mut walked, mut steps) = (None, 0.0, 0);
    for i in 0..600 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        assert!(!p.happens().iter().any(|h| h.2 && h.0 >= HITS), "picture {i}: {:?}", p.happens());
        let now = p.walker(potter).map(|w| w.0);
        if let (Some(a), Some(b)) = (last, now) {
            let (a, b): ([f32; 3], [f32; 3]) = (a, b);
            walked += (a[0] - b[0]).hypot(a[1] - b[1]);
        }
        last = now;
        steps += p.happens().iter().filter(|h| !h.2 && STEPS.contains(&h.0)).count();
    }
    assert!(steps as f32 * 40.0 <= walked, "{steps} steps on {walked} units");
}

#[test]
fn a_shot_of_many_pellets_is_three_hits() {
    let (files, story) = files();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..3 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.shoot(story.known_form(PEG_GUN).unwrap(), 9);
        assert_eq!(p.happens().iter().filter(|h| h.0 == HITS).count(), 3);
    }
}

#[test]
fn people_die_without_the_cry_of_an_animal() {
    let (files, story) = files();
    let mut p = Playing::new(&files, &[], None);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    p.kill(story.known_form(id::POTTER).unwrap());
    for _ in 0..60 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        assert!(!p.happens().iter().any(|h| h.0 == DIES || h.0 == HURT));
    }
}
