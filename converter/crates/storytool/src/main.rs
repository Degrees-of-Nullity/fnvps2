//! storytool: makes the story file of the opening from the player's own copy, and compares how it goes with NVForever's.

mod disc;
mod replay;

use gamedata::story::Scope;
use gamedata::Game;
use std::error::Error;
use std::path::Path;

const USAGE: &str = "usage:
  storytool make <install> <out.story> [STORY.DAT]
      in some seconds; with the story of a disc made before, what only a whole conversion knows (rooms, models, bodies, recordings) is
      taken from there, so that playcheck can play the new one with the other files of that disc. Its sounds know the old one's forms
  storytool compare <install> <actions.json> <trace.json>
      plays the steps on our engine and compares with the trace that fnvtool made of them";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["make", install, out] => make(install, out, None),
        ["make", install, out, disc] => make(install, out, Some(disc)),
        ["compare", install, actions, trace] => compare(install, actions, trace),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn make(install: &str, out: &str, disc: Option<&str>) -> Result<(), Box<dyn Error>> {
    let game = Game::open_base(Path::new(install))?;
    let mut made = game.tales()?.make(&Scope::opening())?;
    if let Some(disc) = disc {
        let old = std::fs::read(disc)?;
        // Of an older version the engine's check is no use; the tables that are read here are the same since version 10, but for the weapons.
        if !old.starts_with(b"STRY") || !(10..=16).contains(&old[4]) {
            return Err("no story file, or one of before version 10".into());
        }
        disc::numbers(&mut made.story, &old);
    }
    let bytes = made.story.bytes();
    std::fs::write(out, &bytes)?;
    let (s, r) = (&made.story, &made.report);
    println!("{out}: {} KiB", bytes.len() / 1024);
    println!(
        "{} forms, {} quests ({} whole), {} stages, {} topics, {} lines, {} people, {} placed, {} items, {} packages, {} scripts, {} words of code",
        s.forms.len(), s.quests.len(), r.quests.len(), s.stages.len(), s.topics.len(), s.lines.len(), s.persons.len(), s.placed.len(), s.items.len(),
        s.packages.len(), s.scripts.len(), s.code.len()
    );
    println!(
        "{} rooms and {} squares of land; {} bodies, {} recordings, {} things with a model of their own; {} moves of somebody unnamed",
        made.rooms.len(), made.land.len(), made.bodies.len(), made.clips.len(), made.own.len(), r.moved_unnamed
    );
    for place in &made.rooms {
        let (own, who) = (made.own.iter().filter(|o| o.place == *place), made.comes.iter().filter(|c| c.0 == *place));
        let kinds = own.clone().map(|o| (&o.model, o.scale.to_bits())).collect::<std::collections::BTreeSet<_>>();
        println!("  {place:08X}: {} bodies, {} things of {} kinds", who.count(), own.count(), kinds.len());
    }
    println!("whole quests: {}", r.quests.join(" "));
    println!("led on, but left out: {}", r.mute.join(" "));
    println!("functions not there:");
    for (name, places) in &r.unknown {
        let mut some = places.clone();
        some.dedup();
        some.truncate(4);
        println!("  {name}: {} ({})", places.len(), some.join(", "));
    }
    println!("functions without a meaning here: {}", r.ignored.iter().map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "));
    println!("statements not read: {}", r.unread);
    storycheck::check(&bytes)?;
    println!("the engine accepts it");
    Ok(())
}

fn compare(install: &str, actions: &str, trace: &str) -> Result<(), Box<dyn Error>> {
    let read = |p: &str| -> Result<serde_json::Value, Box<dyn Error>> { Ok(serde_json::from_slice(&std::fs::read(p)?)?) };
    let game = Game::open_base(Path::new(install))?;
    let tales = game.tales()?;
    let made = tales.make(&Scope::opening())?;
    let different = replay::compare(&tales, &made, &read(actions)?, &read(trace)?)?;
    if different > 0 {
        return Err(format!("{different} observations differ").into());
    }
    Ok(())
}
