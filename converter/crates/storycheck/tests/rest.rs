//! Who moves the time, and what an hour of sleeping or waiting is, by the rules alone (`runtime/story/hours.cpp`): docs/invariants.md, chapter 28;
//! the model is proofs/tla/Rest.tla.

use story::small::*;
use story::*;
use storycheck::{Play, Working};

const FRAME: f32 = 1.0 / 60.0;
const HEALTH: i32 = 16;
/// The clock runs thirty times as fast as play, so an hour is two minutes.
const HOUR_SECONDS: f32 = 120.0;

fn clock(g: &Small) -> [u32; 2] {
    [id::HOUR, id::DAYS].map(|i| g.s.forms[g.f(i) as usize].index.into())
}
/// The small story with a chest for the potter's goods that is filled again, and two plans by the hour before her old ones.
struct World {
    g: Small,
    chest: Form,
    plans: [Form; 2],
}
fn world() -> World {
    let mut g = small();
    let coal = g.f(id::COAL);
    let (first_item, items) = g.s.links([coal, 60]);
    let kind = g.s.define(2000, Kind::Thing, g.s.things.len());
    g.s.things.push(Thing { form: kind, kind: 6, first_item, items: items as u16 / 2, flags: 4, ..Default::default() });
    let chest = g.s.define(2001, Kind::Placed, g.s.placed.len());
    g.s.placed.push(Placed { form: chest, base: kind, place: g.f(id::YARD), instance: NO_INSTANCE, kind: 6, ..Default::default() });
    let potter = g.f(id::POTTER);
    g.s.placed.iter_mut().find(|p| p.form == potter).unwrap().other = chest;
    let plans = [(22u8, 8), (12, 1)].map(|(hour, hours)| {
        let form = g.s.define(2002 + u32::from(hour), Kind::Package, g.s.packages.len());
        g.s.packages.push(Package { form, kind: 12, hour, hours, ..Default::default() });
        form
    });
    let (stoke, idle) = (g.f(id::STOKE), g.f(id::IDLE));
    let (first_package, packages) = g.s.links([plans[0], plans[1], stoke, idle]);
    let kind = g.f(id::POTTER_KIND);
    let p = g.s.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (p.first_package, p.packages) = (first_package, packages as _);
    g.bytes = g.s.bytes();
    World { g, chest, plans }
}
fn begin(g: &Small) -> (Play, Form) {
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.end_talk();
    p.close_menu();
    p.look_every(1.0);
    p.aims(1);
    p.tick(FRAME);
    (p, g.f(id::ME))
}

/// 28.1: the two hundredth day is as long as the first, by pictures of any length and by hours, and hour and day do not part.
#[test]
fn the_calendar_loses_nothing() {
    let g = small();
    let [hour, days] = clock(&g);
    for (day, pictures_a_second) in [(0.0, 60.0f64), (5.0, 50.0), (127.0, 60.0), (250.0, 60.0), (1000.0, 25.0)] {
        let (mut p, _) = begin(&g);
        (p.set_global(hour, 0.0), p.set_global(days, day));
        for _ in 0..(1.25 * 24.0 * 120.0 * pictures_a_second) as u32 { p.tick(1.0 / pictures_a_second as f32) }
        for _ in 0..18 { p.rest_hour(0) }
        let (h, d) = (p.global(hour), p.global(days));
        // Two minutes of the clock are four seconds of play.
        assert!((d - day - 2.0).abs() < 0.0014, "by day {day}: {d}");
        assert!(h.min(24.0 - h) < 0.034, "by day {day}: {h}");
    }
}

/// 28.1: whatever a script makes of the clock, the hour is one of the day, and the next sensible number counts on as if nothing had been.
#[test]
fn a_script_may_set_the_clock() {
    let g = small();
    let [hour, days] = clock(&g);
    let (mut p, _) = begin(&g);
    for odd in [25.0, 71.5, -3.0, 1e30, f32::INFINITY, f32::NAN, f32::NEG_INFINITY] {
        for rests in [true, false] {
            (p.set_global(hour, odd), p.set_global(days, odd));
            if rests { p.rest_hour(1) } else { p.tick(FRAME) }
            assert!((0.0..24.0).contains(&p.global(hour)), "{odd}: {}", p.global(hour));
        }
        (p.set_global(hour, 23.0), p.set_global(days, 5.25));
        p.rest_hour(0);
        assert!(p.global(hour) < 0.01, "after {odd}: {}", p.global(hour));
        assert!((p.global(days) - 5.25 - 1.0 / 24.0).abs() < 1e-5, "the day does not care what the hour is: {}", p.global(days));
    }
}

/// 28.2: a step as long as many days fills the chests if one of the midnights in it is one for that, and only then.
#[test]
fn every_midnight_counts_however_long_the_step_is() {
    let w = world();
    let [_, days] = clock(&w.g);
    let coal = w.g.f(id::COAL);
    let mut filled = 0;
    for from in 0..14 {
        for eighths in 1..90 {
            let (mut p, _) = begin(&w.g);
            p.set_global(days, from as f32 + 0.5);
            p.give(w.chest, coal, -60);
            p.tick(eighths as f32 * 3.0 * HOUR_SECONDS);
            let to = from as f32 + 0.5 + eighths as f32 / 8.0;
            let due = (from + 1..=to as i32).any(|d| d % 7 == 0 || d % 7 == 3);
            assert_eq!(p.count(w.chest, coal), if due { 60 } else { 0 }, "from {from}.5 to {to}");
            filled += u32::from(due);
        }
    }
    assert!((800..1200).contains(&filled), "{filled}");
}

/// What the time has done to everybody who waits for it.
#[derive(Debug, PartialEq)]
struct After {
    goods: i32,
    plans: Vec<(i32, i32)>,
    health: f32,
    left: Vec<u32>,
    laid: usize,
}

/// 28.3: so many hours of rest do what so many hours of play do: goods, effects, plans one after the other, what lies about elsewhere, calendar.
#[test]
fn hours_of_rest_are_hours_of_play() {
    let mut w = world();
    let mut aid = |form: u32, amount: u16, seconds: u16| {
        let first_dose = w.g.s.doses.len() as u16;
        w.g.s.doses.push(Dose { amount, seconds, value: HEALTH as u8, ..Default::default() });
        let form = w.g.s.define(form, Kind::Item, w.g.s.items.len());
        w.g.s.items.push(Item { form, kind: 3, first_dose, doses: 1, instance: NO_INSTANCE, ..Default::default() });
        form
    };
    let (short, long) = (aid(3000, 1, 50), aid(3001, 1, 2000));
    let [hour, days] = clock(&w.g);
    let [me, hall, yard, coal] = [id::ME, id::HALL, id::YARD, id::COAL].map(|i| w.g.f(i));
    let mut dice = 28u32;
    let mut below = |n: u32| {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        dice % n
    };
    let (mut slept_in, mut refilled) = (0, 0);
    for _ in 0..60 {
        let (day, at, hours) = (below(20) as f32, below(24) as f32, 1 + below(24));
        let [rest, play] = [true, false].map(|rests| {
            let (mut p, _) = begin(&w.g);
            (p.set_global(hour, at + 0.25), p.set_global(days, day + (at + 0.25) / 24.0));
            p.set_value(me, 7, 10.0);
            p.hurt(me, 95.0, 0);
            for item in [short, long] { (p.give(me, item, 1), p.use_item(item)); }
            p.stands(true);
            p.enter(yard);
            (p.give(me, coal, 1), p.lay(coal, 1));
            p.enter(hall);
            p.give(w.chest, coal, -60);
            // Everybody has looked at the hour that it is.
            for _ in 0..61 { p.tick(FRAME) }
            let before = p.steps().len();
            if rests {
                for _ in 0..hours { p.rest_hour(0) }
            } else {
                for _ in 0..hours * 120 * 4 { p.tick(0.25) }
            }
            let plans = p.steps()[before..].iter().filter(|s| s.what == "package_chosen").map(|s| (s.a, s.b)).collect();
            // What lies about is looked at when a door is used; a rest does it by itself.
            if !rests { p.enter(yard); p.enter(hall) }
            assert_eq!(p.faults(), 0);
            let after = After { goods: p.count(w.chest, coal), plans, health: p.value(me, HEALTH).round(), left: p.working().iter().map(|w: &Working| w.left).collect(), laid: p.laid().len() };
            (after, p.global(hour), p.global(days))
        });
        assert_eq!(rest.0, play.0, "{hours} hours from {at} on day {day}");
        assert!((rest.1 - play.1).abs() < 0.01 && (rest.2 - play.2).abs() < 0.001, "{rest:?} {play:?}");
        slept_in += u32::from(rest.0.plans.contains(&(w.g.f(id::POTTER).into(), w.plans[1].into())));
        refilled += u32::from(rest.0.goods > 0);
    }
    assert!(slept_in > 10 && refilled > 5, "{slept_in} {refilled}");
}

/// 28.3: whoever goes by the clock does so in places that are not loaded, too; nobody else there begins anything.
#[test]
fn the_clock_leads_people_elsewhere() {
    let w = world();
    let [hour, days] = clock(&w.g);
    let potter = i32::from(w.g.f(id::POTTER));
    let (mut p, _) = begin(&w.g);
    p.enter(w.g.f(id::YARD));
    (p.set_global(hour, 11.0), p.set_global(days, 4.5));
    let before = p.steps().len();
    for _ in 0..24 { p.rest_hour(0) }
    let chosen: Vec<(i32, i32)> = p.steps()[before..].iter().filter(|s| s.what == "package_chosen").map(|s| (s.a, s.b)).collect();
    let hers: Vec<i32> = chosen.iter().filter(|c| c.0 == potter).map(|c| c.1).collect();
    assert!(hers.len() == 4 && hers[0] == i32::from(w.plans[1]) && hers[2] == i32::from(w.plans[0]) && hers[1] == hers[3], "{hers:?}");
    assert!(chosen.iter().all(|c| c.0 == potter), "{chosen:?}");
    // Who wants to talk to the player does not pick that where the player is not: she would come through the whole town. She does when they meet.
    let mut w = world();
    let talks = w.g.s.define(2100, Kind::Package, w.g.s.packages.len());
    w.g.s.packages.push(Package { form: talks, kind: 15, hour: 255, ..Default::default() });
    let (first, count) = w.g.s.links([w.plans[0], talks, w.g.f(id::IDLE)]);
    let kind = w.g.f(id::POTTER_KIND);
    let her = w.g.s.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (her.first_package, her.packages) = (first, count as _);
    let mut p = Play::new(&w.g.s.bytes()).unwrap();
    p.enter(w.g.f(id::YARD));
    (p.look_every(1.0), p.set_global(hour, 20.0));
    let chosen = |p: &Play| p.steps().iter().filter(|s| s.what == "package_chosen" && s.a == potter).map(|s| s.b).collect::<Vec<_>>();
    for _ in 0..24 { p.rest_hour(0) }
    let [night, idle, talks] = [w.plans[0], w.g.f(id::IDLE), talks].map(i32::from);
    assert_eq!(chosen(&p), [night, idle]);
    p.enter(w.g.f(id::HALL));
    p.rest_hour(0);
    assert_eq!(chosen(&p), [night, idle, talks]);
    // Without a plan that has an hour she waits for the player to come, whatever the story has become meanwhile.
    let g = small();
    let (mut p, _) = begin(&g);
    p.enter(g.f(id::YARD));
    p.set_stage(g.f(id::QUEST), 30);
    let before = p.steps().len();
    for _ in 0..24 { p.rest_hour(0) }
    let begun = |p: &Play| p.steps()[before..].iter().filter(|s| s.what == "package_chosen").count();
    assert_eq!(begun(&p), 0);
    p.enter(g.f(id::HALL));
    p.rest_hour(0);
    assert_eq!(begun(&p), 1);
}

/// 28.4: a rest is no time of play. Scripts do not run, what is said goes on where it was, and their seconds count what was played alone.
#[test]
fn what_counts_play_stands_still() {
    let g = small();
    let [hour, days] = clock(&g);
    let [mut slept, mut awake] = [0, 1].map(|_| begin(&g).0);
    for _ in 0..30 { (slept.tick(FRAME), awake.tick(FRAME)); }
    let told = slept.steps().len();
    let played = |p: &Play| p.save()[8..12].to_vec(); // `State::clock`
    for _ in 0..24 { slept.rest_hour(1) }
    assert_eq!(played(&slept), played(&awake));
    assert!(slept.steps()[told..].iter().all(|s| s.what == "rest_hour"), "{:?}", &slept.steps()[told..]);
    // The same moment again but for the clock: from here on both games are one.
    for g in [hour, days] { slept.set_global(g, awake.global(g)) }
    for _ in 0..3000 { (slept.tick(FRAME), awake.tick(FRAME)); }
    let what = |p: &Play, from| p.steps()[from..].iter().map(|s| (s.what.clone(), s.a, s.b, s.c)).collect::<Vec<_>>();
    assert_eq!(what(&slept, told + 24), what(&awake, told));
    assert!(awake.steps().len() > told + 5);
}

/// 28.6: an hour of sleep heals all, the limbs too; waiting heals nothing, and the hard way nobody is healed by sleep. The dead stay dead.
#[test]
fn sleep_heals_and_waiting_does_not() {
    let g = small();
    let full = begin(&g).0.value(g.f(id::ME), HEALTH);
    for (sleeps, hard, heals) in [(1, 0, true), (0, 0, false), (1, 1, false), (0, 1, false)] {
        let (mut p, me) = begin(&g);
        p.call("SetHardcore", None, &[hard as f32], storycheck::For { me, other: 0, instance: NO_INSTANCE });
        p.hurt(me, 30.0, 0);
        for limb in 25..=31 { p.hurt_limb(me, limb, 40.0); }
        let limbs = |p: &Play| (25..=31).map(|v| p.value(me, v)).collect::<Vec<_>>();
        let hurt = limbs(&p);
        p.rest_hour(sleeps);
        assert_eq!(p.value(me, HEALTH), if heals { full } else { full - 30.0 });
        assert_eq!(limbs(&p) == hurt, !heals);
        if heals { assert!(limbs(&p).iter().all(|&l| l == 100.0), "{:?}", limbs(&p)) }
    }
    let (mut p, me) = begin(&g);
    p.kill(me, 0);
    p.rest_hour(1);
    assert!(p.value(me, HEALTH) <= 0.0 && p.flags(me) & 4 != 0);
}
