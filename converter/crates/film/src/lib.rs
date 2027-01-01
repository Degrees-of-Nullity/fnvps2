//! Opening film converter and container format (`format/film.md`, laws `24.12` to `24.14`, `40.1` to `40.3`).
//! Pure Rust, deterministic output, zero external binaries shipped.

pub mod adpcm;
#[cfg(feature = "bik")]
pub mod bik;
pub mod container;
pub mod crc;
pub mod mpeg2;
pub mod words;

/// Target dimensions for `kind = 1` (MPEG-2 I-frame).
pub const MPEG2_WIDTH: usize = 640;
pub const MPEG2_HEIGHT: usize = 336;
pub const MPEG2_BITRATE: u32 = 8_000_000;
pub const AUDIO_RATE: u32 = 24_000;
pub const CHANNELS: u32 = 2;
pub const CHUNK_FRAMES: usize = 15; // 0.5 s at 30 fps
