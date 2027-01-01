//! Small local verifier CLI for the `film` crate (`film synth`, `film bik`, `film extract-m2v`).

use film::mpeg2::{Mpeg2Encoder, Yuv420};
use film::{MPEG2_BITRATE, MPEG2_HEIGHT, MPEG2_WIDTH};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("synth") => {
            let out = args.get(1).ok_or("usage: film synth <out.m2v> [frames]")?;
            let frames: usize = args.get(2).map_or(Ok(30), |s| s.parse().map_err(|e| format!("{e}")))?;
            let (w, h) = (MPEG2_WIDTH, MPEG2_HEIGHT);
            let mut enc = Mpeg2Encoder::new(w, h, 30, MPEG2_BITRATE);
            let mut wtr = BufWriter::new(File::create(out).map_err(|e| e.to_string())?);
            let mut total = 0usize;
            let t0 = Instant::now();
            let mut rgba = vec![0u8; w * h * 4];
            for f in 0..frames {
                for y in 0..h {
                    for x in 0..w {
                        let p = (y * w + x) * 4;
                        let sx = (x + f * 5) % w;
                        let sy = (y + f * 3) % h;
                        rgba[p] = ((sx * 255) / w) as u8;
                        rgba[p + 1] = ((sy * 255) / h) as u8;
                        rgba[p + 2] = ((((sx >> 4) ^ (sy >> 4)) & 1) * 200) as u8;
                        rgba[p + 3] = 255;
                    }
                }
                let yuv = Yuv420::from_rgba(&rgba, w, h);
                let mut bytes = enc.encode_frame(&yuv);
                if f + 1 == frames {
                    Mpeg2Encoder::sequence_end(&mut bytes);
                }
                total += bytes.len();
                wtr.write_all(&bytes).map_err(|e| e.to_string())?;
            }
            wtr.flush().map_err(|e| e.to_string())?;
            let dt = t0.elapsed().as_secs_f64();
            let avg_kbps = (total as f64 * 8.0) / (frames as f64 / 30.0) / 1000.0;
            println!("synth: {frames} frames, {total} B ({avg_kbps:.0} kbps), {:.2} ms/frame", dt * 1000.0 / frames as f64);
            Ok(())
        }
        #[cfg(feature = "bik")]
        Some("bik") => {
            let src = Path::new(args.get(1).ok_or("usage: film bik <in.bik> <out.film> [mpeg2] [max_frames]")?);
            let dst = Path::new(args.get(2).ok_or("missing out.film")?);
            let kind = film::container::FILM_KIND_MPEG2;
            let max_frames = args.get(4).map(|s| s.parse::<u32>().map_err(|e| e.to_string())).transpose()?;
            let t0 = Instant::now();
            let out = File::create(dst).map_err(|e| e.to_string())?;
            let sum = film::bik::convert_bik(src, out, kind, max_frames)?;
            let dt = t0.elapsed().as_secs_f64();
            println!(
                "bik: kind={} frames={} chunks={} max_chunk={} total_bytes={} duration_ms={} elapsed={:.2}s ({:.2} ms/frame)",
                sum.kind,
                sum.frames,
                sum.chunk_count,
                sum.max_chunk_bytes,
                sum.total_bytes,
                sum.duration_ms,
                dt,
                if sum.frames > 0 { dt * 1000.0 / f64::from(sum.frames) } else { 0.0 }
            );
            Ok(())
        }
        Some("extract-m2v") => {
            let src = Path::new(args.get(1).ok_or("usage: film extract-m2v <in.film> <out.m2v>")?);
            let dst = Path::new(args.get(2).ok_or("missing out.m2v")?);
            let mut f = File::open(src).map_err(|e| e.to_string())?;
            let mut data = Vec::new();
            f.read_to_end(&mut data).map_err(|e| e.to_string())?;
            let u32_at = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
            let chunks = u32_at(40);
            let mut pos = 2048usize + u32_at(64);
            let mut out = BufWriter::new(File::create(dst).map_err(|e| e.to_string())?);
            for i in 0..chunks {
                if &data[pos..pos + 4] != b"FCHK" || u32_at(pos + 4) != i {
                    return Err(format!("bad chunk {i} at {pos}"));
                }
                let al = u32_at(pos + 20);
                let ar = u32_at(pos + 24);
                let vb = u32_at(pos + 28);
                let cb = u32_at(pos + 32);
                let v0 = pos + 64 + al + ar;
                out.write_all(&data[v0..v0 + vb]).map_err(|e| e.to_string())?;
                pos += cb;
            }
            out.flush().map_err(|e| e.to_string())?;
            println!("extracted {chunks} chunks to {}", dst.display());
            Ok(())
        }
        _ => Err("usage: film <synth|bik|extract-m2v> ...".into()),
    }
}
