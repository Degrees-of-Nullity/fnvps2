//! The demo's sounds, designed for this project and made by code, and their packing for the SPU2.
//! The file is described in format/sounds.md.

use std::f32::consts::TAU;

/// In the order of `Sound` in runtime/core/hear.h.
pub const NAMES: [&str; 14] = ["shot", "reload", "hit", "shatter", "enemy_shot", "pellet", "hurt", "wave", "beaten", "step0", "step1", "step2", "step3", "fire"];
const LOOPS: usize = 13;

/// Samples a second, and samples from -1 to 1.
pub struct Sound {
    pub rate: u32,
    pub samples: Vec<f32>,
}

/// The whole `SOUNDS.DAT`.
#[must_use]
pub fn build() -> Vec<u8> {
    let sounds = all();
    let start = (32 + 16 * sounds.len()).next_multiple_of(64);
    let (mut table, mut data) = (vec![], vec![]);
    for (i, s) in sounds.iter().enumerate() {
        let samples: Vec<i16> = s.samples.iter().map(|v| (v * 32767.0).round() as i16).collect();
        let packed = encode(&samples, i == LOOPS);
        table.extend([data.len() as u32, packed.len() as u32, s.rate, u32::from(i == LOOPS)]);
        data.extend(packed);
    }
    data.resize(data.len().next_multiple_of(64), 0);
    let mut out = b"SNDS".to_vec();
    for v in [1, sounds.len() as u32, start as u32, data.len() as u32, 0, 0, 0].iter().chain(&table) {
        out.extend(v.to_le_bytes());
    }
    out.resize(start, 0);
    out.extend(data);
    out
}

// ---- Packing: blocks of 16 bytes for 28 samples.

const FILTERS: [[i32; 2]; 5] = [[0, 0], [60, 0], [115, -52], [98, -55], [122, -60]];

/// SPU2 ADPCM. The end is filled with silence; a loop must be a whole number of blocks.
///
/// # Panics
/// When a loop is not a multiple of 28 samples.
#[must_use]
pub fn encode(samples: &[i16], loops: bool) -> Vec<u8> {
    assert!(!loops || samples.len().is_multiple_of(28), "a loop must fill its blocks");
    let blocks = samples.len().div_ceil(28).max(1);
    let mut before = [0; 2];
    let mut out = Vec::with_capacity(blocks * 16);
    for i in 0..blocks {
        let block: [i32; 28] = std::array::from_fn(|k| samples.get(i * 28 + k).map_or(0, |v| i32::from(*v)));
        // When a loop comes round, what came before is another: its first block must not look back.
        let filters = if loops && i == 0 { 1 } else { FILTERS.len() };
        let best = (0..filters).flat_map(|f| (0..=12).map(move |s| (f, s))).map(|(f, s)| pack(&block, before, f, s)).min_by_key(|p| p.error).unwrap();
        before = best.after;
        let (first, last) = (i == 0, i + 1 == blocks);
        out.push(best.shift as u8 | (best.filter as u8) << 4);
        out.push(if loops { 2 | u8::from(first) << 2 | u8::from(last) } else { u8::from(last) });
        out.extend(best.nibbles.chunks(2).map(|n| n[0] | n[1] << 4));
    }
    out
}

struct Packed {
    error: i64,
    filter: usize,
    shift: u32,
    nibbles: [u8; 28],
    after: [i32; 2],
}

fn pack(block: &[i32; 28], mut before: [i32; 2], filter: usize, shift: u32) -> Packed {
    let mut error = 0;
    let nibbles = block.map(|want| {
        let guess = (before[0] * FILTERS[filter][0] + before[1] * FILTERS[filter][1] + 32) >> 6;
        let n = ((((want - guess) << shift) + 2048) >> 12).clamp(-8, 7);
        let got = (guess + (n << 12 >> shift)).clamp(-32768, 32767);
        error += i64::from(want - got).pow(2);
        before = [got, before[0]];
        (n & 15) as u8
    });
    Packed { error, filter, shift, nibbles, after: before }
}

// ---- Making.

const RATE: u32 = 22050;
const FIRE_RATE: u32 = 16000;

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0 to 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// A resonance: what passes is a band around a frequency. `sharp` is the frequency over the width.
#[derive(Default)]
struct Band([f32; 2]);
impl Band {
    fn low_band_high(&mut self, input: f32, hz: f32, sharp: f32, rate: f32) -> [f32; 3] {
        // The trapezoidal state-variable filter; steady at any frequency below half the rate.
        let g = (std::f32::consts::PI * (hz / rate).min(0.45)).tan();
        let k = 1.0 / sharp;
        let a = 1.0 / (1.0 + g * (g + k));
        let high = (input - self.0[1] - (g + k) * self.0[0]) * a;
        let band = self.0[0] + g * high;
        let low = self.0[1] + g * band;
        self.0 = [band + g * high, low + g * band];
        [low, band * k, high]
    }
}

struct Take {
    rate: f32,
    out: Vec<f32>,
    random: Random,
}

impl Take {
    fn new(seconds: f32, seed: u32) -> Take {
        Take { rate: RATE as f32, out: vec![0.0; (seconds * RATE as f32) as usize], random: Random(seed.wrapping_mul(0x9e37_79b9) | 1) }
    }
    /// Adds a voice from a moment on; `f` gets the seconds since.
    fn add(&mut self, from: f32, mut f: impl FnMut(f32, &mut Random) -> f32) {
        let first = (from * self.rate) as usize;
        for (i, v) in self.out.iter_mut().enumerate().skip(first) {
            *v += f((i - first) as f32 / self.rate, &mut self.random);
        }
    }
    /// A tone that goes from one frequency to another and dies away.
    fn tone(&mut self, from: f32, level: f32, hz: [f32; 2], bend: f32, fade: f32) {
        let (rate, mut turn) = (self.rate, 0.0);
        self.add(from, |t, _| {
            turn += (hz[1] + (hz[0] - hz[1]) * (-t / bend).exp()) / rate;
            level * rise(t, 0.0008) * (-t / fade).exp() * (turn * TAU).sin()
        });
    }
    /// Noise through a band that goes from one frequency to another. `pick`: 0 below it, 1 the band, 2 above.
    fn noise(&mut self, from: f32, level: f32, pick: usize, hz: [f32; 2], bend: f32, sharp: f32, attack: f32, fade: f32) {
        let (rate, mut band) = (self.rate, Band::default());
        self.add(from, |t, r| {
            let hz = hz[1] + (hz[0] - hz[1]) * (-t / bend).exp();
            level * rise(t, attack) * (-t / fade).exp() * band.low_band_high(r.between(-1.0, 1.0), hz, sharp, rate)[pick]
        });
    }
    /// Something hard is struck: its own tones, the higher the shorter.
    fn struck(&mut self, from: f32, level: f32, hz: f32, ratios: &[f32], fade: f32) {
        for (i, r) in ratios.iter().enumerate() {
            let at = hz * r * self.random.between(0.985, 1.015);
            if at < self.rate * 0.45 {
                self.tone(from, level / (1.0 + i as f32 * 0.6), [at, at], 1.0, fade / (1.0 + 0.7 * (r - 1.0)));
            }
        }
    }
    /// To a peak, with a soft edge so that loud parts bend instead of break, and quiet at the end.
    fn done(mut self, peak: f32) -> Sound {
        let mean = self.out.iter().sum::<f32>() / self.out.len() as f32;
        let most = self.out.iter().fold(1e-9_f32, |m, v| m.max((v - mean).abs()));
        let count = self.out.len();
        let tail = count / 8;
        for (i, v) in self.out.iter_mut().enumerate() {
            let end = ((count - 1 - i) as f32 / tail as f32).min(1.0);
            let start = (i as f32 / 12.0).min(1.0);
            *v = ((*v - mean) / most * 1.4).tanh() / 1.4_f32.tanh() * peak * end * start;
        }
        Sound { rate: RATE, samples: self.out }
    }
}

fn rise(t: f32, attack: f32) -> f32 {
    (t / attack).min(1.0)
}

const CERAMIC: [f32; 5] = [1.0, 1.71, 2.43, 3.36, 4.52];

/// Every sound, in the order of `NAMES`.
#[must_use]
pub fn all() -> Vec<Sound> {
    let mut all = vec![shot(), reload(), hit(), shatter(), enemy_shot(), pellet(), hurt(), wave(), beaten()];
    all.extend((0..4).map(step));
    all.push(fire());
    all
}

/// A gulp of glaze driven out by air: a thump, a hiss that closes and a wet slap.
fn shot() -> Sound {
    let mut t = Take::new(0.46, 1);
    t.tone(0.0, 1.0, [230.0, 58.0], 0.035, 0.09);
    t.noise(0.0, 1.1, 0, [7000.0, 500.0], 0.05, 0.8, 0.001, 0.07);
    t.noise(0.012, 1.3, 1, [500.0, 1500.0], 0.05, 3.0, 0.006, 0.05);
    t.noise(0.05, 0.22, 2, [3000.0, 3000.0], 1.0, 0.7, 0.02, 0.1);
    t.done(0.97)
}

/// The jar comes off, glaze runs in, the jar is locked. As long as RELOAD_TIME in combat.h.
fn reload() -> Sound {
    let mut t = Take::new(1.3, 2);
    let click = |t: &mut Take, at: f32, level: f32, hz: f32| {
        t.struck(at, level, hz, &[1.0, 2.76, 5.4], 0.03);
        t.noise(at, level * 0.8, 1, [3800.0, 2600.0], 0.02, 1.2, 0.001, 0.012);
    };
    click(&mut t, 0.03, 0.8, 640.0);
    click(&mut t, 0.09, 0.5, 910.0);
    // Bubbles: each a short tone that rises.
    for i in 0..9 {
        let at = 0.3 + i as f32 * 0.075 + t.random.between(0.0, 0.03);
        let hz = t.random.between(230.0, 330.0) + i as f32 * 26.0;
        t.tone(at, 0.55, [hz, hz * 1.9], 0.05, 0.028);
    }
    t.noise(0.28, 0.16, 1, [900.0, 1700.0], 0.5, 1.5, 0.1, 0.5);
    click(&mut t, 1.06, 0.7, 520.0);
    click(&mut t, 1.12, 1.0, 760.0);
    t.done(0.9)
}

/// Fired clay is knocked: dull, with a chip that flies off.
fn hit() -> Sound {
    let mut t = Take::new(0.3, 3);
    t.struck(0.0, 1.0, 235.0, &[1.0, 2.3, 3.9], 0.05);
    t.noise(0.0, 1.0, 0, [4200.0, 700.0], 0.02, 0.8, 0.0008, 0.025);
    t.struck(0.018, 0.35, 1450.0, &CERAMIC, 0.045);
    t.done(0.95)
}

/// A big pot falls to pieces: a crack, then shards that land one after another.
fn shatter() -> Sound {
    let mut t = Take::new(1.25, 4);
    t.tone(0.0, 0.8, [150.0, 62.0], 0.04, 0.1);
    t.noise(0.0, 1.2, 2, [900.0, 2500.0], 0.1, 0.7, 0.0008, 0.055);
    t.struck(0.0, 0.8, 520.0, &CERAMIC, 0.12);
    for i in 0..34 {
        let part = i as f32 / 34.0;
        let at = 0.015 + 0.95 * part * part + t.random.between(0.0, 0.03);
        let hz = t.random.between(850.0, 3300.0);
        let fade = t.random.between(0.02, 0.07);
        let level = (0.62 - 0.45 * part) * t.random.between(0.5, 1.0);
        t.struck(at, level, hz, &CERAMIC, fade);
        t.noise(at, level * 0.5, 2, [2500.0, 2500.0], 1.0, 0.7, 0.0008, 0.008);
    }
    t.done(0.97)
}

/// The figures' guns are drier and higher than the player's: a spit of embers.
fn enemy_shot() -> Sound {
    let mut t = Take::new(0.36, 5);
    t.tone(0.0, 0.9, [760.0, 150.0], 0.03, 0.055);
    t.noise(0.0, 1.0, 1, [2600.0, 900.0], 0.04, 1.4, 0.001, 0.05);
    t.noise(0.03, 0.3, 2, [2200.0, 2200.0], 1.0, 0.7, 0.01, 0.07);
    t.done(0.95)
}

/// A pellet bursts on a wall.
fn pellet() -> Sound {
    let mut t = Take::new(0.2, 6);
    t.noise(0.0, 1.0, 1, [3600.0, 1300.0], 0.012, 1.0, 0.0006, 0.018);
    t.struck(0.0, 0.5, 1900.0, &CERAMIC, 0.03);
    t.tone(0.0, 0.5, [320.0, 140.0], 0.01, 0.025);
    t.done(0.9)
}

/// Felt more than heard: a blow to the body and a short singing in the ears.
fn hurt() -> Sound {
    let mut t = Take::new(0.5, 7);
    t.tone(0.0, 1.0, [170.0, 48.0], 0.04, 0.11);
    t.noise(0.0, 0.9, 0, [1500.0, 260.0], 0.03, 0.9, 0.001, 0.05);
    t.tone(0.02, 0.16, [1180.0, 1140.0], 0.2, 0.14);
    t.tone(0.02, 0.14, [1255.0, 1190.0], 0.2, 0.14);
    t.done(0.95)
}

/// A large fired bowl is struck twice.
fn wave() -> Sound {
    let mut t = Take::new(2.0, 8);
    for (at, level, hz) in [(0.0, 0.8, 196.0), (0.34, 1.0, 147.0)] {
        for (r, l) in [(1.0, 1.0), (1.006, 0.7), (2.32, 0.5), (3.87, 0.3), (5.63, 0.16)] {
            t.tone(at, level * l, [hz * r, hz * r], 1.0, 0.62 / (0.6 + 0.4 * r));
        }
        t.noise(at, level * 0.4, 0, [1800.0, 300.0], 0.03, 0.8, 0.001, 0.03);
    }
    t.done(0.92)
}

/// Three bowls, each lower, and the kiln's rumble under the last.
fn beaten() -> Sound {
    let mut t = Take::new(2.5, 9);
    for (at, hz) in [(0.0, 220.0), (0.36, 174.6), (0.76, 116.5)] {
        for (r, l) in [(1.0, 1.0), (1.011, 0.8), (2.35, 0.4), (3.9, 0.2)] {
            t.tone(at, 0.6 * l, [hz * r, hz * r * 0.97], 0.9, 0.75 / (0.6 + 0.4 * r));
        }
        t.noise(at, 0.3, 0, [1200.0, 250.0], 0.03, 0.8, 0.001, 0.04);
    }
    t.noise(0.76, 1.6, 0, [260.0, 70.0], 0.6, 0.9, 0.12, 0.6);
    t.done(0.95)
}

/// A sole on tile: heel, then the ball of the foot.
fn step(which: u32) -> Sound {
    let mut t = Take::new(0.19, 20 + which);
    let part = t.random.between(0.048, 0.07);
    let hz = [168.0, 189.0, 154.0, 177.0][which as usize];
    t.struck(0.0, 0.8, hz, &[1.0, 2.6, 4.4], 0.022);
    t.noise(0.0, 1.0, 1, [2300.0, 1100.0 + 90.0 * which as f32], 0.01, 1.0, 0.001, 0.011);
    t.noise(part, 0.5, 1, [1900.0, 900.0], 0.015, 0.9, 0.004, 0.018);
    t.noise(part + 0.01, 0.12, 2, [3500.0, 3500.0], 1.0, 0.7, 0.01, 0.02);
    t.done(0.9)
}

/// The kiln burns: a rumble that breathes, and crackling. It comes round without a seam, because
/// everything in it repeats: the noise, the filters that have heard it once before, the crackling.
fn fire() -> Sound {
    let rate = FIRE_RATE as f32;
    let count = (4.6 * rate) as usize / 28 * 28;
    let length = count as f32 / rate;
    let mut r = Random(0x1ead_beef);
    let noise: Vec<f32> = (0..count).map(|_| r.between(-1.0, 1.0)).collect();
    let mut out = vec![0.0; count];
    let (mut rumble, mut air) = (Band::default(), Band::default());
    for round in 0..2 {
        for i in 0..count {
            let turn = i as f32 / count as f32 * TAU;
            let breath = 1.0 + 0.24 * (turn * 3.0).sin() + 0.16 * (turn * 7.0 + 1.0).sin() + 0.1 * (turn * 17.0 + 2.0).sin();
            let low = rumble.low_band_high(noise[i], 105.0, 0.75, rate)[0];
            let high = air.low_band_high(noise[i], 620.0, 0.6, rate)[1];
            if round == 1 {
                out[i] = low * 2.1 * breath + high * 0.13 * breath * breath;
            }
        }
    }
    for _ in 0..62 {
        let first = (r.unit() * length * rate) as usize;
        let (hz, level, fade) = (r.between(900.0, 4200.0), r.unit().powi(3) * 0.75 + 0.06, r.between(0.0015, 0.007));
        for k in 0..(fade * 9.0 * rate) as usize {
            let t = k as f32 / rate;
            out[(first + k) % count] += level * (-t / fade).exp() * ((t * hz * TAU).sin() * 0.6 + r.between(-0.5, 0.5));
        }
    }
    let mean = out.iter().sum::<f32>() / count as f32;
    let most = out.iter().fold(0.0_f32, |m, v| m.max((v - mean).abs()));
    Sound { rate: FIRE_RATE, samples: out.iter().map(|v| ((v - mean) / most * 1.6).tanh() / 1.6_f32.tanh() * 0.9).collect() }
}
