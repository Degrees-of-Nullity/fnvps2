//! The law of the levels (`outdoors::pieces::shared::law`) for the lists of a book:
//! law <game> <book> <x0,y0,x1,y1 cells> <out> [old=<x,y;x,y;...>: only the places of these squares of the land in pieces, and that too] [only=<part of a model's name>] [pairs=<number of pictures>] [without=<file>] [loose=<file>: as the book was made]
//! Writes <out>.txt, a line for each level, worst first, and <out>.raw with the pictures of the worst; <out>-parts.txt and .raw the same for each part
//! that looks as large as a window.

use outdoors::game::{World, CELL};
use outdoors::pieces::shared::{give::Given, law, PLACE};
use outdoors::pieces::{Land, Rule};
use outdoors::trial::Spot;
use shapesfile::book::Book;
use std::collections::{BTreeSet, HashSet};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<i32> = a[2].split(',').map(str::parse).collect::<Result<_, _>>()?;
    let opt = |name: &str| a[4..].iter().find_map(|w| w.strip_prefix(name));
    let pairs: usize = opt("pairs=").map_or(Ok(0), str::parse)?;
    let ids = |name: &str| -> Result<BTreeSet<u32>, Box<dyn std::error::Error>> {
        let Some(f) = opt(name) else { return Ok(BTreeSet::new()) };
        Ok(std::fs::read_to_string(f)?.lines().filter_map(|l| l.split_whitespace().next()).map(|n| u32::from_str_radix(n, 16)).collect::<Result<_, _>>()?)
    };
    let (without, loose) = (ids("without=")?, ids("loose=")?);
    let game = gamedata::Game::open_base(std::path::Path::new(&a[0]))?;
    let places = game.places()?;
    let world = World::read(&places, "WastelandNV", (n[0] - 12, n[1] - 12), (n[2] + 12, n[3] + 12))?;
    let near = [(n[0] + n[2] + 1) as f32 / 2.0 * CELL, (n[1] + n[3] + 1) as f32 / 2.0 * CELL];
    let day = places.day("WastelandNV", near, gamedata::HOUR).unwrap_or_default();
    let given = Given::kept(&places, &world, &day, (&without.iter().copied().collect(), &loose.iter().copied().collect()), ((n[0], n[1]), (n[2], n[3])), true, &|_, _| ());
    let inside = |f: &[f32; 3]| (n[0]..=n[2]).contains(&((f[0] / CELL).floor() as i32)) && (n[1]..=n[3]).contains(&((f[1] / CELL).floor() as i32));
    let of: BTreeSet<(i32, i32)> = world.cells.values().flat_map(|c| &c.floors).filter(|f| inside(f)).map(|f| ((f[0] / PLACE).floor() as i32, (f[1] / PLACE).floor() as i32)).collect();
    let lists = Book { dir: a[1].clone().into(), eyes: 5, budget: 19_100.0, key: shapesfile::book::key(&without, &loose) }.lists(&given, &of.into_iter().collect::<Vec<_>>(), &|s| eprintln!("{s}"))?;
    if let Some(old) = opt("old=") {
        const SIDE: f32 = 2048.0;
        let mut rule = Rule { texture_bytes: 1536 << 10, ..Rule::new(20_000) };
        rule.see.day = day.clone();
        let land = Land::new(&places, &world, (n[0], n[1]), (n[2], n[3]), rule, HashSet::new(), BTreeSet::new());
        let mut out = std::io::BufWriter::new(std::fs::File::create(format!("{}.txt", a[3]))?);
        for p in old.split(';') {
            let (x, y) = p.split_once(',').ok_or("x,y")?;
            let low = [x.parse::<f32>()?, y.parse::<f32>()?].map(|v| (v / SIDE).floor() * SIDE);
            let rough = law::Old::new(&land, &Spot { low, high: low.map(|v| v + SIDE) }).map_err(|e| e.to_string())?;
            let lists: Vec<_> = lists.iter().filter(|l| [l.square.0, l.square.1] .iter().zip(low).all(|(q, l)| (0.0..SIDE).contains(&(*q as f32 * PLACE - l)))).cloned().collect();
            let used = given.used(&lists);
            eprintln!("{low:?}: {} places, {} levels, the old piece {rough:?}", lists.len(), used.len());
            for (new, old) in given.judge(&used, None).iter().zip(given.judge(&used, Some(rough))) {
                let of = |j: &law::Judged| {
                    let m = |f: fn(&law::Fault) -> f32| j.worst(f).1;
                    format!("{} {} {} {} {:.1} {} {}", m(|f| f.patch as f32).dots, m(|f| f.open as f32).open, m(|f| f.patch as f32).patch, m(|f| f.more_patch as f32).more_patch, m(|f| f.off).off, m(|f| f.wrong as f32).wrong, m(|f| f.wrong_patch as f32).wrong_patch)
                };
                let u = &new.used;
                writeln!(out, "{:08x} {:?} {} {} {:.0} {} {} {} | {} | {}", u.id, given.call(u), u.shape, u.level, u.near, u.places, new.error, new.triangles, of(new), of(&old))?;
            }
        }
        return Ok(());
    }
    let mut used = given.used(&lists);
    eprintln!("{} places use {} levels", lists.len(), used.len());
    if let Some(p) = opt("only=") {
        used.retain(|u| p.split('|').any(|p| given.call(u).to_lowercase().contains(p)));
    }
    // Not judged, only drawn, the game's own beside the level: at=<side>:<level>@<how far>,...
    if let Some(at) = opt("at=") {
        let mut raw = std::io::BufWriter::new(std::fs::File::create(format!("{}.raw", a[3]))?);
        let (side, at) = at.split_once(':').ok_or("side:")?;
        for one in at.split(',') {
            let (level, near) = one.split_once('@').ok_or("level@far")?;
            let of = used.iter().find(|u| u.level.to_string() == level).ok_or("no place has that level")?;
            let u = law::Used { near: near.parse()?, ..of.clone() };
            let Some((game, level)) = given.pair(&u, side.parse()?, None) else { continue };
            let (low, high) = ([0, 1].map(|i| game.low[i].min(level.low[i])), [0, 1].map(|i| game.high[i].max(level.high[i])));
            raw.write_all(&[high[0] - low[0], high[1] - low[1], u.id as usize, u.shape as usize, u.level as usize, u.near as usize].map(|v| v as u32).iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
            raw.write_all(&game.bytes(low, high))?;
            raw.write_all(&level.bytes(low, high))?;
        }
        return Ok(());
    }
    let begun = std::time::Instant::now();
    let mut judged = given.judge(&used, None);
    eprintln!("{} judged in {:.0} s", judged.len(), begun.elapsed().as_secs_f32());
    let over = |j: &law::Judged, w| { let p = given.about(j.used.model as usize).plant; (0..law::SIDES).map(|n| (j.looks[n].over(j.used.near, p, w), n)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default() };
    judged.sort_by(|a, b| over(b, law::Which::Law).0.total_cmp(&over(a, law::Which::Law).0));
    let count = |w| judged.iter().filter(|j| over(j, w).0 >= 1.0).count();
    println!("{} levels are judged, {} break the law, {} miss the aim", judged.len(), count(law::Which::Law), count(law::Which::Aim));
    let mut out = std::io::BufWriter::new(std::fs::File::create(format!("{}.txt", a[3]))?);
    writeln!(out, "over id model shape level near places error triangles | dots open patch | more patch | off wrong patch | sides")?;
    for j in &judged {
        let (u, m) = (&j.used, |f: fn(&law::Fault) -> f32| j.worst(f).1);
        let (p, w, e) = (m(|f| f.patch as f32), m(|f| f.wrong_patch as f32), m(|f| f.more_patch as f32));
        writeln!(out, "{:.2} {:08x} {:?} {} {} {:.0} {} {} {} | {} {} {} | {} {} | {:.1} {} {} | {} {} | {:?}", over(j, law::Which::Law).0, u.id, given.call(u), u.shape, u.level, u.near, u.places, j.error, j.triangles, p.dots, p.open, p.patch, e.more, e.more_patch, m(|f| f.off).off, w.wrong, w.wrong_patch, j.worst(|f| f.patch as f32).0, j.worst(|f| f.wrong_patch as f32).0, u.square)?;
    }
    let mut raw = std::io::BufWriter::new(std::fs::File::create(format!("{}.raw", a[3]))?);
    for j in judged.iter().take(pairs) {
        let side = over(j, law::Which::Law).1;
        let Some((game, level)) = given.pair(&j.used, side, None) else { continue };
        let (low, high) = ([0, 1].map(|i| game.low[i].min(level.low[i])), [0, 1].map(|i| game.high[i].max(level.high[i])));
        raw.write_all(&[high[0] - low[0], high[1] - low[1], j.used.id as usize, j.used.shape as usize, j.used.level as usize, j.used.near as usize].map(|v| v as u32).iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
        raw.write_all(&game.bytes(low, high))?;
        raw.write_all(&level.bytes(low, high))?;
    }
    let mut parts = given.singles(&used);
    parts.sort_by(|a, b| b.lost().total_cmp(&a.lost()).then(b.dots.cmp(&a.dots)));
    let count = |share: f32| parts.iter().filter(|p| p.lost() >= share).count();
    println!("{} parts of levels look as large as a window; of {} at least a quarter is lost, of {} half, of {} nine tenths", parts.len(), count(0.25), count(0.5), count(0.9));
    let mut out = std::io::BufWriter::new(std::fs::File::create(format!("{}-parts.txt", a[3]))?);
    writeln!(out, "lost id model shape level near places part picture sides | dots open wrong | side at")?;
    for p in &parts {
        let u = &p.used;
        writeln!(out, "{:.2} {:08x} {:?} {} {} {:.0} {} {} {} {:.0}x{:.0}{}{} | {} {} {} | {} {},{} {:?}", p.lost(), u.id, given.call(u), u.shape, u.level, u.near, u.places, p.part, p.picture, p.sides[0], p.sides[1], if p.flat { " flat" } else { "" }, if p.rests { " rests" } else { "" }, p.dots, p.open, p.wrong, p.side, p.low[0], p.low[1], u.square)?;
    }
    let mut raw = std::io::BufWriter::new(std::fs::File::create(format!("{}-parts.raw", a[3]))?);
    for p in parts.iter().take(pairs) {
        let Some((game, level)) = given.pair(&p.used, p.side, None) else { continue };
        let (low, high) = (p.low.map(|v| v.saturating_sub(16)), [(p.high[0] + 16).min(960), (p.high[1] + 16).min(640)]);
        raw.write_all(&[high[0] - low[0], high[1] - low[1], p.used.id as usize, p.used.shape as usize, p.used.level as usize, p.used.near as usize].map(|v| v as u32).iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
        raw.write_all(&game.bytes(low, high))?;
        raw.write_all(&level.bytes(low, high))?;
    }
    Ok(())
}
