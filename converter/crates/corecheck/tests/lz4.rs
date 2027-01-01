//! The engine's unpacker (`runtime/core/lz4.h`) against the simple one of the crate `pack`. Input and output end where memory ends, or
//! begin where it begins: a byte outside stops the test.

use corecheck as _;
use pack::{pack_block, unpack_block};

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

mod engine {
    extern "C" {
        pub fn lz4_block(from: *const u8, packed: u32, to: *mut u8, size: u32) -> bool;
        pub fn crc_of(from: *const u8, bytes: u32) -> u32;
        pub fn lz4_pack_most(size: u32) -> u32;
        pub fn lz4_pack_whole(from: *const u8, size: u32, to: *mut u8) -> u32;
        pub fn packed_memory(file: *const u8, bytes: u32) -> u32;
        pub fn packed_whole(file: *const u8, memory: *mut u8, bytes: u32, parts: u32, most: u32, longest: *mut u32) -> i32;
    }
}
/// Whether the block made exactly as many bytes as `to` has.
fn lz4_block(from: &[u8], to: &mut [u8]) -> bool {
    // SAFETY: the engine is told how long both are.
    unsafe { engine::lz4_block(from.as_ptr(), from.len() as u32, to.as_mut_ptr(), to.len() as u32) }
}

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

struct Random(u32);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((u64::from(self.0) * n as u64) >> 32) as usize
    }
}

/// Bytes as files have them: noise, repeats from near and far, long rows of one or a few bytes.
fn made(r: &mut Random, size: usize) -> Vec<u8> {
    let mut out: Vec<u8> = vec![];
    while out.len() < size {
        let n = 1 + [r.below(4), r.below(20), r.below(70), r.below(1500)][r.below(4)];
        if out.is_empty() || r.below(3) == 0 {
            let kinds = [2, 16, 256][r.below(3)];
            out.extend((0..n).map(|_| r.below(kinds) as u8));
        } else {
            let far = [9, 40, 5000, 70_000][r.below(4)];
            let distance = 1 + r.below(out.len().min(far));
            (0..n).for_each(|_| out.push(out[out.len() - distance]));
        }
    }
    out.truncate(size);
    out
}

/// What the engine makes of a block, at both ends of the memory; None: it says no.
fn engine(block: &[u8], size: usize, room: &[Fenced; 2]) -> Option<Vec<u8>> {
    let [a, b] = [false, true].map(|end| {
        let (from, to) = (room[0].part(block.len(), end), room[1].part(size, end));
        from.copy_from_slice(block);
        to.fill(0xa5);
        lz4_block(from, to).then(|| to.to_vec())
    });
    assert_eq!(a, b, "the place of the memory makes a difference");
    a
}

#[test]
fn every_block_comes_back() {
    let (mut r, room) = (Random(1), [Fenced::new(1 << 17), Fenced::new(1 << 16)]);
    let mut packed = [0, 0];
    for i in 0..3000 {
        let size = match i { 0..=99 => i, _ => 1 + r.below([40, 700, 1 << 16][i % 3]) };
        let raw = made(&mut r, size);
        let block = pack_block(&raw);
        assert_eq!(unpack_block(&block, size).as_ref(), Ok(&raw));
        assert_eq!(engine(&block, size, &room).as_ref(), Some(&raw), "block {i} of {size} bytes");
        packed = [packed[0] + size, packed[1] + block.len()];
        for wrong in [size.wrapping_sub(1), size + 1] {
            assert!(wrong > 1 << 16 || engine(&block, wrong, &room).is_none(), "block {i} is taken for {wrong} bytes");
        }
    }
    println!("{} bytes in {}", packed[0], packed[1]);
}

/// Damaged blocks: the same answer as the simple unpacker's, and no byte outside.
#[test]
fn damaged_blocks_do_no_harm() {
    let (mut r, room) = (Random(2), [Fenced::new(1 << 17), Fenced::new(1 << 16)]);
    let (mut taken, mut size, mut good) = (0, 0, vec![]);
    for i in 0..60_000 {
        // Packing is what takes long: each block is damaged in six ways.
        if i % 6 == 0 {
            size = 1 + r.below([30, 300, 3000][i / 6 % 3]);
            good = pack_block(&made(&mut r, size));
        }
        let mut block = good.clone();
        for _ in 0..1 + r.below(3) {
            match r.below(4) {
                0 => block.truncate(1 + r.below(block.len())),
                1 => block.push(r.below(256) as u8),
                _ => {
                    let at = r.below(block.len());
                    block[at] = [0, 15, 240, 255, r.below(256) as u8][r.below(5)];
                }
            }
        }
        let right = unpack_block(&block, size).ok();
        taken += u32::from(right.is_some());
        assert_eq!(engine(&block, size, &room), right, "damaged block {i} of {size} bytes: {block:02x?}");
    }
    println!("{taken} of 60000 were still blocks");
    assert!(taken > 1000);
}

/// Bytes that were never a block.
#[test]
fn noise_does_no_harm() {
    let (mut r, room) = (Random(3), [Fenced::new(1 << 12), Fenced::new(1 << 14)]);
    for _ in 0..200_000 {
        let (n, size) = (r.below(60), r.below(400));
        let block: Vec<u8> = (0..n).map(|_| [0, 15, 31, 240, 255, 1, r.below(256) as u8][r.below(7)]).collect();
        assert_eq!(engine(&block, size, &room), unpack_block(&block, size).ok(), "{size} bytes from {block:02x?}");
    }
}

/// 0: unpacked, with the bytes; 1: refused by its header; 2: damaged; 3: it waits for ever. The last: most bytes made at once.
fn whole(file: &[u8], parts: usize, most: usize, end: bool) -> (usize, Vec<u8>, usize) {
    let bytes = file.len() as u32;
    let size = unsafe { engine::packed_memory(file.as_ptr(), bytes) } as usize;
    if size == 0 {
        return (1, vec![], 0);
    }
    let memory = Fenced::new(size);
    let (m, mut longest) = (memory.part(size, end), 0);
    m.fill(0xa5);
    let how = unsafe { engine::packed_whole(file.as_ptr(), m.as_mut_ptr(), bytes, parts as u32, most as u32, &mut longest) };
    (how as usize, m[..u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize].to_vec(), longest as usize)
}

/// Whole files are unpacked where they lie, whatever part of them has been read, and no byte before it was read.
#[test]
fn files_are_unpacked_in_place() {
    let mut r = Random(4);
    let mut packed = 0;
    for i in 0..200 {
        let size = 1 + r.below([300, 65536 * 2, 65536 * 7][i % 3]);
        // Some hardly shrink, some have parts that do not at all.
        let mut raw = made(&mut r, size);
        if i % 4 > 1 {
            let (from, to) = (r.below(size), r.below(size));
            (from.min(to)..from.max(to)).for_each(|k| raw[k] = r.below(256) as u8);
        }
        let Some(file) = pack::pack(&raw) else { continue };
        packed += 1;
        assert_eq!(pack::unpack(&file).as_ref(), Ok(&raw));
        let mut sequence = 0;
        pack::sequences(&file[16..], |letters, copy| { sequence = sequence.max(letters.len() + copy.map_or(0, |c| c.0)); Ok(()) }).unwrap();
        for way in 0..3 {
            let (parts, most) = (1 + r.below(40), [1, 100, 20_000, 1 << 24][r.below(4)]);
            let (how, made, longest) = whole(&file, parts, most, (i + way) % 2 == 0);
            assert_eq!(how, 0, "file {i} of {size} bytes in {parts} parts, {most} at a time");
            assert!(made == raw, "file {i} of {size} bytes came out differently");
            // It stops with the sequence that passes what was asked for.
            assert!(longest < most + sequence, "{longest} bytes at once instead of {most}; the longest sequence makes {sequence}");
        }
    }
    println!("{packed} files");
    assert!(packed > 100);
}

/// Damaged files: refused, or unpacked to something; never a byte outside.
#[test]
fn damaged_files_do_no_harm() {
    let mut r = Random(5);
    let (mut how, mut good) = ([0; 4], None);
    for i in 0..6000 {
        if i % 6 == 0 {
            let size = 1 + r.below([500, 65536 * 2][usize::from(i % 48 == 0)]);
            good = pack::pack(&made(&mut r, size));
        }
        let Some(mut file) = good.clone() else { continue };
        for _ in 0..1 + r.below(3) {
            let at = if r.below(2) == 0 { r.below(20.min(file.len())) } else { r.below(file.len()) };
            file[at] = [0, 1, 127, 128, 255, r.below(256) as u8][r.below(6)];
        }
        how[whole(&file, 3, [7, 1 << 24][r.below(2)], i % 2 == 0).0] += 1;
    }
    println!("unpacked, refused, damaged, never whole: {how:?}");
    assert!(how[0] > 50 && how[1] > 50 && how[2] > 50 && how[3] == 0);
}

/// A file that is shorter than it says is refused at once; one that says it makes more than its blocks do is damaged, and not waited for.
#[test]
fn headers_that_lie() {
    let raw = made(&mut Random(6), 65536);
    let good = pack::pack(&raw).unwrap();
    let try_it = |change: &dyn Fn(&mut [u32; 3])| {
        let mut file = good.clone();
        let mut head = [4, 8, 12].map(|at| u32::from_le_bytes(good[at..at + 4].try_into().unwrap()));
        change(&mut head);
        head.iter().enumerate().for_each(|(i, n)| file[4 + 4 * i..8 + 4 * i].copy_from_slice(&n.to_le_bytes()));
        let how = whole(&file, 5, 1000, true).0;
        assert_eq!(whole(&file, 5, 1000, false).0, how);
        how
    };
    assert_eq!(try_it(&|_| ()), 0);
    assert_eq!(try_it(&|h| h[2] += 1), 1, "longer than the file");
    assert_eq!(try_it(&|h| h[2] -= 1), 1, "shorter than the file");
    assert_eq!(try_it(&|h| h[1] = h[0] - 64), 1, "less room than it makes");
    assert_eq!(try_it(&|h| (h[0], h[1]) = (h[2] - 100, (h[2] - 64) & !63)), 1, "less room than it takes itself");
    assert_eq!(try_it(&|h| h[0] += 1), 2, "one byte more than its blocks make");
    assert_eq!(try_it(&|h| h[0] -= 1), 2, "one byte less");
}

/// What the console packs comes back from both unpackers, fits its memory and keeps the format's rules for an end.
#[test]
fn what_the_console_packs_comes_back() {
    let mut r = Random(8);
    let (mut all, mut small, mut best) = (0, 0, 0);
    for i in 0..1200 {
        let size = match i { 0..=99 => i, _ => r.below([40, 700, 1 << 16, 200_000][i % 4]) };
        let mut raw = made(&mut r, size);
        if i % 3 == 0 { // as saves are: nearly everything is 0
            raw = (0..size).map(|_| if r.below(50) == 0 { r.below(256) as u8 } else { 0 }).collect();
        }
        // SAFETY: only counts.
        let most = unsafe { engine::lz4_pack_most(size as u32) } as usize;
        let (from, to) = (Fenced::new(size), Fenced::new(most));
        let [a, b] = [false, true].map(|end| {
            let (from, to) = (from.part(size, end), to.part(most, end));
            from.copy_from_slice(&raw);
            // SAFETY: `to` has as many bytes as the engine asks for.
            let n = unsafe { engine::lz4_pack_whole(from.as_ptr(), size as u32, to.as_mut_ptr()) } as usize;
            to[..n].to_vec()
        });
        assert_eq!(a, b, "the place of the memory makes a difference");
        assert!(unpack_block(&a, size).is_ok_and(|v| v == raw), "{size} bytes, the simple unpacker");
        let mut back = vec![0; size];
        assert!(lz4_block(&a, &mut back) && back == raw, "{size} bytes, the engine's");
        let (mut at, mut end) = (0, (0, 0));
        pack::sequences(&a, |letters, copy| {
            at += letters.len();
            if let Some((n, _)) = copy {
                assert!(at + 12 <= size && at + n + 5 <= size, "{size} bytes: a copy of {n} at {at}");
                at += n;
            }
            end = (at, letters.len());
            Ok(())
        }).unwrap();
        assert!(end.0 == size && end.1 >= size.min(5));
        if i % 3 == 0 {
            (all, small, best) = (all + size, small + a.len(), best + pack_block(&raw).len());
        }
    }
    println!("{all} bytes of saves in {small}, the PC's packer {best}");
    assert!(small < best * 8 / 5);
}

#[test]
fn a_checksum_as_zip_files_have_it() {
    // SAFETY: the engine is told how long it is.
    let crc = |b: &[u8]| unsafe { engine::crc_of(b.as_ptr(), b.len() as u32) };
    assert_eq!((crc(b""), crc(b"123456789")), (0, 0xcbf4_3926));
    let mut r = Random(9);
    for n in 0..300 {
        let raw = made(&mut r, n);
        let slow = !raw.iter().fold(!0u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
        assert_eq!(crc(&raw), slow);
    }
}
