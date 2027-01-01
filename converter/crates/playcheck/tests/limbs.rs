//! Limbs take harm and break (docs/invariants.md, 21.23 to 21.29), in the yard of Kilnlight.

use kilnlight::rats::more::{BOMB, HANDS, PEGS, PEG_GUN, POKER, RATS, RAT_KIND};
use kilnlight::{aim, tale};
use playcheck::aimed::{event, now, Event, Limbs};
use playcheck::playing::{errands, Files, Input, Playing, L1, R1};
use story::aim::File as Table;
use story::small::id;
use story::Form;

/// `menu::TOLD_BROKEN`: the first of the lines about the player's limbs.
const BROKEN: i32 = 14 << 8 | 12;
const PICTURE: f32 = 1.0 / 30.0;
const HEALTH: i32 = 16;
const PERCEPTION: i32 = 6;
const HEAD: i32 = 25;
const TRUNK: i32 = 26;
const LEFT_ARM: i32 = 27;
const RIGHT_ARM: i32 = 28;
const PUT_AWAY: u8 = 11; // Cue in runtime/core/bank.h
const LEFT_LEG: i32 = 29;
const RIGHT_LEG: i32 = 30;

struct Set {
    files: Files,
    story: story::Story,
}
/// The yard; its rats live long, and carry a gun when it is asked for.
fn set(table: Option<Table>, armed: bool) -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let (rat, gun, pegs) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap(), s.known_form(PEGS).unwrap());
    let first = if armed { s.links([gun, 1, pegs, 500]).0 } else { 0 };
    let kind = s.persons.iter_mut().find(|p| p.form == rat).unwrap();
    kind.health = 400;
    kind.special[1] = 6;
    if armed { (kind.first_item, kind.items) = (first, 2) }
    let bytes = s.bytes();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&table.map_or(bytes.clone(), |a| a.behind(bytes)), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    fn yard(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        rest(&mut p, 1.0);
        p
    }
}
fn rest(p: &mut Playing, seconds: f32) {
    for _ in 0..(seconds / PICTURE) as i32 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
}
fn near(a: f32, b: f32, what: &str) {
    assert!((a - b).abs() < 0.01 * b.abs().max(1.0), "{what}: {a}, not {b}");
}

/// 21.23: what a hit takes from the part under whose skin it lands, for each bone of a body: the harm without the head's double, by the weapon's factor and the part's share of
/// all health. No other part loses anything, none goes below 0, and it breaks once.
#[test]
fn a_hit_takes_from_the_part_that_it_meets() {
    let mut table = aim::table();
    table.weapons.iter_mut().find(|w| w.id == PEG_GUN).unwrap().limbs = 150;
    let set = set(Some(table), false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    let mut seen = 0;
    for bone in 0..8 {
        let (limb, share) = Limbs(&mut p, rat).part(bone);
        for again in 0..2 {
            let mut l = Limbs(&mut p, rat);
            let before: Vec<f32> = (HEAD..=31).map(|v| l.value(v)).collect();
            let harm = l.strike(me, gun, bone, [0.0, 0.0, 20.0]) / if limb == HEAD { 2.0 } else { 1.0 };
            assert!(harm > 0.0, "bone {bone}");
            for v in HEAD..=31 {
                let had = before[(v - HEAD) as usize];
                let less = if v == limb { harm * 1.5 / (l.health_most() * share as f32 / 100.0) * 100.0 } else { 0.0 };
                near(l.value(v), (had - less).max(0.0), &format!("bone {bone}, hit {again}, limb {v}"));
            }
            seen += i32::from(limb != 0);
        }
    }
    assert!(seen > 8);
    let mut l = Limbs(&mut p, rat);
    assert!(!l.hurt(TRUNK, 1.0) && l.hurt(TRUNK, 1000.0) && !l.hurt(TRUNK, 1000.0), "it breaks once");
    assert_eq!(l.value(TRUNK), 0.0);
    assert!(l.broken() & 2 != 0);
    let (before, all) = (Limbs(&mut p, me).value(LEFT_LEG), Limbs(&mut p, me).health_most());
    // The player feels half of it.
    let harm = Limbs(&mut p, me).strike(rat, gun, 0, [0.0, 0.0, 20.0]);
    let after = Limbs(&mut p, me).value(LEFT_LEG).min(Limbs(&mut p, me).value(RIGHT_LEG));
    near(before - after, harm * 1.5 * 0.5 / (all * 0.25) * 100.0, "the player's leg");
}

/// The place where a part of somebody can be cut off is told once of each hit, when all of it is known: of one that is lived through, of one that kills, of one on
/// who lies dead, and of each person that a blast reaches.
#[test]
fn whoever_cuts_off_is_told_of_each_hit() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    let bone = (0..8).find(|&b| Limbs(&mut p, rat).part(b).0 >= LEFT_ARM).unwrap();
    let limb = Limbs(&mut p, rat).part(bone).0;
    let mut l = Limbs(&mut p, rat);
    let health = l.value(HEALTH);
    let harm = l.strike(me, gun, bone, [1.0, 2.0, 20.0]);
    let told = |n: [i32; 10]| (n[0], n[1], n[2], n[3], n[5], &n[6..] == [0; 4]);
    let (n, x) = l.last();
    assert_eq!(told(n), (rat.into(), me.into(), gun.into(), bone, limb, true));
    assert!((x[0] - harm).abs() < 1e-3 && x[1] == health && x[5..] == [0.0, 0.0, -1.0], "{x:?}");
    assert!(n[4] < 8, "the part's place in the table: {}", n[4]);
    l.hurt(limb, 1000.0);
    let mut left = l.value(HEALTH);
    while l.last().0[7] == 0 {
        left = l.value(HEALTH);
        l.strike(me, gun, bone, [0.0, 0.0, 20.0]);
        assert_eq!(l.last().1[1], left);
    }
    let (n, x) = l.last();
    assert_eq!(&n[6..], [0, 1, 1, 0], "it dies of it, and the limb was broken");
    assert!(x[0] >= left && l.value(HEALTH) <= 0.0, "what is over: {x:?}");
    l.strike(me, gun, bone, [0.0, 0.0, 20.0]);
    assert_eq!(&l.last().0[6..], [1, 0, 1, 0], "it was dead before");
    let other = set.f(RATS[1]);
    let at = p.walker(other).unwrap().0;
    p.burst(set.f(BOMB), me, [at[0] - 30.0, at[1], at[2] + 5.0]);
    let (n, x) = Limbs(&mut p, other).last();
    assert_eq!((n[1], n[9], n[4]), (me.into(), 1, 0xff), "a blast knows no part");
    assert!((x[5..].iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3 && x[0] > 0.0, "{x:?}");
}

/// 21.23: a line that meets a head takes from the head's condition, and one that meets something else does not.
#[test]
fn a_line_finds_the_part() {
    let set = set(Some(aim::table()), false);
    let (mut p, rats, me) = (set.yard(), RATS.map(|r| set.f(r)), set.f(id::ME));
    let mut met = std::collections::BTreeMap::new();
    for who in rats {
        let points = p.points(who);
        for q in points.iter().step_by(3) {
            for (x, y) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let from = [q[0] - x * 60.0, q[1] - y * 60.0, q[2]];
                if let Some((limb, head)) = Limbs(&mut p, me).line(from, [x, y, 0.0]) {
                    assert_eq!(limb == HEAD, head, "from {from:?}");
                    *met.entry(limb).or_insert(0) += 1;
                }
            }
        }
    }
    println!("{met:?}");
    assert!([HEAD, TRUNK, LEFT_LEG, RIGHT_LEG].iter().all(|l| met.get(l).is_some_and(|n| *n > 5)), "{met:?}");
}

/// 21.26: high up it is the player's head, low down the leg of that side, between them the arm of that side or the trunk; whichever way they look.
#[test]
fn where_the_player_is_hit_says_what_is_hurt() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    for turn in 0..5 {
        p.step(Some(&Input { look: [turn as f32 * 0.25, 0.0], ..Default::default() }), 0.1).unwrap();
        let yaw = p.state().yaw;
        for (side, high, limb) in [(0.0, 120.0, HEAD), (0.0, 80.0, TRUNK), (13.0, 80.0, LEFT_ARM), (-13.0, 80.0, RIGHT_ARM), (6.0, 20.0, LEFT_LEG), (-6.0, 20.0, RIGHT_LEG)] {
            p.set_value(HEALTH, 10_000.0);
            let before: Vec<f32> = (HEAD..=31).map(|v| Limbs(&mut p, me).value(v)).collect();
            Limbs(&mut p, me).strike(rat, gun, 0, [-yaw.sin() * side, yaw.cos() * side, high]);
            let hurt: Vec<i32> = (HEAD..=31).filter(|v| Limbs(&mut p, me).value(*v) < before[(v - HEAD) as usize]).collect();
            assert_eq!(hurt, [limb], "{side} to the left, {high} high, yaw {yaw}");
        }
    }
}

/// 21.24: what each broken limb does to whom it belongs, and that a whole one, or one that is only hurt, does nothing.
#[test]
fn a_broken_limb_does_what_it_does() {
    let set = set(Some(aim::table()), true);
    let (mut p, rats, me) = (set.yard(), RATS.map(|r| set.f(r)), set.f(id::ME));
    let (gun, poker, hands) = (set.f(PEG_GUN), set.f(POKER), set.f(HANDS));
    for who in [me, rats[0]] {
        let mut l = Limbs(&mut p, who);
        for v in HEAD..=31 { l.hurt(v, 99.0); }
        assert_eq!((l.broken(), l.are(gun)), (0, [0.0, 1.0, 1.0]), "only hurt");
        let sees = l.value(PERCEPTION);
        assert!(l.hurt(HEAD, 1.0));
        assert_eq!(l.value(PERCEPTION), (sees - 4.0).max(if who == me { 1.0 } else { 0.0 }));
        near(l.are(gun)[0], 0.2, "the head's spread");
        l.hurt(LEFT_ARM, 1.0);
        let long = l.are(hands)[0];
        near(l.are(gun)[0] - 0.2, if long > 0.7 { 0.0 } else { l.are(gun)[0] - 0.2 }, "one hand holds it");
        assert_eq!(l.are(hands)[1], 0.5);
        assert_eq!(l.are(poker)[1], 1.0, "in the other hand");
        l.hurt(RIGHT_ARM, 1.0);
        assert_eq!((l.are(hands)[1], l.are(poker)[1]), (0.0, 0.0));
        near(l.are(hands)[0], 1.4, "both arms");
        l.hurt(LEFT_LEG, 1.0);
        near(l.are(gun)[2], 0.85, "one leg");
        l.hurt(RIGHT_LEG, 1.0);
        near(l.are(gun)[2], 0.75, "both legs");
    }
}

/// 21.24: one line says which limb of the player broke; a hit that breaks none says nothing, nor does a second one on what is broken.
#[test]
fn one_line_says_what_broke() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    let at = [(HEAD, [0.0, 0.0, 110.0]), (LEFT_LEG, [0.0, 5.0, 20.0]), (RIGHT_LEG, [0.0, -5.0, 20.0])];
    let yaw = p.state().yaw;
    for (limb, [_, y, z]) in at {
        p.set_value(HEALTH, 100_000.0);
        Limbs(&mut p, me).hurt(limb, 99.99);
        rest(&mut p, 8.0); // what was said before is over
        let before = now(&p).told;
        assert!(before != BROKEN + limb - HEAD);
        Limbs(&mut p, me).strike(rat, gun, 0, [-y * yaw.sin(), y * yaw.cos(), z]);
        assert_eq!(now(&p).told, BROKEN + limb - HEAD);
    }
}

/// 21.24: the player walks slower, and so does everybody else who has broken legs.
#[test]
fn who_has_broken_legs_is_slower() {
    let set = set(Some(aim::table()), false);
    let ways = |broken: bool| {
        let (mut p, rat, me) = (set.yard(), set.f(RATS[0]), set.f(id::ME));
        p.set_value(HEALTH, 100_000.0);
        if broken {
            for who in [me, rat] {
                for v in [LEFT_LEG, RIGHT_LEG] { Limbs(&mut p, who).hurt(v, 100.0); }
            }
        }
        let (mut mine, mut its, mut was) = (vec![], 0.0f32, (p.state().feet, p.walker(rat).unwrap().0));
        for _ in 0..90 {
            p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), PICTURE).unwrap();
            let now = (p.state().feet, p.walker(rat).unwrap().0);
            let far = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
            mine.push(far(now.0, was.0));
            (its, was) = (its.max(far(now.1, was.1)), now);
        }
        mine.sort_by(f32::total_cmp);
        (mine[60], its) // not the longest of the player: somebody pushes them on
    };
    let (whole, broken) = (ways(false), ways(true));
    assert!(whole.0 > 5.0 && whole.1 > 1.0);
    near(broken.0 / whole.0, 0.75, "the player");
    near(broken.1 / whole.1, 0.75, "a rat");
}

/// 21.24: the hit that breaks an arm takes the weapon out of the hand, for good; it lies among the belongings of who dies, and is a weapon again for who takes it.
#[test]
fn a_broken_arm_lets_the_weapon_go() {
    let mut table = aim::table();
    for b in &mut table.bodies {
        b.parts.iter_mut().filter(|p| p.name == "Front legs").for_each(|p| p.limb = RIGHT_ARM as u8);
    }
    let set = set(Some(table), true);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    assert_eq!(Limbs(&mut p, rat).wields(), i32::from(gun));
    let bone = (0..8).find(|&b| Limbs(&mut p, rat).part(b).0 == RIGHT_ARM).unwrap();
    Limbs(&mut p, rat).hurt(RIGHT_ARM, 99.9);
    assert_eq!(Limbs(&mut p, rat).wields(), i32::from(gun));
    let before = p.happens().len();
    Limbs(&mut p, rat).strike(me, set.f(POKER), bone, [0.0, 0.0, 20.0]);
    assert_ne!(Limbs(&mut p, rat).wields(), i32::from(gun), "it fell");
    assert!(p.happens()[before..].contains(&(PUT_AWAY, PEG_GUN, false)), "it is heard, theirs and there: {:?}", p.happens());
    assert_eq!(p.count(rat, gun), 1);
    rest(&mut p, 2.0);
    let kept = p.save(1);
    assert_ne!(Limbs(&mut p, rat).wields(), i32::from(gun));
    // The player keeps theirs, whatever breaks.
    if Limbs(&mut p, me).wields() != i32::from(gun) { event(&mut p, Event::Wear, gun); }
    rest(&mut p, 1.0);
    let loaded = p.fight().loaded;
    Limbs(&mut p, me).hurt(RIGHT_ARM, 99.9);
    let yaw = p.state().yaw;
    Limbs(&mut p, me).strike(rat, gun, 0, [yaw.sin() * 13.0, -yaw.cos() * 13.0, 80.0]);
    assert_eq!((Limbs(&mut p, me).value(RIGHT_ARM), Limbs(&mut p, me).wields()), (0.0, i32::from(gun)));
    for what in [set.f(POKER), gun] { // and what is in it, also when it was away in between
        if what != gun { p.give(what, 1); }
        event(&mut p, Event::Wear, what);
        rest(&mut p, 2.0);
    }
    assert_eq!((p.fight().loaded, Limbs(&mut p, me).wields()), (loaded, i32::from(gun)));
    if let Some(kept) = kept {
        let mut q = Playing::new(&set.files, &errands(&[]), None);
        q.take(&kept, 1);
        assert_ne!(Limbs(&mut q, rat).wields(), i32::from(gun), "after loading");
        assert_eq!(Limbs(&mut q, rat).value(RIGHT_ARM), 0.0);
    }
    // The player does not drop anything.
    p.give(gun, 1);
    p.set_value(HEALTH, 10_000.0);
    let mine = Limbs(&mut p, me).wields();
    Limbs(&mut p, me).hurt(RIGHT_ARM, 99.99);
    Limbs(&mut p, me).hurt(LEFT_ARM, 99.99);
    for side in [-13.0, 13.0] {
        let yaw = p.state().yaw;
        Limbs(&mut p, me).strike(rat, gun, 0, [-yaw.sin() * side, yaw.cos() * side, 80.0]);
    }
    assert_eq!((Limbs(&mut p, me).broken() & 12, Limbs(&mut p, me).wields()), (12, mine));
}

/// 21.24: with a broken trunk each hit makes somebody stagger longer, and throws the player off, but only once in three seconds.
#[test]
fn a_broken_trunk_makes_every_hit_stagger() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    p.set_value(HEALTH, 100_000.0);
    let tail = 2;
    Limbs(&mut p, rat).strike(me, gun, tail, [0.0; 3]);
    let usual = Limbs(&mut p, rat).flinch();
    Limbs(&mut p, rat).hurt(TRUNK, 100.0);
    rest(&mut p, 2.0);
    let leg = (0..8).find(|&b| Limbs(&mut p, rat).part(b).0 == LEFT_LEG).unwrap();
    Limbs(&mut p, rat).strike(me, gun, leg, [0.0; 3]);
    assert!(usual > 0.0 && Limbs(&mut p, rat).flinch() > 2.0 * usual, "{usual} {}", Limbs(&mut p, rat).flinch());
    // The player: before, nothing; after, the view goes aside.
    let mut views = vec![];
    for step in 0..4 {
        if step == 1 { Limbs(&mut p, me).hurt(TRUNK, 100.0); }
        if step == 3 { rest(&mut p, 3.2); }
        let before = (p.state().yaw, p.state().pitch);
        Limbs(&mut p, me).strike(rat, gun, 0, [0.0, 0.0, 80.0]);
        views.push(before != (p.state().yaw, p.state().pitch));
    }
    assert_eq!(views, [false, true, false, true]);
}

/// 21.25: a blast takes a little from the trunk and more from the left leg than from the right; a fall half of its harm from one leg. In points, whatever the health.
#[test]
fn blasts_and_falls_go_into_the_legs() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me) = (set.yard(), set.f(RATS[0]), set.f(id::ME));
    for who in [me, rat] {
        let mut l = Limbs(&mut p, who);
        l.blast(60.0);
        for (v, lost) in [(HEAD, 0.0), (TRUNK, 2.0), (LEFT_ARM, 0.0), (RIGHT_ARM, 0.0), (LEFT_LEG, 9.6), (RIGHT_LEG, 4.8)] {
            near(l.value(v), 100.0 - lost, &format!("{v}"));
        }
        l.fall(40.0);
        near(l.value(LEFT_LEG) + l.value(RIGHT_LEG), 200.0 - 14.4 - 20.0, "one leg");
        assert!((l.value(LEFT_LEG) - 90.4).abs() < 0.1 || (l.value(RIGHT_LEG) - 95.2).abs() < 0.1);
    }
}

/// 21.25 where it happens: a pot that bursts beside a rat goes into its legs and trunk, and a fall that hurts the player into one of theirs.
#[test]
fn a_burst_and_a_deep_fall_hurt_legs() {
    let set = set(Some(aim::table()), false);
    let (mut p, me, pot) = (set.yard(), set.f(id::ME), set.f(BOMB));
    p.give(pot, 20);
    event(&mut p, Event::Wear, pot);
    p.put([-120.0, -80.0, 0.0]);
    let hurt = |p: &mut Playing| RATS.iter().any(|r| { let l = Limbs(p, set.f(*r)); l.value(TRUNK) < 100.0 && l.value(LEFT_LEG) < l.value(TRUNK) });
    let mut threw = 0;
    while !hurt(&mut p) && threw < 20 {
        p.set_value(HEALTH, 100_000.0);
        let (s, at) = (p.state(), p.walker(set.f(RATS[threw % 3])).unwrap().0);
        let a = (at[1] - s.feet[1]).atan2(at[0] - s.feet[0]) - s.yaw;
        for held in [R1, 0] {
            p.step(Some(&Input { look: [(-a.sin() * 2.0).clamp(-1.0, 1.0), -0.3], held, pressed: held, ..Default::default() }), PICTURE).unwrap();
        }
        rest(&mut p, 2.5);
        threw += 1;
    }
    assert!(p.blasts() > 0 && hurt(&mut p), "{threw} thrown, {} burst", p.blasts());

    let mut p = set.yard();
    p.set_value(HEALTH, 100_000.0);
    let legs = |p: &mut Playing| [LEFT_LEG, RIGHT_LEG].map(|v| Limbs(p, me).value(v));
    let (before, feet, health) = (legs(&mut p), p.state().feet, Limbs(&mut p, me).value(HEALTH));
    p.put([feet[0], feet[1], feet[2] + 1_200.0]);
    rest(&mut p, 3.0);
    let after = legs(&mut p);
    assert!(Limbs(&mut p, me).value(HEALTH) < health, "the fall does no harm");
    assert_eq!((0..2).filter(|&i| after[i] < before[i]).count(), 1, "one leg: {before:?}, {after:?}");
}

/// 21.28: it is in the save, the player's and everybody else's.
#[test]
fn limbs_are_kept() {
    let set = set(Some(aim::table()), false);
    let (mut p, rat, me) = (set.yard(), set.f(RATS[0]), set.f(id::ME));
    for who in [me, rat] {
        Limbs(&mut p, who).hurt(HEAD, 100.0);
        Limbs(&mut p, who).hurt(LEFT_LEG, 12.5);
    }
    p.put([-900.0, -900.0, 0.0]);
    let mut kept = p.save(1);
    for _ in 0..60 {
        if kept.is_some() { break }
        rest(&mut p, 1.0);
        kept = p.save(1);
    }
    let kept = kept.expect("a moment to save");
    let mut q = Playing::new(&set.files, &errands(&[]), None);
    q.take(&kept, 1);
    for who in [me, rat] {
        let l = Limbs(&mut q, who);
        assert_eq!((l.broken(), l.value(LEFT_LEG)), (1, 87.5));
    }
}

/// 21.29: without the table nothing of all this happens.
#[test]
fn without_the_table_nothing_breaks() {
    let set = set(None, false);
    let (mut p, rat, me, gun) = (set.yard(), set.f(RATS[0]), set.f(id::ME), set.f(PEG_GUN));
    for who in [me, rat] {
        let mut l = Limbs(&mut p, who);
        l.strike(if who == me { rat } else { me }, gun, 0, [0.0, 0.0, 20.0]);
        l.blast(100.0);
        l.fall(100.0);
        assert!(!l.hurt(HEAD, 100.0));
        assert_eq!((l.broken(), l.are(gun)), (0, [0.0, 1.0, 1.0]));
        assert!((HEAD..=31).all(|v| l.value(v) == 100.0));
    }
    let _ = (L1, R1);
}

/// 21.35 (look-limbs.md Must 1): lethal headshot through strike_hits triggers before_death -> sever_hit
/// synchronously before kill()/ON_DEATH so IsLimbGone 1 and GetKillingBlowLimb read 1 inside ON_DEATH.
#[test]
fn lethal_strike_severs_before_on_death() {
    let mut t = tale::make();
    let s = &mut t.story;
    let (rat_k, gun_f) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap());
    s.persons.iter_mut().find(|p| p.form == rat_k).unwrap().health = 1;
    // Set weapon OnHit = DismemberOnly (bit 4..=5 = 1) so the headshot always cuts when roll < 75.
    s.weapons.iter_mut().find(|w| w.item == gun_f).unwrap().flags |= 1 << 4;
    let bytes = s.bytes();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let table = aim::table();
    let files = Files::new(&table.behind(bytes), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &errands(tale::ERRANDS), None);
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    rest(&mut p, 1.0);
    let (rat, me, gun) = (t.story.known_form(RATS[0]).unwrap(), t.story.known_form(id::ME).unwrap(), t.story.known_form(PEG_GUN).unwrap());
    let head_bone = (0..8).find(|&b| Limbs(&mut p, rat).part(b).0 == HEAD).expect("head bone");

    playcheck::sever::watch_death(&mut p, true);
    Limbs(&mut p, rat).strike(me, gun, head_bone, [0.0, 0.0, 20.0]);
    let watch = playcheck::sever::read_death_watch(&mut p);
    playcheck::sever::watch_death(&mut p, false);

    assert_ne!(watch[0] & (1 << playcheck::sever::SEVER_HEAD), 0, "ON_DEATH must see gone head mask: {watch:?}");
    assert_eq!(watch[1], 1, "IsLimbGone 1 must read 1 inside ON_DEATH: {watch:?}");
    assert_eq!(watch[2], 1, "GetKillingBlowLimb must read 1 inside ON_DEATH: {watch:?}");
    assert_eq!(watch[3], 1, "SeverPiece must be active after SEVER_CUT: {watch:?}");
    assert_ne!(playcheck::sever::mask(&mut p, rat), 0);
}
