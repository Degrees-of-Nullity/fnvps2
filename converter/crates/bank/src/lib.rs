//! The game's own sounds for the disc of the opening: which form makes which sound, what of the recordings fits, and
//! `SOUNDS.DAT` version 2, described in format/sounds.md.

mod around;
mod choose;
mod file;
mod music;
mod names;
mod surfaces;
mod take;

pub use around::{Own, Round};
pub use names::{list, Cue, Kind, Name, Named, Where};
pub use surfaces::Map;
pub use take::Take;

use choose::Choice;
use gamedata::story::Made;
use gamedata::Tales;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Bytes of the SPU2 for what is heard everywhere, and for that and one room together (`SPU_MOST` in runtime/core/voices.h).
pub const EVERYWHERE: usize = 900 << 10;
pub const TOGETHER: usize = 1536 << 10;
/// What the loops of a place may take of its part. They keep the best rate at which all of them fit.
const FOR_LOOPS: usize = 200 << 10;
/// And when they do not fit at the lowest rate either: the place's other sounds get what is left.
const AT_WORST: usize = 300 << 10;
/// Decibels below the whole that a lower rate may lose, and the highest rate, best first.
const LOOP_GRADES: [(f32, u32); 4] = [(-24.0, 16000), (-18.0, 11025), (-12.0, 8000), (0.0, 8000)];

/// The best grade at which the loops of a place fit, `size` of each in bytes.
fn grade_of_loops(mut size: impl FnMut((f32, u32)) -> usize) -> Option<(f32, u32)> {
    let last = LOOP_GRADES[LOOP_GRADES.len() - 1];
    LOOP_GRADES.into_iter().find(|g| size(*g) <= FOR_LOOPS).or_else(|| (size(last) <= AT_WORST).then_some(last))
}

/// A room, or the land: which cells it is.
pub struct Place {
    pub cells: Vec<u32>,
    pub outdoors: bool,
}

/// The file, and what became of everything, for people to read.
pub struct Bank {
    pub file: Vec<u8>,
    pub notes: Vec<String>,
    /// Bytes of main memory for each place while one is there.
    pub stays: Vec<usize>,
}

/// `hour`: of the day that it always is here.
pub fn make(tales: &Tales, made: &Made, places: &[Place], hour: f32) -> Result<Bank, String> {
    let (game, wrong) = (tales.game, |e: Box<dyn std::error::Error>| format!("The game's sounds cannot be read: {e}."));
    let sounds = game.sounds().map_err(wrong)?;
    let (people, there) = (game.people().map_err(wrong)?, game.places().map_err(wrong)?);
    let named = names::list(&sounds, tales, &people, &there, made, places);

    // Every sound once, in the order of its number in the game, and what matters most about it.
    let mut kinds = BTreeMap::new();
    let own = around::list(&sounds, &there, made, places, hour, &mut kinds);
    let now_and_then = || own.iter().enumerate().flat_map(|(r, all)| all.iter().filter(|o| !o.loops).map(move |o| (r, o)));
    let done: BTreeSet<u32> = named.names.iter().filter(|n| n.cue != Cue::MadeOf).map(|n| n.sound).collect();
    let numbers: BTreeSet<u32> = done.iter().copied().chain(now_and_then().map(|o| o.1.sound)).collect();
    let mut effects: BTreeMap<u32, gamedata::Effect> = numbers.iter().filter_map(|&n| Some((n, sounds.effect(n)?))).filter(|e| !e.1.files.is_empty()).collect();
    // Of what is heard now and then there is space for one recording: a few are enough to choose from.
    effects.iter_mut().filter(|e| !done.contains(e.0)).for_each(|e| e.1.files.truncate(3));
    // The same shot as others hear it is another recording. It gets that of the one who fires: only the distances differ.
    for n in named.names.iter().filter(|n| n.cue == Cue::FiresThere) {
        let own = named.names.iter().find(|m| m.form == n.form && m.cue == Cue::Fires).and_then(|m| effects.get(&m.sound)).map(|e| e.files.clone());
        if let (Some(files), Some(e)) = (own, effects.get_mut(&n.sound)) {
            e.files = files;
        }
    }
    let paths: BTreeSet<&String> = effects.values().flat_map(|e| &e.files).collect();
    let takes: HashMap<&str, Take> = paths.into_par_iter().filter_map(|p| Some((p.as_str(), Take::read(&game.bytes(p).ok()?, p.ends_with(".ogg"))?))).collect();

    // One round of every loop, behind the other sounds.
    let going: BTreeSet<u32> = own.iter().flatten().filter(|o| o.loops).map(|o| o.sound).collect();
    let round = |n: &u32| {
        let e = sounds.effect(*n)?;
        let path = e.files.first()?;
        Some((*n, e.clone(), Round::read(&game.bytes(path).ok()?, path.ends_with(".ogg"))?))
    };
    let rounds: Vec<(u32, gamedata::Effect, Round)> = going.into_iter().collect::<Vec<_>>().par_iter().filter_map(round).collect();
    let loops: BTreeMap<u32, (usize, &Round)> = rounds.iter().enumerate().map(|(i, l)| (l.0, (i, &l.2))).collect();

    let mut wishes: Vec<choose::Wish> = vec![];
    let place_of: BTreeMap<u32, usize> = effects.keys().enumerate().map(|(i, n)| (*n, i)).collect();
    for (number, e) in &effects {
        let of: Vec<&Name> = named.names.iter().filter(|n| n.cue != Cue::MadeOf && n.sound == *number).collect();
        let everywhere = of.iter().any(|n| n.at == Where::Everywhere);
        let here: Vec<(usize, &Own)> = now_and_then().filter(|o| o.1.sound == *number).collect();
        let stand = here.iter().filter(|o| o.1.at.is_some()).count();
        // What stands in many places is heard more often.
        let (weight, longest) = if stand > 0 { (0.5 + 0.4 * (stand as f32 / 100.0).min(1.0), 3.0) } else if !here.is_empty() { (0.4, 5.0) } else { (0.0, 0.0) };
        wishes.push(choose::Wish {
            sound: place_of[number],
            takes: e.files.iter().filter_map(|f| Some((f.as_str(), takes.get(f.as_str())?))).collect(),
            weight: of.iter().map(|n| n.cue.weight()).fold(weight, f32::max),
            longest: of.iter().map(|n| n.cue.longest()).fold(longest, f32::max),
            most: of.iter().map(|n| n.cue.most()).max().unwrap_or(1),
            rooms: if everywhere { None } else { Some(of.iter().filter_map(|n| match n.at { Where::Room(r) => Some(r), Where::Everywhere => None }).chain(here.iter().map(|o| o.0)).collect()) },
        });
    }
    let everywhere = choose::choose(&wishes.iter().filter(|w| w.rooms.is_none()).collect::<Vec<_>>(), EVERYWHERE);
    let room = TOGETHER - everywhere.bytes();
    let (mut rooms, mut loop_notes): (Vec<Choice>, Vec<String>) = Default::default();
    for (r, all) in own.iter().enumerate() {
        let here: BTreeSet<u32> = all.iter().filter(|o| o.loops).map(|o| o.sound).collect();
        let mut kept: BTreeMap<(u32, u32), (u32, Vec<u8>)> = BTreeMap::new();
        let mut size = |grade| here.iter().filter_map(|s| Some((s, loops.get(s)?.1))).map(|(s, l)| kept.entry((*s, l.rate(grade))).or_insert_with(|| l.packed(l.rate(grade))).1.len()).sum::<usize>();
        let grade = grade_of_loops(&mut size).ok_or("The loops of a place are too much for its part of the SPU2.")?;
        let of: Vec<&choose::Wish> = wishes.iter().filter(|w| w.rooms.as_ref().is_some_and(|s| s.contains(&r))).collect();
        let mut choice = choose::choose(&of, room - size(grade));
        choice.told_loops = here.len();
        let mut total = 0;
        for (s, (tone, round)) in here.iter().filter_map(|s| Some((s, loops.get(s)?))) {
            let (rate, packed) = kept[&(*s, round.rate(grade))].clone();
            total += packed.len();
            choice.add(effects.len() + tone, rate, packed);
        }
        loop_notes.push(format!("  place {r:>2}: loops of {:.1} s take {} KiB; at most {} a second", here.iter().filter_map(|s| loops.get(s)).map(|l| l.1.seconds()).sum::<f32>(), total.div_ceil(1024), grade.1));
        rooms.push(choice);
    }
    let moves: BTreeSet<u32> = made.own.iter().map(|o| o.id).collect();
    let maps: Vec<Map> = places.par_iter().map(|p| Map::of(&sounds, &there, p, &moves)).collect::<Result<_, _>>()?;

    let mut notes = vec![format!("{} sounds in {} recordings are named by {} forms", effects.len(), takes.len(), named.names.iter().map(|n| n.form).collect::<BTreeSet<_>>().len())];
    notes.push(format!("  everywhere: {}", everywhere.told()));
    for (i, (c, m)) in rooms.iter().zip(&maps).enumerate() {
        notes.push(format!("  place {i:>2}: {}; what it is made of: {} KiB", c.told(), m.bytes().len().div_ceil(1024)));
    }
    let heard: BTreeSet<usize> = everywhere.sounds().chain(rooms.iter().flat_map(Choice::sounds)).collect();
    notes.extend(loop_notes);
    notes.push("  kind                      forms  name a sound  heard".into());
    for k in &named.kinds {
        let with = k.sounds.iter().filter(|s| !s.1.is_empty()).count();
        let (plays, silent): (Vec<_>, Vec<_>) = k.sounds.iter().filter(|s| !s.1.is_empty()).partition(|s| s.1.iter().any(|n| place_of.get(n).is_some_and(|i| heard.contains(i))));
        let silent: String = silent.iter().map(|s| format!("  {:08X}: {:08X?} has no recording, or it is nowhere on the disc", s.0, s.1)).collect();
        notes.push(format!("  {:<24} {:>6}  {with:>12}  {:>5}{silent}", k.what, k.sounds.len(), plays.len()));
    }
    let names: Vec<(Name, u16)> = named.names.iter().filter_map(|n| Some((*n, if n.cue == Cue::MadeOf { n.sound as u16 } else { *place_of.get(&n.sound).filter(|i| heard.contains(i))? as u16 }))).collect();
    let tones: Vec<file::Tone> = effects.values().zip(&wishes).map(|(e, w)| file::Tone::of(e, w.weight)).collect();
    let tones: Vec<file::Tone> = tones.into_iter().chain(rounds.iter().map(|l| file::Tone::round(&l.1))).collect();
    // What there is no recording of is not asked for.
    let tone = |o: &Own| if o.loops { Some(effects.len() + loops.get(&o.sound)?.0) } else { place_of.get(&o.sound).copied() };
    let sources = |r: usize, all: &Vec<Own>| all.iter().filter_map(|o| Some((o.clone(), tone(o).filter(|t| rooms[r].of.contains_key(t) || everywhere.of.contains_key(t))? as u16))).collect();
    let sources: Vec<file::Sources> = own.iter().enumerate().map(|(r, all)| sources(r, all)).collect();
    for ((what, why), of) in &kinds {
        let heard = of.len();
        notes.push(format!("  {what}: {heard} things{}{why}", if why.is_empty() { ", played" } else { ", not played: " }));
    }
    for (r, (all, of)) in own.iter().zip(&sources).enumerate() {
        let count = |air: bool, loops: bool| [all.iter().filter(|o| o.at.is_none() == air && o.loops == loops).count(), of.iter().filter(|o| o.0.at.is_none() == air && o.0.loops == loops).count()];
        notes.push(format!("  place {r:>2} by itself, there are and heard: air {:?}, far off {:?}, loops {:?}, now and then {:?}", count(true, true), count(true, false), count(false, true), count(false, false)));
    }
    let score = music::score(&sounds, places, hour, &mut notes)?;
    let stays = rooms.iter().zip(&maps).zip(&sources).map(|((c, m), s)| file::stays(c, m, s)).collect();
    let file = file::build(&tones, &names, &everywhere, &rooms.into_iter().zip(maps).zip(sources).map(|((c, m), s)| (c, m, s)).collect::<Vec<_>>(), &score);
    notes.push(format!("  the file: {} KiB, {} of them stay in main memory", file.len().div_ceil(1024), file::kept(tones.len(), names.len()).div_ceil(1024)));
    Ok(Bank { file, notes, stays })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ring 1: eleven loops outdoors. Then the place's other sounds get less, but there is a disc.
    #[test]
    fn a_place_with_many_loops_has_a_bank() {
        let grade = |sizes: [usize; 4]| grade_of_loops(|g| sizes[LOOP_GRADES.iter().position(|l| *l == g).unwrap()]).map(|g| LOOP_GRADES.iter().position(|l| *l == g).unwrap());
        assert_eq!(grade([469_056, 307_376, 254_352, 254_352]), Some(3));
        // Whoever fits keeps their share.
        assert_eq!(grade([469_056, 307_376, 204_800, 204_800]), Some(2));
        assert_eq!(grade([182_288, 151_856, 133_344, 133_344]), Some(0));
        // More than half of the place's part is a mistake in the lists.
        assert_eq!(grade([900_000, 600_000, 400_000, 400_000]), None);
    }
}
