//! The console's reader (`runtime/core/shapes.cpp`) as the judge, and what a file says when it is read back.

use crate::file::NONE;
use crate::{ground, Name, SECTOR};
use rayon::prelude::*;
use room::packet::BATCH;
use std::collections::{BTreeSet, HashMap};
use std::ffi::{c_char, CStr};
use std::path::Path;

extern "C" {
    fn shapesfile_index(file: *const u8, size: u64, file_size: u64) -> *const c_char;
    fn shapesfile_unit(file: *const u8, at: u32, payload: *const u8, size: u64) -> *const c_char;
    fn shapesfile_work(file: *const u8) -> u64;
    fn shapesfile_whole(file: *const u8, file_size: u64, work: *mut u8) -> *const c_char;
    fn shapesfile_unpack(file: *const u8, at: u32, replica: u32, memory: *mut u8) -> bool;
    fn shapesfile_make(file: *const u8, at: u32, from: *const u8, to: *mut u8) -> bool;
    fn shapesfile_corner(payload: *const u8, batch: *const u8, k: u32, position: *mut f32, uv: *mut f32, color: *mut u8);
}

fn said(why: *const c_char) -> Result<(), String> {
    // SAFETY: the reader gives null or one of its own messages, which are there for ever.
    if why.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(why) }.to_string_lossy().into_owned()) }
}

/// Bytes that begin where a word does, as the reader is promised.
#[derive(Default)]
pub struct Bytes {
    words: Vec<u64>,
    count: usize,
}

impl Bytes {
    #[must_use]
    pub fn zeros(count: usize) -> Bytes {
        Bytes { words: vec![0; count.div_ceil(8).max(1)], count }
    }
    pub fn of(bytes: &[u8]) -> Bytes {
        let mut b = Bytes::zeros(bytes.len());
        b.as_mut().copy_from_slice(bytes);
        b
    }
    pub fn read(file: &Path) -> Result<Bytes, String> {
        let say = |e: std::io::Error| format!("{}: {e}", file.display());
        let mut f = std::fs::File::open(file).map_err(say)?;
        let mut b = Bytes::zeros(f.metadata().map_err(say)?.len() as usize);
        std::io::Read::read_exact(&mut f, b.as_mut()).map_err(say)?;
        Ok(b)
    }
}
impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: the words are at least as many bytes, and any bytes will do.
        unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast(), self.count) }
    }
}
impl AsMut<[u8]> for Bytes {
    fn as_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts_mut(self.words.as_mut_ptr().cast(), self.count) }
    }
}

/// What the reader says of a whole file: its index, every copy of every unit, what each place draws, and whether every place fits in the store; and
/// whether every patch of the ground comes out as its entry says, made by the console's code and by that of the writer.
pub fn whole(file: &Bytes) -> Result<(), String> {
    let f = file.as_ref();
    let size = f.len() as u64;
    // SAFETY: the reader looks at nothing beyond `size`, and at the work only up to what it asks for, once the index is right.
    unsafe {
        said(shapesfile_index(f.as_ptr(), size, size))?;
        let mut work = Bytes::zeros(shapesfile_work(f.as_ptr()) as usize);
        said(shapesfile_whole(f.as_ptr(), size, work.as_mut().as_mut_ptr()))?;
    }
    let r = Read::new(file)?;
    (0..r.units.len() as u32).into_par_iter().filter(|&at| r.units[at as usize].made).try_for_each(|at| {
        let (u, made) = (r.units[at as usize], r.payload(at, 0)?);
        r.unit(at, &made).map_err(|e| format!("the console makes the ground {:x}, and its reader says: {e}", u.key))?;
        let [x, y] = [u.key >> 16 & 255, u.key >> 24].map(|v| v as i16 - 128);
        let name = Name::Ground(x, y, (u.key >> 8) as u8, 1 << (u.key >> 1 & 127), u.key & 1 == 1);
        let from = r.source(at)?;
        if ground::patch(name, from.as_ref())? == made.as_ref() { Ok(()) } else { Err(format!("the two makers of the ground differ in {name:?}")) }
    })?;
    order(&r)?;
    under(&r)?;
    pictures(&r)
}

/// Whether the units that each place names rise, and its things do not fall and are larger than the units of its ground: a console walks through two
/// places at once by these numbers, and what it does not meet there fades out and in although it stays. The reader asks for it too.
pub fn order(r: &Read) -> Result<(), String> {
    (0..r.units.len() as u32).into_par_iter().filter(|&i| r.units[i as usize].kind == 6).try_for_each(|list| {
        for e in Read::entries(&r.payload(list, 0)?) {
            if e.units.windows(2).any(|u| u[0] >= u[1]) { return Err(format!("the units that the place {:?} names do not rise", e.square)) }
            let ground = e.units.iter().rfind(|&&u| r.units[u as usize].kind == 3).map_or(0, |u| u + 1);
            let things: Vec<u32> = e.drawn().ok_or(format!("the uses of the place {:?} do not end where they should", e.square))?.into_iter().map(|u| u.0).collect();
            if things.first().is_some_and(|t| *t < ground) { return Err(format!("the place {:?} draws {:08x}, which is not larger than the units of its ground", e.square, things[0])) }
            if things.windows(2).any(|t| t[0] > t[1]) { return Err(format!("the things of the place {:?} fall", e.square)) }
        }
        Ok(())
    })
}

/// Whether each place names the near patch of the ground right under it: nobody may stand over a hole, not even when a rock lies between. Where the file
/// has no ground there is none to name.
pub fn under(r: &Read) -> Result<(), String> {
    let table = r.word(164) as usize;
    if table == 0 { return Ok(()) }
    let [low_x, low_y, across, down] = [0, 4, 8, 12].map(|k| i64::from(r.word(table + k) as i32));
    let there = |x: i64, y: i64| x >= low_x && y >= low_y && x < low_x + across && y < low_y + down && r.word(table + 16 + ground::COARSE * ((y - low_y) * across + x - low_x) as usize + 44) >> 8 & 255 == 1;
    let part = f64::from(f32::from_bits(r.word(16))) / 4.0;
    let place = f64::from(f32::from_bits(r.word(12)));
    (0..r.units.len() as u32).into_par_iter().filter(|&i| r.units[i as usize].kind == 6).try_for_each(|list| {
        for e in Read::entries(&r.payload(list, 0)?) {
            let [x, y] = [e.square.0, e.square.1].map(|v| ((f64::from(v) + 0.5) * place / part).floor() as i64);
            let (cell, patch) = ((x.div_euclid(4), y.div_euclid(4)), y.rem_euclid(4) * 4 + x.rem_euclid(4));
            let key = ((cell.1 + 128) << 24 | (cell.0 + 128) << 16 | patch << 8) as u32;
            let named = e.units.iter().map(|&u| r.units[u as usize]).any(|u| u.kind == 3 && u.key >> 8 == key >> 8 && u.key & 1 == 0);
            if there(cell.0, cell.1) && !named { return Err(format!("the place {:?} does not name the ground under it", e.square)) }
        }
        Ok(())
    })
}

/// Whether each place names the picture of every batch that it draws, and in one size only. The reader does not look at this: a console would draw
/// another size that is there by chance, or nothing.
fn pictures(r: &Read) -> Result<(), String> {
    let word = |p: &Bytes, at: usize| u32::from_le_bytes(p.as_ref()[at..at + 4].try_into().expect("four bytes"));
    let real = |at: usize| f64::from(f32::from_bits(r.word(at)));
    // Of a shape what each of its parts shows, of ground all of it.
    let of: Vec<Vec<BTreeSet<u32>>> = (0..r.units.len() as u32).into_par_iter().map(|at| {
        let u = r.units[at as usize];
        let batches = |p: &Bytes, table: usize, first: u32, n: u32| (first..first + n).map(|b| word(p, table + BATCH * b as usize)).filter(|t| *t != NONE).collect();
        Ok(match u.kind {
            0 => { let p = r.payload(at, 0)?; let n = word(&p, 8) as usize; (0..n).map(|g| batches(&p, 32 + 32 * n, word(&p, 32 + 32 * g), word(&p, 36 + 32 * g))).collect() }
            3 if u.made => { let p = r.payload(at, 0)?; vec![batches(&p, 32, 0, word(&p, 16))] }
            _ => vec![],
        })
    }).collect::<Result<_, String>>()?;
    let lists: Vec<u32> = (0..r.units.len() as u32).filter(|&i| r.units[i as usize].kind == 6).collect();
    lists.into_par_iter().try_for_each(|list| {
        let mut models: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
        for e in Read::entries(&r.payload(list, 0)?) {
            let mut named = BTreeSet::new();
            for &u in e.units.iter().filter(|&&u| r.units[u as usize].kind == 2) {
                if !named.insert(r.units[u as usize].key) { return Err(format!("the place {:?} names the picture {:x} in two sizes", e.square, r.units[u as usize].key)) }
            }
            let [x, y] = [e.square.0, e.square.1].map(|v| (f64::from(v) * real(12) / real(16)).floor() as i32);
            let cell = r.word((r.word(96) as i32 + 4 * ((y - r.word(44) as i32) * r.word(48) as i32 + x - r.word(40) as i32)) as usize);
            for (thing, shape, level, mask) in e.drawn().ok_or(format!("the uses of the place {:?} do not end where they should", e.square))?.into_iter().filter(|u| u.2 != 15) {
                if let std::collections::hash_map::Entry::Vacant(new) = models.entry(cell) {
                    let p = r.payload(cell, 0)?;
                    new.insert((0..word(&p, 12) as usize).map(|i| (word(&p, 24 + 32 * i), word(&p, 28 + 32 * i))).collect());
                }
                let model = models[&cell].get(&thing).ok_or(format!("the place {:?} draws {thing:08x}, which is not in its cell", e.square))?;
                let at = r.find(0, model << 8 | u32::from(shape), level).ok_or("a use of a shape that is not there")?;
                for t in of[at as usize].iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).flat_map(|g| g.1) {
                    if !named.contains(t) { return Err(format!("the place {:?} draws {thing:08x}, shape {shape}, level {level}, and does not name its picture {t:x}", e.square)) }
                }
            }
            for t in e.units.iter().filter(|&&u| r.units[u as usize].made).flat_map(|&u| &of[u as usize]).flatten() {
                if !named.contains(t) { return Err(format!("the place {:?} does not name the picture {t:x} of its ground", e.square)) }
            }
        }
        Ok(())
    })
}

/// A unit as its entry in the index has it.
#[derive(Debug, Clone, Copy)]
pub struct Unit {
    pub kind: u8,
    pub level: u8,
    pub packed: bool,
    /// The console makes it: it has no copy.
    pub made: bool,
    pub key: u32,
    pub ram: u32,
    pub room: u32,
    pub fallback: u32,
    pub first: u32,
    pub copies: u32,
    pub crc: u32,
}

impl Unit {
    /// The bytes that it takes in the store.
    #[must_use]
    pub fn memory(&self) -> u32 {
        if self.packed { self.room } else { self.ram }
    }
}

/// A corner as the engine reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// One place of a list, as it was written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub square: (i32, i32),
    /// The bytes of its uses, one after the other.
    pub uses: Vec<u8>,
    pub count: usize,
    pub units: Vec<u32>,
}

/// A file whose index the reader has taken.
pub struct Read<'a> {
    file: &'a Bytes,
    pub units: Vec<Unit>,
    /// Sector and bytes of each copy.
    pub copies: Vec<(u32, u32)>,
}

impl Entry {
    /// Its uses with nothing but the list at hand: thing, shape, level (15: a card) and mask. Nothing when they do not end where they should.
    #[must_use]
    pub fn drawn(&self) -> Option<Vec<(u32, u8, u8, u64)>> {
        let (mut left, mut out) = (&self.uses[..], vec![]);
        while let Some((&[a, b, c, d, shape, level], rest)) = left.split_first_chunk::<6>() {
            let (mask, rest) = rest.split_at_checked((level >> 4).into())?;
            out.push((u32::from_le_bytes([a, b, c, d]), shape, level & 15, mask.iter().rev().fold(0, |m, b| m << 8 | u64::from(*b))));
            left = rest;
        }
        (left.is_empty() && out.len() == self.count).then_some(out)
    }
}

impl<'a> Read<'a> {
    pub fn new(file: &'a Bytes) -> Result<Read<'a>, String> {
        let size = file.as_ref().len() as u64;
        // SAFETY: as in `whole`.
        said(unsafe { shapesfile_index(file.as_ref().as_ptr(), size, size) })?;
        let mut r = Read { file, units: vec![], copies: vec![] };
        let [count, at, copies, copies_at] = [64, 68, 72, 76].map(|k| r.word(k) as usize);
        r.units = (0..count).map(|i| {
            let e = at + 32 * i;
            let flags = r.word(e);
            Unit { kind: flags as u8, level: (flags >> 8) as u8, packed: flags >> 16 & 1 == 1, made: flags >> 18 & 1 == 1, key: r.word(e + 4), ram: r.word(e + 8), room: r.word(e + 12), fallback: r.word(e + 16), first: r.word(e + 20), copies: r.word(e + 24), crc: r.word(e + 28) }
        }).collect();
        r.copies = (0..copies).map(|i| (r.word(copies_at + 8 * i), r.word(copies_at + 8 * i + 4))).collect();
        Ok(r)
    }

    /// A word of the file.
    #[must_use]
    pub fn word(&self, at: usize) -> u32 {
        let f = self.file.as_ref();
        u32::from_le_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]])
    }

    #[must_use]
    pub fn find(&self, kind: u8, key: u32, level: u8) -> Option<u32> {
        self.units.binary_search_by_key(&(kind, key, level), |u| (u.kind, u.key, u.level)).ok().map(|i| i as u32)
    }

    /// What a patch of the ground is made from: the unit that its entry names, or what the index says of its cell.
    pub fn source(&self, at: u32) -> Result<Bytes, String> {
        let u = &self.units[at as usize];
        if u.fallback != NONE {
            return self.payload(u.fallback, 0);
        }
        let table = self.word(164) as usize;
        let [x, y] = [(16, 0), (24, 4)].map(|(k, low)| (u.key >> k & 255) as i32 - 128 - self.word(table + low) as i32);
        let from = table + 16 + ground::COARSE * (y * self.word(table + 8) as i32 + x) as usize;
        Ok(Bytes::of(&self.file.as_ref()[from..from + ground::COARSE]))
    }

    /// The payload of a unit from one of its copies, unpacked by the console's code where it lies; or made by it.
    pub fn payload(&self, at: u32, copy: u32) -> Result<Bytes, String> {
        let u = &self.units[at as usize];
        if u.made {
            let from = if u.fallback == NONE { None } else { Some(self.payload(u.fallback, 0)?) };
            if let Some(from) = &from {
                self.unit(u.fallback, from)?;
            }
            let mut to = Bytes::zeros(u.ram as usize);
            // SAFETY: the index was taken, so what it is made from is of the right kind and cell, and was looked at; the payload has as many bytes as its entry says.
            let done = unsafe { shapesfile_make(self.file.as_ref().as_ptr(), at, from.as_ref().map_or(std::ptr::null(), |b| b.as_ref().as_ptr()), to.as_mut().as_mut_ptr()) };
            return if done { Ok(to) } else { Err(format!("the console does not make the ground {:x} as its entry says", u.key)) };
        }
        let (sector, bytes) = self.copies[(u.first + copy) as usize];
        if !u.packed {
            let from = sector as usize * SECTOR;
            return Ok(Bytes::of(&self.file.as_ref()[from..from + bytes as usize]));
        }
        let mut memory = Bytes::zeros(self.word(60) as usize);
        // SAFETY: the index was taken, so the copy lies in the file, and what is unpacked fits in the unit buffer.
        if !unsafe { shapesfile_unpack(self.file.as_ref().as_ptr(), at, u.first + copy, memory.as_mut().as_mut_ptr()) } {
            return Err(format!("the unit {at} cannot be unpacked"));
        }
        memory.count = u.ram as usize;
        Ok(memory)
    }

    /// What the reader says of a payload when it comes from the disc.
    pub fn unit(&self, at: u32, payload: &Bytes) -> Result<(), String> {
        // SAFETY: the payload is as long as is said.
        said(unsafe { shapesfile_unit(self.file.as_ref().as_ptr(), at, payload.as_ref().as_ptr(), payload.count as u64) })
    }

    /// The batches of a payload of a shape or of ground: texture, own flags and corners.
    #[must_use]
    pub fn batches(&self, payload: &Bytes) -> Vec<(u32, u32, Vec<Corner>)> {
        let p = payload.as_ref();
        let word = |at: usize| u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]]);
        let (count, from) = if p.starts_with(b"GRND") { (word(16), 32) } else { (word(12), 32 + 32 * word(8) as usize) };
        (0..count as usize).map(|i| {
            let e = from + 48 * i;
            let corners = (0..word(e + 8)).map(|k| {
                let mut c = Corner { position: [0.0; 3], uv: [0.0; 2], color: [0; 4] };
                // SAFETY: only for payloads that the reader has taken: the batch lies in them, and has this corner.
                unsafe { shapesfile_corner(p.as_ptr(), p[e..].as_ptr(), k, c.position.as_mut_ptr(), c.uv.as_mut_ptr(), c.color.as_mut_ptr()) };
                c
            }).collect();
            (word(e), word(e + 44), corners)
        }).collect()
    }

    /// The places of a list, given its payload.
    #[must_use]
    pub fn entries(payload: &Bytes) -> Vec<Entry> {
        let p = payload.as_ref();
        let half = |at: usize| u16::from_le_bytes([p[at], p[at + 1]]);
        let word = |at: usize| u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]]);
        (0..usize::from(half(8))).map(|i| {
            let (from, to) = (word(16 + 4 * i) as usize, word(20 + 4 * i) as usize);
            let units = usize::from(half(from + 6));
            let end = to - 4 * units;
            Entry { square: (i32::from(half(from) as i16), i32::from(half(from + 2) as i16)), count: usize::from(half(from + 4)), uses: p[from + 8..end].to_vec(), units: (0..units).map(|k| word(end + 4 * k)).collect() }
        }).collect()
    }

    /// The coarsest unit that stands for one; itself without levels.
    #[must_use]
    pub fn root(&self, mut at: u32) -> u32 {
        while self.units[at as usize].fallback != NONE && self.units[at as usize].fallback != at {
            at = self.units[at as usize].fallback;
        }
        at
    }
}
