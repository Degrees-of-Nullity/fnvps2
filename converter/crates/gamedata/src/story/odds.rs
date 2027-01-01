//! What a perk does.

use fnv_game::aid::{value_change, ChangeKind};
use fnv_game::cond::{Cmp, Condition, Operand};
use fnv_game::data::{EffectItem, EntryPointDef, MagicEffectDef, PerkDef};
use fnv_game::perks::{ADD_VALUE, MULTIPLY_VALUE, SET_VALUE};
use fnv_script::vm::ArgValue;
use fnv_script::vm::Value;
use fnv_sim::FormId;
use std::collections::HashMap;
use story::Effect;

type Magic = HashMap<FormId, MagicEffectDef>;

/// Functions of conditions: whether the weapon belongs to a skill, whether it is on a list.
const IS_WEAPON_SKILL: u16 = 109;
const IS_IN_LIST: u16 = 372;
/// As in `SKILLS` of make.rs.
const FIRST_SKILL: u16 = 32;

/// What an ability changes while one has it.
pub(super) fn lasting(magic: &Magic, effects: &[EffectItem]) -> Vec<Effect> {
    let one = |e: &EffectItem| {
        let c = value_change(magic.get(&e.effect)?, e, 1.0, true).filter(|c| c.kind == ChangeKind::Modifier && c.code < 77 && e.conditions.is_empty())?;
        Some(Effect { value: c.code, amount: c.amount as i16 })
    };
    effects.iter().filter_map(one).collect()
}

/// What the engine asks of the player and of whom a perk is against, by the numbers of the functions.
const GET_IS_SEX: u16 = 70;
const IS_SNEAKING: u16 = 286;
const GET_IS_CREATURE_TYPE: u16 = 438;
/// `story::POINT_UNKNOWN`.
pub(super) const UNKNOWN: u8 = 255;
/// Whoever does all that is on the disc comes to level 2, or to 3 with luck; those far above only take room.
const LEVELS: std::ops::RangeInclusive<u8> = 1..=8;

/// Whether a perk can be chosen at a new level.
pub(super) fn offered(p: &PerkDef) -> bool {
    !p.is_trait && p.playable && !p.hidden && LEVELS.contains(&p.min_level)
}

/// What an entry asks of one side: its conditions, if there are none that the engine cannot ask. The sides are 0, the player, and 2, whom it is against.
pub(super) fn asks_of(side: i8, conditions: &[(i8, Condition)]) -> Option<Vec<Condition>> {
    let of: Vec<_> = conditions.iter().filter(|(tab, _)| *tab == side).map(|(_, c)| c.clone()).collect();
    of.iter().all(|c| matches!(c.function, GET_IS_SEX | IS_SNEAKING | GET_IS_CREATURE_TYPE)).then_some(of)
}

/// Which weapons an entry is for: a bit for each skill, or a list. None: it asks for something that we cannot.
pub(super) fn weapons(conditions: &[(i8, Condition)]) -> Option<(u16, Option<FormId>)> {
    let (mut skills, mut list) = (0, None);
    let conditions: Vec<_> = conditions.iter().filter(|(tab, _)| !matches!(tab, 0 | 2)).collect();
    for (i, (tab, c)) in conditions.iter().enumerate() {
        let holds = *tab == 1 && c.cmp == Cmp::Eq && matches!(&c.rhs, Operand::Value(v) if *v == 1.0) && (c.or || i + 1 == conditions.len());
        match (holds, c.function, &c.params[..]) {
            (true, IS_WEAPON_SKILL, [ArgValue::Enum(s), ..]) if (FIRST_SKILL..FIRST_SKILL + 14).contains(s) => skills |= 1 << (s - FIRST_SKILL),
            (true, IS_IN_LIST, [ArgValue::Value(Value::Ref(l)), ..]) if conditions.len() == 1 => list = Some(FormId(*l)),
            _ => return None,
        }
    }
    Some((skills, list))
}

/// How an entry changes its number: as `story::Doing`, and by what.
pub(super) fn doing(e: &EntryPointDef) -> Option<(u8, f32)> {
    let doing = match e.function {
        SET_VALUE => 1,
        ADD_VALUE => 2,
        MULTIPLY_VALUE => 3,
        _ => return None,
    };
    Some((doing, e.value?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::rand_core::{RngCore, SeedableRng};
    use story::small::{id, small};
    use story::{Item, Kind, ListEntry, Odd, Perk, NO_INSTANCE};
    use storycheck::Play;

    /// 21.1: what perks make of a number, against NVForever's functions; asked with weapons of every skill, on a list and off it.
    #[test]
    fn ten_thousand_numbers_are_changed_as_nvforevers() {
        let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(22);
        let mut below = |n: u32| dice.next_u32() % n;
        let (mut changed, mut left) = (0, 0);
        for _ in 0..100 {
            let mut g = small();
            let arms: Vec<u16> = (0..15).map(|i| {
                let form = g.s.define(3000 + i, Kind::Item, g.s.items.len());
                g.s.items.push(Item { form, skill: if i < 14 { FIRST_SKILL + i as u16 } else { 0 }, instance: NO_INSTANCE, ..Default::default() });
                form
            }).collect();
            let some: Vec<u16> = arms.iter().copied().filter(|_| below(3) == 0).collect();
            let (first, count) = g.s.links(some.clone());
            let list = g.s.define(3100, Kind::List, g.s.lists.len());
            g.s.lists.push(ListEntry { first, count: count as u16 });
            let mut perks = vec![];
            for p in 0..6 {
                let form = g.s.define(3200 + p, Kind::Perk, g.s.perks.len());
                g.s.perks.push(Perk { form, ..Default::default() });
                let point = [0u8, 34][below(2) as usize];
                let e = EntryPointDef { point, function: 1 + below(3) as u8, value: Some(below(40) as f32 / 8.0 - 1.0), ..Default::default() };
                let c = |function, p| Condition { cmp: Cmp::Eq, or: false, run_on: fnv_game::cond::RunOn::Subject, function, params: vec![p], rhs: Operand::Value(1.0) };
                let mut asked: Vec<(i8, Condition)> = match below(3) {
                    0 => vec![],
                    1 => vec![(1, c(IS_IN_LIST, ArgValue::Value(Value::Ref(3100))))],
                    _ => vec![(1, c(IS_WEAPON_SKILL, ArgValue::Enum(FIRST_SKILL + p as u16))), (1, c(IS_WEAPON_SKILL, ArgValue::Enum(41)))],
                };
                if asked.len() == 2 { asked[0].1.or = true }
                let (skills, on) = weapons(&asked).unwrap();
                let (doing, number) = doing(&e).unwrap();
                g.s.odds.push(Odd { perk: form, point, doing, skills, list: if on.is_some() { list } else { 0 }, number, ..Default::default() });
                perks.push((form, e, asked));
            }
            let mut ours = Play::new(&g.s.bytes()).unwrap();
            ours.enter(g.f(id::HALL));
            let has: Vec<bool> = perks.iter().map(|_| below(3) > 0).collect();
            for (p, _) in perks.iter().zip(&has).filter(|(_, h)| **h) { ours.set_perk(p.0, 1) }
            for _ in 0..100 {
                let (i, value, point) = (below(15) as usize, below(100) as f32 / 4.0, [0u8, 34][below(2) as usize]);
                let holds = |c: &Condition| match &c.params[0] {
                    ArgValue::Enum(s) => i < 14 && *s == FIRST_SKILL + i as u16,
                    _ => some.contains(&arms[i]),
                };
                let mut theirs = f64::from(value);
                for ((_, e, asked), _) in perks.iter().zip(&has).filter(|((_, e, _), h)| **h && e.point == point) {
                    if asked.is_empty() || asked.iter().any(|(_, c)| holds(c)) {
                        theirs = fnv_game::perks::resolve(e, &mut |_| 0.0, &mut || 0.0).unwrap().apply(theirs);
                        changed += 1;
                    } else { left += 1 }
                }
                let (times, plus) = ours.odds(point.into(), arms[i]);
                let got = value * times + plus;
                assert!((theirs as f32 - got).abs() < 1e-2 + 1e-4 * got.abs(), "theirs {theirs}, ours {got}");
            }
        }
        assert!(changed > 8000 && left > 3000, "{changed} {left}");
    }

    /// 21.4
    #[test]
    fn a_level_brings_as_many_points_as_nvforevers() {
        for wits in 1..=10 {
            let mut g = small();
            g.s.settings.level_first = 100.0;
            g.s.settings.level_step = 0.0;
            let me = g.f(id::ME);
            let mut ours = Play::new(&g.s.bytes()).unwrap();
            ours.enter(g.f(id::HALL));
            ours.set_value(me, 9, wits as f32);
            let mut sum = 0;
            for level in 2..=12 {
                ours.award(100.0);
                sum += fnv_game::levelup::skill_points(wits, level);
                assert_eq!(ours.points(), sum, "intelligence {wits}, level {level}");
            }
        }
    }
}
