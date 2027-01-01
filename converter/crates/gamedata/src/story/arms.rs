//! What the fight needs to know of weapons, rounds and creatures.

use super::Tales;
use crate::{Game, Motion, Person};
use fnv_combat::condition::weapon_wear;
use fnv_combat::damage::{apply_effects, resistance_of};
use fnv_combat::data::{AmmoEffect, BodyPart, Limb, ExplosionStats, ProjectileStats, WeaponStats};
use fnv_combat::mine::{is_mine, MineRules, FUSE_BASE};
use fnv_combat::tuning::{CombatTuning, Rules};
use fnv_combat::vats::{part_size, shot_ap_cost};
use fnv_combat::CombatForms;
use fnv_game::combat_style::melee_block_chance;
use fnv_game::data::CombatStyleDef;
use fnv_game::functions::{av_by_name, weapon_anim_code};
use fnv_game::detection::{SoundLevel, UPPER_BODY};
use fnv_sim::forms::{ArmorClass, ItemKind};
use fnv_sim::FormId;
use story::aim::{Limbs, Rules as AimRules, Weapon as AimCost};
use story::{throw, Ammo, Change, Fight, Manner, Throw, Weapon, Wear, NO_BODY};

/// `BodyPart::location` of a weapon in the hand.
const HELD: i32 = 14;
/// Seconds that a reload takes when the record has none.
const RELOAD: f32 = 2.0;

pub(super) fn settings(forms: &CombatForms) -> Fight {
    from(&Rules::from_forms(forms), forms.setting("iXPDeathRewardHealthThreshold").unwrap_or(40.0))
}
fn from(r: &Rules, kill_share: f32) -> Fight {
    Fight {
        damage_times: r.damage_weapon_mult,
        damage_base: r.damage_skill_base,
        damage_per_skill: r.damage_skill_mult,
        blow_per_strength: r.melee_damage_strength_mult,
        blow_strength: r.melee_damage_strength_offset,
        hands_base: r.unarmed_damage_base,
        hands_per_skill: r.unarmed_damage_mult,
        sneak_shot: r.sneak_mult_gun,
        sneak_blow: r.sneak_mult_melee,
        critical_base: r.crit_luck_base,
        critical_per_luck: r.crit_luck_mult,
        resistance_most: r.max_armor_rating,
        reach: r.combat_distance,
        spread_unaimed: r.spread_unaimed,
        spread_walking: r.spread_walking,
        spread_running: r.spread_running,
        spread_standing: r.spread_standing,
        spread_skill: r.wobble_to_skill,
        spread_least: r.min_gun_spread,
        spread_strength: r.strength_req_penalty,
        spread_asked: r.skill_req_penalty,
        kill_share,
    }
}

/// Of guards, throws and blasts, in the order of `story::Settings::blast`. What is thrown leaves the hand with half of its speed at
/// least, and with all of it after the seconds that the original's movement takes to draw back (NVForever, docs/spec-notes).
pub(super) fn blast(forms: &CombatForms) -> [f32; 12] {
    bursts(&CombatTuning::default(), &MineRules::from_forms(forms))
}
/// What aimed fire takes from the settings.
pub(crate) fn aimed(r: &Rules) -> AimRules {
    AimRules {
        far: r.vats_classic.max_engage,
        most: r.vats_hit.max_chance.max(0.0),
        chance: r.vats_hit.hit_chance_mult.max(0.0),
        spread: r.vats_hit.spread_mult.max(0.0),
        critical: r.vats_crit_bonus.max(0.0),
        borne: r.vats_classic.player_damage_mult.clamp(0.0, 1.0),
        back: r.ap_restore_rate.max(0.0),
        blow_times: r.vats_melee_reach_mult.max(0.0),
        blow_most: r.vats_melee_max_distance.max(0.0),
    }
}

fn bursts(t: &CombatTuning, m: &MineRules) -> [f32; 12] {
    let [.., falls, least, wind_up, _, _, _, _, _, _, _] = story::BLAST;
    [t.block, t.explosion_edge, falls, least, wind_up, t.default_bounce, t.grenade_restitution, t.grenade_roll_keep, t.grenade_roll_friction, m.delay_min, m.exterior_radius_mult, FUSE_BASE]
}

/// How somebody with this style guards, throws, and uses cover. What bursts is thrown by whoever may fight from afar.
pub(super) fn manner(s: Option<&CombatStyleDef>) -> Manner {
    const MELEE_ONLY: u32 = 1;
    let Some(s) = s else { return Manner::default() };
    let (least, most): (u16, u16) = (whole(s.hold_timer.0 * 100.0, 65535), whole(s.hold_timer.1 * 100.0, 65535));
    let chance = |struck| whole(melee_block_chance(s, struck), 100);
    let tenths = |(least, most): (f32, f32)| -> (u8, u8) { let least = whole(least * 10.0, 255); (least, whole::<u8>(most * 10.0, 255).max(least)) };
    let ((hides_least, hides_most), (fires_least, fires_most)) = (tenths(s.wait_timer), tenths(s.fire_timer));
    Manner { guards_struck: chance(true), guards: chance(false), least, most: most.max(least), throws: u8::from(s.weapon_restrictions != MELEE_ONLY), cover: whole(s.take_cover_chance, 100), hides_least, hides_most, fires_least, fires_most }
}

/// How this weapon flies when it leaves the hand, or what it shoots when that bursts; `item` is left open.
fn thrown(w: &WeaponStats, p: &ProjectileStats, bursts: Option<&ExplosionStats>) -> Option<Throw> {
    const PISTOL: u8 = 4;
    const THROWN: u8 = 9;
    let shot = (PISTOL..THROWN).contains(&kind(w)) && bursts.is_some_and(|e| e.radius > 0.0);
    if (kind(w) < THROWN && !shot) || p.speed <= 0.0 {
        return None;
    }
    let lobbed = p.kind.as_deref() == Some("Lobber");
    let (e, fuse) = (bursts.filter(|e| e.radius > 0.0), p.alt_trigger_timer);
    let way = match e {
        _ if shot => throw::BURSTS,
        None => throw::HITS,
        Some(_) if !lobbed || !p.has("Alt. Trigger") => throw::BURSTS,
        Some(_) if is_mine(p) => throw::WAITS,
        Some(_) if fuse > 0.0 && !p.has("Detonates") => throw::ROLLS,
        Some(_) => return None, // waits for a button of its own
    };
    let kept = p.has("Can Be Picked Up") && !p.has("Can Be Disabled") && e.is_none();
    let wound = way != throw::WAITS && e.is_some() && w.anim_type.as_deref() == Some("Grenade Throw (1 Hand)");
    let of = |f: fn(&ExplosionStats) -> f32| whole(e.map_or(0.0, f), 65535);
    Some(Throw {
        item: 0,
        way,
        flags: u8::from(kept) * throw::KEPT | u8::from(wound) * throw::WOUND,
        speed: whole(p.speed, 65535),
        near: whole(p.alt_trigger_proximity, 65535),
        falls: p.fall(),
        fuse: fuse.clamp(0.0, 60.0),
        jumps: if p.bouncy_mult > 0.0 { p.bouncy_mult } else { 1.0 },
        damage: of(|e| e.damage),
        radius: of(|e| e.radius),
        force: of(|e| e.force),
        sound: sound(e.and_then(|e| e.sound_level.as_deref())),
    })
}

/// The settings that `story::Settings::notice` is made of, in its order; the field of view is halved.
const NOTICE: [&str; 34] = [
    "fSneakBaseValue", "fSneakSkillMult", "fSneakMaxDistance", "fSneakExteriorDistanceMult", "fSneakDistanceAttenuationExponent", "fSneakSoundLosMult",
    "fSneakBootWeightBase", "fSneakBootWeightMult", "fSneakRunningMult", "fSneakActionMult", "fSneakSoundsMult", "fSneakLightMoveMult",
    "fSneakLightRunMult", "fDetectionSneakLightMod", "fSneakLightMult", "fSneakStealthboyMult", "fDetectionNightEyeBonus", "fSneakPerceptionSkillMin",
    "fSneakPerceptionSkillMax", "fSneakAlertMod", "fSneakSleepBonus", "fSneakCombatMod", "iSneakLevelBonus", "iSneakStartBonus",
    "iSneakStartBonusLevelPenatly", "iMediumArmorStealthPenalty", "iHeavyArmorStealthPenalty", "fSneakNoticedMin", "fSneakSeenMin", "fDetectionViewCone",
    "iSoundLevelLoud", "iSoundLevelNormal", "iSoundLevelSilent", "fMoveSneakMult",
];
const VIEW: usize = 29;
pub(super) fn notice(number: impl Fn(&str, f32) -> f32) -> [f32; 34] {
    std::array::from_fn(|i| {
        let twice = if i == VIEW { 2.0 } else { 1.0 };
        number(NOTICE[i], story::NOTICE[i] * twice) / twice
    })
}
/// One of `story::WeaponSound`.
fn sound(level: Option<&str>) -> u16 {
    level.and_then(SoundLevel::parse).map_or(0, |l| match l { SoundLevel::Loud => 1, SoundLevel::Normal => 2, SoundLevel::Silent => 3 })
}
/// The flags of a creature that is louder or quieter than a person.
pub(super) fn steps(creature: bool, level: Option<&str>) -> u8 {
    match sound(level) { 1 if creature => 8, 3 if creature => 16, _ => 0 }
}
/// One of `story::ItemBody`.
pub(super) fn on_body(item: Option<&fnv_sim::forms::Item>) -> u16 {
    item.filter(|i| i.kind == ItemKind::Armor && i.slots.unwrap_or(0) & UPPER_BODY != 0).map_or(0, |i| match i.armor_class { ArmorClass::Light => 1, ArmorClass::Medium => 2, ArmorClass::Heavy => 3 })
}

/// Its number as `GetWeaponAnimType` gives it.
fn kind(w: &WeaponStats) -> u8 {
    let place = w.anim_type.as_deref().and_then(fnv_actor::weapon::AnimType::from_name).and_then(|t| fnv_actor::weapon::AnimType::ALL.iter().position(|a| *a == t));
    place.map_or(0, |p| weapon_anim_code(p as i64) as u8)
}

fn whole<T: TryFrom<i64>>(x: f32, most: i64) -> T {
    T::try_from((f64::from(x).round() as i64).clamp(0, most)).ok().expect("within its type")
}

/// Seconds from one shot to the next.
fn seconds(w: &WeaponStats) -> f32 {
    let a_second = if w.automatic && w.fire_rate > 0.0 { w.fire_rate } else { w.attack_shots_per_sec };
    if a_second > 0.0 { 1.0 / a_second } else { 1.0 }
}

/// `flies`: how far what it shoots goes, 0: no farther than one shoots with it; `others`: not only the player may choose it. `item` is left open.
fn weapon(w: &WeaponStats, flies: f32, others: bool) -> Weapon {
    let on_hit = fnv_combat::dismember::OnHit::from_label(w.on_hit.as_deref()) as u8;
    Weapon {
        item: 0,
        kind: kind(w),
        flags: u8::from(w.automatic) | u8::from(w.has_flag("Ignores Normal Weapon Resistance")) << 1 | u8::from(w.embedded) << 2 | u8::from(!others) << 3 | (on_hit & 3) << 4,
        pellets: w.projectile_count.clamp(1, 255) as u8,
        uses: w.ammo_use.min(255) as u8,
        strength: w.strength_req.min(255) as u8,
        skill: w.skill_req.min(255) as u8,
        range: whole(if flies > 0.0 { flies } else { w.max_range }, 65535),
        reach: whole(if w.reach > 0.0 { w.reach * 100.0 } else { 100.0 }, 65535),
        critical: w.crit_damage.min(65535) as u16,
        resist: resistance_of(w).and_then(av_by_name).filter(|v| *v < 77).unwrap_or(0),
        chance: w.crit_mult.max(0.0) / if w.automatic && w.fire_rate > 0.0 { w.fire_rate } else { 1.0 },
        spread: w.min_spread.max(0.0),
        reload: if w.reload_time > 0.0 { w.reload_time } else { RELOAD },
        part: NO_BODY,
        sound: sound(w.sound_level.as_deref()),
        least: whole(w.min_range, 65535),
        most: whole(w.max_range, 65535),
    }
}

/// What rounds with these effects change. `item` is left open.
fn rounds(pellets: u32, effects: &[&AmmoEffect]) -> Ammo {
    // One change after another is one change again.
    let change = |kind: &str| {
        effects.iter().filter(|e| e.kind.as_deref() == Some(kind)).fold([1.0, 0.0], |[times, plus]: Change, e| match e.operation.as_deref() {
            Some("Add") => [times, plus + e.value],
            Some("Subtract") => [times, plus - e.value],
            Some("Multiply") => [times * e.value, plus * e.value],
            _ => [times, plus],
        })
    };
    Ammo {
        item: 0,
        pellets: pellets.min(255) as u8,
        zero: 0,
        damage: change("Damage Mod"),
        threshold: change("DT Mod"),
        resistance: change("DR Mod"),
        spread: change("Spread Mod"),
    }
}

/// What one attack costs a weapon, in points of its health, and what these rounds change of that. `item` is left open.
fn weapon_wears(r: &Rules, w: &WeaponStats) -> Wear {
    Wear { health: whole(w.health as f32, 65535), costs: [1.0, weapon_wear(r, w, &[])], ..Default::default() }
}
fn rounds_wear(effects: &[&AmmoEffect]) -> Wear {
    let of = |v: f32| apply_effects(v, effects, "Weapon Condition Mod");
    Wear { costs: [of(1.0) - of(0.0), of(0.0)], ..Default::default() }
}

/// The same from any settings.
fn broken_by(r: &Rules, of: impl Fn(&str, f32) -> f32) -> Limbs {
    let t = CombatTuning::default();
    Limbs {
        arm_short: r.spread_crippled_arm_1h, arm_long: r.spread_crippled_arm_2h, arms_short: r.spread_crippled_arms_1h, arms_long: r.spread_crippled_arms_2h, head: t.spread_crippled_head,
        leg: of("fMoveOneCrippledLegSpeedMult", 0.85).clamp(0.0, 1.0), legs: of("fMoveTwoCrippledLegsSpeedMult", 0.75).clamp(0.0, 1.0),
        mine: of("fCombatPlayerLimbDamageMult", 0.5).max(0.0), falls: 0.5, rests: t.stagger_cooldown, zero: [0.0; 2],
    }
}

impl Tales<'_> {
    /// What aimed fire takes from the settings, and the cost of a shot with each of these weapons.
    pub fn aims(&self, weapons: impl Iterator<Item = u32>) -> (AimRules, Limbs, Vec<AimCost>) {
        let r = Rules::from_forms(&self.fight);
        let costs = weapons.filter_map(|id| {
            let w = self.fight.weapon(FormId(id))?;
            let special = w.vats_special.as_ref().map(|s| (whole(s.dam_mult * 100.0, 10_000), whole(s.ap * 10.0, 10_000), whole(s.skill, 100), s.effect.is_some()));
            let (times, points, skill, fells): (u16, u16, u8, bool) = special.unwrap_or_default();
            Some(AimCost { id, cost: shot_ap_cost(w, &r.ap_attack), limbs: whole(w.limb_dmg_mult * 100.0, 10_000), times, points, skill, fells: fells.into() })
        });
        (aimed(&r), self.limbs(&r), costs.collect())
    }
    /// What a broken limb does. What the settings do not say is NVForever's own (`spec-notes/crippled-limbs.md`).
    fn limbs(&self, r: &Rules) -> Limbs {
        broken_by(r, |name, otherwise| self.fight.setting(name).unwrap_or(otherwise))
    }

    /// The parts of somebody that can be aimed at, head and trunk first, each with the bones that its skin hangs under. Several legs on one side are one part.
    pub fn targets(&self, who: &Person) -> Vec<(story::aim::Part, Vec<String>)> {
        let data = self.fight.body_parts_for(FormId(who.id), &who.skeleton).and_then(|b| self.fight.body_parts.get(&b));
        let mut parts: Vec<&BodyPart> = data.iter().flat_map(|d| &d.parts).filter(|p| p.location() != HELD && p.node.is_some() && p.to_hit_chance > 0).collect();
        parts.sort_by_key(|p| match p.limb() { Limb::Head => 0, Limb::Torso => 1, Limb::Arm => 2, _ => 3 });
        let mut out: Vec<(story::aim::Part, Vec<String>)> = vec![];
        for p in parts {
            let name = p.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "Body".into()); // one creature is a single part without a name
            let node = p.node.clone().unwrap_or_default();
            let condition = p.actor_value.as_ref().map(|v| v.replace(' ', ""));
            let limb = condition.as_deref().and_then(av_by_name).map_or(0, |v| v as u8);
            let sever_flags = u8::from(p.severable()) | u8::from(p.explodable()) << 1 | u8::from(p.explodable_absolute()) << 2;
            let explode_pct = p.explodable_chance_percent.min(100) as u8;
            match out.iter_mut().find(|o| o.0.name == name && o.0.limb == limb) {
                Some(o) => {
                    o.0.sever_flags |= sever_flags;
                    o.0.explode_pct = o.0.explode_pct.max(explode_pct);
                    o.1.push(node);
                }
                None => out.push((story::aim::Part { name, base: whole(p.to_hit_chance as f32, 100), size: part_size(condition.as_deref()), limb, hurts: p.damage_mult, share: whole(p.health_percent as f32, 100), sever_flags, explode_pct }, vec![node])),
            }
        }
        out
    }
}
impl Tales<'_> {
    /// The animation of somebody who reloads this weapon.
    pub(crate) fn reload_file(&self, id: u32) -> Option<String> {
        let w = self.fight.weapon(FormId(id))?;
        let prefix = fnv_actor::weapon::AnimType::from_name(w.anim_type.as_deref()?)?.prefix();
        Some(format!("meshes\\characters\\_male\\{prefix}{}.kf", w.reload_anim.as_deref()?.to_ascii_lowercase()))
    }

    /// The animation of somebody who strikes with it.
    pub(crate) fn swing_file(&self, id: u32) -> Option<String> {
        let prefix = fnv_actor::weapon::AnimType::from_name(self.fight.weapon(FormId(id))?.anim_type.as_deref()?)?.prefix();
        self.game.strike("meshes\\characters\\_male\\skeleton.nif", prefix).map(|s| s.0)
    }

    pub(super) fn seconds(&self, id: FormId) -> Option<f32> {
        self.fight.weapon(id).map(seconds)
    }

    /// What this weapon does; `item` is left open.
    pub(super) fn weapon(&self, id: FormId) -> Weapon {
        let (Some(w), Some(shot)) = (self.fight.weapon(id), self.fight.chain(id, None)) else {
            return Weapon { pellets: 1, reach: 100, reload: RELOAD, part: NO_BODY, ..Default::default() };
        };
        // Beyond its distance nobody shoots what bursts (NVForever, docs/design/combat-ai.md 18.5).
        let flies = shot.projectile.and_then(|p| self.fight.projectiles.get(&p)).filter(|p| !p.has("Explosion")).map_or(0.0, |p| p.range);
        weapon(w, flies, !self.people.actors.weapons.get(&id).is_some_and(|w| w.not_for_npcs))
    }

    /// How this weapon flies when it leaves the hand, if it does.
    pub(super) fn thrown(&self, id: FormId) -> Option<Throw> {
        let (w, shot) = (self.fight.weapon(id)?, self.fight.chain(id, None)?);
        let p = self.fight.projectiles.get(&shot.projectile?)?;
        thrown(w, p, p.explosion.filter(|_| p.has("Explosion")).and_then(|e| self.fight.explosions.get(&e)))
    }

    /// The blast of what is thrown.
    pub(crate) fn blast_of(&self, id: u32) -> Option<FormId> {
        let p = self.fight.projectiles.get(&self.fight.chain(FormId(id), None)?.projectile?)?;
        p.explosion.filter(|_| p.has("Explosion"))
    }

    /// What these rounds change, if anything.
    pub(super) fn rounds(&self, id: FormId) -> Option<Ammo> {
        let a = self.fight.ammo_stats(id)?;
        let effects: Vec<&AmmoEffect> = a.effects.iter().filter_map(|e| self.fight.ammo_effects.get(e)).collect();
        Some(rounds(a.projectiles_per_shot, &effects)).filter(|out| *out != rounds(0, &[]))
    }

    /// How this is worn out, if it is.
    pub(super) fn wears(&self, id: FormId) -> Option<Wear> {
        if let Some(w) = self.fight.weapon(id) {
            const THROWN: u8 = 9;
            return Some(weapon_wears(&Rules::from_forms(&self.fight), w)).filter(|now| now.health > 0 && now.costs[1] > 0.0 && kind(w) < THROWN);
        }
        if let Some(a) = self.fight.ammo_stats(id) {
            let effects: Vec<&AmmoEffect> = a.effects.iter().filter_map(|e| self.fight.ammo_effects.get(e)).collect();
            return Some(rounds_wear(&effects)).filter(|w| w.costs != [1.0, 0.0]);
        }
        let a = self.fight.armor_stats(id)?;
        let covers = u16::from(a.covers_head()) * story::COVERS_HEAD | u16::from(a.covers_body()) * story::COVERS_BODY;
        (a.health > 0 && covers != 0).then(|| Wear { health: whole(a.health as f32, 65535), covers, costs: [1.0, 0.0], ..Default::default() })
    }

    /// What killing one of this level is worth.
    pub(super) fn worth(&self, creature: bool, level: u8) -> u16 {
        let of = |name: String, otherwise: f32| self.fight.setting(&name).unwrap_or(otherwise);
        let (who, reward) = if creature { ("Creature", "Opponent") } else { ("NPC", "NPC") };
        let classes: [(&str, f32, f32); 5] = if creature {
            [("VeryEasy", 1.0, 1.0), ("Easy", 3.0, 5.0), ("Average", 6.0, 10.0), ("Hard", 9.0, 25.0), ("VeryHard", 12.0, 50.0)]
        } else {
            [("VeryEasy", 0.0, 0.0), ("Easy", 1.0, 10.0), ("Average", 7.0, 20.0), ("Hard", 10.0, 30.0), ("VeryHard", 13.0, 50.0)]
        };
        let class = classes.iter().find(|(c, most, _)| f32::from(level) <= of(format!("iXPLevelKill{who}{c}"), *most)).unwrap_or(&classes[4]);
        whole(of(format!("iXPRewardKill{reward}{}", class.0), class.2), 65535)
    }
}

/// When a blow of this animation hits, and when the next can begin; in seconds.
pub(crate) fn beats(m: &Motion) -> Option<(f32, f32)> {
    let word = |w: &str| m.words.iter().find(|(_, t)| t.trim().to_ascii_lowercase().starts_with(w)).map(|(t, _)| *t);
    Some((word("hit")?, word("a:").unwrap_or(m.length)))
}

impl Game {
    /// How somebody with this skeleton strikes with what its files are named by: `h2h` the bare hands or its own claws and teeth.
    pub(crate) fn strike(&self, skeleton: &str, with: &str) -> Option<(String, f32, f32)> {
        let folder = skeleton.rsplit_once('\\').map_or("", |s| s.0).to_ascii_lowercase();
        let begins = format!("{folder}\\{with}attack");
        let mut all = self.files(|p| p.starts_with(&begins) && p.ends_with(".kf"));
        // An ordinary blow before one that takes long to come, and the shortest name before its variants.
        all.sort_by_key(|p| (p.contains("power") || p.contains("throw"), !p.contains("attackright") && !p.contains("attackleft"), p.len(), p.clone()));
        all.into_iter().find_map(|p| self.motion(&p).ok().and_then(|m| beats(&m)).map(|(hits, next)| (p, hits, next)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_combat::damage::{self, Attacker, EntryOps, HitInput, HitPart, NoPerks, PerkHooks, PerkOp, Target};
    use fnv_combat::spread::{self, Stance};
    use fnv_combat::tuning::CombatTuning;
    use playcheck::fight;
    use rand_chacha::rand_core::{RngCore, SeedableRng};

    struct Chance(rand_chacha::ChaCha8Rng);
    impl Chance {
        fn part(&mut self) -> f32 {
            (self.0.next_u32() >> 8) as f32 / 16_777_216.0
        }
        fn to(&mut self, most: f32) -> f32 {
            self.part() * most
        }
        fn whole(&mut self, below: u32) -> u32 {
            self.0.next_u32() % below
        }
        /// Yes once in so many times.
        fn once(&mut self, of: u32) -> bool {
            self.whole(of) == 0
        }
        fn one<T: Copy>(&mut self, of: &[T]) -> T {
            of[self.whole(of.len() as u32) as usize]
        }
    }

    fn some_weapon(c: &mut Chance) -> WeaponStats {
        let anim = c.one(&["Hand to Hand", "Melee (1 Hand)", "Melee (2 Hand)", "Pistol - Ballistic (1 Hand)", "Rifle - Ballistic (2 Hand)", "Rifle - Automatic (2 Hand)", "Handle (2 Hand)"]);
        WeaponStats {
            anim_type: Some(anim.into()),
            base_damage: c.whole(150) as i32,
            automatic: c.once(3),
            fire_rate: c.to(12.0),
            projectile_count: 1 + c.whole(9),
            min_spread: c.to(4.0),
            strength_req: c.whole(11),
            skill_req: c.whole(101),
            crit_damage: c.whole(80),
            crit_mult: if c.once(5) { 0.0 } else { c.to(3.0) },
            resist: c.once(4).then(|| "Energy Resistance".into()),
            flags: if c.once(8) { vec!["Ignores Normal Weapon Resistance".into()] } else { vec![] },
            ..Default::default()
        }
    }
    fn some_effects(c: &mut Chance) -> Vec<AmmoEffect> {
        let one = |c: &mut Chance| {
            let kind = c.one(&["Damage Mod", "DT Mod", "DR Mod", "Spread Mod"]);
            let (operation, value) = match c.whole(3) { 0 => ("Add", c.to(10.0)), 1 => ("Subtract", c.to(20.0)), _ => ("Multiply", c.to(3.0)) };
            AmmoEffect { edid: None, name: None, kind: Some(kind.into()), operation: Some(operation.into()), value }
        };
        (0..c.whole(5)).map(|_| one(c)).collect()
    }
    /// Entries of perks at these points, as the traits have them: some none, some two.
    fn some_perks(c: &mut Chance, points: &[u8]) -> EntryOps {
        let one = |c: &mut Chance| {
            let op = match c.whole(3) { 0 => PerkOp::Mul(c.to(2.0)), 1 => PerkOp::Add(c.to(10.0) - if points == [34] { 0.0 } else { 5.0 }), _ => PerkOp::Mul(1.0) };
            (c.one(points), op, String::new())
        };
        EntryOps((0..c.whole(3)).map(|_| one(c)).collect())
    }
    fn folded(all: &[(u8, PerkOp, String)], point: u8) -> [f32; 2] {
        all.iter().filter(|e| e.0 == point).fold([1.0, 0.0], |[times, plus], (_, op, _)| match op {
            PerkOp::Mul(x) => [times * x, plus * x],
            PerkOp::Add(x) => [times, plus + x],
            _ => unreachable!(),
        })
    }
    fn near(a: f32, b: f32, what: &str) {
        assert!((a - b).abs() <= 1e-3 + 1e-4 * a.abs().max(b.abs()), "{what}: theirs {a}, ours {b}");
    }

    /// The engine's rules (`runtime/play/fight.cpp`) against NVForever's, which were measured in the original.
    #[test]
    fn ten_thousand_hits_and_shots_are_as_nvforevers() {
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(7));
        let tuning = CombatTuning::default();
        let (mut critical, mut stopped, mut harmless) = (0, 0, 0);
        for i in 0..10_000 {
            let mut rules = Rules::defaults();
            if c.once(2) {
                (rules.damage_skill_base, rules.damage_skill_mult, rules.damage_weapon_mult) = (c.part(), c.part(), 0.5 + c.part());
                (rules.max_armor_rating, rules.crit_luck_base, rules.crit_luck_mult) = (50.0 + c.to(50.0), c.to(5.0), c.to(2.0));
                (rules.sneak_mult_gun, rules.sneak_mult_melee, rules.wobble_to_skill) = (1.0 + c.to(3.0), 1.0 + c.to(5.0), c.part());
            }
            let set = story::Settings { fight: from(&rules, 40.0), ..Default::default() }.numbers();
            let (w, effects) = (some_weapon(&mut c), some_effects(&mut c));
            let effects: Vec<&AmmoEffect> = effects.iter().collect();
            let given = (c.once(2)).then_some(&effects[..]);
            let theirs = given.unwrap_or(&[]);
            let ours = given.map(|e| rounds(0, e));
            let arm = c.one(&[1.0, 1.0, 1.0, 0.5, 0.0]);
            let a = Attacker { skill: c.to(120.0), strength: (1 + c.whole(12)) as f32, luck: (1 + c.whole(10)) as f32, unarmed_skill: c.to(100.0), arm_condition: arm, sneaking: c.once(6), creature: c.once(4), crit_chance_bonus: if c.once(3) { c.to(20.0) } else { 0.0 }, in_vats: c.once(3), ..Default::default() };
            let t = Target { dt: c.to(30.0), dr: if c.once(2) { 0.0 } else { c.to(110.0) }, child: c.once(30), unaware: c.once(4), resist: if c.once(2) { 0.0 } else { c.to(120.0) }, ..Default::default() };
            let part = HitPart { damage_mult: c.one(&[1.0, 1.0, 2.0, 0.75]), head: c.once(4) };
            let (condition, roll) = (if c.once(2) { 1.0 } else { c.part() }, c.part());
            let n = w.projectile_count;
            let input = HitInput { weapon: &w, projectiles: n, condition, ammo_effects: theirs, part: part.clone(), power: if c.once(3) { 0.5 + c.to(2.0) } else { 1.0 } };
            let (mine_do, its) = (some_perks(&mut c, &[0, 2]), some_perks(&mut c, &[56]));
            let d = damage::hit(&rules, &tuning, &input, &a, &t, &mine_do, &its, roll);
            let mine = weapon(&w, 0.0, true);
            let h = fight::Hit { damage: w.base_damage as f32, condition, pellets: n as i32, part: part.damage_mult, head: part.head.into(), odds: fight::Odds { damage: folded(&mine_do.0, 0), critical: folded(&mine_do.0, 2), threshold: folded(&its.0, 56), chance: a.crit_chance_bonus, cut: 0.0 }, aimed: if a.in_vats { rules.vats_crit_bonus } else { 0.0 }, times: input.power };
            let who = fight::Attacker { skill: a.skill, strength: a.strength, luck: a.luck, hands: a.unarmed_skill, arm, sneaks: a.sneaking.into(), creature: a.creature.into() };
            let target = fight::Target { threshold: t.dt, resistance: t.dr, resist: t.resist, safe: t.child.into(), unaware: t.unaware.into() };
            let got = fight::hurt_by(&set, &mine, ours.as_ref(), &h, &who, &target, roll);
            // A perk that takes more off than there was would make NVForever's hit heal; no perk of the game does, and ours never heals.
            near(d.dealt.max(0.0), got.health, &format!("hit {i}"));
            if !t.child {
                assert_eq!((d.critical, d.armour_penetrated), (got.critical != 0, got.through != 0), "hit {i}: {d:?}");
            }
            // What the limb feels of it: NVForever's `limb_damage`, and what `damage_limb` makes of that.
            let (limbs, most, share, adjust) = (c.whole(300), 1.0 + c.to(500.0), 1 + c.whole(100), some_perks(&mut c, &[6]));
            let feels = d.limb_damage(limbs as f32 / 100.0) * 0.5;
            let [times, plus] = folded(&adjust.0, 6);
            near((feels * times + plus).max(0.0) / (most * share as f32 / 100.0) * 100.0, fight::limb_loses(got.health / h.part, limbs as i32, 0.5, [times, plus], most, share as i32), "a limb");
            critical += u32::from(d.critical);
            stopped += u32::from(!d.armour_penetrated);
            harmless += u32::from(d.dealt == 0.0);
            near(damage::crit_chance(&rules, &w, &a, &NoPerks, &NoPerks), fight::critical_chance(&set, &mine, a.luck, a.crit_chance_bonus) + h.aimed, "chance");

            let (left, right, hurt) = (c.once(3), c.once(3), c.once(4));
            let s = Stance { left_arm_crippled: left, right_arm_crippled: right, head_crippled: hurt, aiming: c.once(2), moving: c.once(2), running: c.once(2), sneaking: c.once(3), airborne: c.once(9), skill: c.to(120.0), strength: c.to(12.0), ..Default::default() };
            let actor = spread::actor_spread(&rules, &tuning, &w, &s);
            let odd = some_perks(&mut c, &[34]);
            let cone = spread::cone_deg(odd.gun_spread(actor), 0.0, &w, theirs);
            let (broken, arm) = fight::broken(&broken_by(&rules, |_, usual| usual), i32::from(hurt) | i32::from(left) << 2 | i32::from(right) << 3, &mine);
            near(damage::arm_condition(&w, left, right), arm, "an arm");
            let stance = fight::Stance { broken, aims: s.aiming.into(), moves: s.moving.into(), runs: s.running.into(), sneaks: s.sneaking.into(), flies: s.airborne.into(), skill: s.skill, strength: s.strength, odds: folded(&odd.0, 34) };
            near(cone, fight::cone_of(&set, &mine, ours.as_ref(), &stance).to_degrees(), "cone");
            let ahead = { let [x, y, z] = [0; 3].map(|_| c.part() - 0.5); let n = (x * x + y * y + z * z).sqrt().max(1e-3); [x / n, y / n, z / n] };
            let (u, v, cone) = (c.part(), c.part(), cone.min(60.0));
            let got = fight::scatter(ahead, cone.to_radians(), u, v);
            // Which way is up may be another; how far from the middle must not.
            let off = |d: [f32; 3]| (0..3).map(|i| d[i] * ahead[i]).sum::<f32>().clamp(-1.0, 1.0).acos();
            assert!((off(spread::spread_dir(ahead, cone, u, v)) - off(got)).abs() < 2e-3, "shot {i}");
        }
        assert!(critical > 500 && stopped > 500 && harmless > 100, "{critical} critical, {stopped} stopped, {harmless} harmless");
    }

    /// 26.1 and 26.2: what a shot costs a weapon with any rounds, what a hit costs armour, and what worn armour still stops (`runtime/story/wear.cpp`).
    #[test]
    fn ten_thousand_things_wear_as_nvforevers() {
        use fnv_combat::condition;
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(26));
        let mut thin = 0;
        for i in 0..10_000 {
            let mut rules = Rules::defaults();
            (rules.damage_to_weapon_value, rules.damage_to_armor_percentage) = (c.part(), c.part());
            let mut w = some_weapon(&mut c);
            w.damage_to_weapon_mult = c.once(2).then(|| c.part());
            let effects: Vec<AmmoEffect> = (0..c.whole(4)).map(|_| AmmoEffect { kind: Some(c.one(&["Weapon Condition Mod", "Damage Mod"]).into()), operation: Some(c.one(&["Add", "Subtract", "Multiply"]).into()), value: c.to(3.0), ..Default::default() }).collect();
            let effects: Vec<&AmmoEffect> = effects.iter().collect();
            let (through, stops, left) = (c.to(200.0), c.to(40.0), c.part());
            let set = story::Settings { armour_wears: rules.damage_to_armor_percentage, ..Default::default() }.numbers();
            let got = storycheck::wear(&weapon_wears(&rules, &w), Some(&rounds_wear(&effects)), &set, through, stops, left);
            near(condition::weapon_wear(&rules, &w, &effects), got[0], &format!("shot {i}"));
            near(condition::armor_wear(&rules, through, stops), got[1], &format!("hit {i}"));
            near(condition::armor_mult(left), got[2], &format!("armour {i}"));
            thin += u32::from(got[2] < 1.0);
            // Mending takes another one that is as new: whatever the skill, all is made good.
            assert!(fnv_game::repair::merged_condition(&fnv_game::repair::MergeSettings::default(), left, 1.0, c.to(100.0)) >= 1.0);
        }
        assert!(thin > 3000);
    }

    /// 23.3: the chance of an aimed shot or blow, how far a blow reaches, bursts, points that come back, and where a miss goes (`runtime/play/aimed.cpp`).
    #[test]
    fn ten_thousand_aimed_shots_are_as_nvforevers() {
        use fnv_combat::vats::{self, HitInputs};
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(43));
        let (mut most, mut between, mut long) = (0, 0, 0);
        for i in 0..10_000 {
            let mut rules = Rules::defaults();
            if c.once(2) {
                (rules.vats_hit.max_chance, rules.vats_hit.hit_chance_mult, rules.vats_hit.spread_mult) = (50.0 + c.to(50.0), c.to(2.0), c.to(2.0));
                (rules.vats_melee_reach_mult, rules.vats_melee_max_distance, rules.ap_restore_rate) = (c.to(4.0), c.to(600.0), c.to(0.5));
                rules.vats_classic.player_damage_mult = c.to(1.5);
            }
            let ours = aimed(&rules);
            let set = story::Settings { fight: from(&rules, 40.0), ..Default::default() }.numbers();
            let mut w = some_weapon(&mut c);
            w.reach = c.whole(300) as f32 / 100.0; // as fine as our files have it
            // One without a rate of its own shoots as often as its attack says; NVForever has no burst for it then.
            w.fire_rate += 0.1;
            let (mine, effects) = (weapon(&w, 0.0, true), some_effects(&mut c));
            let effects: Vec<&AmmoEffect> = effects.iter().collect();
            let given = (c.once(2)).then_some(&effects[..]);
            let (left, right, hurt) = (c.once(3), c.once(3), c.once(4));
            let s = Stance { left_arm_crippled: left, right_arm_crippled: right, head_crippled: hurt, aiming: c.once(2), moving: c.once(2), running: c.once(2), sneaking: c.once(3), airborne: c.once(9), skill: c.to(120.0), strength: c.to(12.0), ..Default::default() };
            let odd = some_perks(&mut c, &[34]);
            let cone = spread::cone_deg(odd.gun_spread(spread::vats_actor_spread(&rules, &CombatTuning::default(), &w, &s)), 0.0, &w, given.unwrap_or(&[]));
            let broken = fight::broken(&broken_by(&rules, |_, usual| usual), i32::from(hurt) | i32::from(left) << 2 | i32::from(right) << 3, &mine).0;
            let mut got = playcheck::aimed::cone(&set, &mine, given.map(|e| rounds(0, e)).as_ref(), s.skill, s.strength, folded(&odd.0, 34), broken);
            near(cone, got.to_degrees(), "an aimed cone");

            let blow = damage::AttackKind::of(&w) != damage::AttackKind::Gun;
            if blow {
                got = -1.0;
            }
            let part = HitInputs { base: c.whole(101) as f32, size: c.one(&[1.0, 0.89, 0.84, 0.91, 0.32]), skill: s.skill, distance: c.to(5000.0), cone_deg: (!blow).then_some(cone) };
            let hits = some_perks(&mut c, &[8]);
            let theirs = vats::final_chance(vats::raw_chance(&part, &rules.vats_hit), |x| hits.entry(8, x), None, &rules.vats_hit);
            let a = playcheck::aimed::Aimed { base: part.base, size: part.size, far: part.distance, cone: got, skill: part.skill };
            let shown = playcheck::aimed::chance(&ours, &a, folded(&hits.0, 8));
            near(theirs, shown, &format!("chance {i}, {part:?}"));
            most += u32::from(shown == ours.most);
            between += u32::from(shown > 1.0 && shown < ours.most);

            let burst = playcheck::aimed::burst(&mine, seconds(&w));
            let theirs = vats::AttackStyle::of(&w, blow, false).shots_per_mark();
            // Between two numbers of rounds both are right.
            let edge = ((w.fire_rate * vats::BURST_TIME).fract() - 0.5).abs() < 1e-4;
            assert!(edge || theirs == burst as u32, "{i}: {theirs} rounds a burst, not {burst}, at {} a second", w.fire_rate);
            long += u32::from(burst > 3);
            near(damage::vats_melee_reach(&rules, &w, 1.0), playcheck::aimed::reach(&set, &ours, &mine), "the reach of an aimed blow");
            let (missing, all, dt) = (c.to(100.0), c.to(120.0) - 10.0, c.part());
            near(vats::restored_damage(missing, all, rules.ap_restore_rate, dt), playcheck::aimed::back(&ours, missing, all, dt), "points that come back");
            near(vats::playback_damage(100.0, &rules.vats_classic), 100.0 * ours.borne, "a hit on the player");

            let (eye, at) = ([0; 3].map(|_| c.to(3000.0)), [0; 3].map(|_| c.to(3000.0)));
            let (u, v) = (c.part(), c.part());
            let (his, my) = (vats::miss_point(eye, at, u, v), playcheck::aimed::miss(eye, at, u, v));
            let steep = (at[2] - eye[2]).abs() > 0.98 * (0..3).map(|k| (at[k] - eye[k]).powi(2)).sum::<f32>().sqrt();
            // Straight up or down there is no side; it must only be as far beside.
            assert!(steep || (0..3).all(|k| (his[k] - my[k]).abs() < 0.05), "{i}: a miss at {his:?}, not {my:?}");
            let off = (0..3).map(|k| (my[k] - at[k]).powi(2)).sum::<f32>().sqrt();
            assert!((44.9..80.1).contains(&off), "{i}: {off} beside");
            let (his, my) = (vats::throw_miss_point(at, u, v), playcheck::aimed::beside(at, u, v));
            assert!((0..3).all(|k| (his[k] - my[k]).abs() < 0.05), "{i}: a throw goes to {his:?}, not {my:?}");
        }
        for up in [100.0, -100.0] {
            let off = playcheck::aimed::miss([5.0, 5.0, 0.0], [5.0, 5.0, up], 0.5, 0.3);
            assert!((off[2] - up).abs() < 0.01 && ((off[0] - 5.0).hypot(off[1] - 5.0) - 62.5).abs() < 0.01, "{off:?}");
        }
        assert!(most > 500 && between > 2_000 && long > 200, "{most} {between} {long}");
    }

    /// 23.3, 23.4: what can be queued.
    #[test]
    fn a_thousand_queues_are_as_nvforevers() {
        use fnv_combat::vats::{MarkQueue, Refusal};
        use playcheck::aimed::{No, Queue};
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(47));
        let mut seen = [0; 4];
        for i in 0..1_000 {
            let (loaded, uses, burst) = (c.whole(40), c.whole(4), c.one(&[1, 1, 3, 5, 8]));
            // Whole costs and points: then sums can be exactly what there is.
            let (cost, points) = ((1 + c.whole(40)) as f32, c.whole(260) as f32);
            let mut theirs = MarkQueue::bursts(cost, uses, burst, loaded);
            let mut ours = Queue::new(loaded as i32, uses as i32, burst as i32);
            for _ in 0..60 {
                if c.once(4) {
                    theirs.pop();
                    ours.take();
                } else if theirs.len() == 16 {
                    if theirs.check(points).is_ok() {
                        assert_eq!(ours.add(1, 0, cost, points), Err(No::Full));
                        seen[3] += 1;
                    }
                } else {
                    let want = theirs.push(fnv_sim::FormId(1), Some(0), points).map(|_| ()).map_err(|r| if r == Refusal::Rounds { No::Rounds } else { No::Points });
                    assert_eq!(ours.add(1, 0, cost, points), want, "queue {i}");
                    seen[match want { Ok(()) => 0, Err(No::Points) => 1, _ => 2 }] += 1;
                }
                assert_eq!(ours.rounds(), theirs.marks().iter().map(|m| m.shots as i32).collect::<Vec<_>>(), "queue {i}");
                assert_eq!(ours.next(), theirs.next_shots() as i32);
                near(theirs.reserved(), ours.reserved(), "what is reserved");
                assert!(ours.reserved() <= points + 1e-3 && ours.rounds().iter().sum::<i32>() * uses.max(1) as i32 <= loaded as i32);
            }
        }
        assert!(seen.iter().all(|n| *n > 100), "{seen:?}");
    }

    /// What a guard stops (`runtime/play/fight.cpp`), and from where, against NVForever's rules.
    #[test]
    fn ten_thousand_guarded_blows_are_as_nvforevers() {
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(13));
        let mut front = 0;
        for i in 0..10_000 {
            let tuning = CombatTuning { block: if c.once(2) { CombatTuning::default().block } else { c.to(1.4) - 0.2 }, ..Default::default() };
            let set = story::Settings { blast: bursts(&tuning, &MineRules::default()), ..Default::default() }.numbers();
            let dealt = c.to(300.0);
            near(damage::blocked(&tuning, dealt), fight::blocked(&set, dealt), "a blow on a guard");
            let some = |c: &mut Chance| if c.once(50) { [0.0; 2] } else { let (s, r) = (c.to(6.3).sin_cos(), 0.01 + c.to(200.0)); [s.1 * r, s.0 * r] };
            let facing = some(&mut c);
            let mut goes = some(&mut c);
            if c.once(5) {
                // As near to a right angle as numbers go, a little to either side.
                let off = (c.part() - 0.5) * 1e-3;
                goes = [facing[1] + facing[0] * off, -facing[0] + facing[1] * off];
            }
            let theirs = damage::from_front(facing, [goes[0], goes[1], c.part() - 0.5]);
            let across = (facing[0] * goes[0] + facing[1] * goes[1]).abs() < 3e-6 * facing[0].hypot(facing[1]) * goes[0].hypot(goes[1]);
            assert!(across || theirs == fight::from_front(facing, goes), "case {i}: {facing:?} struck along {goes:?}: {theirs}");
            front += u32::from(theirs);
        }
        assert!((3_000..7_000).contains(&front), "{front}");
    }

    /// Blasts and what waits for somebody (`runtime/play/fight.cpp`) against NVForever's rules.
    #[test]
    fn ten_thousand_blasts_and_fuses_are_as_nvforevers() {
        use fnv_combat::mine::Setter;
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(17));
        let (mut out_of_reach, mut stopped) = (0, 0);
        for i in 0..10_000 {
            let mut rules = Rules::defaults();
            let (mut tuning, mut mine) = (CombatTuning::default(), MineRules::default());
            if c.once(2) {
                rules.max_armor_rating = 50.0 + c.to(50.0);
                tuning.explosion_edge = c.part();
                (mine.delay_min, mine.exterior_radius_mult) = (c.part(), 1.0 + c.part());
            }
            let set = story::Settings { fight: from(&rules, 40.0), blast: bursts(&tuning, &mine), ..Default::default() }.numbers();
            let (damage, radius) = (c.to(400.0), if c.once(20) { 0.0 } else { c.to(900.0) });
            let (far, dt, dr) = (c.to(radius * 1.2 + 1.0), c.to(30.0), if c.once(2) { 0.0 } else { c.to(110.0) });
            let (his, its) = (some_perks(&mut c, &[0]), some_perks(&mut c, &[56]));
            let there = damage::explosion_damage(&tuning, damage, radius, far);
            let d = damage::blast_hit(&rules, &tuning, there, dt, dr, &his, &its);
            let h = fight::Hit { damage: 0.0, condition: 1.0, pellets: 1, part: 1.0, head: 0, odds: fight::Odds { damage: folded(&his.0, 0), threshold: folded(&its.0, 56), ..Default::default() }, aimed: 0.0, times: 1.0 };
            let got = fight::blast_hurt(&set, damage, radius, far, &h, dt, dr);
            // Where nothing is left of it, no perk makes something again: nobody is hit there.
            near(if there > 0.0 { d.dealt } else { 0.0 }, got, &format!("blast {i}"));
            out_of_reach += u32::from(there == 0.0);
            stopped += u32::from(there > 0.0 && d.dealt < d.modified * 0.5);

            let p = ProjectileStats { alt_trigger_timer: c.to(5.0), ..Default::default() };
            let skill = c.to(130.0);
            for (who, me, creature) in [(Setter::Player, true, false), (Setter::Npc, false, false), (Setter::Creature, false, true)] {
                near(mine.fuse_by(&p, who, skill).0, fight::fuse_of(&set, p.alt_trigger_timer, skill, me, creature), "a fuse");
            }
        }
        assert!(out_of_reach > 1_000 && stopped > 500, "{out_of_reach} {stopped}");
    }

    /// 11.43: which of the weapons of its body a creature uses (`runtime/play/fight.cpp`) against NVForever's choice.
    #[test]
    fn a_hundred_thousand_choices_among_grown_weapons_are_as_nvforevers() {
        use fnv_combat::body_weapon::{choose, next_turn, Arm};
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(41));
        let mut seen = [0; 4];
        for i in 0..100_000 {
            let n = 1 + c.whole(4) as usize;
            let arms: Vec<Arm> = (0..n).map(|k| {
                let min = if c.once(4) { 0.0 } else { c.to(600.0) };
                let blast = if c.once(3) { c.to(700.0) } else { 0.0 };
                Arm { melee: false, min_range: min, max_range: if c.once(6) { 0.0 } else { min + c.to(1500.0) }, blast, dps: c.to(500.0) + k as f32 * 0.01, usable: true }
            }).collect();
            let ours: Vec<_> = arms.iter().map(|a| fight::Grown { least: a.min_range, most: a.max_range, blast: a.blast, a_second: a.dps }).collect();
            let far = c.to(2500.0);
            let now = if c.once(3) { None } else { Some(c.whole(n as u32) as usize) };
            let first = choose(&arms, far, now).unwrap();
            assert_eq!(fight::grown_for(&ours, far, now, false), first, "{i}: {far} from {now:?} among {arms:?}");
            seen[0] += usize::from(now == Some(first));
            seen[1] += usize::from(now.is_some_and(|n| n != first));
            if let Some(n) = now {
                let turn = next_turn(&arms, far, now);
                assert_eq!(fight::grown_for(&ours, far, now, true), turn.unwrap_or(n), "{i}: a turn, {far} from {n} among {arms:?}");
                seen[2 + usize::from(turn.is_some())] += 1;
            }
        }
        assert!(seen.iter().all(|n| *n > 5_000), "{seen:?}");
    }

    /// 11.46: whether somebody leaves their enemy for another, in both engines.
    #[test]
    fn a_hundred_thousand_fighters_choose_their_enemy_as_nvforevers() {
        use fnv_sim::FormId;
        use fnv_game::{awareness::{Awareness, Target}, detection::Band};
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(46));
        let mut seen = [0; 4];
        for i in 0..100_000 {
            let mut a = Awareness { at: Some([0.0; 3]), committed: c.once(2), ..Default::default() };
            let all: Vec<(f32, f32)> = (0..2 + c.whole(4)).map(|_| (c.to(200.0) - 20.0, c.to(3000.0) * c.part())).collect();
            for (k, &(value, far)) in all.iter().enumerate() {
                let way = c.to(6.3);
                let at = [far * way.cos(), far * way.sin(), 0.0];
                a.targets.insert(FormId(k as u32 + 1), Target { band: Band::Detected, value: value.into(), at, detected: Some(1.0), hidden_since: None });
            }
            a.fighting = Some(FormId(1));
            let theirs = a.own_target().unwrap().0.0 as usize - 1;
            let best = (1..all.len()).max_by(|&x, &y| all[x].0.total_cmp(&all[y].0)).unwrap();
            let turns = fight::turns_to(all[0].0, all[0].1, all[best].0, all[best].1, if a.committed { c.to(4.99) } else { 5.0 + c.to(60.0) });
            assert_eq!(if turns { best } else { 0 }, theirs, "{i}: {all:?}, committed {}", a.committed);
            seen[usize::from(turns) + 2 * usize::from(a.committed)] += 1;
        }
        println!("stays, turns, and both within five seconds: {seen:?}");
        assert!(seen.iter().all(|n| *n > 5_000), "{seen:?}");
    }

    /// How well somebody is noticed (`runtime/play/notice.cpp`) against NVForever's formula.
    #[test]
    fn ten_thousand_are_noticed_as_nvforever_says() {
        use fnv_game::detection::{Pair, Settings, Situation};
        let numbers = |s: &Settings| {
            let all = [
                s.base_value, s.skill_mult, s.max_distance, s.exterior_distance_mult, s.attenuation_exponent, s.sound_los_mult, s.boot_weight_base,
                s.boot_weight_mult, s.running_mult, s.action_mult, s.sounds_mult, s.light_move_mult, s.light_run_mult, s.light_mod, s.light_mult,
                s.stealthboy_mult, s.night_eye_bonus, s.perception_skill_min, s.perception_skill_max, s.alert_mod, s.sleep_bonus, s.combat_mod,
                s.level_bonus, s.start_bonus, s.start_bonus_level_penalty, s.medium_armor_penalty, s.heavy_armor_penalty, s.noticed_min, s.seen_min,
                s.view_cone_half, s.sound_loud, s.sound_normal, s.sound_silent,
            ];
            let mut out = [super::notice(|_, usual| usual)[33]; 34];
            out.iter_mut().zip(all).for_each(|(o, v)| *o = v as f32);
            out
        };
        assert_eq!(numbers(&Settings::default()), super::notice(|_, usual| usual), "the names stand in another order than the numbers");
        let mut c = Chance(rand_chacha::ChaCha8Rng::seed_from_u64(11));
        let (mut bands, mut worst) = ([0; 3], 0.0f64);
        for i in 0..10_000 {
            let mut s = Settings::default();
            if c.once(2) {
                (s.base_value, s.max_distance, s.attenuation_exponent) = (f64::from(-c.to(50.0)), 1000.0 + f64::from(c.to(3000.0)), 1.0 + f64::from(c.to(2.0)));
                (s.stealthboy_mult, s.light_mod, s.noticed_min, s.seen_min) = (f64::from(c.part()), f64::from(c.to(20.0)), f64::from(-30.0 + c.to(20.0)), f64::from(c.to(10.0)));
            }
            let class = c.whole(3);
            let level = c.one(&[None, Some(SoundLevel::Loud), Some(SoundLevel::Normal), Some(SoundLevel::Silent)]);
            let p = Pair {
                detector_perception: (1 + c.whole(10)).into(), detector_level: (1 + c.whole(50)).into(), detector_night_eye: c.once(8), target_sneak: c.whole(101).into(),
                target_level: (1 + c.whole(50)).into(), target_invisible: c.once(8), target_armor_weight: f64::from(c.to(50.0)),
                target_armor_class: [ArmorClass::Light, ArmorClass::Medium, ArmorClass::Heavy][class as usize], ignore_running: false, target_sound_level: level,
            };
            let t = Situation {
                distance: f64::from(c.to(6000.0) * c.part()), exterior: c.once(2), line_of_sight: !c.once(3), in_view: !c.once(3), light: f64::from(c.to(100.0)), moving: c.once(2),
                running: c.once(3), sneaking: c.once(2), action_sound: c.one(&[0.0, 0.0, 10.0, 50.0, 100.0]), detector_alert: c.once(3), detector_asleep: c.once(6),
                in_combat_with_someone_else: c.once(5), ..Default::default()
            };
            let theirs = s.evaluate(&p, &t);
            let n = fight::Noticing {
                perception: p.detector_perception as f32, level: p.detector_level as f32, sneak: p.target_sneak as f32, its_level: p.target_level as f32,
                weight: p.target_armor_weight as f32, loud: level.map_or(1.0, |l| s.level_sound(l) / s.sound_normal) as f32, act: t.action_sound as f32, far: t.distance as f32,
                light: t.light as f32, sees_in_dark: p.detector_night_eye.into(), alert: t.detector_alert.into(), asleep: t.detector_asleep.into(),
                busy: t.in_combat_with_someone_else.into(), armour: 1 + class as i32, unseen: p.target_invisible.into(), moves: t.moving.into(), runs: t.running.into(),
                sneaks: t.sneaking.into(), outdoors: t.exterior.into(), clear: t.line_of_sight.into(), ahead: t.in_view.into(),
            };
            let set = story::Settings { notice: numbers(&s), ..Default::default() }.numbers();
            let ours = fight::notice(&set, &n);
            let off = (theirs.value - f64::from(ours)).abs();
            worst = worst.max(off);
            assert!(off <= 0.01, "case {i}: theirs {theirs:?}, ours {ours}, {n:?}");
            if theirs.value.abs() > 0.01 {
                assert_eq!(fight::aware(&set, ours), theirs.band as i32, "case {i}: {theirs:?}, {ours}");
            }
            bands[theirs.band as usize] += 1;
        }
        println!("{bands:?} hidden, noticed, seen; {worst:.5} apart at most");
        assert!(bands.iter().all(|n| *n > 500), "{bands:?}");
    }
}
