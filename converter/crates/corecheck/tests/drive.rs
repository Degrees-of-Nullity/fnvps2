//! Whose turn it is at the disc (`runtime/core/reads.h`): four who read, one drive.
use corecheck as _;

#[repr(C)]
struct Reads([u8; 0]);
extern "C" {
    fn drive_new() -> *mut Reads;
    fn drive_free(q: *mut Reads);
    fn drive_ask(q: *mut Reads, who: i32, sector: u32, sectors: u32);
    fn drive_drop(q: *mut Reads, who: i32) -> bool;
    fn drive_pass(q: *mut Reads, seconds: f32);
    fn drive_next(q: *mut Reads, out: *mut u32) -> i32;
    fn drive_ended(q: *mut Reads, good: bool);
    fn drive_result(q: *mut Reads, who: i32) -> i32;
    fn drive_patience() -> f32;
    fn drive_quiet() -> f32;
}
const SPEECH: usize = 0;
const FILE: usize = 1;
const LAND: usize = 2;
const MUSIC: usize = 3;
const PICTURE: f32 = 1.0 / 29.97;

/// What each of the four waits for: the sectors that are still to come, and since when.
struct World { q: *mut Reads, left: [Option<(u32, u32)>; 4], since: [f32; 4], quiet: f32, calm: f32, now: Option<(usize, u32, u32, f32)>, turns: Vec<usize>, clock: f32 }
impl World {
    fn new() -> World { World { q: unsafe { drive_new() }, left: [None; 4], since: [0.0; 4], quiet: 0.0, calm: 0.0, now: None, turns: vec![], clock: 0.0 } }
    fn ask(&mut self, who: usize, sector: u32, sectors: u32) {
        assert!(self.left[who].is_none());
        unsafe { drive_ask(self.q, who as i32, sector, sectors) };
        self.left[who] = Some((sector, sectors));
        self.since[who] = self.clock;
    }
    /// One picture: the drive ends what is due and takes the next piece, three times in a picture as the game asks it.
    fn picture(&mut self) {
        unsafe { drive_pass(self.q, PICTURE) };
        self.quiet = if self.left[..LAND].iter().any(Option::is_some) { 0.0 } else { self.quiet + PICTURE };
        self.calm = if self.left[LAND].is_some() { 0.0 } else { self.calm + PICTURE };
        for _ in 0..3 {
            self.clock += PICTURE / 3.0;
            if let Some((who, sector, sectors, until)) = self.now {
                if self.clock < until { continue }
                unsafe { drive_ended(self.q, true) };
                self.now = None;
                let (at, left) = self.left[who].unwrap();
                assert_eq!(at, sector, "a piece that does not follow the last one of {who}");
                self.left[who] = (left > sectors).then(|| (at + sectors, left - sectors));
                assert_eq!(unsafe { drive_result(self.q, who as i32) }, i32::from(left == sectors));
            }
            let mut r = [0u32; 2];
            let who = unsafe { drive_next(self.q, r.as_mut_ptr()) };
            if who < 0 { continue }
            let who = who as usize;
            let wants = |k: usize| self.left[k].is_some();
            assert!(wants(who) && r[1] <= 64, "{who} is read for, and wants nothing, or too much");
            let quiet = unsafe { drive_quiet() };
            let pressing = wants(MUSIC) && self.quiet > quiet + PICTURE && self.clock - self.since[MUSIC] >= unsafe { drive_patience() } + 2.0 * PICTURE;
            match who {
                SPEECH => {}
                FILE => assert!(!wants(SPEECH)),
                LAND => assert!(!wants(SPEECH) && !wants(FILE) && !pressing, "the land goes before {:?}", self.left),
                _ => {
                    assert!(!wants(SPEECH) && !wants(FILE) && self.quiet > quiet - PICTURE, "music reads while somebody else wants the disc");
                    assert!(self.calm > quiet - PICTURE || self.clock - self.since[MUSIC] > unsafe { drive_patience() } - 2.0 * PICTURE, "music does not let the land go first");
                }
            }
            if self.turns.last() != Some(&who) { self.turns.push(who) }
            self.now = Some((who, r[0], r[1], self.clock + 0.06 + f32::from(r[1] as u16) / 1050.0));
        }
    }
}
impl Drop for World { fn drop(&mut self) { unsafe { drive_free(self.q) } } }

#[test]
fn nobody_goes_before_who_is_in_more_of_a_hurry() {
    let mut dice = 0x9e37_79b9_7f4a_7c15u64;
    let mut roll = move |n: u32| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice >> 33) as u32 % n };
    let mut w = World::new();
    let mut done = [0; 4];
    for _ in 0..200_000 {
        for (who, often, most) in [(SPEECH, 90, 40), (FILE, 200, 700), (LAND, 3, 64), (MUSIC, 150, 192)] {
            if w.left[who].is_none() && roll(often) == 0 { w.ask(who, roll(1 << 20), 1 + roll(most)); done[who] += 1 }
        }
        w.picture();
    }
    assert!(done.iter().all(|n| *n > 500), "{done:?}");
}

/// While one walks the land wants something at every moment; the music's piece still comes, whole and in one go, soon after its patience ends.
#[test]
fn music_does_not_starve_while_the_land_is_read() {
    let mut w = World::new();
    let (mut asked, mut longest) = (0.0, 0f32);
    for k in 0..30 * 600 {
        if w.left[LAND].is_none() { w.ask(LAND, k * 100, 64) }
        if w.left[MUSIC].is_none() {
            if k > 0 { longest = longest.max(w.clock - asked) }
            w.ask(MUSIC, k, 192);
            asked = w.clock;
        }
        w.picture();
    }
    assert!(longest < unsafe { drive_patience() } + 1.0, "{longest} s");
    // Once each time: the head goes there and comes back once.
    let goes = w.turns.iter().filter(|t| **t == MUSIC).count() as f32;
    assert!((goes - w.clock / longest).abs() < 0.1 * goes, "{goes} times in {} s", w.clock);
}

/// Whoever is read for keeps the piece that is on its way, and nothing of another is dropped with it.
#[test]
fn to_drop_one_leaves_the_others() {
    let mut w = World::new();
    w.ask(LAND, 0, 200);
    w.picture();
    w.ask(FILE, 5000, 64);
    assert!(unsafe { drive_drop(w.q, FILE as i32) }, "nothing of it was on its way");
    w.left[FILE] = None;
    for _ in 0..40 { w.picture() }
    assert_eq!((w.left[LAND], w.turns.as_slice()), (None, [LAND].as_slice()));
    w.ask(LAND, 0, 200);
    w.picture();
    assert!(!unsafe { drive_drop(w.q, LAND as i32) }, "a piece was on its way");
}
