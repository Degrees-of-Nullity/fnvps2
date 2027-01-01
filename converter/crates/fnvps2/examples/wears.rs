//! `wears <game> <folder with the disc's files> <new STORY.DAT>`: the story with what wears, from one that was made a version before.
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, files, out] = &args[..] else { return Err("wears <game> <files> <new STORY.DAT>".into()) };
    let (story, notes) = fnvps2::opening::wears_of(Path::new(game), Path::new(files))?;
    notes.iter().for_each(|n| println!("{n}"));
    std::fs::write(out, story).map_err(|e| e.to_string())
}
