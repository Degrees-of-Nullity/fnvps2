//! Tests of outdoor day and night way 1 (docs/invariants.md, 34.1-34.3).

use corecheck as _; // links the C++
use room::{Alpha, Collision, Indexed, Mesh, Point, Room};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DayFade {
    has_hour: bool,
    phase: u8,
    pad: [u8; 2],
    last_hour: f32,
    shown_hour: f32,
    target_hour: f32,
    timer: f32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

extern "C" {
    fn day_test_wrap(h: f32) -> f32;
    fn day_test_delta(a: f32, b: f32) -> f32;
    fn day_test_night(h: f32) -> f32;
    fn day_test_eval(
        hour: f32,
        enabled: i32,
        outdoors: i32,
        default_bg: *const u8,
        active: *mut i32,
        land: *mut f32,
        sky: *mut f32,
        actor: *mut f32,
        bg: *mut u8,
        band: *mut u8,
        night: *mut f32,
    );
    fn day_test_find_sky(room: *const Block, out_tex: *mut u32) -> u32;
    fn day_test_fade_reset(f: *mut DayFade);
    fn day_test_fade_step(f: *mut DayFade, hour: f32, active: i32, dt: f32);
    fn day_test_fade_alpha(f: *const DayFade) -> f32;
    fn day_test_build_chain(
        room: *mut Block,
        tex0: *const u64,
        outdoors: i32,
        with_sprite: i32,
        day_enabled: i32,
        hour: f32,
        out_buf: *mut u32,
        buf_words: u32,
        out_limit: *mut u32,
        out_band_tags: *mut u32,
        out_constants: *mut u32,
        out_bg: *mut u32,
    ) -> u32;
}

fn aligned_room(bytes: &[u8]) -> Vec<Block> {
    let mut v = vec![Block([0; 16]); bytes.len().div_ceil(16) + 2];
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), v.as_mut_ptr().cast(), bytes.len()) };
    v
}

fn eval(hour: f32, enabled: bool, outdoors: bool, default_bg: [u8; 3]) -> (bool, [f32; 3], [f32; 3], [f32; 3], [u8; 3], [u8; 4], f32) {
    let (mut active, mut land, mut sky, mut actor, mut bg, mut band, mut night) = (0, [0.0; 3], [0.0; 3], [0.0; 3], [0; 3], [0; 4], 0.0);
    unsafe {
        day_test_eval(
            hour,
            i32::from(enabled),
            i32::from(outdoors),
            default_bg.as_ptr(),
            &mut active,
            land.as_mut_ptr(),
            sky.as_mut_ptr(),
            actor.as_mut_ptr(),
            bg.as_mut_ptr(),
            band.as_mut_ptr(),
            &mut night,
        );
    }
    (active != 0, land, sky, actor, bg, band, night)
}

fn make_outdoor_room() -> Vec<u8> {
    let tex = |width: u32, height: u32, alpha: Alpha| Indexed {
        width,
        height,
        palette: vec![[128, 128, 128, 255]; 256],
        indices: vec![0; (width * height) as usize],
        alpha,
    };
    let p = |pos: [f32; 3], col: [f32; 3]| Point { position: pos, normal: [0.0, 0.0, 1.0], uv: [0.5, 0.5], color: col };
    // Tex 0: sky dome triangle spanning 90,000 units ahead.
    let sky = Mesh {
        texture: 0,
        points: vec![p([50000.0, -45000.0, -5000.0], [1.0; 3]), p([50000.0, 45000.0, -5000.0], [1.0; 3]), p([50000.0, 0.0, 40000.0], [1.0; 3])],
        triangles: vec![[0, 1, 2]],
    };
    // Tex 1: small terrain batch (span 400).
    let land = Mesh {
        texture: 1,
        points: vec![p([100.0, -200.0, 0.0], [1.0; 3]), p([500.0, -200.0, 0.0], [1.0; 3]), p([300.0, 200.0, 0.0], [1.0; 3])],
        triangles: vec![[0, 1, 2]],
    };
    // Tex 2: 256x128 CUTOUT (must NOT be classified as sky dome).
    let cut = Mesh {
        texture: 2,
        points: vec![p([50000.0, -30000.0, 0.0], [1.0; 3]), p([50000.0, 30000.0, 0.0], [1.0; 3]), p([50000.0, 0.0, 30000.0], [1.0; 3])],
        triangles: vec![[0, 1, 2]],
    };
    // Tex 3: 64x64 OPAQUE with huge span (must NOT be classified as sky dome).
    let big64 = Mesh {
        texture: 3,
        points: vec![p([50000.0, -30000.0, 0.0], [1.0; 3]), p([50000.0, 30000.0, 0.0], [1.0; 3]), p([50000.0, 0.0, 30000.0], [1.0; 3])],
        triangles: vec![[0, 1, 2]],
    };
    let textures = vec![tex(256, 128, Alpha::Opaque), tex(64, 64, Alpha::Opaque), tex(256, 128, Alpha::Cutout), tex(64, 64, Alpha::Opaque)];
    let mut r = Room::build([0.0; 3], 0.0, textures, &[sky, land, cut, big64], Collision::build(&[]).unwrap());
    r.background = [255, 248, 178];
    r.write()
}

/// 34.1 & 34.2: 15:30, disabled, and indoors are exact neutral; tints stay bounded and continuous around 24h.
#[test]
fn day_eval_is_neutral_at_reference_and_continuous_and_bounded() {
    let bg = [255u8, 248, 178];
    for (h, en, out) in [(15.5, true, true), (0.0, false, true), (0.0, true, false), (f32::NAN, true, true), (f32::INFINITY, true, true)] {
        let (active, land, sky, actor, got_bg, band, night) = eval(h, en, out, bg);
        assert!(!active && land == [1.0; 3] && sky == [1.0; 3] && actor == [1.0; 3] && got_bg == bg && band == [0; 4] && night == 0.0);
    }
    assert_eq!(unsafe { day_test_wrap(-1.0) }, 23.0);
    assert_eq!(unsafe { day_test_wrap(24.0) }, 0.0);
    assert!((unsafe { day_test_delta(23.5, 0.5) } - 1.0).abs() < 1e-4);
    assert_eq!(unsafe { day_test_night(12.0) }, 0.0);
    assert_eq!(unsafe { day_test_night(0.0) }, 1.0);
    assert!((unsafe { day_test_night(19.0) } - 0.5).abs() < 1e-4);
    assert!((unsafe { day_test_night(6.0) } - 0.5).abs() < 1e-4);

    let mut prev = eval(0.0, true, true, bg);
    for step in 1..=2400 {
        let h = step as f32 * 0.01;
        let cur = eval(h, true, true, bg);
        assert!(cur.1.iter().all(|&v| (0.0..=1.0).contains(&v)), "land out of range at {h}: {:?}", cur.1);
        assert!(cur.2.iter().all(|&v| (0.0..=1.99).contains(&v)), "sky out of range at {h}: {:?}", cur.2);
        assert!(cur.3.iter().all(|&v| (0.0..=1.75).contains(&v)), "actor out of range at {h}: {:?}", cur.3);
        assert!(cur.5[3] <= 128);
        for c in 0..3 {
            assert!((cur.1[c] - prev.1[c]).abs() < 0.02, "jump in land[{c}] at {h}");
            assert!((cur.2[c] - prev.2[c]).abs() < 0.02, "jump in sky[{c}] at {h}");
            assert!((cur.3[c] - prev.3[c]).abs() < 0.02, "jump in actor[{c}] at {h}");
        }
        prev = cur;
    }
    // Night is dark enough to feel like night yet bright enough for combat (enemies >= land).
    let night = eval(0.0, true, true, bg);
    assert!(night.1[0] < 0.35 && night.1[2] > night.1[0] && night.3[0] > night.1[0]);
}

/// 34.2: sky detection matches exclusively 256x128 OPAQUE batches spanning >= 22,500 units.
#[test]
fn day_find_sky_selects_only_large_opaque_sky_textures() {
    let room = aligned_room(&make_outdoor_room());
    let mut found = [0u32; 4];
    let n = unsafe { day_test_find_sky(room.as_ptr(), found.as_mut_ptr()) };
    assert_eq!(n, 1);
    assert_eq!(found[0], 0);
}

/// 34.3: rest/wait fade triggers once on >0.25 h jump, swaps at dark peak, clears cleanly, never sticks dark when off.
#[test]
fn day_fade_swaps_at_peak_and_never_sticks_dark() {
    let mut f = DayFade::default();
    unsafe { day_test_fade_reset(&mut f) };
    unsafe { day_test_fade_step(&mut f, 10.0, 1, 0.033) };
    assert_eq!((f.phase, f.shown_hour, unsafe { day_test_fade_alpha(&f) }), (0, 10.0, 0.0));
    // Smooth tick keeps IDLE and alpha 0.
    unsafe { day_test_fade_step(&mut f, 10.1, 1, 0.033) };
    assert_eq!((f.phase, f.shown_hour), (0, 10.1));
    // Rest jump 10.1 -> 22.0 triggers darkening, holds old hour until peak.
    unsafe { day_test_fade_step(&mut f, 22.0, 1, 0.1) };
    assert!(f.phase == 1 && (f.shown_hour - 10.1).abs() < 1e-4 && unsafe { day_test_fade_alpha(&f) } > 0.3);
    // Crossing peak swaps shown_hour to 22.0 and enters brightening.
    unsafe { day_test_fade_step(&mut f, 22.0, 1, 0.15) };
    assert!(f.phase == 2 && (f.shown_hour - 22.0).abs() < 1e-4 && unsafe { day_test_fade_alpha(&f) } > 0.9);
    // Finishing fade returns to IDLE with alpha 0.
    unsafe { day_test_fade_step(&mut f, 22.0, 1, 0.3) };
    assert_eq!((f.phase, unsafe { day_test_fade_alpha(&f) }), (0, 0.0));
    // Wrap-around jump 23.9 -> 0.1 is delta 0.2 (no fade!).
    unsafe { day_test_fade_step(&mut f, 23.9, 1, 0.033) };
    unsafe { day_test_fade_step(&mut f, 23.9, 1, 0.3) };
    unsafe { day_test_fade_step(&mut f, 23.9, 1, 0.3) };
    unsafe { day_test_fade_step(&mut f, 0.1, 1, 0.033) };
    assert_eq!(f.phase, 0, "midnight wrap of 0.2 h must not fade");
    // Turning off while darkening immediately resets to IDLE with alpha 0.
    unsafe { day_test_fade_step(&mut f, 12.0, 1, 0.05) };
    assert_eq!(f.phase, 1);
    unsafe { day_test_fade_step(&mut f, 12.0, 0, 0.033) };
    assert_eq!((f.phase, unsafe { day_test_fade_alpha(&f) }), (0, 0.0));
}

/// 34.1 & 34.2: DMA chain at 15:30 or off or indoors is byte-for-byte identical; active hours fit chain_words().
#[test]
fn dma_chain_is_identical_at_reference_and_fits_bounds_all_day() {
    let bytes = make_outdoor_room();
    let mut room = aligned_room(&bytes);
    let tex0 = [1u64, 2, 3, 4];
    let mut build = |outdoors: bool, day_enabled: bool, hour: f32| {
        let mut buf = vec![0u32; 131072];
        let (mut limit, mut bands, mut consts, mut bg) = (0, 0, 0, 0);
        let written = unsafe {
            day_test_build_chain(
                room.as_mut_ptr(),
                tex0.as_ptr(),
                i32::from(outdoors),
                1,
                i32::from(day_enabled),
                hour,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut limit,
                &mut bands,
                &mut consts,
                &mut bg,
            )
        };
        assert!(written > 0 && written <= limit, "hour {hour}: {written} > {limit}");
        buf.truncate(written as usize);
        (buf, bands, consts, bg)
    };
    let (base, base_bands, base_consts, base_bg) = build(true, false, 0.0);
    let (at1530, b1530, c1530, bg1530) = build(true, true, 15.5);
    assert_eq!(at1530, base, "15:30 chain must be byte-for-byte identical to disabled");
    assert_eq!((b1530, c1530, bg1530), (base_bands, base_consts, base_bg));
    assert_eq!(base_bands, 0);
    let (indoor_off, _, _, _) = build(false, false, 0.0);
    let (indoor_on, _, _, _) = build(false, true, 0.0);
    assert_eq!(indoor_on, indoor_off, "interiors must be byte-for-byte identical");

    for hour in [0.0f32, 6.0, 12.0, 19.0] {
        let (active_buf, bands, consts, bg) = build(true, true, hour);
        assert_ne!(active_buf, base);
        assert!(bands >= 1, "hour {hour} should emit horizon gradient band");
        assert!(consts >= base_consts + 2, "hour {hour} should upload sky/land/sprite constants");
        if hour == 0.0 || hour == 19.0 {
            assert_ne!(bg, base_bg, "hour {hour} must tint background clear colour");
        }
    }
}

#[test]
fn day_edge_guards_and_sky_axes() {
    // default_bg == nullptr at reference hour.
    let mut active = 0;
    let (mut land, mut sky, mut actor, mut bg, mut band, mut night) = ([0.0; 3], [0.0; 3], [0.0; 3], [0; 3], [0; 4], 0.0);
    unsafe {
        day_test_eval(15.5, 1, 1, std::ptr::null(), &mut active, land.as_mut_ptr(), sky.as_mut_ptr(), actor.as_mut_ptr(), bg.as_mut_ptr(), band.as_mut_ptr(), &mut night);
    }
    assert_eq!((active, bg), (0, [0; 3]));

    // day_find_sky(nullptr) returns 0.
    let mut found = [0u32; 4];
    assert_eq!(unsafe { day_test_find_sky(std::ptr::null(), found.as_mut_ptr()) }, 0);

    // X-only, Z-only, duplicate texture, and > DAY_MAX_SKY_TEX sky batches.
    let tex = || Indexed { width: 256, height: 128, palette: vec![[128, 128, 128, 255]; 256], indices: vec![0; 256 * 128], alpha: Alpha::Opaque };
    let p = |pos: [f32; 3]| Point { position: pos, normal: [0.0, 0.0, 1.0], uv: [0.5, 0.5], color: [1.0; 3] };
    let mesh = |t: usize, a: [f32; 3], b: [f32; 3], c: [f32; 3]| Mesh { texture: t, points: vec![p(a), p(b), p(c)], triangles: vec![[0, 1, 2]] };
    let textures = vec![tex(), tex(), tex(), tex(), tex()];
    let meshes = vec![
        mesh(0, [0.0, 0.0, 0.0], [40000.0, 10.0, 0.0], [20000.0, 10.0, 10.0]), // X span only
        mesh(0, [0.0, 0.0, 0.0], [40000.0, 10.0, 0.0], [20000.0, 10.0, 10.0]), // duplicate tex 0
        mesh(1, [0.0, 0.0, 0.0], [10.0, 10.0, 40000.0], [10.0, 0.0, 20000.0]), // Z span only
        mesh(2, [0.0, 0.0, 0.0], [10.0, 40000.0, 0.0], [0.0, 20000.0, 10.0]),  // Y span only
        mesh(3, [0.0, 0.0, 0.0], [40000.0, 0.0, 0.0], [20000.0, 10.0, 0.0]),   // 4th tex
        mesh(4, [0.0, 0.0, 0.0], [40000.0, 0.0, 0.0], [20000.0, 10.0, 0.0]),   // 5th tex (over DAY_MAX_SKY_TEX=4)
    ];
    let room = aligned_room(&Room::build([0.0; 3], 0.0, textures, &meshes, Collision::build(&[]).unwrap()).write());
    assert_eq!(unsafe { day_test_find_sky(room.as_ptr(), found.as_mut_ptr()) }, 4);

    // Fade dt <= 0, dt == NaN, and jumps during DARK and BRIGHT phases.
    let mut f = DayFade::default();
    unsafe {
        day_test_fade_reset(&mut f);
        day_test_fade_step(&mut f, 10.0, 1, 0.0);
        day_test_fade_step(&mut f, 10.0, 1, f32::NAN);
        day_test_fade_step(&mut f, 20.0, 1, 0.05); // enters DARK
        assert_eq!(f.phase, 1);
        day_test_fade_step(&mut f, 22.0, 1, 0.05); // jump while DARK updates target_hour
        assert_eq!(f.phase, 1);
        assert!((f.target_hour - 22.0).abs() < 1e-4);
        day_test_fade_step(&mut f, 22.0, 1, 0.25); // enters BRIGHT
        assert_eq!(f.phase, 2);
        day_test_fade_step(&mut f, 4.0, 1, 0.05); // jump while BRIGHT updates shown & target
        assert_eq!(f.phase, 2);
        assert!((f.shown_hour - 4.0).abs() < 1e-4);
    }
}
