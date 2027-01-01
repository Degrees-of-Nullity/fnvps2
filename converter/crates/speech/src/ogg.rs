//! Unpacking Ogg Vorbis.

use crate::sound::Sound;
use lewton::{inside_ogg::OggStreamReader, samples::InterleavedSamples};
use std::error::Error;
use std::io::Cursor;

/// Several channels become their mean.
pub fn read(file: &[u8]) -> Result<Sound, Box<dyn Error>> {
    let mut r = OggStreamReader::new(Cursor::new(file))?;
    let (channels, rate) = (usize::from(r.ident_hdr.audio_channels), r.ident_hdr.audio_sample_rate);
    if channels == 0 || rate == 0 {
        return Err("no channels or no rate".into());
    }
    let mut samples = vec![];
    while let Some(p) = r.read_dec_packet_generic::<InterleavedSamples<f32>>()? {
        samples.extend(p.samples.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32));
    }
    // The last page says where the sound ends; its last block may go on for longer.
    if let Some(end) = r.get_last_absgp() {
        samples.truncate(end as usize);
    }
    if samples.is_empty() {
        return Err("no samples".into());
    }
    Ok(Sound { rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half a second of 440 Hz at half of full scale, 44,100 a second, two channels. Made with ffmpeg.
    const TONE: &[u8] = include_bytes!("../tests/tone.oga");

    #[test]
    fn a_tone_comes_out_as_it_went_in() {
        let s = read(TONE).unwrap();
        assert_eq!((s.rate, s.samples.len()), (44100, 22050));
        let (mut error, mut top) = (0.0f64, 0.0f32);
        for (i, v) in s.samples.iter().enumerate().skip(1000).take(20000) {
            error += (f64::from(*v) - 0.5 * (std::f64::consts::TAU * 440.0 * i as f64 / 44100.0).sin()).powi(2);
            top = top.max(v.abs());
        }
        assert!((error / 20000.0).sqrt() < 0.01 && (0.48..0.52).contains(&top), "{} {top}", (error / 20000.0).sqrt());
    }

    #[test]
    fn what_is_damaged_is_refused() {
        assert!(read(&[]).is_err());
        assert!(read(&[7; 5000]).is_err());
        assert!(read(&TONE[..200]).is_err());
    }
}
