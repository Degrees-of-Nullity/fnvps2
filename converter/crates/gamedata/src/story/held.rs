//! What one sees in the hands of somebody who holds a weapon.

use crate::{Game, People};
use fnv_actor::first_person::is_own_addon_model;
use fnv_actor::resolve::{mesh_path, slot};
use fnv_nif::anim::{bool_track, BoolTrack};
use fnv_nif::scene::Decoded;
use fnv_nif::NifFile;
use fnv_sim::FormId;

/// A weapon that can be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    /// Its place in the table of weapons.
    pub weapon: usize,
    /// As it lies on the ground; and in the hand, unless it is worn.
    pub model: String,
    /// What sits on the right hand and on the left one: gloves. A model for both hands is there twice.
    pub worn: Option<[String; 2]>,
    /// Nodes of `model` that are not seen while somebody holds it.
    pub unseen: Vec<String>,
}

impl People<'_> {
    /// Fists have no weapon in them but something on: the game dresses each hand in an addon of the weapon, and the weapon's own model in the
    /// hand is then only one of these. The model for the ground shows the pair as it lies.
    pub(super) fn on_hands(&self, weapon: u32) -> Option<[String; 2]> {
        let w = self.actors.weapons.get(&FormId(weapon))?;
        let own = w.model_for(false, 0)?;
        let addons = || w.addons.iter().filter_map(|a| self.actors.armors.get(a));
        if !is_own_addon_model(&self.actors, w, own) {
            return None;
        }
        both(addons().map(|a| (a.slots, a.worn.iter().flatten().next().map(|m| mesh_path(m)))))
    }
}

/// By the slots of each addon and its model: what sits on the right hand and on the left one.
fn both(addons: impl Iterator<Item = (u32, Option<String>)>) -> Option<[String; 2]> {
    let all: Vec<(u32, String)> = addons.filter_map(|(slots, model)| Some((slots, model?))).collect();
    let on = |hand: u32| all.iter().find(|a| a.0 & hand != 0).map(|a| a.1.clone());
    let (right, left) = (on(slot::RIGHT_HAND), on(slot::LEFT_HAND));
    Some([right.clone().or_else(|| left.clone())?, left.or(right)?])
}

impl Game {
    /// Nodes of a weapon's model that are not seen while somebody only holds it: what the file itself switches off in the end, as the box of
    /// rounds that comes into view for loading, and the lit lamp of a mine, which stands where the dark one does.
    pub(super) fn unseen(&self, model: &str) -> Vec<String> {
        let Ok(data) = self.bytes(model) else { return vec![] };
        let Ok(file) = NifFile::parse(&data, Some(&self.meshes)) else { return vec![] };
        let dec = Decoded::new(&file, &data, &self.meshes);
        let name = |block: i32| dec.get(block).and_then(|n| n.text("name")).unwrap_or_default().to_string();
        let mut out: Vec<String> = (0..file.blocks.len()).filter(|&i| dec.is_a(i, "NiAVObject")).map(|i| name(i as i32)).filter(|n| is_lit(n)).collect();
        for (i, _) in file.blocks.iter().enumerate().filter(|(_, b)| b.type_name == "NiVisController") {
            let Ok(c) = &dec.blocks[i] else { continue };
            let (flags, stop) = (c.int("flags").unwrap_or(0), c.float("stop_time").unwrap_or(0.0));
            let Some(track) = c.block_ref("interpolator").and_then(|r| bool_track(&dec, r)) else { continue };
            if off_in_the_end(flags, stop, &track) {
                out.extend(c.block_ref("target").map(name));
            }
        }
        out.retain(|n| !n.is_empty());
        out.sort();
        out.dedup();
        out
    }
}

fn is_lit(node: &str) -> bool {
    node.to_ascii_lowercase().starts_with("##lighton")
}

/// Whether a controller leaves its node switched off: one that runs by itself (bit 3, and not bit 5, which leaves it to a movement of the file) and
/// stops at its last moment (2 in bits 1 and 2) instead of going round.
fn off_in_the_end(flags: i64, stop: f32, track: &BoolTrack) -> bool {
    flags & 0b10_1000 == 0b1000 && flags >> 1 & 3 == 2 && track.at(stop) == Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pair of gloves was drawn as it lies on the ground, both on the right hand.
    #[test]
    fn a_glove_for_each_hand() {
        let model = |s: &str| Some(s.to_string());
        let pair = |a: &str, b: &str| Some([a.to_string(), b.to_string()]);
        assert_eq!(both([(slot::RIGHT_HAND, model("r")), (slot::LEFT_HAND, model("l"))].into_iter()), pair("r", "l"));
        assert_eq!(both([(slot::LEFT_HAND, model("l")), (slot::RIGHT_HAND, model("r"))].into_iter()), pair("r", "l"));
        // One model with something for each hand; one that is missing; and what is worn elsewhere.
        assert_eq!(both([(slot::RIGHT_HAND, model("both"))].into_iter()), pair("both", "both"));
        assert_eq!(both([(slot::RIGHT_HAND, None), (slot::LEFT_HAND, model("l"))].into_iter()), pair("l", "l"));
        assert_eq!(both([(slot::UPPER_BODY, model("coat"))].into_iter()), None);
    }

    /// A small box floated below a gun: it is there only while it is loaded.
    #[test]
    fn what_the_file_switches_off_is_not_seen() {
        let keys = |keys: &[(f32, bool)]| BoolTrack { value: None, keys: keys.to_vec() };
        const ONCE: i64 = 0b100_1100;
        assert!(off_in_the_end(ONCE, 0.0, &keys(&[(-0.03, true), (0.0, false)])));
        assert!(!off_in_the_end(ONCE, 0.0, &keys(&[(-0.03, false), (0.0, true)])), "it comes into view");
        assert!(off_in_the_end(ONCE, 0.0, &BoolTrack { value: Some(false), keys: vec![] }));
        assert!(!off_in_the_end(ONCE, 0.0, &BoolTrack { value: None, keys: vec![] }), "it says nothing");
        assert!(!off_in_the_end(ONCE & !8, 0.0, &keys(&[(0.0, false)])), "it does not run");
        assert!(!off_in_the_end(ONCE | 32, 0.0, &keys(&[(0.0, false)])), "a movement leads it");
        assert!(!off_in_the_end(ONCE & !6, 0.0, &keys(&[(-0.03, true), (0.0, false)])), "it goes round");
        assert!(is_lit("##LightOn:0") && !is_lit("##LightOff:0") && !is_lit("Lamp"));
    }
}
