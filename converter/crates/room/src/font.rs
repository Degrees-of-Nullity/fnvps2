//! Font file, version 1: writing. Layout in `format/font.md`.

use crate::file::gs_index;

/// From the space on, in the order of Windows-1252.
pub const CHARACTERS: usize = 224;

/// One character: its rectangle in the picture, and where that lies from the pen and the top of the line.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Glyph {
    pub x: u16,
    pub y: u8,
    pub width: u8,
    pub height: u8,
    pub left: i8,
    /// Less than zero for a few accents.
    pub top: i8,
    pub advance: u8,
}

pub struct Size {
    /// From one line to the next, and from a line's top down to where its letters stand.
    pub line: u32,
    pub base: u32,
    /// `CHARACTERS` of them.
    pub glyphs: Vec<Glyph>,
}

/// How much of a texel is covered, row by row.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub cover: Vec<u8>,
}

#[must_use]
pub fn write(picture: &Picture, sizes: &[Size]) -> Vec<u8> {
    let table = 32;
    let glyphs = table + sizes.len() * 16;
    let palette = (glyphs + sizes.len() * CHARACTERS * 8).next_multiple_of(16);
    let mut w = b"FONT".to_vec();
    let words = |w: &mut Vec<u8>, v: &[usize]| v.iter().for_each(|v| w.extend((*v as u32).to_le_bytes()));
    words(&mut w, &[1, sizes.len(), table, picture.width | picture.height << 16, 2, palette, palette + 1024]);
    for (i, s) in sizes.iter().enumerate() {
        words(&mut w, &[s.line as usize, s.base as usize, glyphs + i * CHARACTERS * 8, 0]);
    }
    for g in sizes.iter().flat_map(|s| &s.glyphs) {
        w.extend(g.x.to_le_bytes());
        w.extend([g.y, g.width, g.height, g.left as u8, g.top as u8, g.advance]);
    }
    w.resize(palette, 0);
    for i in 0..256 {
        // Half bright, which times a colour gives that colour.
        w.extend([128, 128, 128, (gs_index(i) as u8).div_ceil(2)]);
    }
    w.extend(&picture.cover);
    w.resize(w.len().next_multiple_of(16), 0);
    w
}
