//! Only the style file, for a disc whose other files are there: `cargo run --release -p fnvps2 --example style -- <game folder> <STORY.DAT> <STYLE.DAT>`.
fn main() {
    let [game, story, out] = std::env::args().skip(1).collect::<Vec<_>>().try_into().expect("a game folder, a story file and a name");
    let d = std::fs::read(story).expect("the story");
    let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes"));
    // The forms are the fifth table of the story: number, kind, flags, place.
    let (from, count) = (u(16 + 4 * 8) as usize, u(20 + 4 * 8) as usize);
    let forms: Vec<(u32, u8)> = (from..).step_by(8).take(count).map(|at| (u(at), d[at + 4])).collect();
    let game = gamedata::Game::open_base(std::path::Path::new(&game)).expect("the game");
    let records = game.records().expect("its records");
    let (style, missing) = fnvps2::style::make(&game, &records, &forms).expect("a style");
    println!("{} bytes; {} parts are not there", style.len(), missing.len());
    missing.iter().for_each(|m| println!("  {m}"));
    std::fs::write(out, style).expect("a place for it");
}
