//! Rust wrappers for `runtime/play/sever.*`, `actor_check` batch flags, and `chain.cpp` sever DMA path (laws 21.30–21.37).

use crate::playing::Playing;
use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr};

pub const SEVER_TORSO: u8 = 0;
pub const SEVER_HEAD: u8 = 1;
pub const SEVER_L_ARM: u8 = 2;
pub const SEVER_R_ARM: u8 = 3;
pub const SEVER_L_LEG: u8 = 4;
pub const SEVER_R_LEG: u8 = 5;

pub const SEVER_CUT: u8 = 0;
pub const SEVER_BURST: u8 = 1;

pub const ON_HIT_NORMAL: u8 = 0;
pub const ON_HIT_DISMEMBER: u8 = 1;
pub const ON_HIT_EXPLODE: u8 = 2;
pub const ON_HIT_NEITHER: u8 = 3;

pub const SEVER_BLOW_CORPSE: u8 = 1 << 0;
pub const SEVER_BLOW_CRIPPLED: u8 = 1 << 1;
pub const SEVER_BLOW_BLOODY_MESS: u8 = 1 << 2;
pub const SEVER_BLOW_SOLE_PART: u8 = 1 << 3;

pub const SEVER_PART_SEVERABLE: u8 = 1 << 0;
pub const SEVER_PART_EXPLODABLE: u8 = 1 << 1;
pub const SEVER_PART_ABSOLUTE: u8 = 1 << 2;

pub const ACTOR_BATCH_TORSO_CAP: u32 = 0x08;
pub const ACTOR_BATCH_PIECE_CAP: u32 = 0x10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeverOutcome {
    None,
    Cut,
    Burst,
}

extern "C" {
    fn sever_ffi_chances(part: u8, on_hit: u8, flags: u8, part_flags: u8, explode_pct: u8, out_explode: *mut f32, out_sever: *mut f32);
    fn sever_ffi_decide(part: u8, on_hit: u8, flags: u8, part_flags: u8, explode_pct: u8, roll: f32) -> c_int;
    fn sever_ffi_part_location(part: u8) -> c_int;
    fn sever_ffi_location_to_part(loc: c_int) -> c_int;
    fn sever_ffi_first_npc(p: *mut c_void) -> u16;
    fn sever_ffi_hit(p: *mut c_void, who: u16, part: u8, way: u8, dir: *const f32, transferred: c_int) -> c_int;
    fn sever_ffi_record_killing_limb(p: *mut c_void, who: u16, loc: c_int);
    fn sever_ffi_mask(p: *mut c_void, who: u16) -> u8;
    fn sever_ffi_gone(p: *mut c_void, who: u16, loc: c_int) -> c_int;
    fn sever_ffi_get_zero(p: *mut c_void, who: u16, out: *mut u8);
    fn sever_ffi_set_zero(p: *mut c_void, who: u16, z0: u8, z1: u8);
    fn sever_ffi_get_drop_counts(p: *mut c_void, out: *mut u8);
    fn sever_ffi_set_off(p: *mut c_void, off: c_int);
    fn sever_ffi_kill_actor(p: *mut c_void, who: u16);
    fn sever_ffi_script_is_limb_gone(p: *mut c_void, who: u16, first: c_int, has_last: c_int, last: c_int) -> f32;
    fn sever_ffi_script_killing_limb(p: *mut c_void, who: u16) -> f32;
    fn sever_ffi_script_resurrect(p: *mut c_void, who: u16);
    fn sever_ffi_test_before_death_order(p: *mut c_void, who: u16, part: u8, way: u8, out: *mut c_int);
    fn sever_ffi_give_worn(p: *mut c_void, who: u16, want_weapon: c_int, slots_mask: u32, worn: c_int) -> u16;
    fn sever_ffi_give_form(p: *mut c_void, who: u16, form: u16, worn: c_int) -> u16;
    fn sever_ffi_item_state(p: *mut c_void, who: u16, item: u16, out_worn: *mut c_int) -> c_int;
    fn sever_ffi_setup_aim_enemy(p: *mut c_void, who: u16, skin_mask: u8, limbs: *const u8);
    fn sever_ffi_read_aim_enemy(p: *mut c_void, out_skin: *mut u8, out_is: *mut u8, out_chance: *mut f32);
    fn sever_ffi_step(p: *mut c_void, dt: f32);
    fn sever_ffi_piece_info(p: *mut c_void, out_flags: *mut c_int, out_pos: *mut f32, out_q: *mut f32);
    fn sever_ffi_show_check(p: *mut c_void, out_flags: *mut c_int, out_piece_pos: *mut f32, out_bone_world: *mut f32, out_stand_dist: *mut f32);
    fn sever_ffi_find_unowned_npc(p: *mut c_void, out_counts: *mut c_int) -> u16;
    fn sever_ffi_has_own(p: *mut c_void, who: u16) -> c_int;
    fn sever_ffi_worn_count(p: *mut c_void, who: u16, want_weapon: c_int) -> c_int;
    fn sever_ffi_set_down(p: *mut c_void, who: u16, down: f32);
    fn sever_ffi_watch_death(p: *mut c_void, on: c_int);
    fn sever_ffi_read_death_watch(p: *mut c_void, out: *mut c_int);
    fn sever_ffi_save_roundtrip(p: *mut c_void, who: u16, out_zero: *mut u8, out_version: *mut u32) -> c_int;
    fn sever_ffi_actor_check(data: *const c_void, size: u32) -> *const c_char;
    fn sever_ffi_show_light(p: *mut c_void, out_piece: *mut f32, out_owner: *mut f32) -> c_int;
    fn sever_ffi_chain_test(
        batch_zeros: *const u32,
        batch_tris: *const u32,
        batch_count: c_int,
        gone_mask: u8,
        has_sever: c_int,
        sever_part: u8,
        out_ref_count: *mut c_int,
        out_batches_stat: *mut c_int,
        out_triangles_stat: *mut c_int,
        out_ref_order: *mut u32,
        order_cap: c_int,
    ) -> c_int;
}

#[must_use]
pub fn chances(part: u8, on_hit: u8, flags: u8, part_flags: u8, explode_pct: u8) -> (f32, f32) {
    let (mut e, mut s) = (0.0f32, 0.0f32);
    // SAFETY: valid out pointers.
    unsafe { sever_ffi_chances(part, on_hit, flags, part_flags, explode_pct, &mut e, &mut s) };
    (e, s)
}

#[must_use]
pub fn decide(part: u8, on_hit: u8, flags: u8, part_flags: u8, explode_pct: u8, roll: f32) -> SeverOutcome {
    // SAFETY: pure value call.
    match unsafe { sever_ffi_decide(part, on_hit, flags, part_flags, explode_pct, roll) } {
        1 => SeverOutcome::Cut,
        2 => SeverOutcome::Burst,
        _ => SeverOutcome::None,
    }
}

#[must_use]
pub fn part_location(part: u8) -> i32 {
    // SAFETY: pure value call.
    unsafe { sever_ffi_part_location(part) }
}

#[must_use]
pub fn location_to_part(loc: i32) -> Option<u8> {
    // SAFETY: pure value call.
    let v = unsafe { sever_ffi_location_to_part(loc) };
    u8::try_from(v).ok()
}

pub fn first_npc(p: &mut Playing) -> u16 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_first_npc(p.raw.cast()) }
}

pub fn hit(p: &mut Playing, who: u16, part: u8, way: u8, dir: [f32; 3], transferred: bool) -> bool {
    // SAFETY: valid Playing handle and 3-float slice.
    unsafe { sever_ffi_hit(p.raw.cast(), who, part, way, dir.as_ptr(), c_int::from(transferred)) != 0 }
}

pub fn record_killing_limb(p: &mut Playing, who: u16, loc: i32) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_record_killing_limb(p.raw.cast(), who, loc) };
}

pub fn mask(p: &mut Playing, who: u16) -> u8 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_mask(p.raw.cast(), who) }
}

pub fn gone(p: &mut Playing, who: u16, loc: i32) -> bool {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_gone(p.raw.cast(), who, loc) != 0 }
}

pub fn get_zero(p: &mut Playing, who: u16) -> [u8; 2] {
    let mut out = [0u8; 2];
    // SAFETY: valid Playing handle and 2-byte buffer.
    unsafe { sever_ffi_get_zero(p.raw.cast(), who, out.as_mut_ptr()) };
    out
}

pub fn set_zero(p: &mut Playing, who: u16, z0: u8, z1: u8) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_set_zero(p.raw.cast(), who, z0, z1) };
}

pub fn drop_counts(p: &mut Playing) -> [u8; 3] {
    let mut out = [0u8; 3];
    // SAFETY: valid Playing handle and 3-byte buffer.
    unsafe { sever_ffi_get_drop_counts(p.raw.cast(), out.as_mut_ptr()) };
    out
}

pub fn set_off(p: &mut Playing, off: bool) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_set_off(p.raw.cast(), c_int::from(off)) };
}

pub fn kill_actor(p: &mut Playing, who: u16) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_kill_actor(p.raw.cast(), who) };
}

pub fn script_is_limb_gone(p: &mut Playing, who: u16, first: i32, last: Option<i32>) -> f32 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_script_is_limb_gone(p.raw.cast(), who, first, c_int::from(last.is_some()), last.unwrap_or(0)) }
}

pub fn script_killing_limb(p: &mut Playing, who: u16) -> f32 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_script_killing_limb(p.raw.cast(), who) }
}

pub fn script_resurrect(p: &mut Playing, who: u16) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_script_resurrect(p.raw.cast(), who) };
}

pub fn test_before_death_order(p: &mut Playing, who: u16, part: u8, way: u8) -> [i32; 4] {
    let mut out = [0i32; 4];
    // SAFETY: valid Playing handle and 4-int buffer.
    unsafe { sever_ffi_test_before_death_order(p.raw.cast(), who, part, way, out.as_mut_ptr()) };
    out
}

pub fn give_worn(p: &mut Playing, who: u16, want_weapon: bool, slots_mask: u32, worn: bool) -> u16 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_give_worn(p.raw.cast(), who, c_int::from(want_weapon), slots_mask, c_int::from(worn)) }
}

/// The thing `form` is given to `who`, worn or not, whose list of what it wears is its own from then on, as `give_worn` does. 0: there is no
/// such thing, or no room for it.
pub fn give_form(p: &mut Playing, who: u16, form: u16, worn: bool) -> u16 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_give_form(p.raw.cast(), who, form, c_int::from(worn)) }
}

pub fn item_state(p: &mut Playing, who: u16, item: u16) -> (i32, bool) {
    let mut worn = 0;
    // SAFETY: valid Playing handle and out pointer.
    let count = unsafe { sever_ffi_item_state(p.raw.cast(), who, item, &mut worn) };
    (count, worn != 0)
}

pub fn setup_aim_enemy(p: &mut Playing, who: u16, skin_mask: u8, limbs: [u8; 6]) {
    // SAFETY: valid Playing handle and 6-byte array.
    unsafe { sever_ffi_setup_aim_enemy(p.raw.cast(), who, skin_mask, limbs.as_ptr()) };
}

pub fn read_aim_enemy(p: &mut Playing) -> (u8, u8, [f32; 6]) {
    let (mut skin, mut is, mut ch) = (0u8, 0u8, [0.0f32; 6]);
    // SAFETY: valid Playing handle and out buffers.
    unsafe { sever_ffi_read_aim_enemy(p.raw.cast(), &mut skin, &mut is, ch.as_mut_ptr()) };
    (skin, is, ch)
}

pub fn step(p: &mut Playing, dt: f32) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_step(p.raw.cast(), dt) };
}

pub fn piece_info(p: &mut Playing) -> ([i32; 4], [f32; 3], [f32; 4]) {
    let (mut flags, mut pos, mut q) = ([0i32; 4], [0.0f32; 3], [0.0f32; 4]);
    // SAFETY: valid Playing handle and output arrays.
    unsafe { sever_ffi_piece_info(p.raw.cast(), flags.as_mut_ptr(), pos.as_mut_ptr(), q.as_mut_ptr()) };
    (flags, pos, q)
}

pub fn show_check(p: &mut Playing) -> ([i32; 3], [f32; 3], [f32; 3], f32) {
    let (mut flags, mut ppos, mut bpos, mut sdist) = ([0i32; 3], [0.0f32; 3], [0.0f32; 3], 0.0f32);
    // SAFETY: valid Playing handle and output arrays.
    unsafe { sever_ffi_show_check(p.raw.cast(), flags.as_mut_ptr(), ppos.as_mut_ptr(), bpos.as_mut_ptr(), &mut sdist) };
    (flags, ppos, bpos, sdist)
}

pub fn find_unowned_npc(p: &mut Playing) -> (u16, [i32; 2]) {
    let mut counts = [0i32; 2];
    // SAFETY: valid Playing handle and output array.
    let who = unsafe { sever_ffi_find_unowned_npc(p.raw.cast(), counts.as_mut_ptr()) };
    (who, counts)
}

pub fn has_own(p: &mut Playing, who: u16) -> bool {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_has_own(p.raw.cast(), who) != 0 }
}

pub fn worn_count(p: &mut Playing, who: u16, want_weapon: bool) -> i32 {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_worn_count(p.raw.cast(), who, c_int::from(want_weapon)) }
}

pub fn set_down(p: &mut Playing, who: u16, down: f32) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_set_down(p.raw.cast(), who, down) };
}

pub fn watch_death(p: &mut Playing, on: bool) {
    // SAFETY: valid Playing handle.
    unsafe { sever_ffi_watch_death(p.raw.cast(), c_int::from(on)) };
}

pub fn read_death_watch(p: &mut Playing) -> [i32; 4] {
    let mut out = [0i32; 4];
    // SAFETY: valid Playing handle and 4-int buffer.
    unsafe { sever_ffi_read_death_watch(p.raw.cast(), out.as_mut_ptr()) };
    out
}

pub fn save_roundtrip(p: &mut Playing, who: u16) -> (bool, [u8; 2], u32) {
    let (mut z, mut ver) = ([0u8; 2], 0u32);
    // SAFETY: valid Playing handle and output buffers.
    let ok = unsafe { sever_ffi_save_roundtrip(p.raw.cast(), who, z.as_mut_ptr(), &mut ver) != 0 };
    (ok, z, ver)
}

pub fn actor_check(file: &Aligned) -> Result<(), String> {
    // SAFETY: aligned buffer with true byte length.
    let msg = unsafe { sever_ffi_actor_check(file.at(), file.size as u32) };
    if msg.is_null() {
        return Ok(());
    }
    // SAFETY: static C string returned by actor_check.
    Err(unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned())
}

/// The light on the piece that flies and on the one it came from, when both are in the picture: tint, flat, towards.
#[must_use]
pub fn show_light(p: &mut Playing) -> Option<([f32; 7], [f32; 7])> {
    let (mut piece, mut owner) = ([0.0; 7], [0.0; 7]);
    // SAFETY: valid Playing handle and output buffers.
    let seen = unsafe { sever_ffi_show_light(p.raw.cast(), piece.as_mut_ptr(), owner.as_mut_ptr()) != 0 };
    seen.then_some((piece, owner))
}

pub struct ChainTestOut {
    pub ref_count: i32,
    pub batches_stat: i32,
    pub triangles_stat: i32,
    pub batch_order: Vec<u32>,
}

pub fn chain_test(batch_zeros: &[u32], batch_tris: &[u32], gone_mask: u8, sever_part: Option<u8>) -> ChainTestOut {
    assert_eq!(batch_zeros.len(), batch_tris.len());
    let (mut refs, mut bstat, mut tstat) = (0, 0, 0);
    let mut order = [0u32; 16];
    // SAFETY: valid input and output slices.
    let n = unsafe {
        sever_ffi_chain_test(
            batch_zeros.as_ptr(),
            batch_tris.as_ptr(),
            batch_zeros.len() as c_int,
            gone_mask,
            c_int::from(sever_part.is_some()),
            sever_part.unwrap_or(0),
            &mut refs,
            &mut bstat,
            &mut tstat,
            order.as_mut_ptr(),
            order.len() as c_int,
        )
    };
    assert!(n >= 0, "chain_test setup failed: {n}");
    ChainTestOut {
        ref_count: refs,
        batches_stat: bstat,
        triangles_stat: tstat,
        batch_order: order[..n as usize].to_vec(),
    }
}
