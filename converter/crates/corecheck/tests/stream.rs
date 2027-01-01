//! Speech while a room is read (docs/invariants.md, 8): the engine's own stream and queue between a disc
//! and an SPU2 made of code. The SPU2 follows the marks in its memory and nothing else, so a part that comes too
//! late or lands in the wrong place is heard.

use corecheck as _; // links the C++
use std::ffi::{c_char, CStr};

// The packer brings its own files, so that this needs nothing of the crate that knows the game.
#[allow(dead_code)]
#[path = "../../speech/src/adpcm.rs"]
mod adpcm;
#[allow(dead_code)]
#[path = "../../speech/src/babble.rs"]
mod babble;
#[allow(dead_code)]
#[path = "../../speech/src/clip.rs"]
mod clip;
#[allow(dead_code)]
#[path = "../../speech/src/sound.rs"]
mod sound;

const SECTOR: usize = 2048;
const PART: usize = 4096;
const PIECE: f64 = 32768.0;
const RING: usize = 32768;
const GUARD: f64 = 0.2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Set {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    start: u32,
    stop: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Read {
    sector: u32,
    sectors: u32,
    to: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Facts {
    active: u32,
    begun: u32,
    reading: u32,
    read: u32,
    sent: u32,
    heard: u32,
    held: u32,
    lost: u32,
    failed: u32,
    least: u32,
    time: f32,
    mouth: f32,
}
enum Raw {}
extern "C" {
    fn st_new() -> *mut Raw;
    fn st_end(p: *mut Raw) -> bool;
    fn st_check(f: *const u8, bytes_read: u32, file_bytes: u32) -> *const c_char;
    fn st_play(p: *mut Raw, number: u32, sector: u32, sectors: u32);
    fn st_stop(p: *mut Raw);
    fn st_turn(p: *mut Raw);
    fn st_order(p: *mut Raw, set: *mut Set, data: *mut u8, to: *mut u32) -> u32;
    fn st_left(p: *const Raw) -> f32;
    fn st_sent(p: *mut Raw);
    fn st_answer(p: *mut Raw, at: u32, since: f32);
    fn st_facts(p: *const Raw, f: *mut Facts);
    fn st_next(p: *mut Raw, r: *mut Read) -> bool;
    fn st_ended(p: *mut Raw, good: bool);
    fn st_file(p: *mut Raw, sector: u32, sectors: u32, to: *mut u8);
    fn st_file_drop(p: *mut Raw) -> bool;
    fn st_file_result(p: *mut Raw) -> i32;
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

/// One voice of the SPU2 and its ring.
struct Voice {
    memory: Vec<u8>,
    on: bool,
    /// Reads on without a sound after the end, as the console does; PCSX2 stands at the start.
    goes_on: bool,
    /// Shows the block after the one that is played.
    ahead: bool,
    pitch: u32,
    phase: u32,
    block: usize,
    next: usize,
    again: usize,
    left: usize,
    ticks: u64,
    /// The blocks played since each start: what they held and when the last sample ended.
    played: Vec<Vec<u8>>,
    count: usize,
    ended: Option<f64>,
}

impl Voice {
    fn new(random: &mut Random) -> Voice {
        // What was there before is noise with every kind of mark.
        let memory = (0..RING).map(|_| random.next() as u8).collect();
        Voice { memory, on: false, goes_on: random.unit() < 0.5, ahead: random.unit() < 0.5, pitch: 0, phase: 0, block: 0, next: 0, again: 0, left: 0, ticks: 0, played: vec![], count: 0, ended: None }
    }
    fn start(&mut self) {
        (self.on, self.next, self.again, self.left, self.phase, self.count, self.ended) = (true, 0, 0, 0, 0, 0, None);
        self.played.push(vec![]);
    }
    fn at(&self) -> u32 {
        (if self.ahead { self.next } else { self.block }) as u32
    }
    fn run(&mut self, until: f64) {
        while self.ticks as f64 / 48000.0 < until {
            self.ticks += 1;
            self.phase += self.pitch;
            while self.phase >= 4096 {
                self.phase -= 4096;
                self.sample();
            }
        }
    }
    fn sample(&mut self) {
        if !self.on && !self.goes_on {
            return;
        }
        if self.left == 0 {
            assert!(self.next + 16 <= RING, "the voice leaves its ring");
            self.block = self.next;
            let b = &self.memory[self.block..self.block + 16];
            if self.on {
                let heard = self.played.last_mut().unwrap();
                heard.extend(b);
                let at = heard.len() - 15;
                heard[at] = 0;
            }
            if b[1] & 4 != 0 {
                self.again = self.block;
            }
            self.next = self.block + 16;
            self.left = 28;
        }
        self.left -= 1;
        self.count += usize::from(self.on);
        let mark = self.memory[self.block + 1];
        if self.left == 0 && mark & 1 != 0 {
            self.next = self.again;
            if mark & 2 == 0 && self.on {
                (self.on, self.ended) = (false, Some(self.ticks as f64 / 48000.0));
                if !self.goes_on {
                    self.block = self.next;
                }
            }
        }
    }
}

struct Line {
    sector: u32,
    sectors: u32,
    blocks: Vec<u8>,
    rate: u32,
    samples: usize,
    mouth: Vec<u8>,
}

/// The file, and what must be heard of each line.
fn file(lines: &[(f64, u32)]) -> (Vec<u8>, Vec<Line>) {
    let clips: Vec<clip::Clip> = lines
        .iter()
        .enumerate()
        .map(|(i, &(seconds, rate))| {
            let mut s = babble::line(seconds as f32, i as u32 + 1).at_rate(rate);
            s.samples.truncate((seconds * f64::from(rate)) as usize + 1);
            clip::Clip::pack(&s, &s.mouth()).unwrap()
        })
        .collect();
    let f = clip::build(&clips);
    let word = |at: usize| u32::from_le_bytes(f[at..at + 4].try_into().unwrap());
    let found = (0..lines.len())
        .map(|i| {
            let (sector, end) = (word(16 + 4 * i), word(20 + 4 * i));
            let c = sector as usize * SECTOR;
            let mouths = (word(c + 12) >> 16) as usize;
            let start = c + (16 + mouths).next_multiple_of(16);
            let mut blocks = f[start..start + word(c + 8) as usize].to_vec();
            blocks.iter_mut().skip(1).step_by(16).for_each(|m| *m = 0);
            Line { sector, sectors: end - sector, blocks, rate: word(c + 12) & 0xffff, samples: word(c + 4) as usize, mouth: f[c + 16..c + 16 + mouths].to_vec() }
        })
        .collect();
    (f, found)
}

/// How long a read takes, from the moment it is given to the drive.
type Drive<'a> = Box<dyn FnMut(&mut Random, f64, &Read) -> (f64, bool) + 'a>;

struct World<'a> {
    p: *mut Raw,
    disc: &'a [u8],
    drive: Drive<'a>,
    busy: Option<(f64, Read, bool)>,
    voice: Voice,
    random: Random,
    now: f64,
    /// When the last order was carried out, what it answered, and when the one before was.
    answer: Option<(u32, f64)>,
    before: f64,
    /// When the read of speech was asked for, and the longest it took.
    asked: Option<f64>,
    /// How often the driver is still busy with the order before.
    behind: f64,
    longest: f64,
}

impl<'a> World<'a> {
    fn new(disc: &'a [u8], seed: u32, drive: Drive<'a>) -> World<'a> {
        let mut random = Random(seed.wrapping_mul(0x9e37_79b9) | 1);
        World { p: unsafe { st_new() }, disc, drive, busy: None, voice: Voice::new(&mut random), random, now: 0.0, answer: None, before: 0.0, asked: None, behind: 0.0, longest: 0.0 }
    }
    fn facts(&self) -> Facts {
        let mut f = Facts::default();
        unsafe { st_facts(self.p, &mut f) };
        f
    }
    fn play(&self, number: usize, l: &Line) {
        unsafe { st_play(self.p, number as u32, l.sector, l.sectors) };
    }
    /// What the story is told: the seconds of the line that are still to be heard.
    fn left(&self) -> f32 {
        unsafe { st_left(self.p) }
    }
    /// The drive's part: what is read arrives, the next is begun.
    fn disc(&mut self) {
        if let Some((_, r, good)) = self.busy.filter(|b| b.0 <= self.now) {
            let from = r.sector as usize * SECTOR;
            let bytes = r.sectors as usize * SECTOR;
            // A failed read leaves anything.
            let copy = if good { self.disc[from..from + bytes].to_vec() } else { (0..bytes).map(|_| self.random.next() as u8).collect() };
            unsafe { std::ptr::copy_nonoverlapping(copy.as_ptr(), r.to, bytes) };
            unsafe { st_ended(self.p, good) };
            self.busy = None;
            if self.facts().reading == 0 {
                self.asked = None;
            }
        }
        unsafe { st_turn(self.p) };
        let reading = self.facts().reading != 0;
        if reading && self.asked.is_none() {
            self.asked = Some(self.now);
        }
        let mut r = Read { sector: 0, sectors: 0, to: std::ptr::null_mut() };
        if self.busy.is_none() && unsafe { st_next(self.p, &mut r) } {
            let (time, good) = (self.drive)(&mut self.random, self.now, &r);
            self.busy = Some((self.now + time, r, good));
        }
    }
    /// What the engine does once a frame. False: no order was made.
    fn round(&mut self, wait: f64) -> bool {
        if let Some((at, when)) = self.answer.take() {
            unsafe { st_answer(self.p, at, (when - self.before) as f32) };
            self.before = when;
        }
        // Counted as the law counts it: from asking to the drive's end.
        if let (Some(asked), Some((end, _, _))) = (self.asked, self.busy) {
            if end <= self.now {
                self.longest = self.longest.max(end - asked);
                self.asked = None;
            }
        }
        self.disc();
        if self.random.unit() < self.behind {
            self.now += wait;
            return false;
        }
        let (mut set, mut data, mut to) = (Set::default(), [0x55u8; PART], 0);
        let bytes = unsafe { st_order(self.p, &mut set, data.as_mut_ptr(), &mut to) } as usize;
        unsafe { st_sent(self.p) };
        let when = self.now + self.random.between(0.0, 0.002);
        self.voice.run(when);
        assert!(bytes % 64 == 0 && to as usize + bytes <= RING && set.start & set.stop == 0);
        self.voice.memory[to as usize..to as usize + bytes].copy_from_slice(&data[..bytes]);
        self.voice.pitch = u32::from(set.pitch);
        if set.start != 0 {
            self.voice.start();
        } else if set.stop != 0 {
            self.voice.on = false;
        }
        self.answer = Some((self.voice.at(), when));
        self.now += wait;
        true
    }
}
impl Drop for World<'_> {
    fn drop(&mut self) {
        assert!(unsafe { st_end(self.p) } || std::thread::panicking(), "written behind the stage");
    }
}

/// The time a read may take, by the law.
fn longest_allowed(rate: u32, p: f64) -> f64 {
    PIECE / (f64::from(rate) * 16.0 / 28.0) - (PIECE / PART as f64 + 1.0) * p - GUARD
}

/// Says the line to its end and checks every moment of it. Returns the facts and when it began.
fn say(w: &mut World, number: usize, l: &Line, p: f64, even: bool) -> (Facts, f64) {
    let (from, before) = (w.now, w.voice.played.len());
    w.play(number, l);
    let mut began = f64::MAX;
    loop {
        let wait = if even { p } else { w.random.between(0.3 * p, p) };
        w.round(wait);
        let f = w.facts();
        if w.voice.played.len() > before {
            began = began.min(w.now);
        }
        if f.active == 0 {
            // The next order sees the end, the one after that is told. One more when the end lies just behind the start of
            // the ring, where the voice goes afterwards. `now` is already one further.
            assert!(w.voice.ended.is_some_and(|e| w.now - e < 4.0 * p + 0.02), "over {:?}, ended {:?}", w.now, w.voice.ended);
            return (f, began - from);
        }
        if f.begun != 0 && w.voice.ended.is_none() {
            // What is known of the time is as old as the last order, and never ahead by more than two blocks.
            let (heard, true_time) = (f64::from(f.time), w.voice.count as f64 / f64::from(l.rate));
            assert!(heard <= true_time + 57.0 / f64::from(l.rate) && heard > true_time - p - 0.002 - 57.0 / f64::from(l.rate), "says {heard}, is {true_time}");
            let i = (heard * 30.0) as usize;
            let near = [l.mouth.get(i), l.mouth.get(i + 1)].map(|m| f32::from(*m.unwrap_or(&0)) / 255.0);
            assert!(f.mouth >= near[0].min(near[1]) - 1e-3 && f.mouth <= near[0].max(near[1]) + 1e-3);
        }
        assert!(w.now - from < 200.0, "it never ends: {f:?}");
    }
}

fn lines(random: &mut Random, count: usize, rates: &[u32]) -> Vec<(f64, u32)> {
    // Lengths of every kind, those that just fill a part, a piece or the ring among them.
    (0..count)
        .map(|i| {
            let rate = rates[i % rates.len()];
            let exact = |bytes: usize| (bytes / 16 * 28) as f64 / f64::from(rate) - 0.5 / f64::from(rate);
            let seconds = match i % 12 {
                0 => 0.0001,
                1 => exact(PART),
                2 => exact(PIECE as usize),
                3 => exact(RING),
                4 => exact(RING + 16),
                5 => random.between(0.001, 0.1),
                _ => random.between(0.2, 9.0),
            };
            (seconds, rate)
        })
        .collect()
}

#[test]
fn a_line_is_heard_whole_when_every_read_ends_in_time() {
    let mut random = Random(99);
    let (disc, found) = file(&lines(&mut random, 48, &[16000, 22050, 11025, 32000, 8000]));
    let mut least = f64::MAX;
    for seed in 1..=8u32 {
        for (i, l) in found.iter().enumerate() {
            let p = [1.0 / 60.0, 1.0 / 30.0, 0.05, 0.13][(seed as usize + i) % 4];
            let most = longest_allowed(l.rate, p);
            // Every read as slow as is allowed, or any time up to that.
            let slow = seed % 2 == 0;
            let mut w = World::new(&disc, seed * 1000 + i as u32, Box::new(move |r, _, _| (if slow { most } else { r.between(0.0, most) }, true)));
            let (f, _) = say(&mut w, i, l, p, seed % 4 < 2);
            assert_eq!((f.held, f.lost, f.failed), (0, 0, 0), "seed {seed}, line {i}");
            assert_eq!(w.voice.played.len(), 1);
            assert!(w.voice.played[0] == l.blocks, "seed {seed}, line {i}: another sound");
            assert_eq!(w.voice.count, l.samples.div_ceil(28) * 28);
            assert!((f64::from(f.time) - l.samples as f64 / f64::from(l.rate)).abs() < 1e-4);
            if f.least < RING as u32 {
                least = least.min(f64::from(f.least) / (f64::from(l.rate) * 16.0 / 28.0));
            }
        }
    }
    println!("at the worst moment {least:.3} s of sound were left");
}

/// Each read of speech is a way of the drive, there and back, in which nothing else comes: a third of what whoever runs over the land has of a slow
/// drive when it is made every 1.3 s.
#[test]
fn a_line_asks_the_disc_once_for_each_32_kib_of_sound() {
    let (disc, found) = file(&[(20.0, 22050), (2.0, 22050), (9.0, 16000), (0.3, 22050)]);
    for (i, l) in found.iter().enumerate() {
        let asked = std::cell::Cell::new(0);
        let mut w = World::new(&disc, 7, Box::new(|_, _, _| { asked.set(asked.get() + 1); (0.1, true) }));
        say(&mut w, i, l, 1.0 / 30.0, true);
        drop(w);
        assert_eq!(asked.get(), l.blocks.len().div_ceil(32 << 10), "line {i}, {} bytes", l.blocks.len());
    }
}

/// How near the law is to the truth: the time at which lines begin to be held.
#[test]
fn the_time_allowed_is_not_far_from_the_time_that_is_needed() {
    let (disc, found) = file(&[(9.0, 16000), (9.0, 22050)]);
    for (i, l) in found.iter().enumerate() {
        for p in [1.0 / 30.0, 0.05] {
            let law = longest_allowed(l.rate, p);
            let held = |time: f64| {
                let mut w = World::new(&disc, 5, Box::new(move |_, _, _| (time, true)));
                say(&mut w, i, l, p, true).0.held > 0
            };
            let first = (0..200).map(|k| law + 0.01 * f64::from(k)).find(|t| held(*t)).unwrap();
            println!("{} a second, an order every {p:.3} s: the law allows {law:.2} s, held from {first:.2} s on", l.rate);
            assert!(first > law && first < law + 0.3);
        }
    }
}

#[test]
fn a_late_read_makes_a_pause_and_never_a_wrong_sound() {
    let mut random = Random(5);
    let (disc, found) = file(&lines(&mut random, 24, &[16000, 22050]));
    let mut held = 0;
    for seed in 1..=6 {
        for (i, l) in found.iter().enumerate() {
            // Up to four seconds, and one in five fails.
            let mut w = World::new(&disc, seed * 1000 + i as u32, Box::new(|r, _, _| (r.between(0.0, 4.0), r.unit() > 0.2)));
            let from = w.now;
            w.play(i, l);
            while w.facts().active != 0 {
                let wait = w.random.between(0.01, 0.05);
                w.round(wait);
                assert!(w.now - from < 300.0);
            }
            let f = w.facts();
            assert_eq!(f.lost, 0);
            held += f.held;
            if f.failed == 0 {
                assert!(w.voice.played.len() == 1 && w.voice.played[0] == l.blocks, "seed {seed}, line {i}");
            }
        }
    }
    assert!(held > 1000);
}

#[test]
fn stopped_and_replaced_at_any_moment() {
    let mut random = Random(17);
    let list = lines(&mut random, 24, &[16000, 22050]);
    let (disc, found) = file(&list);
    let (mut starts, mut under_way) = (0, 0);
    for seed in 1..=60 {
        let slow = [0.02, 0.3, 1.0][seed as usize % 3];
        let mut w = World::new(&disc, seed, Box::new(move |r, _, _| (r.between(0.0, slow), true)));
        w.behind = 0.3;
        let p = 0.04;
        let mut wanted: Option<usize>;
        // The line each start belongs to.
        let mut said = vec![];
        for _ in 0..80 {
            under_way += u32::from(w.facts().reading != 0);
            if w.random.unit() < 0.25 {
                unsafe { st_stop(w.p) };
                wanted = None;
            } else {
                let i = w.random.next() as usize % found.len();
                w.play(i, &found[i]);
                wanted = Some(i);
            }
            let rounds = [1, 2, 3, 8, 40][w.random.next() as usize % 5];
            for _ in 0..rounds {
                let before = w.voice.played.len();
                let wait = w.random.between(0.01, p);
                let ordered = w.round(wait);
                if w.voice.played.len() > before {
                    said.push(wanted.expect("nothing is wanted, and a voice starts"));
                }
                if wanted.is_none() && ordered {
                    assert!(!w.voice.on, "stopped, and it goes on");
                }
            }
        }
        // Whatever happened before, the next line comes, and soon: what is on its way has to end first.
        w.behind = 0.0;
        let last = 7 + seed as usize % 5;
        let (f, late) = say(&mut w, last, &found[last], p, false);
        said.push(last);
        assert!(late <= 2.0 * slow + 4.0 * p, "{late} s");
        assert_eq!(f.lost + f.failed, 0);
        assert_eq!(said.len(), w.voice.played.len());
        for (i, heard) in said.iter().zip(&w.voice.played) {
            assert!(found[*i].blocks.starts_with(heard), "seed {seed}: line {i} was asked for, another one is heard");
        }
        assert!(w.voice.played.last().unwrap() == &found[last].blocks);
        starts += said.len();
    }
    println!("{starts} lines begun, {under_way} times a read was under way");
    assert!(starts > 1000 && under_way > 1000);
}

/// A drive with a way to go: a piece that does not follow the last one costs a seek.
fn real_drive(seek: f64, bytes_a_second: f64) -> Drive<'static> {
    let mut next = 0;
    Box::new(move |_, _, r| {
        let time = f64::from(r.sectors) * SECTOR as f64 / bytes_a_second + if r.sector == next { 0.0 } else { seek };
        next = r.sector + r.sectors;
        (time, true)
    })
}

#[test]
fn a_room_is_read_beside_the_speech() {
    let (mut disc, found) = file(&[(8.0, 16000), (8.0, 22050), (3.0, 16000)]);
    let mut random = Random(3);
    let start = disc.len() / SECTOR;
    let room: Vec<u8> = (0..3000 * SECTOR / 4).flat_map(|_| random.next().to_le_bytes()).collect();
    disc.extend(&room);
    // Slow: the innermost track of a DVD, and a tenth of a second for every seek.
    const SEEK: f64 = 0.1;
    const SPEED: f64 = 2.2e6;
    for p in [1.0 / 30.0, 0.008] {
        let mut starts = vec![];
        for seed in 0..60u32 {
            let speak = seed > 0;
            let mut w = World::new(&disc, seed + 1, real_drive(SEEK, SPEED));
            let mut memory = vec![0u8; room.len()];
            unsafe { st_file(w.p, start as u32, 3000, memory.as_mut_ptr()) };
            let ahead = w.random.between(0.0, 0.5);
            while w.now < ahead {
                w.round(p);
            }
            let from = w.now;
            let i = seed as usize % 3;
            if speak {
                w.play(i, &found[i]);
            }
            let (mut read, mut began) = (0.0, 0.0);
            while read == 0.0 || w.facts().active != 0 {
                w.round(p);
                if began == 0.0 && !w.voice.played.is_empty() {
                    began = w.now - p - from;
                }
                match unsafe { st_file_result(w.p) } {
                    0 => {}
                    r => {
                        assert_eq!(r, 1);
                        read = w.now;
                    }
                }
                assert!(w.now < 60.0);
            }
            assert!(memory == room);
            if !speak {
                println!("an order every {p:.3} s: {} KiB alone in {read:.2} s", room.len() / 1024);
                continue;
            }
            assert_eq!(w.facts().held, 0);
            assert!(w.voice.played[0] == found[i].blocks);
            // One piece of the room, two seeks, its own piece, and the drive is looked at once an order.
            let most = 2.0 * SEEK + (64.0 + 9.0) * SECTOR as f64 / SPEED + p;
            assert!(w.longest <= most + 1e-6 && most < longest_allowed(22050, p), "{} > {most}", w.longest);
            starts.push(began);
            if seed == 1 {
                println!("    with a line beside it in {read:.2} s");
            }
        }
        starts.sort_by(f64::total_cmp);
        println!("    a line begins after {:.3} s, at the latest {:.3} s", starts[starts.len() / 2], starts[starts.len() - 1]);
        assert!(starts[starts.len() - 1] < 1.0 / 3.0);
    }
}

#[test]
fn a_file_can_be_given_up() {
    let (disc, _) = file(&[(1.0, 16000)]);
    let disc = [disc, vec![1; 400 * SECTOR]].concat();
    for rounds in [0, 1, 3] {
        let mut w = World::new(&disc, 1, real_drive(0.1, 2e6));
        let mut memory = vec![0u8; 300 * SECTOR];
        unsafe { st_file(w.p, 30, 300, memory.as_mut_ptr()) };
        (0..rounds).for_each(|_| assert!(w.round(0.03)));
        let at_once = unsafe { st_file_drop(w.p) };
        assert_eq!(at_once, rounds == 0);
        let mut result = i32::from(at_once);
        for _ in 0..20 {
            w.round(0.03);
            result += unsafe { st_file_result(w.p) };
        }
        assert!(result == 1 && w.busy.is_none(), "one piece arrives, and no more");
        assert!(memory[64 * SECTOR..].iter().all(|b| *b == 0));
    }
}

#[test]
fn a_disc_that_cannot_be_read_ends_the_line() {
    let (disc, found) = file(&[(6.0, 16000)]);
    // Everything but the head; and the head too.
    for (good, tries) in [(1, 6), (0, 5)] {
        let count = std::cell::Cell::new(0);
        let mut w = World::new(&disc, 1, Box::new(|_, _, _| {
            count.set(count.get() + 1);
            (0.05, count.get() <= good)
        }));
        w.play(0, &found[0]);
        for _ in 0..200 {
            w.round(0.03);
        }
        let f = w.facts();
        assert_eq!((f.active, f.failed, w.voice.on), (0, 1, false));
        drop(w);
        assert_eq!(count.get(), tries);
    }
}

#[test]
fn a_long_pause_of_the_engine_ends_the_line() {
    let (disc, found) = file(&[(20.0, 16000)]);
    for pause in [0.5, 1.2, 3.7, 7.3, 30.0] {
        let mut w = World::new(&disc, 1, Box::new(|_, _, _| (0.1, true)));
        w.play(0, &found[0]);
        for i in 0..800 {
            w.round(if i == 60 { pause } else { 0.03 });
        }
        let f = w.facts();
        assert_eq!((f.active, w.voice.on), (0, false));
        // The ring holds more than a second and a half at any time.
        assert_eq!(f.lost, u32::from(pause > 3.6), "{pause} s");
        assert!(pause > 1.6 || w.voice.played[0] == found[0].blocks);
    }
}

/// Its clips would begin where the file does, and as many as it says would be looked at.
#[test]
fn a_file_without_a_table_is_refused() {
    let mut f = [0u32; 512];
    f[..8].copy_from_slice(&[u32::from_le_bytes(*b"SPCH"), 1, 3, 0, 0, 1, 2, 3]);
    assert!(!unsafe { st_check(f.as_ptr().cast(), SECTOR as u32, 9 * SECTOR as u32) }.is_null());
}

#[test]
fn damaged_files_do_no_harm() {
    let (disc, found) = file(&[(1.0, 16000), (2.0, 16000), (0.4, 16000)]);
    let check = |f: &[u8], read: usize, whole: usize| {
        let mut aligned = vec![0u32; f.len() / 4 + 2];
        unsafe { std::ptr::copy_nonoverlapping(f.as_ptr(), aligned.as_mut_ptr().cast(), f.len()) };
        let m = unsafe { st_check(aligned.as_ptr().cast(), read as u32, whole as u32) };
        (!m.is_null()).then(|| unsafe { CStr::from_ptr(m) }.to_str().unwrap().to_string())
    };
    assert_eq!(check(&disc[..SECTOR], SECTOR, disc.len()), None);
    for (what, at, v) in [("magic", 0, 0u32), ("version", 4, 2), ("clips", 8, 600), ("clips", 8, u32::MAX), ("clips", 8, 2), ("table", 12, 2), ("table", 12, 0), ("first", 16, 0), ("order", 20, 1), ("order", 24, u32::MAX), ("end", 28, 9999)] {
        let mut d = disc[..SECTOR].to_vec();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        // One clip less is a valid file with something behind it.
        assert_eq!(check(&d, SECTOR, disc.len()).is_none(), (what, v) == ("clips", 2), "{what} {v}");
    }
    assert!(check(&disc[..SECTOR], SECTOR, disc.len() - SECTOR).is_some() && check(&disc[..8], 8, 8).is_some());
    let mut random = Random(8);
    let mut refused = 0;
    for seed in 0..3000 {
        let mut d = disc.clone();
        let l = &found[seed % 3];
        // Anything in the head; now and then anything in the sound.
        for _ in 0..1 + seed % 3 {
            let at = l.sector as usize * SECTOR + random.next() as usize % if seed % 4 == 0 { 4000 } else { 16 };
            d[at] = random.next() as u8;
        }
        let mut w = World::new(&d, seed as u32 + 1, Box::new(|_, _, _| (0.05, true)));
        w.play(seed % 3, l);
        for _ in 0..200 {
            w.round(0.05);
        }
        let f = w.facts();
        refused += f.failed;
        assert!(f.time.is_finite() && (0.0..=1.0).contains(&f.mouth));
    }
    println!("{refused} of 3000 refused");
    assert!(refused > 1000);
}

/// 39.3: what the story is told each picture, the seconds of the line that was asked for and are still to be heard. Nothing when
/// nothing is wanted; all of it, however long, from the ask until the head is read; from then on its length less what was heard.
#[test]
fn what_is_still_to_be_heard_is_told() {
    let (disc, found) = file(&[(2.0, 16000), (6.0, 22050), (0.01, 8000)]);
    let mut unknown = 0;
    for (i, l) in found.iter().enumerate() {
        // Reads that take as long as the slowest on the console, and reads of any time up to that.
        for slow in [0.333, -1.0] {
            let mut w = World::new(&disc, 40 + i as u32, Box::new(move |r, _, _| (if slow > 0.0 { slow } else { r.between(0.0, 0.333) }, true)));
            assert_eq!(w.left(), 0.0, "nothing is asked for");
            w.play(i, l);
            while w.facts().active != 0 {
                w.round(1.0 / 60.0);
                let (f, x) = (w.facts(), w.left());
                let truth = (l.samples - w.voice.count.min(l.samples)) as f64 / f64::from(l.rate);
                if f.active == 0 {
                    assert_eq!(x, 0.0, "over");
                } else if f.read == 0 {
                    unknown += 1;
                    assert!(x > 1000.0, "the length is not known yet, and {x} is told");
                } else {
                    assert!((f64::from(x) - truth).abs() < 0.1, "{x} s told, {truth} s are true");
                }
                assert!(x.is_finite() && x >= 0.0, "{x}");
            }
            assert_eq!(w.left(), 0.0, "over");
        }
    }
    assert!(unknown > 30, "the head was never late");
    // A disc that never answers: the whole, until the line is given up. Then nothing.
    let mut w = World::new(&disc, 1, Box::new(|_, _, _| (30.0, true)));
    w.play(0, &found[0]);
    for _ in 0..100 {
        w.round(1.0 / 60.0);
        assert_eq!((w.facts().active, w.left() > 1000.0), (1, true));
    }
    unsafe { st_stop(w.p) };
    assert_eq!((w.facts().active, w.left()), (0, 0.0));
    // A head that cannot be read ends the line: nothing is left.
    let mut w = World::new(&disc, 1, Box::new(|_, _, _| (0.05, false)));
    w.play(0, &found[0]);
    for _ in 0..200 {
        w.round(0.03);
        assert!(w.left().is_finite() && w.left() >= 0.0);
    }
    let f = w.facts();
    assert_eq!((f.active, f.failed, w.left()), (0, 1, 0.0));
}
