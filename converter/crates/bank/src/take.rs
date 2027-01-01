//! One recording, cut and packed.

use roomtool::sounds::encode;
use speech::sound::Sound;

/// Samples a second to choose from. The effects' memory of the SPU2 holds 125 seconds of the highest.
pub const RATES: [u32; 4] = [8000, 11025, 16000, 22050];

/// A recording without the silence around it.
#[derive(Debug, Clone)]
pub struct Take {
    pub sound: Sound,
    /// Of what is in it, the part that is lost at each of `RATES`, in decibels below the whole.
    pub lost: [f32; 4],
}

impl Take {
    pub fn read(file: &[u8], ogg: bool) -> Option<Take> {
        let sound = if ogg { speech::ogg::read(file).ok()? } else { speech::wav::read(file).ok()? };
        Take::of(&sound)
    }

    /// None when there is nothing to hear.
    pub fn of(sound: &Sound) -> Option<Take> {
        Take::whole(cut(sound)?)
    }

    /// With the silence around it.
    pub fn whole(sound: Sound) -> Option<Take> {
        let whole: f32 = sound.samples.iter().map(|v| v * v).sum();
        if whole < 1e-8 * sound.samples.len() as f32 {
            return None;
        }
        let lost = RATES.map(|r| {
            if r >= sound.rate {
                return f32::NEG_INFINITY;
            }
            let back = sound.at_rate(r).at_rate(sound.rate);
            let off: f32 = sound.samples.iter().zip(&back.samples).map(|(a, b)| (a - b).powi(2)).sum();
            10.0 * (off / whole).max(1e-12).log10()
        });
        Some(Take { sound, lost })
    }

    /// The lowest rate that loses no more than so many decibels below the whole, or the highest that is allowed.
    #[must_use]
    pub fn rate(&self, (lost, most): (f32, u32)) -> u32 {
        RATES.into_iter().zip(self.lost).find(|r| r.1 <= lost).map_or(most, |r| r.0).min(most).min(self.sound.rate)
    }

    fn count(&self, rate: u32, longest: f32) -> usize {
        (self.sound.seconds().min(f64::from(longest)) * f64::from(rate)) as usize
    }

    /// Bytes of `packed`, about.
    #[must_use]
    pub fn size(&self, rate: u32, longest: f32) -> usize {
        self.count(rate, longest).div_ceil(28).max(1) * 16
    }

    /// What the SPU2 plays, faded out when it goes on for longer.
    #[must_use]
    pub fn packed(&self, rate: u32, longest: f32) -> Vec<u8> {
        let mut s = self.sound.at_rate(rate);
        let count = self.count(rate, longest).clamp(1, s.samples.len());
        let whole = count + 28 >= s.samples.len();
        s.samples.truncate(count);
        // A few thousandths of a second at the end of all, a third of what is cut.
        let fade = if whole { (rate as usize / 200).min(count) } else { count / 3 };
        for i in 0..fade {
            s.samples[count - 1 - i] *= (i as f32 / fade as f32).powi(2).min(1.0);
        }
        encode(&s.to_i16(), false)
    }
}

/// Without what is quieter than a hundredth of its loudest part at both ends.
fn cut(s: &Sound) -> Option<Sound> {
    let step = (s.rate as usize / 250).max(1);
    let loud: Vec<f32> = s.samples.chunks(step).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let top = loud.iter().copied().fold(0.0, f32::max);
    if top < 1e-4 {
        return None;
    }
    let first = loud.iter().position(|v| *v > top * 0.01)?;
    let last = loud.iter().rposition(|v| *v > top * 0.01)?;
    let samples = s.samples[first * step..((last + 1) * step).min(s.samples.len())].to_vec();
    Some(Sound { rate: s.rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;
    use speech::adpcm::decode;

    fn tone(hz: f32, before: usize, count: usize, after: usize) -> Sound {
        let mut samples = vec![0.0; before];
        samples.extend((0..count).map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / 44100.0).sin()));
        samples.resize(before + count + after, 0.0);
        Sound { rate: 44100, samples }
    }

    #[test]
    fn silence_around_it_is_cut() {
        let t = Take::of(&tone(440.0, 10000, 22050, 30000)).unwrap();
        assert!((t.sound.seconds() - 0.5).abs() < 0.01, "{}", t.sound.seconds());
        assert!(Take::of(&tone(440.0, 1000, 0, 0)).is_none());
    }

    #[test]
    fn a_dull_sound_needs_a_low_rate_only() {
        assert_eq!(Take::of(&tone(440.0, 0, 22050, 0)).unwrap().rate((-24.0, 22050)), 8000);
        assert_eq!(Take::of(&tone(4600.0, 0, 22050, 0)).unwrap().rate((-24.0, 22050)), 11025);
        assert_eq!(Take::of(&tone(9000.0, 0, 22050, 0)).unwrap().rate((-24.0, 22050)), 22050);
        assert_eq!(Take::of(&tone(9000.0, 0, 22050, 0)).unwrap().rate((-24.0, 11025)), 11025);
    }

    #[test]
    fn what_is_cut_ends_without_a_click() {
        let t = Take::of(&tone(440.0, 0, 88200, 0)).unwrap();
        let p = t.packed(11025, 1.0);
        assert_eq!(p.len(), t.size(11025, 1.0));
        let d = decode(&p);
        assert!(d[..2000].iter().any(|v| *v > 15000), "loud at first");
        assert!(d[10900..].iter().all(|v| v.abs() < 100), "and nothing at the end");
        assert_eq!(p[p.len() - 15], 1, "the last block stops the voice");
    }
}
