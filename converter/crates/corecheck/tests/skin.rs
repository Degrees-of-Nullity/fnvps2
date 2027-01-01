//! The engine's skinning, on actors made here byte by byte from format/actor.md. For converted ones:
//! `ACTORS="a.actor;b.actor" cargo test --release -p corecheck --test skin -- --ignored --nocapture`

use corecheck as _; // brings the engine's code along
use std::ffi::{c_char, CStr};

type V3 = [f32; 3];
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Quad([f32; 4]);
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Bone([Quad; 4]);

extern "C" {
    fn core_actor_check(a: *const Quad, size: u32) -> *const c_char;
    fn core_actor_bones(a: *const Quad, first: i32, seconds: f32, other: i32, other_seconds: f32, weight: f32, feet: *const f32, yaw: f32, out: *mut Bone);
    fn core_actor_points(a: *const Quad, bones: *const Bone, out: *mut Quad);
    fn core_actor_animation(a: *const Quad, role: u32) -> i32;
    fn core_actor_still(a: *const Quad, batch: u32, out: *mut Quad) -> u32;
    fn core_actor_moving(a: *const Quad, batch: u32, points: *const Quad, out: *mut Quad) -> u32;
    fn core_hats_combine(hat: *const Quad, hat_bytes: u32, face: *const Quad, face_bytes: u32, out: *mut Quad, cap: u32) -> u32;
}

const HEADER: usize = 96;
const NO_BONE: u8 = 255;
const NO_PARENT: u32 = u32::MAX;

struct Loaded(Vec<Quad>, u32);
impl Loaded {
    fn new(d: &[u8]) -> Loaded {
        let mut v = vec![Quad::default(); d.len() / 16 + 1];
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), v.as_mut_ptr().cast(), d.len()) };
        Loaded(v, d.len() as u32)
    }
    fn check(&self) -> Result<(), String> {
        let m = unsafe { core_actor_check(self.0.as_ptr(), self.1) };
        if m.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(m) }.to_str().unwrap().into()) }
    }
    fn u(&self, at: usize) -> u32 {
        self.0[at / 16].0[at / 4 % 4].to_bits()
    }
    fn bones(&self, a: (i32, f32), b: (i32, f32), weight: f32, feet: V3, yaw: f32) -> Vec<Bone> {
        let mut out = vec![Bone::default(); self.u(32) as usize];
        unsafe { core_actor_bones(self.0.as_ptr(), a.0, a.1, b.0, b.1, weight, feet.as_ptr(), yaw, out.as_mut_ptr()) };
        out
    }
    fn points(&self, bones: &[Bone]) -> Vec<Quad> {
        let mut out = vec![Quad::default(); self.u(20) as usize];
        unsafe { core_actor_points(self.0.as_ptr(), bones.as_ptr(), out.as_mut_ptr()) };
        out
    }
    fn at(&self, animation: i32, seconds: f32) -> Vec<Quad> {
        self.points(&self.bones((animation, seconds), (-1, 0.0), 0.0, [0.0; 3], 0.0))
    }
}

/// Turn about y by `angle`: x goes down towards -z for a positive one.
fn about_y(angle: f32) -> [f32; 4] {
    [0.0, (angle / 2.0).sin(), 0.0, (angle / 2.0).cos()]
}
const STILL: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

struct Anim {
    role: u32,
    loops: bool,
    rate: f32,
    /// For each pose, the turn of both bones and the place of the first.
    poses: Vec<([[f32; 4]; 2], V3)>,
}

/// Two bones, the second 10 units along x from the first, and `quads` squares along them; points
/// near the joint hang on both.
fn arm(anims: &[Anim]) -> Vec<u8> {
    let xs = [0.0f32, 5.0, 10.0, 15.0, 20.0];
    let weight = [1.0f32, 1.0, 0.5, 0.0, 0.0]; // of the first bone
    // Runs: first bone alone, second alone, both.
    let mut order: Vec<(usize, f32)> = vec![];
    let (mut runs, mut weights) = (vec![], vec![]);
    for (bone, second, wanted) in [(0u8, NO_BONE, 1.0f32), (1, NO_BONE, 0.0), (0, 1, 0.5)] {
        let mut n = 0u16;
        for i in (0..5).filter(|&i| weight[i] == wanted) {
            for y in [-1.0f32, 1.0] {
                order.push((i, y));
                let own = [xs[i], y, 0.0];
                let child = [xs[i] - 10.0, y, 0.0];
                match wanted {
                    1.0 => weights.extend([own[0], own[1], own[2], 1.0]),
                    0.0 => weights.extend([child[0], child[1], child[2], 1.0]),
                    _ => {
                        weights.extend([own[0] * 0.5, own[1] * 0.5, own[2] * 0.5, 0.5]);
                        weights.extend([child[0] * 0.5, child[1] * 0.5, child[2] * 0.5, 0.5]);
                    }
                }
                n += 1;
            }
        }
        runs.push((bone, second, n));
    }
    let point = |i: usize, y: f32| order.iter().position(|o| *o == (i, y)).unwrap() as u16;
    let mut index = vec![];
    for i in 0..4 {
        for (k, y) in [(i, -1.0), (i + 1, -1.0), (i + 1, 1.0), (i, -1.0), (i + 1, 1.0), (i, 1.0)] {
            index.push(point(k, y));
        }
    }
    let mut f = vec![0u8; HEADER];
    let set = |f: &mut Vec<u8>, at: usize, v: u32| f[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let pad = |f: &mut Vec<u8>| f.resize(f.len().next_multiple_of(16), 0);
    f[..4].copy_from_slice(b"ACTR");
    for (at, v) in [(4, 3), (8, 1), (12, 1), (16, index.len()), (20, order.len()), (24, weights.len() / 4), (28, runs.len()), (32, 2), (36, anims.len())] {
        set(&mut f, at, v as u32);
    }
    let words = |f: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| f.extend(v.to_le_bytes()));
    // Texture, 8 by 8.
    let at = f.len() as u32;
    set(&mut f, 40, at);
    words(&mut f, &[8 | 8 << 16, 0, at + 16, at + 16 + 1024]);
    f.resize(f.len() + 1024 + 64, 7);
    let at = f.len() as u32;
    set(&mut f, 44, at);
    words(&mut f, &[0, 0, index.len() as u32, 0]);
    let at = f.len() as u32;
    set(&mut f, 48, at);
    for i in 0..index.len() {
        words(&mut f, &[(i as f32).to_bits(), (-(i as f32)).to_bits(), 0x8000_0000 | i as u32]);
    }
    pad(&mut f);
    let at = f.len() as u32;
    set(&mut f, 52, at);
    index.iter().for_each(|i| f.extend(i.to_le_bytes()));
    pad(&mut f);
    let at = f.len() as u32;
    set(&mut f, 56, at);
    words(&mut f, &weights.iter().map(|w| w.to_bits()).collect::<Vec<_>>());
    let at = f.len() as u32;
    set(&mut f, 60, at);
    for (a, b, n) in &runs {
        f.extend([*a, *b]);
        f.extend(n.to_le_bytes());
    }
    pad(&mut f);
    let at = f.len() as u32;
    set(&mut f, 84, at);
    weights.iter().for_each(|_| f.extend([0, 0, 127, 0]));
    pad(&mut f);
    let at = f.len() as u32;
    set(&mut f, 64, at);
    for (parent, role, x) in [(NO_PARENT, 0, 0.0f32), (0, 2, 10.0)] {
        words(&mut f, &[parent, role, x.to_bits(), 0, 0, 0, 0, 0]);
    }
    let table = f.len();
    set(&mut f, 68, table as u32);
    f.resize(table + anims.len() * 48, 0);
    for (i, a) in anims.iter().enumerate() {
        let turns = f.len() as u32;
        for p in &a.poses {
            p.0.as_flattened().iter().for_each(|v| f.extend(((v * 32767.0).round() as i16).to_le_bytes()));
        }
        let moves = f.len() as u32;
        for p in &a.poses {
            p.1.iter().for_each(|v| f.extend(((v / 0.01).round() as i16).to_le_bytes()));
        }
        let movers = f.len() as u32;
        f.push(0);
        pad(&mut f);
        for (k, v) in [a.role, a.poses.len() as u32, a.loops.into(), a.rate.to_bits(), 0, 0, 0.01f32.to_bits(), 1, turns, moves, movers].into_iter().enumerate() {
            set(&mut f, table + i * 48 + k * 4, v);
        }
    }
    set(&mut f, 72, 60f32.to_bits());
    set(&mut f, 76, 2f32.to_bits());
    f
}

fn bend(angle: f32) -> ([[f32; 4]; 2], V3) {
    ([STILL, about_y(angle)], [0.0; 3])
}
fn near(a: &Quad, b: V3, by: f32) -> bool {
    (0..3).all(|k| (a.0[k] - b[k]).abs() < by) && a.0[3] == 1.0
}
/// The points in the order of the file: (0, 5) on the first bone, (15, 20) on the second, 10 on both; y is -1, then 1.
const TIP: usize = 7;
const JOINT: usize = 9;

#[test]
fn a_straight_arm_stays_where_it_was_made() {
    let l = Loaded::new(&arm(&[Anim { role: 0, loops: true, rate: 15.0, poses: vec![bend(0.0)] }]));
    l.check().unwrap();
    let p = l.at(0, 0.0);
    for (i, x) in [0.0, 5.0, 15.0, 20.0, 10.0].into_iter().enumerate() {
        assert!(near(&p[i * 2], [x, -1.0, 0.0], 1e-3) && near(&p[i * 2 + 1], [x, 1.0, 0.0], 1e-3), "{p:?}");
    }
}

#[test]
fn a_bend_turns_the_second_bone_about_the_joint() {
    let quarter = std::f32::consts::FRAC_PI_2;
    let l = Loaded::new(&arm(&[Anim { role: 0, loops: false, rate: 10.0, poses: vec![bend(0.0), bend(quarter)] }]));
    l.check().unwrap();
    assert!(near(&l.at(0, 0.1)[TIP], [10.0, 1.0, -10.0], 0.01));
    assert!(near(&l.at(0, 9.0)[TIP], [10.0, 1.0, -10.0], 0.01), "it keeps the last pose");
    assert!(near(&l.at(0, -5.0)[TIP], [20.0, 1.0, 0.0], 0.01));
    // Halfway in time is halfway in angle, and still a turn: the length stays.
    let half = l.at(0, 0.05);
    let s = std::f32::consts::FRAC_1_SQRT_2 * 10.0;
    assert!(near(&half[TIP], [10.0 + s, 1.0, -s], 0.01), "{half:?}");
    // The joint is where both bones have it.
    assert!(near(&half[JOINT], [10.0, 1.0, 0.0], 0.01));
}

#[test]
fn loops_go_round_and_the_first_bone_moves() {
    let step = |x: f32| ([STILL, STILL], [x, 0.0, 0.0]);
    let l = Loaded::new(&arm(&[Anim { role: 1, loops: true, rate: 4.0, poses: vec![step(0.0), step(1.0), step(2.0), step(1.0)] }]));
    l.check().unwrap();
    for (t, x) in [(0.0, 0.0), (0.125, 0.5), (0.5, 2.0), (0.875, 0.5), (1.0, 0.0), (1.125, 0.5), (100.5, 2.0), (-0.125, 0.5)] {
        assert!(near(&l.at(0, t)[0], [x, -1.0, 0.0], 0.02), "{t}: {:?}", l.at(0, t)[0]);
    }
    assert_eq!(unsafe { [core_actor_animation(l.0.as_ptr(), 1), core_actor_animation(l.0.as_ptr(), 0)] }, [0, -1]);
}

#[test]
fn blending_goes_from_one_pose_to_the_other_the_short_way() {
    let one = |angle: f32, flip: f32| Anim { role: 0, loops: true, rate: 1.0, poses: vec![([STILL, about_y(angle).map(|v| v * flip)], [angle, 0.0, 0.0])] };
    // The same turn has two signs.
    let l = Loaded::new(&arm(&[one(0.2, 1.0), one(1.0, -1.0)]));
    l.check().unwrap();
    for (weight, angle) in [(0.0, 0.2f32), (0.5, 0.6), (1.0, 1.0)] {
        let p = l.points(&l.bones((0, 0.0), (1, 0.0), weight, [0.0; 3], 0.0));
        assert!(near(&p[TIP], [10.0 + angle + 10.0 * angle.cos(), 1.0, -10.0 * angle.sin()], 0.02), "{weight}: {:?}", p[TIP]);
    }
}

#[test]
fn the_actor_stands_where_it_is_placed() {
    let l = Loaded::new(&arm(&[Anim { role: 0, loops: true, rate: 1.0, poses: vec![bend(0.0)] }]));
    let p = l.points(&l.bones((0, 0.0), (-1, 0.0), 0.0, [100.0, 50.0, 7.0], std::f32::consts::FRAC_PI_2));
    // Anticlockwise: what was ahead (x) is now along y, and its left (y) along -x.
    assert!(near(&p[TIP], [99.0, 70.0, 7.0], 0.01), "{:?}", p[TIP]);
}

/// What VU1's memory holds after the two packets of a batch, from the start of the buffer, and how often the program started.
fn unpacked(packets: &[Quad]) -> (Vec<[u32; 4]>, usize) {
    let w: Vec<u32> = packets.iter().flat_map(|q| q.0.map(f32::to_bits)).collect();
    let (mut memory, mut started, mut i) = (vec![[0u32; 4]; 217], 0, 0);
    while i < w.len() {
        let (code, n, at) = (w[i] >> 24, (w[i] >> 16 & 255) as usize, (w[i] & 0x3ff) as usize);
        i += 1;
        let words = match code {
            0 => continue,
            0x14 => {
                assert_eq!(w[i - 1] & 0xffff, 98, "where people begin, as tools/test_world_vsm.py knows");
                started += 1;
                continue;
            }
            0x6c => 4,
            0x64 => 2,
            0x6e => 1,
            _ => panic!("VIF code {code:x}"),
        };
        assert!(w[i - 1] & 1 << 15 != 0, "from the start of the buffer in turn");
        for k in 0..n {
            let d = &w[i + k * words..][..words];
            memory[at + k] = match words {
                4 => d.try_into().unwrap(),
                2 => [d[0], d[1], d[0], d[1]],
                _ => {
                    assert!(w[i - 1] & 1 << 14 != 0, "colours have no sign");
                    d[0].to_le_bytes().map(u32::from)
                }
            };
        }
        i += n * words;
    }
    (memory, started)
}

#[test]
fn packets_put_everything_where_the_program_reads_it() {
    let l = Loaded::new(&arm(&[Anim { role: 0, loops: true, rate: 1.0, poses: vec![bend(0.7)] }]));
    let points = l.at(0, 0.0);
    let mut packet = vec![Quad([f32::NAN; 4]); 400];
    let still = unsafe { core_actor_still(l.0.as_ptr(), 0, packet.as_mut_ptr()) } as usize;
    let moving = unsafe { core_actor_moving(l.0.as_ptr(), 0, points.as_ptr(), packet.as_mut_ptr().add(still)) } as usize;
    assert!(packet[still + moving].0[0].is_nan() && !packet[still + moving - 1].0[0].is_nan(), "the sizes are those written");
    let (memory, started) = unpacked(&packet[..still + moving]);
    assert_eq!(started, 1);
    // 24 corners, end of packet, PRIM: Gouraud and textured triangles; ST, RGBAQ, XYZ2.
    assert_eq!(memory[0], [24 | 1 << 15, 1 << 14 | 27 << 15 | 3 << 28, 0x512, 0]);
    let index = l.u(52) as usize;
    for i in 0..24 {
        let p = l.u(index + i / 2 * 4) >> (16 * (i % 2)) & 0xffff;
        assert_eq!(memory[1 + i], points[p as usize].0.map(f32::to_bits), "corner {i}");
        assert_eq!(memory[73 + i][..2], [(i as f32).to_bits(), (-(i as f32)).to_bits()]);
        assert_eq!(memory[145 + i], [i as u32, 0, 0, 128]);
    }
}

#[test]
fn sizes_of_packets_hold_for_every_batch() {
    let good = arm(&[Anim { role: 0, loops: true, rate: 1.0, poses: vec![bend(0.7)] }]);
    for n in (3..=24).step_by(3) {
        let mut d = good.clone();
        let batch = u32::from_le_bytes(d[44..48].try_into().unwrap()) as usize;
        for at in [16, batch + 8] {
            d[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        let l = Loaded::new(&d);
        l.check().unwrap();
        let mut packet = vec![Quad([f32::NAN; 4]); 400];
        let still = unsafe { core_actor_still(l.0.as_ptr(), 0, packet.as_mut_ptr()) } as usize;
        assert!(packet[still].0[0].is_nan() && !packet[still - 1].0[0].is_nan(), "{n}");
    }
}

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// Every animation, at many times and blended, keeps every point a number and within reach.
fn play(l: &Loaded, by: f32) -> Result<f32, String> {
    let (count, reach) = (l.u(36) as i32, f32::from_bits(l.u(72)));
    let mut r = Random(77);
    let mut most = 0.0f32;
    for i in 0..count {
        for _ in 0..200 {
            let mut unit = || (r.next() >> 8) as f32 / 16_777_216.0;
            let (t, u, weight) = (unit() * 20.0, unit() * 20.0, unit());
            let other = (r.next() % (count as u32 + 1)) as i32 - 1;
            let p = l.points(&l.bones((i, t), (other, u), weight, [0.0; 3], 0.0));
            for p in &p {
                let far = p.0[..3].iter().map(|v| v * v).sum::<f32>().sqrt();
                // A blend of two poses may reach a little farther than either.
                if !(far <= reach * by) || p.0[3] != 1.0 {
                    return Err(format!("animation {i} at {t} with {other} at {u}: {p:?} is beyond {reach}"));
                }
                most = most.max(far);
            }
        }
    }
    Ok(most / reach)
}

#[test]
fn damaged_actors_are_refused() {
    let good = arm(&[
        Anim { role: 0, loops: true, rate: 15.0, poses: vec![bend(0.0), bend(1.0), bend(0.3)] },
        Anim { role: 1, loops: false, rate: 15.0, poses: vec![bend(0.0), bend(2.0)] },
    ]);
    Loaded::new(&good).check().unwrap();
    for n in 0..good.len() - 16 {
        assert!(Loaded::new(&good[..n]).check().is_err(), "{n} bytes");
    }
    let u = |at: usize| u32::from_le_bytes(good[at..at + 4].try_into().unwrap()) as usize;
    let (texture, batch, corner, index, weight, run, bone, animation) = (u(40), u(44), u(48), u(52), u(56), u(60), u(64), u(68));
    let fields = (0..76).step_by(4).chain((texture..texture + 16).step_by(4)).chain((batch..batch + 12).step_by(4)).chain([corner, corner + 8, index, weight, weight + 12, run, run + 4]);
    for at in fields.chain([bone + 4, bone + 8]).chain((animation..animation + 8).step_by(4)).chain((animation + 12..animation + 44).step_by(4)) {
        let mut bad = good.clone();
        bad[at..at + 4].fill(0xff);
        assert!(Loaded::new(&bad).check().is_err(), "field at {at}");
    }
    // A bone that is its own parent, or a later one's child.
    for (at, v) in [(bone, 0u32), (bone, 1), (bone + 32, 1)] {
        let mut bad = good.clone();
        bad[at..at + 4].copy_from_slice(&v.to_le_bytes());
        assert!(Loaded::new(&bad).check().is_err(), "{v} at {at}");
    }
    // One number that is none, or that cannot be, for each condition; the message says which.
    let (nan, f, bone, two) = (f32::NAN.to_bits(), f32::to_bits, bone + 32, animation + 48);
    let faces = |ahead: [i8; 3], up: [i8; 3]| [(bone + 24, u32::from_le_bytes([ahead[0] as u8, ahead[1] as u8, ahead[2] as u8, 0])), (bone + 28, u32::from_le_bytes([up[0] as u8, up[1] as u8, up[2] as u8, 0]))];
    let one = |at: usize, v: u32| vec![(at, v)];
    let cases: Vec<(Vec<(usize, u32)>, &str)> = [
        (one(20, 0), "too large or empty"), (one(20, 1001), "too large or empty"), (one(8, 9), "too large or empty"), (one(32, 41), "too large or empty"),
        (one(72, 0), "bad size"), (one(72, f(f32::INFINITY)), "bad size"), (one(76, nan), "bad size"),
        (one(corner, nan), "bad texture coordinate"), (one(corner + 4, nan), "bad texture coordinate"), (one(corner + 8, 146 << 16), "too bright"),
        (one(batch + 8, 25), "bad batch"), (one(batch + 8, 27), "batch out of range"), (one(batch + 8, 21), "corners without a batch"),
        (one(bone + 8, nan), "bad bone"), (one(bone + 12, nan), "bad bone"), (one(bone + 16, nan), "bad bone"),
        // Two directions of the length 127, at right angles.
        (faces([0, 0, 0], [0, 127, 0]).to_vec(), "bad bone"), (faces([127, 0, 0], [0, 0, 0]).to_vec(), "bad bone"), (faces([127, 40, 0], [0, 0, 127]).to_vec(), "bad bone"), (faces([127, 0, 0], [0, 40, 127]).to_vec(), "bad bone"),
        (faces([127, 0, 0], [6, 127, 0]).to_vec(), "bad bone"), (faces([127, 0, 0], [-6, 127, 0]).to_vec(), "bad bone"),
        (one(weight + 12, f(0.9)), "weights do not add up"), (one(weight, nan), "bad weight"), (one(run, 2 | 255 << 8 | 4 << 16), "a point on no bone"), (one(run, 2 << 8 | 4 << 16), "a point on no bone"),
        (one(two + 4, 0), "bad animation"), (one(two + 12, 0), "bad animation"), (one(two + 12, f(f32::INFINITY)), "bad animation"), (one(two + 16, nan), "bad animation"), (one(two + 20, nan), "bad animation"),
        (one(two + 24, f(-1.0)), "bad animation"), (one(two + 24, f(f32::INFINITY)), "bad animation"), (one(two + 28, 3), "bad animation"), (one(two + 44, good.len() as u32), "animation out of range"),
    ].to_vec();
    let with = |edits: &[(usize, u32)]| {
        let mut bad = good.clone();
        for (at, v) in edits { bad[*at..*at + 4].copy_from_slice(&v.to_le_bytes()) }
        Loaded::new(&bad).check()
    };
    let wrong: Vec<_> = cases.iter().map(|(edits, says)| (edits, format!("actor: {says}"), with(edits).err().unwrap_or_default())).filter(|c| c.1 != c.2).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    with(&faces([127, 0, 0], [0, -4, 127])).unwrap();
    // Any damage that is accepted must still be safe to play.
    let mut r = Random(7);
    let mut accepted = 0;
    for _ in 0..3000 {
        let mut bad = good.clone();
        for _ in 0..3 {
            let at = if r.next() % 2 == 0 { r.next() as usize % HEADER } else { texture + 1104 + r.next() as usize % (bad.len() - texture - 1104) };
            bad[at] = r.next() as u8;
        }
        let l = Loaded::new(&bad);
        if l.check().is_ok() {
            accepted += 1;
            // It may be out of reach, but it reads nothing outside the file and gives numbers.
            for i in 0..l.u(36) as i32 {
                for t in [0.0, 0.07, 0.4, 1e9] {
                    assert!(l.at(i, t).iter().all(|p| p.0.iter().all(|v| v.is_finite())));
                }
            }
        }
    }
    println!("{accepted} of 3000 accepted");
    assert!(accepted > 100);
}

#[test]
fn hats_combine_valid_and_guard_paths() {
    let make_model = |side: u16, parts: u32, textures: u32| -> Vec<u8> {
        let mut b = vec![0u8; 64];
        let set_u32 = |buf: &mut [u8], at: usize, v: u32| buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let set_f32 = |buf: &mut [u8], at: usize, v: f32| buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
        b[..4].copy_from_slice(b"MODL");
        set_u32(&mut b, 4, 2); // version
        set_u32(&mut b, 8, textures);
        set_u32(&mut b, 12, parts);
        set_u32(&mut b, 16, 1); // batches
        set_u32(&mut b, 20, 3); // corners
        let tex_off = 64u32;
        let part_off = tex_off + textures * 16;
        let batch_off = part_off + parts * 16;
        let pal_off = (batch_off + 48).next_multiple_of(16);
        let idx_off = pal_off + 1024;
        let pkt_off = idx_off + (side as u32 * side as u32).next_multiple_of(16);
        set_u32(&mut b, 24, tex_off);
        set_u32(&mut b, 28, part_off);
        set_u32(&mut b, 32, batch_off);
        set_u32(&mut b, 36, pkt_off);
        b.resize(pkt_off as usize + 8 * 16, 0);
        for t in 0..textures as usize {
            let at = tex_off as usize + t * 16;
            b[at..at + 2].copy_from_slice(&side.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&side.to_le_bytes());
            set_u32(&mut b, at + 4, if t == 0 { 1 } else { 0 }); // kind
            set_u32(&mut b, at + 8, pal_off);
            set_u32(&mut b, at + 12, idx_off);
        }
        for p in 0..parts as usize {
            let at = part_off as usize + p * 16;
            set_u32(&mut b, at, 0);
            set_u32(&mut b, at + 4, 1);
            set_f32(&mut b, at + 8, 10.0);
        }
        let ba = batch_off as usize;
        set_u32(&mut b, ba, 0); // texture
        set_u32(&mut b, ba + 4, pkt_off);
        set_u32(&mut b, ba + 8, 3); // count
        set_f32(&mut b, ba + 12, 256.0); // whole
        set_f32(&mut b, ba + 28, 1.0); // step
        set_f32(&mut b, ba + 32, 1.0); // max[0]
        set_f32(&mut b, ba + 36, 1.0); // max[1]
        set_f32(&mut b, ba + 40, 1.0); // max[2]
        b
    };
    let good = Loaded::new(&make_model(32, 1, 1));
    let two_parts = Loaded::new(&make_model(32, 2, 1));
    let two_tex = Loaded::new(&make_model(32, 1, 2));
    let big = Loaded::new(&make_model(64, 1, 1));
    let mut bad_bytes = make_model(32, 1, 1);
    bad_bytes[0] = b'X';
    let bad = Loaded::new(&bad_bytes);
    let mut out = vec![Quad::default(); 512];
    unsafe {
        let cap = (out.len() * 16) as u32;
        assert_eq!(core_hats_combine(std::ptr::null(), good.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, std::ptr::null(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, good.0.as_ptr(), good.1, std::ptr::null_mut(), cap), 0);
        assert_eq!(core_hats_combine(bad.0.as_ptr(), bad.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, bad.0.as_ptr(), bad.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(two_tex.0.as_ptr(), two_tex.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(two_parts.0.as_ptr(), two_parts.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, two_tex.0.as_ptr(), two_tex.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, two_parts.0.as_ptr(), two_parts.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(big.0.as_ptr(), big.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, big.0.as_ptr(), big.1, out.as_mut_ptr(), cap), 0);
        assert_eq!(core_hats_combine(good.0.as_ptr(), good.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), 16), 0);
        let n = core_hats_combine(good.0.as_ptr(), good.1, good.0.as_ptr(), good.1, out.as_mut_ptr(), cap);
        assert!(n > 2000 && n <= cap, "got {n}");
    }
}

#[test]
#[ignore = "needs ACTORS: paths of converted actors, with ; between them"]
fn converted_actors_play() {
    for path in std::env::var("ACTORS").expect("ACTORS").split(';') {
        let l = Loaded::new(&std::fs::read(path).unwrap());
        l.check().unwrap_or_else(|e| panic!("{path}: {e}"));
        let share = play(&l, 1.1).unwrap_or_else(|e| panic!("{path}: {e}"));
        println!("{path}: {} corners, {} points, {} bones; {share:.3} of its reach", l.u(16), l.u(20), l.u(32));
    }
}
