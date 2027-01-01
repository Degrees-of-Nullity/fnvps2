//! The store of the new land (runtime/core/pool.h) against a plain list of what it has to hold.
use corecheck as _; // links the C++

use std::ffi::c_void;

unsafe extern "C" {
    fn pool_new(bytes: u32, units: u32) -> *mut c_void;
    fn pool_free(t: *mut c_void);
    fn pool_test_take(t: *mut c_void, unit: u32, bytes: u32, drawn: u32, first: bool) -> i64;
    fn pool_test_keep(t: *mut c_void, bytes: u32) -> u32;
    fn pool_test_there(t: *mut c_void, unit: u32);
    fn pool_test_drop(t: *mut c_void, unit: u32);
    fn pool_test_rank(t: *mut c_void, unit: u32, rank: u8);
    fn pool_test_picture(t: *mut c_void, picture: u32);
    fn pool_test_drawn(t: *mut c_void, unit: u32);
    fn pool_test_find(t: *const c_void, unit: u32) -> i64;
    fn pool_test_used(t: *const c_void) -> u32;
    fn pool_test_all(t: *const c_void, out: *mut u32) -> u32;
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    unit: u32,
    at: u32,
    bytes: u32,
    there: bool,
    drawn: u32,
}

struct Dice(u64);
impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % u64::from(n)) as u32
    }
}

/// 10.26, 10.27: whatever comes and goes, no two units overlap, none is thrown out that is still coming, that a picture on its way is made from,
/// or that is wanted as soon as what comes (what nobody wants may always go); and room is refused only when there is none without that. The two
/// places that are kept are only for what is taken first (57.18).
#[test]
fn the_store_throws_out_only_what_may_go() {
    const UNITS: u32 = 400;
    let (mut taken, mut refused, mut thrown) = (0, 0, 0);
    for seed in 0..60u64 {
        let mut dice = Dice(seed * 7919 + 1);
        let bytes = [64 * 1024, 200 * 1024, 64 * 40][seed as usize % 3];
        let t = unsafe { pool_new(bytes, UNITS) };
        let kept = if seed % 2 == 0 { bytes } else { unsafe { pool_test_keep(t, bytes / [8, 5][seed as usize / 2 % 2]) } };
        let half = kept + (bytes - kept) / 2;
        let mut ranks = [255u8; UNITS as usize];
        let mut blocks: Vec<Block> = vec![];
        let (mut picture, mut drawn) = (1, 0);
        for step in 0..4000 {
            let unit = dice.below(UNITS);
            match dice.below(10) {
                0..=3 => {
                    let part = [4, 16, 60][dice.below(3) as usize];
                    let size = 1 + dice.below(bytes / part);
                    let need = size.div_ceil(64) * 64;
                    let known = blocks.iter().any(|b| b.unit == unit);
                    let first = dice.below(4) == 0;
                    let at = unsafe { pool_test_take(t, unit, size, drawn, first) };
                    let may = |b: &Block| b.there && b.drawn <= drawn && (ranks[b.unit as usize] == 255 || ranks[b.unit as usize] > ranks[unit as usize]);
                    // The longest stretch that can be had, of those where it may lie.
                    let places = [(0, kept), (kept, half), (half, bytes)];
                    let places = &places[..if first { 3 } else { 1 }];
                    let mut most = 0;
                    for &(low, high) in places {
                        let mut begin = low;
                        for b in blocks.iter().filter(|b| !may(b)) {
                            most = most.max(b.at.min(high).saturating_sub(begin));
                            begin = begin.max(b.at + b.bytes);
                        }
                        most = most.max(high.saturating_sub(begin));
                    }
                    assert_eq!(at >= 0, !known && most >= need, "seed {seed}, step {step}: {need} of {most}");
                    if at < 0 { refused += 1; continue }
                    let at = at as u32;
                    assert!(at % 64 == 0 && places.iter().any(|&(low, high)| at >= low && at + need <= high), "seed {seed}, step {step}: {at}");
                    let over = |b: &Block| b.at < at + need && at < b.at + b.bytes;
                    assert!(blocks.iter().all(|b| !over(b) || may(b)), "seed {seed}, step {step}");
                    let before = blocks.len();
                    let mut all = vec![0u32; 4 * 4096];
                    let n = unsafe { pool_test_all(t, all.as_mut_ptr()) } as usize;
                    // Who went could go, and lay where the new one is or beside it.
                    let left: Vec<u32> = all.chunks(4).take(n).map(|b| b[0]).collect();
                    assert!(blocks.iter().all(|b| left.contains(&b.unit) || may(b)), "seed {seed}, step {step}");
                    blocks.retain(|b| left.contains(&b.unit));
                    thrown += before - blocks.len();
                    let i = blocks.partition_point(|b| b.at < at);
                    blocks.insert(i, Block { unit, at, bytes: need, there: false, drawn: 0 });
                    taken += 1;
                }
                4..=5 => for b in blocks.iter_mut().filter(|b| !b.there) {
                    if dice.below(2) == 0 { unsafe { pool_test_there(t, b.unit) }; b.there = true }
                }
                6 => { ranks[unit as usize] = [255, 255, 0, 3, 9][dice.below(5) as usize]; unsafe { pool_test_rank(t, unit, ranks[unit as usize]) } }
                7 => for b in &mut blocks {
                    if b.there && dice.below(4) == 0 { unsafe { pool_test_drawn(t, b.unit) }; b.drawn = picture }
                }
                8 => { picture += 1; drawn = picture - 1 - dice.below(2); unsafe { pool_test_picture(t, picture) } }
                _ => if dice.below(6) == 0 {
                    unsafe { pool_test_drop(t, unit) };
                    blocks.retain(|b| b.unit != unit);
                }
            }
            let mut all = vec![0u32; 4 * 4096];
            let n = unsafe { pool_test_all(t, all.as_mut_ptr()) } as usize;
            let have: Vec<_> = all.chunks(4).take(n).map(|b| (b[0], b[1], b[2], b[3] != 0)).collect();
            assert_eq!(have, blocks.iter().map(|b| (b.unit, b.at, b.bytes, b.there)).collect::<Vec<_>>(), "seed {seed}, step {step}");
            assert_eq!(unsafe { pool_test_used(t) }, blocks.iter().map(|b| b.bytes).sum::<u32>());
            for b in &blocks { assert_eq!(unsafe { pool_test_find(t, b.unit) }, if b.there { i64::from(b.at) } else { -1 }) }
        }
        unsafe { pool_free(t) };
    }
    println!("{taken} came, {thrown} thrown out, {refused} refused");
    assert!(taken > 10_000 && thrown > 5_000 && refused > 500, "the test sees too little");
}

/// More units than there are blocks: one goes that nobody wants, or that is wanted later; when there is none, what comes is refused.
#[test]
fn when_there_is_no_block_left_one_that_may_go_goes() {
    let t = unsafe { pool_new(64 * 8192, 8192) };
    let take = |unit| unsafe { pool_test_take(t, unit, 64, 7, false) } >= 0;
    let there = || { let mut all = vec![0u32; 4 * 4096]; let n = unsafe { pool_test_all(t, all.as_mut_ptr()) } as usize; all.chunks(4).take(n).map(|b| b[0]).collect::<Vec<_>>() };
    unsafe { (0..8192).for_each(|u| pool_test_rank(t, u, 5)) };
    assert_eq!((0..8192).take_while(|&u| take(u)).count(), 3071);
    assert!(!take(5000), "none of them has come yet, so none may go");
    unsafe { (0..3071).for_each(|u| pool_test_there(t, u)) };
    assert!(!take(5000), "all are wanted as soon as this one");
    assert_eq!(there().len(), 3071);
    unsafe { pool_test_rank(t, 1000, 9) };
    assert!(take(5000) && !there().contains(&1000) && there().contains(&5000), "that one is wanted later");
    unsafe { pool_test_rank(t, 2000, 255); pool_test_rank(t, 2001, 9) };
    assert!(take(5001) && !there().contains(&2000) && there().contains(&2001), "nobody wants that one: it goes first");
    unsafe { pool_test_picture(t, 8); pool_test_drawn(t, 2001) };
    assert!(!take(5002), "a picture is made from it");
    unsafe { pool_free(t) };
}

/// 57.18: small things that stay lie all over the store, and nowhere between them is there room for what nothing else can come without. It has a
/// place all the same, also beside one more that stays.
#[test]
fn what_nothing_can_come_without_always_has_a_place() {
    const BYTES: u32 = 1024 * 1024;
    let t = unsafe { pool_new(BYTES, 4096) };
    unsafe { pool_test_keep(t, 100 * 1024) };
    let small = (2..4096).take_while(|&u| unsafe { pool_test_take(t, u, 512, 0, false) } >= 0).count() as u32;
    assert_eq!(small * 512, BYTES - 200 * 1024, "all but the two places");
    for u in 2..2 + small {
        unsafe { pool_test_there(t, u); pool_test_rank(t, u, if u % 8 == 0 { 0 } else { 5 }) };
    }
    unsafe { pool_test_rank(t, 0, 0); pool_test_rank(t, 1, 1) };
    assert!(unsafe { pool_test_take(t, 0, 90 * 1024, 0, true) } >= 0);
    unsafe { pool_test_there(t, 0) };
    assert!(unsafe { pool_test_take(t, 1, 100 * 1024, 0, false) } < 0, "between those that stay there is no room for it");
    assert!(unsafe { pool_test_take(t, 1, 100 * 1024, 0, true) } >= 0, "but there is one place more");
    unsafe { pool_free(t) };
}
