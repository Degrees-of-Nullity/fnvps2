//! PC tests for the platform-free C++ loading-page code (`runtime/core/loads.cpp`):
//! laws 25.2 (call ordering), 25.3 (bounds/CRC/bad/fuzz), 25.5 (selector parity and no repeat),
//! and DMA chain builder bounds/alignment/END tag.

use corecheck as _;
use roomtool::loads::{self, Destination, EmblemData, EmblemPiece, EmblemTex, LayeredEmblem, LoadsInput, Location, PageImage, PageRecord, Selector, TipBox};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct LoadsSelector {
    counter: u32,
    last_rec: u16,
    has_last: u8,
    pad: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct OrderLog {
    events: [u32; 16],
    count: u32,
}

const EV_PAGE_DRAW: u32 = 1;
const EV_READ_PLACE: u32 = 2;
const EV_PAGE_WAIT: u32 = 3;
const EV_UPLOAD_TEX: u32 = 4;
const EV_FIRST_FRAME: u32 = 5;

unsafe extern "C" {
    fn core_loads_check_head(head: *const u8, head_buf_bytes: u32, file_size: u32) -> *const std::ffi::c_char;
    fn core_loads_check_block(file: *const u8, file_size: u32, pic_index: u32) -> *const std::ffi::c_char;
    fn core_loads_check_emblem(file: *const u8, file_size: u32) -> *const std::ffi::c_char;
    fn core_loads_block(head: *const u8, block: *const u8, bytes: u32, pic_index: u32) -> *const std::ffi::c_char;
    fn core_loads_emblem(block: *const u8, bytes: u32) -> *const std::ffi::c_char;
    fn core_loads_choose(sel: *mut LoadsSelector, file: *const u8, file_size: u32, interior: u32, world: u32, gx: i32, gy: i32) -> i32;
    fn core_loads_chain(out: *mut u32, max_words: u32, loads_file: *const u8, style_file: *const u8, tip: *const std::ffi::c_char, emblem_tex0: u64, angle: f32) -> u32;
    fn core_loads_chain_layered(out: *mut u32, max_words: u32, loads_file: *const u8, style_file: *const u8, tip: *const std::ffi::c_char, angle: f32) -> u32;
    fn core_loads_run_record(page_ready: bool, out: *mut OrderLog);
    fn core_loads_crc32_unmasked(data: *const u8, len: u32) -> u32;
    fn core_loads_choose_raw(sel: *mut LoadsSelector, head: *const u8, interior: u32, world: u32, gx: i32, gy: i32) -> i32;
    fn core_loads_run_null_guards() -> bool;
    fn core_loads_chain_edge_guards(out: *mut u32, max_words: u32, loads_file: *const u8, style_file: *const u8) -> bool;
}

#[test]
fn law_25_2_order_is_page_ready_read_wait_textures_first_frame() {
    let mut log = OrderLog::default();
    unsafe { core_loads_run_record(true, &mut log) };
    let seq = &log.events[..log.count as usize];
    assert_eq!(seq, &[EV_PAGE_DRAW, EV_READ_PLACE, EV_PAGE_DRAW, EV_PAGE_DRAW, EV_PAGE_WAIT, EV_UPLOAD_TEX, EV_FIRST_FRAME]);
    let wait_pos = seq.iter().position(|&e| e == EV_PAGE_WAIT).unwrap();
    let tex_pos = seq.iter().position(|&e| e == EV_UPLOAD_TEX).unwrap();
    assert!(wait_pos < tex_pos);
    assert!(seq[tex_pos..].iter().all(|&e| e != EV_PAGE_DRAW), "no page draw after first texture upload");

    // Fallback path when no page is ready: skips page_draw and page_wait, still reads -> uploads -> first frame.
    let mut fb = OrderLog::default();
    unsafe { core_loads_run_record(false, &mut fb) };
    assert_eq!(&fb.events[..fb.count as usize], &[EV_READ_PLACE, EV_UPLOAD_TEX, EV_FIRST_FRAME]);
}

#[test]
fn law_25_3_cpp_validator_accepts_good_and_rejects_bad_or_fuzzed() {
    let good = loads::kilnlight().data;
    unsafe {
        assert!(core_loads_check_head(good.as_ptr(), good.len() as u32, good.len() as u32).is_null());
        assert!(core_loads_check_block(good.as_ptr(), good.len() as u32, 0).is_null());
        assert!(core_loads_check_emblem(good.as_ptr(), good.len() as u32).is_null());
    }
    // Truncations, bad magic, bad CRC, film tail bounds.
    for cut in [0, 4, 79, 80, loads::SECTOR - 1, loads::SECTOR, loads::SECTOR + 100, good.len() - 1] {
        let head_ok = unsafe { core_loads_check_head(good.as_ptr(), cut as u32, cut as u32).is_null() };
        let blk_ok = unsafe { core_loads_check_block(good.as_ptr(), cut as u32, 0).is_null() };
        assert!(!head_ok || !blk_ok, "cut={cut} must fail");
    }
    let mut bad_crc = good.clone();
    bad_crc[loads::SECTOR + 128] ^= 0x1;
    assert!(!unsafe { core_loads_check_block(bad_crc.as_ptr(), bad_crc.len() as u32, 0).is_null() });

    let mut bad_em = good.clone();
    let em_sec = u32::from_le_bytes(good[48..52].try_into().unwrap()) as usize;
    bad_em[em_sec * loads::SECTOR + 20] ^= 0x80;
    assert!(!unsafe { core_loads_check_emblem(bad_em.as_ptr(), bad_em.len() as u32).is_null() });

    // Valid appended opaque film tail (kind 1) accepted by C++ too.
    let mut with_film = good.clone();
    let film_sec = (with_film.len() / loads::SECTOR) as u32;
    with_film.extend_from_slice(&vec![0x5A; loads::SECTOR]);
    let total_secs = (with_film.len() / loads::SECTOR) as u32;
    with_film[12..16].copy_from_slice(&total_secs.to_le_bytes());
    with_film[56..60].copy_from_slice(&film_sec.to_le_bytes());
    with_film[60..64].copy_from_slice(&1234u32.to_le_bytes());
    with_film[64..68].copy_from_slice(&1u32.to_le_bytes());
    assert!(unsafe { core_loads_check_head(with_film.as_ptr(), with_film.len() as u32, with_film.len() as u32).is_null() });

    // Truncated film tail rejected.
    with_film.truncate(with_film.len() - loads::SECTOR);
    assert!(!unsafe { core_loads_check_head(with_film.as_ptr(), with_film.len() as u32, with_film.len() as u32).is_null() });

    // 2,000 deterministic mutations: C++ validator must never crash.
    let mut seed = 0x2503_BEEFu64;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut m = good.clone();
        let pos = (seed as usize) % m.len();
        m[pos] ^= ((seed >> 33) as u8).max(1);
        unsafe {
            let _ = core_loads_check_head(m.as_ptr(), m.len().min(loads::MAX_HEAD) as u32, m.len() as u32);
            let _ = core_loads_check_block(m.as_ptr(), m.len() as u32, 0);
            let _ = core_loads_check_emblem(m.as_ptr(), m.len() as u32);
        }
    }
}

#[test]
fn law_25_5_cpp_selector_matches_rust_and_never_repeats() {
    let f = &roomtool::font::letters(roomtool::font::OURS).unwrap()[0];
    let img = PageImage { rgba: vec![[30, 30, 30, 255]; loads::PIXEL_BYTES] };
    let input = LoadsInput {
        box_style: TipBox::standard(f.line),
        images: vec![img],
        records: vec![
            PageRecord { form_id: 1, image: 0, text: "Generic A.".into(), locations: vec![] },
            PageRecord { form_id: 2, image: 0, text: "Generic B.".into(), locations: vec![] },
            PageRecord { form_id: 3, image: 0, text: "Own room.".into(), locations: vec![Location::Direct(0x106185)] },
            PageRecord { form_id: 4, image: 0, text: "Own grid.".into(), locations: vec![Location::Grid { world: 0x000DA726, x: -17, y: -2 }] },
        ],
        emblem: None,
    };
    let data = loads::write(&input, f).unwrap().data;
    let head = loads::check_head(&data).unwrap();
    let mut rs = Selector::default();
    let mut cs = LoadsSelector::default();
    let dests = [
        (0x106185u32, 0u32, 0i32, 0i32),
        (0x103DF9, 0, 0, 0),
        (0, 0x000DA726, -18, 0),
        (0, 0x000DA726, -14, -14),
    ];
    let mut prev = None;
    for step in 0..64 {
        let (interior, world, gx, gy) = dests[step % dests.len()];
        let r = rs.choose(&head, Destination { interior: (interior != 0).then_some(interior), exterior: (world != 0).then_some((world, gx, gy)) }).unwrap();
        let c = unsafe { core_loads_choose(&mut cs, data.as_ptr(), data.len() as u32, interior, world, gx, gy) };
        assert_eq!(c, r as i32, "step {step}");
        if let Some(p) = prev {
            assert_ne!(c, p, "repeated page at step {step}");
        }
        prev = Some(c);
    }
}

fn check_dma_vif_gif(buf: &[u32]) {
    let mut pos = 0usize;
    loop {
        assert!(pos + 4 <= buf.len(), "DMA tag past end at {pos}");
        let tag = buf[pos];
        let id = tag >> 28;
        let qwc = (tag & 0xffff) as usize;
        pos += 4;
        if id == 7 {
            assert_eq!(pos, buf.len(), "END tag not at chain end");
            return;
        }
        assert_eq!(id, 1, "expected CNT tag at {}, got id={id}", pos - 4);
        assert!(pos + qwc * 4 <= buf.len(), "CNT payload past end");
        let end = pos + qwc * 4;
        let mut cur = pos;
        while cur < end {
            let cmd = buf[cur];
            let op = cmd >> 24;
            if op == 0 || op == 0x11 || op == 0x13 {
                cur += 1;
                continue;
            }
            assert_eq!(op, 0x50, "unexpected VIF cmd 0x{cmd:08x} at word {cur}");
            let direct_qwc = (cmd & 0xffff) as usize;
            cur += 1;
            let payload_end = cur + direct_qwc * 4;
            assert!(payload_end <= end, "VIF DIRECT overflows CNT tag ({payload_end} > {end})");
            let mut g = cur;
            while g < payload_end {
                let lo = u64::from(buf[g]) | (u64::from(buf[g + 1]) << 32);
                let nloop = (lo & 0x7fff) as usize;
                let flg = ((lo >> 58) & 3) as usize;
                let mut nreg = ((lo >> 60) & 0xf) as usize;
                if nreg == 0 {
                    nreg = 16;
                }
                g += 4;
                let data_qwc = match flg {
                    0 => nloop * nreg,               // PACKED
                    1 => (nloop * nreg).div_ceil(2), // REGLIST
                    _ => panic!("unexpected GIF FLG={flg}"),
                };
                g += data_qwc * 4;
                assert!(g <= payload_end, "GIFtag NLOOP={nloop} nreg={nreg} flg={flg} overflows DIRECT payload ({g} > {payload_end})");
            }
            assert_eq!(g, payload_end, "leftover words in VIF DIRECT payload");
            cur = payload_end;
        }
        assert_eq!(cur, end, "leftover words in CNT tag");
        pos = end;
    }
}

#[test]
fn flat_loading_chain_fits_bound_and_ends_cleanly() {
    let loads_data = loads::kilnlight().data;
    let style_data = roomtool::style::ours().write().unwrap();
    let long_tip = std::ffi::CString::new("A".repeat(248)).unwrap();
    let max_words = 4096usize;
    let mut buf = vec![0u32; max_words];
    // Plain fallback / Kilnlight mark: must NOT emit a ball quad (only bg + band + glyphs + mark + FINISH).
    for emblem_tex0 in [0u64, 3u64] {
        let words = unsafe { core_loads_chain(buf.as_mut_ptr(), max_words as u32, loads_data.as_ptr(), style_data.as_ptr(), long_tip.as_ptr(), emblem_tex0, 1.23) } as usize;
        assert!(words >= 20 && words <= max_words, "words={words}");
        assert_eq!(words % 4, 0, "DMA chain must stay 16-byte aligned");
        assert_eq!(buf[words - 4] >> 28, 7, "last DMA tag must be END");
        check_dma_vif_gif(&buf[..words]);
        let ball_color = buf[..words].windows(2).any(|w| w[0] == 0x80B8_E8FF && w[1] == 0);
        assert!(!ball_color, "plain fallback mark must not draw a ball");
    }
    // Layered LEM2 emblem (bars + wheel + ball): validates all 4 strips and C++ LEM2 checker.
    let f = &roomtool::font::letters(roomtool::font::OURS).unwrap()[0];
    let img = PageImage { rgba: vec![[30, 30, 30, 255]; loads::PIXEL_BYTES] };
    let layered = EmblemData::Layered(LayeredEmblem {
        period_ms: 5333,
        textures: vec![
            EmblemTex { width: 64, height: 64, texels: vec![0x11; 64 * 64 / 2] },
            EmblemTex { width: 64, height: 64, texels: vec![0x22; 64 * 64 / 2] },
            EmblemTex { width: 32, height: 64, texels: vec![0x33; 32 * 64 / 2] },
        ],
        pieces: vec![
            EmblemPiece { tex: 0, spin: 0, angle_q: 0, cx_q: 228, cy_q: 0, px_q: 0, py_q: 0, sw_q: 266, sh_q: 266 },
            EmblemPiece { tex: 0, spin: 0, angle_q: -32767, cx_q: -229, cy_q: 0, px_q: 0, py_q: 0, sw_q: 266, sh_q: 266 },
            EmblemPiece { tex: 1, spin: 1, angle_q: 0, cx_q: 0, cy_q: 0, px_q: 0, py_q: 0, sw_q: 267, sh_q: 267 },
            EmblemPiece { tex: 2, spin: -2, angle_q: 0, cx_q: 0, cy_q: -65, px_q: 0, py_q: 0, sw_q: 14, sh_q: 131 },
        ],
    });
    let lem2_data = loads::write(&LoadsInput {
        box_style: TipBox::standard(f.line),
        images: vec![img],
        records: vec![PageRecord { form_id: 1, image: 0, text: "Test tip.".into(), locations: vec![] }],
        emblem: Some(layered),
    }, f).unwrap().data;
    unsafe {
        assert!(core_loads_check_emblem(lem2_data.as_ptr(), lem2_data.len() as u32).is_null());
    }
    let words = unsafe { core_loads_chain_layered(buf.as_mut_ptr(), max_words as u32, lem2_data.as_ptr(), style_data.as_ptr(), long_tip.as_ptr(), 0.77) } as usize;
    assert!(words >= 40 && words <= max_words && words % 4 == 0);
    assert_eq!(buf[words - 4] >> 28, 7);
    check_dma_vif_gif(&buf[..words]);
    // Must reference all 3 distinct emblem texture slots (10, 11, 12) across 4 strips.
    for tex in [10u32, 11u32, 12u32] {
        assert!(buf[..words].windows(3).any(|w| w[0] == tex && w[1] == 0 && w[2] == 6), "missing LEM2 TEX0_1={tex}");
    }
}

fn tip_band_and_glyph_bounds(buf: &[u32]) -> (Option<(i32, i32, i32, i32)>, Option<(i32, i32, i32, i32)>) {
    let mut pos = 0usize;
    let mut band: Option<(i32, i32, i32, i32)> = None;
    let mut gbox: Option<(i32, i32, i32, i32)> = None;
    let to_xy = |v: u64| {
        let sx = (v & 0xffff) as i32;
        let sy = ((v >> 16) & 0xffff) as i32;
        ((sx - (2048 - 256) * 16) / 16, (sy - (2048 - 224) * 16) / 16)
    };
    loop {
        let tag = buf[pos];
        let id = tag >> 28;
        let qwc = (tag & 0xffff) as usize;
        pos += 4;
        if id == 7 {
            return (band, gbox);
        }
        let end = pos + qwc * 4;
        let mut cur = pos;
        while cur < end {
            let cmd = buf[cur];
            let op = cmd >> 24;
            if op == 0 || op == 0x11 || op == 0x13 {
                cur += 1;
                continue;
            }
            let direct_qwc = (cmd & 0xffff) as usize;
            cur += 1;
            let mut g = cur;
            let payload_end = cur + direct_qwc * 4;
            while g < payload_end {
                let lo = u64::from(buf[g]) | (u64::from(buf[g + 1]) << 32);
                let nloop = (lo & 0x7fff) as usize;
                let flg = ((lo >> 58) & 3) as usize;
                let mut nreg = ((lo >> 60) & 0xf) as usize;
                if nreg == 0 {
                    nreg = 16;
                }
                g += 4;
                if flg == 0 && nloop == 4 && nreg == 1 {
                    let prim = buf[g];
                    let r1 = u64::from(buf[g + 8]) | (u64::from(buf[g + 9]) << 32);
                    let r2 = u64::from(buf[g + 12]) | (u64::from(buf[g + 13]) << 32);
                    if prim == (6 | (1 << 6)) {
                        let (x0, y0) = to_xy(r1);
                        let (x1, y1) = to_xy(r2);
                        band = Some((x0, y0, x1, y1));
                    }
                } else if flg == 1 && nreg == 6 {
                    for i in 0..nloop {
                        let base = g + i * 12;
                        let r0 = u64::from(buf[base + 6]) | (u64::from(buf[base + 7]) << 32);
                        let r1 = u64::from(buf[base + 10]) | (u64::from(buf[base + 11]) << 32);
                        let (x0, y0) = to_xy(r0);
                        let (x1, y1) = to_xy(r1);
                        gbox = Some(match gbox {
                            None => (x0, y0, x1, y1),
                            Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
                        });
                    }
                }
                let data_qwc = if flg == 0 { nloop * nreg } else { (nloop * nreg).div_ceil(2) };
                g += data_qwc * 4;
            }
            cur = payload_end;
        }
        pos = end;
    }
}

#[test]
fn tip_band_keeps_safe_margin_around_text_and_screen_edges() {
    let f = &roomtool::font::letters(roomtool::font::OURS).unwrap()[0];
    let img = PageImage { rgba: vec![[30, 30, 30, 255]; loads::PIXEL_BYTES] };
    // Exact StandardLoadingTip geometry (105, 47, 425, 187 in 640x448).
    let box_style = TipBox::standard(f.line);
    let loads_data = loads::write(&LoadsInput {
        box_style,
        images: vec![img],
        records: vec![PageRecord { form_id: 1, image: 0, text: "Test tip.".into(), locations: vec![] }],
        emblem: None,
    }, f).unwrap().data;
    let style_data = roomtool::style::ours().write().unwrap();
    let max_tip = std::ffi::CString::new("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW").unwrap();
    let mut buf = vec![0u32; 4096];
    let words = unsafe { core_loads_chain(buf.as_mut_ptr(), buf.len() as u32, loads_data.as_ptr(), style_data.as_ptr(), max_tip.as_ptr(), 0, 0.0) } as usize;
    check_dma_vif_gif(&buf[..words]);
    let (band, glyphs) = tip_band_and_glyph_bounds(&buf[..words]);
    let (bx0, by0, bx1, by1) = band.expect("tip dark band missing");
    let (gx0, gy0, gx1, gy1) = glyphs.expect("tip glyphs missing");
    // Dark band stays inside 90% screen safe area (38..602 in 640-wide -> 30..481 in 512-wide dots, 28..418 vertical).
    assert!(bx0 >= 30 && bx1 <= 481 && by0 >= 28 && by1 <= 418, "band ({bx0},{by0})-({bx1},{by1}) outside screen safe area");
    // Every glyph stays at least INSIDE (16 UI px -> 12 dots horiz allowing -1 glyph left bearing, 15 vertical) from band edge.
    assert!(gx0 - bx0 >= 12 && bx1 - gx1 >= 12 && gy0 - by0 >= 15 && by1 - gy1 >= 15, "band ({bx0},{by0})-({bx1},{by1}) too tight around glyphs ({gx0},{gy0})-({gx1},{gy1})");
}

// --- one thing wrong at a time (docs/test-design.md: a file that must be refused, one case each) ---

fn said(message: *const std::ffi::c_char) -> String {
    if message.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(message) }.to_str().unwrap().trim_start_matches("loads: ").into() }
}
fn word(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn half(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()).into()
}
/// `edits`: where, how many bytes, what.
fn with(b: &[u8], edits: &[(usize, usize, usize)]) -> Vec<u8> {
    let mut b = b.to_vec();
    edits.iter().for_each(|&(at, n, v)| b[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]));
    b
}
/// The sum of a block or an emblem made right again.
fn summed(mut b: Vec<u8>, at: usize) -> Vec<u8> {
    b[at..at + 4].fill(0);
    let sum = b.iter().fold(!0u32, |c, &x| (0..8).fold(c ^ u32::from(x), |c, _| if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
    with(&b, &[(at, 4, !sum as usize)])
}
/// Two pictures, three pages for everybody and two of a place, a turning mark of two textures, and room for a film behind it.
fn full_file() -> Vec<u8> {
    let f = &roomtool::font::letters(roomtool::font::OURS).unwrap()[0];
    let page = |form_id, image, locations: &[Location]| PageRecord { form_id, image, text: "Clay remembers.".into(), locations: locations.to_vec() };
    let piece = |tex, spin| EmblemPiece { tex, spin, angle_q: 0, cx_q: 0, cy_q: 0, px_q: 0, py_q: 0, sw_q: 256, sh_q: 256 };
    let texture = |texels| EmblemTex { width: 16, height: 32, texels: vec![texels; 256] };
    let emblem = LayeredEmblem { period_ms: 5000, textures: vec![texture(1), texture(2)], pieces: vec![piece(0, 8), piece(1, -8)] };
    let mut data = loads::write(&LoadsInput {
        box_style: TipBox::standard(f.line),
        images: [30, 60].map(|c| PageImage { rgba: vec![[c, c, c, 255]; loads::PIXEL_BYTES] }).into(),
        records: vec![page(1, 0, &[]), page(2, 0, &[]), page(3, 1, &[]), page(4, 1, &[Location::Direct(77)]), page(5, 0, &[Location::Grid { world: 88, x: 3, y: -3 }])],
        emblem: Some(EmblemData::Layered(emblem)),
    }, f).unwrap().data;
    data.resize(data.len() + 2 * loads::SECTOR, 0);
    let sectors = data.len() / loads::SECTOR;
    with(&data, &[(12, 4, sectors), (56, 4, sectors - 2), (60, 4, 2049), (64, 4, 1)])
}

/// 25.3: whatever is wrong with the head, it is refused, and for that reason.
#[test]
fn each_fault_of_the_head_is_named() {
    let good = full_file();
    let check = |b: &[u8], buffer: usize, file: usize| said(unsafe { core_loads_check_head(b.as_ptr(), buffer as u32, file as u32) });
    let n = good.len();
    let (head, sectors, pictures, records) = (word(&good, 8), word(&good, 12), half(&good, 16), half(&good, 20));
    let (pics, recs, locs) = (half(&good, 40), half(&good, 42), half(&good, 44));
    let film = word(&good, 56);
    assert_eq!((check(&good, n, n), check(&good, head, n)), (String::new(), String::new()));
    assert_eq!((pictures, half(&good, 18), records, half(&good, 22)), (2, 3, 5, 2));
    for (align, y) in [(1, 0), (4, 0), (2, 448 - half(&good, 30))] {
        assert_eq!(check(&with(&good, &[(36, 1, align), (26, 2, y), (32, 4, 0x80ff_ffff)]), n, n), "", "{align}");
    }
    assert_eq!(check(&with(&good, &[(56, 4, 0), (60, 4, 0), (64, 4, 0), (48, 4, 0), (52, 4, 0)]), n, n), "", "neither mark nor film");
    assert_eq!(said(unsafe { core_loads_check_head(std::ptr::null(), 2048, 2048) }), "truncated head");
    for (buffer, file, why) in [(79, n, "truncated head"), (n, 79, "truncated head"), (head - 1, n, "head size out of range"), (n, head - 1, "head size out of range"), (n, n - 1, "file shorter than header says")] {
        assert_eq!(check(&good, buffer, file), why, "{buffer} of {file}");
    }
    let bad: &[(&str, &[(usize, usize, usize)])] = &[
        ("bad magic", &[(0, 1, 77)]),
        ("unknown version", &[(4, 4, 3)]),
        ("head size out of range", &[(8, 4, 79)]),
        ("head size out of range", &[(8, 4, 2049)]),
        ("file shorter than header says", &[(12, 4, 0)]),
        ("file shorter than header says", &[(12, 4, sectors + 1)]),
        ("file shorter than header says", &[(12, 4, 0x20_0000)]), // 2 to the 32nd in bytes
        ("bad table counts", &[(16, 2, 0)]),
        ("bad table counts", &[(16, 2, 256)]),
        ("bad table counts", &[(20, 2, 0), (18, 2, 0)]),
        ("bad table counts", &[(18, 2, records + 1)]),
        ("bad tip box", &[(39, 1, 1)]),
        ("bad tip box", &[(37, 1, 2)]),
        ("bad tip box", &[(38, 1, 0)]),
        ("bad tip box", &[(28, 2, 0)]),
        ("bad tip box", &[(30, 2, 0)]),
        ("bad tip box", &[(24, 2, 641 - half(&good, 28))]),
        ("bad tip box", &[(26, 2, 449 - half(&good, 30))]),
        ("bad tip box", &[(35, 1, 0x81)]),
        ("bad tip align", &[(36, 1, 0)]),
        ("bad tip align", &[(36, 1, 3)]),
        ("non-zero reserved field", &[(46, 2, 1)]),
        ("non-zero reserved field", &[(68, 4, 1)]),
        ("non-zero reserved field", &[(72, 4, 1)]),
        ("non-zero reserved field", &[(76, 4, 1)]),
        ("bad table offsets", &[(40, 2, pics + 2)]),
        ("bad table offsets", &[(42, 2, recs + 1)]),
        ("bad table offsets", &[(44, 2, locs + 2)]),
        ("bad table offsets", &[(40, 2, pics - 4)]),
        ("bad table offsets", &[(42, 2, recs - 2)]),
        ("bad table offsets", &[(44, 2, locs - 4)]),
        ("bad table offsets", &[(22, 2, 3)]),
        ("bad picture entry", &[(pics, 4, 0)]),
        ("bad picture entry", &[(pics + 4, 4, 31)]),
        ("bad picture entry", &[(pics, 4, sectors)]),
        ("bad picture entry", &[(pics + 4, 4, 0xffff_ffff)]),
        ("bad emblem fields", &[(48, 4, 0)]),
        ("bad emblem fields", &[(52, 4, 0)]),
        ("bad emblem span", &[(52, 4, 15)]),
        ("bad emblem span", &[(48, 4, sectors)]),
        ("overlapping blocks", &[(pics + 8, 4, word(&good, pics))]),
        ("overlapping blocks", &[(48, 4, word(&good, pics + 8))]),
        ("bad film tail fields", &[(56, 4, 0)]),
        ("bad film tail fields", &[(60, 4, 0)]),
        ("bad film tail fields", &[(64, 4, 0)]),
        ("bad film tail fields", &[(64, 4, 3)]),
        ("film tail out of range", &[(60, 4, 4097)]),
        ("film tail out of range", &[(56, 4, film - 1)]),
        ("record picture out of range", &[(recs + 2 * (records - 1), 1, pictures)]),
        ("bad location entry", &[(locs + 11, 1, 1)]),
        ("bad location entry", &[(locs + 12 + 10, 1, 2)]),
        ("bad location entry", &[(locs + 4, 2, 1)]),
        ("bad location entry", &[(locs + 6, 2, 1)]),
        ("bad location entry", &[(locs + 8, 2, 2)]),
        ("bad location entry", &[(locs + 8, 2, records)]),
    ];
    for (why, edits) in bad {
        assert_eq!(check(&with(&good, edits), n, n), *why, "{edits:?}");
    }
}

/// 25.3: the same for a picture with its tips.
#[test]
fn each_fault_of_a_picture_is_named() {
    let file = full_file();
    let pics = half(&file, 40);
    let bytes = word(&file, pics + 4);
    let good = &file[word(&file, pics) * loads::SECTOR..][..bytes];
    let check = |head: &[u8], b: &[u8]| said(unsafe { core_loads_block(head.as_ptr(), b.as_ptr(), b.len() as u32, 0) });
    assert_eq!((check(&file, good), half(good, 4)), (String::new(), 3));
    for (head, block, picture) in [(std::ptr::null(), good.as_ptr(), 0), (file.as_ptr(), std::ptr::null(), 0), (file.as_ptr(), good.as_ptr(), 2)] {
        assert_eq!(said(unsafe { core_loads_block(head, block, bytes as u32, picture) }), "bad picture index");
    }
    assert_eq!(check(&file, &good[..bytes - 1]), "block truncated");
    assert_eq!(check(&with(&file, &[(pics + 4, 4, 31)]), good), "block truncated");
    assert_eq!(check(&with(&file, &[(half(&file, 42) + 1, 1, 3)]), good), "record tip out of range");
    assert_eq!(check(&file, &with(good, &[(bytes - 1, 1, 255)])), "block CRC mismatch");
    let (tips, palette, pixels) = (word(good, 12), word(good, 16), word(good, 20));
    let bad: &[(&str, &[(usize, usize, usize)])] = &[
        ("bad block header", &[(0, 1, 77)]),
        ("bad block header", &[(10, 2, 1)]),
        ("bad block header", &[(24, 4, bytes + 1)]),
        ("bad block size", &[(4, 2, 0)]),
        ("bad block size", &[(6, 2, 256)]),
        ("bad block size", &[(8, 2, 512)]),
        ("bad block offsets", &[(12, 4, tips + 1)]),
        ("bad block offsets", &[(16, 4, palette + 4)]),
        ("bad block offsets", &[(20, 4, pixels + 4)]),
        ("bad block offsets", &[(16, 4, 16)]),
        ("bad block offsets", &[(16, 4, palette + 16)]),
        ("bad block offsets", &[(20, 4, pixels + 16)]),
        ("bad tip entry", &[(32 + 8, 2, 0)]),
        ("bad tip entry", &[(32 + 4, 4, palette - tips), (palette, 1, 0)]),
        ("bad tip entry", &[(32 + 4, 4, 0xffff_ffff)]),
        ("bad tip entry", &[(32 + 8, 2, half(good, 32 + 8) - 1)]),
        ("bad tip entry", &[(32 + 10, 2, 0)]),
        ("bad tip entry", &[(32 + 10, 2, usize::from(file[38]) + 1)]),
    ];
    for (why, edits) in bad {
        assert_eq!(check(&file, &summed(with(good, edits), 28)), *why, "{edits:?}");
    }
}

/// 25.3: and for the mark that turns, in both its kinds.
#[test]
fn each_fault_of_the_mark_is_named() {
    let check = |b: &[u8]| said(unsafe { core_loads_emblem(b.as_ptr(), b.len() as u32) });
    assert_eq!(said(unsafe { core_loads_emblem(std::ptr::null(), 64) }), "bad emblem header");
    let file = full_file();
    let layered = &file[word(&file, 48) * loads::SECTOR..][..word(&file, 52)];
    let mut plain = b"LEMB".to_vec();
    plain.resize(16 + 64 * 32 / 2, 0x21);
    let plain = summed(with(&plain, &[(4, 2, 64), (6, 2, 32), (8, 4, 16 + 64 * 32 / 2)]), 12);
    assert_eq!((check(layered), check(&plain), check(&plain[..15])), (String::new(), String::new(), "bad emblem header".into()));
    assert_eq!(check(&with(&plain, &[(20, 1, 0)])), "bad emblem CRC or length");
    let (n, table, pieces) = (layered.len(), 16, 16 + 2 * 8);
    let texture = word(layered, table + 4);
    type Bad<'a> = (&'a str, &'a [(usize, usize, usize)]);
    let of_plain: &[Bad] = &[
        ("bad emblem CRC or length", &[(8, 4, plain.len() - 1)]),
        ("unknown emblem magic", &[(3, 1, 77)]),
        ("bad emblem size", &[(4, 2, 8), (6, 2, 256)]),
        ("bad emblem size", &[(4, 2, 512)]),
        ("bad emblem size", &[(6, 2, 8), (4, 2, 256)]),
        ("bad emblem size", &[(6, 2, 512)]),
        ("bad emblem size", &[(4, 2, 48)]),
        ("bad emblem size", &[(6, 2, 48)]),
        ("bad emblem length", &[(4, 2, 32)]),
    ];
    let of_layered: &[Bad] = &[
        ("bad LEM2 header", &[(4, 1, 0)]),
        ("bad LEM2 header", &[(4, 1, 5)]),
        ("bad LEM2 header", &[(5, 1, 0)]),
        ("bad LEM2 header", &[(5, 1, 9)]),
        ("bad LEM2 header", &[(6, 2, 99)]),
        ("bad LEM2 header", &[(6, 2, 60_001)]),
        ("bad LEM2 texture", &[(table, 2, 8)]),
        ("bad LEM2 texture", &[(table, 2, 512)]),
        ("bad LEM2 texture", &[(table + 2, 2, 8)]),
        ("bad LEM2 texture", &[(table + 2, 2, 512)]),
        ("bad LEM2 texture", &[(table, 2, 24)]),
        ("bad LEM2 texture", &[(table + 2, 2, 24)]),
        ("bad LEM2 texture", &[(table + 4, 4, texture + 2)]),
        ("bad LEM2 texture", &[(table + 4, 4, texture - 4)]),
        ("LEM2 texture out of bounds", &[(table + 8 + 4, 4, n - 252)]),
        ("bad LEM2 piece", &[(pieces, 1, 2)]),
        ("bad LEM2 piece", &[(pieces + 1, 1, 9)]),
        ("bad LEM2 piece", &[(pieces + 1, 1, 247)]), // 9 the other way round
        ("bad LEM2 piece", &[(pieces + 12, 2, 0)]),
        ("bad LEM2 piece", &[(pieces + 16 + 14, 2, 0)]),
    ];
    for (good, bad) in [(&plain[..], of_plain), (layered, of_layered)] {
        for (why, edits) in bad {
            assert_eq!(check(&summed(with(good, edits), 12)), *why, "{edits:?}");
        }
    }
    assert_eq!(check(&summed(with(&layered[..60], &[(8, 4, 60)]), 12)), "LEM2 table truncated");
}

/// 25.5, with every kind of list: pages for everybody or none, several of one place, the same page named twice, and places that have none.
#[test]
fn the_page_is_the_converters_whatever_the_lists_hold() {
    let good = full_file();
    let (recs, locs) = (half(&good, 42), half(&good, 44));
    let mut seed = 0x2505u64;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 40) as usize % n
    };
    let (mut turned, mut nothing, mut chosen) = (0, 0, 0);
    for _ in 0..400 {
        let (records, places) = (1 + below(5), below(7));
        let general = below(records + 1);
        let mut b = with(&good, &[(18, 2, general), (20, 2, records), (22, 2, if general < records { places } else { 0 }), (8, 4, locs + places * 12)]);
        for i in 0..places {
            let grid = below(2);
            let (x, y) = if grid == 1 { (below(9), below(9)) } else { (0, 0) };
            b = with(&b, &[(locs + i * 12, 4, 70 + below(3)), (locs + i * 12 + 4, 2, x), (locs + i * 12 + 6, 2, y), (locs + i * 12 + 8, 2, general + below((records - general).max(1))), (locs + i * 12 + 10, 1, grid)]);
        }
        assert!(recs + 2 * records <= locs);
        let file = &b[..];
        assert_eq!(said(unsafe { core_loads_check_head(file.as_ptr(), file.len() as u32, file.len() as u32) }), "");
        let head = loads::check_head(file).unwrap();
        let (mut ours, mut theirs, mut last) = (LoadsSelector::default(), Selector::default(), None);
        for _ in 0..12 {
            let (inside, world, x, y) = (below(4), below(4), below(9) as i32, below(9) as i32);
            let id = |n: usize| if n == 0 { 0 } else { 69 + n as u32 };
            let to = Destination { interior: (inside != 0).then_some(id(inside)), exterior: (world != 0).then_some((id(world), x, y)) };
            let page = unsafe { core_loads_choose(&mut ours, file.as_ptr(), file.len() as u32, id(inside), id(world), x, y) };
            assert_eq!(page, theirs.choose(&head, to).map_or(-1, |r| r as i32));
            if page < 0 {
                nothing += 1;
                continue;
            }
            let own = |l: usize| {
                let at = locs + l * 12;
                let (of, near) = (word(file, at) as u32, (half(file, at + 4) as i32 - x).abs() <= 2 && (half(file, at + 6) as i32 - y).abs() <= 2);
                (if file[at + 10] == 0 { of == id(inside) || of == id(world) } else { of == id(world) && near }).then(|| half(file, at + 8) as i32)
            };
            let may: std::collections::BTreeSet<i32> = (0..general as i32).chain((0..half(file, 22)).filter_map(own)).collect();
            assert!(may.contains(&page), "{page} is not for here");
            assert!(Some(page) != last || may.len() == 1, "{page} twice, though there are {may:?}");
            turned += usize::from(may.len() > 1);
            chosen += 1;
            last = Some(page);
        }
    }
    println!("{chosen} pages, {turned} of them out of several, {nothing} times none");
    assert!(turned > 1000 && nothing > 100);
    let mut sel = LoadsSelector::default();
    assert_eq!(unsafe { core_loads_choose(&mut sel, good.as_ptr(), good.len() as u32, 77, 0, 0, 0) }, 3, "a place's own page comes first");
}

/// However little room there is for it, the chain stays inside and has an end; what does not fit is left out, the mark and the end of the text first.
#[test]
fn the_chain_keeps_to_its_room() {
    let file = full_file();
    let style = roomtool::style::ours().write().unwrap();
    let tip = std::ffi::CString::new("Clay remembers\x07 every hand. ".repeat(8)).unwrap();
    let mut drawn = std::collections::BTreeSet::new();
    for room in (0..3000).step_by(4) {
        for layered in [false, true] {
            const FREE: u32 = 0xdead_beef;
            let mut buf = vec![FREE; 3100];
            let (out, most, head, style, tip) = (buf.as_mut_ptr(), room as u32, file.as_ptr(), style.as_ptr(), tip.as_ptr());
            let words = unsafe { if layered { core_loads_chain_layered(out, most, head, style, tip, 0.5) } else { core_loads_chain(out, most, head, style, tip, 3, 0.5) } } as usize;
            assert!(words <= room && buf[room..].iter().all(|w| *w == FREE), "{words} of {room}");
            assert_eq!(words == 0, room < 128);
            if words > 0 {
                check_dma_vif_gif(&buf[..words]);
            }
            drawn.insert((words, layered));
        }
    }
    assert!(drawn.len() > 100, "{}", drawn.len());
}

/// 25.4: where the text and its band stand, for a box anywhere on the screen, also at its edges.
#[test]
fn the_text_stands_in_its_box() {
    let file = full_file();
    let style = roomtool::style::ours().write().unwrap();
    let mut buf = vec![0u32; 4096];
    let mut draw = |edits: &[(usize, usize, usize)], tip: Option<&str>| {
        let tip = tip.map(|t| std::ffi::CString::new(t).unwrap());
        let file = with(&file, edits);
        let words = unsafe { core_loads_chain(buf.as_mut_ptr(), 4096, file.as_ptr(), style.as_ptr(), tip.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()), 0, 0.0) } as usize;
        check_dma_vif_gif(&buf[..words]);
        tip_band_and_glyph_bounds(&buf[..words])
    };
    let at = |align, x| [(36, 1, align), (24, 2, x), (28, 2, 320)];
    let [left, middle, right] = [1, 2, 4].map(|align| draw(&at(align, 160), Some("Clay")).1.unwrap());
    // 512 dots across show the 640 of a page.
    assert!((left.0 - 128).abs() <= 2 && (right.2 - 384).abs() <= 2, "{left:?} {right:?}");
    assert!((middle.0 + middle.2 - left.0 - right.2).abs() <= 2 && middle.0 > left.0 && middle.0 < right.0, "{middle:?}");
    // The band goes 16 beyond the box, but never off the screen.
    assert_eq!(draw(&[(24, 2, 0), (28, 2, 640), (26, 2, 0)], Some("Clay")).0.map(|b| (b.0, b.1, b.2)), Some((0, 0, 512)));
    assert_eq!(draw(&[(26, 2, 440), (30, 2, 8)], Some("Clay")).0.map(|b| b.3), Some(448));
    // Nothing is said: no band. More than may be shown: the first lines.
    assert_eq!((draw(&[], None), draw(&[], Some(""))), ((None, None), (None, None)));
    let long = "Clay remembers every hand. ".repeat(12);
    let [one, two] = [1, 2].map(|lines| draw(&[(38, 1, lines)], Some(&long)));
    assert!(one.0.unwrap().3 < two.0.unwrap().3 && one.1.unwrap().3 < two.1.unwrap().3);
    assert!(draw(&[(38, 1, 255), (26, 2, 0)], Some(&long.repeat(3))).1.is_some());
}

#[test]
fn loads_edge_guards_for_head_choose_run_and_chain() {
    let good = full_file();
    let n = good.len();
    let check = |b: &[u8]| said(unsafe { core_loads_check_head(b.as_ptr(), b.len() as u32, b.len() as u32) });
    // Unsorted picture entries hit insertion-sort shift loop in sort_ranges (loads.cpp:71).
    let pics = half(&good, 40);
    let mut swapped = good.clone();
    swapped[pics..pics + 8].copy_from_slice(&good[pics + 8..pics + 16]);
    swapped[pics + 8..pics + 16].copy_from_slice(&good[pics..pics + 8]);
    assert_eq!(check(&swapped), "");
    // v2 map tail mismatch (one zero, one non-zero) and map_bytes > 24576 with enough file sectors.
    let mut v2 = with(&good, &[(4, 4, 2)]);
    assert_eq!(check(&with(&v2, &[(72, 4, 1), (76, 4, 0)])), "bad map tail fields");
    assert_eq!(check(&with(&v2, &[(72, 4, 0), (76, 4, 64)])), "bad map tail fields");
    let map_sec = word(&v2, 12);
    v2.resize(v2.len() + 14 * loads::SECTOR, 0);
    let new_secs = v2.len() / loads::SECTOR;
    assert_eq!(check(&with(&v2, &[(12, 4, new_secs), (72, 4, map_sec), (76, 4, 24577)])), "map tail out of range");

    // Unmasked CRC matches standard empty CRC.
    assert_eq!(unsafe { core_loads_crc32_unmasked(good.as_ptr(), 0) }, 0);
    assert_ne!(unsafe { core_loads_crc32_unmasked(good.as_ptr(), n as u32) }, 0);

    // loads_choose direct edge guards: null head, rec_count==0, unknown loc.kind, >256 matching locs, secondary equals last_rec.
    let mut sel = LoadsSelector::default();
    assert_eq!(unsafe { core_loads_choose_raw(&mut sel, std::ptr::null(), 1, 0, 0, 0) }, -1);
    let empty = with(&good, &[(20, 2, 0)]);
    assert_eq!(unsafe { core_loads_choose_raw(&mut sel, empty.as_ptr(), 1, 0, 0, 0) }, -1);

    let mut raw = vec![0u8; 256 + 257 * 12];
    raw[..80].copy_from_slice(&good[..80]);
    raw[18..20].copy_from_slice(&1u16.to_le_bytes()); // generic_count = 1 (rec 0)
    raw[20..22].copy_from_slice(&2u16.to_le_bytes()); // rec_count = 2
    raw[22..24].copy_from_slice(&257u16.to_le_bytes()); // loc_count = 257
    raw[44..46].copy_from_slice(&256u16.to_le_bytes()); // loc_off = 256
    for i in 0..257usize {
        let at = 256 + i * 12;
        raw[at..at + 4].copy_from_slice(&77u32.to_le_bytes());
        raw[at + 8..at + 10].copy_from_slice(&0u16.to_le_bytes()); // overlaps generic rec 0
        raw[at + 10] = 0; // direct
    }
    raw[256 + 10] = 2; // unknown loc kind (hits loc_matches return false)
    let mut sel2 = LoadsSelector { counter: 0, last_rec: 0, has_last: 1, pad: 0 };
    assert_eq!(unsafe { core_loads_choose_raw(&mut sel2, raw.as_ptr(), 77, 0, 0, 0) }, 0);

    // Null hooks & post-finish tick guard in loads_run; null/degenerate args & clipping in loads_chain_build.
    assert!(unsafe { core_loads_run_null_guards() });
    let style = roomtool::style::ours().write().unwrap();
    let mut buf = vec![0u32; 4096];
    assert!(unsafe { core_loads_chain_edge_guards(buf.as_mut_ptr(), buf.len() as u32, good.as_ptr(), style.as_ptr()) });
}
