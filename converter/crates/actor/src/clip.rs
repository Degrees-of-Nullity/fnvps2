//! An animation of the game played on a skeleton, for one actor. Here x is ahead, y left and z up;
//! the game's y is ahead and its x right.

use crate::maths::{from_quat, V3};
use gamedata::{Motion, Skeleton, Track, Transform};

/// Poses a second.
pub const RATE: f32 = 15.0;

pub struct Clip {
    pub role: u32,
    pub loops: bool,
    pub length: f32,
    /// For each bone of the skeleton.
    tracks: Vec<Option<Track>>,
    /// The bone that carries the actor along; in place, it stays.
    root: Option<usize>,
    /// Without a track for the hips below it, the root's own height and turn stand for theirs.
    hips: bool,
}

pub fn base(scale: f32) -> Transform {
    Transform { translation: [0.0; 3], rotation: [0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0], scale }
}

impl Clip {
    pub fn new(role: u32, motion: Motion, skeleton: &Skeleton) -> Clip {
        let mut tracks: Vec<Option<Track>> = vec![None; skeleton.names.len()];
        let mut hips = false;
        for (name, track) in motion.tracks {
            hips |= name.eq_ignore_ascii_case("Bip01 NonAccum");
            if let Some(i) = skeleton.find(&name) {
                tracks[i] = Some(track);
            }
        }
        let root = motion.root.as_deref().and_then(|n| skeleton.find(n));
        Clip { role, loops: motion.loops, length: motion.length, tracks, root, hips }
    }

    pub fn tracks(&self) -> usize {
        self.tracks.iter().flatten().count()
    }

    fn root_at(&self, t: f32) -> Option<V3> {
        self.tracks[self.root?].as_ref()?.translation(t)
    }

    /// How far one round carries an actor of this scale, ahead and left.
    pub fn travel(&self, scale: f32) -> [f32; 2] {
        match (self.root_at(0.0), self.root_at(self.length)) {
            (Some(a), Some(b)) => [(b[1] - a[1]) * scale, -(b[0] - a[0]) * scale],
            _ => [0.0; 2],
        }
    }

    /// Each bone in its parent. Bones that the clip leaves alone are as in `rest`.
    pub fn locals(&self, t: f32, rest: &[Transform]) -> Vec<Transform> {
        let mut out: Vec<Transform> = rest.to_vec();
        for (o, track) in out.iter_mut().zip(&self.tracks) {
            let Some(track) = track else { continue };
            if let Some(v) = track.translation(t) {
                o.translation = v;
            }
            if let Some(q) = track.rotation(t) {
                o.rotation = from_quat(q);
            }
            if let Some(s) = track.scale(t) {
                o.scale = s;
            }
        }
        if let Some(r) = self.root {
            match (self.tracks[r].is_some(), self.root_at(0.0), self.root_at(self.length)) {
                (false, ..) => out[r] = Transform::IDENTITY,
                (true, Some(a), Some(b)) => {
                    let part = if self.length > 0.0 { t / self.length } else { 0.0 };
                    for k in 0..3 {
                        out[r].translation[k] -= a[k] + if k < 2 { (b[k] - a[k]) * part } else { 0.0 };
                    }
                }
                _ => {}
            }
            if !self.hips {
                if let Some(q) = self.tracks[r].as_ref().and_then(|t| t.rotation(0.0)) {
                    let first = Transform { rotation: from_quat(q), ..Transform::IDENTITY };
                    out[r].rotation = first.inverse().after(&Transform { translation: [0.0; 3], ..out[r] }).rotation;
                }
            }
        }
        out
    }
}

/// Each bone in the actor's space.
pub fn world(skeleton: &Skeleton, locals: &[Transform], base: &Transform) -> Vec<Transform> {
    let mut out: Vec<Transform> = Vec::with_capacity(locals.len());
    for (l, p) in locals.iter().zip(&skeleton.parents) {
        out.push(p.map_or(base, |p| &out[p]).after(l));
    }
    out
}
