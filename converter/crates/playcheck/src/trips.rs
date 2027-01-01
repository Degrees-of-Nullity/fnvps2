//! Who gets where: in each room a walker goes from where people stand and doors arrive to everything that anybody may want to go to.

use crate::playing::{Files, Playing, Raw};
use std::ffi::c_int;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    id: u32,
    kind: i32,
    count: i32,
    room: i32,
    visible: i32,
    leads: i32,
    at: [f32; 3],
    half: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Trip {
    /// 0 arrived, 1 stuck (the engine would put them there: `helped`), 2 not within the time, 3 the room has no floor there, 4 the map has no way.
    pub how: i32,
    pub seconds: f32,
    pub length: f32,
    pub end: [f32; 3],
}
extern "C" {
    fn trips_placed(p: *const Raw, i: c_int, out: *mut Standing) -> c_int;
    fn trips_plan(p: *const Raw, i: c_int, placed: *mut c_int) -> c_int;
    pub(crate) fn trips_enter(p: *mut Raw, room: c_int, at: *const f32) -> c_int;
    fn trips_go(p: *mut Raw, from: *const f32, to: *const f32, within: f32, most: f32, out: *mut Trip);
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// Of what is placed there; for a way in, of the door that leads here.
    pub id: u32,
    pub at: [f32; 3],
    /// How near is there.
    pub within: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Tour {
    pub starts: Vec<Spot>,
    pub goals: Vec<Spot>,
    /// Which start, which goal, how it went.
    pub trips: Vec<(usize, usize, Trip)>,
}
impl Tour {
    #[must_use]
    pub fn count(&self, how: i32) -> usize {
        self.trips.iter().filter(|t| t.2.how == how).count()
    }
}

const PERSON: i32 = 1;
const DOOR: i32 = 4;
const SEAT: i32 = 8;

fn all_placed(p: &Playing) -> Vec<Standing> {
    // SAFETY, here and below: `raw` is from playing_new and lives as long as `p`; what is written to has the shape that the shim knows.
    (0..).map_while(|i| { let mut s = Standing::default(); (unsafe { trips_placed(p.raw, i, &mut s) } != 0).then_some(s) }).collect()
}
fn new(of: &[Spot], at: [f32; 3]) -> bool {
    of.iter().all(|s| (0..3).any(|k| (s.at[k] - at[k]).abs() > 1.0))
}
fn doors_to(placed: &[Standing], room: usize) -> Vec<Spot> {
    let mut found = vec![];
    for s in placed.iter().filter(|s| s.kind == DOOR && s.leads == room as i32 && s.room != s.leads) {
        if new(&found, s.half) { found.push(Spot { id: s.id, at: s.half, within: 0.0 }) }
    }
    found
}
/// Where one arrives in this room through a door from another one.
#[must_use]
pub fn ways_in(p: &Playing, room: usize) -> Vec<Spot> {
    doors_to(&all_placed(p), room)
}

/// All trips of a room, or every `n`th when there are more than `most`. Nobody walks longer than `seconds`.
#[must_use]
pub fn tour(files: &Files, room: usize, most: usize, seconds: f32, threads: usize) -> Tour {
    let mut t = Tour::default();
    let p = Playing::new(files, &[], None);
    let placed = all_placed(&p);
    let plans = (0..).map_while(|i| { let mut to = -1; (unsafe { trips_plan(p.raw, i, &mut to) } != 0).then_some(to) }).filter_map(|to| usize::try_from(to).ok());
    let here = |s: &&Standing| s.room == room as i32;
    t.starts = doors_to(&placed, room);
    let ways_in = t.starts.len();
    for s in placed.iter().filter(here).filter(|s| s.kind == PERSON && s.at != [0.0; 3]) {
        if new(&t.starts, s.at) { t.starts.push(Spot { id: s.id, at: s.at, within: 0.0 }) }
    }
    let seat = |s: &Standing| s.kind == SEAT && s.count > 0;
    let wanted = plans.map(|i| &placed[i]).chain(placed.iter().filter(|s| seat(s) || (s.kind == DOOR && s.leads >= 0)));
    for s in wanted.filter(here).filter(|s| s.visible != 0) {
        let within = if seat(s) { 70.0 } else if s.kind == DOOR { 60.0 } else if s.kind == PERSON { 105.0 } else { 22.0 };
        if new(&t.goals, s.at) { t.goals.push(Spot { id: s.id, at: s.at, within }) }
    }
    if t.starts.is_empty() || t.goals.is_empty() { return t }
    let from = t.starts[if ways_in > 0 { 0 } else { t.starts.len() - 1 }].at;
    let all: Vec<(usize, usize)> = (0..t.starts.len()).flat_map(|a| (0..t.goals.len()).map(move |b| (a, b))).collect();
    let pairs: Vec<(usize, usize)> = all.iter().copied().step_by(all.len().div_ceil(most)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let entering = std::sync::Mutex::new(());
    let one = || {
        let mut done = vec![];
        let p = {
            let _one = entering.lock(); // the engine sorts what is here in memory of its own
            let p = Playing::new(files, &[], None);
            if unsafe { trips_enter(p.raw, room as c_int, from.as_ptr()) } == 0 { return done }
            p
        };
        // By goals, so that a way that was measured serves many.
        while let Some(&(a, b)) = pairs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let mut trip = Trip::default();
            unsafe { trips_go(p.raw, t.starts[a].at.as_ptr(), t.goals[b].at.as_ptr(), t.goals[b].within, seconds, &mut trip) };
            done.push((a, b, trip));
        }
        done
    };
    let mut trips: Vec<_> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..threads).map(|_| s.spawn(one)).collect();
        hands.into_iter().flat_map(|h| h.join().expect("a walker")).collect()
    });
    trips.sort_by_key(|t| (t.0, t.1));
    t.trips = trips;
    t
}

/// One trip in a game that goes on afterwards: from where the player enters the room to a point.
#[must_use]
pub fn trip(p: &mut Playing, room: usize, from: [f32; 3], to: [f32; 3], within: f32) -> Trip {
    let mut trip = Trip::default();
    // SAFETY: as above.
    unsafe {
        assert!(trips_enter(p.raw, room as c_int, from.as_ptr()) != 0, "no room {room}");
        trips_go(p.raw, from.as_ptr(), to.as_ptr(), within, 60.0, &mut trip);
    }
    trip
}

/// A line of the table: starts, goals, trips, arrived, stuck, too late, seconds and way for each that arrived, and how much longer than straight.
#[must_use]
pub fn line(t: &Tour) -> String {
    let there: Vec<_> = t.trips.iter().filter(|t| t.2.how == 0).collect();
    let n = there.len().max(1) as f32;
    let straight: f32 = there.iter().map(|&&(a, b, _)| (0..2).map(|k| (t.starts[a].at[k] - t.goals[b].at[k]).powi(2)).sum::<f32>().sqrt()).sum();
    let (seconds, length) = there.iter().fold((0.0, 0.0), |s, t| (s.0 + t.2.seconds, s.1 + t.2.length));
    format!("{:>6} {:>5} {:>6} {:>7} {:>5} {:>4} {:>5} {:>5} {:>6.1} {:>6.0} {:>5.2}", t.starts.len(), t.goals.len(), t.trips.len(), t.count(0), t.count(1), t.count(2), t.count(4), t.count(3), seconds / n, length / n, length / straight.max(1.0))
}
pub const HEAD: &str = "room starts goals  trips arrived stuck late noway empty seconds length  longer";
