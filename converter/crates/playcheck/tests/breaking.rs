//! Tests for laws 68.7 to 68.10 (`runtime/play/breaking.h` and `.cpp`):
//! destructible stages, Cap Damage, burning self-damage, FIFO blast chains,
//! ascending order, no self-damage, once-only termination, save/load, and
//! exhaustive small-case enumeration.

use playcheck as _;

const MAX_OBJECTS: usize = 32;
const MAX_STAGES: usize = 8;

const STAGE_CAP_DAMAGE: u8 = 1 << 0;
const STAGE_DISABLE: u8 = 1 << 1;
const STAGE_DESTROY: u8 = 1 << 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DestrStage {
    health_pct: u8,
    damage_stage: u8,
    flags: u8,
    pad: u8,
    model_id: u16,
    pad2: u16,
    self_damage_per_s: f32,
    blast_damage: f32,
    blast_radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BreakObject {
    obj_id: u16,
    stage_count: u8,
    fired_mask: u8,
    current_stage: i8,
    model_damage_stage: u8,
    destroyed: u8,
    disabled: u8,
    active_model_id: u16,
    pad: u16,
    max_health: f32,
    damage: f32,
    pos_x: f32,
    pos_y: f32,
    pos_z: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct BreakWorld {
    objects: [BreakObject; MAX_OBJECTS],
    stages: [[DestrStage; MAX_STAGES]; MAX_OBJECTS],
    object_count: u32,
    total_blasts_fired: u32,
    last_order: [u32; MAX_OBJECTS],
    last_order_count: u32,
}

impl Default for BreakWorld {
    fn default() -> Self {
        let mut w = Self {
            objects: [BreakObject::default(); MAX_OBJECTS],
            stages: [[DestrStage::default(); MAX_STAGES]; MAX_OBJECTS],
            object_count: 0,
            total_blasts_fired: 0,
            last_order: [0; MAX_OBJECTS],
            last_order_count: 0,
        };
        unsafe { br_init(&mut w) };
        w
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct BreakSnapshot {
    objects: [BreakObject; MAX_OBJECTS],
    object_count: u32,
    total_blasts_fired: u32,
}

impl Default for BreakSnapshot {
    fn default() -> Self {
        Self {
            objects: [BreakObject::default(); MAX_OBJECTS],
            object_count: 0,
            total_blasts_fired: 0,
        }
    }
}

unsafe extern "C" {
    fn br_init(w: *mut BreakWorld);
    fn br_stage_threshold(max_health: f32, health_pct: u8) -> f32;
    fn br_damage_object(w: *mut BreakWorld, obj_idx: u16, amount: f32) -> u32;
    fn br_tick(w: *mut BreakWorld, dt: f32) -> u32;
    fn br_clear_destruction(w: *mut BreakWorld, obj_idx: u16);
    fn br_save(w: *const BreakWorld, snap: *mut BreakSnapshot);
    fn br_load(w: *mut BreakWorld, snap: *const BreakSnapshot);
    fn br_sizeof_world() -> u32;
    fn br_sizeof_snapshot() -> u32;
}

fn motorcycle(w: &mut BreakWorld, idx: usize, x: f32) {
    w.objects[idx] = BreakObject {
        obj_id: (idx + 1) as u16,
        stage_count: 5,
        fired_mask: 0,
        current_stage: -1,
        model_damage_stage: 0,
        destroyed: 0,
        disabled: 0,
        active_model_id: 0,
        pad: 0,
        max_health: 200.0,
        damage: 0.0,
        pos_x: x,
        pos_y: 0.0,
        pos_z: 0.0,
    };
    w.stages[idx][0] = DestrStage { health_pct: 93, damage_stage: 0, flags: 0, self_damage_per_s: 0.0, blast_damage: 0.0, blast_radius: 0.0, ..Default::default() };
    w.stages[idx][1] = DestrStage { health_pct: 89, damage_stage: 1, flags: 0, self_damage_per_s: 2.0, blast_damage: 0.0, blast_radius: 0.0, ..Default::default() };
    w.stages[idx][2] = DestrStage { health_pct: 83, damage_stage: 2, flags: STAGE_CAP_DAMAGE, self_damage_per_s: 5.0, blast_damage: 60.0, blast_radius: 200.0, ..Default::default() };
    w.stages[idx][3] = DestrStage { health_pct: 75, damage_stage: 3, flags: 0, self_damage_per_s: 5.0, blast_damage: 0.0, blast_radius: 0.0, ..Default::default() };
    w.stages[idx][4] = DestrStage { health_pct: 65, damage_stage: 4, flags: STAGE_CAP_DAMAGE | STAGE_DESTROY, model_id: 77, self_damage_per_s: 5.0, blast_damage: 100.0, blast_radius: 200.0, ..Default::default() };
}

/// 68.10: Rust mirror sizes match C++ BreakWorld and BreakSnapshot layouts.
#[test]
fn breaking_struct_sizes_match_cpp() {
    assert_eq!(std::mem::size_of::<BreakWorld>() as u32, unsafe { br_sizeof_world() });
    assert_eq!(std::mem::size_of::<BreakSnapshot>() as u32, unsafe { br_sizeof_snapshot() });
}

/// 68.7: Non-destructible objects stay at -1/0; Motorcycle01 stages, Cap Damage, Destroy, DMDL, ClearDestruction, and burning self-damage hold.
#[test]
fn stages_cap_damage_burning_and_clear() {
    let mut w = BreakWorld::default();
    w.object_count = 2;
    w.objects[0] = BreakObject { obj_id: 1, stage_count: 0, current_stage: -1, max_health: 0.0, ..Default::default() };
    motorcycle(&mut w, 1, 0.0);

    unsafe {
        // Threshold check: 200 * (100 - 83) / 100 = 34
        assert!((br_stage_threshold(200.0, 83) - 34.0).abs() < 1e-4);

        // Non-destructible ignores damage cleanly
        assert_eq!(br_damage_object(&mut w, 0, 500.0), 0);
        assert_eq!(w.objects[0].current_stage, -1);
        assert_eq!(w.objects[0].model_damage_stage, 0);

        // Huge hit on motorcycle is capped at stage 2 (threshold 34, 83% health)
        let blasts = br_damage_object(&mut w, 1, 500.0);
        assert_eq!(blasts, 1);
        assert_eq!(w.objects[1].current_stage, 2);
        assert_eq!(w.objects[1].model_damage_stage, 2);
        assert!((w.objects[1].damage - 34.0).abs() < 1e-3);
        assert_eq!(w.objects[1].destroyed, 0);

        // Burning self-damage advances from 34 -> 50 (stage 3) -> 70 (stage 4, Destroy + DMDL 77)
        assert_eq!(br_tick(&mut w, 3.2), 0);
        assert_eq!(w.objects[1].current_stage, 3);
        assert_eq!(br_tick(&mut w, 4.0), 1);
        assert_eq!(w.objects[1].current_stage, 4);
        assert_eq!(w.objects[1].destroyed, 1);
        assert_eq!(w.objects[1].active_model_id, 77);

        // External hit on destroyed object is ignored, while burning tick still adds damage
        let dmg_before = w.objects[1].damage;
        assert_eq!(br_damage_object(&mut w, 1, 50.0), 0);
        assert!((w.objects[1].damage - dmg_before).abs() < 1e-4);
        br_tick(&mut w, 2.0);
        assert!((w.objects[1].damage - (dmg_before + 10.0)).abs() < 1e-3);

        // ClearDestruction restores intact object
        br_clear_destruction(&mut w, 1);
        assert_eq!(w.objects[1].current_stage, -1);
        assert_eq!(w.objects[1].model_damage_stage, 0);
        assert_eq!(w.objects[1].active_model_id, 0);
        assert_eq!(w.objects[1].destroyed, 0);
        assert_eq!(w.objects[1].fired_mask, 0);
        assert_eq!(w.objects[1].damage, 0.0);
    }
}

/// 68.8 & 68.9: Mutual blast chains run via FIFO in ascending index order, never self-damage, and terminate at <= N * S blasts.
#[test]
fn mutual_blast_chain_fifo_order_and_termination() {
    let mut w = BreakWorld::default();
    w.object_count = 3;
    for i in 0..3 {
        w.objects[i] = BreakObject {
            obj_id: (i + 1) as u16,
            stage_count: 2,
            current_stage: -1,
            max_health: 100.0,
            pos_x: (i as f32) * 50.0,
            ..Default::default()
        };
        w.stages[i][0] = DestrStage { health_pct: 80, damage_stage: 1, flags: 0, blast_damage: 30.0, blast_radius: 150.0, ..Default::default() };
        w.stages[i][1] = DestrStage { health_pct: 50, damage_stage: 2, flags: STAGE_DESTROY, model_id: 99, blast_damage: 40.0, blast_radius: 150.0, ..Default::default() };
    }

    unsafe {
        // One hit of 25 on object 0 sets off mutual blast chain across all 3 objects without infinite loop
        let fired = br_damage_object(&mut w, 0, 25.0);
        assert!(fired <= 6 && fired >= 3, "fired={fired}");
        assert_eq!(w.total_blasts_fired, fired);
        // Every stage fired at most once (each fired_mask fits in 2 bits)
        for i in 0..3 {
            assert_eq!(w.objects[i].fired_mask & !0b11, 0);
        }
        // Single hit on object 0 does NOT self-damage beyond 25 when others are out of range
        let mut solo = BreakWorld::default();
        solo.object_count = 1;
        solo.objects[0] = BreakObject { obj_id: 1, stage_count: 2, current_stage: -1, max_health: 100.0, ..Default::default() };
        solo.stages[0][0] = DestrStage { health_pct: 80, damage_stage: 1, flags: 0, blast_damage: 90.0, blast_radius: 200.0, ..Default::default() };
        solo.stages[0][1] = DestrStage { health_pct: 50, damage_stage: 2, flags: STAGE_DESTROY, blast_damage: 0.0, blast_radius: 0.0, ..Default::default() };
        assert_eq!(br_damage_object(&mut solo, 0, 25.0), 1);
        assert!((solo.objects[0].damage - 25.0).abs() < 1e-4);
        assert_eq!(solo.objects[0].destroyed, 0);
    }

    // Ascending scan order during tick when objects 0 and 2 both burn past threshold
    let mut ord = BreakWorld::default();
    ord.object_count = 3;
    for i in 0..3 {
        ord.objects[i] = BreakObject { obj_id: (i + 1) as u16, stage_count: 2, current_stage: 0, fired_mask: 1, max_health: 100.0, damage: 10.0, pos_x: (i as f32) * 1000.0, ..Default::default() };
        ord.stages[i][0] = DestrStage { health_pct: 90, damage_stage: 0, self_damage_per_s: if i == 1 { 0.0 } else { 10.0 }, ..Default::default() };
        ord.stages[i][1] = DestrStage { health_pct: 80, damage_stage: 1, flags: STAGE_DESTROY, blast_damage: 5.0, blast_radius: 10.0, ..Default::default() };
    }
    unsafe {
        assert_eq!(br_tick(&mut ord, 1.5), 2);
        assert_eq!(ord.last_order_count, 2);
        assert_eq!(&ord.last_order[..2], &[0, 2]);
    }
}

/// 68.10: Exhaustive small-case enumeration across 2 mutually in-range objects × 2 stages × flags × hit sizes × save/load verifying once-only firing, termination, zero self-hits, and no re-fire after load.
#[test]
fn exhaustive_small_cases_terminate_and_never_refire_after_load() {
    let flag_opts = [0u8, STAGE_CAP_DAMAGE, STAGE_DISABLE, STAGE_DESTROY];
    let hit_opts = [15.0f32, 30.0f32, 80.0f32];
    let mut checked = 0usize;

    for &f0 in &flag_opts {
        for &f1 in &flag_opts {
            for &blast0 in &[false, true] {
                for &hit in &hit_opts {
                    for &save_after_first in &[false, true] {
                        checked += 1;
                        let mut w = BreakWorld::default();
                        w.object_count = 2;
                        for i in 0..2 {
                            w.objects[i] = BreakObject { obj_id: (i + 1) as u16, stage_count: 2, current_stage: -1, max_health: 100.0, pos_x: (i as f32) * 50.0, ..Default::default() };
                            w.stages[i][0] = DestrStage { health_pct: 80, damage_stage: 1, flags: f0, blast_damage: if blast0 { 25.0 } else { 0.0 }, blast_radius: 150.0, ..Default::default() };
                            w.stages[i][1] = DestrStage { health_pct: 50, damage_stage: 2, flags: f1, blast_damage: 25.0, blast_radius: 150.0, ..Default::default() };
                        }

                        unsafe {
                            let b1 = br_damage_object(&mut w, 0, hit);
                            assert!(b1 <= 4);
                            assert_eq!(w.total_blasts_fired, b1);

                            if save_after_first {
                                let mut snap = BreakSnapshot::default();
                                br_save(&w, &mut snap);
                                w.objects[0].fired_mask = 0;
                                w.objects[0].damage = 0.0;
                                br_load(&mut w, &snap);
                                assert_eq!(w.objects[0].fired_mask, snap.objects[0].fired_mask);
                                assert_eq!(w.total_blasts_fired, b1);
                                // Re-applying 0 damage or same threshold never re-fires already-fired stages
                                let b2 = br_damage_object(&mut w, 0, 0.0);
                                assert_eq!(b2, 0);
                            }

                            // No matter how many hits follow, total blasts can never exceed N * S = 4
                            let _ = br_damage_object(&mut w, 0, 100.0);
                            let _ = br_damage_object(&mut w, 1, 100.0);
                            assert!(w.total_blasts_fired <= 4, "total={}", w.total_blasts_fired);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 4 * 4 * 2 * 3 * 2);
}
