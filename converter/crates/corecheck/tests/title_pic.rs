//! Laws 47.2, 51.1, 51.2: `TITLES.DAT` v2 header/place-table/CRC validation, title picking,
//! save-place selection, fallback, and 1/3 s fade math (`#178`, `#181`).

use corecheck as _;
use std::ffi::{c_char, CStr};

const SECTOR: usize = 2048;
const VERSION: u32 = 2;
const MAX_COUNT: usize = 32;
const MAX_PLACES: usize = 443;
const ENTRIES_OFF: usize = 16;
const PLACES_OFF: usize = 272;
const PLACE_TABLE_OFF: usize = 276;
const WIDTH: usize = 512;
const HEIGHT: usize = 256;
const PAL_BYTES: usize = 256 * 4;
const PIX_BYTES: usize = WIDTH * HEIGHT;
const DATA_BYTES: usize = PAL_BYTES + PIX_BYTES; // 132,096
const PIC_SECTORS: u32 = 65; // 133,120 bytes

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

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TitlePicFade {
    active: bool,
    frame: u8,
}

extern "C" {
    fn core_title_pic_check_header(sector0: *const u8, sector0_bytes: u32, file_bytes: u32, out: *mut TitlePicHeader) -> *const c_char;
    fn core_title_pic_check_data(data: *const u8, bytes: u32, expected_crc: u32) -> bool;
    fn core_title_pic_for_place(header: *const TitlePicHeader, place: u16) -> i32;
    fn core_title_pic_pick(title_count: u32, clock: u32, last_shown: i32, deterministic: bool) -> u32;
    fn core_title_pic_pick_save_place(
        on_title: bool,
        ask_load_listed: bool,
        cursor: u32,
        has_waiting: bool,
        waiting_place: u16,
        has_newest: bool,
        newest_place: u16,
        pick_good: bool,
        pick_place: u16,
        out_has: *mut bool,
        out_place: *mut u16,
    );
    fn core_title_pic_fade_alpha(frame: u32) -> u8;
    fn core_title_pic_crc32(data: *const u8, bytes: u32) -> u32;
    fn core_title_pic_fade_start(fade: *mut TitlePicFade);
    fn core_title_pic_fade_step(fade: *mut TitlePicFade) -> u8;
}

fn check_header(sector0: &[u8], file_bytes: u32) -> Result<TitlePicHeader, String> {
    let mut out = TitlePicHeader::default();
    let err = unsafe { core_title_pic_check_header(sector0.as_ptr(), sector0.len() as u32, file_bytes, &mut out) };
    if err.is_null() {
        Ok(out)
    } else {
        Err(unsafe { CStr::from_ptr(err) }.to_str().unwrap().into())
    }
}

fn pick_save_place(on_title: bool, ask_load_listed: bool, cursor: u32, waiting: Option<u16>, newest: Option<u16>, picked: Option<u16>) -> Option<u16> {
    let mut has = false;
    let mut place = 0u16;
    let (hw, wp) = waiting.map_or((false, 0), |v| (true, v));
    let (hn, np) = newest.map_or((false, 0), |v| (true, v));
    let (hp, pp) = picked.map_or((false, 0), |v| (true, v));
    unsafe { core_title_pic_pick_save_place(on_title, ask_load_listed, cursor, hw, wp, hn, np, hp, pp, &mut has, &mut place) };
    has.then_some(place)
}

fn make_square_pic(rgb: [u8; 3]) -> Vec<u8> {
    let mut buf = vec![0u8; PIC_SECTORS as usize * SECTOR];
    buf[3] = 0x80;
    buf[4] = rgb[0];
    buf[5] = rgb[1];
    buf[6] = rgb[2];
    buf[7] = 0x80;
    for y in 64..192 {
        for x in 128..384 {
            buf[PAL_BYTES + y * WIDTH + x] = 1;
        }
    }
    buf
}

fn build_titles_file(pics: &[Vec<u8>], title_count: u32, places: &[(u16, u8)]) -> (Vec<u8>, Vec<u32>) {
    let mut sector0 = vec![0u8; SECTOR];
    sector0[0..4].copy_from_slice(b"TITL");
    sector0[4..8].copy_from_slice(&VERSION.to_le_bytes());
    sector0[8..12].copy_from_slice(&(pics.len() as u32).to_le_bytes());
    sector0[12..16].copy_from_slice(&title_count.to_le_bytes());
    let mut crcs = Vec::with_capacity(pics.len());
    let mut next_sector = 1u32;
    for (i, p) in pics.iter().enumerate() {
        let crc = unsafe { core_title_pic_crc32(p.as_ptr(), DATA_BYTES as u32) };
        crcs.push(crc);
        let at = ENTRIES_OFF + i * 8;
        sector0[at..at + 4].copy_from_slice(&next_sector.to_le_bytes());
        sector0[at + 4..at + 8].copy_from_slice(&crc.to_le_bytes());
        next_sector += PIC_SECTORS;
    }
    sector0[PLACES_OFF..PLACES_OFF + 2].copy_from_slice(&(places.len() as u16).to_le_bytes());
    sector0[PLACES_OFF + 2..PLACES_OFF + 4].copy_from_slice(&0u16.to_le_bytes());
    for (i, &(place, pic)) in places.iter().enumerate() {
        let at = PLACE_TABLE_OFF + i * 4;
        sector0[at..at + 2].copy_from_slice(&place.to_le_bytes());
        sector0[at + 2] = pic;
        sector0[at + 3] = 0;
    }
    let mut file = sector0;
    for p in pics {
        file.extend_from_slice(p);
    }
    (file, crcs)
}

#[test]
fn title_pic_valid_and_rejected_corruption() {
    let p0 = make_square_pic([0x10, 0x30, 0x70]);
    let p1 = make_square_pic([0x10, 0x60, 0x20]);
    let p2 = make_square_pic([0x70, 0x40, 0x10]);
    let places = [(12u16, 1u8), (40u16, 2u8), (120u16, 0u8), (300u16, 2u8)];
    let (file, crcs) = build_titles_file(&[p0.clone(), p1.clone(), p2.clone()], 1, &places);
    let file_len = file.len() as u32;
    assert_eq!(file_len, (1 + 3 * PIC_SECTORS) * SECTOR as u32);

    let h = check_header(&file[..SECTOR], file_len).expect("valid v2 TITLES.DAT header");
    assert_eq!((h.count, h.title_count, h.place_count), (3, 1, 4));
    assert_eq!(h.entries[0], TitlePicEntry { first_sector: 1, crc32: crcs[0] });
    assert_eq!(h.entries[2], TitlePicEntry { first_sector: 1 + 2 * PIC_SECTORS, crc32: crcs[2] });
    assert_eq!(unsafe { core_title_pic_for_place(&h, 12) }, 1);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 40) }, 2);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 120) }, 0);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 300) }, 2);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 11) }, -1);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 41) }, -1);
    assert_eq!(unsafe { core_title_pic_for_place(&h, 999) }, -1);

    // Valid count = 0 header.
    let (empty, _) = build_titles_file(&[], 0, &[]);
    let eh = check_header(&empty[..SECTOR], empty.len() as u32).expect("valid empty v2 TITLES.DAT");
    assert_eq!((eh.count, eh.title_count, eh.place_count), (0, 0, 0));
    assert_eq!(unsafe { core_title_pic_for_place(&eh, 12) }, -1);

    // Valid max place count (443, non-zero place numbers) passes.
    let max_places: Vec<(u16, u8)> = (0..MAX_PLACES as u16).map(|i| ((i + 1) * 2, (i % 3) as u8)).collect();
    let (max_file, _) = build_titles_file(&[p0.clone(), p1.clone(), p2.clone()], 2, &max_places);
    let mh = check_header(&max_file[..SECTOR], max_file.len() as u32).expect("443 places fit in sector 0");
    assert_eq!(mh.place_count, MAX_PLACES as u16);
    assert_eq!(unsafe { core_title_pic_for_place(&mh, MAX_PLACES as u16 * 2) }, ((MAX_PLACES - 1) % 3) as i32);

    // Point 4 (#221): place 0 is rejected by header check and returns -1 on lookup even if injected.
    let (zero_file, _) = build_titles_file(std::slice::from_ref(&p0), 1, &[(0u16, 0u8)]);
    assert!(check_header(&zero_file[..SECTOR], zero_file.len() as u32).is_err(), "place 0 must be rejected");
    let mut forged = mh;
    forged.place_count = 1;
    forged.places[0] = TitlePlaceEntry { place: 0, picture: 0, zero: 0 };
    assert_eq!(unsafe { core_title_pic_for_place(&forged, 0) }, -1, "lookup for place 0 must return -1");

    // Point 5 (#221): trailing bytes or extra sectors beyond (1 + 65 * count) * 2048 are rejected.
    assert!(check_header(&empty[..SECTOR], (2 * SECTOR) as u32).is_err(), "4096 B 0-pic file must be rejected");
    assert!(check_header(&file[..SECTOR], file_len + 1).is_err(), "trailing byte must be rejected");
    assert!(check_header(&file[..SECTOR], file_len + SECTOR as u32).is_err(), "trailing sector must be rejected");

    // Valid data CRC passes; flipped palette/pixel bits rejected.
    assert!(unsafe { core_title_pic_check_data(p0.as_ptr(), DATA_BYTES as u32, crcs[0]) });
    assert!(!unsafe { core_title_pic_check_data(p0.as_ptr(), DATA_BYTES as u32 - 1, crcs[0]) });
    let mut spoiled_pal = p0.clone();
    spoiled_pal[4] ^= 0x01;
    assert!(!unsafe { core_title_pic_check_data(spoiled_pal.as_ptr(), DATA_BYTES as u32, crcs[0]) });
    let mut spoiled_pix = p0.clone();
    spoiled_pix[PAL_BYTES + 12345] ^= 0x80;
    assert!(!unsafe { core_title_pic_check_data(spoiled_pix.as_ptr(), DATA_BYTES as u32, crcs[0]) });

    // Truncated sector 0 / file / null pointers.
    let mut out_h = TitlePicHeader::default();
    assert!(!unsafe { core_title_pic_check_header(std::ptr::null(), SECTOR as u32, file_len, &mut out_h) }.is_null());
    assert!(check_header(&file[..SECTOR], (SECTOR - 1) as u32).is_err());
    assert!(!unsafe { core_title_pic_check_data(std::ptr::null(), DATA_BYTES as u32, crcs[0]) });
    assert!(check_header(&file[..SECTOR - 1], file_len).is_err());
    assert!(check_header(&file[..SECTOR], file_len - 1).is_err());

    // Wrong magic & old v1 version.
    let mut bad = file[..SECTOR].to_vec();
    bad[0] = b'X';
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[4..8].copy_from_slice(&1u32.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());

    // count > 32, title_count > count, non-zero entry padding.
    let mut bad = file[..SECTOR].to_vec();
    bad[8..12].copy_from_slice(&33u32.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[12..16].copy_from_slice(&4u32.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[ENTRIES_OFF + 3 * 8] = 1;
    assert!(check_header(&bad, file_len).is_err());

    // Entry sector 0, past EOF, overflow, overlapping.
    let mut bad = file[..SECTOR].to_vec();
    bad[ENTRIES_OFF..ENTRIES_OFF + 4].copy_from_slice(&0u32.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[ENTRIES_OFF + 8..ENTRIES_OFF + 12].copy_from_slice(&(1 + 2 * PIC_SECTORS + 1).to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[ENTRIES_OFF..ENTRIES_OFF + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[ENTRIES_OFF + 8..ENTRIES_OFF + 12].copy_from_slice(&65u32.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());

    // place_count > 443, non-zero reserved at 274..276, non-zero pad, picture >= count,
    // duplicate/descending place numbers, non-zero tail padding.
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACES_OFF..PLACES_OFF + 2].copy_from_slice(&444u16.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACES_OFF + 2] = 1;
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACE_TABLE_OFF + 3] = 1;
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACE_TABLE_OFF + 2] = 3;
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACE_TABLE_OFF + 4..PLACE_TABLE_OFF + 6].copy_from_slice(&12u16.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[PLACE_TABLE_OFF + 4..PLACE_TABLE_OFF + 6].copy_from_slice(&5u16.to_le_bytes());
    assert!(check_header(&bad, file_len).is_err());
    let mut bad = file[..SECTOR].to_vec();
    bad[SECTOR - 1] = 1;
    assert!(check_header(&bad, file_len).is_err());
}

#[test]
fn title_pic_pick_rules() {
    assert_eq!(unsafe { core_title_pic_pick(0, 12345, -1, false) }, 0);
    assert_eq!(unsafe { core_title_pic_pick(0, 12345, 0, true) }, 0);
    for clock in [0u32, 1, 7, 42, 99999, u32::MAX] {
        for last in [-1i32, 0, 1, 5] {
            assert_eq!(unsafe { core_title_pic_pick(6, clock, last, true) }, 0);
        }
    }
    for clock in 0u32..10 {
        assert_eq!(unsafe { core_title_pic_pick(1, clock, 0, false) }, 0);
    }
    assert_eq!(unsafe { core_title_pic_pick(3, 5, -1, false) }, 2);
    assert_eq!(unsafe { core_title_pic_pick(3, 5, 5, false) }, 2);
    for count in [2u32, 3, 5, 16, 32] {
        for last in 0..count as i32 {
            for clock in 0..200u32 {
                let picked = unsafe { core_title_pic_pick(count, clock, last, false) };
                assert!(picked < count, "picked {picked} out of range for count={count}");
                assert_ne!(picked as i32, last, "repeated last={last} for count={count}, clock={clock}");
            }
        }
    }
}

#[test]
fn title_save_place_selection_fallback_and_fade() {
    // Off Title: never show save place.
    assert_eq!(pick_save_place(false, false, 1, Some(77), Some(12), Some(40)), None);
    // Title root: 0=New game, 1=Continue, 2=Load, 3=Options.
    assert_eq!(pick_save_place(true, false, 0, Some(77), Some(12), None), None);
    assert_eq!(pick_save_place(true, false, 1, None, Some(12), None), Some(12));
    assert_eq!(pick_save_place(true, false, 1, Some(77), Some(12), None), Some(77));
    assert_eq!(pick_save_place(true, false, 1, Some(77), None, None), Some(77));
    assert_eq!(pick_save_place(true, false, 2, Some(77), Some(12), None), Some(12));
    assert_eq!(pick_save_place(true, false, 2, Some(77), None, None), None);
    assert_eq!(pick_save_place(true, false, 3, Some(77), Some(12), None), None);
    assert_eq!(pick_save_place(true, false, 1, None, None, None), None);
    // ASK_LOAD listed: follows cursor; Back (None) restores random title view.
    assert_eq!(pick_save_place(true, true, 0, Some(77), Some(12), Some(12)), Some(12));
    assert_eq!(pick_save_place(true, true, 1, Some(77), Some(12), Some(40)), Some(40));
    assert_eq!(pick_save_place(true, true, 2, Some(77), Some(12), None), None);

    // 1/3 s fade math: 10 frames @ 30 fps, strictly in 1..=0x80 (never 0), monotonically increasing.
    let mut prev = 0u8;
    for f in 1..=10u32 {
        let a = unsafe { core_title_pic_fade_alpha(f) };
        assert!(a >= 1 && a <= 0x80, "frame {f} alpha out of range: {a}");
        assert!(a > prev, "frame {f} alpha did not increase: {prev} -> {a}");
        prev = a;
    }
    assert_eq!(unsafe { core_title_pic_fade_alpha(10) }, 0x80);
    assert_eq!(unsafe { core_title_pic_fade_alpha(15) }, 0x80);
    assert_ne!(unsafe { core_title_pic_fade_alpha(0) }, 0, "menu_draw treats 0 as opaque");

    // Fade state machine: inactive returns 0x80, start resets to 0, steps 1..=10 reach 0x80 and deactivate.
    let mut fade = TitlePicFade::default();
    assert_eq!(unsafe { core_title_pic_fade_step(&mut fade) }, 0x80);
    unsafe { core_title_pic_fade_start(&mut fade) };
    assert!(fade.active && fade.frame == 0);
    for expected_frame in 1..=10u32 {
        let a = unsafe { core_title_pic_fade_step(&mut fade) };
        assert_eq!(a, unsafe { core_title_pic_fade_alpha(expected_frame) });
    }
    assert!(!fade.active);
    assert_eq!(unsafe { core_title_pic_fade_step(&mut fade) }, 0x80);
}
