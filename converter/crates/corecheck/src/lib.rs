//! Tests of runtime/core, the part of the engine that also compiles on the PC.
#![cfg(test)]

mod combat;

use room::{Collision, Room};
use std::ffi::{c_char, CStr};

type Tri = [[f32; 3]; 3];
const RADIUS: f32 = 18.0;
const STEP: f32 = 34.0;
const HEIGHT: f32 = 124.0;
const DT: f32 = 1.0 / 30.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
#[derive(Clone, Copy, Default)]
struct Wish {
    ahead: f32,
    right: f32,
    turn_right: f32,
    up: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Vertex {
    position: [f32; 3],
    uv: [f32; 2],
    color: [u8; 4],
}
#[repr(C)]
struct Plane {
    n: [f32; 3],
    d: f32,
}

extern "C" {
    fn core_room_check(room: *const Block, size: u32) -> *const c_char;
    fn core_clip(input: *const Vertex, planes: *const Plane, count: i32, out: *mut Vertex) -> i32;
    fn core_place(p: *mut Player, room: *const Block);
    fn core_move(p: *mut Player, room: *const Block, wish: *const Wish, dt: f32);
    fn core_jump(p: *mut Player);
    fn core_eye(p: *const Player, eye: *mut f32);
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

/// A room file in aligned memory.
struct Loaded(Vec<Block>, u32);

impl Loaded {
    fn new(d: &[u8]) -> Loaded {
        let mut v = vec![Block([0; 16]); d.len() / 16 + 6];
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), v.as_mut_ptr().cast(), d.len()) };
        Loaded(v, d.len() as u32)
    }
    fn check(&self) -> Result<(), String> {
        let m = unsafe { core_room_check(self.0.as_ptr(), self.1) };
        if m.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(m) }.to_str().unwrap().into()) }
    }
    fn place(&self) -> Player {
        let mut p = Player::default();
        unsafe { core_place(&mut p, self.0.as_ptr()) };
        p
    }
    fn go(&self, p: &mut Player, wish: Wish, dt: f32) {
        unsafe { core_move(p, self.0.as_ptr(), &wish, dt) };
    }
}

fn load(spawn: [f32; 3], yaw: f32, solid: &[Tri]) -> Loaded {
    let l = Loaded::new(&Room::build(spawn, yaw, vec![], &[], Collision::build(solid).unwrap()).write());
    l.check().unwrap();
    l
}

const AHEAD: Wish = Wish { ahead: 1.0, right: 0.0, turn_right: 0.0, up: 0.0 };

fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> [Tri; 2] {
    [[a, b, c], [a, c, d]]
}
fn floor() -> Vec<Tri> {
    quad([-1000.0, -1000.0, 0.0], [1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0], [-1000.0, 1000.0, 0.0]).to_vec()
}
fn block(l: [f32; 3], h: [f32; 3]) -> Vec<Tri> {
    let p = |i: usize| [if i & 1 == 0 { l[0] } else { h[0] }, if i & 2 == 0 { l[1] } else { h[1] }, if i & 4 == 0 { l[2] } else { h[2] }];
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|q| quad(p(q[0]), p(q[1]), p(q[2]), p(q[3]))).collect()
}
fn with_floor(more: Vec<Tri>) -> Vec<Tri> {
    [floor(), more].concat()
}

/// Distance from the body's axis to a triangle's part between the step and the head.
fn distance(t: &Tri, feet: [f32; 3]) -> f32 {
    let (low, high) = (feet[2] + STEP + 0.1, feet[2] + HEIGHT - 0.1);
    let mut poly = t.to_vec();
    for (sign, limit) in [(1.0, low), (-1.0, -high)] {
        let mut out = vec![];
        for (i, a) in poly.iter().enumerate() {
            let b = poly[(i + 1) % poly.len()];
            let (da, db) = (sign * a[2] - limit, sign * b[2] - limit);
            if da >= 0.0 {
                out.push(*a);
            }
            if da * db < 0.0 {
                out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * da / (da - db)));
            }
        }
        poly = out;
    }
    let mut best = f32::MAX;
    let mut signs = [true; 2];
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (ax, ay, ex, ey) = (feet[0] - a[0], feet[1] - a[1], b[0] - a[0], b[1] - a[1]);
        let k = ((ax * ex + ay * ey) / (ex * ex + ey * ey).max(1e-9)).clamp(0.0, 1.0);
        best = best.min((ax - ex * k).hypot(ay - ey * k));
        let turn = ex * ay - ey * ax;
        signs = [signs[0] && turn > 0.0, signs[1] && turn < 0.0];
    }
    if poly.len() > 2 && (signs[0] || signs[1]) { 0.0 } else { best }
}

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

#[test]
fn directions_speed_and_view() {
    let room = load([0.0; 3], 0.0, &floor());
    let mut p = room.place();
    assert!(p.grounded);
    room.go(&mut p, AHEAD, DT);
    assert!((p.feet[0] - 230.0 * DT).abs() < 1e-3 && p.feet[1].abs() < 1e-3, "{p:?}");
    let mut p = room.place();
    room.go(&mut p, Wish { right: 1.0, ..Default::default() }, DT);
    assert!((p.feet[1] + 230.0 * DT).abs() < 1e-3 && p.feet[0].abs() < 1e-3, "{p:?}");
    let mut p = room.place();
    room.go(&mut p, Wish { ahead: 1.0, right: 1.0, ..Default::default() }, 9.0);
    assert!((p.feet[0].hypot(p.feet[1]) - 23.0).abs() < 1e-2, "{p:?}");
    for _ in 0..60 {
        room.go(&mut p, Wish { turn_right: 0.1, up: 1.0, ..Default::default() }, DT);
    }
    assert!(p.yaw < 0.0 && p.pitch == 1.3, "{p:?}");
    let mut eye = [0.0; 3];
    unsafe { core_eye(&p, eye.as_mut_ptr()) };
    assert_eq!(eye, [p.feet[0], p.feet[1], 114.0]);
}

#[test]
fn walls_stop_at_the_radius() {
    let room = load([0.0; 3], 0.0, &with_floor(block([100.0, -500.0, 0.0], [120.0, 500.0, 200.0])));
    for dt in [DT, 0.1] {
        for right in [0.0, 0.5] {
            let mut p = room.place();
            for _ in 0..30 {
                room.go(&mut p, Wish { right, ..AHEAD }, dt);
            }
            assert!((p.feet[0] - (100.0 - RADIUS)).abs() < 0.1, "{p:?}");
            assert!(right == 0.0 || p.feet[1] < -80.0, "does not slide: {p:?}");
        }
    }
}

#[test]
fn thin_walls_cannot_be_crossed() {
    // One sheet on each side of the start, some turned over.
    let s = 80.0;
    let c = [[-s, -s], [s, -s], [s, s], [-s, s]];
    let mut solid = floor();
    for i in 0..4 {
        let (mut a, mut b) = (c[i], c[(i + 1) % 4]);
        if i % 2 == 0 {
            std::mem::swap(&mut a, &mut b);
        }
        solid.extend(quad([a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 150.0], [a[0], a[1], 150.0]));
    }
    for degrees in 0..360 {
        let room = load([0.0; 3], (degrees as f32).to_radians(), &solid);
        for dt in [DT, 0.1] {
            let mut p = room.place();
            for _ in 0..100 {
                room.go(&mut p, AHEAD, dt);
                assert!(p.feet[0].abs().max(p.feet[1].abs()) <= s - RADIUS + 0.1, "{degrees} {dt} {p:?}");
            }
        }
    }
}

#[test]
fn low_steps_are_climbed_and_high_ones_are_not() {
    for (height, climbed) in [(30.0, true), (34.0, true), (40.0, false)] {
        let room = load([0.0; 3], 0.0, &with_floor(block([100.0, -500.0, 0.0], [600.0, 500.0, height])));
        for dt in [DT, 0.1] {
            let mut p = room.place();
            let (mut eye, mut jump) = ([0.0; 3], 0.0f32);
            let mut last = 114.0;
            for _ in 0..(2.0 / dt) as u32 {
                room.go(&mut p, AHEAD, dt);
                assert!(p.grounded);
                unsafe { core_eye(&p, eye.as_mut_ptr()) };
                jump = jump.max((eye[2] - last).abs());
                last = eye[2];
            }
            if climbed {
                assert!(p.feet[0] > 300.0 && p.feet[2] == height, "{height}: {p:?}");
                assert!((eye[2] - 114.0 - height).abs() < 0.1);
                assert!(dt > DT || jump < height * 0.35, "the eye jumps {jump}");
            } else {
                assert!((p.feet[0] - (100.0 - RADIUS)).abs() < 0.1 && p.feet[2] == 0.0, "{height}: {p:?}");
            }
        }
    }
}

#[test]
fn ramps_are_walked_up_and_down() {
    let rise = 300.0 * 30f32.to_radians().tan();
    let mut solid = floor();
    solid.extend(quad([100.0, -200.0, 0.0], [400.0, -200.0, rise], [400.0, 200.0, rise], [100.0, 200.0, 0.0]));
    solid.extend(quad([400.0, -200.0, rise], [700.0, -200.0, 0.0], [700.0, 200.0, 0.0], [400.0, 200.0, rise]));
    let room = load([0.0; 3], 0.0, &solid);
    for dt in [DT, 0.1] {
        let (mut p, mut top) = (room.place(), 0.0f32);
        for _ in 0..(3.5 / dt) as u32 {
            room.go(&mut p, AHEAD, dt);
            assert!(p.grounded, "{p:?}");
            top = top.max(p.feet[2]);
        }
        assert!(p.feet[0] > 750.0 && p.feet[2] == 0.0 && top > rise - 8.0, "{top} {p:?}");
    }
}

#[test]
fn falls_land_and_the_lost_return() {
    for dt in [DT, 0.1] {
        let room = load([0.0, 0.0, 900.0], 0.0, &with_floor(quad([-50.0, -50.0, -5.0], [50.0, -50.0, -5.0], [50.0, 50.0, -5.0], [-50.0, 50.0, -5.0]).to_vec()));
        let mut p = room.place();
        assert!(!p.grounded);
        let mut frames = 0;
        while !p.grounded {
            room.go(&mut p, Wish::default(), dt);
            assert!(p.feet[2] >= 0.0 && frames < 60, "{p:?}");
            frames += 1;
        }
        assert_eq!((p.feet[2], p.fall), (0.0, 0.0));
        // The real time is sqrt(2 * 900 / 686.7) = 1.62 s.
        assert!((frames as f32 * dt - 1.62).abs() < 0.1, "{frames}");
    }
    let room = load([0.0; 3], 0.0, &quad([-50.0, -50.0, 0.0], [50.0, -50.0, 0.0], [50.0, 50.0, 0.0], [-50.0, 50.0, 0.0]));
    // Nobody walks off the edge of the world.
    let mut p = room.place();
    for _ in 0..90 {
        room.go(&mut p, AHEAD, DT);
    }
    assert!(p.grounded && p.feet[2] == 0.0 && p.feet[0] > 50.0 && p.feet[0] <= 59.1, "{p:?}");
    // Who is out there all the same falls, and comes back to the start.
    p.feet[0] = 80.0;
    let mut lowest = 0.0f32;
    for _ in 0..90 {
        room.go(&mut p, Wish::default(), DT);
        lowest = lowest.min(p.feet[2]);
    }
    assert!(lowest < -800.0 && p.grounded && p.feet == [0.0; 3], "{lowest} {p:?}");
}

/// A land may lie far below the place where it begins: who walks or falls there is not lost.
#[test]
fn a_valley_far_below_the_start_is_not_a_fall_out_of_the_world() {
    // A slope 40 degrees steep, from the start 2,500 units down to a plain.
    let slope = quad([200.0, -400.0, 0.0], [3200.0, -400.0, -2500.0], [3200.0, 400.0, -2500.0], [200.0, 400.0, 0.0]);
    let plain = quad([3200.0, -400.0, -2500.0], [6000.0, -400.0, -2500.0], [6000.0, 400.0, -2500.0], [3200.0, 400.0, -2500.0]);
    let room = load([0.0; 3], 0.0, &with_floor([slope, plain].concat()));
    let mut p = room.place();
    for i in 0..1500 {
        let before = p.feet;
        room.go(&mut p, Wish { ahead: 1.0, ..Wish::default() }, 1.0 / 30.0);
        assert!(p.feet[0] >= before[0] - 0.1, "step {i}: from {before:?} to {:?}", p.feet);
    }
    assert!((p.feet[2] + 2500.0).abs() < 0.1, "{:?}", p.feet);
    // Falling, too.
    p.feet = [4000.0, 0.0, -1200.0];
    for _ in 0..90 {
        room.go(&mut p, Wish::default(), 1.0 / 30.0);
    }
    assert_eq!(p.feet, [4000.0, 0.0, -2500.0]);
}

/// How high the feet come, and after how long they stand again.
fn jump(room: &Loaded, p: &mut Player, wish: Wish, dt: f32) -> (f32, f32) {
    let (mut top, mut time) = (p.feet[2], 0.0);
    unsafe { core_jump(p) };
    for _ in 0..200 {
        if p.grounded {
            break;
        }
        unsafe { core_jump(p) }; // nobody jumps from the air
        room.go(p, wish, dt);
        top = top.max(p.feet[2]);
        time += dt;
    }
    (top, time)
}

#[test]
fn a_jump_is_as_high_as_in_the_game() {
    let room = load([0.0; 3], 0.0, &floor());
    for dt in [1.0 / 60.0, DT, 0.1] {
        let mut p = room.place();
        let (top, time) = jump(&room, &mut p, AHEAD, dt);
        // Seen at every step only, and the highest place lies between two.
        assert!(top <= 61.61 && top > 61.6 - 686.7 * dt * dt / 8.0 - 0.01 && p.grounded && p.feet[2] == 0.0, "{top} in steps of {dt}: {p:?}");
        assert!((time - 0.847).abs() <= dt && (p.feet[0] - 230.0 * time).abs() < 0.1, "{time} s, {p:?}");
    }
}

#[test]
fn a_jump_leaves_a_hollow() {
    let around = |high: f32| {
        let mut all = floor();
        for (l, h) in [([-950.0, -950.0], [-60.0, 950.0]), ([60.0, -950.0], [950.0, 950.0]), ([-60.0, -950.0], [60.0, -60.0]), ([-60.0, 60.0], [60.0, 950.0])] {
            all.extend(block([l[0], l[1], 0.0], [h[0], h[1], high]));
        }
        load([0.0; 3], 0.0, &all)
    };
    for (high, out) in [(30.0, true), (60.0, true), (90.0, true), (100.0, false)] {
        let room = around(high);
        let mut p = room.place();
        for _ in 0..40 {
            room.go(&mut p, AHEAD, DT);
        }
        assert_eq!(p.feet[2] == high, high < STEP, "{high} deep, without a jump: {p:?}");
        for _ in 0..3 {
            jump(&room, &mut p, AHEAD, DT);
        }
        assert_eq!((p.grounded, p.feet[2] == high), (true, out), "{high} deep: {p:?}");
    }
}

#[test]
fn a_step_on_the_way_does_not_end_a_jump() {
    let room = load([0.0; 3], 0.0, &with_floor(block([25.0, -300.0, 0.0], [900.0, 300.0, 30.0])));
    let mut p = room.place();
    let (top, time) = jump(&room, &mut p, AHEAD, DT);
    assert!(top > 61.4 && time > 0.6 && p.feet[2] == 30.0, "{top} for {time} s: {p:?}");
}

/// Between two walls too near to each other for the body, under a slab.
#[test]
fn who_is_wedged_does_not_jump_through_a_slab() {
    let walls = [block([-300.0, 15.0, 0.0], [300.0, 40.0, 400.0]), block([-300.0, -40.0, 0.0], [300.0, -15.0, 400.0]), block([-300.0, -40.0, HEIGHT + 10.0], [300.0, 40.0, HEIGHT + 14.0])];
    let room = load([0.0; 3], 0.0, &with_floor(walls.concat()));
    let mut p = room.place();
    let (top, _) = jump(&room, &mut p, Wish::default(), DT);
    assert!(top < 10.1 && p.feet[2] == 0.0, "{top}: {p:?}");
}

/// 3.9: over a gap too narrow for the body, between a wall and a cupboard under a low ceiling, one rests; and gets away from there along the gap.
#[test]
fn who_rests_over_a_gap_walks_on() {
    let wall = block([-20.0, -500.0, 0.0], [0.0, 500.0, 300.0]);
    let cupboard = block([30.0, -100.0, 0.0], [110.0, 100.0, 95.0]);
    let ceiling = block([-20.0, -500.0, 200.0], [500.0, 500.0, 210.0]);
    let room = load([200.0, 0.0, 0.0], 0.0, &with_floor([wall, cupboard, ceiling].concat()));
    for dt in [1.0 / 60.0, DT, 0.1] {
        for up in [-1.0, 1.0] {
            let mut p = room.place();
            (p.feet, p.yaw, p.grounded) = ([18.2, 0.0, 61.3], up * std::f32::consts::FRAC_PI_2, false);
            for _ in 0..30 {
                room.go(&mut p, Wish::default(), dt);
            }
            assert!(p.grounded && p.feet[2] > 60.0, "it is to rest there: {p:?}");
            for _ in 0..(3.0 / dt) as i32 {
                room.go(&mut p, AHEAD, dt);
            }
            assert!(p.feet[1] * up > 200.0 && p.feet[2] == 0.0, "{dt} {up}: {p:?}");
        }
    }
}

/// 3.9: a jump ends over a cupboard on which nobody can stand, for the ceiling is too low; from there one goes on, and down again beside it.
#[test]
fn who_jumped_onto_too_low_a_place_walks_on() {
    let cupboard = block([60.0, -100.0, 0.0], [160.0, 100.0, 68.8]);
    let ceiling = block([-500.0, -500.0, 192.0], [500.0, 500.0, 200.0]);
    let room = load([0.0; 3], 0.0, &with_floor([cupboard, ceiling].concat()));
    let mut over = 0;
    for dt in [1.0 / 60.0, DT, 0.1] {
        for near in 0..12 {
            for way in 0..8 {
                let mut p = room.place();
                p.feet[0] = 41.9 - 5.0 * near as f32;
                jump(&room, &mut p, AHEAD, dt);
                over += i32::from(p.feet[2] > 0.0);
                p.yaw = way as f32 * std::f32::consts::FRAC_PI_4;
                for _ in 0..(2.0 / dt) as i32 {
                    room.go(&mut p, AHEAD, dt);
                }
                assert!(p.grounded && p.feet[2] == 0.0, "{dt} {near} {way}: {p:?}");
            }
        }
    }
    assert!(over > 20, "only {over} jumps ended up there");
}

/// 3.9: that does not lead anybody on foot into a step on which they could not stand.
#[test]
fn nobody_walks_into_a_step_too_low_to_stand_on() {
    let step = block([60.0, -200.0, 0.0], [400.0, 200.0, 30.0]);
    let ceiling = block([-500.0, -500.0, 145.0], [500.0, 500.0, 150.0]);
    let room = load([0.0; 3], 0.0, &with_floor([step, ceiling].concat()));
    for dt in [1.0 / 60.0, DT, 0.1] {
        for way in -3..=3 {
            let mut p = room.place();
            p.yaw = way as f32 * 0.2;
            for _ in 0..(1.5 / dt) as i32 {
                room.go(&mut p, AHEAD, dt);
                assert!(p.grounded && p.feet[2] == 0.0 && p.feet[0] < 60.0, "{dt} {way}: {p:?}");
            }
        }
    }
}

#[test]
fn a_head_does_not_go_through_a_ceiling() {
    for low in [HEIGHT + 1.0, HEIGHT + 20.0, HEIGHT + 50.0] {
        // As thin as a board.
        let room = load([0.0; 3], 0.0, &with_floor(quad([-300.0, -300.0, low], [300.0, -300.0, low], [300.0, 300.0, low], [-300.0, 300.0, low]).to_vec()));
        for (wish, dt) in [(Wish::default(), DT), (AHEAD, DT), (AHEAD, 0.1)] {
            let mut p = room.place();
            let (top, time) = jump(&room, &mut p, Wish { ahead: wish.ahead * 0.5, ..wish }, dt);
            assert!(top + HEIGHT <= low + 0.1 && time < 0.847 && p.grounded && p.feet[2] == 0.0, "{low}: {top} for {time} s, {p:?}");
        }
    }
}

#[test]
fn a_table_top_blocks() {
    let room = load([0.0; 3], 0.0, &with_floor(block([100.0, -500.0, 60.0], [200.0, 500.0, 64.0])));
    let mut p = room.place();
    for _ in 0..60 {
        room.go(&mut p, AHEAD, DT);
    }
    assert!((p.feet[0] - (100.0 - RADIUS)).abs() < 0.1 && p.feet[2] == 0.0, "{p:?}");
}

#[test]
fn a_long_walk_in_the_pottery() {
    let made = roomtool::pottery::build(8);
    let room = Loaded::new(&made.write());
    room.check().unwrap();
    let mut r = Random(12345);
    let mut p = room.place();
    let mut wish = AHEAD;
    let mut seen = std::collections::HashSet::new();
    let mut worst = f32::MAX;
    for frame in 0..10_000 {
        if frame % 25 == 0 {
            wish = Wish { ahead: r.unit() * 1.6 - 0.6, right: r.unit() * 2.0 - 1.0, turn_right: r.unit() * 2.0 - 1.0, up: r.unit() * 2.0 - 1.0 };
        }
        let before = p;
        room.go(&mut p, wish, if r.next() % 8 == 0 { 0.1 } else { DT });
        let [x, y, z] = p.feet;
        assert!(x.abs() <= 420.0 && y.abs() <= 300.0 && (0.0..=40.0).contains(&z), "frame {frame}: {before:?} {p:?}");
        let beside = |t: &&Tri| (0..2).all(|k| t.iter().any(|c| c[k] < p.feet[k] + 20.0) && t.iter().any(|c| c[k] > p.feet[k] - 20.0));
        let near = made.collision.triangles.iter().filter(beside).map(|t| distance(t, p.feet)).fold(f32::MAX, f32::min);
        assert!(near >= RADIUS - 0.02, "frame {frame}: {near} from a wall, {before:?} {p:?}");
        worst = worst.min(near);
        seen.insert(((x / 60.0).floor() as i32, (y / 60.0).floor() as i32));
    }
    println!("{} cells seen, nearest {worst}", seen.len());
    assert!(seen.len() > 50, "only {} cells seen", seen.len());
}

#[test]
fn visible_sets_are_unpacked_as_they_were_made() {
    extern "C" {
        fn core_seen(room: *const Block, feet: *const [f32; 3], count: i32, bits: *mut u8, bytes: u32);
    }
    let mut made = roomtool::pottery::build(6);
    let mut r = Random(3);
    // As a room has it, and as a piece of the land: places in one layer for any height, 128 of them and so many different sets.
    let batches: Vec<u128> = (0..made.batches.len()).map(|_| (0..128).filter(|_| r.unit() < 0.3).fold(0, |s, k| s | 1 << k)).collect();
    let land = room::visible::table(&batches, [-400.0, -280.0, -1e6], [50.0, 70.0, 2e6], [16, 8]);
    assert!(land.sets.len() > 100);
    for (table, high) in [(room::visible::find(&made), 30.0), (land, 60_000.0)] {
        made.visible = Some(table);
        let file = made.write();
        assert_eq!(room::Room::read(&file).unwrap().visible, made.visible);
        let room = Loaded::new(&file);
        room.check().unwrap();
        let feet: Vec<[f32; 3]> = (0..200).map(|_| [r.unit() * 800.0 - 400.0, r.unit() * 560.0 - 280.0, r.unit() * high]).collect();
        let bytes = made.batches.len().div_ceil(8);
        let mut bits = vec![0; feet.len() * bytes];
        unsafe { core_seen(room.0.as_ptr(), feet.as_ptr(), feet.len() as i32, bits.as_mut_ptr(), bytes as u32) };
        let v = made.visible.as_ref().unwrap();
        for (p, got) in feet.iter().zip(bits.chunks(bytes)) {
            assert_eq!(v.at(*p).unwrap(), got, "{p:?}");
        }
    }
}

/// A room with doors, sets of what is visible and things that can be taken away, and where each table lies.
fn furnished() -> (Vec<u8>, impl Fn(usize) -> usize) {
    let mut made = roomtool::pottery::build(6);
    made.visible = Some(room::visible::find(&made));
    let runs = vec![room::file::Run { batch: 0, from: 0, count: 2 }, room::file::Run { batch: 1, from: 1, count: 1 }];
    made.loose = vec![room::file::Loose { id: 5, runs: runs.clone() }, room::file::Loose { id: 9, runs }];
    made.doors = vec![room::file::Door { at: [1.0; 3], target: 7, arrival: [2.0; 3], yaw: 0.5 }; 2];
    let file = made.write();
    Loaded::new(&file).check().unwrap();
    let copy = file.clone();
    (file, move |at: usize| u32::from_le_bytes(copy[at..at + 4].try_into().unwrap()) as usize)
}

/// One bad file for each condition of what a room holds besides its picture and its solids.
#[test]
fn each_fault_of_what_a_room_holds_is_named() {
    let (good, u) = furnished();
    let end = u(28); // the packets begin here, and no table may reach into them
    let refused = |edits: &[(usize, u32)], says: &str| {
        let mut bad = good.clone();
        for (at, v) in edits { bad[*at..*at + 4].copy_from_slice(&v.to_le_bytes()) }
        assert_eq!(Loaded::new(&bad).check(), Err(format!("room: {says}")), "{edits:?}");
    };
    let nan = f32::NAN.to_bits();
    let door = u(68) + 32;
    for k in (0..12).step_by(4).chain((16..32).step_by(4)) { refused(&[(door + k, nan)], "bad door") }
    refused(&[(door + 28, 100f32.to_bits())], "bad door");

    let seen = u(72);
    for (at, v) in [(72, end - 4), (72, seen + 2), (seen + 40, end - 2), (seen + 40, u(seen + 40) + 1), (seen + 44, end - 4), (seen + 44, u(seen + 44) + 2)] { refused(&[(at, v as u32)], "visibility out of range") }
    for k in 0..3 {
        for (at, v) in [(k * 4, nan), (12 + k * 4, f32::INFINITY.to_bits()), (12 + k * 4, 0), (12 + k * 4, (-1f32).to_bits()), (24 + k * 4, 0), (24 + k * 4, 4097)] { refused(&[(seen + at, v)], "bad visibility") }
    }
    let (sets, places, offsets) = (u(seen + 36), u(seen + 40), u(seen + 44));
    assert!(sets > 2);
    refused(&[(places, u(places) as u32 & 0xffff_0000 | sets as u32)], "no such visible set");
    refused(&[(offsets, u(offsets + 4) as u32 + 1)], "visible sets out of order");
    refused(&[(offsets + sets * 4, end as u32 + 1)], "visible sets out of order");

    let loose = u(80);
    let (thing, runs) = (loose + 8, loose + 8 + 2 * 8);
    for (at, v) in [(80, end - 4), (80, loose + 2), (loose, end), (loose + 4, end)] { refused(&[(at, v as u32)], "loose things out of range") }
    for edit in [(thing, 0), (thing + 8, 5), (thing + 8, 4)] { refused(&[edit], "loose things out of order") }
    for edit in [(thing + 4, 0), (thing + 12, 2 << 16 | 3)] { refused(&[edit], "a loose thing without triangles") }
    let corners = u(u(24) + 8) as u32;
    for run in [u(12) as u32 | 1 << 24, 0, (corners / 3) << 16 | 1 << 24, (corners / 3 + 1) << 24] { refused(&[(runs, run)], "a loose thing outside of its batch") }
    // The last triangle of a batch is still one of its own.
    let mut last = good.clone();
    last[runs..runs + 4].copy_from_slice(&((corners / 3 - 1) << 16 | 1 << 24).to_le_bytes());
    Loaded::new(&last).check().unwrap();
}

/// Who leaves the map goes on seeing what they saw last, and the engine knows that it does not know.
#[test]
fn off_the_map_the_last_set_stays() {
    extern "C" {
        fn core_seen(room: *const Block, feet: *const [f32; 3], count: i32, bits: *mut u8, bytes: u32);
        fn core_seen_known(room: *const Block, feet: *const f32) -> bool;
    }
    let mut made = roomtool::pottery::build(6);
    // Two rows of three places: every place its own set, but the last is nowhere.
    let table = room::visible::Visible { origin: [0.0; 3], place: [10.0; 3], size: [3, 2, 1], places: vec![0, 1, 2, 3, 4, room::visible::NOWHERE], sets: (1..6).map(|n| vec![n; made.batches.len().div_ceil(8)]).collect() };
    made.visible = Some(table);
    let room = Loaded::new(&made.write());
    room.check().unwrap();
    // The place, and the set it shows; 0: none of its own.
    let walk = [([5.0, 5.0, 5.0], 1u8), ([29.9, 5.0, 0.0], 3), ([-0.1, 5.0, 5.0], 0), ([30.0, 5.0, 5.0], 0), ([5.0, 15.0, 9.9], 4), ([5.0, -0.1, 5.0], 0), ([5.0, 20.0, 5.0], 0),
        ([15.0, 15.0, 5.0], 5), ([15.0, 15.0, -1.0], 0), ([15.0, 15.0, 10.0], 0), ([25.0, 15.0, 5.0], 0), ([f32::NAN, 5.0, 5.0], 0), ([1e30, 5.0, 5.0], 0), ([15.0, 5.0, 5.0], 2)];
    let feet: Vec<[f32; 3]> = walk.iter().map(|w| w.0).collect();
    let mut bits = vec![0; walk.len()];
    unsafe { core_seen(room.0.as_ptr(), feet.as_ptr(), walk.len() as i32, bits.as_mut_ptr(), 1) };
    let mut last = 0;
    for ((at, set), got) in walk.iter().zip(bits) {
        if *set != 0 { last = *set }
        assert_eq!(got, last, "{at:?}");
        assert_eq!(unsafe { core_seen_known(room.0.as_ptr(), at.as_ptr()) }, *set != 0, "{at:?}");
    }
    // A room without such a table shows everything from everywhere, and it is known.
    made.visible = None;
    let bare = Loaded::new(&made.write());
    unsafe { core_seen(bare.0.as_ptr(), feet.as_ptr(), 1, &mut last, 1) };
    assert!(last == 255 && unsafe { core_seen_known(bare.0.as_ptr(), feet[2].as_ptr()) && !core_seen_known(std::ptr::null(), feet[0].as_ptr()) });
}

/// A damaged set may say more batches than there is room for: nothing is written behind the last.
#[test]
fn a_set_that_is_too_long_ends_with_the_table() {
    extern "C" {
        fn core_seen_whole(room: *const Block, feet: *const f32, bits: *mut u8) -> u32;
    }
    let (good, u) = furnished();
    let seen = u(72);
    let offsets = u(seen + 44);
    let feet: [f32; 3] = std::array::from_fn(|k| f32::from_le_bytes(good[seen + k * 4..][..4].try_into().unwrap()) + 0.5);
    let bytes = unsafe { core_seen_whole(std::ptr::null(), std::ptr::null(), std::ptr::null_mut()) } as usize;
    // The set of the first place is told anew at the end of the tables, where the packets' memory follows.
    let shown = |set: &[u8]| {
        let mut bad = good.clone();
        let (places, end) = (u(seen + 40), u(28));
        bad[places..places + 2].copy_from_slice(&0u16.to_le_bytes());
        let from = end - set.len();
        // It lies over tables that are read by the check only, which is not asked here.
        bad[from..end].copy_from_slice(set);
        bad[offsets..offsets + 4].copy_from_slice(&(from as u32).to_le_bytes());
        bad[offsets + 4..offsets + 8].copy_from_slice(&(end as u32).to_le_bytes());
        let room = Loaded::new(&bad);
        let mut bits = vec![0x5a; bytes + 64];
        unsafe { core_seen_whole(room.0.as_ptr(), feet.as_ptr(), bits.as_mut_ptr()) };
        assert!(bits[bytes..].iter().all(|b| *b == 0x5a), "written behind the table");
        bits.truncate(bytes);
        bits
    };
    let mut wanted = vec![255u8; bytes];
    wanted[..5].copy_from_slice(&[7, 0, 0, 0, 9]);
    assert_eq!(shown(&[7, 0, 3, 9]), wanted, "what is not told is seen");
    assert_eq!(shown(&[7, 0, 3, 9, 0]), wanted, "a run without a length says nothing");
    let runs = [0, 255].repeat(bytes / 255 + 2);
    assert_eq!(shown(&runs), vec![0; bytes]);
    assert_eq!(shown(&vec![1; bytes + 40]), vec![1; bytes]);
}

fn cut(t: &[Vertex; 3], planes: &[Plane]) -> Option<Vec<Vertex>> {
    let mut out = [Vertex::default(); 18];
    let n = unsafe { core_clip(t.as_ptr(), planes.as_ptr(), planes.len() as i32, out.as_mut_ptr()) };
    (n >= 0).then(|| out[..n as usize].to_vec())
}
fn area(v: &[Vertex]) -> f32 {
    v.as_chunks::<3>().0.iter().map(|t| {
        let e = |i: usize| -> [f32; 3] { std::array::from_fn(|k| t[i].position[k] - t[0].position[k]) };
        let (a, b) = (e(1), e(2));
        (a[1] * b[2] - a[2] * b[1]).hypot(a[2] * b[0] - a[0] * b[2]).hypot(a[0] * b[1] - a[1] * b[0]) / 2.0
    }).sum()
}
fn corner(position: [f32; 3], uv: [f32; 2], color: [u8; 4]) -> Vertex {
    Vertex { position, uv, color }
}

#[test]
fn clip_keeps_the_area() {
    let mut r = Random(99);
    let mut split = 0;
    for _ in 0..5000 {
        let t: [Vertex; 3] = std::array::from_fn(|_| corner(std::array::from_fn(|_| r.unit() * 200.0 - 100.0), [0.0; 2], [128; 4]));
        let n: [f32; 3] = std::array::from_fn(|_| r.unit() * 2.0 - 1.0);
        let d = r.unit() * 60.0 - 30.0;
        let halves = [Plane { n, d }, Plane { n: n.map(|v| -v), d: -d }].map(|p| cut(&t, &[p]));
        let total: f32 = halves.iter().map(|h| h.as_ref().map_or(area(&t), |v| area(v))).sum();
        assert!((total - area(&t)).abs() <= area(&t) * 1e-3 + 0.05, "{total} {}", area(&t));
        split += usize::from(halves.iter().all(Option::is_some) && halves.iter().all(|h| !h.as_ref().unwrap().is_empty()));
        // Five planes at once stay within the buffer and inside every plane.
        let box5: [Plane; 5] = std::array::from_fn(|i| Plane { n: [[1.0, 0.0, 0.1], [-1.0, 0.1, 0.0], [0.0, 1.0, 0.0], [0.1, -1.0, 0.0], [0.0, 0.0, 1.0]][i], d: 30.0 });
        for v in cut(&t, &box5).unwrap_or_default() {
            assert!(box5.iter().all(|p| (0..3).map(|k| p.n[k] * v.position[k]).sum::<f32>() + p.d > -0.01));
        }
    }
    assert!(split > 1000, "{split}");
}

#[test]
fn clip_simple_cases() {
    let t = [corner([0.0; 3], [0.0, 0.0], [0, 100, 255, 128]), corner([10.0, 0.0, 0.0], [1.0, 0.0], [200, 0, 255, 128]), corner([0.0, 10.0, 0.0], [0.0, 1.0], [0, 100, 55, 128])];
    let x = |d: f32| Plane { n: [1.0, 0.0, 0.0], d };
    assert_eq!(cut(&t, &[]), None);
    assert_eq!(cut(&t, &[x(0.0), x(5.0)]), None, "touching a plane is inside");
    assert_eq!(cut(&t, &[x(5.0), x(-11.0)]), Some(vec![]));
    assert_eq!(cut(&t, &[x(-10.0)]), Some(vec![]), "a single point is nothing");
    let half = cut(&t, &[x(-5.0)]).unwrap();
    assert_eq!(half.len(), 3);
    assert!(half.contains(&corner([5.0, 0.0, 0.0], [0.5, 0.0], [100, 50, 255, 128])), "{half:?}");
    assert!(half.contains(&corner([5.0, 5.0, 0.0], [0.5, 0.5], [100, 50, 155, 128])), "{half:?}");
    assert!((area(&half) - 12.5).abs() < 1e-4);
}

#[test]
fn damaged_rooms_are_refused() {
    let good = roomtool::pottery::build(8).write();
    Loaded::new(&good).check().unwrap();
    for n in (0..good.len()).step_by(97).chain([good.len() - 1]) {
        assert!(Loaded::new(&good[..n]).check().is_err(), "{n} bytes");
    }
    let u = |at: usize| u32::from_le_bytes(good[at..at + 4].try_into().unwrap()) as usize;
    let (texture, batch, grid) = (u(20), u(24), u(48));
    let (starts, indices) = (u(grid + 24), u(grid + 28));
    let fields = (0..32).step_by(4).chain([48, 52]).chain((texture..texture + 16).step_by(4)).chain((batch..batch + 12).step_by(4));
    for at in fields.chain((grid + 12..grid + 36).step_by(4)).chain([grid, grid + 8, starts, starts + 8, indices]) {
        let mut bad = good.clone();
        bad[at..at + 4].fill(0xff);
        assert!(Loaded::new(&bad).check().is_err(), "field at {at}");
    }
    let edits = [(44, 3e38f32.to_bits()), (20, 82u32), (batch + 8, 0), (batch + 8, 4), (batch + 8, 75), (grid + 8, 0), (grid + 12, 0), (grid + 16, 0), (grid + 32, u(grid + 32) as u32 + 2), (grid + 36, 0x7fc0_0000), (grid + 40, 0), (grid + 40, 0x3f00_0001), (grid + 40, 0xbf80_0000), (texture, 0x0040_0030), (texture, 0x0200_0040), (texture + 8, u(texture + 8) as u32 + 4)];
    for (at, v) in edits {
        let mut bad = good.clone();
        bad[at..at + 4].copy_from_slice(&v.to_le_bytes());
        assert!(Loaded::new(&bad).check().is_err(), "{v} at {at}");
    }
    // What a batch says: its packet, steps and box. The second batch, so that there is one before it.
    let (b, one) = (batch + 48, u(batch + 4) as u32);
    let last = batch + 48 * (u(12) - 1);
    let f = f32::to_bits;
    for (at, v) in [(b + 4, one), (b + 4, 0), (b + 4, u(b + 4) as u32 + 4), (b + 4, u(b + 4) as u32 - 16), (last + 4, good.len() as u32 - 16), (b + 12, f(3.0)), (b + 12, f(0.0)), (b + 12, f(-256.0)), (b + 12, f(f32::NAN)), (b + 28, f(0.3)), (b + 28, f(0.0)), (b + 28, f(1e30)),
        (b + 16, f(f32::NAN)), (b + 32, f(1e30)), (b + 32, f(-1e30)), (b + 32, f(f32::INFINITY)), (b + 32, f(f32::from_bits(u(b + 16) as u32) + 65_536.0 * f32::from_bits(u(b + 28) as u32))), (16, u(16) as u32 + 3), (28, u(28) as u32 + 16), (28, u(28) as u32 - 16 - u(28) as u32 % 16 - 1024)] {
        let mut bad = good.clone();
        bad[at..at + 4].copy_from_slice(&v.to_le_bytes());
        assert!(Loaded::new(&bad).check().is_err(), "{v:#x} at {at}, the batch at {b}");
    }
    // Any damage that is accepted must still be safe to walk in.
    let mut r = Random(7);
    let mut accepted = 0;
    for _ in 0..2000 {
        let mut bad = good.clone();
        for _ in 0..3 {
            let at = match r.next() % 4 {
                0 => r.next() as usize % 80,
                1 => grid + r.next() as usize % 48,
                2 => starts + r.next() as usize % (indices - starts),
                _ => r.next() as usize % bad.len(),
            };
            bad[at] = r.next() as u8;
        }
        let room = Loaded::new(&bad);
        if room.check().is_ok() {
            accepted += 1;
            let mut p = room.place();
            for _ in 0..10 {
                room.go(&mut p, AHEAD, 0.1);
            }
        }
    }
    println!("{accepted} of 2000 accepted");
}
