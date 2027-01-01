//! Says how far a long step has come, and about how long it still takes.

use std::io::{IsTerminal, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Into a file or a pipe a line goes no more often than this.
const QUIET: Duration = Duration::from_secs(5);
/// How often the heartbeat looks whether something is still running without news.
const BEAT: Duration = Duration::from_millis(250);

struct At {
    done: usize,
    last: Option<Instant>,
}

struct State {
    what: &'static str,
    all: usize,
    start: Instant,
    live: bool,
    sink: Mutex<Box<dyn Write + Send>>,
    at: Mutex<At>,
}

struct Stop {
    flag: Mutex<bool>,
    cond: Condvar,
}

pub struct Progress {
    state: Arc<State>,
    stop: Arc<Stop>,
    quiet: Duration,
    thread: Option<JoinHandle<()>>,
}

impl State {
    fn tell(&self, done: usize) {
        let line = line(self.what, done, self.all, self.start.elapsed());
        let mut sink = self.sink.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.live {
            // The spaces wipe out what is left of a longer line.
            let _ = if done >= self.all { writeln!(sink, "\r{line:<78}") } else { write!(sink, "\r{line:<78}") };
            let _ = sink.flush();
        } else {
            let _ = writeln!(sink, "{line}");
            let _ = sink.flush();
        }
    }
}

impl Progress {
    /// `all` pieces of work begin now; `what` names them: "rooms".
    #[must_use]
    pub fn new(what: &'static str, all: usize) -> Progress {
        let out = std::io::stdout();
        let live = out.is_terminal();
        Progress::build(what, all, Box::new(out), live, QUIET)
    }

    fn build(what: &'static str, all: usize, sink: Box<dyn Write + Send>, live: bool, quiet: Duration) -> Progress {
        let state = Arc::new(State {
            what,
            all,
            start: Instant::now(),
            live,
            sink: Mutex::new(sink),
            at: Mutex::new(At { done: 0, last: Some(Instant::now()) }),
        });
        let stop = Arc::new(Stop { flag: Mutex::new(false), cond: Condvar::new() });
        let thread = if all > 0 {
            let (state, stop) = (Arc::clone(&state), Arc::clone(&stop));
            std::thread::Builder::new()
                .name("progress".into())
                .spawn(move || loop {
                    let flag = stop.flag.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    let (flag, _) = stop.cond.wait_timeout(flag, BEAT).unwrap_or_else(std::sync::PoisonError::into_inner);
                    if *flag {
                        break;
                    }
                    drop(flag);
                    let done = {
                        let mut at = state.at.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        if at.done < state.all && at.last.is_none_or(|t| t.elapsed() >= quiet) {
                            at.last = Some(Instant::now());
                            Some(at.done)
                        } else {
                            None
                        }
                    };
                    if let Some(done) = done {
                        state.tell(done);
                    }
                })
                .ok()
        } else {
            None
        };
        let p = Progress { state, stop, quiet, thread };
        if all > 0 {
            p.state.tell(0);
        }
        p
    }

    /// One more is ready. Any thread may say so.
    pub fn one(&self) {
        let tell = {
            let mut at = self.state.at.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            at.done += 1;
            let last = at.done >= self.state.all;
            let show = last || self.state.live || at.last.is_none_or(|t| t.elapsed() >= self.quiet);
            if show {
                at.last = Some(Instant::now());
            }
            show.then_some(at.done)
        };
        if let Some(done) = tell {
            self.state.tell(done);
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        *self.stop.flag.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.stop.cond.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(crate) fn line(what: &str, done: usize, all: usize, took: Duration) -> String {
    let part = done * 100 / all.max(1);
    let rest = match done {
        d if d >= all => format!("ready after {}", time(took)),
        // Too early to say: the first ones may be the hard ones.
        d if d < 3 && all > 6 => "working out how long it takes".into(),
        0 => "working".into(),
        _ => {
            let left = took.mul_f64((all - done) as f64 / done as f64);
            format!("{}{} left", if left.as_secs() < 60 { "" } else { "about " }, time(left))
        }
    };
    format!("  {done} of {all} {what} ({part} %), {rest}")
}

/// In words, no finer than one wants to know.
#[must_use]
pub fn time(t: Duration) -> String {
    let s = t.as_secs();
    match s {
        0..=59 => "less than a minute".into(),
        60..=1199 => format!("{} min", s.div_ceil(60)),
        _ => {
            let fives = s.div_ceil(300) * 5;
            if fives < 60 { format!("{fives} min") } else { format!("{} h {} min", fives / 60, fives % 60) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_far_and_how_long_yet_is_said() {
        let min = |n: u64| Duration::from_secs(60 * n);
        assert_eq!(line("pieces", 0, 300, min(0)), "  0 of 300 pieces (0 %), working out how long it takes");
        assert_eq!(line("pieces", 75, 300, min(30)), "  75 of 300 pieces (25 %), about 1 h 30 min left");
        assert_eq!(line("pieces", 290, 300, min(116)), "  290 of 300 pieces (96 %), about 4 min left");
        assert_eq!(line("pieces", 300, 300, min(120)), "  300 of 300 pieces (100 %), ready after 2 h 0 min");
        assert_eq!(line("rooms", 1, 3, min(2)), "  1 of 3 rooms (33 %), about 4 min left");
        assert_eq!(line("rooms", 0, 0, min(0)), "  0 of 0 rooms (0 %), ready after less than a minute");
    }

    #[test]
    fn the_quiet_interval_is_at_most_ten_seconds() {
        assert!(QUIET <= Duration::from_secs(10), "{QUIET:?}");
    }

    struct Shared(Arc<Mutex<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_quiet_pipe_hears_about_unfinished_work() {
        let out = Arc::new(Mutex::new(Vec::new()));
        let p = Progress::build("pieces", 10, Box::new(Shared(Arc::clone(&out))), false, Duration::from_millis(60));
        let text = || String::from_utf8(out.lock().unwrap().clone()).unwrap();
        let begun = Instant::now(); // a busy PC may let the other thread wait for long
        while text().lines().count() < 2 && begun.elapsed() < Duration::from_secs(30) { std::thread::sleep(Duration::from_millis(10)) }
        let text = text();
        assert!(text.contains("0 of 10 pieces"), "{text}");
        assert!(text.lines().count() >= 2, "the heartbeat did not speak again: {text}");
        drop(p);
    }

    #[test]
    fn any_number_of_threads_may_tell() {
        let p = Progress::new("pots", 64);
        std::thread::scope(|s| (0..4).for_each(|_| _ = s.spawn(|| (0..16).for_each(|_| p.one()))));
        assert_eq!(p.state.at.lock().unwrap().done, 64);
    }
}
