//! Unit tests of runtime/core/gait.{h,cpp} (spine joining, air moment search and lossless code).

use corecheck as _;
use std::ptr;

const NO_PARENT: u32 = u32::MAX;
const BONE_PLAIN: u32 = 0;
const BONE_HEAD: u32 = 1;
const BONE_WEAPON: u32 = 2;
const BONE_NECK: u32 = 3;
const ANIM_IDLE: u32 = 0;
const ANIM_RUN: u32 = 2;
const ACTOR_BONES: u32 = 40;
const AIR_NONE: u16 = 0xffff;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct ActorHeader {
    magic: [u8; 4],
    version: u32,
    textures: u32,
    batches: u32,
    corners: u32,
    points: u32,
    weights: u32,
    runs: u32,
    bones: u32,
    animations: u32,
    texture_offset: u32,
    batch_offset: u32,
    corner_offset: u32,
    index_offset: u32,
    weight_offset: u32,
    run_offset: u32,
    bone_offset: u32,
    animation_offset: u32,
    reach: f32,
    height: f32,
    id: u32,
    normal_offset: u32,
    face_offset: u32,
    opens: u16,
    shuts: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ActorBone {
    parent: u32,
    role: u32,
    at: [f32; 3],
    size: f32,
    ahead: [i8; 3],
    name: u8,
    up: [i8; 3],
    zero: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ActorAnimation {
    role: u32,
    poses: u32,
    loops: u32,
    rate: f32,
    travel: [f32; 2],
    unit: f32,
    movers: u32,
    turn_offset: u32,
    move_offset: u32,
    mover_offset: u32,
    box_offset: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Joint {
    turn: [f32; 4],
    at: [f32; 4],
}

extern "C" {
    fn core_gait_join(actor: *const ActorHeader, lower: *const Joint, upper: *const Joint, hip: f32, out: *mut Joint) -> bool;
    fn core_gait_air_moment(actor: *const ActorHeader, seconds: *mut f32) -> bool;
    fn core_gait_air_code(actor: *const ActorHeader) -> u16;
    fn core_gait_air_decode(actor: *const ActorHeader, code: u16) -> f32;
}

const fn bone(parent: u32, role: u32, at: [f32; 3], name: u8) -> ActorBone {
    ActorBone { parent, role, at, size: 1.0, ahead: [0; 3], name, up: [0; 3], zero: 0 }
}

const fn id_joint(at: [f32; 3]) -> Joint {
    Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [at[0], at[1], at[2], 1.0] }
}

fn push_bytes<T: Copy>(buf: &mut Vec<u8>, items: &[T]) -> u32 {
    while buf.len() % 16 != 0 {
        buf.push(0);
    }
    let off = buf.len() as u32;
    let bytes = unsafe { std::slice::from_raw_parts(items.as_ptr().cast::<u8>(), std::mem::size_of_val(items)) };
    buf.extend_from_slice(bytes);
    off
}

struct AnimSpec {
    role: u32,
    poses: u32,
    loops: u32,
    rate: f32,
    unit: f32,
    turns: Vec<[i16; 4]>,
    movers: Vec<u8>,
    moves: Vec<[i16; 3]>,
}

fn build_actor(bones: &[ActorBone], anims: &[AnimSpec]) -> Vec<u8> {
    assert_eq!(std::mem::size_of::<ActorHeader>(), 96);
    assert_eq!(std::mem::size_of::<ActorBone>(), 32);
    assert_eq!(std::mem::size_of::<ActorAnimation>(), 48);
    let mut buf = vec![0u8; 96];
    let bone_offset = push_bytes(&mut buf, bones);
    let mut headers = Vec::with_capacity(anims.len());
    for a in anims {
        let turn_offset = if a.turns.is_empty() { 0 } else { push_bytes(&mut buf, &a.turns) };
        let mover_offset = if a.movers.is_empty() { 0 } else { push_bytes(&mut buf, &a.movers) };
        let move_offset = if a.moves.is_empty() { 0 } else { push_bytes(&mut buf, &a.moves) };
        headers.push(ActorAnimation {
            role: a.role,
            poses: a.poses,
            loops: a.loops,
            rate: a.rate,
            travel: [0.0, 0.0],
            unit: a.unit,
            movers: a.movers.len() as u32,
            turn_offset,
            move_offset,
            mover_offset,
            box_offset: 0,
        });
    }
    let animation_offset = if headers.is_empty() { 0 } else { push_bytes(&mut buf, &headers) };
    let head = ActorHeader {
        magic: *b"ACTR",
        version: 3,
        textures: 0,
        batches: 0,
        corners: 0,
        points: 0,
        weights: 0,
        runs: 0,
        bones: bones.len() as u32,
        animations: headers.len() as u32,
        texture_offset: 0,
        batch_offset: 0,
        corner_offset: 0,
        index_offset: 0,
        weight_offset: 0,
        run_offset: 0,
        bone_offset,
        animation_offset,
        reach: 100.0,
        height: 100.0,
        id: 1,
        normal_offset: 0,
        face_offset: 0,
        opens: 0,
        shuts: 0,
    };
    let hb = unsafe { std::slice::from_raw_parts((&head as *const ActorHeader).cast::<u8>(), 96) };
    buf[..96].copy_from_slice(hb);
    buf
}

fn head_ptr(buf: &[u8]) -> *const ActorHeader {
    assert_eq!(buf.as_ptr() as usize % 16, 0);
    buf.as_ptr().cast()
}

fn aligned_copy(src: &[u8]) -> Vec<u128> {
    let words = src.len().div_ceil(16);
    let mut out = vec![0u128; words];
    unsafe { ptr::copy_nonoverlapping(src.as_ptr(), out.as_mut_ptr().cast(), src.len()) };
    out
}

fn actor_bytes(src: &[u8]) -> Vec<u128> {
    aligned_copy(src)
}

fn as_header(buf: &[u128]) -> *const ActorHeader {
    head_ptr(unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), buf.len() * 16) })
}

fn id_turns(poses: u32, bones: usize) -> Vec<[i16; 4]> {
    vec![[0, 0, 0, 32767]; poses as usize * bones]
}

#[test]
fn gait_join_guards_chains_hips_and_quats() {
    let bones = [
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 0.0], 0),  // 0 root
        bone(0, BONE_PLAIN, [0.0, 0.0, 10.0], 0),         // 1 hip_bone
        bone(1, BONE_PLAIN, [0.0, 0.0, 10.0], 1),         // 2 spine 1 (chain[0])
        bone(2, BONE_PLAIN, [0.0, 0.0, 10.0], 2),         // 3 spine 2
        bone(3, BONE_PLAIN, [0.0, 0.0, 10.0], 3),         // 4 spine 3
        bone(4, BONE_HEAD, [0.0, 0.0, 10.0], 6),          // 5 head
        bone(1, BONE_PLAIN, [0.0, 5.0, -20.0], 0),        // 6 leg (under hip_bone, outside upper tree)
        bone(0, BONE_PLAIN, [5.0, 0.0, 0.0], 0),          // 7 prop (under root, outside hip_bone)
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 0.0], 0),  // 8 second root (covers root != NO_PARENT)
    ];
    let raw = build_actor(&bones, &[]);
    let a = actor_bytes(&raw);
    let mut lower = vec![id_joint([0.0; 3]); bones.len()];
    for (j, b) in lower.iter_mut().zip(&bones) {
        j.at = [b.at[0], b.at[1], b.at[2], 1.0];
    }
    let mut upper = lower.clone();
    // Flip upper spine quaternion sign so qslerp sees d < 0.0f.
    upper[2].turn = [0.0, 0.0, 0.0, -1.0];
    upper[3].turn = [0.0, 0.0, 0.5, -0.8660254];
    let mut out = vec![Joint::default(); bones.len()];

    unsafe {
        // Guard MC/DC: flip one argument at a time.
        assert!(!core_gait_join(ptr::null(), lower.as_ptr(), upper.as_ptr(), 0.2, out.as_mut_ptr()));
        assert!(!core_gait_join(as_header(&a), ptr::null(), upper.as_ptr(), 0.2, out.as_mut_ptr()));
        assert!(!core_gait_join(as_header(&a), lower.as_ptr(), ptr::null(), 0.2, out.as_mut_ptr()));
        assert!(!core_gait_join(as_header(&a), lower.as_ptr(), upper.as_ptr(), 0.2, ptr::null_mut()));

        let mut bad = raw.clone();
        bad[32..36].copy_from_slice(&0u32.to_le_bytes());
        let bad0 = actor_bytes(&bad);
        assert!(!core_gait_join(as_header(&bad0), lower.as_ptr(), upper.as_ptr(), 0.2, out.as_mut_ptr()));
        bad[32..36].copy_from_slice(&(ACTOR_BONES + 1).to_le_bytes());
        let bad41 = actor_bytes(&bad);
        assert!(!core_gait_join(as_header(&bad41), lower.as_ptr(), upper.as_ptr(), 0.2, out.as_mut_ptr()));

        // Valid join with hip != 0 and hip == 0.
        assert!(core_gait_join(as_header(&a), lower.as_ptr(), upper.as_ptr(), 0.3, out.as_mut_ptr()));
        assert!(core_gait_join(as_header(&a), lower.as_ptr(), upper.as_ptr(), 0.0, out.as_mut_ptr()));

        // Head detected by name == 6 (not BONE_HEAD).
        let bones_name6 = [
            bone(NO_PARENT, BONE_PLAIN, [0.0; 3], 0),
            bone(0, BONE_PLAIN, [0.0, 0.0, 10.0], 1),
            bone(1, BONE_PLAIN, [0.0, 0.0, 10.0], 6),
        ];
        let a_n6 = actor_bytes(&build_actor(&bones_name6, &[]));
        let j3 = [id_joint([0.0; 3]), id_joint([0.0, 0.0, 10.0]), id_joint([0.0, 0.0, 10.0])];
        let mut o3 = [Joint::default(); 3];
        assert!(core_gait_join(as_header(&a_n6), j3.as_ptr(), j3.as_ptr(), 0.25, o3.as_mut_ptr()));

        // No head: fallback scans named spine bones 1..3; nchain = 2 gives w = 0.5 and 1.0 in qslerp.
        let bones_nohead = [
            bone(NO_PARENT, BONE_PLAIN, [0.0; 3], 1), // chain[0] is root -> hip_bone == NO_PARENT -> chain[0]
            bone(0, BONE_PLAIN, [0.0, 0.0, 10.0], 2),
            bone(1, BONE_PLAIN, [0.0, 0.0, 10.0], 0),
        ];
        let a_nh = actor_bytes(&build_actor(&bones_nohead, &[]));
        let mut u3 = j3;
        // Exact opposite sum of norm ~0 at w = 0.5? qslerp flips sign when d < 0, so zero-length input hits qnorm fallback.
        u3[0].turn = [0.0; 4];
        assert!(core_gait_join(as_header(&a_nh), j3.as_ptr(), u3.as_ptr(), 0.4, o3.as_mut_ptr()));

        // Head exists, no spine bones named 1..3 -> nchain == 0 -> false.
        let bones_nospine = [
            bone(NO_PARENT, BONE_PLAIN, [0.0; 3], 0),
            bone(0, BONE_HEAD, [0.0, 0.0, 10.0], 6),
        ];
        let a_ns = actor_bytes(&build_actor(&bones_nospine, &[]));
        assert!(!core_gait_join(as_header(&a_ns), j3.as_ptr(), j3.as_ptr(), 0.0, o3.as_mut_ptr()));

        // Four spine bones on path to head -> clamps nchain to 3.
        let bones_4spine = [
            bone(NO_PARENT, BONE_PLAIN, [0.0; 3], 1),
            bone(0, BONE_PLAIN, [0.0, 0.0, 10.0], 2),
            bone(1, BONE_PLAIN, [0.0, 0.0, 10.0], 2),
            bone(2, BONE_PLAIN, [0.0, 0.0, 10.0], 3),
            bone(3, BONE_HEAD, [0.0, 0.0, 10.0], 6),
        ];
        let a_4 = actor_bytes(&build_actor(&bones_4spine, &[]));
        let j5 = [id_joint([0.0; 3]); 5];
        let mut o5 = [Joint::default(); 5];
        assert!(core_gait_join(as_header(&a_4), j5.as_ptr(), j5.as_ptr(), 0.2, o5.as_mut_ptr()));
    }
}

#[test]
fn gait_air_guards_fallbacks_and_code_roundtrip() {
    let bones_full = [
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 20.0], 0),  // 0 root
        bone(0, BONE_WEAPON, [0.0, 5.0, -30.0], 0),        // 1 skipped weapon
        bone(0, BONE_HEAD, [0.0, 5.0, -30.0], 6),          // 2 skipped head
        bone(0, BONE_NECK, [0.0, 5.0, -30.0], 0),          // 3 skipped neck
        bone(0, BONE_PLAIN, [0.0, 2.0, -20.0], 0),         // 4 left foot (y > 0.5)
        bone(0, BONE_PLAIN, [0.0, -2.0, -20.0], 0),        // 5 right foot (y < -0.5)
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 0.0], 0),   // 6 second root
    ];
    let nb = bones_full.len();
    let mut turns_run = id_turns(4, nb);
    // Flip quaternion sign on frame 1 bone 4 so between_raw takes dot < 0.
    turns_run[nb + 4] = [0, 0, 0, -32767];
    // Move left foot (bone 4) outward on frame 2, non-looping with movers.
    let moves_run = vec![[0, 0, 0], [0, 0, 0], [200, 0, 0], [0, 0, 0]];
    let a_loop = actor_bytes(&build_actor(
        &bones_full,
        &[AnimSpec { role: ANIM_RUN, poses: 4, loops: 1, rate: 4.0, unit: 0.1, turns: turns_run.clone(), movers: vec![4], moves: moves_run.clone() }],
    ));
    let a_once = actor_bytes(&build_actor(
        &bones_full,
        &[AnimSpec { role: ANIM_RUN, poses: 4, loops: 0, rate: 4.0, unit: 0.1, turns: turns_run, movers: vec![4], moves: moves_run }],
    ));
    let a_const = actor_bytes(&build_actor(
        &bones_full,
        &[
            AnimSpec { role: ANIM_IDLE, poses: 1, loops: 1, rate: 1.0, unit: 1.0, turns: id_turns(1, nb), movers: vec![], moves: vec![] },
            AnimSpec { role: ANIM_RUN, poses: 1, loops: 0, rate: 1.0, unit: 1.0, turns: id_turns(1, nb), movers: vec![], moves: vec![] },
        ],
    ));
    let a_norun = actor_bytes(&build_actor(
        &bones_full,
        &[AnimSpec { role: ANIM_IDLE, poses: 1, loops: 1, rate: 1.0, unit: 1.0, turns: id_turns(1, nb), movers: vec![], moves: vec![] }],
    ));
    let a_poses0 = actor_bytes(&build_actor(
        &bones_full,
        &[AnimSpec { role: ANIM_RUN, poses: 0, loops: 1, rate: 1.0, unit: 1.0, turns: vec![], movers: vec![], moves: vec![] }],
    ));
    let a_rate0 = actor_bytes(&build_actor(
        &bones_full,
        &[AnimSpec { role: ANIM_RUN, poses: 1, loops: 1, rate: 0.0, unit: 1.0, turns: id_turns(1, nb), movers: vec![], moves: vec![] }],
    ));
    let mut bad_raw = build_actor(&bones_full, &[]);
    bad_raw[32..36].copy_from_slice(&0u32.to_le_bytes());
    let a_bones0 = actor_bytes(&bad_raw);
    bad_raw[32..36].copy_from_slice(&(ACTOR_BONES + 1).to_le_bytes());
    let a_bones41 = actor_bytes(&bad_raw);

    // Centerline body without left/right sides (covers fallback L283-295).
    let bones_center = [
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 20.0], 0),
        bone(0, BONE_WEAPON, [0.0, 0.0, -50.0], 0), // skipped in fallback
        bone(0, BONE_PLAIN, [0.0, 0.0, -10.0], 0),  // first lowest
        bone(0, BONE_PLAIN, [0.0, 0.0, -20.0], 0),  // becomes first, old becomes second
        bone(0, BONE_PLAIN, [0.0, 0.0, -15.0], 0),  // hits else if (z < sz)
    ];
    let a_center = actor_bytes(&build_actor(
        &bones_center,
        &[AnimSpec { role: ANIM_RUN, poses: 1, loops: 1, rate: 1.0, unit: 1.0, turns: id_turns(1, bones_center.len()), movers: vec![], moves: vec![] }],
    ));
    // Left exists, right missing -> still enters fallback, and only 1 plain bone -> second == NO_BONE -> AIR_NONE.
    let bones_one = [
        bone(NO_PARENT, BONE_PLAIN, [0.0, 0.0, 20.0], 0),
        bone(0, BONE_PLAIN, [0.0, 2.0, -10.0], 0),
    ];
    let a_one = actor_bytes(&build_actor(
        &bones_one,
        &[AnimSpec { role: ANIM_RUN, poses: 1, loops: 1, rate: 1.0, unit: 1.0, turns: id_turns(1, bones_one.len()), movers: vec![], moves: vec![] }],
    ));

    unsafe {
        // Guards for gait_air_code and gait_air_decode (one condition at a time).
        assert_eq!(core_gait_air_code(ptr::null()), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_bones0)), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_bones41)), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_norun)), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_poses0)), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_rate0)), AIR_NONE);

        assert_eq!(core_gait_air_decode(ptr::null(), 0), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_loop), AIR_NONE), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_bones0), 0), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_bones41), 0), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_norun), 0), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_poses0), 0), -1.0);
        assert_eq!(core_gait_air_decode(as_header(&a_rate0), 0), -1.0);

        // Looping vs non-looping refined moment.
        let mut s = -1.0f32;
        assert!(core_gait_air_moment(as_header(&a_loop), &mut s));
        let c_loop = core_gait_air_code(as_header(&a_loop));
        assert_ne!(c_loop, AIR_NONE);
        assert_eq!(core_gait_air_decode(as_header(&a_loop), c_loop).to_bits(), s.to_bits());

        assert!(core_gait_air_moment(as_header(&a_once), &mut s));
        let c_once = core_gait_air_code(as_header(&a_once));
        assert_ne!(c_once, AIR_NONE);
        assert_eq!(core_gait_air_decode(as_header(&a_once), c_once).to_bits(), s.to_bits());

        // Peak at 1/3 period (not a multiple of 1/64) triggers refinement (fine != 31) for both loops and non-loops.
        // Keep y = 20 (2.0) and z = -200 (-20.0) so bone 4 remains selected as the left foot.
        // loops=1 uses period=poses/rate (3/3=1.0), loops=0 uses (poses-1)/rate (4-1=3/3=1.0).
        let moves_3 = vec![[0, 20, -200], [200, 20, -200], [0, 20, -200]];
        let moves_4 = vec![[0, 20, -200], [200, 20, -200], [0, 20, -200], [0, 20, -200]];
        let a_ref_loop = actor_bytes(&build_actor(
            &bones_full,
            &[AnimSpec { role: ANIM_RUN, poses: 3, loops: 1, rate: 3.0, unit: 0.1, turns: id_turns(3, nb), movers: vec![4], moves: moves_3 }],
        ));
        let a_ref_once = actor_bytes(&build_actor(
            &bones_full,
            &[AnimSpec { role: ANIM_RUN, poses: 4, loops: 0, rate: 3.0, unit: 0.1, turns: id_turns(4, nb), movers: vec![4], moves: moves_4 }],
        ));
        let c_rl = core_gait_air_code(as_header(&a_ref_loop));
        let c_ro = core_gait_air_code(as_header(&a_ref_once));
        assert_ne!(c_rl & 31, 31);
        assert_ne!(c_ro & 31, 31);
        assert!(core_gait_air_decode(as_header(&a_ref_loop), c_rl) >= 0.0);
        assert!(core_gait_air_decode(as_header(&a_ref_once), c_ro) >= 0.0);

        // Constant pose: refinement finds no improvement (fine == 31).
        let c_const = core_gait_air_code(as_header(&a_const));
        assert_eq!(c_const & 31, 31);
        assert!(core_gait_air_decode(as_header(&a_const), c_const) >= 0.0);

        // Centerline fallback succeeds; single non-root bone returns AIR_NONE.
        assert_ne!(core_gait_air_code(as_header(&a_center)), AIR_NONE);
        assert_eq!(core_gait_air_code(as_header(&a_one)), AIR_NONE);
        let mut unchanged = 123.0f32;
        assert!(!core_gait_air_moment(as_header(&a_one), &mut unchanged));
        assert_eq!(unchanged, 123.0);
    }
}
