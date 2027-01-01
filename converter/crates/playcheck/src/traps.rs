//! From wherever the player can get to in a place, can they get to one of its doors again? (docs/invariants.md, 9.40)
//!
//! The places where one can stand are found with the engine's own legs, from the doors on: from each, a stretch on foot in eight directions, and a jump where the way
//! is blocked. Places are told apart by cells of `CELL`; of each cell only the first place is gone on from, so each way that is found is one that the engine walks. What
//! has no way back that was found is then tried at length, by chance.

use crate::playing::{Files, Playing, Raw};
use crate::trips::{trips_enter, ways_in};
use std::collections::HashMap;
use std::ffi::c_int;

extern "C" {
    fn traps_go(p: *mut Raw, from: *const f32, yaw: f32, jumps: c_int, seconds: f32, to: *mut f32) -> c_int;
}
type V = [f32; 3];
const CELL: f32 = 50.0;
/// Two cells and a half at the player's speed.
const STRETCH: f32 = 0.55;
const FAR: f32 = 230.0 * STRETCH;
const WAYS: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct Trap {
    /// How many cells it has, one of them, and one from which one gets into it.
    pub cells: usize,
    pub at: V,
    pub from: V,
}
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub doors: usize,
    pub cells: usize,
    /// One spot in each of them, where the player came to stand.
    pub spots: Vec<V>,
    /// Cells without a way back before they were tried at length.
    pub doubtful: usize,
    pub traps: Vec<Trap>,
    /// From here one falls out of the world.
    pub falls: Vec<V>,
    /// Cells at the end of the disc's land.
    pub edge: usize,
    /// The deepest fall, where it begins, and from how many cells one can fall so deep that it hurts.
    pub deepest: (f32, V),
    pub hurt: usize,
}

fn key(at: &V, shift: f32) -> [i32; 3] {
    at.map(|v| ((v + shift) / CELL).floor() as i32)
}
fn flat(a: &V, b: &V) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// The setting of falls in the game: from here on they hurt (21.22). Less by a jump, which is tried only where the way is blocked.
const HURTS: f32 = 600.0 - 62.0;
fn go(p: &Playing, from: &V, yaw: f32, jumps: bool, seconds: f32) -> Result<V, c_int> {
    falls(p, from, yaw, jumps, seconds).map(|t| t.0)
}
/// Where one comes to, and how deep one fell on the way.
fn falls(p: &Playing, from: &V, yaw: f32, jumps: bool, seconds: f32) -> Result<(V, f32), c_int> {
    let mut to = [0.0; 4];
    // SAFETY: `raw` is from playing_new and lives as long as `p`, which only this thread has; the places have three numbers and four.
    match unsafe { traps_go(p.raw, from.as_ptr(), yaw, c_int::from(jumps), seconds, to.as_mut_ptr()) } {
        0 => Ok(([to[0], to[1], to[2]], to[3])),
        how => Err(how),
    }
}
fn random(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

/// A game that one thread has after another.
struct Mine<'a>(Playing<'a>);
// SAFETY: the engine keeps nothing of a thread; what all games share is used behind a lock (shim_traps.cpp). The files are only read.
unsafe impl Send for Mine<'_> {}

/// In as many threads, each with a game of its own in this room: what `f` says of each of them, in their order.
fn each<T: Sync, R: Send>(games: &mut [Mine], of: &[T], f: impl Fn(&Playing, &T) -> R + Sync) -> Vec<R> {
    let part = of.len().div_ceil(games.len()).max(1);
    std::thread::scope(|s| {
        let hands: Vec<_> = games.iter_mut().zip(of.chunks(part)).map(|(p, some)| { let f = &f; s.spawn(move || { let p: &mut Mine = p; some.iter().map(|t| f(&p.0, t)).collect::<Vec<_>>() }) }).collect();
        hands.into_iter().flat_map(|h| h.join().expect("a walker")).collect()
    })
}

/// `reach`: no farther than that from the first door. `shift`, up to `CELL`: other cells, so that other places are tried in them.
#[must_use]
pub fn traps(files: &Files, room: usize, reach: f32, shift: f32, threads: usize) -> Found {
    let mut games: Vec<Mine> = (0..threads).map(|_| Mine(Playing::new(files, &[], None))).collect();
    let doors = ways_in(&games[0].0, room);
    let mut found = Found { doors: doors.len(), ..Default::default() };
    let Some(first) = doors.first().map(|d| d.at) else { return found };
    for p in &games {
        // SAFETY: as above.
        if unsafe { trips_enter(p.0.raw, room as c_int, first.as_ptr()) } == 0 { return found }
    }
    let (mut cells, mut known, mut ways): (Vec<V>, HashMap<[i32; 3], u32>, Vec<(u32, u32)>) = Default::default();
    let mut see = |at: V, cells: &mut Vec<V>| *known.entry(key(&at, shift)).or_insert_with(|| { cells.push(at); cells.len() as u32 - 1 });
    for d in &doors {
        if let Ok(at) = go(&games[0].0, &d.at, 0.0, false, 0.0) {
            if flat(&at, &first) <= reach { see(at, &mut cells); }
        }
    }
    let homes = cells.len();
    let mut next = 0;
    while next < cells.len() {
        // By the piece of the land that they lie in, so that few are exchanged.
        let mut now: Vec<(u32, V)> = (next as u32..).zip(cells[next..].iter().copied()).collect();
        next = cells.len();
        now.sort_by_key(|(_, at)| ((at[0] / 4096.0).floor() as i32, (at[1] / 4096.0).floor() as i32));
        let went = each(&mut games, &now, |p, (_, at)| {
            let (mut to, mut out, mut ends, mut deep) = (vec![], false, false, 0.0f32);
            for i in 0..WAYS {
                let yaw = i as f32 * std::f32::consts::TAU / WAYS as f32;
                for jumps in [false, true] {
                    match falls(p, at, yaw, jumps, STRETCH) {
                        Ok((there, by)) => {
                            deep = deep.max(by);
                            to.push(there);
                            if !jumps && flat(&there, at) > FAR * 0.8 { break }
                        }
                        Err(how) => { out |= how == 2; ends |= how == 1; break }
                    }
                }
            }
            (to, out, ends, deep)
        });
        for ((from, at), (to, out, ends, deep)) in now.iter().zip(went) {
            if out { found.falls.push(*at) }
            found.hurt += usize::from(deep > HURTS);
            if deep > found.deepest.0 { found.deepest = (deep, *at) }
            found.edge += usize::from(ends);
            for there in to.into_iter().filter(|t| flat(t, &first) <= reach) {
                ways.push((*from, see(there, &mut cells)));
            }
        }
    }
    found.cells = cells.len();
    // Who comes near the end of what is looked at might come back from beyond it.
    let near_end: Vec<u32> = (0..cells.len() as u32).filter(|&i| flat(&cells[i as usize], &first) > reach - 2.0 * FAR).collect();
    let mut round = 0;
    let lost = loop {
        let mut back: Vec<Vec<u32>> = vec![vec![]; cells.len()];
        for (from, to) in &ways { back[*to as usize].push(*from) }
        let mut home = vec![false; cells.len()];
        let mut todo: Vec<u32> = (0..homes as u32).chain(near_end.iter().copied()).collect();
        todo.iter().for_each(|&i| home[i as usize] = true);
        while let Some(i) = todo.pop() {
            for &j in &back[i as usize] {
                if !std::mem::replace(&mut home[j as usize], true) { todo.push(j) }
            }
        }
        let lost: Vec<u32> = (0..cells.len() as u32).filter(|&i| !home[i as usize]).collect();
        if round == 0 { found.doubtful = lost.len() }
        round += 1;
        if lost.is_empty() || round > 6 { break lost }
        let out = each(&mut games, &lost, |p, &i| {
            let mut seed = 0x9E37_79B9_7F4A_7C15 ^ (u64::from(i) << 20 | round);
            for _ in 0..12 {
                let mut at = cells[i as usize];
                for _ in 0..12 {
                    let (yaw, jumps, seconds) = (random(&mut seed) * std::f32::consts::TAU, random(&mut seed) < 0.6, 0.1 + random(&mut seed) * 1.2);
                    let Ok(there) = go(p, &at, yaw, jumps, seconds) else { break };
                    at = there;
                    if let Some(&to) = known.get(&key(&at, shift)).filter(|&&to| home[to as usize]) { return Some((i, to)) }
                }
            }
            None
        });
        let before = ways.len();
        ways.extend(out.into_iter().flatten());
        if ways.len() == before && round > 2 { break lost }
    };
    // Those with a way between them are one trap.
    let mut of: HashMap<u32, u32> = lost.iter().map(|&i| (i, i)).collect();
    fn root(of: &HashMap<u32, u32>, mut i: u32) -> u32 {
        while of[&i] != i { i = of[&i] }
        i
    }
    for (a, b) in &ways {
        if of.contains_key(a) && of.contains_key(b) {
            let (a, b) = (root(&of, *a), root(&of, *b));
            of.insert(a.max(b), a.min(b));
        }
    }
    let mut all: HashMap<u32, Trap> = HashMap::new();
    for &i in &lost {
        let t = all.entry(root(&of, i)).or_insert_with(|| Trap { at: cells[i as usize], ..Default::default() });
        t.cells += 1;
    }
    for (a, b) in &ways {
        if !of.contains_key(a) && of.contains_key(b) { all.get_mut(&root(&of, *b)).expect("it has a root").from = cells[*a as usize] }
    }
    found.traps = all.into_values().collect();
    found.spots = cells;
    found.traps.sort_by(|a, b| b.cells.cmp(&a.cells).then(a.at[0].total_cmp(&b.at[0])));
    found
}
