//! The file and the lines in it, described in format/speech.md.

use crate::sound::Sound;
use roomtool::sounds::encode;

pub const SECTOR: usize = 2048;
/// Values a second for the mouth.
pub const MOUTHS: u32 = 30;
/// Samples a second, unless asked for otherwise.
pub const RATE: u32 = 16000;
const VERSION: u32 = 1;
const HEAD: usize = 16;
/// The head and the mouth of a clip fit in one sector: 67 seconds.
pub const MOST_MOUTHS: usize = SECTOR - HEAD;

/// One packed line, whole sectors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip(Vec<u8>);

impl Clip {
    /// `mouth`: 0 to 1, `MOUTHS` a second; what is missing is shut. An error when the line is too long.
    pub fn pack(sound: &Sound, mouth: &[f32]) -> Result<Clip, String> {
        let samples = sound.to_i16();
        let count = (samples.len() * MOUTHS as usize).div_ceil(sound.rate as usize);
        if samples.is_empty() || count > MOST_MOUTHS {
            return Err(format!("{:.1} seconds; a line lasts at most {}", sound.seconds(), MOST_MOUTHS / MOUTHS as usize));
        }
        if !(4000..=32000).contains(&sound.rate) {
            return Err(format!("{} samples a second", sound.rate));
        }
        let packed = encode(&samples, false);
        let start = (HEAD + count).next_multiple_of(16);
        let mut out = vec![0; HEAD];
        out[4..8].copy_from_slice(&(samples.len() as u32).to_le_bytes());
        out[8..12].copy_from_slice(&(packed.len() as u32).to_le_bytes());
        out[12..14].copy_from_slice(&(sound.rate as u16).to_le_bytes());
        out[14..16].copy_from_slice(&(count as u16).to_le_bytes());
        out.extend((0..count).map(|i| (mouth.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8));
        out.resize(start, 0);
        out.extend(packed);
        out.resize(out.len().next_multiple_of(SECTOR), 0);
        Ok(Clip(out))
    }

    /// On the disc.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.0.len()
    }
}

/// The whole file. A clip's number is its place in `clips`.
#[must_use]
pub fn build(clips: &[Clip]) -> Vec<u8> {
    let table = (16 + 4 * (clips.len() + 1)).div_ceil(SECTOR);
    let mut out = b"SPCH".to_vec();
    out.extend([VERSION, clips.len() as u32, table as u32].iter().flat_map(|v| v.to_le_bytes()));
    let mut at = table;
    for c in clips {
        out.extend((at as u32).to_le_bytes());
        at += c.0.len() / SECTOR;
    }
    out.extend((at as u32).to_le_bytes());
    out.resize(table * SECTOR, 0);
    for (i, c) in clips.iter().enumerate() {
        let start = out.len();
        out.extend(&c.0);
        // So that the engine notices when it gets another line than it asked for.
        out[start..start + 4].copy_from_slice(&(i as u32).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{adpcm, babble};

    fn word(d: &[u8], at: usize) -> usize {
        u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn the_file_is_as_described() {
        let sounds: Vec<Sound> = (1..=3).map(|i| babble::line(i as f32 * 0.7, i).at_rate(RATE)).collect();
        let clips: Vec<Clip> = sounds.iter().map(|s| Clip::pack(s, &s.mouth()).unwrap()).collect();
        let f = build(&clips);
        assert_eq!((&f[..4], word(&f, 4), word(&f, 8), word(&f, 12)), (&b"SPCH"[..], 1, 3, 1));
        assert_eq!(f.len(), word(&f, 16 + 4 * 3) * SECTOR);
        for (i, s) in sounds.iter().enumerate() {
            let c = &f[word(&f, 16 + 4 * i) * SECTOR..word(&f, 20 + 4 * i) * SECTOR];
            let (samples, bytes) = (word(c, 4), word(c, 8));
            let (rate, mouths) = (word(c, 12) & 0xffff, word(c, 12) >> 16);
            assert_eq!((word(c, 0), samples, rate, bytes), (i, s.samples.len(), 16000, samples.div_ceil(28) * 16));
            assert_eq!(mouths, s.mouth().len());
            let start = (16 + mouths).next_multiple_of(16);
            assert!(c.len() - start - bytes < SECTOR);
            let q = adpcm::quality(&s.to_i16(), &adpcm::decode(&c[start..start + bytes]));
            assert!(q > 20.0, "{q:.1} dB");
        }
        assert_eq!(build(&[]).len(), SECTOR);
    }

    #[test]
    fn lines_that_do_not_fit_are_refused() {
        let long = |seconds: usize| Clip::pack(&Sound { rate: 4000, samples: vec![0.0; seconds * 4000] }, &[]).is_ok();
        assert!(long(67) && !long(68) && !long(0));
        assert!(Clip::pack(&Sound { rate: 44100, samples: vec![0.0; 9] }, &[]).is_err());
    }
}
