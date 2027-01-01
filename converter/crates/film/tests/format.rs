//! `FILM` v3 writer and words block (format/film.md, law 40.3).

use film::container::{self, FilmSpec, FilmWord, FilmWriter};
use film::crc::crc32;
use std::io::Cursor;

fn spec() -> FilmSpec {
    FilmSpec { kind: container::FILM_KIND_MPEG2, width: 640, height: 336, fps_num: 30, fps_den: 1, sample_rate: 24_000, channels: 2 }
}

fn u32_at(b: &[u8], at: usize) -> u32 { u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) }

fn make(with_words: bool) -> Vec<u8> {
    let words = vec![
        FilmWord { from_ms: 1000, to_ms: 2500, text: b"First line.".to_vec() },
        FilmWord { from_ms: 3000, to_ms: 4200, text: b"Second \xe9 line.".to_vec() },
    ];
    let out = Cursor::new(Vec::new());
    let mut w = if with_words {
        FilmWriter::create_with_words(out, spec(), &words).unwrap()
    } else {
        FilmWriter::create(out, spec()).unwrap()
    };
    w.write_chunk(0, 5000, 15, &[0u8; 16], &[0u8; 16], &[1u8; 40]).unwrap();
    let (film, sum) = w.finish().unwrap();
    let mut bytes = film.into_inner();
    if !with_words { container::insert_words(&mut bytes, &words).unwrap(); }
    if with_words { assert_eq!(sum.total_bytes, u32_at(&bytes, 48)); }
    assert_eq!(u32_at(&bytes, 48) as usize, bytes.len());
    bytes
}

#[test]
fn film_v3_writes_words_behind_head_with_checksum() {
    let a = make(false);
    let b = make(true);
    assert_eq!(a, b, "insert_words and the writer put the same v3 table behind the head");

    // Header is v3 and its CRC covers the whole sector with the CRC field zero.
    assert_eq!(&a[0..4], b"FILM");
    assert_eq!(u32_at(&a, 4), 3);
    let mut zeroed = a[..2048].to_vec();
    zeroed[56..60].fill(0);
    assert_eq!(u32_at(&a, 56), crc32(&zeroed));
    assert_eq!(u32_at(&a, 60), 1);
    let words_bytes = u32_at(&a, 64);
    assert_eq!(u32_at(&a, 68), 2);
    let used: usize = 32 + 2 * 264;
    assert_eq!(words_bytes as usize, used.next_multiple_of(2048));
    assert_eq!(u32_at(&a, 48) as usize, a.len());

    // The words block lies in its own sectors immediately behind the header.
    let block = &a[2048..2048 + words_bytes as usize];
    assert_eq!(&block[0..4], b"FWRD");
    assert_eq!(u32_at(block, 4), 1);
    assert_eq!(u32_at(block, 8), 2);
    assert_eq!(u32_at(block, 12) as usize, used);
    let entries = &block[32..32 + 2 * 264];
    assert_eq!(u32_at(block, 16), crc32(entries));
    assert_eq!(u32_at(&a, 72), u32_at(block, 16));
    assert_eq!(u32_at(entries, 0), 1000);
    assert_eq!(u32_at(entries, 4), 2500);
    assert_eq!(&entries[8..8 + 12], b"First line.\0");
    assert_eq!(u32_at(entries, 264), 3000);
    assert_eq!(u32_at(entries, 268), 4200);
    assert_eq!(&entries[264 + 8..264 + 8 + 15], b"Second \xe9 line.\0");

    // Chunks begin after the words sectors, not at sector 1.
    let chunk_at = 2048 + words_bytes as usize;
    assert_eq!(&a[chunk_at..chunk_at + 4], b"FCHK");
    assert_eq!(u32_at(&a, 40), 1);

    // Without words the same chunks begin at sector 1 and the words fields are zero.
    let empty = {
        let out = Cursor::new(Vec::new());
        let mut w = FilmWriter::create(out, spec()).unwrap();
        w.write_chunk(0, 5000, 15, &[0u8; 16], &[0u8; 16], &[1u8; 40]).unwrap();
        w.finish().unwrap().0.into_inner()
    };
    assert_eq!((u32_at(&empty, 60), u32_at(&empty, 64), u32_at(&empty, 68), u32_at(&empty, 72)), (0, 0, 0, 0));
    assert_eq!(&empty[2048..2052], b"FCHK");
}

#[test]
fn words_limits_are_refused_before_a_container_is_made() {
    let out = Cursor::new(Vec::new());
    let bad_empty = vec![FilmWord { from_ms: 0, to_ms: 1, text: vec![] }];
    assert!(FilmWriter::create_with_words(out, spec(), &bad_empty).is_err());
    let out = Cursor::new(Vec::new());
    let too_long = vec![FilmWord { from_ms: 0, to_ms: 1, text: vec![b'a'; 256] }];
    assert!(FilmWriter::create_with_words(out, spec(), &too_long).is_err());
    let out = Cursor::new(Vec::new());
    let bad_time = vec![FilmWord { from_ms: 10, to_ms: 10, text: b"x".to_vec() }];
    assert!(FilmWriter::create_with_words(out, spec(), &bad_time).is_err());
    let out = Cursor::new(Vec::new());
    let many = (0..65).map(|i| FilmWord { from_ms: i * 10, to_ms: i * 10 + 5, text: b"x".to_vec() }).collect::<Vec<_>>();
    assert!(FilmWriter::create_with_words(out, spec(), &many).is_err());
    let mut film = vec![0u8; 2048];
    film[..4].copy_from_slice(b"FILM");
    film[4..8].copy_from_slice(&3u32.to_le_bytes());
    assert!(container::insert_words(&mut film, &bad_empty).is_err());
    assert_eq!(film.len(), 2048, "a refused table touches nothing");
    // Overlapping, out-of-order and past-the-end lines are refused before anything is written.
    let overlap = vec![
        FilmWord { from_ms: 100, to_ms: 500, text: b"one".to_vec() },
        FilmWord { from_ms: 400, to_ms: 700, text: b"two".to_vec() },
    ];
    assert!(container::insert_words(&mut film, &overlap).is_err());
    let disorder = vec![
        FilmWord { from_ms: 600, to_ms: 800, text: b"two".to_vec() },
        FilmWord { from_ms: 100, to_ms: 500, text: b"one".to_vec() },
    ];
    assert!(container::insert_words(&mut film, &disorder).is_err());
    let mut timed = vec![0u8; 2048];
    timed[..4].copy_from_slice(b"FILM");
    timed[4..8].copy_from_slice(&3u32.to_le_bytes());
    timed[52..56].copy_from_slice(&50u32.to_le_bytes());
    let late = vec![FilmWord { from_ms: 100, to_ms: 200, text: b"late".to_vec() }];
    assert!(container::insert_words(&mut timed, &late).is_err());
    assert_eq!(timed.len(), 2048, "a refused late table touches nothing");
    // The writer checks the same order and the final film length at finish.
    let out = Cursor::new(Vec::new());
    let mut w = FilmWriter::create_with_words(out, spec(), &late).unwrap();
    w.write_chunk(0, 50, 5, &[0u8; 16], &[0u8; 16], &[1u8; 40]).unwrap();
    assert!(w.finish().is_err(), "words cannot end after the film");
    let out = Cursor::new(Vec::new());
    assert!(FilmWriter::create_with_words(out, spec(), &overlap).is_err());
}

#[test]
fn film_audio_is_read_from_behind_the_words_sectors() {
    use film::adpcm::ChannelEncoder;
    let n = 280usize;
    let mono: Vec<i16> = (0..n).map(|i| ((i as f32 * 2.0 * std::f32::consts::PI * 440.0 / 24_000.0).sin() * 12_000.0) as i16).collect();
    let mut left = ChannelEncoder::new();
    left.push(&mono, 24_000, 24_000);
    let l = left.take_blocks(Some(10), true);
    let mut right = ChannelEncoder::new();
    right.push(&mono, 24_000, 24_000);
    let r = right.take_blocks(Some(10), true);
    assert_eq!((l.len(), r.len()), (160, 160));
    let words = vec![FilmWord { from_ms: 0, to_ms: 100, text: b"x".to_vec() }];
    let out = Cursor::new(Vec::new());
    let mut w = FilmWriter::create_with_words(out, spec(), &words).unwrap();
    w.write_chunk(0, 100, 1, &l, &r, &[0u8; 4]).unwrap();
    let (film, _) = w.finish().unwrap();
    let bytes = film.into_inner();
    assert_eq!(u32_at(&bytes, 68), 1);
    let v = film::words::film_audio(&bytes).unwrap();
    assert_eq!((v.rate, v.samples.len()), (24_000, 280));
    // It is the tone that was put in (mono mean of equal left and right), not the words or a shifted chunk.
    let peak = v.samples.iter().skip(28).take(100).map(|x| x.abs()).fold(0.0f32, f32::max);
    assert!((0.25..=0.45).contains(&peak), "peak {peak}");
    let mut old = bytes;
    old[4..8].copy_from_slice(&2u32.to_le_bytes());
    assert!(film::words::film_audio(&old).is_err(), "only FILM v3 is read");
    // Without words the same audio lies at sector 1.
    let out = Cursor::new(Vec::new());
    let mut w = FilmWriter::create(out, spec()).unwrap();
    w.write_chunk(0, 100, 1, &l, &r, &[0u8; 4]).unwrap();
    let (bare, _) = w.finish().unwrap();
    let bare = film::words::film_audio(&bare.into_inner()).unwrap();
    assert_eq!((bare.rate, bare.samples.len()), (24_000, 280));
}
