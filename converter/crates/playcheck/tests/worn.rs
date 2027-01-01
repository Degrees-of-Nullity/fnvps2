//! Weapons and clothes wear out in a fight (docs/invariants.md, chapter 26), in the yard of Kilnlight.

use kilnlight::rats::more::{HANDS, BOMB, PEGS, PEG_GUN, POKER, RATS, RAT_KIND};
use kilnlight::{aim, tale};
use playcheck::aimed::{condition, event, now, set_condition, Event, Limbs, CHOOSES, OFF, PLAYS};
use playcheck::playing::{errands, Files, Input, Playing, CROSS, L2, LEFT, R1, RIGHT};
use story::small::id;
use story::{Form, Item, Kind, Wear, COVERS_BODY, COVERS_HEAD, NO_INSTANCE};

/// Clothes of this test, each stops three points.
const HAT: u32 = 990_001;
const COAT: u32 = 990_002;
const THIN: i32 = TOLD | 22;
const PICTURE: f32 = 1.0 / 30.0;
const HEALTH: i32 = 16;
const TOLD: i32 = 14 << 8;
/// `TOLD_WORN`, `TOLD_USELESS`.
const WORN: i32 = TOLD | 20;
const USELESS: i32 = TOLD | 21;

struct Set {
    files: Files,
    story: story::Story,
}
/// Rats that live long; the peg gun has so much health.
fn set(health: u16) -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let (rat, gun) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap());
    s.persons.iter_mut().find(|p| p.form == rat).unwrap().health = 20_000;
    s.wears.iter_mut().find(|w| w.item == gun).unwrap().health = health;
    for (id, slots, covers) in [(HAT, 1, COVERS_HEAD), (COAT, 4, COVERS_BODY)] {
        let form = s.define(id, Kind::Item, s.items.len());
        s.items.push(Item { form, instance: NO_INSTANCE, kind: 2, slots, armour: 30, ..Default::default() });
        s.wears.push(Wear { item: form, health: 10, covers, costs: [1.0, 0.0], ..Default::default() });
    }
    let bytes = aim::table().behind(s.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// In the yard, with this in the hand.
    fn holds(&self, item: u32) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while press(&mut p, 0).room == 0 {}
        let me = self.f(id::ME);
        p.give(self.f(PEGS), 500);
        let form = self.f(item);
        if p.count(me, form) == 0 {
            p.give(form, 1);
        }
        if Limbs(&mut p, me).wields() != i32::from(form) {
            event(&mut p, Event::Wear, form);
        }
        rest(&mut p, 60);
        p
    }
}
fn press(p: &mut Playing, pressed: u16) -> playcheck::playing::State {
    p.set_value(HEALTH, 100_000.0);
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap()
}
fn rest(p: &mut Playing, pictures: i32) {
    for _ in 0..pictures {
        press(p, 0);
    }
}

/// 26.1 and 26.3: each shot takes its part, whether it hits or not. When nothing is left the gun leaves the hand, one line says so, and neither R1 nor the cross
/// of buttons brings it back; a save keeps all of it. Mended it shoots again.
#[test]
fn so_many_shots_are_in_a_gun() {
    let set = set(4); // 20 shots
    let (me, gun, hands) = (set.f(id::ME), set.f(PEG_GUN), set.f(HANDS));
    let mut p = set.holds(PEG_GUN);
    let first = p.fight().shots;
    let (mut told, mut last) = (vec![], 0);
    for _ in 0..40 {
        press(&mut p, R1);
        for _ in 0..60 {
            press(&mut p, 0);
            let said = now(&p).told;
            if said != last && said >= WORN {
                told.push((said, p.fight().shots - first));
            }
            last = said;
        }
        let shots = p.fight().shots - first;
        assert!((condition(&p, me, gun) - (1.0 - shots as f32 / 20.0).max(0.0)).abs() < 1e-3, "{shots} shots, {}", condition(&p, me, gun));
    }
    println!("{told:?}");
    assert!(matches!(told[..], [(WORN, 5 | 6), (USELESS, 20 | 21)]), "{told:?}");
    let shots = p.fight().shots;
    assert_eq!((Limbs(&mut p, me).wields(), p.fight().weapon), (i32::from(hands), i32::from(hands)));
    p.choose(gun);
    for b in [LEFT, RIGHT, RIGHT, R1, R1] {
        press(&mut p, b);
        rest(&mut p, 30);
        assert_ne!(p.fight().weapon, i32::from(gun));
    }
    assert_eq!(p.fight().shots, shots);
    let save = p.save(1).unwrap();
    p.give(gun, 1);
    set_condition(&mut p, me, gun, 1.0);
    p.take(&save, 1);
    rest(&mut p, 5);
    assert_eq!((condition(&p, me, gun), p.count(me, gun)), (0.0, 1), "the save knows it");
    set_condition(&mut p, me, gun, 1.0);
    event(&mut p, Event::Wear, gun);
    rest(&mut p, 60);
    let shots = p.fight().shots; // a save that is loaded counts anew
    press(&mut p, R1);
    rest(&mut p, 5);
    assert_eq!(p.fight().shots, shots + 1);
}

/// 26.1: a blow into the air costs nothing, one that lands does.
#[test]
fn a_blow_wears_only_when_it_lands() {
    let set = set(200);
    let (me, poker, rat) = (set.f(id::ME), set.f(POKER), set.f(RATS[0]));
    let mut p = set.holds(POKER);
    let far = |p: &mut Playing| RATS.iter().for_each(|r| p.hold(set.f(*r), [-20.0, -80.0, 0.0]));
    p.put([-150.0, -80.0, 0.0]);
    for _ in 0..10 {
        far(&mut p);
        // Into the air: the rats stand behind the player, out of reach.
        p.step(Some(&Input { pressed: R1, held: R1, ..Default::default() }), PICTURE).unwrap();
        for _ in 0..40 {
            far(&mut p);
            press(&mut p, 0);
        }
    }
    let air = condition(&p, me, poker);
    let mut landed = 0;
    for i in 0..1200 {
        let s = p.state();
        p.hold(rat, [s.feet[0] + 50.0 * s.yaw.cos(), s.feet[1] + 50.0 * s.yaw.sin(), 0.0]);
        let before = p.enemy(rat).1;
        press(&mut p, if i % 30 < 2 { R1 } else { 0 });
        landed += i32::from(p.enemy(rat).1 < before);
    }
    println!("{air} after ten into the air, {} after {landed} hits", condition(&p, me, poker));
    assert_eq!(air, 1.0);
    assert!(landed > 5 && (condition(&p, me, poker) - (1.0 - landed as f32 * 0.002)).abs() < 1e-3);
}

/// 26.2: below three quarters a weapon does less, by the rule that aimed fire uses, too; above it nothing is different.
#[test]
fn a_worn_weapon_does_less() {
    let set = set(200);
    let (me, gun, rat) = (set.f(id::ME), set.f(PEG_GUN), set.f(RATS[0]));
    let mut p = set.holds(PEG_GUN);
    let mut least = |left: f32| {
        set_condition(&mut p, me, gun, left);
        (0..200).map(|_| Limbs(&mut p, rat).strike(me, gun, 0, [0.0, 0.0, 20.0])).fold(f32::INFINITY, f32::min) // no critical one
    };
    let (new, good, half, none) = (least(1.0), least(0.76), least(0.5), least(0.001));
    println!("{new} {good} {half} {none}");
    assert!(new > 1.0 && new == good);
    assert!((half / new - (1.0 - 0.25 * 0.67)).abs() < 0.01 && (none / new - (1.0 - 0.749 * 0.67)).abs() < 0.01);
}

/// 26.6: a gun that breaks while aimed shots leave ends it: what is still queued is not paid, and the game goes on.
#[test]
fn a_gun_breaks_in_aimed_fire() {
    let set = set(200);
    let (me, gun, rat) = (set.f(id::ME), set.f(PEG_GUN), set.f(RATS[0]));
    let mut ended = 0;
    for round in 0..12 {
        let mut p = set.holds(PEG_GUN);
        p.enemies(rat);
        p.hold(rat, [-50.0, -80.0, 0.0]);
        p.put([-150.0, -80.0, 0.0]);
        let mut n = now(&p);
        for i in 0..200 {
            if n.state == CHOOSES && n.looked == n.count {
                break;
            }
            p.hold(rat, [-50.0, -80.0, 0.0]);
            let s = p.state();
            let at = p.walker(rat).unwrap().0;
            let a = (at[1] - s.feet[1]).atan2(at[0] - s.feet[0]) - s.yaw;
            p.step(Some(&Input { look: [(-a.sin() * 2.0).clamp(-1.0, 1.0), 0.0], pressed: if n.state == OFF && a.sin().abs() < 0.2 && i % 8 == 0 { L2 } else { 0 }, ..Default::default() }), PICTURE).unwrap();
            n = now(&p);
        }
        if n.state != CHOOSES {
            continue;
        }
        press(&mut p, R1);
        press(&mut p, 0);
        press(&mut p, R1);
        press(&mut p, 0);
        set_condition(&mut p, me, gun, 0.0005 + 0.001 * (round % 2) as f32); // its last shot, or the one after
        press(&mut p, CROSS);
        let points = now(&p).points;
        let mut pictures = 0;
        while now(&p).state == PLAYS {
            press(&mut p, 0);
            pictures += 1;
            assert!(pictures < 600);
        }
        let n = now(&p);
        if condition(&p, me, gun) == 0.0 {
            ended += 1;
            assert_ne!(Limbs(&mut p, me).wields(), i32::from(gun));
            assert!(n.rolls + n.lost.iter().sum::<i32>() == 2 || n.rolls == 2, "{n:?}");
            assert!(points - n.points < 20.0 * n.rolls as f32 + 0.5, "{points} {n:?}");
        }
    }
    println!("{ended} broke");
    assert!(ended > 3);
}

/// 26.1 and 26.2 for what the player wears: a blow on the body wears the coat and not the hat, a bomb both, and at half the coat stops less, which one line says.
#[test]
fn hits_wear_what_the_player_wears() {
    let set = set(200);
    let (me, hat, coat, rat) = (set.f(id::ME), set.f(HAT), set.f(COAT), set.f(RATS[0]));
    let mut p = set.holds(PEG_GUN);
    for f in [hat, coat] {
        p.give(f, 1);
        event(&mut p, Event::Wear, f);
    }
    rest(&mut p, 5);
    let (gun, mut told) = (set.f(PEG_GUN), 0);
    let mut last = 1.0;
    let mut lost = vec![];
    for _ in 0..20 {
        press(&mut p, 0);
        let before = p.fight().health;
        p.hits(me, rat, gun);
        lost.push((last, before - p.fight().health));
        let now_left = condition(&p, me, coat);
        assert!((last == 0.0 || last - now_left > 0.0) && last - now_left < 0.351, "{last} {now_left}");
        last = now_left;
        press(&mut p, 0);
        told += i32::from(now(&p).told == THIN);
    }
    println!("{lost:?}, told in {told}");
    assert_eq!(condition(&p, me, hat), 1.0);
    let (stops, thin) = (lost[0].1, lost[19].1);
    assert!(last < 0.5 && told > 0 && thin > stops, "{last} {told}");
    // At the player's own feet.
    set_condition(&mut p, me, coat, 1.0);
    let (was, feet) = (p.fight().health, p.state().feet);
    p.burst(set.f(BOMB), rat, [feet[0], feet[1], feet[2] + 1.0]);
    p.step(None, PICTURE).unwrap();
    println!("{} of health, hat {}, coat {}", was - p.fight().health, condition(&p, me, hat), condition(&p, me, coat));
    assert!(condition(&p, me, hat) < 1.0 && condition(&p, me, coat) < 1.0);
}

/// 26.3: the cross of buttons goes past what is broken, to either side, and finds the next weapon.
#[test]
fn the_cross_goes_past_what_is_broken() {
    let set = set(200);
    let (me, gun, poker, hands) = (set.f(id::ME), set.f(PEG_GUN), set.f(POKER), set.f(HANDS));
    let mut p = set.holds(PEG_GUN);
    p.give(poker, 1);
    set_condition(&mut p, me, gun, 0.0);
    event(&mut p, Event::Wear, gun); // out of the hand
    p.choose(gun); // broken, and still in its place
    for b in [RIGHT, LEFT] {
        assert_eq!(Limbs(&mut p, me).wields(), i32::from(hands));
        press(&mut p, b);
        rest(&mut p, 30);
        assert_eq!(Limbs(&mut p, me).wields(), i32::from(poker), "{b:x}");
        event(&mut p, Event::Wear, poker);
        rest(&mut p, 30);
    }
}

/// 26.1: bare hands do not wear, whatever the file says of them and even if they are among the belongings: the game's have so little health that ten blows would break them.
#[test]
fn bare_hands_never_break() {
    let mut t = tale::make();
    let s = &mut t.story;
    let hands = s.known_form(HANDS).unwrap();
    s.wears.push(Wear { item: hands, health: 2, costs: [1.0, 0.2], ..Default::default() });
    let bytes = aim::table().behind(s.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let set = Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story };
    let (me, rat) = (set.f(id::ME), set.f(RATS[0]));
    let mut p = set.holds(HANDS);
    p.put([-150.0, -80.0, 0.0]);
    let mut landed = 0;
    for i in 0..1200 {
        let s = p.state();
        p.hold(rat, [s.feet[0] + 50.0 * s.yaw.cos(), s.feet[1] + 50.0 * s.yaw.sin(), 0.0]);
        let before = p.enemy(rat).1;
        press(&mut p, if i % 30 < 2 { R1 } else { 0 });
        landed += i32::from(p.enemy(rat).1 < before);
    }
    println!("{landed} blows, hands {}, had {}", condition(&p, me, hands), p.count(me, hands));
    assert!(landed > 1 && condition(&p, me, hands) == 1.0 && Limbs(&mut p, me).wields() == i32::from(hands));
}

/// 23.22 and 26.1: while a hit is shown and the player bears nothing (`aiming_borne == 0`), a blow must not wear clothes either; afterwards it does.
#[test]
fn what_is_shown_wears_no_armour() {
    let set = set(200);
    let (me, gun, hat, coat, rat) = (set.f(id::ME), set.f(PEG_GUN), set.f(HAT), set.f(COAT), set.f(RATS[0]));
    let mut p = set.holds(PEG_GUN);
    for f in [hat, coat] {
        p.give(f, 1);
        event(&mut p, Event::Wear, f);
    }
    p.put([-150.0, -80.0, 0.0]);
    let s = p.state();
    p.hold(rat, [s.feet[0] + 140.0 * s.yaw.cos(), s.feet[1] + 140.0 * s.yaw.sin(), 0.0]);
    rest(&mut p, 10);
    press(&mut p, L2);
    for _ in 0..40 {
        if now(&p).state == CHOOSES {
            break;
        }
        press(&mut p, 0);
    }
    assert_eq!(now(&p).state, CHOOSES, "L2 did not open aimed fire");
    press(&mut p, R1);
    press(&mut p, CROSS);
    let (mut held, mut after_worn) = (0, false);
    for _ in 0..400 {
        let n = now(&p);
        if (n.state == PLAYS && n.holds > 0.0) || n.state == OFF {
            set_condition(&mut p, me, coat, 1.0);
            set_condition(&mut p, me, hat, 1.0);
            let (bc, bh) = (condition(&p, me, coat), condition(&p, me, hat));
            for _ in 0..5 {
                p.strike_as(rat, me, gun);
            }
            let (ac, ah) = (condition(&p, me, coat), condition(&p, me, hat));
            if n.state == PLAYS && n.holds > 0.0 {
                held += 1;
                assert_eq!((ac, ah), (bc, bh), "armour wore during hit camera: coat {bc} -> {ac}, hat {bh} -> {ah}");
            } else {
                after_worn |= ac < bc || ah < bh;
                if after_worn {
                    break;
                }
            }
        }
        press(&mut p, 0);
    }
    assert!(held > 0, "never entered hit camera hold");
    assert!(after_worn, "armour did not wear after aimed fire ended");
}
