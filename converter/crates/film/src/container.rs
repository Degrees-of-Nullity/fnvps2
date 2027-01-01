//! Writes and validates `FILM` v3 containers (`format/film.md`).

use crate::crc::{crc32, word_rot_sum};
use std::io::{self, Seek, SeekFrom, Write};

pub const SECTOR: usize = 2048;
pub const HEAD_BYTES: usize = 64;
pub const FILM_VERSION: u32 = 3;
pub const WORDS_VERSION: u32 = 1;
pub const WORDS_HEAD: usize = 32;
pub const WORD_TEXT: usize = 256;
pub const WORD_ENTRY: usize = 264;
pub const MAX_WORDS: usize = 64;
pub const FILM_KIND_MPEG2: u32 = 1;
pub const MAX_CHUNK_BYTES: usize = 768 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilmSpec {
    pub kind: u32,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub sample_rate: u32,
    pub channels: u32,
}

/// One spoken line of the opening: its time in the film and its letters (Windows-1252, no zero).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilmWord {
    pub from_ms: u32,
    pub to_ms: u32,
    pub text: Vec<u8>,
}

/// The exact used bytes of a `FWRD` v1 words block (without sector padding).
pub fn words_block(words: &[FilmWord]) -> Result<Vec<u8>, String> {
    if words.is_empty() { return Err("no words".into()); }
    if words.len() > MAX_WORDS { return Err(format!("{} lines, more than {MAX_WORDS}", words.len())); }
    let mut previous_to = 0u32;
    for (i, w) in words.iter().enumerate() {
        if w.from_ms >= w.to_ms { return Err(format!("line {} has bad time", i + 1)); }
        if i > 0 && w.from_ms < previous_to { return Err(format!("line {} overlaps or is out of order", i + 1)); }
        previous_to = w.to_ms;
        if w.text.is_empty() || w.text.len() > 255 { return Err(format!("line {} has {} letters", i + 1, w.text.len())); }
        if w.text.contains(&0) { return Err(format!("line {} text has a zero", i + 1)); }
    }
    let bytes = WORDS_HEAD + words.len() * WORD_ENTRY;
    let mut block = vec![0u8; bytes];
    block[0..4].copy_from_slice(b"FWRD");
    put_u32(&mut block, 4, WORDS_VERSION);
    put_u32(&mut block, 8, words.len() as u32);
    put_u32(&mut block, 12, bytes as u32);
    for (i, w) in words.iter().enumerate() {
        let at = WORDS_HEAD + i * WORD_ENTRY;
        put_u32(&mut block, at, w.from_ms);
        put_u32(&mut block, at + 4, w.to_ms);
        block[at + 8..at + 8 + w.text.len()].copy_from_slice(&w.text);
    }
    let crc = crc32(&block[WORDS_HEAD..]);
    put_u32(&mut block, 16, crc);
    Ok(block)
}

fn words_padded(words: &[FilmWord]) -> Result<(Vec<u8>, u32), String> {
    if words.is_empty() { return Ok((Vec::new(), 0)); }
    let block = words_block(words)?;
    let crc = u32::from_le_bytes(block[16..20].try_into().expect("four bytes"));
    let padded = block.len().next_multiple_of(SECTOR);
    let mut bytes = block;
    bytes.resize(padded, 0);
    Ok((bytes, crc))
}

pub struct FilmWriter<W: Write + Seek> {
    out: W,
    spec: FilmSpec,
    chunk_count: u32,
    frames: u32,
    max_chunk_bytes: u32,
    duration_ms: u32,
    total_bytes: u64,
    word_count: u32,
    words_bytes: u32,
    words_crc32: u32,
    words_to_ms: u32,
}

impl<W: Write + Seek> FilmWriter<W> {
    pub fn create(out: W, spec: FilmSpec) -> io::Result<Self> {
        Self::create_with_words(out, spec, &[])
    }

    /// Writes the header placeholder and, when present, the words block's own sectors behind it.
    pub fn create_with_words(mut out: W, spec: FilmSpec, words: &[FilmWord]) -> io::Result<Self> {
        let (block, crc) = words_padded(words).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        out.write_all(&[0u8; SECTOR])?;
        out.write_all(&block)?;
        Ok(Self {
            out, spec, chunk_count: 0, frames: 0, max_chunk_bytes: 0, duration_ms: 0,
            total_bytes: SECTOR as u64 + block.len() as u64,
            word_count: words.len() as u32,
            words_bytes: block.len() as u32,
            words_crc32: crc,
            words_to_ms: words.iter().map(|w| w.to_ms).max().unwrap_or(0),
        })
    }

    pub fn write_chunk(&mut self, pts_ms: u32, duration_ms: u32, video_frames: u32, audio_left: &[u8], audio_right: &[u8], video: &[u8]) -> io::Result<()> {
        assert_eq!(audio_left.len() % 16, 0, "SPU2 ADPCM must be 16-byte aligned");
        assert_eq!(audio_right.len() % 16, 0, "SPU2 ADPCM must be 16-byte aligned");
        let payload_len = audio_left.len() + audio_right.len() + video.len();
        let raw_len = HEAD_BYTES + payload_len;
        let padded = raw_len.next_multiple_of(SECTOR);
        assert!(padded <= MAX_CHUNK_BYTES, "chunk {padded} exceeds MAX_CHUNK_BYTES ({MAX_CHUNK_BYTES})");
        let mut payload_buf = Vec::with_capacity(payload_len);
        payload_buf.extend_from_slice(audio_left);
        payload_buf.extend_from_slice(audio_right);
        payload_buf.extend_from_slice(video);
        let sum = word_rot_sum(&payload_buf);

        let mut head = [0u8; HEAD_BYTES];
        head[0..4].copy_from_slice(b"FCHK");
        put_u32(&mut head, 4, self.chunk_count);
        put_u32(&mut head, 8, pts_ms);
        put_u32(&mut head, 12, duration_ms);
        put_u32(&mut head, 16, video_frames);
        put_u32(&mut head, 20, audio_left.len() as u32);
        put_u32(&mut head, 24, audio_right.len() as u32);
        put_u32(&mut head, 28, video.len() as u32);
        put_u32(&mut head, 32, padded as u32);
        put_u32(&mut head, 36, sum);

        self.out.write_all(&head)?;
        self.out.write_all(&payload_buf)?;
        let pad = padded - raw_len;
        if pad > 0 {
            self.out.write_all(&vec![0u8; pad])?;
        }
        self.chunk_count += 1;
        self.frames += video_frames;
        self.max_chunk_bytes = self.max_chunk_bytes.max(padded as u32);
        self.duration_ms = self.duration_ms.max(pts_ms.saturating_add(duration_ms));
        self.total_bytes += padded as u64;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<(W, FilmSummary)> {
        if self.total_bytes > u64::from(u32::MAX) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "film exceeds 4 GiB"));
        }
        if self.word_count > 0 && self.words_to_ms > self.duration_ms {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "words end after the film"));
        }
        let total = self.total_bytes as u32;
        let mut sector0 = [0u8; SECTOR];
        sector0[0..4].copy_from_slice(b"FILM");
        put_u32(&mut sector0, 4, FILM_VERSION);
        put_u32(&mut sector0, 8, self.spec.kind);
        put_u32(&mut sector0, 12, self.spec.width);
        put_u32(&mut sector0, 16, self.spec.height);
        put_u32(&mut sector0, 20, self.spec.fps_num);
        put_u32(&mut sector0, 24, self.spec.fps_den);
        put_u32(&mut sector0, 28, self.frames);
        put_u32(&mut sector0, 32, self.spec.sample_rate);
        put_u32(&mut sector0, 36, self.spec.channels);
        put_u32(&mut sector0, 40, self.chunk_count);
        put_u32(&mut sector0, 44, self.max_chunk_bytes);
        put_u32(&mut sector0, 48, total);
        put_u32(&mut sector0, 52, self.duration_ms);
        put_u32(&mut sector0, 60, if self.word_count > 0 { 1 } else { 0 });
        put_u32(&mut sector0, 64, self.words_bytes);
        put_u32(&mut sector0, 68, self.word_count);
        put_u32(&mut sector0, 72, self.words_crc32);
        let hcrc = crc32(&sector0);
        put_u32(&mut sector0, 56, hcrc);
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&sector0)?;
        self.out.seek(SeekFrom::End(0))?;
        let summary = FilmSummary {
            kind: self.spec.kind,
            frames: self.frames,
            chunk_count: self.chunk_count,
            max_chunk_bytes: self.max_chunk_bytes,
            total_bytes: total,
            duration_ms: self.duration_ms,
        };
        Ok((self.out, summary))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilmSummary {
    pub kind: u32,
    pub frames: u32,
    pub chunk_count: u32,
    pub max_chunk_bytes: u32,
    pub total_bytes: u32,
    pub duration_ms: u32,
}

/// Inserts a words block's sectors directly behind the header of a freshly written v3 film,
/// updating the header fields, total length and CRC. Empty `words` leaves it untouched.
pub fn insert_words(film: &mut Vec<u8>, words: &[FilmWord]) -> Result<(), String> {
    if words.is_empty() { return Ok(()); }
    if film.len() < SECTOR || &film[0..4] != b"FILM" { return Err("not a FILM container".into()); }
    let version = u32::from_le_bytes(film[4..8].try_into().expect("four bytes"));
    if version != FILM_VERSION { return Err("film is not version 3".into()); }
    let old_words = u32::from_le_bytes(film[60..64].try_into().expect("four bytes"));
    if old_words != 0 { return Err("film already has words".into()); }
    let duration_ms = u32::from_le_bytes(film[52..56].try_into().expect("four bytes"));
    for (i, w) in words.iter().enumerate() {
        if w.from_ms >= w.to_ms { return Err(format!("line {} has bad time", i + 1)); }
        if w.to_ms > duration_ms { return Err(format!("line {} ends after the film", i + 1)); }
    }
    let (block, crc) = words_padded(words)?;
    let old_len = film.len();
    let old_total = u32::from_le_bytes(film[48..52].try_into().expect("four bytes")) as usize;
    if old_total != old_len { return Err("film total_bytes does not match its length".into()); }
    let new_total = old_len.checked_add(block.len()).filter(|n| *n <= u32::MAX as usize).ok_or("film would exceed 4 GiB")?;
    if new_total > u32::MAX as usize { return Err("film would exceed 4 GiB".into()); }
    film.resize(new_total, 0);
    film.copy_within(SECTOR..old_len, SECTOR + block.len());
    film[SECTOR..SECTOR + block.len()].copy_from_slice(&block);
    put_u32(film, 48, new_total as u32);
    put_u32(film, 60, 1);
    put_u32(film, 64, block.len() as u32);
    put_u32(film, 68, words.len() as u32);
    put_u32(film, 72, crc);
    put_u32(film, 56, 0);
    let header_crc = crc32(&film[..SECTOR]);
    put_u32(film, 56, header_crc);
    Ok(())
}

fn put_u32(dst: &mut [u8], off: usize, v: u32) {
    dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
