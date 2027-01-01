//! Reads a Bink 1 video (`FNVIntro.bik`) via `infinitier_bik_decoder` and writes a `FILM` v3 container.

use crate::adpcm::StereoEncoder;
use crate::container::{FilmSpec, FilmSummary, FilmWriter, FILM_KIND_MPEG2};
use crate::mpeg2::{Mpeg2Encoder, Yuv420};
use crate::{AUDIO_RATE, CHANNELS, CHUNK_FRAMES, MPEG2_BITRATE, MPEG2_HEIGHT, MPEG2_WIDTH};
use infinitier_bik_decoder::{BikOutputFormat, BikPixels, BikStreamingDecoder};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const MAX_BINK_TRACKS: u32 = 16;
const MAX_BINK_FRAMES: u32 = 200_000;
const MAX_BINK_FRAME_BYTES: u32 = 16 * 1024 * 1024;

/// Pre-validates Bink v1 header limits and frame-table/audio-length bounds before handing bytes to
/// `infinitier_bik_decoder`, 0.0.14 and 0.1.0 alike (guards against `Vec::with_capacity(num_tracks)` OOM abort in
/// `container.rs:188` and unchecked `packet_buf[4..4 + aud_len]` slice panic in `streaming.rs:216-226`).
fn validate_bik_file(f: &mut File) -> Result<(), String> {
    let file_len = f.metadata().map_err(|e| format!("cannot stat Bink file: {e}"))?.len();
    if file_len < 44 {
        return Err("Bink file is truncated".into());
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| format!("seek failed: {e}"))?;
    let mut head = [0u8; 44];
    f.read_exact(&mut head).map_err(|e| format!("cannot read Bink header: {e}"))?;
    let sig = &head[0..4];
    if !matches!(sig, b"BIKb" | b"BIKf" | b"BIKg" | b"BIKh" | b"BIKi") {
        return Err("not a supported Bink v1 file".into());
    }
    let u32_at = |off: usize| u32::from_le_bytes(head[off..off + 4].try_into().unwrap());
    let frame_count = u32_at(8);
    let max_frame_size = u32_at(12);
    let width = u32_at(20);
    let height = u32_at(24);
    let fps_num = u32_at(28);
    let fps_den = u32_at(32);
    let num_tracks = u32_at(40);
    if frame_count == 0 || frame_count > MAX_BINK_FRAMES {
        return Err(format!("Bink frame_count {frame_count} out of range"));
    }
    if max_frame_size == 0 || max_frame_size > MAX_BINK_FRAME_BYTES || u64::from(max_frame_size) > file_len {
        return Err(format!("Bink max_frame_size {max_frame_size} out of range"));
    }
    if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
        return Err(format!("Bink dimensions {width}x{height} out of range"));
    }
    if fps_num == 0 || fps_den == 0 {
        return Err("Bink frame rate is zero".into());
    }
    if num_tracks > MAX_BINK_TRACKS {
        return Err(format!("Bink num_tracks {num_tracks} out of range"));
    }
    let table_off = 44u64 + u64::from(num_tracks) * 12;
    let index_bytes = (u64::from(frame_count) + 1) * 4;
    if table_off + index_bytes > file_len {
        return Err("Bink frame table exceeds file length".into());
    }
    f.seek(SeekFrom::Start(table_off)).map_err(|e| format!("seek frame table: {e}"))?;
    let mut raw = vec![0u8; index_bytes as usize];
    f.read_exact(&mut raw).map_err(|e| format!("read frame table: {e}"))?;
    let offsets: Vec<u32> = raw.as_chunks::<4>().0.iter().map(|&b| u32::from_le_bytes(b) & !1u32).collect();
    let end_sentinel = if offsets[frame_count as usize] == 0 { file_len } else { u64::from(offsets[frame_count as usize]) };
    if end_sentinel > file_len {
        return Err("Bink end offset exceeds file length".into());
    }
    let mut aud_hdr = [0u8; 4];
    for i in 0..frame_count as usize {
        let start = u64::from(offsets[i]);
        let end = if i + 1 == frame_count as usize { end_sentinel } else { u64::from(offsets[i + 1]) };
        if end < start || end > file_len {
            return Err(format!("Bink frame {i} bounds [{start}..{end}] invalid"));
        }
        let len = end - start;
        if len > u64::from(max_frame_size) {
            return Err(format!("Bink frame {i} exceeds max_frame_size"));
        }
        if num_tracks > 0 {
            if len < 4 {
                return Err(format!("Bink frame {i} audio header truncated"));
            }
            f.seek(SeekFrom::Start(start)).map_err(|e| format!("seek frame {i}: {e}"))?;
            f.read_exact(&mut aud_hdr).map_err(|e| format!("read frame {i} audio header: {e}"))?;
            let aud_len = u64::from(u32::from_le_bytes(aud_hdr));
            if 4 + aud_len > len {
                return Err(format!("Bink frame {i} audio length {aud_len} exceeds packet length {len}"));
            }
        }
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| format!("rewind Bink file: {e}"))?;
    Ok(())
}

/// Deterministic box downscaler for a single 8-bit plane (`sw x sh` with `stride` -> `dw x dh`).
/// Fast-paths exact 2:1 horizontal scaling (`1280->640`, `640->320`) without per-pixel division.
pub fn downsample_plane_into(src: &[u8], sw: usize, sh: usize, stride: usize, dst: &mut [u8], dw: usize, dh: usize) {
    assert_eq!(dst.len(), dw * dh);
    if (sw, sh) == (dw, dh) {
        for y in 0..dh {
            dst[y * dw..(y + 1) * dw].copy_from_slice(&src[y * stride..y * stride + dw]);
        }
        return;
    }
    if sw == dw * 2 {
        for dy in 0..dh {
            let sy0 = dy * sh / dh;
            let sy1 = ((dy + 1) * sh).div_ceil(dh).max(sy0 + 1).min(sh);
            let rows = (sy1 - sy0) as u32;
            let div = rows * 2;
            let half = div / 2;
            let out_row = &mut dst[dy * dw..(dy + 1) * dw];
            for (dx, out) in out_row.iter_mut().enumerate() {
                let x = dx * 2;
                let mut sum = 0u32;
                for sy in sy0..sy1 {
                    let row = &src[sy * stride..];
                    sum += u32::from(row[x]) + u32::from(row[x + 1]);
                }
                *out = ((sum + half) / div) as u8;
            }
        }
        return;
    }
    let xs: Vec<(usize, usize)> = (0..dw)
        .map(|dx| {
            let sx0 = dx * sw / dw;
            let sx1 = ((dx + 1) * sw).div_ceil(dw).max(sx0 + 1).min(sw);
            (sx0, sx1)
        })
        .collect();
    for dy in 0..dh {
        let sy0 = dy * sh / dh;
        let sy1 = ((dy + 1) * sh).div_ceil(dh).max(sy0 + 1).min(sh);
        let rows = (sy1 - sy0) as u32;
        let out_row = &mut dst[dy * dw..(dy + 1) * dw];
        for (dx, &(sx0, sx1)) in xs.iter().enumerate() {
            let count = rows * (sx1 - sx0) as u32;
            let mut sum = 0u32;
            for sy in sy0..sy1 {
                let row = &src[sy * stride..];
                for &px in &row[sx0..sx1] {
                    sum += u32::from(px);
                }
            }
            out_row[dx] = ((sum + count / 2) / count) as u8;
        }
    }
}

/// Converts a loose Bink file into a `FILM` v3 stream (`kind = 1` MPEG-2 I-frame), without a words block.
/// Reads `bik_path` strictly read-only. If `max_frames` is `Some(n)`, stops after `n` frames (for quick tests).
pub fn convert_bik<W: Write + Seek>(bik_path: &Path, out: W, kind: u32, max_frames: Option<u32>) -> Result<FilmSummary, String> {
    if kind != FILM_KIND_MPEG2 {
        return Err(format!("unsupported film kind {kind}"));
    }
    let mut f = File::open(bik_path).map_err(|e| format!("cannot open {}: {e}", bik_path.display()))?;
    validate_bik_file(&mut f)?;
    let name = bik_path.file_name().map_or_else(|| "FNVIntro.bik".to_string(), |n| n.to_string_lossy().into_owned());
    // Decode directly to codec-native planar YUV420p (zero RGBA round-trip, preserves BT.601 studio swing).
    let mut dec = catch_unwind(AssertUnwindSafe(|| {
        BikStreamingDecoder::new(BufReader::with_capacity(1 << 20, f), &name)
            .map(|d| d.with_output_format(BikOutputFormat::Yuv))
            .map_err(|e| format!("cannot read Bink header: {e}"))
    }))
    .map_err(|_| "cannot read Bink header: decoder panicked".to_string())??;

    let (sw, sh) = (dec.width() as usize, dec.height() as usize);
    if !(1..=8192).contains(&sw) || !(1..=8192).contains(&sh) {
        return Err(format!("video dimensions {sw}x{sh} out of range"));
    }
    let frame_us = dec.frame_duration_us().max(1);
    let fps_num = ((1_000_000.0 / frame_us as f64).round() as u32).clamp(1, 60);
    let (dw, dh) = (MPEG2_WIDTH, MPEG2_HEIGHT);
    let spec = FilmSpec { kind, width: dw as u32, height: dh as u32, fps_num, fps_den: 1, sample_rate: AUDIO_RATE, channels: CHANNELS };
    let mut writer = FilmWriter::create(out, spec).map_err(|e| format!("write header: {e}"))?;
    let mut audio = StereoEncoder::new();
    let mut mpeg = Mpeg2Encoder::new(dw, dh, fps_num, MPEG2_BITRATE);
    let mut yuv = Yuv420 { width: dw, height: dh, y: vec![0u8; dw * dh], cb: vec![0u8; (dw / 2) * (dh / 2)], cr: vec![0u8; (dw / 2) * (dh / 2)] };

    let mut frame_idx = 0u32;
    let mut chunk_start_ms = 0u32;
    let mut chunk_frames = 0u32;
    let mut chunk_video = Vec::with_capacity(512 * 1024);

    while max_frames.is_none_or(|m| frame_idx < m) {
        let Some(fr) = catch_unwind(AssertUnwindSafe(|| dec.next_frame()))
            .map_err(|_| format!("decode frame {frame_idx}: decoder panicked"))?
            .map_err(|e| format!("decode frame {frame_idx}: {e}"))?
        else {
            break;
        };
        for a in fr.audio {
            audio.push_interleaved(&a.samples, a.channels, a.sample_rate, AUDIO_RATE);
        }
        if let BikPixels::Yuv(vf) = fr.video.pixels {
            let (csw, csh) = (sw / 2, sh / 2);
            let (cdw, cdh) = (dw / 2, dh / 2);
            downsample_plane_into(&vf.y.data, sw, sh, vf.y.stride, &mut yuv.y, dw, dh);
            downsample_plane_into(&vf.u.data, csw, csh, vf.u.stride, &mut yuv.cb, cdw, cdh);
            downsample_plane_into(&vf.v.data, csw, csh, vf.v.stride, &mut yuv.cr, cdw, cdh);
            mpeg.encode_frame_into(&yuv, &mut chunk_video);
            chunk_frames += 1;
        }
        frame_idx += 1;
        if frame_idx.is_multiple_of(CHUNK_FRAMES as u32) {
            let dur_ms = (u64::from(frame_idx) * 1000 / u64::from(fps_num)) as u32 - chunk_start_ms;
            let (al, ar) = audio.take_pair(false);
            writer.write_chunk(chunk_start_ms, dur_ms, chunk_frames, &al, &ar, &chunk_video).map_err(|e| format!("write chunk: {e}"))?;
            chunk_start_ms += dur_ms;
            chunk_frames = 0;
            chunk_video.clear();
        }
    }

    Mpeg2Encoder::sequence_end(&mut chunk_video);
    let end_ms = (u64::from(frame_idx) * 1000 / u64::from(fps_num)) as u32;
    let (al, ar) = audio.take_pair(true);
    if chunk_frames > 0 || !chunk_video.is_empty() || !al.is_empty() {
        writer.write_chunk(chunk_start_ms, end_ms.saturating_sub(chunk_start_ms), chunk_frames, &al, &ar, &chunk_video).map_err(|e| format!("write final chunk: {e}"))?;
    }
    let (_, summary) = writer.finish().map_err(|e| format!("finish film: {e}"))?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn synth_bink(num_tracks: u32, aud_len: u32, frame_bytes: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"BIKi");
        let written_tracks = num_tracks.min(4);
        let header_end = 44 + (written_tracks as usize * 12) + 8;
        let file_size = header_end + frame_bytes.len();
        b.extend_from_slice(&((file_size - 8) as u32).to_le_bytes()); // file_size - 8
        b.extend_from_slice(&1u32.to_le_bytes()); // frame_count
        b.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes()); // max_frame_size
        b.extend_from_slice(&1u32.to_le_bytes()); // frame_count2
        b.extend_from_slice(&16u32.to_le_bytes()); // width
        b.extend_from_slice(&16u32.to_le_bytes()); // height
        b.extend_from_slice(&30u32.to_le_bytes()); // fps_num
        b.extend_from_slice(&1u32.to_le_bytes()); // fps_den
        b.extend_from_slice(&0u32.to_le_bytes()); // video_flags
        b.extend_from_slice(&num_tracks.to_le_bytes());
        for _ in 0..written_tracks {
            b.extend_from_slice(&1024u32.to_le_bytes()); // max audio pkt
        }
        for _ in 0..written_tracks {
            b.extend_from_slice(&48_000u16.to_le_bytes()); // sample_rate
            b.extend_from_slice(&0x2000u16.to_le_bytes()); // stereo flags
        }
        for _ in 0..written_tracks {
            b.extend_from_slice(&0u32.to_le_bytes()); // track id
        }
        let f0 = header_end as u32;
        b.extend_from_slice(&(f0 | 1).to_le_bytes()); // frame 0 keyframe offset
        b.extend_from_slice(&(file_size as u32).to_le_bytes()); // end sentinel
        let mut pkt = frame_bytes.to_vec();
        if num_tracks > 0 && pkt.len() >= 4 {
            pkt[0..4].copy_from_slice(&aud_len.to_le_bytes());
        }
        b.extend_from_slice(&pkt);
        b
    }

    #[test]
    fn downscales_2x_and_general_planes_deterministically() {
        let src = [10u8, 20, 30, 40, 0, 0, 50, 60, 70, 80, 0, 0];
        let mut dst = [0u8; 2];
        downsample_plane_into(&src, 4, 2, 6, &mut dst, 2, 1);
        assert_eq!(dst, [35, 55]);

        let mut dst2 = [0u8; 3];
        downsample_plane_into(&src, 4, 2, 6, &mut dst2, 3, 1);
        assert_eq!(dst2, [35, 45, 55]);
    }

    #[test]
    fn corrupt_bik_inputs_return_err_without_panicking() {
        let dir = std::env::temp_dir().join(format!("fnvps2_bik_fuzz_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cases = [
            // Unchecked packet_buf[4..4 + aud_len] slice in infinitier_bik_decoder streaming.rs:216-226
            synth_bink(1, 0x7fff_0000, &[0u8; 16]),
            // Truncated audio packet header (< 4 bytes)
            synth_bink(1, 0, &[0u8; 2]),
            // Excessive track count (would OOM abort in container.rs:188)
            synth_bink(0xffff_ffff, 0, &[]),
            // Empty / truncated header
            Vec::new(),
            b"BIKi".to_vec(),
        ];
        for (i, data) in cases.iter().enumerate() {
            let p = dir.join(format!("bad_{i}.bik"));
            std::fs::write(&p, data).unwrap();
            let res = convert_bik(&p, Cursor::new(Vec::new()), FILM_KIND_MPEG2, Some(2));
            assert!(res.is_err(), "case {i} unexpectedly succeeded");
        }
        // 200 deterministic mutated variants around the minimal Bink header.
        let base = synth_bink(1, 8, &[0u8; 32]);
        let mut rng = 0x1234_5678_9abc_def0u64;
        for i in 0..200 {
            let mut m = base.clone();
            for _ in 0..4 {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let idx = (rng as usize) % m.len();
                m[idx] = (rng >> 16) as u8;
            }
            let p = dir.join(format!("mut_{i}.bik"));
            std::fs::write(&p, &m).unwrap();
            let _ = convert_bik(&p, Cursor::new(Vec::new()), FILM_KIND_MPEG2, Some(2));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
