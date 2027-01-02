//! Tests for the pure challenges rules (`runtime/play/challenges.*`, laws 63.1 to 63.6).

use playcheck::challenges::{
    self as ch, ChallengeDef, ChallengeHitEvent, ChallengeKillEvent, ChallengeState, Runner, CHALLENGE_COMBAT_COOLDOWN_MS, CHALLENGE_NO_ANIM, CHALLENGE_NO_CREATURE, CHALLENGE_STAT_COMPLETED, CHAL_ACQUIRE_ITEM, CHAL_ACQUIRE_ITEM_LIST, CHAL_CRAFT_INGREDIENT, CHAL_DISCOVER_MARKER, CHAL_DO_DAMAGE, CHAL_HIT_CRIPPLE, CHAL_HIT_CRIT, CHAL_HIT_DAMAGE, CHAL_HIT_ENEMY, CHAL_HIT_KNOCKDOWN, CHAL_KILL_CATEGORY, CHAL_KILL_FORM, CHAL_KILL_LIST, CHAL_MISC_STAT, CHAL_NOTICE_COMPLETED, CHAL_NOTICE_PROGRESS, CHAL_RECURRING, CHAL_SCRIPTED, CHAL_START_DISABLED, CHAL_STATE_COMPLETED, CHAL_STATE_NO_RECURRING, CHAL_USE_ITEM, CHAL_USE_ITEM_LIST, CHAL_USE_SKILL,
};

fn def(form: u16, kind: u8, threshold: u32) -> ChallengeDef {
    ChallengeDef { form, kind, threshold, reward_script: form + 1000, ..Default::default() }
}

/// 63.1: every challenge type 0..=13 by concrete example; others' deeds and player self-death count nothing.
#[test]
fn challenges_all_types_and_filters() {
    let pairs = [(500u16, 10u16), (501, 200), (502, 300), (503, 400), (504, 500)];
    let defs = vec![
        ChallengeDef { form1: 500, form2: 501, value2: 41, value3: 6, ..def(1, CHAL_KILL_LIST, 2) },
        ChallengeDef { form1: 20, ..def(2, CHAL_KILL_FORM, 1) },
        ChallengeDef { value2: 3, ..def(3, CHAL_KILL_CATEGORY, 1) }, // creature type 2 (mutated insect)
        ChallengeDef { form1: 30, value1: 1, value2: CHAL_HIT_CRIT as u16, ..def(4, CHAL_HIT_ENEMY, 1) },
        ChallengeDef { value1: 4, value2: CHAL_HIT_CRIPPLE as u16, ..def(5, CHAL_HIT_ENEMY, 1) },
        ChallengeDef { value2: CHAL_HIT_KNOCKDOWN as u16, ..def(6, CHAL_HIT_ENEMY, 1) },
        ChallengeDef { form1: 40, ..def(7, CHAL_DISCOVER_MARKER, 1) },
        ChallengeDef { form2: 502, ..def(8, CHAL_DISCOVER_MARKER, 1) },
        ChallengeDef { form1: 50, ..def(9, CHAL_USE_ITEM, 1) },
        ChallengeDef { form1: 60, ..def(10, CHAL_ACQUIRE_ITEM, 3) },
        def(11, CHAL_USE_SKILL, 1), // unused no-op
        ChallengeDef { value1: 1, value2: 41, ..def(12, CHAL_DO_DAMAGE, 10) }, // head damage with Guns
        ChallengeDef { form1: 503, ..def(13, CHAL_USE_ITEM_LIST, 1) },
        ChallengeDef { form1: 504, ..def(14, CHAL_ACQUIRE_ITEM_LIST, 2) },
        ChallengeDef { value1: 4, ..def(15, CHAL_MISC_STAT, 2) }, // Pick locks
        ChallengeDef { form1: 70, ..def(16, CHAL_CRAFT_INGREDIENT, 2) },
        def(17, CHAL_SCRIPTED, 1),
    ];
    let mut r = Runner::new(defs, &pairs);

    // Non-player kill and player self-death count nothing.
    let mut k = ChallengeKillEvent { by_player: 0, victim_is_player: 0, creature_type: 2, weapon_anim: 5, weapon_skill: 41, victim_ref: 10, victim_base: 20, weapon_form: 200 };
    r.on_kill(&k);
    assert_eq!(r.state_of(1).progress, 0);
    assert_eq!(r.state_of(2).progress, 0);
    assert_eq!(r.state_of(3).progress, 0);
    k.by_player = 1;
    k.victim_is_player = 1;
    r.on_kill(&k);
    assert_eq!(r.state_of(1).progress, 0);

    // Valid player kill counts for types 0, 1, 2.
    k.victim_is_player = 0;
    r.on_kill(&k);
    assert_eq!(r.state_of(1).progress, 1);
    assert_eq!(r.state_of(2).times_completed, 1);
    assert_eq!(r.state_of(3).times_completed, 1);

    // Wrong weapon skill fails type 0.
    k.weapon_skill = 34;
    r.on_kill(&k);
    assert_eq!(r.state_of(1).progress, 1);

    // Hits: crit on head of victim 30, cripple right arm, knockdown; non-player ignored.
    let h = ChallengeHitEvent { by_player: 0, victim_is_player: 0, hit_kind: CHAL_HIT_CRIT, body_part: 1, weapon_skill: 41, weapon_anim: 5, pad: 0, victim_ref: 30, victim_base: 31, weapon_form: 200, damage: 4.6 };
    r.on_hit(&h);
    assert_eq!(r.state_of(4).times_completed, 0);
    assert_eq!(r.state_of(12).progress, 0);

    let h_ok = ChallengeHitEvent { by_player: 1, ..h };
    r.on_hit(&h_ok);
    assert_eq!(r.state_of(4).times_completed, 1);
    assert_eq!(r.state_of(12).progress, 4);
    assert_eq!(r.state_of(12).frac_milli, 600);
    // Second hit adds 5.5 -> total 10.1 -> completes threshold 10!
    r.on_hit(&ChallengeHitEvent { damage: 5.5, hit_kind: CHAL_HIT_DAMAGE, ..h_ok });
    assert_eq!(r.state_of(12).times_completed, 1);

    r.on_hit(&ChallengeHitEvent { hit_kind: CHAL_HIT_CRIPPLE, body_part: 4, damage: 1.0, ..h_ok });
    assert_eq!(r.state_of(5).times_completed, 1);
    r.on_hit(&ChallengeHitEvent { hit_kind: CHAL_HIT_KNOCKDOWN, body_part: 2, damage: 0.0, ..h_ok });
    assert_eq!(r.state_of(6).times_completed, 1);

    // Discover marker by SNAM and XNAM list.
    r.on_discover(40);
    r.on_discover(300);
    assert_eq!(r.state_of(7).times_completed, 1);
    assert_eq!(r.state_of(8).times_completed, 1);

    // Use item / list (non-player ignored).
    r.on_use_item(50, false);
    assert_eq!(r.state_of(9).times_completed, 0);
    r.on_use_item(50, true);
    r.on_use_item(400, true);
    assert_eq!(r.state_of(9).times_completed, 1);
    assert_eq!(r.state_of(13).times_completed, 1);

    // Acquire item / list (non-player ignored).
    r.on_acquire_item(60, 5, false);
    assert_eq!(r.state_of(10).progress, 0);
    r.on_acquire_item(60, 3, true);
    r.on_acquire_item(500, 2, true);
    assert_eq!(r.state_of(10).times_completed, 1);
    assert_eq!(r.state_of(14).times_completed, 1);

    // Misc stat, craft ingredient, scripted.
    r.on_misc_stat(4, 2);
    assert_eq!(r.state_of(15).times_completed, 1);
    r.on_craft(70, 2);
    assert_eq!(r.state_of(16).times_completed, 1);
    assert!(r.on_scripted(17));
    assert_eq!(r.state_of(17).times_completed, 1);
    assert_eq!(r.state_of(11).times_completed, 0, "type 7 is unused no-op");
}

/// 63.2: threshold 0->1, Start Disabled / ChallengeLocked / Unlock, recurring & RemoveRecurring, excess dropped, stat 27 guard.
#[test]
fn challenges_locking_recurrence_and_stat27() {
    let defs = vec![
        ChallengeDef { flags: CHAL_START_DISABLED, ..def(1, CHAL_SCRIPTED, 0) }, // threshold 0 -> 1
        ChallengeDef { flags: CHAL_RECURRING, ..def(2, CHAL_SCRIPTED, 2) },
        ChallengeDef { value1: CHALLENGE_STAT_COMPLETED, flags: CHAL_RECURRING, ..def(3, CHAL_MISC_STAT, 0) }, // threshold 0 + recurring
    ];
    let mut r = Runner::new(defs, &[]);

    let idx1 = r.defs.iter().position(|d| d.form == 1).unwrap();
    assert!(ch::is_locked(&r.defs[idx1], &r.states[idx1]));
    assert!(!r.on_scripted(1), "locked challenge ignores progress");
    assert!(r.unlock(1));
    assert!(!ch::is_locked(&r.defs[idx1], &r.states[idx1]));
    assert!(r.on_scripted(1));
    assert_eq!(r.state_of(1).times_completed, 1, "threshold 0 completes at 1");
    assert_eq!(r.state_of(1).progress, 1);
    // Stat 27 incremented once by challenge 1 completing -> completed recurring threshold-0 challenge 3 ONCE without infinite recursion!
    assert_eq!(r.state_of(3).times_completed, 1);
    // Rewards drain in deterministic table order (type 11 stat-27 before type 13 scripted).
    assert_eq!(r.pop_reward(true).unwrap().challenge, 3);
    assert_eq!(r.pop_reward(true).unwrap().challenge, 1);
    assert!(r.pop_reward(true).is_none());

    // Non-recurring ignores further progress.
    assert!(!r.on_scripted(1));
    assert_eq!(r.state_of(1).times_completed, 1);

    // Recurring resets to 0 on completion, then stops once remove_recurring is called (e.g. by the reward script).
    assert!(r.on_scripted(2));
    assert_eq!(r.state_of(2).progress, 1);
    assert!(r.on_scripted(2));
    assert_eq!(r.state_of(2).times_completed, 1);
    assert_eq!(r.state_of(2).progress, 0);
    assert!(r.remove_recurring(2));
    assert_ne!(r.state_of(2).state_flags & CHAL_STATE_NO_RECURRING, 0);
    assert!(!r.on_scripted(2), "no longer recurring after remove_recurring");
    assert_eq!(r.state_of(2).times_completed, 1);
}

/// 63.3: progress notices coalesce, combat suppresses progress notices and throttles completions to 2,500 ms.
#[test]
fn challenges_notices_and_combat_throttle() {
    let defs = vec![
        ChallengeDef { interval: 2, ..def(1, CHAL_SCRIPTED, 10) },
        def(2, CHAL_SCRIPTED, 1),
        def(3, CHAL_SCRIPTED, 1),
    ];
    let mut r = Runner::new(defs, &[]);

    // Two progress notices for challenge 1 coalesce into one with latest progress.
    for _ in 0..4 {
        r.on_scripted(1);
    }
    let n = r.pop_notice(false, 100).expect("progress notice expected");
    assert_eq!(n.kind, CHAL_NOTICE_PROGRESS);
    assert_eq!(n.progress, 4);
    assert!(r.pop_notice(false, 100).is_none(), "duplicate progress notice must coalesce");

    // In combat: progress notice is suppressed; completions throttle at 2,500 ms.
    r.on_scripted(1);
    r.on_scripted(1); // progress 6 -> queues progress notice
    r.on_scripted(2); // completes
    r.on_scripted(3); // completes

    let c1 = r.pop_notice(true, 1000).expect("first completion allowed in combat");
    assert_eq!(c1.kind, CHAL_NOTICE_COMPLETED);
    assert_eq!(c1.form, 2);
    assert!(r.pop_notice(true, 1000 + CHALLENGE_COMBAT_COOLDOWN_MS - 1).is_none(), "second completion throttled inside cooldown");
    let c2 = r.pop_notice(true, 1000 + CHALLENGE_COMBAT_COOLDOWN_MS).expect("second completion allowed after cooldown");
    assert_eq!(c2.kind, CHAL_NOTICE_COMPLETED);
    assert_eq!(c2.form, 3);
    assert!(r.pop_notice(true, 9999).is_none(), "progress notice suppressed in combat");

    // Repeated progress then completion for the same challenge leaves at most one notice with the newest value after combat.
    r.on_scripted(1);
    r.on_scripted(1); // progress 8 -> progress notice
    r.on_scripted(1);
    r.on_scripted(1); // progress 10 -> completes, replaces progress notice
    let after = r.pop_notice(false, 10000).expect("newest notice after combat");
    assert_eq!(after.form, 1);
    assert_eq!(after.kind, CHAL_NOTICE_COMPLETED);
    assert_eq!(after.progress, 10);
    assert!(r.pop_notice(false, 10000).is_none(), "at most one notice per challenge after combat");
}

/// 63.4: deferred rewards queue without running inside hit/kill and drain only while alive.
#[test]
fn challenges_deferred_rewards_single_delivery() {
    let defs = vec![ChallengeDef { flags: CHAL_RECURRING, ..def(1, CHAL_SCRIPTED, 1) }];
    let mut r = Runner::new(defs, &[]);
    r.on_scripted(1);
    r.on_scripted(1);
    assert_eq!(r.state_of(1).pending_rewards, 2);

    assert!(r.pop_reward(false).is_none(), "dead player must not receive deferred reward");
    assert_eq!(r.state_of(1).pending_rewards, 2);

    let r1 = r.pop_reward(true).expect("first reward");
    assert_eq!(r1.challenge, 1);
    assert_eq!(r1.reward_script, 1001);
    let r2 = r.pop_reward(true).expect("second reward");
    assert_eq!(r2.challenge, 1);
    assert!(r.pop_reward(true).is_none(), "no third reward");
    assert_eq!(r.state_of(1).pending_rewards, 0);
}

/// 63.5: saturation at UINT32_MAX / UINT16_MAX / UINT8_MAX and NaN/Inf/negative damage ignored.
#[test]
fn challenges_saturation_and_finite_damage() {
    let defs = vec![
        ChallengeDef { flags: CHAL_RECURRING, ..def(1, CHAL_ACQUIRE_ITEM, u32::MAX) },
        ChallengeDef { flags: CHAL_RECURRING, ..def(2, CHAL_SCRIPTED, 1) },
        ChallengeDef { value1: 0, ..def(3, CHAL_DO_DAMAGE, 100) },
    ];
    let mut r = Runner::new(defs, &[]);
    let i1 = r.defs.iter().position(|d| d.form == 1).unwrap();
    let i2 = r.defs.iter().position(|d| d.form == 2).unwrap();
    r.states[i1].progress = u32::MAX - 5;
    r.on_acquire_item(0, 100, true);
    assert_eq!(r.state_of(1).times_completed, 1);

    r.states[i2].times_completed = u16::MAX;
    r.states[i2].pending_rewards = u8::MAX;
    r.on_scripted(2);
    assert_eq!(r.state_of(2).times_completed, u16::MAX);
    assert_eq!(r.state_of(2).pending_rewards, u8::MAX);

    for bad in [-50.0f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        r.on_hit(&ChallengeHitEvent { by_player: 1, victim_is_player: 0, hit_kind: CHAL_HIT_DAMAGE, body_part: 1, weapon_skill: 41, weapon_anim: 5, pad: 0, victim_ref: 1, victim_base: 1, weapon_form: 1, damage: bad });
    }
    assert_eq!(r.state_of(3).progress, 0);
    assert_eq!(r.state_of(3).frac_milli, 0);
}

/// 63.6: unsorted tables are refused, kill inspects only buckets 0..=2, and 5,000 random deeds match plain Rust oracle.
#[test]
fn challenges_bucket_lookup_and_oracle_five_thousand_deeds() {
    // Unsorted table refused.
    let bad = [def(1, CHAL_SCRIPTED, 1), def(2, CHAL_KILL_FORM, 1)];
    let bad_b = ch::build_buckets(&bad);
    assert!(!ch::table_valid(&bad, &bad_b));

    // 105 challenges spread across types: one kill must inspect ONLY types 0..=2 (not all 105).
    let mut defs = Vec::new();
    for i in 0..105u16 {
        let kind = match i {
            0..=14 => CHAL_KILL_LIST,
            15..=17 => CHAL_KILL_FORM,
            18..=21 => CHAL_KILL_CATEGORY,
            22..=39 => CHAL_HIT_ENEMY,
            40..=47 => CHAL_DISCOVER_MARKER,
            48..=50 => CHAL_USE_ITEM,
            51..=70 => CHAL_DO_DAMAGE,
            71..=90 => CHAL_MISC_STAT,
            _ => CHAL_SCRIPTED,
        };
        let mut d = def(i + 1, kind, 5 + u32::from(i % 7));
        d.flags = if i % 3 == 0 { CHAL_RECURRING } else { 0 };
        if kind == CHAL_KILL_CATEGORY {
            d.value2 = (i % 7) + 1;
        }
        if kind == CHAL_MISC_STAT {
            d.value1 = i % 10;
        }
        if kind == CHAL_DO_DAMAGE {
            d.value1 = (i % 6) + 1;
        }
        if kind == CHAL_KILL_FORM {
            d.form1 = 50 + (i % 3);
        }
        defs.push(d);
    }
    let mut r = Runner::new(defs.clone(), &[]);
    assert!(ch::table_valid(&r.defs, &r.buckets));
    r.inspected = 0;
    r.on_kill(&ChallengeKillEvent { by_player: 1, victim_is_player: 0, creature_type: 2, weapon_anim: CHALLENGE_NO_ANIM, weapon_skill: 41, victim_ref: 50, victim_base: 50, weapon_form: 0 });
    assert_eq!(r.inspected, 22, "kill must inspect only buckets 0..=2 (22 entries), not all 105");
    r.states.fill(ChallengeState::default());

    // 5,000 random deeds compared against plain full-scan Rust oracle.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0
        }
    }
    let mut rng = Rng(0x63_06_2027);
    let mut oracle_states = vec![ChallengeState::default(); r.defs.len()];
    let advance = |d: &ChallengeDef, s: &mut ChallengeState, amount: u32| {
        if amount == 0 || (d.flags & CHAL_START_DISABLED != 0 && s.state_flags & 1 == 0) {
            return;
        }
        let thr = if d.threshold == 0 { 1 } else { d.threshold };
        let recur = d.flags & CHAL_RECURRING != 0 && s.state_flags & CHAL_STATE_NO_RECURRING == 0;
        if s.state_flags & CHAL_STATE_COMPLETED != 0 && !recur {
            return;
        }
        let next = s.progress.saturating_add(amount);
        if next >= thr {
            s.times_completed = s.times_completed.saturating_add(1);
            s.pending_rewards = s.pending_rewards.saturating_add(1);
            s.state_flags |= CHAL_STATE_COMPLETED;
            s.progress = if recur { 0 } else { thr };
            s.frac_milli = 0;
        } else {
            s.progress = next;
        }
    };

    for _ in 0..5_000 {
        match rng.next() % 4 {
            0 => {
                let ctype = (rng.next() % 8) as u8;
                let v = 50 + (rng.next() % 5) as u16;
                let by_p = (rng.next() % 5 != 0) as u8;
                let ev = ChallengeKillEvent { by_player: by_p, victim_is_player: 0, creature_type: if ctype == 7 { CHALLENGE_NO_CREATURE } else { ctype }, weapon_anim: 0, weapon_skill: 41, victim_ref: v, victim_base: v, weapon_form: 0 };
                r.on_kill(&ev);
                if by_p != 0 {
                    for (d, s) in r.defs.iter().zip(oracle_states.iter_mut()) {
                        let m = match d.kind {
                            CHAL_KILL_FORM => d.form1 == v,
                            CHAL_KILL_CATEGORY => ev.creature_type != CHALLENGE_NO_CREATURE && d.value2 == u16::from(ev.creature_type) + 1,
                            _ => false,
                        };
                        if m { advance(d, s, 1); }
                    }
                }
            }
            1 => {
                let bp = (rng.next() % 7) as u8;
                let dmg_int = (rng.next() % 10) as u32;
                let ev = ChallengeHitEvent { by_player: 1, victim_is_player: 0, hit_kind: CHAL_HIT_DAMAGE, body_part: bp, weapon_skill: 41, weapon_anim: 0, pad: 0, victim_ref: 1, victim_base: 1, weapon_form: 0, damage: dmg_int as f32 };
                r.on_hit(&ev);
                for (d, s) in r.defs.iter().zip(oracle_states.iter_mut()) {
                    if d.kind == CHAL_HIT_ENEMY && d.value2 == u16::from(ev.hit_kind) && (d.value1 == 0 || d.value1 == u16::from(bp)) {
                        advance(d, s, 1);
                    } else if dmg_int > 0 && d.kind == CHAL_DO_DAMAGE && (d.value1 == 0 || d.value1 == u16::from(bp)) {
                        advance(d, s, dmg_int);
                    }
                }
            }
            2 => {
                let code = (rng.next() % 12) as u16;
                let amt = 1 + (rng.next() % 3) as u32;
                r.on_misc_stat(code, amt);
                for (d, s) in r.defs.iter().zip(oracle_states.iter_mut()) {
                    if d.kind == CHAL_MISC_STAT && d.value1 == code {
                        advance(d, s, amt);
                    }
                }
            }
            _ => {
                let f = 1 + (rng.next() % r.defs.len() as u64) as u16;
                if r.on_scripted(f) {
                    if let Some((d, s)) = r.defs.iter().zip(oracle_states.iter_mut()).find(|(d, _)| d.form == f && d.kind == CHAL_SCRIPTED) {
                        advance(d, s, 1);
                    }
                }
            }
        }
    }

    for (i, (got, exp)) in r.states.iter().zip(oracle_states.iter()).enumerate() {
        assert_eq!(got.progress, exp.progress, "challenge idx {i} form {}", r.defs[i].form);
        assert_eq!(got.times_completed, exp.times_completed, "challenge idx {i} completions");
        assert_eq!(got.pending_rewards, exp.pending_rewards, "challenge idx {i} pending");
        assert_eq!(got.state_flags, exp.state_flags, "challenge idx {i} flags");
    }
}

/// 63.2, 63.3, 63.4: regressions for PR #28 review items (completion notice kept, iterative stat-27 cascade, reward numbering).
#[test]
fn challenges_pr28_regressions() {
    // 1. Recurring challenge (threshold 3, interval 1), 4 steps in combat: completion notice must survive step 4.
    let mut r1 = Runner::new(
        vec![ChallengeDef { interval: 1, flags: CHAL_RECURRING, ..def(10, CHAL_SCRIPTED, 3) }],
        &[],
    );
    for _ in 0..4 {
        r1.on_scripted(10);
    }
    let n = r1.pop_notice(true, 1000).expect("completion notice must survive progress in combat");
    assert_eq!(n.form, 10);
    assert_eq!(n.kind, CHAL_NOTICE_COMPLETED);
    assert_eq!(n.progress, 3);
    assert!(r1.pop_notice(false, 5000).is_none(), "no stale progress notice should replace completion");

    // 2. Stat-27 cascade without depth==0 cutoff: A, B normal; C2 (stat 27, thr 2); C3 (stat 27, thr 3).
    let defs = vec![
        def(1, CHAL_SCRIPTED, 1),
        def(2, CHAL_SCRIPTED, 1),
        ChallengeDef { value1: 27, ..def(3, CHAL_MISC_STAT, 2) },
        ChallengeDef { value1: 27, ..def(4, CHAL_MISC_STAT, 3) },
    ];
    let mut r2 = Runner::new(defs, &[]);
    r2.on_scripted(1);
    r2.on_scripted(2);
    let idx_c2 = r2.defs.iter().position(|d| d.form == 3).unwrap();
    let idx_c3 = r2.defs.iter().position(|d| d.form == 4).unwrap();
    assert_eq!(r2.states[idx_c2].times_completed, 1, "C2 must complete on 2nd completion");
    assert_eq!(r2.states[idx_c3].times_completed, 1, "C3 must complete from C2's cascade");
    assert_eq!(r2.states[idx_c3].progress, 3, "stat-27 counter must reach 3, not stop at 2");

    // 3. Reward numbering: two pending rewards drain as 1st then 2nd (no duplicate 'second time').
    let mut r3 = Runner::new(
        vec![ChallengeDef { flags: CHAL_RECURRING, reward_script: 99, ..def(5, CHAL_SCRIPTED, 1) }],
        &[],
    );
    r3.on_scripted(5);
    r3.on_scripted(5);
    let first = r3.pop_reward(true).expect("first reward");
    let second = r3.pop_reward(true).expect("second reward");
    assert_eq!(first.times_completed, 1, "first reward must be numbered 1");
    assert_eq!(second.times_completed, 2, "second reward must be numbered 2");
    assert!(r3.pop_reward(true).is_none());
}

/// 63.4: exhaustive enumeration of small event/save/load/death sequences verifies reward exactness, numbering, completion notices, and stat-27 count.
#[test]
fn challenges_exhaustive_small_cases_rewards_and_saves() {
    #[derive(Clone)]
    struct Snap {
        states: Vec<ChallengeState>,
        notices: [playcheck::challenges::ChallengeNotice; 8],
        notice_count: u8,
        given: [u32; 3],
        told: [u32; 3],
        last_num: [u16; 3],
        in_combat: bool,
        now_ms: u32,
        last_combat_ms: u32,
        has_last_combat: u8,
    }

    fn snap_of(r: &Runner, given: [u32; 3], told: [u32; 3], last_num: [u16; 3], in_combat: bool, now_ms: u32) -> Snap {
        Snap {
            states: r.states.clone(),
            notices: r.notices,
            notice_count: r.notice_count,
            given,
            told,
            last_num,
            in_combat,
            now_ms,
            last_combat_ms: r.last_combat_ms,
            has_last_combat: r.has_last_combat,
        }
    }

    fn restore(r: &mut Runner, s: &Snap) {
        r.states.clone_from(&s.states);
        r.notices = s.notices;
        r.notice_count = s.notice_count;
        r.last_combat_ms = s.last_combat_ms;
        r.has_last_combat = s.has_last_combat;
    }

    fn dfs(r: &mut Runner, given: [u32; 3], told: [u32; 3], last_num: [u16; 3], saved: Option<&Snap>, in_combat: bool, now_ms: u32, depth: u32, visited: &mut u32) {
        *visited += 1;
        let idx_c1 = r.defs.iter().position(|d| d.form == 1).unwrap();
        let idx_c2 = r.defs.iter().position(|d| d.form == 2).unwrap();
        let idx_stat = r.defs.iter().position(|d| d.form == 3).unwrap();
        let total_done_non_stat = u32::from(r.states[idx_c1].times_completed) + u32::from(r.states[idx_c2].times_completed);

        for i in 0..r.defs.len() {
            let form_idx = usize::from(r.defs[i].form - 1);
            let s = &r.states[i];
            assert_eq!(given[form_idx] + u32::from(s.pending_rewards), u32::from(s.times_completed), "reward mismatch for form {}", r.defs[i].form);
            assert_eq!(u32::from(last_num[form_idx]), given[form_idx], "reward numbering gap/dup for form {}", r.defs[i].form);
            let has_queued_complete = r.notices[..usize::from(r.notice_count)].iter().any(|n| n.form == r.defs[i].form && n.kind == CHAL_NOTICE_COMPLETED);
            assert!(
                s.times_completed == 0 || told[form_idx] > 0 || has_queued_complete,
                "completion vanished without notice for form {} at depth {depth}",
                r.defs[i].form
            );
            if r.defs[i].form == 1 {
                assert!(s.times_completed <= 1, "non-recurring completed twice");
            }
        }
        assert_eq!(r.states[idx_stat].progress, total_done_non_stat.min(5), "stat-27 counter drifted from completions");
        assert!(r.pop_reward(false).is_none(), "dead player must never drain a reward");
        if depth == 0 {
            return;
        }
        let base = snap_of(r, given, told, last_num, in_combat, now_ms);
        // 0: Scripted(1), 1: Scripted(2), 2: PopReward, 3: PopNotice, 4: Save, 5: DieAndLoad
        for op in 0..6 {
            restore(r, &base);
            match op {
                0 => {
                    r.on_scripted(1);
                    dfs(r, given, told, last_num, saved, in_combat, now_ms + 3000, depth - 1, visited);
                }
                1 => {
                    r.on_scripted(2);
                    dfs(r, given, told, last_num, saved, in_combat, now_ms + 3000, depth - 1, visited);
                }
                2 => {
                    let mut g = given;
                    let mut ln = last_num;
                    if let Some(rw) = r.pop_reward(true) {
                        let fi = usize::from(rw.challenge - 1);
                        assert_eq!(rw.times_completed, ln[fi] + 1, "reward numbered out of order");
                        ln[fi] = rw.times_completed;
                        g[fi] += 1;
                    }
                    dfs(r, g, told, ln, saved, in_combat, now_ms, depth - 1, visited);
                }
                3 => {
                    let mut t = told;
                    if let Some(n) = r.pop_notice(in_combat, now_ms) {
                        if n.kind == CHAL_NOTICE_COMPLETED {
                            t[usize::from(n.form - 1)] += 1;
                        }
                    }
                    dfs(r, given, t, last_num, saved, in_combat, now_ms + 3000, depth - 1, visited);
                }
                4 => {
                    let snap = snap_of(r, given, told, last_num, in_combat, now_ms);
                    dfs(r, given, told, last_num, Some(&snap), in_combat, now_ms, depth - 1, visited);
                }
                _ => {
                    if let Some(snap) = saved {
                        restore(r, snap);
                        dfs(r, snap.given, snap.told, snap.last_num, saved, snap.in_combat, snap.now_ms, depth - 1, visited);
                    }
                }
            }
        }
        restore(r, &base);
    }

    let defs = vec![
        def(1, CHAL_SCRIPTED, 2),
        ChallengeDef { interval: 1, flags: CHAL_RECURRING, ..def(2, CHAL_SCRIPTED, 2) },
        ChallengeDef { value1: 27, ..def(3, CHAL_MISC_STAT, 5) },
    ];
    let mut r = Runner::new(defs, &[]);
    let mut visited = 0u32;
    dfs(&mut r, [0; 3], [0; 3], [0; 3], None, true, 3000, 5, &mut visited);
    assert!(visited > 1_000, "expected exhaustive small-case search, visited {visited}");
}
