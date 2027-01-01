//! Finding the spoken lines in the opening film's sound (`format/film.md`, law 40.1).
//!
//! The search uses only our own small FFT: both sounds become mono at 8 kHz in 300–3400 Hz, then
//! each voice is slid over the film with a normalised cross-correlation. A place counts only when
//! its likeness is at least 0.6 and at least twice the best other place more than half a second
//! away. Every voice must be found once, in order and without overlap; otherwise no words are
//! returned and one note says why.

use std::f64::consts::PI;

pub const SEARCH_RATE: u32 = 8000;
pub const BAND_LOW_HZ: f64 = 300.0;
pub const BAND_HIGH_HZ: f64 = 3400.0;
pub const MIN_LIKENESS: f64 = 0.6;
pub const MIN_GAP_MS: u32 = 500;
pub const MAX_LINES: usize = 64;
pub const MAX_LETTERS: usize = 255;

/// Mono samples at their own rate (`samples`, -1 to 1) as a talk's voice or a decoded film channel.
#[derive(Clone, Debug)]
pub struct Voice {
    pub rate: u32,
    pub samples: Vec<f32>,
}

/// Where one line lies in the film, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from_ms: u32,
    pub to_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub note: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.note) }
}

impl std::error::Error for Failure {}

fn fail<T>(note: impl Into<String>) -> Result<T, Failure> { Err(Failure { note: note.into() }) }

/// One complex FFT plan: radix-2, in place, with a precomputed cosine/sine table.
struct Fft {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Fft {
    fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n >= 2);
        let half = n / 2;
        let mut cos = Vec::with_capacity(half);
        let mut sin = Vec::with_capacity(half);
        for k in 0..half {
            let a = 2.0 * PI * k as f64 / n as f64;
            cos.push(a.cos() as f32);
            sin.push(a.sin() as f32);
        }
        Fft { n, cos, sin }
    }

    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        let n = self.n;
        debug_assert_eq!(re.len(), n);
        debug_assert_eq!(im.len(), n);
        // Bit reversal.
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { 1.0f32 } else { -1.0f32 };
        let mut len = 2usize;
        while len <= n {
            let half = len >> 1;
            let step = n / len;
            let mut base = 0usize;
            while base < n {
                for k in 0..half {
                    let wi = self.sin[k * step] * sign;
                    let wr = self.cos[k * step];
                    let a = base + k;
                    let b = a + half;
                    let xr = re[b];
                    let xi = im[b];
                    let tr = xr * wr - xi * wi;
                    let ti = xr * wi + xi * wr;
                    let ur = re[a];
                    let ui = im[a];
                    re[a] = ur + tr;
                    im[a] = ui + ti;
                    re[b] = ur - tr;
                    im[b] = ui - ti;
                }
                base += len;
            }
            len <<= 1;
        }
        if inverse {
            let scale = 1.0 / n as f32;
            for v in re.iter_mut() { *v *= scale; }
            for v in im.iter_mut() { *v *= scale; }
        }
    }
}

#[inline]
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// Windowed-sinc resampler to 8 kHz. Its cutoff is also the anti-alias low-pass of the band.
fn resample_to_search(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == 0 || samples.is_empty() { return Vec::new(); }
    let out_len = ((samples.len() as f64) * SEARCH_RATE as f64 / rate as f64).round().max(1.0) as usize;
    if rate == SEARCH_RATE {
        return samples.to_vec();
    }
    let fc_hz = BAND_HIGH_HZ.min(0.45 * rate as f64);
    let fc = fc_hz / rate as f64; // cycles per input sample
    // Twelve zero-crossings on each side of the sinc; enough for >80 dB stop band here.
    let half = ((12.0 * rate as f64) / (2.0 * fc_hz)).ceil().max(8.0) as usize;
    const PHASES: usize = 256;
    let taps = half * 2;
    let mut table = vec![0.0f32; PHASES * taps];
    for p in 0..PHASES {
        let frac = p as f64 / PHASES as f64;
        let row = &mut table[p * taps..(p + 1) * taps];
        let mut sum = 0.0f64;
        for j in 0..taps {
            let k = j as isize - half as isize;
            let x = k as f64 - frac;
            let ax = x.abs();
            let w = if ax >= half as f64 {
                0.0
            } else {
                // Blackman window.
                0.42 + 0.5 * (PI * ax / half as f64).cos() + 0.08 * (2.0 * PI * ax / half as f64).cos()
            };
            let h = 2.0 * fc * sinc(2.0 * fc * x) * w;
            row[j] = h as f32;
            sum += h;
        }
        // Unity gain at DC for every phase.
        if sum.abs() > 1e-12 {
            for v in row.iter_mut() { *v /= sum as f32; }
        }
    }
    let ratio = rate as f64 / SEARCH_RATE as f64;
    let mut out = Vec::with_capacity(out_len);
    let n = samples.len() as isize;
    for m in 0..out_len {
        let pos = m as f64 * ratio;
        let center = pos.floor() as isize;
        let frac = pos - center as f64;
        let p = ((frac * PHASES as f64).round() as usize).min(PHASES - 1);
        let row = &table[p * taps..(p + 1) * taps];
        let mut acc = 0.0f32;
        let start = center - half as isize;
        for (j, &h) in row.iter().enumerate() {
            let idx = start + j as isize;
            if idx >= 0 && idx < n {
                acc += samples[idx as usize] * h;
            }
        }
        out.push(acc);
    }
    out
}

fn highpass_300_twice(x: &mut [f32]) {
    let w0 = 2.0 * PI * BAND_LOW_HZ / SEARCH_RATE as f64;
    let (c, s) = (w0.cos(), w0.sin());
    let alpha = s / (2.0 * 0.7071067811865476);
    let a0 = 1.0 + alpha;
    let b0 = ((1.0 + c) * 0.5) / a0;
    let b1 = -(1.0 + c) / a0;
    let b2 = b0;
    let a1 = (-2.0 * c) / a0;
    let a2 = (1.0 - alpha) / a0;
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for v in x.iter_mut() {
            let x0 = *v;
            let y0 = (b0 as f32) * x0 + (b1 as f32) * x1 + (b2 as f32) * x2 - (a1 as f32) * y1 - (a2 as f32) * y2;
            x2 = x1; x1 = x0; y2 = y1; y1 = y0;
            *v = y0;
        }
    }
}

fn lowpass_3400(x: &mut [f32]) {
    let w0 = 2.0 * PI * BAND_HIGH_HZ / SEARCH_RATE as f64;
    let (c, s) = (w0.cos(), w0.sin());
    let alpha = s / (2.0 * 0.7071067811865476);
    let a0 = 1.0 + alpha;
    let b0 = ((1.0 - c) * 0.5) / a0;
    let b1 = (1.0 - c) / a0;
    let b2 = b0;
    let a1 = (-2.0 * c) / a0;
    let a2 = (1.0 - alpha) / a0;
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for v in x.iter_mut() {
        let x0 = *v;
        let y0 = (b0 as f32) * x0 + (b1 as f32) * x1 + (b2 as f32) * x2 - (a1 as f32) * y1 - (a2 as f32) * y2;
        x2 = x1; x1 = x0; y2 = y1; y1 = y0;
        *v = y0;
    }
}

fn prepare(samples: &[f32], rate: u32) -> Vec<f32> {
    let mut out = resample_to_search(samples, rate);
    if !out.is_empty() {
        highpass_300_twice(&mut out);
        lowpass_3400(&mut out);
    }
    out
}

fn energy(x: &[f32]) -> f64 { x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum() }

fn normalize_rms(x: &mut [f32]) -> f64 {
    let e = energy(x);
    if e <= 1e-18 { return 0.0; }
    let inv = 1.0 / (e / x.len().max(1) as f64).sqrt();
    for v in x.iter_mut() { *v = (f64::from(*v) * inv) as f32; }
    e
}

/// Parses the audio of a `FILM` v3 container into mono 24 kHz samples (mean of the stereo ADPCM).
/// Only used by the converter; the container itself is validated by its normal checks.
pub fn film_audio(film: &[u8]) -> Result<Voice, String> {
    if film.len() < 2048 || &film[..4] != b"FILM" { return Err("not a FILM container".into()); }
    let word = |at: usize| -> Result<u32, String> {
        film.get(at..at + 4).ok_or("film cut short")?.try_into().map(|b: [u8; 4]| u32::from_le_bytes(b)).map_err(|_| "film cut short".into())
    };
    if word(4)? != crate::container::FILM_VERSION { return Err("film is not version 3".into()); }
    let rate = word(32)?;
    let channels = word(36)?;
    let chunks = word(40)?;
    let words_sector = word(60)?;
    let words_bytes = word(64)?;
    if channels != 2 || rate == 0 { return Err("film audio is not stereo".into()); }
    if words_sector != 0 && words_sector != 1 { return Err("film words do not lie behind the head".into()); }
    let mut pos = (1usize + (words_bytes as usize / 2048)).checked_mul(2048).ok_or("film words too large")?;
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..chunks {
        if pos + 64 > film.len() || &film[pos..pos + 4] != b"FCHK" { return Err(format!("film chunk {i} is missing")); }
        let index = word(pos + 4)?;
        if index != i { return Err(format!("film chunk out of order at {i}")); }
        let al = word(pos + 20)? as usize;
        let ar = word(pos + 24)? as usize;
        let cb = word(pos + 32)? as usize;
        if pos + cb > film.len() || 64 + al + ar > cb { return Err(format!("film chunk {i} is cut short")); }
        left.extend_from_slice(&film[pos + 64..pos + 64 + al]);
        right.extend_from_slice(&film[pos + 64 + al..pos + 64 + al + ar]);
        pos += cb;
    }
    let dl = crate::adpcm::decode(&left);
    let dr = crate::adpcm::decode(&right);
    let n = dl.len().min(dr.len());
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        samples.push((f32::from(dl[i]) + f32::from(dr[i])) / (2.0 * 32768.0));
    }
    Ok(Voice { rate, samples })
}

/// Finds every voice in the film sound. On any doubt the result is one note and no words.
pub fn locate(film: &[f32], film_rate: u32, voices: &[Voice]) -> Result<Vec<Span>, Failure> {
    if voices.is_empty() { return fail("the opening has no lines to find"); }
    if voices.len() > MAX_LINES { return fail(format!("the opening has {} lines, more than {MAX_LINES}", voices.len())); }
    let mut film8 = prepare(film, film_rate);
    if film8.len() < 8 || energy(&film8) <= 1e-12 { return fail("the film's sound is silent"); }
    normalize_rms(&mut film8);

    let mut prepared: Vec<Vec<f32>> = Vec::with_capacity(voices.len());
    for (i, v) in voices.iter().enumerate() {
        if v.rate == 0 || v.samples.is_empty() { return fail(format!("line {} has no sound", i + 1)); }
        let mut p = prepare(&v.samples, v.rate);
        if p.len() < 8 || energy(&p) <= 1e-12 { return fail(format!("line {} is silent", i + 1)); }
        normalize_rms(&mut p);
        prepared.push(p);
    }
    let film_len = film8.len();
    let max_voice = prepared.iter().map(Vec::len).max().unwrap_or(0);
    if max_voice > film_len { return fail("a line is longer than the film's sound"); }
    let need = film_len + max_voice - 1;
    let nfft = need.next_power_of_two().max(16);
    let fft = Fft::new(nfft);

    // One film spectrum, reused for every voice.
    let mut film_re = vec![0.0f32; nfft];
    let mut film_im = vec![0.0f32; nfft];
    film_re[..film_len].copy_from_slice(&film8);
    fft.run(&mut film_re, &mut film_im, false);

    // Sliding film energy for each length is read from one prefix table of squares.
    let mut prefix = Vec::with_capacity(film_len + 1);
    prefix.push(0.0f64);
    let mut run = 0.0f64;
    for &v in &film8 {
        run += f64::from(v) * f64::from(v);
        prefix.push(run);
    }

    let gap_samples = ((u64::from(MIN_GAP_MS) * u64::from(SEARCH_RATE)) / 1000) as usize;
    let mut found: Vec<(usize, usize, f64, f64)> = Vec::with_capacity(prepared.len()); // lag, length, likeness, next best

    // Two voices are paired in one complex transform and one complex inverse: real part = A, imaginary = B.
    let mut pair = 0usize;
    while pair < prepared.len() {
        let first = pair;
        let second = if pair + 1 < prepared.len() { Some(pair + 1) } else { None };
        let mut zr = vec![0.0f32; nfft];
        let mut zi = vec![0.0f32; nfft];
        // Put reversed samples at the front: z[n] = rev_a[n] + i rev_b[n].
        for (k, &v) in prepared[first].iter().rev().enumerate() { zr[k] = v; }
        if let Some(s) = second {
            for (k, &v) in prepared[s].iter().rev().enumerate() { zi[k] = v; }
        }
        fft.run(&mut zr, &mut zi, false);

        // Build C = F * A + i * (F * B) in place, walking k and nfft-k together.
        // At self-conjugate points 0 and n/2, A and B are real.
        for k in 0..=nfft / 2 {
            let mk = (nfft - k) % nfft;
            let (zkr, zki, zmr, zmi) = (zr[k], zi[k], zr[mk], zi[mk]);
            // conj(Z[mk]) = (zmr, -zmi).
            let ar = (zkr + zmr) * 0.5;
            let ai = (zki - zmi) * 0.5;
            let br = (zki + zmi) * 0.5;
            let bi = -(zkr - zmr) * 0.5;
            let (fr, fi) = (film_re[k], film_im[k]);
            let pr = fr * ar - fi * ai;
            let pi_ = fr * ai + fi * ar;
            let qr = fr * br - fi * bi;
            let qi = fr * bi + fi * br;
            let cr = pr - qi;
            let ci = pi_ + qr;
            if k == mk {
                // A and B are real at these points, hence P and Q are Hermitian self-values real too.
                zr[k] = pr;
                zi[k] = qr;
            } else {
                zr[k] = cr;
                zi[k] = ci;
                // P[mk] = conj(P[k]), Q[mk] = conj(Q[k]), C[mk] = P[mk] + i Q[mk].
                zr[mk] = pr + qi;
                zi[mk] = -pi_ + qr;
            }
        }
        fft.run(&mut zr, &mut zi, true);

        for (slot, which) in [(first, false), (second.unwrap_or(first), true)] {
            if which && second.is_none() { continue; }
            let len = prepared[slot].len();
            let max_lag = film_len - len;
            let ev = energy(&prepared[slot]);
            // A first pass finds the best place; a second finds the best apart from it.
            let score_at = |t: usize| -> f64 {
                let idx = t + len - 1;
                let num = if which { f64::from(zi[idx]) } else { f64::from(zr[idx]) };
                let ef = prefix[t + len] - prefix[t];
                let den = (ef.max(0.0) * ev).sqrt();
                if den <= 1e-15 { f64::NEG_INFINITY } else { num / den }
            };
            let mut best = f64::NEG_INFINITY;
            let mut best_at = 0usize;
            for t in 0..=max_lag {
                let s = score_at(t);
                if s > best {
                    best = s;
                    best_at = t;
                }
            }
            let mut second_best = f64::NEG_INFINITY;
            for t in 0..=max_lag {
                if t.abs_diff(best_at) <= gap_samples { continue; }
                let s = score_at(t);
                if s > second_best {
                    second_best = s;
                }
            }
            found.push((best_at, len, best, if second_best == f64::NEG_INFINITY { -1.0 } else { second_best }));
        }
        pair += 2;
    }

    // Evaluate the rules in line order, naming the first reason.
    for (i, &(lag, _len, likeness, next)) in found.iter().enumerate() {
        if !likeness.is_finite() || likeness < MIN_LIKENESS {
            return fail(format!("line {}: likeness {:.2} at {:.2} s is below {:.2}", i + 1, likeness.max(0.0), lag as f64 / SEARCH_RATE as f64, MIN_LIKENESS));
        }
        if likeness < 2.0 * next {
            return fail(format!("line {}: likeness {:.2} at {:.2} s is not twice the next best {:.2} s", i + 1, likeness, lag as f64 / SEARCH_RATE as f64, next.max(0.0)));
        }
    }
    let mut spans = Vec::with_capacity(found.len());
    for (i, &(lag, len, _, _)) in found.iter().enumerate() {
        if i > 0 {
            let (prev_lag, prev_len, _, _) = found[i - 1];
            let prev_end = prev_lag + prev_len;
            if lag < prev_lag {
                return fail(format!("line {} is out of order before line {}", i + 1, i));
            }
            if lag < prev_end {
                return fail(format!("line {} overlaps line {}", i + 1, i));
            }
        }
        let from_ms = ((lag as f64 * 1000.0) / SEARCH_RATE as f64).round() as u32;
        let to_ms = (((lag + len) as f64 * 1000.0) / SEARCH_RATE as f64).round() as u32;
        spans.push(Span { from_ms, to_ms: to_ms.max(from_ms + 1) });
    }
    Ok(spans)
}
