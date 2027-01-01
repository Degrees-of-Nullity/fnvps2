//! `SOUNDS.DAT` version 2, as format/sounds.md describes it.

use crate::around::Own;
use crate::choose::Choice;
use crate::music::Score;
use crate::names::Name;
use crate::surfaces::Map;
use gamedata::Effect;
use std::collections::BTreeSet;

const SECTOR: usize = 2048;
const HEAD: usize = 32;
const TONE: usize = 16;
const NAME: usize = 12;
const BANK: usize = 32;

/// How a sound is to be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    near: u16,
    far: u16,
    curve: [u8; 5],
    weight: u8,
    flags: u8,
    zero: u8,
    level: u16,
    pitch: u16,
}
const FLAT: u8 = 1;
const VARIES: u8 = 2;
const LOOPS: u8 = 4;
const BED: u8 = 1;
const AROUND: u8 = 2;

impl Tone {
    /// Of a loop. Where it stands it is heard within its reach only, whatever the game's record says; `far` is of no use to what is in the air.
    pub fn round(e: &Effect) -> Tone {
        let t = Tone::of(e, 1.0);
        Tone { flags: LOOPS, ..t }
    }
    pub fn of(e: &Effect, weight: f32) -> Tone {
        let far = e.far.clamp(1.0, 65535.0);
        Tone {
            near: e.near.clamp(0.0, far - 1.0) as u16,
            far: far as u16,
            curve: e.curve.map(|c| (c * 255.0).round() as u8),
            weight: (weight * 16.0).clamp(1.0, 255.0) as u8,
            flags: if e.flat { FLAT } else { 0 } | if e.varies { VARIES } else { 0 },
            zero: 0,
            level: (16384.0 * 10f32.powf(-e.softer / 20.0)).clamp(0.0, 65535.0) as u16,
            pitch: (4096.0 * e.pitch).clamp(1024.0, 16384.0) as u16,
        }
    }
    fn bytes(&self) -> Vec<u8> {
        let mut out = [self.near.to_le_bytes(), self.far.to_le_bytes()].concat();
        out.extend(self.curve);
        out.extend([self.weight, self.flags, self.zero]);
        out.extend([self.level.to_le_bytes(), self.pitch.to_le_bytes()].concat());
        out
    }
}

/// Bytes that are read at the start and stay.
#[must_use]
pub fn kept(tones: usize, names: usize) -> usize {
    HEAD + TONE * tones + NAME * names
}

/// What is heard by itself in a place, each with the number of its sound among the tones.
pub type Sources = Vec<(Own, u16)>;
fn sources(all: &Sources) -> Vec<u8> {
    let one = |(o, tone): &(Own, u16)| {
        let mut out: Vec<u8> = o.at.unwrap_or_default().iter().flat_map(|v| v.to_le_bytes()).collect();
        out.extend(tone.to_le_bytes());
        out.extend([o.chance, if o.at.is_some() { 0 } else if o.loops { BED } else { AROUND }]);
        out.extend(u32::from(o.form).to_le_bytes());
        out
    };
    all.iter().flat_map(one).collect()
}
fn whole(map: &Map) -> Vec<u8> {
    let mut out = map.bytes();
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

/// Bytes of main memory for a room's table, map and sources.
#[must_use]
pub fn stays(choice: &Choice, map: &Map, own: &Sources) -> usize {
    (16 * choice.of.values().map(Vec::len).sum::<usize>() + whole(map).len() + sources(own).len()).next_multiple_of(SECTOR)
}

/// `names`: each with the number of its sound among `tones`, or its surface.
#[must_use]
pub fn build(tones: &[Tone], names: &[(Name, u16)], everywhere: &Choice, rooms: &[(Choice, Map, Sources)], music: &Score) -> Vec<u8> {
    let rows: BTreeSet<[u32; 3]> = names
        .iter()
        .map(|(n, sound)| [n.form, u32::from(n.cue.number()) | u32::from(n.chance) << 8 | u32::from(*sound) << 16, u32::from(n.after)])
        .collect();
    // By form and then by what happens, which is the lowest byte of the second word.
    let mut rows: Vec<[u32; 3]> = rows.into_iter().collect();
    rows.sort_by_key(|r| (r[0], r[1] & 0xff));
    let table = (kept(tones.len(), rows.len()) + BANK * (rooms.len() + 1) + music.table()).next_multiple_of(SECTOR);
    let mut out = b"SNDS".to_vec();
    for v in [2, tones.len() as u32, rows.len() as u32, rooms.len() as u32, (table / SECTOR) as u32, (music.spots.len() | music.sets.len() << 16) as u32, music.tunes.len() as u32] {
        out.extend(v.to_le_bytes());
    }
    tones.iter().for_each(|t| out.extend(t.bytes()));
    rows.iter().flatten().for_each(|v| out.extend(v.to_le_bytes()));
    let mut banks = vec![];
    for (choice, map, own) in std::iter::once((everywhere, None, &vec![])).chain(rooms.iter().map(|r| (&r.0, Some(&r.1), &r.2))) {
        let (head, data) = bank(choice);
        let (map, by_itself) = (map.map_or(vec![], whole), sources(own));
        let first = table + banks.len();
        let from = (head.len() + map.len() + by_itself.len()).next_multiple_of(SECTOR);
        let entry = [first / SECTOR, from / SECTOR, head.len() / 16, map.len(), data.len(), own.len(), 0, 0];
        entry.iter().for_each(|v| out.extend((*v as u32).to_le_bytes()));
        banks.extend([head, map, by_itself].concat());
        banks.resize(banks.len().next_multiple_of(SECTOR), 0);
        banks.extend(data);
        banks.resize(banks.len().next_multiple_of(SECTOR), 0);
    }
    out.extend(music.bytes((table + banks.len()) / SECTOR));
    out.resize(table, 0);
    out.extend(banks);
    music.tunes.iter().for_each(|t| out.extend(t));
    out
}

/// The table of its recordings, by sound, and their blocks.
fn bank(c: &Choice) -> (Vec<u8>, Vec<u8>) {
    let mut data = vec![];
    let places: Vec<usize> = c.packed.iter().map(|p| { let at = data.len(); data.extend(&p.1); at }).collect();
    let mut head = vec![];
    for (sound, of) in &c.of {
        for &r in of {
            for v in [*sound as u32, c.packed[r].0, places[r] as u32, c.packed[r].1.len() as u32] {
                head.extend(v.to_le_bytes());
            }
        }
    }
    data.resize(data.len().next_multiple_of(64), 0);
    (head, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decibels_and_distances() {
        let e = Effect { near: 100.0, far: 90000.0, softer: 6.0206, pitch: 1.0, curve: [1.0, 0.5, 0.2, 0.05, 0.0], varies: true, ..Default::default() };
        let t = Tone::of(&e, 3.0);
        assert_eq!((t.near, t.far, t.level, t.pitch, t.flags, t.weight), (100, 65535, 8192, 4096, VARIES, 48));
        assert_eq!(t.curve, [255, 128, 51, 13, 0]);
        assert_eq!(t.bytes().len(), TONE);
        // Nothing to divide by when both are the same.
        let t = Tone::of(&Effect { flat: true, ..Default::default() }, 0.0);
        assert!(t.near < t.far && t.flags == FLAT && t.weight == 1);
    }

    #[test]
    fn vats_cues_pack_into_everywhere_bank() {
        let cues = (0..6u8).map(crate::Cue::Vats).collect::<Vec<_>>();
        let nums: Vec<u8> = cues.iter().map(|c| c.number()).collect();
        assert_eq!(nums, vec![80, 81, 82, 83, 84, 85]);
        assert!(cues.iter().all(|c| c.weight() == 8.0 && c.most() == 1));
        let tones = [Tone::of(&Effect { flat: true, ..Default::default() }, 8.0)];
        let names: Vec<(Name, u16)> = cues.iter().map(|&cue| (Name { form: 0, cue, sound: 0, chance: 100, after: 0, at: crate::Where::Everywhere }, 0)).collect();
        let data = build(&tones, &names, &Choice::default(), &[], &Score::default());
        assert_eq!(&data[0..4], b"SNDS");
        assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(data[12..16].try_into().unwrap()), 6);
        // Names sit right after 32-byte header + 16-byte tone.
        for (i, want) in nums.iter().enumerate() {
            let off = HEAD + TONE + i * NAME;
            assert_eq!(u32::from_le_bytes(data[off..off + 4].try_into().unwrap()), 0);
            assert_eq!(data[off + 4], *want);
        }
    }
}
