//! The game's own sounds (runtime/core/bank.h): the file is checked, every recording stays in its memory, and what is heard
//! is what was asked for. The files are made here: nothing of the game is needed.

use corecheck as _; // links the C++
use std::collections::BTreeSet;
use std::ffi::{c_char, CStr};

const SHOTS: usize = 16;
const VOICES: usize = 21;
const SPU_FIRST: u32 = 0x6000;
const SPU_MOST: u32 = 0x18_0000;
const STREAM_FIRST: u32 = 0x18_8000;
const SECTOR: usize = 2048;

const OPENS: u8 = 1;
const TAKEN: u8 = 4;
const RELOADS: u8 = 9;
const MADE_OF: u8 = 17;
const HITS: u8 = 32;
const STEP: u8 = 48;
const FLAT: u8 = 1;
const LOOPS: u8 = 4;
const BED: u8 = 1;
const AROUND: u8 = 2;
/// Voices for loops: two for the air, and those for what stands somewhere.
const GOING: usize = VOICES - SHOTS;
/// What is left of them while somebody speaks.
const CALM: f32 = 0.5;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Block([u8; 64]);
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Listener {
    at: [f32; 3],
    yaw: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Happening {
    cue: u8,
    mine: bool,
    what: u32,
    on: u32,
    at: [f32; 3],
    normal: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Voice {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    address: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Order {
    start: u32,
    stop: u32,
    voice: [Voice; VOICES],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Playing {
    address: u32,
    kind: u32,
    left: f32,
    sides: [f32; 2],
}
enum Raw {}
extern "C" {
    fn bnk_open(out: *mut *mut Raw, file: *const Block, bytes: u32, size: u32) -> *const c_char;
    fn bnk_end(s: *mut Raw);
    fn bnk_loud(s: *mut Raw, loud: f32);
    fn bnk_take(s: *mut Raw, part: u32, head: *const u8) -> *const c_char;
    fn bnk_leave(s: *mut Raw);
    fn bnk_refers(s: *const Raw, from: *const u8, bytes: u32) -> u32;
    fn bnk_blocks(s: *const Raw, t: *const u8, takes: u32, from: u32, data: *const u8, bytes: u32) -> *const c_char;
    fn bnk_surface(s: *const Raw, at: *const f32, normal: *const f32) -> u32;
    fn bnk_play(s: *mut Raw, l: *const Listener, h: *const Happening) -> bool;
    fn bnk_step(s: *mut Raw, l: *const Listener, dt: f32, out: *mut Order);
    fn bnk_air(s: *mut Raw, l: *const Listener, dt: f32, spoken: bool, gone: u32, out: *mut Order);
    fn bnk_order(s: *const Raw, out: *mut Order);
    fn bnk_sent(s: *mut Raw);
    fn bnk_voice(s: *const Raw, i: i32, v: *mut Playing);
    fn bnk_noise(h: *const Happening, step: *mut u32) -> i32;
}
fn said(m: *const c_char) -> Result<(), String> {
    if m.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(m) }.to_str().unwrap().into()) }
}

// ---- Making a file.

#[derive(Clone, Copy)]
struct Tone {
    near: u16,
    far: u16,
    curve: [u8; 5],
    weight: u8,
    flags: u8,
    level: u16,
    pitch: u16,
}
const PLAIN: Tone = Tone { near: 100, far: 2000, curve: [255, 128, 51, 13, 0], weight: 16, flags: 0, level: 16384, pitch: 4096 };
#[derive(Clone, Default)]
struct Part {
    /// Tone, and blocks of 16 bytes.
    takes: Vec<(u32, usize)>,
    map: Vec<u8>,
    /// What is heard by itself: where, tone, chance, flags, form.
    own: Vec<([f32; 3], u16, u8, u8, u32)>,
}
#[derive(Clone)]
struct Made {
    tones: Vec<Tone>,
    names: Vec<(u32, u8, u8, u16, u16)>,
    parts: Vec<Part>,
}
fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn file(m: &Made) -> Vec<u8> {
    let kept = 32 + 16 * m.tones.len() + 12 * m.names.len() + 32 * m.parts.len();
    let table = kept.next_multiple_of(SECTOR);
    let mut out = b"SNDS".to_vec();
    out.extend(words(&[2, m.tones.len() as u32, m.names.len() as u32, m.parts.len() as u32 - 1, (table / SECTOR) as u32, 0, 0]));
    for t in &m.tones {
        out.extend([t.near.to_le_bytes(), t.far.to_le_bytes()].concat());
        out.extend(t.curve);
        out.extend([t.weight, t.flags, 0]);
        out.extend([t.level.to_le_bytes(), t.pitch.to_le_bytes()].concat());
    }
    for (form, cue, chance, tone, after) in &m.names {
        out.extend(form.to_le_bytes());
        out.extend([*cue, *chance]);
        out.extend([tone.to_le_bytes(), after.to_le_bytes(), [0, 0]].concat());
    }
    let mut parts = vec![];
    for p in &m.parts {
        let (mut head, mut data) = (vec![], vec![]);
        for (tone, blocks) in &p.takes {
            head.extend(words(&[*tone, 11025, data.len() as u32, 16 * *blocks as u32]));
            let loops = m.tones[*tone as usize].flags & LOOPS != 0;
            let mark = |b: usize| u8::from(b + 1 == *blocks) | if loops { 2 | u8::from(b == 0) << 2 } else { 0 };
            (0..*blocks).for_each(|b| data.extend([0, mark(b), 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7]));
        }
        head.extend(&p.map);
        for (at, tone, chance, flags, form) in &p.own {
            head.extend(at.iter().flat_map(|v| v.to_le_bytes()));
            head.extend(tone.to_le_bytes());
            head.extend([*chance, *flags]);
            head.extend(form.to_le_bytes());
        }
        data.resize(data.len().next_multiple_of(64), 0);
        let sectors = head.len().div_ceil(SECTOR);
        out.extend(words(&[((table + parts.len()) / SECTOR) as u32, sectors as u32, p.takes.len() as u32, p.map.len() as u32, data.len() as u32, p.own.len() as u32, 0, 0]));
        head.resize(sectors * SECTOR, 0);
        parts.extend(head);
        parts.extend(data);
        parts.resize(parts.len().next_multiple_of(SECTOR), 0);
    }
    out.resize(table, 0);
    out.extend(parts);
    out
}
fn map(cubes: &[u32], usual: u32, ground: Option<(u32, Vec<u8>)>) -> Vec<u8> {
    let mut out: Vec<u8> = [0.0f32, 0.0, 0.0, -256.0, -256.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let (wide, squares) = ground.unwrap_or((0, vec![]));
    let high = (squares.len() as u32).checked_div(wide).unwrap_or(0);
    out.extend(words(&[cubes.len() as u32, wide, high, usual, 64.0f32.to_bits(), 0, 0]));
    out.extend(words(cubes));
    out.extend(squares.chunks(2).map(|c| c[0] | c.get(1).unwrap_or(&0) << 4));
    out.resize(out.len().next_multiple_of(16), 0);
    out
}

struct Shelf {
    raw: *mut Raw,
    file: Vec<Block>,
    size: usize,
}
impl Shelf {
    /// As the engine does it: the table, what is heard everywhere, and then a room.
    fn open(d: &[u8]) -> Result<Shelf, String> {
        let mut file = vec![Block([0; 64]); d.len() / 64 + 1];
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), file.as_mut_ptr().cast(), d.len()) };
        let mut s = Shelf { raw: std::ptr::null_mut(), file, size: d.len() };
        let table = if d.len() < 24 { 0 } else { u32::from_le_bytes(d[20..24].try_into().unwrap()) as usize * SECTOR };
        said(unsafe { bnk_open(&mut s.raw, s.file.as_ptr(), table.min(d.len()) as u32, d.len() as u32) })?;
        s.take(0)?;
        Ok(s)
    }
    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.file.as_ptr().cast(), self.size) }
    }
    fn word(&self, at: usize) -> usize {
        u32::from_le_bytes(self.bytes()[at..at + 4].try_into().unwrap()) as usize
    }
    fn part(&self, part: usize) -> [usize; 5] {
        let at = 32 + 16 * self.word(8) + 12 * self.word(12) + 32 * part;
        std::array::from_fn(|i| self.word(at + 4 * i))
    }
    fn take(&mut self, part: usize) -> Result<(), String> {
        let [first, sectors, takes, _, bytes] = self.part(part);
        let head = self.bytes()[first * SECTOR..].as_ptr();
        said(unsafe { bnk_take(self.raw, part as u32, head) })?;
        let data = &self.bytes()[(first + sectors) * SECTOR..][..bytes];
        for (i, c) in data.chunks(4096).enumerate() {
            said(unsafe { bnk_blocks(self.raw, head, takes as u32, 4096 * i as u32, c.as_ptr(), c.len() as u32) })?;
        }
        Ok(())
    }
    /// How many of its pointers lead to what a part brought to main memory.
    fn refers(&self, part: usize) -> u32 {
        let [first, sectors, ..] = self.part(part);
        unsafe { bnk_refers(self.raw, self.bytes()[first * SECTOR..].as_ptr(), (sectors * SECTOR) as u32) }
    }
    fn leave(&mut self) {
        unsafe { bnk_leave(self.raw) };
    }
    fn play(&self, l: Listener, h: Happening) -> bool {
        unsafe { bnk_play(self.raw, &l, &h) }
    }
    fn step(&self, l: Listener, dt: f32) -> Order {
        let mut o = Order::default();
        unsafe { bnk_step(self.raw, &l, dt, &mut o) };
        o
    }
    /// A picture with what is heard by itself; `gone`: the form that is not there. The order goes out.
    fn air(&self, l: Listener, dt: f32, spoken: bool, gone: u32) -> Order {
        let mut o = Order::default();
        unsafe { bnk_air(self.raw, &l, dt, spoken, gone, &mut o) };
        o
    }
    fn order(&self) -> Order {
        let mut o = Order::default();
        unsafe { bnk_order(self.raw, &mut o) };
        o
    }
    fn sent(&self) {
        unsafe { bnk_sent(self.raw) };
    }
    fn voices(&self) -> Vec<(usize, Playing)> {
        let all = (0..SHOTS).map(|i| {
            let mut v = Playing::default();
            unsafe { bnk_voice(self.raw, i as i32, &mut v) };
            (i, v)
        });
        all.filter(|v| v.1.left > 0.0).collect()
    }
    fn surface(&self, at: [f32; 3], normal: [f32; 3]) -> u32 {
        unsafe { bnk_surface(self.raw, at.as_ptr(), normal.as_ptr()) }
    }
}
impl Drop for Shelf {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { bnk_end(self.raw) };
        }
    }
}
fn at(what: u32, cue: u8, x: f32) -> Happening {
    Happening { cue, what, at: [x, 0.0, 0.0], ..Default::default() }
}

struct Chance(u32);
impl Chance {
    fn next(&mut self, most: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % most
    }
}

/// Forty things that make two sounds each, a room with its own, and one with a map.
fn full() -> Made {
    let tones = (0..80).map(|i| Tone { weight: 16 + i % 60, flags: i % 7 / 6, ..PLAIN }).collect();
    let mut names: Vec<_> = (0..80u16).map(|i| (100 + u32::from(i) / 2, if i % 2 == 0 { OPENS } else { TAKEN }, 100, i, 0)).collect();
    (0..16).for_each(|s| names.push((0, STEP + s, 100, u16::from(s), 0)));
    (0..16).for_each(|s| names.push((7, HITS + s, 100, u16::from(s) + 20, 0)));
    names.push((500, MADE_OF, 100, 9, 0));
    names.sort_by_key(|n| (n.0, n.1));
    let takes = |from: u32, to: u32| (from..to).flat_map(|t| (0..1 + t % 3).map(move |k| (t, 40 + 10 * (t + k) as usize))).collect::<Vec<_>>();
    let squares = (0..16).map(|i| i as u8).collect();
    let cubes = [1 << 4 | 3, 2 << 12 | 5, 1 << 22 | 1 << 5 | 1 << 4 | 8];
    Made { tones, names, parts: vec![Part { takes: takes(0, 40), map: vec![], ..Default::default() }, Part { takes: takes(40, 60), map: map(&cubes, 2, None), ..Default::default() }, Part { takes: takes(50, 80), map: map(&cubes, 2, Some((4, squares))), ..Default::default() }] }
}

// ---- The laws.

#[test]
fn a_good_file_is_taken() {
    let mut s = Shelf::open(&file(&full())).unwrap();
    s.take(1).unwrap();
    s.leave();
    s.take(2).unwrap();
    assert!(s.take(3).is_err() || s.part(3)[0] == 0, "there are two rooms only");
}

#[test]
fn a_bank_never_goes_past_its_memory() {
    // Everywhere and a room together take all of it, and one block more does not fit.
    let blocks = SPU_MOST as usize / 16;
    let two = |a: usize, b: usize| Made { tones: vec![PLAIN; 2], names: vec![], parts: vec![Part { takes: vec![(0, a)], map: vec![], ..Default::default() }, Part { takes: vec![(1, b)], map: vec![], ..Default::default() }] };
    assert!(Shelf::open(&file(&two(60000, blocks - 60000))).is_ok());
    for (a, b) in [(60000, blocks - 60000 + 4), (blocks + 4, 4), (4, blocks)] {
        assert_eq!(Shelf::open(&file(&two(a, b))).err().as_deref(), Some("sounds: too much for the SPU2"), "{a} and {b}");
    }
    const { assert!(SPU_FIRST + SPU_MOST <= STREAM_FIRST) };
}

#[test]
fn what_is_heard_lies_where_its_bank_is() {
    let mut s = Shelf::open(&file(&full())).unwrap();
    let mut random = Chance(77);
    let l = Listener::default();
    let mut heard = [0; 2];
    for turn in 0..4000 {
        if turn % 400 == 0 {
            s.leave();
            assert!(s.voices().iter().all(|v| (v.1.address - SPU_FIRST) < s.part(0)[4] as u32), "of the room that is left nothing goes on");
            s.take(1 + turn / 400 % 2).unwrap();
        }
        let room = s.part(1 + turn / 400 % 2)[4] as u32;
        s.play(l, at(100 + random.next(40), if random.next(2) == 0 { OPENS } else { TAKEN }, random.next(1900) as f32));
        let o = s.step(l, 0.02);
        for (i, v) in s.voices() {
            let end = SPU_FIRST + s.part(0)[4] as u32;
            assert!(v.address >= SPU_FIRST && v.address < end + room, "voice {i}");
            heard[usize::from(v.address >= end)] += 1;
            assert_eq!(o.voice[i].address, v.address);
        }
        s.sent();
    }
    assert!(heard.iter().all(|h| *h > 500), "{heard:?}");
}

#[test]
fn a_voice_belongs_to_one_sound_at_a_time() {
    let mut s = Shelf::open(&file(&full())).unwrap();
    s.take(1).unwrap();
    let mut random = Chance(5);
    let mut had: Vec<Option<(u32, u32)>> = vec![None; SHOTS];
    for turn in 0..5000 {
        let l = Listener { at: [random.next(300) as f32, 0.0, 0.0], yaw: 0.1 * turn as f32 };
        let mut o = s.step(l, 0.02);
        for _ in 0..random.next(4) {
            s.play(l, at(100 + random.next(30), OPENS, random.next(2500) as f32));
            o = s.order();
        }
        for (i, v) in s.voices() {
            let began = o.start >> i & 1 == 1;
            assert!(began || had[i] == Some((v.address, v.kind)), "voice {i} changed its sound without beginning anew");
            assert!(!(began && o.stop >> i & 1 == 1), "both at once could cancel each other");
        }
        // An order may be late: then what begins must begin with the next one.
        if random.next(3) > 0 {
            s.sent();
            had = vec![None; SHOTS];
            s.voices().iter().for_each(|(i, v)| had[*i] = Some((v.address, v.kind)));
        } else {
            for (i, v) in s.voices() {
                if o.start >> i & 1 == 0 {
                    had[i] = Some((v.address, v.kind));
                }
            }
        }
    }
}

#[test]
fn loud_and_near_comes_before_quiet_and_far() {
    let made = Made {
        tones: vec![PLAIN; 40],
        names: (0..40).map(|i| (100 + i, OPENS, 100, i as u16, 0)).collect(),
        parts: vec![Part { takes: (0..40).map(|t| (t, 2000)).collect(), map: vec![], ..Default::default() }, Part::default()],
    };
    let l = Listener::default();
    let s = Shelf::open(&file(&made)).unwrap();
    (0..SHOTS as u32).for_each(|i| assert!(s.play(l, at(100 + i, OPENS, 900.0 + i as f32))));
    let kinds = |s: &Shelf| s.voices().iter().map(|v| v.1.kind - 256).collect::<BTreeSet<_>>();
    assert_eq!(kinds(&s).len(), SHOTS);
    s.play(l, at(130, OPENS, 1500.0));
    assert!(!kinds(&s).contains(&30), "further than all that are there");
    s.play(l, at(131, OPENS, 50.0));
    let now = kinds(&s);
    assert!(now.contains(&31) && !now.contains(&15), "the furthest gives way: {now:?}");
    // One kind does not take all the voices.
    let s = Shelf::open(&file(&made)).unwrap();
    (0..10).for_each(|_| assert!(s.play(l, at(105, OPENS, 10.0))));
    assert_eq!(s.voices().len(), 4);
}

#[test]
fn distance_follows_the_curve_of_the_sound() {
    let tones = vec![PLAIN, Tone { flags: FLAT, ..PLAIN }, Tone { curve: [255, 200, 150, 100, 120], ..PLAIN }];
    let made = Made { tones, names: (0..3).map(|i| (1 + i, OPENS, 100, i as u16, 0)).collect(), parts: vec![Part { takes: (0..3).map(|t| (t, 2000)).collect(), map: vec![], ..Default::default() }, Part::default()] };
    let loud = |what: u32, x: f32, mine: bool| {
        let s = Shelf::open(&file(&made)).unwrap();
        s.play(Listener::default(), Happening { mine, ..at(what, OPENS, x) });
        s.voices().first().map_or(0.0, |v| v.1.sides[0].hypot(v.1.sides[1]))
    };
    let near = loud(1, 50.0, false);
    assert!(near > 0.5 && (loud(1, 100.0, false) - near).abs() < 1e-4);
    // Five places from 100 to 2,000.
    for (x, part) in [(575.0, 128.0 / 255.0), (1050.0, 0.2), (1525.0, 13.0 / 255.0), (337.5, (1.0 + 128.0 / 255.0) / 2.0)] {
        assert!((loud(1, x, false) / near - part).abs() < 0.002, "{x}: {}", loud(1, x, false) / near);
    }
    assert_eq!(loud(1, 2000.0, false), 0.0);
    assert!(loud(3, 1999.0, false) > 0.2 && loud(3, 2001.0, false) == 0.0, "whatever the curve ends with");
    assert!((loud(2, 5000.0, false) - near).abs() < 1e-4 && (loud(1, 5000.0, true) - near).abs() < 1e-4, "the same everywhere");
}

#[test]
fn parts_come_one_after_another() {
    let made = Made {
        tones: vec![PLAIN; 4],
        names: vec![(1, OPENS, 100, 3, 0), (9, RELOADS, 100, 0, 0), (9, RELOADS, 100, 1, 500), (9, RELOADS, 100, 2, 1250)],
        parts: vec![Part { takes: (0..4).map(|t| (t, 40)).collect(), map: vec![], ..Default::default() }, Part::default()],
    };
    let mut s = Shelf::open(&file(&made)).unwrap();
    let l = Listener::default();
    s.play(l, Happening { mine: true, ..at(9, RELOADS, 0.0) });
    let mut began = vec![(0, s.order().start.count_ones())];
    s.sent();
    for i in 1..100 {
        let o = s.step(l, 0.02);
        if o.start != 0 {
            began.push((i, o.start.count_ones()));
        }
        s.sent();
    }
    assert_eq!(began.len(), 3, "{began:?}");
    assert!((25..=26).contains(&began[1].0) && (62..=64).contains(&began[2].0), "{began:?}");
    // What lies in the room's bank does not begin any more when the room is left; this lies in the other.
    s.play(l, at(9, RELOADS, 0.0));
    s.leave();
    s.sent();
    assert!((0..100).map(|_| s.step(l, 0.02).start.count_ones()).sum::<u32>() >= 2);
}

#[test]
fn never_the_same_twice_and_by_chance() {
    let made = Made { tones: vec![PLAIN; 2], names: vec![(1, TAKEN, 100, 0, 0), (2, TAKEN, 30, 1, 0)], parts: vec![Part { takes: vec![(0, 1), (0, 1), (0, 1), (1, 1)], map: vec![], ..Default::default() }, Part::default()] };
    let s = Shelf::open(&file(&made)).unwrap();
    let l = Listener::default();
    let mut last = 0;
    let mut count = [0; 2];
    for _ in 0..1000 {
        s.play(l, at(1, TAKEN, 10.0));
        let now = s.voices()[0].1.address;
        assert_ne!(now, last);
        last = now;
        s.sent();
        s.step(l, 1.0);
        s.play(l, at(2, TAKEN, 10.0));
        count[s.voices().len()] += 1;
        s.sent();
        s.step(l, 1.0);
    }
    assert!((240..360).contains(&count[1]), "{count:?}");
    assert!(!s.play(l, at(3, TAKEN, 10.0)), "nobody has given this one a sound");
}

#[test]
fn floors_and_walls_have_their_surface() {
    let mut s = Shelf::open(&file(&full())).unwrap();
    let (up, side) = ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    assert_eq!(s.surface([10.0; 3], up), 0, "no room, bare ground");
    s.take(1).unwrap();
    assert_eq!(s.surface([10.0, 10.0, 10.0], up), 3);
    assert_eq!(s.surface([10.0, 10.0, 10.0], side), 2, "a wall there is not told of");
    assert_eq!(s.surface([10.0, 2.0 * 64.0 + 9.0, 10.0], side), 5);
    assert_eq!(s.surface([70.0, 10.0, 70.0], up), 8);
    assert_eq!(s.surface([70.0, 10.0, 60.0], up), 8, "just below the edge of a cube");
    assert_eq!(s.surface([-5000.0, 1e9, f32::NAN], up), 2);
    s.leave();
    s.take(2).unwrap();
    // The ground begins at -256, 4 x 4 squares of 128.
    for (x, y, want) in [(-200.0, -200.0, 0), (-100.0, -200.0, 1), (200.0, 200.0, 15), (-200.0, -100.0, 4)] {
        assert_eq!(s.surface([x, y, 900.0], up), want, "{x} {y}");
    }
    assert_eq!((s.surface([10.0; 3], up), s.surface([256.0, 0.0, 900.0], up), s.surface([200.0, 200.0, 900.0], side)), (3, 2, 2));
    // Steps and shots ask it.
    let l = Listener { at: [10.0; 3], yaw: 0.0 };
    let kind = |h: Happening| {
        let s = { let mut s = Shelf::open(&file(&full())).unwrap(); s.take(1).unwrap(); s };
        assert!(s.play(l, h));
        s.voices()[0].1.kind - 256
    };
    assert_eq!(kind(Happening { cue: STEP, at: [10.0; 3], ..Default::default() }), 3);
    assert_eq!(kind(Happening { cue: HITS, what: 7, at: [10.0; 3], normal: up, ..Default::default() }), 23);
    assert_eq!(kind(Happening { cue: HITS, what: 7, on: 500, at: [10.0; 3], normal: up, ..Default::default() }), 29, "a thing says it itself");
}

#[test]
fn damaged_files_are_refused_or_harmless() {
    let good = file(&full());
    assert!(Shelf::open(&good[..good.len() - SECTOR]).is_err() || full().parts.len() > 3);
    for size in [0, 3, 31, 100, SECTOR - 1] {
        assert!(Shelf::open(&good[..size]).is_err(), "{size} bytes");
    }
    // What the SPU2 would run past: a recording whose last block does not say so.
    let mut bad = good.clone();
    let s = Shelf::open(&good).unwrap();
    let [first, sectors, ..] = s.part(0);
    let last = (first + sectors) * SECTOR + s.word(first * SECTOR + 12) - 16;
    for (at, v) in [(last + 1, 0), (last - 16 + 1, 1), (last - 16 + 1, 2), (last, 13), (last, 0x50)] {
        bad[at] = v;
        assert_eq!(Shelf::open(&bad).err().as_deref(), Some("sounds: bad block"));
        bad[at] = good[at];
    }
    // Any other change: refused, or every voice stays inside of the memory.
    let mut random = Chance(99);
    let table = 32 + 16 * 80 + 12 * full().names.len() + 96;
    let mut refused = 0;
    for _ in 0..6000 {
        let at_byte = if random.next(3) == 0 { first * SECTOR + random.next(4096) as usize % (16 * s.part(0)[2]) } else { random.next(table as u32) as usize };
        let was = bad[at_byte];
        bad[at_byte] ^= 1 << random.next(8);
        let t = Shelf::open(&bad).and_then(|mut t| t.take(1).map(|()| t));
        bad[at_byte] = was;
        let Ok(t) = t else {
            refused += 1;
            continue;
        };
        let l = Listener::default();
        for i in 0..20 {
            t.play(l, at(100 + i, OPENS, 60.0));
            t.play(l, Happening { cue: STEP, at: [100.0 * i as f32; 3], ..Default::default() });
        }
        assert!(t.voices().iter().all(|v| (SPU_FIRST..SPU_FIRST + SPU_MOST).contains(&v.1.address)));
        assert!(t.order().voice.iter().all(|v| v.pitch < 0x4000 && v.left < 0x4000 && v.right < 0x4000));
    }
    assert!(refused > 1000, "{refused}");
}

#[test]
fn every_rule_of_the_file_is_checked() {
    let good = file(&full());
    let s = Shelf::open(&good).unwrap();
    let (tones, names, parts) = (32, 32 + 16 * 80, 32 + 16 * 80 + 12 * full().names.len());
    let [first, sectors, takes, ..] = s.part(0);
    let (head, room) = (first * SECTOR, s.part(1)[0] * SECTOR);
    let map = room + 16 * s.part(1)[2];
    let u = |v: u32| v.to_le_bytes().to_vec();
    let h = |v: u16| v.to_le_bytes().to_vec();
    let refused = [
        ("version 1", 4, u(1), "sounds: not a version 2 file"),
        ("too many tones", 8, u(1025), "sounds: table out of range"),
        ("no distance", tones, h(2000), "sounds: bad tone"),
        ("weighs nothing", tones + 9, vec![0], "sounds: bad tone"),
        ("no pitch", tones + 14, h(0), "sounds: bad tone"),
        ("a sound that is not there", names + 6, h(80), "sounds: name of no sound"),
        ("a surface that is not there", parts - 12 + 6, h(16), "sounds: name of no sound"),
        ("names in disorder", names, u(600), "sounds: names out of order"),
        ("a part before the table's end", parts, u(0), "sounds: bank out of range"),
        ("a part behind the file", parts, u(100_000), "sounds: bank out of range"),
        ("too many recordings", parts + 8, u(0x1001), "sounds: bank out of range"),
        ("data that is no multiple of 64", parts + 16, u(s.part(0)[4] as u32 - 16), "sounds: bank out of range"),
        ("a recording of no sound", head, u(80), "sounds: recordings out of order"),
        ("recordings in disorder", head, u(5), "sounds: recordings out of order"),
        ("too slow", head + 4, u(3999), "sounds: bad rate"),
        ("too fast", head + 4, u(48001), "sounds: bad rate"),
        ("between two blocks", head + 8, u(8), "sounds: recording out of range"),
        ("empty", head + 12, u(0), "sounds: recording out of range"),
        ("behind the data", head + 8, u(s.part(0)[4] as u32), "sounds: recording out of range"),
        ("more cubes than fit", map + 20, u(5), "sounds: map out of range"),
        ("more ground than fits", map + 24, [u(64), u(64)].concat(), "sounds: map out of range"),
        ("a usual surface that is not there", map + 32, u(16), "sounds: map out of range"),
        ("cubes of no size", map + 36, u(0), "sounds: map out of range"),
        ("an unknown flag of a tone", tones + 10, vec![8], "sounds: bad tone"),
        ("a loop that something makes", names - 16 * 80 + 10, vec![LOOPS], "sounds: a loop would never end"),
        ("sources for everywhere", parts + 20, u(1), "sounds: bank out of range"),
        ("more sources than fit", parts + 32 + 20, u(0x1000), "sounds: bank out of range"),
    ];
    assert!(takes > 1 && sectors > 0 && s.word(parts - 12) == 500);
    for (what, at, bytes, why) in refused {
        let mut bad = good.clone();
        bad[at..at + bytes.len()].copy_from_slice(&bytes);
        assert_eq!(Shelf::open(&bad).and_then(|mut s| s.take(1)).err().as_deref(), Some(why), "{what}");
    }
}

/// A door that is heard in the next room too goes on; what lies in the bank of the room that is left ends, and what waits there never begins.
#[test]
fn who_leaves_a_room_hears_nothing_of_it_any_more() {
    let made = Made {
        tones: vec![PLAIN; 3],
        names: vec![(1, OPENS, 100, 0, 0), (2, OPENS, 100, 1, 0), (3, OPENS, 100, 2, 300)],
        parts: vec![Part { takes: vec![(0, 2000)], map: vec![], ..Default::default() }, Part { takes: vec![(1, 2000), (2, 2000)], map: map(&[1 << 4 | 3], 2, None), own: vec![([0.0; 3], 1, 5, 0, 0)] }],
    };
    let mut s = Shelf::open(&file(&made)).unwrap();
    s.take(1).unwrap();
    let l = Listener::default();
    (1..4).for_each(|what| assert!(s.play(l, at(what, OPENS, 10.0))));
    s.sent();
    let of = |s: &Shelf, kind: u32| s.voices().iter().find(|v| v.1.kind == 256 + kind).map(|v| v.0);
    let (door, chest) = (of(&s, 0).unwrap(), of(&s, 1).unwrap());
    assert_eq!(s.surface([10.0; 3], [0.0, 0.0, 1.0]), 3);
    assert!(s.refers(1) >= 3 && s.refers(0) > 0, "recordings, the map, and sources");
    s.leave();
    assert!(s.refers(1) == 0 && s.refers(0) > 0, "its memory is given away");
    let o = s.order();
    assert_eq!((o.start, o.stop), (0, ((1 << VOICES) - 1) & !(1 << door)), "all end but the door");
    assert_ne!(door, chest);
    assert!(of(&s, 0) == Some(door) && of(&s, 1).is_none());
    assert_eq!(s.surface([10.0; 3], [0.0, 0.0, 1.0]), 0);
    s.sent();
    s.play(l, at(2, OPENS, 10.0));
    assert!((0..40).all(|_| s.step(l, 0.02).start == 0), "nothing of that room begins");
}

#[test]
fn our_own_sounds_stand_for_what_happens() {
    let mut step = 0;
    let mut ask = |h: Happening| unsafe { bnk_noise(&h, &mut step) };
    let body = 0xff00_0003;
    assert_eq!(ask(Happening { cue: 6, mine: true, ..Default::default() }), 0);
    assert_eq!(ask(Happening { cue: HITS, on: body, ..Default::default() }), 2);
    assert_eq!(ask(Happening { cue: HITS, on: 5, ..Default::default() }), 5);
    assert_eq!(ask(Happening { cue: HITS, on: 0xff00_ffff, mine: true, ..Default::default() }), 6);
    let (a, b) = (ask(Happening { cue: STEP, mine: true, ..Default::default() }), ask(Happening { cue: STEP + 16, mine: true, ..Default::default() }));
    assert!((9..13).contains(&a) && (9..13).contains(&b) && a != b);
    assert_eq!(ask(Happening { cue: OPENS, ..Default::default() }), -1);
}

// ---- What is heard by itself.

/// Tones 0 to 9 loop, 10 to 19 do not, and 19 is as loud everywhere. A room with these sources.
fn by_itself(own: Vec<([f32; 3], u16, u8, u8, u32)>) -> Shelf {
    let tones = (0..20).map(|i| Tone { flags: match i { 0..10 => LOOPS, 19 => FLAT, _ => 0 }, ..PLAIN }).collect();
    let made = Made { tones, names: vec![], parts: vec![Part::default(), Part { takes: (0..20).map(|t| (t, 400 + 40 * t as usize)).collect(), own, ..Default::default() }] };
    let mut s = Shelf::open(&file(&made)).unwrap();
    s.take(1).unwrap();
    s
}
fn stand(x: f32, tone: u16) -> ([f32; 3], u16, u8, u8, u32) {
    ([x, 0.0, 0.0], tone, 0, 0, 0)
}
/// Where the recording of a tone begins.
fn begins(s: &Shelf, tone: usize) -> u32 {
    SPU_FIRST + s.word(s.part(1)[0] * SECTOR + 16 * tone + 8) as u32
}

/// Follows the voices of the loops as the SPU2 does: which sound, how loud, and whether anything of it could click.
#[derive(Default)]
struct Ears {
    on: [Option<u32>; GOING],
    loud: [[u16; 2]; GOING],
    began: usize,
    ended: usize,
}
impl Ears {
    fn hear(&mut self, o: &Order) {
        for i in 0..GOING {
            let (v, bit) = (o.voice[SHOTS + i], 1 << (SHOTS + i));
            let now = [v.left, v.right];
            assert_eq!(o.start & o.stop & bit, 0, "both at once could cancel each other");
            if o.start & bit != 0 {
                assert!(self.on[i].is_none() || self.loud[i].iter().all(|l| *l < 20), "voice {i} was taken while it was heard: {:?}", self.loud[i]);
                assert_eq!(now, [0, 0], "voice {i} begins with nothing");
                self.on[i] = Some(v.address);
                self.began += 1;
            } else if o.stop & bit != 0 {
                assert!(self.loud[i].iter().all(|l| *l < 20), "voice {i} ended at {:?}", self.loud[i]);
                self.on[i] = None;
                self.ended += 1;
            } else if self.on[i].is_some() {
                assert_eq!(self.on[i], Some(v.address), "voice {i} changed its sound without beginning anew");
                for (a, b) in now.iter().zip(self.loud[i]) {
                    assert!(a.abs_diff(b) < 0x4000 / 7, "voice {i} went from {b} to {a} at once");
                }
            }
            self.loud[i] = if self.on[i].is_some() { now } else { [0, 0] };
        }
    }
    fn tones(&self, s: &Shelf) -> BTreeSet<usize> {
        self.on[2..].iter().flatten().map(|a| (0..20).find(|t| begins(s, *t) == *a).unwrap()).collect()
    }
}

#[test]
fn loops_begin_and_end_without_a_click() {
    let own = (0..40).map(|i| stand(i as f32 * 150.0, i % 9)).chain([([0.0; 3], 9, 0, BED, 0)]).collect();
    let s = by_itself(own);
    let mut random = Chance(3);
    let (mut ears, mut x, mut to) = (Ears::default(), 0.0f32, 3000.0f32);
    for turn in 0..30000 {
        if (x - to).abs() < 20.0 {
            to = random.next(6000) as f32;
        }
        x += if to > x { 15.0 } else { -15.0 };
        ears.hear(&s.air(Listener { at: [x, 50.0, 0.0], yaw: turn as f32 * 0.03 }, 0.02, turn / 300 % 2 == 1, 0));
    }
    assert!(ears.began > 100 && ears.ended > 90, "{} and {}", ears.began, ears.ended);
    assert!(ears.on[0].is_some() && ears.on[1] == ears.on[0], "the air has two voices and keeps them");
}

#[test]
fn the_loudest_loops_have_the_voices() {
    // Seven tones, each further away; the first is there three times.
    let own = vec![stand(300.0, 0), stand(320.0, 0), stand(340.0, 0), stand(500.0, 1), stand(700.0, 2), stand(900.0, 3), stand(1100.0, 4), stand(1300.0, 5), stand(2200.0, 6)];
    let s = by_itself(own);
    let mut ears = Ears::default();
    let wait = |ears: &mut Ears, x: f32| (0..200).for_each(|_| ears.hear(&s.air(Listener { at: [x, 0.0, 0.0], yaw: 0.0 }, 0.02, false, 0)));
    wait(&mut ears, 0.0);
    assert_eq!(ears.tones(&s), BTreeSet::from([0, 1, 2]), "one voice each");
    // A little nearer to another one changes nothing: they would go to and fro.
    wait(&mut ears, 612.0);
    assert_eq!(ears.tones(&s), BTreeSet::from([0, 1, 2]));
    wait(&mut ears, 1200.0);
    assert_eq!(ears.tones(&s), BTreeSet::from([3, 4, 5]));
    wait(&mut ears, 6000.0);
    assert_eq!(ears.tones(&s), BTreeSet::new(), "nothing is near, no voice is used");
    // The voice is as loud as its sound is there.
    wait(&mut ears, 2200.0);
    let voice = (2..GOING).find(|i| ears.on[*i] == Some(begins(&s, 6))).unwrap();
    let loud = ears.loud[voice].iter().map(|v| (f32::from(*v) / 16383.0).powi(2)).sum::<f32>().sqrt();
    assert!((loud - 0.6).abs() < 0.01, "{loud}");
    // The row of the options for sounds is for loops too.
    let ask = |s: &Shelf| s.air(Listener { at: [2200.0, 0.0, 0.0], yaw: 0.0 }, 0.02, false, 0);
    let usual = ask(&s).voice[SHOTS + voice];
    unsafe { bnk_loud(s.raw, 0.5) };
    let half = ask(&s).voice[SHOTS + voice];
    assert!(usual.left > 1000 && (half.left * 2).abs_diff(usual.left) <= 2 && (half.right * 2).abs_diff(usual.right) <= 2);
    assert_eq!(half.pitch, usual.pitch);
}

#[test]
fn what_is_gone_is_heard_no_more_and_all_give_way_to_speech() {
    let s = by_itself(vec![([100.0, 0.0, 0.0], 0, 0, 0, 7), ([0.0; 3], 9, 0, BED, 0), ([50.0, 0.0, 0.0], 12, 100, 0, 7)]);
    let l = Listener::default();
    let mut ears = Ears::default();
    let run = |ears: &mut Ears, spoken: bool, gone: u32, n: usize| (0..n).map(|_| { let o = s.air(l, 0.02, spoken, gone); ears.hear(&o); (o.start & 0xffff).count_ones() }).sum::<u32>();
    assert!(run(&mut ears, false, 0, 500) > 3);
    let before = ears.loud;
    assert!(before[0][0] > 4 * before[0][1] - 40 && before[1][1] > 4 * before[1][0] - 40 && before[0][0] > 5000, "one side each: {before:?}");
    run(&mut ears, true, 0, 100);
    for i in 0..3 {
        assert!((f32::from(ears.loud[i][0]) / f32::from(before[i][0]) - CALM).abs() < 0.02, "{:?} was {before:?}", ears.loud);
    }
    run(&mut ears, false, 7, 200);
    assert_eq!(ears.tones(&s), BTreeSet::new());
    assert_eq!(run(&mut ears, false, 7, 500), 0, "what does not loop is silent too");
    run(&mut ears, false, 0, 200);
    assert_eq!(ears.tones(&s), BTreeSet::from([0]));
}

#[test]
fn now_and_then_is_as_often_as_said_and_never_much_at_once() {
    let l = Listener::default();
    let count = |own: Vec<([f32; 3], u16, u8, u8, u32)>| {
        let s = by_itself(own);
        let (mut n, mut most) = (0, 0);
        for _ in 0..50_000 {
            n += (s.air(l, 0.02, false, 0).start & 0xffff).count_ones();
            most = most.max(s.voices().len());
        }
        (n, most)
    };
    // A thousand seconds.
    let (n, _) = count(vec![([200.0, 0.0, 0.0], 10, 20, 0, 0)]);
    assert!((150..250).contains(&n), "{n}");
    assert_eq!(count(vec![([2100.0, 0.0, 0.0], 10, 100, 0, 0)]).0, 0, "out of reach");
    assert_eq!(count(vec![([2100.0, 0.0, 0.0], 19, 100, 0, 0)]).0, 0, "out of reach, though it would be as loud there");
    assert!(count(vec![([1900.0, 0.0, 0.0], 19, 100, 0, 0)]).0 > 500);
    let (n, most) = count((0..200).map(|i| ([i as f32, 0.0, 0.0], 10 + i as u16 % 10, 50, 0, 0)).collect());
    assert!(n > 500 && most == 4, "{n}, {most}");
    // Of what is far off one at most in ten seconds.
    let (n, _) = count((0..10).map(|i| ([0.0; 3], 10 + i, 90, AROUND, 0)).collect());
    assert!((90..=101).contains(&n), "{n}");
}

#[test]
fn who_leaves_a_room_hears_no_loop_of_it() {
    let mut s = by_itself(vec![stand(100.0, 0), ([0.0; 3], 9, 0, BED, 0)]);
    let l = Listener::default();
    (0..200).for_each(|_| { s.air(l, 0.02, false, 0); });
    s.leave();
    let o = s.air(l, 0.02, false, 0);
    assert_eq!((o.start, o.stop >> SHOTS), (0, (1 << GOING) - 1));
    for _ in 0..200 {
        let o = s.air(l, 0.02, false, 0);
        assert!(o.start == 0 && o.voice[SHOTS..].iter().all(|v| v.left == 0 && v.right == 0));
    }
    // Left and entered between two pictures: what begins anew is not stopped by the same order.
    s.take(1).unwrap();
    (0..200).for_each(|_| { s.air(l, 0.02, false, 0); });
    s.leave();
    s.take(1).unwrap();
    let o = s.air(l, 0.02, false, 0);
    assert!(o.start >> SHOTS & 1 == 1 && o.start & o.stop == 0, "{:x} and {:x}", o.start, o.stop);
}

#[test]
fn a_loop_is_marked_as_one() {
    let tones = vec![Tone { flags: LOOPS, ..PLAIN }, PLAIN];
    let good = file(&Made { tones, names: vec![], parts: vec![Part { takes: vec![(0, 6), (1, 6)], ..Default::default() }, Part { own: vec![stand(1.0, 0), ([0.0; 3], 1, 5, 0, 0)], ..Default::default() }] });
    let s = Shelf::open(&good).unwrap();
    let ([first, sectors, ..], own) = (s.part(0), s.part(1)[0] * SECTOR);
    let data = (first + sectors) * SECTOR;
    let blocks = [(1, 2), (1, 0), (0, 0x10), (17, 0), (17, 6), (17, 3), (81, 1), (81, 2), (81, 7), (97, 4), (177, 3)];
    let sources = [(12, 9, "sounds: bad source"), (12, 1, "sounds: a source is a loop or it is not"), (14, 1, "sounds: a source is a loop or it is not"), (15, 3, "sounds: bad source"), (34, 0, "sounds: a source is a loop or it is not"), (34, 101, "sounds: bad source"), (3, 0x7f, "sounds: bad source")];
    for (at, v, why) in blocks.map(|(at, v)| (data + at, v, "sounds: bad block")).into_iter().chain(sources.map(|(at, v, why)| (own + at, v, why))) {
        let mut bad = good.clone();
        bad[at] = v;
        assert_eq!(Shelf::open(&bad).and_then(|mut s| s.take(1)).err().as_deref(), Some(why), "byte {} is {v}", at);
    }
}

#[test]
fn a_loop_goes_on_from_the_nearest_that_has_it() {
    // Two with the same hum: the voice goes over to the other one, and is as loud as that is.
    let s = by_itself(vec![stand(0.0, 0), stand(1500.0, 0), ([600.0, 0.0, 0.0], 1, 0, 0, 7)]);
    let mut ears = Ears::default();
    let mut x = 100.0f32;
    let loud = |ears: &Ears, tone: usize| {
        let i = (2..GOING).find(|i| ears.on[*i] == Some(begins(&s, tone))).unwrap();
        ears.loud[i].iter().map(|v| (f32::from(*v) / 16383.0).powi(2)).sum::<f32>().sqrt()
    };
    let wait = |ears: &mut Ears, x: f32, gone: u32, n: usize| (0..n).for_each(|_| ears.hear(&s.air(Listener { at: [x, 0.0, 0.0], yaw: std::f32::consts::FRAC_PI_2 }, 0.02, false, gone)));
    wait(&mut ears, x, 0, 200);
    let before = loud(&ears, 0);
    while x < 1400.0 {
        x += 10.0;
        wait(&mut ears, x, 0, 1);
    }
    wait(&mut ears, x, 0, 200);
    assert_eq!(ears.began, 2, "the same voices all the way");
    assert!((loud(&ears, 0) - before).abs() < 0.01, "{} was {before}", loud(&ears, 0));
    // Gone for a moment, and there again before it was silent: it comes back without beginning anew.
    let before = loud(&ears, 1);
    wait(&mut ears, x, 7, 26);
    assert!(loud(&ears, 1) < 0.5 * before);
    wait(&mut ears, x, 0, 200);
    assert!(ears.began == 2 && (loud(&ears, 1) - before).abs() < 0.01, "{}, {} was {before}", ears.began, loud(&ears, 1));
}

#[test]
fn the_air_has_its_second_voice_half_a_round_later() {
    let s = by_itself(vec![([0.0; 3], 9, 0, BED, 0)]);
    let (mut first, mut second) = (None, None);
    for i in 0..5000 {
        let o = s.air(Listener::default(), 0.02, false, 0);
        if o.start >> SHOTS & 1 == 1 {
            first = Some((i, 760.0 * 28.0 / (f32::from(o.voice[SHOTS].pitch) * 48000.0 / 4096.0)));
        }
        if o.start >> (SHOTS + 1) & 1 == 1 {
            second = Some(i);
        }
    }
    let ((first, round), second) = (first.unwrap(), second.unwrap());
    let later = (second - first) as f32 * 0.02 / round;
    assert!((0.4..0.6).contains(&later), "{later} of a round of {round} s");
}
