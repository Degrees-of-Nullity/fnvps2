//! `headnet --game <dir> make <talk|middle|far> <out.net>`, or `head <person> <out.obj>`.

use gamedata::Game;
use headnet::{choose, heads, obj};
use std::error::Error;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: headnet --game <dir> <command>
  make <talk|middle|far> <out.net>
            looks for one of the three small heads again, over the people of the opening and some others; takes some minutes and all of the processor
  head <person> <out.obj> [file.net] [--mouth 0..1] [--lids 0..1]
            the head of one person for a 3D program: the game's own, or with a net in its place, such as converter/crates/actor/src/heads/talk.net.
            <person>: an editor id or a form id; `fnvactor --list <text>` finds them";

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut game, mut mouth, mut lids, mut words) = (None, 0.0, 0.0, vec![]);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(value()?)),
            "--mouth" => mouth = value()?.parse::<f32>()?.clamp(0.0, 1.0),
            "--lids" => lids = value()?.parse::<f32>()?.clamp(0.0, 1.0),
            _ if a.starts_with("--") => return Err(format!("unknown argument {a}\n{USAGE}").into()),
            _ => words.push(a),
        }
    }
    let folder = game.ok_or(USAGE)?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (out, text) = match words[..] {
        ["make", which, out] => {
            let asked = choose::ALL.iter().find(|a| a.name == which).ok_or("there are three: talk, middle and far")?;
            allowed(out, &folder)?;
            // Without add-ons, as the disc is made: whoever is in them would be among the heads, and the net another one.
            let h = heads::gather(&Game::open_base(&folder)?, choose::OTHERS)?;
            println!("{} heads, {} of them of the opening", h.people.len(), h.people.iter().filter(|p| p.opening).count());
            (out, choose::make(asked, &h, &|line| println!("{line}")))
        }
        ["head", who, out, ref net @ ..] if net.len() < 2 => {
            allowed(out, &folder)?;
            let game = Game::open(&folder)?;
            let h = heads::head(&game, &heads::person(&game.people()?, who)?, who, false)?;
            (out, match net.first() {
                Some(file) => obj::with_net(&h, &actor::net::read(&std::fs::read_to_string(file)?)?, mouth, lids)?,
                None => obj::fine(&h, mouth, lids),
            })
        }
        _ => return Err(USAGE.into()),
    };
    std::fs::write(out, text)?;
    println!("wrote {out}");
    Ok(())
}

/// Nothing is ever written into the game's folder.
fn allowed(out: &str, game: &Path) -> Result<(), Box<dyn Error>> {
    let folder = Path::new(out).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if folder.canonicalize()?.starts_with(game.canonicalize()?) { return Err("nothing is written into the game folder".into()) }
    Ok(())
}
