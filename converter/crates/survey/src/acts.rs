//! What the lines of the opening make people do with their bodies, counted.

use gamedata::story::{Act, Scope};
use gamedata::Game;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

/// Middle, nine tenths and most of some numbers.
fn spread(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    let at = |part: f64| v.get(((v.len() as f64 - 1.0) * part) as usize).copied().unwrap_or(0.0);
    format!("half are below {:.1} s, nine tenths below {:.1} s, the longest {:.1} s, together {:.0} s", at(0.5), at(0.9), at(1.0), v.iter().sum::<f64>())
}

pub fn run(game: &Game) -> Result<(), Box<dyn Error>> {
    let tales = game.tales()?;
    let made = tales.make(&Scope::opening())?;
    let responses: BTreeSet<(u32, u32)> = made.clips.iter().map(|c| (c.info, c.response)).collect();
    let lines: BTreeSet<u32> = made.clips.iter().map(|c| c.info).collect();
    println!("{} recordings of {} responses in {} lines, {} voices", made.clips.len(), responses.len(), lines.len(), made.clips.iter().map(|c| c.voice).collect::<BTreeSet<_>>().len());
    println!("recordings: {}", spread(made.clips.iter().filter_map(|c| tales.lasts(c)).collect()));
    let one: BTreeMap<(u32, u32), _> = made.clips.iter().map(|c| ((c.info, c.response), *c)).collect();
    for (who, k) in [("who speaks", 0), ("who listens", 1)] {
        let named: Vec<(f64, Act)> = one.values().filter_map(|c| Some((tales.lasts(c)?, tales.acts(c)[k].clone()?))).collect();
        let kinds: BTreeMap<&Act, usize> = named.iter().fold(BTreeMap::new(), |mut m, a| { *m.entry(&a.1).or_default() += 1; m });
        println!("\nfor {who}: {} of {} responses name one, {} different", named.len(), one.len(), kinds.len());
        let mut lengths = vec![];
        for (a, n) in &kinds {
            let m = game.motion(&a.file)?;
            lengths.push(f64::from(m.length));
            let loops: Vec<f32> = m.words.iter().filter(|w| w.1.to_ascii_lowercase().replace(' ', "").ends_with("loop")).map(|w| w.0).collect();
            println!("  {:08X} {:<28} {:>4} times, {:>5.2} s, {:>3} bones, loops {:?} at {loops:?}, goes round {}", a.id, tales.name(a.id), n, m.length, m.tracks.len(), a.times, m.loops);
        }
        println!("  the animations: {}", spread(lengths));
        println!("  the recordings: {}", spread(named.iter().map(|a| a.0).collect()));
    }
    let mut moods: BTreeMap<u8, (usize, i32)> = BTreeMap::new();
    one.values().map(|c| tales.mood(c)).for_each(|(k, v)| { let m = moods.entry(k).or_default(); m.0 += 1; m.1 += v; });
    println!("\nmoods (kind, how many, mean strength): {:?}", moods.iter().map(|(k, m)| (*k, m.0, m.1 / m.0 as i32)).collect::<Vec<_>>());
    let m = tales.manners(&made.clips);
    let lengths = m.acts.iter().map(|a| game.motion(&a.file).map(|m| f64::from(m.length))).collect::<Result<Vec<_>, _>>()?;
    println!("\nnamed, or taken when nothing is named: {} animations, {}", m.acts.len(), spread(lengths));
    for (i, row) in m.rows.iter().enumerate() {
        let mut times: BTreeMap<u8, usize> = BTreeMap::new();
        row.iter().for_each(|n| *times.entry(*n).or_default() += 1);
        println!("  {} mood {}: {:?}", ["to the player", "to somebody", "sitting"][i / 7], i % 7, times.iter().map(|(n, t)| (m.acts.get(*n as usize).map_or("-".into(), |a| tales.name(a.id)), *t)).collect::<Vec<_>>());
    }
    Ok(())
}
