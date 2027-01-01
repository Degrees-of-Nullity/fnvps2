//! Furniture that people sit or lie on: where they are while they use it.

use crate::Game;
use fnv_actor::furniture::{entry_points, furniture, is_bed, markers, state, BodyAt, ClipEnds, EntryPoint, Furniture, UseFrames, UseIdles, User};
use fnv_actor::idle::Idles;
use fnv_esm::LoadOrder;
use fnv_nif::anim::{sequences, Sequence, TrackData};
use fnv_nif::scene::Decoded;
use fnv_nif::NifFile;
use fnv_sim::extract::Issues;
use fnv_sim::FormId;
use std::collections::HashMap;

/// Everybody has these two; other seats and beds differ in height.
pub(crate) const SIT: &str = "dynamicidle_chairsit.kf";
pub(crate) const LIE: &str = "dynamicidle_sleep.kf";
const FOLDER: &str = "meshes\\characters\\_male\\idleanims\\";

/// Where somebody is who uses it, as if standing there: `yaw` as the game counts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seat {
    pub(crate) at: [f32; 3],
    pub(crate) yaw: f32,
    pub(crate) lies: bool,
}

pub(crate) struct Seats<'a> {
    game: &'a Game,
    kinds: HashMap<FormId, Furniture>,
    idles: UseIdles,
}

impl<'a> Seats<'a> {
    pub(crate) fn new(game: &'a Game, order: &LoadOrder) -> Seats<'a> {
        let kinds = furniture(order, &game.records, &mut Issues::default()).into_iter().map(|f| (f.id, f)).collect();
        Seats { game, kinds, idles: UseIdles::build(&Idles::build(order, &game.records), order) }
    }

    /// The first place on it that somebody can take; `None` when one only stands at it.
    pub(crate) fn seat(&self, base: FormId, placed: FormId, at: [f32; 3], turn: f32, scale: f32) -> Option<Seat> {
        let kind = self.kinds.get(&base)?;
        let data = self.game.bytes(kind.model.as_ref()?).ok()?;
        let file = NifFile::parse(&data, Some(&self.game.meshes)).ok()?;
        let all = markers(&file, &Decoded::new(&file, &data, &self.game.meshes));
        entry_points(&all, at, turn, scale).iter().filter(|p| kind.marker_enabled(p.index)).find_map(|p| self.taken(p, base, placed))
    }

    fn taken(&self, p: &EntryPoint, base: FormId, placed: FormId) -> Option<Seat> {
        let clip = |state: u8| {
            let user = User {
                state,
                marker_id: p.marker_id,
                furniture_ref: placed,
                furniture_base: base,
                actor_base: FormId(0),
                first_person: false,
                female: false,
                child: false,
                alerted: false,
                attacked: false,
                random_percent: 0,
            };
            self.sequence(&self.idles.pick(&user)?.clip)
        };
        let (on, stay) = (clip(state::GETTING_ON)?, clip(state::LOOP)?);
        let lies = is_bed(p.marker_id);
        let usual = self.sequence(&format!("{FOLDER}{}", if lies { LIE } else { SIT }))?;
        let mut there = UseFrames::new(p, &ClipEnds::of(&on), BodyAt::of(&stay, stay.start_time).yaw).on;
        there.pos[2] += hips(&stay)? - hips(&usual)?;
        // The usual animation is the one that is shown, so its own turn counts.
        let turned = BodyAt::of(&usual, usual.start_time).yaw - BodyAt::of(&stay, stay.start_time).yaw;
        Some(Seat { at: there.pos, yaw: there.heading + turned, lies })
    }

    fn sequence(&self, path: &str) -> Option<Sequence> {
        let data = self.game.bytes(path).ok()?;
        let file = NifFile::parse(&data, Some(&self.game.meshes)).ok()?;
        sequences(&file, &Decoded::new(&file, &data, &self.game.meshes)).into_iter().next()
    }
}

/// How high the hips are at the start.
fn hips(s: &Sequence) -> Option<f32> {
    s.tracks.iter().find_map(|t| match (&t.node_name, &t.data) {
        (Some(n), TrackData::Transform(k)) if n == "Bip01 NonAccum" => k.translation.sample(s.start_time).map(|p| p[2]),
        _ => None,
    })
}
