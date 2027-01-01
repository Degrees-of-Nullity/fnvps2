//! What a texture takes of the graphics memory: the numbers of `runtime/core/gsmem.h`.

/// Bytes of a texture of 8 bits with its palette; both sides are powers of two.
#[must_use]
pub fn texture(width: u32, height: u32) -> usize {
    let (across, down, row) = (width.div_ceil(16) - 1, height.div_ceil(16) - 1, (width / 128).max(1));
    let (x, y) = (across % 8, down % 4);
    let last = (down / 4 * row + across / 8) * 32 + ((x & 1) | (y & 1) << 1 | (x & 2) << 1 | (y & 2) << 2 | (x & 4) << 2);
    ((last + 1) * 256 + 1024) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order of the blocks in a page of 8-bit texels, as the manual draws it.
    const PAGE: [[u32; 8]; 4] = [[0, 1, 4, 5, 16, 17, 20, 21], [2, 3, 6, 7, 18, 19, 22, 23], [8, 9, 12, 13, 24, 25, 28, 29], [10, 11, 14, 15, 26, 27, 30, 31]];

    #[test]
    fn it_reaches_to_the_last_block() {
        for (w, h) in (3..9).flat_map(|w| (3..9).map(move |h| (1u32 << w, 1u32 << h))) {
            let block = |x: u32, y: u32| (y / 64 * (w / 128).max(1) + x / 128) * 32 + PAGE[(y % 64 / 16) as usize][(x % 128 / 16) as usize];
            let last = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| block(x, y)).max().unwrap();
            assert_eq!(texture(w, h), ((last + 1) * 256 + 1024) as usize, "{w} x {h}");
        }
    }
}
