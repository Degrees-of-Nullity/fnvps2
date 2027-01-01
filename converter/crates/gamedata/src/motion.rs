//! Animations: where the bones are at any moment.

use crate::Game;
use fnv_nif::anim::{sequences, TrackData, TransformTrack};
use fnv_nif::scene::Decoded;
use fnv_nif::NifFile;

pub struct Motion {
    /// Begins again when it ends.
    pub loops: bool,
    /// In seconds.
    pub length: f32,
    /// The bone that carries the actor along.
    pub root: Option<String>,
    /// Bones by name.
    pub tracks: Vec<(String, Track)>,
    /// Words at moments, such as where its loop begins.
    pub words: Vec<(f32, String)>,
}

/// How one bone moves in its parent. A part that the animation leaves alone is `None`.
#[derive(Clone)]
pub struct Track {
    start: f32,
    keys: TransformTrack,
}

impl Track {
    pub fn translation(&self, seconds: f32) -> Option<[f32; 3]> {
        self.keys.translation.sample(self.start + seconds)
    }

    /// As w x y z.
    pub fn rotation(&self, seconds: f32) -> Option<[f32; 4]> {
        self.keys.rotation_at(self.start + seconds)
    }

    pub fn scale(&self, seconds: f32) -> Option<f32> {
        self.keys.scale.sample(self.start + seconds).map(|[s]| s)
    }
}

impl Game {
    /// The animations in a model: their names, and words at moments.
    pub(crate) fn sequences(&self, path: &str) -> Result<Vec<(String, Vec<(f32, String)>)>, String> {
        let data = self.bytes(path)?;
        let file = NifFile::parse(&data, Some(&self.meshes)).map_err(|e| e.to_string())?;
        let all = sequences(&file, &Decoded::new(&file, &data, &self.meshes));
        Ok(all.into_iter().map(|s| (s.name.unwrap_or_default(), words(&s.text_keys, s.start_time))).collect())
    }

    pub fn motion(&self, path: &str) -> Result<Motion, String> {
        let data = self.bytes(path)?;
        let file = NifFile::parse(&data, Some(&self.meshes)).map_err(|e| e.to_string())?;
        let all = sequences(&file, &Decoded::new(&file, &data, &self.meshes));
        let s = all.into_iter().find(|s| s.stop_time >= s.start_time).ok_or("no animation")?;
        let start = s.start_time;
        let tracks = s.tracks.into_iter().filter_map(|t| match (t.node_name, t.data) {
            (Some(name), TrackData::Transform(keys)) => Some((name, Track { start, keys })),
            _ => None,
        });
        let words = words(&s.text_keys, start);
        Ok(Motion { words, loops: s.cycle_type == 0, length: (s.stop_time - start).max(0.0), root: s.accum_root_name.filter(|n| !n.is_empty()), tracks: tracks.collect() })
    }
}

fn words(keys: &[(f32, String)], start: f32) -> Vec<(f32, String)> {
    keys.iter().flat_map(|(t, lines)| lines.lines().map(move |w| (t - start, w.trim().to_string()))).collect()
}
