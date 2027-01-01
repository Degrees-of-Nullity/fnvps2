//! What must hold for a face that moves and a head that turns (docs/invariants.md, 14), on bodies made here and moved by the engine's code.

use actor::file::{Actor, Animation, Bone, Corner, Hold, Point, MOST_SHIFT};
use corecheck as _; // links the C++
use room::{Alpha, Image};
use std::ffi::{c_char, CStr};

type V3 = [f32; 3];
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Quad([f32; 4]);
type Matrix = [Quad; 4];
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Joint {
    turn: [f32; 4],
    at: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Gaze([f32; 5]);
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Turned {
    yaw: f32,
    pitch: f32,
    side: f32,
    up: f32,
    down: f32,
    turn: [f32; 2],
    then: [f32; 2],
    at: V3,
    bones: u32,
    lies: u32,
}
extern "C" {
    fn core_actor_check(a: *const Quad, size: u32) -> *const c_char;
    fn core_turn_between(a: *const f32, b: *const f32, part: f32, out: *mut f32);
    fn core_actor_extent(a: *const Quad) -> f32;
    fn core_actor_points(a: *const Quad, bones: *const Matrix, out: *mut Quad);
    fn core_actor_face(a: *const Quad, bones: *const Matrix, open: f32, shut: f32, points: *mut Quad);
    fn core_pose(a: *const Quad, first: i32, seconds: f32, other: i32, other_seconds: f32, weight: f32, out: *mut Joint);
    fn core_pose_bones(a: *const Quad, pose: *const Joint, feet: *const f32, yaw: f32, out: *mut Matrix);
    fn core_gaze(a: *const Quad, pose: *mut Joint, g: *mut Gaze, to: *const f32, dt: f32, out: *mut Turned) -> bool;
}

/// `LOOK_SPEED` of runtime/core/head.h.
const SPEED: f32 = 240.0 * std::f32::consts::PI / 180.0;

struct Random(u64);
impl Random {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / 16777216.0
    }
    fn within(&mut self, most: f32) -> f32 {
        (self.unit() * 2.0 - 1.0) * most
    }
    fn point(&mut self, most: f32) -> V3 {
        [self.within(most), self.within(most), self.within(most)]
    }
    /// A turn of at most so many radians about any axis.
    fn turn(&mut self, most: f32) -> [f32; 4] {
        let a = self.point(1.0);
        let l = a.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3);
        let half = self.within(most) / 2.0;
        [a[0] / l * half.sin(), a[1] / l * half.sin(), a[2] / l * half.sin(), half.cos()]
    }
}
fn after(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn back(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}
fn turned(q: [f32; 4], v: V3) -> V3 {
    let p = after(after(q, [v[0], v[1], v[2], 0.0]), back(q));
    [p[0], p[1], p[2]]
}

const HEAD: usize = 4;
/// Hips, back, chest, neck and head, whose own axes lie in any way, with points around them, and `poses` for some animations.
fn body(r: &mut Random, animations: usize, bend: f32) -> Actor {
    let origins: [V3; 5] = [[0.0, 0.0, 65.0], [0.0, 0.0, 78.0], [1.0, 0.0, 95.0], [2.0, 0.0, 108.0], [3.0, 0.0, 113.0]];
    let own: Vec<[f32; 4]> = (0..5).map(|_| r.turn(3.1)).collect();
    let local = |i: usize| if i == 0 { (own[0], origins[0]) } else {
        let away = std::array::from_fn(|k| origins[i][k] - origins[i - 1][k]);
        (after(back(own[i - 1]), own[i]), turned(back(own[i - 1]), away))
    };
    let bones = (0..5usize).map(|i| Bone {
        name: 0, parent: (i as usize).checked_sub(1), role: [0, 0, 0, 3, 1][i], at: local(i).1,
        faces: [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]].map(|v| turned(back(own[i]), v)),
    }).collect();
    let points: Vec<Point> = (0..120).map(|i| {
        let first = Hold { bone: if i % 2 == 0 { HEAD } else { i / 2 % 5 }, weight: 1.0, at: r.point(8.0) };
        let shift = if first.bone == HEAD && i % 3 == 0 { [r.point(2.0), if i % 4 == 0 { r.point(1.0) } else { [0.0; 3] }] } else { [[0.0; 3]; 2] };
        Point { first, second: None, normal: [0.0, 0.0, 1.0], shift, unlit: false }
    }).collect();
    let animations = (0..animations).map(|n| Animation {
        role: n as u32, loops: true, rate: 10.0, travel: [0.0; 2],
        poses: (0..7).map(|_| (0..5).map(|i| (after(local(i).0, r.turn(bend)), local(i).1)).collect()).collect(),
    }).collect();
    let triangles = (0..100).map(|i| (0, [i, i + 1, i + 2].map(|p| Corner { point: p, uv: [0.0; 2], color: [128; 3] }))).collect();
    Actor { id: 1, bones, points, animations, triangles, triangle_tags: vec![], hangs: vec![], textures: vec![Image::from_fn(8, 8, |_, _| [9, 9, 9, 255]).index(Alpha::Opaque)], reach: 200.0, height: 120.0 }
}

struct Loaded(Vec<Quad>);
impl Loaded {
    fn new(bytes: &[u8]) -> Result<Loaded, String> {
        let mut v = vec![Quad::default(); bytes.len() / 16 + 1];
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), v.as_mut_ptr().cast(), bytes.len()) };
        let wrong = unsafe { core_actor_check(v.as_ptr(), bytes.len() as u32) };
        if wrong.is_null() { Ok(Loaded(v)) } else { Err(unsafe { CStr::from_ptr(wrong) }.to_str().unwrap().into()) }
    }
    fn word(&self, at: usize) -> u32 {
        self.0[at / 16].0[at / 4 % 4].to_bits()
    }
    fn at(&self) -> *const Quad {
        self.0.as_ptr()
    }
    fn pose(&self, a: (i32, f32), b: (i32, f32), weight: f32) -> [Joint; 5] {
        let mut out = [Joint::default(); 5];
        unsafe { core_pose(self.at(), a.0, a.1, b.0, b.1, weight, out.as_mut_ptr()) };
        out
    }
    fn bones(&self, pose: &[Joint; 5], feet: V3, yaw: f32) -> [Matrix; 5] {
        let mut out = [Matrix::default(); 5];
        unsafe { core_pose_bones(self.at(), pose.as_ptr(), feet.as_ptr(), yaw, out.as_mut_ptr()) };
        out
    }
    fn points(&self, bones: &[Matrix; 5]) -> Vec<Quad> {
        let mut out = vec![Quad::default(); self.word(20) as usize];
        unsafe { core_actor_points(self.at(), bones.as_ptr(), out.as_mut_ptr()) };
        out
    }
    fn face(&self, bones: &[Matrix; 5], open: f32, shut: f32, points: &mut [Quad]) {
        unsafe { core_actor_face(self.at(), bones.as_ptr(), open, shut, points.as_mut_ptr()) };
    }
    fn gaze(&self, pose: &mut [Joint; 5], g: &mut Gaze, to: Option<V3>, dt: f32) -> Turned {
        let mut out = Turned::default();
        assert!(unsafe { core_gaze(self.at(), pose.as_mut_ptr(), g, to.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()), dt, &mut out) });
        out
    }
}
fn bits(points: &[Quad]) -> Vec<[u32; 4]> {
    points.iter().map(|p| p.0.map(f32::to_bits)).collect()
}

/// 19.1
#[test]
fn a_face_at_rest_is_where_it_always_was() {
    let mut r = Random(5);
    for _ in 0..200 {
        let l = Loaded::new(&body(&mut r, 3, 0.5).write().unwrap()).unwrap();
        let pose = l.pose((0, r.unit() * 2.0), (1, r.unit()), r.unit());
        let mut looks = pose;
        l.gaze(&mut looks, &mut Gaze::default(), None, 0.033);
        assert_eq!(looks, pose, "a head that looks at nobody");
        let bones = l.bones(&pose, r.point(500.0), r.within(3.1));
        let (still, mut face) = (l.points(&bones), l.points(&bones));
        l.face(&bones, 0.0, 0.0, &mut face);
        assert_eq!(bits(&face), bits(&still));
    }
}

/// 19.2
#[test]
fn a_face_moves_as_far_as_its_table_says_and_nothing_else_does() {
    let mut r = Random(6);
    for _ in 0..200 {
        let a = body(&mut r, 2, 0.5);
        let l = Loaded::new(&a.write().unwrap()).unwrap();
        let (feet, yaw, open, shut) = (r.point(300.0), r.within(3.1), r.unit(), r.unit());
        let bones = l.bones(&l.pose((0, r.unit()), (-1, 0.0), 0.0), feet, yaw);
        let still = l.points(&bones);
        let mut face = still.clone();
        l.face(&bones, open, shut, &mut face);
        // The points are written in the order of their bones.
        let mut order: Vec<&Point> = a.points.iter().collect();
        order.sort_by_key(|p| p.first.bone);
        let mut moved = 0;
        for ((s, f), p) in still.iter().zip(&face).zip(order) {
            let by: V3 = std::array::from_fn(|k| p.shift[0][k] * open + p.shift[1][k] * shut);
            let m = &bones[HEAD];
            for k in 0..3 {
                let there = (0..3).map(|c| m[c].0[k] * by[c]).sum::<f32>();
                assert!((f.0[k] - s.0[k] - there).abs() < 2e-3, "{} and not {there}", f.0[k] - s.0[k]);
            }
            moved += u32::from(s != f);
            if p.shift == [[0.0; 3]; 2] {
                assert_eq!(s, f);
            }
        }
        assert!(moved > 10);
    }
}

/// 19.3
#[test]
fn whatever_face_and_head_do_nothing_leaves_the_extent() {
    let mut r = Random(7);
    let mut closest = f32::MAX;
    for _ in 0..400 {
        let l = Loaded::new(&body(&mut r, 3, 1.5).write().unwrap()).unwrap();
        let extent = unsafe { core_actor_extent(l.at()) };
        for _ in 0..10 {
            let mut pose = l.pose((r.unit() as i32, r.unit() * 3.0), (2, r.unit()), r.unit());
            let mut g = Gaze([r.within(6.0), r.within(6.0), 0.0, 0.0, 0.0]);
            let to = r.point(300.0);
            l.gaze(&mut pose, &mut g, Some(to), 0.03);
            let bones = l.bones(&pose, [0.0; 3], r.within(3.1));
            let mut points = l.points(&bones);
            l.face(&bones, r.unit() * 1.5, r.unit() * 1.5, &mut points);
            let most = points.iter().map(|p| p.0[..3].iter().map(|v| v * v).sum::<f32>().sqrt()).fold(0.0, f32::max);
            assert!(most <= extent, "{most} of {extent}");
            closest = closest.min(extent - most);
        }
    }
    println!("{closest} units were left at the nearest");
}

/// 19.4 and 19.5
#[test]
fn a_head_keeps_its_limits_and_its_pace_wherever_the_player_is() {
    let mut r = Random(8);
    let (mut steps, mut at_limit, mut leans) = (0u32, 0u32, 0u32);
    for seed in 0..300 {
        let bend = if seed % 3 == 0 { 0.9 } else { 0.15 };
        let l = Loaded::new(&body(&mut r, 3, bend).write().unwrap()).unwrap();
        let mut g = Gaze::default();
        let (mut now, mut before, mut mix, mut time) = (0, 1, 1.0f32, 0.0);
        let mut to = r.point(200.0);
        let mut last: Option<Turned> = None;
        for i in 0..400 {
            if i % 37 == 0 {
                (before, now, mix) = (now, (r.unit() * 3.0) as i32, 0.0); // another animation, which takes over as in people.cpp
            }
            if r.unit() < 0.03 {
                to = r.point(200.0); // and the player is somewhere else at once
            }
            let dt = [1.0 / 60.0, 1.0 / 30.0, 0.1][(r.unit() * 3.0) as usize];
            time += dt;
            mix = (mix + dt / 0.25).min(1.0);
            let walks = [to[0] + (time * 2.0).sin() * 40.0, to[1] + (time * 1.7).cos() * 40.0, to[2] + 100.0];
            let mut pose = l.pose((now, time), (before, time + 0.3), 1.0 - mix);
            let t = l.gaze(&mut pose, &mut g, Some(walks).filter(|_| i % 100 < 80), dt);
            let level = t.yaw.abs() < 1.4 && t.pitch.abs() < 1.2;
            // A turn of the whole neck, however the animation bends it.
            let goes = [t.yaw + t.turn[0], t.pitch + t.turn[1]];
            assert!(goes[0] <= t.side.max(t.yaw) + 1e-4 && goes[0] >= (-t.side).min(t.yaw) - 1e-4, "{t:?}");
            assert!(goes[1] <= t.up.max(t.pitch) + 1e-4 && goes[1] >= (-t.down).min(t.pitch) - 1e-4, "{t:?}");
            assert!(t.side <= 60.1f32.to_radians() && t.up <= 75.1f32.to_radians() && t.down <= 60.1f32.to_radians());
            if level && goes[0].abs() < 1.4 && goes[1].abs() < 1.4 {
                assert!((t.then[0] - goes[0]).abs() < 3e-3 && (t.then[1] - goes[1]).abs() < 3e-3, "the face points elsewhere: {t:?}");
                at_limit += u32::from((goes[0].abs() - t.side).abs() < 1e-3);
            }
            leans += u32::from(t.side < 0.9);
            if let Some(b) = last {
                let limits = (t.side - b.side).abs().max((t.up - b.up).abs()).max((t.down - b.down).abs());
                for (k, from) in [t.yaw - b.yaw, t.pitch - b.pitch].into_iter().enumerate() {
                    assert!((t.turn[k] - b.turn[k]).abs() <= SPEED * dt + from.abs() + limits + 1e-4, "a jump: {b:?} {t:?} in {dt}");
                }
            }
            last = Some(t);
            steps += 1;
        }
    }
    println!("{steps} steps, {at_limit} at a limit, {leans} with a back that leans");
    assert!(at_limit > 1000 && leans > 1000);
}

/// 19.4: and it does look there.
#[test]
fn a_head_ends_up_looking_at_the_player_and_the_neck_takes_its_share() {
    let mut r = Random(9);
    let mut beside = 0.0f32;
    for _ in 0..300 {
        let l = Loaded::new(&body(&mut r, 1, 0.1).write().unwrap()).unwrap();
        let still = l.pose((0, 0.2), (-1, 0.0), 0.0);
        let (yaw, far) = (r.within(0.8), 60.0 + r.unit() * 200.0);
        let to = [far * yaw.cos(), far * yaw.sin(), 113.0 + r.within(0.1) * far];
        let mut g = Gaze::default();
        let (mut pose, mut t) = (still, Turned::default());
        for _ in 0..90 {
            pose = still;
            t = l.gaze(&mut pose, &mut g, Some(to), 1.0 / 30.0);
        }
        let bones = l.bones(&pose, [0.0; 3], 0.0);
        let head = &bones[HEAD];
        let ahead = &l.word(64); // the table of bones
        let own = l.word(*ahead as usize + HEAD * 32 + 24).to_le_bytes();
        let looks: V3 = std::array::from_fn(|k| (0..3).map(|c| head[c].0[k] * f32::from(own[c] as i8) / 127.0).sum());
        let l0 = looks.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way: V3 = std::array::from_fn(|k| to[k] - t.at[k]);
        let l1 = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let cos: f32 = (0..3).map(|k| way[k] / l1 * looks[k] / l0).sum();
        // Bending the neck carries the head a few units aside.
        beside = beside.max(cos.min(1.0).acos() * far);
        assert!(cos.min(1.0).acos() * far < 7.0, "{:.1} degrees beside from {far} units", cos.min(1.0).acos().to_degrees());
        assert_eq!(t.bones, 2);
        // What the neck did, against all of it.
        let (n, all) = (between(still[3].turn, pose[3].turn), t.turn[0].abs().max(t.turn[1].abs()));
        assert!(n <= 0.4 * (t.turn[0].hypot(t.turn[1])) + 0.02 && n >= 0.3 * all - 0.02, "{n} of {all}");
    }
    println!("it looks at most {beside} units beside the player");
}
fn between(a: [f32; 4], b: [f32; 4]) -> f32 {
    let d = after(back(a), b);
    2.0 * d[3].abs().min(1.0).acos()
}

/// 19.4: who lies keeps the head as it is.
#[test]
fn who_lies_turns_no_head() {
    let mut r = Random(12);
    let h = std::f32::consts::FRAC_1_SQRT_2;
    for i in 0..200 {
        let l = Loaded::new(&body(&mut r, 1, 0.1).write().unwrap()).unwrap();
        let mut still = l.pose((0, 0.2), (-1, 0.0), 0.0);
        // On the back, the face, one side and the other.
        still[0].turn = after([[0.0, -h, 0.0, h], [0.0, h, 0.0, h], [h, 0.0, 0.0, h], [-h, 0.0, 0.0, h]][i % 4], still[0].turn);
        let (mut g, to) = (Gaze::default(), r.point(200.0));
        for _ in 0..60 {
            let mut pose = still;
            let t = l.gaze(&mut pose, &mut g, Some(to), 1.0 / 30.0);
            assert_eq!(t.turn, [0.0; 2], "{i}: {t:?}");
            assert_eq!(pose, still);
        }
    }
}

/// 19.5: somebody straight behind who sways a little does not make a head go from one shoulder to the other.
#[test]
fn a_head_stays_over_one_shoulder() {
    let mut r = Random(13);
    for _ in 0..200 {
        let l = Loaded::new(&body(&mut r, 1, 0.1).write().unwrap()).unwrap();
        let still = l.pose((0, 0.2), (-1, 0.0), 0.0);
        let mut g = Gaze::default();
        let first = if r.unit() < 0.5 { -1.0 } else { 1.0 };
        for i in 0..200 {
            let sways = if i < 60 || i / 20 % 2 == 0 { first } else { -first };
            let mut pose = still;
            let t = l.gaze(&mut pose, &mut g, Some([-150.0, 30.0 * sways, 113.0]), 1.0 / 30.0);
            assert!(i < 60 || (t.yaw + t.turn[0]) * first > 0.5, "{i}: {t:?}");
        }
    }
}

/// 19.11: between two turns the short way is taken, whichever sign they are written with.
#[test]
fn one_turn_passes_into_another_by_the_short_way() {
    let mut r = Random(14);
    for _ in 0..2000 {
        let (a, b, part) = (r.turn(3.0), r.turn(3.0), r.unit());
        let b = if r.unit() < 0.5 { b.map(|v| -v) } else { b };
        let mut c = [0.0; 4];
        unsafe { core_turn_between(a.as_ptr(), b.as_ptr(), part, c.as_mut_ptr()) };
        let all = between(a, b);
        assert!((between(a, c) + between(c, b) - all).abs() < 4e-3 && (part > 0.5) == (between(a, c) > all / 2.0) || all < 0.02 || (part - 0.5).abs() < 0.01, "{a:?} {b:?} {part}");
    }
}

/// 19.6
#[test]
fn a_damaged_face_is_refused() {
    let mut r = Random(10);
    let mut a = body(&mut r, 1, 0.1);
    let good = a.write().unwrap();
    assert!(Loaded::new(&good).is_ok());
    let word = |at: usize| u32::from_le_bytes(good[at..at + 4].try_into().unwrap()) as usize;
    let (table, opens) = (word(88), word(92) & 0xffff);
    assert!(opens > 5 && word(92) >> 16 > 3);
    let with = |change: &dyn Fn(&mut Vec<u8>)| { let mut d = good.clone(); change(&mut d); Loaded::new(&d).err().unwrap_or_default() };
    assert_eq!(with(&|d| d[table..table + 2].copy_from_slice(&120u16.to_le_bytes())), "actor: bad face", "a point that is not there");
    assert_eq!(with(&|d| d.copy_within(table..table + 2, table + 8)), "actor: bad face", "one twice");
    assert_eq!(with(&|d| d[88..92].copy_from_slice(&(good.len() as u32 - 8).to_le_bytes())), "actor: table out of range");
    assert_eq!(with(&|d| d[88..92].copy_from_slice(&(table as u32 + 2).to_le_bytes())), "actor: table out of range");
    assert_eq!(with(&|d| d[92..96].fill(255)), "actor: table out of range");
    let bone = word(64) + HEAD * 32;
    assert_eq!(with(&|d| d[bone + 4] = 0), "actor: a face without a head");
    assert_eq!(with(&|d| d[bone + 24] = d[bone + 24].wrapping_add(90)), "actor: bad bone", "ahead is no direction");
    assert_eq!(with(&|d| d.copy_within(bone + 24..bone + 27, bone + 28)), "actor: bad bone", "up lies ahead");
    a.points[0].shift[0] = [MOST_SHIFT + 1.0, 0.0, 0.0];
    assert!(a.write().is_err());
}
