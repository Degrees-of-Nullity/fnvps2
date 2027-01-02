//! What this PC has, how busy it is, and how much of it the work may take: the same words for the window and for the command line.

use crate::system;
use std::time::Duration;

/// How hard the PC may work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// Half of the processor.
    Gently,
    /// All of it.
    Fast,
    /// So many threads.
    Threads(usize),
}

impl Pace {
    /// How many threads that is on a processor with `there`, or none for all of them.
    #[must_use]
    pub fn threads(self, there: usize) -> Option<usize> {
        match self {
            Pace::Gently => Some((there / 2).max(1)),
            Pace::Fast => None,
            Pace::Threads(n) if n >= there => None,
            Pace::Threads(n) => Some(n.max(1)),
        }
    }
}

/// `6 of 16 processor threads (38 %)`
#[must_use]
pub fn share(threads: usize, there: usize) -> String {
    format!("{threads} of {there} processor threads ({} %)", (threads * 100 + there / 2) / there.max(1))
}

/// What the work may need in all: under it the PC can stop it.
const NEEDS: u64 = 6 << 30;
/// With less than this free it takes fewer parts at the same time (`make::jobs`).
const ENOUGH: u64 = 5 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pc {
    pub threads: usize,
    /// Free, and all there is.
    pub memory: Option<(u64, u64)>,
    pub on_battery: bool,
}

impl Pc {
    #[must_use]
    pub fn now() -> Pc {
        Pc { threads: std::thread::available_parallelism().map_or(4, usize::from), memory: system::memory(), on_battery: system::on_battery() }
    }

    /// What somebody should know before the work begins, and can do something about.
    #[must_use]
    pub fn warnings(&self) -> Vec<String> {
        let mut all = vec![];
        if self.on_battery { all.push("The PC runs on its battery. Plug it in: the first time takes an hour or more.".into()) }
        match self.memory {
            Some((_, there)) if there < NEEDS => all.push(format!("This PC has {} of memory. That may be too little: close all other programs.", gigabytes(there))),
            Some((free, _)) if free < ENOUGH => all.push(format!("Only {} of memory are free now. Close other programs, or it takes longer.", gigabytes(free))),
            _ => {}
        }
        all
    }
}

/// How busy the PC was between two looks at it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Busy {
    /// The time that the processor had nothing to do, and all time, since the PC was started.
    pub idle: u64,
    pub all: u64,
}

impl Busy {
    /// Of a hundred, since `before`.
    #[must_use]
    pub fn since(self, before: Busy) -> u64 {
        let (idle, all) = (self.idle.saturating_sub(before.idle), self.all.saturating_sub(before.all));
        if all == 0 { 0 } else { 100 - (idle * 100 / all).min(100) }
    }
}

/// `This PC now: processor 52 % busy, 14.2 of 31.9 GB of memory free. This program takes 3.1 GB.`
#[must_use]
pub fn now(busy: u64, memory: Option<(u64, u64)>, takes: Option<u64>) -> String {
    let memory = memory.map_or(String::new(), |(free, there)| format!(", {} of {} of memory free", number(free), gigabytes(there)));
    let takes = takes.map_or(String::new(), |t| format!(" The work takes {} of it.", gigabytes(t)));
    format!("This PC now: processor {busy} % busy{memory}.{takes}")
}

fn number(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / f64::from(1 << 30))
}

fn gigabytes(bytes: u64) -> String {
    format!("{} GB", number(bytes))
}

/// `1:05:09`, `2:09`: for a clock that is looked at.
#[must_use]
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    /// 59.1: each pace turns into the expected thread limit and percentage text.
    #[test]
    fn a_pace_is_a_number_of_threads() {
        let all = |there| [Pace::Gently, Pace::Fast, Pace::Threads(6), Pace::Threads(0)].map(|p| p.threads(there));
        assert_eq!(all(16), [Some(8), None, Some(6), Some(1)]);
        assert_eq!(all(6), [Some(3), None, None, Some(1)]); // all of them is no limit
        assert_eq!(all(1), [Some(1), None, None, Some(1)]);
        assert_eq!((share(6, 16), share(16, 16)), ("6 of 16 processor threads (38 %)".into(), "16 of 16 processor threads (100 %)".into()));
    }

    /// 59.2: battery, low total memory and low free memory each warn before the work starts.
    #[test]
    fn who_should_do_something_first_is_told_so() {
        let pc = |free, there, on_battery| Pc { threads: 8, memory: Some((free * GB, there * GB)), on_battery }.warnings();
        assert_eq!(pc(20, 32, false), Vec::<String>::new());
        assert!(matches!(&pc(20, 32, true)[..], [b] if b.contains("battery")));
        assert!(matches!(&pc(3, 16, false)[..], [m] if m.contains("Only 3.0 GB")));
        assert!(matches!(&pc(3, 4, true)[..], [b, m] if b.contains("battery") && m.contains("has 4.0 GB") && !m.contains("Only")));
        assert!(Pc { threads: 8, memory: None, on_battery: false }.warnings().is_empty());
    }

    /// 59.2: warnings turn on strictly below 6 GB total and 5 GB free, and busy share stays within 0 to 100 %.
    #[test]
    fn warnings_hold_at_the_exact_memory_and_busy_borders() {
        let pc = |free, there, on_battery| Pc { threads: 8, memory: Some((free, there)), on_battery }.warnings();
        assert_eq!(pc(5 * GB, 6 * GB, false), Vec::<String>::new(), "at the borders: no warning");
        assert!(matches!(&pc(5 * GB - 1, 6 * GB, false)[..], [m] if m.contains("Only") && m.contains("free")));
        assert!(matches!(&pc(5 * GB, 6 * GB - 1, false)[..], [m] if m.contains("This PC has") && !m.contains("Only")));
        assert!(matches!(&pc(5 * GB - 1, 6 * GB - 1, true)[..], [b, m] if b.contains("battery") && m.contains("This PC has") && !m.contains("Only")));
        assert_eq!(Busy { idle: 200, all: 200 }.since(Busy { idle: 100, all: 200 }), 0);
        assert_eq!(Busy { idle: 100, all: 300 }.since(Busy { idle: 100, all: 200 }), 100);
        assert_eq!(Busy { idle: 500, all: 300 }.since(Busy { idle: 100, all: 200 }), 0);
    }

    /// 59.2: processor busy share, free memory and the work's own memory are formatted cleanly.
    #[test]
    fn it_says_how_busy_the_pc_is() {
        let (a, b) = (Busy { idle: 100, all: 200 }, Busy { idle: 148, all: 300 });
        assert_eq!((b.since(a), a.since(a), a.since(b)), (52, 0, 0));
        assert_eq!(now(52, Some((14 * GB + GB / 5, 32 * GB)), Some(3 * GB)), "This PC now: processor 52 % busy, 14.2 of 32.0 GB of memory free. The work takes 3.0 GB of it.");
        assert_eq!(now(0, None, None), "This PC now: processor 0 % busy.");
        assert_eq!([5, 65, 3909].map(|s| clock(Duration::from_secs(s))), ["0:05", "1:05", "1:05:09"]);
    }

    #[test]
    fn this_pc_answers() {
        let pc = Pc::now();
        assert!(pc.threads > 0);
        #[cfg(windows)]
        {
            let (free, there) = pc.memory.expect("Windows knows its memory");
            assert!(free > 0 && free < there);
            let b = system::busy().expect("Windows knows its processor");
            assert!(b.idle > 0 && b.idle < b.all);
        }
    }
}
