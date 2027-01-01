//! What must hold for what is thrown and what bursts (docs/invariants.md, 11.26 to 11.32). What a blast costs is held against NVForever's
//! rules in `gamedata/src/story/arms.rs`.

use kilnlight::rats::more::{BOMB, NEST, OLD, PEGS, PEG_GUN, RATS};
use kilnlight::tale;
use playcheck::playing::{errands, Files, Input, Playing, State, CIRCLE, CROSS, R1, RIGHT, SQUARE};
use playcheck::Aligned;
use room::{Collision, Room};
use story::small::id;
use story::{throw, Form, Item, Kind, Manner, Relation, Story, Throw, Weapon, NO_BODY, NO_INSTANCE};

const PICTURE: f32 = 1.0 / 29.97;
const FALLS: f32 = 686.7;
/// What `Playing::foe` tells of who has heard something and goes to see.
const WARY: i32 = 5;
/// More of our own to throw: one that jumps, one that waits, one that sticks, one that bursts where it hits.
const JUMPER: u32 = 901;
const WAITER: u32 = 902;
const SPIKE: u32 = 903;
const FLASK: u32 = 904;

type V = [f32; 3];
fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}
fn plus(a: V, b: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + b[i] * k)
}
fn dot(a: V, b: V) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn apart(a: V, b: V) -> f32 {
    dot(plus(a, b, -1.0), plus(a, b, -1.0)).sqrt()
}
fn some_way(r: &mut u64) -> V {
    let (a, z) = (random(r) * 6.2832, random(r) * 2.0 - 1.0);
    let n = (1.0 - z * z).sqrt();
    [a.cos() * n, a.sin() * n, z]
}

struct Set {
    files: Files,
    story: Story,
}
fn set_with(solid: &[[V; 3]], change: impl Fn(&mut Story)) -> Set {
    let mut t = tale::make();
    let name = t.story.text("A thing to throw");
    let plain = Throw { flags: throw::WOUND, speed: 900, falls: 1.0, fuse: 2.0, jumps: 1.0, damage: 70, radius: 260, force: 80, ..Default::default() };
    let kinds = [
        (JUMPER, 9, Throw { way: throw::JUMPS, ..plain }),
        (WAITER, 10, Throw { way: throw::WAITS, flags: 0, speed: 400, near: 100, fuse: 1.0, ..plain }),
        (SPIKE, 9, Throw { way: throw::HITS, flags: throw::KEPT, speed: 2400, falls: 0.3, fuse: 0.0, damage: 0, radius: 0, force: 0, ..plain }),
        (FLASK, 9, Throw { way: throw::BURSTS, fuse: 0.0, ..plain }),
    ];
    for (number, kind, thrown) in kinds {
        let s = &mut t.story;
        let item = s.define(number, Kind::Item, s.items.len());
        s.items.push(Item { form: item, name, kind: 1, damage: 10, seconds: 0.9, instance: NO_INSTANCE, ..Default::default() });
        s.weapons.push(Weapon { item, kind, pellets: 1, uses: 1, reach: 100, chance: 1.0, part: NO_BODY, ..Default::default() });
        s.throws.push(Throw { item, ..thrown });
    }
    change(&mut t.story);
    let mut all = t.rooms[1].collision.triangles.clone();
    all.extend(solid);
    t.rooms[1].collision = Collision::build(&all).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
fn set() -> Set {
    set_with(&[], |_| {})
}
/// The three rats stand here, and do nothing on their own.
fn calm(s: &mut Story, at: [V; 3]) {
    s.persons.iter_mut().filter(|p| p.strikes > 0).for_each(|p| (p.aggression, p.assistance, p.health) = (0, 0, 30_000));
    for (r, at) in RATS.iter().zip(at) {
        let i = s.forms[s.known_form(*r).unwrap() as usize].index as usize;
        s.placed[i].at = at;
    }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// Plays to where the player has just come into the yard.
    fn yard(&self, list: &[u8]) -> Playing<'_> {
        let mut p = Playing::new(&self.files, list, None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        (0..30).for_each(|_| { p.step(Some(&Input::default()), PICTURE).unwrap(); });
        p
    }
}

/// A box of a room, turned, with a wall right through it, three pillars and some boards, far from everybody.
struct Made {
    middle: V,
    turn: (f32, f32),
    half: V,
    /// The wall: where along its axis.
    wall: (usize, f32),
    /// Middle, turn, half.
    pillars: Vec<(V, (f32, f32), V)>,
    solid: Vec<[V; 3]>,
}
fn into(p: V, middle: V, (c, s): (f32, f32)) -> V {
    let [x, y, z] = plus(p, middle, -1.0);
    [c * x + s * y, c * y - s * x, z]
}
fn out(p: V, middle: V, (c, s): (f32, f32)) -> V {
    plus(middle, [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]], 1.0)
}
fn walls_of(middle: V, turn: (f32, f32), half: V) -> Vec<[V; 3]> {
    let at = |i: usize| out(std::array::from_fn(|k| if i >> k & 1 == 1 { half[k] } else { -half[k] }), middle, turn);
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|&[a, b, c, d]| [[at(a), at(b), at(c)], [at(a), at(c), at(d)]]).collect()
}
fn made(r: &mut u64) -> Made {
    let turned = |r: &mut u64| { let a = random(r) * 6.2832; (a.cos(), a.sin()) };
    let half = [120.0 + 500.0 * random(r), 120.0 + 500.0 * random(r), 60.0 + 150.0 * random(r)];
    let (middle, turn) = ([5000.0, 5000.0, 300.0], turned(r));
    let mut solid = walls_of(middle, turn, half);
    let axis = (random(r) * 2.0) as usize;
    let along = (random(r) - 0.5) * half[axis];
    let corner = |a: f32, z: f32| { let mut p = [0.0, 0.0, z]; (p[axis], p[1 - axis]) = (along, a); out(p, middle, turn) };
    let (w, h) = (half[1 - axis], half[2]);
    solid.extend([[corner(-w, -h), corner(w, -h), corner(w, h)], [corner(-w, -h), corner(w, h), corner(-w, h)]]);
    let mut pillars = vec![];
    for _ in 0..3 {
        let own = [10.0 + 40.0 * random(r), 10.0 + 40.0 * random(r), half[2] * (0.1 + 0.9 * random(r))];
        let at = out([(random(r) * 2.0 - 1.0) * half[0], (random(r) * 2.0 - 1.0) * half[1], own[2] - half[2]], middle, turn);
        let turned = turned(r);
        solid.extend(walls_of(at, turned, own));
        pillars.push((at, turned, own));
    }
    for _ in 0..4 {
        let from = out(std::array::from_fn(|k| (random(r) * 2.0 - 1.0) * half[k] * 0.9), middle, turn);
        solid.push([from, plus(from, some_way(r), 150.0), plus(from, some_way(r), 150.0)]);
    }
    Made { middle, turn, half, wall: (axis, along), pillars, solid }
}
impl Made {
    /// On which side of the wall; None: in no part of the room at all.
    fn side(&self, p: V, spare: f32) -> Option<bool> {
        let q = into(p, self.middle, self.turn);
        let inside = (0..3).all(|k| q[k].abs() < self.half[k] + spare);
        let solid = self.pillars.iter().any(|(m, t, h)| { let q = into(p, *m, *t); (0..3).all(|k| q[k].abs() < h[k] - spare) });
        (inside && !solid).then_some(q[self.wall.0] > self.wall.1)
    }
}

/// 11.26
#[test]
fn nothing_thrown_gets_through_a_wall() {
    let set = set();
    let kinds = [BOMB, JUMPER, WAITER, SPIKE, FLASK].map(|i| set.f(i));
    let mut p = Playing::new(&set.files, &[], None);
    let (mut throws, mut lie, mut steps) = (0, 0, 0u64);
    for seed in 0..850u64 {
        let mut r = seed * 7907 + 5;
        let room = made(&mut r);
        let solid = Collision::build(&room.solid).unwrap();
        let file = Aligned::new(&Room::build([5000.0, 5000.0, 300.0], 0.0, vec![], &[], solid).write());
        let mut sides = vec![];
        while sides.len() < 12 {
            let from = out(std::array::from_fn(|k| (random(&mut r) * 2.0 - 1.0) * (room.half[k] - 3.0)), room.middle, room.turn);
            let Some(side) = room.side(from, -2.0).filter(|_| (into(from, room.middle, room.turn)[room.wall.0] - room.wall.1).abs() > 2.0) else { continue };
            let speed = if random(&mut r) < 0.1 { random(&mut r) * 20000.0 } else { random(&mut r) * 3500.0 };
            assert!(p.throw(kinds[(random(&mut r) * 5.0) as usize], set.files.player(), from, some_way(&mut r), speed), "there is room for twelve");
            sides.push(side);
        }
        throws += sides.len();
        let dt = [1.0 / 60.0, PICTURE, 1.0 / 25.0, 0.2][seed as usize % 4];
        for _ in 0..(5.0 / dt) as i32 {
            let was = p.flying();
            p.fly(Some(&file), dt);
            steps += 1;
            for (item, f) in p.flying() {
                // Files keep the corners of a room to a sixteenth or so.
                let (at, side) = ([f[0], f[1], f[2]], sides[f[8] as usize]);
                let beyond = (into(at, room.middle, room.turn)[room.wall.0] - room.wall.1) * if side { -1.0 } else { 1.0 };
                assert!(room.side(at, 0.3).is_some() && beyond < 0.3, "seed {seed}: {item} at {f:?}, {beyond} beyond the wall; before {was:?}; pillars {:?}", room.pillars);
            }
        }
        lie += p.flying().iter().filter(|f| f.1[6] == 2.0).count();
        p.forget();
    }
    println!("{throws} throws, {steps} steps, {lie} lay there at the end");
    assert!(throws >= 10_000 && lie > 1_500);
}

/// 11.27: the parabola, at every length of a picture. In a room with walls it is held against NVForever's in `gamedata/tests/flight.rs`.
#[test]
fn it_flies_on_a_parabola() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    let floor = Aligned::new(&Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&walls_of([5000.0, 5000.0, 0.0], (1.0, 0.0), [4000.0, 4000.0, 4000.0])).unwrap()).write());
    for dt in [1.0 / 50.0, PICTURE, 1.0 / 25.0, 0.2] {
        let (from, dir) = ([5000.0, 5000.0, 0.0], [0.6, 0.0, 0.8]);
        assert!(p.throw(set.f(BOMB), set.files.player(), from, dir, 900.0));
        let mut t = 0.0;
        while t + dt < 1.7 {
            p.fly(Some(&floor), dt);
            t += dt;
            let f = p.flying()[0].1;
            let there = [from[0] + 540.0 * t, from[1], 720.0 * t - 0.5 * FALLS * t * t];
            assert!(apart([f[0], f[1], f[2]], there) < 0.5, "{dt} s a picture, after {t} s: {f:?}, not {there:?}");
        }
        p.forget();
    }
    // And off the walls: 0.2 s are six steps, whoever takes them.
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let ends = [1.0 / 30.0, 0.2].map(|dt| {
        assert!(p.throw(set.f(JUMPER), set.files.player(), [-100.0, 100.0, 60.0], [0.6, 0.64, 0.48], 900.0));
        (0..(1.81 / dt) as i32).for_each(|_| p.fly(None, dt));
        let f = p.flying()[0].1;
        p.forget();
        [f[0], f[1], f[2]]
    });
    assert!(apart(ends[0], ends[1]) < 1.0, "{ends:?}");
}

fn health(p: &Playing, who: Form) -> f32 {
    p.enemy(who).1
}

/// 11.29: a wall stands in the yard. Who is beyond it keeps their health, whoever is nearer to the blast than somebody it hurts.
#[test]
fn walls_and_doors_shield_from_a_blast() {
    let wall = |x: f32, y: [f32; 2], z: f32| { let a = |k: usize, up: f32| [x, y[k], up]; vec![[a(0, 0.0), a(1, 0.0), a(1, z)], [a(0, 0.0), a(1, z), a(0, z)]] };
    let (mut hurt, mut kept, mut seen) = (0, 0, [0; 3]);
    for (high, y) in [(200.0, [-300.0, 300.0]), (200.0, [20.0, 300.0]), (25.0, [-300.0, 300.0])] {
        let at = [[-150.0, 0.0, 0.0], [-60.0, 0.0, 0.0], [120.0, 60.0, 0.0]];
        // The errands before it cross the yard: it is walled up after them.
        let open = set_with(&[], |s| calm(s, at));
        let set = set_with(&wall(0.0, y, high), |s| calm(s, at));
        let bomb = set.f(BOMB);
        let list = errands(tale::ERRANDS);
        let saved = open.yard(&list).save(1).expect("nobody fights yet");
        let mut p = Playing::new(&set.files, &list, None);
        p.take(&saved, 1);
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let rats = RATS.map(|r| set.f(r));
        let mut r = 77;
        for case in 0..150 {
            let me = [200.0 + 60.0 * random(&mut r), 200.0 * random(&mut r) - 10.0, 0.0];
            p.put(me);
            p.set_value(16, 100_000.0);
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let from = [if random(&mut r) < 0.5 { -1.0 } else { 1.0 } * (15.0 + 220.0 * random(&mut r)), 130.0 * random(&mut r) - 20.0, 1.0 + 60.0 * random(&mut r)]; // the well stands beyond
            let before = rats.map(|who| health(&p, who));
            let mine = p.fight().health;
            let feet = rats.map(|who| p.walker(who).unwrap().0);
            p.burst(bomb, rats[0], from);
            for i in 0..4 {
                let (at, lost, tall) = if i < 3 { (feet[i], before[i] - health(&p, rats[i]), 45.0) } else { (me, mine - p.fight().health, 120.0) };
                let beyond = (at[0] > 0.0) != (from[0] > 0.0);
                let far = (at[0] - from[0]).hypot(at[1] - from[1]);
                // Behind the high wall, whole or as far as it goes; beside its end and over the low one it may go either way.
                let shielded = beyond && high > 100.0 && {
                    let k = -from[0] / (at[0] - from[0]);
                    (y[0] + 1.0..y[1] - 1.0).contains(&(from[1] + (at[1] - from[1]) * k))
                };
                if shielded {
                    assert_eq!(lost, 0.0, "case {case}, {i} at {at:?} behind the wall from {from:?}");
                    kept += i32::from(far < 200.0);
                } else if !beyond && far < 200.0 {
                    assert!(lost > 5.0, "case {case}, {i} at {at:?}, {far} from {from:?}: {lost}");
                    hurt += 1;
                } else if far > 330.0 + tall {
                    assert_eq!(lost, 0.0, "too far away");
                } else if beyond && lost > 0.0 {
                    seen[usize::from(high < 100.0)] += 1;
                }
            }
        }
    }
    println!("{hurt} hurt, {kept} kept by the wall; past its end {} and over the low one {}", seen[0], seen[1]);
    assert!(hurt > 200 && kept > 100 && seen[0] > 10 && seen[1] > 20);
}

/// 11.29: over a wall as high as the middle of a body only the head is reached, and that is enough; behind a higher one nothing is.
#[test]
fn a_blast_reaches_the_head_alone() {
    let list = errands(tale::ERRANDS);
    let quiet = |s: &mut Story| calm(s, [[5000.0; 3]; 3]);
    let open = set_with(&[], quiet);
    let saved = open.yard(&list).save(1).expect("nobody fights yet");
    for (high, reached) in [(70.0, true), (125.0, false)] {
        let [a, b] = [-20.0, 370.0].map(|y| [0.0, y, 0.0]);
        let up = [0.0, 0.0, 1.0];
        let set = set_with(&[[a, b, plus(b, up, high)], [a, plus(b, up, high), plus(a, up, high)]], quiet);
        let mut p = Playing::new(&set.files, &list, None);
        p.take(&saved, 1);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.put([25.0, 150.0, 0.0]);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let before = p.fight().health;
        p.burst(set.f(BOMB), set.f(RATS[0]), [-100.0, 150.0, 1.0]);
        assert_eq!(p.fight().health < before, reached, "over {high} units");
    }
}

/// 11.30: at four lengths of a picture the fuse is as long as the record says, whatever happens on the way. What waits does so until somebody comes.
#[test]
fn fuses_and_what_waits() {
    let set = set_with(&[], |s| calm(s, [[-200.0, 0.0, 0.0], [5000.0; 3], [5000.0; 3]]));
    let list = errands(tale::ERRANDS);
    let (rat, me, up) = (set.f(RATS[0]), set.files.player(), [0.0, 0.0, 1.0]);
    for dt in [1.0 / 50.0, PICTURE, 1.0 / 25.0, 0.1] {
        let mut p = set.yard(&list);
        for (item, fuse) in [(BOMB, 1.8), (JUMPER, 2.0)] {
            let before = p.blasts();
            assert!(p.throw(set.f(item), me, [100.0, -300.0, 90.0], [-0.7, 0.0, 0.7], 500.0));
            let mut t = 0.0;
            while p.blasts() == before {
                p.step(Some(&Input::default()), dt).unwrap();
                t += dt;
                assert!(t < 5.0, "it never bursts");
            }
            assert!((t - fuse).abs() <= dt + 1e-3, "{item}: {t} s at {dt} s a picture");
        }
        let burst = p.blasts();
        let wait = |p: &mut Playing, seconds: f32| (0..(seconds / dt) as i32).for_each(|_| { p.step(Some(&Input::default()), dt).unwrap(); });
        // The player lays it and stands on it.
        let feet = p.state().feet;
        assert!(p.throw(set.f(WAITER), me, plus(feet, up, 30.0), [0.0, 0.0, -1.0], 100.0));
        wait(&mut p, 4.0);
        assert!(p.blasts() == burst && p.flying()[0].1[6] == 2.0 && p.flying()[0].1[7] < 0.0, "{:?}", p.flying());
        // Another one falls beside the rat: a creature has the least time.
        let at = p.walker(rat).unwrap().0;
        assert!(p.throw(set.f(WAITER), me, plus(plus(at, [40.0, 0.0, 0.0], 1.0), up, 60.0), [0.0, 0.0, -1.0], 100.0));
        while p.flying().iter().any(|f| f.1[6] != 2.0) {
            assert!(p.blasts() == burst && p.flying().iter().all(|f| f.1[7] < 0.0), "in the air it waits for nothing");
            p.step(Some(&Input::default()), dt).unwrap();
        }
        wait(&mut p, 2.0);
        assert_eq!(p.blasts(), burst + 1);
        // The dead set off nothing.
        p.kill(rat);
        wait(&mut p, 0.5);
        let at = p.walker(rat).unwrap().0;
        assert!(p.throw(set.f(WAITER), me, plus(plus(at, [40.0, 0.0, 0.0], 1.0), up, 60.0), [0.0, 0.0, -1.0], 100.0));
        wait(&mut p, 3.0);
        assert_eq!(p.blasts(), burst + 1);
        // One of somebody else's goes off at the player, not at once.
        assert!(p.throw(set.f(WAITER), rat, plus(p.state().feet, up, 30.0), [0.0, 0.0, -1.0], 100.0));
        let mut t = 0.0;
        while p.flying().iter().all(|f| f.1[7] < 0.0) {
            p.step(Some(&Input::default()), dt).unwrap();
            t += dt;
            assert!(t < 3.0, "it is not set off");
        }
        let (borne, burst) = (p.fight().borne, p.blasts());
        wait(&mut p, 1.2);
        assert!(p.blasts() > burst && p.fight().borne > borne);
    }
}

/// Changes weapons until this one is in the hand, and draws it.
fn take(p: &mut Playing, weapon: Form) {
    p.choose(weapon);
    for _ in 0..12 {
        if p.fight().weapon == i32::from(weapon) {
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
/// The sticks that turn to a point.
fn look(s: &State, at: V) -> [f32; 2] {
    let d = plus(at, s.eye, -1.0);
    let a = d[1].atan2(d[0]) - s.yaw;
    [(-a.sin().atan2(a.cos()) * 4.0).clamp(-1.0, 1.0), ((d[2].atan2(d[0].hypot(d[1])) - s.pitch) * 4.0).clamp(-1.0, 1.0)]
}

/// 11.31: with any input, through doors and over saves: what was given is in the belongings, flies, lies there or has burst.
#[test]
fn nothing_thrown_is_lost() {
    let set = set_with(&[], |s| calm(s, [[-200.0, -100.0, 0.0], [5000.0; 3], [5000.0; 3]]));
    let list = errands(tale::ERRANDS);
    let me = set.files.player();
    let kinds = [BOMB, WAITER, SPIKE].map(|i| set.f(i));
    let (mut thrown, mut burst, mut taken, mut rooms, mut loads) = (0, 0, 0, 0, 0);
    for seed in 0..18u64 {
        let mut r = seed * 4099 + 1;
        let mut p = set.yard(&list);
        kinds.iter().for_each(|k| p.give(*k, 9));
        take(&mut p, kinds[seed as usize % 3]);
        let mut held = 0;
        let mut look_to = [0.0; 2];
        for i in 0..2500 {
            p.set_value(16, 100_000.0);
            if random(&mut r) < 0.06 {
                held = if held == 0 { R1 } else { 0 };
                look_to = [random(&mut r) * 0.8 - 0.4, random(&mut r) * 0.6 - 0.35];
            }
            let s = p.state();
            let lies = p.flying().iter().find(|f| f.1[6] == 2.0 && f.1[7] < 0.0).map(|f| [f.1[0], f.1[1], f.1[2]]);
            let mut input = Input { look: look_to, walk: [random(&mut r) - 0.5, random(&mut r) - 0.4], held, pressed: if held != 0 && random(&mut r) < 0.2 { R1 } else { 0 }, ..Default::default() };
            if let Some(at) = lies.filter(|_| i % 500 > 250) {
                // Goes there and takes it up.
                (input.look, input.walk, input.held) = (look(&s, at), [0.0, if (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) > 50.0 { 0.8 } else { 0.0 }], 0);
                input.pressed = if random(&mut r) < 0.3 { CROSS } else { 0 };
            }
            let count = |p: &Playing| kinds.map(|k| p.count(me, k) + p.flying().iter().filter(|f| f.0 == i32::from(k)).count() as i32);
            let (before, belongings, bursts, at) = (count(&p), kinds.map(|k| p.count(me, k)), p.blasts(), p.state().room);
            let s = p.step(Some(&input), PICTURE).unwrap();
            if s.page != 0 {
                // It took hold of something else beside it.
                p.step(Some(&Input { pressed: CIRCLE, ..Default::default() }), PICTURE).unwrap();
            }
            let (now, gone) = (count(&p), (p.blasts() - bursts) as i32);
            assert!((0..3).all(|k| now[k] <= before[k]) && before.iter().sum::<i32>() - now.iter().sum::<i32>() == gone && now[2] == before[2], "seed {seed}, picture {i}: {before:?} {now:?}, {gone} burst");
            burst += gone;
            let own = kinds.map(|k| p.count(me, k));
            thrown += (0..3).filter(|&k| own[k] < belongings[k]).count();
            taken += (0..3).filter(|&k| own[k] > belongings[k]).count();
            rooms += i32::from(at != s.room);
            if i % 400 == 399 && !p.flying().iter().any(|f| f.1[6] != 2.0 || f.1[7] >= 0.0) {
                let Some(file) = p.save(1) else { continue };
                let mut other = Playing::new(&set.files, &list, None);
                other.take(&file, 1);
                assert_eq!(kinds.map(|k| other.count(me, k)), now, "all of it is in the save");
                assert_eq!(kinds.map(|k| p.count(me, k)), own, "and where it was in the game that goes on");
                loads += 1;
            }
        }
        let all = kinds.map(|k| p.count(me, k) + p.flying().iter().filter(|f| f.0 == i32::from(k)).count() as i32);
        // Through the door: nothing lies here any more. The first picture lets go of what is drawn back.
        p.step(Some(&Input::default()), PICTURE).unwrap();
        while p.flying().iter().any(|f| f.1[6] != 2.0 || f.1[7] >= 0.0) {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let before = p.blasts();
        let to = 1 - p.state().room; // some of them went back through the door already
        assert!(p.go(set.f(if to == 0 { id::HALL } else { id::YARD })));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
        assert!(p.flying().is_empty() && p.state().room == to, "{:?} {:?}", p.flying(), p.state());
        assert!((0..3).all(|k| p.count(me, kinds[k]) <= all[k]) && p.count(me, kinds[2]) == all[2] && before >= p.blasts());
    }
    println!("{thrown} throws, {burst} burst, {taken} taken up again, {rooms} doors, {loads} saves");
    assert!(thrown > 150 && burst > 60 && taken > 20 && loads > 20);
}

/// 11.31: who holds R1 for longer throws farther, up to the time of the settings.
#[test]
fn holding_longer_throws_farther() {
    let set = set_with(&[], |s| calm(s, [[5000.0; 3]; 3]));
    let list = errands(tale::ERRANDS);
    let fast = [1, 7, 14, 27, 60].map(|pictures| {
        let mut p = set.yard(&list);
        p.give(set.f(BOMB), 2);
        take(&mut p, set.f(BOMB));
        for _ in 0..900 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert_eq!(p.notes(), 0, "what was given is said");
        for i in 0..=pictures {
            let held = if i < pictures { R1 } else { 0 };
            assert!(p.flying().is_empty(), "it is thrown when the button is let go");
            p.step(Some(&Input { held, pressed: if i == 0 { R1 } else { 0 }, ..Default::default() }), PICTURE).unwrap();
        }
        assert_eq!((p.count(set.files.player(), set.f(BOMB)), p.notes()), (1, 0), "9.22: used, not given away");
        let f = p.flying()[0].1;
        f[3].hypot(f[4])
    });
    println!("{fast:?}");
    assert!(fast[0] > 420.0 && fast[0] < 500.0 && fast.windows(2).all(|w| w[1] > w[0] - 1.0) && (fast[3] - 900.0).abs() < 25.0 && (fast[4] - 900.0).abs() < 25.0);
}

/// 11.44: what the player's gun shoots flies and bursts too; the gun and its other rounds stay.
#[test]
fn what_the_players_gun_shoots_bursts() {
    const TUBE: u32 = 950;
    let set = set_with(&[], |s| {
        calm(s, [[5000.0; 3]; 3]);
        let gun = s.known_form(PEG_GUN).unwrap();
        let (item, tube) = (s.items[s.forms[gun as usize].index as usize], s.define(TUBE, Kind::Item, s.items.len()));
        s.items.push(Item { form: tube, ..item });
        let weapon = Weapon { item: tube, spread: 0.0, ..*s.weapons.iter().find(|w| w.item == gun).unwrap() };
        s.weapons.push(weapon);
        s.throws.push(Throw { item: tube, way: throw::BURSTS, speed: 1500, falls: 1.0, jumps: 1.0, damage: 60, radius: 120, ..Default::default() });
    });
    let mut p = set.yard(&errands(tale::ERRANDS));
    let me = set.files.player();
    p.give(set.f(TUBE), 1);
    p.give(set.f(PEGS), 20);
    take(&mut p, set.f(TUBE));
    let (rounds, before) = (p.count(me, set.f(PEGS)), p.fight().shots);
    let mut flew = 0;
    for i in 0..200 {
        let pressed = if i == 0 { R1 } else { 0 };
        p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
        flew = flew.max(p.flying().len());
    }
    let shots = p.fight().shots - before;
    println!("{shots} shots, {flew} in the air at once, {} burst", p.blasts());
    assert_eq!((shots, flew, p.blasts()), (1, 1, 1));
    assert_eq!((p.count(me, set.f(TUBE)), p.count(me, set.f(PEGS))), (1, rounds - 1));
}

/// 21.5: a perk for what is on a list has it fly faster, and nothing else.
#[test]
fn a_perk_for_what_is_thrown() {
    let set = set_with(&[], |s| {
        calm(s, [[5000.0; 3]; 3]);
        let perk = s.define(905, Kind::Perk, s.perks.len());
        s.perks.push(story::Perk { form: perk, ..Default::default() });
        let (list, first) = (s.define(906, Kind::List, s.lists.len()), s.links.len() as u16);
        let bomb = s.known_form(BOMB).unwrap();
        s.links.push(bomb);
        s.lists.push(story::ListEntry { first, count: 1, ..Default::default() });
        s.odds.push(story::Odd { perk, point: 59, doing: 3, list, number: 1.3, ..Default::default() });
    });
    let list = errands(tale::ERRANDS);
    let fast = |weapon: u32, perk: bool| {
        let mut p = set.yard(&list);
        if perk {
            p.give_perk(set.f(905));
        }
        p.give(set.f(weapon), 1);
        take(&mut p, set.f(weapon));
        for i in 0..=60 {
            let held = if i < 60 { R1 } else { 0 };
            p.step(Some(&Input { held, pressed: if i == 0 { R1 } else { 0 }, ..Default::default() }), PICTURE).unwrap();
        }
        let f = p.flying()[0].1;
        f[3].hypot(f[4])
    };
    let [bomb, faster, spike, same] = [(BOMB, false), (BOMB, true), (FLASK, false), (FLASK, true)].map(|(w, p)| fast(w, p));
    println!("{bomb} {faster}, of another kind {spike} {same}");
    assert!((faster / bomb - 1.3).abs() < 0.02 && spike == same, "{bomb} {faster}, {spike} {same}");
}

/// 11.32: somebody with nothing but bombs stands so far away. How many are thrown in half a minute, and how many hit the player.
fn thrown_at(far: f32, throws: u8, gun: bool, friend: bool) -> (i32, i32) {
    let set = set_with(&[], |s| {
        let me = [350.0, 0.0, 0.0];
        calm(s, [plus(me, [-far, 0.0, 0.0], 1.0), if friend { plus(me, [-60.0, 80.0, 0.0], 1.0) } else { [5000.0; 3] }, [5000.0; 3]]);
        let (bomb, gun_form, i) = (s.form(BOMB), s.form(PEG_GUN), s.forms[s.known_form(RATS[0]).unwrap() as usize].index as usize);
        let kind = s.persons[s.forms[s.placed[i].base as usize].index as usize];
        let form = s.define(900, Kind::Person, s.persons.len());
        let (first_item, _) = if gun { s.links([bomb, 40, gun_form, 1]) } else { s.links([bomb, 40]) };
        s.manners.resize(s.persons.len(), Manner::default());
        s.manners.push(Manner { throws, ..Default::default() });
        s.persons.push(story::Person { form, flags: 0, body: 1, damage: 0, health: 2000, aggression: 2, first_item, items: 1 + u16::from(gun), pause: 0, strikes: 0, alarm: 0, ..kind });
        s.placed[i].base = form;
    });
    let list = errands(tale::ERRANDS);
    let mut p = set.yard(&list);
    let (him, bomb, borne) = (set.f(RATS[0]), set.f(BOMB), p.fight().borne);
    let at = p.walker(him).unwrap().0;
    p.enemies(him);
    for _ in 0..900 {
        p.set_value(16, 100_000.0);
        p.put([350.0, 0.0, 0.0]);
        p.hold(him, at);
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    (40 - p.count(him, bomb), p.fight().borne - borne)
}
#[test]
fn others_throw_only_when_it_makes_sense() {
    let (many, hits) = thrown_at(750.0, 1, false, false);
    println!("{many} thrown in 30 s from 750 units, {hits} hits");
    assert!((8..=20).contains(&many) && hits >= many / 3, "{many} {hits}");
    assert_eq!(thrown_at(750.0, 0, false, false).0, 0, "their way of fighting has no throwing");
    assert_eq!(thrown_at(300.0, 1, false, false).0, 0, "too near: with hands");
    assert_eq!(thrown_at(750.0, 1, true, false).0, 0, "who has a gun shoots");
    assert_eq!(thrown_at(750.0, 1, false, true).0, 0, "a friend stands beside the player");
}

/// The end of the tale: two that sleep in a corner, and one pot.
#[test]
fn a_pot_with_a_wick_clears_the_nest() {
    let set = set();
    let list = errands(tale::ERRANDS);
    assert!(tale::ERRANDS.iter().any(|e| (e.0, e.1) == (17, NEST[0])));
    for dt in [PICTURE, 1.0 / 25.0] {
        for behind in [false, true] {
            let mut p = Playing::new(&set.files, &list, None);
            if behind {
                p.from_behind();
            }
            while (p.state().errand as usize) < tale::ERRANDS.len() {
                assert_eq!(p.step(None, dt).unwrap().failed, 0, "{:?}", p.state());
            }
            println!("{} pots, digest {:08x}", p.blasts(), p.digest());
            assert!(p.blasts() >= 1 && NEST.iter().chain(&[OLD]).all(|r| health(&p, set.f(*r)) <= 0.0));
        }
    }
}

/// 11.29: a burst is heard too when whoever threw it is no longer there: taken away, or dead with so many others about that they have no body.
/// A rat would go for the potter; it goes to see, and does not fight somebody who is not there.
#[test]
fn a_burst_is_heard_when_who_threw_it_is_gone() {
    let set = set_with(&[], |s| {
        calm(s, [[400.0, 0.0, 0.0], [5000.0; 3], [5000.0; 3]]);
        let [rat, potter] = [RATS[0], id::POTTER].map(|who| {
            let kind = s.placed[s.forms[s.known_form(who).unwrap() as usize].index as usize].base;
            s.forms[kind as usize].index as usize
        });
        for (number, who) in [(920, rat), (921, potter)] {
            let side = s.define(number, Kind::Faction, number as usize - 920);
            (s.persons[who].first_faction, s.persons[who].factions) = (s.links([side as u16]).0, 1);
        }
        s.persons[rat].aggression = 1;
        let (a, b) = (s.form(920), s.form(921));
        s.relations.push(Relation { a, b, attitude: 1, zero: 0 });
    });
    let mut p = set.yard(&errands(tale::ERRANDS));
    let (rat, potter) = (set.f(RATS[0]), set.f(id::POTTER));
    assert!(p.walker(potter).is_none() && p.foe(rat).0 == 0, "the potter is in the hall, and nobody minds the player");
    for bursts in 1..=2 {
        p.burst(set.f(BOMB), potter, [0.0, 0.0, 1.0]);
        (0..3).for_each(|_| { p.step(Some(&Input::default()), PICTURE).unwrap(); });
        assert_eq!(p.foe(rat).0, WARY, "after burst {bursts}");
    }
}

/// 11.26 and 11.29: a door shields and stops what flies as long as it is closed. Everybody in reach hears a blast, and loose things fly off.
#[test]
fn a_closed_gate_shields_and_everybody_hears_it() {
    let list = errands(tale::ERRANDS);
    let [before_the_gate, behind_it] = [[-290.0, 60.0, 0.0], [-290.0, 190.0, 40.0]];
    let made = |gone: bool, aggression: u8| set_with(&[], |s| {
        calm(s, [before_the_gate, [400.0, 0.0, 0.0], [5000.0; 3]]);
        s.persons.iter_mut().filter(|p| p.strikes > 0).for_each(|p| (p.aggression, p.alarm) = (aggression, 0));
        let (yard, bomb, loose) = (s.form(id::YARD), s.form(BOMB), s.define(910, Kind::Placed, s.placed.len()));
        s.placed.push(story::Placed { form: loose, base: bomb, place: yard, kind: 5, count: 1, instance: NO_INSTANCE, model: 7, at: [200.0, 200.0, 0.0], middle: [200.0, 200.0, 4.0], size: 6.0, ..Default::default() });
        if gone {
            let i = s.forms[s.known_form(tale::more::GATE).unwrap() as usize].index as usize;
            (s.placed[i].at, s.placed[i].middle) = ([5000.0; 3], [5000.0; 3]);
        }
    });
    // An errand has opened it.
    let shut = |set: &Set, p: &mut Playing| {
        let gate = set.f(tale::more::GATE);
        for i in 0..200 {
            p.put([-290.0, 205.0, 0.0]);
            let s = p.state();
            let input = Input { look: look(&s, [-322.0, 185.0, 70.0]), pressed: if i % 40 == 39 && p.opened(gate) { CROSS } else { 0 }, ..Default::default() };
            p.step(Some(&input), PICTURE).unwrap();
        }
        assert!(!p.opened(gate));
    };
    for gone in [false, true] {
        let set = made(gone, 0);
        let mut p = set.yard(&list);
        if !gone {
            shut(&set, &mut p);
        }
        let (rat, me) = (set.f(RATS[0]), set.files.player());
        let before = health(&p, rat);
        p.burst(set.f(BOMB), me, behind_it);
        assert_eq!(health(&p, rat) < before, gone, "a gate that {} there", if gone { "is not" } else { "is" });
        for dt in [1.0 / 60.0, PICTURE, 0.2] {
            assert!(p.throw(set.f(JUMPER), me, behind_it, [0.0, -1.0, 0.1], 900.0));
            let mut least = f32::MAX;
            for _ in 0..(1.5 / dt) as i32 {
                p.fly(None, dt);
                least = least.min(p.flying()[0].1[1]);
            }
            assert_eq!(least < 130.0, gone, "it came to {least}");
            p.forget();
        }

        let loose = set.f(910);
        let was = p.place(loose);
        p.burst(set.f(BOMB), me, [170.0, 200.0, 3.0]);
        for _ in 0..60 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert!(apart(was, p.place(loose)) > 20.0, "{was:?} {:?}", p.place(loose));
    }

    // The player stands in the shed, where nobody sees them; a rat is farther off than the blast hurts.
    // The gate is shut while they are calm; then they are what rats are.
    let calm_ones = made(false, 0);
    let mut p = calm_ones.yard(&list);
    shut(&calm_ones, &mut p);
    p.kill(calm_ones.f(RATS[0]));
    let saved = p.save(1).expect("nobody fights");
    let set = made(false, 2);
    let far = set.f(RATS[1]);
    let [quiet, loud] = [false, true].map(|bursts| {
        let mut p = Playing::new(&set.files, &list, None);
        p.take(&saved, 1);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let (before, was) = (health(&p, far), p.walker(far).unwrap().0);
        for i in 0..90 {
            p.put([-290.0, 205.0, 0.0]);
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if bursts && i == 10 {
                p.burst(set.f(BOMB), set.files.player(), [0.0, 0.0, 1.0]);
            }
        }
        assert_eq!(health(&p, far), before);
        apart(was, p.walker(far).unwrap().0)
    });
    assert!(quiet < 5.0 && loud > 30.0, "{quiet} {loud}");
}
