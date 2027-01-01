//! The table for aimed fire (format/aim.md), which lies behind the story in `STORY.DAT`: what aimed fire needs to know of weapons and bodies. `runtime/play/aimed.h` in Rust.

use crate::Plain;

const VERSION: u32 = 2;
/// Of one body, at most.
pub const PARTS: usize = 8;
/// Of one body, at most: `ACTOR_BONES`.
pub const BONES: usize = 40;
/// The actor value of a trunk's condition; the other parts have 25 to 31.
pub const TRUNK: u8 = 26;
/// A bone whose skin belongs to no part.
pub const NO_PART: u8 = 0xff;

table!(
    /// `AimRules`; the same words there.
    Rules 36 { far: f32, most: f32, chance: f32, spread: f32, critical: f32, borne: f32, back: f32, blow_times: f32, blow_most: f32 }
);
table!(
    /// `AimLimbs`: what a broken limb does; the same words there.
    Limbs 48 { arm_short: f32, arm_long: f32, arms_short: f32, arms_long: f32, head: f32, leg: f32, legs: f32, mine: f32, falls: f32, rests: f32, zero: [f32; 2] }
);
table!(
    /// `id`: the weapon's number in the game. `cost`: in action points. `limbs`: how much of its damage a limb feels, in hundredths. Of its special blow, if it
    /// has one: `times` the damage in hundredths, 0: none; `points` that it costs, in tenths; `skill` that it asks for; `fells`: it does more than hurt.
    Weapon 16 { id: u32, cost: f32, limbs: u16, times: u16, points: u16, skill: u8, fells: u8 }
);
impl Weapon {
    /// Without a special blow.
    #[must_use]
    pub fn plain(id: u32, cost: f32) -> Weapon {
        Weapon { id, cost, limbs: 100, times: 0, points: 0, skill: 0, fells: 0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// At most 15 bytes; what is longer is cut.
    pub name: String,
    /// Percent.
    pub base: u8,
    /// Of a trunk's.
    pub size: f32,
    /// The actor value of its condition; 0: none.
    pub limb: u8,
    /// What a hit there counts.
    pub hurts: f32,
    /// Percent of all health that it can lose before it is broken.
    pub share: u8,
    /// `SEVER_PART_SEVERABLE = 1`, `EXPLODABLE = 2`, `ABSOLUTE = 4`.
    pub sever_flags: u8,
    /// `BPND` explodable chance percent (0..=100).
    pub explode_pct: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// `ActorHeader::id`.
    pub id: u32,
    pub parts: Vec<Part>,
    /// For each bone its part, or `NO_PART`.
    pub of: Vec<u8>,
}
#[derive(Clone, Debug, Default)]
pub struct File {
    pub rules: Rules,
    pub limbs: Limbs,
    /// The shots are seen from behind the player where that is possible.
    pub behind: bool,
    pub weapons: Vec<Weapon>,
    pub bodies: Vec<Body>,
}

impl File {
    /// Bodies with the same parts share them.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let mut weapons = self.weapons.clone();
        weapons.sort_by_key(|w| w.id);
        weapons.dedup_by_key(|w| w.id);
        let mut bodies: Vec<&Body> = self.bodies.iter().collect();
        bodies.sort_by_key(|b| b.id);
        bodies.dedup_by_key(|b| b.id);
        let mut parts: Vec<&[Part]> = Vec::new();
        let (mut rows, mut count) = (Vec::new(), 0);
        for b in bodies {
            assert!((1..=PARTS).contains(&b.parts.len()) && (1..=BONES).contains(&b.of.len()), "body {:08x}: {} parts, {} bones", b.id, b.parts.len(), b.of.len());
            let known = parts.iter().scan(0, |at, p| { let first = *at; *at += p.len(); Some((first, *p)) }).find(|(_, p)| *p == &b.parts[..]);
            let first = known.map_or_else(|| { parts.push(&b.parts); count += b.parts.len(); count - b.parts.len() }, |k| k.0);
            rows.extend(b.id.to_le_bytes());
            rows.extend(u16::try_from(first).expect("fewer parts").to_le_bytes());
            rows.extend([b.parts.len() as u8, b.of.len() as u8]);
            rows.extend((0..BONES).map(|k| b.of.get(k).copied().unwrap_or(NO_PART)));
        }
        let size = 112 + weapons.len() * 16 + count * 24 + self.count() * 48;
        let mut out = Vec::with_capacity(size);
        out.extend(b"AIMD");
        for n in [VERSION, size as u32, weapons.len() as u32, count as u32, self.count() as u32] {
            out.extend(n.to_le_bytes());
        }
        let r = &self.rules;
        for v in [r.far, r.most, r.chance, r.spread, r.critical, r.borne, r.back, r.blow_times, r.blow_most] {
            out.extend(v.to_le_bytes());
        }
        out.extend(u32::from(self.behind).to_le_bytes());
        let l = &self.limbs;
        for v in [l.arm_short, l.arm_long, l.arms_short, l.arms_long, l.head, l.leg, l.legs, l.mine, l.falls, l.rests, 0.0, 0.0] {
            out.extend(v.to_le_bytes());
        }
        for w in &weapons {
            out.extend(w.id.to_le_bytes());
            out.extend(w.cost.to_le_bytes());
            [w.limbs, w.times, w.points].iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend([w.skill, w.fells]);
        }
        for p in parts.into_iter().flatten() {
            let hundredths = |v: f32, least: f32| (v * 100.0).round().clamp(least, 255.0) as u8;
            let end = (0..=15.min(p.name.len())).rev().find(|n| p.name.is_char_boundary(*n)).unwrap_or(0);
            let mut name = [0; 16];
            name[..end].copy_from_slice(&p.name.as_bytes()[..end]);
            out.extend(name);
            out.extend([p.base.min(100), hundredths(p.size, 1.0), p.limb, hundredths(p.hurts, 0.0), p.share.clamp(1, 100), p.sever_flags & 7, p.explode_pct.min(100), 0]);
        }
        out.extend(rows);
        assert_eq!(out.len(), size);
        out
    }
    /// The story's file with this behind it.
    #[must_use]
    pub fn behind(&self, mut story: Vec<u8>) -> Vec<u8> {
        story.resize(story.len().next_multiple_of(16), 0);
        story.extend(self.bytes());
        story
    }
    fn count(&self) -> usize {
        let mut ids: Vec<u32> = self.bodies.iter().map(|b| b.id).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.len()
    }
}
