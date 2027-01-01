//! Walks through room files with the engine's own movement code. No room is stored here, so:
//! `ROOMS="a.room;b.room" cargo test --release -p corecheck --test walk -- --ignored --nocapture`

use corecheck as _; // brings the engine's code along
use room::Room;
use std::collections::HashSet;
use std::ffi::{c_char, CStr};

const RADIUS: f32 = 18.0;
const DT: f32 = 1.0 / 30.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Player {
    feet: [f32; 3],
    yaw: f32,
    pitch: f32,
    fall: f32,
    eye_lag: f32,
    grounded: bool,
    low: bool,
    sinks: f32,
    drop: f32,
    landed: f32,
    spared: bool,
}
#[repr(C)]
struct Wish {
    ahead: f32,
    right: f32,
    turn_right: f32,
    up: f32,
}
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

extern "C" {
    fn core_room_check(room: *const Block, size: u32) -> *const c_char;
    fn core_place(p: *mut Player, room: *const Block);
    fn core_move(p: *mut Player, room: *const Block, wish: *const Wish, dt: f32);
}

/// Several walks from the start, each choosing a new direction now and then. Returns the open edges: places where one more
/// step would lead to where nothing at all is below. The engine does not take that step, but the room lacks a wall there.
fn walk(name: &str, file: &[u8]) -> Result<Vec<[f32; 3]>, String> {
    let room = Room::read(file)?;
    let mut memory = vec![Block([0; 16]); file.len() / 16 + 1];
    unsafe { std::ptr::copy_nonoverlapping(file.as_ptr(), memory.as_mut_ptr().cast(), file.len()) };
    let at = memory.as_ptr();
    let problem = unsafe { core_room_check(at, file.len() as u32) };
    if !problem.is_null() {
        return Err(unsafe { CStr::from_ptr(problem) }.to_string_lossy().into());
    }
    let bound = |k: usize, f: fn(f32, f32) -> f32| room.collision.triangles.iter().flatten().map(|p| p[k]).reduce(f).unwrap_or(0.0);
    let (low, high): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| bound(k, f32::min)), std::array::from_fn(|k| bound(k, f32::max)));
    let mut seed = 12345u32;
    let mut unit = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / 16_777_216.0
    };
    let (mut seen, mut lost, mut air, mut longest_air) = (HashSet::new(), vec![], 0, 0);
    let (mut outside, mut deepest) = (None, f32::MAX);
    let mut edges: Vec<[f32; 3]> = vec![];
    // What a set leaves out although it is seen, and how often there was no set for the place.
    let (mut unknown, mut shares) = (0, vec![]);
    let mut last_set = None;
    for _ in 0..10 {
        let mut p = Player::default();
        unsafe { core_place(&mut p, at) };
        let mut wish = Wish { ahead: 1.0, right: 0.0, turn_right: 0.0, up: 0.0 };
        let mut trail: Vec<Player> = vec![];
        let mut stood = p.feet; // where the ground was last below: a hole is there, not where the fall ends
        for frame in 0..3000 {
            if frame % 40 == 39 {
                wish = Wish { ahead: unit() * 1.4 - 0.4, right: unit() * 1.2 - 0.6, turn_right: unit() * 1.6 - 0.8, up: 0.0 };
            }
            let before = p;
            trail.push(p);
            if p.grounded {
                stood = p.feet;
            }
            unsafe { core_move(&mut p, at, &wish, if frame % 9 == 0 { 0.1 } else { DT }) };
            air = if p.grounded { 0 } else { air + 1 };
            longest_air = longest_air.max(air);
            deepest = deepest.min(p.feet[2]);
            // The engine puts whoever falls out back at the start.
            if (0..3).map(|k| (p.feet[k] - before.feet[k]).powi(2)).sum::<f32>().sqrt() > 60.0 && !before.grounded && p.grounded && before.feet[2] < low[2] {
                lost.push(stood);
                if std::env::var("TRAIL").is_ok() {
                    let last = trail.iter().rposition(|p| p.feet == stood).unwrap_or(0);
                    for (i, p) in trail.iter().enumerate().skip(last.saturating_sub(14)).take(22) {
                        println!("    {i} {:8.2} {:8.2} {:8.2} {} fall {:.0} yaw {:.2}", p.feet[0], p.feet[1], p.feet[2], if p.grounded { "on" } else { "in the air" }, p.fall, p.yaw);
                    }
                }
            }
            if p.grounded && (0..2).any(|k| p.feet[k] < low[k] - RADIUS || p.feet[k] > high[k] + RADIUS) {
                outside.get_or_insert(p.feet);
            }
            let (gone, wished) = ((p.feet[0] - before.feet[0]).hypot(p.feet[1] - before.feet[1]), wish.ahead.hypot(wish.right));
            if p.grounded && gone < wished.min(1.0) * 1.5 && !edges.iter().any(|e| (0..3).all(|k| (e[k] - p.feet[k]).abs() < 60.0)) {
                // Stopped by a wall, one is still over the floor half a body farther on.
                let (s, c) = p.yaw.sin_cos();
                let way = [c * wish.ahead + s * wish.right, s * wish.ahead - c * wish.right].map(|v| v / wished * RADIUS * 0.5);
                let mut ghost = Player { feet: [p.feet[0] + way[0], p.feet[1] + way[1], p.feet[2]], grounded: false, ..p };
                let none = Wish { ahead: 0.0, right: 0.0, turn_right: 0.0, up: 0.0 };
                for _ in 0..40 {
                    unsafe { core_move(&mut ghost, at, &none, DT) };
                    if ghost.grounded || ghost.feet[2] < low[2] {
                        break;
                    }
                }
                if !ghost.grounded && ghost.feet[2] < low[2] {
                    edges.push(p.feet);
                }
            }
            if let Some(v) = &room.visible {
                let own = v.at(p.feet);
                last_set = own.or(last_set); // as the engine does
                if frame % 61 == 0 {
                    unknown += usize::from(own.is_none());
                    let real = room::visible::weigh(&room, [p.feet[0], p.feet[1], p.feet[2] + 114.0]);
                    if let Some(set) = last_set {
                        let gone: u32 = real.iter().enumerate().filter(|(b, _)| set[b / 8] >> (b % 8) & 1 == 0).map(|b| b.1).sum();
                        shares.push((100.0 * f64::from(gone) / f64::from(real.iter().sum::<u32>().max(1)), p.feet));
                    }
                }
            }
            seen.insert(p.feet.map(|v| (v / 60.0).floor() as i32));
        }
    }
    println!(
        "{name}: {} x {} x {} units, {} squares seen, lowest {:.0} (floor {:.0}), longest in the air {longest_air} frames, fell out {} times, {} open edges",
        (high[0] - low[0]) as i32, (high[1] - low[1]) as i32, (high[2] - low[2]) as i32, seen.len(), deepest, low[2], lost.len(), edges.len()
    );
    // Falls that start within two steps of each other are one hole.
    let mut holes: Vec<([f32; 3], usize)> = vec![];
    for p in &lost {
        match holes.iter_mut().find(|h| (0..3).all(|k| (h.0[k] - p[k]).abs() < 120.0)) {
            Some(h) => h.1 += 1,
            None => holes.push((*p, 1)),
        }
    }
    for (p, times) in &holes {
        println!("  a hole near {:.0} {:.0} {:.0}, {times} falls", p[0], p[1], p[2]);
    }
    if !shares.is_empty() {
        shares.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (n, at) = (shares.len(), |p: usize| shares[(shares.len() - 1) * p / 100].0);
        let mean = shares.iter().map(|s| s.0).sum::<f64>() / n as f64;
        println!("  {n} looks, {unknown} without a set; of the picture around is left out: mean {mean:.4}%, 99% {:.3}%, most {:.3}% at {:?}", at(99), at(100), shares[n - 1].1);
        if mean > 0.05 || at(100) > 5.0 {
            return Err("the visible sets leave out too much".into());
        }
    }
    if let Some(p) = lost.first() {
        return Err(format!("fell out near {p:?}"));
    }
    match outside {
        Some(p) => Err(format!("got outside at {p:?}")),
        None if seen.len() < 4 => Err("stuck at the start".into()),
        None => Ok(edges),
    }
}

#[test]
#[ignore = "needs ROOMS, a list of room files separated by semicolons"]
fn rooms_hold_the_player() {
    let list = std::env::var("ROOMS").expect("ROOMS is not set");
    let failed: Vec<String> = list
        .split(';')
        .filter(|f| !f.is_empty())
        .filter_map(|f| walk(f, &std::fs::read(f).unwrap_or_else(|e| panic!("{f}: {e}"))).err().map(|e| format!("{f}: {e}")))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn a_room_without_walls_is_noticed() {
    let floor = [[[-200.0, -200.0, 0.0], [200.0, -200.0, 0.0], [200.0, 200.0, 0.0]], [[-200.0, -200.0, 0.0], [200.0, 200.0, 0.0], [-200.0, 200.0, 0.0]]];
    let room = Room::build([0.0; 3], 0.0, vec![], &[], room::Collision::build(&floor).unwrap());
    assert!(walk("floor", &room.write()).unwrap().len() > 3);
}

#[test]
fn the_pottery_holds_the_player() {
    assert!(walk("pottery", &roomtool::pottery::build(8).write()).unwrap().is_empty());
}
