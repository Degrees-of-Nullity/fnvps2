//! What the game's records name to be heard, and where its recordings lie. What is kept of it and how it is packed is decided elsewhere.

use crate::{Game, Moves, People};
use fnv_actor::anim_sounds::{creature_key_type, creature_sound, creature_sounds, footstep_candidates, footstep_family, land_texture_material, parse, Gait, KeySound, Side};
use fnv_actor::Resolver;
use fnv_combat::fx::{impact_material, FxForms, DEFAULT_ATTENUATION_CURVE, IMPACT_MATERIALS};
use fnv_esm::LoadOrder;
use fnv_sim::FormId;
use fnv_world::audio::{cell_audio, AudioForms};
use fnv_world::fields::{winner, Fields};
use std::collections::HashMap;
use std::error::Error;

/// What something does when it is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Act {
    Opens,
    Closes,
    /// Something is switched, or eaten.
    Used,
    Taken,
    Dropped,
    /// A shot as who fires hears it, and as others do.
    Fires,
    FiresThere,
    /// A trigger without rounds.
    Empty,
    Drawn,
    PutAway,
    /// A foot of somebody: left, right, and those behind.
    Foot(u8),
    Idles,
    Notices,
    Attacks,
    Hurt,
    Dies,
}

/// A sound of the game: one or several recordings of which one is heard at a time.
#[derive(Debug, Clone, Default)]
pub struct Effect {
    /// Paths of the recordings, sorted. None: the files are not there.
    pub files: Vec<String>,
    pub loops: bool,
    /// Now and then by itself: percent, in every second.
    pub at_random: Option<f32>,
    /// Everywhere as loud: `near` and `far` mean nothing.
    pub flat: bool,
    /// Units: as loud as it gets up to here, and nothing from there.
    pub near: f32,
    pub far: f32,
    /// How loud at five places from `near` to `far`, 0 to 1.
    pub curve: [f32; 5],
    /// Decibels that are taken off.
    pub softer: f32,
    /// How fast it is played, 1 as recorded; `varies`: a little different each time.
    pub pitch: f32,
    pub varies: bool,
}

/// What is heard all over a cell without anybody doing anything.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Air {
    /// Goes on without end.
    pub bed: Option<u32>,
    /// Now and then one of these, each with its chance in percent.
    pub far_off: Vec<(u32, f32)>,
}

/// A sound at a moment, in seconds.
pub type Moment = (f32, u32);

pub struct Sounds<'a> {
    pub game: &'a Game,
    order: LoadOrder<'a>,
    fx: FxForms,
    by_name: HashMap<String, u32>,
}

impl<'a> Sounds<'a> {
    pub(crate) fn order(&self) -> &LoadOrder<'a> {
        &self.order
    }
}

impl Game {
    pub fn sounds(&self) -> Result<Sounds<'_>, Box<dyn Error>> {
        let order = LoadOrder::new(&self.plugins)?;
        let fx = FxForms::build(&order, &self.records);
        let by_name = fx.sounds.iter().filter_map(|(id, s)| Some((s.edid.as_ref()?.to_ascii_lowercase(), id.0))).collect();
        Ok(Sounds { game: self, order, fx, by_name })
    }
}

/// Materials of what is hit, in the order of [`Sounds::hits`].
pub const MATERIALS: usize = KNOWN; // only the number is ours to show
const KNOWN: usize = IMPACT_MATERIALS.len();

/// The material of a solid, by the code of its collision; `None`: the land itself.
#[must_use]
pub fn material(code: Option<u32>) -> u8 {
    let name = impact_material(code);
    IMPACT_MATERIALS.iter().position(|m| *m == name).expect("one of them") as u8
}

/// What feet sound like on a solid.
#[must_use]
pub fn floor(code: Option<u32>) -> &'static str {
    footstep_family(code.unwrap_or(2)).0
}

fn full(id: Option<FormId>) -> Option<u32> {
    id.map(|f| f.0)
}

impl Sounds<'_> {
    /// By editor name.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<u32> {
        self.by_name.get(&name.to_ascii_lowercase()).copied()
    }

    #[must_use]
    pub fn effect(&self, id: u32) -> Option<Effect> {
        let s = self.fx.sounds.get(&FormId(id))?;
        Some(Effect {
            files: s.file.as_deref().map_or(vec![], |f| self.files(f)),
            loops: s.has("Loop"),
            at_random: s.has("Play At Random").then_some(s.random_chance_percent),
            flat: s.has("2D") && !s.has("2D Radius"),
            near: s.min_distance,
            far: s.max_distance,
            curve: s.attenuation_curve.unwrap_or(DEFAULT_ATTENUATION_CURVE).map(|c| (c / 100.0).clamp(0.0, 1.0)),
            softer: s.static_attenuation_db,
            pitch: 1.0 + s.frequency_adjust_percent / 100.0,
            varies: s.has("Random Frequency Shift"),
        })
    }

    /// The file that a record names, or all in its folder.
    fn files(&self, name: &str) -> Vec<String> {
        let path = format!("sound\\{}", name.trim_start_matches(['\\', '/']).replace('/', "\\").to_ascii_lowercase());
        let is_sound = |p: &str| p.ends_with(".wav") || p.ends_with(".ogg");
        if is_sound(&path) {
            let other = format!("{}ogg", &path[..path.len() - 3]);
            return [path, other].into_iter().find(|p| self.game.exists(p)).into_iter().collect();
        }
        let folder = format!("{}\\", path.trim_end_matches('\\'));
        let mut all = self.game.files(|p| p.starts_with(&folder) && is_sound(p) && !p[folder.len()..].contains('\\'));
        all.sort();
        all
    }

    /// What the record of a door, a container, an item, a weapon or something that is used names, but for what a weapon hits.
    #[must_use]
    pub fn of(&self, id: u32) -> Vec<(Act, u32)> {
        let Some(f) = winner(&self.order, id).and_then(|(plugin, r)| Fields::new(r, plugin, &self.game.records).ok()) else { return vec![] };
        let mut out = vec![];
        let mut add = |act: Act, sound: Option<u32>| out.extend(sound.map(|s| (act, s)));
        let field = |name: &[u8; 4]| f.formid(name, &self.order).filter(|s| self.fx.sounds.contains_key(&FormId(*s)));
        match &f.sig {
            b"DOOR" => {
                add(Act::Opens, field(b"SNAM"));
                add(Act::Closes, field(b"ANAM"));
            }
            b"CONT" => {
                add(Act::Opens, field(b"SNAM"));
                add(Act::Closes, field(b"QNAM"));
            }
            b"ACTI" => add(Act::Used, field(b"VNAM")),
            b"WEAP" | b"ARMO" | b"AMMO" | b"MISC" | b"KEYM" | b"ALCH" | b"CHIP" | b"BOOK" | b"NOTE" | b"IMOD" | b"CCRD" | b"CMNY" => {
                add(Act::Taken, field(b"YNAM"));
                add(Act::Dropped, field(b"ZNAM"));
            }
            _ => {}
        }
        if &f.sig == b"ALCH" {
            // Its eighth number.
            let eaten = f.raw(b"ENIT").and_then(|s| s.data.get(16..20)).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")));
            add(Act::Used, eaten.and_then(|l| fnv_world::fields::global(&self.order, f.plugin, l)).filter(|s| self.fx.sounds.contains_key(&FormId(*s))));
        }
        if let Some(w) = self.fx.weapons.get(&FormId(id)) {
            let shot = w.shoot_sounds(false);
            add(Act::Fires, full(shot.own.or(w.shoot_loop)));
            add(Act::FiresThere, full(shot.near.or(w.shoot_loop)));
            add(Act::Empty, full(w.no_ammo));
            add(Act::Drawn, full(w.equip));
            add(Act::PutAway, full(w.unequip));
        }
        out
    }

    /// What a thing of this kind lets be heard by itself where it stands: a loop, or something now and then. A mark for a sound is
    /// the sound itself.
    #[must_use]
    pub fn by_itself(&self, id: u32) -> Option<u32> {
        if self.fx.sounds.contains_key(&FormId(id)) {
            return Some(id);
        }
        let (plugin, r) = winner(&self.order, id)?;
        let field = match &r.header.sig {
            b"ACTI" | b"TACT" | b"TERM" | b"LIGH" | b"MSTT" => b"SNAM",
            b"CONT" | b"STAT" => b"RNAM",
            b"DOOR" => b"BNAM",
            _ => return None,
        };
        let f = Fields::new(r, plugin, &self.game.records).ok()?;
        f.formid(field, &self.order).filter(|s| self.fx.sounds.contains_key(&FormId(*s)))
    }

    /// What the fires and the like on a model let be heard by themselves, and where, in its own frame.
    #[must_use]
    pub fn adds(&self, model: &str) -> Vec<(u32, [f32; 3])> {
        let all = self.game.model(model).map_or(vec![], |m| m.adds);
        all.into_iter().filter_map(|(n, at)| Some((full(self.fx.addons.get(&n)?.sound)?, at))).collect()
    }

    /// What is in the air of each of these cells at an hour of the day.
    #[must_use]
    pub fn air(&self, cells: &[u32], hour: f32) -> Vec<Air> {
        let forms = AudioForms::build(&self.order, &self.game.records);
        let air = |cell: &u32| {
            let space = forms.spaces.get(&cell_audio(&self.order, &self.game.records, *cell).acoustic_space?)?;
            let of = space.region.and_then(|r| forms.region_sounds.get(&r));
            // The weather here is always fair.
            let far_off = of.map_or(vec![], |all| all.iter().filter(|s| s.plays_in(1)).map(|s| (s.sound, s.chance)).collect());
            Some(Air { bed: space.loop_at(hour), far_off })
        };
        cells.iter().map(|c| air(c).unwrap_or_default()).collect()
    }

    /// What is heard where this weapon hits each of the materials.
    #[must_use]
    pub fn hits(&self, weapon: u32) -> [Option<u32>; MATERIALS] {
        let set = self.fx.weapons.get(&FormId(weapon)).and_then(|w| w.impact_dataset);
        IMPACT_MATERIALS.map(|m| full(self.fx.impact(set?, m)?.sound_1))
    }

    /// The same for the claws and teeth of a creature.
    #[must_use]
    pub fn bites(&self, creature: u32) -> [Option<u32>; MATERIALS] {
        let set = self.fx.creature_impact_set(FormId(creature));
        IMPACT_MATERIALS.map(|m| full(self.fx.impact(set?, m)?.sound_1))
    }

    /// The material of somebody's body.
    #[must_use]
    pub fn body(&self, person: u32) -> u8 {
        let name = self.fx.actor_material(FormId(person)).unwrap_or("organic");
        IMPACT_MATERIALS.iter().position(|m| *m == name).expect("one of them") as u8
    }

    /// People's steps on a floor (see [`floor`]): left and right.
    #[must_use]
    pub fn steps(&self, floor: &str) -> [Option<u32>; 2] {
        [Side::Left, Side::Right].map(|side| footstep_candidates(floor, false, Gait::Walk, side).iter().find_map(|n| self.named(n)))
    }

    /// The code of a landscape texture's material.
    #[must_use]
    pub fn ground(&self, texture: u32) -> Option<u32> {
        land_texture_material(&self.order, &self.game.records, texture)
    }

    /// What a word in an animation asks for.
    fn word(&self, word: &str) -> Option<u32> {
        match parse(word)? {
            KeySound::Sound(name) => self.named(name.split_whitespace().next()?),
            _ => None,
        }
    }

    /// What an animation file names, and when.
    #[must_use]
    pub fn heard_in(&self, path: &str) -> Vec<Moment> {
        self.game.motion(path).map_or(vec![], |m| m.words.iter().filter_map(|(t, w)| Some((*t, self.word(w)?))).collect())
    }

    /// What the reload of a weapon sounds like, and how long it lasts there.
    #[must_use]
    pub fn reload(&self, tales: &crate::Tales, weapon: u32) -> Option<(Vec<Moment>, f32)> {
        let path = tales.reload_file(weapon).filter(|p| self.game.exists(p))?;
        let length = self.game.motion(&path).ok()?.length;
        Some((self.heard_in(&path), length)).filter(|r| !r.0.is_empty())
    }

    /// What is heard when somebody strikes with this weapon.
    #[must_use]
    pub fn swing(&self, tales: &crate::Tales, weapon: u32) -> Vec<Moment> {
        tales.swing_file(weapon).map_or(vec![], |p| self.heard_in(&p))
    }

    /// What is heard when what is thrown bursts.
    #[must_use]
    pub fn bursts(&self, tales: &crate::Tales, weapon: u32) -> Option<u32> {
        self.fx.explosions.get(&tales.blast_of(weapon)?)?.sound_1.map(|s| s.0)
    }

    /// What a door names in its own movement, opening and closing.
    #[must_use]
    pub fn door(&self, model: &str) -> [Vec<Moment>; 2] {
        let all = self.game.sequences(model).unwrap_or_default();
        ["open", "close"].map(|name| all.iter().find(|s| s.0.eq_ignore_ascii_case(name)).map_or(vec![], |s| s.1.iter().filter_map(|(t, w)| Some((*t, self.word(w)?))).collect()))
    }

    /// What somebody says without words: a creature of this kind as this one who is placed looks, with the chance of each in percent.
    #[must_use]
    pub fn voice(&self, people: &People, base: u32, placed: u32, moves: &Moves) -> Vec<(Act, u32, u8)> {
        let resolver = Resolver { actors: &people.actors, forms: &people.forms };
        let Ok(c) = resolver.resolve_creature(FormId(base), FormId(placed)) else { return vec![] };
        let list = |id: u32| creature_sounds(&self.order, &self.game.records, id).0;
        let mut all = list(c.creature.0);
        if all.is_empty() {
            all = list(c.model_source.0);
        }
        let mut out: Vec<(Act, u32, u8)> = all
            .iter()
            .filter_map(|s| {
                let act = match s.kind {
                    creature_sound::LEFT_FOOT..=creature_sound::RIGHT_BACK_FOOT => Act::Foot(s.kind as u8),
                    creature_sound::IDLE | creature_sound::CONSCIOUS_LOOP => Act::Idles,
                    creature_sound::AWARE => Act::Notices,
                    creature_sound::ATTACK => Act::Attacks,
                    creature_sound::HIT => Act::Hurt,
                    creature_sound::DEATH => Act::Dies,
                    _ => return None,
                };
                Some((act, s.sound, s.chance))
            })
            .collect();
        // What its blow names by itself, or by the place in that list.
        let words = moves.strike.as_ref().and_then(|p| self.game.motion(p).ok()).map_or(vec![], |m| m.words);
        let of_kind = |kind: u32| all.iter().find(|s| s.kind == kind).map(|s| (Act::Attacks, s.sound, s.chance));
        let named = words.iter().filter_map(|(_, w)| self.word(w).map(|s| (Act::Attacks, s, 100)).or_else(|| of_kind(creature_key_type(w).filter(|k| *k >= creature_sound::AUXILIARY_1)?)));
        out.extend(named);
        out
    }
}
