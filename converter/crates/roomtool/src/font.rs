//! Letters for the menus from an outline font: what `style` puts into the sheet.

use ab_glyph::{point, Font, FontRef, GlyphId, PxScale, ScaleFont};
use crate::style::{Cover, Letter, Letters};

/// IBM Plex Sans Condensed, medium. Its licence, the SIL Open Font License 1.1, is beside it.
pub const OURS: &[u8] = include_bytes!("../../../../assets/fonts/IBMPlexSansCondensed-Medium.ttf");

/// Heights of an em. With these the small letters of our font are 10 and 14 lines high and the capitals nearly 13.5 and
/// 19: edges on a line's border look sharp.
const HEIGHTS: [f32; 2] = [19.2, 27.0];
/// The picture has 512 dots where the screen has 640 pixels.
const NARROW: f32 = 512.0 / 640.0;

/// The character of a byte in Windows-1252. Bytes without one show a question mark.
pub fn character(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '?', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '?', 'Ž', '?', '?', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '?', 'ž', 'Ÿ',
    ];
    match byte {
        0x7f => '?',
        0xad => '-', // a place where a word may be divided: shown, as nothing here divides words
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

fn draw(font: &FontRef, id: GlyphId, height: f32, base: u32) -> Result<Letter, String> {
    // `PxScale` counts from the ascender to the descender, not in ems.
    let em = height * font.height_unscaled() / font.units_per_em().ok_or("the font has no size")?;
    let scale = PxScale { x: em * NARROW, y: em };
    let advance = font.as_scaled(scale).h_advance(id).round();
    // Whole dots make letters stand a little unevenly; a wider space keeps words apart all the same.
    let empty = Letter { advance: advance as u8 + 1, ..Letter::default() };
    // The left edge onto a dot's border, so that upright strokes there are sharp and the same letter always looks the same.
    let left = font.outline(id).map_or(0.0, |o| o.bounds.min.x * scale.x / font.height_unscaled());
    let Some(o) = font.outline_glyph(id.with_scale_and_position(scale, point(left.round() - left, base as f32))) else { return Ok(empty) };
    let b = o.px_bounds();
    let (w, h) = (b.width() as usize, b.height() as usize);
    let mut cover = vec![0u8; w * h];
    o.draw(|x, y, c| cover[y as usize * w + x as usize] = (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    // Rounding can leave an empty column or row at the border.
    let used: Vec<(usize, usize)> = (0..w * h).filter(|i| cover[*i] > 0).map(|i| (i % w, i / w)).collect();
    let range = |f: fn(&(usize, usize)) -> usize| Some((used.iter().map(f).min()?, used.iter().map(f).max()? + 1));
    let (Some((x0, x1)), Some((y0, y1))) = (range(|p| p.0), range(|p| p.1)) else { return Ok(empty) };
    let cut = (y0..y1).flat_map(|y| cover[y * w + x0..y * w + x1].to_vec()).collect();
    Ok(Letter { cover: Cover { width: x1 - x0, height: y1 - y0, cover: cut }, left: b.min.x as i32 + x0 as i32, top: b.min.y as i32 + y0 as i32, advance: advance as u8 })
}

/// Both heights, from a TrueType or OpenType font.
pub fn letters(outlines: &[u8]) -> Result<[Letters; 2], String> {
    let font = FontRef::try_from_slice(outlines).map_err(|e| e.to_string())?;
    let size = |height: f32| {
        // Room for accents on capitals above, and for tails below.
        let base = (height * 0.96).round() as u32;
        let letters = (32..=255u8).map(|byte| {
            let c = character(byte);
            let id = font.glyph_id(c);
            if id.0 == 0 { Err(format!("the font has no {c:?}")) } else { draw(&font, id, height, base) }
        });
        Ok::<_, String>(Letters { line: (height * 1.22).round() as u32, base, letters: letters.collect::<Result<_, _>>()? })
    };
    Ok([size(HEIGHTS[0])?, size(HEIGHTS[1])?])
}
