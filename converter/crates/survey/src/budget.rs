//! First-guess PS2 budget. These are design targets, not measurements: replace them once the
//! renderer has run on hardware.

/// Triangles in the whole room, before any culling.
pub const ROOM_TRIANGLES: u64 = 20_000;
/// VRAM left for textures: 4 MiB less two 16-bit colour buffers and a 16-bit Z at 512x448.
pub const TEXTURE_VRAM: u64 = 4 * 1024 * 1024 - 3 * 512 * 448 * 2;
/// Main memory for geometry.
pub const GEOMETRY_RAM: u64 = 8 * 1024 * 1024;
/// Longest texture side after conversion.
pub const TEXTURE_SIDE: u32 = 128;
/// Position 3x i16, UV 2x i16, colour 4x u8, padded.
const VERTEX_BYTES: u64 = 16;

/// Size of a texture as 8-bit indexed plus a 256-entry 32-bit palette, without mipmaps, scaled
/// down (keeping its shape) until its longest side fits.
pub fn texture_bytes(width: u32, height: u32) -> u64 {
    let (mut w, mut h) = (width.max(1), height.max(1));
    while w.max(h) > TEXTURE_SIDE {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    u64::from(w) * u64::from(h) + 1024
}

/// Unstripped worst case: three vertices for every triangle.
pub fn geometry_bytes(triangles: u64) -> u64 {
    triangles * 3 * VERTEX_BYTES
}

pub fn fits(triangles: u64, unique_triangles: u64, texture_bytes: u64) -> bool {
    triangles <= ROOM_TRIANGLES && geometry_bytes(unique_triangles) <= GEOMETRY_RAM && texture_bytes <= TEXTURE_VRAM
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_shrink_to_the_longest_side() {
        assert_eq!(texture_bytes(1024, 1024), 128 * 128 + 1024);
        assert_eq!(texture_bytes(1024, 256), 128 * 32 + 1024);
        assert_eq!(texture_bytes(64, 32), 64 * 32 + 1024);
        assert_eq!(texture_bytes(4096, 1), 128 + 1024);
    }

    #[test]
    fn vram_left_for_textures() {
        assert_eq!(TEXTURE_VRAM, 2_818_048);
    }

    #[test]
    fn every_limit_counts() {
        assert!(fits(ROOM_TRIANGLES, 1, TEXTURE_VRAM));
        assert!(!fits(ROOM_TRIANGLES + 1, 1, 0));
        assert!(!fits(1, 1, TEXTURE_VRAM + 1));
        assert!(!fits(1, GEOMETRY_RAM, 0));
    }
}
