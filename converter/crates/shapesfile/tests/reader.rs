//! Everything that the console's reader (`runtime/core/shapes.cpp`) refuses: a land that is right, one thing of it made wrong, and the message that
//! this very thing has. No file of the game is needed. The last test asks whether each message of the reader was met here.

mod made;

use made::*;
use shapesfile::check::{Bytes, Read};
use shapesfile::file::{Place, NONE};
use shapesfile::ground::{FAR, NEAR, WHOLE};
use shapesfile::{Name, SECTOR};
use std::collections::BTreeSet;
use std::ffi::{c_char, CStr};

extern "C" {
    fn shapesfile_index(file: *const u8, size: u64, file_size: u64) -> *const c_char;
    fn shapesfile_unit(file: *const u8, at: u32, payload: *const u8, size: u64) -> *const c_char;
    fn shapesfile_work(file: *const u8) -> u64;
    fn shapesfile_whole(file: *const u8, file_size: u64, work: *mut u8) -> *const c_char;
    fn reader_head(file: *const u8, at: u32, copy: u32, head: *const u8) -> *const c_char;
    fn reader_uses(file: *const u8, at: u32, payload: *const u8, size: u64, models: *const u32, things: u32, shapes: *const Shape, count: u32) -> *const c_char;
}
/// Of a shape at a level: how many groups it has.
#[repr(C)]
#[derive(Clone, Copy)]
struct Shape { model: u32, shape: u32, level: u8, groups: u8 }

/// What the reader says without its first word; nothing: it takes it.
fn said(why: *const c_char) -> String {
    // SAFETY: null, or a message that is there for ever.
    if why.is_null() { String::new() } else { unsafe { CStr::from_ptr(why) }.to_str().unwrap().strip_prefix("shapes: ").or(Some("of the packer")).unwrap().into() }
}
fn get(c: &[u8], at: usize) -> u32 { u32::from_le_bytes(c[at..at + 4].try_into().unwrap()) }
fn set(c: &mut [u8], at: usize, v: u32) { c[at..at + 4].copy_from_slice(&v.to_le_bytes()) }
fn half(c: &mut [u8], at: usize, v: u16) { c[at..at + 2].copy_from_slice(&v.to_le_bytes()) }
fn real(c: &mut [u8], at: usize, v: f32) { set(c, at, v.to_bits()) }

fn index(b: &Bytes, size: usize, file_size: usize) -> String {
    assert!(size <= b.as_ref().len());
    // SAFETY: there are so many bytes.
    said(unsafe { shapesfile_index(b.as_ref().as_ptr(), size as u64, file_size as u64) })
}
fn whole(b: &Bytes) -> String {
    let (f, size) = (b.as_ref(), b.as_ref().len());
    let why = index(b, size, size);
    if !why.is_empty() { return format!("in its index: {why}") }
    // SAFETY: the index is right, so it says how much work there is.
    unsafe {
        let mut work = Bytes::zeros(shapesfile_work(f.as_ptr()) as usize);
        said(shapesfile_whole(f.as_ptr(), size as u64, work.as_mut().as_mut_ptr()))
    }
}

type Change<'a> = &'a dyn Fn(&mut [u8]);
/// A file that is right, and what is made of it.
struct Right { b: Bytes }
impl Right {
    fn new(f: &shapesfile::file::File) -> Right {
        let b = taken(f);
        assert_eq!(whole(&b), "");
        Right { b }
    }
    fn with(&self, change: Change) -> Bytes {
        let mut c = Bytes::of(self.b.as_ref());
        change(c.as_mut());
        c
    }
    fn word(&self, at: usize) -> u32 { get(self.b.as_ref(), at) }
    fn number(&self, n: Name) -> u32 { Read::new(&self.b).unwrap().find(n.kind(), n.key(), n.level()).unwrap_or_else(|| panic!("{n:?} is not there")) }
    /// Where its entry in the table of the units is.
    fn entry(&self, n: Name) -> usize { self.word(68) as usize + 32 * self.number(n) as usize }
    #[track_caller]
    fn index(&self, why: &str, change: Change) { let c = self.with(change); assert_eq!(index(&c, c.as_ref().len(), c.as_ref().len()), why) }
    #[track_caller]
    fn whole(&self, why: &str, change: Change) { assert_eq!(whole(&self.with(change)), why) }
    /// The payload of a unit with one thing changed, with its checksum and its length in the index made right again.
    fn unit_of(&self, at: u32, change: &dyn Fn(&mut Vec<u8>)) -> String {
        let mut p = Read::new(&self.b).unwrap().payload(at, 0).unwrap().as_ref().to_vec();
        change(&mut p);
        let entry = self.word(68) as usize + 32 * at as usize;
        let c = self.with(&|c| { set(c, entry + 8, p.len() as u32); set(c, entry + 28, shapesfile::crc32(&p)) });
        let p = Bytes::of(&p);
        // SAFETY: the payload has as many bytes as its entry says.
        said(unsafe { shapesfile_unit(c.as_ref().as_ptr(), at, p.as_ref().as_ptr(), p.as_ref().len() as u64) })
    }
    #[track_caller]
    fn unit(&self, n: Name, why: &str, change: Change) { assert_eq!(self.unit_of(self.number(n), &|p| change(p)), why) }
    /// So many bytes more, all zero, or fewer.
    #[track_caller]
    fn long(&self, n: Name, why: &str, by: isize) { assert_eq!(self.unit_of(self.number(n), &|p| p.resize(p.len().checked_add_signed(by).unwrap(), 0)), why) }
}

const NEAR_0: Name = Name::Ground(0, 0, NEAR, 1, false);
const FAR_0: Name = Name::Ground(0, 0, FAR, 1, true);
const INF: f32 = f32::INFINITY;
const NAN: f32 = f32::NAN;

#[test]
fn a_head_that_is_wrong() {
    let r = Right::new(&small());
    let (b, bytes) = (&r.b, r.word(8) as usize);
    assert_eq!(index(b, bytes, b.as_ref().len()), "", "a console has only the index");
    assert_eq!(index(b, 175, 1 << 20), "shorter than its header");
    assert_eq!(index(b, bytes - 1, b.as_ref().len()), "the index is not all in what was given");
    r.index("not a shapes file", &|c| c[3] = b'Q');
    for v in [0, 2] { r.index("unknown version", &|c| set(c, 4, v)) }
    r.index("the index is not whole sectors", &|c| set(c, 8, bytes as u32 + 1024));
    r.index("the index is shorter than its header", &|c| set(c, 8, 0));
    r.index("the index is too large", &|c| set(c, 8, (4 << 20) + 2048));
    for at in [127, 168, 172] { r.index("a header reserved byte is not zero", &|c| c[at] = 1) }
    for k in 0..6 {
        for v in [-0.001, 8.001, NAN] { r.index("the light of the day is damaged", &|c| real(c, 128 + 4 * k, v)) }
    }
    for k in 0..3 { r.index("the way to the sun is damaged", &|c| real(c, 152 + 4 * k, INF)) }
    for v in [0.98, 1.02] { r.index("the way to the sun is damaged", &|c| { real(c, 152, 0.0); real(c, 156, v); real(c, 160, 0.0) }) }
    for v in [INF, NAN] {
        r.index("the place side is not finite", &|c| real(c, 12, v));
        r.index("the cell side is not finite", &|c| real(c, 16, v));
        r.index("the reach is not finite", &|c| real(c, 20, v));
        for k in 0..3 { r.index("the start is not finite", &|c| real(c, 104 + 4 * k, v)) }
        r.index("the yaw is not finite", &|c| real(c, 116, v));
    }
    r.index("the place side is too small", &|c| real(c, 12, 255.0));
    r.index("the cell side is too small", &|c| { real(c, 12, 256.0); real(c, 16, 255.0) });
    r.index("the reach is too small", &|c| real(c, 20, 255.0));
    for v in [100.0, -100.0] { r.index("the yaw is too large", &|c| real(c, 116, v)) }
    for at in [32, 36] { for v in [0, 4097] { r.index("the place grid has the wrong size", &|c| set(c, at, v)) } }
    for at in [48, 52] { for v in [0, 257] { r.index("the cell grid has the wrong size", &|c| set(c, at, v)) } }
    r.index("a cell is not a whole number of places", &|c| real(c, 16, 4000.0));
    r.index("a cell is not a whole number of places", &|c| real(c, 12, 8192.0));
    // The first place before the first cell, and the last behind the last, across and down.
    for (at, v) in [(40, 0u32), (48, 1), (44, 1), (36, 9)] { r.index("the cells do not cover the places", &|c| set(c, at, v)) }
    r.index("the store is too large", &|c| set(c, 56, (32 << 20) + 1));
    r.index("the unit buffer is empty", &|c| set(c, 60, 0));
    r.index("the unit buffer is not whole sectors", &|c| set(c, 60, get(c, 60) + 1));
    r.index("the unit buffer is more than half of the store", &|c| set(c, 56, 2 * get(c, 60) - 1));
}

/// Each table of the index: at a place where none can begin, before the end of the head, behind the end of the index, and with too many entries.
#[test]
fn tables_that_do_not_lie_in_the_index() {
    let r = Right::new(&small());
    let end = r.word(8);
    for (why, count, at) in [("unit", 64, 68), ("replica", 72, 76), ("model", 80, 84), ("block", 88, 92)] {
        let why = format!("the {why} table is out of range");
        for v in [r.word(at) + 2, 0, end + 16] { r.index(&why, &|c| set(c, at, v)) }
        r.index(&why, &|c| set(c, count, end));
        r.index(&why, &|c| set(c, count, u32::MAX));
    }
    for v in [r.word(96) + 2, 0, end + 16, end - 4] { r.index("the cell table is out of range", &|c| set(c, 96, v)) }
    // What the index says of whole cells.
    let at = r.word(164) as usize;
    for v in [at as u32 + 4, 16, end, end + 16] { r.index("the table of the ground is out of range", &|c| set(c, 164, v)) }
    for (k, v) in [(8, 0), (8, 257), (12, 0), (12, 257)] { r.index("the table of the ground has the wrong size", &|c| set(c, at + k, v)) }
    // From cell -128 to 127, across and down.
    for (low, many) in [(0, 8), (4, 12)] {
        r.index("the table of the ground has the wrong size", &|c| set(c, at + low, -129i32 as u32));
        r.index("the table of the ground has the wrong size", &|c| { set(c, at + low, 127); set(c, at + many, 2) });
    }
    r.index("the table of the ground is out of range", &|c| { set(c, at + 4, 0); set(c, at + 12, 100) });
    let cell = at + 16;
    for (k, v) in [(45, 2), (46, 1), (47, 1)] { r.index("a cell of the ground with bits that are not known", &|c| c[cell + k] = v) }
    r.index("a cell of the ground that is not there says something", &|c| c[cell + 45] = 0);
}

#[test]
fn units_that_are_wrong_in_the_index() {
    let mut f = small();
    f.side = 1; // copies of many
    let r = Right::new(&f);
    let count = r.word(64);
    let texture = |l: u8| r.entry(Name::Texture(0, l));
    let shape = |l: u8| r.entry(Name::Shape(0, 0, l));
    let card = r.entry(Name::Card(1));
    r.index("unknown kind of unit", &|c| c[texture(0)] = 8);
    r.index("unknown level of a unit", &|c| c[texture(3) + 1] = 4);
    r.index("unknown level of a unit", &|c| c[card + 1] = 1);
    r.index("unknown flags of a unit", &|c| c[card + 2] |= 8);
    r.index("units out of order", &|c| c[shape(1) + 1] = 0);
    r.index("units out of order", &|c| c[shape(1) + 1] = 7);
    r.index("an empty unit", &|c| set(c, card + 8, 0));
    r.index("a unit too large for the unit buffer", &|c| set(c, card + 8, get(c, 60) + 1));

    // Copies on the disc.
    let b = Read::new(&r.b).unwrap();
    let several = b.units.iter().position(|u| u.copies > 1 && !u.packed).expect("a unit in several places");
    let copy = |unit: usize, k: u32| r.word(76) as usize + 8 * (b.units[unit].first + k) as usize;
    let entry = r.word(68) as usize + 32 * several;
    r.index("copies of a unit beyond the replica table", &|c| set(c, entry + 24, 0));
    r.index("copies of a unit beyond the replica table", &|c| set(c, entry + 24, u32::MAX));
    r.index("copies of a unit beyond the replica table", &|c| set(c, entry + 20, get(c, 72)));
    r.index("copies of a unit of different lengths", &|c| { let at = copy(several, 1); set(c, at + 4, get(c, at + 4) - 1) });
    r.index("a copy of a unit in the index", &|c| set(c, copy(several, 1), get(c, 8) / 2048 - 1));
    r.index("a copy of a unit beyond the file", &|c| { let last = c.len() / SECTOR; set(c, copy(several, 1), last as u32) });
    r.index("an unpacked unit asks for room", &|c| set(c, entry + 12, 64));
    r.index("an unpacked unit is not as long on the disc as in memory", &|c| set(c, entry + 8, get(c, entry + 8) + 1));
    r.index("only ground is made", &|c| c[card + 2] = 4);
    r.index("only ground is made", &|c| c[r.entry(NEAR_0) + 2] = 4);

    // Packed ones, each size with each other.
    let packed = b.units.iter().position(|u| u.packed && u.copies == 1).unwrap_or_else(|| b.units.iter().position(|u| u.packed).expect("one that is packed"));
    let (u, entry) = (b.units[packed], r.word(68) as usize + 32 * packed);
    let disc = b.copies[u.first as usize].1;
    let lengths = |c: &mut [u8], v: u32| (0..u.copies).for_each(|k| set(c, copy(packed, k) + 4, v));
    let why = "a packed unit with sizes that do not go together";
    r.index(why, &|c| lengths(c, 16));
    r.index(why, &|c| set(c, entry + 12, (disc - 1) / 64 * 64));
    r.index(why, &|c| set(c, entry + 12, (u.ram + disc + 128) / 64 * 64 + 64));
    r.index("the room of a packed unit is not a multiple of 64", &|c| set(c, entry + 12, u.room + 32));
    r.index("the room of a packed unit is not between its size and the unit buffer", &|c| set(c, entry + 8, u.room + 1));
    r.index("the room of a packed unit is not between its size and the unit buffer", &|c| { let most = get(c, 60); set(c, entry + 8, most); set(c, entry + 12, most + 64) });
    r.index("a packed unit does not fit where it is unpacked", &|c| set(c, 60, get(c, 60) / 2048 * 2048).then_with(|| { let most = get(c, 60); set(c, entry + 8, most); set(c, entry + 12, most) }));

    // What stands for it when it is late.
    let next = |n: Name| r.number(n);
    r.index("a shape, texture or far unit without a fallback", &|c| set(c, texture(1) + 16, NONE));
    r.index("a card, solid, cell, list, or what ground is made from, with a fallback", &|c| set(c, card + 16, next(Name::Card(1))));
    r.index("a card, solid, cell, list, or what ground is made from, with a fallback", &|c| set(c, r.entry(NEAR_0) + 16, next(NEAR_0)));
    r.index("a fallback to a unit that is not", &|c| set(c, texture(1) + 16, count));
    r.index("a fallback to another kind", &|c| set(c, texture(1) + 16, next(Name::Shape(0, 0, 0))));
    r.index("a fallback to another shape", &|c| set(c, texture(1) + 16, next(Name::Texture(1, 0))));
    r.index("a fallback that is not coarser", &|c| set(c, texture(1) + 16, next(Name::Texture(0, 2))));
    r.index("a fallback that is not coarser", &|c| set(c, shape(1) + 16, next(Name::Shape(0, 0, 0))));
    // Only the coarsest stands for itself.
    r.index("a fallback that is not coarser", &|c| set(c, texture(1) + 16, next(Name::Texture(0, 1))));
    r.index("a fallback that is not coarser", &|c| set(c, shape(1) + 16, next(Name::Shape(0, 0, 1))));
    r.index("", &|c| set(c, texture(3) + 16, next(Name::Texture(0, 0))));
    r.index("", &|c| set(c, shape(0) + 16, next(Name::Shape(0, 0, 2))));
}

trait Then { fn then_with(self, f: impl FnOnce()); }
impl Then for () { fn then_with(self, f: impl FnOnce()) { f() } }

/// Nine units one after the other are as many as a chain may have; of ten the first is too far from the end.
#[test]
fn a_chain_that_is_too_long() {
    let mut f = small();
    let own = f.units.iter().find(|u| u.0 == Name::Shape(0, 0, 2)).unwrap().1.clone();
    f.units.extend((3..7).map(|l| (Name::Shape(0, 0, l), own.clone())));
    let r = Right::new(&f);
    // The shapes of the first model lie at the beginning: 0 to 6 of the first, 0 to 2 of the second. One key for all of them, and levels that rise.
    let joined = |many: u32| r.with(&|c| {
        for i in 0..many {
            let e = get(c, 68) as usize + 32 * i as usize;
            assert_eq!(c[e], 0);
            c[e + 1] = i as u8;
            set(c, e + 4, 0);
            set(c, e + 16, if i + 1 < many { i + 1 } else { i });
        }
        // What is left of the second shape stands for itself.
        for i in many..10 { let e = get(c, 68) as usize + 32 * i as usize; set(c, e + 16, 9) }
    });
    let says = |b: &Bytes| index(b, b.as_ref().len(), b.as_ref().len());
    assert_eq!(says(&joined(9)), "");
    assert_eq!(says(&joined(10)), "a fallback chain that is too long or a ring");
}

#[test]
fn patches_of_the_ground_that_are_wrong_in_the_index() {
    let r = Right::new(&small());
    let (whole, near, far) = (|s: u8| r.entry(Name::Ground(0, 0, WHOLE, s, true)), |s: u8| r.entry(Name::Ground(0, 0, 5, s, false)), |s: u8| r.entry(Name::Ground(0, 0, 5, s, true)));
    let why = "a patch of the ground is made, and lies on the disc";
    r.index(why, &|c| c[near(1) + 2] = 6);
    for k in [12, 20, 24] { r.index(why, &|c| set(c, near(1) + k, 1)) }
    let key = |at: usize, low: u32| move |c: &mut [u8]| { let v = get(c, at + 4) & !255 | low; set(c, at + 4, v) };
    // Steps of 16 and 32 for a whole cell, and only from afar.
    for (at, low) in [(whole(16), 3 << 1 | 1), (whole(16), 4 << 1), (whole(32), 6 << 1 | 1)] { r.index("unknown step of a ground", &key(at, low)) }
    // Of a patch: steps of 1 to 8, and of 1 only near by.
    r.index("unknown step of a ground", &key(near(1), 1));
    r.index("unknown step of a ground", &key(far(8), 4 << 1));
    // The table of the cells does not have it: before its first and behind its last, across and down; none at all; not there.
    let (table, why) = (r.word(164) as usize, "a cell of the ground that is not in its table");
    for (k, v) in [(0, 0), (0, -2i32 as u32), (4, 1), (4, -1i32 as u32)] { r.index(why, &|c| set(c, table + k, v)) }
    r.index(why, &|c| set(c, 164, 0));
    r.index(why, &|c| c[table + 16 + 48..table + 16 + 96].fill(0));
    r.index("a whole cell of the ground that is made from a unit", &|c| set(c, whole(16) + 16, r.number(FAR_0)));
    let why = "a patch of the ground that is made from nothing";
    r.index(why, &|c| set(c, near(1) + 16, NONE));
    r.index(why, &|c| set(c, near(1) + 16, r.number(Name::Card(1))));
    r.index("a patch of the ground that is made from another ground", &|c| set(c, near(1) + 16, r.number(FAR_0)));
    r.index("a patch of the ground that is made from another ground", &|c| set(c, far(2) + 16, r.number(NEAR_0)));
    r.index("a patch of the ground that is made from another ground", &|c| set(c, near(1) + 16, r.number(Name::Ground(-1, 0, NEAR, 1, false))));

    // What they are made from. Nothing far away is made from it here, or that would be said first.
    let mut f = small();
    f.patches.retain(|n| !matches!(n, Name::Ground(_, _, p, _, true) if *p < WHOLE));
    let r = Right::new(&f);
    for low in [19 << 8 | 1, 18 << 8 | 3, 18 << 8] {
        r.index("unknown patch of a ground", &|c| { let at = r.entry(FAR_0) + 4; let v = get(c, at) & !0xffff | low; set(c, at, v) });
    }
}

#[test]
fn models_cells_and_blocks_that_are_wrong_in_the_index() {
    let r = Right::new(&small());
    let (count, model, cells, blocks) = (r.word(64), r.word(84) as usize, r.word(96) as usize, r.word(92) as usize);
    r.index("has_solid of a model is more than one", &|c| c[model + 27] = 2);
    r.index("unknown flags of a model", &|c| c[model + 26] = 16);
    r.index("a model without a solid names one", &|c| c[model + 27] = 0);
    for v in [count, r.number(Name::Card(1))] { r.index("the solid of a model is not a solid unit", &|c| set(c, model + 28, v)) }
    for k in 0..3 {
        r.index("the box of a model is damaged", &|c| real(c, model + 4 * k, -INF));
        r.index("the box of a model is damaged", &|c| real(c, model + 12 + 4 * k, INF));
        r.index("the box of a model is damaged", &|c| real(c, model + 4 * k, 100.5));
    }
    r.index("a cell of the grid that is not a unit", &|c| set(c, cells, count));
    r.index("a cell of the grid that is not a cell unit", &|c| set(c, cells, 0));
    r.index("a place block without places", &|c| half(c, blocks + 8, 0));
    for k in [10, 12, 15] { r.index("a place block with bits that are not known", &|c| c[blocks + k] = 1) }
    for (k, v) in [(0, -2i16), (0, 2), (2, -1), (2, 2)] { r.index("a place block outside of the grid", &|c| half(c, blocks + k, v as u16)) }
    r.index("a place block that names a unit that is not", &|c| set(c, blocks + 4, count));
    r.index("a place block that names a unit of another kind", &|c| set(c, blocks + 4, 0));
}

#[test]
fn a_packed_unit_that_is_not_what_its_entry_says() {
    let r = Right::new(&small());
    let b = Read::new(&r.b).unwrap();
    let at = b.units.iter().position(|u| u.packed && u.first > 0).expect("one that is packed") as u32;
    let (u, count) = (b.units[at as usize], b.units.len() as u32);
    let from = b.copies[u.first as usize].0 as usize * SECTOR;
    let head = |at: u32, copy: u32, change: Change| {
        let mut h = r.b.as_ref()[from..from + 16].to_vec();
        change(&mut h);
        // SAFETY: a head has 16 bytes.
        said(unsafe { reader_head(r.b.as_ref().as_ptr(), at, copy, h.as_ptr()) })
    };
    assert_eq!(head(at, u.first, &|_| ()), "");
    assert!(u.first > 0);
    for (at, copy) in [(count, 0), (at, u.first - 1), (at, u.first + u.copies)] { assert_eq!(head(at, copy, &|_| ()), "no such unit or copy") }
    assert_eq!(head(at, u.first, &|h| h[0] = 0), "of the packer");
    assert_eq!(head(at, u.first, &|h| set(h, 4, u.ram - 1)), "a packed unit is not as its entry says");
    assert_eq!(head(at, u.first, &|h| set(h, 8, u.room + 64)), "a packed unit is not as its entry says");
    // The same in a whole file; and what it is unpacked from.
    r.whole("a packed unit is not as its entry says", &|c| set(c, from + 4, u.ram - 1));
    r.whole("a packed unit is damaged", &|c| c[from + 16..from + 48].fill(0xff));
}

#[test]
fn a_payload_that_is_of_no_kind() {
    let r = Right::new(&small());
    let count = r.word(64);
    let one = |at: u32, from: *const u8, size: u64| said(unsafe { shapesfile_unit(r.b.as_ref().as_ptr(), at, from, size) });
    let p = Read::new(&r.b).unwrap().payload(0, 0).unwrap();
    assert_eq!(one(count, p.as_ref().as_ptr(), 0), "no such unit or copy");
    assert_eq!(one(0, std::ptr::null(), 1 << 20), "a payload shorter than its unit says");
    assert_eq!(one(0, p.as_ref().as_ptr(), p.as_ref().len() as u64 - 1), "a payload shorter than its unit says");
    let patch = Name::Ground(0, 0, 5, 2, false);
    let list = Name::List(-1, 0);
    for n in [Name::Shape(0, 0, 0), Name::Card(1), Name::Texture(0, 1), patch, Name::Solid(0), Name::Cell(0, 0), list, NEAR_0, FAR_0] {
        r.unit(n, "", &|_| ());
        r.unit(n, "a payload of another kind", &|p| p[0] ^= 1);
        assert_eq!(r.unit_of(r.number(n), &|p| p.truncate(12)), "a payload shorter than its head");
        if n == NEAR_0 || n == FAR_0 { continue } // a cell stands there
        r.unit(n, "unknown version of a payload", &|p| p[4] = 2);
        if !matches!(n, Name::Texture(..)) && n != list { assert_eq!(r.unit_of(r.number(n), &|p| p.truncate(20)), "a payload shorter than its head") }
    }
    r.whole("checksum of a unit", &|c| { let at = get(c, r.entry(Name::Card(1)) + 20) as usize; let sector = get(c, get(c, 76) as usize + 8 * at) as usize; c[sector * SECTOR + 30] ^= 1 });
}

#[test]
fn a_shape_that_is_wrong() {
    let r = Right::new(&small());
    let (s, odd) = (Name::Shape(0, 0, 0), Name::Shape(0, 0, 1)); // three groups; six batches of 72 corners, and of 9
    let (group, batch) = (32usize, 32 + 3 * 32usize);
    for v in [0, 65] { r.unit(s, "a shape without 1 to 64 groups", &|p| set(p, 8, v)) }
    r.unit(s, "a shape with bits that are not known", &|p| p[31] = 1);
    for v in [-0.5, NAN, INF] { r.unit(s, "the error of a shape is damaged", &|p| real(p, 24, v)) }
    r.unit(s, "the tables of a shape do not fit in it", &|p| set(p, 12, 1 << 20));
    r.unit(s, "the packets of a shape do not begin every 16 bytes", &|p| set(p, 20, get(p, 20) + 8));
    r.unit(s, "the packets of a shape lie in its tables", &|p| set(p, 20, get(p, 20) - 16));
    let why = "the groups of a shape do not divide its batches";
    r.unit(s, why, &|p| set(p, group + 4, 0));
    r.unit(s, why, &|p| set(p, group + 32, 1));
    r.unit(s, why, &|p| set(p, group + 64 + 4, 2));
    for k in 0..3 {
        r.unit(s, "the box of a group is damaged", &|p| real(p, group + 8 + 4 * k, -INF));
        r.unit(s, "the box of a group is damaged", &|p| real(p, group + 20 + 4 * k, INF));
        r.unit(s, "the box of a group is damaged", &|p| real(p, group + 8 + 4 * k, 1e6));
    }
    r.unit(s, "a batch with flags that are not known", &|p| p[batch + 44] |= 8);
    r.unit(s, "a batch with more red and green than a hue has", &|p| { p[batch + 45] = 100; p[batch + 46] = 93 });
    for v in [2, NONE] { r.unit(s, "a batch names a texture that is not in the file", &|p| set(p, batch, v)) }
    r.unit(s, "a batch of a shape is damaged", &|p| set(p, batch + 8, 71));
    r.unit(s, "a batch of a shape is damaged", &|p| set(p, 16, get(p, 16) + 3));
    // Orders for the chips are the engine's to write, so the words for them are zero: here those in front of the places.
    for n in [s, odd] {
        for w in [0, 6] { r.unit(n, "a SHPL packet control word is not zero", &|p| { let at = get(p, batch + 4) as usize + 4 * w; p[at] = 1 }) }
    }
    r.unit(odd, "a SHPL packet padding byte is not zero", &|p| { let at = get(p, batch + 4) as usize + 4 * (7 + 13) + 3; p[at] = 1 });
}

#[test]
fn a_picture_or_a_card_that_is_wrong() {
    let r = Right::new(&small());
    let (c, t) = (Name::Card(1), Name::Texture(0, 1));
    for (n, why) in [(c, "the sides of a card are not a power of two from 8 to 256"), (t, "the sides of a texture are not a power of two from 8 to 256")] {
        for at in [8, 10] { for v in [0, 4, 24, 512] { r.unit(n, why, &|p| half(p, at, v)) } }
    }
    for at in [12, 16] { for v in [0.0, -1.0, NAN, INF] { r.unit(c, "the measures of a card are damaged", &|p| real(p, at, v)) } }
    r.unit(c, "a card with bits that are not known", &|p| p[20] = 1);
    r.long(c, "a card is not as long as its sides say", 16);
    r.unit(c, "a card is not as long as its sides say", &|p| half(p, 8, 64));
    for v in [0, 5, 16] { r.unit(t, "unknown bpp of a texture", &|p| p[12] = v) }
    r.unit(t, "unknown kind of texture", &|p| p[13] = 200);
    r.unit(t, "a texture with bits that are not known", &|p| p[15] = 1);
    r.unit(t, "a texture is not as long as its sides say", &|p| p[12] = 4);
    r.long(Name::Texture(1, 1), "a texture is not as long as its sides say", -16);
}

#[test]
fn ground_that_is_wrong() {
    let r = Right::new(&small());
    // What patches near by are made from: two textures, 33 x 33 heights and colours, and what each square shows.
    let (table, squares) = (16usize, 16 + 24 + 5 * 33 * 33);
    let bits = "a ground with bits that are not known";
    for at in [4, 6] { for n in [NEAR_0, FAR_0] { r.unit(n, "a ground that is not what its key says", &|p| p[at] = 1) } }
    for v in [0, 17] { r.unit(NEAR_0, "a ground without 1 to 16 textures", &|p| p[8] = v) }
    for at in [9, 15, table + 10] { r.unit(NEAR_0, bits, &|p| p[at] = 1) }
    r.unit(NEAR_0, bits, &|p| *p.last_mut().unwrap() = 1);
    r.unit(NEAR_0, "a ground is not as long as its textures say", &|p| p[8] = 5);
    for v in [0, 9] { r.unit(NEAR_0, if v == 0 { "the textures of a ground are out of order" } else { "a ground names a texture that is not in the file" }, &|p| set(p, table + 12, v)) }
    for v in [2, 0x20] { for at in [squares, squares + 679] { r.unit(NEAR_0, "a square of a ground shows a texture that it has not", &|p| p[at] = v) } }
    r.long(FAR_0, "a distant ground of another length", 16);
    for at in [8, 12] { r.unit(FAR_0, bits, &|p| p[at] = 1) }
    r.unit(FAR_0, bits, &|p| *p.last_mut().unwrap() = 1);

    // Patches, as the console has made them: of 16 squares near by, and from afar.
    let (near, far) = (Name::Ground(0, 0, 5, 2, false), Name::Ground(0, 0, 5, 2, true));
    for n in [near, far] {
        r.unit(n, "unknown patch of a ground", &|p| p[12] = 17);
        for v in [0, 3, 64] { r.unit(n, "unknown step of a ground", &|p| p[13] = v) }
        r.unit(n, "unknown distant flag of a ground", &|p| p[14] = 2);
        for at in [15, 28] { r.unit(n, bits, &|p| p[at] = 1) }
        for (at, v) in [(8, 1), (10, 1), (12, 6), (13, 4)] { r.unit(n, "a ground that is not what its key says", &|p| p[at] = v) }
        r.unit(n, "a ground that is not what its key says", &|p| p[14] ^= 1);
        r.unit(n, "the batches of a ground do not fit in it", &|p| set(p, 16, 1 << 20));
        r.unit(n, "the packets of a ground do not begin every 16 bytes", &|p| set(p, 24, get(p, 24) + 8));
        r.unit(n, "the packets of a ground lie in its batches", &|p| set(p, 24, get(p, 24) - 16));
        r.unit(n, "a GRND batch has a reserved word set", &|p| p[32 + 44] = 1);
        r.unit(n, "a GRND packet control word is not zero", &|p| { let at = get(p, 32 + 4) as usize; p[at] = 1 });
        r.unit(n, "a batch of a ground is damaged", &|p| set(p, 20, get(p, 20) + 3));
        // Squares have six corners each, so only a file that somebody else made has an odd number: then two bytes behind the places are nobody's.
        for (v, why) in [(0, ""), (1, "a GRND packet padding byte is not zero")] {
            r.unit(n, why, &|p| {
                let (at, corners) = (get(p, 32 + 4) as usize, get(p, 32 + 8));
                p[at..at + 1088.min(16 * ((7 + (3 * corners as usize).div_ceil(2) + 2 * corners as usize + 13) / 4))].fill(0);
                set(p, 32 + 8, 21);
                set(p, 20, get(p, 20) - corners + 21);
                p[at + 4 * 7 + 2 * 63] = v;
            });
        }
    }
    r.unit(far, "a batch of distant ground names a texture", &|p| set(p, 32, 0));
    r.unit(near, "a batch of a ground names a texture that is not in the file", &|p| set(p, 32, NONE));
    // Batches without a texture are looked at by themselves: how many corners, where the packet lies, the steps, the box.
    let batch = 32usize;
    let (count, packet, whole, low, step, high) = (batch + 8, batch + 4, batch + 12, batch + 16, batch + 28, batch + 32);
    let why = "a batch of a ground is damaged";
    for v in [0, 75, 95] { r.unit(far, why, &|p| set(p, count, v)) }
    r.unit(far, why, &|p| set(p, count, 72 / 3 + 1));
    r.unit(far, why, &|p| set(p, packet, get(p, packet) + 8));
    r.unit(far, why, &|p| set(p, packet, get(p, packet) - 16));
    r.unit(far, why, &|p| set(p, packet, p.len() as u32 / 16 * 16));
    for v in [0.0, 3.0, -1.0, 1.0 / 131_072.0, 2_097_152.0, NAN] { for at in [step, whole] { r.unit(far, why, &|p| real(p, at, v)) } }
    for k in 0..3 {
        r.unit(far, why, &|p| { real(p, low + 4 * k, -9e6); real(p, high + 4 * k, -9e6) });
        r.unit(far, why, &|p| { real(p, low + 4 * k, 9e6); real(p, high + 4 * k, 9e6) });
        r.unit(far, why, &|p| { real(p, low + 4 * k, 5.0); real(p, high + 4 * k, 4.0) });
        r.unit(far, why, &|p| { real(p, low + 4 * k, 0.0); real(p, high + 4 * k, 65_535.0) });
    }
    r.unit(far, why, &|p| set(p, 24, p.len() as u32 + 16));
}

#[test]
fn a_solid_that_is_wrong() {
    let r = Right::new(&small());
    let (s, g) = (Name::Solid(0), 16usize);
    let bits = "a solid with bits that are not known";
    for at in [12, g + 44] { r.unit(s, bits, &|p| p[at] = 1) }
    r.unit(s, "a solid is not as long as its grid says", &|p| set(p, 8, get(p, 8) + 16));
    let why = "bad collision cell of a solid";
    for v in [0.0, INF, NAN] { r.unit(s, why, &|p| real(p, g + 8, v)) }
    for at in [g, g + 4] { r.unit(s, why, &|p| real(p, at, INF)) }
    r.unit(s, "bad steps of a solid", &|p| real(p, g + 36, NAN));
    r.unit(s, "bad steps of a solid", &|p| real(p, g + 40, 3.0));
    for at in [g + 12, g + 16] { r.unit(s, "an empty collision grid of a solid", &|p| set(p, at, 0)) }
    // Each table: where none can begin, before the heads end, behind the end, too many.
    for (at, what) in [(g + 24, "the cells of a solid's grid are out of range"), (g + 28, "the indices of a solid's grid are out of range"), (g + 32, "the triangles of a solid's grid are out of range")] {
        for v in [2u32, 60, 1 << 24] { r.unit(s, what, &|p| set(p, at, if v == 2 { get(p, at) + 2 } else { v })) }
    }
    r.unit(s, "the cells of a solid's grid are out of range", &|p| { set(p, g + 12, 1 << 16); set(p, g + 16, 1 << 16) });
    r.unit(s, "the triangles of a solid's grid are out of range", &|p| set(p, g + 20, 1 << 20));
    r.unit(s, "the cells of a solid's grid are out of order", &|p| { let at = get(p, g + 24) as usize; set(p, at, 1 << 20) });
    r.unit(s, "no such collision triangle in a solid", &|p| { let at = get(p, g + 28) as usize; half(p, at, 40) });
}

#[test]
fn a_cell_that_is_wrong() {
    let r = Right::new(&small());
    let (c, bare, thing) = (Name::Cell(0, 0), Name::Cell(-1, 0), 24usize); // three things each; the second has no heights
    r.unit(c, "unknown heights flag of a cell", &|p| p[16] = 2);
    for at in [17, 18, 19] { r.unit(c, "a cell with bits that are not known", &|p| p[at] = 1) }
    r.unit(c, "the things of a cell do not fit in it", &|p| set(p, 12, 1 << 20));
    r.unit(bare, "a cell without heights says where they are", &|p| set(p, 20, 120));
    let why = "the heights of a cell do not lie whole after its things";
    r.unit(c, why, &|p| set(p, 20, get(p, 20) + 2));
    r.unit(c, why, &|p| set(p, 20, 24 + 2 * 32));
    r.unit(c, why, &|p| set(p, 20, p.len() as u32 / 4 * 4));
    r.unit(c, "a thing of a model that is not", &|p| set(p, thing + 4, 3));
    for v in [0.0, -1.0, INF, NAN] { r.unit(c, "the scale of a thing is damaged", &|p| real(p, thing + 20, v)) }
    for k in 0..3 { r.unit(c, "a thing that is nowhere", &|p| real(p, thing + 8 + 4 * k, INF)) }
}

/// The unit of the first list, of the places (-3, 1), (-2, 1) and (-1, 1); and where each of them begins.
fn first_list(r: &Right) -> (Name, u32, Vec<usize>) {
    let n = Name::List(-1, 0);
    let p = Read::new(&r.b).unwrap().payload(r.number(n), 0).unwrap();
    let at = (0..4).map(|k| get(p.as_ref(), 16 + 4 * k) as usize).collect();
    (n, r.number(n), at)
}

#[test]
fn a_list_that_is_wrong() {
    let r = Right::new(&small());
    let (n, at, from) = first_list(&r);
    let (blocks, count) = (r.word(92) as usize, r.word(64));
    for v in [0, 17] { r.unit(n, "a list without 1 to 16 places", &|p| half(p, 8, v)) }
    r.unit(n, "a list with bits that are not known", &|p| p[10] = 1);
    r.unit(n, "the offsets of a list do not end where it says", &|p| set(p, 12, get(p, 12) + 4));
    assert_eq!(r.unit_of(at, &|p| p.truncate(28)), "the offsets of a list do not fit in it");
    r.unit(n, "a list is not as long as its place block says", &|p| { half(p, 8, 2); set(p, 12, 28) });
    r.unit(n, "the offsets of a list do not begin where they say", &|p| set(p, 16, get(p, 16) + 4));
    r.unit(n, "the offsets of a list are out of order", &|p| set(p, 20, from[0] as u32 - 4));
    r.unit(n, "the offsets of a list are out of order", &|p| set(p, 28, p.len() as u32 + 4));
    r.unit(n, "a place in a list without its four numbers", &|p| set(p, 20, from[0] as u32 + 4));
    r.unit(n, "a place in the list of another block", &|p| half(p, from[0], 1));
    r.unit(n, "a place in the list of another block", &|p| half(p, from[0] + 2, 5));
    r.unit(n, "a place in a list that its block does not name", &|p| half(p, from[0] + 2, 2));
    r.unit(n, "a place twice in a list", &|p| half(p, from[1], -3i16 as u16));
    r.unit(n, "the places of a list are not in the order of its block", &|p| { half(p, from[0], -2i16 as u16); half(p, from[1], -3i16 as u16) });
    let (uses, refs) = (from[0] + 4, from[0] + 6);
    r.unit(n, "the units of a place in a list do not fit", &|p| half(p, refs, 60_000));
    r.unit(n, "the uses of a place in a list do not fit", &|p| half(p, uses, 5));
    r.unit(n, "the uses of a place in a list are too long", &|p| half(p, uses, 2));
    r.unit(n, "a place names a unit that is not", &|p| set(p, from[1] - 4, count));
    r.unit(n, "a place names its units out of order", &|p| set(p, from[1] - 4, 0));

    // A list belongs to one block.
    let list = |change: Change| {
        let (c, p) = (r.with(change), Read::new(&r.b).unwrap().payload(at, 0).unwrap());
        said(unsafe { shapesfile_unit(c.as_ref().as_ptr(), at, p.as_ref().as_ptr(), p.as_ref().len() as u64) })
    };
    let other = Read::new(&r.b).unwrap().units.iter().rposition(|u| u.kind == 6).unwrap() as u32;
    let own = (0..r.word(88) as usize).map(|k| blocks + 16 * k + 4).find(|&k| r.word(k) == at).unwrap();
    let another = (0..r.word(88) as usize).map(|k| blocks + 16 * k + 4).find(|&k| r.word(k) != at).unwrap();
    assert_eq!(list(&|c| set(c, own, other)), "a list that no place block names");
    assert_eq!(list(&|c| set(c, another, at)), "a list that two place blocks name");

    // Places that their block has room for, and the grid not: it has only (3, 3) to (4, 4), in the corners of two blocks.
    let r = Right::new(&empty(&[(3, 3), (4, 4)]));
    for (block, x, y) in [(0, 2, 3), (0, 3, 2), (1, 5, 4), (1, 4, 5)] {
        let n = Name::List(block, block);
        let (at, blocks) = (r.number(n), r.word(92) as usize);
        let table = (0..2).map(|k| blocks + 16 * k).find(|&k| r.word(k + 4) == at).unwrap();
        let moved = Right { b: r.with(&|c| half(c, table + 8, 1 << ((y & 3) * 4 + (x & 3)))) };
        moved.unit(n, "a place outside of the grid", &|p| { half(p, 24, x); half(p, 26, y) });
    }
}

/// What the uses of a place say, compared with the things and the shapes by whoever has only the list.
#[test]
fn uses_that_are_wrong_beside_their_list() {
    let r = Right::new(&small());
    let (_, at, from) = first_list(&r);
    let p = Read::new(&r.b).unwrap().payload(at, 0).unwrap();
    let entry = r.word(68) as usize + 32 * at as usize;
    // The things are numbered from 0 here, and are of these models; the first place draws a shape of three groups, one of nine, a card, and a tile of two.
    let models = [0u32, 0, 1, 2];
    let level = [p.as_ref()[from[0] + 13] & 15, p.as_ref()[from[0] + 20] & 15];
    let all = |level: [u8; 2]| [(0, 0, level[0], 3), (0, 1, level[1], 9), (2, 0, 1, 2), (2, 0, 2, 2)].map(|(model, shape, level, groups)| Shape { model, shape, level, groups });
    let say = |shapes: &[Shape], models: Option<&[u32]>, change: Change| {
        let mut p = p.as_ref().to_vec();
        // Only the first place: the others draw nothing.
        for k in 0..4 { let at = from[0] + 8 + [0, 7, 15, 22][k]; set(&mut p, at, k as u32) }
        for &f in &from[1..3] { half(&mut p, f + 4, 0) }
        // What is left of them is only their units, so that nothing stands between.
        let keep = |f: usize, to: usize, p: &[u8]| { let refs = 4 * usize::from(u16::from_le_bytes([p[f + 6], p[f + 7]])); [&p[f..f + 8], &p[to - refs..to]].concat() };
        let (b, c) = (keep(from[1], from[2], &p), keep(from[2], from[3], &p));
        p.truncate(from[1]);
        change(&mut p);
        let ends = [p.len(), p.len() + b.len(), p.len() + b.len() + c.len()];
        p.extend(b.into_iter().chain(c));
        for k in 0..3 { set(&mut p, 20 + 4 * k, ends[k] as u32) }
        let file = r.with(&|c| { set(c, entry + 8, p.len() as u32); set(c, entry + 28, shapesfile::crc32(&p)) });
        let p = Bytes::of(&p);
        let size = p.as_ref().len() as u64;
        said(unsafe { reader_uses(file.as_ref().as_ptr(), at, p.as_ref().as_ptr(), size, models.map_or(std::ptr::null(), <[u32]>::as_ptr), models.map_or(4, |m| m.len() as u32), if shapes.is_empty() { std::ptr::null() } else { shapes.as_ptr() }, shapes.len() as u32) })
    };
    let (shapes, use_at) = (all(level), from[0] + 8);
    assert_eq!(say(&shapes, Some(&models), &|_| ()), "");
    let short = "the uses of a place in a list do not fit";
    r_eq(&say, &shapes, &models, "a use names a level that is not", &|p| p[use_at + 5] = 0x17);
    r_eq(&say, &shapes, &models, short, &|p| p[use_at + 5] &= 15);
    r_eq(&say, &shapes, &models, short, &|p| p[use_at + 5] = p[use_at + 5] & 15 | 0x90);
    r_eq(&say, &shapes, &models, short, &|p| p[use_at + 22 + 5] = p[use_at + 22 + 5] & 15 | 0x20);
    r_eq(&say, &shapes, &models, short, &|p| half(p, use_at - 4, 5));
    r_eq(&say, &shapes, &models, "the uses of a place in a list are too long", &|p| half(p, use_at - 4, 3));
    r_eq(&say, &shapes, &models, "the card of a use has a mask other than 1", &|p| p[use_at + 15 + 6] = 3);
    r_eq(&say, &shapes, &models, "the card of a use has a mask other than 1", &|p| p[use_at + 15 + 5] = 0x2f);
    let nowhere = "a use names a thing that is not around its place";
    r_eq(&say, &shapes, &models, nowhere, &|p| set(p, use_at, 4));
    assert_eq!(say(&shapes, None, &|_| ()), nowhere);
    let none = "a use names a shape that is not in the file";
    assert_eq!(say(&[], Some(&models), &|_| ()), none);
    for (k, change) in [(0, Shape { model: 7, ..shapes[0] }), (0, Shape { shape: 7, ..shapes[0] }), (0, Shape { level: 6, ..shapes[0] }), (1, Shape { groups: 0, ..shapes[1] }), (1, Shape { groups: 65, ..shapes[1] })] {
        let mut s = shapes;
        s[k] = change;
        assert_eq!(say(&s, Some(&models), &|_| ()), none);
    }
    let mut s = shapes;
    s[1].groups = 17;
    assert_eq!(say(&s, Some(&models), &|_| ()), "a use has a mask of another length than its shape has groups");
    r_eq(&say, &shapes, &models, "a use draws groups that its shape has not", &|p| p[use_at + 6] = 8);
}
type Say<'a> = dyn Fn(&[Shape], Option<&[u32]>, Change) -> String + 'a;
#[track_caller]
fn r_eq(say: &Say, shapes: &[Shape], models: &[u32], why: &str, change: Change) { assert_eq!(say(shapes, Some(models), change), why) }

/// What only the whole file shows: whether its parts name each other as they should.
#[test]
fn parts_of_a_file_that_do_not_go_together() {
    let r = Right::new(&small());
    let (cells, blocks) = (r.word(96) as usize, r.word(92) as usize);
    r.whole("two place blocks on one place", &|c| c.copy_within(blocks..blocks + 4, blocks + 16));
    r.whole("a cell unit that the cell table names twice", &|c| c.copy_within(cells..cells + 4, cells + 4));
    r.whole("a cell unit that the cell table does not name", &|c| set(c, cells + 4, NONE));
    r.whole("a cell unit in another cell than its table says", &|c| c[cells..cells + 8].rotate_left(4));
    let mut f = small();
    f.units.iter_mut().find(|u| u.0 == Name::Cell(0, 0)).unwrap().1[10] = 1;
    assert_eq!(whole(&written(&f).unwrap()), "a cell unit in another cell than its table says");
    r.whole("the header thing_count does not match the cells", &|c| c[100] += 1);
    r.whole("a list that two place blocks name", &|c| {
        // Two blocks with as many places each name the same.
        c.copy_within(blocks + 4..blocks + 8, blocks + 16 + 4);
    });
    r.whole("a list that no place block names", &|c| set(c, 88, get(c, 88) - 1));
    // Two solids that both have to be there, and a store that has room for one beside what is being read.
    let mut f = small();
    f.models[2].solid = true;
    f.units.retain(|u| u.0 != Name::Solid(0));
    f.units.extend([0, 2].map(|m| (Name::Solid(m), shapesfile::payload::solid(&slab(3000)).unwrap())));
    f.places.iter_mut().for_each(|p| p.needs.push(Name::Solid(2)));
    Right::new(&f).whole("a place with its neighbours does not fit in the store", &|c| set(c, 56, 2 * get(c, 60)));
    assert_eq!(whole(&Bytes::of(&r.b.as_ref()[..100])), "in its index: shorter than its header");
    assert_eq!(said(unsafe { shapesfile_whole(r.b.as_ref().as_ptr(), 175, std::ptr::null_mut()) }), "shorter than its header");
    assert_eq!(said(unsafe { shapesfile_whole(r.with(&|c| c[0] = 0).as_ref().as_ptr(), 4096, std::ptr::null_mut()) }), "not a shapes file");

    // The uses of the first place, against the things and shapes of the file.
    let (_, at, from) = first_list(&r);
    let u = from[0] + 8;
    let uses = |why: &str, change: Change| assert_eq!(whole(&changed(&r.b, at, &|p| change(p))), why);
    uses("", &|_| ());
    uses("a use names a level that is not", &|p| p[u + 5] = 0x17);
    uses("the uses of a place in a list do not fit", &|p| p[u + 5] &= 15);
    uses("the uses of a place in a list do not fit", &|p| p[u + 5] = p[u + 5] & 15 | 0x90);
    uses("the uses of a place in a list do not fit", &|p| p[u + 27] = p[u + 27] & 15 | 0x20);
    uses("the uses of a place in a list do not fit", &|p| half(p, u - 4, 5).then_with(|| half(p, u - 2, u16::from_le_bytes([p[u - 2], p[u - 1]]) - 1)));
    uses("the uses of a place in a list are too long", &|p| half(p, u - 4, 3));
    uses("a use names a thing that is not around its place", &|p| set(p, u, get(p, u) - 1));
    uses("a use names a shape that is not in the file", &|p| p[u + 4] = 9);
    uses("a use has a mask of another length than its shape has groups", &|p| p[u + 12] = p[u + 12] & 15 | 0x10);
    uses("a use draws groups that its shape has not", &|p| p[u + 6] = 8);
    uses("the card of a use has a mask other than 1", &|p| p[u + 21] = 0);
    uses("the things of the uses of a place fall", &|p| p[u + 15..u + 29].rotate_left(7));
    uses("a use names a thing whose id is not larger than the units of the ground", &|p| set(p, u, 0));
    // One of its units is another, that lies between those before and behind it: the shape that it draws, or what its ground is made from.
    let e = &Read::entries(&Read::new(&r.b).unwrap().payload(at, 0).unwrap())[0];
    let kinds: Vec<(u8, bool)> = { let b = Read::new(&r.b).unwrap(); e.units.iter().map(|&u| (b.units[u as usize].kind, b.units[u as usize].made)).collect() };
    let instead = |k: usize| (if k == 0 { 0 } else { e.units[k - 1] + 1 }..e.units[k + 1]).find(|u| !e.units.contains(u)).expect("one that it does not name");
    let last = |k: usize| from[1] - 4 * (e.units.len() - k);
    let ground = kinds.iter().position(|k| *k == (3, false)).unwrap();
    uses("a place names a patch of the ground, and not what it is made from", &|p| set(p, last(ground), instead(ground)));
    let shape = (0..kinds.len()).find(|&k| kinds[k].0 == 0 && (k == 0 || e.units[k - 1] + 1 < e.units[k] || e.units[k] + 1 < e.units[k + 1])).unwrap();
    uses("a use names a shape that its place does not have", &|p| set(p, last(shape), instead(shape)));
}

/// Places at the borders of the grid and beside cells that are empty, and more cells than are kept at once: all that is around each of them is looked for.
#[test]
fn a_land_of_many_cells() {
    let mut f = small();
    f.cell = 512.0; // one place each
    f.units.retain(|u| !matches!(u.0, Name::Cell(..) | Name::Ground(..)));
    f.patches.clear();
    f.coarse.clear();
    let at = |x: i32, y: i32| (x * 5 + y * 3) % 7 != 0;
    f.places.clear();
    for (x, y) in (0..12).flat_map(|y| (0..12).map(move |x| (x, y))) {
        if !at(x, y) { continue }
        let id = FIRST + (y * 100 + x) as u32;
        f.units.push((Name::Cell(x as i16, y as i16), shapesfile::payload::cell((x as i16, y as i16), &[shapesfile::payload::Thing { id, model: 2, at: [0.0; 3], scale: 1.0, turn: [0.0, 0.0, 0.0, 1.0] }], None).unwrap()));
        let need = |t| Name::Texture(t, 0);
        f.places.push(Place { square: (x, y), uses: vec![shapesfile::file::Use { thing: id, shape: 0, level: 1, mask: 1 }], needs: vec![need(0), need(1)] });
    }
    let r = Right::new(&f);
    // A thing of the cell beside it is found too, two cells away it is not.
    let list = Name::List(1, 1);
    let p = Read::new(&r.b).unwrap().payload(r.number(list), 0).unwrap();
    let from = get(p.as_ref(), 16) as usize;
    let square = Read::entries(&p)[0].square;
    let near = (-1..2).flat_map(|y| (-1..2).map(move |x| (x, y))).filter(|d| at(square.0 + d.0, square.1 + d.1));
    for (dx, dy) in near.chain([(2, 0), (0, -2), (3, 3)]) {
        let id = FIRST + ((square.1 + dy) * 100 + square.0 + dx) as u32;
        let why = if dx.abs() < 2 && dy.abs() < 2 { "" } else { "a use names a thing that is not around its place" };
        assert_eq!(whole(&changed(&r.b, r.number(list), &|p| set(p, from + 8, id))), why, "{dx} {dy}");
    }
}

/// Each message that the reader has stands in a test here, with what brings it about; so one that nobody can meet, or that is new, is noticed.
#[test]
fn every_message_of_the_reader_is_met() {
    let (reader, tests) = (include_str!("../../../../runtime/core/shapes.cpp"), include_str!("reader.rs"));
    let all: BTreeSet<&str> = reader.split("\"shapes: ").skip(1).map(|m| m.split('"').next().unwrap()).collect();
    assert!(all.len() > 100);
    let tables = ["unit", "replica", "model", "block"].map(|t| format!("the {t} table is out of range"));
    let missing: Vec<_> = all.iter().filter(|m| !tests.contains(&format!("\"{m}\"")) && !tables.iter().any(|t| t == *m)).collect();
    // A list is never asked for without its block by the two that ask.
    assert_eq!(missing, [&concat!("a list of a place without", " its entry in the index")]);
}
