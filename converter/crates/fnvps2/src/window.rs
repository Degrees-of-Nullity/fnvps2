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
    Some((n.parse().ok()?, of.parse().ok()?, what.trim()))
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

    #[test]
    fn nothing_that_it_says_besides_is_taken_for_progress() {
        for odd in ["", "Note: 730 MB from another version", "  Note: the opening film will have no words", "Step by step", "Step 1 of it: no", "  200 % of it", "Step 9 of 8: what", "  (56 %)"] {
            let mut h = hear(&["Step 2 of 8: the houses"]);
            h.line(odd);
            assert!(h.far() <= 1000 && !h.ready, "{odd}: {h:?}");
        }
    }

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

    #[test]
    fn a_message_has_the_ends_of_lines_of_windows() {
        assert_eq!(in_a_box("\nSorry, this did not work.\nOne.\nTwo.\n"), "One.\r\nTwo.");
    }
}
