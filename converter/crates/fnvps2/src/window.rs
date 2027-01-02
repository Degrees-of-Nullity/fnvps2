//! The window for who starts the program with a double click: the questions of `guide`, on one page. The work is done by this same program,
//! started once more with a command and no window of its own, so that a disc made from here is the one that the command makes.

use std::ffi::OsString;
use std::path::Path;

/// For each step of `opening::make`: how many thousandths of a first run it takes (docs/release.md), and how many lists it counts through.
const SHARES: [(u32, u32); 8] = [(3, 1), (3, 1), (452, 1), (147, 1), (358, 2), (25, 1), (6, 1), (6, 1)];

/// What the program at work has said of how far it is.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Heard {
    step: usize,
    of: usize,
    what: String,
    /// What it said last inside this step.
    more: String,
    /// The lists of this step that it has begun to count through.
    lists: u32,
    percent: u32,
    /// In thousandths. It never goes back.
    far: u32,
    pub ready: bool,
    /// Where the disc is: beside the name that was asked for when that one could not be replaced.
    pub made: Option<String>,
}

impl Heard {
    pub fn line(&mut self, line: &str) {
        if !self.ready {
            if let Some((n, of, what)) = step(line) {
                let (what, more) = what.split_once(". ").unwrap_or((what, ""));
                *self = Heard { step: n, of, what: what.into(), more: more.into(), far: self.far, ..Heard::default() };
            } else if let Some((done, percent, left)) = counted(line) {
                // Each list begins with a line that nothing is done yet.
                if self.lists == 0 || percent < self.percent { self.lists += 1 }
                (self.percent, self.more) = (percent, format!("{done}, {left}"));
            } else if line.starts_with("Ready after ") {
                (self.ready, self.far) = (true, 1000);
                self.made = line.split_once(": ").and_then(|(_, r)| r.rsplit_once(" (shown as ")).map(|(path, _)| path.into());
            }
        }
        let of = |n: usize| SHARES.get(n).copied().unwrap_or_default();
        let before: u32 = SHARES.iter().take(self.step.saturating_sub(1)).map(|s| s.0).sum();
        let (share, lists) = of(self.step.wrapping_sub(1));
        let inside = share * ((self.lists.clamp(1, lists.max(1)) - 1) * 100 + self.percent) / (100 * lists.max(1));
        self.far = self.far.max(before + inside).min(1000);
    }

    /// How far it is, in thousandths of a first run.
    #[must_use]
    pub fn far(&self) -> u32 {
        self.far
    }

    #[must_use]
    pub fn step(&self) -> String {
        if self.step == 0 { "It begins".into() } else { format!("Step {} of {}: {}", self.step, self.of, self.what) }
    }

    #[must_use]
    pub fn more(&self) -> &str {
        &self.more
    }
}

/// `Step 3 of 8: the land outdoors. ...`
fn step(line: &str) -> Option<(usize, usize, &str)> {
    let (n, rest) = line.strip_prefix("Step ")?.split_once(" of ")?;
    let (of, what) = rest.split_once(": ")?;
    let (n, of): (usize, usize) = (n.parse().ok()?, of.parse().ok()?);
    (n >= 1 && n <= of && of <= SHARES.len()).then_some((n, of, what.trim()))
}

/// `  84 of 148 pieces of the land (56 %), about 15 min left`, or `  writing the image: 40 %, ...`: what is counted, the part of it, and the rest.
fn counted(line: &str) -> Option<(&str, u32, &str)> {
    let line = line.strip_prefix("  ")?;
    let (before, left) = line.split_once(" %")?;
    let (what, number) = before.rsplit_once([' ', '('])?;
    let left = left.trim_start_matches(')').trim_start_matches(',').trim();
    Some((what.trim_end_matches(['(', ' ', ':']), number.parse().ok().filter(|n| *n <= 100)?, left))
}

/// What the program is started with for the work itself. `threads`: how many it may take, or none for all.
#[must_use]
pub fn command(game: &Path, out: &Path, threads: Option<usize>) -> Vec<OsString> {
    let mut all: Vec<OsString> = vec!["opening".into(), "--game".into(), game.into()];
    if let Some(n) = threads { all.extend(["--threads".into(), n.to_string().into()]) }
    all.push(out.into());
    all
}

/// The words of a message as a window wants them: the ends of lines, and no `Sorry` that the title says already.
#[cfg(any(windows, test))]
fn in_a_box(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix("Sorry, this did not work.").unwrap_or(text).trim().replace("\r\n", "\n").replace('\n', "\r\n")
}

#[cfg(not(windows))]
pub fn run() -> Result<(), String> {
    Err(format!("{} has a window on Windows only.", crate::args::PROJECT))
}

#[cfg(windows)]
pub use shown::run;

#[cfg(windows)]
#[path = "window_shown.rs"]
mod shown;

#[cfg(test)]
mod tests {
    use super::*;

    fn hear(lines: &[&str]) -> Heard {
        let mut h = Heard::default();
        lines.iter().for_each(|l| h.line(l));
        h
    }

    /// 59.3: step headers, counted progress lines, and the ready line (including renamed paths) are understood.
    #[test]
    fn it_understands_what_the_program_says() {
        let h = hear(&["Game: games\\Game (only read)", "Step 3 of 8: the land outdoors. The first time this takes the longest, half an hour or more"]);
        assert_eq!((h.step(), h.more()), ("Step 3 of 8: the land outdoors".into(), "The first time this takes the longest, half an hour or more"));
        let h = hear(&["Step 3 of 8: the land outdoors. Long", &crate::progress::line("pieces of the land", 84, 148, std::time::Duration::from_secs(1200))]);
        assert_eq!(h.more(), "84 of 148 pieces of the land, about 16 min left");
        assert_eq!(h.far(), 6 + 452 * 56 / 100);
        let h = hear(&["Step 8 of 8: the disc image", "  writing the image: 50 %, less than a minute left"]);
        assert_eq!((h.more(), h.far()), ("writing the image, less than a minute left", 994 + 3));
        let ready = hear(&["Ready after 5 min: discs\\a.iso (shown as 4000 MB)"]);
        assert!(ready.ready && ready.made.as_deref() == Some("discs\\a.iso"));
        // One that has another name than was asked for, and signs that the line itself has.
        assert_eq!(hear(&["Ready after 1 h 5 min: out\\my (shown as) discs: all\\a (2).iso (shown as 4000 MB)"]).made.as_deref(), Some("out\\my (shown as) discs: all\\a (2).iso"));
    }

    /// 59.3: unrelated or malformed lines never push progress out of 0..=1000 or mark completion.
    #[test]
    fn nothing_that_it_says_besides_is_taken_for_progress() {
        for odd in ["", "Note: 730 MB from another version", "  Note: the opening film will have no words", "Step by step", "Step 1 of it: no", "  200 % of it", "Step 9 of 8: what", "  (56 %)"] {
            let mut h = hear(&["Step 2 of 8: the houses"]);
            h.line(odd);
            assert!(h.far() <= 1000 && !h.ready, "{odd}: {h:?}");
        }
    }

    /// 59.3: across all eight steps and their lists, progress never goes back and ends at 1000.
    #[test]
    fn the_bar_never_goes_back_and_ends_full() {
        let mut h = Heard::default();
        let (mut lines, mut before) = (vec![], 0);
        for n in 1..=SHARES.len() {
            lines.push(format!("Step {n} of 8: something"));
            for _ in 0..SHARES[n - 1].1 {
                (0..=10).for_each(|i| lines.push(crate::progress::line("things", i, 10, std::time::Duration::from_secs(60))));
            }
        }
        for l in &lines {
            h.line(l);
            assert!(h.far() >= before, "{l}: {} after {before}", h.far());
            before = h.far();
        }
        assert_eq!(before, 1000);
        assert_eq!(SHARES.iter().map(|s| s.0).sum::<u32>(), 1000);
        assert_eq!(SHARES.len(), crate::opening::STEPS);
    }

    /// 59.3: progress stays within 0..=1000 and never moves backward even on out-of-order steps, repeated drops or trailing lines after completion.
    #[test]
    fn progress_never_goes_back_across_steps_or_malformed_lines() {
        let mut h = Heard::default();
        assert_eq!((h.step(), h.far(), h.ready), ("It begins".into(), 0, false));
        let script = [
            "Step 4 of 8: the land as drawn",
            "  50 of 100 places (50 %), about 5 min left",
            "Step 2 of 8: out of order step",
            "  10 of 100 rooms (10 %), about 1 min left",
            "Step 5 of 8: people",
            "  80 of 100 people (80 %), about 4 min left",
            "  0 of 100 clothes (0 %), about 4 min left",
            "  50 of 100 clothes (50 %), about 2 min left",
            "  0 of 100 extra (0 %), about 1 min left",
            "Step 99 of 8: nonsense",
            "Ready after 12 min: out\\opening.iso (shown as 4000 MB)",
            "  10 of 100 late (10 %), about 1 min left",
        ];
        let mut best = 0;
        for line in script {
            h.line(line);
            assert!(h.far() >= best && h.far() <= 1000, "{line}: {} after {best}", h.far());
            best = h.far();
        }
        assert!(h.ready && h.far() == 1000 && h.made.as_deref() == Some("out\\opening.iso"));
    }

    /// 59.3: out-of-range Step lines do not jump the bar to 100%, and lines after Ready do not clear completion.
    #[test]
    fn out_of_range_step_line_does_not_jump_progress_to_full() {
        let mut h = hear(&["Step 1 of 8: the story"]);
        let at_step_1 = h.far();
        h.line("Step 9 of 8: nonsense");
        h.line("Step 0 of 8: nonsense");
        assert!(h.far() < 1000 && !h.ready, "out-of-range step jumped progress: {h:?}");
        assert_eq!(h.far(), at_step_1, "out-of-range step must leave progress unchanged");
        h.line("Ready after 1 min: /out.iso (shown as 1 MB)");
        h.line("Step 1 of 8: late");
        assert!(h.ready && h.far() == 1000 && h.made.as_deref() == Some("/out.iso"), "late step cleared ready state: {h:?}");
    }

    /// 59.1: the window builds a command accepted by `fnvps2 opening` with the chosen game, output and thread limit.
    #[test]
    fn the_command_is_one_that_the_program_takes() {
        use crate::args::{parse, Command};
        for threads in [None, Some(4)] {
            let words: Vec<String> = command(Path::new("some\\My games\\F"), Path::new("out\\my disc.iso"), threads).into_iter().map(|w| w.into_string().unwrap()).collect();
            let Ok(Command::Opening(o)) = parse(&words) else { panic!("{words:?}") };
            assert_eq!((o.game.as_deref(), o.threads, o.jobs), (Some(Path::new("some\\My games\\F")), threads, None));
            assert_eq!(o.out, Path::new("out\\my disc.iso"));
        }
    }

    /// 59.1: every pace choice (gently, fast, or any thread count) on 1, 4 or 16 threads makes an accepted `opening` command with the exact thread limit.
    #[test]
    fn every_pace_choice_makes_a_valid_opening_command() {
        use crate::args::{parse, Command};
        use crate::pc::Pace;
        let game = Path::new("games/My Fallout NV");
        let out = Path::new("discs/FNVPS2 opening.iso");
        for there in [1usize, 4, 16] {
            let cases = [
                (Pace::Gently, Some((there / 2).max(1))),
                (Pace::Fast, None),
                (Pace::Threads(0), Some(1)),
                (Pace::Threads(1), if there == 1 { None } else { Some(1) }),
                (Pace::Threads(there), None),
                (Pace::Threads(there + 2), None),
            ];
            for (pace, expected) in cases {
                let threads = pace.threads(there);
                assert_eq!(threads, expected, "there={there}, pace={pace:?}");
                let words: Vec<String> = command(game, out, threads).into_iter().map(|w| w.into_string().unwrap()).collect();
                let Ok(Command::Opening(o)) = parse(&words) else { panic!("there={there}, pace={pace:?}, words={words:?}") };
                assert_eq!((o.game.as_deref(), o.out.as_path(), o.threads, o.jobs, o.cache), (Some(game), out, expected, None, None));
            }
        }
    }

    /// 59.4: stopping under one pace and resuming under another uses the same cache folder and key, removes our incomplete `.new` files, keeps completed entries and leaves stranger files alone.
    #[test]
    fn stopping_with_one_pace_and_resuming_with_another_reuses_the_same_cache() {
        use crate::args::{parse, Command};
        use crate::cache::{self, Cache};
        use crate::pc::Pace;
        use crate::testing::Folder;
        let f = Folder::new("window-resume");
        let game = f.path("Game");
        crate::testing::game(&game);
        let out = f.path("opening.iso");
        let parse_pace = |pace: Pace| {
            let words: Vec<String> = command(&game, &out, pace.threads(16)).into_iter().map(|w| w.into_string().unwrap()).collect();
            let Ok(Command::Opening(o)) = parse(&words) else { panic!("{words:?}") };
            o
        };
        let first = parse_pace(Pace::Gently);
        let second = parse_pace(Pace::Fast);
        assert_ne!(first.threads, second.threads);
        let dir1 = cache::place(first.cache.as_deref(), &first.out);
        let dir2 = cache::place(second.cache.as_deref(), &second.out);
        assert_eq!(dir1, dir2, "both paces use the same cache folder");
        let desc1 = cache::describe(first.game.as_deref().unwrap(), &(), "v1");
        let desc2 = cache::describe(second.game.as_deref().unwrap(), &(), "v1");
        assert_eq!(desc1, desc2, "the cache key does not depend on threads");
        let lock = cache::hold(&dir1).unwrap();
        let c1 = Cache::open(&dir1, &desc1).unwrap();
        c1.put_part("land", b"ready").unwrap();
        let half = dir1.join("00000001-00000000000000ab.9999.new");
        std::fs::write(&half, b"FNVPS2R1half").unwrap();
        let stranger = dir1.join("notes.new");
        std::fs::write(&stranger, b"theirs").unwrap();
        drop(lock); // stopped
        let _lock2 = cache::hold(&dir2).unwrap();
        assert!(!half.exists(), "incomplete file from the stopped run is removed");
        assert_eq!(std::fs::read(&stranger).unwrap(), b"theirs", "other files are untouched");
        let c2 = Cache::open(&dir2, &desc2).unwrap();
        assert_eq!(c2.get_part("land").as_deref(), Some(&b"ready"[..]), "completed work is reused");
    }

    /// 59.3: dialog messages have Windows CRLF line endings and no repeated apology prefix.
    #[test]
    fn a_message_has_the_ends_of_lines_of_windows() {
        assert_eq!(in_a_box("\nSorry, this did not work.\nOne.\nTwo.\n"), "One.\r\nTwo.");
    }
}
