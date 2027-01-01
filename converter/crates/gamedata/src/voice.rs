//! Recorded speech.

use crate::Game;
use fnv_esm::LoadOrder;
use fnv_voice::VoiceBank;
use std::error::Error;

/// One recording: response `response` (from 0, in the record's order) of a line, by a voice type. Numbers are form numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Recording {
    pub info: u32,
    pub response: u32,
    pub voice: u32,
}

/// How far each of the 16 mouth shapes of a `.lip` file opens the mouth: between the lips, seen from in front.
/// Our own estimate from how the sounds are spoken. In the file's order: aah, big aah, b/m/p, ch/j/sh, d/s/t, ee, eh,
/// f/v, i, k, n, oh, ooh, r, th, w.
const OPEN: [f32; 16] = [0.75, 1.0, 0.0, 0.25, 0.2, 0.4, 0.6, 0.1, 0.45, 0.4, 0.3, 0.75, 0.35, 0.3, 0.3, 0.2];

pub struct Voices {
    bank: VoiceBank,
}

impl Game {
    pub fn voices(&self) -> Result<Voices, Box<dyn Error>> {
        Ok(Voices { bank: VoiceBank::build(&LoadOrder::new(&self.plugins)?, self.files.clone()) })
    }
}

impl Voices {
    /// Everything recorded for a quest, by its editor name, sorted.
    #[must_use]
    pub fn of_quest(&self, name: &str) -> Vec<Recording> {
        let ix = &self.bank.index;
        let quests: Vec<u32> = ix.edids.iter().filter(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(id, _)| *id).collect();
        self.recorded(|l| l.quest.is_some_and(|q| quests.contains(&q)))
    }

    /// Every recording of the game that a line leads to.
    #[must_use]
    pub fn all(&self) -> Vec<Recording> {
        self.recorded(|_| true)
    }

    fn recorded(&self, wanted: impl Fn(&fnv_voice::Line) -> bool) -> Vec<Recording> {
        let ix = &self.bank.index;
        let mut out = vec![];
        for (&info, l) in ix.lines.iter().filter(|(_, l)| wanted(l)) {
            for response in 0..l.responses.len() {
                let found = ix.voice_types.keys().filter(|v| self.bank.file_for_voice(info, response, **v).is_some());
                out.extend(found.map(|&voice| Recording { info, response: response as u32, voice }));
            }
        }
        out.sort_unstable();
        out
    }

    fn file(&self, l: Recording) -> Option<String> {
        self.bank.file_for_voice(l.info, l.response as usize, l.voice)
    }

    /// Seconds, from the file's head.
    #[must_use]
    pub fn seconds(&self, l: Recording) -> Option<f64> {
        self.bank.seconds(&self.file(l)?)
    }

    /// The recording as it is kept: Ogg Vorbis.
    #[must_use]
    pub fn ogg(&self, l: Recording) -> Option<Vec<u8>> {
        self.bank.read(&self.file(l)?)
    }

    /// How far the mouth is open, 0 to 1, `count` values from the sound's start on, 30 a second as in the file.
    #[must_use]
    pub fn mouth(&self, l: Recording, count: usize) -> Option<Vec<f32>> {
        let lip = self.bank.lip(&self.file(l)?)?;
        let at = |i: usize| {
            let w = lip.sample(i as f64 / 30.0)?;
            Some(OPEN.iter().zip(&w).map(|(o, w)| o * w.max(0.0)).sum::<f32>().min(1.0))
        };
        Some((0..count).map(|i| at(i).unwrap_or(0.0)).collect())
    }
}
