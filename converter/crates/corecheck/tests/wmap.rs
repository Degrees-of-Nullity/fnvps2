//! PC tests for `runtime/core/wmap.cpp` and `LOADS.DAT` v2 tail checks (laws 30.1-30.3).

use corecheck as _;
use roomtool::loads;
use roomtool::wmap::{self, MarkerInput, WmapInput, FLAG_DISCOVERED, FLAG_VISIBLE, MAX_BYTES, MAX_H, MAX_W};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct LifeLog {
    events: [u32; 16],
    count: u32,
    ram_bytes: u32,
    phase: u8,
    vram_held: u8,
    dma_drawn: u8,
    pad: u8,
}

unsafe extern "C" {
    fn core_wmap_check(buf: *const u8, bytes: u32) -> *const std::ffi::c_char;
    fn core_wmap_project(min_x: f32, min_y: f32, max_x: f32, max_y: f32, wx: f32, wy: f32, bx: i32, by: i32, bw: i32, bh: i32, ox: *mut i32, oy: *mut i32) -> bool;
    fn core_wmap_compact(src: *const u8, dst: *mut u8, dst_cap: u32, out_markers: *mut u32, out_names_bytes: *mut u32, out_has_tex: *mut u8) -> u32;
    fn core_wmap_lifecycle_run(mode: i32, disc_busy: bool, dma_drawn_before_close: bool, out: *mut LifeLog);
    fn core_loads_check_v2(head: *const u8, head_buf_bytes: u32, file_size: u32) -> *const std::ffi::c_char;
    fn core_wmap_marker_name_guards() -> bool;
    fn core_wmap_lifecycle_edge_guards() -> bool;
}

fn sample_bytes() -> Vec<u8> {
    let rgba: Vec<[u8; 4]> = (0..(MAX_W * MAX_H)).map(|i| [(i & 255) as u8, ((i >> 8) & 255) as u8, 80, 255]).collect();
    let (palette, pixels) = wmap::quantize_4bit(&rgba, MAX_W, MAX_H);
    wmap::write_wmap(&WmapInput {
        world_form: 0x000D_A726,
        min_x: -139_264.0,
        min_y: -32_768.0,
        max_x: -8_192.0,
        max_y: 32_768.0,
        width: MAX_W as u16,
        height: MAX_H as u16,
        palette,
        pixels,
        markers: vec![
            MarkerInput { id: 0x000C_DF51, x: -70_992.0, y: 2_560.0, name: "Mark A".into(), kind: 3, flags: FLAG_VISIBLE | FLAG_DISCOVERED },
            MarkerInput { id: 0x0015_31FB, x: -58_630.0, y: -5_567.0, name: "Mark B".into(), kind: 5, flags: FLAG_VISIBLE },
        ],
    })
    .unwrap()
}

#[test]
fn law_30_1_loads_v1_and_v2_and_wmap_cpp_validator() {
    let v1 = loads::kilnlight().data;
    unsafe { assert!(core_loads_check_v2(v1.as_ptr(), v1.len() as u32, v1.len() as u32).is_null()) };

    // v1 with non-zero reserved tail bytes must fail.
    let mut bad_v1 = v1.clone();
    bad_v1[72..76].copy_from_slice(&1u32.to_le_bytes());
    unsafe { assert!(!core_loads_check_v2(bad_v1.as_ptr(), bad_v1.len() as u32, bad_v1.len() as u32).is_null()) };

    // v2 with valid WMAP tail passes both Rust and C++.
    let wm = sample_bytes();
    assert!(wm.len() <= MAX_BYTES);
    unsafe { assert!(core_wmap_check(wm.as_ptr(), wm.len() as u32).is_null()) };

    let mut v2 = v1.clone();
    let sec = wmap::attach_wmap(&mut v2, &wm).unwrap();
    unsafe { assert!(core_loads_check_v2(v2.as_ptr(), v2.len() as u32, v2.len() as u32).is_null()) };
    assert!(sec >= 1);

    // Valid tail span marked as version 1 must still be rejected by version-1 reserved check.
    let mut bad_v1_tail = v2.clone();
    bad_v1_tail[4..8].copy_from_slice(&1u32.to_le_bytes());
    unsafe { assert!(!core_loads_check_v2(bad_v1_tail.as_ptr(), bad_v1_tail.len() as u32, bad_v1_tail.len() as u32).is_null()) };

    // Bad CRC, oversize, overlapping, bad bounds, bad alpha, unterminated name.
    let mut bad_crc = wm.clone();
    bad_crc[wmap::HEAD_SIZE + 4] ^= 0x10;
    unsafe { assert!(!core_wmap_check(bad_crc.as_ptr(), bad_crc.len() as u32).is_null()) };

    let mut bad_v2_early = v2.clone();
    bad_v2_early[72..76].copy_from_slice(&1u32.to_le_bytes());
    unsafe { assert!(!core_loads_check_v2(bad_v2_early.as_ptr(), bad_v2_early.len() as u32, bad_v2_early.len() as u32).is_null()) };

    let mut bad_v2_big = v2.clone();
    bad_v2_big[76..80].copy_from_slice(&24_577u32.to_le_bytes());
    unsafe { assert!(!core_loads_check_v2(bad_v2_big.as_ptr(), bad_v2_big.len() as u32, bad_v2_big.len() as u32).is_null()) };

    // Compaction drops raw texels while preserving metadata.
    let mut dst = vec![0u8; wm.len()];
    let (mut mk, mut nb, mut tex) = (0u32, 0u32, 1u8);
    let compact_n = unsafe { core_wmap_compact(wm.as_ptr(), dst.as_mut_ptr(), dst.len() as u32, &mut mk, &mut nb, &mut tex) };
    assert_eq!((mk, tex), (2, 1));
    assert!(compact_n < 1024 && nb > 0);
    assert!(compact_n <= wmap::HEAD_SIZE as u32 + 2 * 16 + nb);

    // 1,500 deterministic mutations never crash C++ validator.
    let mut seed = 0x3001_BEEFu64;
    for _ in 0..1500 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut m = wm.clone();
        let pos = (seed as usize) % m.len();
        m[pos] ^= ((seed >> 33) as u8).max(1);
        unsafe {
            let _ = core_wmap_check(m.as_ptr(), m.len() as u32);
        }
    }
}

#[test]
fn law_30_1_loads_v2_with_both_film_and_wmap_and_rejects_wrong_order() {
    let mut both = loads::kilnlight().data;
    // Append a valid sector-aligned FILM tail after LPAG/LEMB blocks and update file_sectors.
    let pad = (loads::SECTOR - (both.len() % loads::SECTOR)) % loads::SECTOR;
    both.resize(both.len() + pad, 0);
    let film_sec = (both.len() / loads::SECTOR) as u32;
    let film_len = 4096u32;
    both.resize(both.len() + film_len as usize, 0xaa);
    let after_film_secs = (both.len() / loads::SECTOR) as u32;
    both[12..16].copy_from_slice(&after_film_secs.to_le_bytes());
    both[56..60].copy_from_slice(&film_sec.to_le_bytes());
    both[60..64].copy_from_slice(&film_len.to_le_bytes());
    both[64..68].copy_from_slice(&1u32.to_le_bytes());
    both[68..72].copy_from_slice(&0u32.to_le_bytes());
    loads::check_head(&both).expect("film tail valid in Rust");
    unsafe { assert!(core_loads_check_v2(both.as_ptr(), both.len() as u32, both.len() as u32).is_null()) };

    // Attach WMAP strictly after FILM: both Rust and C++ accept.
    let wm = sample_bytes();
    let map_sec = wmap::attach_wmap(&mut both, &wm).expect("attach WMAP after FILM");
    assert!(map_sec >= film_sec + film_len.div_ceil(loads::SECTOR as u32));
    loads::check_head(&both).expect("film + wmap valid in Rust");
    unsafe {
        assert!(core_loads_check_v2(both.as_ptr(), both.len() as u32, both.len() as u32).is_null());
        let off = map_sec as usize * loads::SECTOR;
        assert!(core_wmap_check(both[off..].as_ptr(), wm.len() as u32).is_null());
    }

    // Wrong order: swap header pointers so map_sector < film_sector + film_secs -> both must reject.
    let mut swapped = both.clone();
    let map_bytes = u32::from_le_bytes(both[76..80].try_into().unwrap());
    let map_secs = map_bytes.div_ceil(loads::SECTOR as u32);
    let bad_film_sec = film_sec + map_secs;
    swapped[56..60].copy_from_slice(&bad_film_sec.to_le_bytes());
    swapped[72..76].copy_from_slice(&film_sec.to_le_bytes());
    assert!(loads::check_head(&swapped).is_err(), "Rust must reject WMAP before FILM");
    unsafe { assert!(!core_loads_check_v2(swapped.as_ptr(), swapped.len() as u32, swapped.len() as u32).is_null(), "C++ must reject WMAP before FILM") };
}

#[test]
fn map_lifecycle_respects_dma_and_zero_ram_when_closed() {
    // mode 0 (OK+VRAM) with DMA in flight: must wait_dma (4) BEFORE free_vram (5) BEFORE free_ram (6).
    let mut l0 = LifeLog::default();
    unsafe { core_wmap_lifecycle_run(0, false, true, &mut l0) };
    assert_eq!(&l0.events[..l0.count as usize], &[1, 4, 5, 6]);
    assert_eq!((l0.phase, l0.ram_bytes, l0.vram_held, l0.dma_drawn), (0, 0, 0, 0));

    // mode 1 (OK, no VRAM): VECTOR fallback, no VRAM free, RAM freed on close.
    let mut l1 = LifeLog::default();
    unsafe { core_wmap_lifecycle_run(1, false, false, &mut l1) };
    assert_eq!(&l1.events[..l1.count as usize], &[2, 6]);
    assert_eq!((l1.phase, l1.ram_bytes, l1.vram_held), (0, 0, 0));

    // mode 2 (bad/missing data): free_ram called immediately, closed with 0 B.
    let mut l2 = LifeLog::default();
    unsafe { core_wmap_lifecycle_run(2, false, false, &mut l2) };
    assert_eq!(&l2.events[..l2.count as usize], &[3, 6, 6]);
    assert_eq!((l2.phase, l2.ram_bytes, l2.vram_held), (0, 0, 0));

    // disc busy: never starts read!
    let mut l3 = LifeLog::default();
    unsafe { core_wmap_lifecycle_run(0, true, false, &mut l3) };
    assert_eq!(l3.count, 0);
    assert_eq!((l3.phase, l3.ram_bytes, l3.vram_held), (0, 0, 0));

    assert!(unsafe { core_wmap_lifecycle_edge_guards() });
    assert!(unsafe { core_wmap_marker_name_guards() });
}

#[test]
fn map_projection_zoom_doors_and_discovery() {
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
    let in_a = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, -50.0, 25.0, 10, 20, 400, 200, &mut x0, &mut y0) };
    let in_b = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, 50.0, -25.0, 10, 20, 400, 200, &mut x1, &mut y1) };
    assert!(in_a && in_b);
    assert!(x0 < x1 && y0 < y1, "world +X east -> right, world +Y north -> up: ({x0},{y0}) vs ({x1},{y1})");
    assert_eq!((x0, y0, x1, y1), (110, 70, 310, 170));

    // Clamping outside view box.
    let (mut cx, mut cy) = (0, 0);
    let inside = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, 999.0, -999.0, 10, 20, 400, 200, &mut cx, &mut cy) };
    assert!(!inside);
    assert_eq!((cx, cy), (410, 220));

    // Degenerate bounds return false and anchor at origin.
    let (mut dx, mut dy) = (0, 0);
    let ok = unsafe { core_wmap_project(50.0, -50.0, 50.0, 50.0, 0.0, 0.0, 10, 20, 400, 200, &mut dx, &mut dy) };
    assert!(!ok);
    assert_eq!((dx, dy), (10, 20));
    let ok_box = unsafe { core_wmap_project(-50.0, -50.0, 50.0, 50.0, 0.0, 0.0, 10, 20, 0, 200, &mut dx, &mut dy) };
    assert!(!ok_box);
    assert_eq!((dx, dy), (10, 20));
    let ok_bh = unsafe { core_wmap_project(-50.0, -50.0, 50.0, 50.0, 0.0, 0.0, 10, 20, 400, -1, &mut dx, &mut dy) };
    assert!(!ok_bh);
    let ok_my = unsafe { core_wmap_project(-50.0, -50.0, 50.0, 50.0, 0.0, 0.0, 10, 20, 400, 200, &mut dx, &mut dy) };
    assert!(ok_my);
    let ok_ybad = unsafe { core_wmap_project(-50.0, 50.0, 50.0, 50.0, 0.0, 0.0, 10, 20, 400, 200, &mut dx, &mut dy) };
    assert!(!ok_ybad);
    let ok_nanx = unsafe { core_wmap_project(-50.0, -50.0, 50.0, 50.0, f32::NAN, 0.0, 10, 20, 400, 200, &mut dx, &mut dy) };
    assert!(!ok_nanx);
    let ok_nany = unsafe { core_wmap_project(-50.0, -50.0, 50.0, 50.0, 0.0, f32::NAN, 10, 20, 400, 200, &mut dx, &mut dy) };
    assert!(!ok_nany);
    // Clamp on opposite corners (wx < min_x, wy > max_y).
    let in_tl = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, -999.0, 999.0, 10, 20, 400, 200, &mut cx, &mut cy) };
    assert!(!in_tl);
    assert_eq!((cx, cy), (10, 20));
    let in_xout = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, 999.0, 0.0, 10, 20, 400, 200, &mut cx, &mut cy) };
    assert!(!in_xout);
    let in_yout = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, 0.0, 999.0, 10, 20, 400, 200, &mut cx, &mut cy) };
    assert!(!in_yout);
    let in_ylow = unsafe { core_wmap_project(-100.0, -50.0, 100.0, 50.0, 0.0, -999.0, 10, 20, 400, 200, &mut cx, &mut cy) };
    assert!(!in_ylow);
    assert_eq!((cx, cy), (210, 220));
}

fn seal(mut m: Vec<u8>) -> Vec<u8> {
    let len = m.len() as u32;
    m[52..56].copy_from_slice(&len.to_le_bytes());
    let crc = wmap::wmap_crc32(&m);
    m[56..60].copy_from_slice(&crc.to_le_bytes());
    m
}

fn check(m: &[u8]) -> bool {
    unsafe { core_wmap_check(m.as_ptr(), m.len() as u32).is_null() }
}

fn vec_only_header(mcount: u16, nbytes: u16, mk_off: u32, nm_off: u32, tail: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; wmap::HEAD_SIZE + tail.len()];
    b[0..4].copy_from_slice(b"WMAP");
    b[4..6].copy_from_slice(&1u16.to_le_bytes());
    b[12..16].copy_from_slice(&(-10.0f32).to_le_bytes());
    b[16..20].copy_from_slice(&(-10.0f32).to_le_bytes());
    b[20..24].copy_from_slice(&10.0f32.to_le_bytes());
    b[24..28].copy_from_slice(&10.0f32.to_le_bytes());
    b[32..34].copy_from_slice(&mcount.to_le_bytes());
    b[34..36].copy_from_slice(&nbytes.to_le_bytes());
    b[44..48].copy_from_slice(&mk_off.to_le_bytes());
    b[48..52].copy_from_slice(&nm_off.to_le_bytes());
    b[wmap::HEAD_SIZE..].copy_from_slice(tail);
    seal(b)
}

#[test]
fn wmap_validator_and_helpers_reject_every_broken_field() {
    let wm = sample_bytes();
    let u16_set = |off: usize, v: u16| {
        let mut m = wm.clone();
        m[off..off + 2].copy_from_slice(&v.to_le_bytes());
        seal(m)
    };
    let u32_set = |off: usize, v: u32| {
        let mut m = wm.clone();
        m[off..off + 4].copy_from_slice(&v.to_le_bytes());
        seal(m)
    };
    let f32_set = |off: usize, v: f32| {
        let mut m = wm.clone();
        m[off..off + 4].copy_from_slice(&v.to_le_bytes());
        seal(m)
    };
    let u32_at = |b: &[u8], off: usize| u32::from_le_bytes(b[off..off + 4].try_into().unwrap()) as usize;

    // Null, short, oversize.
    unsafe {
        assert!(!core_wmap_check(std::ptr::null(), 64).is_null());
        assert!(!core_wmap_check(wm.as_ptr(), (wmap::HEAD_SIZE - 1) as u32).is_null());
        assert!(!core_wmap_check(wm.as_ptr(), (MAX_BYTES + 1) as u32).is_null());
    }
    // Magic, version, flags, reserved, total mismatch.
    let mut bad_magic = wm.clone();
    bad_magic[0] = b'X';
    assert!(!check(&seal(bad_magic)));
    assert!(!check(&u16_set(4, 2)));
    assert!(!check(&u16_set(6, 1)));
    assert!(!check(&u32_set(60, 1)));
    let mut bad_len = wm.clone();
    bad_len[52..56].copy_from_slice(&((wm.len() - 4) as u32).to_le_bytes());
    assert!(!check(&bad_len));

    // Bounds: each non-finite/huge and inverted axis individually.
    for off in [12usize, 16, 20, 24] {
        assert!(!check(&f32_set(off, 1e8)));
    }
    assert!(!check(&f32_set(12, 100.0))); // min_x >= max_x
    assert!(!check(&f32_set(16, 50_000.0))); // min_y >= max_y

    // Image dimensions: one zero, too small, too large, non-pow2.
    for (off, val) in [(28usize, 0u16), (30, 0), (28, 8), (28, 512), (28, 48), (30, 8), (30, 512), (30, 48)] {
        assert!(!check(&u16_set(off, val)), "dim off={off} val={val}");
    }
    // Table limits.
    assert!(!check(&u16_set(32, 257)));
    assert!(!check(&u16_set(34, 4097)));

    // Alignment and header-overlap checks.
    let pal_off = u32_at(&wm, 36);
    let pix_off = u32_at(&wm, 40);
    let mk_off = u32_at(&wm, 44);
    let nm_off = u32_at(&wm, 48);
    assert!(!check(&u32_set(36, pal_off as u32 + 1)));
    assert!(!check(&u32_set(40, pix_off as u32 + 1)));
    assert!(!check(&u32_set(36, 48)));
    assert!(!check(&u32_set(40, 48)));
    assert!(!check(&u32_set(44, mk_off as u32 + 2)));
    assert!(!check(&u32_set(44, 48)));
    assert!(!check(&u32_set(48, 48)));

    // Out-of-bounds and overlapping sections.
    assert!(!check(&u32_set(48, wm.len() as u32)));
    assert!(!check(&u32_set(40, pal_off as u32))); // pix overlaps pal

    // Palette alpha > 0x80.
    let mut bad_alpha = wm.clone();
    bad_alpha[pal_off + 3] = 0x81;
    assert!(!check(&seal(bad_alpha)));

    // Marker errors: non-finite mx/my, bad kind, name offset out of range, unterminated name.
    let mut bad_mx = wm.clone();
    bad_mx[mk_off + 4..mk_off + 8].copy_from_slice(&1e8f32.to_le_bytes());
    assert!(!check(&seal(bad_mx)));
    let mut bad_my = wm.clone();
    bad_my[mk_off + 8..mk_off + 12].copy_from_slice(&1e8f32.to_le_bytes());
    assert!(!check(&seal(bad_my)));
    let mut bad_kind = wm.clone();
    bad_kind[mk_off + 14] = 16;
    assert!(!check(&seal(bad_kind)));
    let mut bad_noff = wm.clone();
    bad_noff[mk_off + 12..mk_off + 14].copy_from_slice(&999u16.to_le_bytes());
    assert!(!check(&seal(bad_noff)));
    let nbytes = u16::from_le_bytes([wm[34], wm[35]]) as usize;
    let mut bad_nul = wm.clone();
    for b in &mut bad_nul[nm_off..nm_off + nbytes] {
        if *b == 0 {
            *b = b'A';
        }
    }
    assert!(!check(&seal(bad_nul)));

    // Vector-only valid blocks and nbytes == 0 with non-zero noff rejected.
    let v_empty = vec_only_header(0, 0, wmap::HEAD_SIZE as u32, wmap::HEAD_SIZE as u32, &[]);
    assert!(check(&v_empty));
    let v_one_ok = vec_only_header(1, 0, wmap::HEAD_SIZE as u32, wmap::HEAD_SIZE as u32, &[0u8; 16]);
    assert!(check(&v_one_ok));
    let mut v_one_bad = vec![0u8; 16];
    v_one_bad[12..14].copy_from_slice(&1u16.to_le_bytes());
    assert!(!check(&vec_only_header(1, 0, wmap::HEAD_SIZE as u32, wmap::HEAD_SIZE as u32, &v_one_bad)));

    // Image present with 0 markers / 0 names hits ranges_overlap with a0 < a1 && !(b0 < b1).
    let img_no_mk = wmap::write_wmap(&WmapInput {
        world_form: 0x000D_A726,
        min_x: -10.0,
        min_y: -10.0,
        max_x: 10.0,
        max_y: 10.0,
        width: 16,
        height: 16,
        palette: vec![[0, 0, 0, 0x80]; 16],
        pixels: vec![0; 16 * 16 / 2],
        markers: vec![],
    }).unwrap();
    assert!(check(&img_no_mk));

    // Compact helper: buffer too small returns 0; vector-only with 0 markers keeps pointers null.
    let mut small = vec![0u8; 8];
    let (mut mk, mut nb, mut tex) = (0u32, 0u32, 0u8);
    assert_eq!(unsafe { core_wmap_compact(wm.as_ptr(), small.as_mut_ptr(), small.len() as u32, &mut mk, &mut nb, &mut tex) }, 0);
    let mut dst_empty = vec![0u8; 128];
    let n_empty = unsafe { core_wmap_compact(v_empty.as_ptr(), dst_empty.as_mut_ptr(), dst_empty.len() as u32, &mut mk, &mut nb, &mut tex) };
    assert_eq!((n_empty, mk, nb, tex), (wmap::HEAD_SIZE as u32, 0, 0, 0));
}

#[test]
fn compacting_a_world_map_in_place_keeps_markers_and_names() {
    let input = WmapInput {
        world_form: 0x000D_A726,
        min_x: -10_000.0,
        min_y: -10_000.0,
        max_x: 10_000.0,
        max_y: 10_000.0,
        width: 16,
        height: 16,
        palette: vec![[0, 0, 0, 0x80]; 16],
        pixels: vec![0; 16 * 16 / 2],
        markers: vec![
            MarkerInput { id: 1, x: 100.0, y: 200.0, name: "Alpha".into(), kind: 1, flags: FLAG_VISIBLE },
            MarkerInput { id: 2, x: -300.0, y: 400.0, name: "Beta".into(), kind: 2, flags: FLAG_VISIBLE },
        ],
    };
    let original = wmap::write_wmap(&input).unwrap();
    let u16_at = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32_at = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let mk_bytes = u16_at(&original, 32) * wmap::MARKER_SIZE;
    let nm_bytes = u16_at(&original, 34);
    let mk_off = u32_at(&original, 44);
    let nm_off = u32_at(&original, 48);
    let markers = original[mk_off..mk_off + mk_bytes].to_vec();
    let names = original[nm_off..nm_off + nm_bytes].to_vec();
    let mut buf = original.clone();
    let cap = (wmap::HEAD_SIZE + mk_bytes + nm_bytes) as u32;
    let (mut mcount, mut nbytes, mut tex) = (0u32, 0u32, 1u8);
    let p = buf.as_mut_ptr();
    let n = unsafe { core_wmap_compact(p, p, cap, &mut mcount, &mut nbytes, &mut tex) };
    assert_eq!(n as usize, cap as usize);
    assert_eq!((mcount as usize, nbytes as usize), (2, names.len()));
    assert_eq!(&buf[wmap::HEAD_SIZE..wmap::HEAD_SIZE + mk_bytes], &markers[..], "marker records survived in place");
    assert_eq!(&buf[wmap::HEAD_SIZE + mk_bytes..n as usize], &names[..], "marker names survived in place");
}
