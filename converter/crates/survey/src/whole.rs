//! What the game holds besides its places: speech, music, films, and the records behind quests, people and things.
//! Prints amounts only. Nothing of the content is kept or shown.

use gamedata::{Game, Records, Script};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::path::{Path, PathBuf};

const MIB: f64 = 1048576.0;

/// Bytes a second of the PS2's own sound format, one channel: 16 bytes for 28 samples.
fn adpcm(rate: f64) -> f64 {
    rate * 16.0 / 28.0
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// Seconds and channels of an Ogg Vorbis file: the last page tells the last sample.
fn ogg(d: &[u8]) -> Option<(f64, u32)> {
    let id = d.windows(7).take(200).position(|w| w == b"\x01vorbis")?;
    let (channels, rate) = (u32::from(*d.get(id + 11)?), u32_at(d, id + 12)?);
    let page = d.windows(4).rposition(|w| w == b"OggS")?;
    let last = i64::from_le_bytes(d.get(page + 6..page + 14)?.try_into().ok()?);
    (last >= 0 && rate > 0).then(|| (last as f64 / f64::from(rate), channels))
}

fn wav(d: &[u8]) -> Option<(f64, u32)> {
    let (mut at, mut format) = (12, None);
    (d.get(..4)? == b"RIFF").then_some(())?;
    loop {
        let (name, size) = (d.get(at..at + 4)?, u32_at(d, at + 4)? as usize);
        match name {
            b"fmt " => format = Some((u32::from(d[at + 10]), u32_at(d, at + 16)?)),
            b"data" => return format.filter(|f| f.1 > 0).map(|(channels, rate)| (size.min(d.len() - at - 8) as f64 / f64::from(rate), channels)),
            _ => {}
        }
        at += 8 + size + size % 2;
    }
}

/// Seconds and channels of an MP3 file, by walking over its frames.
fn mp3(d: &[u8]) -> Option<(f64, u32)> {
    const V1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const V2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let tag = if d.starts_with(b"ID3") { 10 + d.get(6..10)?.iter().fold(0usize, |n, b| n << 7 | usize::from(b & 127)) } else { 0 };
    let (mut at, mut seconds, mut channels) = (tag, 0.0, 0);
    while let Some(h) = d.get(at..at + 4) {
        let (version, layer, rate, step) = (h[1] >> 3 & 3, h[1] >> 1 & 3, usize::from(h[2] >> 4), usize::from(h[2] >> 2 & 3));
        if h[0] != 0xff || h[1] & 0xe0 != 0xe0 || version == 1 || layer != 1 || rate == 0 || rate == 15 || step == 3 {
            at += 1;
            continue;
        }
        let hertz = [44100, 48000, 32000][step] >> match version { 3 => 0, 2 => 1, _ => 2 };
        let (samples, table) = if version == 3 { (1152, &V1) } else { (576, &V2) };
        at += (samples / 8 * table[rate] * 1000 / hertz) as usize + usize::from(h[2] >> 1 & 1);
        seconds += f64::from(samples) / f64::from(hertz);
        channels = if h[3] >> 6 == 3 { 1 } else { 2 };
    }
    (seconds > 0.0).then_some((seconds, channels))
}

fn bink(d: &[u8]) -> Option<(f64, u32)> {
    (d.get(..3)? == b"BIK").then_some(())?;
    Some((f64::from(u32_at(d, 8)?) * f64::from(u32_at(d, 32)?) / f64::from(u32_at(d, 28)?), 2))
}

fn length(path: &str, d: &[u8]) -> Option<(f64, u32)> {
    match path.rsplit('.').next()? {
        "ogg" => ogg(d),
        "wav" => wav(d),
        "mp3" => mp3(d),
        "bik" => bink(d),
        _ => None,
    }
}

#[derive(Default)]
struct Sounds {
    files: u64,
    bytes: u64,
    seconds: Vec<f64>,
    stereo: f64,
    unread: u64,
}

fn files_below(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { files_below(&p, out) } else { out.push(p) }
    }
}

fn kind(path: &str) -> Option<&'static str> {
    Some(match path {
        p if p.ends_with(".lip") => "mouth movements",
        p if p.starts_with("sound\\voice\\") => "speech",
        p if p.starts_with("sound\\songs\\") => "radio",
        p if p.starts_with("sound\\") => "effects",
        p if p.starts_with("music\\") => "music",
        p if p.starts_with("video\\") => "films",
        _ => return None,
    })
}

fn sounds(game: &Game) {
    let data = game.data();
    let packed = game.files(|p| kind(p).is_some());
    let known: HashSet<&str> = packed.iter().map(String::as_str).collect();
    let mut loose = vec![];
    ["Music", "Video", "Sound"].iter().for_each(|d| files_below(&data.join(d), &mut loose));
    let name = |p: &Path| p.strip_prefix(data).map(|p| p.to_string_lossy().to_lowercase().replace('/', "\\")).unwrap_or_default();
    let loose: Vec<String> = loose.iter().map(|p| name(p)).filter(|p| !known.contains(p.as_str())).collect();
    let all: Vec<(&'static str, u64, Option<(f64, u32)>)> = packed
        .par_iter()
        .map(|p| (p, game.bytes(p).ok()))
        .chain(loose.par_iter().map(|p| (p, std::fs::read(data.join(p)).ok())))
        .filter_map(|(p, d)| Some((kind(p)?, d.as_ref().map_or(0, |d| d.len() as u64), length(p, &d.unwrap_or_default()))))
        .collect();
    let mut sums: BTreeMap<&str, Sounds> = BTreeMap::new();
    for (k, bytes, length) in all {
        let s = sums.entry(k).or_default();
        s.files += 1;
        s.bytes += bytes;
        match length {
            Some((t, channels)) => {
                s.seconds.push(t);
                s.stereo += if channels > 1 { t } else { 0.0 };
            }
            None => s.unread += 1,
        }
    }
    println!("\n{:<16} {:>8} {:>9} {:>8} {:>7} {:>9} {:>10}   as the PS2's own sound, one channel, MiB", "", "files", "MiB", "hours", "stereo", "median s", "no length");
    println!("{:<76} {:>9} {:>9} {:>9}", "", "11,025 Hz", "16,000", "22,050");
    for (k, mut s) in sums {
        s.seconds.sort_by(f64::total_cmp);
        let t: f64 = s.seconds.iter().sum();
        let median = s.seconds.get(s.seconds.len() / 2).copied().unwrap_or(0.0);
        let at = |rate| t * adpcm(rate) / MIB;
        println!(
            "{k:<16} {:>8} {:>9.1} {:>8.2} {:>6.0}% {median:>9.1} {:>10} {:>9.0} {:>9.0} {:>9.0}",
            s.files, s.bytes as f64 / MIB, t / 3600.0, 100.0 * s.stereo / t.max(1e-9), s.unread, at(11025.0), at(16000.0), at(22050.0)
        );
    }
}

#[derive(Default, Clone)]
struct Form {
    sig: [u8; 4],
    bytes: u64,
    /// Compiled script, its source, words shown or spoken, conditions, stages.
    code: u64,
    source: u64,
    words: u64,
    conditions: u64,
    stages: u64,
    variables: u64,
    persistent: bool,
    name: String,
    /// Functions that its conditions ask.
    asks: Vec<u16>,
    /// Its script, the quest it belongs to, its packages, and what stands there.
    script: Option<u32>,
    quest: Option<u32>,
    packages: Vec<u32>,
    base: Option<u32>,
    /// For a placed thing: the cell it stands in.
    cell: u32,
}

fn forms(records: &Records) -> HashMap<u32, Form> {
    let mut all: HashMap<u32, Form> = HashMap::new();
    records.visit(|r, cell| {
        let form = |d: &[u8]| u32_at(d, 0).and_then(|f| r.form(f));
        let mut f = Form { sig: r.kind, persistent: r.flags & 0x400 != 0, cell: cell.unwrap_or(0), ..Default::default() };
        let _ = r.fields(|sig, d| {
            f.bytes += d.len() as u64 + 6;
            let n = d.len() as u64;
            match sig {
                b"SCDA" => f.code += n,
                b"SCTX" => f.source += n,
                b"SLSD" => f.variables += 1,
                b"CTDA" => {
                    f.conditions += 1;
                    f.asks.extend(d.get(8..10).map(|b| u16::from_le_bytes([b[0], b[1]]) | 0x1000));
                }
                b"EDID" => f.name = String::from_utf8_lossy(d).trim_end_matches('\0').to_string(),
                b"SCRI" => f.script = form(d),
                b"QSTI" if &r.kind == b"INFO" => f.quest = form(d),
                b"PKID" => f.packages.extend(form(d)),
                b"NAME" => f.base = form(d),
                b"INDX" if &r.kind == b"QUST" => f.stages += 1,
                b"NAM1" if &r.kind == b"INFO" => f.words += n,
                b"FULL" | b"DESC" | b"CNAM" | b"RNAM" | b"ITXT" | b"NNAM" | b"TNAM" if words(&r.kind, sig) => f.words += n,
                _ => {}
            }
        });
        // The last plugin with a record decides.
        all.insert(r.id, f);
    });
    all
}

fn amounts(all: &HashMap<u32, Form>) {
    let mut sums: BTreeMap<[u8; 4], (u64, Form)> = BTreeMap::new();
    for f in all.values() {
        let (n, s) = sums.entry(f.sig).or_default();
        *n += 1;
        s.bytes += f.bytes;
        s.code += f.code;
        s.source += f.source;
        s.words += f.words;
        s.conditions += f.conditions;
        s.stages += f.stages;
        s.variables += f.variables;
        s.persistent = false;
    }
    println!("\nrecord      count       KiB  code KiB  source KiB  words KiB  conditions  variables");
    let mut order: Vec<_> = sums.into_iter().collect();
    order.sort_by_key(|(_, (_, s))| std::cmp::Reverse(s.bytes));
    for (sig, (n, s)) in &order {
        let k = |b: u64| b as f64 / 1024.0;
        println!(
            "{:<6} {n:>10} {:>9.0} {:>9.0} {:>11.0} {:>10.0} {:>11} {:>10}",
            String::from_utf8_lossy(sig), k(s.bytes), k(s.code), k(s.source), k(s.words), s.conditions, s.variables
        );
    }
    let of = |sigs: &[&[u8; 4]]| all.values().filter(|f| sigs.contains(&&f.sig)).collect::<Vec<_>>();
    let placed = of(&[b"REFR", b"ACHR", b"ACRE", b"PGRE", b"PMIS"]);
    println!("\nplaced things {}, of them always known to the game (persistent) {}", placed.len(), placed.iter().filter(|f| f.persistent).count());
    println!("quest stages {}", of(&[b"QUST"]).iter().map(|f| f.stages).sum::<u64>());
}

/// What the rules of a part of the game ask of an engine.
#[derive(Default)]
struct Rules {
    functions: BTreeSet<u16>,
    events: BTreeSet<u16>,
    lines: u64,
    code: u64,
    scripts: u64,
}

/// Functions and events of the scripts and conditions of the whole game, of the quests whose names begin with one of
/// `quests`, and of what stands in the cells whose names begin with one of `places`.
fn rules(all: &HashMap<u32, Form>, records: &Records, quests: &[String], places: &[String]) -> Result<(), Box<dyn Error>> {
    // By owner: a record may hold several.
    let mut code: HashMap<u32, Vec<Script>> = HashMap::new();
    for s in records.scripts()? {
        code.entry(s.owner).or_default().push(s);
    }
    let starts = |name: &str, with: &[String]| with.iter().any(|w| name.to_lowercase().starts_with(&w.to_lowercase()));
    let chosen: HashSet<u32> = all.iter().filter(|(_, f)| &f.sig == b"QUST" && starts(&f.name, quests)).map(|(id, _)| *id).collect();
    let cells: HashSet<u32> = all.iter().filter(|(_, f)| &f.sig == b"CELL" && starts(&f.name, places)).map(|(id, _)| *id).collect();

    // What belongs to the part: its quests, their lines, what stands there, and all that these name.
    let mut part: HashSet<u32> = chosen.clone();
    part.extend(all.iter().filter(|(_, f)| f.quest.is_some_and(|q| chosen.contains(&q))).map(|(id, _)| *id));
    let placed: Vec<u32> = all.iter().filter(|(_, f)| f.base.is_some() && cells.contains(&f.cell)).map(|(id, _)| *id).collect();
    part.extend(placed.iter().flat_map(|id| [Some(*id), all[id].base]).flatten());
    part.extend(part.clone().iter().filter_map(|id| all.get(id)).flat_map(|f| f.script.into_iter().chain(f.packages.iter().copied())).collect::<Vec<_>>());

    let sum = |which: &dyn Fn(u32) -> bool| {
        let mut r = Rules::default();
        for (id, f) in all.iter().filter(|(id, _)| which(**id)) {
            r.functions.extend(&f.asks);
            r.lines += u64::from(&f.sig == b"INFO");
            for s in code.get(id).into_iter().flatten() {
                r.functions.extend(&s.functions);
                r.events.extend(&s.events);
                r.code += s.bytes as u64;
                r.scripts += 1;
            }
        }
        r
    };
    let show = |name: &str, r: &Rules| {
        println!("{name:<28} {:>9} functions {:>4} events {:>6} scripts {:>6} KiB of code {:>6} lines", r.functions.len(), r.events.len(), r.scripts, r.code / 1024, r.lines);
    };
    println!();
    let (whole, some) = (sum(&|_| true), sum(&|id| part.contains(&id)));
    show("rules of the whole game", &whole);
    show(&format!("{} quests, {} cells", chosen.len(), cells.len()), &some);
    let people = placed.iter().filter(|id| matches!(&all[*id].sig, b"ACHR" | b"ACRE")).count();
    println!("  {} things stand there, {people} of them people and creatures", placed.len());
    let mut names: Vec<&str> = chosen.iter().map(|id| all[id].name.as_str()).collect();
    names.sort_unstable();
    println!("  quests: {}", names.join(" "));
    let known = gamedata::function_names()?;
    let functions: Vec<&str> = some.functions.iter().filter_map(|f| known.get(f)).map(String::as_str).collect();
    println!("  functions: {}", functions.join(" "));
    Ok(())
}

/// Whether a field of this record is text that the player reads.
fn words(record: &[u8; 4], field: &[u8; 4]) -> bool {
    matches!(
        (record, field),
        (_, b"FULL" | b"DESC") | (b"QUST", b"CNAM" | b"NNAM") | (b"TERM", b"RNAM" | b"ITXT") | (b"INFO", b"RNAM") | (b"NOTE", b"TNAM")
    )
}

/// `parts`: beginnings of names of quests; those that start with `@` name cells.
pub fn run(game: &Game, parts: &[String]) -> Result<(), Box<dyn Error>> {
    let records = game.records()?;
    let all = forms(&records);
    if parts.is_empty() {
        amounts(&all);
        sounds(game);
    } else {
        let (places, quests): (Vec<String>, Vec<String>) = parts.iter().cloned().partition(|p| p.starts_with('@'));
        rules(&all, &records, &quests, &places.iter().map(|p| p[1..].to_string()).collect::<Vec<_>>())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        w.extend(8000u32.to_le_bytes());
        w.extend(16000u32.to_le_bytes());
        w.extend([2, 0, 16, 0]);
        w.extend(b"data");
        w.extend(32000u32.to_le_bytes());
        w.extend(vec![0; 32000]);
        assert_eq!(wav(&w), Some((2.0, 1)));

        // 100 frames of 128 kbit/s, 44,100 Hz, both channels: 417 bytes each.
        let mut m = vec![0u8; 41700];
        (0..100).for_each(|i| m[i * 417..i * 417 + 4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x00]));
        let (t, channels) = mp3(&m).unwrap();
        assert!((t - 100.0 * 1152.0 / 44100.0).abs() < 1e-9 && channels == 2, "{t}");

        let mut o = b"OggS\0\x02\0\0\0\0\0\0\0\0".to_vec();
        o.extend(b"\x01vorbis\0\0\0\0\x01");
        o.extend(22050u32.to_le_bytes());
        o.extend(b"OggS\0\x04");
        o.extend(44100i64.to_le_bytes());
        assert_eq!(ogg(&o), Some((2.0, 1)));
        assert_eq!(ogg(b"OggS"), None);
    }
}
