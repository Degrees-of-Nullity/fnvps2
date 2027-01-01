//! Sleeping and waiting on Kilnlight (docs/invariants.md, chapter 28): when it may be, and that nothing is left out or done twice by it.

use kilnlight::rats::more::BOMB;
use kilnlight::tale::{self, more};
use playcheck::playing::{errands, Files, Input, Playing, State, CIRCLE, CROSS, DOWN, LEFT, R1, RIGHT, SQUARE, TRIANGLE};
use playcheck::sever::{self, SEVER_CUT, SEVER_HEAD};
use story::small::{call, id, n};
use story::{Form, Kind, Package, Placed, NO_BODY, NO_INSTANCE};

const PICTURE: f32 = 1.0 / 29.97;
/// `Page::REST`, and the lines of a refusal (`Told`).
const REST: i32 = 20;
const NO_REST: i32 = 25;
const AIR: i32 = 26;
const FLIES: i32 = 27;
const ENEMY: i32 = 28;
const BED: i32 = 29;
const TRAVEL: u8 = 6;
const USE: u8 = 8;
const SLEEP: u8 = 4;

struct Set {
    files: Files,
    story: story::Story,
}
impl Set {
    fn new(change: impl FnOnce(&mut tale::Tale)) -> Set {
        let mut t = tale::make();
        change(&mut t);
        let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
        let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
        Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
    }
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// The player has woken up at the wheel.
    fn game(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &[], None);
        idle(&mut p, 4.0);
        assert_eq!((p.state().page, p.rest().refused[0]), (0, 0));
        p
    }
}
fn placed(s: &mut story::Story, form: Form) -> &mut Placed {
    let i = usize::from(s.forms[usize::from(form)].index);
    &mut s.placed[i]
}
/// The stool of the second wheel is a bed, and this one's.
fn bed(t: &mut tale::Tale, owner: Form) {
    let stool = t.story.known_form(more::STOOL).unwrap();
    let p = placed(&mut t.story, stool);
    (p.count, p.key) = (2, owner);
}
/// Somebody has these plans and no others: the hour from which, for how many, what and where.
fn plans(t: &mut tale::Tale, kind: u32, all: &[(u8, u8, u8, Form)]) {
    let s = &mut t.story;
    let forms: Vec<Form> = all.iter().enumerate().map(|(i, &(hour, hours, what, at))| {
        let form = s.define(0x7200 + i as u32, Kind::Package, s.packages.len());
        s.packages.push(Package { form, kind: what, at, hour, hours, ..Default::default() });
        form
    }).collect();
    let (first, count) = s.links(forms.iter().copied());
    let kind = s.known_form(kind).unwrap();
    let person = s.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (person.first_package, person.packages) = (first, count as _);
}
fn point(t: &mut tale::Tale, id: u32, at: [f32; 3]) -> Form {
    let s = &mut t.story;
    let place = s.known_form(id::HALL).unwrap();
    let form = s.define(id, Kind::Placed, s.placed.len());
    s.placed.push(Placed { form, place, kind: 2, count: 1, at, model: NO_BODY, instance: NO_INSTANCE, ..Default::default() });
    form
}

fn idle(p: &mut Playing, seconds: f32) -> State {
    for _ in 0..(seconds / PICTURE).ceil() as usize { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.state()
}
fn press(p: &mut Playing, button: u16) -> State {
    p.step(Some(&Input { held: button, pressed: button, ..Default::default() }), PICTURE).unwrap();
    p.step(Some(&Input::default()), PICTURE).unwrap()
}
/// The page is there and hears.
fn opens(p: &mut Playing) {
    assert_eq!(press(p, DOWN).page, REST, "refused: {}", p.note_told());
    idle(p, 0.5);
}
/// So many hours go by, to their end.
fn waits(p: &mut Playing, hours: i32) {
    opens(p);
    while p.rest().asked < hours { press(p, if hours - p.rest().asked >= 6 { R1 } else { RIGHT }); }
    assert_eq!(p.rest().asked, hours);
    press(p, CROSS);
    goes(p);
}
fn goes(p: &mut Playing) {
    for _ in 0..30 * 14 {
        if p.step(Some(&Input::default()), PICTURE).unwrap().page != REST { return }
    }
    panic!("it does not end: {:?}", p.rest());
}
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// The hours since then, below a day.
fn since(p: &Playing, before: playcheck::playing::Rest) -> f32 {
    let r = p.rest();
    (r.hour - before.hour).rem_euclid(24.0)
}

/// 10.47: whom a script has sent does not walk on for hours of rest: they are there, and done with it.
#[test]
fn an_hour_brings_whom_a_script_has_sent() {
    const THERE: [f32; 3] = [-300.0, 200.0, 0.0];
    let mut goes = 0;
    let set = Set::new(|t| {
        let at = point(t, 0x7300, THERE);
        goes = t.story.define(0x7301, Kind::Package, t.story.packages.len());
        t.story.packages.push(Package { form: goes, kind: 6, at, hour: 255, ..Default::default() });
    });
    let mut p = set.game();
    let potter = set.f(id::POTTER);
    p.order(potter, goes);
    let far = |p: &Playing| apart(p.walker(potter).unwrap().0, THERE);
    assert!(far(&p) > 150.0, "{}: the test sees too little", far(&p));
    opens(&mut p);
    press(&mut p, CROSS);
    while p.rest().left > 0 && p.state().page == REST { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    assert!(far(&p) < 30.0, "{} away after an hour", far(&p));
    assert_eq!(p.person_probe(potter).unwrap().1[4], i32::from(goes));
}

/// 28.5, the page: from 1 to 24 hours, one for each half second, and CIRCLE ends it with those that have gone by.
#[test]
fn the_page_of_the_hours() {
    let set = Set::new(|_| ());
    let mut p = set.game();
    opens(&mut p);
    assert_eq!((p.rest().asked, p.rest().sleeps), (1, 0));
    press(&mut p, LEFT);
    assert_eq!(p.rest().asked, 1);
    for _ in 0..5 { press(&mut p, R1); }
    assert_eq!(p.rest().asked, 24);
    let before = p.rest();
    press(&mut p, CROSS);
    let mut pictures = 0;
    while p.rest().left > 21 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        pictures += 1;
    }
    assert!((40..=50).contains(&pictures), "three hours in {pictures} pictures");
    assert_eq!(press(&mut p, CIRCLE).page, 0);
    assert!((since(&p, before) - 3.0).abs() < 0.01, "{before:?} {:?}", p.rest());
    let at = p.rest();
    idle(&mut p, 2.0);
    assert!(since(&p, at) < 0.1, "and no more hours come: {:?}", p.rest());
    waits(&mut p, 24);
    assert!((p.rest().days - at.days - 1.0).abs() < 0.01, "a whole day: {at:?} {:?}", p.rest());
}

/// 28.5: each of these says why, and nothing goes by; when it is over, it may be.
#[test]
fn where_there_is_no_rest() {
    let set = Set::new(|_| ());
    let refused = |p: &mut Playing, why: i32| {
        let before = p.rest();
        assert_eq!(before.refused[0], why);
        assert_eq!(press(p, DOWN).page, 0);
        assert_eq!(p.note_told(), why);
        assert!(since(p, before) < 0.01);
    };
    let mut p = set.game();
    for held in [1, 2] {
        p.controls(held);
        refused(&mut p, NO_REST);
        p.controls(0);
    }
    press(&mut p, TRIANGLE);
    refused(&mut p, AIR);
    idle(&mut p, 2.0);
    assert!(p.throw(set.f(BOMB), set.f(id::ME), [200.0, 200.0, 60.0], [0.0, 0.0, -1.0], 100.0));
    refused(&mut p, FLIES);
    idle(&mut p, 15.0);
    assert!(p.flying().is_empty());
    let her = set.f(id::POTTER);
    p.enemies(her);
    refused(&mut p, ENEMY);
    p.peace(her);
    idle(&mut p, 1.0);
    waits(&mut p, 1);
}

/// 28.5: asked before every hour, not only before the first.
#[test]
fn an_enemy_ends_a_rest() {
    let set = Set::new(|_| ());
    let mut p = set.game();
    opens(&mut p);
    press(&mut p, R1);
    let before = p.rest();
    press(&mut p, CROSS);
    while p.rest().left > 5 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.enemies(set.f(id::POTTER));
    goes(&mut p);
    println!("{} notes, {:?} {:?}", p.notes(), p.rest(), p.state());
    assert_eq!(p.note_told(), ENEMY);
    assert!((since(&p, before) - 2.0).abs() < 0.01, "two hours have gone by: {:?}", p.rest());
}

/// 28.5: whose bed. A person's, a faction's; one's own, of one's own faction, and nobody's.
#[test]
fn nobody_sleeps_in_the_bed_of_others() {
    let owners: [(&str, bool, fn(&mut tale::Tale) -> Form); 5] = [
        ("nobody", true, |_| 0),
        ("the potter", false, |t| t.story.known_form(id::POTTER_KIND).unwrap()),
        ("the player", true, |t| { let me = t.story.known_form(id::ME).unwrap(); placed(&mut t.story, me).base }),
        ("a faction", false, |t| faction(t, false)),
        ("the player's faction", true, |t| faction(t, true)),
    ];
    for (whose, may, owner) in owners {
        let set = Set::new(|t| { let owner = owner(t); bed(t, owner) });
        let mut p = set.game();
        let stool = set.f(more::STOOL);
        p.use_thing(stool);
        let s = idle(&mut p, 0.5);
        assert_eq!(s.seat, i32::from(stool), "{whose}");
        assert_eq!(s.page == REST, may, "{whose}");
        if may {
            assert_eq!((p.rest().sleeps, p.rest().asked), (1, 8));
            press(&mut p, CROSS);
            goes(&mut p);
            assert_eq!(p.state().seat, i32::from(stool), "still lies there");
        } else {
            assert_eq!(p.note_told(), BED);
        }
    }
}
/// 28.5: who sleeps is put elsewhere by a script that an hour begins: out of the bed the sleep is over, here as behind a door.
#[test]
fn who_is_taken_out_of_bed_sleeps_no_more() {
    for to in [id::STEP, more::DOOR_BACK] {
        let set = Set::new(|t| {
            bed(t, 0);
            let at = point(t, 0x7011, [60.0, -60.0, 0.0]);
            plans(t, id::POTTER_KIND, &[(6, 12, TRAVEL, at), (18, 12, TRAVEL, at)]);
            let s = &mut t.story;
            let [me, to] = [id::ME, to].map(|i| s.known_form(i).unwrap());
            let code = s.place(&call(n(), Some(me), "MoveTo", &[i32::from(to)]));
            s.packages.last_mut().unwrap().begin = code;
        });
        let mut p = set.game();
        p.set_clock(15.5, 3.0 + 15.5 / 24.0);
        p.use_thing(set.f(more::STOOL));
        idle(&mut p, 0.5);
        press(&mut p, CROSS);
        let before = p.rest();
        for _ in 0..200 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let s = p.state();
        assert_eq!((s.seat, s.page), (0, 0), "{to:#x}: {s:?}");
        assert!((since(&p, before) - 3.0).abs() < 0.1, "{to:#x}: {}", since(&p, before));
    }
}
/// 28.5: DOWN in the very picture in which the story asks something: there is no rest, and the page of the hours does not wait behind the question.
#[test]
fn a_question_in_the_same_picture_goes_first() {
    let set = Set::new(|t| {
        let at = point(t, 0x7011, [60.0, -60.0, 0.0]);
        plans(t, id::POTTER_KIND, &[(6, 12, TRAVEL, at), (18, 12, TRAVEL, at)]);
        let s = &mut t.story;
        let ask = s.known_form(id::ASK).unwrap();
        let code = s.place(&call(n(), None, "ShowMessage", &[i32::from(ask)]));
        s.packages.last_mut().unwrap().begin = code;
    });
    let from = || {
        let mut p = set.game();
        p.set_clock(17.99, 3.0 + 17.99 / 24.0);
        p
    };
    let mut p = from();
    let at = (0..600).find(|_| p.step(Some(&Input::default()), PICTURE).unwrap().page != 0).expect("a question");
    // The page shows it a picture after the story has asked.
    for at in at - 2..=at {
        let mut p = from();
        for _ in 0..at { p.step(Some(&Input::default()), PICTURE).unwrap(); }
        press(&mut p, DOWN);
        if idle(&mut p, 0.5).page == REST { // before the question: it comes when the page has gone
            press(&mut p, CIRCLE);
            idle(&mut p, 0.5);
        }
        let asked = p.state().page;
        assert!(asked != 0 && asked != REST, "{at}: {asked}");
        press(&mut p, CROSS);
        assert_eq!(idle(&mut p, 0.5).page, 0, "{at}");
    }
}
/// 24.9 (#247.2): outside a fight, the key to wait is told only after standing still (neither walking
/// nor looking about) for 20 s on end, once after each start or loading; in a bed the one for sleeping
/// comes after a second as before; whoever has used either is not told again.
#[test]
fn the_key_to_wait_is_told() {
    let set = Set::new(|t| bed(t, 0));
    let mut p = set.game();
    let told = |p: &mut Playing, seconds: f32, inp: Input| (0..(seconds / PICTURE) as usize).find(|_| p.step(Some(&inp), PICTURE).is_ok() && p.hints_state().1 != 0).map(|k| (p.hints_state().1, (k as f32 + 1.0) * PICTURE));
    // Walking or looking about must never show "Down: wait some hours".
    assert_eq!(told(&mut p, 25.0, Input { walk: [0.0, 0.5], ..Default::default() }), None, "walking suppresses wait hint");
    assert_eq!(told(&mut p, 25.0, Input { look: [0.3, 0.0], ..Default::default() }), None, "looking suppresses wait hint");
    // Standing still for 10 s then looking resets the 20 s timer.
    assert_eq!(told(&mut p, 10.0, Input::default()), None);
    p.step(Some(&Input { look: [0.2, 0.0], ..Default::default() }), PICTURE).unwrap();
    assert_eq!(told(&mut p, 15.0, Input::default()), None, "timer must reset after looking");
    // Standing still continuously triggers row 5 after ~5 s more (20 s total on end).
    let (row, when) = told(&mut p, 10.0, Input::default()).expect("wait hint after 20 s still");
    assert_eq!(row, 5);
    assert!(when >= 4.5, "wait hint came too soon after reset: {when}");
    // Wait until it fades, then verify it shows ONLY ONCE per start (not 3 times).
    let _ = idle(&mut p, 10.0);
    assert_eq!(told(&mut p, 40.0, Input::default()), None, "wait hint shows once per start");
    // Loading a save without having pressed Down allows it ONCE again after load.
    let save = (0..100).find_map(|_| { idle(&mut p, 0.1); p.save(0x1234_5678) }).expect("a save");
    let mut loaded = Playing::new(&set.files, &[], None);
    loaded.take(&save, 0x1234_5678);
    assert_eq!(told(&mut loaded, 25.0, Input::default()).map(|x| x.0), Some(5), "wait hint shows once again after load");
    // Once pressed, it is never shown again (persists in save).
    let mut p = loaded;
    opens(&mut p);
    press(&mut p, CIRCLE);
    assert_eq!((p.hints_state().0 & 48, told(&mut p, 40.0, Input::default())), (16, None));
    p.use_thing(set.f(more::STOOL));
    assert_eq!(idle(&mut p, 0.5).page, REST);
    press(&mut p, CIRCLE);
    assert_eq!(told(&mut p, 5.0, Input::default()).map(|x| x.0), Some(6));
    assert_eq!(press(&mut p, DOWN).page, REST);
    press(&mut p, CIRCLE);
    assert_eq!((p.hints_state().0 & 48, told(&mut p, 5.0, Input::default())), (48, None));
    p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), PICTURE).unwrap();
    let save = (0..100).find_map(|_| { idle(&mut p, 0.1); p.save(0x1234_5678) });
    let mut later = Playing::new(&set.files, &[], None);
    later.take(&save.expect("a save"), 0x1234_5678);
    assert_eq!(later.hints_state().0 & 48, 48, "in the save");
}
/// 28.7: whom a script lays down, and holds there, has not asked for anything.
#[test]
fn a_script_may_lay_the_player_down() {
    let set = Set::new(|t| bed(t, 0));
    let mut p = set.game();
    p.controls(1);
    p.use_thing(set.f(more::STOOL));
    let s = idle(&mut p, 1.0);
    assert_eq!((s.seat, s.page, p.note_told()), (i32::from(set.f(more::STOOL)), 0, -1));
}
fn faction(t: &mut tale::Tale, member: bool) -> Form {
    let s = &mut t.story;
    let form = s.define(0x7300, Kind::Faction, 0);
    if member {
        let (first, _) = s.links([form]);
        let me = s.known_form(id::ME).unwrap();
        let base = placed(s, me).base;
        let i = usize::from(s.forms[usize::from(base)].index);
        (s.persons[i].first_faction, s.persons[i].factions) = (first, 1);
    }
    form
}

/// 28.5, 28.6: sleeping heals, waiting does not; and who dies soon after comes back to the hour they woke in.
#[test]
fn the_hours_are_not_lost_with_a_life() {
    let set = Set::new(|t| bed(t, 0));
    let mut p = set.game();
    let me = set.f(id::ME);
    p.hurt(30.0);
    let health = |p: &Playing| playcheck::wild::person(p, me).health;
    let hurt = health(&p);
    waits(&mut p, 2);
    assert!(health(&p) <= hurt + 1.0, "waiting: {hurt} {}", health(&p));
    p.use_thing(set.f(more::STOOL));
    idle(&mut p, 0.5);
    press(&mut p, CROSS);
    goes(&mut p);
    assert!(health(&p) > hurt + 25.0, "sleeping: {hurt} {}", health(&p));
    p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), PICTURE).unwrap(); // up, or it is no moment to come back to
    idle(&mut p, 3.0);
    assert_eq!(p.state().seat, 0);
    let woke = p.rest();
    p.hurt(10_000.0);
    for _ in 0..30 * 20 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    assert_eq!(p.deaths(), 1);
    assert!((p.rest().hour - woke.hour).abs() < 0.3 && p.rest().days >= woke.days - 0.01, "{woke:?} {:?}", p.rest());
}

/// 28.7 for what play itself counts: action points come back.
#[test]
fn action_points_come_back() {
    const POINTS: i32 = 12; // story::ACTION_POINTS
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let set = Set { files: Files::new(&kilnlight::aim::table().behind(t.story.bytes()), &rooms, &casts, &t.looks).unwrap(), story: t.story };
    let mut p = set.game();
    let all = p.value(POINTS);
    p.spend(60.0);
    let used = p.value(POINTS);
    assert!(used < all - 59.0, "{used} of {all}");
    waits(&mut p, 1);
    assert!((p.value(POINTS) - all).abs() < 0.01, "{} of {all}", p.value(POINTS));
}

/// 28.7: who has lost sight of the player and is far away does not look for them for a whole night.
#[test]
fn who_searches_gives_up() {
    let set = Set::new(|_| ());
    let her = set.f(id::POTTER);
    let gone = |rests: bool| {
        let mut p = set.game();
        p.enemies(her);
        let far = |p: &mut Playing, button: u16| {
            p.hold(her, [2600.0, 0.0, 0.0]);
            p.step(Some(&Input { held: button, pressed: button, ..Default::default() }), PICTURE).unwrap()
        };
        far(&mut p, 0);
        assert_eq!(p.enemy(her).0, i32::from(set.f(id::ME)));
        for i in 0..75 {
            let s = far(&mut p, if !rests { 0 } else if i == 3 { DOWN } else if i == 23 { CROSS } else { 0 });
            assert!(!rests || i != 23 || s.page == REST, "{} {:?}", p.note_told(), p.rest());
        }
        p.enemy(her).0 == 0
    };
    assert!(!gone(false) && gone(true));
}

/// 28.7: others who fight each other when the rest begins do so when it is over: it is counted in seconds of play.
#[test]
fn a_fight_of_others_goes_on() {
    use kilnlight::rats::more::RATS;
    let set = Set::new(|t| {
        let at = point(t, 0x7011, [60.0, -60.0, 0.0]);
        plans(t, id::POTTER_KIND, &[(6, 12, TRAVEL, at), (18, 12, TRAVEL, at)]);
        for rat in RATS { // there from the beginning, and nothing to the player
            let rat = t.story.known_form(rat).unwrap();
            placed(&mut t.story, rat).flags = 0;
            let kind = placed(&mut t.story, rat).base;
            t.story.persons.iter_mut().find(|p| p.form == kind).unwrap().aggression = 0;
        }
        let s = &mut t.story;
        let [one, other] = [RATS[0], RATS[1]].map(|i| s.known_form(i).unwrap());
        let code = s.place(&call(n(), Some(one), "StartCombat", &[i32::from(other)]));
        s.packages.last_mut().unwrap().begin = code;
    });
    let (one, other) = (set.f(RATS[0]), i32::from(set.f(RATS[1])));
    let mut p = set.game();
    assert!(p.arrive(set.f(id::YARD), [-100.0, -100.0, 0.0]));
    idle(&mut p, 1.0);
    p.set_clock(17.5, 3.0 + 17.5 / 24.0);
    waits(&mut p, 1); // the potter, in the hall, sets them on each other
    idle(&mut p, 1.0);
    assert_eq!(p.enemy(one).0, other);
    waits(&mut p, 2);
    idle(&mut p, 1.0);
    assert_eq!(p.enemy(one).0, other, "and goes on");
}

/// 28.7: people are where the plan of the hour leads them, and each arrival is told once.
#[test]
fn people_are_where_their_hour_leads() {
    let (a, b) = ([60.0, -60.0, 0.0], [-120.0, 120.0, 0.0]);
    let set = Set::new(|t| {
        let points = [point(t, 0x7011, a), point(t, 0x7012, b)];
        plans(t, id::POTTER_KIND, &[(6, 12, TRAVEL, points[0]), (18, 12, TRAVEL, points[1])]);
    });
    let mut p = set.game();
    let potter = set.f(id::POTTER);
    for (hour, hours, there) in [(7.0, 1, a), (17.2, 1, b), (19.0, 11, a), (7.0, 24, a), (7.0, 12, b)] {
        p.set_clock(hour, 3.0 + hour / 24.0);
        waits(&mut p, hours);
        let (feet, _, _) = p.walker(potter).unwrap();
        assert!(apart(feet, there) < 60.0, "{hours} from {hour}: at {feet:?}, not {there:?}");
        // And there they stay.
        idle(&mut p, 3.0);
        assert!(apart(p.walker(potter).unwrap().0, there) < 60.0);
    }
}

/// 28.7: a plan that leads elsewhere takes them through the door, and one that leads back brings them.
#[test]
fn the_hour_leads_through_a_door() {
    let set = Set::new(|t| {
        let here = point(t, 0x7011, [60.0, -60.0, 0.0]);
        let there = point(t, 0x7012, [-100.0, -100.0, 0.0]);
        placed(&mut t.story, there).place = t.story.known_form(id::YARD).unwrap();
        plans(t, id::POTTER_KIND, &[(6, 12, TRAVEL, here), (18, 12, TRAVEL, there)]);
    });
    let mut p = set.game();
    let (potter, hall, yard) = (set.f(id::POTTER), set.f(id::HALL), set.f(id::YARD));
    p.set_clock(12.0, 3.5);
    waits(&mut p, 1);
    assert!(apart(p.walker(potter).unwrap().0, [60.0, -60.0, 0.0]) < 60.0);
    p.set_clock(17.5, 3.0 + 17.5 / 24.0);
    waits(&mut p, 1);
    assert_eq!((p.square(potter), p.walker(potter).is_none()), (yard, true));
    waits(&mut p, 12);
    assert_eq!(p.square(potter), hall);
    idle(&mut p, 10.0); // from the door on foot
    assert!(apart(p.walker(potter).unwrap().0, [60.0, -60.0, 0.0]) < 60.0);
}

/// 28.7: a plan that names a place and no spot in it: who goes there unseen stands where its door leads, not at the numbers of where they were.
#[test]
fn who_goes_somewhere_unseen_is_at_its_door() {
    let set = Set::new(|t| {
        let s = &mut t.story;
        let hall = s.known_form(id::HALL).unwrap();
        let shed = s.define(0x7300, Kind::Place, s.places.len());
        s.places.push(story::Place { form: shed, room: 2, ..Default::default() });
        let door = s.define(0x7301, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form: door, place: hall, other: shed, kind: 4, at: [350.0, -250.0, 0.0], half: [1000.0, 2000.0, 500.0], model: NO_BODY, instance: NO_INSTANCE, ..Default::default() });
        plans(t, id::POTTER_KIND, &[(18, 12, SLEEP, shed), (6, 12, SLEEP, hall)]);
        t.story.packages.iter_mut().rev().take(2).for_each(|p| p.r#where = 1);
    });
    let mut p = set.game();
    let potter = set.f(id::POTTER);
    assert!(p.arrive(set.f(id::YARD), [-100.0, -100.0, 0.0]));
    idle(&mut p, 1.0);
    p.set_clock(17.0, 3.0 + 17.0 / 24.0);
    waits(&mut p, 8);
    assert_eq!((p.square(potter), p.place(potter)), (set.f(0x7300), [1000.0, 2000.0, 500.0]));
    waits(&mut p, 8);
    let back = p.place(potter);
    assert!(p.square(potter) == set.f(id::HALL) && back[2] == 0.0 && back[0].abs() < 420.0, "{back:?}");
}

/// 28.7: who went to bed out of sight gets up beside it, not in the wood of it.
#[test]
fn who_lay_down_out_of_sight_gets_up_beside_the_bed() {
    let at = [-186.0, 60.0, 0.0];
    let set = Set::new(|t| {
        // The potter's stool is a bed, as solid as those of the game.
        let hers = t.story.known_form(more::HER_STOOL).unwrap();
        placed(&mut t.story, hers).count = 2;
        let (low, high) = ([at[0] - 60.0, at[1] - 30.0, 0.0], [at[0] + 60.0, at[1] + 30.0, 45.0]);
        let c = |i: usize| -> [f32; 3] { std::array::from_fn(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }) };
        let block = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].into_iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]);
        let all: Vec<_> = t.rooms[0].collision.triangles.iter().copied().chain(block).collect();
        t.rooms[0].collision = room::Collision::build(&all).unwrap();
        let ways = playcheck::squares(&playcheck::Aligned::new(&t.rooms[0].write())).map().bytes().unwrap();
        t.casts[0] = story::with_ways(std::mem::take(&mut t.casts[0]), &ways);
        let there = point(t, 0x7012, [60.0, -60.0, 0.0]);
        plans(t, id::POTTER_KIND, &[(22, 8, USE, hers), (6, 16, TRAVEL, there)]);
    });
    let mut p = set.game();
    let potter = set.f(id::POTTER);
    p.set_clock(20.0, 3.0 + 20.0 / 24.0);
    assert!(p.arrive(set.f(id::YARD), [-100.0, -100.0, 0.0]));
    idle(&mut p, 1.0);
    waits(&mut p, 4);
    assert!(p.arrive(set.f(id::HALL), [-350.0, -200.0, 0.0]));
    idle(&mut p, 1.0);
    assert_eq!(p.walker(potter).unwrap().2, 2, "she sleeps");
    p.set_clock(6.0, 4.25);
    for i in 0..30 * 20 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let (feet, _, sits) = p.walker(potter).unwrap();
        assert!(sits != 0 || feet[2] < 20.0, "picture {i}: on top of it at {feet:?}");
        if sits == 0 && apart(feet, [60.0, -60.0, 0.0]) < 60.0 { return }
    }
    panic!("she did not get there: {:?}", p.walker(potter));
}

/// 28.7: whoever is on the way arrives once, whether the hour comes before, in the middle or after.
#[test]
fn a_way_half_gone_is_not_begun_anew() {
    let gift = |t: &tale::Tale| t.story.known_form(id::SAND).unwrap();
    let set = Set::new(|t| {
        let to = point(t, 0x7011, [150.0, 150.0, 0.0]);
        let gift = gift(t);
        plans(t, id::POTTER_KIND, &[(255, 0, TRAVEL, to)]);
        let end = t.story.place(&call(n(), None, "AddItem", &[i32::from(gift), 1]));
        t.story.packages.last_mut().unwrap().end = end;
    });
    let potter = set.f(id::POTTER);
    let sand = set.f(id::SAND);
    let all: Vec<i32> = (0..12).map(|i| {
        let mut p = Playing::new(&set.files, &[], None);
        for _ in 0..80 + 12 * i { p.step(Some(&Input::default()), PICTURE).unwrap(); }
        waits(&mut p, 1);
        waits(&mut p, 2);
        idle(&mut p, 8.0);
        assert!(apart(p.walker(potter).unwrap().0, [150.0, 150.0, 0.0]) < 60.0);
        p.count(potter, sand)
    }).collect();
    let mut p = Playing::new(&set.files, &[], None);
    idle(&mut p, 40.0);
    let alone = p.count(potter, sand);
    println!("{all:?}, without a rest {alone}");
    assert!(alone > 0 && all.iter().all(|&n| n == alone), "{all:?}, without a rest {alone}");
}

/// 28.7: a round from point to point goes on where it was: no point twice, none left out.
#[test]
fn a_round_goes_on_where_it_was() {
    let set = Set::new(|t| {
        let points = [point(t, 0x7011, [60.0, -60.0, 0.0]), point(t, 0x7012, [-120.0, 120.0, 0.0])];
        let gifts = [id::SAND, id::REED].map(|i| t.story.known_form(i).unwrap());
        for i in 0..2 {
            let code = t.story.place(&call(n(), None, "AddItem", &[i32::from(gifts[i]), 1]));
            let script = story::small::script(&mut t.story, 0, 0, &[(story::Event::OnPackageDone, 0, code)]);
            let instance = t.story.instance(script, points[i]);
            let p = placed(&mut t.story, points[i]);
            (p.instance, p.link) = (instance, points[1 - i]);
        }
        plans(t, id::POTTER_KIND, &[(255, 0, 13, points[0])]);
    });
    let mut p = set.game();
    let (potter, gifts) = (set.f(id::POTTER), [id::SAND, id::REED].map(|i| set.f(i)));
    let (mut last, mut came) = (gifts.map(|g| p.count(potter, g)), vec![]);
    let (mut stood, mut stops) = (None, 0);
    for i in 0..30 * 60 {
        p.step(Some(&if i % 97 == 0 { Input { held: DOWN, pressed: DOWN, ..Default::default() } } else if i % 97 == 20 { Input { held: CROSS, pressed: CROSS, ..Default::default() } } else { Input::default() }), PICTURE).unwrap();
        // While the hours go by nobody on a round takes a step.
        let at = Some(p.walker(potter).unwrap().0).filter(|_| p.state().page == REST);
        if let (Some(a), Some(b)) = (stood, at) { assert!(apart(a, b) < 0.01, "picture {i}: from {a:?} to {b:?}"); stops += 1; }
        stood = at;
        let now = gifts.map(|g| p.count(potter, g));
        for k in 0..2 {
            assert!(now[k] <= last[k] + 1);
            if now[k] != last[k] { came.push(k) }
        }
        last = now;
    }
    let hours = p.rest().hour;
    println!("{came:?}, {hours}");
    assert!(stops > 300 && came.len() >= 6 && came.windows(2).all(|w| w[0] != w[1]), "{came:?}");
}

/// 28.7: who fell lies where they fell.
#[test]
fn a_body_stays_where_it_fell() {
    let set = Set::new(|_| ());
    let mut p = set.game();
    let her = set.f(id::POTTER);
    p.kill(her);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.rest().refused[0], FLIES, "while it falls: {:?}", p.walkers());
    idle(&mut p, 12.0);
    let (at, how) = (p.walker(her).map(|w| w.0), p.shown(her));
    waits(&mut p, 24);
    assert_eq!((p.walker(her).map(|w| w.0), p.dead()), (at, 1));
    for (a, b) in how.iter().flatten().zip(p.shown(her).iter().flatten()) { assert!((a - b).abs() < 0.5, "{a} {b}"); }
}

/// 28.7: a seat has room for one. Whoever wants the player's stands beside it until it is free.
#[test]
fn nobody_sits_down_on_the_player() {
    let set = Set::new(|t| {
        bed(t, 0);
        let stool = t.story.known_form(more::STOOL).unwrap();
        plans(t, id::POTTER_KIND, &[(12, 6, USE, stool)]);
    });
    let mut p = set.game();
    let potter = set.f(id::POTTER);
    p.set_clock(11.0, 3.4);
    p.use_thing(set.f(more::STOOL));
    idle(&mut p, 0.5);
    press(&mut p, CROSS); // eight hours would bring the hour of her plan and its end: stopped at 14
    while p.rest().left > 5 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    press(&mut p, CIRCLE);
    let sits = |p: &Playing| p.walker(potter).unwrap().2 != 0;
    assert!(!sits(&p));
    for _ in 0..30 * 10 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        assert!(!sits(&p) && p.state().seat != 0);
    }
    for b in [CIRCLE, CROSS, SQUARE] { if p.state().seat != 0 { press(&mut p, b); } }
    p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.state().seat, 0);
    for _ in 0..30 * 20 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if sits(&p) { return }
    }
    panic!("it is free now, and the potter stands at {:?}", p.walker(potter));
}

/// 28.7: whole games with rests by chance, wherever they may be. Each comes to its end, with the same things in its hands as without.
#[test]
fn whole_games_with_rests_come_to_their_end() {
    let set = Set::new(|_| ());
    let list = errands(tale::ERRANDS);
    let ends = |seed: u32| -> (Vec<i32>, i32, f32) {
        let mut p = Playing::new(&set.files, &list, None);
        let (mut r, mut rests, mut days) = (seed.wrapping_mul(2_654_435_761) | 1, 0, 0.0);
        for i in 0..30 * 500 {
            r ^= r << 13; r ^= r >> 17; r ^= r << 5;
            let s = p.step(None, PICTURE).unwrap();
            assert_eq!((s.lost, s.faults, s.missing, s.failed), (0, 0, 0, 0), "seed {seed}, picture {i}: {s:?}");
            if s.errand as usize == tale::ERRANDS.len() {
                let things = [id::GLAZE, id::REED, id::SLIP, id::SAND, id::COAL, id::TILE].iter().map(|&x| p.count(set.f(id::ME), set.f(x)));
                let mut all: Vec<i32> = things.collect();
                all.extend([p.stage(set.f(id::QUEST)), p.dead()]);
                return (all, rests, days);
            }
            if seed > 0 && r % 40 == 0 && s.page == 0 && p.rest().refused[0] == 0 && p.talker() == 0 {
                let before = p.rest().days;
                if press(&mut p, DOWN).page != REST { continue } // a talk or a line of the story came first
                idle(&mut p, 0.4);
                for _ in 0..r >> 8 & 3 { press(&mut p, R1); }
                press(&mut p, CROSS);
                goes(&mut p);
                rests += 1;
                days += p.rest().days - before;
            }
        }
        panic!("seed {seed}: stuck at errand {} after {rests} rests: {:?}", p.state().errand, p.state());
    };
    let plain = ends(0).0;
    let all: Vec<_> = std::thread::scope(|s| {
        let two: Vec<_> = (0..2).map(|k| s.spawn(move || (1..=16).filter(|i| i % 2 == k).map(|i| ends(i)).collect::<Vec<_>>())).collect();
        two.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    println!("{plain:?}; {:?}", all.iter().map(|a| (a.1, a.2)).collect::<Vec<_>>());
    for (i, (end, rests, _)) in all.iter().enumerate() {
        assert_eq!(end, &plain, "game {i} with {rests} rests");
        assert!(*rests > 3, "{rests}");
    }
}

/// 28.8: a game that is saved after a rest goes on as the one that was not.
#[test]
fn a_rest_is_saved_whole() {
    let set = Set::new(|_| ());
    let mut p = set.game();
    waits(&mut p, 7);
    let mark = 77;
    let save = p.save(mark).expect("a calm moment");
    let mut q = Playing::new(&set.files, &[], None);
    q.take(&save, mark);
    idle(&mut p, 1.0);
    idle(&mut q, 1.0);
    let (a, b) = (p.rest(), q.rest());
    assert!((a.hour - b.hour).abs() < 0.02 && (a.days - b.days).abs() < 0.001, "{a:?} {b:?}");
}

/// 28.5: a severed part that is still flying is something that flies, so no rest may begin.
#[test]
fn a_flying_severed_part_keeps_one_from_resting() {
    let set = Set::new(|_| ());
    let mut p = set.game();
    let her = set.f(id::POTTER);
    p.kill(her);
    idle(&mut p, 12.0);
    assert_eq!(p.rest().refused[0], 0, "the body has settled");
    assert!(sever::hit(&mut p, her, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.4], false), "the head comes off");
    let before = p.rest();
    assert_eq!(before.refused[0], FLIES, "a flying part is something that flies");
    assert_eq!(press(&mut p, DOWN).page, 0);
    assert_eq!(p.note_told(), FLIES);
    assert!(since(&p, before) < 0.01, "no time goes by");
}
