//! What is eaten, drunk and injected.

use fnv_game::aid::{grows, value_change, ChangeKind};
use fnv_game::cond::Condition;
use fnv_game::data::{EffectItem, GameData, MagicEffectDef};
use fnv_script::ir::{Arg, Program, Stmt};
use fnv_sim::FormId;
use std::collections::HashMap;
use story::{Dose, DOSE_COUNTS, DOSE_FIXED, DOSE_LENT, DOSE_LIMBS, DOSE_TAKES};

type Magic = HashMap<FormId, MagicEffectDef>;

/// The effect by which the records count how often something was taken; no master has it.
pub(super) const COUNTER: FormId = FormId(0x14f);

/// What is missing to who has this habit: each part of its spell that is lent, for as long as they have it.
pub(super) fn missing<'a>(magic: &Magic, effects: &'a [EffectItem]) -> Vec<(Dose, &'a [Condition])> {
    let one = |e: &'a EffectItem| {
        let c = value_change(magic.get(&e.effect)?, e, 1.0, true).filter(|c| c.kind == ChangeKind::Modifier && c.amount != 0.0 && !grows(c.code))?;
        let how = DOSE_LENT | DOSE_FIXED | if c.amount < 0.0 { DOSE_TAKES } else { 0 };
        Some((Dose { amount: e.magnitude.min(0xffff) as u16, seconds: 0xffff, value: c.code.try_into().ok()?, how, ..Default::default() }, &e.conditions[..]))
    };
    effects.iter().filter_map(one).collect()
}

/// How much each limb of who takes it gets from a script that does nothing but give it back to all six; the doctor's bag has one.
fn mends(p: &Program) -> Option<u16> {
    const RESTORE: u16 = 0x1182; // RestoreActorValue
    let (mut limbs, mut least, mut other) = ([false; 6], f64::MAX, false);
    p.walk(&mut |s| {
        let Stmt::Call { call } = s else { return other |= !matches!(s, Stmt::Return) };
        match (call.opcode, call.on, &call.args[..]) {
            (RESTORE, None, [Arg::Enum(v @ 25..=30), n]) => {
                let n = match n {
                    Arg::Int(n) | Arg::Int32(n) => f64::from(*n),
                    Arg::Float(n) => *n,
                    _ => return other = true,
                };
                (limbs[usize::from(v - 25)], least) = (true, least.min(n));
            }
            _ => other = true,
        }
    });
    (!other && limbs == [true; 6] && least >= 1.0).then_some(least.min(65535.0) as u16)
}
/// The same of an effect of the player's game.
pub(super) fn mended(data: &GameData, effect: &MagicEffectDef) -> Option<u16> {
    mends(&data.unit(*data.scripts.get(&effect.script.filter(|_| effect.archetype == 1)?)?).program)
}

/// The parts of an aid that change a value of who takes it, with their conditions; `Dose::condition` is left open. `mended`: what an effect's script gives back
/// to each limb. Radiation, hunger, thirst and sleep are left out: nothing in the engine asks for them.
pub(super) fn doses<'a>(magic: &Magic, effects: &'a [EffectItem], mended: impl Fn(&MagicEffectDef) -> Option<u16>) -> Vec<(Dose, &'a [Condition])> {
    let one = |e: &'a EffectItem| {
        if e.effect == COUNTER {
            let (amount, seconds) = (e.magnitude.min(0xffff) as u16, e.duration.clamp(1, 0xffff) as u16); // 18 hours of play instead of 30
            return Some((Dose { amount, seconds, how: DOSE_COUNTS | DOSE_FIXED, ..Default::default() }, &e.conditions[..]));
        }
        let magic = magic.get(&e.effect)?;
        if let Some(amount) = mended(magic) {
            return Some((Dose { amount, value: 25, how: DOSE_LIMBS | DOSE_FIXED, ..Default::default() }, &e.conditions[..]));
        }
        let c = value_change(magic, e, 1.0, false).filter(|c| !grows(c.code))?;
        let lent = c.kind == ChangeKind::Modifier;
        if lent && e.duration == 0 {
            return None; // given back before anybody could see it
        }
        let how = [
            (lent, DOSE_LENT),
            (magic.has(MagicEffectDef::DETRIMENTAL), DOSE_TAKES),
            (magic.has(MagicEffectDef::HOSTILE) || magic.has(MagicEffectDef::DETRIMENTAL), DOSE_FIXED),
            (c.parts, DOSE_LIMBS),
        ];
        let how = how.into_iter().filter(|h| h.0).fold(0, |all, h| all | h.1);
        let (amount, seconds) = (e.magnitude.min(0xffff) as u16, e.duration.min(0xffff) as u16);
        Some((Dose { amount, seconds, value: c.code.try_into().ok()?, how, ..Default::default() }, &e.conditions[..]))
    };
    effects.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_esm::raw::{write_subrecords, Subrecord};
    use fnv_game::data::IngestibleDef;
    use fnv_game::functions::{actor_value, actor_value_capped, add_actor_value_damage, Ctx};
    use fnv_script::vm::{ArgValue, Value};
    use fnv_game::{GameData, GameConfig};
    use fnv_sim::{FormStore, RefTable, SimConfig, World};
    use rand_chacha::rand_core::{RngCore, SeedableRng};
    use story::small::{id, small};
    use story::{Item, Kind, Op, Perk, Piece, NO_INSTANCE};
    use storycheck::Play;

    const HEALTH: u16 = 16;
    const LENT: u32 = MagicEffectDef::RECOVER;
    const HARMS: u32 = MagicEffectDef::DETRIMENTAL;
    const HOSTILE: u32 = MagicEffectDef::HOSTILE;

    /// The records of a game of our own that NVForever reads as it reads the player's: no word of the original's.
    fn record(sig: &[u8; 4], id: u32, parts: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let parts: Vec<Subrecord> = parts.iter().map(|(sig, data)| Subrecord { sig: **sig, data: data.clone(), extended: false }).collect();
        let all = write_subrecords(&parts);
        [&sig[..], &(all.len() as u32).to_le_bytes(), &[0; 4], &id.to_le_bytes(), &[0; 4], &[15, 0, 0, 0], &all].concat()
    }
    fn group(sig: &[u8; 4], records: &[Vec<u8>]) -> Vec<u8> {
        let all = records.concat();
        [&b"GRUP"[..], &(24 + all.len() as u32).to_le_bytes(), sig, &[0; 12], &all].concat()
    }
    fn words(all: &[u32]) -> Vec<u8> {
        all.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// Every way in which an aid changes a value: archetype, flags, value.
    fn kinds() -> Vec<(u32, u32, i32)> {
        let mut all = vec![];
        for v in (5..=13).chain([16, 18, 21, 25, 31, 32]).chain(34..=45).chain([49, 50, 76]) {
            all.extend([0, LENT, HARMS, LENT | HARMS].map(|flags| (0, flags, v)));
        }
        for _ in 0..12 { // what most of them are
            all.extend([(0, 0, 16), (0, LENT, 16), (0, HARMS | HOSTILE, 16), (0, LENT, 5), (0, LENT, 7), (0, LENT | HARMS, 9)]);
        }
        all.extend([(34, 0, 16), (34, HARMS, 16), (34, HOSTILE, 16), (35, 0, -1), (12, LENT, 49), (11, LENT, 48), (1, 0, -1)]);
        all
    }
    const FIRST_EFFECT: u32 = 0x1000;
    const FIRST_AID: u32 = 3000;
    const PERK: u32 = 0x900;
    const NUMBERS: [&str; 4] = ["fMagicMedicineSkillBase", "fMagicMedicineSkillMult", "fMagicSurvivalSkillBase", "fMagicSurvivalSkillMult"];

    /// One part of an aid: which kind, how much, how long, and whether it asks for the perk (1) or for its lack (0).
    type Part = (usize, u32, u32, Option<u32>);
    /// Whoever takes it may come to need it: which spell says what is missing then, in percent how likely, and whether it counts how often instead.
    type Needs = Option<(u32, u32, bool)>;
    const FIRST_SPELL: u32 = 0x800;
    const SPELLS: u32 = 3;

    fn plugin(aids: &[(u8, Vec<Part>, Needs)], spells: &[Vec<Part>], numbers: [f32; 4]) -> Vec<u8> {
        let kinds = kinds();
        let name = |n: &str| [n.as_bytes(), &[0]].concat();
        let magic: Vec<_> = kinds.iter().enumerate().map(|(i, (archetype, flags, value))| {
            let data = [words(&[*flags, 0, 0, u32::MAX, u32::MAX, 0, 0]), 1f32.to_le_bytes().to_vec(), vec![0; 32], words(&[*archetype, *value as u32])].concat();
            record(b"MGEF", FIRST_EFFECT + i as u32, &[(b"EDID", name(&format!("Effect{i}"))), (b"DATA", data)])
        }).collect();
        let works = |all: &mut Vec<(&'static [u8; 4], Vec<u8>)>, parts: &[Part]| {
            for (kind, much, long, asks) in parts {
                all.push((b"EFID", words(&[FIRST_EFFECT + *kind as u32])));
                all.push((b"EFIT", words(&[*much, 0, *long, 0, kinds[*kind].2 as u32])));
                if let Some(has) = asks {
                    all.push((b"CTDA", [words(&[0]), (*has as f32).to_le_bytes().to_vec(), words(&[449, PERK, 0, 0, 0])].concat()));
                }
            }
        };
        let aids: Vec<_> = aids.iter().enumerate().map(|(i, (flags, parts, needs))| {
            let (spell, chance) = needs.map_or((0, 0.0), |(s, c, _)| (FIRST_SPELL + s, c as f32 / 100.0));
            let mut all = vec![(b"EDID", name(&format!("Aid{i}"))), (b"ETYP", vec![255; 4]), (b"DATA", vec![0; 4]), (b"ENIT", words(&[1, (*flags).into(), spell, chance.to_bits(), 0]))];
            works(&mut all, parts);
            if needs.is_some_and(|n| n.2) {
                all.push((b"EFID", words(&[COUNTER.0])));
                all.push((b"EFIT", words(&[30, 0, 90, 0, u32::MAX])));
            }
            record(b"ALCH", FIRST_AID + i as u32, &all)
        }).collect();
        let spells: Vec<_> = spells.iter().enumerate().map(|(i, parts)| {
            let mut all = vec![(b"EDID", name(&format!("Spell{i}"))), (b"SPIT", words(&[10, 0, 0, 0]))];
            works(&mut all, parts);
            record(b"SPEL", FIRST_SPELL + i as u32, &all)
        }).collect();
        let usual = [
            ("fAVDSkillPrimaryBonusMult", 2.0), ("fAVDSkillLuckBonusMult", 0.5), ("fAVDTagSkillBonus", 15.0), ("fAVDHealthEnduranceMult", 20.0), ("fAVDHealthLevelMult", 5.0),
            ("fAVDCarryWeightsBase", 150.0), ("fAVDCarryWeightMult", 10.0), ("fAVDActionPointsBase", 65.0), ("fAVDActionPointsMult", 3.0),
        ];
        let skills = ["Barter", "BigGuns", "EnergyWeapons", "Explosives", "Lockpick", "Medicine", "MeleeWeapons", "Repair", "Science", "SmallGuns", "Sneak", "Speech", "Survival", "Unarmed"];
        let settings: Vec<_> = usual.into_iter().map(|(n, v)| (n.to_string(), v)).chain(skills.map(|n| (format!("fAVDSkill{n}Base"), 2.0))).chain(NUMBERS.into_iter().zip(numbers).map(|(n, v)| (n.to_string(), v)))
            .enumerate().map(|(i, (n, v))| record(b"GMST", 0xa00 + i as u32, &[(b"EDID", name(&n)), (b"DATA", f32::to_le_bytes(v).to_vec())])).collect();
        let me = record(b"NPC_", 7, &[(b"EDID", name("Player")), (b"DATA", [&100i32.to_le_bytes()[..], &[5; 7]].concat())]);
        let perk = record(b"PERK", PERK, &[(b"EDID", name("Reads")), (b"DATA", vec![0, 1, 1, 1, 0])]);
        let head = record(b"TES4", 0, &[(b"HEDR", [1.34f32.to_le_bytes(), [0; 4], 0x800u32.to_le_bytes()].concat())]);
        [head, group(b"GMST", &settings), group(b"NPC_", &[me]), group(b"PERK", &[perk]), group(b"MGEF", &magic), group(b"SPEL", &spells), group(b"ALCH", &aids)].concat()
    }

    /// What the engine has no rule for of its own: only what was added to it is compared. (14 is not asked at all: there it follows luck.)
    const NO_RULE: [u16; 1] = [21];

    /// Has the player call a function there, as a script would.
    fn call(theirs: &mut fnv_game::Game, name: &str, values: &[Value]) {
        let opcode = theirs.data.table.by_name(name).unwrap();
        let ctx = Ctx { unit: "a test".into(), opcode, on: Some(FormId::PLAYER_REF), self_ref: None, action_ref: None, quest: None, inst: None, in_condition: false };
        theirs.call_function(&ctx, &values.iter().map(|v| ArgValue::Value(*v)).collect::<Vec<_>>());
    }

    /// 21.12, 21.14 and 21.16: ten thousand aids taken at any time, also twice and together, with waits between: after each of both every value of
    /// the player is what it is in NVForever's game.
    #[test]
    fn ten_thousand_aids_work_as_nvforevers() {
        let schemas = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../third_party/NVForever/schemas");
        let schema = fnv_esm::Schema::load_dir(schemas.join("fnv")).unwrap();
        let table = schemas.join("script/functions.json");
        let catalog = serde_json::from_str(&std::fs::read_to_string(&table).unwrap()).unwrap();
        let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(2112);
        let mut below = |n: u32| dice.next_u32() % n;
        let kinds = kinds();
        let player = FormId::PLAYER_REF;
        let (mut taken, mut waits, mut died, mut lent, mut seconds, mut pages, mut full, mut habit_steps) = (0, 0, 0, 0, 0, 0, 0, [0; 3]);
        while taken < 10_000 {
            let set = |n: u32| n as f32 / 10.0;
            let numbers = [set(below(20)), set(below(40)), set(below(20)), set(below(40))];
            let of = |archetype: u32, flags: u32, v: i32| kinds.iter().position(|k| *k == (archetype, flags, v)).unwrap();
            let spells: Vec<Vec<Part>> = (0..SPELLS).map(|_| (0..1 + below(3)).map(|_| {
                (of(0, LENT | HARMS, [5, 7, 9, 10, 36, 41][below(6) as usize]), 1 + below(4), 0, [None, None, Some(0), Some(1)][below(4) as usize])
            }).collect()).collect();
            let aids: Vec<(u8, Vec<Part>, Needs)> = (0..40).map(|_| {
                // Of these every part changes a value, whoever takes it: one there that waits for its condition, or does something else, holds back what is
                // missing as well, and here it is left out. No aid of the game that brings a habit has such a part and nothing else.
                let needs = (below(3) == 0).then(|| (below(SPELLS), below(60).saturating_sub(9), below(2) == 0));
                let parts = (0..1 + below(4)).map(|_| {
                    let long = if below(3) == 0 { 0 } else { 1 + below(60) };
                    (below(kinds.len() as u32) as usize, 1 + below(if long == 0 { 60 } else { 8 }), long, [None, None, None, Some(0), Some(1)][below(5) as usize])
                }).map(|(k, much, long, asks): Part| if needs.is_some() { (if kinds[k].2 < 0 { 0 } else { k }, much, long.max(1), None) } else { (k, much, long, asks) }).collect();
                ([0, IngestibleDef::FOOD, IngestibleDef::MEDICINE, 0][below(4) as usize], parts, needs)
            }).collect();
            let plugins = [fnv_esm::Plugin::parse(&plugin(&aids, &spells, numbers), "Ours.esm".into()).unwrap()];
            let order = fnv_esm::LoadOrder::new(&plugins).unwrap();
            let (forms, refs) = (FormStore::build(&order, &schema), RefTable::build(&order, &schema));
            let data = GameData::build(&order, &schema, fnv_script::FunctionTable::load(&table).unwrap(), &catalog, &refs);
            let mut theirs = fnv_game::Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());
            // The same in ours, made of the records that NVForever has read.
            let mut g = small();
            g.s.settings.aid = numbers;
            let perk = g.s.define(PERK, Kind::Perk, g.s.perks.len());
            g.s.perks.push(Perk { form: perk, ..Default::default() });
            let asks: Vec<u32> = (0..2).map(|has| g.s.place(&Piece::new().int(perk.into()).call("HasPerk", 1, false).int(has).op(Op::Eq))).collect();
            let add = |s: &mut story::Story, parts: Vec<(Dose, &[Condition])>| {
                for (dose, asked) in parts {
                    let condition = match asked { [] => 0, [c] => asks[usize::from(matches!(c.rhs, fnv_game::cond::Operand::Value(v) if v == 1.0))], _ => unreachable!() };
                    s.doses.push(Dose { condition, ..dose });
                }
            };
            let habits: Vec<u16> = (0..SPELLS).map(|i| {
                let (f, first_dose) = (FormId(FIRST_SPELL + i), g.s.doses.len() as u16);
                add(&mut g.s, missing(&data.magic_effects, &data.effect_items[&f]));
                let form = g.s.define(f.0, Kind::Habit, g.s.habits.len());
                let doses = (g.s.doses.len() - first_dose as usize) as u8;
                g.s.habits.push(story::Habit { form, first_dose, doses, ..Default::default() });
                form
            }).collect();
            let forms: Vec<u16> = (0..aids.len() as u32).map(|i| {
                let f = FormId(FIRST_AID + i);
                let first_dose = g.s.doses.len() as u16;
                add(&mut g.s, doses(&data.magic_effects, &data.effect_items[&f], |e| mended(&data, e)));
                let (habit, chance) = aids[i as usize].2.map_or((0, 0), |n| (n.0 as u8 + 1, n.1 as u8));
                let form = g.s.define(f.0, Kind::Item, g.s.items.len());
                let doses = (g.s.doses.len() - first_dose as usize) as u8;
                g.s.items.push(Item { form, kind: 3, first_dose, doses, habit, chance, aid: data.ingestibles[&f].flags >> 1 & 3, instance: NO_INSTANCE, ..Default::default() });
                form
            }).collect();
            let me = g.f(id::ME);
            let mut ours = Play::new(&g.s.bytes()).unwrap();
            ours.enter(g.f(id::HALL));
            let reads = below(2);
            ours.set_perk(perk, reads as i32);
            if reads == 1 { theirs.player.perks.insert(FormId(PERK), 1); }
            let special: [i32; 7] = std::array::from_fn(|_| 1 + below(10) as i32);
            (5..12).zip(special).for_each(|(v, to)| ours.set_value(me, v, to as f32));
            fnv_game::chargen::SpecialSheet::new(special).apply(&mut theirs);
            let base: Vec<[f64; 2]> = NO_RULE.map(|v| [ours.value(me, v.into()).into(), actor_value(&mut theirs, player, v).unwrap()]).to_vec();
            for step in 0..400 {
                let what = below(10);
                let before = format!("{} there, {} here; {:?}\n{:?}", actor_value(&mut theirs, player, HEALTH).unwrap(), ours.value(me, HEALTH.into()), theirs.effects, ours.working());
                let mut told = String::new();
                if what < 6 {
                    let i = if below(3) == 0 { 0 } else { below(aids.len() as u32) as usize };
                    ours.give(me, forms[i], 1);
                    ours.use_item(forms[i]);
                    let kept = ours.count(me, forms[i]);
                    if kept != 0 { // 21.17: no room, which is not asked for nothing
                        assert!(ours.working().len() + aids[i].1.len() + 4 > 48 && !ours.has_room(forms[i]), "{:?}", ours.working());
                        ours.give(me, forms[i], -kept);
                        full += 1;
                        continue;
                    }
                    let got = theirs.ingest(player, FormId(FIRST_AID + i as u32));
                    if let (Some(n), Some((chance, hit))) = (aids[i].2, got.addiction) {
                        assert!((chance - f64::from(ours.habit_chance(forms[i]))).abs() < 1e-6, "{chance} there, {} here", ours.habit_chance(forms[i]));
                        // Each has dice of its own: ours are laid as theirs fell.
                        ours.set_habit(habits[n.0 as usize], hit.into());
                        habit_steps[0] += usize::from(hit);
                        habit_steps[1] += usize::from(chance > 0.0);
                    }
                    told = format!("took {i}: {:?}", aids[i]);
                    taken += 1;
                } else if what < 9 {
                    let most = [256, 8192, 20 * 8192][below(3) as usize];
                    let parts = 1 + below(most);
                    ours.tick(parts as f32 / 8192.0);
                    theirs.advance_effects(f64::from(parts) / 8192.0);
                    told = format!("waited {parts}");
                    waits += 1;
                } else if below(4) == 0 {
                    let i = below(SPELLS) as usize;
                    ours.call("RemoveSpell", Some(me), &[habits[i].into()], storycheck::For { me, other: 0, instance: NO_INSTANCE });
                    call(&mut theirs, "RemoveSpell", &[Value::Ref(FIRST_SPELL + i as u32)]);
                    told = format!("cured {i}");
                } else {
                    let (v, by) = ([16, 5, 7, 25, 37, 41][below(6) as usize], 1 + below(6));
                    let on = storycheck::For { me, other: 0, instance: NO_INSTANCE };
                    let hurts = below(3) > 0;
                    let what = if hurts { "DamageActorValue" } else { "RestoreActorValue" };
                    ours.call(what, Some(me), &[v as f32, by as f32], on);
                    call(&mut theirs, what, &[Value::Num(v.into()), Value::Num(by.into())]);
                    told += &format!("{hurts} {v} by {by}");
                }
                ours.orders();
                for (i, h) in habits.iter().enumerate() {
                    let has = theirs.addictions(player).contains(&FormId(FIRST_SPELL + i as u32));
                    assert_eq!(ours.has_habit(*h), has, "step {step}, {told}: habit {i}");
                    habit_steps[2] += usize::from(has);
                }
                if theirs.is_dead(player) || actor_value(&mut theirs, player, HEALTH).unwrap() <= 0.0 {
                    assert!(ours.value(me, HEALTH.into()) <= 0.0, "step {step}, {told}: dead there, {} here; before: {before}", ours.value(me, HEALTH.into()));
                    died += 1;
                    break;
                }
                let (i, mut says) = (below(aids.len() as u32), std::collections::BTreeMap::<u16, f64>::new());
                for g in ours.gives(forms[i as usize]) {
                    let limbs = g.value == 25 && g.how & story::DOSE_LIMBS != 0;
                    *says.entry(if limbs { fnv_game::item_text::ALL_LIMBS } else { g.value.into() }).or_default() += f64::from(g.amount);
                }
                let preview: std::collections::BTreeMap<_, _> = theirs.aid_preview(player, FormId(FIRST_AID + i)).into_iter().filter(|p| p.1 != 0.0).collect();
                says.retain(|_, much| *much != 0.0);
                // What is lent for no time at all is on the page there and not here.
                if !aids[i as usize].1.iter().any(|p| p.2 == 0 && kinds[p.0].0 != 35 && kinds[p.0].1 & LENT != 0) {
                    assert_eq!(says, preview, "what the page says of {i}: {:?}", aids[i as usize]);
                    pages += usize::from(!preview.is_empty());
                }
                for v in kinds.iter().map(|k| k.2).filter(|v| *v > 0) {
                    let (mut its, mut mine) = (actor_value_capped(&mut theirs, player, v as u16), f64::from(ours.value(me, v)));
                    if let Some(i) = NO_RULE.iter().position(|r| i32::from(*r) == v) { (mine, its) = (mine - base[i][0], its - base[i][1]) }
                    if v == 12 { its = its.max(0.0) } // action points: there they may be below nothing, here never (docs/invariants.md, 23.4)
                    assert!((its - mine).abs() < 2e-3, "step {step}, {told}: value {v} is {its} there, {mine} here; before: {before}\nthere {:?}\nhere {:?}", theirs.effects, ours.working());
                }
                lent += theirs.effects.iter().filter(|e| e.change.is_some_and(|c| c.kind == ChangeKind::Modifier)).count();
                seconds += theirs.effects.iter().filter(|e| e.change.is_some_and(|c| c.kind == ChangeKind::PerSecond)).count();
            }
        }
        println!("{taken} aids, {waits} waits, {died} deaths; at work after a step: {lent} lent, {seconds} second by second; {full} times no room; {} came to need something, of {} times that it could be, and did after {} steps", habit_steps[0], habit_steps[1], habit_steps[2]);
        assert!(waits > 4000 && died > 5 && lent > 20_000 && seconds > 10_000 && pages > 4000 && full < 1000 && habit_steps[0] > 200 && habit_steps[2] > 3000);
    }

    /// 21.27: a script that gives all six limbs back is as good as a part that says so; one that does anything else, or not to all, is left alone.
    #[test]
    fn a_script_that_mends_all_limbs_is_a_dose() {
        use fnv_script::ir::Call;
        let give = |v: u16, n: Arg| Stmt::Call { call: Call { on: None, opcode: 0x1182, has_params: true, args: vec![Arg::Enum(v), n] } };
        let all: Vec<Stmt> = (25..=30).map(|v| give(v, Arg::Int(100))).collect();
        let program = |top: Vec<Stmt>| Program { script_name: true, blocks: vec![], top };
        assert_eq!(mends(&program(all.clone())), Some(100));
        assert_eq!(mends(&program([&all[..], &[give(27, Arg::Float(40.0)), Stmt::Return]].concat())), Some(40));
        assert_eq!(mends(&program(all[1..].to_vec())), None);
        assert_eq!(mends(&program([&all[..], &[give(16, Arg::Int(5))]].concat())), None);
        assert_eq!(mends(&program([&all[..], &[Stmt::Call { call: Call { on: None, opcode: 0x1059, has_params: false, args: vec![] } }]].concat())), None);
        assert_eq!(mends(&program(vec![])), None);
        let magic = Magic::from([(FormId(1), MagicEffectDef { archetype: 1, ..Default::default() })]);
        let effect = [EffectItem { effect: FormId(1), magnitude: 0, duration: 0, actor_value: None, area: 0, conditions: vec![] }];
        let d = doses(&magic, &effect, |_| Some(100));
        assert_eq!((d.len(), d[0].0.amount, d[0].0.value, d[0].0.how), (1, 100, 25, DOSE_LIMBS | DOSE_FIXED));
        assert!(doses(&magic, &effect, |_| None).is_empty());
    }

    /// 21.2: what an aid heals, against NVForever's reading of the same records.
    #[test]
    fn ten_thousand_aids_heal_as_nvforevers() {
        let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(21);
        let mut below = |n: u32| dice.next_u32() % n;
        let mut magic = Magic::new();
        let kinds = [(0, 0), (0, LENT), (0, HARMS), (34, 0), (34, HARMS), (1, 0), (0, LENT | HARMS)];
        for (i, (archetype, flags)) in kinds.into_iter().enumerate() {
            magic.insert(FormId(i as u32 + 1), MagicEffectDef { archetype, flags, actor_value: Some(HEALTH), ..Default::default() });
        }
        let (mut healed, mut hurt, mut nothing, mut grew) = (0, 0, 0, 0);
        for _ in 0..100 {
            let set = |n: u32| n as f32 / 10.0;
            let numbers = [set(below(20)), set(below(40)), set(below(20)), set(below(40))];
            let mut g = small();
            g.s.settings.aid = numbers;
            let mut aids = vec![];
            for i in 0..20 {
                let effects: Vec<EffectItem> = (0..below(4)).map(|_| EffectItem {
                    effect: FormId(1 + below(kinds.len() as u32)), magnitude: below(80), duration: if below(2) == 0 { 0 } else { below(30) },
                    actor_value: [None, Some(HEALTH), Some(HEALTH), Some(12)][below(4) as usize], area: 0, conditions: vec![],
                }).collect();
                let flags = [0, IngestibleDef::FOOD, IngestibleDef::MEDICINE, IngestibleDef::FOOD | IngestibleDef::MEDICINE][below(4) as usize];
                let first_dose = g.s.doses.len() as u16;
                g.s.doses.extend(doses(&magic, &effects, |_| None).into_iter().map(|d| d.0));
                let form = g.s.define(3000 + i, Kind::Item, g.s.items.len());
                let doses = (g.s.doses.len() - first_dose as usize) as u8;
                g.s.items.push(Item { form, kind: 3, first_dose, doses, aid: flags >> 1, instance: NO_INSTANCE, ..Default::default() });
                aids.push((form, effects, flags));
            }
            let me = g.f(id::ME);
            let mut ours = Play::new(&g.s.bytes()).unwrap();
            ours.enter(g.f(id::HALL));
            for _ in 0..5 {
                let (medicine, survival) = (below(101) as f32, below(101) as f32);
                ours.set_value(me, 37, medicine);
                ours.set_value(me, 44, survival);
                let (medicine, survival) = (f64::from(ours.value(me, 37)), f64::from(ours.value(me, 44)));
                let setting = |n: &str| f64::from(numbers[["fMagicMedicineSkillBase", "fMagicMedicineSkillMult", "fMagicSurvivalSkillBase", "fMagicSurvivalSkillMult"].iter().position(|x| *x == n).unwrap()]);
                for (form, effects, flags) in &aids {
                    let potency = fnv_game::aid::potency(*flags, medicine, survival, setting);
                    let theirs: f64 = effects.iter().filter_map(|e| {
                        let c = value_change(&magic[&e.effect], e, potency, false).filter(|c| c.code == HEALTH && c.kind != ChangeKind::Modifier)?;
                        Some(c.amount * f64::from(e.duration.max(1)))
                    }).sum();
                    let got = ours.heals(*form);
                    assert_eq!(theirs as f32, got, "{effects:?} at {medicine} and {survival}, {numbers:?}, flags {flags}");
                    healed += u32::from(got > 0.0);
                    hurt += u32::from(got < 0.0);
                    nothing += u32::from(got == 0.0);
                    grew += u32::from(potency > 1.0);
                }
            }
        }
        assert!(healed > 2000 && hurt > 1000 && nothing > 2000 && grew > 3000, "{healed} {hurt} {nothing} {grew}");
    }

    /// 21.12 and 21.18 with the player's own game: every aid that lies, is carried or is kept in the opening, with and without the perks that aids ask for:
    /// what the page says, and every value after taking it and later, also for who has come to need it (21.19). Prints what each does.
    #[test]
    #[ignore = "needs the game"]
    fn the_openings_aids_work_as_nvforevers() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = crate::Game::open_base(std::path::Path::new(&folder)).unwrap();
        let tales = game.tales().unwrap();
        let s = tales.make(&crate::story::Scope::opening()).unwrap().story;
        let bytes = s.bytes();
        let id = |f: u16| FormId(s.forms[f as usize].id);
        let player = FormId::PLAYER_REF;
        let me = s.known_form(player.0).unwrap();
        const DOCTORS: u32 = 0x000C_E959;
        // Those that a condition of an aid names.
        let perks: Vec<u16> = tales.data.effect_items.values().flatten().flat_map(|e| &e.conditions).filter(|c| c.function == 449)
            .filter_map(|c| match c.params[0] { fnv_script::vm::ArgValue::Value(fnv_script::vm::Value::Ref(f)) => s.known_form(f), _ => None })
            .collect::<std::collections::BTreeSet<_>>().into_iter().filter(|f| s.forms[*f as usize].kind == Kind::Perk as u8).collect();
        let held = |first: u16, n: u16, item: u16| (0..n).any(|k| s.links[(first + 2 * k) as usize] == item);
        let there = |item: u16| s.placed.iter().any(|p| p.base == item) || s.persons.iter().any(|p| held(p.first_item, p.items, item)) || s.things.iter().any(|p| held(p.first_item, p.items, item));
        let (mut seen, mut asked, mut asked_of_limbs, mut scripts, mut wrong) = (0, 0, false, std::collections::BTreeSet::new(), vec![]);
        for item in s.items.iter().filter(|i| i.kind == 3 && there(i.form)).map(|i| i.form) {
            seen += 1;
            for with in [false, true] {
                let mut theirs = fnv_game::Game::new(&tales.data, World::new(&tales.people.forms, &tales.refs, SimConfig::default()), GameConfig::default());
                let mut ours = Play::new(&bytes).unwrap();
                ours.enter(s.places[0].form);
                if with {
                    for p in &perks {
                        ours.set_perk(*p, 1);
                        theirs.player.perks.insert(id(*p), 1);
                    }
                }
                let on = storycheck::For { me, other: 0, instance: NO_INSTANCE };
                ours.call("DamageActorValue", Some(me), &[16.0, 70.0], on);
                add_actor_value_damage(&mut theirs, player, 16, 70.0);
                for v in 25..=30u16 {
                    ours.call("DamageActorValue", Some(me), &[v.into(), 100.0], on);
                    add_actor_value_damage(&mut theirs, player, v, 100.0);
                }
                let gives = ours.gives(item);
                asked_of_limbs |= gives.iter().any(|g| g.value == 25 && g.amount >= 100.0);
                let mut told = std::collections::BTreeMap::<u16, f64>::new();
                for g in &gives {
                    let value = if g.how & story::DOSE_LIMBS != 0 && g.value == 25 { fnv_game::item_text::ALL_LIMBS } else { g.value.into() };
                    *told.entry(value).or_default() += f64::from(g.amount);
                }
                let preview = theirs.aid_preview(player, id(item)).into_iter().filter(|(v, _)| !grows(*v)).collect::<std::collections::BTreeMap<_, _>>();
                // Of a script of its own their page says nothing, ours what it gives back to the limbs.
                let scripted = tales.data.effect_items[&id(item)].iter().any(|e| tales.data.magic_effects.get(&e.effect).is_some_and(|m| m.archetype == 1));
                if told != preview && !(scripted && gives.iter().all(|g| g.value == 25)) { wrong.push(format!("{:?}: the page says {told:?}, theirs {preview:?}", id(item))) }
                let line: Vec<_> = gives.iter().map(|g| format!("{} {:+}{}{}", g.value, g.amount, if g.seconds > 0 { format!("/{} s", g.seconds) } else { String::new() }, if g.how & story::DOSE_LENT != 0 { " lent" } else { "" })).collect();
                println!("{:08X}{}: {}", id(item).0, if with { " with the perks" } else { "" }, line.join(", "));
                let all = |ours: &Play, theirs: &mut fnv_game::Game| (0..77u16).map(|v| [ours.value(me, v.into()).into(), actor_value_capped(theirs, player, v)]).collect::<Vec<[f64; 2]>>();
                call(&mut theirs, "RemoveSpell", &[Value::Ref(player.0)]); // cures nothing, and what the perks lend is there from now on
                let before = all(&ours, &mut theirs);
                // What a script of the aid's own does besides is not there yet.
                let mut cure = false;
                if scripted { scripts.insert(item); }
                // Five times: how likely one comes to need it; after that both do, until they are cured at the end.
                let spell = tales.data.ingestibles[&id(item)].withdrawal.and_then(|f| s.known_form(f.0));
                let mut chances = vec![];
                for n in 0..if spell.is_some() { 5 } else { 1 } {
                    ours.give(me, item, 1);
                    ours.use_item(item);
                    let got = theirs.ingest(player, id(item));
                    if let (Some((chance, _)), Some(spell)) = (got.addiction, spell) {
                        chances.push(chance);
                        if (chance - f64::from(ours.habit_chance(item))).abs() > 1e-6 { wrong.push(format!("{:?}, the {n}th: {chance} there, {} here", id(item), ours.habit_chance(item))) }
                        call(&mut theirs, "RemoveSpell", &[Value::Ref(id(spell).0)]);
                        ours.set_habit(spell, 0);
                    }
                }
                if let Some(spell) = spell {
                    theirs.add_spell(player, id(spell));
                    ours.set_habit(spell, 1);
                    let h = s.habits.iter().find(|h| h.form == spell).unwrap();
                    let parts: Vec<_> = (0..h.doses).map(|k| s.doses[usize::from(h.first_dose) + usize::from(k)]).map(|d| format!("{} -{}", d.value, d.amount)).collect();
                    println!("    brings {:08X} ({}) with a chance of {chances:.2?}", id(spell).0, parts.join(", "));
                }
                for wait in [0u32, 1, 4, 13, 41, 60, 120, 100, 900, 1, 0] {
                    if let (0, Some(spell), true) = (wait, spell, cure) {
                        call(&mut theirs, "RemoveSpell", &[Value::Ref(id(spell).0)]);
                        ours.call("SetStage", None, &[s.known_form(DOCTORS).unwrap().into(), 20.0], on); // as the doctor does for money
                        assert!(!ours.has_habit(spell), "{:?} is not cured", id(spell));
                    }
                    cure |= wait == 900;
                    if wait > 0 {
                        ours.tick(wait as f32);
                        theirs.advance_effects(wait.into());
                    }
                    for (v, (now, was)) in all(&ours, &mut theirs).into_iter().zip(&before).enumerate() {
                        // What nothing here asks for, and the engine there works out from the attributes.
                        if grows(v as u16) || matches!(v, 2 | 3 | 14 | 15 | 17 | 19 | 22 | 46 | 56) || ((v == 20 || scripted) && !gives.iter().any(|g| usize::from(g.value) == v || g.how & story::DOSE_LIMBS != 0 && (25..=30).contains(&v))) { continue }
                        asked += 1;
                        let (mine, its) = (now[0] - was[0], now[1] - was[1]);
                        if (mine - its).abs() > 2e-3 { wrong.push(format!("{:?}{}, {wait} s later: value {v} is {mine} more, {its} there", id(item), if with { " with the perks" } else { "" })) }
                    }
                }
            }
        }
        assert!(asked_of_limbs, "the bag that mends all limbs is not there");
        println!("{seen} aids, {} perks, {asked} values; with a script of their own: {:?}", perks.len(), scripts.iter().map(|f| id(*f)).collect::<Vec<_>>());
        wrong.iter().for_each(|w| println!("{w}"));
        assert!(wrong.is_empty() && seen >= 60 && !perks.is_empty());
    }
}
