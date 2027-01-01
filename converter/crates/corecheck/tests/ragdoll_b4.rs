//! Isolated test binary for #216 (B4 falls) so toggling global `RAGDOLL_STRENGTH_ON` /
//! `RAGDOLL_B4_ON` never races with parallel tests inside `ragdoll.rs` or `ragdoll_b3.rs`.
use corecheck as _;
use room::{Collision, Room};

const RAGDOLL_POINTS: usize = 16;
const RAGDOLL_STICKS: usize = 24;
const RAGDOLL_HINGES: usize = 4;

type V3 = [f32; 3];
type Tri = [V3; 3];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollInput { at: [f32; 3], speed: [f32; 3], radius: f32, mass: f32 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollPush { at: [f32; 3], speed: [f32; 3] }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollPoint { at: [f32; 3], radius: f32 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollStick { a: u8, b: u8, structural: u8, pad: u8, length: f32 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct RagdollHinge { a: u8, b: u8, c: u8, bend_sign: i8, max_bend: f32 }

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
impl Default for Ragdoll { fn default() -> Self { unsafe { std::mem::zeroed() } } }
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

extern "C" {
    fn core_ragdoll_size() -> u32;
    fn core_ragdoll_start(r: *mut Ragdoll, room: *const Block, boxes: *const u8, box_count: i32, middle: *const f32, points: *const RagdollInput, push: *const RagdollPush) -> bool;
    fn core_ragdoll_step(r: *mut Ragdoll, room: *const Block, boxes: *const u8, box_count: i32, dt: f32);
    fn core_ragdoll_rests(r: *const Ragdoll) -> bool;
    fn core_ragdoll_strength(set: i32, on: i32) -> bool;
    fn core_ragdoll_b4(set: i32, on: i32) -> bool;
}

struct Rng(u64);
impl Rng {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.next_u32() >> 8) as f32 / 16_777_216.0)
    }
}

fn build_floor() -> Vec<Block> {
    let h = 600.0f32;
    let tris: Vec<Tri> = vec![
        [[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0]],
        [[-h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0]],
    ];
    let room = Room::build([0.0, 0.0, 0.0], 0.0, vec![], &[], Collision::build(&tris).unwrap());
    let bytes = room.write();
    let mut out = vec![Block([0; 16]); bytes.len().div_ceil(16)];
    let dst = unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<u8>(), bytes.len()) };
    dst.copy_from_slice(&bytes);
    out
}

fn humanoid(yaw: f32) -> ([f32; 3], [RagdollInput; RAGDOLL_POINTS]) {
    const BASE: [[f32; 3]; RAGDOLL_POINTS] = [
        [0.0, 0.0, 62.0], [0.0, 0.0, 76.0], [0.0, 0.0, 92.0], [0.0, 0.0, 110.0],
        [-12.0, 0.0, 92.0], [-14.0, 2.0, 74.0], [-14.0, 4.0, 56.0],
        [12.0, 0.0, 92.0], [14.0, 2.0, 74.0], [14.0, 4.0, 56.0],
        [-7.0, 0.0, 58.0], [-7.0, 2.0, 34.0], [-7.0, 0.0, 8.0],
        [7.0, 0.0, 58.0], [7.0, 2.0, 34.0], [7.0, 0.0, 8.0],
    ];
    const RAD: [f32; RAGDOLL_POINTS] = [8.5, 8.5, 8.5, 8.5, 5.5, 5.5, 5.5, 5.5, 5.5, 5.5, 6.0, 5.5, 5.5, 6.0, 5.5, 5.5];
    const MASS: [f32; RAGDOLL_POINTS] = [4.0, 3.0, 4.0, 2.0, 1.5, 1.0, 0.7, 1.5, 1.0, 0.7, 2.0, 1.5, 1.0, 2.0, 1.5, 1.0];
    let (s, c) = yaw.sin_cos();
    let mut out = [RagdollInput::default(); RAGDOLL_POINTS];
    for i in 0..RAGDOLL_POINTS {
        let [x, y, z] = BASE[i];
        out[i] = RagdollInput { at: [c * x - s * y, s * x + c * y, z], speed: [0.0; 3], radius: RAD[i], mass: MASS[i] };
    }
    ([0.0, 0.0, 62.0], out)
}

fn dist(a: V3, b: V3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

static B4_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// #216 (B4): topples over feet (lean >= 30 deg), never folds in two (chest-thigh >= 81 deg
/// from skeleton.nif), lies long (head-to-farther-foot >= 65% in >= 9/10), rest height <= 30,
/// time 0.6-0.9 s, and clean fallbacks.
#[test]
fn b4_topples_stretches_and_respects_skeleton_bounds() {
    let _g = B4_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(unsafe { core_ragdoll_size() } as usize, std::mem::size_of::<Ragdoll>());
    assert!(unsafe { core_ragdoll_strength(0, 0) }, "RAGDOLL_STRENGTH_ON must default ON (#219.1)");
    let room = build_floor();
    unsafe {
        core_ragdoll_b4(1, 1);
        core_ragdoll_strength(1, 1);
    }
    let mut rng = Rng(0x2160_B400_0000_0001);
    let mut leans = Vec::with_capacity(100);
    let mut t40 = Vec::with_capacity(100);
    let mut stretched = 0usize;
    let mut fb = 0usize;
    for i in 0..100 {
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let run_v = if rng.next_u32() % 3 == 0 { rng.range(120.0, 220.0) } else { 0.0 };
        let push_v = rng.range(100.0, 220.0);
        let push_yaw = rng.range(0.0, std::f32::consts::TAU);
        let (middle, mut pts) = humanoid(yaw);
        let stand_h = pts[3].at[2] - pts[12].at[2];
        let half_hip_z = pts[0].at[2] * 0.5;
        for p in &mut pts {
            p.speed = [yaw.cos() * run_v, yaw.sin() * run_v, 0.0];
        }
        let push = RagdollPush { at: pts[2].at, speed: [push_yaw.cos() * push_v, push_yaw.sin() * push_v, 0.0] };
        let mut r = Ragdoll::default();
        assert!(unsafe { core_ragdoll_start(&mut r, room.as_ptr(), std::ptr::null(), 0, middle.as_ptr(), pts.as_ptr(), &push) });
        assert_eq!(r.strength_on, 2);
        let mut t_ch = None;
        let mut lean_half = None;
        for _ in 0..480 {
            if unsafe { core_ragdoll_rests(&r) } { break; }
            unsafe { core_ragdoll_step(&mut r, room.as_ptr(), std::ptr::null(), 0, 1.0 / 60.0); }
            if t_ch.is_none() && r.points[2].at[2] < 40.0 { t_ch = Some(r.age); }
            if lean_half.is_none() && r.points[0].at[2] <= half_hip_z {
                let up = [r.points[2].at[0] - r.points[0].at[0], r.points[2].at[1] - r.points[0].at[1], r.points[2].at[2] - r.points[0].at[2]];
                let ul = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1.0);
                lean_half = Some((up[2] / ul).clamp(-1.0, 1.0).acos().to_degrees());
            }
        }
        assert!(unsafe { core_ragdoll_rests(&r) });
        if r.active == 0 {
            fb += 1;
            println!("  B4 level-floor fb #{i}: age={:.2} hip_z={:.1} ch_z={:.1} hd_z={:.1}", r.age, r.points[0].at[2], r.points[2].at[2], r.points[3].at[2]);
            continue;
        }
        if let Some(t) = t_ch { t40.push(t); }
        if let Some(l) = lean_half { leans.push(l); }
        let hf = dist(r.points[3].at, r.points[12].at).max(dist(r.points[3].at, r.points[15].at)) / stand_h;
        if hf >= 0.65 { stretched += 1; }
        let up = [r.points[2].at[0] - r.points[0].at[0], r.points[2].at[1] - r.points[0].at[1], r.points[2].at[2] - r.points[0].at[2]];
        let ul = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        for kn in [11usize, 14usize] {
            let th = [r.points[kn].at[0] - r.points[0].at[0], r.points[kn].at[1] - r.points[0].at[1], r.points[kn].at[2] - r.points[0].at[2]];
            let tl = (th[0] * th[0] + th[1] * th[1] + th[2] * th[2]).sqrt();
            let deg = ((up[0] * th[0] + up[1] * th[1] + up[2] * th[2]) / (ul * tl)).clamp(-1.0, 1.0).acos().to_degrees();
            assert!(deg >= 81.0 - 0.1, "chest-thigh angle {deg:.1} < 81 deg");
        }
        for p in 0..16 {
            if matches!(p, 0 | 4 | 7 | 10 | 13) { continue; }
            let h_above = r.points[p].at[2] - r.points[p].radius;
            assert!(h_above <= 30.0 + 0.1, "rest point {p} height {h_above:.1} > 30");
        }
    }
    unsafe { core_ragdoll_strength(1, 1); }
    leans.sort_by(f32::total_cmp);
    t40.sort_by(f32::total_cmp);
    let lean_med = leans[leans.len() / 2];
    let t_med = t40[t40.len() / 2];
    println!("216 B4: lean_med={lean_med:.1}deg hf>=65%={stretched}/100 t40_med={t_med:.2}s fb={fb}");
    assert!(fb <= 1, "B4 level-floor fallbacks {fb} > 1");
    assert!(lean_med >= 30.0, "B4 median lean at half hip height {lean_med:.1} < 30 deg");
    assert!(stretched >= 90, "B4 stretched {stretched}/100 < 90");
    assert!((0.60..=0.90).contains(&t_med), "B4 median chest<40 {t_med:.2} outside 0.6-0.9 s");
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Frame { axis: [[f32; 3]; 3], at: [f32; 3] }

#[repr(C)]
#[derive(Clone, Copy)]
struct RagdollBox { frame: Frame, low: [f32; 3], high: [f32; 3] }

/// Review fix (#216): a B4 body resting cleanly on top of a solid box > 30 u above the room floor
/// must pass `ragdoll_valid_rest` instead of falling back to D1 at 8 s.
#[test]
fn b4_rests_cleanly_on_solid_box_above_floor() {
    let _g = B4_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let room = build_floor();
    let bx = RagdollBox {
        frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0, 0.0, 0.0] },
        low: [-300.0, -300.0, 0.0],
        high: [300.0, 300.0, 45.0],
    };
    unsafe {
        core_ragdoll_b4(1, 1);
        core_ragdoll_strength(1, 1);
    }
    let (mut middle, mut pts) = humanoid(0.0);
    middle[2] += 45.0;
    for p in &mut pts {
        p.at[2] += 45.0;
    }
    let push = RagdollPush { at: pts[2].at, speed: [140.0, 0.0, 0.0] };
    let mut r = Ragdoll::default();
    assert!(unsafe {
        core_ragdoll_start(&mut r, room.as_ptr(), (&bx as *const RagdollBox).cast::<u8>(), 1, middle.as_ptr(), pts.as_ptr(), &push)
    });
    for _ in 0..480 {
        if unsafe { core_ragdoll_rests(&r) } { break; }
        unsafe { core_ragdoll_step(&mut r, room.as_ptr(), (&bx as *const RagdollBox).cast::<u8>(), 1, 1.0 / 60.0); }
    }
    unsafe { core_ragdoll_strength(1, 1); }
    assert!(unsafe { core_ragdoll_rests(&r) }, "body must come to rest");
    assert_eq!(r.active, 1, "body on z=45 solid box must NOT D1-fallback at age={:.2}", r.age);
    assert!(r.points[3].at[2] >= 45.0, "head must stay on top of solid box (z={:.1})", r.points[3].at[2]);
}
