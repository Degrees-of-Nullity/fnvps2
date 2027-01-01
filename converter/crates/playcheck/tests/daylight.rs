//! End-to-end day/night option persistence, save compatibility, interiors, and rest fade (docs/invariants.md, 34.1-34.5).

use kilnlight::tale;
use playcheck::playing::{Files, Input, Playing};
use playcheck::Aligned;

const PICTURE: f32 = 1.0 / 29.97;
const STORY: u32 = 0x1234_5678;

fn files() -> (Files, Aligned) {
    let mut t = tale::make();
    // Freeze small.rs's TIME_SCALE (30.0) so tests observe exact HOUR values across steps.
    t.story.known.time_scale = 0;
    t.story.define(0xF001, story::Kind::Global, t.story.globals.len());
    t.story.globals.push(15.5);
    t.story.known.hour = t.story.known_form(0xF001).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (
        Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(),
        Aligned::new(&roomtool::style::ours().write().unwrap()),
    )
}

fn press(buttons: u16) -> Input {
    Input { pressed: buttons, held: buttons, ..Default::default() }
}

/// 34.1: SaveHeader::zero[6] round-trips `day_night` on/off and treats legacy `0` as on, keeping SAVE_VERSION == 10.
#[test]
fn day_night_option_persists_in_save_header_byte_60() {
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    assert!(p.day_night(None), "default must be on");
    for _ in 0..90 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.day_night(Some(false));
    let mut save = p.save(STORY).expect("calm moment can save");
    assert_eq!(u32::from_le_bytes(save[4..8].try_into().unwrap()), 10, "SAVE_VERSION stays 10");
    assert_eq!(save[60], 2, "zero[6] == 2 encodes off");

    let mut q = Playing::new(&f, &[], Some(&font));
    q.take(&save, STORY);
    q.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!q.day_night(None), "loaded save must restore off");

    // Enable again and verify zero[6] == 1.
    q.day_night(Some(true));
    let save_on = q.save(STORY).expect("calm moment can save");
    assert_eq!(save_on[60], 1, "zero[6] == 1 encodes on");

    // Legacy save with zero[6] == 0 defaults to on (recompute CRC-32 after editing byte 60).
    save[60] = 0;
    let crc = crc32(&save[12..]);
    save[8..12].copy_from_slice(&crc.to_le_bytes());
    let mut r = Playing::new(&f, &[], Some(&font));
    r.take(&save, STORY);
    assert!(r.day_night(None), "legacy zero[6] == 0 must default to on");
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// 34.1: Pause -> Options row 10 toggles `day_night` cleanly.
#[test]
fn pause_options_row_toggles_day_night() {
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    for _ in 0..90 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert!(p.day_night(None));
    // START (16384), DOWN (32) to Options, CROSS (1) to open Options, DOWN x10 to Day and night, CROSS (1) to toggle.
    let mut seq = vec![16384u16, 32, 1];
    seq.extend([32u16; 10]);
    seq.push(1);
    for b in seq {
        p.step(Some(&press(b)), PICTURE).unwrap();
        for _ in 0..10 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
    }
    assert!(!p.day_night(None), "row 10 must toggle day_night off");
    // Toggle back on, then DOWN to Back and CROSS.
    for b in [1u16, 32, 1] {
        p.step(Some(&press(b)), PICTURE).unwrap();
        for _ in 0..10 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
    }
    assert!(p.day_night(None));
    assert_eq!(p.state().page, 2, "Back from Options returns to Pause");
}

/// 34.1 & 34.3: interiors stay inactive; outdoors activates at 00:00, stays inactive at 15:30, and fades on rest jump.
#[test]
fn outdoors_hour_changes_and_rest_fade_behave() {
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    // Wait until intro camera ends.
    for _ in 0..90 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    // Indoors: always inactive even at midnight.
    p.set_hour(0.0);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!p.day_scene().0, "interiors must keep day_active == false");

    // Outdoors at 15:30: inactive (byte-for-byte identity).
    p.set_land_flag(true);
    p.set_hour(15.5);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!p.day_scene().0, "15:30 must keep day_active == false");

    // Rest jump 15.5 -> 0.0 triggers one dark fade (phase 1), swaps at peak, returns to idle at 0.0.
    p.set_hour(0.0);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let s1 = p.day_scene();
    assert_eq!(s1.6, 1, "expected darkening phase on jump");
    assert!(s1.5 > 0.0 && s1.5 <= 1.0);
    for _ in 0..20 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let s2 = p.day_scene();
    assert!(s2.0 && s2.6 == 0 && s2.5 == 0.0 && s2.1[0] < 0.35, "expected settled night state: {s2:?}");

    // Toggling off clears active state and never sticks dark.
    p.day_night(Some(false));
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let s3 = p.day_scene();
    assert!(!s3.0 && s3.6 == 0 && s3.5 == 0.0);
    p.set_land_flag(false);
}

/// 34.3 with 28.7: the clock of a rest jumps an hour every half second. The light waits for the end: one dark moment, not one for each hour.
#[test]
fn a_rest_outdoors_darkens_once() {
    const REST: i32 = 20;
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    for _ in 0..120 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.set_land_flag(true);
    p.set_hour(15.5);
    for _ in 0..5 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    p.step(Some(&press(playcheck::playing::DOWN)), PICTURE).unwrap();
    assert_eq!(p.step(Some(&Input::default()), PICTURE).unwrap().page, REST);
    for _ in 0..15 { p.step(Some(&Input::default()), PICTURE).unwrap(); } // the page hears nothing at first
    p.step(Some(&press(playcheck::playing::R1)), PICTURE).unwrap(); // seven hours
    p.step(Some(&Input::default()), PICTURE).unwrap();
    p.step(Some(&press(playcheck::playing::CROSS)), PICTURE).unwrap();
    let (mut dark, mut was, mut began) = (0, 0, false);
    for _ in 0..400 {
        let page = p.step(Some(&Input::default()), PICTURE).unwrap().page;
        let now = p.day_scene().6;
        assert!(page != REST || p.rest().left == 0 || now == 0, "dark while the hours go by");
        dark += i32::from(now == 1 && was != 1);
        (was, began) = (now, began || page != REST);
    }
    p.set_land_flag(false);
    assert!(began && dark == 1 && was == 0, "{began} {dark} {was}");
}
