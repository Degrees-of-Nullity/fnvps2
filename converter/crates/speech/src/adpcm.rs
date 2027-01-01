//! What the SPU2 makes of its blocks of 28 samples in 16 bytes, which format/sounds.md describes. Packing is `roomtool::sounds::encode`.

const BLOCK: usize = 16;
const SAMPLES: usize = 28;
const FILTERS: [[i32; 2]; 5] = [[0, 0], [60, 0], [115, -52], [98, -55], [122, -60]];

/// What the SPU2 makes of it.
#[must_use]
pub fn decode(blocks: &[u8]) -> Vec<i16> {
    let mut before = [0i32; 2];
    let mut out = Vec::with_capacity(blocks.len() / BLOCK * SAMPLES);
    for b in blocks.chunks_exact(BLOCK) {
        let (shift, k) = (b[0] & 15, FILTERS[usize::from(b[0] >> 4)]);
        for i in 0..SAMPLES {
            let n = i32::from((b[2 + i / 2] >> (4 * (i % 2))) << 4) << 24 >> 28;
            let v = ((n << 12 >> shift) + ((before[0] * k[0] + before[1] * k[1] + 32) >> 6)).clamp(-32768, 32767);
            before = [v, before[0]];
            out.push(v as i16);
        }
    }
    out
}

/// Signal over error in decibels.
#[must_use]
pub fn quality(want: &[i16], got: &[i16]) -> f64 {
    let (mut s, mut e) = (0.0, 1e-9);
    for (a, b) in want.iter().zip(got) {
        s += f64::from(*a).powi(2);
        e += (f64::from(*a) - f64::from(*b)).powi(2);
    }
    10.0 * (s / e).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_blocks() {
        let mut b = [0; 16];
        (b[2], b[3]) = (0x71, 0x8f);
        assert_eq!(decode(&b)[..5], [4096, 28672, -4096, -32768, 0]);
        // Filter 1 keeps 60/64 of the sample before.
        assert_eq!(decode(&[&b[..], &[0x1c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]].concat())[27..30], [0, 0, 0]);
        b[15] = 0x10;
        assert_eq!(decode(&[&b[..], &[0x1c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]].concat())[27..30], [4096, 3840, 3600]);
    }
}
