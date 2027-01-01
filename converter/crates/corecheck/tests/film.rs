//! Tests of runtime/core/film.{h,cpp} against a simulated disc (`Reads`), matching format/film.md and proofs/tla/Film.tla.

use corecheck as _; // links runtime/core + shim_film.cpp
use std::ffi::{c_char, CStr};
use std::ptr;

const SECTOR: usize = 2048;
const HEAD_BYTES: usize = 64;
const FILM_PLAYING: u8 = 0;
const FILM_DRAINING: u8 = 1;
const FILM_DONE: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct FilmHeader {
    magic: [u8; 4],
    version: u32,
    kind: u32,
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
    frames: u32,
    sample_rate: u32,
    channels: u32,
    chunk_count: u32,
    max_chunk_bytes: u32,
    total_bytes: u32,
    duration_ms: u32,
    header_crc32: u32,
    words_sector: u32,
    words_bytes: u32,
    word_count: u32,
    words_crc32: u32,
    reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Read {
    sector: u32,
    sectors: u32,
    to: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct FilmStatus {
    state: u8,
    active_read_slot: u8,
    active_dec_slot: u8,
    skipped: u8,
    read_failed: u8,
    bad_data: u8,
    memory_free: u8,
    pad: u8,
    hint_left: f32,
    audio_seconds: f32,
    video_seconds: f32,
    dropped_frames: u32,
    shown_frames: u32,
    next_read: u32,
    next_decode: u32,
    next_sector: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct FilmChunkOut {
    chunk_index: u32,
    pts_ms: u32,
    duration_ms: u32,
    video_frames: u32,
    audio_left_bytes: u32,
    audio_right_bytes: u32,
    video_bytes: u32,
    chunk_bytes: u32,
    audio_left: *const u8,
    audio_right: *const u8,
    video: *const u8,
}

impl Default for FilmChunkOut {
    fn default() -> Self {
        Self {
            chunk_index: 0,
            pts_ms: 0,
            duration_ms: 0,
            video_frames: 0,
            audio_left_bytes: 0,
            audio_right_bytes: 0,
            video_bytes: 0,
            chunk_bytes: 0,
            audio_left: ptr::null(),
            audio_right: ptr::null(),
            video: ptr::null(),
        }
    }
}

enum FilmHarness {}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FilmAudioChan {
    len: u32,
    sent: u32,
    heard: u32,
    begun: bool,
    stopped: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FilmAudioPlan {
    upload_ch: u32,
    upload_bytes: u32,
    act: [u8; 2],
    hold: [bool; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct FilmEsBuf {
    buf: *mut u8,
    cap: u32,
    pos: u32,
    end: u32,
    compacts: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Line {
    start: u32,
    length: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct FilmWordShown {
    text: *const c_char,
    from_ms: u32,
    to_ms: u32,
    part_from_ms: u32,
    part_to_ms: u32,
    part: u32,
    parts: u32,
    line_count: u32,
    lines: [Line; 2],
}

impl Default for FilmWordShown {
    fn default() -> Self {
        Self { text: ptr::null(), from_ms: 0, to_ms: 0, part_from_ms: 0, part_to_ms: 0, part: 0, parts: 0, line_count: 0, lines: [Line::default(); 2] }
    }
}

extern "C" {
    fn core_film_idec_skip_bits() -> u32;
    fn core_film_word_rot_sum(data: *const u8, bytes: u32) -> u32;
    fn core_film_es_append(e: *mut FilmEsBuf, src: *const u8, n: u32) -> bool;
    fn core_film_es_consume(e: *mut FilmEsBuf, n: u32);
    fn core_film_slice_qsc(slice: *const u8, slice_len: u32) -> u32;
    fn core_film_check_header(sector0: *const u8, size: u32, film_bytes: u32, out: *mut FilmHeader) -> *const c_char;
    fn core_film_check_words(data: *const u8, bytes: u32, word_count: u32, duration_ms: u32) -> *const c_char;
    fn core_film_set_words(h: *mut FilmHarness, data: *const u8, bytes: u32);
    fn core_film_words_at_ms(data: *const u8, word_count: u32, duration_ms: u32, now_ms: u32, style: *const u8, out: *mut FilmWordShown) -> bool;
    fn core_film_words_now(h: *const FilmHarness, style: *const u8, out: *mut FilmWordShown) -> bool;
    fn core_film_word_line_width(style: *const u8, text: *const c_char, len: u32) -> i32;
    fn core_film_check_chunk(data: *const u8, size: u32, expected_index: u32, max_chunk_bytes: u32, out: *mut FilmChunkOut) -> *const c_char;
    fn core_film_new(head: *const FilmHeader, base_sector: u32, slot0: *mut u8, slot1: *mut u8) -> *mut FilmHarness;
    fn core_film_free(h: *mut FilmHarness);
    fn core_film_input(h: *mut FilmHarness, any_pressed: bool, confirm_pressed: bool, dt: f32);
    fn core_film_step_io(h: *mut FilmHarness, allow_new_read: bool) -> bool;
    fn core_film_reads_next(h: *mut FilmHarness, piece: *mut Read) -> bool;
    fn core_film_reads_ended(h: *mut FilmHarness, good: bool);
    fn core_film_decode_begin(h: *mut FilmHarness, out: *mut FilmChunkOut) -> bool;
    fn core_film_decode_end(h: *mut FilmHarness);
    fn core_film_leave(h: *mut FilmHarness);
    fn core_film_timing(h: *mut FilmHarness, frame_pts_s: f32, now_s: f32) -> u8;
    fn core_film_should_show(h: *mut FilmHarness, frame_pts_s: f32) -> bool;
    fn core_film_audio_advance(h: *mut FilmHarness, audio_s: f32);
    fn core_film_audio_plan(ch: *const FilmAudioChan, next_ch: i32, stream_part: u32, stream_ring: u32, eof: bool, abort: bool) -> FilmAudioPlan;
    fn core_film_audio_commit(ch: *mut FilmAudioChan, plan: *const FilmAudioPlan);
    fn core_film_status(h: *const FilmHarness, out: *mut FilmStatus);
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

fn word_rot_sum(data: &[u8]) -> u32 {
    let mut s = 0u32;
    let (chunks, rem) = data.as_chunks::<4>();
    for &c in chunks {
        s = s.wrapping_add(u32::from_le_bytes(c)).rotate_left(1);
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        s = s.wrapping_add(u32::from_le_bytes(tail)).rotate_left(1);
    }
    s
}

fn put_u32(dst: &mut [u8], off: usize, v: u32) {
    dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn make_chunk(index: u32, pts_ms: u32, dur_ms: u32, frames: u32, al: &[u8], ar: &[u8], video: &[u8]) -> Vec<u8> {
    let payload_len = al.len() + ar.len() + video.len();
    let padded = (HEAD_BYTES + payload_len).next_multiple_of(SECTOR);
    let mut buf = vec![0u8; padded];
    buf[0..4].copy_from_slice(b"FCHK");
    put_u32(&mut buf, 4, index);
    put_u32(&mut buf, 8, pts_ms);
    put_u32(&mut buf, 12, dur_ms);
    put_u32(&mut buf, 16, frames);
    put_u32(&mut buf, 20, al.len() as u32);
    put_u32(&mut buf, 24, ar.len() as u32);
    put_u32(&mut buf, 28, video.len() as u32);
    put_u32(&mut buf, 32, padded as u32);
    let mut off = HEAD_BYTES;
    buf[off..off + al.len()].copy_from_slice(al);
    off += al.len();
    buf[off..off + ar.len()].copy_from_slice(ar);
    off += ar.len();
    buf[off..off + video.len()].copy_from_slice(video);
    let sum = word_rot_sum(&buf[HEAD_BYTES..HEAD_BYTES + payload_len]);
    put_u32(&mut buf, 36, sum);
    buf
}

fn seal_header(mut s0: [u8; SECTOR]) -> [u8; SECTOR] {
    s0[56..60].fill(0);
    let hcrc = crc32(&s0);
    put_u32(&mut s0, 56, hcrc);
    s0
}

fn make_header_sector(kind: u32, width: u32, height: u32, chunks: &[Vec<u8>]) -> [u8; SECTOR] {
    let max_chunk = chunks.iter().map(Vec::len).max().unwrap_or(0) as u32;
    let total = SECTOR as u32 + chunks.iter().map(|c| c.len() as u32).sum::<u32>();
    let mut s0 = [0u8; SECTOR];
    s0[0..4].copy_from_slice(b"FILM");
    put_u32(&mut s0, 4, 3);
    put_u32(&mut s0, 8, kind);
    put_u32(&mut s0, 12, width);
    put_u32(&mut s0, 16, height);
    put_u32(&mut s0, 20, 30);
    put_u32(&mut s0, 24, 1);
    put_u32(&mut s0, 28, chunks.len() as u32 * 15);
    put_u32(&mut s0, 32, 24_000);
    put_u32(&mut s0, 36, 2);
    put_u32(&mut s0, 40, chunks.len() as u32);
    put_u32(&mut s0, 44, max_chunk);
    put_u32(&mut s0, 48, total);
    put_u32(&mut s0, 52, chunks.len() as u32 * 500);
    seal_header(s0)
}

fn make_film(kind: u32, sizes: &[usize]) -> (FilmHeader, Vec<u8>) {
    let (w, h) = (640, 336);
    let mut chunks = Vec::new();
    for (i, &vid_len) in sizes.iter().enumerate() {
        let al = vec![0x10 + i as u8; 16];
        let ar = vec![0x20 + i as u8; 16];
        let video: Vec<u8> = (0..vid_len).map(|k| ((k + i * 13) & 255) as u8).collect();
        chunks.push(make_chunk(i as u32, i as u32 * 500, 500, 15, &al, &ar, &video));
    }
    let s0 = make_header_sector(kind, w, h, &chunks);
    let mut head = FilmHeader::default();
    let total = (SECTOR + chunks.iter().map(Vec::len).sum::<usize>()) as u32;
    let err = unsafe { core_film_check_header(s0.as_ptr(), s0.len() as u32, total, &mut head) };
    assert!(err.is_null(), "{}", unsafe { CStr::from_ptr(err) }.to_string_lossy());
    let mut disc = s0.to_vec();
    for c in chunks {
        disc.extend(c);
    }
    (head, disc)
}

fn status(h: *mut FilmHarness) -> FilmStatus {
    let mut s = FilmStatus::default();
    unsafe { core_film_status(h, &mut s) };
    s
}

fn fulfill(disc: &[u8], base_sector: u32, piece: Read) {
    let off = (piece.sector - base_sector) as usize * SECTOR;
    let len = piece.sectors as usize * SECTOR;
    unsafe { ptr::copy_nonoverlapping(disc[off..off + len].as_ptr(), piece.to, len) };
}

fn check_hdr(buf: &[u8], film_bytes: u32) -> bool {
    unsafe { core_film_check_header(buf.as_ptr(), buf.len() as u32, film_bytes, ptr::null_mut()).is_null() }
}

fn check_chk(buf: &[u8], idx: u32, max_chunk: u32) -> bool {
    unsafe { core_film_check_chunk(buf.as_ptr(), buf.len() as u32, idx, max_chunk, ptr::null_mut()).is_null() }
}

#[test]
fn valid_header_and_chunks_pass_and_corruption_is_refused() {
    let (h1, disc1) = make_film(1, &[500, 3000]);
    assert_eq!(h1.kind, 1);

    let s0 = &disc1[0..SECTOR];
    assert!(check_hdr(s0, h1.total_bytes));
    assert!(check_hdr(s0, 0));
    assert!(!check_hdr(&s0[0..SECTOR - 1], h1.total_bytes));
    assert!(!check_hdr(s0, h1.total_bytes - 1));

    // Mutate each validated header field and confirm refusal (including retired kind = 2).
    let resign = |mut b: Vec<u8>| {
        b[56..60].fill(0);
        let c = crc32(&b[..SECTOR]);
        put_u32(&mut b, 56, c);
        b
    };
    let bad_headers: &[(usize, u32)] = &[
        (0, u32::from_le_bytes(*b"XILM")),
        (4, 1),
        (4, 2),
        (4, 4),
        (8, 0),
        (8, 2),
        (8, 3),
        (12, 0),
        (12, 656),
        (12, 641),
        (16, 0),
        (16, 528),
        (16, 335),
        (20, 0),
        (24, 0),
        (28, 0),
        (32, 0),
        (32, 48_000),
        (36, 1),
        (36, 3),
        (40, 0),
        (44, 1000),
        (44, 4097),
        (48, 2048),
        (48, h1.total_bytes + 1),
        (60, 1),
        (64, 1),
        (68, 1),
        (68, 65),
        (72, 1),
        (76, 1),
    ];
    for &(off, val) in bad_headers {
        let mut bad = s0.to_vec();
        put_u32(&mut bad, off, val);
        assert!(!check_hdr(&resign(bad), h1.total_bytes), "accepted bad header {off}={val}");
    }
    let mut bad_crc = s0.to_vec();
    bad_crc[10] ^= 1;
    assert!(!check_hdr(&bad_crc, h1.total_bytes));

    // Chunk checks.
    let c0 = &disc1[SECTOR..SECTOR * 2];
    let c1 = &disc1[SECTOR * 2..SECTOR * 4];
    assert!(check_chk(c0, 0, h1.max_chunk_bytes));
    assert!(check_chk(c1, 1, h1.max_chunk_bytes));
    assert!(!check_chk(c0, 1, h1.max_chunk_bytes), "out-of-order accepted");
    assert!(!check_chk(&c0[0..63], 0, h1.max_chunk_bytes), "short chunk accepted");
    assert!(!check_chk(c0, 0, 1024), "oversized chunk accepted");
    assert!(!check_chk(&c1[0..SECTOR], 1, h1.max_chunk_bytes), "truncated chunk accepted");

    let mut bad = c0.to_vec();
    bad[0] = b'X';
    assert!(!check_chk(&bad, 0, h1.max_chunk_bytes));
    let mut bad = c0.to_vec();
    bad[HEAD_BYTES] ^= 0x80;
    assert!(!check_chk(&bad, 0, h1.max_chunk_bytes), "bad crc accepted");
    let mut bad = c0.to_vec();
    put_u32(&mut bad, 20, 15); // unaligned audio_left
    let s = word_rot_sum(&bad[HEAD_BYTES..HEAD_BYTES + 15 + 16 + 500]);
    put_u32(&mut bad, 36, s);
    assert!(!check_chk(&bad, 0, h1.max_chunk_bytes), "unaligned audio accepted");
    let mut bad = c0.to_vec();
    put_u32(&mut bad, 28, SECTOR as u32); // payload exceeds chunk_bytes
    assert!(!check_chk(&bad, 0, h1.max_chunk_bytes), "overflow payload accepted");
    let mut bad = c0.to_vec();
    put_u32(&mut bad, 32, (SECTOR + 16) as u32); // unaligned chunk_bytes
    assert!(!check_chk(&bad, 0, h1.max_chunk_bytes), "unaligned chunk_bytes accepted");
}

#[test]
fn reads_drain_waits_for_in_flight_piece_before_freeing_memory() {
    let base = 100;
    let (head, disc) = make_film(1, &[500, 3000, 500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };

    // Case A: skip while read is IN FLIGHT -> reads_drop returns false -> memory_free stays false until reads_ended.
    assert!(!unsafe { core_film_step_io(h, true) });
    let mut piece = Read::default();
    assert!(unsafe { core_film_reads_next(h, &mut piece) });
    assert_eq!((piece.sector, piece.sectors), (base + 1, 1));

    // Two-press skip while disc read is still in flight.
    unsafe {
        core_film_input(h, true, true, 1.0 / 30.0);
        core_film_input(h, true, true, 1.0 / 30.0);
    }
    assert!(!unsafe { core_film_step_io(h, true) }, "must NOT free memory while read is in flight");
    let st = status(h);
    assert_eq!(st.state, FILM_DRAINING);
    assert_eq!(st.skipped, 1);
    assert_eq!(st.memory_free, 0);
    assert_ne!(st.active_read_slot, 255);

    // Still waiting until drive reports completion.
    assert!(!unsafe { core_film_step_io(h, true) });
    assert_eq!(status(h).memory_free, 0);

    // In-flight piece finally lands -> safe to drain and free.
    fulfill(&disc, base, piece);
    unsafe { core_film_reads_ended(h, true) };
    assert!(unsafe { core_film_step_io(h, true) });
    let st = status(h);
    assert_eq!(st.state, FILM_DONE);
    assert_eq!(st.memory_free, 1);
    assert_eq!(st.active_read_slot, 255);
    assert!(!unsafe { core_film_reads_next(h, &mut piece) });
    unsafe { core_film_free(h) };

    // Case B: skip while read is QUEUED (drive has not taken it) -> dropped immediately.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    unsafe {
        core_film_input(h, true, false, 1.0 / 30.0);
        core_film_input(h, true, true, 1.0 / 30.0);
    }
    assert!(unsafe { core_film_step_io(h, true) });
    let st = status(h);
    assert_eq!((st.state, st.memory_free, st.skipped), (FILM_DONE, 1, 1));
    assert!(!unsafe { core_film_reads_next(h, &mut piece) });
    unsafe { core_film_free(h) };
}

#[test]
fn two_press_skip_follows_law_24_13() {
    let (head, _) = make_film(1, &[500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, 10, s0.as_mut_ptr(), s1.as_mut_ptr()) };

    // 1st press (even CROSS/START) never skips; shows hint for 3.0 s.
    unsafe { core_film_input(h, true, true, 0.0) };
    let st = status(h);
    assert_eq!((st.state, st.skipped), (FILM_PLAYING, 0));
    assert!((st.hint_left - 3.0).abs() < 1e-4);

    // Non-confirm button while hint is up does not skip.
    unsafe { core_film_input(h, true, false, 2.5) };
    assert_eq!((status(h).state, status(h).skipped), (FILM_PLAYING, 0));
    assert!((status(h).hint_left - 0.5).abs() < 1e-4);

    // After 3.0 s total hint disappears; next CROSS/START only shows hint again.
    unsafe { core_film_input(h, false, false, 0.6) };
    assert_eq!(status(h).hint_left, 0.0);
    unsafe { core_film_input(h, true, true, 0.0) };
    assert_eq!((status(h).state, status(h).skipped), (FILM_PLAYING, 0));
    assert!((status(h).hint_left - 3.0).abs() < 1e-4);

    // Confirm while hint is up skips immediately.
    unsafe { core_film_input(h, true, true, 0.1) };
    let st = status(h);
    assert_eq!((st.state, st.skipped), (FILM_DRAINING, 1));
    unsafe { core_film_free(h) };
}

#[test]
fn fifo_playback_read_error_and_corrupt_chunks_drain_cleanly() {
    let base = 50;
    let (head, disc) = make_film(1, &[500, 3000, 200]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };

    let mut seen = Vec::new();
    let mut piece = Read::default();
    for _ in 0..64 {
        let done = unsafe { core_film_step_io(h, true) };
        if unsafe { core_film_reads_next(h, &mut piece) } {
            fulfill(&disc, base, piece);
            unsafe { core_film_reads_ended(h, true) };
        }
        let mut out = FilmChunkOut::default();
        if unsafe { core_film_decode_begin(h, &mut out) } {
            seen.push((out.chunk_index, out.video_bytes, out.audio_left_bytes, out.audio_right_bytes));
            assert!(!out.audio_left.is_null() && !out.audio_right.is_null() && !out.video.is_null());
            unsafe { core_film_decode_end(h) };
        }
        if done {
            break;
        }
    }
    assert_eq!(seen, vec![(0, 500, 16, 16), (1, 3000, 16, 16), (2, 200, 16, 16)]);
    let st = status(h);
    assert_eq!((st.state, st.memory_free, st.skipped, st.read_failed, st.bad_data), (FILM_DONE, 1, 0, 0, 0));
    unsafe { core_film_free(h) };

    // Fatal read error after 5 failed tries drains cleanly.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    for _ in 0..5 {
        assert!(unsafe { core_film_reads_next(h, &mut piece) });
        unsafe { core_film_reads_ended(h, false) };
    }
    assert!(unsafe { core_film_step_io(h, true) });
    let st = status(h);
    assert_eq!((st.state, st.memory_free, st.read_failed), (FILM_DONE, 1, 1));
    unsafe { core_film_free(h) };

    // Chunk header claiming bytes beyond FILM.total_bytes is refused as bad_data.
    // total = 1 + 3 + 1 = 5 sectors; at chunk 1 (rel = 4), claiming max_chunk (3 sectors) exceeds file_sectors (5).
    let (h_bad, mut d_bad) = make_film(1, &[5000, 500]);
    put_u32(&mut d_bad, SECTOR * 4 + 32, h_bad.max_chunk_bytes);
    let mut bs0 = vec![0u8; h_bad.max_chunk_bytes as usize];
    let mut bs1 = vec![0u8; h_bad.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&h_bad, base, bs0.as_mut_ptr(), bs1.as_mut_ptr()) };
    for _ in 0..32 {
        let done = unsafe { core_film_step_io(h, true) };
        if unsafe { core_film_reads_next(h, &mut piece) } {
            fulfill(&d_bad, base, piece);
            unsafe { core_film_reads_ended(h, true) };
        }
        let mut out = FilmChunkOut::default();
        if unsafe { core_film_decode_begin(h, &mut out) } {
            unsafe { core_film_decode_end(h) };
        }
        if done {
            break;
        }
    }
    let st = status(h);
    assert_eq!((st.state, st.memory_free, st.bad_data), (FILM_DONE, 1, 1));
    unsafe { core_film_free(h) };

    // Corrupt payload CRC in chunk 1 is caught on decode_begin and drains even while chunk 2 is in flight.
    let mut bad_crc = disc.clone();
    bad_crc[SECTOR * 2 + HEAD_BYTES] ^= 0xff;
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    for _ in 0..64 {
        let done = unsafe { core_film_step_io(h, true) };
        if unsafe { core_film_reads_next(h, &mut piece) } {
            fulfill(&bad_crc, base, piece);
            unsafe { core_film_reads_ended(h, true) };
        }
        let mut out = FilmChunkOut::default();
        if unsafe { core_film_decode_begin(h, &mut out) } {
            unsafe { core_film_decode_end(h) };
        }
        if done {
            break;
        }
    }
    let st = status(h);
    assert_eq!((st.state, st.memory_free, st.bad_data, st.next_decode), (FILM_DONE, 1, 1, 1));
    unsafe { core_film_free(h) };
}

#[test]
fn audio_lead_clock_drops_frames_more_than_50ms_late() {
    let (head, _) = make_film(1, &[500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, 1, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(unsafe { core_film_should_show(h, 0.0) });
    unsafe { core_film_audio_advance(h, 0.20) };
    assert!(unsafe { core_film_should_show(h, 0.15) }, "exactly 50 ms late is still shown");
    assert!(!unsafe { core_film_should_show(h, 0.149) }, "> 50 ms late must be dropped");
    unsafe { core_film_audio_advance(h, 0.10) }; // clock never moves backwards
    assert!(!unsafe { core_film_should_show(h, 0.10) });
    assert!(unsafe { core_film_should_show(h, 0.20) });
    let st = status(h);
    assert_eq!((st.shown_frames, st.dropped_frames), (3, 2));
    assert!((st.audio_seconds - 0.20).abs() < 1e-5);
    assert!((st.video_seconds - 0.20).abs() < 1e-5);
    unsafe { core_film_free(h) };
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn bits_left(&self) -> usize {
        self.data.len() * 8 - self.bit_pos
    }

    fn peek(&self, n: usize) -> Option<u32> {
        if self.bit_pos + n > self.data.len() * 8 {
            return None;
        }
        let mut v = 0u32;
        for i in 0..n {
            let p = self.bit_pos + i;
            let b = (self.data[p >> 3] >> (7 - (p & 7))) & 1;
            v = (v << 1) | u32::from(b);
        }
        Some(v)
    }

    fn read(&mut self, n: usize) -> Option<u32> {
        let v = self.peek(n)?;
        self.bit_pos += n;
        Some(v)
    }
}

fn read_dc_diff(br: &mut BitReader<'_>, is_luma: bool) -> Result<i32, &'static str> {
    let table: &[(u16, u8, usize)] = if is_luma {
        &[
            (0b00, 2, 1),
            (0b01, 2, 2),
            (0b100, 3, 0),
            (0b101, 3, 3),
            (0b110, 3, 4),
            (0b1110, 4, 5),
            (0b11110, 5, 6),
            (0b111110, 6, 7),
            (0b1111110, 7, 8),
            (0b11111110, 8, 9),
            (0b111111110, 9, 10),
            (0b111111111, 9, 11),
        ]
    } else {
        &[
            (0b00, 2, 0),
            (0b01, 2, 1),
            (0b10, 2, 2),
            (0b110, 3, 3),
            (0b1110, 4, 4),
            (0b11110, 5, 5),
            (0b111110, 6, 6),
            (0b1111110, 7, 7),
            (0b11111110, 8, 8),
            (0b111111110, 9, 9),
            (0b1111111110, 10, 10),
            (0b1111111111, 10, 11),
        ]
    };
    let size = table
        .iter()
        .find(|&&(code, len, _)| br.peek(len as usize) == Some(u32::from(code)))
        .map(|&(_, len, sz)| {
            br.bit_pos += len as usize;
            sz
        })
        .ok_or("bad DC VLC")?;
    if size == 0 {
        return Ok(0);
    }
    let mag = br.read(size).ok_or("truncated DC magnitude")? as i32;
    let half = 1 << (size - 1);
    Ok(if mag >= half { mag } else { mag - ((1 << size) - 1) })
}

fn skip_ac_coeffs(br: &mut BitReader<'_>) -> Result<usize, &'static str> {
    // Table B.14 subset matching converter/crates/film/src/mpeg2.rs plus EOB (10) and escape (000001).
    let table: &[(u16, u8, u8)] = &[
        (0b11, 2, 0),
        (0b011, 3, 1),
        (0b0100, 4, 0),
        (0b0101, 4, 2),
        (0b00101, 5, 0),
        (0b00111, 5, 3),
        (0b00110, 5, 4),
        (0b000110, 6, 1),
        (0b000111, 6, 5),
        (0b000101, 6, 6),
        (0b000100, 6, 7),
        (0b0000110, 7, 0),
        (0b0000100, 7, 2),
        (0b0000111, 7, 8),
        (0b0000101, 7, 9),
        (0b00100110, 8, 0),
        (0b00100001, 8, 0),
        (0b00100101, 8, 1),
        (0b00100100, 8, 3),
        (0b00100111, 8, 10),
        (0b00100011, 8, 11),
        (0b00100010, 8, 12),
        (0b00100000, 8, 13),
        (0b0000001010, 10, 0),
        (0b0000001100, 10, 1),
        (0b0000001011, 10, 2),
        (0b0000001111, 10, 4),
        (0b0000001001, 10, 5),
        (0b0000001110, 10, 14),
        (0b0000001101, 10, 15),
        (0b0000001000, 10, 16),
    ];
    let mut coeff = 1usize;
    loop {
        if br.peek(2) == Some(0b10) {
            br.bit_pos += 2;
            return Ok(coeff);
        }
        if br.peek(6) == Some(0b000001) {
            br.bit_pos += 6;
            let run = br.read(6).ok_or("truncated escape run")? as usize;
            let _level = br.read(12).ok_or("truncated escape level")?;
            coeff += run + 1;
            if coeff > 64 {
                return Err("AC escape past block end");
            }
            continue;
        }
        let matched = table.iter().find(|&&(code, len, _)| br.peek(len as usize) == Some(u32::from(code)));
        let &(_, len, run) = matched.ok_or("unknown AC VLC")?;
        br.bit_pos += len as usize;
        let _sign = br.read(1).ok_or("truncated AC sign")?;
        coeff += run as usize + 1;
        if coeff > 64 {
            return Err("AC coeff past block end");
        }
    }
}

/// Decodes one intra slice starting exactly where PCSX2's `mpeg2sliceIDEC()` begins:
/// skip `skip_bits`, then read `macroblock_type`, 6 blocks, and only then `macroblock_address_increment` for the next MB.
fn decode_slice_like_ipu(slice: &[u8], skip_bits: usize, mb_w: usize) -> Result<Vec<i32>, &'static str> {
    let mut br = BitReader { data: &slice[4..], bit_pos: 0 };
    if br.read(skip_bits).is_none() {
        return Err("slice shorter than skip_bits");
    }
    let mut dc_pred = [128i32; 3];
    let mut luma_dcs = Vec::with_capacity(mb_w);
    for mb in 0..mb_w {
        if br.read(1) != Some(1) {
            return Err("expected intra macroblock_type = 1");
        }
        for b in 0..6 {
            let comp = if b < 4 { 0 } else { b - 3 };
            let diff = read_dc_diff(&mut br, comp == 0)?;
            dc_pred[comp] += diff;
            if !(0..=255).contains(&dc_pred[comp]) {
                return Err("DC out of 8-bit range");
            }
            skip_ac_coeffs(&mut br)?;
        }
        luma_dcs.push(dc_pred[0]);
        if mb + 1 < mb_w && br.read(1) != Some(1) {
            return Err("expected macroblock_address_increment = 1");
        }
    }
    // Only byte-alignment zero padding (< 8 bits) may remain before the next start code.
    let rem = br.bits_left();
    if rem >= 8 || br.read(rem).unwrap_or(1) != 0 {
        return Err("unexpected trailing bits after last macroblock");
    }
    Ok(luma_dcs)
}

fn split_slices(frame: &[u8], mb_h: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 5 < frame.len() {
        if frame[pos] == 0 && frame[pos + 1] == 0 && frame[pos + 2] == 1 && (1..=mb_h).contains(&(frame[pos + 3] as usize)) {
            let mut end = pos + 4;
            while end + 3 < frame.len() && !(frame[end] == 0 && frame[end + 1] == 0 && frame[end + 2] == 1) {
                end += 1;
            }
            if end + 3 >= frame.len() {
                end = frame.len();
            }
            out.push(&frame[pos..end]);
            pos = end;
        } else {
            pos += 1;
        }
    }
    out
}

#[test]
fn idec_skip_bits_matches_mpeg2_slice_reader() {
    use film::mpeg2::{Mpeg2Encoder, Yuv420};
    let (w, h) = (640usize, 336usize);
    let (mb_w, mb_h) = (w / 16, h / 16);
    let skip = unsafe { core_film_idec_skip_bits() } as usize;

    // Dark picture (studio-swing black: Y = 16 -> q_dc = 16).
    let dark_rgba = vec![0u8; w * h * 4];
    let dark_yuv = Yuv420::from_rgba(&dark_rgba, w, h);
    let mut enc = Mpeg2Encoder::new(w, h, 30, 8_000_000);
    let dark_frame = enc.encode_frame(&dark_yuv);
    let dark_slices = split_slices(&dark_frame, mb_h);
    assert_eq!(dark_slices.len(), mb_h);
    for (row, slice) in dark_slices.iter().enumerate() {
        let qsc = unsafe { core_film_slice_qsc(slice.as_ptr(), slice.len() as u32) };
        assert!((1..=31).contains(&qsc), "dark row {row} bad qsc {qsc}");
        let dcs = decode_slice_like_ipu(slice, skip, mb_w).unwrap_or_else(|e| panic!("dark row {row} with skip={skip}: {e}"));
        assert_eq!(dcs.len(), mb_w);
        assert!(dcs.iter().all(|&dc| dc == 16), "dark row {row} unexpected luma DC: {dcs:?}");
    }

    // Bright picture (gradient + checkerboard to exercise non-trivial DC/AC/escape codes).
    let mut bright_rgba = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let p = (y * w + x) * 4;
            let checker = if ((x >> 3) ^ (y >> 3)) & 1 == 0 { 220u8 } else { 140u8 };
            bright_rgba[p] = ((x * 200) / w + 55).min(255) as u8;
            bright_rgba[p + 1] = checker;
            bright_rgba[p + 2] = ((y * 180) / h + 60).min(255) as u8;
        }
    }
    let bright_yuv = Yuv420::from_rgba(&bright_rgba, w, h);
    let bright_frame = enc.encode_frame(&bright_yuv);
    let bright_slices = split_slices(&bright_frame, mb_h);
    assert_eq!(bright_slices.len(), mb_h);
    for (row, slice) in bright_slices.iter().enumerate() {
        let qsc = unsafe { core_film_slice_qsc(slice.as_ptr(), slice.len() as u32) };
        assert!((1..=31).contains(&qsc), "bright row {row} bad qsc {qsc}");
        let dcs = decode_slice_like_ipu(slice, skip, mb_w).unwrap_or_else(|e| panic!("bright row {row} with skip={skip}: {e}"));
        assert_eq!(dcs.len(), mb_w);
        assert!(dcs.iter().all(|&dc| dc >= 120), "bright row {row} unexpected luma DC: {dcs:?}");
    }

    // Slice header guard refuses extra_bit_slice != 0, mba_inc != 1, qsc == 0, or short slice.
    // Byte 4 bits 7..3 = qsc, bit 2 = extra_bit_slice (0), bit 1 = first mba_inc (1), bit 0 = mb_type (1).
    let valid = [0x00, 0x00, 0x01, 0x01, (8 << 3) | 0x03, 0x80];
    assert_eq!(unsafe { core_film_slice_qsc(valid.as_ptr(), valid.len() as u32) }, 8);
    assert_eq!(unsafe { core_film_slice_qsc(valid.as_ptr(), 5) }, 0);
    for bad4 in [(8 << 3) | 0x07, (8 << 3) | 0x01, (8 << 3) | 0x04, 0x03] {
        let mut s = valid;
        s[4] = bad4;
        assert_eq!(unsafe { core_film_slice_qsc(s.as_ptr(), s.len() as u32) }, 0, "accepted slice[4]={bad4:#x}");
    }
    assert_eq!(unsafe { core_film_slice_qsc(ptr::null(), 10) }, 0);
}

#[test]
fn film_leave_drains_from_any_playing_state() {
    let base = 200;
    let (head, disc) = make_film(1, &[500, 3000, 500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];

    // 1. Fresh PLAYING with no reads: film_leave transitions straight to FILM_DONE.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    unsafe { core_film_leave(h) };
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DONE, 1));
    // Calling film_leave again when already FILM_DONE is a no-op.
    unsafe { core_film_leave(h) };
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DONE, 1));
    unsafe { core_film_free(h) };

    // 2. QUEUED (not yet started by drive): dropped immediately -> FILM_DONE.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    unsafe { core_film_leave(h) };
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DONE, 1));
    unsafe { core_film_free(h) };

    // 3. In-flight READING + FULL slot: keeps slot until reads_ended, then FILM_DONE.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    let mut piece = Read::default();
    assert!(!unsafe { core_film_step_io(h, true) });
    assert!(unsafe { core_film_reads_next(h, &mut piece) });
    fulfill(&disc, base, piece);
    unsafe { core_film_reads_ended(h, true) };
    assert!(!unsafe { core_film_step_io(h, true) });
    assert!(unsafe { core_film_reads_next(h, &mut piece) }); // chunk 1 header in flight
    unsafe { core_film_leave(h) };
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DRAINING, 0));
    fulfill(&disc, base, piece);
    unsafe { core_film_reads_ended(h, true) };
    assert!(unsafe { core_film_step_io(h, false) });
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DONE, 1));
    unsafe { core_film_free(h) };

    // 4. Active DECODING slot: stays FILM_DRAINING until decode_end + step_io.
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    assert!(unsafe { core_film_reads_next(h, &mut piece) });
    fulfill(&disc, base, piece);
    unsafe { core_film_reads_ended(h, true) };
    assert!(!unsafe { core_film_step_io(h, false) });
    let mut out = FilmChunkOut::default();
    assert!(unsafe { core_film_decode_begin(h, &mut out) });
    unsafe { core_film_leave(h) };
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DRAINING, 0));
    unsafe { core_film_decode_end(h) };
    assert!(unsafe { core_film_step_io(h, false) });
    assert_eq!((status(h).state, status(h).memory_free), (FILM_DONE, 1));
    unsafe { core_film_free(h) };
}

#[test]
fn timing_waits_ahead_and_caps_at_100ms() {
    const SHOW: u8 = 0;
    const DROP: u8 = 1;
    const WAIT: u8 = 2;
    let (head, _) = make_film(1, &[500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, 1, s0.as_mut_ptr(), s1.as_mut_ptr()) };

    // Before the first frame has shown, even > 50 ms ahead shows immediately (no startup stall).
    assert_eq!(unsafe { core_film_timing(h, 0.10, 0.0) }, SHOW);
    assert_eq!(status(h).shown_frames, 1);

    // > 50 ms ahead of audio and < 100 ms since last shown -> WAIT.
    assert_eq!(unsafe { core_film_timing(h, 0.10, 0.05) }, WAIT);
    assert_eq!(status(h).shown_frames, 1);

    // Audio catches up to within 50 ms -> SHOW (even though < 100 ms elapsed).
    unsafe { core_film_audio_advance(h, 0.06) };
    assert_eq!(unsafe { core_film_timing(h, 0.10, 0.06) }, SHOW);
    assert_eq!(status(h).shown_frames, 2);

    // Still > 50 ms ahead, wait >= 100 ms after last shown (0.06 + 0.10 = 0.16) -> SHOW anyway.
    assert_eq!(unsafe { core_film_timing(h, 0.20, 0.15) }, WAIT);
    assert_eq!(unsafe { core_film_timing(h, 0.20, 0.161) }, SHOW);
    assert_eq!(status(h).shown_frames, 3);

    // > 50 ms behind audio -> DROP; < 50 ms behind (0.40 - 0.351 = 0.049) -> SHOW (#88; avoids f32 0.40 - 0.35 rounding above 0.05).
    unsafe { core_film_audio_advance(h, 0.40) };
    assert_eq!(unsafe { core_film_timing(h, 0.349, 0.40) }, DROP);
    assert_eq!(unsafe { core_film_timing(h, 0.351, 0.40) }, SHOW);
    assert_eq!((status(h).shown_frames, status(h).dropped_frames), (4, 1));
    unsafe { core_film_free(h) };
}

#[test]
fn audio_channels_start_together_and_end_without_restart() {
    const HOLD: u8 = 0;
    const START: u8 = 1;
    const STOP: u8 = 2;
    const PART: u32 = 16 * 1024;
    const RING: u32 = 32 * 1024;

    // 1. Natural full playback: every order starting one channel starts both; 1 start & 0 stops per channel.
    let mut ch = [FilmAudioChan { len: 48 * 1024, ..Default::default() }; 2];
    let mut next = 1; // intentionally start with right channel to prove order-independence
    let mut starts = [0u32; 2];
    let mut stops = [0u32; 2];
    for step in 0..40 {
        let eof = step >= 8;
        let plan = unsafe { core_film_audio_plan(ch.as_ptr(), next, PART, RING, eof, false) };
        assert_eq!(plan.act[0] == START, plan.act[1] == START, "step {step}: L/R start mismatch {:?}", plan.act);
        for i in 0..2 {
            if plan.act[i] == START {
                starts[i] += 1;
            }
            if plan.act[i] == STOP {
                stops[i] += 1;
            }
        }
        unsafe { core_film_audio_commit(ch.as_mut_ptr(), &plan) };
        if plan.upload_bytes > 0 {
            next = (plan.upload_ch as i32) ^ 1;
        }
        // Advance SPU2 playback pointer after both started.
        if ch[0].begun && ch[1].begun {
            for c in &mut ch {
                c.heard = (c.heard + 4096).min(c.sent);
            }
        }
    }
    assert_eq!(starts, [1, 1], "each channel must start exactly once");
    assert_eq!(stops, [0, 0], "natural end must not emit stop during playback");
    // Final hold check when eof && len == 0 && heard >= sent.
    let end_plan = unsafe { core_film_audio_plan(ch.as_ptr(), next, PART, RING, true, false) };
    assert_eq!(end_plan.hold, [true, true]);
    assert_eq!(end_plan.act, [HOLD, HOLD]);

    // 2. Abort before start: never starts and never stops.
    let mut unbegun = [FilmAudioChan { len: 4096, ..Default::default() }; 2];
    let p = unsafe { core_film_audio_plan(unbegun.as_ptr(), 0, PART, RING, true, true) };
    assert_eq!((p.upload_bytes, p.act), (0, [HOLD, HOLD]));
    unsafe { core_film_audio_commit(unbegun.as_mut_ptr(), &p) };

    // 3. Abort after start: stops each started channel exactly once; second abort is HOLD.
    let mut playing = [FilmAudioChan { len: 4096, sent: 4096, heard: 1024, begun: true, stopped: false }; 2];
    let p1 = unsafe { core_film_audio_plan(playing.as_ptr(), 0, PART, RING, true, true) };
    assert_eq!(p1.act, [STOP, STOP]);
    unsafe { core_film_audio_commit(playing.as_mut_ptr(), &p1) };
    let p2 = unsafe { core_film_audio_plan(playing.as_ptr(), 0, PART, RING, true, true) };
    assert_eq!(p2.act, [HOLD, HOLD]);

    // 4. Ring full prevents upload; only one channel having data does not start either.
    let one = [
        FilmAudioChan { len: 0, sent: 16, heard: 0, begun: false, stopped: false },
        FilmAudioChan { len: 0, sent: 0, heard: 0, begun: false, stopped: false },
    ];
    let p3 = unsafe { core_film_audio_plan(one.as_ptr(), 0, PART, RING, false, false) };
    assert_eq!((p3.upload_bytes, p3.act, p3.hold), (0, [HOLD, HOLD], [false, true]));
    let full = [FilmAudioChan { len: 4096, sent: RING, heard: 0, begun: true, stopped: false }; 2];
    let p4 = unsafe { core_film_audio_plan(full.as_ptr(), 0, PART, RING, false, false) };
    assert_eq!((p4.upload_bytes, p4.act), (0, [HOLD, HOLD]));

    // 5. Partial channel 1 first fill (next_ch = 0 with ch[0] already sent), 64-byte aligned.
    let partial = [
        FilmAudioChan { len: 0, sent: 64, heard: 0, begun: false, stopped: false },
        FilmAudioChan { len: 64, sent: 0, heard: 0, begun: false, stopped: false },
    ];
    let p5 = unsafe { core_film_audio_plan(partial.as_ptr(), 0, PART, RING, false, false) };
    assert_eq!((p5.upload_ch, p5.upload_bytes, p5.act), (1, 64, [START, START]));
}

#[test]
fn audio_uploads_stay_within_ring_and_hit_wrap_exact() {
    const PART: u32 = 4096;
    const RING: u32 = 8 * PART;
    // Exact irregular chunk lengths observed in the opening film (3040, 7136, 6576, ...), ending with a 48-byte tail (< 64).
    let chunks = [3040u32, 7136, 6576, 7136, 6576, 7136, 7136, 6576, 4848];
    let mut ch = [FilmAudioChan::default(); 2];
    let mut next = 0i32;
    let mut wraps = [0u32; 2];
    for (ci, &sz) in chunks.iter().enumerate() {
        for c in &mut ch {
            c.len += sz;
        }
        let eof = ci + 1 == chunks.len();
        for _ in 0..16 {
            let plan = unsafe { core_film_audio_plan(ch.as_ptr(), next, PART, RING, eof, false) };
            if plan.upload_bytes > 0 {
                let i = plan.upload_ch as usize;
                let to = ch[i].sent % RING;
                let whole = (plan.upload_bytes + 63) & !63;
                assert_eq!(to % 64, 0, "chunk {ci} ch {i}: unaligned SPU2 offset {to}");
                assert!(to + whole <= RING, "chunk {ci} ch {i}: upload [{to}..{}) exceeds RING {RING}", to + whole);
                if to + plan.upload_bytes == RING {
                    wraps[i] += 1;
                }
                next = (i as i32) ^ 1;
            }
            unsafe { core_film_audio_commit(ch.as_mut_ptr(), &plan) };
            if ch[0].begun && ch[1].begun {
                for c in &mut ch {
                    c.heard = (c.heard + 2048).min(c.sent);
                }
            }
            if plan.upload_bytes == 0 && (!eof && ch[0].len < 64 && ch[1].len < 64 || eof && ch[0].len < 16 && ch[1].len < 16) {
                break;
            }
        }
    }
    assert!(wraps[0] >= 1 && wraps[1] >= 1, "expected ring wraps on both channels, got {wraps:?}");
    assert_eq!((ch[0].len, ch[1].len), (0, 0), "eof must drain tail < 64 bytes too");
}

#[test]
fn word_sum_matches_and_es_buf_compacts_only_when_needed() {
    // 1. Word add + rotate-left 1 matches Rust across aligned, unaligned, and tail lengths (0..3).
    for len in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 63, 64, 65] {
        let data: Vec<u8> = (0..len + 1).map(|i| (i * 37 + 11) as u8).collect();
        let want_aligned = word_rot_sum(&data[..len]);
        let got_aligned = unsafe { core_film_word_rot_sum(data.as_ptr(), len as u32) };
        assert_eq!(got_aligned, want_aligned, "aligned len={len}");
        let want_un = word_rot_sum(&data[1..1 + len]);
        let got_un = unsafe { core_film_word_rot_sum(data[1..].as_ptr(), len as u32) };
        assert_eq!(got_un, want_un, "unaligned len={len}");
    }
    // Check cross-crate Rust implementation matches C++.
    let sample = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    assert_eq!(unsafe { core_film_word_rot_sum(sample.as_ptr(), sample.len() as u32) }, film::crc::word_rot_sum(&sample));

    // 2. es_buf cursor: no memmove when consuming partial frames or resetting empty; compacts only when tail lacks room.
    let mut mem = vec![0u8; 16];
    let mut es = FilmEsBuf { buf: mem.as_mut_ptr(), cap: 16, pos: 0, end: 0, compacts: 0 };
    assert!(unsafe { core_film_es_append(&mut es, [1u8, 2, 3, 4, 5, 6].as_ptr(), 6) });
    assert_eq!((es.pos, es.end, es.compacts), (0, 6, 0));
    unsafe { core_film_es_consume(&mut es, 4) };
    assert_eq!((es.pos, es.end, es.compacts), (4, 6, 0)); // cursor moved, zero compaction
    // Appending 8 bytes fits in tail [6..14] -> still zero compaction!
    assert!(unsafe { core_film_es_append(&mut es, [7u8, 8, 9, 10, 11, 12, 13, 14].as_ptr(), 8) });
    assert_eq!((es.pos, es.end, es.compacts), (4, 14, 0));
    // Appending 4 bytes needs compaction (tail=2 < 4, free=6 >= 4) -> compacts once and keeps exact bytes!
    assert!(unsafe { core_film_es_append(&mut es, [15u8, 16, 17, 18].as_ptr(), 4) });
    assert_eq!((es.pos, es.end, es.compacts), (0, 14, 1));
    assert_eq!(&mem[..14], &[5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]);
    // Oversized append (> free) is refused without mutating state.
    assert!(!unsafe { core_film_es_append(&mut es, [99u8, 98, 97].as_ptr(), 3) });
    assert_eq!((es.pos, es.end, es.compacts), (0, 14, 1));
    // Zero-byte append works cleanly and draining to empty resets cursor with zero compaction.
    assert!(unsafe { core_film_es_append(&mut es, ptr::null(), 0) });
    unsafe { core_film_es_consume(&mut es, 14) };
    assert_eq!((es.pos, es.end, es.compacts), (0, 0, 1));
}

#[test]
fn broken_films_are_refused_and_drain_cleanly() {
    let base = 300;
    const MAX_CHUNK: usize = 768 * 1024;

    // 1. max_chunk_bytes == 768 KiB accepted; 768 KiB + 1 sector refused.
    let c_ok = make_chunk(0, 0, 500, 15, &[0u8; 16], &[0u8; 16], &vec![0u8; MAX_CHUNK - HEAD_BYTES - 32]);
    assert_eq!(c_ok.len(), MAX_CHUNK);
    let s_ok = make_header_sector(1, 640, 336, &[c_ok]);
    assert!(check_hdr(&s_ok, 0), "768 KiB exact must be accepted");

    let c_big = make_chunk(0, 0, 500, 15, &[0u8; 16], &[0u8; 16], &vec![0u8; MAX_CHUNK + SECTOR - HEAD_BYTES - 32]);
    assert_eq!(c_big.len(), MAX_CHUNK + SECTOR);
    let s_big = make_header_sector(1, 640, 336, &[c_big]);
    assert!(!check_hdr(&s_big, 0), "max_chunk_bytes > 768 KiB must be refused");

    // 2. Truncated mid-film (disc fails reading chunk 1 after chunk 0 played).
    let (head, disc) = make_film(1, &[500, 500, 500, 500, 500]);
    let mut s0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut s1 = vec![0u8; head.max_chunk_bytes as usize];
    let mut piece = Read::default();
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    assert!(unsafe { core_film_reads_next(h, &mut piece) });
    fulfill(&disc, base, piece);
    unsafe { core_film_reads_ended(h, true) };
    assert!(!unsafe { core_film_step_io(h, true) });
    let mut out = FilmChunkOut::default();
    assert!(unsafe { core_film_decode_begin(h, &mut out) });
    unsafe { core_film_decode_end(h) };
    for _ in 0..5 {
        assert!(unsafe { core_film_reads_next(h, &mut piece) });
        unsafe { core_film_reads_ended(h, false) };
    }
    assert!(unsafe { core_film_step_io(h, true) });
    assert_eq!((status(h).state, status(h).read_failed, status(h).memory_free), (FILM_DONE, 1, 1));
    unsafe { core_film_free(h) };

    // 3. Bad chunk sum in chunk 2 drains cleanly.
    let mut bad_sum = disc.clone();
    bad_sum[SECTOR * 3 + HEAD_BYTES] ^= 0x55;
    let h = unsafe { core_film_new(&head, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    for _ in 0..64 {
        let done = unsafe { core_film_step_io(h, true) };
        if unsafe { core_film_reads_next(h, &mut piece) } {
            fulfill(&bad_sum, base, piece);
            unsafe { core_film_reads_ended(h, true) };
        }
        if unsafe { core_film_decode_begin(h, &mut out) } {
            unsafe { core_film_decode_end(h) };
        }
        if done {
            break;
        }
    }
    assert_eq!((status(h).state, status(h).bad_data, status(h).memory_free, status(h).next_decode), (FILM_DONE, 1, 1, 2));
    unsafe { core_film_free(h) };

    // 4. End code 00 00 01 B7 in chunk 3 of 5: caller sees seq_end before EOF and calls film_leave while chunk 4 is in flight.
    let early_seq = vec![0x00, 0x00, 0x01, 0xb3, 0x00, 0x00, 0x01, 0xb7];
    let (h_b7, d_b7) = make_film(1, &[500, 500, 500, 500, 500]);
    let mut d_early = d_b7;
    let c3_off = SECTOR * 4;
    let mut c3 = make_chunk(3, 1500, 500, 15, &[0u8; 16], &[0u8; 16], &early_seq);
    c3.resize(SECTOR, 0);
    d_early[c3_off..c3_off + SECTOR].copy_from_slice(&c3);
    let h = unsafe { core_film_new(&h_b7, base, s0.as_mut_ptr(), s1.as_mut_ptr()) };
    let mut saw_early_end = false;
    for _ in 0..64 {
        let done = unsafe { core_film_step_io(h, true) };
        if unsafe { core_film_reads_next(h, &mut piece) } {
            fulfill(&d_early, base, piece);
            unsafe { core_film_reads_ended(h, true) };
        }
        if unsafe { core_film_decode_begin(h, &mut out) } {
            let vid = unsafe { std::slice::from_raw_parts(out.video, out.video_bytes as usize) };
            let has_b7 = vid.windows(4).any(|w| w == [0, 0, 1, 0xb7]);
            unsafe { core_film_decode_end(h) };
            if has_b7 {
                saw_early_end = true;
                unsafe { core_film_leave(h) };
            }
        }
        if done || status(h).state == FILM_DONE {
            break;
        }
    }
    assert!(saw_early_end);
    assert_eq!((status(h).state, status(h).memory_free, status(h).next_decode), (FILM_DONE, 1, 4));
    unsafe { core_film_free(h) };
}

fn said(message: *const c_char) -> String {
    if message.is_null() { String::new() } else { unsafe { CStr::from_ptr(message) }.to_str().unwrap().trim_start_matches("film: ").into() }
}

/// One thing wrong at a time, and it is that which is named (docs/test-design.md: a file that must be refused, one case each).
#[test]
fn each_fault_of_a_film_is_named() {
    let (head, disc) = make_film(1, &[500, 3000]);
    let s0 = &disc[..SECTOR];
    let film = |b: &[u8]| said(unsafe { core_film_check_header(b.as_ptr(), b.len() as u32, 0, ptr::null_mut()) });
    assert_eq!((film(s0), film(&s0[..63]), film(&s0[..SECTOR - 1])), (String::new(), "header too short".into(), "header too short".into()));
    assert_eq!(said(unsafe { core_film_check_header(ptr::null(), SECTOR as u32, 0, ptr::null_mut()) }), "header too short");
    for (at, v, why) in [
        (0, 0, "bad magic"), (4, 2, "unsupported version"), (4, 4, "unsupported version"), (8, 2, "unsupported kind"),
        (60, 1, "words without count"), (64, 1, "words without count"), (72, 1, "words without count"),
        (68, 1, "bad words sector"), (68, 65, "bad words count"), (76, 1, "non-zero reserved field"),
        (12, 0, "bad dimensions"), (16, 0, "bad dimensions"), (12, 656, "bad dimensions"), (16, 528, "bad dimensions"), (12, 632, "bad dimensions"), (16, 328, "bad dimensions"),
        (20, 0, "bad frame rate or count"), (24, 0, "bad frame rate or count"), (28, 0, "bad frame rate or count"),
        (36, 1, "bad audio format"), (32, 0, "bad audio format"), (32, 32_001, "bad audio format"),
        (40, 0, "bad chunk bounds"), (44, 0, "bad chunk bounds"), (44, 770 * 1024, "bad chunk bounds"), (44, 4097, "bad chunk bounds"),
        (48, 0, "bad chunk bounds"), (48, head.total_bytes + 1, "bad chunk bounds"), (48, 2 * SECTOR as u32, "bad chunk bounds"),
    ] {
        let mut bad = s0.to_vec();
        put_u32(&mut bad, at, v);
        let sum = crc32({ bad[56..60].fill(0); &bad[..SECTOR] });
        put_u32(&mut bad, 56, sum);
        assert_eq!(film(&bad), why, "{at}: {v}");
    }
    let mut longer = s0.to_vec();
    put_u32(&mut longer, 52, 1001);
    assert_eq!(film(&longer), "bad header crc", "a field that nothing else is asked of");
    let c0 = &disc[SECTOR..2 * SECTOR];
    let part = |b: &[u8]| said(unsafe { core_film_check_chunk(b.as_ptr(), b.len() as u32, 0, head.max_chunk_bytes, ptr::null_mut()) });
    assert_eq!((part(c0), part(&c0[..63]), part(&c0[..SECTOR - 1])), (String::new(), "chunk too short".into(), "bad chunk size".into()));
    assert_eq!(said(unsafe { core_film_check_chunk(ptr::null(), SECTOR as u32, 0, 4096, ptr::null_mut()) }), "chunk too short");
    for (at, v, why) in [
        (0, 0, "bad chunk magic"), (4, 1, "chunk out of order"), (32, 0, "bad chunk size"), (32, 2064, "bad chunk size"), (32, head.max_chunk_bytes + SECTOR as u32, "bad chunk size"),
        (20, 8, "unaligned audio"), (24, 8, "unaligned audio"), (28, SECTOR as u32, "payload exceeds chunk"), (36, 0, "bad chunk sum"),
    ] {
        let mut bad = c0.to_vec();
        put_u32(&mut bad, at, v);
        assert_eq!(part(&bad), why, "{at}: {v}");
    }
}

/// The first sector of a part says how much is to be read. What cannot be is not read, and the film ends as if it had been skipped.
#[test]
fn a_part_whose_length_is_wrong_ends_the_film() {
    let (head, disc) = make_film(1, &[3000, 500, 3000]);
    for (at, v) in [(0, 0), (32, 0), (32, 2064), (32, head.max_chunk_bytes + SECTOR as u32), (32, 0x8000_0000)] {
        let mut disc = disc.clone();
        put_u32(&mut disc, 3 * SECTOR + at, v);
        let mut memory = [vec![0u8; head.max_chunk_bytes as usize], vec![0u8; head.max_chunk_bytes as usize]];
        let [a, b] = &mut memory;
        let h = unsafe { core_film_new(&head, 9, a.as_mut_ptr(), b.as_mut_ptr()) };
        let (mut parts, mut most) = (0, 0);
        for _ in 0..64 {
            unsafe { core_film_step_io(h, true) };
            let mut piece = Read::default();
            if unsafe { core_film_reads_next(h, &mut piece) } {
                most = most.max(piece.sectors);
                fulfill(&disc, 9, piece);
                unsafe { core_film_reads_ended(h, true) };
            }
            let mut out = FilmChunkOut::default();
            if unsafe { core_film_decode_begin(h, &mut out) } {
                // Nothing else begins, and nothing is given back twice.
                assert!(!unsafe { core_film_decode_begin(h, &mut out) });
                for _ in 0..2 {
                    unsafe { core_film_decode_end(h) };
                }
                parts += 1;
            }
        }
        let st = status(h);
        assert_eq!((parts, st.state, st.memory_free, st.bad_data, st.next_decode), (1, FILM_DONE, 1, 1, 1), "{at}: {v}");
        assert!(most * SECTOR as u32 <= head.max_chunk_bytes);
        // It stays ended, whatever is pressed.
        for _ in 0..2 {
            unsafe { core_film_input(h, true, true, 0.1) };
        }
        assert_eq!((status(h).state, status(h).skipped, unsafe { core_film_step_io(h, true) }), (FILM_DONE, 0, true));
        unsafe { core_film_free(h) };
    }
}

/// 24.12: however short the sound is and however it comes in, both sides begin in the same order, all of it is given on, and at the end both are held.
#[test]
fn any_length_of_sound_begins_and_ends_together() {
    const PART: u32 = 4096;
    const RING: u32 = 8 * PART;
    for whole in (16..400).step_by(16).chain([4080, 4096, 4112, RING - 16, RING, RING + 48, 3 * RING + 32]) {
        for pieces in [1, 2, 3] {
            for first in 0..2 {
                let (mut ch, mut next, mut given, mut starts) = ([FilmAudioChan::default(); 2], first, 0, 0);
                for step in 0..400 {
                    if step % 2 == 0 && step / 2 < pieces {
                        let to = if step / 2 + 1 == pieces { whole } else { (whole / pieces * (step / 2 + 1)) & !15 };
                        ch.iter_mut().for_each(|c| c.len += to - given);
                        given = to;
                    }
                    let plan = unsafe { core_film_audio_plan(ch.as_ptr(), next, PART, RING, given == whole, false) };
                    assert_eq!(plan.act[0], plan.act[1], "{whole} in {pieces}, step {step}: only one side begins");
                    starts += i32::from(plan.act[0]);
                    let to = &ch[plan.upload_ch as usize];
                    assert!(plan.upload_bytes <= to.len && to.sent % RING + plan.upload_bytes <= RING && to.sent + plan.upload_bytes <= to.heard + RING);
                    // Nobody hears what has not come: a side that is at its end is held.
                    (0..2).filter(|&i| ch[i].begun && ch[i].heard == ch[i].sent && plan.upload_bytes == 0).for_each(|i| assert!(plan.hold[i], "{whole} in {pieces}, step {step}"));
                    unsafe { core_film_audio_commit(ch.as_mut_ptr(), &plan) };
                    if plan.upload_bytes > 0 {
                        next = plan.upload_ch as i32 ^ 1;
                    }
                    ch.iter_mut().filter(|c| c.begun).for_each(|c| c.heard = (c.heard + 1600).min(c.sent));
                }
                let end = unsafe { core_film_audio_plan(ch.as_ptr(), next, PART, RING, true, false) };
                assert_eq!((starts, ch.map(|c| (c.sent, c.heard, c.len)), end.hold, end.upload_bytes), (1, [(whole, whole, 0); 2], [true; 2], 0), "{whole} in {pieces}, first {first}");
            }
        }
    }
    // Skipped: whoever plays is stopped once, whoever does not is left alone, and what was stopped does not begin again.
    let side = |begun, stopped| FilmAudioChan { len: 64, sent: 64, heard: 0, begun, stopped };
    for (a, b, act) in [(side(true, false), side(false, false), [2, 0]), (side(false, false), side(true, false), [0, 2]), (side(true, true), side(true, false), [0, 2])] {
        assert_eq!(unsafe { core_film_audio_plan([a, b].as_ptr(), 0, PART, RING, false, true) }.act, act);
    }
    for (a, b) in [(side(false, true), side(false, false)), (side(false, false), side(false, true)), (side(false, false), side(true, false)), (side(true, false), side(false, false))] {
        assert_eq!(unsafe { core_film_audio_plan([a, b].as_ptr(), 0, PART, RING, false, false) }.act, [0, 0]);
    }
}

fn make_words_block(entries: &[(u32, u32, &[u8])]) -> Vec<u8> {
    let used = 32 + entries.len() * 264;
    let padded = used.next_multiple_of(SECTOR);
    let mut b = vec![0u8; padded];
    b[0..4].copy_from_slice(b"FWRD");
    put_u32(&mut b, 4, 1);
    put_u32(&mut b, 8, entries.len() as u32);
    put_u32(&mut b, 12, used as u32);
    for (i, &(from, to, text)) in entries.iter().enumerate() {
        let at = 32 + i * 264;
        put_u32(&mut b, at, from);
        put_u32(&mut b, at + 4, to);
        b[at + 8..at + 8 + text.len()].copy_from_slice(text);
    }
    let crc = crc32(&b[32..used]);
    put_u32(&mut b, 16, crc);
    b
}

fn seal_words(b: &mut [u8]) {
    let count = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
    if count == 0 || count > 64 { return; }
    let used = 32 + count * 264;
    if used > b.len() { return; }
    let crc = crc32(&b[32..used]);
    put_u32(b, 16, crc);
}

fn film_with_words(duration: u32, block: &[u8], count: u32) -> (FilmHeader, Vec<u8>, Vec<u8>) {
    let (_, disc) = make_film(1, &[500]);
    let block_len = block.len() as u32;
    let crc = u32::from_le_bytes(block[16..20].try_into().unwrap());
    let mut s0 = disc[..SECTOR].to_vec();
    put_u32(&mut s0, 52, duration);
    put_u32(&mut s0, 48, disc.len() as u32 + block_len);
    put_u32(&mut s0, 60, 1);
    put_u32(&mut s0, 64, block_len);
    put_u32(&mut s0, 68, count);
    put_u32(&mut s0, 72, crc);
    let s0: [u8; SECTOR] = seal_header(s0.try_into().unwrap());
    let mut film = s0.to_vec();
    film.extend_from_slice(block);
    film.extend_from_slice(&disc[SECTOR..]);
    let mut head = FilmHeader::default();
    let err = unsafe { core_film_check_header(film.as_ptr(), SECTOR as u32, film.len() as u32, &mut head) };
    assert!(err.is_null(), "{}", unsafe { CStr::from_ptr(err) }.to_string_lossy());
    (head, film, s0.to_vec())
}

#[test]
fn film_words_are_checked_timed_and_broken_at_spaces() {
    let style = roomtool::style::ours().write().unwrap();
    let long = "alpha beta gamma delta ".repeat(9) + "omega.";
    let entries = [(100u32, 600u32, &b"First line."[..]), (700, 1600, long.as_bytes()), (1800, 2300, &b"Last."[..])];
    let block = make_words_block(&entries);
    let (head, _film, _s0) = film_with_words(3000, &block, 3);
    assert_eq!((head.version, head.word_count, head.words_sector, head.words_bytes), (3, 3, 1, block.len() as u32));
    unsafe {
        assert!(core_film_check_words(block.as_ptr(), block.len() as u32, 3, 3000).is_null());
    }

    // A player's chunk reads start after the words sectors.
    let mut slot0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut slot1 = vec![0u8; head.max_chunk_bytes as usize];
    let h = unsafe { core_film_new(&head, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr()) };
    assert!(!unsafe { core_film_step_io(h, true) });
    let mut piece = Read::default();
    assert!(unsafe { core_film_reads_next(h, &mut piece) });
    assert_eq!(piece.sector, 100 + 1 + block.len() as u32 / SECTOR as u32);
    // A valid table answers from the sound-lead clock, and before the first line says nothing.
    unsafe {
        core_film_set_words(h, block.as_ptr(), block.len() as u32);
    }
    let mut shown = FilmWordShown::default();
    assert!(!unsafe { core_film_words_now(h, style.as_ptr(), &mut shown) });
    unsafe { core_film_audio_advance(h, 0.20) };
    assert!(unsafe { core_film_words_now(h, style.as_ptr(), &mut shown) });
    assert_eq!(shown.from_ms, 100);
    assert_eq!(shown.to_ms, 600);
    assert_eq!((shown.line_count, shown.parts), (1, 1));
    let text = unsafe { CStr::from_ptr(shown.text) }.to_bytes();
    assert_eq!(text, b"First line.");
    assert_eq!(unsafe { core_film_word_line_width(style.as_ptr(), shown.text, shown.lines[0].length) } <= 560, true);
    unsafe { core_film_audio_advance(h, 0.65) };
    assert!(!unsafe { core_film_words_now(h, style.as_ptr(), &mut shown) }, "between lines shows nothing");

    // The long line is split at spaces into parts of at most two lines of 560 dots; its time is shared by letters.
    let mut transitions: Vec<(u32, u32, u32)> = Vec::new();
    let mut first_part = None;
    let mut last_part = None;
    let mut prev_part = u32::MAX;
    for ms in 700..1600 {
        let mut s = FilmWordShown::default();
        assert!(unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, ms, style.as_ptr(), &mut s) }, "ms={ms}");
        assert!(s.part < s.parts && s.line_count >= 1 && s.line_count <= 2);
        assert!(s.part_from_ms <= ms && ms < s.part_to_ms);
        for k in 0..s.line_count as usize {
            let line = s.lines[k];
            assert!(line.length > 0);
            let bytes = unsafe { CStr::from_ptr(s.text) }.to_bytes();
            assert!(line.start as usize + line.length as usize <= bytes.len());
            let w = unsafe { core_film_word_line_width(style.as_ptr(), s.text.add(line.start as usize), line.length) };
            assert!(w <= 560, "line {k} is {w} dots wide: {:?}", &bytes[line.start as usize..(line.start + line.length) as usize]);
        }
        if s.part != prev_part {
            if let Some((_p, from, to)) = last_part {
                assert_eq!(s.part_from_ms, to, "parts share time back to back");
                let _ = from;
            }
            if prev_part != u32::MAX {
                assert_eq!(s.part, prev_part + 1, "parts appear in order");
                let bytes = unsafe { CStr::from_ptr(s.text) }.to_bytes();
                let start = s.lines[0].start as usize;
                assert!(start > 0 && bytes[start - 1] == b' ', "a part begins after a space at {start}");
            }
            if first_part.is_none() { first_part = Some(s.part_from_ms); }
            transitions.push((s.part, s.part_from_ms, s.part_to_ms));
            prev_part = s.part;
        }
        last_part = Some((s.part, s.part_from_ms, s.part_to_ms));
    }
    assert_eq!(first_part, Some(700));
    assert_eq!(last_part.unwrap().2, 1600);
    assert!(shown.parts >= 2 || transitions.len() >= 2, "the long line needed more than two lines: {} parts", transitions.len());
    assert!(transitions.len() >= 2);
    for w in transitions.windows(2) {
        assert_eq!(w[0].2, w[1].1);
        assert!(w[0].2 > w[0].1);
    }
    // Exactly the letter share of each part: compare observed durations with part text lengths.
    let bytes = long.as_bytes();
    let mut total_letters = 0usize;
    let mut bounds: Vec<(usize, usize)> = Vec::new();
    let mut prev_start = 0usize;
    for &(part, _, _) in &transitions {
        let mut s = FilmWordShown::default();
        let at = transitions[part as usize].1 + 1;
        assert!(unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, at, style.as_ptr(), &mut s) });
        let start = s.lines[0].start as usize;
        if !bounds.is_empty() {
            let prev = &mut bounds.last_mut().unwrap().1;
            *prev = start - 1; // the separating space is not a letter of either part
        }
        bounds.push((start.max(prev_start), 0));
        prev_start = start;
    }
    if let Some(last) = bounds.last_mut() { last.1 = bytes.len(); }
    for &(a, b) in &bounds { total_letters += b - a; }
    for (k, &(a, b)) in bounds.iter().enumerate() {
        let (_, from, to) = transitions[k];
        let got = (to - from) as i64;
        let want = (900i64 * (b - a) as i64) / total_letters as i64;
        assert!((got - want).abs() <= 2, "part {k}: {got} ms for {} of {total_letters} letters, want {want}", b - a);
    }

    // Broken words are named, one condition at a time.
    let check = |b: &[u8], count: u32, duration: u32| -> String {
        let m = unsafe { core_film_check_words(b.as_ptr(), b.len() as u32, count, duration) };
        if m.is_null() { String::new() } else { unsafe { CStr::from_ptr(m) }.to_str().unwrap().trim_start_matches("words: ").into() }
    };
    assert_eq!(check(&block, 3, 3000), "");
    assert_eq!(check(&block, 0, 3000), "bad count");
    assert_eq!(check(&block, 65, 3000), "bad count");
    assert_eq!(check(&block, 1, 3000), "count does not match");
    let mut at = FilmWordShown::default();
    assert!(!unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, 99, style.as_ptr(), &mut at) });
    assert!(unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, 100, style.as_ptr(), &mut at) });
    assert!(unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, 599, style.as_ptr(), &mut at) });
    assert!(!unsafe { core_film_words_at_ms(block.as_ptr(), 3, 3000, 600, style.as_ptr(), &mut at) });
    let mut bad = block.clone(); bad[0] = b'X';
    assert_eq!(check(&bad, 3, 3000), "bad magic");
    let mut bad = block.clone(); put_u32(&mut bad, 4, 2);
    assert_eq!(check(&bad, 3, 3000), "unsupported version");
    let mut bad = block.clone(); put_u32(&mut bad, 8, 2);
    assert_eq!(check(&bad, 3, 3000), "count does not match");
    let mut bad = block.clone(); put_u32(&mut bad, 12, 31);
    assert_eq!(check(&bad, 3, 3000), "bad used bytes");
    let mut bad = block.clone(); put_u32(&mut bad, 20, 1);
    assert_eq!(check(&bad, 3, 3000), "non-zero reserved field");
    let mut bad = block.clone(); bad[16] ^= 1;
    assert_eq!(check(&bad, 3, 3000), "bad checksum");
    let mut bad = block.clone(); put_u32(&mut bad, 32, 600); seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "time out of order");
    let mut bad = block.clone(); put_u32(&mut bad, 32 + 4, 3001); seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "time no longer than duration");
    let mut bad = block.clone(); put_u32(&mut bad, 32 + 264, 550); seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "overlap");
    let mut bad = block.clone(); bad[32 + 8..32 + 8 + 256].fill(b'a'); seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "text does not end");
    let mut bad = block.clone(); bad[32 + 8] = 0; seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "empty text");
    let mut bad = block.clone(); bad[32 + 8 + 12] = b'x'; seal_words(&mut bad);
    assert_eq!(check(&bad, 3, 3000), "text after end");
    assert!(check(&block[..block.len() - SECTOR], 3, 3000).len() > 0, "cut short");

    // A broken table means no words at all, and never a broken film.
    let mut garbage = block.clone();
    garbage[0] = b'X';
    let (head2, _film2, _s02) = film_with_words(3000, &garbage, 3);
    let h2 = unsafe { core_film_new(&head2, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr()) };
    unsafe {
        core_film_set_words(h2, garbage.as_ptr(), garbage.len() as u32);
        core_film_audio_advance(h2, 0.2);
    }
    let mut out = FilmWordShown::default();
    assert!(!unsafe { core_film_words_now(h2, style.as_ptr(), &mut out) });
    assert_eq!(status(h2).state, FILM_PLAYING);
    assert!(!unsafe { core_film_step_io(h2, true) });
    assert!(unsafe { core_film_reads_next(h2, &mut piece) });
    unsafe { core_film_free(h2); core_film_free(h); }

    // Damaged tables either fail the check or, if accepted, answer safely and within the font limits.
    let mut seed = 0x40_04_BEEFu64;
    let mut accepted = 0;
    for round in 0..3000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut m = block.clone();
        let (mut count, mut duration) = (3u32, 3000u32);
        if round % 2 == 0 {
            // Most tables that still pass are reached by touching a time or a letter and sealing the checksum.
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let entry = (seed as usize) % 3;
            let at = if seed & 1 == 0 {
                32 + entry * 264 + ((seed >> 8) as usize % 8)
            } else {
                32 + entry * 264 + 8 + ((seed >> 8) as usize % 10)
            };
            m[at] = if seed & 1 == 0 { m[at].wrapping_add(1 + ((seed >> 24) as u8 % 7)) } else { b'a' + ((seed >> 24) as u8 % 26) };
            seal_words(&mut m);
        } else {
            let flips = 1 + (seed as usize % 4);
            for _ in 0..flips {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let at = (seed as usize) % (32 + 3 * 264);
                m[at] ^= ((seed >> 33) as u8).max(1);
            }
            if seed & 1 == 0 { seal_words(&mut m); }
            if seed & 7 == 0 { count = (seed >> 8) as u32 % 6; }
            if seed & 31 == 0 { duration = 0; }
        }
        let mref = unsafe { core_film_check_words(m.as_ptr(), m.len() as u32, count, duration) };
        if mref.is_null() {
            accepted += 1;
            for now in [0u32, 100, 699, 1200, 1599, 1800, 2299, 3000] {
                let mut s = FilmWordShown::default();
                if unsafe { core_film_words_at_ms(m.as_ptr(), count, duration, now, style.as_ptr(), &mut s) } {
                    assert!(s.line_count >= 1 && s.line_count <= 2 && s.lines[..s.line_count as usize].iter().all(|l| l.length > 0), "now {now}");
                    for k in 0..s.line_count as usize {
                        let w = unsafe { core_film_word_line_width(style.as_ptr(), s.text.add(s.lines[k].start as usize), s.lines[k].length) };
                        assert!(w <= 560, "{w}");
                    }
                }
            }
        }
    }
    assert!(accepted > 100, "only {accepted} damaged tables accepted");
    println!("{accepted} damaged tables accepted");
}

#[test]
fn film_words_header_and_table_checksums_and_lengths_must_agree() {
    let style = roomtool::style::ours().write().unwrap();
    let block = make_words_block(&[(100, 600, &b"First line."[..])]);
    let (head, _film, _s0) = film_with_words(2000, &block, 1);
    let mut slot0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut slot1 = vec![0u8; head.max_chunk_bytes as usize];
    unsafe {
        let h = core_film_new(&head, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_set_words(h, block.as_ptr(), block.len() as u32);
        core_film_audio_advance(h, 0.2);
        let mut shown = FilmWordShown::default();
        assert!(core_film_words_now(h, style.as_ptr(), &mut shown));
        core_film_free(h);
    }
    let mut wrong_crc = head;
    wrong_crc.words_crc32 ^= 1;
    unsafe {
        let h = core_film_new(&wrong_crc, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_set_words(h, block.as_ptr(), block.len() as u32);
        core_film_audio_advance(h, 0.2);
        let mut shown = FilmWordShown::default();
        assert!(!core_film_words_now(h, style.as_ptr(), &mut shown), "header CRC mismatch means no words");
        assert_eq!(status(h).state, FILM_PLAYING, "a bad words table never breaks the film");
        core_film_free(h);
    }
    let mut wrong_len = head;
    wrong_len.words_bytes += SECTOR as u32;
    unsafe {
        let h = core_film_new(&wrong_len, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_set_words(h, block.as_ptr(), block.len() as u32);
        core_film_audio_advance(h, 0.2);
        let mut shown = FilmWordShown::default();
        assert!(!core_film_words_now(h, style.as_ptr(), &mut shown), "header length mismatch means no words");
        assert_eq!(status(h).state, FILM_PLAYING);
        core_film_free(h);
    }
}

#[test]
fn film_edge_guards_and_long_word_split() {
    let style = roomtool::style::ours().write().unwrap();
    let long_word = vec![b'W'; 250];
    let block = make_words_block(&[(100, 1200, &long_word)]);
    let (head, film, s0) = film_with_words(2000, &block, 1);
    let mut slot0 = vec![0u8; head.max_chunk_bytes as usize];
    let mut slot1 = vec![0u8; head.max_chunk_bytes as usize];

    unsafe {
        // film_bytes smaller than total_bytes in header.
        let mut out_head = FilmHeader::default();
        let err = core_film_check_header(s0.as_ptr(), SECTOR as u32, film.len() as u32 - SECTOR as u32, &mut out_head);
        assert!(!err.is_null());
        assert!(CStr::from_ptr(err).to_str().unwrap().contains("LOADS.DAT"));

        // Null words table and null/out-of-range arguments to film_words_at_ms.
        let err = core_film_check_words(ptr::null(), 0, 1, 1000);
        assert!(!err.is_null());
        assert!(CStr::from_ptr(err).to_str().unwrap().contains("missing table"));

        let mut shown = FilmWordShown::default();
        assert!(!core_film_words_at_ms(ptr::null(), 1, 2000, 200, style.as_ptr(), &mut shown));
        assert!(!core_film_words_at_ms(block.as_ptr(), 1, 2000, 200, style.as_ptr(), ptr::null_mut()));
        assert!(!core_film_words_at_ms(block.as_ptr(), 0, 2000, 200, style.as_ptr(), &mut shown));
        assert!(!core_film_words_at_ms(block.as_ptr(), 65, 2000, 200, style.as_ptr(), &mut shown));

        // Single unbroken word wider than two lines splits inside the word.
        assert!(core_film_words_at_ms(block.as_ptr(), 1, 2000, 200, style.as_ptr(), &mut shown));
        assert!(shown.parts >= 2 && shown.line_count >= 1 && shown.line_count <= 2);

        // film_set_words with null data and with word_count == 0.
        let h = core_film_new(&head, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_set_words(h, ptr::null(), 0);
        assert!(!core_film_words_now(h, style.as_ptr(), &mut shown));
        core_film_set_words(h, block.as_ptr(), block.len() as u32);
        // audio_seconds == 0.0 -> ms <= 0.0; huge audio_seconds -> saturates to u32::MAX.
        assert!(!core_film_words_now(h, style.as_ptr(), &mut shown));
        core_film_audio_advance(h, 0.2);
        assert!(core_film_words_now(h, style.as_ptr(), &mut shown));
        core_film_audio_advance(h, 0.05); // smaller value ignored
        assert!((status(h).audio_seconds - 0.2).abs() < 1e-6);
        core_film_audio_advance(h, 5_000_000.0);
        assert!(!core_film_words_now(h, style.as_ptr(), &mut shown));

        // decode_end while idle and leave called twice (second hits FILM_DONE).
        core_film_decode_end(h);
        core_film_leave(h);
        assert_eq!(status(h).state, FILM_DONE);
        core_film_leave(h);
        assert_eq!(status(h).state, FILM_DONE);
        core_film_free(h);

        let mut no_words_head = head;
        no_words_head.word_count = 0;
        let h0 = core_film_new(&no_words_head, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_set_words(h0, block.as_ptr(), block.len() as u32);
        assert!(!core_film_words_now(h0, style.as_ptr(), &mut shown));
        core_film_free(h0);

        // slice_qsc guards and unaligned word_rot_sum.
        assert_eq!(core_film_slice_qsc(ptr::null(), 10), 0);
        assert_eq!(core_film_slice_qsc([0u8; 4].as_ptr(), 4), 0);
        let unaligned = [0u8, 1, 2, 3, 4, 5, 6, 7, 8];
        let want = word_rot_sum(&unaligned[1..8]);
        assert_eq!(core_film_word_rot_sum(unaligned.as_ptr().add(1), 7), want);

        // film_check_header with film_bytes == 0 skips the file-size bound.
        assert!(core_film_check_header(s0.as_ptr(), SECTOR as u32, 0, &mut out_head).is_null());

        // Whitespace-only and empty unverified entries hit word_parts/total==0 paths safely.
        let spaces = make_words_block(&[(100, 500, b"   ")]);
        assert!(!core_film_words_at_ms(spaces.as_ptr(), 1, 2000, 200, style.as_ptr(), &mut shown));
        let empty = make_words_block(&[(100, 500, b"")]);
        assert!(!core_film_words_at_ms(empty.as_ptr(), 1, 2000, 200, style.as_ptr(), &mut shown));

        // 1-ms span forces part_to_ms clamping (both <= part_from_ms and > to).
        let tiny = make_words_block(&[(100, 101, &long_word)]);
        assert!(core_film_words_at_ms(tiny.as_ptr(), 1, 2000, 100, style.as_ptr(), &mut shown));
        assert!(shown.part_to_ms <= 101 && shown.part_to_ms >= shown.part_from_ms);

        // film_input with no press while hint is off; film_leave while a disc read is in flight.
        let h_io = core_film_new(&head, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        core_film_input(h_io, false, false, 0.033);
        assert_eq!(status(h_io).hint_left, 0.0);
        assert!(!core_film_step_io(h_io, true));
        let mut piece = Read::default();
        assert!(core_film_reads_next(h_io, &mut piece));
        core_film_leave(h_io);
        assert_eq!(status(h_io).state, FILM_DRAINING);
        core_film_reads_ended(h_io, true);
        assert!(core_film_step_io(h_io, false));
        core_film_free(h_io);

        // Header whose total_bytes equals 1 sector fails rel_sector >= file_sectors when chunk arrives.
        let mut one_sec = head;
        one_sec.total_bytes = SECTOR as u32;
        one_sec.words_bytes = 0;
        one_sec.word_count = 0;
        let h_rel = core_film_new(&one_sec, 100, slot0.as_mut_ptr(), slot1.as_mut_ptr());
        assert!(!core_film_step_io(h_rel, true));
        assert!(core_film_reads_next(h_rel, &mut piece));
        let mut fchk = vec![0u8; SECTOR];
        fchk[..4].copy_from_slice(b"FCHK");
        put_u32(&mut fchk, 32, SECTOR as u32);
        std::ptr::copy_nonoverlapping(fchk.as_ptr(), piece.to, SECTOR);
        core_film_reads_ended(h_rel, true);
        assert!(core_film_step_io(h_rel, false));
        assert_eq!(status(h_rel).bad_data, 1);
        core_film_free(h_rel);

        // film_audio_plan short tail at EOF vs before EOF.
        let ch_tail = [
            FilmAudioChan { len: 32, sent: 0, heard: 0, begun: false, stopped: false },
            FilmAudioChan { len: 32, sent: 0, heard: 0, begun: false, stopped: false },
        ];
        let p_eof = core_film_audio_plan(ch_tail.as_ptr(), 0, 64, 128, true, false);
        assert_eq!(p_eof.upload_bytes, 32);
        let p_mid = core_film_audio_plan(ch_tail.as_ptr(), 0, 64, 128, false, false);
        assert_eq!(p_mid.upload_bytes, 0);
        let ch_held = [
            FilmAudioChan { len: 0, sent: 128, heard: 64, begun: true, stopped: false },
            FilmAudioChan { len: 0, sent: 64, heard: 64, begun: true, stopped: false },
        ];
        let p_hold = core_film_audio_plan(ch_held.as_ptr(), 0, 64, 128, true, false);
        assert!(!p_hold.hold[0] && p_hold.hold[1]);
    }
}
