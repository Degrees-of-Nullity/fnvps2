//! What a game sounds like, played on the PC with the disc's own SOUNDS.DAT and SPEECH.DAT: the engine decides which voice plays what, and a
//! model of the SPU2 plays it. So it can be measured, and with a WAV file listened to.

use crate::playing::Playing;
use crate::{said, Aligned};
use std::ffi::{c_char, c_int, c_void};

/// Samples a second of what comes out.
pub const RATE: usize = 48000;
const SHOTS: usize = 16;
const VOICES: usize = 21;
const SPU_FIRST: usize = 0x6000;
const SECTOR: usize = 2048;
const HAPPENS: usize = 32;
/// The ring of music in the SPU2.
const MUSIC: std::ops::Range<usize> = 0x190000..0x1a0000;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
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
/// Something that was to be heard.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Event {
    /// `Cue` in runtime/core/bank.h, without its surface.
    pub cue: u32,
    pub what: u32,
    pub on: u32,
    pub far: f32,
    /// The file has a sound for it.
    pub known: i32,
    /// It began at once.
    pub began: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Stream {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    start: u32,
    stop: u32,
}
enum Raw {}
extern "C" {
    fn hearing_new() -> *mut Raw;
    fn hearing_free(h: *mut Raw);
    fn hearing_open(h: *mut Raw, file: *const c_void, bytes: u32, size: u32) -> *const c_char;
    fn hearing_room(h: *mut Raw, p: *const c_void) -> c_int;
    fn hearing_blocks(h: *const Raw, part: u32, head: *const c_void, data: *const c_void) -> *const c_char;
    fn hearing_take(h: *mut Raw, part: u32, head: *const c_void) -> *const c_char;
    fn hearing_step(h: *mut Raw, p: *const c_void, dt: f32, spoken: bool, out: *mut Order, events: *mut Event, dropped: *mut u32) -> c_int;
    fn hearing_music(h: *mut Raw, p: *const c_void, dt: f32, spoken: bool, at: u32, set: *mut Stream, data: *mut u8, to: *mut u32, tune: *mut c_int) -> u32;
    fn hearing_speech(p: *const c_void, at: *const f32, everywhere: bool, sides: *mut f32);
    fn hearing_line(p: *const c_void, i: c_int, clip: *mut u32, at: *mut f32) -> c_int;
}

fn word(d: &[u8], at: usize) -> usize {
    d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four bytes")) as usize)
}

const FILTERS: [[i32; 2]; 5] = [[0, 0], [60, 0], [115, -52], [98, -55], [122, -60]];
/// A voice: decoding, pitch, end and loop marks.
#[derive(Clone, Default)]
struct Sounding {
    on: bool,
    /// Falls after a stop, in about 40 thousandths of a second.
    release: f32,
    stops: bool,
    next: usize,
    again: usize,
    before: [i32; 2],
    samples: [i16; 28],
    at: f32,
    step: f32,
    sides: [f32; 2],
}
impl Sounding {
    fn begin(&mut self, at: usize) {
        *self = Sounding { on: true, release: 1.0, next: at, again: at, at: 28.0, step: self.step, sides: self.sides, ..Default::default() };
    }
    fn next(&mut self, memory: &[u8]) -> [f32; 2] {
        if !self.on {
            return [0.0; 2];
        }
        while self.at >= 28.0 {
            let Some(b) = memory.get(self.next..self.next + 16) else {
                self.on = false;
                return [0.0; 2];
            };
            self.at -= 28.0;
            if b[1] & 4 != 0 {
                self.again = self.next;
            }
            let k = FILTERS[usize::from(b[0] >> 4).min(4)];
            for i in 0..28 {
                let n = i32::from((b[2 + i / 2] >> (4 * (i % 2))) << 4) << 24 >> 28;
                let v = ((n << 12 >> (b[0] & 15)) + ((self.before[0] * k[0] + self.before[1] * k[1] + 32) >> 6)).clamp(-32768, 32767);
                self.before = [v, self.before[0]];
                self.samples[i] = v as i16;
            }
            self.next = match b[1] & 3 {
                1 => usize::MAX - 16,
                3 => self.again,
                _ => self.next + 16,
            };
        }
        if self.stops {
            self.release -= 1.0 / (0.04 * RATE as f32);
            if self.release <= 0.0 {
                self.on = false;
                return [0.0; 2];
            }
        }
        let v = f32::from(self.samples[self.at as usize]) / 32768.0 * self.release;
        self.at += self.step;
        self.sides.map(|s| s * v)
    }
}

/// What is wrong with a file of version 2 (format/sounds.md), or with any of its parts, if anything.
pub fn check(sounds: &[u8]) -> Result<(), String> {
    let mut h = Hearing::new(sounds, vec![])?;
    (1..=word(sounds, 16)).try_for_each(|part| h.take(part))
}

/// One picture of sound: speech, and everything else.
#[derive(Default)]
pub struct Heard {
    pub speech: Vec<[f32; 2]>,
    /// What happens, and what is heard now and then.
    pub rest: Vec<[f32; 2]>,
    /// Loops.
    pub air: Vec<[f32; 2]>,
    pub music: Vec<[f32; 2]>,
    /// Which piece, or -1.
    pub tune: i32,
    pub events: Vec<Event>,
    /// Voices in use, and sounds that got none since the beginning.
    pub voices: usize,
    pub dropped: u32,
    pub speaks: bool,
}

pub struct Hearing {
    raw: *mut Raw,
    sounds: Aligned,
    speech: Vec<u8>,
    memory: Vec<u8>,
    voices: Vec<Sounding>,
    line: Sounding,
    music: Sounding,
    clip: Vec<u8>,
    place: Option<[f32; 3]>,
}
impl Drop for Hearing {
    fn drop(&mut self) {
        // SAFETY: made by hearing_new.
        unsafe { hearing_free(self.raw) }
    }
}
impl Hearing {
    pub fn new(sounds: &[u8], speech: Vec<u8>) -> Result<Hearing, String> {
        // SAFETY: the file stays as long as what is made of it.
        let mut h = Hearing { raw: unsafe { hearing_new() }, sounds: Aligned::new(sounds), speech, memory: vec![0; 2 << 20], voices: vec![Sounding::default(); VOICES], line: Sounding::default(), music: Sounding::default(), clip: vec![], place: None };
        let table = word(sounds, 20) * SECTOR;
        said(unsafe { hearing_open(h.raw, h.sounds.at(), table.min(sounds.len()) as u32, sounds.len() as u32) })?;
        h.take(0)?;
        Ok(h)
    }
    fn take(&mut self, part: usize) -> Result<(), String> {
        let d = self.sounds.bytes();
        let entry = |p: usize, i: usize| word(d, 32 + 16 * word(d, 8) + 12 * word(d, 12) + 32 * p + 4 * i);
        if part > word(d, 16) {
            return Err("no sounds for this room".into());
        }
        let (first, bytes) = (entry(part, 0) * SECTOR, entry(part, 4));
        // SAFETY: the file has passed its check, so this lies inside.
        said(unsafe { hearing_take(self.raw, part as u32, d[first..].as_ptr().cast()) })?;
        let (to, from) = (SPU_FIRST + if part > 0 { entry(0, 4) } else { 0 }, first + entry(part, 1) * SECTOR);
        // SAFETY: the same.
        said(unsafe { hearing_blocks(self.raw, part as u32, d[first..].as_ptr().cast(), d[from..].as_ptr().cast()) })?;
        self.memory[to..to + bytes].copy_from_slice(&d[from..from + bytes]);
        Ok(())
    }

    /// After every step of the game.
    pub fn step(&mut self, p: &Playing, seconds: f32) -> Result<Heard, String> {
        let game: *const c_void = p.raw();
        // SAFETY: the game lives, and the lists have room for all that one step can bring.
        let room = unsafe { hearing_room(self.raw, game) };
        if room >= 0 {
            self.take(room as usize + 1)?;
        }
        let (mut order, mut events, mut dropped) = (Order::default(), [Event::default(); HAPPENS], 0);
        let count = unsafe { hearing_step(self.raw, game, seconds, self.line.on, &mut order, events.as_mut_ptr(), &mut dropped) };
        for i in 0..p.state().heard {
            let (mut clip, mut at) = (0, [0.0; 3]);
            match unsafe { hearing_line(game, i, &mut clip, at.as_mut_ptr()) } {
                2 => self.line.stops = true,
                how => self.speak(clip as usize, (how == 1).then_some(at)),
            }
        }
        for (i, v) in self.voices.iter_mut().enumerate() {
            let o = order.voice[i];
            if order.stop >> i & 1 == 1 {
                v.stops = true;
            }
            if order.start >> i & 1 == 1 {
                v.begin(o.address as usize);
            }
            if !v.stops {
                v.sides = [o.left, o.right].map(|s| f32::from(s) / 16384.0);
                v.step = f32::from(o.pitch) / 4096.0;
            }
        }
        unsafe { hearing_speech(game, self.place.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()), self.place.is_none(), self.line.sides.as_mut_ptr()) };
        let (mut set, mut data, mut to, mut tune) = (Stream::default(), [0u8; 4096], 0, -1);
        let at = self.music.next.wrapping_sub(MUSIC.start) as u32;
        // SAFETY: the stream gives one part at most.
        let bytes = unsafe { hearing_music(self.raw, game, seconds, self.line.on, at, &mut set, data.as_mut_ptr(), &mut to, &mut tune) } as usize;
        let to = MUSIC.start + to as usize;
        assert!(to + bytes <= MUSIC.end, "music leaves its memory");
        self.memory[to..to + bytes].copy_from_slice(&data[..bytes]);
        if set.stop != 0 {
            self.music.on = false; // it is silent by now
        }
        (self.music.sides, self.music.step) = ([set.left, set.right].map(|s| f32::from(s) / 16384.0), f32::from(set.pitch) / 4096.0);
        if set.start != 0 {
            self.music.begin(MUSIC.start);
        }
        let samples = (seconds * RATE as f32).round() as usize;
        let mut out = Heard { events: events[..count as usize].to_vec(), voices: self.voices.iter().filter(|v| v.on).count(), dropped, speaks: self.line.on, tune, ..Heard::default() };
        for _ in 0..samples {
            out.speech.push(self.line.next(&self.clip));
            let mut sums = [[0.0f32; 2]; 2];
            for (i, v) in self.voices.iter_mut().enumerate().filter(|v| v.1.on) {
                let (s, sum) = (v.next(&self.memory), &mut sums[usize::from(i >= SHOTS)]);
                *sum = [sum[0] + s[0], sum[1] + s[1]];
            }
            out.rest.push(sums[0]);
            out.air.push(sums[1]);
            out.music.push(self.music.next(&self.memory));
        }
        Ok(out)
    }

    fn speak(&mut self, clip: usize, at: Option<[f32; 3]>) {
        self.line.on = false;
        self.place = at;
        if clip >= word(&self.speech, 8) {
            return; // only a text
        }
        let d = &self.speech[word(&self.speech, 16 + 4 * clip) * SECTOR..];
        let (bytes, rate, mouths) = (word(d, 8), word(d, 12) & 0xffff, word(d, 12) >> 16);
        let from = (16 + mouths).next_multiple_of(16);
        self.clip = d[from..from + bytes].to_vec();
        self.line.step = rate as f32 / RATE as f32;
        self.line.begin(0);
    }
}

/// A name for a cue.
#[must_use]
pub fn cue(n: u32) -> &'static str {
    const NAMES: [&str; 18] = ["asked for", "opens", "closes", "used", "taken", "dropped", "fires", "fires there", "empty", "reloads", "drawn", "put away", "by itself", "notices", "attacks", "hurt", "dies", ""];
    match n {
        20..24 => "foot of a creature",
        24..32 => "menu",
        32..48 => "hits",
        48..80 => "step",
        n => NAMES.get(n as usize).unwrap_or(&""),
    }
}
