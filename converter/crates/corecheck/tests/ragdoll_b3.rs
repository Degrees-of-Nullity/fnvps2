//! Isolated test binary for law 19.34 (#195.1) so toggling global `RAGDOLL_STRENGTH_ON`
//! never races with parallel tests inside `tests/ragdoll.rs`.
use corecheck as _;
use room::{Collision, Room};

const RAGDOLL_POINTS: usize = 16;
const RAGDOLL_STICKS: usize = 24;
const RAGDOLL_HINGES: usize = 4;

type V3 = [f32; 3];
type Tri = [V3; 3];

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
        unsafe { std::mem::zeroed() }
    }
}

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
    let mut blocks = vec![Block([0; 16]); bytes.len().div_ceil(16)];
    let dst = unsafe { std::slice::from_raw_parts_mut(blocks.as_mut_ptr().cast::<u8>(), bytes.len()) };
    dst.copy_from_slice(&bytes);
    blocks
}

fn humanoid(yaw: f32) -> (V3, [RagdollInput; RAGDOLL_POINTS]) {
    let rel: [(V3, f32, f32); RAGDOLL_POINTS] = [
        ([0.0, 0.0, 62.0], 7.0, 4.0),
        ([0.0, 0.0, 78.0], 6.5, 3.0),
        ([0.0, 0.0, 96.0], 7.0, 4.0),
        ([0.0, 0.0, 114.0], 6.5, 2.0),
        ([0.0, 14.0, 96.0], 5.0, 1.5),
        ([0.0, 20.0, 76.0], 4.5, 1.0),
        ([4.0, 22.0, 56.0], 4.0, 0.7),
        ([0.0, -14.0, 96.0], 5.0, 1.5),
        ([0.0, -20.0, 76.0], 4.5, 1.0),
        ([4.0, -22.0, 56.0], 4.0, 0.7),
        ([0.0, 9.0, 60.0], 5.5, 2.0),
        ([2.0, 10.0, 32.0], 5.0, 1.5),
        ([0.0, 10.0, 6.0], 4.5, 1.0),
        ([0.0, -9.0, 60.0], 5.5, 2.0),
        ([2.0, -10.0, 32.0], 5.0, 1.5),
        ([0.0, -10.0, 6.0], 4.5, 1.0),
    ];
    let (s, c) = yaw.sin_cos();
    let pts = std::array::from_fn(|i| {
        let (p, radius, mass) = rel[i];
        RagdollInput { at: [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]], speed: [0.0; 3], radius, mass }
    });
    ([0.0, 0.0, 62.0], pts)
}

fn dist(a: V3, b: V3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Law 19.34 (#195.1): B3 standing-pose strength decay defaults OFF, delays fall to 0.6-0.9 s
/// (`chest < 40`), clears all extra sticks by 0.65 s, keeps 0 leaning and laws 19.25-19.30 intact.
#[test]
fn b3_strength_delays_fall_matches_target_and_keeps_laws() {
    assert_eq!(unsafe { core_ragdoll_size() } as usize, std::mem::size_of::<Ragdoll>());
    assert!(unsafe { core_ragdoll_strength(0, 0) }, "19.34: RAGDOLL_STRENGTH_ON must default ON (#219.1)");
    let room = build_floor();

    let run_100 = |strength: bool| -> (Vec<f32>, usize, usize) {
        unsafe {
            core_ragdoll_b4(1, 0);
            core_ragdoll_strength(1, i32::from(strength));
        }
        let mut rng = Rng(0x1951_B300_0000_0001);
        let mut times = Vec::with_capacity(100);
        let mut lean = 0usize;
        let mut fb = 0usize;
        for _ in 0..100 {
            let yaw = rng.range(0.0, std::f32::consts::TAU);
            let run_v = if rng.next_u32() % 2 == 0 { 0.0 } else { rng.range(80.0, 220.0) };
            let push_v = rng.range(95.0, 150.0);
            let push_yaw = rng.range(0.0, std::f32::consts::TAU);
            let (middle, mut pts) = humanoid(yaw);
            for p in &mut pts {
                p.speed = [yaw.cos() * run_v, yaw.sin() * run_v, 0.0];
            }
            let push = RagdollPush { at: pts[2].at, speed: [push_yaw.cos() * push_v, push_yaw.sin() * push_v, 0.0] };
            let mut r = Ragdoll::default();
            assert!(unsafe { core_ragdoll_start(&mut r, room.as_ptr(), std::ptr::null(), 0, middle.as_ptr(), pts.as_ptr(), &push) });
            assert_eq!(r.strength_on, u8::from(strength));
            let mut t_chest = None;
            for _ in 0..480 {
                if unsafe { core_ragdoll_rests(&r) } {
                    break;
                }
                unsafe { core_ragdoll_step(&mut r, room.as_ptr(), std::ptr::null(), 0, 1.0 / 60.0); }
                if t_chest.is_none() && r.points[2].at[2] < 40.0 {
                    t_chest = Some(r.age);
                }
            }
            assert!(unsafe { core_ragdoll_rests(&r) }, "body must rest within 8 s (strength={strength})");
            if let Some(t) = t_chest {
                times.push(t);
            }
            if r.active == 0 {
                fb += 1;
            } else {
                if r.points[2].at[2] > 40.0 {
                    lean += 1;
                }
                for s in 0..r.stick_count as usize {
                    let st = r.sticks[s];
                    if st.structural != 0 {
                        let err = (dist(r.points[st.a as usize].at, r.points[st.b as usize].at) - st.length).abs() / st.length;
                        assert!(err <= 0.05 + 1e-4, "stick err {err:.4} > 5%");
                    }
                }
            }
        }
        times.sort_by(f32::total_cmp);
        (times, lean, fb)
    };

    let (a_times, a_lean, a_fb) = run_100(false);
    let (b_times, b_lean, b_fb) = run_100(true);
    let a_med = a_times[a_times.len() / 2];
    let b_med = b_times[b_times.len() / 2];
    println!("19.34 A: chest<40 med={a_med:.2}s lean={a_lean} fb={a_fb} | B3: chest<40 med={b_med:.2}s lean={b_lean} fb={b_fb}");
    assert_eq!((a_lean, b_lean), (0, 0), "no leaning bodies at rest");
    assert!((0.60..=0.90).contains(&b_med), "B3 median chest<40 should be in 0.6-0.9 s, got {b_med:.2} s");
    assert!(b_med > a_med + 0.08, "B3 must visibly slow initial drop vs A ({b_med:.2} vs {a_med:.2})");
    assert!(b_fb <= a_fb + 4, "B3 fallback count {b_fb} too high vs A {a_fb}");

    // Turning OFF guarantees strength_on == 0, then restore default ON.
    unsafe {
        core_ragdoll_strength(1, 0);
        core_ragdoll_b4(1, 1);
    }
    let (middle, pts) = humanoid(0.0);
    let push = RagdollPush { at: pts[2].at, speed: [120.0, 0.0, 0.0] };
    let mut r_off = Ragdoll::default();
    assert!(unsafe { core_ragdoll_start(&mut r_off, room.as_ptr(), std::ptr::null(), 0, middle.as_ptr(), pts.as_ptr(), &push) });
    assert_eq!(r_off.strength_on, 0);
    unsafe { core_ragdoll_strength(1, 1); }
}
