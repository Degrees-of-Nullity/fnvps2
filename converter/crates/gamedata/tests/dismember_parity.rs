//! 10,000-kill parity check between `fnv_combat::dismember` and `runtime/play/sever.cpp` (`sever_chances`/`sever_decide`, law 21.31).

use fnv_combat::data::BodyPart;
use fnv_combat::dismember::{chances, decide, Blow, Fate, OnHit, Settings};
use playcheck::sever::{
    self, SeverOutcome, ON_HIT_DISMEMBER, ON_HIT_EXPLODE, ON_HIT_NEITHER, ON_HIT_NORMAL, SEVER_BLOW_BLOODY_MESS,
    SEVER_BLOW_CORPSE, SEVER_BLOW_CRIPPLED, SEVER_BLOW_SOLE_PART, SEVER_HEAD, SEVER_L_ARM, SEVER_L_LEG,
    SEVER_PART_ABSOLUTE, SEVER_PART_EXPLODABLE, SEVER_PART_SEVERABLE, SEVER_R_ARM, SEVER_R_LEG, SEVER_TORSO,
};

fn next_u64(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *seed
}

#[test]
fn ten_thousand_kills_match_nvforever_dismember() {
    let settings = Settings::default();
    let mut seed = 0x5E7E_2026_1226_0102u64;
    let parts = [
        (SEVER_TORSO, "Torso"),
        (SEVER_HEAD, "Head 1"),
        (SEVER_L_ARM, "Left Arm 1"),
        (SEVER_R_ARM, "Right Arm 1"),
        (SEVER_L_LEG, "Left Leg 1"),
        (SEVER_R_LEG, "Right Leg 1"),
    ];
    let on_hits = [
        (ON_HIT_NORMAL, OnHit::Normal),
        (ON_HIT_DISMEMBER, OnHit::DismemberOnly),
        (ON_HIT_EXPLODE, OnHit::ExplodeOnly),
        (ON_HIT_NEITHER, OnHit::Neither),
    ];

    for i in 0..10_000usize {
        let (sp, ptype) = parts[(next_u64(&mut seed) >> 32) as usize % parts.len()];
        let (soh, oh) = on_hits[(next_u64(&mut seed) >> 32) as usize % on_hits.len()];
        let severable = (next_u64(&mut seed) & (1 << 32)) != 0;
        let explodable = (next_u64(&mut seed) & (1 << 32)) != 0;
        let absolute = (next_u64(&mut seed) & (1 << 32)) != 0;
        let corpse = (next_u64(&mut seed) & (1 << 32)) != 0;
        let crippled = (next_u64(&mut seed) & (1 << 32)) != 0;
        let bloody_mess = (next_u64(&mut seed) & (1 << 32)) != 0;
        let sole_part = (next_u64(&mut seed) & (1 << 32)) != 0;
        let explode_pct = ((next_u64(&mut seed) >> 32) % 101) as u8;
        let overkill = ((next_u64(&mut seed) >> 32) % 500) as f32;
        let roll = ((next_u64(&mut seed) >> 40) as f32) / 16_777_216.0;

        let mut flags = Vec::new();
        let mut pflags = 0u8;
        if severable {
            flags.push("Severable".to_string());
            pflags |= SEVER_PART_SEVERABLE;
        }
        if explodable {
            flags.push("Explodable".to_string());
            pflags |= SEVER_PART_EXPLODABLE;
        }
        if absolute {
            flags.push("To Hit Chance - Absolute".to_string());
            pflags |= SEVER_PART_ABSOLUTE;
        }
        let mut bflags = 0u8;
        if corpse {
            bflags |= SEVER_BLOW_CORPSE;
        }
        if crippled {
            bflags |= SEVER_BLOW_CRIPPLED;
        }
        if bloody_mess {
            bflags |= SEVER_BLOW_BLOODY_MESS;
        }
        if sole_part {
            bflags |= SEVER_BLOW_SOLE_PART;
        }

        let bp = BodyPart {
            part_type: Some(ptype.to_string()),
            flags,
            health_percent: 20,
            explodable_chance_percent: u32::from(explode_pct),
            ..BodyPart::default()
        };
        let blow = Blow {
            on_hit: oh,
            corpse,
            crippled,
            overkill,
            max_health: 100.0,
            bloody_mess,
            sole_part,
        };

        let (nv_e, nv_s) = chances(&bp, &blow, &settings);
        let (our_e, our_s) = sever::chances(sp, soh, bflags, pflags, explode_pct);
        assert!(
            (nv_e - our_e).abs() < 1e-4 && (nv_s - our_s).abs() < 1e-4,
            "case {i}: part={ptype} oh={oh:?} pflags={pflags:#x} bflags={bflags:#x} exp={explode_pct}: nv=({nv_e},{nv_s}) ours=({our_e},{our_s})"
        );

        let nv_out = match decide(&bp, &blow, &settings, roll) {
            None => SeverOutcome::None,
            Some(Fate::Sever) => SeverOutcome::Cut,
            Some(Fate::Explode) => SeverOutcome::Burst,
        };
        let our_out = sever::decide(sp, soh, bflags, pflags, explode_pct, roll);
        assert_eq!(
            nv_out, our_out,
            "case {i}: roll={roll} part={ptype} oh={oh:?} pflags={pflags:#x} bflags={bflags:#x} exp={explode_pct}: nv={nv_out:?} ours={our_out:?}"
        );
    }
}
