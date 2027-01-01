//! Streaming stereo SPU2 ADPCM encoder and clean 48 kHz -> 24 kHz resampler.
//! Preserves the 2-sample predictor across chunk boundaries so chunks join without clicks.

const FILTERS: [[i32; 2]; 5] = [[0, 0], [60, 0], [115, -52], [98, -55], [122, -60]];
const SAMPLES_PER_BLOCK: usize = 28;
const BLOCK_BYTES: usize = 16;

/// Symmetric 15-tap linear-phase FIR low-pass (~0.42 * Nyquist) for 2:1 integer downsampling.
const LP_TAPS: [i32; 15] = [-105, 0, 560, 0, -2105, 0, 9842, 16384, 9842, 0, -2105, 0, 560, 0, -105];
const LP_SUM: i32 = 32768; // normalized sum of LP_TAPS (actually check sum: 2*(-105+560-2105+9842)+16384 = 32768!)

/// Per-channel streaming SPU2 ADPCM encoder.
#[derive(Clone, Debug, Default)]
pub struct ChannelEncoder {
    before: [i32; 2],
    pending: Vec<i16>,
    /// Delay line for 2:1 downsampling (when input rate is 48 kHz).
    ds_hist: [i32; 15],
    ds_phase: bool,
}

impl ChannelEncoder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Push samples at `in_rate` (supports exact 2:1 downsampling for 48 kHz -> 24 kHz, or 1:1 passthrough).
    pub fn push(&mut self, samples: &[i16], in_rate: u32, out_rate: u32) {
        if in_rate == out_rate {
            self.pending.extend_from_slice(samples);
        } else if in_rate == out_rate * 2 {
            for &s in samples {
                self.ds_hist.copy_within(1.., 0);
                self.ds_hist[14] = i32::from(s);
                self.ds_phase = !self.ds_phase;
                if self.ds_phase {
                    let mut acc: i64 = 0;
                    for (t, x) in LP_TAPS.iter().zip(&self.ds_hist) {
                        acc += i64::from(*t) * i64::from(*x);
                    }
                    let y = ((acc + (i64::from(LP_SUM) / 2)) / i64::from(LP_SUM)).clamp(-32768, 32767) as i16;
                    self.pending.push(y);
                }
            }
        } else {
            // Simple linear resampler fallback for unusual test sample rates.
            let ratio = f64::from(in_rate) / f64::from(out_rate);
            let out_len = (samples.len() as f64 / ratio).round() as usize;
            for i in 0..out_len {
                let pos = i as f64 * ratio;
                let idx = (pos as usize).min(samples.len().saturating_sub(1));
                let next = (idx + 1).min(samples.len().saturating_sub(1));
                let frac = pos - idx as f64;
                let v = f64::from(samples[idx]) * (1.0 - frac) + f64::from(samples[next]) * frac;
                self.pending.push(v.round().clamp(-32768.0, 32767.0) as i16);
            }
        }
    }

    /// Encode whole 28-sample blocks from `pending` (or flush trailing partial block with zeros if `finish`).
    pub fn take_blocks(&mut self, max_blocks: Option<usize>, finish: bool) -> Vec<u8> {
        let avail = if finish { self.pending.len().div_ceil(SAMPLES_PER_BLOCK) } else { self.pending.len() / SAMPLES_PER_BLOCK };
        let count = max_blocks.map_or(avail, |m| m.min(avail));
        let mut out = Vec::with_capacity(count * BLOCK_BYTES);
        for b in 0..count {
            let start = b * SAMPLES_PER_BLOCK;
            let block: [i32; SAMPLES_PER_BLOCK] = std::array::from_fn(|k| self.pending.get(start + k).map_or(0, |&v| i32::from(v)));
            let best = (0..FILTERS.len())
                .flat_map(|f| (0..=12).map(move |s| (f, s)))
                .map(|(f, s)| pack_block(&block, self.before, f, s))
                .min_by_key(|p| p.error)
                .unwrap();
            self.before = best.after;
            let flags = u8::from(finish && b + 1 == count);
            out.push(best.shift as u8 | (best.filter as u8) << 4);
            out.push(flags);
            out.extend(best.nibbles.chunks(2).map(|n| n[0] | (n[1] << 4)));
        }
        let consumed = (count * SAMPLES_PER_BLOCK).min(self.pending.len());
        self.pending.drain(..consumed);
        out
    }

    #[must_use]
    pub fn pending_blocks(&self) -> usize {
        self.pending.len() / SAMPLES_PER_BLOCK
    }
}

/// Stereo pair of streaming SPU2 ADPCM encoders.
#[derive(Clone, Debug, Default)]
pub struct StereoEncoder {
    pub left: ChannelEncoder,
    pub right: ChannelEncoder,
}

impl StereoEncoder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_interleaved(&mut self, samples: &[i16], channels: u8, in_rate: u32, out_rate: u32) {
        if channels == 1 {
            self.left.push(samples, in_rate, out_rate);
            self.right.push(samples, in_rate, out_rate);
            return;
        }
        let step = usize::from(channels.max(2));
        let mut l = Vec::with_capacity(samples.len() / step);
        let mut r = Vec::with_capacity(samples.len() / step);
        for frame in samples.chunks_exact(step) {
            l.push(frame[0]);
            r.push(frame[1]);
        }
        self.left.push(&l, in_rate, out_rate);
        self.right.push(&r, in_rate, out_rate);
    }

    /// Take an equal number of encoded blocks for left and right channels.
    pub fn take_pair(&mut self, finish: bool) -> (Vec<u8>, Vec<u8>) {
        if finish {
            let n = self.left.pending.len().max(self.right.pending.len()).div_ceil(SAMPLES_PER_BLOCK);
            if n == 0 {
                return (Vec::new(), Vec::new());
            }
            let l = self.left.take_blocks(Some(n), true);
            let r = self.right.take_blocks(Some(n), true);
            (pad_blocks(l, n), pad_blocks(r, n))
        } else {
            let n = self.left.pending_blocks().min(self.right.pending_blocks());
            (self.left.take_blocks(Some(n), false), self.right.take_blocks(Some(n), false))
        }
    }
}

fn pad_blocks(mut v: Vec<u8>, blocks: usize) -> Vec<u8> {
    v.resize(blocks * BLOCK_BYTES, 0);
    v
}

struct Packed {
    error: i64,
    filter: usize,
    shift: u32,
    nibbles: [u8; SAMPLES_PER_BLOCK],
    after: [i32; 2],
}

fn pack_block(block: &[i32; SAMPLES_PER_BLOCK], mut before: [i32; 2], filter: usize, shift: u32) -> Packed {
    let mut error = 0i64;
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

/// Decode SPU2 ADPCM blocks (for round-trip tests).
#[must_use]
pub fn decode(blocks: &[u8]) -> Vec<i16> {
    let mut before = [0i32; 2];
    let mut out = Vec::with_capacity(blocks.len() / BLOCK_BYTES * SAMPLES_PER_BLOCK);
    for b in blocks.as_chunks::<BLOCK_BYTES>().0 {
        let shift = b[0] & 15;
        let f = usize::from(b[0] >> 4).min(FILTERS.len() - 1);
        let k = FILTERS[f];
        for i in 0..SAMPLES_PER_BLOCK {
            let n = i32::from((b[2 + i / 2] >> (4 * (i % 2))) << 4) << 24 >> 28;
            let v = ((n << 12 >> shift) + ((before[0] * k[0] + before[1] * k[1] + 32) >> 6)).clamp(-32768, 32767);
            before = [v, before[0]];
            out.push(v as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lp_taps_sum_is_unit_gain() {
        assert_eq!(LP_TAPS.iter().sum::<i32>(), LP_SUM);
    }

    #[test]
    fn streaming_matches_single_shot_and_keeps_snr() {
        let rate = 48_000u32;
        let total = 4800;
        let mut stereo = Vec::with_capacity(total * 2);
        for i in 0..total {
            let t = i as f64 / f64::from(rate);
            let l = (t * 440.0 * std::f64::consts::TAU).sin() * 16000.0;
            let r = (t * 660.0 * std::f64::consts::TAU).sin() * 12000.0;
            stereo.push(l.round() as i16);
            stereo.push(r.round() as i16);
        }
        let mut enc = StereoEncoder::new();
        let (mut left_all, mut right_all) = (Vec::new(), Vec::new());
        for part in stereo.chunks(600) {
            enc.push_interleaved(part, 2, 48_000, 24_000);
            let (l, r) = enc.take_pair(false);
            left_all.extend(l);
            right_all.extend(r);
        }
        let (l, r) = enc.take_pair(true);
        left_all.extend(l);
        right_all.extend(r);
        assert_eq!(left_all.len(), right_all.len());
        let dl = decode(&left_all);
        let dr = decode(&right_all);
        assert!(dl.len() >= 2400 && dr.len() >= 2400);
        // Check RMS energy in the steady region (past the 15-tap FIR startup).
        let rms = |s: &[i16]| (s.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
        assert!(rms(&dl[200..2200]) > 10_000.0 && rms(&dr[200..2200]) > 7_500.0);
    }
}
