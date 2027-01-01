//! Made-up speech for tests and for discs of our own: a buzz through the resonances of vowels, in a
//! language that does not exist. No recording and no voice of anybody.

use crate::sound::Sound;
use std::f32::consts::TAU;

const VOWELS: [[f32; 3]; 5] = [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0]];

/// A line of about that length, from 0.5 seconds on. The same seed is the same line.
#[must_use]
pub fn line(seconds: f32, seed: u32) -> Sound {
    const RATE: u32 = 44100;
    let rate = RATE as f32;
    let mut random = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut unit = move || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        (random >> 8) as f32 / 16_777_216.0
    };
    let pitch = 95.0 + 110.0 * unit();
    let count = (seconds.max(0.5) * rate) as usize;
    let mut out = vec![0.0f32; count];
    let mut at = (0.05 * rate) as usize;
    let mut phase = 0.0;
    while at < count {
        let vowel = VOWELS[(unit() * 4.99) as usize];
        let (long, hiss, tune) = (0.11 + 0.17 * unit(), unit() < 0.35, 0.85 + 0.35 * unit());
        let mut state = [[0.0f32; 2]; 3];
        for i in 0..(long * rate) as usize {
            let Some(o) = out.get_mut(at + i) else { break };
            let t = i as f32 / rate;
            let level = (t / 0.03).min((long - t) / 0.05).clamp(0.0, 1.0);
            phase = (phase + pitch * tune * (1.0 - 0.3 * t) / rate).fract();
            // The pulse of the vocal cords, or breath before a syllable.
            let source = if hiss && t < 0.05 { 0.25 * (unit() - 0.5) } else { (1.0 - phase * 5.0).max(0.0) - 0.1 };
            for (s, hz) in state.iter_mut().zip(vowel) {
                let r = (-std::f32::consts::PI * 90.0 / rate).exp();
                let v = source * (1.0 - r) + 2.0 * r * (TAU * hz / rate).cos() * s[0] - r * r * s[1];
                *s = [v, s[0]];
                *o += v * level;
            }
        }
        at += ((long + if unit() < 0.2 { 0.25 } else { 0.02 }) * rate) as usize;
    }
    let top = out.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    out.iter_mut().for_each(|v| *v *= 0.8 / top);
    Sound { rate: RATE, samples: out }
}
