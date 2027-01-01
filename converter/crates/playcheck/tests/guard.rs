//! What must hold when somebody blocks a blow (docs/invariants.md, 11.21 to 11.25), in the yard of Kilnlight. The sum itself is held against
//! NVForever's in `gamedata/src/story/arms.rs`.

use kilnlight::rats::more::{HANDS, PEG_GUN, OLD, POKER, QUIET, RATS};
use kilnlight::tale;
use playcheck::playing::{errands, Files, Input, Playing, State, L1, R1, RIGHT, SQUARE};
use story::small::id;
use story::{Manner, Story};

const PICTURE: f32 = 1.0 / 29.97;

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}

struct Set {
    files: Files,
    story: Story,
}
fn set(change: impl Fn(&mut Story)) -> Set {
    let mut t = tale::make();
    change(&mut t.story);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
/// The first rat is somebody with hands, a poker and this manner; the others stay away.
fn with_a_person(m: Manner) -> Set {
    set(|s| {
        let rat = s.known_form(RATS[0]).unwrap();
        let (poker, i) = (s.form(POKER), s.forms[rat as usize].index as usize);
        let kind = s.forms[s.placed[i].base as usize].index as usize;
        let form = s.define(900, story::Kind::Person, s.persons.len());
        let (first_item, _) = s.links([poker, 1]);
        s.manners.resize(s.persons.len(), Manner::default());
        s.manners.push(m);
        s.persons.push(story::Person { form, flags: 0, body: 1, damage: 0, health: 2000, first_item, items: 1, pause: 0, strikes: 0, ..s.persons[kind] });
        s.placed[i].base = form;
        for r in &RATS[1..] {
            let i = s.forms[s.known_form(*r).unwrap() as usize].index as usize;
            s.placed[i].at = [5000.0, 5000.0, 0.0];
        }
    })
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
    fn yard(&self, list: &[u8]) -> Playing<'_> {
        let mut p = Playing::new(&self.files, list, None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p
    }
}
/// Changes weapons until this one is in the hand.
fn take(p: &mut Playing, weapon: story::Form) {
    p.choose(weapon);
    for _ in 0..8 {
        if p.fight().weapon == i32::from(weapon) {
            // SQUARE for half a second draws it.
            for _ in 0..40 {
                let held = if p.fight().out == 0 { SQUARE } else { 0 };
                p.step(Some(&Input { held, ..Default::default() }), PICTURE).unwrap();
            }
            return;
        }
        for i in 0..40 {
            let pressed = if i == 0 { RIGHT } else { 0 };
            p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
        }
    }
    panic!("the weapon is not there");
}
/// The sticks that turn to somebody and go to them.
fn after(s: &State, at: [f32; 3], near: f32) -> Input {
    let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
    let a = y.atan2(x) - s.yaw;
    let a = a.sin().atan2(a.cos());
    let goes = if x.hypot(y) > near { 1.0 } else { 0.0 };
    Input { walk: [-a.sin() * goes, a.cos() * goes], look: [(-a * 3.0).clamp(-1.0, 1.0), ((-0.2 - s.pitch) * 2.0).clamp(-1.0, 1.0)], ..Default::default() }
}

/// 11.22: with any input, no blow is on its way while a guard is up, of nobody; and both are seen often.
#[test]
fn a_guard_and_a_blow_exclude_each_other() {
    let set = with_a_person(Manner { guards_struck: 80, guards: 40, least: 50, most: 150, ..Default::default() });
    let (list, other) = (errands(tale::ERRANDS), set.f(RATS[0]));
    let (mut guarded, mut struck, mut theirs, mut blows) = (0, 0, 0, 0);
    for seed in 0..24u64 {
        let mut r = seed * 6151 + 3;
        let mut p = set.yard(&list);
        p.choose(0);
        let mut held = 0;
        for _ in 0..3000 {
            if random(&mut r) < 0.1 {
                held = [L1, R1, L1 | R1, 0][(random(&mut r) * 4.0) as usize];
            }
            let pressed = if random(&mut r) < 0.1 { [R1, L1, RIGHT][(random(&mut r) * 3.0) as usize] } else { 0 };
            let near = p.walker(other).map_or(Input::default(), |w| after(&p.state(), w.0, 60.0));
            let s = p.step(Some(&Input { held: held | pressed, pressed, ..near }), if random(&mut r) < 0.02 { 0.2 } else { PICTURE }).unwrap();
            let (f, [guard, lands, _]) = (p.fight(), p.beats(other));
            assert!((0.0..=1.0).contains(&f.guard) && (f.guard == 0.0 || f.strikes == 0), "seed {seed}: {f:?}");
            assert!(guard <= 0.0 || lands <= 0.0, "seed {seed}: {guard} s of guard, a blow in {lands} s, {s:?}");
            guarded += i32::from(f.guard >= 1.0);
            struck += f.strikes;
            theirs += i32::from(guard > 0.0);
            blows += i32::from(lands > 0.0);
        }
    }
    println!("pictures: {guarded} with the player's guard up, {struck} with a blow; of the other {theirs} and {blows}");
    assert!(guarded > 3_000 && struck > 3_000 && theirs > 1_000 && blows > 1_000);
}

/// 11.23: two games go on side by side, in one of them the guard is up; what each hit takes is compared.
#[test]
fn a_guard_helps_against_blows_from_in_front_only() {
    let set = set(|s| s.weapons.iter_mut().for_each(|w| w.critical = 0)); // or chance would have a say
    let list = errands(tale::ERRANDS);
    let (me, rat, hands, gun, poker) = (set.f(id::ME), set.f(RATS[0]), set.f(HANDS), set.f(PEG_GUN), set.f(POKER));
    let mut games = [0, L1].map(|held| (held, set.yard(&list)));
    let mut lost = |weapon: story::Form, holds: story::Form, side: f32, waits: i32| {
        let [bare, guarded] = [0, 1].map(|i| {
            let (held, p) = &mut games[i];
            p.set_value(16, 100_000.0); // health
            take(p, holds);
            for _ in 0..waits {
                p.step(Some(&Input { held: *held, ..Default::default() }), PICTURE).unwrap();
            }
            let (at, s) = (p.walker(rat).unwrap().0, p.state());
            // Where the rat is so many radians to the side.
            let a = s.yaw + side;
            p.put([at[0] - a.cos() * 50.0, at[1] - a.sin() * 50.0, at[2]]);
            let before = p.fight().health;
            p.hits(me, rat, weapon);
            before - p.fight().health
        });
        assert!(bare > 0.0, "it does nothing");
        guarded / bare
    };
    for side in [0.0, 0.8, -0.8, 1.5, -1.5] {
        assert!((lost(hands, poker, side, 10) - 0.4).abs() < 1e-3, "a blow {side} aside");
    }
    for side in [1.65, -1.65, 2.5, 3.1] {
        assert!((lost(hands, poker, side, 10) - 1.0).abs() < 1e-3, "a blow {side} aside, from behind");
    }
    assert!((lost(gun, poker, 0.0, 10) - 1.0).abs() < 1e-3, "a shot");
    assert!((lost(hands, poker, 0.0, 1) - 1.0).abs() < 1e-3, "up at once");
    assert!((lost(hands, gun, 0.0, 10) - 1.0).abs() < 1e-3, "with a gun one aims, and guards nothing");
}

/// Stands before the other one of `set` for so long and strikes or guards. Pictures in which it guards itself, what the least and the greatest of the player's
/// blows cost it, and after how many seconds at least it struck again once a guard had stopped it.
fn meets(set: &Set, weapon: u32, held: impl Fn(i32) -> u16, pictures: i32) -> (i32, Vec<(bool, f32)>, Option<f32>) {
    let (list, other) = (errands(tale::ERRANDS), set.f(RATS[0]));
    let mut p = set.yard(&list);
    take(&mut p, set.f(weapon));
    let (mut guards, mut cost, mut again) = (0, vec![], None::<f32>);
    let (mut stopped, mut borne) = (None::<f32>, p.fight().borne);
    for i in 0..pictures {
        p.set_value(16, 100_000.0);
        let (s, held) = (p.state(), held(i));
        let near = p.walker(other).map_or(Input::default(), |w| after(&s, w.0, 55.0));
        let before = p.enemy(other).1;
        p.step(Some(&Input { held, ..near }), PICTURE).unwrap();
        let ([guard, lands, _], f) = (p.beats(other), p.fight());
        let less = before - p.enemy(other).1;
        if less > 0.0 {
            cost.push((guard > 0.0, less));
        }
        guards += i32::from(guard > 0.0);
        if let Some(t) = &mut stopped {
            *t += PICTURE;
            if lands > 0.0 {
                again = Some(again.map_or(*t, |a| a.min(*t)));
                stopped = None;
            }
        }
        if f.borne > borne && f.guard >= 1.0 {
            stopped = Some(0.0);
        }
        borne = f.borne;
    }
    (guards, cost, again)
}

/// 11.24: how somebody guards themselves is the file's affair.
#[test]
fn others_guard_themselves_as_the_file_says() {
    let strikes = |i: i32| if i % 30 < 2 { R1 } else { 0 };
    let much = Manner { guards_struck: 100, guards: 50, least: 50, most: 100, ..Default::default() };
    let (guards, cost, _) = meets(&with_a_person(much), POKER, strikes, 3000);
    let (up, down): (Vec<&(bool, f32)>, Vec<&(bool, f32)>) = cost.iter().partition(|c| c.0);
    let usual = down.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
    println!("{guards} pictures on guard; {} blows met one, {} did not and cost {usual} at least", up.len(), down.len());
    assert!(guards > 600 && up.len() > 15 && !down.is_empty());
    // The poker does always the same but for a critical hit now and then.
    let as_said = up.iter().filter(|c| (c.1 - usual * 0.4).abs() < 0.01).count();
    assert!(as_said * 10 >= up.len() * 8 && up.iter().all(|c| c.1 < usual), "{up:?}");
    let (never, ..) = meets(&with_a_person(Manner { least: 50, most: 100, ..Default::default() }), POKER, strikes, 1500);
    assert_eq!(never, 0, "nothing in the file says that they guard themselves");
    let (gun, ..) = meets(&with_a_person(much), PEG_GUN, |_| 0, 1500);
    assert_eq!(gun, 0, "a guard is of no use against a gun");
    let some = meets(&with_a_person(Manner { guards_struck: 20, guards: 10, least: 50, most: 100, ..Default::default() }), POKER, strikes, 3000).0;
    assert!(some > 0 && some * 2 < guards, "{some} pictures for a fifth of the chance, {guards} for all of it");
}
/// 11.24, 11.25: an animal's blows are stopped like others, and it never guards itself.
#[test]
fn no_animal_guards_itself() {
    let set = set(|s| {
        s.manners.resize(s.persons.len(), Manner { guards_struck: 0, guards: 0, ..Default::default() });
    });
    assert_eq!(meets(&set, POKER, |i| if i % 30 < 2 { R1 } else { 0 }, 600).0, 0);
}
/// 11.25: whose blow a guard stopped waits a second before the next; without a guard they do not wait so long.
#[test]
fn who_is_stopped_by_a_guard_takes_a_second() {
    // A rat that would strike again after 0.6 s, alone.
    let set = set(|s| {
        s.persons.iter_mut().filter(|p| p.strikes > 0).for_each(|p| p.pause = 40);
        for r in &RATS[1..] {
            let i = s.forms[s.known_form(*r).unwrap() as usize].index as usize;
            s.placed[i].at = [5000.0, 5000.0, 0.0];
        }
    });
    let (_, _, again) = meets(&set, POKER, |_| L1, 4000);
    println!("stopped by a guard, they struck again after {again:?} s at least");
    assert!(again.is_some_and(|s| s >= 1.0 - 2.0 * PICTURE), "{again:?}");
}

/// The errands of the tale: three blows of the same rat are taken without a guard, and three behind it.
#[test]
fn the_guard_saves_health() {
    let set = set(|_| {});
    let list = errands(tale::ERRANDS);
    let bears: Vec<usize> = (0..tale::ERRANDS.len()).filter(|&i| tale::ERRANDS[i].0 == 16).collect();
    assert_eq!(bears.iter().map(|&i| (tale::ERRANDS[i].1, tale::ERRANDS[i].2)).collect::<Vec<_>>(), [(OLD, 3), (OLD, -3)]);
    for dt in [PICTURE, 1.0 / 25.0] {
        let mut p = Playing::new(&set.files, &list, None);
        let (mut lost, mut taken) = ([0.0f32; 2], [0; 2]);
        while (p.state().errand as usize) < tale::ERRANDS.len() {
            let (at, before) = (p.state().errand as usize, p.fight());
            let s = p.step(None, dt).unwrap();
            assert_eq!(s.failed, 0, "{s:?}");
            let now = p.fight();
            if let Some(i) = bears.iter().position(|b| *b == at) {
                lost[i] += (before.health - now.health).max(0.0);
                taken[i] += now.borne - before.borne;
            }
        }
        println!("without {} for {} blows, behind the guard {} for {}", lost[0], taken[0], lost[1], taken[1]);
        assert_eq!(p.stage(set.f(QUIET)), 20);
        assert!(taken == [3, 3] && lost[1] < lost[0] * 0.7, "{lost:?} {taken:?}");
    }
}
