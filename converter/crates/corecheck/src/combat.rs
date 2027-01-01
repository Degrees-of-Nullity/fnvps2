//! Tests of the fight, on the demo's own workshop.

use super::*;

const LIMBS: usize = 12;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Figure {
    feet: [f32; 3],
    health: f32,
    doing: i32,
    limbs: [[f32; 3]; LIMBS],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct State {
    me: [f32; 3],
    health: f32,
    down: f32,
    rounds: i32,
    wave: i32,
    broken: i32,
    shots: i32,
    hits: i32,
    standing: i32,
    reached: i32,
    puffs: i32,
    pellets: i32,
    fighters: [Figure; 4],
}
#[repr(C)]
#[derive(Default)]
struct Hit {
    distance: f32,
    normal: [f32; 3],
}
enum Fight {}
extern "C" {
    fn core_model_check(m: *const Block, size: u32) -> *const c_char;
    fn core_ray(room: *const Block, from: *const f32, dir: *const f32, reach: f32, hit: *mut Hit) -> bool;
    fn core_glow(room: *const Block, at: *const f32, color: *mut f32);
    fn core_fight(room: *const Block, count: i32, random: u32, safe: bool) -> *mut Fight;
    fn core_fight_end(f: *mut Fight);
    fn core_fight_step(f: *mut Fight, bot: bool, dt: f32);
    fn core_fight_state(f: *const Fight, s: *mut State);
}

fn workshop() -> Loaded {
    let room = Loaded::new(&roomtool::pottery::build(9).write());
    room.check().unwrap();
    room
}

/// Runs a fight and checks what must always hold.
fn fight(room: &Loaded, seed: u32, safe: bool, bot: bool, seconds: f32) -> Vec<State> {
    let f = unsafe { core_fight(room.0.as_ptr(), 4, seed, safe) };
    let mut r = Random(seed);
    let mut all = vec![];
    let mut time = 0.0;
    while time < seconds {
        let dt = if r.next() % 16 == 0 { 0.1 } else { DT };
        time += dt;
        let mut s = State::default();
        unsafe {
            core_fight_step(f, bot, dt);
            core_fight_state(f, &mut s);
        }
        let inside = |p: &[f32; 3], slack: f32| p[0].abs() <= 420.0 + slack && p[1].abs() <= 300.0 + slack && p[2] >= -slack && p[2] <= 340.0 + slack;
        assert!(inside(&s.me, 0.0) && (0.0..=100.0).contains(&s.health) && (0..=8).contains(&s.rounds), "{s:?}");
        for g in &s.fighters {
            assert!(inside(&g.feet, 0.0) && g.feet[2] < 45.0, "seed {seed} at {time}: {g:?}");
            assert!(g.limbs.iter().all(|l| inside(l, 24.0)), "seed {seed} at {time}: {g:?}");
        }
        all.push(s);
    }
    unsafe { core_fight_end(f) };
    all
}

#[test]
fn rays_agree_with_every_triangle() {
    let made = roomtool::pottery::build(6);
    let room = Loaded::new(&made.write());
    let mut r = Random(99);
    let mut hits = 0;
    for _ in 0..3000 {
        let from = [r.unit() * 900.0 - 450.0, r.unit() * 700.0 - 350.0, r.unit() * 330.0];
        let mut d = [r.unit() - 0.5, r.unit() - 0.5, (r.unit() - 0.5) * 0.7];
        if r.next() % 8 == 0 {
            d[(r.next() % 2) as usize] = 0.0;
        }
        let l = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let d = d.map(|v| v / l);
        let reach = 50.0 + r.unit() * 900.0;
        let mut hit = Hit::default();
        let found = unsafe { core_ray(room.0.as_ptr(), from.as_ptr(), d.as_ptr(), reach, &mut hit) };
        let near = made.collision.triangles.iter().filter_map(|t| cross(from, d, t)).fold(f32::MAX, f32::min);
        if (near - reach).abs() < 0.01 {
            continue;
        }
        assert_eq!(found, near < reach, "{from:?} {d:?} {reach} {near} {}", hit.distance);
        if found {
            hits += 1;
            assert!((hit.distance - near).abs() < 0.05, "{} {near}", hit.distance);
            assert!((0..3).map(|i| hit.normal[i] * d[i]).sum::<f32>() <= 0.0);
        }
    }
    assert!(hits > 1000);
}

fn cross(from: [f32; 3], d: [f32; 3], t: &Tri) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from);
    let x = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (u, v, w, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(from, t[0]), d.map(f64::from));
    let p = x(d, v);
    let det = dot(u, p);
    if det.abs() < 1e-6 {
        return None;
    }
    let (a, q) = (dot(w, p) / det, x(w, u));
    let b = dot(d, q) / det;
    let far = dot(v, q) / det;
    (a >= -1e-4 && b >= -1e-4 && a + b <= 1.0001 && far >= 0.0).then_some(far as f32)
}

#[test]
fn figures_reach_a_player_who_stands_still() {
    let room = workshop();
    for seed in [1, 2, 3] {
        let all = fight(&room, seed, false, false, 30.0);
        assert!(all[0].reached > 120, "only {} squares can be reached", all[0].reached);
        assert!(all.iter().any(|s| s.down > 0.0), "seed {seed}: the player was never beaten, health {}", all.last().unwrap().health);
        assert!(all.iter().any(|s| s.pellets > 0));
        // Beaten, the fight starts again.
        let beaten = all.iter().position(|s| s.down > 0.0).unwrap();
        assert!(all[beaten..].iter().any(|s| s.down == 0.0 && s.health == 100.0 && s.wave == 1));
        println!("seed {seed}: beaten after {beaten} frames, {} squares", all[0].reached);
    }
}

#[test]
fn a_fight_goes_on_through_waves() {
    let room = workshop();
    let mut waves = 0;
    for seed in [11, 12, 13] {
        let all = fight(&room, seed, true, true, 120.0);
        let last = all.last().unwrap();
        println!("seed {seed}: {} waves, {} broken, {} shots, {} hits, most puffs {}, most pellets {}", last.wave, last.broken, last.shots, last.hits,
            all.iter().map(|s| s.puffs).max().unwrap(), all.iter().map(|s| s.pellets).max().unwrap());
        assert!(last.broken >= 4 && last.hits * 4 > last.shots, "{last:?}");
        waves += last.wave;
    }
    assert!(waves >= 6, "{waves}");
}

#[test]
fn the_same_start_gives_the_same_fight() {
    let room = workshop();
    let a = fight(&room, 5, false, true, 20.0);
    assert_eq!(a, fight(&room, 5, false, true, 20.0));
    assert!(a != fight(&room, 6, false, true, 20.0));
}

#[test]
fn light_follows_the_room() {
    let room = workshop();
    let at = |x: f32, y: f32| {
        let mut c = [0.0; 3];
        unsafe { core_glow(room.0.as_ptr(), [x, y, 0.0].as_ptr(), c.as_mut_ptr()) };
        c
    };
    let (kiln, far) = (at(200.0, 0.0), at(-400.0, 280.0));
    assert!(kiln[0] > kiln[2] * 1.3 && kiln[0] > far[0], "{kiln:?} {far:?}");
    assert!(at(-9999.0, 9999.0).iter().all(|c| (0.1..2.0).contains(c)));
}

#[test]
fn the_models_file_is_accepted_and_damage_is_not() {
    let d = roomtool::figures::build();
    let check = |d: &[u8]| {
        let l = Loaded::new(d);
        unsafe { core_model_check(l.0.as_ptr(), l.1).is_null() }
    };
    assert!(check(&d));
    assert!(!check(&d[..d.len() - 16]) && !check(&d[..40]));
    for at in (0..40).step_by(4) {
        let mut bad = d.clone();
        bad[at + 3] = 0x7f;
        assert!(!check(&bad), "byte {at}");
    }
}
