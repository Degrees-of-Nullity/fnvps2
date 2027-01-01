//! Standard IEEE CRC-32, matching `runtime/core/crc.h` bit-for-bit.

const HALF: [u32; 16] = [
    0x0000_0000, 0x1db7_1064, 0x3b6e_20c8, 0x26d9_30ac, 0x76dc_4190, 0x6b6b_51f4, 0x4db2_6158, 0x5005_713c,
    0xedb8_8320, 0xf00f_9344, 0xd6d6_a3e8, 0xcb61_b38c, 0x9b64_c2b0, 0x86d3_d2d4, 0xa00a_e278, 0xbdbd_f21c,
];

#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        c = (c >> 4) ^ HALF[(c & 15) as usize];
        c = (c >> 4) ^ HALF[(c & 15) as usize];
    }
    !c
}

/// Fast 32-bit word add + rotate-left by 1 bit checksum for `FILM` v2 chunk bodies (`#84`).
/// Matches `film_word_rot_sum()` in `runtime/core/film.cpp` bit-for-bit.
#[must_use]
pub fn word_rot_sum(data: &[u8]) -> u32 {
    let mut s = 0u32;
    let (chunks, rem) = data.as_chunks::<4>();
    for &c in chunks {
        s = s.wrapping_add(u32::from_le_bytes(c)).rotate_left(1);
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        s = s.wrapping_add(u32::from_le_bytes(tail)).rotate_left(1);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_standard_vector() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(word_rot_sum(b""), 0);
        // [1,0,0,0] -> (0+1)<<1 = 2; [2,0,0,0] -> (2+2)<<1 = 8; tail [3] -> (8+3)<<1 = 22.
        assert_eq!(word_rot_sum(&[1, 0, 0, 0, 2, 0, 0, 0, 3]), 22);
    }
}
