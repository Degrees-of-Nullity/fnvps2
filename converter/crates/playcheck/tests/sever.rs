//! RED-first tests for severed and exploded body parts (laws 21.30–21.37).

use kilnlight::tale;
use playcheck::playing::{Files, Playing};
use playcheck::sever::{
    self, ACTOR_BATCH_PIECE_CAP, ACTOR_BATCH_TORSO_CAP, ON_HIT_DISMEMBER, ON_HIT_EXPLODE, ON_HIT_NEITHER, ON_HIT_NORMAL,
    SEVER_BLOW_BLOODY_MESS, SEVER_BLOW_CORPSE, SEVER_BLOW_CRIPPLED, SEVER_BLOW_SOLE_PART, SEVER_BURST, SEVER_CUT,
    SEVER_HEAD, SEVER_L_ARM, SEVER_L_LEG, SEVER_PART_ABSOLUTE, SEVER_PART_EXPLODABLE, SEVER_PART_SEVERABLE, SEVER_R_ARM,
    SEVER_R_LEG, SEVER_TORSO,
};
use playcheck::Aligned;
use room::Room;

fn with_game<R>(f: impl FnOnce(&mut Playing<'_>) -> R) -> R {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..5 {
        p.step(None, 1.0 / 30.0).unwrap();
    }
    f(&mut p)
}

#[test]
fn alive_actor_never_loses_part_and_corpse_never_rerolls_gone_part() {
    with_game(|p| {
        let who = sever::first_npc(p);
        assert_ne!(who, 0);
        // Living actor: refused (law 21.30).
        assert!(!sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], false));
        assert_eq!(sever::mask(p, who), 0);
        assert_eq!(sever::get_zero(p, who), [0, 0]);

        // Off switch disables sever_hit (law 21.37).
        sever::set_off(p, true);
        assert!(!sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], false));
        sever::set_off(p, false);

        // Kill, then sever head -> succeeds once, stump hit refused.
        sever::kill_actor(p, who);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], false));
        assert_eq!(sever::mask(p, who) & (1 << SEVER_HEAD), 1 << SEVER_HEAD);
        assert!(!sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], false));
        assert!(!sever::hit(p, who, SEVER_HEAD, SEVER_BURST, [1.0, 0.0, 0.0], false));
    });
}

#[test]
fn torso_explosion_marks_exact_six_locations_and_leaves_others_zero() {
    with_game(|p| {
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        assert!(sever::hit(p, who, SEVER_TORSO, SEVER_BURST, [0.0, 1.0, 0.0], false));

        // Law 21.32: {0, 1, 3, 5, 7, 10} gone; {2, 4, 6, 8, 9, 11..=14} MUST return 0.
        for loc in [0, 1, 3, 5, 7, 10] {
            assert!(sever::gone(p, who, loc), "loc {loc} must be gone");
            assert_eq!(sever::script_is_limb_gone(p, who, loc, None), 1.0, "IsLimbGone {loc}");
        }
        for loc in [2, 4, 6, 8, 9, 11, 12, 13, 14] {
            assert!(!sever::gone(p, who, loc), "loc {loc} must be 0");
            assert_eq!(sever::script_is_limb_gone(p, who, loc, None), 0.0, "IsLimbGone {loc}");
        }
        assert_eq!(sever::get_zero(p, who)[0] & 0x7f, 0x3f | 0x40);
        // Range and reversed range (w6d6_41, law 21.35).
        assert_eq!(sever::script_is_limb_gone(p, who, 1, Some(5)), 1.0);
        assert_eq!(sever::script_is_limb_gone(p, who, 5, Some(1)), 0.0);
        assert_eq!(sever::script_is_limb_gone(p, who, 11, Some(14)), 0.0);
    });
}

#[test]
fn killing_blow_limb_and_old_save_zero_decode_cleanly() {
    with_game(|p| {
        let who = sever::first_npc(p);
        // Old save / alive / killed without hit: zero[1] == 0 -> -1.
        assert_eq!(sever::get_zero(p, who)[1], 0);
        assert_eq!(sever::script_killing_limb(p, who), -1.0);
        // Non-person target returns 0 (law 22.1).
        assert_eq!(sever::script_killing_limb(p, 0), 0.0);
        // Record every valid location 0..=14.
        for loc in 0..=14 {
            sever::record_killing_limb(p, who, loc);
            assert_eq!(sever::get_zero(p, who)[1] & 0x0f, (loc + 1) as u8);
            assert_eq!(sever::script_killing_limb(p, who), loc as f32);
        }
        // Invalid location resets to 0 (-1).
        sever::record_killing_limb(p, who, -1);
        assert_eq!(sever::get_zero(p, who)[1] & 0x0f, 0);
        assert_eq!(sever::script_killing_limb(p, who), -1.0);
        // Resurrect clears zero[0..1].
        sever::kill_actor(p, who);
        sever::record_killing_limb(p, who, 3);
        assert!(sever::hit(p, who, SEVER_L_ARM, SEVER_CUT, [1.0, 0.0, 0.0], false));
        sever::script_resurrect(p, who);
        assert_eq!(sever::get_zero(p, who), [0, 0]);
        assert_eq!(sever::script_killing_limb(p, who), -1.0);
    });
}

#[test]
fn on_death_sees_gone_head_and_killing_blow_limb_synchronously() {
    with_game(|p| {
        let who = sever::first_npc(p);
        let out = sever::test_before_death_order(p, who, SEVER_HEAD, SEVER_BURST);
        assert_eq!(out[0], 1, "before_death must run once on killing hit");
        assert_eq!(out[1] & (1 << SEVER_HEAD), 1 << SEVER_HEAD, "zero[0] must be set before OnDeath");
        assert_eq!(out[2], 1, "IsLimbGone 1 must read 1 before OnDeath");
        assert_eq!(out[3], 1, "GetKillingBlowLimb must read 1 before OnDeath");
    });
}

#[test]
fn arm_loss_drops_weapon_unless_transferred_and_head_loss_keeps_body_armour() {
    with_game(|p| {
        let who = sever::first_npc(p);
        let wpn = sever::give_worn(p, who, true, 0, true);
        let body_armour = sever::give_worn(p, who, false, 0x04, true);
        let head_gear = sever::give_worn(p, who, false, 0x01, true);
        assert_ne!(wpn, 0, "kilnlight must have a weapon item");

        sever::kill_actor(p, who);
        // Transferred on death: skip weapon drop.
        assert!(sever::hit(p, who, SEVER_L_ARM, SEVER_CUT, [1.0, 0.0, 0.0], true));
        assert_eq!(sever::drop_counts(p)[0], 0);
        assert_eq!(sever::item_state(p, who, wpn), (1, true));

        // Not transferred on death: R_ARM loss drops held weapon.
        assert!(sever::hit(p, who, SEVER_R_ARM, SEVER_CUT, [1.0, 0.0, 0.0], false));
        assert!(sever::drop_counts(p)[0] >= 1);
        assert_eq!(sever::item_state(p, who, wpn).1, false);

        // Head loss removes worn head gear (if present in kilnlight) and never strips upper-body armour.
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [0.0, 0.0, 1.0], false));
        if head_gear != 0 {
            assert!(sever::drop_counts(p)[1] >= 1);
            assert_eq!(sever::item_state(p, who, head_gear).1, false);
        }
        if body_armour != 0 {
            assert_eq!(sever::item_state(p, who, body_armour), (1, true));
        }
    });
}

#[test]
fn aim_enemy_skin_mask_clears_gone_parts_and_the_save_keeps_it() {
    with_game(|p| {
        let who = sever::first_npc(p);
        // Story limb AVs: 25..=30 (Head=25, Torso=26, L_Arm=27, R_Arm=28, L_Leg=29, R_Leg=30).
        sever::setup_aim_enemy(p, who, 0x3f, [25, 26, 27, 28, 29, 30]);
        sever::kill_actor(p, who);
        sever::record_killing_limb(p, who, 1);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], false));
        let (skin, is_state, chances) = sever::read_aim_enemy(p);
        assert_eq!(skin & 1, 0, "head bit must be cleared from AimEnemy::skin");
        assert_eq!(chances[0], 0.0, "gone head chance must be 0");
        assert_ne!(skin & 0x3e, 0);
        assert_eq!(is_state, 1); // FREE because other parts remain

        // Save/load round-trip keeps zero[0..1] (SAVE_VERSION 10: with what is worn and put down).
        let (ok, z, ver) = sever::save_roundtrip(p, who);
        assert!(ok);
        assert_eq!(ver, 10);
        assert_eq!(z[0] & (1 << SEVER_HEAD), 1 << SEVER_HEAD);
        assert_eq!(z[1] & 0x0f, 2); // loc 1 -> encoded 2
    });
}

#[test]
fn sole_abs_torso_and_bloody_mess_edge_cases() {
    let b_no_bm = SEVER_BLOW_SOLE_PART;
    let (e, s) = sever::chances(SEVER_TORSO, ON_HIT_NORMAL, b_no_bm, SEVER_PART_EXPLODABLE | SEVER_PART_ABSOLUTE, 65);
    assert_eq!((e, s), (65.0, 0.0));

    let b_bm = SEVER_BLOW_SOLE_PART | SEVER_BLOW_BLOODY_MESS | SEVER_BLOW_CRIPPLED;
    let (e2, s2) = sever::chances(SEVER_TORSO, ON_HIT_NORMAL, b_bm, SEVER_PART_EXPLODABLE | SEVER_PART_ABSOLUTE, 65);
    assert_eq!((e2, s2), (80.0, 0.0));

    let b_bm_neither = SEVER_BLOW_BLOODY_MESS | SEVER_BLOW_CORPSE;
    let (e3, s3) = sever::chances(SEVER_TORSO, ON_HIT_NEITHER, b_bm_neither, SEVER_PART_EXPLODABLE, 50);
    assert_eq!((e3, s3), (40.0, 0.0));

    let (e4, s4) = sever::chances(SEVER_HEAD, ON_HIT_DISMEMBER, SEVER_BLOW_CRIPPLED, SEVER_PART_SEVERABLE | SEVER_PART_EXPLODABLE, 30);
    assert_eq!((e4, s4), (0.0, 75.0));

    let (e5, s5) = sever::chances(SEVER_L_LEG, ON_HIT_EXPLODE, 0, SEVER_PART_SEVERABLE | SEVER_PART_EXPLODABLE, 10);
    assert_eq!((e5, s5), (75.0, 0.0));

    // Exercise sever_decide, sever_part_location, and sever_location_to_part directly in playcheck.
    assert_eq!(sever::decide(SEVER_L_LEG, ON_HIT_EXPLODE, 0, SEVER_PART_SEVERABLE | SEVER_PART_EXPLODABLE, 10, 0.5), sever::SeverOutcome::Burst);
    assert_eq!(sever::decide(SEVER_HEAD, ON_HIT_DISMEMBER, SEVER_BLOW_CRIPPLED, SEVER_PART_SEVERABLE | SEVER_PART_EXPLODABLE, 30, 0.5), sever::SeverOutcome::Cut);
    assert_eq!(sever::decide(SEVER_HEAD, ON_HIT_DISMEMBER, SEVER_BLOW_CRIPPLED, SEVER_PART_SEVERABLE | SEVER_PART_EXPLODABLE, 30, 0.9), sever::SeverOutcome::None);
    for (part, loc) in [(SEVER_TORSO, 0), (SEVER_HEAD, 1), (SEVER_L_ARM, 3), (SEVER_R_ARM, 5), (SEVER_L_LEG, 7), (SEVER_R_LEG, 10)] {
        assert_eq!(sever::part_location(part), loc);
        assert_eq!(sever::location_to_part(loc), Some(part));
    }
    assert_eq!(sever::part_location(99), -1);
    for loc in [2, 4, 6, 8, 9, 11, 12, 13, 14, -1] {
        assert_eq!(sever::location_to_part(loc), None);
    }
}

#[test]
fn sever_piece_head_and_limb_settle_without_three_contacts_or_40u_tether() {
    with_game(|p| {
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        // Cut head with strong horizontal direction far past 40 u.
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.2, 0.6], false));
        let (flags0, pos0, q0) = sever::piece_info(p);
        assert_eq!(flags0[0], who as i32);
        assert_eq!(flags0[1], SEVER_HEAD as i32);
        assert_eq!(flags0[2], 1, "head SeverPiece must be active");
        assert_eq!(flags0[3], 0);
        let qlen = (q0[0] * q0[0] + q0[1] * q0[1] + q0[2] * q0[2] + q0[3] * q0[3]).sqrt();
        assert!((qlen - 1.0).abs() < 1e-3);
        let _ = p.scene_camera(); // exercises play_show -> sever_show (head) with scr_pose[0]

        for _ in 0..320 {
            sever::step(p, 1.0 / 60.0);
        }
        let (flags1, pos1, _) = sever::piece_info(p);
        assert_eq!(flags1[2], 1, "single-ball head must remain active when settled (exempt from >= 3 contacts)");
        assert_eq!(flags1[3], 1, "head must settle within 5.0 s / 0.75 s calm");
        assert!(pos1[0].is_finite() && pos1[1].is_finite() && pos1[2].is_finite());
        let moved = ((pos1[0] - pos0[0]).powi(2) + (pos1[1] - pos0[1]).powi(2) + (pos1[2] - pos0[2]).powi(2)).sqrt();
        assert!(moved > 5.0, "severed head should fly and settle away from origin, moved={moved}");

        // Now cut a leg (3-point limb).
        assert!(sever::hit(p, who, SEVER_R_LEG, SEVER_CUT, [0.0, 1.0, 0.5], false));
        let _ = p.scene_camera(); // exercises play_show -> sever_show (3-point limb q_between)
        for _ in 0..320 {
            sever::step(p, 1.0 / 60.0);
        }
        let (flags2, pos2, _) = sever::piece_info(p);
        assert_eq!(flags2[1], SEVER_R_LEG as i32);
        assert_eq!(flags2[2], 1);
        assert_eq!(flags2[3], 1);
        assert!(pos2[0].is_finite() && pos2[1].is_finite() && pos2[2].is_finite());
    });
}

/// 21.43: who dies is taken back to a moment in which the other one is whole, so what was cut off does not lie there any more.
#[test]
fn what_was_cut_off_is_gone_when_the_player_comes_back() {
    with_game(|p| {
        p.keep();
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.2, 0.6], false));
        p.hurt(1e6);
        for i in 0.. {
            assert_eq!(sever::piece_info(p).0[2], 1, "it lies there until then, or the test shows nothing");
            p.step(None, 1.0 / 30.0).unwrap();
            if p.deaths() == 1 { break }
            assert!(i < 90, "nobody is taken back");
        }
        assert_eq!(sever::mask(p, who), 0, "they are whole again");
        assert_eq!(sever::piece_info(p).0[2], 0, "a head lies beside somebody who still has theirs");
    });
}

#[test]
fn actor_check_rejects_invalid_batch_zero_bits() {
    let make_actor = |batch_zero: u32| -> Aligned {
        let tex_off = 96u32; // sizeof(RoomTexture) = 16
        let batch_off = tex_off + 16;
        let corner_off = batch_off + 16;
        let index_off = corner_off + 36;
        let weight_off = (index_off + 6 + 15) & !15;
        let run_off = weight_off + 48;
        let normal_off = run_off + 4;
        let bone_off = normal_off + 12;
        let face_off = bone_off + 32;
        let pal_off = (face_off + 15) & !15;
        let pix_off = pal_off + 1024;
        let mut raw = vec![0u8; (pix_off + 64) as usize];
        raw[0..4].copy_from_slice(b"ACTR");
        let w32 = |buf: &mut [u8], off: usize, v: u32| buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
        let wf32 = |buf: &mut [u8], off: usize, v: f32| buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
        w32(&mut raw, 4, 3); // version
        w32(&mut raw, 8, 1); // textures
        w32(&mut raw, 12, 1); // batches
        w32(&mut raw, 16, 3); // corners
        w32(&mut raw, 20, 3); // points
        w32(&mut raw, 24, 3); // weights
        w32(&mut raw, 28, 1); // runs
        w32(&mut raw, 32, 1); // bones
        w32(&mut raw, 40, tex_off);
        w32(&mut raw, 44, batch_off);
        w32(&mut raw, 48, corner_off);
        w32(&mut raw, 52, index_off);
        w32(&mut raw, 56, weight_off);
        w32(&mut raw, 60, run_off);
        w32(&mut raw, 64, bone_off);
        w32(&mut raw, 68, face_off);
        wf32(&mut raw, 72, 10.0); // reach
        wf32(&mut raw, 76, 10.0); // height
        w32(&mut raw, 84, normal_off);
        w32(&mut raw, 88, face_off);
        // RoomTexture: 8x8, kind=0, palette_offset, index_offset
        w32(&mut raw, tex_off as usize, 8 | (8 << 16));
        w32(&mut raw, tex_off as usize + 8, pal_off);
        w32(&mut raw, tex_off as usize + 12, pix_off);
        // batch
        w32(&mut raw, batch_off as usize + 8, 3);
        w32(&mut raw, batch_off as usize + 12, batch_zero);
        // indices
        raw[index_off as usize..index_off as usize + 6].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
        // weights (w=1)
        for i in 0..3 {
            wf32(&mut raw, weight_off as usize + i * 16 + 12, 1.0);
        }
        // run
        raw[run_off as usize..run_off as usize + 4].copy_from_slice(&[0, 0xff, 3, 0]);
        // bone
        w32(&mut raw, bone_off as usize, 0xffff_ffff);
        Aligned::new(&raw)
    };
    assert!(sever::actor_check(&make_actor(0)).is_ok());
    assert!(sever::actor_check(&make_actor(2 | ACTOR_BATCH_TORSO_CAP)).is_ok());
    assert!(sever::actor_check(&make_actor(6 | ACTOR_BATCH_PIECE_CAP)).is_ok());
    assert!(sever::actor_check(&make_actor(1 << 5)).is_ok(), "bit 5 (ACTOR_BATCH_UNLIT) must be accepted");
    assert!(sever::actor_check(&make_actor(1 << 6)).is_ok(), "bit 6 (ACTOR_BATCH_HAIR) must be accepted");
    assert!(sever::actor_check(&make_actor(7)).is_err(), "part 7 must be rejected");
    assert!(sever::actor_check(&make_actor(1 << 7)).is_err(), "bit 7 must be rejected");
    assert!(sever::actor_check(&make_actor(1 << 31)).is_err(), "bit 31 must be rejected");
}

#[test]
fn chain_filters_parts_and_caps() {
    // Batches: 0=body(part 0), 1=head(part 2), 2=head torso cap(part 2|8), 3=head piece cap(part 2|16).
    let zeros = [0, 2, 2 | ACTOR_BATCH_TORSO_CAP, 2 | ACTOR_BATCH_PIECE_CAP];
    let tris = [1, 1, 1, 1];

    // Intact body: only batch 0 and 1 drawn (caps skipped).
    let intact = sever::chain_test(&zeros, &tris, 0, None);
    assert_eq!(intact.batches_stat, 2);

    // Head severed + flying piece sharing same cast slot `who = 0`:
    // body draws {0, 2} (body + torso cap), sever draws {1, 3} (head + piece cap) -> 4 total!
    let severed = sever::chain_test(&zeros, &tris, 1 << SEVER_HEAD, Some(2));
    assert_eq!(severed.batches_stat, 4, "separate DMA path must draw both body and severed head for same who=0");

    // Torso exploded: whole body hidden (0 body batches drawn).
    let exploded = sever::chain_test(&zeros, &tris, 0x3f | 0x40, None);
    assert_eq!(exploded.batches_stat, 0);
}

/// A head of a person has some hundred triangles in a dozen batches.
#[test]
fn a_piece_that_flies_is_whole() {
    let zeros = [2, 2 | ACTOR_BATCH_PIECE_CAP, 2, 2, 2, 2 | ACTOR_BATCH_TORSO_CAP, 0];
    let tris = [24, 16, 24, 24, 24, 7, 24];
    let out = sever::chain_test(&zeros, &tris, 1 << SEVER_HEAD, Some(2));
    assert_eq!(out.batches_stat, 7, "of the head and the body something is missing");
    assert_eq!(out.triangles_stat, tris.iter().sum::<u32>() as i32);
}

/// It is not brighter than the one it came from.
#[test]
fn a_piece_is_as_bright_as_its_owner() {
    with_game(|p| {
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.2, 0.5], false));
        sever::step(p, 1.0 / 60.0);
        let (piece, owner) = sever::show_light(p).expect("both are seen");
        assert_ne!(owner, [1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], "a place with no light of its own shows nothing");
        assert_eq!(piece, owner);
    });
}

#[test]
fn sever_show_aligns_detached_head_and_limb_with_piece_pos() {
    with_game(|p| {
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        // Simulate corpse lying flat so sever_show must decouple from w->down / ragdoll pose.
        sever::set_down(p, who, 1.0);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.2, 0.5], false));
        sever::step(p, 1.0 / 60.0);
        let (flags, ppos, bpos, stand_dist) = sever::show_check(p);
        assert_eq!(flags[0], 1, "sever_show must emit head piece");
        assert!(stand_dist > 30.0, "expected standing head bone > 30 u from root, got {stand_dist}");
        let err = ((bpos[0] - ppos[0]).powi(2) + (bpos[1] - ppos[1]).powi(2) + (bpos[2] - ppos[2]).powi(2)).sqrt();
        assert!(err < 1e-2, "detached head bone must sit at sp.pos[0] (err={err:.3}, stand_dist={stand_dist:.2}, ppos={ppos:?}, bpos={bpos:?})");

        // Now cut left arm (3-point limb): bone must also sit at sp.pos[0].
        assert!(sever::hit(p, who, SEVER_L_ARM, SEVER_CUT, [-0.5, 0.8, 0.4], false));
        sever::step(p, 1.0 / 60.0);
        let (lflags, lppos, lbpos, lstand_dist) = sever::show_check(p);
        assert_eq!(lflags[0], 1, "sever_show must emit arm piece");
        assert!(lstand_dist > 30.0, "expected standing arm bone > 30 u from root, got {lstand_dist}");
        let lerr = ((lbpos[0] - lppos[0]).powi(2) + (lbpos[1] - lppos[1]).powi(2) + (lbpos[2] - lppos[2]).powi(2)).sqrt();
        assert!(lerr < 1e-2, "detached arm bone must sit at sp.pos[0] (err={lerr:.3}, stand_dist={lstand_dist:.2}, ppos={lppos:?}, bpos={lbpos:?})");
    });
}

#[test]
fn sever_hit_materializes_has_own_and_unequips_unowned_npc_gear() {
    let mut t = tale::make();
    let wpn = t.story.items.iter().find(|it| it.kind == 1).expect("kilnlight weapon").form;
    let hat_form = t.story.define(0x00fa_0001, story::Kind::Item, t.story.items.len());
    let hat_name = t.story.text("test_head");
    t.story.items.push(story::Item { form: hat_form, name: hat_name, kind: 2, slots: 0x01, instance: story::NO_INSTANCE, ..Default::default() });
    let arm_form = t.story.define(0x00fa_0002, story::Kind::Item, t.story.items.len());
    let arm_name = t.story.text("test_body");
    t.story.items.push(story::Item { form: arm_form, name: arm_name, kind: 2, slots: 0x04, instance: story::NO_INSTANCE, ..Default::default() });
    let (first_item, _) = t.story.links([wpn, 1, hat_form, 1, arm_form, 1]);
    // Give the items to every non-player person template so whichever NPC loads first starts HAS_OWN == 0 with all 3 items.
    for p in t.story.persons.iter_mut().skip(1) {
        p.first_item = first_item;
        p.items = 3;
    }

    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..5 {
        p.step(None, 1.0 / 30.0).unwrap();
    }
    let (who, counts) = sever::find_unowned_npc(&mut p);
    assert_ne!(who, 0, "NPC must start HAS_OWN == 0 with weapon and head gear");
    assert_eq!(counts, [1, 1]);
    assert!(!sever::has_own(&mut p, who));
    sever::kill_actor(&mut p, who);

    // Transferred on death: must NOT materialize HAS_OWN or drop weapons.
    assert!(sever::hit(&mut p, who, SEVER_L_ARM, SEVER_CUT, [1.0, 0.0, 0.0], true));
    assert!(!sever::has_own(&mut p, who), "transferred_on_death must not materialize HAS_OWN");
    assert_eq!(sever::drop_counts(&mut p)[0], 0);

    // Not transferred on death: R_ARM loss materializes HAS_OWN and drops/unequips weapons.
    assert!(sever::hit(&mut p, who, SEVER_R_ARM, SEVER_CUT, [1.0, 0.0, 0.0], false));
    assert!(sever::has_own(&mut p, who), "sever_hit must call own(who) for unowned NPC");
    assert_eq!(sever::drop_counts(&mut p)[0], 1, "dropped_weapons must equal NPC weapon count");
    assert_eq!(sever::worn_count(&mut p, who, true), 0, "weapons must have worn == 0");

    // Head loss strips head gear (slots=0x01) while keeping upper-body armour (slots=0x04) worn.
    assert!(sever::hit(&mut p, who, SEVER_HEAD, SEVER_CUT, [0.0, 0.0, 1.0], false));
    assert_eq!(sever::drop_counts(&mut p)[1], 1, "dropped_head_gear must equal 1");
    assert_eq!(sever::worn_count(&mut p, who, false), 0, "head gear must be unequipped");
    assert_eq!(sever::item_state(&mut p, who, hat_form), (1, false));
    assert_eq!(sever::item_state(&mut p, who, arm_form), (1, true));
}

/// With a head come off all that is worn on it (head, hair, headband, hat, glasses, nose ring, earrings, mask, mouth) and nothing else: not the
/// necklace, the choker, the hands, the back, what was added to the body, nor what covers the upper body too, as a coat with a hood.
#[test]
fn a_hat_comes_off_with_the_head() {
    let single = |place: u32| 1u32 << place;
    let on_the_head: [u32; 9] = [0, 1, 9, 10, 11, 12, 13, 14, 16].map(single);
    let masks: Vec<u32> = (0..20).map(single).chain([single(0) | single(2), single(10) | single(2)]).collect();
    let mut t = tale::make();
    let name = t.story.text("test_place");
    let mut forms = vec![];
    for (i, &slots) in masks.iter().enumerate() {
        let form = t.story.define(0x00fa_0100 + i as u32, story::Kind::Item, t.story.items.len());
        t.story.items.push(story::Item { form, name, kind: 2, slots, instance: story::NO_INSTANCE, ..Default::default() });
        forms.push(form);
    }
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..5 {
        p.step(None, 1.0 / 30.0).unwrap();
    }
    let who = sever::first_npc(&mut p);
    assert_ne!(who, 0, "there is somebody here");
    for (i, &f) in forms.iter().enumerate() {
        // Given by its form: the small game has a cap for the place of the hat (16.7), so the first thing with those places is not ours.
        assert_eq!(sever::give_form(&mut p, who, f, true), f, "a thing for place {i}");
    }
    assert_eq!(sever::worn_count(&mut p, who, false), 9, "nine things are worn on the head");
    sever::kill_actor(&mut p, who);
    assert!(sever::hit(&mut p, who, SEVER_HEAD, SEVER_CUT, [0.0, 0.0, 1.0], false));
    assert_eq!(sever::drop_counts(&mut p)[1], 9, "nine things come off with the head");
    assert_eq!(sever::worn_count(&mut p, who, false), 0, "nothing is worn on a head that is gone");
    let head: u32 = on_the_head.iter().sum();
    for (i, &f) in forms.iter().enumerate() {
        let goes = masks[i] & head != 0 && masks[i] & single(2) == 0;
        assert_eq!(sever::item_state(&mut p, who, f), (1, !goes), "thing {i} at {:#x}", masks[i]);
    }
}

/// 21.34: what was cut off is not drawn any more once its owner has it back.
#[test]
fn a_piece_goes_when_its_owner_rises() {
    with_game(|p| {
        let who = sever::first_npc(p);
        sever::kill_actor(p, who);
        assert!(sever::hit(p, who, SEVER_HEAD, SEVER_CUT, [1.0, 0.0, 0.0], true));
        assert_eq!(sever::show_check(p).0[0], 1);
        sever::script_resurrect(p, who);
        assert_eq!((sever::mask(p, who), sever::show_check(p).0[0]), (0, 0));
    });
}
