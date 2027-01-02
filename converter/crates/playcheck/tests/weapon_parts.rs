//! Tests for the pure weapon parts rules (`runtime/play/weapon_parts.*`, laws 62.1 to 62.7).

use playcheck::weapon_parts::{
    self as wp, Bag, WeaponBagRow, WeaponBaseStats, WeaponModDef, WeaponModResult, WeaponModSlot, WeaponQuick, MOD_CLIP, MOD_CONDITION, MOD_DAMAGE, MOD_EQUIP_TIME, MOD_NONE, MOD_PROJECTILE_SPEED, MOD_RATE, MOD_REGEN_SECONDS, MOD_REGEN_SHOTS, MOD_SILENCE, MOD_SOUND_MOD_NO_DIST, MOD_SOUND_MOD_WITH_DIST, MOD_SOUND_PLAIN, MOD_SPLIT_BEAM, MOD_SPREAD, MOD_SUPPRESSOR, MOD_VATS_BONUS, MOD_WEIGHT, MOD_ZOOM, SCOPE_FROM_MOD, SCOPE_HAS, SCOPE_NIGHT_VISION, SOUND_LOUD, SOUND_NORMAL, SOUND_SILENT,
};

const MAX_STAT: f32 = 1e9;

fn slot(item: u16, effect: u8, value_a: f32, value_b: f32, item_value: u32) -> WeaponModSlot {
    WeaponModSlot { item, effect, pad: 0, value_a, value_b, item_value }
}

fn varmint_def() -> WeaponModDef {
    WeaponModDef {
        weapon: 100,
        scope_flags: SCOPE_HAS | SCOPE_NIGHT_VISION | SCOPE_FROM_MOD,
        pad: 0,
        slot: [
            slot(201, MOD_CLIP, 3.0, 0.0, 75),
            slot(202, MOD_ZOOM, 15.0, 0.0, 125),
            slot(203, MOD_SILENCE, 0.0, 0.0, 100),
        ],
        has_mod_sound: 1,
        has_mod_dist_sound: 0,
        has_mod_reload: 1,
        pad2: 0,
    }
}

fn pistol_10mm_def() -> WeaponModDef {
    WeaponModDef {
        weapon: 101,
        scope_flags: 0,
        pad: 0,
        slot: [
            slot(211, MOD_CLIP, 4.0, 0.0, 50),
            slot(212, MOD_SPREAD, 0.4, 0.0, 60),
            slot(213, MOD_SILENCE, 0.0, 0.0, 150),
        ],
        has_mod_sound: 1,
        has_mod_dist_sound: 0,
        has_mod_reload: 1,
        pad2: 0,
    }
}

fn base_stats(damage: f32, clip: u16, spread: f32, weight: f32) -> WeaponBaseStats {
    WeaponBaseStats {
        damage,
        min_spread: spread,
        weight,
        max_condition: 100.0,
        fire_rate: 1.0,
        sight_fov: 45.0,
        projectile_speed: 1000.0,
        regen_seconds: 0.0,
        clip_size: clip,
        base_sound: SOUND_LOUD,
        pellets: 1,
        hitscan: 0,
        pad: [0; 2],
    }
}

fn finite_clamp(v: f32, min_v: f32, max_v: f32) -> f32 {
    if !v.is_finite() {
        if v.is_sign_positive() && v.is_infinite() {
            max_v
        } else {
            min_v
        }
    } else {
        v.clamp(min_v, max_v)
    }
}

/// Slow, plain Rust reference implementation of laws 62.1–62.4 for randomized comparison.
fn oracle_apply(base: &WeaponBaseStats, def: &WeaponModDef, mods: i32) -> WeaponModResult {
    let valid = (0..=7).contains(&mods);
    let mask = if valid { mods as u8 } else { 0 };
    let mut damage = finite_clamp(base.damage, 0.0, MAX_STAT);
    let mut clip = f64::from(base.clip_size);
    let mut spread = finite_clamp(base.min_spread, 0.0, MAX_STAT);
    let mut weight = finite_clamp(base.weight, 0.0, MAX_STAT);
    let mut max_cond = finite_clamp(base.max_condition, 0.0, MAX_STAT);
    let mut fire_rate = finite_clamp(base.fire_rate, 0.0, MAX_STAT);
    let mut sight_fov = finite_clamp(base.sight_fov, 1.0, MAX_STAT);
    let mut proj_speed = finite_clamp(base.projectile_speed, 0.0, MAX_STAT);
    let recharging = base.regen_seconds.is_finite() && base.regen_seconds > 0.0;
    let mut regen = if recharging { finite_clamp(base.regen_seconds, 0.1, MAX_STAT) } else { 0.0 };
    let mut pellets = f32::from(base.pellets.max(1));

    let mut has_clip = false;
    let mut has_zoom = false;
    let mut has_silence = false;
    let mut has_suppressor = false;
    let mut has_regen_shots = false;

    // Pass 1: additive adjustments and flags
    for i in 0..3 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let s = &def.slot[i];
        if s.item == 0 {
            continue;
        }
        let a = if s.value_a.is_finite() { s.value_a } else { 0.0 };
        match s.effect {
            MOD_DAMAGE => damage += a,
            MOD_CLIP => {
                clip += f64::from(a);
                has_clip = true;
            }
            MOD_SPREAD => spread -= a,
            MOD_WEIGHT => weight -= a,
            MOD_CONDITION => max_cond += a,
            MOD_ZOOM => {
                sight_fov -= a;
                has_zoom = true;
            }
            MOD_SPLIT_BEAM => pellets += a,
            MOD_SILENCE => has_silence = true,
            MOD_SUPPRESSOR => has_suppressor = true,
            MOD_REGEN_SHOTS => has_regen_shots = true,
            MOD_REGEN_SECONDS if recharging => regen += a,
            MOD_RATE | MOD_PROJECTILE_SPEED | MOD_EQUIP_TIME | MOD_VATS_BONUS | MOD_NONE | _ => {}
        }
    }

    // Pass 2: multiplicative adjustments
    for i in 0..3 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let s = &def.slot[i];
        if s.item == 0 {
            continue;
        }
        match s.effect {
            MOD_RATE if s.value_a.is_finite() => fire_rate *= (1.0 + s.value_a).max(0.0),
            MOD_PROJECTILE_SPEED if base.hitscan == 0 && s.value_a.is_finite() => proj_speed *= s.value_a.max(0.0),
            MOD_SPLIT_BEAM => {
                damage *= 1.30;
                if s.value_b.is_finite() && s.value_b != 0.0 {
                    spread *= s.value_b.max(0.0);
                }
            }
            _ => {}
        }
    }

    let sound = if has_silence {
        SOUND_SILENT
    } else if has_suppressor {
        SOUND_NORMAL
    } else {
        base.base_sound
    };
    let sound_mode = if (has_silence || has_suppressor) && def.has_mod_sound != 0 {
        if def.has_mod_dist_sound != 0 {
            MOD_SOUND_MOD_WITH_DIST
        } else {
            MOD_SOUND_MOD_NO_DIST
        }
    } else {
        MOD_SOUND_PLAIN
    };
    let scoped = (def.scope_flags & SCOPE_HAS) != 0 && ((def.scope_flags & SCOPE_FROM_MOD) == 0 || has_zoom);

    WeaponModResult {
        damage: finite_clamp(damage, 0.0, MAX_STAT),
        min_spread: finite_clamp(spread, 0.0, MAX_STAT),
        weight: finite_clamp(weight, 0.0, MAX_STAT),
        max_condition: finite_clamp(max_cond, 0.0, MAX_STAT),
        fire_rate: finite_clamp(fire_rate, 0.0, MAX_STAT),
        sight_fov: finite_clamp(sight_fov, 1.0, MAX_STAT),
        projectile_speed: finite_clamp(proj_speed, 0.0, MAX_STAT),
        regen_seconds: if recharging { finite_clamp(regen, 0.1, MAX_STAT) } else { 0.0 },
        clip_size: if !clip.is_finite() { 0 } else { clip.clamp(0.0, 65535.0) as u16 },
        sound,
        pellets: finite_clamp(pellets, 1.0, 255.0) as u8,
        sound_mode,
        reload_anim_mod: u8::from(has_clip && def.has_mod_reload != 0),
        scoped: u8::from(scoped),
        regen_every_4th: u8::from(has_regen_shots),
        valid_mask: u8::from(valid),
        pad: [0; 2],
    }
}

fn approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

/// 62.1: masks outside 0..=7 are refused; parts fit only matching clear slots.
#[test]
fn weapon_parts_mask_and_slot_validity() {
    for m in 0..=7 {
        assert!(wp::mask_valid(m), "mask {m} should be valid");
    }
    for bad in [-1, -100, 8, 15, 255, i32::MIN, i32::MAX] {
        assert!(!wp::mask_valid(bad), "mask {bad} should be refused");
    }

    let def = varmint_def();
    assert_eq!(wp::slot_for(&def, 201), Some(0));
    assert_eq!(wp::slot_for(&def, 202), Some(1));
    assert_eq!(wp::slot_for(&def, 203), Some(2));
    assert_eq!(wp::slot_for(&def, 0), None);
    assert_eq!(wp::slot_for(&def, 999), None);

    assert!(wp::fits(&def, 0, 201));
    assert!(!wp::fits(&def, 1, 201), "slot 0 already occupied");
    assert!(wp::fits(&def, 1, 202));
    assert!(!wp::fits(&def, 7, 203), "all slots occupied");
    assert!(!wp::fits(&def, 8, 201), "invalid mask refused");
    assert!(!wp::fits(&def, -1, 201), "negative mask refused");

    // Out-of-range mask leaves base stats untouched and marks valid_mask = 0.
    let base = base_stats(22.0, 5, 0.8, 5.5);
    let r = wp::apply(&base, &def, 15);
    assert_eq!(r.valid_mask, 0);
    assert!(approx(r.damage, 22.0, 1e-5));
    assert_eq!(r.clip_size, 5);
}

/// 62.2: concrete examples for every effect, Split Beam + Focus Optics order, Silence vs Suppressor, and no-ops.
#[test]
fn weapon_parts_effect_examples() {
    // 10mm Pistol: +4 clip, -0.4 spread, silence (mod sounds without distant).
    let p_base = base_stats(22.0, 12, 0.8, 3.0);
    let p_res = wp::apply(&p_base, &pistol_10mm_def(), 7);
    assert_eq!(p_res.valid_mask, 1);
    assert_eq!(p_res.clip_size, 16);
    assert!(approx(p_res.min_spread, 0.4, 1e-5));
    assert_eq!(p_res.sound, SOUND_SILENT);
    assert_eq!(p_res.sound_mode, MOD_SOUND_MOD_NO_DIST);
    assert_eq!(p_res.reload_anim_mod, 1);

    // Split Beam (+2 pellets, *0.5 spread, *1.30 damage) + Focus Optics (+3 damage) in both slot orders.
    let laser_base = base_stats(22.0, 24, 1.0, 6.0);
    let laser_a = WeaponModDef {
        weapon: 102,
        slot: [
            slot(221, MOD_SPLIT_BEAM, 2.0, 0.5, 500),
            slot(222, MOD_DAMAGE, 3.0, 0.0, 400),
            slot(223, MOD_RATE, 0.2, 0.0, 300),
        ],
        has_mod_sound: 0,
        has_mod_dist_sound: 0,
        has_mod_reload: 0,
        ..Default::default()
    };
    let laser_b = WeaponModDef {
        slot: [laser_a.slot[1], laser_a.slot[0], laser_a.slot[2]],
        ..laser_a
    };
    let ra = wp::apply(&laser_base, &laser_a, 3);
    let rb = wp::apply(&laser_base, &laser_b, 3);
    assert!(approx(ra.damage, 32.5, 1e-4), "expected (22+3)*1.30 = 32.5, got {}", ra.damage);
    assert!(approx(rb.damage, 32.5, 1e-4), "slot order must not change damage");
    assert_eq!(ra.pellets, 3);
    assert!(approx(ra.min_spread, 0.5, 1e-5));
    let r_split_only = wp::apply(&laser_base, &laser_a, 1);
    assert!(approx(r_split_only.damage, 28.6, 1e-4), "expected 22*1.30 = 28.6, got {}", r_split_only.damage);
    let r_rate = wp::apply(&laser_base, &laser_a, 4);
    assert!(approx(r_rate.fire_rate, 1.2, 1e-5));

    // Suppressor sets SOUND_NORMAL; Silence overrides Suppressor when both present.
    let sup_def = WeaponModDef {
        weapon: 103,
        slot: [
            slot(231, MOD_SUPPRESSOR, 0.0, 0.0, 100),
            slot(232, MOD_SILENCE, 0.0, 0.0, 100),
            slot(233, MOD_WEIGHT, 5.0, 0.0, 100),
        ],
        has_mod_sound: 1,
        has_mod_dist_sound: 1,
        ..Default::default()
    };
    let sup_base = base_stats(30.0, 5, 0.5, 8.0);
    let rs = wp::apply(&sup_base, &sup_def, 1);
    assert_eq!(rs.sound, SOUND_NORMAL);
    assert_eq!(rs.sound_mode, MOD_SOUND_MOD_WITH_DIST);
    let r_both = wp::apply(&sup_base, &sup_def, 3);
    assert_eq!(r_both.sound, SOUND_SILENT);
    let rw = wp::apply(&sup_base, &sup_def, 4);
    assert!(approx(rw.weight, 3.0, 1e-5));

    // Fallback to plain sound when weapon record lacks mod sounds.
    let no_mod_snd = WeaponModDef { has_mod_sound: 0, ..sup_def };
    assert_eq!(wp::apply(&sup_base, &no_mod_snd, 1).sound_mode, MOD_SOUND_PLAIN);

    // Projectile speed (ignored on hitscan), regen shots, regen seconds (floor 0.1 s), condition, no-ops.
    let mut sp_base = base_stats(15.0, 10, 0.2, 2.0);
    sp_base.regen_seconds = 0.5;
    let sp_def = WeaponModDef {
        weapon: 104,
        slot: [
            slot(241, MOD_PROJECTILE_SPEED, 1.5, 0.0, 100),
            slot(242, MOD_REGEN_SHOTS, 0.0, 0.0, 100),
            slot(243, MOD_REGEN_SECONDS, -1.0, 0.0, 100),
        ],
        ..Default::default()
    };
    let rsp = wp::apply(&sp_base, &sp_def, 7);
    assert!(approx(rsp.projectile_speed, 1500.0, 1e-3));
    assert_eq!(rsp.regen_every_4th, 1);
    assert!(approx(rsp.regen_seconds, 0.1, 1e-5), "regen seconds must clamp at 0.1 s");
    sp_base.hitscan = 1;
    assert!(approx(wp::apply(&sp_base, &sp_def, 1).projectile_speed, 1000.0, 1e-3));

    // Max condition + equip time + VATS bonus no-ops.
    let cond_def = WeaponModDef {
        weapon: 105,
        slot: [
            slot(251, MOD_CONDITION, 50.0, 0.0, 100),
            slot(252, MOD_EQUIP_TIME, 99.0, 0.0, 100),
            slot(253, MOD_VATS_BONUS, 99.0, 0.0, 100),
        ],
        ..Default::default()
    };
    let r_cond = wp::apply(&base_stats(10.0, 6, 0.5, 2.0), &cond_def, 7);
    assert!(approx(r_cond.max_condition, 150.0, 1e-4));
    assert!(approx(r_cond.damage, 10.0, 1e-4));
    assert_eq!(r_cond.clip_size, 6);
    assert!(approx(r_cond.min_spread, 0.5, 1e-4));
}

/// 62.2: 10,000-case randomized oracle comparison plus NaN/Inf/overflow clamping.
#[test]
fn weapon_parts_oracle_ten_thousand_cases() {
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0
        }
        fn f32_range(&mut self, lo: f32, hi: f32) -> f32 {
            let t = ((self.next() >> 40) as f32) / ((1u32 << 24) as f32);
            lo + (hi - lo) * t
        }
    }

    let mut rng = Rng(0x62_02_2027);
    for _ in 0..10_000 {
        let base = WeaponBaseStats {
            damage: rng.f32_range(-5.0, 200.0),
            min_spread: rng.f32_range(-1.0, 10.0),
            weight: rng.f32_range(-2.0, 30.0),
            max_condition: rng.f32_range(-10.0, 500.0),
            fire_rate: rng.f32_range(-1.0, 10.0),
            sight_fov: rng.f32_range(-5.0, 90.0),
            projectile_speed: rng.f32_range(-50.0, 5000.0),
            regen_seconds: if rng.next() % 3 == 0 { rng.f32_range(0.0, 5.0) } else { 0.0 },
            clip_size: (rng.next() % 200) as u16,
            base_sound: (rng.next() % 4) as u16,
            pellets: (rng.next() % 12) as u8,
            hitscan: (rng.next() & 1) as u8,
            pad: [0; 2],
        };
        let mut def = WeaponModDef {
            weapon: 10,
            scope_flags: (rng.next() & 7) as u8,
            has_mod_sound: (rng.next() & 1) as u8,
            has_mod_dist_sound: (rng.next() & 1) as u8,
            has_mod_reload: (rng.next() & 1) as u8,
            ..Default::default()
        };
        for i in 0..3 {
            let eff = (rng.next() % 16) as u8;
            let a = match eff {
                MOD_RATE => rng.f32_range(-1.5, 2.0),
                MOD_PROJECTILE_SPEED => rng.f32_range(-1.0, 4.0),
                MOD_CLIP => rng.f32_range(-30.0, 100.0),
                MOD_SPLIT_BEAM => rng.f32_range(-5.0, 5.0),
                _ => rng.f32_range(-20.0, 80.0),
            };
            let b = if eff == MOD_SPLIT_BEAM { rng.f32_range(-1.0, 3.0) } else { 0.0 };
            def.slot[i] = slot(if rng.next() % 10 == 0 { 0 } else { 300 + i as u16 }, eff, a, b, (rng.next() % 500) as u32);
        }
        let mods = (rng.next() % 10) as i32 - 1; // includes -1 and 8
        let got = wp::apply(&base, &def, mods);
        let exp = oracle_apply(&base, &def, mods);
        assert!(approx(got.damage, exp.damage, 1e-3), "damage {got:?} != {exp:?}");
        assert!(approx(got.min_spread, exp.min_spread, 1e-3), "spread {got:?} != {exp:?}");
        assert!(approx(got.weight, exp.weight, 1e-3), "weight {got:?} != {exp:?}");
        assert!(approx(got.max_condition, exp.max_condition, 1e-3), "cond {got:?} != {exp:?}");
        assert!(approx(got.fire_rate, exp.fire_rate, 1e-3), "rate {got:?} != {exp:?}");
        assert!(approx(got.sight_fov, exp.sight_fov, 1e-3), "fov {got:?} != {exp:?}");
        assert!(approx(got.projectile_speed, exp.projectile_speed, 1e-2), "speed {got:?} != {exp:?}");
        assert!(approx(got.regen_seconds, exp.regen_seconds, 1e-4), "regen {got:?} != {exp:?}");
        assert_eq!(got.clip_size, exp.clip_size);
        assert_eq!(got.pellets, exp.pellets);
        assert_eq!(got.sound, exp.sound);
        assert_eq!(got.sound_mode, exp.sound_mode);
        assert_eq!(got.reload_anim_mod, exp.reload_anim_mod);
        assert_eq!(got.scoped, exp.scoped);
        assert_eq!(got.regen_every_4th, exp.regen_every_4th);
        assert_eq!(got.valid_mask, exp.valid_mask);
        assert!(got.damage.is_finite() && got.damage >= 0.0);
        assert!(got.min_spread.is_finite() && got.min_spread >= 0.0);
        assert!(got.weight.is_finite() && got.weight >= 0.0);
        assert!(got.sight_fov.is_finite() && got.sight_fov >= 1.0);
        assert!(got.pellets >= 1);
    }

    // Explicit NaN / Inf / overflow edge cases.
    let nan_def = WeaponModDef {
        weapon: 99,
        slot: [
            slot(1, MOD_DAMAGE, f32::NAN, 0.0, 10),
            slot(2, MOD_CLIP, f32::INFINITY, 0.0, 10),
            slot(3, MOD_ZOOM, 999.0, 0.0, 10),
        ],
        ..Default::default()
    };
    let r = wp::apply(&base_stats(10.0, 5, f32::NAN, f32::NEG_INFINITY), &nan_def, 7);
    assert!(r.damage.is_finite() && r.damage >= 0.0);
    assert!(r.min_spread.is_finite() && r.min_spread >= 0.0);
    assert!(r.weight.is_finite() && r.weight >= 0.0);
    assert!(approx(r.sight_fov, 1.0, 1e-5));
}

/// 62.3: Varmint Rifle values (75..375, 326/309/349 at 50/25/75%), saturation, and carried weight floor.
#[test]
fn weapon_parts_value_and_weight() {
    let vr = varmint_def();
    assert_eq!(wp::value(75, &vr, 0), 75);
    assert_eq!(wp::value(75, &vr, 1), 150);
    assert_eq!(wp::value(75, &vr, 2), 200);
    assert_eq!(wp::value(75, &vr, 4), 175);
    assert_eq!(wp::value(75, &vr, 3), 275);
    assert_eq!(wp::value(75, &vr, 7), 375);
    assert_eq!(wp::value(26, &vr, 7), 326);
    assert_eq!(wp::value(9, &vr, 7), 309);
    assert_eq!(wp::value(49, &vr, 7), 349);
    assert_eq!(wp::value(u32::MAX - 10, &vr, 7), u32::MAX);
    assert_eq!(wp::value(75, &vr, 8), 75, "invalid mask leaves value unchanged");

    let w_def = WeaponModDef {
        weapon: 50,
        slot: [
            slot(501, MOD_WEIGHT, 5.0, 0.0, 100),
            slot(502, MOD_WEIGHT, 10.0, 0.0, 100),
            WeaponModSlot::default(),
        ],
        ..Default::default()
    };
    assert!(approx(wp::weight(8.0, &w_def, 1), 3.0, 1e-5));
    assert!(approx(wp::weight(8.0, &w_def, 3), 0.0, 1e-5), "weight never goes below 0");
    assert!(approx(wp::weight(8.0, &w_def, -1), 8.0, 1e-5), "invalid mask leaves weight unchanged");
}

/// 62.4: scope gating, night vision, and scope sway radius.
#[test]
fn weapon_parts_scope_night_vision_and_sway() {
    let vr = varmint_def(); // SCOPE_HAS | SCOPE_NIGHT_VISION | SCOPE_FROM_MOD; slot 1 is MOD_ZOOM
    let base = base_stats(18.0, 5, 0.6, 5.5);
    assert_eq!(wp::apply(&base, &vr, 0).scoped, 0);
    assert_eq!(wp::apply(&base, &vr, 1).scoped, 0);
    assert_eq!(wp::apply(&base, &vr, 2).scoped, 1);
    assert!(approx(wp::apply(&base, &vr, 2).sight_fov, 30.0, 1e-5));

    assert!(!wp::night_vision(&vr, 0, true, true));
    assert!(!wp::night_vision(&vr, 2, false, false));
    assert!(wp::night_vision(&vr, 2, true, false));
    assert!(wp::night_vision(&vr, 2, false, true));

    // Innate scope without night vision.
    let innate = WeaponModDef { scope_flags: SCOPE_HAS, ..Default::default() };
    assert_eq!(wp::apply(&base, &innate, 0).scoped, 1);
    assert!(!wp::night_vision(&innate, 0, true, true));

    // Sway radius: 0.5 * spread * 5.955 * 1.0 * (attacking ? 1.0 : 0.5)
    assert!(approx(wp::scope_sway_radius(0.671, true), 0.5 * 0.671 * 5.955, 1e-4));
    assert!(approx(wp::scope_sway_radius(0.671, false), 0.5 * 0.671 * 5.955 * 0.5, 1e-4));
    assert!(approx(wp::scope_sway_radius(-2.0, true), 0.0, 1e-5));
    assert!(approx(wp::scope_sway_radius(f32::NAN, true), 0.0, 1e-5));
}

/// 62.5: attach consumes 1 unit atomically; detach gated by allow_detach and bag room.
#[test]
fn weapon_parts_attach_and_detach_atomicity() {
    let def = varmint_def();
    let mut bag = Bag::new(3, true);
    bag.rows.push(WeaponBagRow { item: 100, count: 2, mods: 0, worn: 1, cond_q: 65535 });
    bag.rows.push(WeaponBagRow { item: 201, count: 2, mods: 0, worn: 0, cond_q: 0 });
    bag.rows.push(WeaponBagRow { item: 202, count: 1, mods: 0, worn: 0, cond_q: 0 });

    // Bag is full (3/3). Splitting a stack of 2 weapons with a part count of 2 would need 4 rows -> refused atomically!
    let before = bag.rows.clone();
    assert_eq!(bag.attach(&def, 0, 1), None);
    assert_eq!(bag.rows, before, "failed attach must change nothing");

    // Consuming the last unit of slot 2 (count 1) frees its row, so splitting the weapon stack fits in 3/3.
    let w_idx = bag.attach(&def, 0, 2).expect("attach freeing last part row should succeed");
    assert_eq!(bag.rows.len(), 3);
    assert_eq!(bag.rows[w_idx].mods, 2);
    assert_eq!(bag.rows[w_idx].count, 1);

    // Detaching when the single weapon merges back into an existing plain row frees 1 row and fits part 202 (net delta 0 -> 3/3).
    let plain_merged = bag.detach(&def, w_idx, 1).expect("merging detach fits at capacity");
    assert_eq!(bag.rows.len(), 3);
    assert_eq!(bag.rows[plain_merged].mods, 0);
    assert_eq!(bag.rows[plain_merged].count, 2);
    assert_eq!(wp::bag_find(&bag.rows, 202, 0, 0, false).map(|i| bag.rows[i].count), Some(1));

    // Attach again, then replace the plain rifle with another distinct item so detaching cannot merge (net delta +1 -> refused at 3/3).
    let p202_idx = wp::bag_find(&bag.rows, 202, 0, 0, false).unwrap();
    let w_idx2 = bag.attach(&def, plain_merged, p202_idx).expect("re-attach should succeed");
    let plain_idx2 = wp::bag_find(&bag.rows, 100, 0, 65535, true).unwrap();
    bag.rows[plain_idx2] = WeaponBagRow { item: 999, count: 1, mods: 0, worn: 0, cond_q: 0 };
    let before_detach = bag.rows.clone();
    assert_eq!(bag.detach(&def, w_idx2, 1), None, "non-merging detach into full bag must refuse");
    assert_eq!(bag.rows, before_detach, "failed detach must change nothing");

    // With allow_detach = false, detaching is refused even with spare bag capacity.
    bag.capacity = 6;
    bag.allow_detach = false;
    assert_eq!(bag.detach(&def, w_idx2, 1), None);

    // With allow_detach = true and room, detaching returns 1 unit of part 202.
    bag.allow_detach = true;
    let plain_idx = bag.detach(&def, w_idx2, 1).expect("detach should succeed");
    assert_eq!(bag.rows[plain_idx].mods, 0);
    assert_eq!(bag.rows[plain_idx].count, 1);
    assert_eq!(wp::bag_find(&bag.rows, 202, 0, 0, false).map(|i| bag.rows[i].count), Some(1));
}

/// 62.6: distinct rows by (Form, mods), mending keeps target mods, quick buttons match and update in place.
#[test]
fn weapon_parts_row_identity_mend_and_quick() {
    let plain = WeaponBagRow { item: 100, count: 1, mods: 0, worn: 0, cond_q: 65535 };
    let modded = WeaponBagRow { item: 100, count: 1, mods: 1, worn: 0, cond_q: 65535 };
    assert!(!wp::bag_same_row(&plain, &modded, true));
    assert!(wp::bag_same_row(&plain, &WeaponBagRow { worn: 1, ..plain }, true));
    assert!(wp::bag_same_row(&plain, &modded, false), "non-weapons stack by Form alone");

    // Mend keeps target's mods and consumes donor.
    let mut bag = Bag::new(4, true);
    bag.rows.push(WeaponBagRow { item: 100, count: 1, mods: 5, worn: 1, cond_q: 20000 });
    bag.rows.push(WeaponBagRow { item: 100, count: 1, mods: 2, worn: 0, cond_q: 40000 });
    let t = bag.mend(0, 1, 50000).expect("mend should succeed");
    assert_eq!(bag.rows.len(), 1);
    assert_eq!(bag.rows[t].mods, 5, "target keeps its own mods");
    assert_eq!(bag.rows[t].cond_q, 50000);

    // Quick buttons match (Form, mods) exactly and update in place.
    let mut q = WeaponQuick {
        weapon: [100, 100, 0, 0, 0],
        mods: [0, 3, 0, 0, 0],
        last: 0,
    };
    assert_eq!(wp::quick_pick(&q, 100, 0), Some(0));
    assert_eq!(wp::quick_pick(&q, 100, 3), Some(1));
    assert_eq!(wp::quick_pick(&q, 100, 1), None);
    assert_eq!(wp::quick_pick(&q, 100, 8), None);
    assert!(wp::quick_on_mod_change(&mut q, 100, 0, 4));
    assert_eq!(wp::quick_pick(&q, 100, 0), None);
    assert_eq!(wp::quick_pick(&q, 100, 4), Some(0));
    assert!(!wp::quick_on_mod_change(&mut q, 100, 4, 9), "invalid new mask refused");
}

/// 62.7: optional NPC random weapon mods: off by default, deterministic, never overwrites, chance clamp 10..60%.
#[test]
fn weapon_parts_npc_random_mods() {
    // Disabled -> always returns current_mods untouched.
    for seed in 0..100 {
        assert_eq!(wp::npc_roll(false, 50, 7, 0, seed), 0);
        assert_eq!(wp::npc_roll(false, 50, 7, 3, seed), 3);
    }
    // Already modded -> never overwritten.
    for seed in 0..100 {
        assert_eq!(wp::npc_roll(true, 50, 7, 2, seed), 2);
    }
    // Deterministic for identical inputs.
    for seed in 0..50 {
        assert_eq!(wp::npc_roll(true, 20, 7, 0, seed), wp::npc_roll(true, 20, 7, 0, seed));
    }
    // Chance curve over 2,000 seeds: level 1 => ~10%, level 30 => ~60%, level 255 => ~60% (no overflow).
    let rate = |level: u8| -> f64 {
        let hits = (0..2000u32).filter(|&s| wp::npc_roll(true, level, 7, 0, s) != 0).count();
        hits as f64 / 2000.0
    };
    let r1 = rate(1);
    let r30 = rate(30);
    let r255 = rate(255);
    assert!((0.06..=0.14).contains(&r1), "level 1 rate {r1}");
    assert!((0.54..=0.66).contains(&r30), "level 30 rate {r30}");
    assert!((0.54..=0.66).contains(&r255), "level 255 rate {r255}");

    // Returned bits are always a subset of available_mask.
    for avail in [1u8, 2, 3, 4, 5, 6, 7] {
        for seed in 0..500u32 {
            let m = wp::npc_roll(true, 30, avail, 0, seed);
            assert_eq!(m & !avail, 0, "rolled bit outside available_mask {avail}: {m}");
        }
    }
}
