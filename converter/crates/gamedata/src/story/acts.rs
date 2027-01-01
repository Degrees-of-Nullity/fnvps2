//! What people do with their bodies while they say a line.

use super::Tales;
use crate::Recording;
use fnv_game::cond::Cmp;
use fnv_game::data::IdleDef;
use fnv_sim::FormId;

/// An animation that a response names, for who says it or for who listens.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Act {
    /// The number of the record.
    pub id: u32,
    /// The animation, where the game has it.
    pub file: String,
    /// How often the part of it that repeats is played, at least once; `None`: until something else begins.
    pub times: Option<u32>,
}

impl Tales<'_> {
    fn act(&self, idle: FormId) -> Option<Act> {
        let d: &IdleDef = self.data.idles.get(&idle)?;
        let file = format!("meshes\\{}", d.model.as_deref()?.to_ascii_lowercase());
        // Where the game rolls dice between two numbers, the smaller one.
        let times = (d.loop_min != 255 || d.loop_max != 255).then(|| u32::from(d.loop_min.min(d.loop_max)).max(1));
        (d.has_file() && self.game.exists(&file)).then_some(Act { id: idle.0, file, times })
    }

    /// What the response of a recording names for who says it, and for who listens.
    #[must_use]
    pub fn acts(&self, r: &Recording) -> [Option<Act>; 2] {
        let Some(said) = self.data.infos.get(&FormId(r.info)).and_then(|d| d.responses.get(r.response as usize)) else { return [None, None] };
        [said.speaker_idle, said.listener_idle].map(|i| self.act(i?))
    }

    /// Kind and strength of the mood of a response, as the game numbers them.
    #[must_use]
    pub fn mood(&self, r: &Recording) -> (u8, i32) {
        self.data.infos.get(&FormId(r.info)).and_then(|d| d.responses.get(r.response as usize)).map_or((0, 0), |r| (r.emotion, r.emotion_value))
    }

    /// Seconds that a recording lasts, from the head of its file.
    #[must_use]
    pub fn lasts(&self, r: &Recording) -> Option<f64> {
        self.voices.seconds(&self.voices.file_for_voice(r.info, r.response as usize, r.voice)?)
    }
}

/// Moods as the game numbers them: neutral, anger, disgust, fear, sadness, happiness, surprise.
pub const MOODS: usize = 7;
/// Entries of a row of [`Manners`], from which the engine takes one at random.
pub const ROW: usize = 32;
/// How many animations for people who talk with each other are taken of one mood: they take memory.
const EACH: usize = 4;

/// What people do while they talk: to the player, to somebody else, and sitting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Manners {
    pub acts: Vec<Act>,
    /// By who is talked to (the player, somebody else, anybody by who sits) and mood: acts, each as often as the game would take it.
    pub rows: Vec<[u8; ROW]>,
    /// For each recording: the act that it names, and its mood.
    pub lines: Vec<(Option<u8>, u8)>,
}

/// The conditions that the tree of idles asks of a talk, by the game's numbers.
const RANDOM: u16 = 77;
const TALKS: u16 = 141;
const MOOD: u16 = 435;

impl Tales<'_> {
    /// How likely the game is to go on to this idle when it comes to it, for a mood; `None`: it asks for something else.
    fn chance(&self, idle: FormId, mood: usize) -> Option<f64> {
        let (mut all, mut any) = (1.0, 0.0);
        for c in self.data.idles[&idle].conditions.as_ref()? {
            let fnv_game::cond::Operand::Value(v) = c.rhs else { return None };
            let equal = |is: f64| match c.cmp { Cmp::Eq => Some(is == v), Cmp::Ne => Some(is != v), _ => None }.map(f64::from);
            let one = match (c.function, c.cmp) {
                (RANDOM, Cmp::Lt | Cmp::Le) => v / 100.0,
                (TALKS, _) => equal(1.0)?,
                (MOOD, _) => equal(mood as f64)?,
                _ => return None,
            };
            any = 1.0 - (1.0 - any) * (1.0 - one);
            if !c.or {
                (all, any) = (all * any, 0.0);
            }
        }
        Some(all)
    }

    /// What the game would play below a node, and how often of 1.
    fn below(&self, tree: &Tree, node: FormId, mood: usize, part: f64, out: &mut Vec<(FormId, f64)>) {
        let mut left = part;
        for &c in tree.get(&Some(node)).into_iter().flatten() {
            let Some(chance) = self.chance(c, mood) else { continue };
            if chance <= 0.0 {
                continue;
            }
            if tree.contains_key(&Some(c)) {
                self.below(tree, c, mood, left * chance, out);
            } else {
                out.push((c, left * chance));
            }
            left *= 1.0 - chance;
        }
    }

    /// What people do while they say these recordings.
    #[must_use]
    pub fn manners(&self, all: &[Recording]) -> Manners {
        let tree = fnv_game::data::idle_children(&self.data.idles);
        let mut m = Manners::default();
        let number = |a: Act, acts: &mut Vec<Act>| -> Option<u8> {
            let same = acts.iter().position(|b| (&b.file, b.times) == (&a.file, a.times));
            same.or_else(|| (acts.len() < 254).then(|| { acts.push(a); acts.len() - 1 })).map(|i| i as u8)
        };
        for r in all {
            let named = self.acts(r)[0].clone().and_then(|a| number(a, &mut m.acts));
            m.lines.push((named, self.mood(r).0.min(MOODS as u8 - 1)));
        }
        for (group, most) in [("NoWeightShift", usize::MAX), ("NPCTalking", EACH), ("ChairTalk", usize::MAX)] {
            for mood in 0..MOODS {
                let mut found = vec![];
                if let Some(node) = self.data.by_edid(group) {
                    self.below(&tree, node, mood, 1.0, &mut found);
                }
                let mut found: Vec<(Act, f64)> = found.into_iter().filter_map(|(f, c)| Some((self.act(f)?, c))).collect();
                found.truncate(most);
                let sum: f64 = found.iter().map(|f| f.1).sum();
                let mut row = [u8::MAX; ROW];
                let (mut upto, mut from) = (0.0, 0);
                for (a, c) in found {
                    upto += c / sum;
                    let to = (upto * ROW as f64).round() as usize;
                    if to > from {
                        if let Some(n) = number(a, &mut m.acts) {
                            row[from..to].fill(n);
                        }
                    }
                    from = to;
                }
                m.rows.push(row);
            }
        }
        m
    }
}
type Tree = std::collections::HashMap<Option<FormId>, Vec<FormId>>;
