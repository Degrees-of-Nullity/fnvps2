//! Packs spoken lines. `speech` alone lists the commands. Only reads the game.

use gamedata::{Game, Recording, Voices};
use rayon::prelude::*;
use roomtool::sounds::encode;
use speech::clip::{build, Clip, RATE};
use speech::record::{clip, sound};
use speech::{adpcm, babble, sound::Sound};
use std::error::Error;
use std::path::Path;

const USAGE: &str = "usage:
  speech --game <dir> --quest <editor id> --out <file> [samples a second, 16000]
      also writes <file>.txt: clip, line, response, voice type
  speech --game <dir> --measure <lines>
      what the rates cost, on lines taken evenly from the whole game
  speech --babble <count> --out <file>
      made-up lines of 1, 2, 3 ... seconds, for a disc of our own";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let done = match a[..] {
        ["--game", dir, "--quest", quest, "--out", out] => quest_file(dir, quest, out, RATE),
        ["--game", dir, "--quest", quest, "--out", out, rate] => rate.parse().map_err(Into::into).and_then(|r| quest_file(dir, quest, out, r)),
        ["--game", dir, "--measure", count] => count.parse().map_err(Into::into).and_then(|n| measure(dir, n)),
        ["--babble", count, "--out", out] => count.parse().map_err(Into::into).and_then(|n| babble_file(n, out)),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = done {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn voices(dir: &str) -> Result<Voices, Box<dyn Error>> {
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global()?;
    Game::open(Path::new(dir))?.voices()
}

fn write(out: &str, data: &[u8]) -> Result<(), Box<dyn Error>> {
    if let Some(dir) = Path::new(out).parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(std::fs::write(out, data)?)
}

fn quest_file(dir: &str, quest: &str, out: &str, rate: u32) -> Result<(), Box<dyn Error>> {
    let v = voices(dir)?;
    let lines = v.of_quest(quest);
    if lines.is_empty() {
        return Err(format!("nothing is recorded for a quest {quest}").into());
    }
    let packed: Vec<Result<(Recording, Clip, f64, bool), String>> = lines
        .par_iter()
        .map(|&l| clip(&v, l, rate).map(|(clip, seconds, known)| (l, clip, seconds, known)))
        .collect();
    let (mut clips, mut list, mut time, mut loudness) = (vec![], String::new(), 0.0, 0);
    for p in packed {
        match p {
            Ok((l, clip, seconds, known)) => {
                list += &format!("{} {:08X} {} {:08X}\n", clips.len(), l.info, l.response, l.voice);
                clips.push(clip);
                time += seconds;
                loudness += u32::from(!known);
            }
            Err(e) => println!("left out: {e}"),
        }
    }
    let file = build(&clips);
    write(out, &file)?;
    write(&format!("{out}.txt"), list.as_bytes())?;
    println!("{out}: {} of {} lines, {time:.0} s, {} KiB; {loudness} mouths from loudness", clips.len(), lines.len(), file.len() / 1024);
    Ok(())
}

fn babble_file(count: u32, out: &str) -> Result<(), Box<dyn Error>> {
    let clips: Vec<Clip> = (1..=count)
        .map(|i| {
            let s = babble::line(i as f32, i);
            Clip::pack(&s.at_rate(RATE), &s.mouth())
        })
        .collect::<Result<_, _>>()?;
    write(out, &build(&clips))?;
    println!("{out}: {count} lines");
    Ok(())
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (n, s) = v.fold((0.0, 0.0), |(n, s), v| (n + 1.0, s + v));
    s / f64::max(n, 1.0)
}

/// Decibels of one 20 ms piece after another, only where somebody speaks: nearer to what is heard than one number.
fn by_pieces(want: &[f32], got: &[f32], rate: u32) -> f64 {
    let n = rate as usize / 50;
    let pieces: Vec<(f64, f64)> = want
        .chunks_exact(n)
        .zip(got.chunks_exact(n))
        .map(|(a, b)| (a.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>(), a.iter().zip(b).map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>()))
        .collect();
    let top = pieces.iter().fold(0.0f64, |m, p| m.max(p.0));
    mean(pieces.iter().filter(|p| p.0 > 1e-4 * top).map(|p| (10.0 * (p.0 / p.1.max(1e-12)).log10()).clamp(-10.0, 60.0)))
}

fn measure(dir: &str, count: usize) -> Result<(), Box<dyn Error>> {
    let v = voices(dir)?;
    let all = v.all();
    let lips = all.par_iter().filter(|l| v.mouth(**l, 1).is_some()).count();
    let mut lengths: Vec<f64> = all.par_iter().filter_map(|l| v.seconds(*l)).collect();
    lengths.sort_by(f64::total_cmp);
    let total: f64 = lengths.iter().sum();
    let part = |p: usize| lengths[(lengths.len() - 1) * p / 100];
    println!("{} recordings, {:.1} h, {lips} with a mouth; median {:.1} s, 95% {:.1}, 99% {:.1}, longest {:.1}, over 67 s {}", all.len(), total / 3600.0, part(50), part(95), part(99), part(100), lengths.iter().filter(|s| **s > 67.0).count());
    let some: Vec<Recording> = (0..count).map(|i| all[(2 * i + 1) * all.len() / (2 * count)]).collect();
    let sounds: Vec<(Recording, Sound)> = some.par_iter().filter_map(|l| Some((*l, sound(&v, *l).ok()?))).collect();
    println!("{} lines, {:.0} s, rates {:?}", sounds.len(), sounds.iter().map(|s| s.1.seconds()).sum::<f64>(), sounds.iter().map(|s| s.1.rate).collect::<std::collections::BTreeSet<_>>());
    println!("all in decibels: packed = against the sound at that rate; by pieces = the same, every 20 ms where somebody speaks;");
    println!("whole = against the recording at its own rate, with what the rate cuts off");
    println!("{:>7} {:>8} {:>8} {:>10} {:>7} {:>8} {:>12}", "rate", "packed", "worst", "by pieces", "whole", "bytes/s", "game, MiB");
    for rate in [11025, 16000, 22050] {
            let r: Vec<[f64; 3]> = sounds
                .par_iter()
                .map(|(_, s)| {
                    let low = s.at_rate(rate);
                    let (want, got) = (low.to_i16(), adpcm::decode(&encode(&low.to_i16(), false)));
                    let float = |v: &[i16]| v.iter().map(|v| f32::from(*v) / 32767.0).collect::<Vec<_>>();
                    let back = Sound { rate, samples: float(&got[..want.len()]) }.at_rate(s.rate);
                    [adpcm::quality(&want, &got), by_pieces(&float(&want), &float(&got), rate), by_pieces(&s.samples, &back.samples, s.rate)]
                })
                .collect();
            let col = |i: usize| r.iter().map(move |r| r[i]);
            let bytes = f64::from(rate) / 28.0 * 16.0;
            println!("{rate:>7} {:>8.2} {:>8.2} {:>10.2} {:>7.2} {bytes:>8.0} {:>12.0}", mean(col(0)), col(0).fold(f64::MAX, f64::min), mean(col(1)), mean(col(2)), bytes * total / 1_048_576.0);
    }
    // How well the two ways to a mouth agree, shifted against each other by up to 5 values.
    let mut best = vec![vec![]; 11];
    for (l, s) in &sounds {
        let loud = s.mouth();
        if let Some(lip) = v.mouth(*l, loud.len()) {
            for (k, b) in best.iter_mut().enumerate() {
                b.push(alike(&lip, &loud, k as i32 - 5));
            }
        }
    }
    println!("mouth from the .lip file against loudness, correlation by shift from -5 to 5 values: {:.2?}", best.iter().map(|b| mean(b.iter().copied())).collect::<Vec<_>>());
    Ok(())
}

fn alike(a: &[f32], b: &[f32], shift: i32) -> f64 {
    let pairs: Vec<(f64, f64)> = (0..a.len() as i32).filter_map(|i| Some((f64::from(a[i as usize]), f64::from(*b.get(usize::try_from(i + shift).ok()?)?)))).collect();
    let (ma, mb) = (mean(pairs.iter().map(|p| p.0)), mean(pairs.iter().map(|p| p.1)));
    let (mut ab, mut aa, mut bb) = (0.0, 1e-12, 1e-12);
    for (a, b) in pairs {
        ab += (a - ma) * (b - mb);
        aa += (a - ma).powi(2);
        bb += (b - mb).powi(2);
    }
    ab / f64::sqrt(aa * bb)
}
