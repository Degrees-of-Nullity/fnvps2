//! The command line.

use roomtool::disc::{Video, MOST_ROOMS};
use std::path::PathBuf;

/// What the project is called wherever people read it. The program itself is `fnvps2`.
pub const PROJECT: &str = "FNVPS2";

pub const USAGE: &str = "\
fnvps2 makes a PlayStation 2 disc image, either of the demo or of places in your own copy of
Fallout: New Vegas for PC. The game's folder is only read, never changed.

  fnvps2
      asks what to do, step by step; after a double click, a window
  fnvps2 opening <out.iso>
      the opening of the game, to be played: the town where it begins, its people and their
      story, to the end of the fight for the town, on either side
  fnvps2 list [part of a name]
      places made of several rooms joined by doors, or all interiors with that name
  fnvps2 make --start <name or number> <out.iso>
      a room of the game and the rooms behind its doors
  fnvps2 demo <out.iso>
      the Kilnlight demo; needs no game
  fnvps2 views <folder with the disc's files> <out folder>
      the pictures behind the title, each as it comes out before and after its 256 colours

Options:
  --game <folder>        the game's folder, if it is not found by itself
  --rooms <n>            at most this many rooms (all that are joined, up to 36)
  --video auto|ntsc|pal  60 or 50 pictures a second (auto: as the console's region)
  --engine <kiln.elf>    the engine, if it is not beside this program
  --cache <folder>       where converted rooms are kept (fnvps2-cache beside the image)
  --jobs <n>             rooms or people converted at the same time (without it: by processor and
                         memory). The land outdoors takes all of the processor that memory allows
  --threads <n>          for opening: never more of the processor than this, so that the PC stays
                         cooler and can be used meanwhile; it takes longer
  --details              what the converter has to say about each room
  --files <folder>       for opening: also writes the disc's files there
  --errands <list.txt>   for opening: what the engine does by itself when it is tested
  --inner-dvd            for opening: small inner-edge layout (for discs burned at home)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Guide,
    Help,
    Version,
    Demo { out: PathBuf, video: Video, engine: Option<PathBuf> },
    List { game: Option<PathBuf>, text: String },
    Make(Make),
    Opening(Opening),
    /// The views behind the title (`titles::VIEWS`), drawn from a folder with the files of a disc.
    Views { files: PathBuf, out: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub game: Option<PathBuf>,
    pub video: Video,
    pub engine: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub jobs: Option<usize>,
    /// The most of the processor that may be taken; without it, all.
    pub threads: Option<usize>,
    pub details: bool,
    /// Where the files of the disc are written too.
    pub files: Option<PathBuf>,
    /// What the scripted player does (`playcheck::playing::read_errands`).
    pub errands: Option<PathBuf>,
    /// Compact inner-edge layout (default false: outer-edge 4,000 MiB sparse DVD layout for faster reads).
    pub inner_dvd: bool,
    pub out: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Make {
    pub game: Option<PathBuf>,
    pub start: String,
    pub rooms: usize,
    pub video: Video,
    pub engine: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub jobs: Option<usize>,
    pub details: bool,
    pub out: PathBuf,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else { return Ok(Command::Guide) };
    let command = first.as_str();
    if args.iter().any(|a| ["--help", "-h", "/?", "help"].contains(&a.as_str())) {
        return Ok(Command::Help);
    }
    if ["--version", "-V"].contains(&command) {
        return Ok(Command::Version);
    }
    let allowed: &[&str] = match command {
        "demo" => &["--video", "--engine"],
        "views" => &[],
        "list" => &["--game"],
        "opening" => &["--game", "--video", "--engine", "--cache", "--jobs", "--threads", "--details", "--files", "--errands", "--inner-dvd"],
        "make" => &["--game", "--start", "--rooms", "--video", "--engine", "--cache", "--jobs", "--details"],
        _ if command.starts_with('-') => {
            return Err(format!("{command:?} is not a command. Put the command first, before any options: fnvps2 make --start <name> my.iso\nFor help: fnvps2 --help"));
        }
        _ => return Err(format!("{command:?} is not a command.\n\n{USAGE}")),
    };
    let (mut game, mut start, mut rooms, mut video, mut engine, mut cache, mut jobs, mut details) = (None, None, MOST_ROOMS, Video::Auto, None, None, None, false);
    let (mut files, mut errands, mut inner_dvd, mut threads) = (None, None, false, None);
    let mut plain: Vec<&str> = vec![];
    let mut seen: Vec<&str> = vec![];
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            plain.push(a);
            continue;
        }
        if !allowed.contains(&a.as_str()) {
            return Err(format!("fnvps2 {command} has no option {a}. For help: fnvps2 --help"));
        }
        if seen.contains(&a.as_str()) {
            return Err(format!("The option {a} was given twice. Give it only once. For help: fnvps2 --help"));
        }
        seen.push(a);
        if a == "--details" {
            details = true;
            continue;
        }
        if a == "--inner-dvd" {
            inner_dvd = true;
            continue;
        }
        let value = it.next().filter(|v| !v.is_empty() && !v.starts_with("--")).ok_or(format!("{a} needs a value after it."))?;
        let number = |most: usize| value.parse::<usize>().ok().filter(|n| (1..=most).contains(n)).ok_or(format!("{a} needs a number from 1 to {most}, not {value:?}."));
        match a.as_str() {
            "--game" => game = Some(folder(value)),
            "--start" => start = Some(value.clone()),
            "--rooms" => rooms = number(MOST_ROOMS)?,
            "--video" => video = value.parse()?,
            "--engine" => engine = Some(folder(value)),
            "--cache" => cache = Some(folder(value)),
            "--files" => files = Some(folder(value)),
            "--errands" => errands = Some(folder(value)),
            "--threads" => threads = Some(number(64)?),
            _ => jobs = Some(number(64)?),
        }
    }
    if command == "views" {
        return match plain.as_slice() {
            [files, out] => Ok(Command::Views { files: folder(files), out: folder(out) }),
            [one] => Err(format!("Name the folder to write the pictures into too, such as: fnvps2 views {one} out")),
            other => Err(format!("Name the folder with the disc's files and the folder to write the pictures into, such as: fnvps2 views files out. There are {} names, not two.", other.len())),
        };
    }
    let out = || match plain[..] {
        [out] => Ok(folder(out)),
        [] => Err(format!("Name the disc image to make at the end, such as: fnvps2 {command} ... my.iso")),
        _ => Err(format!("Only one disc image can be made at a time, but there are {} names: {}.\nPut quotation marks around a name with spaces.", plain.len(), plain.join(", "))),
    };
    Ok(match command {
        "demo" => Command::Demo { out: out()?, video, engine },
        "list" => Command::List { game, text: plain.join(" ") },
        "opening" => Command::Opening(Opening { game, video, engine, cache, jobs, threads, details, files, errands, inner_dvd, out: out()? }),
        _ => {
            let start = start.ok_or("Say where to start with --start and a name or number. To see names: fnvps2 list")?;
            Command::Make(Make { game, start, rooms, video, engine, cache, jobs, details, out: out()? })
        }
    })
}

/// A path as typed or pasted. Windows leaves a quotation mark at the end of `"C:\My Games\"`.
pub fn folder(s: &str) -> PathBuf {
    PathBuf::from(s.trim().trim_matches('"'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(line: &str) -> Result<Command, String> {
        parse(&line.split('|').filter(|a| !a.is_empty()).map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn commands() {
        assert_eq!(p(""), Ok(Command::Guide));
        assert_eq!(p("make|--help"), Ok(Command::Help));
        assert_eq!(p("--version"), Ok(Command::Version));
        assert_eq!(p("demo|a.iso|--video|pal"), Ok(Command::Demo { out: "a.iso".into(), video: Video::Pal, engine: None }));
        assert_eq!(p("list|vault|22|--game|C:\\My Games\\\""), Ok(Command::List { game: Some("C:\\My Games\\".into()), text: "vault 22".into() }));
        let Ok(Command::Make(m)) = p("make|--start|Clay Hall|--rooms|3|--jobs|2|--details|my image.iso") else { panic!() };
        assert_eq!((m.start.as_str(), m.rooms, m.jobs, m.details, m.video), ("Clay Hall", 3, Some(2), true, Video::Auto));
        assert_eq!(m.out, PathBuf::from("my image.iso"));
        let Ok(Command::Opening(o)) = p("opening|--files|loose|--inner-dvd|a.iso") else { panic!() };
        assert_eq!((o.files, o.out, o.details, o.inner_dvd), (Some("loose".into()), "a.iso".into(), false, true));
        let Ok(Command::Opening(o2)) = p("opening|a.iso") else { panic!() };
        assert!(!o2.inner_dvd, "outer-edge DVD must be the default");
        assert!(p("opening|--outer-dvd|a.iso").unwrap_err().contains("no option --outer-dvd"));
        assert_eq!(p("views|kilnlight files|\"C:\\My Pictures\\\""), Ok(Command::Views { files: "kilnlight files".into(), out: "C:\\My Pictures\\".into() }));
    }

    #[test]
    fn repeat_and_order_mistakes_are_explained() {
        for (line, words) in [
            ("make|--start|x|--rooms|2|--rooms|3|a.iso", "--rooms was given twice"),
            ("demo|--video|pal|--video|ntsc|a.iso", "--video was given twice"),
            ("list|--game|a|--game|b", "--game was given twice"),
            ("opening|--details|--details|a.iso", "--details was given twice"),
            ("--game|g|make|--start|x|a.iso", "Put the command first"),
            ("--rooms|3|make|--start|x|a.iso", "Put the command first"),
        ] {
            let e = p(line).unwrap_err();
            assert!(e.contains(words), "{line}: {e}");
        }
        for line in ["make|--start|x|a.iso|--help", "--nonsense|--help", "demo|--help|a.iso", "list|--game|--help", "opening|-h|a.iso"] {
            assert_eq!(p(line), Ok(Command::Help), "{line}");
        }
    }

    #[test]
    fn mistakes_are_explained() {
        for (line, words) in [
            ("mkae", "not a command"),
            ("demo", "Name the disc image"),
            ("demo|a.iso|--start|x", "no option --start"),
            ("make|a.iso", "--start"),
            ("opening|a.iso|--rooms|3", "no option --rooms"),
            ("make|--start|x", "Name the disc image"),
            ("make|--start|x|my|image.iso", "quotation marks"),
            ("make|--start|--rooms|3|a.iso", "--start needs a value"),
            ("make|--start|x|--rooms|0|a.iso", "from 1 to 36"),
            ("make|--start|x|--rooms|many|a.iso", "from 1 to 36"),
            ("make|--start|x|--video|secam|a.iso", "auto, ntsc or pal"),
            ("make|--start|x|a.iso|--game", "needs a value"),
            ("views", "Name the folder with the disc's files"),
            ("views|files", "into too"),
            ("views|a|b|c", "There are 3 names"),
            ("views|a|b|--details", "no option --details"),
        ] {
            let e = p(line).unwrap_err();
            assert!(e.contains(words), "{line}: {e}");
        }
    }
}
