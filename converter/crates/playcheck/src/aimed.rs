//! The rules of aimed fire (`runtime/play/aimed.h`).

use crate::playing::{Playing, Raw};
use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr};
use story::aim::Rules;
use story::{Ammo, Form, Weapon};

/// `play::Aimed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Aimed {
    pub base: f32,
    pub size: f32,
    pub far: f32,
    /// In radians; below 0: a blow.
    pub cone: f32,
    pub skill: f32,
}
extern "C" {
    fn aimed_wrong(file: *const c_void, size: u32) -> *const c_char;
    fn aimed_cone(set: *const f32, w: *const Weapon, rounds: *const Ammo, skill: f32, strength: f32, odds: *const [f32; 2], broken: f32) -> f32;
    fn aimed_chance(r: *const Rules, a: *const Aimed, odds: *const [f32; 2]) -> f32;
    fn aimed_burst(w: *const Weapon, seconds: f32) -> c_int;
    fn aimed_beside(at: *const f32, a: f32, b: f32, out: *mut f32);
    fn aimed_miss(eye: *const f32, at: *const f32, a: f32, b: f32, out: *mut f32);
    fn aimed_reach(set: *const f32, r: *const Rules, w: *const Weapon) -> f32;
    fn aimed_back(r: *const Rules, missing: f32, all: f32, seconds: f32) -> f32;
    fn aimed_queue_size() -> u32;
    fn aimed_add(q: *mut c_void, who: u16, part: u8, chance: f32, cost: f32, points: f32, loaded: c_int, uses: c_int, burst: c_int) -> c_int;
    fn aimed_take(q: *mut c_void);
    fn aimed_count(q: *const c_void) -> c_int;
    fn aimed_rounds(q: *const c_void, i: c_int) -> c_int;
    fn aimed_next(q: *const c_void, loaded: c_int, uses: c_int, burst: c_int) -> c_int;
    fn aimed_reserved(q: *const c_void) -> f32;
    fn aimed_now(p: *const Raw, n: *mut Now);
    fn aimed_at(p: *const Raw, who: Form, part: c_int, at: *mut f32, chance: *mut f32) -> c_int;
    fn aimed_shown(p: *const Raw, who: *mut c_int, part: *mut c_int) -> c_int;
    fn aimed_event(p: *mut Raw, what: c_int, form: Form);
    fn aimed_shot(p: *const Raw, i: c_int, who: *mut c_int, part: *mut c_int, rounds: *mut c_int, chance: *mut f32) -> c_int;
    fn aimed_scene(p: *mut Raw, style: *const c_void, out: *mut AimScene);
    fn aimed_quad(p: *const Raw, i: c_int, rect: *mut c_int, color: *mut u32, texture: *mut c_int) -> c_int;
    fn aimed_quad_uv(p: *const Raw, i: c_int, rect: *mut c_int, color: *mut u32, texture: *mut c_int, uv: *mut c_int) -> c_int;
    fn aimed_style_accent(style: *const c_void) -> u32;
    fn aimed_style_wrong(style: *const c_void) -> u32;
}

/// What is wrong with an `table for aimed fire`, if anything.
pub fn check(file: &Aligned) -> Result<(), String> {
    check_sized(file, file.size)
}
/// The same when only so much of it is there.
pub fn check_sized(file: &Aligned, size: usize) -> Result<(), String> {
    assert!(size <= file.size);
    // SAFETY: so many bytes are there, on 16 bytes; the answer is a text of the engine's.
    let wrong = unsafe { aimed_wrong(file.at(), size as u32) };
    if wrong.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(wrong) }.to_string_lossy().into_owned()) }
}

// All calls: `set` is as long as `story::Settings::numbers` makes it, the rest is there or null where that is allowed.

/// In radians.
#[must_use]
pub fn cone(set: &[f32], w: &Weapon, rounds: Option<&Ammo>, skill: f32, strength: f32, odds: [f32; 2], broken: f32) -> f32 {
    assert_eq!(set.len(), story::Settings::default().numbers().len());
    unsafe { aimed_cone(set.as_ptr(), w, rounds.map_or(std::ptr::null(), std::ptr::from_ref), skill, strength, &odds, broken) }
}
#[must_use]
pub fn chance(r: &Rules, a: &Aimed, odds: [f32; 2]) -> f32 {
    unsafe { aimed_chance(r, a, &odds) }
}
#[must_use]
pub fn burst(w: &Weapon, seconds: f32) -> i32 {
    unsafe { aimed_burst(w, seconds) }
}
#[must_use]
pub fn miss(eye: [f32; 3], at: [f32; 3], a: f32, b: f32) -> [f32; 3] {
    let mut out = [0.0; 3];
    unsafe { aimed_miss(eye.as_ptr(), at.as_ptr(), a, b, out.as_mut_ptr()) };
    out
}
/// Where a throw comes down that is to miss.
#[must_use]
pub fn beside(at: [f32; 3], a: f32, b: f32) -> [f32; 3] {
    let mut out = [0.0; 3];
    unsafe { aimed_beside(at.as_ptr(), a, b, out.as_mut_ptr()) };
    out
}
#[must_use]
pub fn reach(set: &[f32], r: &Rules, w: &Weapon) -> f32 {
    assert_eq!(set.len(), story::Settings::default().numbers().len());
    unsafe { aimed_reach(set.as_ptr(), r, w) }
}
/// What is still missing of the points after some seconds.
#[must_use]
pub fn back(r: &Rules, missing: f32, all: f32, seconds: f32) -> f32 {
    unsafe { aimed_back(r, missing, all, seconds) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    Points,
    Rounds,
    Full,
}
/// `play::AimQueue`, and what a weapon has for it.
pub struct Queue {
    own: Aligned,
    pub loaded: i32,
    pub uses: i32,
    pub burst: i32,
}
impl Queue {
    #[must_use]
    pub fn new(loaded: i32, uses: i32, burst: i32) -> Queue {
        Queue { own: Aligned::new(&vec![0; unsafe { aimed_queue_size() } as usize]), loaded, uses, burst }
    }
    pub fn add(&mut self, who: u16, part: u8, cost: f32, points: f32) -> Result<(), No> {
        match unsafe { aimed_add(self.own.lines.as_mut_ptr().cast(), who, part, 50.0, cost, points, self.loaded, self.uses, self.burst) } {
            0 => Ok(()),
            1 => Err(No::Points),
            2 => Err(No::Rounds),
            _ => Err(No::Full),
        }
    }
    pub fn take(&mut self) {
        unsafe { aimed_take(self.own.lines.as_mut_ptr().cast()) }
    }
    /// How often each of them shoots.
    #[must_use]
    pub fn rounds(&self) -> Vec<i32> {
        (0..unsafe { aimed_count(self.own.at()) }).map(|i| unsafe { aimed_rounds(self.own.at(), i) }).collect()
    }
    /// How often one more would.
    #[must_use]
    pub fn next(&self) -> i32 {
        unsafe { aimed_next(self.own.at(), self.loaded, self.uses, self.burst) }
    }
    #[must_use]
    pub fn reserved(&self) -> f32 {
        unsafe { aimed_reserved(self.own.at()) }
    }
}

pub const OFF: i32 = 0;
pub const DRAWS: i32 = 1;
pub const LOOKS: i32 = 2;
pub const CHOOSES: i32 = 3;
pub const PLAYS: i32 = 4;
/// `play::Aiming`, and what the display says of it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub state: i32,
    /// How many could be aimed at; who is, 0: nobody yet, and at which of so many parts; `skin`: a bit for each that there is any of.
    pub count: i32,
    pub who: i32,
    pub part: i32,
    pub parts: i32,
    pub skin: i32,
    pub queued: i32,
    pub rolls: i32,
    pub hits: i32,
    /// The short line that is shown first: its kind times 256, and its number.
    pub told: i32,
    /// Of the queue: in turn.
    pub next: i32,
    pub looked: i32,
    /// `play::Page`.
    pub page: i32,
    /// Queued shots that never left: who they were for was gone, the points or rounds, the way was shut, the weapon was not up, all of it was broken off.
    pub lost: [i32; 5],
    /// Percent.
    pub chance: [f32; 8],
    pub at: [[f32; 3]; 8],
    pub points: f32,
    pub all: f32,
    /// Of the chances of all rolls.
    pub sum: f32,
    /// Of the picture.
    pub closer: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// How long the last hit is still looked at, in seconds of the world, and how fast that goes; where the camera is.
    pub holds: f32,
    pub speed: f32,
    pub eye: [f32; 3],
    /// Who is shot at, or was just hit; whether the picture is the one of the hit, for the last time or a death; whether the camera stands beside them.
    pub whom: i32,
    pub hit: i32,
    pub last: i32,
    pub beside: i32,
    /// The square of the land that is loaded, -1 without one.
    pub square: i32,
    /// Of what bursts and is thrown, from the page: seconds until it goes off and its reach in metres (0: nothing bursts);
    /// whether the player stands within that reach of the chosen enemy.
    pub burst: [f32; 2],
    pub near: i32,
}
#[must_use]
pub fn now(p: &Playing) -> Now {
    let mut n = Now::default();
    // SAFETY: a game that lives.
    unsafe { aimed_now(p.raw, &mut n) };
    n
}
/// Where that part was aimed at last, and how likely it was to be hit then.
#[must_use]
pub fn aimed_at_last(p: &Playing, who: Form, part: i32) -> Option<([f32; 3], f32)> {
    let mut out = ([0.0; 3], 0.0);
    (unsafe { aimed_at(p.raw, who, part, out.0.as_mut_ptr(), &mut out.1) } != 0).then_some(out)
}
/// Who is drawn with one part picked out, and which; never more than one.
#[must_use]
pub fn shown(p: &Playing) -> Option<(i32, i32)> {
    let (mut who, mut part) = (0, 0);
    let n = unsafe { aimed_shown(p.raw, &mut who, &mut part) };
    assert!(n < 2, "{n} people shine");
    (n > 0).then_some((who, part))
}
/// What may happen between two pictures: `World` in `proofs/tla/Aim.tla`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Box,
    BoxCloses,
    Talk,
    TalkEnds,
    /// The weapon is not in the hand yet; for one picture.
    NotReady,
    /// Another weapon.
    Wear,
    /// On a seat; form 0: up again.
    Sits,
}
pub fn event(p: &mut Playing, what: Event, form: Form) {
    unsafe { aimed_event(p.raw, what as c_int, form) }
}
/// Of each shot in the queue: whom, which part, how many rounds, the chance.
#[must_use]
pub fn queue(p: &Playing) -> Vec<(i32, i32, i32, f32)> {
    (0..)
        .map_while(|i| {
            let mut s = (0, 0, 0, 0.0);
            (unsafe { aimed_shot(p.raw, i, &mut s.0, &mut s.1, &mut s.2, &mut s.3) } != 0).then_some(s)
        })
        .collect()
}

/// Snapshot of `play_show` output for aimed fire view and highlight tests (23.19, 23.20).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AimScene {
    pub eye: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub closer: f32,
    /// Of who is chosen, or shot at.
    pub target_h: f32,
    pub target_mid: [f32; 3],
    pub tint: [f32; 3],
    pub quads: i32,
    pub chosen_found: i32,
    pub behind_shown: i32,
    pub held_shown: i32,
    pub pick_rgb: [u8; 3],
    pub pick_pad: u8,
}
#[must_use]
pub fn scene(p: &mut Playing, style: &Aligned) -> AimScene {
    let mut out = AimScene::default();
    unsafe { aimed_scene(p.raw, style.at(), &mut out) };
    out
}
#[must_use]
pub fn quads(p: &Playing) -> Vec<([i32; 4], u32, i32)> {
    (0..)
        .map_while(|i| {
            let (mut rect, mut color, mut tex) = ([0; 4], 0, 0);
            (unsafe { aimed_quad(p.raw, i, rect.as_mut_ptr(), &mut color, &mut tex) } != 0).then_some((rect, color, tex))
        })
        .collect()
}
/// Quads with their texture coordinates too, for reading what was written.
#[must_use]
pub fn quads_uv(p: &Playing) -> Vec<([i32; 4], u32, i32, [i32; 4])> {
    (0..)
        .map_while(|i| {
            let (mut rect, mut color, mut tex, mut uv) = ([0; 4], 0, 0, [0; 4]);
            (unsafe { aimed_quad_uv(p.raw, i, rect.as_mut_ptr(), &mut color, &mut tex, uv.as_mut_ptr()) } != 0).then_some((rect, color, tex, uv))
        })
        .collect()
}
#[must_use]
pub fn style_accent(style: &Aligned) -> u32 {
    unsafe { aimed_style_accent(style.at()) }
}
#[must_use]
pub fn style_wrong(style: &Aligned) -> u32 {
    unsafe { aimed_style_wrong(style.at()) }
}

extern "C" {
    fn limbs_value(p: *const Raw, who: Form, value: c_int) -> f32;
    fn limbs_broken(p: *const Raw, who: Form) -> c_int;
    fn limbs_most(p: *const Raw, who: Form) -> f32;
    fn limbs_hurt(p: *mut Raw, who: Form, value: c_int, points: f32) -> c_int;
    fn limbs_strike(p: *mut Raw, by: Form, who: Form, weapon: Form, bone: c_int, at: *const f32) -> f32;
    fn limbs_line(p: *mut Raw, from: *const f32, dir: *const f32, by: Form, head: *mut c_int) -> c_int;
    fn limbs_part(p: *const Raw, who: Form, bone: c_int, limb: *mut c_int, share: *mut c_int);
    fn limbs_last(p: *const Raw, n: *mut c_int, x: *mut f32);
    fn limbs_blow(p: *mut Raw, who: Form, blast: c_int, harm: f32);
    fn limbs_are(p: *const Raw, who: Form, weapon: Form, out: *mut f32);
    fn worn_condition(p: *const Raw, who: Form, item: Form) -> f32;
    fn worn_set(p: *mut Raw, who: Form, item: Form, left: f32);
    fn limbs_wields(p: *const Raw, who: Form) -> c_int;
    fn limbs_flinch(p: *const Raw, who: Form) -> f32;
}
/// Somebody's limbs (`runtime/play/limbs.h`); of somebody who is here.
pub struct Limbs<'a, 'b>(pub &'a mut Playing<'b>, pub Form);
// All calls: the game is there as long as the reference.
impl Limbs<'_, '_> {
    #[must_use]
    pub fn value(&self, value: i32) -> f32 {
        unsafe { limbs_value(self.0.raw, self.1, value) }
    }
    /// A bit for each that is broken, the head's first.
    #[must_use]
    pub fn broken(&self) -> i32 {
        unsafe { limbs_broken(self.0.raw, self.1) }
    }
    #[must_use]
    pub fn health_most(&self) -> f32 {
        unsafe { limbs_most(self.0.raw, self.1) }
    }
    pub fn hurt(&mut self, value: i32, points: f32) -> bool {
        unsafe { limbs_hurt(self.0.raw, self.1, value, points) != 0 }
    }
    /// A hit on the skin of a bone, or on the player, at a place beside the feet: what it took from the health.
    pub fn strike(&mut self, by: Form, weapon: Form, bone: i32, at: [f32; 3]) -> f32 {
        unsafe { limbs_strike(self.0.raw, by, self.1, weapon, bone, at.as_ptr()) }
    }
    /// What a line by this one meets first of anybody: the condition, and whether it is a head.
    pub fn line(&mut self, from: [f32; 3], dir: [f32; 3]) -> Option<(i32, bool)> {
        let mut head = 0;
        let limb = unsafe { limbs_line(self.0.raw, from.as_ptr(), dir.as_ptr(), self.1, &mut head) };
        (limb >= 0).then_some((limb, head != 0))
    }
    /// The condition that a bone's skin takes from, and its share of all health in percent.
    #[must_use]
    pub fn part(&self, bone: i32) -> (i32, i32) {
        let (mut limb, mut share) = (0, 0);
        unsafe { limbs_part(self.0.raw, self.1, bone, &mut limb, &mut share) };
        (limb, share)
    }
    pub fn blast(&mut self, harm: f32) {
        unsafe { limbs_blow(self.0.raw, self.1, 1, harm) }
    }
    pub fn fall(&mut self, harm: f32) {
        unsafe { limbs_blow(self.0.raw, self.1, 0, harm) }
    }
    /// More spread, how good the arms are, the part of the speed that is left.
    #[must_use]
    pub fn are(&self, weapon: Form) -> [f32; 3] {
        let mut out = [0.0; 3];
        unsafe { limbs_are(self.0.raw, self.1, weapon, out.as_mut_ptr()) };
        out
    }
    #[must_use]
    pub fn wields(&self) -> i32 {
        unsafe { limbs_wields(self.0.raw, self.1) }
    }
    /// What the place where a part can be cut off was told last, of anybody: who, by whom, with what, bone, part, limb, dead before, died of it, broken before, a blast;
    /// harm, health before, where, which way.
    #[must_use]
    pub fn last(&self) -> ([i32; 10], [f32; 8]) {
        let (mut n, mut x) = ([0; 10], [0.0; 8]);
        unsafe { limbs_last(self.0.raw, n.as_mut_ptr(), x.as_mut_ptr()) };
        (n, x)
    }
    /// Seconds that somebody still stands for a hit; of the player: until the next one throws them off again.
    #[must_use]
    pub fn flinch(&self) -> f32 {
        unsafe { limbs_flinch(self.0.raw, self.1) }
    }
}

/// What is left of a thing's health, 0 to 1, of the one that somebody uses (`runtime/story/wear.cpp`).
#[must_use]
pub fn condition(p: &Playing, who: Form, item: Form) -> f32 {
    unsafe { worn_condition(p.raw, who, item) }
}
pub fn set_condition(p: &mut Playing, who: Form, item: Form, left: f32) {
    unsafe { worn_set(p.raw, who, item, left) }
}
