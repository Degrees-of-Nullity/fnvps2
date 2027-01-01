//! The rules of the fight (`runtime/play/fight.h`).

use std::ffi::c_int;
use story::{Ammo, Weapon};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub damage: f32,
    pub condition: f32,
    pub pellets: i32,
    pub part: f32,
    pub head: i32,
    pub odds: Odds,
    /// Percent more for a critical hit, after everything else.
    pub aimed: f32,
    /// Of a special blow: everything before perks.
    pub times: f32,
}
/// What perks change; each times and plus.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Odds {
    pub damage: [f32; 2],
    pub critical: [f32; 2],
    pub threshold: [f32; 2],
    pub chance: f32,
    pub cut: f32,
}
impl Default for Odds {
    fn default() -> Odds {
        Odds { damage: [1.0, 0.0], critical: [1.0, 0.0], threshold: [1.0, 0.0], chance: 0.0, cut: 0.0 }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub skill: f32,
    pub strength: f32,
    pub luck: f32,
    pub hands: f32,
    pub arm: f32,
    pub sneaks: i32,
    pub creature: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub threshold: f32,
    pub resistance: f32,
    pub resist: f32,
    pub safe: i32,
    pub unaware: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Hurt {
    pub health: f32,
    pub critical: i32,
    pub through: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    pub aims: i32,
    pub moves: i32,
    pub runs: i32,
    pub sneaks: i32,
    pub flies: i32,
    pub skill: f32,
    pub strength: f32,
    pub odds: [f32; 2],
    /// More spread, of broken limbs.
    pub broken: f32,
}
/// One who may notice, one who may be noticed, and what is between them (`play::Noticing`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Noticing {
    pub perception: f32,
    pub level: f32,
    pub sneak: f32,
    pub its_level: f32,
    pub weight: f32,
    pub loud: f32,
    pub act: f32,
    pub far: f32,
    pub light: f32,
    pub sees_in_dark: i32,
    pub alert: i32,
    pub asleep: i32,
    pub busy: i32,
    pub armour: i32,
    pub unseen: i32,
    pub moves: i32,
    pub runs: i32,
    pub sneaks: i32,
    pub outdoors: i32,
    pub clear: i32,
    pub ahead: i32,
}
extern "C" {
    fn fight_notice(set: *const f32, n: *const Noticing) -> f32;
    fn fight_aware(set: *const f32, value: f32) -> i32;
    fn fight_hurt(set: *const f32, w: *const Weapon, rounds: *const Ammo, h: *const Hit, a: *const Attacker, t: *const Target, roll: f32, out: *mut Hurt);
    fn fight_chance(set: *const f32, w: *const Weapon, luck: f32, more: f32) -> f32;
    fn fight_broken(l: *const story::aim::Limbs, broken: c_int, w: *const Weapon, spread: *mut f32, arm: *mut f32);
    fn fight_limb(harm: f32, limbs: c_int, mine: f32, times: f32, plus: f32, most: f32, share: c_int) -> f32;
    fn fight_cone(set: *const f32, w: *const Weapon, rounds: *const Ammo, s: *const Stance) -> f32;
    fn fight_fall(set: *const f32, deep: f32) -> f32;
    fn fight_blocked(set: *const f32, health: f32) -> f32;
    fn fight_blast(set: *const f32, damage: f32, radius: f32, far: f32, h: *const Hit, threshold: f32, resistance: f32) -> f32;
    fn fight_fuse(set: *const f32, fuse: f32, skill: f32, mine: i32, creature: i32) -> f32;
    fn fight_turns(value: f32, far: f32, other: f32, other_far: f32, since: f32) -> bool;
    fn fight_grown(all: *const Grown, n: c_int, far: f32, now: c_int, spent: c_int) -> c_int;
    fn fight_front(facing: *const f32, dir: *const f32) -> bool;
    fn fight_scatter(ahead: *const f32, cone: f32, a: f32, b: f32, out: *mut f32);
}

// All calls: `set` is as long as `story::Settings::numbers` makes it, the rest is there or null where that is allowed.

#[must_use]
pub fn hurt_by(set: &[f32], w: &Weapon, rounds: Option<&Ammo>, h: &Hit, a: &Attacker, t: &Target, roll: f32) -> Hurt {
    let mut out = Hurt::default();
    unsafe { fight_hurt(whole(set), w, rounds.map_or(std::ptr::null(), std::ptr::from_ref), h, a, t, roll, &mut out) };
    out
}
#[must_use]
pub fn critical_chance(set: &[f32], w: &Weapon, luck: f32, more: f32) -> f32 {
    unsafe { fight_chance(whole(set), w, luck, more) }
}
/// In radians.
/// What broken limbs do to this weapon, a bit for each, the head's first: more spread, and how good the arms are.
#[must_use]
pub fn broken(l: &story::aim::Limbs, broken: i32, w: &Weapon) -> (f32, f32) {
    let (mut spread, mut arm) = (0.0, 0.0);
    unsafe { fight_broken(l, broken, w, &mut spread, &mut arm) };
    (spread, arm)
}
/// What a hit takes from a condition.
#[must_use]
pub fn limb_loses(harm: f32, limbs: i32, mine: f32, odds: [f32; 2], most: f32, share: i32) -> f32 {
    unsafe { fight_limb(harm, limbs, mine, odds[0], odds[1], most, share) }
}
#[must_use]
pub fn cone_of(set: &[f32], w: &Weapon, rounds: Option<&Ammo>, s: &Stance) -> f32 {
    unsafe { fight_cone(whole(set), w, rounds.map_or(std::ptr::null(), std::ptr::from_ref), s) }
}
#[must_use]
pub fn blocked(set: &[f32], health: f32) -> f32 {
    unsafe { fight_blocked(whole(set), health) }
}
/// What a fall so deep takes from somebody.
#[must_use]
pub fn fall_hurts(set: &[f32], deep: f32) -> f32 {
    unsafe { fight_fall(whole(set), deep) }
}
/// Of a blast `far` from its middle; only the odds of `h` count.
#[must_use]
pub fn blast_hurt(set: &[f32], damage: f32, radius: f32, far: f32, h: &Hit, threshold: f32, resistance: f32) -> f32 {
    unsafe { fight_blast(whole(set), damage, radius, far, h, threshold, resistance) }
}
#[must_use]
pub fn fuse_of(set: &[f32], fuse: f32, skill: f32, mine: bool, creature: bool) -> f32 {
    unsafe { fight_fuse(whole(set), fuse, skill, mine.into(), creature.into()) }
}
/// A weapon that is a part of a body: `Grown` of runtime/play/fight.h.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Grown {
    pub least: f32,
    pub most: f32,
    pub blast: f32,
    pub a_second: f32,
}
/// Whether who has fought somebody for `since` seconds leaves them for somebody else, by how well both are noticed and how far away both are.
#[must_use]
pub fn turns_to(value: f32, far: f32, other: f32, other_far: f32, since: f32) -> bool {
    unsafe { fight_turns(value, far, other, other_far, since) }
}
/// Which of them is for somebody so far away; `now` is in use, and `spent` or not.
#[must_use]
pub fn grown_for(all: &[Grown], far: f32, now: Option<usize>, spent: bool) -> usize {
    unsafe { fight_grown(all.as_ptr(), all.len() as c_int, far, now.map_or(-1, |n| n as c_int), spent.into()) as usize }
}
#[must_use]
pub fn from_front(facing: [f32; 2], dir: [f32; 2]) -> bool {
    unsafe { fight_front(facing.as_ptr(), dir.as_ptr()) }
}
#[must_use]
pub fn scatter(ahead: [f32; 3], cone: f32, a: f32, b: f32) -> [f32; 3] {
    let mut out = [0.0; 3];
    unsafe { fight_scatter(ahead.as_ptr(), cone, a, b, out.as_mut_ptr()) };
    out
}
#[must_use]
pub fn notice(set: &[f32], n: &Noticing) -> f32 {
    unsafe { fight_notice(whole(set), n) }
}
/// 0 hidden, 1 noticed, 2 seen.
#[must_use]
pub fn aware(set: &[f32], value: f32) -> i32 {
    unsafe { fight_aware(whole(set), value) }
}
fn whole(set: &[f32]) -> *const f32 {
    assert_eq!(set.len(), story::Settings::default().numbers().len());
    set.as_ptr()
}
