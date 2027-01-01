//! The music of the places, for the end of the file: each piece mixed and packed once for every number of its layers.

use crate::Place;
use gamedata::{Piece, Sounds, Stage};
use rayon::prelude::*;
use roomtool::sounds::encode;
use speech::sound::Sound;
use std::collections::BTreeMap;

const SECTOR: usize = 2048;
/// Samples in what the engine reads at a time (`MUSIC_PIECE`), and the fewest of these: its ring.
const PIECE: usize = 32768 / 16 * 28;
const LEAST: usize = 2;
/// Samples a second, half of what the files have. A piece that must keep its own length is a little off.
const RATE: u32 = 24000;
/// The game's own setting for all music.
const LOUD: f32 = 0.6;
const NONE: u16 = 0xffff;

/// What the engine reads (runtime/core/music.h).
#[derive(Default)]
pub struct Score {
    pub spots: Vec<Vec<u8>>,
    pub sets: Vec<[u8; 8]>,
    /// Whole sectors each.
    pub tunes: Vec<Vec<u8>>,
}
impl Score {
    #[must_use]
    pub fn table(&self) -> usize {
        self.spots.iter().map(Vec::len).sum::<usize>() + 8 * (self.sets.len() + self.tunes.len())
    }
    /// `first`: the sector where the first tune will lie.
    #[must_use]
    pub fn bytes(&self, mut first: usize) -> Vec<u8> {
        let mut out = [self.spots.concat(), self.sets.concat()].concat();
        for t in &self.tunes {
            out.extend([first as u32, (t.len() / SECTOR) as u32].iter().flat_map(|v| v.to_le_bytes()));
            first += t.len() / SECTOR;
        }
        out
    }
}

/// Which files at which loudness, and seconds of its end over its beginning.
type Mix = (Vec<(String, u32)>, u32);

/// `notes`: what there is, for people to read.
pub fn score(sounds: &Sounds, places: &[Place], hour: f32, notes: &mut Vec<String>) -> Result<Score, String> {
    let stages = collect_stages(places, |p| sounds.music(&p.cells, hour))?;
    let mut mixes: BTreeMap<Mix, u16> = BTreeMap::new();
    let mut score = Score::default();
    let mut set = |p: &Piece, sets: &mut Vec<[u8; 8]>| {
        let mut tune = [NONE; 3];
        for n in 1..=p.layers.len() {
            if p.fights && n == 2 {
                continue;
            }
            let mix = (p.layers[..n].iter().map(|l| (l.0.clone(), l.1.to_bits())).collect(), p.over.to_bits());
            let next = mixes.len() as u16;
            tune[n - 1] = *mixes.entry(mix).or_insert(next);
        }
        let mut b = [0; 8];
        tune.iter().enumerate().for_each(|(i, t)| b[2 * i..2 * i + 2].copy_from_slice(&t.to_le_bytes()));
        b[6] = (p.fade * 10.0).round().clamp(1.0, 255.0) as u8;
        b[7] = u8::from(p.fights);
        sets.push(b);
    };
    for (place, all) in stages.iter().enumerate() {
        for s in all {
            // A place that has the same choice as another shares its sets, so the music goes on from one to the other.
            let mut list = |pieces: &[Piece]| {
                let mut own = vec![];
                pieces.iter().for_each(|p| set(p, &mut own));
                let at = (0..=score.sets.len().saturating_sub(own.len())).find(|i| score.sets[*i..].starts_with(&own)).unwrap_or_else(|| { score.sets.extend(&own); score.sets.len() - own.len() });
                [own.len() as u16, at as u16]
            };
            let (sets, fights) = (list(&s.pieces), list(&s.fights));
            let mut b: Vec<u8> = s.at.iter().chain([&s.reach, &s.near[0], &s.near[1]]).flat_map(|v| v.to_le_bytes()).collect();
            b.extend([place as u16, 0, sets[0], sets[1], fights[0], fights[1]].iter().flat_map(|v| v.to_le_bytes()));
            score.spots.push(b);
            notes.push(format!("  place {place:>2} music {}: within {:.0}: {} in {} files; in a fight {} in {}", s.name, s.reach, s.pieces.len(), files(&s.pieces), s.fights.len(), files(&s.fights)));
        }
    }
    let mut order: Vec<(Mix, u16)> = mixes.into_iter().collect();
    order.sort_by_key(|m| m.1);
    let game = sounds.game;
    let tunes = score_tunes(&order, |path| game.bytes(path).and_then(|b| speech::mp3::read(&b).map_err(|e| e.to_string())).map_err(|e| format!("{path}: {e}")))?;
    let named: std::collections::BTreeSet<&String> = order.iter().flat_map(|m| m.0.0.iter().map(|f| &f.0)).collect();
    let bytes: usize = tunes.iter().map(|t| t.0.len()).sum();
    notes.push(format!("  music: {} spots, {} sets, {} tunes of {} files, {} KiB on the disc, {} bytes stay", score.spots.len(), score.sets.len(), tunes.len(), named.len(), bytes / 1024, score.table() + 8 * tunes.len()));
    for (t, told) in tunes {
        score.tunes.push(t);
        notes.push(told);
    }
    Ok(score)
}

fn guarded<T>(what: &str, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|p| {
        let said = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied());
        Err(format!("{what}: a fault in the converter: {}", said.unwrap_or("unknown")))
    })
}

fn collect_stages(places: &[Place], work: impl Fn(&Place) -> Vec<Stage> + Sync) -> Result<Vec<Vec<Stage>>, String> {
    places.par_iter().enumerate().map(|(i, p)| guarded(&format!("place {i}"), || Ok(work(p)))).collect()
}

fn score_tunes(order: &[(Mix, u16)], read_sound: impl Fn(&str) -> Result<Sound, String> + Sync) -> Result<Vec<(Vec<u8>, String)>, String> {
    order.par_iter().map(|(m, n)| {
        let first = m.0.first().map_or("music", |l| l.0.as_str());
        guarded(first, || {
            let mut mix: Vec<f32> = vec![];
            for (path, db) in &m.0 {
                let s = read_sound(path)?;
                if s.rate != 2 * RATE {
                    return Err(format!("{path}: {} samples a second", s.rate));
                }
                let loud = LOUD * 10f32.powf(f32::from_bits(*db) / 20.0);
                mix.resize(mix.len().max(s.samples.len()), 0.0);
                mix.iter_mut().zip(&s.samples).for_each(|(a, b)| *a += b * loud);
            }
            let whole = mix.len() as f32 / (2 * RATE) as f32;
            let (rate, samples) = fit(&mix, f32::from_bits(m.1)).ok_or(format!("{}: too short", m.0[0].0))?;
            let (top, power) = samples.iter().fold((0.0f32, 0.0f64), |(t, p), v| (t.max(v.abs()), p + f64::from(v * v)));
            let level = 10.0 * (power / samples.len() as f64).max(1e-12).log10();
            let told = format!("  tune {n:>2}: {} layers, {whole:.1} s, comes round after {:.1} at {rate}; {level:.0} dB, highest {top:.2}", m.0.len(), samples.len() as f32 / rate as f32);
            Ok((clip(*n, rate, &samples), told))
        })
    }).collect()
}

fn files(all: &[Piece]) -> usize {
    all.iter().flat_map(|p| p.layers.iter().map(|l| &l.0)).collect::<std::collections::BTreeSet<_>>().len()
}

/// Samples that come round, a whole number of pieces of them, and how many a second. `over`: seconds that its end may lie over its beginning.
fn fit(s: &[f32], over: f32) -> Option<(u32, Vec<f32>)> {
    let whole = |s: &[f32], rate: u32, to: u32| Sound { rate, samples: s.to_vec() }.at_rate(to).samples;
    if over > 0.0 {
        let s = whole(s, 2 * RATE, RATE);
        // It lies over its beginning for as long as that takes to come out even, and a little longer.
        let n = (s.len().checked_sub((over * RATE as f32) as usize)? / PIECE).max(1) * PIECE;
        if n < LEAST * PIECE || n > s.len() {
            return None;
        }
        let end = (s.len() - n).min(n / 2);
        let mut out = s[..n].to_vec();
        for i in 0..end {
            let (new, old) = ((i as f32 + 0.5) / end as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            out[i] = s[i] * new + s[n + i] * old;
        }
        return Some((RATE, out));
    }
    // It has a beat, and must keep its length: the rate gives way.
    let count = ((s.len() as f32 / (2 * PIECE) as f32).round() as usize).max(LEAST) * PIECE;
    let three = whole(&s.repeat(3), s.len() as u32, count as u32);
    let rate = (count as f64 * f64::from(2 * RATE) / s.len() as f64).round() as u32;
    (4000..=32000).contains(&rate).then(|| (rate, three[count..2 * count].to_vec()))
}

/// As a line in format/speech.md, without a mouth.
fn clip(number: u16, rate: u32, samples: &[f32]) -> Vec<u8> {
    let packed = encode(&Sound { rate, samples: samples.to_vec() }.to_i16(), true);
    let mut out: Vec<u8> = [u32::from(number), samples.len() as u32, packed.len() as u32, rate].iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend(packed);
    out.resize(out.len().next_multiple_of(SECTOR), 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_comes_round_in_whole_pieces() {
        let hum = |seconds: f32| -> Vec<f32> { (0..(seconds * 48000.0).round() as usize).map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / 48000.0).sin()).collect() };
        for (seconds, over) in [(40.0, 15.0), (121.6, 15.0), (36.6, 0.0), (5.0, 0.0), (4.5, 0.0)] {
            let (rate, s) = fit(&hum(seconds), over).unwrap();
            assert!(s.len() % PIECE == 0 && s.len() >= LEAST * PIECE);
            let lasts = s.len() as f32 / rate as f32;
            if over > 0.0 {
                assert!(rate == RATE && seconds - over - lasts < 2.4 && lasts <= seconds - over + 0.01, "{seconds} becomes {lasts}");
            } else {
                assert!((lasts - seconds).abs() < 0.01 && rate.abs_diff(RATE) < 6000, "{seconds} becomes {lasts} at {rate}");
            }
            // From its end to its beginning no further than between any two samples of that hum.
            let most = s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!((s[0] - s[s.len() - 1]).abs() <= most * 1.05, "{seconds}: a step of {} at the turn, {most} elsewhere", (s[0] - s[s.len() - 1]).abs());
            let c = clip(3, rate, &s);
            assert_eq!((c.len() % SECTOR, c[0], c[17]), (0, 3, 6));
        }
        assert!(fit(&hum(10.0), 15.0).is_none());
    }

    #[test]
    fn music_score_turns_panics_into_errors() {
        let places = vec![Place { cells: vec![1, 2], outdoors: false }];
        let err = collect_stages(&places, |_| panic!("bad stage")).err().expect("stage panic must return Err");
        assert!(err.contains("a fault in the converter") && err.contains("bad stage"), "got: {err}");

        let order = vec![((vec![("track_a.mp3".to_string(), 0.0f32.to_bits())], 0.0f32.to_bits()), 0)];
        let err = score_tunes(&order, |_| panic!("bad mp3")).err().expect("tune panic must return Err");
        assert!(err.contains("track_a.mp3") && err.contains("a fault in the converter") && err.contains("bad mp3"), "got: {err}");

        let err = score_tunes(&order, |_| std::panic::panic_any(42u32)).err().expect("non-string panic must return Err");
        assert!(err.contains("track_a.mp3") && err.contains("unknown"), "got: {err}");
    }
}
