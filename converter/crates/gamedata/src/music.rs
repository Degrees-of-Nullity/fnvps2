//! Which music the game's records name for a place. The rules are those of `fnv_world::audio`; what is heard of it is decided elsewhere.

use crate::Sounds;
use fnv_world::audio::{cell_audio, cells_in_earshot, dungeon_tracks, markers, AudioForms, MediaSet, MediaSetKind};
use fnv_world::index::WorldIndex;
use std::collections::BTreeSet;

/// One piece in one, two or three layers that are equally long, the quietest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piece {
    /// The record's name, for people.
    pub name: String,
    /// Paths of the files, and decibels.
    pub layers: Vec<(String, f32)>,
    /// The third layer is for a fight, and the second for when somebody is on alert.
    pub fights: bool,
    /// Seconds from one to another, and those by which its end lies over its beginning. 0: it comes round by itself.
    pub fade: f32,
    pub over: f32,
}

/// Where there is music.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stage {
    pub name: String,
    pub at: [f32; 3],
    /// Units. 0: everywhere in the place.
    pub reach: f32,
    /// How near the second and the third layer begin, as a part of `reach`.
    pub near: [f32; 2],
    /// One of these is played, and one of those in a fight.
    pub pieces: Vec<Piece>,
    pub fights: Vec<Piece>,
}

const SQUARE: f32 = 4096.0;

impl Sounds<'_> {
    /// By day or night, for a player with whom nobody has quarrelled.
    #[must_use]
    pub fn music(&self, cells: &[u32], hour: f32) -> Vec<Stage> {
        let (order, records) = (self.order(), &self.game.records);
        let forms = AudioForms::build(order, records);
        let index = WorldIndex::build(order, records);
        let grid: Vec<(i32, i32)> = cells.iter().filter_map(|c| index.cells.get(c)?.grid).collect();
        let near: BTreeSet<u32> = cells.iter().take(1).flat_map(|c| cells_in_earshot(&index, *c)).chain(cells.iter().copied()).collect();
        let mut out = vec![];
        for m in markers(order, records, &index, near).0 {
            let Some(c) = m.controller.and_then(|c| forms.controllers.get(&c)).filter(|_| !m.initially_disabled && m.radius > 0.0) else { continue };
            let square = |(x, y): &(i32, i32)| {
                let out = |at: f32, k: i32| (k as f32 * SQUARE - at).max(at - (k + 1) as f32 * SQUARE).max(0.0);
                out(m.position[0], *x).hypot(out(m.position[1], *y)) <= m.radius
            };
            if !grid.is_empty() && !grid.iter().any(square) {
                continue;
            }
            let day = c.is_day(hour);
            let sets: Vec<&MediaSet> = c.sets_for(None).iter().filter_map(|s| forms.sets.get(s)).collect();
            // The sets of one marker begin their layers at the same distances, or have one layer only.
            let first = sets.iter().find(|s| s.kind == MediaSetKind::Location);
            let percent = |k: usize| first.map_or(1.0, |s| s.boundary_percent[k + if day { 0 } else { 3 }] / 100.0).clamp(0.0, 1.0);
            let near = if m.use_controller_values { [percent(1), percent(2)] } else { [1.0 - m.layer2_percent, 1.0 - m.layer3_percent] };
            out.push(Stage {
                name: c.edid.clone().unwrap_or_default(),
                at: m.position,
                reach: m.radius,
                near: [near[0], near[1].min(near[0])],
                pieces: sets.iter().filter_map(|s| self.piece(s, day)).collect(),
                fights: c.battle.iter().filter_map(|s| self.piece(forms.sets.get(s)?, day)).collect(),
            });
        }
        // Where no marker reaches there are fights all the same: the region names music for them.
        let region = |c: &u32| forms.regions.get(&forms.spaces.get(&cell_audio(order, records, *c).acoustic_space?)?.region?);
        if let Some(r) = cells.iter().find_map(region).filter(|r| !r.battle.is_empty()) {
            let fights = r.battle.iter().filter_map(|s| self.piece(forms.sets.get(s)?, true)).collect();
            out.push(Stage { name: r.edid.clone().unwrap_or_default(), near: [1.0, 1.0], fights, ..Default::default() });
        }
        out
    }

    fn piece(&self, s: &MediaSet, day: bool) -> Option<Piece> {
        let at = |k: usize, name: Option<&str>| Some((format!("music\\{}", name?.replace('/', "\\").to_ascii_lowercase()), s.db[k])).filter(|f| self.game.exists(&f.0));
        let half = if day { 0 } else { 3 };
        let (layers, fade, over): (Vec<_>, f32, f32) = match s.kind {
            MediaSetKind::Location => ((half..half + 3).map_while(|k| at(k, s.track(k))).collect(), s.times[2], s.times[1]),
            MediaSetKind::Dungeon => {
                let t = dungeon_tracks(s);
                ([1, 2, 0].into_iter().zip(t).map_while(|(k, t)| at(k, t)).collect(), s.times[2], s.times[1])
            }
            MediaSetKind::Battle => (at(0, s.tracks[0].as_deref()).into_iter().collect(), s.times[1], 0.0),
            _ => return None,
        };
        let one = layers.iter().all(|l: &(String, f32)| l.0 == layers[0].0); // an old piece in all three
        let layers = if one { layers.into_iter().take(1).collect() } else { layers };
        let fights = s.kind == MediaSetKind::Dungeon && layers.len() == 3;
        (!layers.is_empty()).then(|| Piece { name: s.edid.clone().unwrap_or_default(), layers, fights, fade, over })
    }
}
