//! `aims <game> <folder with the disc's files> <bones> <new STORY.DAT>`: the table for aimed fire behind a story that was made without one.
//! `bones`: where the bones of the bodies hang; written when it is not there, which takes as long as making the bodies does.
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, files, bones, out] = &args[..] else { return Err("aims <game> <files> <bones> <new STORY.DAT>".into()) };
    let (game, files) = (Path::new(game), Path::new(files));
    if !Path::new(bones).exists() {
        let (hung, notes) = fnvps2::opening::bones_of(game, files)?;
        notes.iter().for_each(|n| println!("{n}"));
        let text = hung.iter().map(|(id, ways)| format!("{id:08X} {}\n", ways.iter().map(|w| w.trim_end().replace('\n', "/")).collect::<Vec<_>>().join("|"))).collect::<String>();
        std::fs::write(bones, text).map_err(|e| e.to_string())?;
    }
    let text = std::fs::read_to_string(bones).map_err(|e| e.to_string())?;
    let hung = text.lines().map(|l| {
        let (id, ways) = l.split_once(' ').ok_or("bones: damaged")?;
        Ok((u32::from_str_radix(id, 16).map_err(|e| e.to_string())?, ways.split('|').map(|w| format!("{}\n", w.replace('/', "\n"))).collect()))
    }).collect::<Result<Vec<_>, String>>()?;
    let (story, notes) = fnvps2::opening::aims_of(game, files, &hung)?;
    notes.iter().for_each(|n| println!("{n}"));
    std::fs::write(out, story).map_err(|e| e.to_string())
}
