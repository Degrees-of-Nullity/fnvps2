//! Music behind everything else (docs/invariants.md, 14.12 to 14.17): the engine's speech, music and files at one disc, and the order that
//! the console sends, carried out by an SPU2 made of code that follows the marks in its memory and nothing else.

use corecheck as _; // links the C++
use std::collections::BTreeSet;
use std::ffi::{c_char, c_int, CStr};

const SECTOR: usize = 2048;
const PIECE: usize = 32768;
const VOICES: usize = 21;
/// The rings of speech and of music, in bytes of the SPU2.
const RINGS: [std::ops::Range<usize>; 2] = [0x188000..0x190000, 0x190000..0x1a0000];
const RATE: u32 = 24000;
const NONE: u16 = 0xffff;
const P: f64 = 1.0 / 30.0;
const TOP: f64 = 16383.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spot {
    at: [f32; 3],
    reach: f32,
    middle: f32,
    inner: f32,
    place: u16,
    zero: u16,
    sets: u16,
    set: u16,
    fights: u16,
    fight: u16,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Set {
    tune: [u16; 3],
    fade: u8,
    fights: u8,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tune {
    first: u32,
    sectors: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Read {
    sector: u32,
    sectors: u32,
    to: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shot {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    address: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stream {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    start: u32,
    stop: u32,
}
#[repr(C, align(64))]
#[derive(Clone)]
struct Order {
    start: u32,
    stop: u32,
    voice: [Shot; VOICES],
    stream: [Stream; 2],
    to: u32,
    bytes: u32,
    zero: [u32; 5],
    data: [u8; 4096],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Facts {
    tune: i32,
    layer: i32,
    set: i32,
    starved: i32,
    starvings: i32,
    fade_starvings: i32,
    known: i32,
    speaks: i32,
    read: u32,
    sent: u32,
    heard: u32,
    held: u32,
    lost: u32,
    failed: u32,
    level: f32,
    spoken: f32,
    quiet: f32,
}
enum Raw {}
extern "C" {
    fn desk_new(spots: *const Spot, n: u32, sets: *const Set, n: u32, tunes: *const Tune, n: u32) -> *mut Raw;
    fn desk_end(d: *mut Raw) -> bool;
    fn desk_check(d: *const Raw, bytes: u32, from: u32, sectors: u32) -> *const c_char;
    fn desk_say(d: *mut Raw, number: u32, sector: u32, sectors: u32);
    fn desk_file(d: *mut Raw, sector: u32, sectors: u32, to: *mut u8);
    fn desk_file_result(d: *mut Raw) -> c_int;
    fn desk_here(d: *mut Raw, place: c_int, at: *const f32, fight: bool, loud: f32, seconds: f32) -> c_int;
    fn desk_turn(d: *mut Raw, seconds: f32);
    fn desk_next(d: *mut Raw, r: *mut Read) -> c_int;
    fn desk_ended(d: *mut Raw, good: bool);
    fn desk_order(d: *mut Raw, effects: f32, o: *mut Order);
    fn desk_answer(d: *mut Raw, speech: u32, music: u32, since: f32);
    fn desk_sound(d: *mut Raw);
    fn desk_facts(d: *const Raw, f: *mut Facts);
    fn desk_after_film(d: *mut Raw);
}

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn unit(&mut self) -> f64 {
        f64::from(self.next() >> 8) / 16_777_216.0
    }
    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }
}

/// The lists, and a disc with clips in it: music, then a line for each of three lengths. Every block is another one, and every mark is wrong.
#[derive(Clone)]
struct Disc {
    spots: Vec<Spot>,
    sets: Vec<Set>,
    tunes: Vec<Tune>,
    lines: Vec<Tune>,
    bytes: Vec<u8>,
}
fn disc(spots: Vec<Spot>, sets: Vec<Set>, pieces: &[usize]) -> Disc {
    let mut random = Random(77);
    let mut d = Disc { spots, sets, tunes: vec![], lines: vec![], bytes: vec![0; SECTOR] };
    for (i, long) in pieces.iter().map(|n| n * PIECE).chain([9 * 4096 + 160, 50_000, 160_000]).enumerate() {
        let music = i < pieces.len();
        let first = (d.bytes.len() / SECTOR) as u32;
        let number = if music { i } else { i - pieces.len() } as u32;
        d.bytes.extend([number, (long / 16 * 28) as u32, long as u32, if music { RATE } else { 16000 }].iter().flat_map(|v| v.to_le_bytes()));
        d.bytes.extend((0..long).map(|_| random.next() as u8));
        d.bytes.resize(d.bytes.len().next_multiple_of(SECTOR), 0);
        let t = Tune { first, sectors: (d.bytes.len() / SECTOR) as u32 - first };
        if music { d.tunes.push(t) } else { d.lines.push(t) }
    }
    d
}
/// What must be heard of a clip, without the marks.
fn blocks(d: &Disc, t: &Tune) -> Vec<u8> {
    let c = &d.bytes[t.first as usize * SECTOR..];
    let mut b = c[16..16 + u32::from_le_bytes(c[8..12].try_into().unwrap()) as usize].to_vec();
    b.iter_mut().skip(1).step_by(16).for_each(|m| *m = 0);
    b
}

#[derive(Default)]
struct Voice {
    on: bool,
    pitch: f64,
    phase: f64,
    next: usize,
    again: usize,
    /// The blocks that were begun since each start.
    played: Vec<Vec<u8>>,
}
impl Voice {
    fn run(&mut self, memory: &[u8], ring: &std::ops::Range<usize>, seconds: f64) {
        self.phase += seconds * self.pitch * 48000.0 / 4096.0 / 28.0;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            if !self.on {
                continue;
            }
            assert!(self.next + 16 <= ring.len(), "a voice leaves its ring");
            let b = &memory[ring.start + self.next..][..16];
            let heard = self.played.last_mut().unwrap();
            heard.extend([b[0], 0]);
            heard.extend(&b[2..]);
            if b[1] & 4 != 0 {
                self.again = self.next;
            }
            self.next += 16;
            if b[1] & 1 != 0 {
                self.next = self.again;
                self.on = b[1] & 2 != 0;
            }
        }
    }
}

struct World<'a> {
    raw: *mut Raw,
    d: &'a Disc,
    memory: Vec<u8>,
    voices: [Voice; 2],
    order: Box<Order>,
    now: f64,
    /// Until when the drive is at work, on what, and for whom.
    busy: Option<(f64, Read, c_int)>,
    slow: Box<dyn FnMut(&Read) -> f64 + 'a>,
    /// Seconds from asking until the drive began, for speech and for files, at most.
    asked: [Option<f64>; 2],
    waited: [f64; 2],
    /// How much of that the drive was busy with music: now, and at most.
    behind: [[f64; 2]; 2],
    file: Vec<u8>,
    filing: bool,
    /// Seconds that the longest read of music took, and how many there were.
    longest: f64,
    reads: usize,
    loud: [f64; 2],
    /// By how much the music's loudness changed at most between two orders.
    step: f64,
    place: c_int,
    at: [f32; 3],
    fight: bool,
    option: f32,
    effects: f32,
    wanted: c_int,
}
impl<'a> World<'a> {
    fn new(d: &'a Disc, slow: Box<dyn FnMut(&Read) -> f64 + 'a>) -> World<'a> {
        let mut random = Random(5);
        // SAFETY: the lists live as long as the world.
        let raw = unsafe { desk_new(d.spots.as_ptr(), d.spots.len() as u32, d.sets.as_ptr(), d.sets.len() as u32, d.tunes.as_ptr(), d.tunes.len() as u32) };
        assert_eq!(why(raw, d), None);
        // SAFETY: all of an order are plain numbers.
        let order = Box::new(unsafe { std::mem::zeroed::<Order>() });
        let memory = (0..2 << 20).map(|_| random.next() as u8).collect();
        World { raw, d, memory, voices: Default::default(), order, now: 0.0, busy: None, slow, asked: [None; 2], waited: [0.0; 2], behind: [[0.0; 2]; 2], file: vec![0; 1 << 20], filing: false, longest: 0.0, reads: 0, loud: [0.0; 2], step: 0.0, place: 0, at: [0.0; 3], fight: false, option: 1.0, effects: 1.0, wanted: -1 }
    }
    fn facts(&self) -> Facts {
        let mut f = Facts::default();
        unsafe { desk_facts(self.raw, &mut f) };
        f
    }
    fn say(&mut self, i: usize) {
        let l = self.d.lines[i];
        unsafe { desk_say(self.raw, i as u32, l.first, l.sectors) };
    }
    fn read_file(&mut self, sectors: u32) {
        unsafe { desk_file(self.raw, 0, sectors, self.file.as_mut_ptr()) };
        (self.filing, self.asked[1]) = (true, self.asked[1].or(Some(self.now)));
    }
    /// One picture.
    fn go(&mut self) {
        self.now += P;
        for (v, r) in self.voices.iter_mut().zip(&RINGS) {
            v.run(&self.memory, r, P);
        }
        let at = [0, 1].map(|i| self.voices[i].next as u32);
        unsafe { desk_answer(self.raw, at[0], at[1], P as f32) };
        // The drive.
        while let Some((end, r, who)) = self.busy.filter(|b| b.0 <= self.now) {
            let bytes = r.sectors as usize * SECTOR;
            let from = (r.sector as usize * SECTOR).min(self.d.bytes.len());
            let there = bytes.min(self.d.bytes.len() - from);
            let good = who != 3 || BAD.with(|b| b.borrow_mut().unit()) >= BAD_PART.with(|b| b.get());
            assert!(!r.to.is_null(), "DMA into null stage pointer");
            if good {
                unsafe { std::ptr::copy_nonoverlapping(self.d.bytes[from..].as_ptr(), r.to, there) };
            } else {
                unsafe { std::ptr::write_bytes(r.to, 0xee, there / 2) };
                BADS.with(|b| b.set(b.get() + 1));
            }
            unsafe { desk_ended(self.raw, good) };
            if who == 2 && unsafe { desk_file_result(self.raw) } != 0 {
                self.filing = false;
            }
            self.busy = None;
            let _ = end;
        }
        let was = self.facts();
        self.wanted = unsafe { desk_here(self.raw, self.place, self.at.as_ptr(), self.fight, self.option, P as f32) };
        unsafe { desk_turn(self.raw, P as f32) };
        if self.busy.is_none() {
            let mut r = Read { sector: 0, sectors: 0, to: std::ptr::null_mut() };
            let who = unsafe { desk_next(self.raw, &mut r) };
            if who > 0 {
                let long = (self.slow)(&r);
                self.busy = Some((self.now + long, r, who));
                if who == 4 {
                    assert!(!self.filing && self.facts().quiet >= 0.4, "music reads while somebody else wants the disc");
                    (self.longest, self.reads) = (self.longest.max(long), self.reads + 1);
                } else if let Some(asked) = self.asked[who as usize - 1].take() {
                    self.waited[who as usize - 1] = self.waited[who as usize - 1].max(self.now - asked);
                    self.behind[0][who as usize - 1] = 0.0;
                }
            }
        }
        for i in 0..2 {
            if self.asked[i].is_some() && self.busy.is_some_and(|b| b.2 == 4) {
                self.behind[0][i] += P;
                self.behind[1][i] = self.behind[1][i].max(self.behind[0][i]);
            }
        }
        // The order, carried out.
        self.order.data.fill(0x55);
        unsafe { desk_order(self.raw, self.effects, &mut *self.order) };
        let o = &self.order;
        let (to, bytes) = (o.to as usize, o.bytes as usize);
        if bytes > 0 {
            let whose = RINGS.iter().position(|r| to >= r.start && to + bytes <= r.end).expect("in one of the two rings");
            // Only a stream that has something gives something.
            assert!(bytes <= 4096 && bytes % 64 == 0 && (whose == 0 || was.known != 0 || self.facts().known != 0));
            self.memory[to..to + bytes].copy_from_slice(&o.data[..bytes]);
        }
        for i in 0..2 {
            let (s, v) = (o.stream[i], &mut self.voices[i]);
            let loud = f64::from(s.left.max(s.right)) / TOP;
            if i == 1 {
                assert!(s.start == 0 || loud == 0.0, "music begins at {loud}");
                assert!(s.stop == 0 || self.loud[1] < 0.03 && loud < 0.03, "music stops at {}", self.loud[1]);
                assert!(s.pitch != 0 || !v.on || self.loud[1] < 0.04, "music stands still at {}", self.loud[1]);
                self.step = self.step.max((loud - self.loud[1]).abs());
            }
            self.loud[i] = loud;
            v.pitch = f64::from(s.pitch);
            if s.start != 0 {
                (v.on, v.next, v.again, v.phase) = (true, 0, 0, 0.0);
                v.played.push(vec![]);
            } else if s.stop != 0 {
                v.on = false;
            }
        }
    }
    fn run(&mut self, seconds: f64) {
        (0..(seconds / P) as usize).for_each(|_| self.go());
    }
}
impl Drop for World<'_> {
    fn drop(&mut self) {
        assert!(unsafe { desk_end(self.raw) } || std::thread::panicking(), "written behind a stage");
    }
}
fn why(raw: *const Raw, d: &Disc) -> Option<&'static str> {
    let bytes = 36 * d.spots.len() + 8 * d.sets.len() + 8 * d.tunes.len();
    let p = unsafe { desk_check(raw, bytes as u32, 1, (d.bytes.len() / SECTOR) as u32) };
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_str().unwrap())
}

/// Place 0: a spot with three layers around the origin, a smaller one inside of it, and fights in all the place. Place 1: the music of the
/// first spot again. Place 2: a set that has its own fight. Place 3: none. Places 4 and 5: the same choice of two.
fn town() -> Disc {
    let spot = |x: f32, reach: f32, place: u16, sets: [u16; 2], fights: [u16; 2]| Spot { at: [x, 0.0, 0.0], reach, middle: 0.6, inner: 0.2, place, zero: 0, sets: sets[0], set: sets[1], fights: fights[0], fight: fights[1] };
    let set = |tune: [u16; 3], fade: u8, fights: u8| Set { tune, fade, fights };
    let spots = vec![spot(0.0, 10000.0, 0, [1, 0], [1, 1]), spot(8000.0, 1000.0, 0, [1, 2], [0, 0]), spot(0.0, 0.0, 0, [0, 0], [1, 1]), spot(0.0, 5000.0, 1, [1, 0], [0, 0]), spot(0.0, 5000.0, 2, [1, 3], [1, 1]), spot(0.0, 5000.0, 4, [2, 0], [0, 0]), spot(0.0, 5000.0, 5, [2, 0], [0, 0])];
    let sets = vec![set([0, 1, 2], 90, 0), set([3, NONE, NONE], 30, 0), set([4, NONE, NONE], 60, 0), set([5, NONE, 6], 60, 1)];
    disc(spots, sets, &[9, 9, 9, 3, 2, 5, 5])
}

#[test]
fn speech_and_music_keep_to_their_own_memory() {
    let d = town();
    let whole: Vec<Vec<u8>> = d.tunes.iter().map(|t| blocks(&d, t)).collect();
    let (mut said, mut rounds) = (0, 0);
    for seed in 1..=6 {
        let (mut random, mut drive) = (Random(seed * 7919), Random(seed * 104_729));
        let mut w = World::new(&d, Box::new(move |r| drive.between(0.05, 0.25) + f64::from(r.sectors) * 0.0008));
        let (mut lines, mut tunes) = (vec![], vec![]);
        for _ in 0..30 * 240 {
            if w.facts().speaks == 0 && random.unit() < 0.01 {
                lines.push(random.next() as usize % 3);
                w.say(*lines.last().unwrap());
            }
            if !w.filing && random.unit() < 0.003 {
                w.read_file(64 + random.next() % 300);
            }
            if random.unit() < 0.002 {
                (w.place, w.at[0]) = ((random.next() % 4) as c_int, random.between(0.0, 11000.0) as f32);
            }
            let starts = w.voices[1].played.len();
            w.go();
            if w.voices[1].played.len() > starts {
                tunes.push(w.facts().tune as usize);
            }
        }
        w.run(20.0);
        assert_eq!(w.facts().speaks, 0, "a line does not end");
        assert_eq!((w.facts().failed, w.facts().lost), (0, 0));
        // Every line whole and nothing else, though music was given to the SPU2 between its parts.
        assert_eq!(w.voices[0].played.len(), lines.len());
        for (p, l) in w.voices[0].played.iter().zip(&lines) {
            let want = blocks(&d, &d.lines[*l]);
            assert!(p.len() >= want.len() - 32 && *p == want[..p.len()], "line {l}: {} of {}", p.len(), want.len());
        }
        // Music goes round and round, from where it was begun.
        for (p, t) in w.voices[1].played.iter().zip(&tunes) {
            let of = &whole[*t];
            let from = (0..of.len()).step_by(0x10000).find(|f| p.iter().zip(of[*f..].iter().chain(of.iter().cycle())).all(|(a, b)| a == b));
            assert!(from.is_some(), "tune {t}: another sound");
            rounds += p.len() / of.len();
        }
        said += lines.len();
    }
    assert!(said > 100 && rounds > 20, "{said} lines, {rounds} rounds");
}

#[test]
fn music_never_makes_anybody_wait_for_more_than_one_piece() {
    let d = town();
    let mut waits = vec![];
    for music in [false, true] {
        let mut random = Random(31);
        let mut w = World::new(&d, Box::new(|r| 0.1 + f64::from(r.sectors) * 0.0008));
        w.option = if music { 1.0 } else { 0.0 };
        for i in 0..30 * 600 {
            // A file in several calls, with a picture or two between them, now and then; and lines.
            if !w.filing && i % 300 < 90 {
                w.read_file(20 + random.next() % 200);
            }
            if w.facts().speaks == 0 && i % 211 == 0 {
                w.say(i % 3);
                w.asked[0] = Some(w.now);
            }
            w.go();
        }
        assert_eq!(w.reads > 100, music, "{} reads of music", w.reads);
        assert_eq!((w.facts().held, w.facts().lost), if music { (w.facts().held, 0) } else { (0, 0) });
        assert!((w.behind[1][1] > 0.0) == music && w.behind[1].iter().all(|b| *b <= w.longest + P + 1e-6), "{:?} behind music, of which a read takes {:.3} s", w.behind[1], w.longest);
        waits.push((w.waited, w.behind[1], w.longest));
    }
    println!("speech and files waited {:?} s at most without music, {:?} with it, {:?} of that for music; its longest read {:.3} s", waits[0].0, waits[1].0, waits[1].1, waits[1].2);
}

#[test]
fn music_that_comes_too_late_goes_down_and_comes_back() {
    let d = town();
    let mut w = World::new(&d, Box::new(|_| 0.1));
    w.run(12.0);
    assert!(w.facts().level == 1.0 && w.facts().tune == 2);
    // Nobody notices when the disc is wanted for 2.3 seconds, whatever moment that begins at.
    for i in 0..24 {
        let until = w.now + 2.3;
        while w.now < until {
            if !w.filing { w.read_file(64) }
            w.go();
            assert_eq!(w.facts().level, 1.0, "{i}: {:.1} s before its end", until - w.now);
        }
        w.run(8.0 + 0.11 * f64::from(i));
    }
    assert_eq!((w.facts().level, w.facts().starvings), (1.0, 0));
    // Longer than the 4-slot prefetch + ring (14.3 s): it is silent before its voice is held, which `go` watches, and comes back by itself.
    let until = w.now + 20.0;
    while w.now < until {
        if !w.filing { w.read_file(64) }
        w.go();
    }
    assert_eq!((w.facts().level, w.facts().starvings), (0.0, 1));
    let starts = w.voices[1].played.len();
    w.run(8.0);
    assert_eq!((w.facts().level, w.voices[1].played.len()), (1.0, starts), "the same voice goes on");
    assert!(w.step < 0.7071 * P + 0.001, "its loudness jumped by {}", w.step);
}

#[test]
fn a_change_of_place_fades_and_does_not_cut() {
    let d = town();
    let mut random = Random(3);
    let mut w = World::new(&d, Box::new(|_| 0.12));
    let mut heard = BTreeSet::new();
    for _ in 0..150 {
        // A door: for some seconds the disc is wanted for the room.
        let next = (random.next() % 4) as c_int;
        w.place = -1;
        let since = w.now;
        while w.now - since < 3.0 {
            if !w.filing { w.read_file(100) }
            w.go();
            assert!(w.now - since < 1.1 || w.loud[1] == 0.0, "still at {} after {:.1} s", w.loud[1], w.now - since);
        }
        (w.place, w.at[0], w.fight) = (next, random.between(0.0, 10500.0) as f32, random.unit() < 0.2);
        let long = random.between(0.5, 25.0);
        w.run(long);
        if long > 12.0 {
            assert_eq!(w.facts().tune, w.wanted);
            assert_eq!(w.facts().level, if w.wanted < 0 { 0.0 } else { 1.0 });
            heard.insert(w.wanted);
        }
    }
    assert!(heard.len() >= 7, "{heard:?}");
    // Down in a second at the quickest, and never at once. The voice itself is watched in `go`.
    assert!(w.step < 0.7071 * P + 0.001, "{}", w.step);
}

#[test]
fn what_belongs_where() {
    let d = town();
    let mut w = World::new(&d, Box::new(|_| 0.05));
    let at = |w: &mut World, place: c_int, x: f32, fight: bool, seconds: f64| {
        (w.place, w.at[0], w.fight) = (place, x, fight);
        w.run(seconds);
        w.wanted
    };
    assert_eq!(at(&mut w, 0, -9000.0, false, 7.0), 0, "at its edge one layer");
    assert_eq!(at(&mut w, 0, -5000.0, false, 7.0), 1);
    assert_eq!(at(&mut w, 0, -1000.0, false, 7.0), 2, "near it all three");
    // The layers do not change more often than every six seconds.
    assert_eq!(at(&mut w, 0, -5000.0, false, 7.0), 1);
    let (mut last, mut changes) = (1, 0);
    for i in 0..60 {
        let now = at(&mut w, 0, if i % 2 == 0 { -5900.0 } else { -6100.0 }, false, 0.5);
        changes += u32::from(now != last);
        last = now;
    }
    assert!((2..=5).contains(&changes), "{changes} in half a minute");
    assert_eq!(at(&mut w, 0, 8100.0, false, 1.0), 4, "one is deeper in the smaller one");
    assert_eq!(at(&mut w, 0, 8100.0, true, 1.0), 4, "which has nothing for a fight");
    assert_eq!(at(&mut w, 0, 2000.0, true, 0.2), 3);
    assert_eq!(at(&mut w, 0, 2000.0, false, 2.5), 3, "and it goes on for a moment after the last blow");
    assert_eq!(at(&mut w, 0, 2000.0, false, 1.0), 2);
    assert_eq!(at(&mut w, 0, 30000.0, false, 1.0), -1, "out of reach");
    assert_eq!(at(&mut w, 0, 30000.0, true, 1.0), 3, "but not for a fight");
    assert_eq!(at(&mut w, 2, 0.0, false, 4.0), 5);
    assert_eq!(at(&mut w, 2, 0.0, true, 0.2), 6, "its own layer for a fight");
    assert_eq!(at(&mut w, 3, 0.0, true, 1.0), -1);
}

#[test]
fn the_same_music_goes_on_where_it_was() {
    let d = town();
    let whole: Vec<Vec<u8>> = d.tunes.iter().map(|t| blocks(&d, t)).collect();
    let mut w = World::new(&d, Box::new(|_| 0.05));
    w.at[0] = -5000.0;
    w.run(12.0);
    let (starts, heard) = (w.voices[1].played.len(), w.voices[1].played.last().unwrap().len());
    // Another number of layers: another clip, from about the same moment.
    w.at[0] = 0.0;
    w.run(16.0);
    assert_eq!((w.facts().tune, w.voices[1].played.len()), (2, starts + 1));
    let p = w.voices[1].played.last().unwrap();
    let from = (0..whole[2].len()).step_by(0x10000).find(|f| whole[2][*f..].starts_with(&p[..4096])).unwrap();
    assert!(from > 0 && from <= heard + 5 * 13714 && from + 0x10000 + 5 * 13714 > heard, "{from} after {heard}");
    // Through a door to a place with the same music: the same voice.
    let starts = w.voices[1].played.len();
    w.place = -1;
    w.run(2.0);
    let still = w.voices[1].played.last().unwrap().len();
    w.run(4.0);
    assert_eq!((w.loud[1], w.voices[1].played.last().unwrap().len()), (0.0, still), "it goes on while nobody hears it");
    w.place = 1;
    w.run(8.0);
    assert_eq!((w.facts().tune, w.voices[1].played.len(), w.facts().level), (2, starts, 1.0));
    // Also when there was a choice.
    w.place = 4;
    w.run(16.0);
    let (tune, starts) = (w.facts().tune, w.voices[1].played.len());
    for i in 0..12 {
        w.place = 5 - i % 2;
        w.run(3.0);
        assert_eq!((w.facts().tune, w.voices[1].played.len()), (tune, starts));
    }
}

#[test]
fn the_options_change_what_they_say_and_speech_is_always_the_same() {
    let d = town();
    let mut seen = vec![];
    for (effects, music) in [(1.0, 1.0), (0.0, 1.0), (1.0, 0.0), (2.0, 0.4), (0.2, 1.3)] {
        let mut w = World::new(&d, Box::new(|_| 0.05));
        (w.effects, w.option) = (effects, music);
        unsafe { desk_sound(w.raw) };
        w.run(10.0);
        let alone = w.loud[1];
        w.say(2);
        w.run(3.0);
        assert!(w.facts().speaks != 0 && w.voices[0].on);
        let shot = w.order.voice.iter().map(|v| u32::from(v.left) + u32::from(v.right)).sum::<u32>();
        seen.push((effects, music, shot, alone, w.loud[1], w.order.stream[0]));
    }
    let usual = seen[0];
    assert!(usual.2 > 1000 && (usual.3 - 0.7071).abs() < 0.01);
    for s in &seen {
        assert_eq!((s.5.left, s.5.right, s.5.pitch), (usual.5.left, usual.5.right, usual.5.pitch), "speech, with {} and {}", s.0, s.1);
        assert!((s.2 as f32 - usual.2 as f32 * s.0).abs() <= 2.0, "sounds, with {} and {}: {}", s.0, s.1, s.2);
        assert!((s.3 - (usual.3 * f64::from(s.1)).min(1.0)).abs() < 0.001, "music, with {} and {}: {}", s.0, s.1, s.3);
        assert!((s.4 - s.3 * 0.2).abs() < 0.01 || s.3 >= 0.9, "beside speech {} of {}", s.4, s.3);
    }
    // Music at nothing does not read.
    let mut w = World::new(&d, Box::new(|_| 0.05));
    w.option = 0.0;
    w.run(20.0);
    assert_eq!(w.reads, 0);
}

#[test]
fn bad_lists_are_refused() {
    let good = town();
    let check = |change: &dyn Fn(&mut Disc)| {
        let mut d = good.clone();
        change(&mut d);
        let raw = unsafe { desk_new(d.spots.as_ptr(), d.spots.len() as u32, d.sets.as_ptr(), d.sets.len() as u32, d.tunes.as_ptr(), d.tunes.len() as u32) };
        let said = why(raw, &d);
        unsafe { desk_end(raw) };
        said
    };
    assert_eq!(check(&|_| ()), None);
    let (range, place) = (Some("sounds: music out of range"), Some("sounds: bad place for music"));
    let bad: [(&str, Option<&str>, &dyn Fn(&mut Disc)); 16] = [
        ("nowhere", place, &|d| d.spots[1].at[2] = f32::NAN),
        ("reach", place, &|d| d.spots[0].reach = -1.0),
        ("no number for a reach", place, &|d| d.spots[0].reach = f32::NAN),
        ("layers the wrong way round", place, &|d| d.spots[0].inner = 0.7),
        ("a layer beyond it", place, &|d| d.spots[0].middle = 1.1),
        ("a layer below nothing", place, &|d| d.spots[0].inner = -0.1),
        ("sets", range, &|d| d.spots[0].sets = 5),
        ("sets for fights", range, &|d| d.spots[0].fight = 4),
        ("no first layer", range, &|d| d.sets[1].tune[0] = NONE),
        ("a tune that is not there", range, &|d| d.sets[0].tune[2] = 7),
        ("no time to fade", place, &|d| d.sets[0].fade = 0),
        ("an unknown kind", place, &|d| d.sets[0].fights = 2),
        ("a tune in the table", range, &|d| d.tunes[0].first = 0),
        ("a tune behind the file", range, &|d| d.tunes[0].first = 1 << 30),
        ("a tune that is too long", range, &|d| d.tunes[6].sectors += 1 << 20),
        ("an empty tune", range, &|d| d.tunes[3].sectors = 0),
    ];
    for (what, says, change) in bad {
        assert_eq!(check(change), says, "{what}");
    }
    // More of them than the table holds.
    let raw = unsafe { desk_new(good.spots.as_ptr(), 7, good.sets.as_ptr(), 4, good.tunes.as_ptr(), 7) };
    assert!(!unsafe { desk_check(raw, 36 * 7 + 8 * 11 - 1, 1, 1 << 20) }.is_null());
    unsafe { desk_end(raw) };
    // A clip that is not what the lists say: it is not played, and tried again.
    let mut d = good.clone();
    let at = d.tunes[2].first as usize * SECTOR;
    let odd = 9 * PIECE as u32 - 16;
    d.bytes[at + 4..at + 8].copy_from_slice(&(odd / 16 * 28).to_le_bytes());
    d.bytes[at + 8..at + 12].copy_from_slice(&odd.to_le_bytes());
    let mut w = World::new(&d, Box::new(|_| 0.05));
    w.run(20.0);
    assert!(w.voices[1].played.is_empty() && (3..=7).contains(&w.facts().failed), "{:?}", w.facts());
}

#[test]
fn music_survives_a_six_second_file_read_without_starving() {
    let d = town();
    let mut w = World::new(&d, Box::new(|_| 0.1));
    w.run(18.0);
    assert_eq!((w.facts().level, w.facts().tune, w.facts().starvings), (1.0, 2, 0));
    for i in 0..12 {
        let until = w.now + 6.5;
        while w.now < until {
            if !w.filing {
                w.read_file(64);
            }
            w.go();
            assert_eq!(w.facts().level, 1.0, "round {i}: dropped {:.2} s before read ended", until - w.now);
        }
        w.run(8.0 + 0.13 * f64::from(i));
    }
    assert_eq!((w.facts().level, w.facts().starvings), (1.0, 0));
}

#[test]
fn fading_for_a_door_or_tune_switch_does_not_count_as_starving() {
    let d = town();
    let ahead_s = |w: &World| f64::from(w.facts().read - w.facts().heard) * 1.75 / f64::from(RATE);
    for is_door in [true, false] {
        let mut w = World::new(&d, Box::new(|_| 0.1));
        w.run(18.0);
        assert_eq!((w.facts().level, w.facts().tune), (1.0, 2));
        // Hold the disc busy until read-ahead drains into (1.8, 2.2) s while still at full volume.
        while ahead_s(&w) > 2.2 {
            if !w.filing {
                w.read_file(64);
            }
            w.go();
            assert!(w.now < 60.0, "buffer never drained: {:.2} s", ahead_s(&w));
        }
        assert!(ahead_s(&w) > 1.6 && w.facts().level == 1.0 && w.facts().starvings == 0);
        if is_door {
            w.place = -1;
        } else {
            w.at[0] = 8100.0;
        }
        let until = w.now + 2.0;
        while w.now < until {
            if !w.filing {
                w.read_file(64);
            }
            w.go();
        }
        assert_eq!((w.facts().starvings, w.facts().fade_starvings), (0, 1), "is_door={is_door}: expected fade_starvings=1 and starvings=0");
    }
}

#[test]
fn gap_while_music_is_audible_is_still_counted_as_starving() {
    let d = town();
    let ahead_s = |w: &World| f64::from(w.facts().read - w.facts().heard) * 1.75 / f64::from(RATE);
    // Full volume while staying in the same place and tune.
    let mut w = World::new(&d, Box::new(|_| 0.1));
    w.run(18.0);
    assert_eq!((w.facts().level, w.facts().tune, w.facts().starvings, w.facts().fade_starvings), (1.0, 2, 0, 0));
    while w.facts().starved == 0 {
        if !w.filing {
            w.read_file(64);
        }
        w.go();
        assert!(w.now < 60.0);
    }
    assert!(w.facts().level > 0.0);
    assert_eq!((w.facts().starvings, w.facts().fade_starvings), (1, 0));
    // Partially faded (0 < level < 1) after briefly entering a door and returning to the same tune before silence.
    let mut w = World::new(&d, Box::new(|_| 0.1));
    w.run(18.0);
    while ahead_s(&w) > 2.0 {
        if !w.filing {
            w.read_file(64);
        }
        w.go();
        assert!(w.now < 60.0);
    }
    w.place = -1;
    let until = w.now + 0.35;
    while w.now < until {
        if !w.filing {
            w.read_file(64);
        }
        w.go();
    }
    assert!(w.facts().level > 0.2 && w.facts().level < 0.9 && w.facts().starved == 0);
    w.place = 0;
    while w.facts().starved == 0 {
        if !w.filing {
            w.read_file(64);
        }
        w.go();
        assert!(w.now < 60.0);
    }
    assert!(w.facts().level > 0.0 && w.facts().level < 1.0);
    assert_eq!((w.facts().starvings, w.facts().fade_starvings), (1, 0));
}

#[test]
fn music_read_is_deferred_while_place_is_changing() {
    let d = town();
    let mut w = World::new(&d, Box::new(|_| 0.1));
    w.run(18.0);
    assert_eq!((w.facts().level, w.facts().tune), (1.0, 2));
    // Keep the drive busy until stream_turn has queued a music read (s.sent == s.read).
    while w.facts().sent < w.facts().read {
        if !w.filing {
            w.read_file(64);
        }
        w.go();
        assert!(w.now < 60.0);
    }
    let before = w.reads;
    w.place = -1;
    // Run one picture while READ_FILE is still active, then release READ_FILE and stay in place = -1.
    w.go();
    for _ in 0..90 {
        w.go();
    }
    assert_eq!(w.reads, before, "issued {} music reads while place < 0", w.reads - before);
    w.place = 0;
    w.run(10.0);
    assert!(w.reads > before && w.facts().level == 1.0 && w.facts().tune == 2);
}

thread_local! {
    static BAD: std::cell::RefCell<Random> = const { std::cell::RefCell::new(Random(99)) };
    static BAD_PART: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    static BADS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
fn walk(bad: f64, seeds: u32) {
    BAD_PART.with(|b| b.set(bad));
    let d = town();
    let whole: Vec<Vec<u8>> = d.tunes.iter().map(|t| blocks(&d, t)).collect();
    let (mut rounds, mut starts_all, mut doors, mut busy_doors, mut starved) = (0, 0, 0, 0, 0);
    for seed in 1..=seeds {
        let (mut random, mut drive) = (Random(seed * 7919), Random(seed * 104_729));
        let mut w = World::new(&d, Box::new(move |r| drive.between(0.03, 0.4) + f64::from(r.sectors) * 0.0012));
        let mut tunes = vec![];
        let (mut back, mut after) = (0.0, 0);
        for _ in 0..30 * 240 {
            if w.facts().speaks == 0 && random.unit() < 0.01 {
                w.say(random.next() as usize % 3);
            }
            if !w.filing && random.unit() < 0.004 {
                w.read_file(64 + random.next() % 440);
            }
            if w.place < 0 {
                if w.now >= back {
                    w.place = after;
                }
            } else if random.unit() < 0.004 {
                // Through a door: nowhere for a while, a room is read meanwhile; often back to where the same music is.
                doors += 1;
                busy_doors += u32::from(matches!(w.busy, Some((_, _, 4))));
                (after, back) = (if random.unit() < 0.5 { w.place } else { (random.next() % 4) as c_int }, w.now + random.between(0.05, 7.0));
                w.place = -1;
                w.at[0] = random.between(0.0, 11000.0) as f32;
                if !w.filing && random.unit() < 0.8 {
                    w.read_file(200 + random.next() % 300);
                }
            }
            let starts = w.voices[1].played.len();
            w.go();
            if w.voices[1].played.len() > starts {
                tunes.push(w.facts().tune as usize);
            }
        }
        for (n, (p, t)) in w.voices[1].played.iter().zip(&tunes).enumerate() {
            let of = &whole[*t];
            let from = (0..of.len()).step_by(0x10000).find(|f| p.iter().zip(of[*f..].iter().chain(of.iter().cycle())).all(|(a, b)| a == b));
            assert!(from.is_some(), "seed {seed}, start {n}, tune {t}: another sound");
            rounds += p.len() / of.len();
        }
        (starts_all, starved) = (starts_all + tunes.len(), starved + w.facts().starvings);
        BAD_PART.with(|b| b.set(0.0));
        (w.place, w.at[0], w.fight) = (0, 0.0, false);
        w.run(60.0);
        assert!(w.facts().level == 1.0 && w.facts().tune == w.wanted, "seed {seed}: silent for good, level {} tune {} wanted {}", w.facts().level, w.facts().tune, w.wanted);
        BAD_PART.with(|b| b.set(bad));
    }
    println!("bad {bad}: {seeds} seeds, {doors} doors ({busy_doors} while music was being read), {starts_all} starts, {rounds} rounds, {} bad reads, {starved} starvings", BADS.with(|b| b.get()));
}
#[test]
fn doors_and_reads() {
    walk(0.0, 60);
}
#[test]
fn doors_and_reads_that_fail() {
    walk(0.08, 60);
}

#[test]
fn music_after_film_keeps_stage_and_plays_again() {
    let d = town();
    let whole: Vec<Vec<u8>> = d.tunes.iter().map(|t| blocks(&d, t)).collect();
    let mut w = World::new(&d, Box::new(|_| 0.2));
    // Scenario A: opening film plays before any music has started.
    w.place = -1;
    w.run(1.0);
    w.memory[RINGS[0].clone()].fill(0xff);
    w.memory[RINGS[1].clone()].fill(0xff);
    w.voices[0].on = false;
    w.voices[1].on = false;
    w.loud = [0.0; 2];
    unsafe { desk_after_film(w.raw) };
    w.place = 0;
    w.run(20.0);
    let f = w.facts();
    assert_eq!(f.failed, 0, "scenario A failed reads");
    assert_eq!(f.level, 1.0, "scenario A music did not come back");
    let tune = f.tune as usize;
    let played = w.voices[1].played.last().expect("scenario A music never started");
    assert!(!played.is_empty() && played.iter().zip(whole[tune].iter().cycle()).all(|(a, b)| a == b), "scenario A played wrong bytes");

    // Scenario B: opening film plays while music and speech are active and READ_MUSIC is in flight.
    w.say(0);
    let mut saw_busy = false;
    for _ in 0..(15.0 / P) as usize {
        w.go();
        if w.facts().level == 1.0 && matches!(w.busy, Some((_, _, 4))) {
            saw_busy = true;
            break;
        }
    }
    assert!(saw_busy, "did not catch in-flight READ_MUSIC");
    let starts_before = w.voices[1].played.len();
    w.place = -1;
    w.memory[RINGS[0].clone()].fill(0xff);
    w.memory[RINGS[1].clone()].fill(0xff);
    w.voices[0].on = false;
    w.voices[1].on = false;
    w.loud = [0.0; 2];
    unsafe { desk_after_film(w.raw) };
    w.place = 0;
    w.run(20.0);
    let f2 = w.facts();
    assert_eq!(f2.failed, 0, "scenario B failed reads (in-flight READ_MUSIC not marked stale)");
    assert_eq!(f2.level, 1.0, "scenario B music did not come back");
    assert!(w.voices[1].played.len() > starts_before, "scenario B did not restart music stream");
    let tune2 = f2.tune as usize;
    let played2 = w.voices[1].played.last().unwrap();
    assert!(!played2.is_empty() && played2.iter().zip(whole[tune2].iter().cycle()).all(|(a, b)| a == b), "scenario B played wrong bytes");
}
