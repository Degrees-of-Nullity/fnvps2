//! The pictures behind the title (docs/invariants.md, 50.1 and 50.2), as the console has them: the file, then its light, haze and sky.

use corecheck as _; // links the C++
use room::{Alpha, Collision, Image, Indexed, Mesh, Point, Room};
use roomtool::titles::{self, Look, Picture, Shown, Where};
use std::ffi::{c_char, CStr};

const SECTOR: usize = 2048;
const CRC_BYTES: usize = 132_096;
const MAX_COUNT: usize = 32;
const MAX_PLACES: usize = 443;
const PIC_SECTORS: usize = 65;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct TitlePicEntry {
    first_sector: u32,
    crc32: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct TitlePlaceEntry {
    place: u16,
    picture: u8,
    zero: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct TitlePicHeader {
    count: u32,
    title_count: u32,
    place_count: u16,
    zero: u16,
    entries: [TitlePicEntry; MAX_COUNT],
    places: [TitlePlaceEntry; MAX_PLACES],
}

impl Default for TitlePicHeader {
    fn default() -> Self {
        Self {
            count: 0,
            title_count: 0,
            place_count: 0,
            zero: 0,
            entries: [TitlePicEntry::default(); MAX_COUNT],
            places: [TitlePlaceEntry::default(); MAX_PLACES],
        }
    }
}

extern "C" {
    fn core_title_pic_check_header(sector0: *const u8, sector0_bytes: u32, file_bytes: u32, out: *mut TitlePicHeader) -> *const c_char;
    fn core_title_pic_check_data(data: *const u8, bytes: u32, expected_crc: u32) -> bool;
    fn core_title_pic_for_place(header: *const TitlePicHeader, place: u16) -> i32;
    fn day_test_eval(hour: f32, enabled: i32, outdoors: i32, default_bg: *const u8, active: *mut i32, land: *mut f32, sky: *mut f32, actor: *mut f32, bg: *mut u8, band: *mut u8, night: *mut f32);
    fn haze_test_color(hour: f32, out: *mut u8);
    fn haze_test_fog(w: f32) -> f32;
}

fn check_header(bytes: &[u8]) -> Result<TitlePicHeader, String> {
    let mut out = TitlePicHeader::default();
    let sector0_len = bytes.len().min(SECTOR) as u32;
    let err = unsafe { core_title_pic_check_header(bytes.as_ptr(), sector0_len, bytes.len() as u32, &mut out) };
    match said(err) {
        None => Ok(out),
        Some(msg) => Err(msg),
    }
}

fn picture_ptr(base: *const u8, hdr: &TitlePicHeader, n: u32) -> *const u8 {
    if n >= hdr.count {
        std::ptr::null()
    } else {
        // SAFETY: `check_header` validated `first_sector >= 1` and `first_sector + 65 <= file_sectors`.
        unsafe { base.add(hdr.entries[n as usize].first_sector as usize * SECTOR) }
    }
}

fn check_pic_crc(base: *const u8, hdr: &TitlePicHeader, n: u32) -> bool {
    let p = picture_ptr(base, hdr, n);
    if p.is_null() {
        return false;
    }
    // SAFETY: validated inside `file_bytes` by `core_title_pic_check_header`.
    unsafe { core_title_pic_check_data(p, CRC_BYTES as u32, hdr.entries[n as usize].crc32) }
}

fn place_lookup(bytes: &[u8], number: u16) -> i32 {
    match check_header(bytes) {
        Ok(hdr) => unsafe { core_title_pic_for_place(&hdr, number) },
        Err(_) => -1,
    }
}

/// Memory with a page on both sides that nobody may touch. `reserve` takes all of it, `open` makes the middle usable.
#[cfg(windows)]
mod system {
    extern "system" {
        fn VirtualAlloc(at: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
        fn VirtualFree(at: *mut u8, size: usize, kind: u32) -> i32;
    }
    pub unsafe fn reserve(size: usize) -> *mut u8 {
        VirtualAlloc(std::ptr::null_mut(), size, 0x2000, 1)
    }
    pub unsafe fn open(at: *mut u8, size: usize) -> bool {
        !VirtualAlloc(at, size, 0x1000, 4).is_null()
    }
    pub unsafe fn free(at: *mut u8, _size: usize) {
        VirtualFree(at, 0, 0x8000);
    }
}
#[cfg(target_os = "linux")]
mod system {
    extern "C" {
        fn mmap(at: *mut u8, size: usize, protect: i32, flags: i32, file: i32, offset: i64) -> *mut u8;
        fn mprotect(at: *mut u8, size: usize, protect: i32) -> i32;
        fn munmap(at: *mut u8, size: usize) -> i32;
    }
    pub unsafe fn reserve(size: usize) -> *mut u8 {
        let at = mmap(std::ptr::null_mut(), size, 0, 0x22, -1, 0);
        assert!(at as isize != -1);
        at
    }
    pub unsafe fn open(at: *mut u8, size: usize) -> bool {
        mprotect(at, size, 3) == 0
    }
    pub unsafe fn free(at: *mut u8, size: usize) {
        munmap(at, size);
    }
}
const PAGE: usize = 4096;

/// Memory between two pages that nobody may touch.
struct Fenced {
    at: *mut u8,
    size: usize,
}
impl Fenced {
    fn new(size: usize) -> Fenced {
        let size = size.div_ceil(PAGE).max(1) * PAGE;
        // SAFETY: reserved with a page more on both sides; only the middle is given memory.
        unsafe {
            let all = system::reserve(size + 2 * PAGE);
            assert!(!all.is_null());
            let at = all.add(PAGE);
            assert!(system::open(at, size));
            Fenced { at, size }
        }
    }
    /// `n` bytes at its end or its beginning.
    #[allow(clippy::mut_from_ref)]
    fn part(&self, n: usize, end: bool) -> &mut [u8] {
        assert!(n <= self.size);
        // SAFETY: inside of the memory above; no test holds two that overlap.
        unsafe { std::slice::from_raw_parts_mut(self.at.add(if end { self.size - n } else { 0 }), n) }
    }
}
impl Drop for Fenced {
    fn drop(&mut self) {
        // SAFETY: what `new` reserved.
        unsafe { system::free(self.at.sub(PAGE), self.size + 2 * PAGE) };
    }
}

/// Memory for files that end where a page begins: the console cannot read one byte past the end of what it is given.
struct Ended(Fenced);
impl Ended {
    fn hold(bytes: usize) -> Ended {
        Ended(Fenced::new(bytes))
    }
    /// A copy of `bytes` that ends where memory ends.
    fn put(&self, bytes: &[u8]) -> *const u8 {
        let to = self.0.part(bytes.len(), true);
        to.copy_from_slice(bytes);
        to.as_ptr()
    }
}

fn said(message: *const c_char) -> Option<String> {
    // SAFETY: what the console returns is a string of its own, or nothing.
    unsafe { (!message.is_null()).then(|| CStr::from_ptr(message).to_string_lossy().into_owned()) }
}

/// A picture of 256 colours and a pattern of texels that depends on `seed`.
fn picture(seed: u8) -> Picture {
    let colors = std::array::from_fn(|i| [(i as u8) ^ seed, (i as u8).wrapping_mul(3).wrapping_add(seed), !(i as u8)]);
    let texels = (0..512 * 256).map(|at| ((at * 7 + at / 512 * 13 + usize::from(seed) * 29) % 256) as u8).collect();
    Picture { colors, texels }
}

fn u32at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn u16at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().expect("two bytes"))
}

/// What sector 0 says of the places of saves, read here on its own.
fn places_of(file: &[u8]) -> Vec<(u16, u8)> {
    (0..u16at(file, 272) as usize).map(|i| (u16at(file, 276 + 4 * i), file[278 + 4 * i])).collect()
}

/// 50.1: the console's check takes what the converter writes, finds each picture where the file says and each place of a save its picture.
/// Every truncation, each field of the first sector changed, a picture outside the file, two over each other, a place that names no picture
/// or comes not by number, rising, a byte where zero belongs: each is said in a message. A texel changed without its CRC is not seen in
/// the first sector, and is said when the picture is asked.
#[test]
fn titles_cpp_check_takes_what_is_written_and_refuses_damage() {
    assert_eq!(MAX_COUNT, 32);
    assert_eq!(MAX_PLACES, 443);
    assert_eq!(PIC_SECTORS, 65);
    let held = Ended::hold(32 * 65 * SECTOR + SECTOR);
    let check = |bytes: &[u8]| {
        let len = bytes.len();
        let ptr = held.put(bytes);
        let s = unsafe { std::slice::from_raw_parts(ptr, len) };
        check_header(s).err()
    };
    let place = |bytes: &[u8], number: u16| {
        let len = bytes.len();
        let ptr = held.put(bytes);
        let s = unsafe { std::slice::from_raw_parts(ptr, len) };
        place_lookup(s, number)
    };

    let pictures = [3, 200, 61].map(picture).to_vec();
    // Two of the three are for the title by chance; the places 5 and 300 have the pictures 1 and 0.
    let file = titles::write(&pictures, 2, &[(5, 1), (300, 0)]).expect("written");
    let hdr = check_header(&file).expect("what the converter wrote is taken");
    let at = held.put(&file);
    for n in 0..pictures.len() {
        assert_eq!(picture_ptr(at, &hdr, n as u32), unsafe { at.add((1 + 65 * n) * SECTOR) }, "picture {n} lies where the file says");
        assert!(check_pic_crc(at, &hdr, n as u32), "picture {n} is what its CRC says");
    }
    assert!(picture_ptr(at, &hdr, 3).is_null(), "no fourth picture");
    assert!(picture_ptr(at, &hdr, u32::MAX).is_null());
    assert!(!check_pic_crc(at, &hdr, 3), "and no CRC of a fourth");
    assert_eq!((place(&file, 5), place(&file, 300)), (1, 0), "which picture a place has");
    assert_eq!([0, 4, 6, 299, 301].map(|n| place(&file, n)), [-1; 5], "the other places have none");

    let none = titles::write(&[], 0, &[]).expect("written");
    let none_hdr = check_header(&none).expect("a file without pictures");
    assert!(picture_ptr(held.put(&none), &none_hdr, 0).is_null());
    assert_eq!(place(&none, 5), -1, "a place of a file without pictures has none");

    // The most a file holds: 32 pictures and 443 places.
    let all: Vec<Picture> = (0..32).map(picture).collect();
    let every: Vec<(u16, u8)> = (1..=443).map(|i| (i, (i % 32) as u8)).collect();
    let full = titles::write(&all, 32, &every).expect("written");
    let full_hdr = check_header(&full).expect("32 pictures and 443 places");
    let at = held.put(&full);
    assert_eq!(picture_ptr(at, &full_hdr, 31), unsafe { at.add((1 + 65 * 31) * SECTOR) });
    assert_eq!([1, 443, 0, 444].map(|n| place(&full, n)), [(1 % 32) as i32, (443 % 32) as i32, -1, -1]);

    // Every truncation of a file with one picture, and of one without.
    let file_one = titles::write(&[picture(9)], 1, &[(7, 0)]).expect("written");
    assert_eq!(file_one.len(), 66 * SECTOR);
    for size in 0..file_one.len() {
        assert!(check(&file_one[..size]).is_some(), "{size} bytes of one picture are not a file");
    }
    for size in 0..SECTOR {
        assert!(check(&none[..size]).is_some(), "{size} bytes of no picture are not a file");
    }
    assert_eq!(check(&none), None);

    // Each field changed in turn.
    let two = |number: u16, picture: u8| [number.to_le_bytes(), [picture, 0]].concat();
    let mut edits: Vec<(&str, usize, Vec<u8>)> = Vec::new();
    for at in 0..4 {
        edits.push(("the name", at, vec![file[at] ^ 0x20, file[at + 1], file[at + 2], file[at + 3]]));
    }
    for value in [1u32, 3, u32::MAX] {
        edits.push(("the version", 4, value.to_le_bytes().to_vec()));
    }
    for value in [33u32, u32::MAX] {
        edits.push(("how many pictures", 8, value.to_le_bytes().to_vec()));
    }
    for value in [4u32, u32::MAX] {
        edits.push(("how many by chance", 12, value.to_le_bytes().to_vec()));
    }
    for value in [0u32, 66, 130, u32::MAX - 63] {
        edits.push(("where a picture begins", 16, value.to_le_bytes().to_vec()));
    }
    for value in [0u32, 2, 65, 132, u32::MAX] {
        edits.push(("where a picture begins", 24, value.to_le_bytes().to_vec()));
    }
    for value in [0u32, 1, 100, 132, u32::MAX] {
        edits.push(("where a picture begins", 32, value.to_le_bytes().to_vec()));
    }
    for at in [40, 1000, 2044] {
        edits.push(("the rest of the sector", at, vec![0, 0, 0, 1]));
    }
    edits.push(("the rest of the sector", 284, vec![0x80, 0, 0, 0]));
    for value in [0u16, 1, 3, 444, u16::MAX] {
        edits.push(("how many places", 272, [value.to_le_bytes(), [0; 2]].concat()));
    }
    edits.push(("zero behind the count of places", 272, [2u16.to_le_bytes(), 1u16.to_le_bytes()].concat()));
    for at in [276, 280] {
        edits.push(("the zero of a place", at, vec![file[at], file[at + 1], file[at + 2], 1]));
        edits.push(("a place that names no picture", at, vec![file[at], file[at + 1], 3, 0]));
    }
    edits.push(("places that do not rise", 276, two(300, 1)));
    edits.push(("places that do not rise", 280, two(5, 0)));
    // Point 4 (#221): place 0 is refused by title_pic_check_header.
    edits.push(("place number zero", 276, two(0, 1)));
    for (what, at, value) in edits {
        let mut damaged = file.clone();
        damaged[at..at + value.len()].copy_from_slice(&value);
        let message = check(&damaged).unwrap_or_else(|| panic!("{what}: bytes {at} to {} set to {value:?} are taken", at + value.len()));
        assert!(message.starts_with("title_pic:"), "{what}: {message}");
    }

    // A picture may be left out by lowering the count, once the entry of the other is zero with it, as many or fewer are by chance, and
    // no place names it.
    let mut fewer = file.clone();
    fewer[8..12].copy_from_slice(&1u32.to_le_bytes());
    fewer[12..16].copy_from_slice(&1u32.to_le_bytes());
    fewer[24..40].fill(0);
    assert!(check(&fewer).is_some(), "the place 5 still names picture 1");
    fewer[272..284].copy_from_slice(&[1u16.to_le_bytes().to_vec(), vec![0; 2], two(300, 0), vec![0; 4]].concat());
    // Point 5 (#221): untruncated buffer still holding 3-picture length is rejected for count = 1.
    assert!(check(&fewer).is_some(), "extra sectors beyond (1 + 65 * count) * 2048 must be rejected");
    fewer.truncate(66 * SECTOR);
    let fewer_hdr = check_header(&fewer).expect("one picture, its entry whole, and its place");
    assert_eq!((place(&fewer, 300), place(&fewer, 5)), (0, -1));
    let at = held.put(&fewer);
    assert!(check_pic_crc(at, &fewer_hdr, 0));
    assert!(picture_ptr(at, &fewer_hdr, 1).is_null());

    // A CRC that is not the picture's is for `title_pic_check_data` to say, and so is a texel changed.
    let mut damaged = file.clone();
    damaged[20] ^= 1;
    let damaged_hdr = check_header(&damaged).expect("the first sector does not hold the picture");
    let at = held.put(&damaged);
    assert!(!check_pic_crc(at, &damaged_hdr, 0), "the CRC is not the picture's");
    let mut damaged = file.clone();
    damaged[66 * SECTOR + 1024 + 50_000] ^= 0x80;
    let damaged_hdr = check_header(&damaged).expect("header still valid");
    let at = held.put(&damaged);
    assert!(check_pic_crc(at, &damaged_hdr, 0), "the first picture is whole");
    assert!(!check_pic_crc(at, &damaged_hdr, 1), "a texel of the second was changed");
}

/// 50.1: 2,000 files damaged by chance and 2,000 made of chance. The check never stops; a file it takes holds every picture whole inside
/// it, and says of its places what sector 0 says; asking a picture's CRC never stops either. Bytes changed by chance inside one picture
/// do not keep its CRC.
#[test]
fn titles_cpp_check_survives_damaged_files() {
    let whole = titles::write(&[picture(7), picture(250)], 2, &[(5, 1), (300, 0)]).expect("written");
    let room = 2081 * SECTOR; // as long as 32 pictures: the check is asked to the end of a full file
    let held = Ended::hold(room);
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        seed
    };

    // Gives the console the file; where it lies, when the first sector was taken (and every picture whole inside it), and nothing when refused.
    let ask = |m: &[u8]| -> Option<(*const u8, TitlePicHeader)> {
        let at = held.put(m);
        let bounded = unsafe { std::slice::from_raw_parts(at, m.len()) };
        let hdr = check_header(bounded).ok()?;
        let places = places_of(m);
        for n in 0..u32at(m, 8) as usize {
            let picture = picture_ptr(at, &hdr, n as u32);
            // SAFETY: both are inside the file, or the comparison is all that is asked.
            unsafe {
                assert!(picture >= at && picture.add(CRC_BYTES) <= at.add(m.len()), "picture {n} of {} bytes is not whole inside the file", m.len());
            }
            check_pic_crc(at, &hdr, n as u32);
        }
        // SAFETY: the file is whole in memory, and the function reads header only.
        unsafe {
            for (number, picture) in &places {
                assert_eq!(core_title_pic_for_place(&hdr, *number), i32::from(*picture), "the place {number} of a file that was taken");
            }
            for number in [0u16, 1, 700, u16::MAX] {
                if !places.iter().any(|p| p.0 == number) {
                    assert_eq!(core_title_pic_for_place(&hdr, number), -1, "the place {number} is not in the file");
                }
            }
        }
        Some((at, hdr))
    };

    let (mut taken, mut refused, mut told) = (0, 0, 0);
    for turn in 0..2000 {
        let mut m = whole.clone();
        let mut changed = vec![];
        for _ in 0..1 + turn % 4 {
            let pos = (next() as usize) % m.len();
            m[pos] ^= ((seed >> 33) as u8).max(1);
            changed.push(pos);
        }
        if let Some((at, hdr)) = ask(&m) {
            taken += 1;
            for n in 0..2 {
                let from = (1 + 65 * n) * SECTOR;
                if changed.iter().all(|p| (from..from + CRC_BYTES).contains(p)) {
                    assert!(!check_pic_crc(at, &hdr, n as u32), "picture {n} was damaged at {changed:?} and its CRC said nothing");
                    told += 1;
                }
            }
        } else {
            refused += 1;
        }
    }
    assert!(taken > 1000 && refused > 10 && told > 500, "{taken} damaged files were taken, {refused} refused, and {told} pictures were told by their CRC");

    // 2,000 made of chance, as long as 32 pictures. Every other one begins like a file (the name, version 2, how many pictures, how many by
    // chance): each picture in its place or in anybody's, and places of saves by number, rising, naming pictures that are there; then turn
    // by turn nothing, or one or two of its bytes of the first sector changed by chance. The others are chance from the first byte.
    let chance: Vec<u8> = (0..room).map(|_| next() as u8).collect();
    let mut taken = 0;
    for turn in 0..2000 {
        let mut m = chance.clone();
        if turn % 2 == 0 {
            m[..SECTOR].fill(0);
            m[..4].copy_from_slice(b"TITL");
            m[4..8].copy_from_slice(&2u32.to_le_bytes());
            let count = next() % 34;
            m[8..12].copy_from_slice(&(count as u32).to_le_bytes());
            let by_chance = if next() % 8 == 0 { next() % 34 } else { next() % (count + 1) };
            m[12..16].copy_from_slice(&(by_chance as u32).to_le_bytes());
            for n in 0..32u64 {
                let sector = if n >= count { 0 } else if next() % 8 == 0 { next() % 200 } else { 1 + 65 * n };
                let (first, second) = (16 + 8 * n as usize, 20 + 8 * n as usize);
                m[first..first + 4].copy_from_slice(&u32::try_from(sector).expect("a sector").to_le_bytes());
                m[second..second + 4].copy_from_slice(&(if sector == 0 { 0 } else { next() as u32 }).to_le_bytes());
            }
            let places = next() % 444;
            m[272..274].copy_from_slice(&(places as u16).to_le_bytes());
            let mut last = 0u16;
            for i in 0..places {
                let number = last + 1 + (next() % 5) as u16;
                let picture = if count == 0 { 33 } else { (next() % count) as u8 };
                let at = 276 + 4 * i as usize;
                m[at..at + 4].copy_from_slice(&[number.to_le_bytes().to_vec(), vec![picture, 0]].concat());
                last = number;
            }
            for _ in 0..turn % 3 {
                let i = (next() % 443) as usize;
                match next() % 8 {
                    0 => m[272] = next() as u8,                                  // how many places
                    1 => m[274] = 1,                                            // zero
                    2 => m[276 + 4 * i] = next() as u8,                         // the number of a place
                    3 => m[278 + 4 * i] = (next() % 34) as u8,                  // the picture of a place
                    4 => m[279 + 4 * i] = 1,                                    // the zero of a place
                    5 => m[16 + 8 * i % 32 * 8 + 8 * (i / 4 % 8)] = next() as u8, // an entry, behind the count or not
                    6 => m[12] = (next() % 34) as u8,                           // how many by chance
                    _ => m[next() as usize % SECTOR] = next() as u8,           // anywhere in the sector
                }
            }
        }
        let slice_len = if turn % 2 == 0 {
            let c = u32at(&m, 8);
            if c <= 32 && next() % 4 != 0 {
                (1 + 65 * c as usize) * SECTOR
            } else {
                room
            }
        } else {
            room
        };
        taken += usize::from(ask(&m[..slice_len]).is_some());
    }
    assert!(taken >= 50, "{taken} files of chance were taken: each was asked to the end");
}

/// A texture of one colour.
fn flat(color: [u8; 3]) -> Indexed {
    Image::from_fn(8, 8, |_, _| [color[0], color[1], color[2], 255]).index(Alpha::Opaque)
}

/// A quad with a texture of its own, lit white.
fn panel(texture: usize, points: [[f32; 3]; 4]) -> Mesh {
    Mesh { texture, points: points.map(|position| Point { position, normal: [0.0; 3], uv: [0.5; 2], color: [1.0; 3] }).to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
}

/// The room of a view for trying in Kilnlight's tale: the view is at a place of the story, and the row of that place says its room.
fn room_number(tale: &kilnlight::tale::Tale, view: &titles::View) -> u16 {
    let Where::Room(place) = view.at else { panic!("{}: the views for trying are in rooms", view.name) };
    let form = tale.story.forms.iter().position(|f| f.id == place).expect("the place of the view is in the story");
    tale.story.places.iter().find(|p| p.form as usize == form).expect("a row of a place").room
}

/// A room as its file has it, with every corner where the console will have it: what the disc's picture is drawn from.
fn as_on_disc(room: &Room) -> Room {
    Room::read(&room.write()).expect("the room as its file has it")
}

/// Point 1 (#221): round-trip `roomtool::titles::file(...)` directly into `runtime/core/title_pic.h`
/// for 0, 1, and 32 pictures (header, exact length, CRC-32, and place lookup).
#[test]
fn titles_file_round_trips_0_1_and_32_through_title_pic() {
    use roomtool::titles::{Saved, View};
    let room0 = {
        let tex = vec![Image::from_fn(8, 8, |x, y| [(x * 31) as u8, (y * 31) as u8, ((x + y) * 15) as u8, 255]).index(Alpha::Opaque)];
        let pts = [[100.0, -200.0, -200.0], [100.0, 200.0, -200.0], [100.0, 200.0, 200.0], [100.0, -200.0, 200.0]];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let m = Mesh {
            texture: 0,
            points: (0..4).map(|i| Point { position: pts[i], normal: [0.0; 3], uv: uvs[i], color: [1.0; 3] }).collect(),
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        Room::build([0.0; 3], 0.0, tex, &[m], Collision::build(&[]).expect("nothing solid"))
    };
    struct OneRoom(Room);
    impl titles::Source for OneRoom {
        fn room_of(&self, place: u32) -> Option<u16> { (place == 42).then_some(0) }
        fn room(&self, number: u16) -> Result<Room, String> {
            if number == 0 { Ok(Room::read(&self.0.write()).expect("room")) } else { Err("missing".into()) }
        }
        fn piece(&self, _: [f32; 2]) -> Result<Option<titles::Piece>, String> { Ok(None) }
    }
    let src = OneRoom(room0);
    let saved = [Saved { number: 7, room: 0, square: None }];
    for count in [0usize, 1, 32] {
        let views: Vec<View> = (0..count).map(|i| View {
            at: Where::Room(42),
            eye: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            hour: 15.5,
            name: "r",
            shown: if i % 2 == 0 { Shown::Chance } else { Shown::Place },
        }).collect();
        let (bytes, notes) = titles::file(&views, &src, &saved, |_, _, _| {});
        assert!(notes.is_empty(), "count={count}: {notes:?}");
        assert_eq!(bytes.len(), (1 + count * PIC_SECTORS) * SECTOR);
        let held = Ended::hold(bytes.len());
        let at = held.put(&bytes);
        let bounded = unsafe { std::slice::from_raw_parts(at, bytes.len()) };
        let hdr = check_header(bounded).unwrap_or_else(|e| panic!("count={count}: {e}"));
        assert_eq!(hdr.count as usize, count);
        for n in 0..count {
            assert!(check_pic_crc(at, &hdr, n as u32), "count={count} pic={n} CRC mismatch");
        }
        let want_place = if count == 0 { -1 } else { 0 };
        assert_eq!(unsafe { core_title_pic_for_place(&hdr, 7) }, want_place, "count={count}");
    }
}

/// 50.1: Kilnlight's disc has the file of the pictures, as it was written (never packed) and in whole sectors, and the folder of its files
/// the same file. It has a picture for each of the four views for trying, those for the title by chance first: each is what the drawing gives of the
/// view's room as its file has it, from its eye, after the palette. Each place of the story has the picture drawn in its room. Read from
/// the disc, the console's check takes the file, finds each picture where the file says and whole, and each place its picture.
#[test]
fn the_disc_of_kilnlight_has_the_pictures_of_the_title() {
    let tale = kilnlight::tale::make();
    let disc = kilnlight::build(b"\x7fELF".to_vec(), roomtool::disc::Video::Auto).expect("the disc of Kilnlight");
    let raw = iso::read(&disc.image).expect("the disc is read");
    let on_disc = raw.iter().find(|f| f.name == "TITLES.DAT").expect("TITLES.DAT is on the disc");
    assert!(on_disc.data.starts_with(b"TITL"), "as it was written: never packed");
    assert_eq!(on_disc.data.len() % SECTOR, 0, "whole sectors");
    let in_folder = kilnlight::extra(&tale).into_iter().find(|f| f.name == "TITLES.DAT").expect("the folder of its files has it too");
    assert_eq!(on_disc.data, in_folder.data, "the same file on the disc and in the folder of files");

    // What the views for trying give: by chance first, then the rest, each in the order of the table.
    let views = kilnlight::views::TRIAL;
    let order: Vec<usize> = (0..views.len()).filter(|&n| views[n].shown == Shown::Chance).chain((0..views.len()).filter(|&n| views[n].shown == Shown::Place)).collect();
    let pictures: Vec<Picture> = order.iter().map(|&n| titles::quantize(&titles::draw(&as_on_disc(&tale.rooms[usize::from(room_number(&tale, &views[n]))]), views[n].at == Where::Land, &views[n].look()))).collect();
    let chance = views.iter().filter(|v| v.shown == Shown::Chance).count();
    let mut places: Vec<(u16, u8)> = tale.story.places.iter().filter_map(|p| order.iter().position(|&n| room_number(&tale, &views[n]) == p.room).map(|first| (p.form, first as u8))).collect();
    places.sort_by_key(|p| p.0);
    let want = titles::write(&pictures, chance, &places).expect("written");
    let first = on_disc.data.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(on_disc.data.len().min(want.len()));
    let part = if first < SECTOR { "the head of the file".to_string() } else { format!("picture {}", (first / SECTOR - 1) / 65) };
    assert!(on_disc.data == want, "{part}, first apart at byte {first}: {} bytes against {}", on_disc.data.len(), want.len());

    let held = Ended::hold(on_disc.data.len());
    let at = held.put(&on_disc.data);
    let bounded = unsafe { std::slice::from_raw_parts(at, on_disc.data.len()) };
    let hdr = check_header(bounded).expect("the console takes the file from the disc");
    assert!(picture_ptr(at, &hdr, pictures.len() as u32).is_null(), "no picture past the last");
    for n in 0..pictures.len() {
        assert_eq!(picture_ptr(at, &hdr, n as u32), unsafe { at.add((1 + 65 * n) * SECTOR) }, "picture {n} lies where the file says");
        assert!(check_pic_crc(at, &hdr, n as u32), "picture {n} is what its CRC says");
    }
    for &(number, picture) in &places {
        assert_eq!(unsafe { core_title_pic_for_place(&hdr, number) }, i32::from(picture), "the place {number} has the picture drawn in its room");
    }
    assert!(!places.is_empty() && pictures.len() == views.len(), "{} pictures for {} views, and {} places with a picture", pictures.len(), views.len(), places.len());
}

/// What the console works out for an hour, on the land or in a room, with day and night on: `day_eval`, and the colour of its haze.
struct Console {
    active: bool,
    land: [f32; 3],
    sky: [f32; 3],
    back: [u8; 3],
    band: [u8; 4],
    haze: [u8; 3],
}

/// The colour behind everything that the piece of land has of its own, and that the console is asked with.
const BEHIND: [u8; 3] = [3, 5, 7];

fn console(hour: f32, land: bool) -> Console {
    let (mut active, mut land_tint, mut sky, mut actor, mut back, mut band, mut night, mut haze) = (0, [0.0f32; 3], [0.0f32; 3], [0.0f32; 3], [0u8; 3], [0u8; 4], 0.0f32, [0u8; 3]);
    // SAFETY: each is given memory of its own, and none is written past its length.
    unsafe {
        day_test_eval(hour, 1, i32::from(land), BEHIND.as_ptr(), &mut active, land_tint.as_mut_ptr(), sky.as_mut_ptr(), actor.as_mut_ptr(), back.as_mut_ptr(), band.as_mut_ptr(), &mut night);
        haze_test_color(hour, haze.as_mut_ptr());
    }
    Console { active: active != 0, land: land_tint, sky, back, band, haze }
}

const SKY: [u8; 3] = [30, 90, 200];
const NEAR: [u8; 3] = [200, 60, 50];
const HALF: [u8; 3] = [40, 160, 90];
const FAR: [u8; 3] = [120, 90, 200];

/// A piece of the land to look at from the origin, along +x: to the left (+y) a wall near, 1000 away, with a sky above it, and over
/// the sky the colour behind everything; to the right (−y) a wall half way into the haze, 12,800 away, with a wall far, 60,000 away,
/// above it. Each of a colour of its own.
fn land_piece() -> Room {
    // The sky is a texture of 256 x 128 over a batch longer than 22,500 in one direction (`day_find_sky`).
    let textures = vec![Image::from_fn(256, 128, |_, _| [SKY[0], SKY[1], SKY[2], 255]).index(Alpha::Opaque), flat(NEAR), flat(HALF), flat(FAR)];
    let sky = panel(0, [[70_000.0, 0.0, 0.0], [70_000.0, 70_000.0, 0.0], [70_000.0, 70_000.0, 35_114.0], [70_000.0, 0.0, 35_114.0]]);
    let near = panel(1, [[1000.0, 0.0, -600.0], [1000.0, 4000.0, -600.0], [1000.0, 4000.0, 100.0], [1000.0, 0.0, 100.0]]);
    let half = panel(2, [[12_800.0, -12_800.0, -8_720.0], [12_800.0, 0.0, -8_720.0], [12_800.0, 0.0, 0.0], [12_800.0, -12_800.0, 0.0]]);
    let far = panel(3, [[60_000.0, -60_000.0, 0.0], [60_000.0, 0.0, 0.0], [60_000.0, 0.0, 60_000.0], [60_000.0, -60_000.0, 60_000.0]]);
    let mut room = Room::build([0.0; 3], 0.0, textures, &[sky, near, half, far], Collision::build(&[]).expect("nothing solid"));
    room.background = BEHIND;
    room
}

/// 50.2: a view has the light, the haze and the sky of its hour as the console has them in play. For every minute of the clock, and off
/// the clock, on the land and in a room, what the drawing works out is what the console's own `day_eval` and `day_haze_color` give, to the
/// bit: the light of the land and of the sky, the colour behind everything, the glow over the horizon and the haze. And the piece of land
/// with its walls and its sky shows at every hour of the console's table what its sums say: the sky in the light of the sky, the near wall
/// in the light of the land, the wall half way into the haze with the haze over it, the far wall as the haze itself, and the colour behind
/// everything. In a room there is none of it: the textures as they are.
#[test]
fn title_views_have_the_light_haze_and_sky_of_their_hour() {
    let hours = || (0..=24 * 60).map(|minute| minute as f32 / 60.0).chain([-3.0f32, 24.0, 27.25, 49.5, 1e9, 15.5001, 7.0 / 60.0, f32::NAN, f32::NEG_INFINITY, f32::INFINITY]);
    for land in [true, false] {
        for hour in hours() {
            let mine = titles::light(hour, land, BEHIND);
            let console = console(hour, land);
            assert_eq!(mine.day, console.active, "hour {hour}");
            for k in 0..3 {
                assert_eq!(mine.land[k].to_bits(), console.land[k].to_bits(), "the light of the land at hour {hour}");
                assert_eq!(mine.sky[k].to_bits(), console.sky[k].to_bits(), "the light of the sky at hour {hour}");
            }
            assert_eq!(mine.clear, console.back, "the colour behind everything at hour {hour}");
            assert_eq!(mine.band, console.band, "the glow over the horizon at hour {hour}");
            assert_eq!(mine.haze, land.then_some(console.haze), "the haze at hour {hour}");
        }
    }

    let piece = land_piece();
    let texel = |picture: &[[u8; 3]], x: usize, y: usize| picture[y * titles::WIDE + x];
    // The console's sums: a texel in the light of a tint, and under 128 of haze it fades into the colour of the haze.
    let lit = |texel: [u8; 3], tint: [f32; 3]| std::array::from_fn::<f64, 3, _>(|k| f64::from(texel[k]) * (128.0 * f64::from(tint[k])).floor() / 128.0);
    let fades = |color: [f64; 3], fog: f64, into: [u8; 3]| std::array::from_fn(|k| if fog < 128.0 { (color[k] * fog + f64::from(into[k]) * (128.0 - fog)) / 128.0 } else { color[k] });
    let hours = [0.0, 2.75, 5.5, 6.0, 6.5, 7.25, 8.0, 10.0, 12.0, 13.75, 15.5, 16.75, 18.0, 18.75, 19.5, 20.75, 22.0, 23.0];
    for hour in hours {
        let console = console(hour, true);
        let picture = titles::draw(&piece, true, &Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour });
        // SAFETY: only a number is asked for.
        let (near, half, far) = unsafe { (haze_test_fog(1000.0), haze_test_fog(12_800.0), haze_test_fog(60_000.0)) };
        assert_eq!((near, half, far), (255.0, 63.75, 0.0), "the console's haze at the three walls");
        let readings = [
            ("the sky, in the light of the sky", 100, 40, lit(SKY, console.sky)),
            ("the colour behind everything", 100, 12, console.back.map(f64::from)),
            ("the wall near, in the light of the land", 100, 200, fades(lit(NEAR, console.land), f64::from(near).floor(), console.haze)),
            ("the wall half way into the haze", 400, 200, fades(lit(HALF, console.land), f64::from(half).floor(), console.haze)),
            ("the wall far: the haze itself", 400, 40, fades(lit(FAR, console.land), f64::from(far).floor(), console.haze)),
        ];
        for (what, x, y, want) in readings {
            let got = texel(&picture, x, y);
            for k in 0..3 {
                assert!(i32::from(got[k]).abs_diff((want[k].min(255.0) + 0.5) as i32) <= 1, "hour {hour}: {what} at {x}, {y} is {got:?}, not {want:?}");
            }
        }
    }

    // In a room there is none of it.
    let picture = titles::draw(&piece, false, &Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour: 18.0 });
    for (x, y, want) in [(100, 40, SKY), (100, 200, NEAR), (400, 200, HALF), (400, 40, FAR), (100, 12, BEHIND)] {
        assert_eq!(texel(&picture, x, y), want, "in a room at {x}, {y}");
    }
}

/// 35.5: what the haze covers wholly has the colour of the sky behind it. A wall far beyond the haze stands before a sky of the colour
/// that the low sky has on the disc; at every quarter of an hour what is drawn of the wall is the sky beside it with the hour's glow
/// over it, so that it is never brighter than that sky, nor darker, by more than 3 of 255.
#[test]
fn a_far_thing_in_the_haze_is_as_bright_as_the_sky_behind_it() {
    const LOW_SKY: [u8; 3] = [190, 179, 149];
    let textures = vec![Image::from_fn(256, 128, |_, _| [LOW_SKY[0], LOW_SKY[1], LOW_SKY[2], 255]).index(Alpha::Opaque), flat([20, 20, 20])];
    let sky = panel(0, [[70_000.0, -70_000.0, -35_000.0], [70_000.0, 70_000.0, -35_000.0], [70_000.0, 70_000.0, 60_000.0], [70_000.0, -70_000.0, 60_000.0]]);
    let wall = panel(1, [[60_000.0, -60_000.0, -30_000.0], [60_000.0, 0.0, -30_000.0], [60_000.0, 0.0, 30_000.0], [60_000.0, -60_000.0, 30_000.0]]);
    let mut room = Room::build([0.0; 3], 0.0, textures, &[sky, wall], Collision::build(&[]).expect("nothing solid"));
    room.background = BEHIND;
    for quarter in 0..24 * 4 {
        let hour = quarter as f32 / 4.0;
        let picture = titles::draw(&room, true, &Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour });
        let at = |x: usize| picture[120 * titles::WIDE + x];
        let (sky, wall, glow) = (at(100), at(400), console(hour, true).band);
        for k in 0..3 {
            // The glow lies behind the wall, 88,000 away, and so over the sky of the disc, which is farther, but not over this one.
            let share = f64::from(glow[3]) / 128.0 * 0.75;
            let behind = f64::from(sky[k]) * (1.0 - share) + f64::from(glow[k]) * share;
            assert!((f64::from(wall[k]) - behind).abs() <= 3.0, "hour {hour}: the wall in the haze is {wall:?}, and the sky behind it {sky:?} with the glow {glow:?}");
        }
    }
}
