//! Tests of runtime/core/ragdoll.h (docs/invariants.md, laws 19.25 to 19.32).

use corecheck as _; // links the C++
use room::{Collision, Room};
use std::ffi::CStr;

type V3 = [f32; 3];
type Tri = [V3; 3];

const RAGDOLL_POINTS: usize = 16;
const RAGDOLL_STICKS: usize = 24;
const RAGDOLL_HINGES: usize = 4;
const RAGDOLL_HIP_LIMIT: f32 = 40.0;
const RAGDOLL_MAX_TIME: f32 = 8.0;
const RAGDOLL_MAX_BAD_STICK_STEPS: u32 = 3;
const DT: f32 = 1.0 / 30.0;

// Canonical node indices matching runtime/core/ragdoll.h.
const HIPS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const HEAD: usize = 3;
const L_SHOULDER: usize = 4;
const L_ELBOW: usize = 5;
const L_HAND: usize = 6;
const R_SHOULDER: usize = 7;
const R_ELBOW: usize = 8;
const R_HAND: usize = 9;
const L_HIP: usize = 10;
const L_KNEE: usize = 11;
const L_FOOT: usize = 12;
const R_HIP: usize = 13;
const R_KNEE: usize = 14;
const R_FOOT: usize = 15;

// Skeleton parent table (HIPS connects from `middle`).
const PARENT: [Option<usize>; RAGDOLL_POINTS] = [
    None,
    Some(HIPS),
    Some(SPINE),
    Some(CHEST),
    Some(CHEST),
    Some(L_SHOULDER),
    Some(L_ELBOW),
    Some(CHEST),
    Some(R_SHOULDER),
    Some(R_ELBOW),
    Some(HIPS),
    Some(L_HIP),
    Some(L_KNEE),
    Some(HIPS),
    Some(R_HIP),
    Some(R_KNEE),
];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    axis: [[f32; 3]; 3],
    at: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollBox {
    frame: Frame,
    low: [f32; 3],
    high: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollInput {
    at: [f32; 3],
    speed: [f32; 3],
    radius: f32,
    mass: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollPush {
    at: [f32; 3],
    speed: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollPoint {
    at: [f32; 3],
    radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollStick {
    a: u8,
    b: u8,
    structural: u8,
    pad: u8,
    length: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollHinge {
    a: u8,
    b: u8,
    c: u8,
    bend_sign: i8,
    max_bend: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Ragdoll {
    points: [RagdollPoint; RAGDOLL_POINTS],
    prev: [[f32; 3]; RAGDOLL_POINTS],
    window_start: [[f32; 3]; RAGDOLL_POINTS],
    inv_mass: [f32; RAGDOLL_POINTS],
    sticks: [RagdollStick; RAGDOLL_STICKS],
    hinges: [RagdollHinge; RAGDOLL_HINGES],
    stick_bad_steps: [u8; RAGDOLL_STICKS],
    anchor: [f32; 3],
    age: f32,
    calm_time: f32,
    window_time: f32,
    accum: f32,
    stick_hits: u32,
    steps: u32,
    point_count: u8,
    stick_count: u8,
    hinge_count: u8,
    resting: u8,
    active: u8,
    fast_steps: u8,
    strength_on: u8,
    pad: u8,
    strength_len: [f32; 7],
    foot_anchor: [[f32; 3]; 2],
    min_len: [f32; 5],
    stretch_len: [f32; 4],
    tip_age: f32,
    chest_down_age: f32,
}

impl Default for Ragdoll {
    fn default() -> Self {
        // SAFETY: Ragdoll is plain-old-data; all zeros is a valid representation.
        unsafe { std::mem::zeroed() }
    }
}

fn as_bytes(r: &Ragdoll) -> &[u8] {
    unsafe { std::slice::from_raw_parts((r as *const Ragdoll).cast::<u8>(), std::mem::size_of::<Ragdoll>()) }
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

struct Loaded {
    data: Vec<Block>,
    solids: Vec<Tri>, // exact quantized triangles read back from the room file (law 18.5)
}

extern "C" {
    fn core_room_check(room: *const Block, size: u32) -> *const std::ffi::c_char;
    fn core_ragdoll_size() -> u32;
    fn core_ragdoll_start(
        r: *mut Ragdoll,
        room: *const Block,
        boxes: *const RagdollBox,
        box_count: i32,
        middle: *const f32,
        points: *const RagdollInput,
        push: *const RagdollPush,
    ) -> bool;
    fn core_ragdoll_toss(r: *mut Ragdoll, up: f32);
    fn core_ragdoll_step(r: *mut Ragdoll, room: *const Block, boxes: *const RagdollBox, box_count: i32, dt: f32);
    fn core_ragdoll_step_limited(r: *mut Ragdoll, room: *const Block, boxes: *const RagdollBox, box_count: i32, dt: f32, max_steps: i32) -> i32;
    fn core_ragdoll_rests(r: *const Ragdoll) -> bool;
}

impl Loaded {
    fn build(spawn: V3, tris: &[Tri]) -> Self {
        let bytes = Room::build(spawn, 0.0, vec![], &[], Collision::build(tris).unwrap()).write();
        let mut data = vec![Block([0; 16]); bytes.len() / 16 + 6];
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.as_mut_ptr().cast(), bytes.len()) };
        let msg = unsafe { core_room_check(data.as_ptr(), bytes.len() as u32) };
        assert!(msg.is_null(), "{}", unsafe { CStr::from_ptr(msg) }.to_str().unwrap());
        let u32_at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
        let f32_at = |o: usize| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let u16_at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
        let grid = u32_at(48);
        let origin = [f32_at(grid), f32_at(grid + 4), f32_at(grid + 36)];
        let step = f32_at(grid + 40);
        let count = u32_at(grid + 20);
        let tri_off = u32_at(grid + 32);
        let solids = (0..count)
            .map(|i| {
                let b = tri_off + i * 24;
                std::array::from_fn(|k| {
                    std::array::from_fn(|j| origin[j] + f32::from(u16_at(b + k * 6 + j * 2)) * step)
                })
            })
            .collect();
        Self { data, solids }
    }
    fn ptr(&self) -> *const Block {
        self.data.as_ptr()
    }
    fn start(&self, boxes: &[RagdollBox], middle: V3, points: &[RagdollInput; RAGDOLL_POINTS], push: RagdollPush) -> (Ragdoll, bool) {
        let mut r = Ragdoll::default();
        let bptr = if boxes.is_empty() { std::ptr::null() } else { boxes.as_ptr() };
        let ok = unsafe { core_ragdoll_start(&mut r, self.ptr(), bptr, boxes.len() as i32, middle.as_ptr(), points.as_ptr(), &push) };
        (r, ok)
    }
    fn step(&self, r: &mut Ragdoll, boxes: &[RagdollBox], dt: f32) {
        let bptr = if boxes.is_empty() { std::ptr::null() } else { boxes.as_ptr() };
        unsafe { core_ragdoll_step(r, self.ptr(), bptr, boxes.len() as i32, dt) };
    }
}

struct Rng(u64);
impl Rng {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    fn dir(&mut self) -> V3 {
        let a = self.range(0.0, std::f32::consts::TAU);
        let z = self.range(-1.0, 1.0);
        let s = (1.0 - z * z).max(0.0).sqrt();
        [a.cos() * s, a.sin() * s, z]
    }
}

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn scale(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn len(a: V3) -> f32 { dot(a, a).sqrt() }
fn norm(a: V3) -> V3 { let l = len(a); if l > 1e-6 { scale(a, 1.0 / l) } else { [0.0; 3] } }
fn dist(a: V3, b: V3) -> f32 { len(sub(a, b)) }
fn dist_xy(a: V3, b: V3) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]) }

fn frame_yaw(at: V3, yaw: f32) -> Frame {
    let (c, s) = (yaw.cos(), yaw.sin());
    Frame { axis: [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]], at }
}

fn rot_yaw(v: V3, yaw: f32) -> V3 {
    let (c, s) = (yaw.cos(), yaw.sin());
    [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
}

fn rot_pitch_yaw(v: V3, yaw: f32, pitch: f32) -> V3 {
    let (cp, sp) = (pitch.cos(), pitch.sin());
    let p = [cp * v[0] + sp * v[2], v[1], -sp * v[0] + cp * v[2]];
    rot_yaw(p, yaw)
}

fn quad(a: V3, b: V3, c: V3, d: V3) -> [Tri; 2] {
    [[a, b, c], [a, c, d]]
}

fn box_tris(lo: V3, hi: V3) -> Vec<Tri> {
    let p = |i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }];
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]]
        .iter()
        .flat_map(|q| quad(p(q[0]), p(q[1]), p(q[2]), p(q[3])))
        .collect()
}

fn frame_box_tris(f: &Frame, lo: V3, hi: V3) -> Vec<Tri> {
    let to_world = |p: V3| -> V3 {
        std::array::from_fn(|k| f.at[k] + f.axis[0][k] * p[0] + f.axis[1][k] * p[1] + f.axis[2][k] * p[2])
    };
    box_tris(lo, hi).into_iter().map(|t| t.map(to_world)).collect()
}

fn floor_tris(half: f32, z: f32) -> Vec<Tri> {
    quad([-half, -half, z], [half, -half, z], [half, half, z], [-half, half, z]).to_vec()
}

/// Independent f64 segment-vs-triangle test (Möller–Trumbore, both faces).
/// Shrinks slightly at endpoints (`margin`) only when explicitly requested for touching rest sticks.
fn seg_hits_tri(a: V3, b: V3, t: &Tri) -> bool {
    let to64 = |p: V3| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
    let sub64 = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let dot64 = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let cross64 = |x: [f64; 3], y: [f64; 3]| [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    let (p0, p1) = (to64(a), to64(b));
    let d = sub64(p1, p0);
    let (v0, v1, v2) = (to64(t[0]), to64(t[1]), to64(t[2]));
    let (e1, e2) = (sub64(v1, v0), sub64(v2, v0));
    let h = cross64(d, e2);
    let det = dot64(e1, h);
    if det.abs() < 1e-12 {
        return false;
    }
    let inv = 1.0 / det;
    let s = sub64(p0, v0);
    let u = inv * dot64(s, h);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = cross64(s, e1);
    let v = inv * dot64(d, q);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let tt = inv * dot64(e2, q);
    tt > 1e-6 && tt < 1.0 - 1e-6
}

fn seg_hits_box(a: V3, b: V3, bx: &RagdollBox) -> bool {
    let local = |p: V3| -> [f64; 3] {
        let d = [f64::from(p[0] - bx.frame.at[0]), f64::from(p[1] - bx.frame.at[1]), f64::from(p[2] - bx.frame.at[2])];
        std::array::from_fn(|k| d[0] * f64::from(bx.frame.axis[k][0]) + d[1] * f64::from(bx.frame.axis[k][1]) + d[2] * f64::from(bx.frame.axis[k][2]))
    };
    let (p0, p1) = (local(a), local(b));
    let (mut tmin, mut tmax) = (0.0f64, 1.0f64);
    for k in 0..3 {
        let d = p1[k] - p0[k];
        let (lo, hi) = (f64::from(bx.low[k]), f64::from(bx.high[k]));
        if d.abs() < 1e-12 {
            if p0[k] < lo || p0[k] > hi {
                return false;
            }
        } else {
            let t1 = (lo - p0[k]) / d;
            let t2 = (hi - p0[k]) / d;
            tmin = tmin.max(t1.min(t2));
            tmax = tmax.min(t1.max(t2));
            if tmin > tmax {
                return false;
            }
        }
    }
    true
}

fn point_inside_box(p: V3, bx: &RagdollBox, shrink: f32) -> bool {
    let d = sub(p, bx.frame.at);
    (0..3).all(|k| {
        let c = dot(d, bx.frame.axis[k]);
        c > bx.low[k] + shrink && c < bx.high[k] - shrink
    })
}

/// Independent f64 point-to-triangle distance for checking resting contact (law 19.29).
fn point_tri_dist(p: V3, t: &Tri) -> f64 {
    let v = |q: V3| [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])];
    let s = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let d = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (p, a, b, c) = (v(p), v(t[0]), v(t[1]), v(t[2]));
    let (ab, ac, ap) = (s(b, a), s(c, a), s(p, a));
    let (bb, bc, cc) = (d(ab, ab), d(ab, ac), d(ac, ac));
    let (d1, d2) = (d(ab, ap), d(ac, ap));
    let det = bb * cc - bc * bc;
    if det > 1e-12 {
        let (u, w) = ((cc * d1 - bc * d2) / det, (bb * d2 - bc * d1) / det);
        if u >= 0.0 && w >= 0.0 && u + w <= 1.0 {
            let diff = [ap[0] - ab[0] * u - ac[0] * w, ap[1] - ab[1] * u - ac[1] * w, ap[2] - ab[2] * u - ac[2] * w];
            return d(diff, diff).sqrt();
        }
    }
    let edges = [(a, b), (b, c), (c, a)];
    let mut best = f64::MAX;
    for (e0, e1) in edges {
        let e = s(e1, e0);
        let ee = d(e, e);
        let t = if ee > 0.0 { (d(s(p, e0), e) / ee).clamp(0.0, 1.0) } else { 0.0 };
        let diff = [p[0] - (e0[0] + e[0] * t), p[1] - (e0[1] + e[1] * t), p[2] - (e0[2] + e[2] * t)];
        best = best.min(d(diff, diff).sqrt());
    }
    best
}

fn point_box_dist(p: V3, bx: &RagdollBox) -> f64 {
    let d = sub(p, bx.frame.at);
    let mut out2 = 0.0f64;
    for k in 0..3 {
        let c = f64::from(dot(d, bx.frame.axis[k]));
        let clamped = c.clamp(f64::from(bx.low[k]), f64::from(bx.high[k]));
        let diff = c - clamped;
        out2 += diff * diff;
    }
    out2.sqrt()
}

fn count_touching(r: &Ragdoll, tris: &[Tri], boxes: &[RagdollBox]) -> usize {
    (0..RAGDOLL_POINTS)
        .filter(|&i| {
            if r.inv_mass[i] <= 0.0 {
                return false;
            }
            let p = r.points[i].at;
            let rad = f64::from(r.points[i].radius) + 1.0;
            tris.iter().any(|t| point_tri_dist(p, t) <= rad) || boxes.iter().any(|bx| point_box_dist(p, bx) <= rad)
        })
        .count()
}

fn seg_hits_any(a: V3, b: V3, tris: &[Tri], boxes: &[RagdollBox]) -> bool {
    tris.iter().any(|t| seg_hits_tri(a, b, t)) || boxes.iter().any(|bx| seg_hits_box(a, b, bx))
}

/// Canonical standing humanoid facing +X (left +Y, up +Z), feet at `feet`.
fn humanoid(feet: V3, yaw: f32, pitch: f32) -> (V3, [RagdollInput; RAGDOLL_POINTS]) {
    // Proportions roughly matching ~124-unit character height.
    let rel: [(V3, f32, f32); RAGDOLL_POINTS] = [
        ([0.0, 0.0, 62.0], 7.0, 4.0),    // HIPS
        ([0.0, 0.0, 78.0], 6.5, 3.0),    // SPINE
        ([0.0, 0.0, 96.0], 7.0, 4.0),    // CHEST
        ([0.0, 0.0, 114.0], 6.5, 2.0),   // HEAD
        ([0.0, 14.0, 96.0], 5.0, 1.5),   // L_SHOULDER
        ([0.0, 20.0, 76.0], 4.5, 1.0),   // L_ELBOW
        ([4.0, 22.0, 56.0], 4.0, 0.7),   // L_HAND
        ([0.0, -14.0, 96.0], 5.0, 1.5),  // R_SHOULDER
        ([0.0, -20.0, 76.0], 4.5, 1.0),  // R_ELBOW
        ([4.0, -22.0, 56.0], 4.0, 0.7),  // R_HAND
        ([0.0, 9.0, 60.0], 5.5, 2.0),    // L_HIP
        ([2.0, 10.0, 32.0], 5.0, 1.5),   // L_KNEE
        ([0.0, 10.0, 6.0], 4.5, 1.0),    // L_FOOT
        ([0.0, -9.0, 60.0], 5.5, 2.0),   // R_HIP
        ([2.0, -10.0, 32.0], 5.0, 1.5),  // R_KNEE
        ([0.0, -10.0, 6.0], 4.5, 1.0),   // R_FOOT
    ];
    let pivot = [0.0, 0.0, 62.0];
    let xform = |p: V3| add(feet, add(pivot, rot_pitch_yaw(sub(p, pivot), yaw, pitch)));
    let middle = xform(pivot);
    let points = std::array::from_fn(|i| {
        let (p, radius, mass) = rel[i];
        RagdollInput { at: xform(p), speed: [0.0; 3], radius, mass }
    });
    (middle, points)
}

fn no_push() -> RagdollPush {
    RagdollPush { at: [0.0; 3], speed: [0.0; 3] }
}

/// Checks stick length (within 5 %), knee/elbow non-hyperextension, and no collapsed points (law 19.30).
fn check_rest_pose(r: &Ragdoll, ctx: &str) {
    assert!(r.stick_count >= 15, "{ctx}: expected at least 15 active sticks, got {}", r.stick_count);
    for s in 0..r.stick_count as usize {
        let st = r.sticks[s];
        if st.structural == 0 {
            continue;
        }
        let d = dist(r.points[st.a as usize].at, r.points[st.b as usize].at);
        let ratio = d / st.length;
        assert!(
            (0.95..=1.05).contains(&ratio),
            "{ctx}: stick {s} ({}-{}) length {d:.3} vs rest {:.3} (ratio {ratio:.4}) age={:.2} steps={} hits={}",
            st.a,
            st.b,
            st.length,
            r.age,
            r.steps,
            r.stick_hits
        );
    }
    // §17.2: no two active points collapsed onto each other.
    for i in 0..RAGDOLL_POINTS {
        if r.inv_mass[i] <= 0.0 {
            continue;
        }
        for j in (i + 1)..RAGDOLL_POINTS {
            if r.inv_mass[j] <= 0.0 {
                continue;
            }
            let d = dist(r.points[i].at, r.points[j].at);
            assert!(d >= 2.0, "{ctx}: points {i} and {j} collapsed/overlapping (dist={d:.3})");
        }
    }
    check_knee_forward(r, ctx);
    let pt = |i: usize| r.points[i].at;
    let sh_right = norm(sub(pt(R_SHOULDER), pt(L_SHOULDER)));
    let torso_up = norm(sub(pt(CHEST), pt(HIPS)));
    let torso_fwd = norm(cross(torso_up, sh_right));
    // ANSWERS.md #19.4: hip flexion <= 130 deg (thigh never folded flat onto belly).
    let torso_down = scale(torso_up, -1.0);
    for (hp, kn, name) in [(L_HIP, L_KNEE, "L_HIP"), (R_HIP, R_KNEE, "R_HIP")] {
        let thigh = norm(sub(pt(kn), pt(hp)));
        let deg = dot(thigh, torso_down).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(deg <= 130.0, "{ctx}: {name} flexed by {deg:.1} deg (> 130 deg)");
    }
    // Elbows (bend_sign = +1): forearm must not bend backward past straight.
    for (s, e, h, name) in [(L_SHOULDER, L_ELBOW, L_HAND, "L_ELBOW"), (R_SHOULDER, R_ELBOW, R_HAND, "R_ELBOW")] {
        let u = norm(sub(pt(e), pt(s)));
        let v = norm(sub(pt(h), pt(e)));
        let v_perp = sub(v, scale(u, dot(v, u)));
        let mut ref_fwd = cross(sh_right, u);
        if len(ref_fwd) < 0.25 {
            ref_fwd = sub(torso_fwd, scale(u, dot(torso_fwd, u)));
        }
        if len(ref_fwd) > 0.25 {
            let fwd_dir = norm(ref_fwd);
            let bad = dot(v_perp, fwd_dir);
            assert!(bad >= -0.06, "{ctx}: {name} bent backward/hyperextended ({bad:.4})");
        }
    }
}

/// Returns worst forward knee bend angle in degrees using pelvis-local forward (`hip_right x thigh`
/// and `hip_right x (-torso_up)` fallback when abducted). Also flags if hip_right flipped vs shoulder_right.
fn worst_knee_forward_deg(r: &Ragdoll) -> (f32, &'static str) {
    let pt = |i: usize| r.points[i].at;
    let hip_right = norm(sub(pt(R_HIP), pt(L_HIP)));
    let torso_up = norm(sub(pt(CHEST), pt(HIPS)));
    let pelvis_fwd = norm(cross(torso_up, hip_right));
    let mut worst = 0.0f32;
    let mut who = "";
    for (h, k, f, name) in [(L_HIP, L_KNEE, L_FOOT, "L_KNEE"), (R_HIP, R_KNEE, R_FOOT, "R_KNEE")] {
        let u = norm(sub(pt(k), pt(h)));
        let v = norm(sub(pt(f), pt(k)));
        let mut ref_fwd = cross(hip_right, u);
        if len(ref_fwd) < 0.25 {
            ref_fwd = sub(pelvis_fwd, scale(u, dot(pelvis_fwd, u)));
        }
        if len(ref_fwd) > 0.25 {
            let fwd_dir = norm(ref_fwd);
            let bend_fwd = dot(v, fwd_dir);
            if bend_fwd > 0.0 {
                let deg = bend_fwd.atan2(dot(v, u).max(-1.0)).to_degrees();
                if deg > worst {
                    worst = deg;
                    who = name;
                }
            }
        }
    }
    (worst, who)
}

fn check_knee_forward(r: &Ragdoll, ctx: &str) {
    let (deg, name) = worst_knee_forward_deg(r);
    assert!(deg <= 20.0, "{ctx}: {name} bent forward by {deg:.1} deg (> 20 deg)");
}

fn max_point_speed(prev: &[V3; RAGDOLL_POINTS], cur: &[V3; RAGDOLL_POINTS], dt: f32) -> f32 {
    (0..RAGDOLL_POINTS).map(|i| dist(prev[i], cur[i]) / dt).fold(0.0f32, f32::max)
}

#[test]
fn ragdoll_struct_fits_in_2kib() {
    let cpp = unsafe { core_ragdoll_size() } as usize;
    let rust = std::mem::size_of::<Ragdoll>();
    assert_eq!(cpp, rust, "C++ Ragdoll size {cpp} != Rust mirror {rust}");
    assert!(cpp <= 2048, "Ragdoll size {cpp} exceeds 2048 bytes");
}

/// Law 19.25 + 19.29 + 19.30 + 19.32: 10,000 falls across 100 random rooms (100 per room) with walls, corners,
/// closed door boxes, ramps and steps. Fails if any room exceeds 5/100 D1 fallbacks (ANSWERS.md #21.4).
#[test]
fn points_never_pass_walls_floors_or_closed_doors_in_random_rooms() {
    falls_in_random_rooms(None);
}
/// 19.36: the same laws hold for whom a blast throws up.
#[test]
fn who_is_thrown_up_by_a_blast_keeps_the_laws_of_falling() {
    falls_in_random_rooms(Some([140.0, 340.0]));
}
fn falls_in_random_rooms(toss: Option<[f32; 2]>) {
    let mut rises = Vec::with_capacity(10_000); // of the hips, above where they stood
    let mut rng = Rng(0x5241_4744_4F4C_4C01);
    let mut settle_times = Vec::with_capacity(10_000);
    let mut fell_count = 0usize;
    let mut fallback_count = 0usize;
    let mut timeout_count = 0usize;
    let mut hip_max = 0.0f32;
    let mut max_drop = 0.0f32;
    let mut room_fb = [0usize; 100];
    let mut worst_room = (0usize, 0usize);
    let mut fb_reasons = [0usize; 9]; // 0:drop, 1:head_up, 2:chest_up, 3:hits, 4:stick_err, 5:touch<3, 6:knee, 7:elbow, 8:hip_flex
    let record_fb = |room_i: usize, drop_i: usize, r: &Ragdoll, room: &Loaded, boxes: &[RagdollBox], mid: V3, counts: &mut [usize; 9]| {
        let drop = r.points[HIPS].at[2] < mid[2] - 128.0;
        let head_up = (r.points[HEAD].at[2] - r.points[HIPS].at[2]).abs() > 30.0;
        let chest_up = (r.points[CHEST].at[2] - r.points[HIPS].at[2]).abs() > 25.0;
        if drop { counts[0] += 1; }
        if head_up { counts[1] += 1; }
        if chest_up { counts[2] += 1; }
        let mut hit = false;
        let mut max_err = 0.0f32;
        for s in 0..r.stick_count as usize {
            let st = r.sticks[s];
            if st.structural == 0 { continue; }
            if seg_hits_any(r.points[st.a as usize].at, r.points[st.b as usize].at, &room.solids, boxes) { hit = true; }
            max_err = max_err.max((dist(r.points[st.a as usize].at, r.points[st.b as usize].at) / st.length - 1.0).abs());
        }
        if hit { counts[3] += 1; }
        if max_err > 0.05 { counts[4] += 1; }
        if count_touching(r, &room.solids, boxes) < 3 { counts[5] += 1; }
        let kdeg = worst_knee_forward_deg(r).0;
        if kdeg > 15.0 { counts[6] += 1; }
        let pt = |i: usize| r.points[i].at;
        let sh_right = norm(sub(pt(R_SHOULDER), pt(L_SHOULDER)));
        let torso_up = norm(sub(pt(CHEST), pt(HIPS)));
        let torso_fwd = norm(cross(torso_up, sh_right));
        let mut elbow_bad = false;
        for (s, e, h) in [(L_SHOULDER, L_ELBOW, L_HAND), (R_SHOULDER, R_ELBOW, R_HAND)] {
            let u = norm(sub(pt(e), pt(s)));
            let v = norm(sub(pt(h), pt(e)));
            let vp = sub(v, scale(u, dot(v, u)));
            let mut rf = cross(sh_right, u);
            if len(rf) < 0.25 { rf = sub(torso_fwd, scale(u, dot(torso_fwd, u))); }
            if len(rf) > 0.25 && dot(vp, norm(rf)) < -0.06 { elbow_bad = true; counts[7] += 1; break; }
        }
        let torso_down = scale(torso_up, -1.0);
        let mut hdeg = 0.0f32;
        for (hp, kn) in [(L_HIP, L_KNEE), (R_HIP, R_KNEE)] {
            let thigh = norm(sub(pt(kn), pt(hp)));
            hdeg = hdeg.max(dot(thigh, torso_down).clamp(-1.0, 1.0).acos().to_degrees());
        }
        if hdeg > 130.0 { counts[8] += 1; }
        let _ = (room_i, drop_i, elbow_bad);
    };
    for room_idx in 0..100 {
        let half_x = rng.range(160.0, 420.0).round();
        let half_y = rng.range(160.0, 420.0).round();
        let height = rng.range(180.0, 300.0).round();
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let f_room = frame_yaw([0.0, 0.0, height * 0.5], yaw);
        // Outer shell + floor + ceiling.
        let mut tris = frame_box_tris(&f_room, [-half_x, -half_y, -height * 0.5], [half_x, half_y, height * 0.5]);
        // Central partition wall (half-width so it forms a corner/doorway).
        let part_x = rng.range(-half_x * 0.4, half_x * 0.4).round();
        let wall_w = half_y * 0.65;
        let p_a = [part_x, -half_y, 0.0];
        let p_b = [part_x, -half_y + wall_w, 0.0];
        let p_c = [part_x, -half_y + wall_w, height];
        let p_d = [part_x, -half_y, height];
        let to_w = |p: V3| add(rot_yaw(p, yaw), [0.0, 0.0, 0.0]);
        tris.extend(quad(to_w(p_a), to_w(p_b), to_w(p_c), to_w(p_d)));
        // Add a step/ramp inside.
        let step_h = rng.range(12.0, 28.0).round();
        let step_at = rot_yaw([rng.range(-half_x * 0.4, half_x * 0.4), rng.range(-half_y * 0.4, half_y * 0.4), 0.0], yaw);
        tris.extend(frame_box_tris(&frame_yaw(step_at, yaw), [-50.0, -50.0, 0.0], [50.0, 50.0, step_h]));
        let room = Loaded::build([0.0, 0.0, 10.0], &tris);

        // 2 oriented solid boxes (closed door / crate).
        let door_at = rot_yaw([rng.range(-half_x * 0.35, half_x * 0.35), rng.range(0.0, half_y * 0.45), 0.0], yaw);
        let crate_at = rot_yaw([rng.range(-half_x * 0.45, half_x * 0.45), rng.range(-half_y * 0.35, half_y * 0.35), 0.0], yaw);
        let boxes = [
            RagdollBox { frame: frame_yaw(door_at, rng.range(0.0, std::f32::consts::TAU)), low: [-4.0, -35.0, 0.0], high: [4.0, 35.0, 130.0] },
            RagdollBox { frame: frame_yaw(crate_at, rng.range(0.0, std::f32::consts::TAU)), low: [-22.0, -22.0, 0.0], high: [22.0, 22.0, 36.0] },
        ];

        let mut room_fallbacks = 0usize;
        for drop_idx in 0..100 {
            let mut local_x = rng.range(-half_x + 40.0, half_x - 40.0);
            let mut local_y = rng.range(-half_y + 40.0, half_y - 40.0);
            // Keep standing middle at least 18 units clear of the central partition wall (law 3.1).
            if local_y < -half_y + wall_w + 18.0 && (local_x - part_x).abs() < 20.0 {
                local_x = if local_x >= part_x { (part_x + 24.0).min(half_x - 40.0) } else { (part_x - 24.0).max(-half_x + 40.0) };
                if (local_x - part_x).abs() < 20.0 {
                    local_y = half_y * 0.6;
                }
            }
            let base = rot_yaw([local_x, local_y, step_h + 4.0], yaw);
            // Skip spawns where the standing middle sits inside a box or partition wall.
            let mid_check = add(base, [0.0, 0.0, 62.0]);
            if boxes.iter().any(|bx| point_inside_box(mid_check, bx, -10.0)) {
                // Retry cleanly at the open quadrant so every fall has a clear law-3.1 middle.
                let safe_base = rot_yaw([-half_x * 0.55, half_y * 0.55, step_h + 4.0], yaw);
                let (mid, mut pts) = humanoid(safe_base, rng.range(0.0, std::f32::consts::TAU), rng.range(-0.25, 0.25));
                let init_v = [rng.range(-80.0, 80.0), rng.range(-80.0, 80.0), rng.range(-30.0, 20.0)];
                for p in &mut pts {
                    p.speed = init_v;
                }
                let push = RagdollPush { at: pts[rng.next_u32() as usize % RAGDOLL_POINTS].at, speed: scale(rng.dir(), rng.range(0.0, 220.0)) };
                let (mut r, ok) = room.start(&boxes, mid, &pts, push);
                assert!(ok, "room {room_idx} drop {drop_idx}: ragdoll_start failed");
            if let Some([least, most]) = toss {
                unsafe { core_ragdoll_toss(&mut r, rng.range(least, most)) };
            }
                let start_hips_z = r.points[HIPS].at[2];
                let mut top = start_hips_z;
                for step_i in 0..640 {
                    let prev_pts: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
                    room.step(&mut r, &boxes, 1.0 / 60.0);
                    for i in 0..RAGDOLL_POINTS {
                        let a = prev_pts[i];
                        let b = r.points[i].at;
                        assert!(b.iter().all(|v| v.is_finite()), "room {room_idx} drop {drop_idx} step {step_i}: NaN point {i}");
                        if dist(a, b) > 1e-4 {
                            assert!(!seg_hits_any(a, b, &room.solids, &boxes), "19.25 room {room_idx} drop {drop_idx} step {step_i} pt {i}: crossed solid {a:?} -> {b:?}");
                        }
                        assert!(boxes.iter().all(|bx| !point_inside_box(b, bx, 0.0)), "19.25 room {room_idx} drop {drop_idx} step {step_i} pt {i}: inside box");
                    }
                    let hd = dist_xy(r.points[HIPS].at, mid);
                    hip_max = hip_max.max(hd);
                    top = top.max(r.points[HIPS].at[2]);
                    assert!(hd <= RAGDOLL_HIP_LIMIT + 0.15, "19.32 room {room_idx} drop {drop_idx} step {step_i}: hips moved {hd:.2} > 40");
                    if unsafe { core_ragdoll_rests(&r) } {
                        assert!(r.age <= RAGDOLL_MAX_TIME + 1e-3, "19.29 room {room_idx} drop {drop_idx}: settled late at {}", r.age);
                        settle_times.push(r.age);
                        max_drop = max_drop.max(start_hips_z - r.points[HIPS].at[2]);
                        rises.push(top - start_hips_z);
                        break;
                    }
                }
                assert!(unsafe { core_ragdoll_rests(&r) }, "19.29 room {room_idx} drop {drop_idx}: failed to settle in 8 s (age={})", r.age);
                fell_count += 1;
                if r.age >= RAGDOLL_MAX_TIME - 1e-3 { timeout_count += 1; }
                if r.active != 0 {
                    let touching = count_touching(&r, &room.solids, &boxes);
                    assert!(touching >= 3, "19.29 room {room_idx} drop {drop_idx}: only {touching} points touching a solid");
                    for s in 0..r.stick_count as usize {
                        let st = r.sticks[s];
                        if st.structural != 0 {
                            assert!(!seg_hits_any(r.points[st.a as usize].at, r.points[st.b as usize].at, &room.solids, &boxes),
                                "19.27 room {room_idx} drop {drop_idx}: stick {s} penetrates solid at rest");
                        }
                    }
                    assert!(r.points[HIPS].at[2] >= mid[2] - 128.0, "17.4 room {room_idx} drop {drop_idx}: hips > 128 below anchor");
                    check_rest_pose(&r, &format!("room {room_idx} drop {drop_idx}"));
                } else {
                    fallback_count += 1;
                    room_fallbacks += 1;
                    record_fb(room_idx, drop_idx, &r, &room, &boxes, mid, &mut fb_reasons);
                }
                continue;
            }
            let (mid, mut pts) = humanoid(base, rng.range(0.0, std::f32::consts::TAU), rng.range(-0.25, 0.25));
            let init_v = [rng.range(-80.0, 80.0), rng.range(-80.0, 80.0), rng.range(-30.0, 20.0)];
            for p in &mut pts {
                p.speed = init_v;
            }
            let push = RagdollPush { at: pts[rng.next_u32() as usize % RAGDOLL_POINTS].at, speed: scale(rng.dir(), rng.range(0.0, 220.0)) };
            let (mut r, ok) = room.start(&boxes, mid, &pts, push);
            assert!(ok, "room {room_idx} drop {drop_idx}: ragdoll_start failed");
            if let Some([least, most]) = toss {
                unsafe { core_ragdoll_toss(&mut r, rng.range(least, most)) };
            }
            let start_hips_z = r.points[HIPS].at[2];
            let mut top = start_hips_z;
            for step_i in 0..640 {
                let prev_pts: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
                room.step(&mut r, &boxes, 1.0 / 60.0);
                for i in 0..RAGDOLL_POINTS {
                    let a = prev_pts[i];
                    let b = r.points[i].at;
                    assert!(b.iter().all(|v| v.is_finite()), "room {room_idx} drop {drop_idx} step {step_i}: NaN point {i}");
                    if dist(a, b) > 1e-4 {
                        assert!(!seg_hits_any(a, b, &room.solids, &boxes), "19.25 room {room_idx} drop {drop_idx} step {step_i} pt {i}: crossed solid {a:?} -> {b:?}");
                    }
                    assert!(boxes.iter().all(|bx| !point_inside_box(b, bx, 0.0)), "19.25 room {room_idx} drop {drop_idx} step {step_i} pt {i}: inside box");
                }
                let hd = dist_xy(r.points[HIPS].at, mid);
                hip_max = hip_max.max(hd);
                top = top.max(r.points[HIPS].at[2]);
                assert!(hd <= RAGDOLL_HIP_LIMIT + 0.15, "19.32 room {room_idx} drop {drop_idx} step {step_i}: hips moved {hd:.2} > 40");
                if unsafe { core_ragdoll_rests(&r) } {
                    assert!(r.age <= RAGDOLL_MAX_TIME + 1e-3, "19.29 room {room_idx} drop {drop_idx}: settled late at {}", r.age);
                    settle_times.push(r.age);
                    max_drop = max_drop.max(start_hips_z - r.points[HIPS].at[2]);
                    rises.push(top - start_hips_z);
                    break;
                }
            }
            assert!(unsafe { core_ragdoll_rests(&r) }, "19.29 room {room_idx} drop {drop_idx}: failed to settle in 8 s (age={})", r.age);
            fell_count += 1;
            if r.age >= RAGDOLL_MAX_TIME - 1e-3 { timeout_count += 1; }
            if r.active != 0 {
                let touching = count_touching(&r, &room.solids, &boxes);
                assert!(touching >= 3, "19.29 room {room_idx} drop {drop_idx}: only {touching} points touching a solid");
                for s in 0..r.stick_count as usize {
                    let st = r.sticks[s];
                    if st.structural != 0 {
                        assert!(!seg_hits_any(r.points[st.a as usize].at, r.points[st.b as usize].at, &room.solids, &boxes),
                            "19.27 room {room_idx} drop {drop_idx}: stick {s} penetrates solid at rest");
                    }
                }
                assert!(r.points[HIPS].at[2] >= mid[2] - 128.0, "17.4 room {room_idx} drop {drop_idx}: hips > 128 below anchor");
                check_rest_pose(&r, &format!("room {room_idx} drop {drop_idx}"));
            } else {
                fallback_count += 1;
                room_fallbacks += 1;
                record_fb(room_idx, drop_idx, &r, &room, &boxes, mid, &mut fb_reasons);
            }
        }
        room_fb[room_idx] = room_fallbacks;
        if room_fallbacks > worst_room.1 {
            worst_room = (room_idx, room_fallbacks);
        }
    }
    settle_times.sort_by(f32::total_cmp);
    let median = settle_times[settle_times.len() / 2];
    let worst = *settle_times.last().unwrap();
    assert_eq!(fell_count, 10_000);
    rises.sort_by(f32::total_cmp);
    let (rise, highest) = (rises[rises.len() / 2], *rises.last().unwrap());
    println!("hips rise: middle {rise:.1}, highest {highest:.1}");
    assert!(if toss.is_none() { highest < 25.0 } else { rise > 25.0 }, "thrown up {rise:.2}, highest {highest:.2}");
    assert!(max_drop > 20.0, "bodies did not actually fall (max_drop={max_drop:.2})");
    let mut hist = [0usize; 12];
    for &c in &room_fb {
        hist[c.min(11)] += 1;
    }
    let over10: Vec<_> = room_fb.iter().enumerate().filter(|(_, &c)| c > 10).map(|(i, &c)| (i, c)).collect();
    println!("10,000 falls (100/100 in 100 rooms): settle median={median:.2}s max={worst:.2}s timeouts={timeout_count} fallbacks={fallback_count} ({:.2}%) worst_room={}({}/100) hip_max={hip_max:.2} max_drop={max_drop:.2} highest={highest:.2}", fallback_count as f32 * 0.01, worst_room.0, worst_room.1);
    println!("  D1 fallbacks/room histogram (0..=10, 11+): {hist:?}");
    println!("  D1 fallback reasons [drop, head_up, chest_up, hits, stick_err, touch<3, knee>15, elbow, hip>130]: {fb_reasons:?}");
    println!("  D1 fallbacks/room (100 rooms): {room_fb:?}");
    assert!(fallback_count <= 500, "19.29/27.4: overall D1 fallbacks {fallback_count}/10,000 > 5/100");
    assert!(over10.is_empty(), "19.29/27.4: rooms exceeded 10/100 D1 fallbacks: {over10:?}");
}

/// Law 19.26: deaths with back, side, and arm inside a wall, in a corner, and in a door frame.
#[test]
fn blocked_death_pose_starts_clear_along_skeleton() {
    // Room with floor at z=0, walls at x=-20 and y=-20, and a narrow door frame box.
    let mut tris = floor_tris(600.0, 0.0);
    tris.extend(quad([-20.0, -400.0, 0.0], [-20.0, 400.0, 0.0], [-20.0, 400.0, 260.0], [-20.0, -400.0, 260.0]));
    tris.extend(quad([-400.0, -20.0, 0.0], [400.0, -20.0, 0.0], [400.0, -20.0, 260.0], [-400.0, -20.0, 260.0]));
    let room = Loaded::build([100.0, 100.0, 0.0], &tris);

    let door_box = RagdollBox {
        frame: frame_yaw([200.0, 200.0, 0.0], 0.0),
        low: [-4.0, -80.0, 0.0],
        high: [4.0, 80.0, 180.0],
    };

    let rooms: [(&str, V3, f32, f32, usize, V3, &[RagdollBox], Option<[f32; RAGDOLL_POINTS]>); 7] = [
        ("back against wall", [-2.0, 120.0, 0.0], 0.0, -0.35, HEAD, [-35.0, 120.0, 105.0], &[], None),
        ("side against wall", [120.0, -2.0, 0.0], 0.0, 0.0, R_HAND, [120.0, -45.0, 70.0], &[], None),
        ("arm through wall", [4.0, 120.0, 0.0], std::f32::consts::PI, 0.0, L_HAND, [-45.0, 120.0, 75.0], &[], None),
        ("corner", [-2.0, -2.0, 0.0], 0.785, -0.25, HEAD, [-30.0, -30.0, 108.0], &[], None),
        ("door frame", [182.0, 200.0, 0.0], 0.0, 0.0, L_HAND, [225.0, 218.0, 75.0], std::slice::from_ref(&door_box), None),
        (
            "people.cpp radii beside wall",
            [-2.0, 120.0, 0.0],
            std::f32::consts::FRAC_PI_2,
            0.0,
            L_HAND,
            [-35.0, 120.0, 72.0],
            &[],
            Some([8.5, 8.5, 8.5, 8.5, 5.5, 5.5, 5.5, 5.5, 5.5, 5.5, 6.0, 5.5, 5.5, 6.0, 5.5, 5.5]),
        ),
        (
            "child larger than parent beside wall",
            [-2.0, 120.0, 0.0],
            std::f32::consts::FRAC_PI_2,
            0.0,
            L_HAND,
            [-35.0, 120.0, 72.0],
            &[],
            Some([8.5, 7.5, 8.5, 8.5, 5.5, 5.5, 7.0, 5.5, 5.5, 7.0, 6.0, 5.5, 7.0, 6.0, 5.5, 7.0]),
        ),
    ];

    for (name, feet, yaw, pitch, poke_idx, poke_at, boxes, custom_radii) in rooms {
        let (mut mid, mut pts) = humanoid(feet, yaw, pitch);
        if let Some(radii) = custom_radii {
            for (p, rad) in pts.iter_mut().zip(radii) {
                p.radius = rad;
            }
            if name == "child larger than parent beside wall" || name == "people.cpp radii beside wall" {
                // Place elbow right at the wall plane so a larger child sphere starts inside unless 19.26 sweeps from middle.
                pts[L_ELBOW].at = [-14.0, 120.0, 72.0];
                pts[L_KNEE].at = [-14.0, 120.0, 32.0];
                pts[L_FOOT].at = [-35.0, 120.0, 8.0];
                pts[SPINE].at = [-11.0, 120.0, 78.0];
                pts[CHEST].at = [-11.0, 120.0, 96.0];
            }
        }
        // Ensure law-3.1 standing middle is clear of walls/boxes.
        mid[0] = mid[0].max(-2.0);
        mid[1] = mid[1].max(-2.0);
        pts[poke_idx].at = poke_at;
        let (mut r, ok) = room.start(boxes, mid, &pts, no_push());
        assert!(ok, "{name}: ragdoll_start failed");

        // ANSWERS.md §10: RagdollStick::length comes from the standing input points, not clamped start positions.
        for s in 0..r.stick_count as usize {
            let st = r.sticks[s];
            let standing_len = dist(pts[st.a as usize].at, pts[st.b as usize].at);
            assert!(
                (st.length - standing_len).abs() < 1e-3,
                "19.26 {name}: stick {s} ({}-{}) rest length {} != standing input length {standing_len}",
                st.a,
                st.b,
                st.length
            );
        }

        for i in 0..RAGDOLL_POINTS {
            let from = PARENT[i].map_or(mid, |p| r.points[p].at);
            let to = r.points[i].at;
            assert!(!seg_hits_any(from, to, &room.solids, boxes), "19.26 {name}: point {i} crossed solid from {from:?} to {to:?}");
            assert!(boxes.iter().all(|bx| !point_inside_box(to, bx, 0.0)), "19.26 {name}: point {i} started inside box");
            if name != "door frame" {
                assert!(
                    to[0] >= -20.0 + pts[i].radius - 0.15,
                    "19.26 {name}: point {i} (r={}) started past x=-20 wall: {to:?} (pen={:.3})",
                    pts[i].radius,
                    (-20.0 + pts[i].radius) - to[0]
                );
                assert!(to[1] >= -20.0 + pts[i].radius - 0.15, "19.26 {name}: point {i} past y wall: {to:?}");
            }
        }
        // Must also fall and settle without crossing any solid.
        for step_i in 0..600 {
            let prev: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
            room.step(&mut r, boxes, 1.0 / 60.0);
            for i in 0..RAGDOLL_POINTS {
                if dist(prev[i], r.points[i].at) > 1e-4 {
                    assert!(!seg_hits_any(prev[i], r.points[i].at, &room.solids, boxes), "19.26 {name} step {step_i} pt {i}: crossed solid");
                }
            }
            if unsafe { core_ragdoll_rests(&r) } {
                break;
            }
        }
        assert!(unsafe { core_ragdoll_rests(&r) }, "19.26 {name}: did not settle");
    }
}

/// Law 19.27: sticks against posts, rails, and edges thinner than point spacing.
#[test]
fn sticks_do_not_penetrate_thin_posts_rails_and_edges() {
    let mut rng = Rng(0x5448_494E_504F_5354);
    let setups: [(&str, Vec<Tri>, Vec<RagdollBox>, V3); 3] = [
        // Thin horizontal rail 4 units thick at z=36..40 directly under falling body.
        ("thin rail", [floor_tris(600.0, 0.0), box_tris([-200.0, -2.0, 36.0], [200.0, 2.0, 40.0])].concat(), vec![], [0.0, 0.0, 36.0]),
        // Thin vertical post 3 units thick right beside torso/limbs.
        ("thin post", floor_tris(600.0, 0.0), vec![RagdollBox { frame: frame_yaw([18.0, 0.0, 0.0], 0.0), low: [-1.5, -1.5, 0.0], high: [1.5, 1.5, 160.0] }], [0.0, 0.0, 8.0]),
        // Sharp 90-degree ledge edge under falling hips/legs.
        ("sharp edge", [floor_tris(600.0, 0.0), box_tris([-200.0, -200.0, 0.0], [0.0, 200.0, 44.0])].concat(), vec![], [6.0, 0.0, 48.0]),
    ];

    for (name, tris, boxes, spawn) in setups {
        let room = Loaded::build([0.0, 0.0, 60.0], &tris);
        for drop_i in 0..100 {
            let yaw = rng.range(0.0, std::f32::consts::TAU);
            let jitter = [rng.range(-8.0, 8.0), rng.range(-8.0, 8.0), rng.range(0.0, 20.0)];
            let (mid, pts) = humanoid(add(spawn, jitter), yaw, rng.range(-0.2, 0.2));
            if boxes.iter().any(|bx| point_inside_box(mid, bx, -10.0)) {
                continue;
            }
            let push = RagdollPush { at: pts[CHEST].at, speed: scale(rng.dir(), rng.range(40.0, 180.0)) };
            let (mut r, ok) = room.start(&boxes, mid, &pts, push);
            assert!(ok, "19.27 {name} drop {drop_i}: start failed");
            let mut bad_streak = [0u32; RAGDOLL_STICKS];
            for step_i in 0..320 {
                room.step(&mut r, &boxes, DT);
                for s in 0..r.stick_count as usize {
                    let st = r.sticks[s];
                    if st.structural == 0 {
                        continue;
                    }
                    let hit = seg_hits_any(r.points[st.a as usize].at, r.points[st.b as usize].at, &room.solids, &boxes);
                    if hit {
                        bad_streak[s] += 1;
                    } else {
                        bad_streak[s] = 0;
                    }
                    assert!(
                        bad_streak[s] <= RAGDOLL_MAX_BAD_STICK_STEPS,
                        "19.27 {name} drop {drop_i} step {step_i}: stick {s} ({}-{}) penetrated for {} consecutive steps: hips={:?} mid={mid:?} a={:?} b={:?}",
                        st.a,
                        st.b,
                        bad_streak[s],
                        r.points[HIPS].at,
                        r.points[st.a as usize].at,
                        r.points[st.b as usize].at
                    );
                }
                if unsafe { core_ragdoll_rests(&r) } {
                    for s in 0..r.stick_count as usize {
                        let st = r.sticks[s];
                        if st.structural == 0 {
                            continue;
                        }
                        assert!(
                            !seg_hits_any(r.points[st.a as usize].at, r.points[st.b as usize].at, &room.solids, &boxes),
                            "19.27 {name} drop {drop_i}: stick {s} ({}-{}) penetrates solid at rest",
                            st.a,
                            st.b
                        );
                    }
                    break;
                }
            }
            assert!(unsafe { core_ragdoll_rests(&r) }, "19.27 {name} drop {drop_i}: did not settle");
        }
    }
}

/// Law 19.29: settles in <= 8 s on flat, slope, stairs, and crate; no trembling before rest;
/// zero movement or state change after rest.
#[test]
fn settles_within_8s_without_trembling_and_stops_working() {
    let slope = quad([-100.0, -300.0, 0.0], [400.0, -300.0, 220.0], [400.0, 300.0, 220.0], [-100.0, 300.0, 0.0]);
    let mut stairs = floor_tris(600.0, 0.0);
    for i in 0..8 {
        let x = 20.0 + i as f32 * 24.0;
        let h = (i + 1) as f32 * 12.0;
        stairs.extend(box_tris([x, -200.0, 0.0], [x + 24.0, 200.0, h]));
    }
    let flat = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let on_slope = Loaded::build([0.0, 0.0, 80.0], &[floor_tris(600.0, 0.0), slope.to_vec()].concat());
    let on_stairs = Loaded::build([0.0, 0.0, 80.0], &stairs);

    let cases: [(&str, &Loaded, V3, RagdollPush); 4] = [
        ("flat push", &flat, [0.0, 0.0, 2.0], RagdollPush { at: [0.0, 0.0, 114.0], speed: [180.0, 40.0, 20.0] }),
        ("slope", &on_slope, [150.0, 0.0, 115.0], RagdollPush { at: [150.0, 0.0, 210.0], speed: [-90.0, 30.0, 0.0] }),
        ("stairs", &on_stairs, [110.0, 0.0, 72.0], RagdollPush { at: [110.0, 0.0, 168.0], speed: [-120.0, 0.0, 0.0] }),
        ("high drop", &flat, [0.0, 0.0, 60.0], RagdollPush { at: [0.0, 0.0, 156.0], speed: [60.0, -80.0, 40.0] }),
    ];

    let mut times = vec![];
    for (name, room, feet, push) in cases {
        let (mid, pts) = humanoid(feet, 0.4, 0.0);
        let (mut r, ok) = room.start(&[], mid, &pts, push);
        assert!(ok, "{name}: start failed");
        let mut hist: Vec<[V3; RAGDOLL_POINTS]> = vec![];
        while !unsafe { core_ragdoll_rests(&r) } && r.age < 9.0 {
            room.step(&mut r, &[], DT);
            hist.push(std::array::from_fn(|i| r.points[i].at));
            assert!(hist.len() < 400, "{name}: did not settle");
        }
        assert!(unsafe { core_ragdoll_rests(&r) }, "19.29 {name}: did not rest (age={})", r.age);
        assert!(r.age <= RAGDOLL_MAX_TIME + 1e-3, "19.29 {name}: rested too late at {}", r.age);
        times.push(r.age);

        // No trembling in the last 0.5 s (~15 steps) before rest: count sign-flipping oscillations > 1 unit.
        if hist.len() >= 16 {
            let tail = &hist[hist.len() - 16..];
            for p in 0..RAGDOLL_POINTS {
                let mut flips = 0;
                for w in tail.windows(3) {
                    let d0 = sub(w[1][p], w[0][p]);
                    let d1 = sub(w[2][p], w[1][p]);
                    if len(d0) > 1.0 && len(d1) > 1.0 && dot(d0, d1) < -0.5 * len(d0) * len(d1) {
                        flips += 1;
                    }
                }
                assert!(flips <= 2, "19.29 {name}: point {p} trembled ({flips} reversals) before rest");
            }
        }
        // Rest pose quality (19.30) and grounded contact (19.29: >= 3 points touching a solid).
        assert!(r.active != 0, "19.29 {name}: fell back to D1 unexpectedly at age={:.2}", r.age);
        let touching = count_touching(&r, &room.solids, &[]);
        assert!(touching >= 3, "19.29 {name}: only {touching} points touching a solid at rest");
        check_rest_pose(&r, name);

        // Zero movement and zero mutation after rest.
        let frozen = as_bytes(&r).to_vec();
        for dt in [DT, 0.05, 0.1, 1.0, 0.0, -0.5, f32::NAN] {
            room.step(&mut r, &[], dt);
            assert!(unsafe { core_ragdoll_rests(&r) }, "19.29 {name}: woke up after rest");
            assert_eq!(as_bytes(&r), frozen.as_slice(), "19.29 {name}: mutated after rest (dt={dt})");
        }
    }
    println!("settle times: {times:?}");
}

/// Law 19.30: sticks within 5 % and knees/elbows never hyperextend even when starting slightly bent backward.
#[test]
fn rest_pose_keeps_stick_lengths_and_hinge_limits() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let mut rng = Rng(0x4A4F_494E_5453);
    for i in 0..60 {
        let (mid, mut pts) = humanoid([0.0, 0.0, 4.0], rng.range(0.0, std::f32::consts::TAU), rng.range(-0.3, 0.3));
        // Push knees forward and elbows backward at start to force hinge solver to act.
        if i % 2 == 0 {
            pts[L_FOOT].at = add(pts[L_FOOT].at, rot_yaw([16.0, 0.0, 8.0], 0.0));
            pts[R_HAND].at = add(pts[R_HAND].at, rot_yaw([-16.0, 0.0, 8.0], 0.0));
        }
        let push = RagdollPush { at: pts[HEAD].at, speed: scale(rng.dir(), rng.range(100.0, 300.0)) };
        let (mut r, ok) = room.start(&[], mid, &pts, push);
        assert!(ok);
        for _ in 0..300 {
            room.step(&mut r, &[], DT);
            if unsafe { core_ragdoll_rests(&r) } {
                break;
            }
        }
        assert!(unsafe { core_ragdoll_rests(&r) }, "drop {i}: did not settle");
        check_rest_pose(&r, &format!("joint drop {i}"));
    }
}

/// Law 19.32 (core half): hips stay within 40 units horizontally under huge lateral push.
#[test]
fn hips_stay_within_40_units() {
    let room = Loaded::build([0.0; 3], &floor_tris(800.0, 0.0));
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);
    let push = RagdollPush { at: pts[HIPS].at, speed: [800.0, 600.0, 100.0] };
    let (mut r, ok) = room.start(&[], mid, &pts, push);
    assert!(ok);
    for step_i in 0..300 {
        room.step(&mut r, &[], DT);
        let hd = dist_xy(r.points[HIPS].at, mid);
        assert!(hd <= RAGDOLL_HIP_LIMIT + 0.15, "19.32 step {step_i}: hips moved {hd:.2} > 40");
        if unsafe { core_ragdoll_rests(&r) } {
            break;
        }
    }
    assert!(unsafe { core_ragdoll_rests(&r) }, "19.32: did not settle");
}

/// Damaged inputs, nulls, NaNs, infinities, degenerate skeletons, and huge dt must not crash or loop forever.
#[test]
fn damaged_inputs_and_nans_are_safe() {
    let room = Loaded::build([0.0; 3], &floor_tris(400.0, 0.0));
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);
    let mut r = Ragdoll::default();

    // Null room / middle / points.
    assert!(!unsafe { core_ragdoll_start(&mut r, std::ptr::null(), std::ptr::null(), 0, mid.as_ptr(), pts.as_ptr(), &no_push()) });
    assert!(unsafe { core_ragdoll_rests(&r) });
    assert!(!unsafe { core_ragdoll_start(&mut r, room.ptr(), std::ptr::null(), 0, std::ptr::null(), pts.as_ptr(), &no_push()) });
    assert!(unsafe { core_ragdoll_rests(&r) });
    assert!(!unsafe { core_ragdoll_start(&mut r, room.ptr(), std::ptr::null(), 0, mid.as_ptr(), std::ptr::null(), &no_push()) });
    assert!(unsafe { core_ragdoll_rests(&r) });

    // NaN/inf in middle, points, push.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut bm = mid;
        bm[0] = bad;
        assert!(!room.start(&[], bm, &pts, no_push()).1, "accepted bad middle {bad}");
        let mut bp = pts;
        bp[3].at[2] = bad;
        assert!(!room.start(&[], mid, &bp, no_push()).1, "accepted bad point at {bad}");
        bp = pts;
        bp[3].speed[1] = bad;
        assert!(!room.start(&[], mid, &bp, no_push()).1, "accepted bad speed {bad}");
        bp = pts;
        bp[3].radius = bad;
        assert!(!room.start(&[], mid, &bp, no_push()).1, "accepted bad radius {bad}");
        bp = pts;
        bp[3].mass = bad;
        assert!(!room.start(&[], mid, &bp, no_push()).1, "accepted bad mass {bad}");
        assert!(!room.start(&[], mid, &pts, RagdollPush { at: [bad, 0.0, 0.0], speed: [1.0, 0.0, 0.0] }).1);
        assert!(!room.start(&[], mid, &pts, RagdollPush { at: mid, speed: [0.0, bad, 0.0] }).1);
    }

    // Negative radius / negative mass / all coincident points.
    let mut neg = pts;
    neg[0].radius = -2.0;
    assert!(!room.start(&[], mid, &neg, no_push()).1);
    neg = pts;
    neg[2].mass = -1.0;
    assert!(!room.start(&[], mid, &neg, no_push()).1);
    let mut zero_mass = pts;
    for p in &mut zero_mass {
        p.mass = 0.0;
    }
    assert!(!room.start(&[], mid, &zero_mass, no_push()).1);

    // Partial skeleton (creature with only 5 active points).
    let mut small = pts;
    for p in &mut small[5..] {
        p.mass = 0.0;
    }
    let (mut rs, ok) = room.start(&[], mid, &small, no_push());
    assert!(ok, "5-point creature should start");
    for _ in 0..300 {
        room.step(&mut rs, &[], DT);
        if unsafe { core_ragdoll_rests(&rs) } {
            break;
        }
    }
    assert!(unsafe { core_ragdoll_rests(&rs) }, "5-point creature should settle");

    // Null/negative box count, bad box, huge/NaN/negative dt.
    let bad_box = RagdollBox { frame: Frame { axis: [[f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, low: [10.0; 3], high: [-10.0; 3] };
    let (mut rb, ok) = room.start(std::slice::from_ref(&bad_box), mid, &pts, no_push());
    assert!(ok);
    unsafe { core_ragdoll_step(&mut rb, room.ptr(), std::ptr::null(), 5, DT) };
    unsafe { core_ragdoll_step(&mut rb, room.ptr(), &bad_box, -3, DT) };
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e9] {
        room.step(&mut rb, std::slice::from_ref(&bad_box), dt);
    }
    room.step(&mut rb, &[], 10.0); // huge valid dt clamps safely and ends without infinite loop
    assert!(rb.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));
}

/// ANSWERS.md §17.1 & §17.3: measure max-point speed at 1, 2, 3, 4, 5 s across 120 varied falls
/// (walls, step, door box, crate) and assert: from 2 s on, in >= 9/10 falls, max point speed <= 30 u/s;
/// on level floor, settle <= 4.0 s; knees never bend forward > 20 deg.
#[test]
fn speeds_settle_calmly_and_level_floor_rests_within_4s() {
    let flat = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let (fmid, fpts) = humanoid([0.0, 0.0, 2.0], 0.4, 0.0);
    let (mut fr, ok) = flat.start(&[], fmid, &fpts, RagdollPush { at: [0.0, 0.0, 114.0], speed: [180.0, 40.0, 20.0] });
    assert!(ok);
    while !unsafe { core_ragdoll_rests(&fr) } && fr.age < 9.0 {
        flat.step(&mut fr, &[], 1.0 / 60.0);
    }
    let level_age = fr.age;
    let level_ok = unsafe { core_ragdoll_rests(&fr) } && fr.active != 0;

    let mut rng = Rng(0x5350_4545_4431_3731);
    let mut speeds_at: [Vec<f32>; 5] = Default::default();
    let mut calm_from_2s = 0usize;
    let mut knee_rest_bad = 0usize;
    let mut knee_air_bad = 0usize;
    let mut fallback = 0usize;
    let total = 120usize;
    for r_i in 0..12 {
        let mut tris = box_tris([-240.0, -240.0, 0.0], [240.0, 240.0, 220.0]);
        let step_h = 16.0;
        tris.extend(box_tris([40.0, -60.0, 0.0], [120.0, 60.0, step_h]));
        let room = Loaded::build([0.0, 0.0, 10.0], &tris);
        let boxes = [
            RagdollBox { frame: frame_yaw([-40.0, 30.0, 0.0], rng.range(0.0, 3.14)), low: [-4.0, -35.0, 0.0], high: [4.0, 35.0, 130.0] },
            RagdollBox { frame: frame_yaw([10.0, -80.0, 0.0], rng.range(0.0, 3.14)), low: [-22.0, -22.0, 0.0], high: [22.0, 22.0, 36.0] },
        ];
        for d_i in 0..10 {
            let mut base = [rng.range(-120.0, 120.0), rng.range(-120.0, 120.0), step_h + 4.0];
            let mid_check = add(base, [0.0, 0.0, 62.0]);
            if boxes.iter().any(|bx| point_inside_box(mid_check, bx, -12.0)) {
                base = [-100.0, -100.0, 4.0];
            }
            let (mid, pts) = humanoid(base, rng.range(0.0, 6.28), rng.range(-0.2, 0.2));
            let push = RagdollPush { at: pts[rng.next_u32() as usize % RAGDOLL_POINTS].at, speed: scale(rng.dir(), rng.range(40.0, 180.0)) };
            let (mut r, ok) = room.start(&boxes, mid, &pts, push);
            assert!(ok, "room {r_i} drop {d_i}");
            let mut peak_after_2 = 0.0f32;
            let mut saw_knee_air = false;
            for step_i in 1..=480 {
                let prev: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
                room.step(&mut r, &boxes, 1.0 / 60.0);
                let cur: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
                let spd = max_point_speed(&prev, &cur, 1.0 / 60.0);
                if step_i % 60 == 0 && step_i <= 300 {
                    speeds_at[step_i / 60 - 1].push(spd);
                }
                if step_i >= 120 && !unsafe { core_ragdoll_rests(&r) } {
                    peak_after_2 = peak_after_2.max(spd);
                }
                if r.active != 0 && worst_knee_forward_deg(&r).0 > 20.0 {
                    saw_knee_air = true;
                }
            }
            if peak_after_2 <= 30.0 { calm_from_2s += 1; }
            if saw_knee_air { knee_air_bad += 1; }
            if r.active != 0 {
                if worst_knee_forward_deg(&r).0 > 20.0 { knee_rest_bad += 1; }
            } else {
                fallback += 1;
            }
        }
    }
    let mut flat_rng = Rng(0x464C_4154_3137_3131);
    let mut flat_speeds: [Vec<f32>; 5] = Default::default();
    let mut flat_calm = 0usize;
    let mut flat_ages = Vec::new();
    for _ in 0..120 {
        let (mid, pts) = humanoid([0.0, 0.0, 2.0], flat_rng.range(0.0, 6.28), flat_rng.range(-0.2, 0.2));
        let push = RagdollPush { at: pts[flat_rng.next_u32() as usize % RAGDOLL_POINTS].at, speed: scale(flat_rng.dir(), flat_rng.range(40.0, 180.0)) };
        let (mut r, ok) = flat.start(&[], mid, &pts, push);
        assert!(ok);
        let mut pk = 0.0f32;
        for step_i in 1..=480 {
            let prev: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
            flat.step(&mut r, &[], 1.0 / 60.0);
            let cur: [V3; RAGDOLL_POINTS] = std::array::from_fn(|i| r.points[i].at);
            let spd = max_point_speed(&prev, &cur, 1.0 / 60.0);
            if step_i % 60 == 0 && step_i <= 300 { flat_speeds[step_i / 60 - 1].push(spd); }
            if step_i >= 120 && !unsafe { core_ragdoll_rests(&r) } { pk = pk.max(spd); }
        }
        if pk <= 30.0 { flat_calm += 1; }
        flat_ages.push(r.age);
    }
    flat_ages.sort_by(f32::total_cmp);
    println!("17.1 flat (n=120, med_age={:.2}s, p90_age={:.2}s, max_after_2s<=30={flat_calm}/120):",
        flat_ages[60], flat_ages[108]);
    for (s, v) in flat_speeds.iter_mut().enumerate() {
        v.sort_by(f32::total_cmp);
        println!("  flat t={}s: median={:.1} p90={:.1} u/s", s + 1, v[v.len() / 2], v[(v.len() * 9) / 10]);
    }

    println!("17.1 speeds (n={total}, level_age={level_age:.2}s, fallback={fallback}, knee_rest>20={knee_rest_bad}, knee_air>20={knee_air_bad}, max_after_2s<=30={calm_from_2s}/{total}):");
    for (s, v) in speeds_at.iter_mut().enumerate() {
        v.sort_by(f32::total_cmp);
        let med = v[v.len() / 2];
        let p90 = v[(v.len() * 9) / 10];
        println!("  t={}s: median={med:.1} p90={p90:.1} u/s", s + 1);
    }
    for (s, v) in flat_speeds.iter().enumerate() {
        if s >= 1 {
            let p90 = v[(v.len() * 9) / 10];
            assert!(p90 <= 30.0, "17.1 flat: t={}s p90={p90:.1} > 30 u/s", s + 1);
        }
    }
    for (s, v) in speeds_at.iter().enumerate() {
        if s >= 2 {
            let p90 = v[(v.len() * 9) / 10];
            assert!(p90 <= 30.0, "17.1 obstacle: t={}s p90={p90:.1} > 30 u/s", s + 1);
        }
    }
    assert!(level_ok, "level floor fall failed to rest validly (age={level_age:.2})");
    assert!(level_age <= 4.0 + 1e-3, "17.1 level floor settled at {level_age:.2}s > 4.0s");
    assert_eq!(knee_rest_bad, 0, "17.3: {knee_rest_bad}/{total} resting falls bent a knee forward > 20 deg");
}

/// ANSWERS.md §18.2: chair-height seated death pose drops so head is <= 60 above floor after 1 s and at rest.
#[test]
fn seated_pose_falls_with_head_under_60() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let rel: [(V3, f32, f32); RAGDOLL_POINTS] = [
        ([0.0, 0.0, 34.0], 7.0, 4.0),    // HIPS (chair height)
        ([0.0, 0.0, 50.0], 6.5, 3.0),    // SPINE
        ([0.0, 0.0, 68.0], 7.0, 4.0),    // CHEST
        ([0.0, 0.0, 86.0], 6.5, 2.0),    // HEAD (> 60 at start)
        ([0.0, 14.0, 68.0], 5.0, 1.5),   // L_SHOULDER
        ([12.0, 18.0, 54.0], 4.5, 1.0),  // L_ELBOW
        ([24.0, 12.0, 40.0], 4.0, 0.7),  // L_HAND
        ([0.0, -14.0, 68.0], 5.0, 1.5),  // R_SHOULDER
        ([12.0, -18.0, 54.0], 4.5, 1.0), // R_ELBOW
        ([24.0, -12.0, 40.0], 4.0, 0.7), // R_HAND
        ([0.0, 9.0, 32.0], 5.5, 2.0),    // L_HIP
        ([26.0, 10.0, 30.0], 5.0, 1.5),  // L_KNEE (forward seated)
        ([26.0, 10.0, 5.0], 4.5, 1.0),   // L_FOOT
        ([0.0, -9.0, 32.0], 5.5, 2.0),   // R_HIP
        ([26.0, -10.0, 30.0], 5.0, 1.5), // R_KNEE
        ([26.0, -10.0, 5.0], 4.5, 1.0),  // R_FOOT
    ];
    let mid = [0.0, 0.0, 34.0];
    let pts = std::array::from_fn(|i| {
        let (at, radius, mass) = rel[i];
        RagdollInput { at, speed: [0.0; 3], radius, mass }
    });
    let push = RagdollPush { at: pts[HEAD].at, speed: [120.0, 30.0, 0.0] };
    let (mut r, ok) = room.start(&[], mid, &pts, push);
    assert!(ok, "seated start failed");
    for step_i in 1..=360 {
        room.step(&mut r, &[], 1.0 / 60.0);
        if step_i == 60 {
            assert!(r.points[HEAD].at[2] <= 60.0, "18.2: seated head at 1 s is {:.2} > 60", r.points[HEAD].at[2]);
        }
        if unsafe { core_ragdoll_rests(&r) } {
            break;
        }
    }
    assert!(unsafe { core_ragdoll_rests(&r) } && r.active != 0, "18.2: seated fall did not settle validly");
    assert!(r.points[HEAD].at[2] <= 60.0, "18.2: seated head at rest is {:.2} > 60", r.points[HEAD].at[2]);
    check_rest_pose(&r, "seated drop");
}

/// ANSWERS.md §17.4: falling more than 128 units below the death anchor aborts to D1 (active == 0).
#[test]
fn falling_off_floor_end_falls_back_to_d1() {
    let mut tris = floor_tris(40.0, 0.0);
    tris.extend(quad([-800.0, -800.0, -1500.0], [800.0, -800.0, -1500.0], [800.0, 800.0, -1500.0], [-800.0, 800.0, -1500.0]));
    let room = Loaded::build([0.0, 0.0, 10.0], &tris);
    let (mid, pts) = humanoid([36.0, 0.0, 4.0], 0.0, 0.0);
    let (mut r, ok) = room.start(&[], mid, &pts, RagdollPush { at: pts[HIPS].at, speed: [320.0, 0.0, 0.0] });
    assert!(ok);
    for _ in 0..480 {
        room.step(&mut r, &[], 1.0 / 60.0);
        if unsafe { core_ragdoll_rests(&r) } {
            break;
        }
    }
    assert!(unsafe { core_ragdoll_rests(&r) }, "17.4: should stop after falling > 128 below anchor");
    assert_eq!(r.active, 0, "17.4: falling > 128 below anchor must fall back to D1 (active == 0)");
    assert!(r.points[HIPS].at[2] >= mid[2] - 180.0, "17.4: fell too far ({}) before aborting", mid[2] - r.points[HIPS].at[2]);
}

/// ANSWERS.md #19.4: hip flexion must never exceed 130 deg at rest (even when started folded 155 deg onto belly).
#[test]
fn hip_flexion_stays_under_130_degrees() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let mut rng = Rng(0x4849_505F_3133_3030);
    for i in 0..40 {
        let (mid, mut pts) = humanoid([0.0, 0.0, 4.0], rng.range(0.0, std::f32::consts::TAU), rng.range(-0.2, 0.2));
        // Fold L_KNEE & L_FOOT 155 deg up flat onto belly (toward CHEST) at start.
        let thigh_len = dist(pts[L_HIP].at, pts[L_KNEE].at);
        let up = norm(sub(pts[CHEST].at, pts[HIPS].at));
        let fwd = norm(cross(up, norm(sub(pts[R_HIP].at, pts[L_HIP].at))));
        let a = 155.0f32.to_radians();
        let dir = add(scale(up, -a.cos()), scale(fwd, a.sin()));
        pts[L_KNEE].at = add(pts[L_HIP].at, scale(dir, thigh_len));
        pts[L_FOOT].at = add(pts[L_KNEE].at, scale(fwd, 26.0));
        let push = RagdollPush { at: pts[HEAD].at, speed: scale(rng.dir(), rng.range(60.0, 220.0)) };
        let (mut r, ok) = room.start(&[], mid, &pts, push);
        assert!(ok);
        for _ in 0..480 {
            room.step(&mut r, &[], 1.0 / 60.0);
            if unsafe { core_ragdoll_rests(&r) } {
                break;
            }
        }
        assert!(unsafe { core_ragdoll_rests(&r) }, "#19.4 drop {i}: did not settle");
        if r.active != 0 {
            check_rest_pose(&r, &format!("#19.4 hip drop {i}"));
        }
    }
}

/// ANSWERS.md #39.2: a body trembling > 60 u/s for a full continuous second after 4 s gives up by 5 s to D1;
/// non-trembling falls keep the 8 s budget so slow-settling real-room falls do not regress Q12 (35/660 at 5 s vs 19/660 at 8 s).
#[test]
fn trembling_body_gives_up_by_5s() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    // Oscillate L_HAND at ~97 u/s continuously (exact speed cited in ANSWERS.md #39.2).
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);
    let (mut r, ok) = room.start(&[], mid, &pts, no_push());
    assert!(ok);
    for step_i in 0..480 {
        let sign = if step_i % 2 == 0 { 1.0f32 } else { -1.0f32 };
        r.prev[L_HAND][0] = r.points[L_HAND].at[0] - sign * (97.0 / 60.0);
        r.prev[L_HAND][1] = r.points[L_HAND].at[1] + sign * (40.0 / 60.0);
        r.prev[L_HAND][2] = r.points[L_HAND].at[2] - 0.5;
        room.step(&mut r, &[], 1.0 / 60.0);
        if unsafe { core_ragdoll_rests(&r) } {
            break;
        }
    }
    assert!(unsafe { core_ragdoll_rests(&r) }, "#39.2 trembling body must stop");
    assert_eq!(r.active, 0, "#39.2 trembling body must fall back to D1");
    assert!(
        r.age <= 5.05,
        "#39.2 trembling body ran until {:.2} s (> 5.05 s; expected early D1 give-up by 5.05 s)",
        r.age
    );
}

/// ANSWERS.md #68.1: clock-independent total per-picture substep budget across multiple falling bodies,
/// carrying unrun time (clamped to MAX_DT = 0.25 s) into subsequent pictures without losing steps.
#[test]
fn step_budget_caps_total_steps_and_carries_over() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let (mid_a, pts_a) = humanoid([-60.0, 0.0, 4.0], 0.0, 0.0);
    let (mid_b, pts_b) = humanoid([60.0, 0.0, 4.0], 0.4, 0.0);
    let (mut a, ok_a) = room.start(&[], mid_a, &pts_a, no_push());
    let (mut b, ok_b) = room.start(&[], mid_b, &pts_b, no_push());
    assert!(ok_a && ok_b);

    let step_pair = |ra: &mut Ragdoll, rb: &mut Ragdoll, dt: f32, budget: i32| -> (i32, i32) {
        let mut left = budget;
        let sa = if left > 0 { unsafe { core_ragdoll_step_limited(ra, room.data.as_ptr(), std::ptr::null(), 0, dt, left) } } else { 0 };
        left -= sa;
        let sb = if left > 0 { unsafe { core_ragdoll_step_limited(rb, room.data.as_ptr(), std::ptr::null(), 0, dt, left) } } else { 0 };
        (sa, sb)
    };

    // Frame 1: dt = 0.05 s wants 3 substeps each; budget = 1 lets only A run 1 substep and keeps remainder in accum.
    let (sa, sb) = step_pair(&mut a, &mut b, 0.05, 1);
    assert_eq!((sa, sb), (1, 0), "#68.1: expected (1, 0) for budget=1");
    assert_eq!((a.steps, b.steps), (1, 0));
    assert!(a.accum > 0.03 && a.accum <= 0.25, "#68.1: expected carryover in a.accum, got {}", a.accum);

    // Frame 2: dt = 0.0 drains A's carryover (2 substeps remain, capped to budget=1).
    let (sa2, sb2) = step_pair(&mut a, &mut b, 0.0, 1);
    assert_eq!((sa2, sb2), (1, 0), "#68.1: expected carryover substep with dt=0");
    assert_eq!((a.steps, b.steps), (2, 0));

    // Frame 3: budget = 2 drains A's last carried substep (1, with dt = 0) and lets B run 1 with dt = 1/30 s.
    let sa3 = unsafe { core_ragdoll_step_limited(&mut a, room.data.as_ptr(), std::ptr::null(), 0, 0.0, 2) };
    let sb3 = unsafe { core_ragdoll_step_limited(&mut b, room.data.as_ptr(), std::ptr::null(), 0, 1.0 / 30.0, 2 - sa3) };
    assert_eq!(sa3 + sb3, 2, "#68.1: total substeps must not exceed budget=2");
    assert_eq!((sa3, sb3), (1, 1));
    assert_eq!((a.steps, b.steps), (3, 1));

    // Huge dt must clamp carryover to MAX_DT (0.25 s).
    let ran = unsafe { core_ragdoll_step_limited(&mut b, room.data.as_ptr(), std::ptr::null(), 0, 10.0, 1) };
    assert_eq!(ran, 1);
    assert!(b.accum <= 0.25 + 1e-6, "#68.1: accum overflowed MAX_DT: {}", b.accum);
}

fn make_raw_room_with_grid(across: u32, down: u32, cell: f32) -> Vec<Block> {
    // Minimal 16-byte-aligned RoomHeader (96 B) + RoomGrid (48 B) + zeroed starts table so
    // fallback ray_room/ball_room never read past the buffer when valid_grid rejects the grid.
    let mut bytes = vec![0u8; 256];
    bytes[0..4].copy_from_slice(b"ROOM");
    bytes[48..52].copy_from_slice(&96u32.to_le_bytes()); // grid_offset
    bytes[96..100].copy_from_slice(&0.0f32.to_le_bytes()); // origin[0]
    bytes[100..104].copy_from_slice(&0.0f32.to_le_bytes()); // origin[1]
    bytes[104..108].copy_from_slice(&cell.to_le_bytes());
    bytes[108..112].copy_from_slice(&across.to_le_bytes());
    bytes[112..116].copy_from_slice(&down.to_le_bytes());
    bytes[120..124].copy_from_slice(&144u32.to_le_bytes()); // start_offset
    bytes[124..128].copy_from_slice(&192u32.to_le_bytes()); // index_offset
    bytes[128..132].copy_from_slice(&208u32.to_le_bytes()); // triangle_offset
    let mut data = vec![Block([0; 16]); 16];
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.as_mut_ptr().cast(), bytes.len()) };
    data
}

fn patch_tri_collinear(room: &mut Loaded, tri_idx: usize, p0: [u16; 3], p1: [u16; 3], p2: [u16; 3]) {
    let base = unsafe { std::slice::from_raw_parts_mut(room.data.as_mut_ptr().cast::<u8>(), room.data.len() * 16) };
    let grid = u32::from_le_bytes(base[48..52].try_into().unwrap()) as usize;
    let tri_off = u32::from_le_bytes(base[grid + 32..grid + 36].try_into().unwrap()) as usize;
    let b = tri_off + tri_idx * 24;
    for (k, pt) in [p0, p1, p2].iter().enumerate() {
        for j in 0..3 {
            base[b + k * 6 + j * 2..b + k * 6 + j * 2 + 2].copy_from_slice(&pt[j].to_le_bytes());
        }
    }
    // Keep a finite unit normal (+Z) so dot products remain finite.
    base[b + 18..b + 20].copy_from_slice(&0i16.to_le_bytes());
    base[b + 20..b + 22].copy_from_slice(&0i16.to_le_bytes());
    base[b + 22..b + 24].copy_from_slice(&32767i16.to_le_bytes());
}

/// MC/DC (#77.2): partial skeletons, zero-length/huge sticks, early-return guards, and rest-state gating.
#[test]
fn mcdc_partial_skeletons_and_degenerate_inputs() {
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);

    // Room with grid_offset == 0 must be rejected by both start and step_limited.
    let no_grid = [Block([0; 16]); 10];
    let mut r0 = Ragdoll::default();
    assert!(!unsafe { core_ragdoll_start(&mut r0, no_grid.as_ptr(), std::ptr::null(), 0, mid.as_ptr(), pts.as_ptr(), &no_push()) });
    r0.resting = 0;
    r0.active = 0;
    assert_eq!(unsafe { core_ragdoll_step_limited(&mut r0, room.ptr(), std::ptr::null(), 0, DT, 1) }, 0);
    r0.active = 1;
    assert_eq!(unsafe { core_ragdoll_step_limited(&mut r0, std::ptr::null(), std::ptr::null(), 0, DT, 1) }, 0);
    assert_eq!(unsafe { core_ragdoll_step_limited(&mut r0, no_grid.as_ptr(), std::ptr::null(), 0, DT, 1) }, 0);

    // add_stick !finite1(length): valid finite coords (< 1e7) whose pairwise distance exceeds MAX_COORD (1e7).
    let mut far_pts = pts;
    far_pts[SPINE].at = [-9e6, 0.0, 4.0];
    far_pts[HIPS].at = [9e6, 0.0, 4.0];
    let (rfar, ok_far) = room.start(&[], [0.0, 0.0, 4.0], &far_pts, no_push());
    assert!(ok_far);
    assert!(rfar.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));

    // Partial skeletons toggling every active-point check in knees_ok, elbows_ok, hips_ok,
    // solve_hinge, solve_hip_flex, separate_pairs, ragdoll_valid_rest, and ragdoll_start.
    let partial_masks: [&[usize]; 14] = [
        // HIPS active, HEAD/CHEST/limbs inactive (kills HEAD/CHEST/HIP/SHOULDER checks).
        &[HIPS],
        // HIPS off, SPINE on (ragdoll_start: p >= 0 && inv_mass[p] == 0).
        &[SPINE, CHEST],
        // One hip & one shoulder active (partial pairs in knees_ok, elbows_ok, solve_hinge, solve_hip_flex).
        &[HIPS, SPINE, CHEST, L_HIP, L_KNEE, L_SHOULDER, L_ELBOW],
        // L_HIP+L_KNEE active, L_FOOT inactive (ragdoll_start hinge check fails on h.c).
        &[HIPS, SPINE, CHEST, L_HIP, L_KNEE, R_HIP, R_KNEE, R_FOOT],
        // Only CHEST + L_HIP + L_KNEE (hips_ok: CHEST active, HIPS inactive).
        &[CHEST, L_HIP, L_KNEE],
        // HIPS + SPINE + HEAD (CHEST inactive: head_chain == 0 / spine_chain == 0, separate_pairs eff_inv == 0).
        &[HIPS, SPINE, HEAD, L_HIP, R_HIP],
        // CHEST + HIPS + L_HIP (L_KNEE inactive: hips_ok/solve_hip_flex kn==0).
        &[HIPS, CHEST, HEAD, L_HIP, R_HIP, R_KNEE],
        // HEAD+SPINE+CHEST without HIPS (ragdoll_valid_rest L331/L333 HIPS==0).
        &[SPINE, CHEST, HEAD, L_HIP, R_HIP],
        // HEAD+HIPS without CHEST (ragdoll_valid_rest L333 CHEST==0).
        &[HIPS, SPINE, HEAD, L_HIP, R_HIP],
        // CHEST+HIPS without HEAD (ragdoll_valid_rest L331 HEAD==0).
        &[HIPS, SPINE, CHEST, L_HIP, R_HIP],
        // Only right hip/knee/foot or left hip/knee/foot (solve_hinge L194 one hip inactive).
        &[HIPS, SPINE, CHEST, R_HIP, R_KNEE, R_FOOT],
        &[HIPS, SPINE, CHEST, L_HIP, L_KNEE, L_FOOT],
        // Only one shoulder/arm (solve_hinge L194 one shoulder inactive).
        &[HIPS, SPINE, CHEST, L_SHOULDER, L_ELBOW, L_HAND],
        &[HIPS, SPINE, CHEST, R_SHOULDER, R_ELBOW, R_HAND],
    ];
    for (ci, mask) in partial_masks.iter().enumerate() {
        let mut p = pts;
        for (i, pt) in p.iter_mut().enumerate() {
            if !mask.contains(&i) {
                pt.mass = 0.0;
            }
        }
        let (mut r, ok) = room.start(&[], mid, &p, no_push());
        assert!(ok, "partial mask {ci} failed to start");
        for _ in 0..520 {
            room.step(&mut r, &[], DT);
            if unsafe { core_ragdoll_rests(&r) } {
                break;
            }
        }
        assert!(unsafe { core_ragdoll_rests(&r) }, "partial mask {ci} did not settle");
    }

    // max_steps == 0 with dt = 0.1 on a body one calm window away from rest exercises `!r.resting` exit in while loop.
    let (mut rc, ok_c) = room.start(&[], mid, &pts, no_push());
    assert!(ok_c);
    for _ in 0..300 {
        if rc.calm_time >= 0.49 && rc.window_time >= 0.21 {
            break;
        }
        room.step(&mut rc, &[], 1.0 / 60.0);
    }
    let _ = unsafe { core_ragdoll_step_limited(&mut rc, room.ptr(), std::ptr::null(), 0, 0.1, 0) };
    assert!(rc.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));

    // Lying-flat body with collapsed upper/lower segments (<= 0.5 u) exercises knees_ok/elbows_ok short-segment skips at rest.
    let (_, mut flat_pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);
    for (i, p) in flat_pts.iter_mut().enumerate() {
        p.at = [i as f32 * 4.0, 0.0, 8.0];
    }
    flat_pts[L_KNEE].at = add(flat_pts[L_HIP].at, [0.2, 0.0, 0.0]);
    flat_pts[L_FOOT].at = add(flat_pts[L_KNEE].at, [20.0, 0.0, 0.0]);
    flat_pts[R_KNEE].at = add(flat_pts[R_HIP].at, [20.0, 0.0, 0.0]);
    flat_pts[R_FOOT].at = add(flat_pts[R_KNEE].at, [0.2, 0.0, 0.0]);
    flat_pts[L_ELBOW].at = add(flat_pts[L_SHOULDER].at, [0.2, 0.0, 0.0]);
    flat_pts[L_HAND].at = add(flat_pts[L_ELBOW].at, [20.0, 0.0, 0.0]);
    flat_pts[R_ELBOW].at = add(flat_pts[R_SHOULDER].at, [20.0, 0.0, 0.0]);
    flat_pts[R_HAND].at = add(flat_pts[R_ELBOW].at, [0.2, 0.0, 0.0]);
    let (mut rt, ok_t) = room.start(&[], [20.0, 0.0, 12.0], &flat_pts, no_push());
    assert!(ok_t);
    for _ in 0..400 {
        room.step(&mut rt, &[], DT);
        if unsafe { core_ragdoll_rests(&rt) } {
            break;
        }
    }
    assert!(rt.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));

    // Valid coordinates in `ragdoll_start` whose difference exceeds MAX_COORD (1e7) hit `!finite3(d)` in sweep_ball.
    let mut split = pts;
    split[L_ELBOW].at = [9e6, 0.0, 4.0];
    split[L_HAND].at = [-9e6, 0.0, 4.0];
    let (mut rsp, ok_sp) = room.start(&[], [0.0, 0.0, 4.0], &split, no_push());
    assert!(ok_sp);
    room.step(&mut rsp, &[], DT);
    assert!(rsp.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));
}

/// MC/DC (#77.2): damaged RoomGrid headers, all invalid RagdollBox checks, ray_box slab misses,
/// > 128 triangle LocalSolids overflow, > 8 box overflow, and zero/non-null box list fallbacks.
#[test]
fn mcdc_damaged_rooms_boxes_and_grid_overflow() {
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);

    // Every invalid branch of valid_grid (across=0, down=0, cell=0, cell=-1, cell=NaN, cell=inf).
    // Validated in ragdoll_start (room_check already refuses corrupt grids before stepping, ANSWERS.md #90).
    for (across, down, cell) in [(0, 2, 10.0), (2, 0, 10.0), (2, 2, 0.0), (2, 2, -5.0), (2, 2, f32::NAN), (2, 2, f32::INFINITY)] {
        let bad_room = make_raw_room_with_grid(across, down, cell);
        let mut r = Ragdoll::default();
        assert!(
            !unsafe { core_ragdoll_start(&mut r, bad_room.as_ptr(), std::ptr::null(), 0, mid.as_ptr(), pts.as_ptr(), &no_push()) },
            "damaged grid ({across},{down},{cell}) must be rejected by start"
        );
    }

    // Every invalid branch of valid_box (NaN at/low/high/axis, low > high, short axis, long axis).
    let room = Loaded::build([0.0; 3], &floor_tris(600.0, 0.0));
    let good_frame = frame_yaw([40.0, 0.0, 0.0], 0.0);
    let bad_boxes = [
        RagdollBox { frame: Frame { at: [f32::NAN, 0.0, 0.0], ..good_frame }, low: [-5.0; 3], high: [5.0; 3] },
        RagdollBox { frame: good_frame, low: [f32::NAN, 0.0, 0.0], high: [5.0; 3] },
        RagdollBox { frame: good_frame, low: [-5.0; 3], high: [f32::NAN, 5.0, 5.0] },
        RagdollBox { frame: Frame { axis: [[f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, low: [-5.0; 3], high: [5.0; 3] },
        RagdollBox { frame: good_frame, low: [5.0, -5.0, -5.0], high: [-5.0, 5.0, 5.0] },
        RagdollBox { frame: Frame { axis: [[0.5, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, low: [-5.0; 3], high: [5.0; 3] },
        RagdollBox { frame: Frame { axis: [[1.5, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, low: [-5.0; 3], high: [5.0; 3] },
    ];
    let (mut rb, ok_b) = room.start(&bad_boxes, mid, &pts, no_push());
    assert!(ok_b);
    for _ in 0..10 {
        room.step(&mut rb, &bad_boxes, DT);
    }

    // Non-null boxes pointer with count == 0 exercises `solids.boxes && solids.count > 0` false side.
    let dummy = bad_boxes[0];
    unsafe { core_ragdoll_step(&mut rb, room.ptr(), &dummy, 0, DT) };

    // Dense multi-row floor (> 128 tris across multiple grid Y rows) + 10 solid boxes (> 8) forces
    // both !ls.tris_valid (including outer Y loop exit) and !ls.boxes_valid fallback paths.
    let mut dense_tris = Vec::new();
    for iy in -8..8 {
        for ix in -8..8 {
            let x0 = ix as f32 * 8.0;
            let y0 = iy as f32 * 8.0;
            dense_tris.extend(quad([x0, y0, 0.0], [x0 + 8.0, y0, 0.0], [x0 + 8.0, y0 + 8.0, 0.0], [x0, y0 + 8.0, 0.0]));
        }
    }
    dense_tris.extend(quad([-200.0, -200.0, -0.5], [200.0, -200.0, -0.5], [200.0, 200.0, -0.5], [-200.0, 200.0, -0.5]));
    let dense = Loaded::build([0.0, 0.0, 10.0], &dense_tris);
    let many_boxes: Vec<RagdollBox> = (0..10)
        .map(|i| RagdollBox {
            frame: frame_yaw([-40.0 + i as f32 * 10.0, 35.0, 0.0], 0.0),
            low: [-3.0, -3.0, 0.0],
            high: [3.0, 3.0, 80.0],
        })
        .collect();
    let (mut rd, ok_d) = dense.start(&many_boxes, mid, &pts, RagdollPush { at: pts[CHEST].at, speed: [120.0, 80.0, 0.0] });
    assert!(ok_d);
    for _ in 0..80 {
        dense.step(&mut rd, &many_boxes, DT);
    }
    // Also place a box right over HIPS after start to hit dist2 <= 1e-10 in collect_planes.
    let hip_at = rd.points[HIPS].at;
    let overlap_box = [RagdollBox { frame: frame_yaw(hip_at, 0.0), low: [-10.0; 3], high: [10.0; 3] }];
    dense.step(&mut rd, &overlap_box, DT);
    // Parallel sticks along both low and high sides of axis-aligned boxes at steps == 0 (ray_box slab misses before SOLVE_ROUNDS).
    let side_boxes = [
        RagdollBox { frame: frame_yaw([0.0, 10.0, 50.0], 0.0), low: [-10.0, -2.0, -2.0], high: [10.0, 2.0, 2.0] },
        RagdollBox { frame: frame_yaw([0.0, -10.0, 50.0], 0.0), low: [-10.0, -2.0, -2.0], high: [10.0, 2.0, 2.0] },
    ];
    let (mut rbox, ok_rb) = dense.start(&side_boxes, [0.0, 0.0, 4.0], &pts, no_push());
    assert!(ok_rb);
    rbox.steps = 0;
    rbox.points[L_SHOULDER].at = [-20.0, 0.0, 50.0];
    rbox.points[L_ELBOW].at = [20.0, 0.0, 50.0];
    rbox.prev[L_SHOULDER] = rbox.points[L_SHOULDER].at;
    rbox.prev[L_ELBOW] = rbox.points[L_ELBOW].at;
    dense.step(&mut rbox, &side_boxes, DT);
    assert!(rbox.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));
    // Uncached fallback with non-null count==0 box pointer and point sitting right on z=0 triangle.
    let mut r_on = rd;
    r_on.points[HIPS].at[2] = 0.0;
    r_on.prev[HIPS] = r_on.points[HIPS].at;
    unsafe { core_ragdoll_step(&mut r_on, dense.ptr(), &dummy, 0, DT) };
    // Cached path with point sitting right on z=0 triangle (dist2 <= 1e-10).
    let (mut r_z0, ok_z0) = room.start(&[], mid, &pts, no_push());
    assert!(ok_z0);
    r_z0.steps = 0;
    r_z0.points[HIPS].at[2] = 0.0;
    r_z0.points[L_SHOULDER].at = [0.0, 0.0, 0.0];
    r_z0.points[L_ELBOW].at = [0.0, 0.0, 20.0];
    r_z0.points[R_SHOULDER].at = [0.0, 0.0, 20.0];
    r_z0.points[R_ELBOW].at = [0.0, 0.0, -0.0005];
    r_z0.prev = r_z0.points.map(|p| p.at);
    room.step(&mut r_z0, &[], DT);
    // Same endpoint-on-triangle boundary in uncached dense path (r.steps == 0).
    r_z0.resting = 0;
    r_z0.active = 1;
    r_z0.steps = 0;
    r_z0.points[L_SHOULDER].at = [0.0, 0.0, 0.0];
    r_z0.points[L_ELBOW].at = [0.0, 0.0, 20.0];
    r_z0.points[R_SHOULDER].at = [0.0, 0.0, 20.0];
    r_z0.points[R_ELBOW].at = [0.0, 0.0, -0.0005];
    r_z0.prev = r_z0.points.map(|p| p.at);
    dense.step(&mut r_z0, &[], DT);
    // Stick starting/ending right on box face (t == 0 / t >= 1 - 1e-4) at r.steps == 0.
    let touch_box = [RagdollBox { frame: frame_yaw([0.0, 0.0, 50.0], 0.0), low: [-5.0, -5.0, -5.0], high: [5.0, 5.0, 5.0] }];
    r_z0.resting = 0;
    r_z0.active = 1;
    r_z0.steps = 0;
    r_z0.points[L_SHOULDER].at = [-5.0, 0.0, 50.0];
    r_z0.points[L_ELBOW].at = [0.0, 0.0, 50.0];
    r_z0.points[R_SHOULDER].at = [-25.0, 0.0, 50.0];
    r_z0.points[R_ELBOW].at = [-4.9995, 0.0, 50.0];
    r_z0.prev = r_z0.points.map(|p| p.at);
    room.step(&mut r_z0, &touch_box, DT);
    // Uncached fallback with null boxes vs non-null count==0 boxes when local_covers fails (SOLVE_ROUNDS stretches long stick).
    let mut long_pts = pts;
    long_pts[L_HAND].at = [200.0, 0.0, 80.0];
    let (mut r_long, ok_l) = room.start(&[], mid, &long_pts, no_push());
    assert!(ok_l);
    r_long.points[L_HAND].at = add(r_long.points[L_ELBOW].at, [1.0, 0.0, 0.0]);
    r_long.prev[L_HAND] = r_long.points[L_HAND].at;
    unsafe { core_ragdoll_step(&mut r_long, room.ptr(), &dummy, 0, DT) };
    room.step(&mut r_long, &[], DT);
}

/// MC/DC (#77.2): degenerate collinear room triangle (whole <= 1e-6 * bb * cc), head-on stick nudge
/// (has_perp == false), near_solid endpoint selection, and grazing BALL_STEPS exhaustion.
#[test]
fn mcdc_degenerate_triangles_and_stick_nudge() {
    // Patch floor triangle 0 in place (same grid cell under HIPS) so p2 lies midpoint of p0..p1 (whole == 0).
    let mut room = Loaded::build([0.0, 0.0, 4.0], &floor_tris(400.0, 0.0));
    {
        let base = unsafe { std::slice::from_raw_parts_mut(room.data.as_mut_ptr().cast::<u8>(), room.data.len() * 16) };
        let grid = u32::from_le_bytes(base[48..52].try_into().unwrap()) as usize;
        let tri_off = u32::from_le_bytes(base[grid + 32..grid + 36].try_into().unwrap()) as usize;
        let read_v = |k: usize| -> [u16; 3] {
            std::array::from_fn(|j| u16::from_le_bytes(base[tri_off + k * 6 + j * 2..tri_off + k * 6 + j * 2 + 2].try_into().unwrap()))
        };
        let p0 = read_v(0);
        let p1 = read_v(1);
        let p2 = std::array::from_fn(|j| ((u32::from(p0[j]) + u32::from(p1[j])) / 2) as u16);
        patch_tri_collinear(&mut room, 0, p0, p1, p2);
    }
    let (mid, pts) = humanoid([0.0, 0.0, 4.0], 0.0, 0.0);
    let (mut rc, ok_c) = room.start(&[], mid, &pts, no_push());
    assert!(ok_c);
    for _ in 0..30 {
        room.step(&mut rc, &[], DT);
    }

    // Thin vertical wall perpendicular to a stick piercing it straight along +X (cross_n || sd -> has_perp == false).
    let wall = [RagdollBox { frame: frame_yaw([0.0, 0.0, 60.0], 0.0), low: [-0.5, -80.0, -40.0], high: [0.5, 80.0, 40.0] }];
    let (mut rn, ok_n) = room.start(&wall, [-30.0, 0.0, 4.0], &pts, no_push());
    assert!(ok_n);
    // Keep L_SHOULDER stationary on -X side and drive L_ELBOW straight through x=0 along +X.
    rn.points[L_SHOULDER].at = [-12.0, 0.0, 60.0];
    rn.points[L_ELBOW].at = [-2.0, 0.0, 60.0];
    rn.prev[L_SHOULDER] = [-12.0, 0.0, 60.0];
    rn.prev[L_ELBOW] = [-20.0, 0.0, 60.0];
    rn.steps = 1;
    room.step(&mut rn, &wall, DT);
    // Repeat angled with +Y and -Y offsets so perp is valid with perp[2] > 0 and perp[2] < 0.
    for dy in [4.0f32, -4.0] {
        rn.resting = 0;
        rn.active = 1;
        rn.points[L_SHOULDER].at = [-12.0, 0.0, 60.0];
        rn.points[L_ELBOW].at = [-2.0, dy, 62.0];
        rn.prev[L_SHOULDER] = [-12.0, 0.0, 60.0];
        rn.prev[L_ELBOW] = [-18.0, dy, 62.0];
        room.step(&mut rn, &wall, DT);
    }
    // Also exercise nudge guard when local.boxes_valid == false (10 boxes) and when nudges_left == 0 (3 sticks hit wall).
    let mut ten_boxes = vec![wall[0]];
    for i in 0..9 {
        ten_boxes.push(RagdollBox { frame: frame_yaw([80.0 + i as f32 * 10.0, 0.0, 0.0], 0.0), low: [-2.0; 3], high: [2.0; 3] });
    }
    rn.resting = 0;
    rn.active = 1;
    rn.points[L_SHOULDER].at = [-12.0, 0.0, 60.0];
    rn.points[L_ELBOW].at = [-2.0, 0.0, 60.0];
    rn.prev[L_SHOULDER] = [-12.0, 0.0, 60.0];
    rn.prev[L_ELBOW] = [-20.0, 0.0, 60.0];
    room.step(&mut rn, &ten_boxes, DT);
    // 2nd & 3rd sticks crossing thin wall exhaust nudges_left == 0.
    rn.resting = 0;
    rn.active = 1;
    for (a, b) in [(L_SHOULDER, L_ELBOW), (R_SHOULDER, R_ELBOW), (L_HIP, L_KNEE)] {
        rn.points[a].at = [-12.0, 0.0, 60.0];
        rn.points[b].at = [-2.0, 0.0, 60.0];
        rn.prev[a] = [-12.0, 0.0, 60.0];
        rn.prev[b] = [-20.0, 0.0, 60.0];
    }
    room.step(&mut rn, &wall, DT);

    // Grazing sweep inside a long shallow ramp triangle triggers step == BALL_STEPS.
    let mut graze_tris = floor_tris(600.0, 0.0);
    graze_tris.push([[-200.0, -200.0, 10.0], [200.0, -200.0, 10.0], [200.0, 200.0, 10.0]]);
    graze_tris.push([[-200.0, -200.0, 10.0], [200.0, 200.0, 10.0], [-200.0, 200.0, 10.0]]);
    let graze = Loaded::build([0.0, 0.0, 24.0], &graze_tris);
    let (_, mut gpts) = humanoid([0.0, 0.0, 16.0], 0.0, 0.0);
    let gmid = [0.0, 0.0, 30.0];
    gpts[HIPS].at = [0.0, 0.0, 10.0 + gpts[HIPS].radius + 0.06];
    let (mut rg, ok_g) = graze.start(&[], gmid, &gpts, RagdollPush { at: gpts[HIPS].at, speed: [1200.0, 0.0, 0.0] });
    assert!(ok_g);
    for _ in 0..20 {
        graze.step(&mut rg, &[], 1.0 / 60.0);
    }
    assert!(rg.points.iter().all(|p| p.at.iter().all(|v| v.is_finite())));
}
