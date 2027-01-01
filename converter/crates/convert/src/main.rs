//! `fnvroom --game <dir> --cell <id> --out <file.room> [--budget n]`, or with `--rooms n` a folder of
//! the rooms behind its doors.

use convert::{Options, Rooms};
use gamedata::Game;
use std::error::Error;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: fnvroom --game <dir> --cell <editor id or form id> --out <file.room> [--budget triangles] [--whole triangles]\n       with --rooms <n>: that room and those behind its doors, n at most, and --out is a folder\n       with --game only: lists the rooms that doors join";

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut game, mut cell, mut out, mut rooms, mut options) = (None, None, None, None, Options::default());
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(value()?)),
            "--cell" => cell = Some(value()?),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--rooms" => rooms = Some(value()?.parse::<usize>()?.clamp(1, 50)),
            "--budget" => options.budget = value()?.parse()?,
            "--whole" => options.whole = value()?.parse()?,
            _ => return Err(format!("unknown argument {a}\n{USAGE}").into()),
        }
    }
    if let (Some(game), None, None) = (&game, &cell, &out) {
        for g in Rooms::new(&Game::open(game)?)?.groups() {
            println!("{} rooms: {}", g.len(), g.iter().map(|(id, name)| format!("{id:08X} {name}")).collect::<Vec<_>>().join(", "));
        }
        return Ok(());
    }
    let (Some(game), Some(cell), Some(out)) = (game, cell, out) else { return Err(USAGE.into()) };
    if inside(&out, &game)? {
        return Err("--out must be outside the game folder".into());
    }
    let start = std::time::Instant::now();
    let game = Game::open(&game)?;
    let from = Rooms::new(&game)?;
    if let Some(most) = rooms {
        std::fs::create_dir_all(&out)?;
        for (i, id) in from.connected(&cell, most)?.into_iter().enumerate() {
            let (room, _) = from.room(&format!("{id:08X}"), &options)?;
            // Numbered, so that the order of the names is the order of the rooms.
            let file = out.join(format!("{i:02}-{id:08X}.room"));
            std::fs::write(&file, room.write())?;
            println!("{}: {} triangles, {} KiB of textures, {} doors to rooms", file.display(), room.triangles(), room.texture_bytes() / 1024, room.doors.len());
        }
        return Ok(());
    }
    let (room, notes) = from.room(&cell, &options)?;
    for n in &notes {
        println!("{n}");
    }
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out, room.write())?;
    println!("{} triangles, {} KiB of textures, {:.1} s", room.triangles(), room.texture_bytes() / 1024, start.elapsed().as_secs_f32());
    Ok(())
}

/// Whether `path`, which need not exist yet, would be in `dir`, however the two are spelled.
fn inside(path: &Path, dir: &Path) -> std::io::Result<bool> {
    let full = std::path::absolute(path)?;
    let there = full.ancestors().find(|p| p.exists()).unwrap_or(&full);
    Ok(there.canonicalize()?.starts_with(dir.canonicalize()?))
}
