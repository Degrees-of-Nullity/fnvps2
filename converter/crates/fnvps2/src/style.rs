//! What the interface of the player's own copy looks like, laid out for our menus: letters, frame, pictures of things (`format/style.md`). Nothing of it is in this
//! repository. Where the player's copy lacks something, our own takes its place, and a thing without a picture has none.

use gamedata::{Game, Records};
use roomtool::style::{self, Colors, Cover, Letter, Letters, Page, Picture, Piece, Pieces, Style, SIGNS, VALUE};
use std::collections::BTreeMap;
use story::Kind;

/// What the disc says before its opening film, after New game and before the film: each page for its time in tenths of a second, a large sentence and
/// a small one under it (`format/style.md`). The small one may be missing. The words are the disc's, not the engine's: `kilnlight` writes none.
pub const PAGES: [(u32, &str, &str); 3] = [
    (25, "Your journey is about to begin.", ""),
    (50, "This is an unofficial fan project.", "Fallout: New Vegas was made by Obsidian Entertainment and published by Bethesda Softworks. This project is not affiliated with or endorsed by either of them."),
    (35, "Built with the help of NVForever,", "the open-source engine that showed us how the original works. Thank you."),
];

/// What this is, in small letters below the name that the player's own copy gives its title, and in its place where there is no picture of that.
pub const NAME: &str = "FNVPS2 - unofficial";
const FONT: &str = "monofonto_large";
/// Of a capital, small and large, and where the letters stand and how far it is to the next line: the same as with our own letters, so that the pages are the same.
const CAPITALS: [f32; 2] = [14.0, 20.0];
/// Dots of the picture in a pixel.
const NARROW: f32 = 0.8;
/// The colour of the original's letters, and two darker ones. It is chosen in its options, so no file of the game says it.
const COLORS: Colors = [
    [255, 182, 66, 128], [204, 148, 64, 128], [152, 112, 54, 128], // read, beside it, out of reach
    [255, 104, 76, 128], [255, 222, 150, 128], [255, 182, 66, 128], [120, 88, 42, 112],
    [14, 10, 6, 116], [70, 50, 20, 120], [8, 6, 4, 122],
    [255, 182, 66, 128], [14, 10, 6, 128], [92, 62, 18, 128], // selected
    [14, 10, 6, 84], [150, 16, 8, 128],
    SIGNS[0], SIGNS[1], SIGNS[2], SIGNS[3], SIGNS[4], SIGNS[5],
];
/// The records of attributes and of skills, one after the other in the order of their numbers: 5 to 11 and 32 to 45.
const VALUES: [(u32, std::ops::Range<u32>); 2] = [(0x3e8, 5..12), (0x4b0, 32..46)];

/// The style for a story with these forms, by number and kind, and what was not found.
pub fn make(game: &Game, records: &Records, forms: &[(u32, u8)]) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut missing = vec![];
    let ours = style::ours();
    let letters = letters(game, &ours.letters).unwrap_or_else(|e| {
        missing.push(format!("letters: {e}"));
        None
    });
    let hud = |name: &str| cover(game, &format!("interface\\hud\\{name}.dds"));
    let mut piece = |name: &str, own: Piece, make: &dyn Fn(Cover) -> Option<Piece>| {
        hud(name).and_then(|c| make(c).ok_or("it is empty".into())).unwrap_or_else(|e| {
            missing.push(format!("{name}: {e}"));
            own
        })
    };
    let p = ours.pieces;
    let fitted = |width: usize, height: usize| move |c: Cover| Some(Piece::edged(&c.tight(76)?.sized(width, height)));
    let pieces = Pieces {
        signs: p.signs,
        sight: piece("glow_crosshair", p.sight, &fitted(22, 18)),
        tick: piece("hud_tick_mark", p.tick, &fitted(3, 12)),
        // Once around in the whole width; only above and below there is nothing.
        strip: piece("glow_hud_comp_direction_strip", p.strip, &|mut c| {
            // Without its glow, which fills the letters up to 225 of 255; at this size nobody could read them.
            c.cover.iter_mut().for_each(|v| *v = v.saturating_sub(225).saturating_mul(9));
            let rows: Vec<usize> = (0..c.height).filter(|y| c.cover[y * c.width..][..c.width].iter().any(|v| *v > 76)).collect();
            let (first, last) = (*rows.first()?, *rows.last()?);
            Some(Piece::edged_within(c.part(0, first as isize, c.width, last + 1 - first).sized(512, 20).part(0, -2, 512, 24)))
        }),
        left: piece("glow_hud_left_seperatorglow", p.left, &fitted(171, 58)),
        right: piece("glow_hud_right_seperatorglow", p.right, &fitted(123, 58)),
    };
    // Things and marks by their forms, then attributes and skills by their numbers.
    let story_perks: std::collections::BTreeSet<u32> = forms.iter().filter(|f| f.1 == Kind::Perk as u8).map(|f| f.0).collect();
    let mut wanted: BTreeMap<u32, u32> = forms.iter().filter(|f| f.1 == Kind::Item as u8 || f.1 == Kind::Perk as u8).map(|f| (f.0, f.0)).collect();
    wanted.extend(VALUES.iter().flat_map(|(first, values)| values.clone().zip(*first..)).map(|(value, id)| (VALUE | value, id)));
    let mut kept: BTreeMap<String, Option<Picture>> = BTreeMap::new();
    let mut pictures = vec![];
    for (of, id) in wanted {
        if story_perks.contains(&id) && !chosen(records, id) {
            continue;
        }
        let Some(path) = icon(records, id) else { continue };
        let found = kept.entry(path).or_insert_with_key(|path| cover(game, path).ok().and_then(|c| Picture::of(0, &c)));
        match found {
            Some(p) => pictures.push(Picture { of, ..p.clone() }),
            None => missing.push(format!("the picture of {id:08X}")),
        }
    }
    let title = title(game).map_err(|e| missing.push(format!("title: {e}"))).ok();
    let aim_name = aim_name(records).unwrap_or_else(|| {
        missing.push(format!("aim name ({AIM_NAME_RECORD:08X})"));
        String::new()
    });
    let pages = PAGES.iter().map(|&(tenths, large, small)| Page { tenths, large: large.into(), small: small.into() }).collect();
    let style = Style { letters: letters.unwrap_or(ours.letters), pieces, colors: COLORS, names: [String::new(), NAME.into()], aim_name, title, pages, pictures };
    Ok((style.write()?, missing))
}

/// The picture behind the original's title, and its name.
fn title(game: &Game) -> Result<[room::Image; 2], String> {
    let read = |name: &str| game.picture(&format!("textures\\interface\\main\\{name}.dds"), 1024);
    // The original draws the first one wider than it is stored; its middle, as wide as our picture.
    let (behind, name) = (read("main_background")?, read("main_title")?);
    let sized = |p: &gamedata::Picture, from: f32, wide: f32, width: usize, height: usize| {
        let channel = |k: usize| {
            // Of what covers nothing the colour does not count.
            let cover = p.rgba.iter().map(|t| if k == 3 { t[3] } else { (u32::from(t[k]) * u32::from(t[3]) / 255) as u8 }).collect();
            let whole = Cover { width: p.width as usize, height: p.height as usize, cover };
            whole.sampled([from * p.width as f32, 0.0], [wide * p.width as f32 / width as f32, p.height as f32 / height as f32], width, height).cover
        };
        let [r, g, b, a] = [0, 1, 2, 3].map(channel);
        let whole = |v: u8, a: u8| if a == 0 { 0 } else { (u32::from(v) * 255 / u32::from(a)).min(255) as u8 };
        room::Image::from_fn(width as u32, height as u32, |x, y| {
            let i = y as usize * width + x as usize;
            [whole(r[i], a[i]), whole(g[i], a[i]), whole(b[i], a[i]), a[i]]
        })
    };
    // The name ends where the lines below it do: what is empty at its right goes to its left.
    let covered = |x: u32| (0..name.height).any(|y| name.rgba[(y * name.width + x) as usize][3] > 32);
    let end = (0..name.width).rev().find(|&x| covered(x)).map_or(name.width, |x| x + 1);
    let from = end as f32 / name.width as f32 - 1.0;
    Ok([sized(&behind, 0.166, 0.715, 512, 256), sized(&name, from, 1.0, 256, 64)])
}

/// How much of each texel a picture under `textures\` covers.
fn cover(game: &Game, path: &str) -> Result<Cover, String> {
    let p = game.picture(&format!("textures\\{path}"), 1024)?;
    Ok(Cover { width: p.width as usize, height: p.height as usize, cover: p.rgba.iter().map(|p| p[3]).collect() })
}

/// Whether the player can choose this mark, so that a page shows it: byte 3 of its data says so, and byte 4 that it is hidden.
fn chosen(records: &Records, id: u32) -> bool {
    let mut shown = false;
    let Some(record) = records.find(id) else { return false };
    let _ = record.fields(|kind, bytes| {
        if kind == b"DATA" && bytes.len() == 5 {
            shown = bytes[3] != 0 && bytes[4] == 0;
        }
    });
    shown
}

/// Message record carrying only the short aimed-fire mode name in its `FULL` field (`#213.2`).
const AIM_NAME_RECORD: u32 = 0x0000_017d;

/// Reads the optional short aimed-fire mode name from `MESG 0000017D` (`FULL`).
fn aim_name(records: &Records) -> Option<String> {
    let mut found = None;
    let _ = records.find(AIM_NAME_RECORD)?.fields(|kind, bytes| {
        if kind == b"FULL" && found.is_none() {
            found = clean_aim_name(bytes);
        }
    });
    found
}

fn clean_aim_name(bytes: &[u8]) -> Option<String> {
    let raw = bytes.split(|&b| b == 0).next()?;
    let s = std::str::from_utf8(raw).ok()?.trim();
    (!s.is_empty() && s.is_ascii() && s.len() < style::AIM_NAME).then(|| s.to_string())
}

/// The first picture that the record names.
fn icon(records: &Records, id: u32) -> Option<String> {
    let mut path = None;
    let _ = records.find(id)?.fields(|kind, bytes| {
        if kind == b"ICON" && path.is_none() {
            path = Some(bytes.iter().take_while(|b| **b != 0).map(|b| char::from(*b).to_ascii_lowercase()).collect::<String>().replace('/', "\\"));
        }
    });
    path.filter(|p| !p.is_empty())
}

/// A file of letters: from byte 296 on 14 floats for each, of which are used: 1 and 2 the corner in the sheet as a part of its sides, 9 and 10 the size, 11 and 12 the
/// space before and after, 13 the height above the line. The sheet: two sides, then red, green, blue, alpha.
fn letters(game: &Game, ours: &[Letters; 2]) -> Result<Option<[Letters; 2]>, String> {
    let table = game.bytes(&format!("textures\\fonts\\{FONT}.fnt"))?;
    let sheet = game.bytes(&format!("textures\\fonts\\{FONT}_0_lod_a.tex"))?;
    let word = |d: &[u8], at: usize| d.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes"))).ok_or("cut short");
    let (width, height) = (word(&sheet, 0)? as usize, word(&sheet, 4)? as usize);
    if width > 4096 || height > 4096 || sheet.len() < 8 + width * height * 4 || table.len() < 296 + 256 * 56 {
        return Err("cut short".into());
    }
    let sheet = Cover { width, height, cover: sheet[8..8 + width * height * 4].chunks(4).map(|t| t[3]).collect() };
    let of = |code: u8, k: usize| f32::from_bits(word(&table, 296 + usize::from(code) * 56 + k * 4).unwrap_or(0));
    let there = |code: u8| of(code, 9) >= 1.0 && of(code, 10) >= 1.0;
    if !there(b'H') || of(b'H', 13) < 1.0 {
        return Err("there is no H".into());
    }
    let size = |capital: f32, own: &Letters| {
        let k = capital / of(b'H', 13);
        let letter = |byte: u8| {
            // It has only straight quotes and one dash; what it lacks altogether is taken from our own letters.
            let code = match byte {
                0x91 | 0x92 => b'\'',
                0x93 | 0x94 => b'"',
                0x96 | 0x97 | 0xad => b'-',
                0xa0 => b' ',
                _ => byte,
            };
            if !there(code) && code != b' ' {
                let l = &own.letters[usize::from(byte) - 32];
                return Letter { cover: l.cover.clone(), ..*l };
            }
            let advance = ((of(code, 9) + of(code, 11) + of(code, 12)) * k * NARROW).round().clamp(1.0, 60.0) as u8;
            if code == b' ' {
                return Letter { advance, ..Letter::default() };
            }
            let corner = [of(code, 1) * width as f32, of(code, 2) * height as f32].map(f32::round);
            let whole = sheet.part(corner[0] as isize, corner[1] as isize, of(code, 9).min(200.0) as usize, of(code, 10).min(200.0) as usize);
            // From the line up to its upper edge in whole lines, so that all stand on the line; its left edge on a dot.
            let (up, step) = (of(code, 13) * k, [1.0 / (k * NARROW), 1.0 / k]);
            let top = up.ceil();
            let (w, h) = ((whole.width as f32 / step[0]).ceil() as usize, (whole.height as f32 / step[1] + top - up).ceil() as usize);
            let left = (of(code, 11) * k * NARROW).round();
            let c = whole.sampled([0.0, (up - top) * step[1]], step, w, h);
            // What is nearly nothing would only take room.
            let Some(([x, y], cover)) = c.within(12) else { return Letter { advance, ..Letter::default() } };
            Letter { cover, left: left as i32 + x as i32, top: own.base as i32 - top as i32 + y as i32, advance }
        };
        Letters { line: own.line, base: own.base, letters: (32..=255).map(letter).collect() }
    };
    Ok(Some([size(CAPITALS[0], &ours[0]), size(CAPITALS[1], &ours[1])]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_aim_name_accepts_short_ascii_and_rejects_bad_values() {
        assert_eq!(clean_aim_name(b"SLOW\0"), Some("SLOW".into()));
        assert_eq!(clean_aim_name(b"  S.T.A.\0"), Some("S.T.A.".into()));
        assert_eq!(clean_aim_name(b"\0"), None);
        assert_eq!(clean_aim_name(b"   \0"), None);
        assert_eq!(clean_aim_name(b"TOO_LONG_NAME\0"), None);
        assert_eq!(clean_aim_name(&[0x80, b'A', 0]), None);
    }

    #[test]
    fn every_page_of_the_disc_fits_in_its_lines() {
        const EDGE: [u32; 2] = [48, 592];
        let letters = style::ours().letters;
        for &(tenths, large, small) in &PAGES {
            let (above, below) = (roomtool::loads::wrap_lines(&letters[1], large.as_bytes(), (EDGE[1] - EDGE[0]) as u16), roomtool::loads::wrap_lines(&letters[0], small.as_bytes(), (EDGE[1] - EDGE[0]) as u16));
            assert!((10..=600).contains(&tenths), "{tenths} tenths of a second");
            assert!(above >= 1 && above <= 2, "{large:?} in {above} lines");
            assert!(below <= 3, "{small:?} in {below} lines (must not exceed 3 per #213.1)");
        }
        let written = Style { pages: PAGES.iter().map(|&(tenths, large, small)| Page { tenths, large: large.into(), small: small.into() }).collect(), ..style::ours() }.write();
        assert!(written.is_ok(), "{written:?}");
    }
}

