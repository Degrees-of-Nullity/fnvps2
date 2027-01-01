//! Reading WAV files that are not packed.

use crate::sound::Sound;

/// Several channels become their mean.
pub fn read(file: &[u8]) -> Result<Sound, String> {
    if file.get(..4) != Some(b"RIFF") || file.get(8..12) != Some(b"WAVE") {
        return Err("no WAV file".into());
    }
    let word = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")));
    let half = |at: usize| file.get(at..at + 2).map(|b| usize::from(u16::from_le_bytes(b.try_into().expect("two bytes"))));
    let mut at = 12;
    let mut form = None;
    while let (Some(name), Some(size)) = (file.get(at..at + 4), word(at + 4)) {
        let (from, size) = (at + 8, size as usize);
        if name == b"fmt " {
            form = Some((half(from), half(from + 2), word(from + 4), half(from + 14)));
        }
        if name == b"data" {
            let Some((Some(1), Some(channels @ 1..), Some(rate @ 1..), Some(bits @ (8 | 16)))) = form else { return Err("a packed WAV file, or one without a form".into()) };
            // Some say more than there is.
            let data = &file[from.min(file.len())..from.saturating_add(size).min(file.len())];
            let values: Vec<f32> = match bits {
                8 => data.iter().map(|b| (f32::from(*b) - 128.0) / 128.0).collect(),
                _ => data.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect(),
            };
            let samples: Vec<f32> = values.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
            return if samples.is_empty() { Err("no samples".into()) } else { Ok(Sound { rate, samples }) };
        }
        at = from.saturating_add(size).saturating_add(size % 2);
    }
    Err("no samples".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(form: u16, channels: u16, bits: u16, says: u32, data: &[u8]) -> Vec<u8> {
        let mut out = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
        for v in [form, channels, 22050, 0, 0, 0, 0, bits] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(says.to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn channels_become_their_mean() {
        let s = read(&file(1, 2, 16, 8, &[0, 64, 0, 0, 0, 128, 0, 128])).unwrap();
        assert_eq!((s.rate, s.samples), (22050, vec![0.25, -1.0]));
        assert_eq!(read(&file(1, 1, 8, 2, &[128, 192])).unwrap().samples, [0.0, 0.5]);
    }

    #[test]
    fn what_is_damaged_is_read_to_its_end_or_refused() {
        assert_eq!(read(&file(1, 1, 16, 4000, &[0, 64, 9])).unwrap().samples, [0.5]);
        for bad in [file(2, 1, 4, 2, &[1, 2]), file(1, 0, 16, 2, &[1, 2]), file(1, 1, 16, 0, &[]), b"RIFF".to_vec(), vec![], b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff".to_vec()] {
            assert!(read(&bad).is_err());
        }
    }
}
