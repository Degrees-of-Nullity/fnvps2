//! What is heard by itself in a place: its air, loops where things stand, and what is heard there now and then.

use crate::take::Take;
use crate::Place;
use gamedata::story::Made;
use gamedata::{Effect, Placed, Places, Sounds};
use roomtool::sounds::encode;
use speech::sound::Sound;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Something that is heard by itself. Without a place it is in all the air.
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    /// The game's number of the sound.
    pub sound: u32,
    pub at: Option<[f32; 3]>,
    pub loops: bool,
    /// Percent, of what does not loop: in every second where it stands, and of the air in every ten.
    pub chance: u8,
    /// Of what is placed, in the story: 0 when that does not know it.
    pub form: u16,
    /// What is placed there; 0: the air.
    pub base: u32,
}

/// What each place has. `kinds` gets the forms that name a sound, for the table of docs/sound.md: the first word says what of it is played.
pub fn list(sounds: &Sounds, there: &Places, made: &Made, places: &[Place], hour: f32, kinds: &mut BTreeMap<(&'static str, &'static str), BTreeSet<u32>>) -> Vec<Vec<Own>> {
    let story: HashMap<u32, u16> = made.story.placed.iter().map(|p| (made.story.forms[p.form as usize].id, p.form)).collect();
    // Asking for one looks through all the names in the game's archives.
    let mut effects: HashMap<u32, Option<Effect>> = HashMap::new();
    let mut adds: HashMap<String, Vec<(u32, [f32; 3])>> = HashMap::new();
    places
        .iter()
        .map(|place| {
            let mut out = air(sounds, place, hour);
            let mut all: Vec<Placed> = place.cells.iter().flat_map(|c| there.placed(*c)).collect();
            all.extend(there.always(&place.cells));
            all.sort_by_key(|p| p.id);
            all.dedup_by_key(|p| p.id);
            for p in all {
                let Some(base) = p.base else { continue };
                let model = there.thing(base).and_then(|t| t.model);
                let on = model.map_or(vec![], |m| adds.entry(m.clone()).or_insert_with(|| sounds.adds(&m)).clone());
                let own = sounds.by_itself(base).map(|s| (s, [0.0; 3]));
                for (sound, at) in own.into_iter().chain(on) {
                    let Some(e) = effects.entry(sound).or_insert_with(|| sounds.effect(sound)) else { continue };
                    let what = if e.loops { "loops where something stands" } else { "now and then where something stands" };
                    let why = match () {
                        () if p.off => "not there at the start",
                        () if e.files.is_empty() => "no recording",
                        () if !e.loops && e.at_random.is_none() => "the game does not say when",
                        () => "",
                    };
                    kinds.entry((what, why)).or_default().insert(p.id);
                    if why.is_empty() {
                        let chance = if e.loops { 0 } else { e.at_random.unwrap_or(0.0).round().clamp(1.0, 100.0) as u8 };
                        out.push(Own { sound, at: Some(p.at.place(at)), loops: e.loops, chance, form: story.get(&p.id).copied().unwrap_or(0), base });
                    }
                }
            }
            out
        })
        .collect()
}

/// The air that most of its cells have.
fn air(sounds: &Sounds, place: &Place, hour: f32) -> Vec<Own> {
    let all = sounds.air(&place.cells, hour);
    let Some(most) = all.iter().filter(|a| a.bed.is_some()).max_by_key(|a| (all.iter().filter(|b| b == a).count(), a.bed)) else { return vec![] };
    let own = |sound: u32, loops: bool, chance: u8| Own { sound, at: None, loops, chance, form: 0, base: 0 };
    let far_off = most.far_off.iter().filter(|s| sounds.effect(s.0).is_some_and(|e| !e.files.is_empty()));
    most.bed.iter().map(|b| own(*b, true, 0)).chain(far_off.map(|(s, chance)| own(*s, false, chance.round().clamp(1.0, 100.0) as u8))).collect()
}

/// Seconds after which a loop comes round: the longest are cut, and their end goes over into their beginning.
const LONGEST: f32 = 8.0;
const OVER: f32 = 1.0;

/// One round of a loop.
pub struct Round(Take);
impl Round {
    #[must_use]
    pub fn read(file: &[u8], ogg: bool) -> Option<Round> {
        let sound = if ogg { speech::ogg::read(file).ok()? } else { speech::wav::read(file).ok()? };
        Round::of(&sound)
    }

    #[must_use]
    pub fn of(s: &Sound) -> Option<Round> {
        let (n, rate) = (s.samples.len(), s.rate as f32);
        if n < 28 {
            return None;
        }
        let long = (LONGEST * rate) as usize;
        let cut = if n > long { Some((OVER * rate) as usize) } else { jumps(&s.samples).then(|| (0.03 * rate) as usize).filter(|o| o * 4 < n) };
        let samples = match cut {
            Some(over) => join(&s.samples[..n.min(long + over)], over),
            None => s.samples.clone(),
        };
        Take::whole(Sound { rate: s.rate, samples }).map(Round)
    }

    #[must_use]
    pub fn rate(&self, grade: (f32, u32)) -> u32 {
        self.0.rate(grade)
    }
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.0.sound.seconds() as f32
    }

    /// What the SPU2 plays, and how many samples of it a second: the round fills its blocks, so the rate is not quite `rate`.
    #[must_use]
    pub fn packed(&self, rate: u32) -> (u32, Vec<u8>) {
        let s = &self.0.sound;
        let n = s.samples.len();
        let count = (n as f64 * f64::from(rate) / f64::from(s.rate) / 28.0).round().max(1.0) as usize * 28;
        // Between two rounds there is no end: the middle one of three.
        let three = Sound { rate: n as u32, samples: s.samples.repeat(3) }.at_rate(count as u32);
        let round = Sound { rate: count as u32, samples: three.samples[count..2 * count].to_vec() };
        ((f64::from(s.rate) * count as f64 / n as f64).round() as u32, encode(&round.to_i16(), true))
    }
}

/// From its last sample to its first it is further than between any two others.
fn jumps(s: &[f32]) -> bool {
    let most = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    (s[0] - s[s.len() - 1]).abs() > most.max(0.001)
}

/// The last `over` samples fade out while the first ones, which they lie under, fade in.
fn join(s: &[f32], over: usize) -> Vec<f32> {
    let n = s.len() - over;
    let mut out = s[..n].to_vec();
    for i in 0..over {
        let (new, old) = ((i as f32 + 0.5) / over as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        out[i] = s[i] * new + s[n + i] * old;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use speech::adpcm::decode;

    fn noise(n: usize) -> Vec<f32> {
        let mut r = 9u32;
        let mut last = 0.0;
        (0..n)
            .map(|_| {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                last += 0.1 * ((r >> 8) as f32 / 8_388_608.0 - 1.0 - last);
                last
            })
            .collect()
    }

    #[test]
    fn a_loop_comes_round_without_a_click() {
        // 440.0 Hz for a time that does not fit its blocks but is a whole number of waves; then noise that is far too long.
        let tone: Vec<f32> = (0..44100 / 4).map(|i| 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / 44100.0).sin()).collect();
        for (what, samples, longest) in [("tone", tone, 0.26), ("noise", noise(44100 * 20), LONGEST + 0.01)] {
            let r = Round::of(&Sound { rate: 44100, samples }).unwrap();
            for want in [8000, 11025, 16000, 22050] {
                let (rate, p) = r.packed(want);
                assert!(rate.abs_diff(want) * 20 < want && p.len() as f32 * 1.75 / rate as f32 <= longest, "{what} at {want}: {rate}");
                assert!(p.chunks(16).enumerate().all(|(i, b)| b[1] == 2 | u8::from(i == 0) << 2 | u8::from(i + 1 == p.len() / 16)), "marks");
                assert_eq!(p[0] >> 4, 0, "the first block does not look back");
                let d = decode(&p);
                let most = d.windows(2).map(|w| (i32::from(w[1]) - i32::from(w[0])).abs()).max().unwrap();
                let over = (i32::from(d[0]) - i32::from(d[d.len() - 1])).abs();
                assert!(over <= most + most / 8, "{what} at {want}: {over} from its end to its beginning, {most} elsewhere");
            }
        }
    }

    #[test]
    fn what_does_not_come_round_is_made_to() {
        let ramp: Vec<f32> = (0..44100).map(|i| i as f32 / 44100.0 - 0.5).collect();
        assert!(jumps(&ramp));
        let r = Round::of(&Sound { rate: 44100, samples: ramp }).unwrap();
        assert!(!jumps(&r.0.sound.samples));
        assert!(!jumps(&noise(1000).iter().chain(noise(1000).iter().rev()).copied().collect::<Vec<_>>()));
    }
}
