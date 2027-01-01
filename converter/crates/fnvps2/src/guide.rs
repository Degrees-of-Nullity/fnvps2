//! Asks step by step what to do, for who starts the program without arguments.

use crate::args::{folder, Command, Make, Opening, PROJECT};
use crate::cells::{self, Cell};
use crate::make::{group_name, Places};
use crate::output::UNOFFICIAL;
use crate::pc::{Pace, Pc};
use crate::{find, output};
use roomtool::disc::Video;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const SHOWN: usize = 20;

pub struct Guide<'a> {
    pub input: &'a mut dyn BufRead,
    pub out: &'a mut dyn Write,
    /// Copies of the game that were found.
    pub games: Vec<PathBuf>,
    pub places: &'a dyn Fn(&Path) -> Result<Places, String>,
}

impl Guide<'_> {
    fn say(&mut self, text: &str) {
        let _ = writeln!(self.out, "{text}");
    }

    /// The answer, or `default` for just Enter.
    fn ask(&mut self, question: &str, default: &str) -> Result<String, String> {
        let hint = if default.is_empty() { String::new() } else { format!(" [{default}]") };
        let _ = write!(self.out, "{question}{hint}: ");
        let _ = self.out.flush();
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(0) => Err("There was no answer. For use without questions: fnvps2 --help".into()),
            Err(e) => Err(format!("The answer could not be read: {}.\nCheck that this window can receive what you type, then try again.", crate::system::io_words(&e))),
            Ok(_) if line.trim().is_empty() => Ok(default.into()),
            Ok(_) => Ok(line.trim().into()),
        }
    }

    fn number(&mut self, question: &str, default: usize, most: usize) -> Result<usize, String> {
        loop {
            match self.ask(question, &default.to_string())?.parse() {
                Ok(n) if (1..=most).contains(&n) => return Ok(n),
                _ => self.say(&format!("Please type a number from 1 to {most}.")),
            }
        }
    }

    pub fn run(&mut self) -> Result<Command, String> {
        self.say(&format!("{PROJECT} makes a disc image for the PlayStation 2 out of your own copy of a game.\n{UNOFFICIAL}\n\nPress Enter to take the answer in [brackets].\n"));
        self.say("  1  The opening of Fallout: New Vegas, to be played: needs your own copy for PC\n  2  Single rooms of that game, to walk through\n  3  Kilnlight, a small demo; needs no game\n");
        let what = self.number("What do you want to make?", if self.games.is_empty() { 3 } else { 1 }, 3)?;
        if what == 3 {
            let video = self.video()?;
            return Ok(Command::Demo { out: self.output("kilnlight", None)?, video, engine: None });
        }
        let game = self.game()?;
        if what == 1 {
            let video = self.video()?;
            let threads = self.pace()?;
            let out = self.output(&format!("{PROJECT} opening"), Some(&game))?;
            self.say(concat!(
                "\nThe first time this takes one to two hours on a PC with ten cores or more, longer on a\n",
                "slower one, and most of it is for the land outdoors. After that a few minutes.\n",
                "It takes up to about 5.5 GB of memory: with 8 GB in all, close other programs.\n",
                "Keep at least 4 GB free on an NTFS drive: about 1.2 GB for what is kept beside the\n",
                "image, and about 0.7 GB for the image. It shows as 4.19 GB, and a copy on another drive\n",
                "can take all of that; --inner-dvd makes the small layout.\n",
                "The computer does not go to sleep by itself meanwhile, but closing its lid stops the work.\n",
                "It can be stopped with Ctrl+C: started again, it goes on from there.\n"
            ));
            return Ok(Command::Opening(Opening { game: Some(game), video, engine: None, cache: None, jobs: None, threads, details: false, files: None, errands: None, inner_dvd: false, out }));
        }
        self.say("\nReading the game's list of rooms ...");
        let places = (self.places)(&game)?;
        let cells: HashMap<u32, &Cell> = places.cells.iter().map(|c| (c.id, c)).collect();
        let (start, joined, name) = self.start(&places, &cells)?;
        let rooms = if joined > 1 { self.number(&format!("\n{name}: how many of its {joined} rooms?"), joined, joined)? } else { 1 };
        let video = self.video()?;
        let out = self.output(&name, Some(&game))?;
        self.say("");
        Ok(Command::Make(Make { game: Some(game), start: cells::id_of(start), rooms, video, engine: None, cache: None, jobs: None, details: false, out }))
    }

    /// How many threads the work may take, or none for all.
    fn pace(&mut self) -> Result<Option<usize>, String> {
        let there = Pc::now().threads;
        self.say(&format!("\nHow hard may the PC work? It gets warm, as with a game, for an hour or more the first time.\n  1  Gently: half of the processor. Cooler and quieter, and you can use the PC meanwhile\n  2  As fast as it can: done sooner\n  3  I say how many of its {there} threads"));
        let pace = match self.number("Which one?", 1, 3)? {
            1 => Pace::Gently,
            2 => Pace::Fast,
            _ => Pace::Threads(self.number("How many threads?", (there / 2).max(1), there)?),
        };
        Ok(pace.threads(there))
    }

    fn game(&mut self) -> Result<PathBuf, String> {
        let found = self.games.clone();
        if !found.is_empty() {
            self.say("\nYour copy of the game (it is only read, never changed):");
            for (i, g) in found.iter().enumerate() {
                self.say(&format!("  {}  {}", i + 1, g.display()));
            }
        } else {
            self.say("\nThe game was not found by itself. Its folder is the one with FalloutNV.exe in it.\nYou can drag the folder into this window.");
        }
        loop {
            let question = if found.is_empty() { "The game's folder" } else { "Which one? A number, or another folder" };
            let answer = self.ask(question, if found.is_empty() { "" } else { "1" })?;
            let listed = answer.parse::<usize>().ok().and_then(|n| found.get(n.checked_sub(1)?).cloned());
            if answer.is_empty() {
                self.say("A folder is needed here. To stop, close this window.");
                continue;
            }
            match find::check(&listed.unwrap_or_else(|| folder(&answer))) {
                Ok(game) => return Ok(game),
                Err(e) => self.say(&format!("{e}\n")),
            }
        }
    }

    /// Where to start, how many rooms are joined there, and a name for the whole.
    fn start(&mut self, places: &Places, cells: &HashMap<u32, &Cell>) -> Result<(u32, usize, String), String> {
        let groups: Vec<&Vec<u32>> = places.groups.iter().filter(|g| g.len() > 1).collect();        self.say("\nPlaces with several rooms joined by doors:");
        for (i, g) in groups.iter().take(SHOWN).enumerate() {
            self.say(&format!("  {:>2}  {} ({} rooms)", i + 1, group_name(cells, g), g.len()));
        }
        let mut choices: Vec<u32> = groups.iter().take(SHOWN).filter_map(|g| g.first().copied()).collect();
        let mut whole = true;
        loop {
            let answer = self.ask("\nType a number, or part of the name of any other place", "")?;
            let picked = answer.parse::<usize>().ok().and_then(|n| choices.get(n.checked_sub(1)?).copied());
            if let Some(id) = picked {
                let group = places.groups.iter().find(|g| g.contains(&id));
                let name = match group {
                    Some(g) if whole => group_name(cells, g),
                    _ => cells.get(&id).map_or_else(|| cells::id_of(id), |c| c.label().to_string()),
                };
                return Ok((id, group.map_or(1, Vec::len), name));
            }
            let found = if answer.is_empty() { vec![] } else { cells::search(&places.cells, &answer) };
            if found.is_empty() {
                self.say("Nothing has that name. Try one word of it.");
                continue;
            }
            for (i, c) in found.iter().take(SHOWN).enumerate() {
                self.say(&format!("  {:>2}  {}", i + 1, cells::full(c)));
            }
            if found.len() > SHOWN {
                self.say(&format!("  ... and {} more; type more of the name to see them", found.len() - SHOWN));
            }
            (choices, whole) = (found.iter().take(SHOWN).map(|c| c.id).collect(), false);
        }
    }

    fn video(&mut self) -> Result<Video, String> {
        self.say("\nPicture:\n  1  Automatic, as the console's region\n  2  NTSC, 60 Hz (Americas, Japan)\n  3  PAL, 50 Hz (Europe, Australia)");
        Ok([Video::Auto, Video::Ntsc, Video::Pal][self.number("Which one?", 1, 3)? - 1])
    }

    fn output(&mut self, name: &str, game: Option<&Path>) -> Result<PathBuf, String> {
        let default = output::default_name(name, game);
        loop {
            let answer = self.ask("\nSave the disc image as", &default.display().to_string())?;
            match output::prepare(&folder(&answer), game) {
                Ok(out) if out.exists() => {
                    if self.ask("There is an older disc image with this name. Replace it? yes or no", "yes")?.to_lowercase().starts_with('y') {
                        return Ok(out);
                    }
                }
                Ok(out) => return Ok(out),
                Err(e) => self.say(&e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn places(_: &Path) -> Result<Places, String> {
        let cell = |id, name: &str| Cell { id, name: name.into(), editor: format!("Cell{id}") };
        Ok(Places { cells: vec![cell(1, "Clay Hall - Kiln"), cell(2, "Clay Hall - Yard"), cell(3, "Old Mill")], groups: vec![vec![1, 2]] })
    }

    fn answer(lines: &[&str], games: Vec<PathBuf>) -> (Result<Command, String>, String) {
        let (text, mut out) = (lines.join("\n") + "\n", vec![]);
        let result = Guide { input: &mut text.as_bytes(), out: &mut out, games, places: &places }.run();
        (result, String::from_utf8(out).unwrap())
    }

    fn game(f: &Folder) -> PathBuf {
        crate::testing::game(&f.path("Game"));
        f.path("Game")
    }

    #[test]
    fn enter_alone_makes_the_demo_without_a_game() {
        let f = Folder::new("guide-demo");
        let out = f.path("demo.iso");
        let (got, _) = answer(&["", "3", &out.display().to_string()], vec![]);
        assert_eq!(got, Ok(Command::Demo { out, video: Video::Pal, engine: None }));
    }

    #[test]
    fn enter_alone_makes_the_opening_of_a_game_that_was_found() {
        let f = Folder::new("guide-opening");
        let (g, out) = (game(&f), f.path("opening.iso"));
        let (got, said) = answer(&["", "", "", "", &out.display().to_string()], vec![g.clone()]);
        let Ok(Command::Opening(o)) = got else { panic!("{got:?}\n{said}") };
        let there = Pc::now().threads;
        assert_eq!(o.threads, Pace::Gently.threads(there)); // nobody's PC is made to work as hard as it can without a word
        assert_eq!((o.game, o.video, o.out), (Some(g), Video::Auto, out));
        assert!(said.contains("Not affiliated") && said.contains("one to two hours") && said.contains("4 GB free") && said.contains("4.19 GB") && said.contains("FNVPS2 opening.iso"), "{said}");
    }

    #[test]
    fn who_wants_it_sooner_or_slower_says_so() {
        let f = Folder::new("guide-pace");
        let (g, out) = (game(&f), f.path("opening.iso").display().to_string());
        for (said, threads) in [(&["2"][..], None), (&["3", "0", "1"], Pace::Threads(1).threads(Pc::now().threads))] {
            let all: Vec<&str> = ["", "", ""].into_iter().chain(said.iter().copied()).chain([out.as_str()]).collect();
            let (got, words) = answer(&all, vec![g.clone()]);
            let Ok(Command::Opening(o)) = got else { panic!("{got:?}\n{words}") };
            assert_eq!(o.threads, threads, "{words}");
        }
    }

    #[test]
    fn a_group_with_what_goes_wrong_on_the_way() {
        let f = Folder::new("guide-make");
        let g = game(&f);
        let (inside, out) = (g.join("a.iso").display().to_string(), f.path("a.iso"));
        let quoted = format!("\"{}\"", out.display());
        let (got, said) = answer(&["9", "2", "7", "", "castle", "1", "", "", &inside, &quoted], vec![g.clone()]);
        // "7" is not in the list of games, so it is taken for a folder.
        assert!(said.contains("from 1 to 3") && said.contains("no folder 7") && said.contains("Nothing has that name") && said.contains("inside the game"), "{said}");
        let Ok(Command::Make(m)) = got else { panic!("{got:?}") };
        assert_eq!((m.game, m.start.as_str(), m.rooms, m.video, m.out), (Some(g), "00000001", 2, Video::Auto, out));
        assert!(said.contains("Clay Hall (2 rooms)") && said.contains("Clay Hall.iso"));
    }

    #[test]
    fn a_single_room_by_name() {
        let f = Folder::new("guide-name");
        let g = game(&f);
        let (typed, out) = (g.display().to_string(), f.path("mill.iso").display().to_string());
        let (got, said) = answer(&["2", "", &typed, "mill", "1", "2", &out], vec![]);
        let Ok(Command::Make(m)) = got else { panic!("{got:?}\n{said}") };
        assert_eq!((m.start.as_str(), m.rooms, m.video), ("00000003", 1, Video::Ntsc));
    }

    #[test]
    fn no_answers_is_an_error_and_not_a_loop() {
        assert!(answer(&["1"], vec![]).0.unwrap_err().contains("no answer"));
    }
}
