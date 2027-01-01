//! Whom one can aim at in Kilnlight, and at which part of them (format/aim.md). The numbers are ours.

use crate::clay::{ANSA, HELPER};
use crate::rats::more::{BOMB, HANDS, PEG_GUN, POKER};
use story::aim::{Body, File, Limbs, Part, Rules, Weapon, NO_PART};

/// `limb`: the actor value of its condition; `share`: the percent of all health that breaks it.
fn part(name: &str, base: u8, size: f32, hurts: f32, (limb, share): (u8, u8)) -> Part {
    let (sever_flags, explode_pct) = match limb {
        26 => (2, 50),
        25 | 27..=30 => (3, 0),
        _ => (0, 0),
    };
    Part { name: name.into(), base, size, limb, hurts, share, sever_flags, explode_pct }
}

#[must_use]
pub fn table() -> File {
    let person = [part("Head", 30, 0.9, 2.0, (25, 20)), part("Body", 75, 1.0, 1.0, (26, 60)), part("Left arm", 45, 0.8, 1.0, (27, 25)), part("Right arm", 45, 0.8, 1.0, (28, 25)), part("Left leg", 50, 0.9, 1.0, (29, 25)), part("Right leg", 50, 0.9, 1.0, (30, 25))];
    let beast = [part("Head", 35, 0.9, 2.0, (25, 25)), part("Body", 70, 1.0, 1.0, (26, 60)), part("Front legs", 40, 0.8, 1.0, (29, 30)), part("Hind legs", 40, 0.8, 1.0, (30, 30)), part("Tail", 25, 0.4, 1.0, (0, 100))];
    // By the bones of `clay::person` and `clay::beast`.
    let people = [ANSA.id, HELPER.id].map(|id| Body { id, parts: person.to_vec(), of: vec![1, 1, 0, 2, 2, 3, 3, 4, 4, 5, 5, NO_PART] });
    let beasts = [0x4b03, 0x4b04].map(|id| Body { id, parts: beast.to_vec(), of: vec![1, 0, 4, 4, 2, 2, 3, 3] });
    File {
        rules: Rules { far: 5000.0, most: 95.0, chance: 1.0, spread: 1.0, critical: 15.0, borne: 0.75, back: 0.06, blow_times: 2.0, blow_most: 300.0 },
        limbs: Limbs { arm_short: 0.5, arm_long: 0.6, arms_short: 1.0, arms_long: 1.2, head: 0.2, leg: 0.85, legs: 0.75, mine: 0.5, falls: 0.5, rests: 3.0, zero: [0.0; 2] },
        behind: true,
        weapons: vec![Weapon::plain(PEG_GUN, 20.0), Weapon { times: 200, points: 350, skill: 20, fells: 1, ..Weapon::plain(POKER, 25.0) }, Weapon::plain(HANDS, 20.0), Weapon::plain(BOMB, 35.0)],
        bodies: people.into_iter().chain(beasts).collect(),
    }
}
