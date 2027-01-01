//! Laws about time that are asked in every step of whatever is played (`watch.h`), and pairs of games that must come to the same (docs/trial-run-laws.md).

use crate::playing::{Files, Input, Playing, Raw, CIRCLE, SELECT};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, CStr};
use std::sync::atomic::{AtomicUsize, Ordering};

#[repr(C)]
struct RawWatcher {
    _private: [u8; 0],
}
extern "C" {
    fn watch_new() -> *mut RawWatcher;
    fn watch_free(w: *mut RawWatcher);
    fn watch_step(w: *mut RawWatcher, p: *const Raw, seconds: f32, now: f32) -> c_int;
    fn watch_alarm(w: *const RawWatcher, i: c_int) -> *const c_char;
    fn watch_differs(a: *const Raw, b: *const Raw, skip: c_int, out: *mut c_char, size: c_int) -> c_int;
}
pub const START: u16 = 16384;

pub struct Watcher(*mut RawWatcher, i32);
impl Default for Watcher {
    fn default() -> Self {
        Watcher(unsafe { watch_new() }, 0)
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: from watch_new.
        unsafe { watch_free(self.0) }
    }
}
impl Watcher {
    /// After each picture: the laws that were broken for the first time in it.
    pub fn step(&mut self, p: &Playing, seconds: f32, now: f32) -> Vec<String> {
        let all = unsafe { watch_step(self.0, p.raw, seconds, now) };
        (std::mem::replace(&mut self.1, all)..all).map(|i| unsafe { CStr::from_ptr(watch_alarm(self.0, i)) }.to_string_lossy().into_owned()).collect()
    }
}

/// Every piece of the state in which two games differ, up to `most`.
#[must_use]
pub fn differs(a: &Playing, b: &Playing, most: i32) -> Vec<String> {
    let mut out = [0u8; 200];
    (0..most)
        .map_while(|i| {
            let n = unsafe { watch_differs(a.raw, b.raw, i, out.as_mut_ptr().cast(), 200) };
            (n > 0).then(|| CStr::from_bytes_until_nul(&out).unwrap().to_string_lossy().into_owned())
        })
        .collect()
}

/// `jobs` one after the other in three threads; the results in their order.
pub fn in_threads<T: Send>(jobs: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let work = || std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < jobs)).map(|i| (i, job(i))).collect::<Vec<_>>();
        let threads: Vec<_> = (0..3).map(|_| s.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, t)| t).collect()
}

/// A whole list, watched. The last line says how it ended.
#[must_use]
pub fn watched(files: &Files, list: &[u8], rate: f32, behind: bool) -> Vec<String> {
    let (mut p, mut w, mut out) = (Playing::new(files, list, None), Watcher::default(), vec![]);
    if behind {
        p.from_behind();
    }
    for i in 0..(3000.0 * rate) as usize {
        let s = match p.step(None, 1.0 / rate) {
            Ok(s) => s,
            Err(e) => {
                out.push(e);
                break;
            }
        };
        out.extend(w.step(&p, 1.0 / rate, i as f32 / rate));
        if s.failed != 0 || s.errand as usize == list.len() / 12 {
            break;
        }
    }
    let s = p.state();
    out.push(format!("{} of {} errands, digest {:08x}, {} deaths", s.errand, list.len() / 12, p.digest(), p.deaths()));
    out
}

/// C1 to C3: from up to `most` moments of a list, two games each that may not differ. How often what differed, by relation.
pub fn pairs(files: &Files, list: &[u8], most: usize) -> Result<BTreeMap<String, (usize, String)>, String> {
    const DT: f32 = 1.0 / 30.0;
    let (mut p, mut moments, mut last) = (Playing::new(files, list, None), vec![], 0);
    for i in 0..90_000 {
        let s = p.step(None, DT)?;
        if s.failed != 0 || s.errand as usize == list.len() / 12 {
            break;
        }
        if i >= last + 150 && s.page == 0 {
            if let Some(save) = p.save(0) {
                moments.push((i, save));
                last = i;
            }
        }
    }
    let every = moments.len().div_ceil(most).max(1);
    let moments: Vec<_> = moments.into_iter().step_by(every).collect();
    println!("{} moments, one of every {every}", moments.len());
    let none = Input::default();
    let press = |b| Input { held: b, pressed: b, ..none };
    let look = |x| Input { look: [x, 0.0], ..none };
    // What each of the two does; after it both stand still.
    let wait = |n: usize| vec![none; n];
    let page = |open: u16, close: u16| [vec![press(open)], wait(45), vec![press(close)]].concat();
    let ways: [(&str, usize, Vec<Input>, Vec<Input>, bool); 6] = [
        ("C1 pause", 300, wait(1), page(START, CIRCLE), false),
        ("C1 book", 300, wait(1), page(SELECT, CIRCLE), false),
        ("C2 loaded twice", 300, vec![], vec![], true),
        ("C3 looks round", 600, wait(20), vec![look(1.0); 20], false),
        ("C3 from behind", 600, wait(1), vec![press(crate::playing::R2)], false),
        ("C0 nothing", 300, vec![], vec![], false), // must never differ: the measure of the measure
    ];
    let found = in_threads(moments.len() * ways.len(), |job| -> Result<Vec<(String, String)>, String> {
        let ((at, save), (name, after, one, other, twice)) = (&moments[job / ways.len()], &ways[job % ways.len()]);
        let mut opened = false;
        let mut begin = |do_first: &[Input], twice: bool| -> Result<Playing, String> {
            let mut p = Playing::new(files, &[], None);
            p.take(save, 0);
            if twice {
                p.take(save, 0);
            }
            // Loading, and the page that may greet one.
            for _ in 0..5 {
                p.step(Some(&none), DT)?;
            }
            for i in do_first {
                p.step(Some(i), DT)?;
                opened |= p.state().page != 0;
            }
            Ok(p)
        };
        let (mut a, mut b) = (begin(one, false)?, begin(other, *twice)?);
        let mut out = vec![];
        // Corrected: where the story holds the book back, the button opens nothing and the time of its page passes in the world.
        if name.starts_with("C1") && !opened {
            return Ok(vec![(format!("{name}: does not open"), format!("picture {at}"))]);
        }
        for when in ["at once", "later"] {
            // Corrected: in the step in which a page closes no trigger is asked, so its script runs one step later, and knows how long it was.
            for d in differs(&a, &b, 40).into_iter().filter(|d| !d.starts_with("last_run") && !d.starts_with("passed")) {
                let kind = d.split(':').next().unwrap();
                let words: Vec<&str> = kind.split(' ').collect();
                out.push((format!("{name}, {when}: {} byte {}", words[0], words.last().unwrap()), format!("{d} (picture {at})")));
            }
            for _ in 0..*after {
                if when == "at once" {
                    a.step(Some(&none), DT)?;
                    b.step(Some(&none), DT)?;
                }
            }
        }
        if a.digest() != b.digest() {
            out.push((format!("{name}: DIGEST"), format!("picture {at}")));
        }
        Ok(out)
    });
    let mut sum: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for f in found {
        for (what, example) in f? {
            sum.entry(what).or_insert((0, example)).0 += 1;
        }
    }
    Ok(sum)
}
