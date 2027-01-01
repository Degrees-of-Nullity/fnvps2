//! Recordings as samples: another rate, how loud.

use std::f64::consts::PI;

/// One channel, from -1 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Sound {
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate)
    }

    /// At another rate, without what the new one cannot hold.
    #[must_use]
    pub fn at_rate(&self, rate: u32) -> Sound {
        if rate == self.rate {
            return self.clone();
        }
        // A sinc under a Kaiser window. What is above 0.46 of the lower rate is gone at 0.5 of it.
        const CROSSINGS: f64 = 40.0;
        const BETA: f64 = 8.0;
        let (from, to) = (f64::from(self.rate), f64::from(rate));
        let cut = 2.0 * 0.475 * (to / from).min(1.0);
        let reach = CROSSINGS / cut;
        // The filter from its middle on, finely enough to take the nearest value.
        const FINE: f64 = 512.0;
        let filter: Vec<f32> = (0..=(reach * FINE) as usize + 1)
            .map(|i| {
                let x = i as f64 / FINE;
                let sinc = if i == 0 { 1.0 } else { (PI * cut * x).sin() / (PI * cut * x) };
                let w = (1.0 - (x / reach).powi(2)).max(0.0).sqrt();
                (cut * sinc * bessel(BETA * w) / bessel(BETA)) as f32
            })
            .collect();
        let count = (self.samples.len() as f64 * to / from).round().max(1.0) as usize;
        let samples = (0..count)
            .map(|i| {
                let at = i as f64 * from / to;
                let (low, high) = ((at - reach).ceil().max(0.0) as usize, ((at + reach).floor() as usize).min(self.samples.len() - 1));
                (low..=high).map(|k| self.samples[k] * filter[((k as f64 - at).abs() * FINE).round() as usize]).sum()
            })
            .collect();
        Sound { rate, samples }
    }

    #[must_use]
    pub fn to_i16(&self) -> Vec<i16> {
        self.samples.iter().map(|v| (v * 32767.0).round().clamp(-32768.0, 32767.0) as i16).collect()
    }

    /// How far a mouth that says this is open, `MOUTHS` values a second, 0 to 1.
    #[must_use]
    pub fn mouth(&self) -> Vec<f32> {
        let step = f64::from(self.rate) / f64::from(crate::clip::MOUTHS);
        let count = (self.samples.len() as f64 / step).ceil() as usize;
        let loud: Vec<f32> = (0..count)
            .map(|i| {
                let from = ((i as f64 - 0.5) * step).max(0.0) as usize;
                let to = (((i as f64 + 1.5) * step) as usize).min(self.samples.len());
                let part = &self.samples[from.min(to)..to];
                (part.iter().map(|v| v * v).sum::<f32>() / part.len().max(1) as f32).sqrt()
            })
            .collect();
        let mut sorted = loud.clone();
        sorted.sort_by(f32::total_cmp);
        // Against the loud parts of this very line, so that a whisper moves the lips too.
        let top = sorted[sorted.len() * 95 / 100].max(0.004);
        loud.iter().map(|v| ((v / top - 0.06) / 0.94).clamp(0.0, 1.0).sqrt()).collect()
    }
}

/// The modified Bessel function of order 0.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-12 {
        term *= (x / 2.0 / k).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hz: f64, count: usize) -> Sound {
        Sound { rate, samples: (0..count).map(|i| (0.8 * (2.0 * PI * hz * i as f64 / f64::from(rate)).sin()) as f32).collect() }
    }

    /// Signal over error in decibels, away from the ends.
    fn agree(a: &[f32], b: &[f32]) -> f64 {
        let (mut s, mut e) = (0.0, 1e-20);
        for (a, b) in a.iter().zip(b).skip(200).take(a.len() - 400) {
            s += f64::from(*a).powi(2);
            e += f64::from(a - b).powi(2);
        }
        10.0 * (s / e).log10()
    }

    #[test]
    fn another_rate_is_the_same_sound() {
        for (from, to) in [(44100, 16000), (44100, 22050), (44100, 11025), (24000, 16000), (11025, 16000)] {
            for part in [0.05, 0.3, 0.44] {
                let hz = part * f64::from(from.min(to));
                let got = tone(from, hz, from as usize).at_rate(to);
                assert_eq!(got.samples.len(), to as usize);
                let q = agree(&tone(to, hz, to as usize).samples, &got.samples);
                assert!(q > 50.0, "{from} to {to} at {hz} Hz: {q:.1} dB");
            }
        }
    }

    #[test]
    fn what_a_rate_cannot_hold_is_gone() {
        // At 9,000 Hz it would come back as 7,000.
        let got = tone(44100, 9000.0, 44100).at_rate(16000);
        assert!(got.samples[200..15800].iter().all(|v| v.abs() < 0.001));
    }

    #[test]
    fn the_mouth_opens_with_the_voice() {
        let mut s = tone(16000, 200.0, 48000);
        s.samples[16000..32000].fill(0.0);
        let m = s.mouth();
        assert_eq!(m.len(), 90);
        assert!(m[2..28].iter().all(|v| *v > 0.9) && m[32..58].iter().all(|v| *v == 0.0) && m[62..88].iter().all(|v| *v > 0.9), "{m:?}");
        assert!(Sound { rate: 16000, samples: vec![0.0; 8000] }.mouth().iter().all(|v| *v == 0.0));
    }
}
