//! Unpacking MP3, for music.

use crate::sound::Sound;
use std::error::Error;
use std::io::Cursor;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::{Hint, Probe};
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Skips leading ID3v2 tags: nothing in them is needed here, and the less is read of a file from elsewhere, the less can go wrong
/// (the reader of `symphonia-metadata` 0.5.5 panicked on a tag with bit `0x40` among its restrictions).
fn without_id3v2(mut bytes: &[u8]) -> &[u8] {
    while bytes.len() >= 10 && &bytes[..3] == b"ID3" && bytes[3] < 0xff && bytes[4] < 0xff && bytes[6..10].iter().all(|&b| b < 0x80) {
        let size = ((bytes[6] as usize) << 21) | ((bytes[7] as usize) << 14) | ((bytes[8] as usize) << 7) | (bytes[9] as usize);
        let footer = if bytes[3] == 4 && (bytes[5] & 0x10) != 0 { 10 } else { 0 };
        let Some(next) = 10usize.checked_add(size).and_then(|n| n.checked_add(footer)).and_then(|n| bytes.get(n..)) else {
            break;
        };
        bytes = next;
    }
    bytes
}

/// Several channels become their mean. The silence that a packer adds at both ends is taken off when the file says how long it is.
pub fn read(file: &[u8]) -> Result<Sound, Box<dyn Error>> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(without_id3v2(file).to_vec())), Default::default());
    let mut probe = Probe::default();
    probe.register_format::<symphonia::default::formats::MpaReader<'static>>();
    let mut format = probe.probe(Hint::new().with_extension("mp3"), source, FormatOptions::default(), MetadataOptions::default())?;
    let track = format.default_track(TrackType::Audio).ok_or("no sound in it")?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("no sound in it")?;
    let (id, mut decoder) = (track.id, symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default().gapless(true))?);
    let (mut samples, mut rate, mut plain) = (vec![], 0, Vec::<f32>::new());
    while let Some(packet) = format.next_packet()? {
        if packet.track_id != id {
            continue;
        }
        let part = decoder.decode(&packet)?;
        let (now, channels) = (part.spec().rate(), part.spec().channels().count());
        if rate != 0 && rate != now {
            return Err("its rate changes".into());
        }
        rate = now;
        part.copy_to_vec_interleaved(&mut plain);
        samples.extend(plain.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32));
    }
    if samples.is_empty() {
        return Err("no samples".into());
    }
    Ok(Sound { rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half a second of 440 Hz at half of full scale, 48,000 a second, two channels. Made with ffmpeg.
    const TONE: &[u8] = include_bytes!("../tests/tone.mpga");

    #[test]
    fn a_tone_comes_out_as_it_went_in() {
        let s = read(TONE).unwrap();
        assert_eq!((s.rate, s.samples.len()), (48000, 24000), "without the packer's silence");
        // The packer makes everything a twentieth quieter.
        let error: f64 = s.samples.iter().enumerate().skip(2000).take(20000).map(|(i, v)| (f64::from(*v) - 0.475 * (std::f64::consts::TAU * 440.0 * i as f64 / 48000.0).sin()).powi(2)).sum();
        assert!((error / 20000.0).sqrt() < 0.002, "{}", (error / 20000.0).sqrt());
    }

    #[test]
    fn what_is_damaged_is_refused() {
        assert!(read(&[]).is_err());
        assert!(read(&[7; 5000]).is_err());
        assert!(read(&TONE[..100]).is_err());
    }

    #[test]
    fn id3v2_restriction_bit_does_not_panic() {
        const CRASH: &[u8] = include_bytes!("../../../../fuzz/kept/sounds/sounds-crash-83da74a57d1351bc6e520612db386049c7c52b2f");
        assert!(read(&CRASH[1..]).is_err());

        let expected = read(TONE).unwrap();
        for flags in [0x40u8, 0x50u8] {
            let mut body = vec![0u8; 40];
            // ID3v2.4 extended header: syncsafe size 8, 1 flag byte, restrictions flag 0x10, length 1, restrictions 0x40.
            body[..8].copy_from_slice(&[0, 0, 0, 8, 1, 0x10, 1, 0x40]);
            // Decoy MPEG frames inside the tag body so skipping `without_id3v2` decodes the wrong audio.
            body.extend_from_slice(&TONE[..4000]);
            let n = body.len();
            let size = [((n >> 21) & 0x7f) as u8, ((n >> 14) & 0x7f) as u8, ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8];
            let mut tagged = vec![b'I', b'D', b'3', 4, 0, flags, size[0], size[1], size[2], size[3]];
            tagged.extend_from_slice(&body);
            if flags & 0x10 != 0 {
                tagged.extend_from_slice(&[b'3', b'D', b'I', 4, 0, flags, size[0], size[1], size[2], size[3]]);
            }
            tagged.extend_from_slice(TONE);
            assert_eq!(without_id3v2(&tagged).len(), TONE.len() - 44);
            assert_eq!(without_id3v2(&tagged), &TONE[44..]);
            let s = read(&tagged).unwrap();
            assert_eq!((s.rate, &s.samples), (expected.rate, &expected.samples));
        }

        // Truncated/oversized ID3v2 header must return Err without panicking.
        let mut oversized = vec![b'I', b'D', b'3', 4, 0, 0, 0, 0, 0x10, 0];
        oversized.extend_from_slice(&[0u8; 16]);
        assert!(read(&oversized).is_err());
    }
}
