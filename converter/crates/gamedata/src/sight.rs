//! What the player's eyes do in a package that moves them: lying, sitting up, getting to one's feet. The animations of such a package
//! move the camera of the rig for the first person.

use crate::{from_quat, Game, Motion, Skeleton, Transform};
use fnv_game::data::GameData;
use fnv_game::package::PackageDef;

/// Points a second.
pub(crate) const RATE: u16 = 15;
const RIG: &str = "meshes\\characters\\_1stperson\\skeleton.nif";
const CAMERA: &str = "Camera1st";

/// Where the camera is from the feet, x to the right and y ahead, in one movement after the other. The last may come again and again.
/// None when the package leaves the eyes to the player.
pub(crate) fn of(game: &Game, data: &GameData, package: &PackageDef) -> Vec<(Vec<Transform>, bool)> {
    let then = package.idles.as_ref().map_or(&[][..], |i| &i.idles);
    let mut out = Vec::new();
    let mut rig = None;
    for clip in package.events[0].idle.iter().chain(then).filter_map(|i| data.idles.get(i)).filter(|i| i.has_file()) {
        let Some(motion) = clip.model.as_ref().and_then(|m| game.motion(&format!("meshes\\{}", m.to_ascii_lowercase())).ok()) else { continue };
        if !motion.tracks.iter().any(|t| t.0 == CAMERA) {
            continue; // moves the body that others see
        }
        if rig.is_none() {
            rig = game.skeleton(RIG).ok();
        }
        let Some(rig) = &rig else { break };
        let mark = |word: &str| motion.words.iter().find(|w| w.1.eq_ignore_ascii_case(word)).map(|w| w.0);
        let forever = clip.loop_min == 255 && clip.loop_max == 255;
        let from = if forever { mark("StartLoop").unwrap_or(0.0) } else { motion.length };
        for (from, to, again) in [(0.0, from, false), (from, mark("EndLoop").unwrap_or(motion.length), true)] {
            let points: Vec<_> = points(from, to).map(|t| camera(rig, &motion, t)).collect();
            if !points.is_empty() && (forever || !again) {
                out.push((points, again));
            }
        }
        if forever {
            break;
        }
    }
    out
}

fn points(from: f32, to: f32) -> impl Iterator<Item = f32> {
    (0..((to - from) * f32::from(RATE)).round() as usize).map(move |i| from + i as f32 / f32::from(RATE))
}

fn camera(rig: &Skeleton, motion: &Motion, t: f32) -> Transform {
    let mut at = rig.find(CAMERA);
    let mut out = Transform::IDENTITY;
    while let Some(i) = at {
        let mut own = rig.locals[i];
        if let Some((_, track)) = motion.tracks.iter().find(|t| t.0 == rig.names[i]) {
            own.translation = track.translation(t).unwrap_or(own.translation);
            own.rotation = track.rotation(t).map_or(own.rotation, from_quat);
        }
        out = own.after(&out);
        at = rig.parents[i];
    }
    out
}
