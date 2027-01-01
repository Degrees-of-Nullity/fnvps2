//! How people fight with guns (docs/invariants.md, 11.33 to 11.38): three people of clay in the yard, with the measure of
//! docs/fighters.md. The same is asked of the game's own by `playcheck fighters`, which needs its files.

use kilnlight::rats::more::{HANDS, PEGS, PEG_GUN, RATS};
use kilnlight::tale;
use playcheck::fighters::{Fighters, Seen, FRIEND, HITS, LATE, NEAR_ONE, OPEN, WALL};
use playcheck::playing::{errands, Files, Input, Playing};
use room::{Collision, Room};
use story::small::id;
use story::{throw, Form, Item, Kind, Manner, Story, Throw, Weapon};

type V = [f32; 3];
const PICTURE: f32 = 1.0 / 29.97;
/// `Cue` of runtime/core/bank.h.
const FIRES_THERE: u8 = 7;
const RELOADS: u8 = 9;

fn block(low: V, high: V) -> Vec<[V; 3]> {
    let c = |i: usize| [if i & 1 > 0 { high[0] } else { low[0] }, if i & 2 > 0 { high[1] } else { low[1] }, if i & 4 > 0 { high[2] } else { low[2] }];
    [[0, 1, 5, 4], [1, 3, 7, 5], [3, 2, 6, 7], [2, 0, 4, 6], [4, 5, 7, 6]].iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]).collect()
}

struct Set {
    files: Files,
    story: Story,
}
/// Three people with a gun each stand there. `cover`: percent; `range` of the gun.
fn set(at: [V; 3], cover: u8, range: u16, solid: &[[V; 3]]) -> Set {
    set_with(at, cover, range, 1, solid)
}
fn set_with(at: [V; 3], cover: u8, range: u16, pellets: u8, solid: &[[V; 3]]) -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let (gun, pegs) = (s.form(PEG_GUN), s.form(PEGS));
    let rat = s.placed[s.forms[s.known_form(RATS[0]).unwrap() as usize].index as usize].base;
    let kind = s.persons[s.forms[rat as usize].index as usize];
    let form = s.define(900, Kind::Person, s.persons.len());
    let (first_item, _) = s.links([gun, 1, pegs, 600]);
    s.manners.resize(s.persons.len(), Manner::default());
    s.manners.push(Manner { cover, hides_least: 20, hides_most: 20, fires_least: 20, fires_most: 20, ..Default::default() });
    s.persons.push(story::Person { form, flags: 0, body: 1, damage: 0, health: 30_000, aggression: 2, confidence: 4, first_item, items: 2, pause: 0, strikes: 0, ..kind });
    for (r, at) in RATS.iter().zip(at) {
        let i = s.forms[s.known_form(*r).unwrap() as usize].index as usize;
        (s.placed[i].base, s.placed[i].at, s.placed[i].flags) = (form, at, 0);
    }
    let w = s.weapons.iter_mut().find(|w| w.item == gun).unwrap();
    (w.range, w.spread, w.pellets) = (range, 2.0, pellets);
    if pellets > 1 {
        w.flags |= 1; // as fast as it can
        let i = s.items.iter_mut().find(|i| i.form == gun).unwrap();
        (i.seconds, i.rounds) = (0.07, 60);
    }
    let mut all = t.rooms[1].collision.triangles.clone();
    all.extend(solid);
    t.rooms[1].collision = Collision::build(&all).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}

#[derive(Default)]
struct Fight {
    seen: Seen,
    /// How far away the player was at each shot.
    shots: Vec<f32>,
    /// The longest that nobody shot for, or loaded, in seconds.
    silent: f32,
    /// Pictures of loading, and those of them in which the player saw the chest.
    loads: [i32; 2],
    /// What has burst, and what has hit the player.
    blasts: u32,
    borne: i32,
}
/// The first of them is one whose body has two weapons: something quick for who is near, and something that bursts for who is far away.
fn armed(at: [V; 3]) -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let (gun, pegs) = (s.form(PEG_GUN), s.form(PEGS));
    let old = s.forms[gun as usize].index as usize;
    let tube = s.define(901, Kind::Item, s.items.len());
    s.items.push(Item { form: tube, damage: 1, rounds: 5, seconds: 0.6, ..s.items[old] });
    let of = Weapon { flags: 4, spread: 2.0, ..*s.weapons.iter().find(|w| w.item == gun).unwrap() };
    s.weapons.retain(|w| w.item != gun);
    s.weapons.push(Weapon { least: 100, most: 350, ..of });
    s.weapons.push(Weapon { item: tube, kind: 8, range: 2000, least: 10, most: 2000, ..of });
    s.throws.push(Throw { item: tube, way: throw::BURSTS, speed: 1500, falls: 1.0, jumps: 1.0, damage: 60, radius: 120, ..Default::default() });
    let rat = s.placed[s.forms[s.known_form(RATS[0]).unwrap() as usize].index as usize].base;
    let kind = s.persons[s.forms[rat as usize].index as usize];
    let form = s.define(900, Kind::Person, s.persons.len());
    let (first_item, _) = s.links([gun, 1, tube, 1, pegs, 600]);
    s.manners.resize(s.persons.len() + 1, Manner::default());
    s.persons.push(story::Person { form, flags: 0, body: 1, damage: 0, health: 30_000, aggression: 2, confidence: 4, first_item, items: 3, pause: 0, strikes: 0, ..kind });
    for (r, at) in RATS.iter().zip(at) {
        let i = s.forms[s.known_form(*r).unwrap() as usize].index as usize;
        (s.placed[i].base, s.placed[i].at, s.placed[i].flags) = (form, at, 0);
    }
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}

/// The player stands there for so long. `held`: these cannot move from their places. `alone`: the first against the player, the others are dead.
fn fight(set: &Set, me: V, seconds: f32, held: &[(usize, V)], alone: bool) -> Fight {
    let list = errands(&[(1, tale::more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&set.files, &list, None);
    while p.step(None, PICTURE).unwrap().room == 0 {}
    p.put(me);
    let who: [Form; 3] = RATS.map(|r| set.story.known_form(r).unwrap());
    let i = set.story.known_form(id::ME).unwrap();
    if alone {
        who[1..].iter().for_each(|w| p.kill(*w));
    }
    who.iter().take(if alone { 1 } else { 3 }).for_each(|w| p.hits(*w, i, set.story.known_form(HANDS).unwrap()));
    let (mut f, mut out, mut loading) = (Fighters::new(&p, &RATS), Fight::default(), 0);
    let mut silent = 0.0;
    for _ in 0..(seconds / PICTURE) as i32 {
        p.set_value(16, 100_000.0);
        p.put(me);
        for (k, at) in held {
            p.hold(who[*k], *at);
        }
        p.step(Some(&Input::default()), PICTURE).unwrap();
        f.step(&mut p, PICTURE);
        silent += PICTURE;
        for (cue, _, mine) in p.happens() {
            if cue == FIRES_THERE && !mine {
                out.shots.push(who.iter().take(if alone { 1 } else { 3 }).filter_map(|w| p.walker(*w)).map(|(at, ..)| (at[0] - me[0]).hypot(at[1] - me[1])).fold(0.0, f32::max));
            }
            if !mine && (cue == FIRES_THERE || cue == RELOADS) {
                (out.silent, silent) = (out.silent.max(silent), 0.0);
            }
            if cue == RELOADS && !mine && alone {
                loading = (1.3 / PICTURE) as i32;
            }
        }
        if loading > 0 {
            loading -= 1;
            let (at, ..) = p.walker(who[0]).unwrap();
            let eye = [me[0], me[1], me[2] + 110.0];
            let to: V = std::array::from_fn(|k| at[k] + if k == 2 { 70.0 } else { 0.0 } - eye[k]);
            let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
            out.loads[0] += 1;
            out.loads[1] += i32::from(p.strike(eye, to.map(|v| v / far), far - 25.0, i, 0.0).0 != 1);
        }
    }
    (out.seen, out.blasts, out.borne) = (f.end(&p), p.blasts(), p.fight().borne);
    let r = &out.seen.0[1];
    println!(
        "{} shots; late {} of {}, open {:.0} of {:.0} s, near {:.1} of {:.1} s, friends {}, walls {}, hits {} of {}; loading {:?}; rays {:?}", out.shots.len(), r[LATE].bad, r[LATE].all, r[OPEN].bad, r[OPEN].all,
        r[NEAR_ONE].bad, r[NEAR_ONE].all, r[FRIEND].bad, r[WALL].bad, r[HITS].bad, r[HITS].all, out.loads, out.seen.1
    );
    // 11.38, in every fight here.
    assert!(out.seen.1[1] <= 24, "{} lines in one picture", out.seen.1[1]);
    out
}

const ME: V = [380.0, -250.0, 0.0];
const AWAY: V = [-420.0, -330.0, 0.0];

/// The measure itself: two that are held in one place are seen to be there.
#[test]
fn the_measure_sees_two_in_one_place() {
    let s = set([[-300.0, 0.0, 0.0], [-300.0, 60.0, 0.0], AWAY], 0, 3000, &[]);
    let f = fight(&s, ME, 20.0, &[(0, [-300.0, 0.0, 0.0]), (1, [-300.0, 60.0, 0.0])], false);
    let near = f.seen.0[1][NEAR_ONE];
    assert!(near.bad > 35.0 && near.bad < near.all, "{near:?}");
}

/// 11.33: no shot is begun with a friend in the way, and who cannot shoot goes to where they can.
#[test]
fn nobody_shoots_through_a_friend() {
    let (front, back) = ([-150.0, -250.0, 0.0], [-230.0, -250.0, 0.0]);
    let s = set([front, back, AWAY], 0, 3000, &[]);
    let stuck = fight(&s, ME, 20.0, &[(0, front), (1, back), (2, AWAY)], false);
    let free = fight(&s, ME, 20.0, &[(0, front), (2, AWAY)], false);
    for f in [&stuck, &free] {
        assert!(f.seen.0[1][FRIEND].all > 8.0 && f.seen.0[1][FRIEND].bad == 0.0, "{:?}", f.seen.0[1][FRIEND]);
    }
    assert!(free.shots.len() as f32 > stuck.shots.len() as f32 * 1.3, "who stands behind does not step aside: {} and {}", free.shots.len(), stuck.shots.len());
}

/// 11.33: the same with a wall that hides the chest and leaves the head to be seen.
#[test]
fn nobody_shoots_into_a_wall() {
    let at = [-150.0, -250.0, 0.0];
    let wall = block([-90.0, -300.0, 0.0], [-80.0, -200.0, 101.0]);
    let s = set([at, AWAY, AWAY], 0, 3000, &wall);
    let stuck = fight(&s, ME, 10.0, &[(0, at)], true);
    let free = fight(&s, ME, 20.0, &[], true);
    assert!(stuck.shots.len() < 3, "{} shots", stuck.shots.len());
    assert!(free.shots.len() > 5 && free.seen.0[1][WALL].bad == 0.0, "{} shots, {:?}", free.shots.len(), free.seen.0[1][WALL]);
}

/// 11.34: who shoots does not stand in one place for long, and who has cover near uses it; 11.37: and loads there.
#[test]
fn who_shoots_uses_cover() {
    let at = [-250.0, -100.0, 0.0];
    let walls = [block([-200.0, -200.0, 0.0], [-185.0, -90.0, 150.0]), block([-200.0, 40.0, 0.0], [-185.0, 150.0, 150.0])].concat();
    let of = |cover: u8, solid: &[[V; 3]]| {
        let s = set([at, AWAY, AWAY], cover, 3000, solid);
        let all: Vec<Fight> = [-250.0, -150.0, -50.0, 50.0].iter().map(|y| fight(&s, [380.0, *y, 0.0], 60.0, &[], true)).collect();
        let sum = |f: &dyn Fn(&Fight) -> f32| all.iter().map(f).sum::<f32>();
        let open = |f: &Fight| f.seen.0[1][OPEN];
        println!("{cover}% cover, {} walls:", solid.len() / 10);
        (sum(&|f| open(f).bad) / sum(&|f| open(f).all), sum(&|f| f.loads[1] as f32) / sum(&|f| f.loads[0] as f32), all.iter().map(|f| open(f).worst).fold(0.0, f32::max), sum(&|f| f.shots.len() as f32))
    };
    let (bare, with, never) = (of(100, &[]), of(100, &walls), of(0, &walls));
    println!("share in the open, of it while loading, the longest, shots:\n{bare:.2?} without walls, {with:.2?} with them, {never:.2?} who does not use them");
    assert!(bare.2 < 8.0 && bare.0 < 0.7, "stands there");
    assert!(with.0 < 0.5 && with.0 < bare.0 - 0.05 && with.3 > 60.0, "does not use the walls, or does not shoot");
    assert!(with.1 < 0.5 && never.1 > with.1 + 0.2, "loads in the open");
}

/// 11.43: a weapon of the body is chosen by how far away the enemy is; 11.44: what its shots burst on hurts who is near, and it is spared when that is a friend.
#[test]
fn what_bursts_is_for_who_is_far_away() {
    let s = armed([AWAY; 3]);
    let far = fight(&s, ME, 20.0, &[(0, AWAY)], true);
    let near = fight(&s, ME, 20.0, &[(0, [130.0, -250.0, 0.0])], true);
    let within = fight(&s, ME, 20.0, &[(0, [265.0, -250.0, 0.0])], true);
    println!("{} shots, {} burst, {} hits from afar; {} shots, {} burst from near; {}, {} within the blast", far.shots.len(), far.blasts, far.borne, near.shots.len(), near.blasts, within.shots.len(), within.blasts);
    assert!(far.shots.len() > 5 && far.blasts as usize + 1 >= far.shots.len(), "{} of {} shots burst", far.blasts, far.shots.len());
    assert!(far.borne > 3 && far.borne as u32 <= far.blasts, "{} hits of {}", far.borne, far.blasts);
    assert!(near.blasts > 0 && (near.blasts as usize) < near.shots.len(), "no turns: {} shots, {} burst", near.shots.len(), near.blasts);
    assert!(within.shots.len() > 5 && within.blasts == 0, "{} shots, {} burst", within.shots.len(), within.blasts);
    let beside = fight(&s, ME, 20.0, &[(0, AWAY), (1, [ME[0], ME[1] + 60.0, 0.0]), (2, [ME[0], ME[1] - 60.0, 0.0])], false);
    assert_eq!(beside.blasts, 0, "friends stand there");
}

/// 11.35: three that begin in one place do not stay there.
#[test]
fn three_do_not_stand_in_a_heap() {
    let s = set([[-300.0, 0.0, 0.0], [-300.0, 50.0, 0.0], [-340.0, 20.0, 0.0]], 0, 3000, &[]);
    let near = fight(&s, ME, 60.0, &[], false).seen.0[1][NEAR_ONE];
    assert!(near.bad < near.all * 0.15, "{near:?}");
}

/// 11.38: three with twelve pellets in each shot do not all fire in one picture (`fight` asks for it).
#[test]
fn the_lines_of_a_picture_are_counted() {
    let s = set_with([[-300.0, 0.0, 0.0], [-300.0, 250.0, 0.0], [-340.0, -220.0, 0.0]], 0, 3000, 12, &[]);
    let f = fight(&s, ME, 90.0, &[], false);
    assert!(f.shots.len() > 60 && f.seen.1[1] >= 13, "{} shots, {:?}", f.shots.len(), f.seen.1);
}

/// 11.36: who comes nearer shoots on the way.
#[test]
fn who_comes_shoots_on_the_way() {
    // They stop at 80% of 1000.
    let far = [[-450.0, 100.0, 0.0], [-450.0, 250.0, 0.0], [-450.0, -50.0, 0.0]];
    let (mut early, mut all) = (0, 0);
    let s = set(far, 0, 1000, &[]);
    for y in [-300.0, -100.0, 100.0] {
        let f = fight(&s, [440.0, y, 0.0], 12.0, &[], true);
        early += f.shots.iter().filter(|far| **far > 810.0).count();
        all += f.shots.len();
    }
    println!("{early} of {all} from farther than they stop");
    assert!(early > 2 && all > early);
}

/// 11.41: who is on the way aside or behind something, and has not shot for a while, stops for a shot when the line is free.
#[test]
fn the_way_to_a_place_does_not_keep_the_gun_silent() {
    // Held in one place, so that no way ever ends: in the yard all of them are short.
    let walls = [block([-240.0, 180.0, 0.0], [-225.0, 300.0, 150.0]), block([-240.0, -420.0, 0.0], [-225.0, -330.0, 150.0])].concat();
    let at = [-330.0, -80.0, 0.0];
    for cover in [0, 100] {
        let s = set([at, AWAY, AWAY], cover, 3000, &walls);
        let (mut silent, mut shots) = (0.0f32, 0);
        for y in [-300.0, -200.0, -100.0, 0.0, 100.0, 200.0] {
            let f = fight(&s, [440.0, y, 0.0], 40.0, &[(0, at)], true);
            (silent, shots) = (silent.max(f.silent), shots + f.shots.len());
        }
        println!("{cover}% cover: {shots} shots, {silent:.1} s without one at most");
        assert!(shots > 60 && silent < 3.2);
    }
}

/// 11.42: whose head alone can be hit over a wall is shot at there.
#[test]
fn over_a_wall_the_head_is_the_aim() {
    let at = [-150.0, -250.0, 0.0];
    let of = |high: f32| {
        let s = set([at, AWAY, AWAY], 0, 3000, &block([330.0, -330.0, 0.0], [340.0, -170.0, high]));
        let f = fight(&s, ME, 20.0, &[(0, at)], true);
        println!("a wall of {high}: {} shots, {:?}", f.shots.len(), f.seen.0[1][WALL]);
        assert_eq!(f.seen.0[1][WALL].bad, 0.0);
        f.shots.len()
    };
    let (low, middle, high) = (of(40.0), of(92.0), of(200.0));
    assert!(low > 5 && middle > 5 && high == 0, "{low}, {middle} and {high} shots");
}
