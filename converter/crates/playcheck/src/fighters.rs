//! How those who fight do it: F1 to F8 of docs/fighters.md, measured in every picture (`fighters.h`).

use crate::playing::{Files, Input, Playing, Raw};
use crate::watch::in_threads;
use std::ffi::{c_char, c_int, CStr};

#[repr(C)]
struct RawFighters {
    _private: [u8; 0],
}
/// Seconds, shots or people that were bad, of all of them; and the longest or farthest: who, when, where.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Row {
    pub bad: f32,
    pub all: f32,
    pub worst: f32,
    pub who: u32,
    pub when: f32,
    pub at: [f32; 3],
}
extern "C" {
    fn fighters_new() -> *mut RawFighters;
    fn fighters_free(f: *mut RawFighters);
    fn fighters_comes(f: *mut RawFighters, p: *const Raw, id: u32);
    fn fighters_step(f: *mut RawFighters, p: *mut Raw, seconds: f32);
    fn fighters_end(f: *mut RawFighters, p: *const Raw);
    fn fighters_rows(f: *const RawFighters, p: *const Raw, out: *mut Row, rays: *mut u32);
    fn fighters_chance(p: *mut Raw, seed: u32);
    fn fighters_armed(f: *const RawFighters, p: *const Raw, n: c_int, kind: *mut c_int, range: *mut c_int) -> u32;
    fn fighters_line(f: *const RawFighters, p: *const Raw, n: c_int, out: *mut c_char, size: c_int) -> c_int;
    fn fighters_near(f: *const RawFighters, p: *mut Raw) -> bool;
    fn fighters_before(f: *const RawFighters, p: *mut Raw, far: f32) -> c_int;
}

pub const WHATS: usize = 11;
pub const IDLE: usize = 0;
pub const LATE: usize = 1;
pub const OPEN: usize = 2;
pub const NEAR_ANY: usize = 3;
pub const NEAR_ONE: usize = 4;
pub const FRIEND: usize = 5;
pub const WALL: usize = 6;
pub const HITS: usize = 7;
pub const AGAINST: usize = 8;
pub const BEHIND: usize = 9;
pub const NO_GROUND: usize = 10;
const NAMES: [(&str, &str, &str); WHATS] = [
    ("F1", "seconds of doing nothing, from the 4th on", "s"),
    ("F2", "sights of the enemy within reach without a shot in 2 s", "s"),
    ("F3", "seconds with a gun, standing in the open", "s"),
    ("F4", "seconds in which any two of a side are within 100", "s"),
    ("F4 each", "seconds of each with one of their side within 100", "s"),
    ("F5 friend", "shots with a friend in the way", "units"),
    ("F5 wall", "shots with a wall in the way", "units"),
    ("F6", "shots at the player that hit", "units"),
    ("F7", "seconds of walking against something, longer than 1", "s"),
    ("F8", "people who never shot or struck though they fought for 10 s", "s"),
    ("no ground", "seconds of standing where no ground is loaded", "s"),
];
/// Rows of the townspeople, then of who comes; rays of everybody, the most in one picture, pictures.
pub type Seen = ([[Row; WHATS]; 2], [u32; 3]);

pub struct Fighters(*mut RawFighters);
impl Drop for Fighters {
    fn drop(&mut self) {
        // SAFETY: from fighters_new.
        unsafe { fighters_free(self.0) }
    }
}
// Below: `raw` is from playing_new and lives as long as `p`.
impl Fighters {
    /// `those`: the numbers of the people who come, everybody else is of the town.
    #[must_use]
    pub fn new(p: &Playing, those: &[u32]) -> Fighters {
        let f = Fighters(unsafe { fighters_new() });
        those.iter().for_each(|id| unsafe { fighters_comes(f.0, p.raw, *id) });
        f
    }
    /// After each picture.
    pub fn step(&mut self, p: &mut Playing, seconds: f32) {
        unsafe { fighters_step(self.0, p.raw, seconds) }
    }
    pub fn end(&mut self, p: &Playing) -> Seen {
        let mut out = Seen::default();
        unsafe {
            fighters_end(self.0, p.raw);
            fighters_rows(self.0, p.raw, out.0.as_mut_ptr().cast(), out.1.as_mut_ptr());
        }
        out
    }
}

const DT: f32 = 1.0 / 30.0;
const KILL: u32 = 8;
const STAGE: u32 = 3;

/// One run of the fight.
struct Run {
    seen: Seen,
    seconds: f32,
    deaths: u32,
    lost: i32,
    won: bool,
    digest: u32,
    arms: Vec<[u32; 3]>,
}

/// Everybody who is here, a line each.
fn lines(f: &Fighters, p: &Playing) -> Vec<String> {
    let mut out = [0u8; 300];
    (0..).map_while(|n| (unsafe { fighters_line(f.0, p.raw, n, out.as_mut_ptr().cast(), 300) } > 0).then(|| CStr::from_bytes_until_nul(&out).unwrap().to_string_lossy().into_owned())).collect()
}

/// The last fight of a list: the errands from when it begins to when all of them are dead.
pub(crate) struct Fight {
    pub first: usize,
    pub last: usize,
    /// The last moment before it in which one can save, and its errand.
    pub at: usize,
    pub save: Vec<u8>,
    pub those: Vec<u32>,
}
impl Fight {
    pub fn of(files: &Files, list: &[u8]) -> Result<Fight, String> {
        let errand = |i: usize| -> (u32, u32) { (u32::from_le_bytes(list[i * 12..][..4].try_into().unwrap()), u32::from_le_bytes(list[i * 12 + 4..][..4].try_into().unwrap())) };
        let count = list.len() / 12;
        let last = (0..count).rev().find(|i| errand(*i).0 == KILL).ok_or("nobody is to be killed in this list")?;
        let kills = (0..=last).rev().take_while(|i| errand(*i).0 == KILL).last().unwrap();
        let those: Vec<u32> = (kills..=last).map(|i| errand(i).1).collect();
        let first = (0..kills).rev().find(|i| errand(*i).0 == STAGE).map_or(kills, |i| i + 1); // it begins with this stage
        // The last moment before the fight in which one can save.
        let (mut p, mut moment) = (Playing::new(files, list, None), None);
        loop {
            let s = p.step(None, DT)?;
            if s.failed != 0 {
                return Err(format!("errand {} was not done", s.errand));
            }
            if s.errand as usize >= first {
                break;
            }
            if let Some(save) = p.save(0) {
                moment = Some((s.errand as usize, save));
            }
        }
        let (at, save) = moment.ok_or("no moment to save in")?;
        Ok(Fight { first, last, at, save, those })
    }
    /// A game that goes on from there, with other chance.
    pub fn begin<'a>(&self, files: &'a Files, list: &[u8], seed: usize) -> Playing<'a> {
        let mut p = Playing::new(files, &list[self.at * 12..], None);
        p.take(&self.save, 0);
        unsafe { fighters_chance(p.raw, seed as u32 + 1) };
        p
    }
}

/// Goes to the last fight of the list once, and from there on plays it `runs` times with other chance. `trace`: everybody in each second of this run.
pub fn fighters(files: &Files, list: &[u8], runs: usize, trace: Option<usize>) -> Result<(), String> {
    let fight = Fight::of(files, list)?;
    let (first, last, at, those) = (fight.first, fight.last, fight.at, &fight.those);
    println!("the fight: errands {first} to {last}, against {}; each run begins at errand {at}", those.iter().map(|t| format!("{t:08x}")).collect::<Vec<_>>().join(" "));
    let begin = |seed: usize| fight.begin(files, list, seed);
    let all = in_threads(runs, |i| -> Result<Run, String> {
        let mut p = begin(i);
        let mut f = Fighters::new(&p, those);
        let (mut seconds, mut dead, mut arms) = (0.0, 0, vec![[0; 3]; those.len()]);
        for _ in 0..(900.0 / DT) as usize {
            let s = p.step(None, DT)?;
            let now = at + s.errand as usize;
            if s.failed != 0 || now > last {
                break;
            }
            if now >= first {
                if seconds == 0.0 {
                    dead = p.dead();
                }
                f.step(&mut p, DT);
                for (n, a) in arms.iter_mut().enumerate().filter(|a| a.1[0] == 0) {
                    let (mut kind, mut range) = (0, 0);
                    *a = [unsafe { fighters_armed(f.0, p.raw, n as c_int, &mut kind, &mut range) }, kind as u32, range as u32];
                }
                if trace == Some(i) && (seconds + DT) as i32 > seconds as i32 {
                    println!("{seconds:.0} s, the player at {:.0?} with {:.0}, errand {now}", s.feet, p.fight().health);
                    lines(&f, &p).iter().for_each(|l| println!("    {l}"));
                }
                seconds += DT;
            }
        }
        let won = at + p.state().errand as usize > last;
        Ok(Run { seen: f.end(&p), seconds, deaths: p.deaths(), lost: p.dead() - dead - those.len() as i32, won, digest: p.digest(), arms })
    });
    let all = all.into_iter().collect::<Result<Vec<_>, _>>()?;
    table(&all.iter().map(|r| r.seen).collect::<Vec<_>>()).iter().for_each(|l| println!("{l}"));
    let middle = |of: &dyn Fn(&Run) -> f32| all.iter().map(of).sum::<f32>() / all.len() as f32;
    println!("{} runs, {} won, {:.0} s in the middle ({:.0} to {:.0}); the player died {} times, in {} runs; {:.1} of the town died in each", all.len(), all.iter().filter(|r| r.won).count(), middle(&|r| r.seconds), all.iter().map(|r| r.seconds).fold(f32::MAX, f32::min), all.iter().map(|r| r.seconds).fold(0.0, f32::max), all.iter().map(|r| r.deaths).sum::<u32>(), all.iter().filter(|r| r.deaths > 0).count(), middle(&|r| r.lost as f32));
    println!("rays of all fighters and of the player's shots: {:.2} a picture, {} at most", all.iter().map(|r| r.seen.1[0] as f32).sum::<f32>() / all.iter().map(|r| r.seen.1[2] as f32).sum::<f32>(), all.iter().map(|r| r.seen.1[1]).max().unwrap_or(0));
    let mut digests: Vec<u32> = all.iter().map(|r| r.digest).collect();
    digests.sort_unstable();
    digests.dedup();
    println!("{} different ends", digests.len());
    those.iter().zip(&all[0].arms).for_each(|(t, a)| println!("{t:08x} fights with {:08x}, kind {}, range {}", a[0], a[1], a[2]));
    // Who stands still before all of them.
    let stands = in_threads(runs, |i| -> Result<(f32, i32), String> {
        let mut p = begin(i);
        let f = Fighters::new(&p, those);
        while !(at + p.state().errand as usize >= first && unsafe { fighters_near(f.0, p.raw) }) {
            p.step(None, DT)?;
        }
        for _ in 0..3 {
            p.step(Some(&Input::default()), DT)?;
        }
        let see = unsafe { fighters_before(f.0, p.raw, 600.0) };
        let mut seconds = 0.0;
        while seconds < 60.0 && p.fight().health > 0.0 {
            p.step(Some(&Input::default()), DT)?;
            seconds += DT;
        }
        Ok((seconds, see))
    });
    let mut stands = stands.into_iter().collect::<Result<Vec<_>, _>>()?;
    stands.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("F6, who stands still 600 before them, seen by {} to {} at first, lives {:.1} s in the middle, {:.1} to {:.1}", stands.iter().map(|s| s.1).min().unwrap_or(0), stands.iter().map(|s| s.1).max().unwrap_or(0), stands[stands.len() / 2].0, stands[0].0, stands[stands.len() - 1].0);
    Ok(())
}

/// F1 to F8 of many runs in one table.
#[must_use]
pub fn table(all: &[Seen]) -> Vec<String> {
    let mut out = vec!["| | What | Townspeople | Those who come | The worst of these |".to_string(), "|---|---|---|---|---|".to_string()];
    for (i, (name, what, unit)) in NAMES.iter().enumerate() {
        let sum = |side: usize| {
            let (bad, of) = all.iter().fold((0.0, 0.0), |s, r| (s.0 + r.0[side][i].bad, s.1 + r.0[side][i].all));
            format!("{bad:.0} of {of:.0}, {:.1}%", 100.0 * bad / f32::max(of, 1e-9))
        };
        let (run, worst) = all.iter().enumerate().map(|(n, r)| (n, r.0[1][i])).max_by(|a, b| a.1.worst.total_cmp(&b.1.worst)).unwrap();
        let example = if worst.who == 0 { "none".to_string() } else { format!("{:.1} {unit}: {:08x} at {:.0} {:.0} {:.0}, second {:.0} of run {run}", worst.worst, worst.who, worst.at[0], worst.at[1], worst.at[2], worst.when) };
        out.push(format!("| {name} | {what} | {} | {} | {example} |", sum(0), sum(1)));
    }
    out
}
