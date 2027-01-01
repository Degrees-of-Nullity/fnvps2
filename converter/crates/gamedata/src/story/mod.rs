//! Quests, talk, people, belongings and scripts, as a story file (format/story.md): a part of the game, given by places and quests.

mod acts;
mod aids;
mod arms;
mod code;
mod gather;
mod held;
pub mod loads;
mod make;
mod odds;
pub mod wmap;

pub use acts::{Act, Manners, MOODS, ROW};
pub use held::Arm;
pub use loads::{LoadEmblem, LoadEmblemPiece, LoadLocation, LoadPage, LoadPicture, LoadSet, LoadTipStyle, SkipReason, EMBLEM_MODEL, EXCLUDED_TIPS};
pub use wmap::{WorldMapData, WorldMapMarker};

use crate::seat::Seats;
use crate::{Game, People, Person, Places, Recording};
use fnv_esm::LoadOrder;
use fnv_game::GameData;
use fnv_script::FunctionTable;
use fnv_sim::{FormId, RefTable};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;

/// The part of the game that is wanted.
#[derive(Debug, Clone, Default)]
pub struct Scope {
    /// Rooms, by number.
    pub rooms: Vec<u32>,
    /// Squares of land: editor name of the world, from and to x, from and to y. The rooms behind their doors belong to it.
    pub land: Vec<(String, [i32; 2], [i32; 2])>,
    /// Quests by editor name. Those that somebody who stands there talks about are added.
    pub quests: Vec<String>,
    /// Also the lines that nobody in particular says: only by kind of voice.
    pub voices: bool,
    pub start_quest: String,
    pub start_room: u32,
}

impl Scope {
    /// The first hours: the town where the game begins, the land around it, and the quests that lead through them.
    pub fn opening() -> Scope {
        Scope {
            rooms: Vec::new(),
            // The second: the graves on the hill, where one of the plants of the second lesson grows.
            land: vec![("WastelandNV".into(), [-21, -15], [-5, 2]), ("WastelandNV".into(), [-16, -15], [3, 3])],
            // The fight for the town, from both sides. The last three: what the first ones start or ask.
            quests: ["VCG00", "VCG01", "VCG01Test", "VCG02", "VCG03", "VCG04", "CGTutorial", "VMS16", "VMS16b", "VGenericTimer", "VMQ01", "VDLCPackQuest"].map(String::from).to_vec(),
            voices: false,
            start_quest: "VCG00".into(),
            start_room: 0x103df9,
        }
    }
}

/// One spoken line of the opening's narration, as talks read lines: cleaned text and its recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NarrationLine {
    pub text: String,
    pub recording: Recording,
}

pub struct Made {
    pub story: story::Story,
    pub report: Report,
    /// Places of variables: by the number of what has the script, and name in lower case.
    pub variables: HashMap<(u32, String), u32>,
    /// Rooms of the scope, by number: the one to begin in first. Then its squares of land.
    pub rooms: Vec<u32>,
    pub land: Vec<u32>,
    /// What a number of `Person::body` means.
    pub bodies: Vec<Look>,
    /// Which bodies can be in which place, those from elsewhere too.
    pub comes: BTreeSet<(u32, u16)>,
    /// What a number of `Voiced::clip` means.
    pub clips: Vec<Recording>,
    /// What has a model of its own and is no part of its room. `Placed::model` is left open: it counts in the file for that room.
    pub own: Vec<Own>,
    /// What else can be taken: it stays in its room's picture. Whether it can be told apart there is for others to find out (`story::LOOSE`).
    pub loose: Vec<Own>,
    /// Weapons that can be seen in a hand. `Weapon::part` is left open.
    pub arms: Vec<Arm>,
    /// The model and size of the bag that stands for what the player puts down. `Settings::sack` is left open.
    pub sack: Option<(String, f32)>,
}

/// Somebody who shows how a body looks: number of the kind, and of the one who is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub base: u32,
    pub placed: u32,
}

/// Something placed that is taken, moved, opened or switched on and off.
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    /// Its place in the table of what is placed.
    pub index: usize,
    pub id: u32,
    /// The room or the square of land it stands in.
    pub place: u32,
    pub model: String,
    pub scale: f32,
    /// Other pictures that a script gives it, from number 1 on.
    pub pictures: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Report {
    /// Functions that scripts call and the engine does not have, and in which scripts.
    pub unknown: BTreeMap<String, Vec<String>>,
    /// Functions that mean nothing here, and how often they are called.
    pub ignored: BTreeMap<String, u32>,
    /// Statements that could not be read.
    pub unread: u32,
    /// Quests with everything they have.
    pub quests: Vec<String>,
    /// Quests that something here leads on, and that do nothing here because the scope leaves them out.
    pub mute: Vec<String>,
    /// Moves by scripts of somebody whom only a variable names.
    pub moved_unnamed: u32,
}

/// The first of the ten faces that the game itself offers for each race and sex: a man, a woman.
const FACES: [(u32, [u32; 2]); 4] = [(0x19, [0x309FE, 0x568E2]), (0x38E5, [0x568C3, 0x30A39]), (0x38E6, [0x568FA, 0x56908]), (0x424A, [0x309E5, 0x56948])];

/// The player of a race and sex, as the game offers it among its ready faces: face, hair and colours belong together. The player's own record is one
/// man of one race, and his colours added to another race's come out black (law 9.34). As tall as the player is, and in what everybody begins with.
pub fn player(people: &People, race: u32, female: bool) -> Result<Person, String> {
    player_wearing(people, race, female, 0)
}

/// The player of a race and sex wearing body armour `armor` (`0` for bare underwear), keeping the ready face and hair of the race.
pub fn player_wearing(people: &People, race: u32, female: bool, armor: u32) -> Result<Person, String> {
    let own = people.player(race, female)?;
    let Some(id) = FACES.iter().find(|f| f.0 == race).map(|f| f.1[usize::from(female)]) else { return Ok(own) };
    let mut face = if armor == 0 {
        match people.who(&format!("{id:08X}")) {
            Ok(f) => f,
            Err(_) => return Ok(own),
        }
    } else {
        people.placed_wearing(id, id, &[armor])?
    };
    face.scale = own.scale;
    Ok(face)
}

/// The game's quests, talk, people and scripts. Takes some seconds to make.
pub struct Tales<'a> {
    pub game: &'a Game,
    data: GameData,
    refs: RefTable,
    people: People<'a>,
    seats: Seats<'a>,
    places: Places<'a>,
    /// Colours that cover the picture: time, red, green, blue and how much.
    fades: HashMap<FormId, Vec<[f32; 5]>>,
    /// Globals that hold whole numbers only.
    whole: HashSet<FormId>,
    /// What the player may be.
    races: BTreeSet<FormId>,
    voices: Arc<fnv_voice::VoiceBank>,
    fight: fnv_combat::CombatForms,
}

const FUNCTIONS: &str = include_str!("../../../../../third_party/NVForever/schemas/script/functions.json");

impl Game {
    pub fn tales(&self) -> Result<Tales<'_>, Box<dyn Error>> {
        let order = LoadOrder::new(&self.plugins)?;
        let functions = serde_json::from_str(FUNCTIONS)?;
        let refs = RefTable::build(&order, &self.records);
        let data = GameData::build(&order, &self.records, FunctionTable::builtin()?, &functions, &refs);
        let (people, places) = (self.people()?, self.places()?);
        let seats = Seats::new(self, &order);
        let (mut fades, mut whole, mut races) = (HashMap::new(), HashSet::new(), BTreeSet::new());
        for (f, sig) in &data.sigs {
            let wanted = match sig {
                b"IMAD" => *b"NAM3",
                b"GLOB" => *b"FNAM",
                b"RACE" => *b"DATA",
                _ => continue,
            };
            let Some((_, record)) = fnv_world::fields::winner(&order, f.0) else { continue };
            record.visit_subrecords(|field, bytes| {
                if *field != wanted {
                    return;
                }
                if sig == b"GLOB" {
                    if bytes.first().is_some_and(|t| *t != b'f') {
                        whole.insert(*f);
                    }
                    return;
                }
                if sig == b"RACE" {
                    // Its flags: 1 may be played, 4 a child.
                    if bytes.get(32).is_some_and(|b| b & 5 == 1) {
                        races.insert(*f);
                    }
                    return;
                }
                let number = |b: &[u8; 4]| f32::from_le_bytes(*b);
                let numbers: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(number).collect();
                fades.insert(*f, numbers.as_chunks::<5>().0.to_vec());
            })?;
        }
        let voices = Arc::new(fnv_voice::VoiceBank::build(&order, self.files.clone()));
        let fight = fnv_combat::CombatForms::build(&order, &self.records);
        Ok(Tales { game: self, fight, data, refs, people, seats, places, fades, whole, races, voices })
    }
}

impl Tales<'_> {
    /// The number of what has this editor name; a hexadecimal number itself; `scripted:<script>#<n>`: the n-th placed thing that runs
    /// this script, `placed:<base>`: the first of this kind.
    pub fn resolve(&self, name: &str) -> Option<u32> {
        if name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("playerref") {
            return Some(FormId::PLAYER_REF.0);
        }
        if let Some(hex) = name.strip_prefix("0x") {
            return u32::from_str_radix(hex, 16).ok();
        }
        if let Some(script) = name.strip_prefix("scripted:") {
            let (script, n) = script.split_once('#').map_or((script, 1), |(s, n)| (s, n.parse().unwrap_or(1)));
            let script = FormId(self.resolve(script)?);
            return self.refs.refs.values().filter(|p| self.data.script_of_base(p.base) == Some(script)).nth(n - 1).map(|p| p.id.0);
        }
        if let Some(base) = name.strip_prefix("placed:") {
            let base = FormId(self.resolve(base)?);
            return self.refs.refs.values().find(|p| p.base == base).map(|p| p.id.0);
        }
        self.refs.by_edid(name).or_else(|| self.data.by_edid(name)).or_else(|| self.refs.cell_by_edid(name)).map(|f| f.0)
    }

    /// Editor name, for messages.
    pub fn name(&self, id: u32) -> String {
        self.data.name(FormId(id))
    }

    /// The one who shows how a body looks.
    pub fn person(&self, look: &Look) -> Result<Person, String> {
        self.people.placed(look.base, look.placed)
    }

    /// How they look after they lost what they wore: [`People::stripped`].
    pub fn stripped(&self, look: &Look) -> Result<Vec<([u32; 3], Person)>, String> {
        self.people.stripped(look.base, look.placed)
    }

    /// The player of a race that can be chosen, by its number.
    pub fn player(&self, race: u32, female: bool) -> Result<Person, String> {
        player(&self.people, race, female)
    }

    /// The player of a race and sex wearing body armour `armor` (`0` for bare underwear).
    pub fn player_wearing(&self, race: u32, female: bool, armor: u32) -> Result<Person, String> {
        player_wearing(&self.people, race, female, armor)
    }

    /// What that person sees of the own arms.
    pub fn hands(&self, who: &Person) -> Person {
        self.people.hands(who)
    }

    pub fn make(&self, scope: &Scope) -> Result<Made, Box<dyn Error>> {
        make::make(self, scope)
    }

    /// The lines of a dialogue topic by editor name (the opening's narration), in the order talks try them.
    /// Text has acting notes and extra spaces removed as talks do; each line has its one voice file.
    pub fn narration(&self, topic_name: &str) -> Result<Vec<NarrationLine>, String> {
        narration_from(
            topic_name,
            |name| self.data.by_edid(name).filter(|t| self.data.topic_defs.contains_key(t)),
            |topic| self.data.lines_tried(topic),
            |line| self.data.infos.get(&line),
            |line, ri| {
                choose_voice(
                    line,
                    self.voices.index.voice_types.keys().copied(),
                    |vt| self.voices.file_for_voice(line.0, ri, vt).is_some(),
                )
            },
        )
    }
}

fn choose_voice(line: FormId, candidates: impl Iterator<Item = u32>, has_file: impl Fn(u32) -> bool) -> Result<u32, String> {
    let mut chosen = None;
    for voice in candidates {
        if !has_file(voice) { continue; }
        if chosen.is_some() { return Err(format!("line {:08X} has more than one voice", line.0)); }
        chosen = Some(voice);
    }
    chosen.ok_or_else(|| format!("line {:08X} has no voice", line.0))
}

fn narration_from<'a, F, L, I, V>(topic_name: &str, find_topic: F, lines_for: L, info_of: I, voice_of: V) -> Result<Vec<NarrationLine>, String>
where
    F: FnOnce(&str) -> Option<FormId>,
    L: FnOnce(FormId) -> Vec<FormId>,
    I: Fn(FormId) -> Option<&'a fnv_game::data::InfoDef>,
    V: Fn(FormId, usize) -> Result<u32, String>,
{
    let topic = find_topic(topic_name).ok_or_else(|| format!("there is no topic {topic_name}"))?;
    let lines = lines_for(topic);
    if lines.is_empty() { return Err(format!("topic {topic_name} has no lines")); }
    let mut out = Vec::new();
    for line in lines {
        let info = info_of(line).ok_or_else(|| format!("line {:08X} is missing", line.0))?;
        if info.responses.is_empty() { return Err(format!("line {:08X} has no response", line.0)); }
        for (ri, r) in info.responses.iter().enumerate() {
            let text = make::shown_text(&r.text);
            if text.is_empty() { return Err(format!("line {:08X} has no text", line.0)); }
            let voice = voice_of(line, ri)?;
            out.push(NarrationLine { text, recording: Recording { info: line.0, response: ri as u32, voice } });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod narration_tests {
    use super::*;

    fn info(texts: &[&str]) -> fnv_game::data::InfoDef {
        let responses = texts.iter().enumerate().map(|(i, text)| fnv_game::data::Response {
            number: i as u8 + 1,
            emotion: 0,
            emotion_value: 0,
            sound: None,
            use_emotion_animation: false,
            text: (*text).into(),
            notes: String::new(),
            speaker_idle: None,
            listener_idle: None,
        }).collect();
        fnv_game::data::InfoDef {
            quest: None,
            speaker: None,
            conditions: vec![],
            begin: None,
            end: None,
            topic: None,
            say_once: false,
            goodbye: false,
            response_chars: vec![],
            record_flags: 0,
            info_type: 0,
            next_speaker: 0,
            flags: 0,
            prompt: None,
            responses,
            choices: vec![],
            link_from: vec![],
            follow_ups: vec![],
            add_topics: vec![],
            challenge_form: None,
            challenge_difficulty: None,
            has_previous: false,
            previous: None,
            previous_topic: None,
        }
    }

    #[test]
    fn narration_reports_missing_topic_lines_responses_text_and_voice() {
        let missing = narration_from::<_, _, _, _>("VIntroNarration", |_| None, |_| panic!(), |_| panic!(), |_, _| unreachable!());
        assert_eq!(missing.unwrap_err(), "there is no topic VIntroNarration");
        let empty = narration_from("VIntroNarration", |_| Some(FormId(1)), |_| vec![], |_| panic!(), |_, _| unreachable!());
        assert_eq!(empty.unwrap_err(), "topic VIntroNarration has no lines");
        let line = FormId(2);
        let gone = narration_from("VIntroNarration", |_| Some(FormId(1)), |_| vec![line], |_| None, |_, _| unreachable!());
        assert_eq!(gone.unwrap_err(), "line 00000002 is missing");
        let no_response = info(&[]);
        let blank = narration_from("VIntroNarration", |_| Some(FormId(1)), |_| vec![line], |_| Some(&no_response), |_, _| unreachable!());
        assert_eq!(blank.unwrap_err(), "line 00000002 has no response");
        let notes_only = info(&["{Coughs}  ", "kept"]);
        let said = narration_from("VIntroNarration", |_| Some(FormId(1)), |_| vec![line], |_| Some(&notes_only), |_, ri| Ok(7 + ri as u32));
        assert_eq!(said.unwrap_err(), "line 00000002 has no text");

        let clean = info(&[" {warm}First  line. ", "Second {pause}line."]);
        let got = narration_from("VIntroNarration", |_| Some(FormId(1)), |_| vec![line], |_| Some(&clean), |_, ri| Ok(7 + ri as u32)).unwrap();
        assert_eq!(got, vec![
            NarrationLine { text: "First line.".into(), recording: Recording { info: 2, response: 0, voice: 7 } },
            NarrationLine { text: "Second line.".into(), recording: Recording { info: 2, response: 1, voice: 8 } },
        ]);
    }

    #[test]
    fn narration_needs_exactly_one_voice_file() {
        let line = FormId(0x1234);
        assert_eq!(choose_voice(line, [1u32, 2].into_iter(), |_| false).unwrap_err(), "line 00001234 has no voice");
        assert_eq!(choose_voice(line, [1u32, 2].into_iter(), |v| v == 2).unwrap(), 2);
        assert_eq!(choose_voice(line, [1u32, 2].into_iter(), |_| true).unwrap_err(), "line 00001234 has more than one voice");
    }
}
