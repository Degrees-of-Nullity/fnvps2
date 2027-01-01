//! Story files (format/story.md) as the engine reads them: `runtime/story/file.h` in Rust, and what is needed to fill them.
//! Knows nothing of where a story comes from.

mod cast;
mod code;
pub mod small;
pub mod under;
pub use cast::{cast, with_ways};
pub use code::{function, function_name, Function, Op, Open, Piece, FUNCTIONS};

use std::collections::HashMap;

pub type Form = u16;
pub type Text = u16;
pub type Code = u32;

/// A struct without gaps between its fields, so that its bytes are the file's.
/// # Safety
/// Only for `repr(C)` structs of numbers whose fields leave no gaps.
pub unsafe trait Plain: Copy {}
macro_rules! plain { ($($t:ty),* $(,)?) => { $(unsafe impl Plain for $t {})* } }
plain!(u8, u16, u32, f32);
/// Of the file; the engine takes no other.
const VERSION: u32 = 18;
/// `PLACED_LOOSE` in runtime/story/file.h: a part of the room's picture that can be taken out of it.
pub const LOOSE: u16 = 64;

macro_rules! table {
    ($(#[$doc:meta])* $name:ident $size:literal { $($field:ident : $t:ty),* $(,)? }) => {
        $(#[$doc])*
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $name { $(pub $field: $t),* }
        unsafe impl Plain for $name {}
        const _: () = assert!(std::mem::size_of::<$name>() == $size && 0 $(+ std::mem::size_of::<$t>())* == $size);
    };
}
pub mod aim; // here: it needs the macro

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Other, Quest, Topic, Line, Global, Item, Person, Thing, Placed, Package, Message, Perk, Faction, List, Place, Note, Voice, Race, Sound, Fade,
    Idle, World, Region, Reputation, Habit,
}

table!(FormEntry 8 { id: u32, kind: u8, flags: u8, index: u16 });
table!(Script 8 { variables: u16, first_block: u16, blocks: u16, kind: u8, zero: u8 });
table!(Block 8 { event: u16, filter: u16, code: Code });
table!(Instance 8 { script: u16, owner: Form, first_variable: u32 });
table!(Quest 24 {
    form: Form, name: Text, instance: u16, priority: u8, flags: u8, first_stage: u16, stages: u16, first_goal: u16, goals: u16, delay: f32,
    condition: Code,
});
table!(Stage 16 { number: u16, flags: u16, condition: Code, result: Code, log: Text, quest: u16 });
table!(Goal 8 { number: u16, text: Text, first_target: u16, targets: u16 });
table!(Target 8 { placed: Form, zero: u16, condition: Code });
table!(Topic 16 { form: Form, name: Text, priority: f32, first_line: u16, lines: u16, kind: u8, linked: u8, first_linked: u16 });
table!(Line 36 {
    form: Form, topic: Form, quest: Form, speaker: Form, flags: u16, prompt: Text, first_response: u16, first_link: u16, responses: u8, choices: u8,
    learned: u8, follows: u8, answers: u8, kind: u8, challenge: u8, needed: u8, condition: Code, begin: Code, end: Code,
});
table!(Response 8 { text: Text, emotion: u8, strength: u8, first_voice: u16, voices: u16 });
table!(Voiced 12 { voice: Form, zero: u16, clip: u32, seconds: f32 });
table!(Person 64 {
    form: Form, name: Text, race: Form, voice: Form, flags: u8, level: u8, special: [u8; 7], skills: [u8; 14], aggression: u8, confidence: u8,
    assistance: u8, health: u16, damage: u16, reach: u16, first_package: u16, packages: u16, first_faction: u16, factions: u16, first_item: u16,
    items: u16, body: u16, experience: u16, alarm: u16, pause: u16, strikes: u16, deals_in: u16,
});
table!(Item 44 {
    form: Form, name: Text, value: u32, weight: f32, kind: u8, zero: u8, instance: u16, damage: u16, rounds: u16, seconds: f32, ammo: Form,
    skill: u16, armour: u16, first_dose: u16, sold_as: u16, doses: u8, aid: u8, body: u16, habit: u8, chance: u8, slots: u32,
});
/// `story::BodyPlace`: the places on the body that what is worn (kind 2) covers, one bit each in `Item::slots`.
pub const PLACE_HEAD: u32 = 1 << 0;
pub const PLACE_HAIR: u32 = 1 << 1;
pub const PLACE_UPPER_BODY: u32 = 1 << 2;
pub const PLACE_LEFT_HAND: u32 = 1 << 3;
pub const PLACE_RIGHT_HAND: u32 = 1 << 4;
pub const PLACE_WEAPON: u32 = 1 << 5;
pub const PLACE_ARM: u32 = 1 << 6;
pub const PLACE_BACK: u32 = 1 << 7;
pub const PLACE_NECKLACE: u32 = 1 << 8;
pub const PLACE_HEADBAND: u32 = 1 << 9;
pub const PLACE_HAT: u32 = 1 << 10;
pub const PLACE_GLASSES: u32 = 1 << 11;
pub const PLACE_NOSE_RING: u32 = 1 << 12;
pub const PLACE_EARRINGS: u32 = 1 << 13;
pub const PLACE_MASK: u32 = 1 << 14;
pub const PLACE_CHOKER: u32 = 1 << 15;
pub const PLACE_MOUTH: u32 = 1 << 16;
pub const PLACE_ADDED: u32 = 7 << 17;
/// All twenty; nothing above them is in a story file.
pub const EVERY_PLACE: u32 = 0xfffff;
table!(Thing 12 { form: Form, name: Text, first_item: u16, items: u16, kind: u8, flags: u8, zero: u16 });
table!(Place 12 { form: Form, name: Text, world: Form, x: i8, y: i8, room: u16, zero: u16 });
table!(Placed 80 {
    form: Form, base: Form, place: Form, instance: u16, flags: u16, kind: u8, count: u8, parent: Form, link: Form, at: [f32; 3], turn: [f32; 3],
    half: [f32; 3], yaw: f32, other: Form, model: u16, middle: [f32; 3], size: f32, key: Form, lock: u8, shape: u8,
});
table!(Package 36 {
    form: Form, topic: Form, kind: u8, r#where: u8, at: Form, radius: f32, target: Form, hour: u8, hours: u8, flags: u32, condition: Code,
    begin: Code, end: Code, change: Code,
});
table!(Sight 12 { package: Form, points: u16, rate: u16, again: u16, first: u32 });
table!(SightPoint 16 { at: [i16; 3], zero: i16, turn: [i16; 4] });
table!(Weapon 36 {
    item: Form, kind: u8, flags: u8, pellets: u8, uses: u8, strength: u8, skill: u8, range: u16, reach: u16, critical: u16, resist: u16, chance: f32,
    spread: f32, reload: f32, part: u16, sound: u16, least: u16, most: u16,
});
table!(Ammo 36 { item: Form, pellets: u8, zero: u8, damage: Change, threshold: Change, resistance: Change, spread: Change });
/// Times, plus.
pub type Change = [f32; 2];
table!(Message 12 { form: Form, title: Text, text: Text, first_button: u16, buttons: u8, r#box: u8, seconds: u16 });
table!(Button 12 { text: Text, then: Form, condition: Code, does: Code });
table!(Perk 24 {
    form: Form, name: Text, text: Text, flags: u8, level: u8, first_effect: u16, effects: u16, asked: u16, next: Form, condition: Code, quest: Form,
    stage: u16,
});
table!(Effect 4 { value: u16, amount: i16 });
table!(Dose 12 { amount: u16, seconds: u16, value: u8, how: u8, zero: u16, condition: Code });
table!(Habit 8 { form: Form, first_dose: u16, name: Text, doses: u8, zero: u8 });
table!(Odd 20 { perk: Form, point: u8, doing: u8, skills: u16, list: Form, number: f32, mine: Code, whom: Code });
table!(Fade 12 { form: Form, first_key: u16, keys: u8, lasts: u8, zero: u16, seconds: f32 });
table!(FadeKey 8 { at: f32, colour: [u8; 4] });
table!(ListEntry 4 { first: u16, count: u16 });
table!(ValueEntry 8 { value: u16, name: Text, short_name: Text, text: Text });
table!(Relation 8 { a: Form, b: Form, attitude: u16, zero: u16 });
table!(Recipe 20 {
    form: Form, name: Text, category: Form, subcategory: Form, first: u16, takes: u8, gives: u8, skill: u16, level: u16, condition: Code,
});

// How somebody fights besides; one for each person.
table!(Manner 12 { guards_struck: u8, guards: u8, least: u16, most: u16, throws: u8, cover: u8, hides_least: u8, hides_most: u8, fires_least: u8, fires_most: u8 });
// How a weapon flies that leaves the hand, and how it bursts.
table!(Throw 28 {
    item: Form, way: u8, flags: u8, speed: u16, near: u16, falls: f32, fuse: f32, jumps: f32, damage: u16, radius: u16, force: u16, sound: u16,
});
table!(Wear 16 { item: Form, health: u16, covers: u16, zero: u16, costs: Change });
/// `story::Covers`.
pub const COVERS_HEAD: u16 = 1;
pub const COVERS_BODY: u16 = 2;
/// `story::ThrowWay` and `ThrowFlag`.
pub mod throw {
    pub const HITS: u8 = 0;
    pub const BURSTS: u8 = 1;
    pub const ROLLS: u8 = 2;
    pub const JUMPS: u8 = 3;
    pub const WAITS: u8 = 4;
    pub const KEPT: u8 = 1;
    pub const WOUND: u8 = 2;
}

/// `Placed::shape` of a box with these half sides in the thing's own directions: which way its corner lies from its middle, in 15 steps from upright to
/// level and 17 around, so that with `size` the box is known to a twentieth of it. 0: nothing is known of it.
#[must_use]
pub fn shape(half: [f32; 3]) -> u8 {
    let [x, y, z] = half.map(f32::abs);
    let size = (x * x + y * y + z * z).sqrt();
    if size <= 0.0 {
        return 0;
    }
    let step = |a: f32, steps: f32| (a / std::f32::consts::FRAC_PI_2 * steps).round() as u8;
    1 + step((z / size).min(1.0).acos(), 14.0) * 17 + step(y.atan2(x), 16.0)
}

pub const NO_INSTANCE: u16 = 0xffff;
/// `Dose::how`: given back after its seconds (or else for good: once, or so much in each second); takes instead; whatever the skill; the limbs too.
/// In `Item::sold_as`: a task needs it.
pub const NEEDED: u16 = 0x8000;
pub const DOSE_LENT: u8 = 1;
pub const DOSE_TAKES: u8 = 2;
pub const DOSE_FIXED: u8 = 4;
pub const DOSE_LIMBS: u8 = 8;
/// Changes nothing: it counts how often.
pub const DOSE_COUNTS: u8 = 16;
pub const NO_BODY: u16 = 0xffff;
/// Of a place that is not on the disc.
pub const NO_ROOM: u16 = 0xffff;
pub const NO_CLIP: u32 = 0xffff_ffff;

/// In the order of `story::Event`.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    GameMode, MenuMode, OnActivate, OnLoad, OnAdd, OnEquip, OnUnequip, OnDrop, OnDeath, OnHit, OnHitWith, OnMurder, OnCombatEnd, OnStartCombat,
    OnTrigger, OnTriggerEnter, OnTriggerLeave, OnPackageStart, OnPackageDone, OnPackageChange, OnPackageEnd, SayToDone, OnReset, OnOpen, OnClose,
    OnSell, OnGrab, OnRelease, OnDestructionStageChange, OnFire, OnAlarm, ScriptEffectStart, ScriptEffectUpdate, ScriptEffectFinish,
}

/// In the order of `story::Setting`.
#[derive(Clone, Copy, Debug)]
#[rustfmt::skip]
pub struct Settings {
    pub skill_base: f32, pub skill_per_point: f32, pub skill_per_luck: f32, pub tag_bonus: f32,
    pub health_base: f32, pub health_per_endurance: f32, pub health_per_level: f32,
    pub carry_base: f32, pub carry_per_strength: f32, pub action_base: f32, pub action_per_agility: f32,
    pub level_first: f32, pub level_step: f32, pub say_once_hours: f32, pub dim_intelligence: f32,
    pub special_points: f32, pub tags: f32, pub traits: f32,
    pub fight: Fight,
    /// Of buying and of selling: the share of the value without any skill, and what 100 of it add.
    pub trade: [f32; 4],
    /// Experience for a lock that was picked, very easy to very hard.
    pub picked: [f32; 5],
    /// How much more medicine and food heal: without the skill, and what 100 of it add.
    pub aid: [f32; 4],
    /// Of being noticed, from `NOTICE_BASE` on, and last how fast who sneaks is.
    pub notice: [f32; 34],
    /// Of guards, throws and blasts, from `GUARD_STOPS` on.
    pub blast: [f32; 12],
    pub friends: [f32; 6],
    /// What a dose that counts must come to before one may come to need it.
    pub habit_from: f32,
    /// How deep a fall begins to hurt, the power of what is deeper, and what that is multiplied with.
    pub falls: [f32; 3],
    /// The part of a hit, up to what the armour stops, that the armour loses.
    pub armour_wears: f32,
    /// The part of every cast that stands for what the player puts down and has no model there.
    pub sack: u16,
}
/// Of hits by a friend: what the editor's documentation gives (NVForever, `provocation.rs`).
pub const FRIENDS: [f32; 6] = [10.0, 0.5, 3.0, 0.0, 1000.0, 3.0];
/// NVForever's (`tuning.rs`, `mine.rs`), and the fall of the original's world.
pub const BLAST: [f32; 12] = [0.6, 0.25, 686.7, 0.5, 0.87, 0.3, 0.01, 0.6, 140.0, 0.2, 1.6, 0.35];
/// What the editor's documentation gives for them (NVForever, `detection.rs`), and the last as the game has it.
pub const NOTICE: [f32; 34] = [
    -35.0, 0.5, 2500.0, 2.0, 2.0, 0.1, 12.0, 0.5, 1.5, 2.0, 1.6, 0.01, 0.2, 0.0, 1.4, 0.0, 3.0, 10.0, 90.0, 0.2, -0.2, -0.4, 5.0, 50.0, 10.0, 10.0, 20.0,
    -20.0, 0.0, 95.0, 100.0, 50.0, 10.0, 0.57,
];
/// The numbers of the fight, in the order of `story::Setting` from `DAMAGE_TIMES` on.
#[derive(Clone, Copy, Debug)]
#[rustfmt::skip]
pub struct Fight {
    pub damage_times: f32, pub damage_base: f32, pub damage_per_skill: f32, pub blow_per_strength: f32, pub blow_strength: f32,
    pub hands_base: f32, pub hands_per_skill: f32, pub sneak_shot: f32, pub sneak_blow: f32, pub critical_base: f32, pub critical_per_luck: f32,
    pub resistance_most: f32, pub reach: f32, pub spread_unaimed: f32, pub spread_walking: f32, pub spread_running: f32, pub spread_standing: f32,
    pub spread_skill: f32, pub spread_least: f32, pub spread_strength: f32, pub spread_asked: f32, pub kill_share: f32,
}
impl Fight {
    fn numbers(&self) -> [f32; 22] {
        let f = self;
        [
            f.damage_times, f.damage_base, f.damage_per_skill, f.blow_per_strength, f.blow_strength, f.hands_base, f.hands_per_skill, f.sneak_shot,
            f.sneak_blow, f.critical_base, f.critical_per_luck, f.resistance_most, f.reach, f.spread_unaimed, f.spread_walking, f.spread_running,
            f.spread_standing, f.spread_skill, f.spread_least, f.spread_strength, f.spread_asked, f.kill_share,
        ]
    }
}
impl Default for Fight {
    fn default() -> Self {
        Fight {
            damage_times: 1.0, damage_base: 0.5, damage_per_skill: 0.5, blow_per_strength: 0.5, blow_strength: 0.0, hands_base: 0.5,
            hands_per_skill: 0.05, sneak_shot: 2.0, sneak_blow: 5.0, critical_base: 0.0, critical_per_luck: 1.0, resistance_most: 85.0, reach: 107.0,
            spread_unaimed: 0.2, spread_walking: 0.1, spread_running: 0.2, spread_standing: 0.1, spread_skill: 0.5, spread_least: 0.01,
            spread_strength: 0.025, spread_asked: 0.01, kill_share: 40.0,
        }
    }
}
impl Settings {
    #[must_use]
    pub fn numbers(&self) -> Vec<f32> {
        let s = self;
        [
            s.skill_base, s.skill_per_point, s.skill_per_luck, s.tag_bonus, s.health_base, s.health_per_endurance, s.health_per_level, s.carry_base,
            s.carry_per_strength, s.action_base, s.action_per_agility, s.level_first, s.level_step, s.say_once_hours, s.dim_intelligence,
            s.special_points, s.tags, s.traits,
        ]
        .into_iter()
        .chain(s.fight.numbers())
        .chain(s.trade)
        .chain(s.picked)
        .chain(s.aid)
        .chain(s.notice)
        .chain(s.blast)
        .chain(s.friends)
        .chain([s.habit_from])
        .chain(s.falls)
        .chain([s.armour_wears, f32::from(s.sack)])
        .collect()
    }
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            skill_base: 2.0, skill_per_point: 2.0, skill_per_luck: 0.5, tag_bonus: 15.0, health_base: 100.0, health_per_endurance: 20.0,
            health_per_level: 5.0, carry_base: 150.0, carry_per_strength: 10.0, action_base: 65.0, action_per_agility: 3.0, level_first: 200.0,
            level_step: 150.0, say_once_hours: 12.0, dim_intelligence: 3.0, special_points: 5.0, tags: 3.0, traits: 2.0,
            fight: Fight::default(), trade: [1.55, -0.45, 0.45, 0.45], picked: [20.0, 30.0, 40.0, 50.0, 60.0], aid: [1.0, 2.0, 1.0, 2.0],
            notice: NOTICE, blast: BLAST, friends: FRIENDS, habit_from: 70.0, falls: [600.0, 1.65, 0.0252], armour_wears: 0.35, sack: NO_BODY,
        }
    }
}

/// In the order of `story::Known`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    pub player: Form,
    pub player_person: Form,
    pub greeting: Form,
    pub farewell: Form,
    pub hour: Form,
    pub days: Form,
    pub time_scale: Form,
    pub money: Form,
    pub hit_line: Form,
    pub death_line: Form,
    pub fight_line: Form,
    pub start_quest: Form,
    pub start_place: Form,
    pub fists: Form,
    pub pin: Form,
}

/// A story being put together.
#[derive(Default)]
pub struct Story {
    pub forms: Vec<FormEntry>,
    by_id: HashMap<u32, Form>,
    texts: Vec<u32>,
    text_of: HashMap<Vec<u8>, Text>,
    letters: Vec<u8>,
    numbers: Vec<f32>,
    pub code: Vec<u32>,
    piece_of: HashMap<Vec<u32>, Code>,
    pub links: Vec<u16>,
    pub globals: Vec<f32>,
    pub scripts: Vec<Script>,
    pub blocks: Vec<Block>,
    pub instances: Vec<Instance>,
    pub variables: u32,
    pub quests: Vec<Quest>,
    pub stages: Vec<Stage>,
    pub goals: Vec<Goal>,
    pub targets: Vec<Target>,
    pub topics: Vec<Topic>,
    pub lines: Vec<Line>,
    pub responses: Vec<Response>,
    pub voiced: Vec<Voiced>,
    pub persons: Vec<Person>,
    pub items: Vec<Item>,
    pub things: Vec<Thing>,
    pub places: Vec<Place>,
    pub placed: Vec<Placed>,
    pub packages: Vec<Package>,
    pub messages: Vec<Message>,
    pub buttons: Vec<Button>,
    pub perks: Vec<Perk>,
    pub effects: Vec<Effect>,
    pub fades: Vec<Fade>,
    pub fade_keys: Vec<FadeKey>,
    pub lists: Vec<ListEntry>,
    pub values: Vec<ValueEntry>,
    pub relations: Vec<Relation>,
    pub order: Vec<u16>,
    pub sights: Vec<Sight>,
    pub sight_points: Vec<SightPoint>,
    pub weapons: Vec<Weapon>,
    pub ammo: Vec<Ammo>,
    pub recipes: Vec<Recipe>,
    pub doses: Vec<Dose>,
    pub odds: Vec<Odd>,
    /// Those of the last persons may be left out: they neither guard themselves nor throw.
    pub manners: Vec<Manner>,
    pub throws: Vec<Throw>,
    pub habits: Vec<Habit>,
    pub wears: Vec<Wear>,
    pub settings: Settings,
    pub known: Known,
}

/// Something that did not fit into the numbers of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct TooMany(pub &'static str);
impl std::fmt::Display for TooMany {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "too many {} for one story file", self.0)
    }
}
impl std::error::Error for TooMany {}

impl Story {
    pub fn new() -> Story {
        let mut s = Story { forms: vec![FormEntry::default()], code: vec![Op::End as u32], ..Default::default() };
        s.text("");
        s
    }

    /// The place of a form in the table; made with its first mention. What it is comes later, with [`Story::define`].
    pub fn form(&mut self, id: u32) -> Form {
        if id == 0 {
            return 0;
        }
        *self.by_id.entry(id).or_insert_with(|| {
            assert!(self.forms.len() < 0xffff, "too many forms for one story file");
            self.forms.push(FormEntry { id, ..Default::default() });
            (self.forms.len() - 1) as Form
        })
    }
    pub fn known_form(&self, id: u32) -> Option<Form> {
        self.by_id.get(&id).copied()
    }
    pub fn define(&mut self, id: u32, kind: Kind, index: usize) -> Form {
        let f = self.form(id);
        self.forms[f as usize].kind = kind as u8;
        self.forms[f as usize].index = u16::try_from(index).expect("too many entries for one story file");
        f
    }

    /// Another entry for the same number, for something that comes in several kinds. Scripts take them for one.
    pub fn another(&mut self, id: u32, kind: Kind, index: usize) -> Form {
        assert!(self.forms.len() < 0xffff, "too many forms for one story file");
        self.forms.push(FormEntry { id, kind: kind as u8, flags: 0, index: u16::try_from(index).expect("too many entries for one story file") });
        (self.forms.len() - 1) as Form
    }

    /// The letters are of 8 bits, Windows-1252; what it lacks becomes a question mark.
    pub fn text(&mut self, s: &str) -> Text {
        let bytes: Vec<u8> = s.chars().map(letter).collect();
        if let Some(&t) = self.text_of.get(&bytes) {
            return t;
        }
        let t = Text::try_from(self.texts.len()).expect("too many texts for one story file");
        self.texts.push(self.letters.len() as u32);
        self.letters.extend(&bytes);
        self.letters.push(0);
        self.text_of.insert(bytes, t);
        t
    }

    pub fn number(&mut self, x: f32) -> i32 {
        if let Some(i) = self.numbers.iter().position(|n| n.to_bits() == x.to_bits()) {
            return i as i32;
        }
        self.numbers.push(x);
        (self.numbers.len() - 1) as i32
    }

    pub fn links(&mut self, of: impl IntoIterator<Item = u16>) -> (u16, usize) {
        let first = self.links.len();
        self.links.extend(of);
        (u16::try_from(first).expect("too many links for one story file"), self.links.len() - first)
    }

    /// Things and how many of each, as `Person`, `Thing` and `Recipe` have them: where they begin, and how many pairs.
    pub fn pairs(&mut self, of: &[(Form, u16)]) -> (u16, u16) {
        (self.links(of.iter().flat_map(|(f, n)| [*f, *n])).0, of.len() as u16)
    }

    /// A part of a land: the ground inside any of these rings of corners.
    pub fn region(&mut self, id: u32, world: Form, areas: &[Vec<[f32; 2]>]) -> Form {
        let halves = |x: f32| [x.to_bits() as u16, (x.to_bits() >> 16) as u16];
        let rings = areas.iter().flat_map(|a| std::iter::once(a.len() as u16).chain(a.iter().flatten().flat_map(move |x| halves(*x))));
        let all: Vec<u16> = [world, areas.len() as u16].into_iter().chain(rings).collect();
        let (first, _) = self.links(all);
        self.define(id, Kind::Region, first as usize)
    }

    /// Puts a piece of code into the file; 0 for an empty one.
    pub fn place(&mut self, piece: &Piece) -> Code {
        if piece.words.is_empty() {
            return 0;
        }
        // Many conditions are the same.
        if let Some(&same) = self.piece_of.get(&piece.words) {
            return same;
        }
        let at = self.code.len() as u32;
        self.code.extend(piece.at(at));
        self.code.push(Op::End as u32);
        self.piece_of.insert(piece.words.clone(), at);
        at
    }

    pub fn instance(&mut self, script: u16, owner: Form) -> u16 {
        let first_variable = self.variables;
        self.variables += self.scripts[script as usize].variables as u32;
        self.instances.push(Instance { script, owner, first_variable });
        let i = self.instances.len() - 1;
        assert!(i < NO_INSTANCE as usize, "too many scripts for one story file");
        i as u16
    }

    /// An aid without conditions that gives this much health at once: where its dose lies.
    pub fn dose(&mut self, amount: u16) -> u16 {
        self.doses.push(Dose { amount, value: 16, ..Default::default() });
        (self.doses.len() - 1) as u16
    }

    /// `Perk::asked`, once all code is there.
    pub fn count_asked(&mut self) {
        let has = function("HasPerk").expect("a function of ours").number;
        for (i, w) in self.code.iter().enumerate() {
            let arguments = (w >> 24 & 15) as usize;
            if w & 255 != Op::Call as u32 || (w >> 8 & 0xffff) as u16 != has || arguments == 0 || i < arguments {
                continue;
            }
            let named = self.code[i - arguments];
            let Some(f) = self.forms.get((named >> 8) as usize).filter(|f| named & 255 == Op::Int as u32 && f.kind == Kind::Perk as u8) else { continue };
            self.perks[f.index as usize].asked += 1;
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        fn raw<T: Plain>(v: &[T]) -> (Vec<u8>, u32) {
            // Safe: `Plain` types have no gaps.
            let b = unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), std::mem::size_of_val(v)) };
            (b.to_vec(), v.len() as u32)
        }
        let k = &self.known;
        let known = [
            k.player, k.player_person, k.greeting, k.farewell, k.hour, k.days, k.time_scale, k.money, k.hit_line, k.death_line, k.fight_line,
            k.start_quest, k.start_place, k.fists, k.pin,
        ];
        let (mut weapons, mut ammo) = (self.weapons.clone(), self.ammo.clone());
        weapons.sort_by_key(|w| w.item);
        ammo.sort_by_key(|a| a.item);
        let (mut manners, mut throws) = (self.manners.clone(), self.throws.clone());
        manners.resize(self.persons.len(), Manner::default());
        throws.sort_by_key(|t| t.item);
        let mut wears = self.wears.clone();
        wears.sort_by_key(|w| w.item);
        let mut loose: Vec<u16> = (0..self.placed.len()).filter(|&i| self.placed[i].flags & LOOSE != 0).map(|i| i as u16).collect();
        loose.sort_by_key(|&i| self.forms[self.placed[i as usize].form as usize].id);
        // In the order of `story::Table`.
        let tables = [
            raw(&self.texts), raw(&self.letters), raw(&self.numbers), raw(&self.code), raw(&self.forms), raw(&self.links), raw(&self.globals),
            raw(&self.scripts), raw(&self.blocks), raw(&self.instances), raw(&self.quests), raw(&self.stages), raw(&self.goals), raw(&self.targets),
            raw(&self.topics), raw(&self.lines), raw(&self.responses), raw(&self.voiced), raw(&self.persons), raw(&self.items), raw(&self.things),
            raw(&self.places), raw(&self.placed), raw(&self.packages), raw(&self.messages), raw(&self.buttons), raw(&self.perks), raw(&self.effects),
            raw(&self.fades), raw(&self.fade_keys), raw(&self.lists), raw(&self.values), raw(&self.relations), raw(&self.settings.numbers()),
            raw(&known), raw(&self.order), raw(&self.sights), raw(&self.sight_points), raw(&weapons), raw(&ammo),
            raw(&self.recipes), raw(&loose), raw(&self.doses), raw(&self.odds), raw(&manners), raw(&throws), raw(&self.habits), raw(&wears),
        ];
        let head = 16 + 8 * tables.len();
        let mut out = vec![0; head];
        for (i, (bytes, count)) in tables.iter().enumerate() {
            let offset = out.len() as u32;
            out[16 + 8 * i..20 + 8 * i].copy_from_slice(&offset.to_le_bytes());
            out[20 + 8 * i..24 + 8 * i].copy_from_slice(&count.to_le_bytes());
            out.extend(bytes);
            out.resize(out.len().next_multiple_of(16), 0);
        }
        let size = out.len() as u32;
        out[0..4].copy_from_slice(b"STRY");
        out[4..8].copy_from_slice(&VERSION.to_le_bytes());
        out[8..12].copy_from_slice(&size.to_le_bytes());
        out[12..16].copy_from_slice(&self.variables.to_le_bytes());
        out
    }

    /// The first thing that is wrong with the numbers of entries, if any.
    pub fn fits(&self) -> Result<(), TooMany> {
        for (n, what) in [
            (self.forms.len(), "forms"), (self.links.len(), "links"), (self.lines.len(), "lines"), (self.responses.len(), "responses"),
            (self.voiced.len(), "voices"), (self.order.len(), "lines in topics"), (self.stages.len(), "stages"), (self.placed.len(), "placed things"),
        ] {
            if n >= 0xffff {
                return Err(TooMany(what));
            }
        }
        Ok(())
    }
}

/// A letter in Windows-1252.
pub fn letter(c: char) -> u8 {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™',
        'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match c as u32 {
        0..=0x7f | 0xa0..=0xff => c as u8,
        _ => HIGH.iter().position(|&h| h == c).map_or(b'?', |i| 0x80 + i as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters() {
        assert_eq!("aé’—漢".chars().map(letter).collect::<Vec<_>>(), [b'a', 0xe9, 0x92, 0x97, b'?']);
    }

    #[test]
    fn the_same_text_and_the_same_condition_are_kept_once() {
        let mut s = Story::new();
        assert_eq!((s.text("kiln"), s.text("salt"), s.text("kiln"), s.text("")), (1, 2, 1, 0));
        let one = Piece::new().int(3).call("GetRandomPercent", 0, false).op(Op::Lt);
        let two = Piece::new().int(3).op(Op::Neg);
        let (a, b, c) = (s.place(&one), s.place(&two), s.place(&one));
        assert!(a == c && a < b && a > 0);
        assert_eq!(s.place(&Piece::new()), 0);
    }
}
