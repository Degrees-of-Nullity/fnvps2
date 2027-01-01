//! Style file, version 1: writing (`format/style.md`), and Kilnlight's own. The one of the game is made from the player's copy by `fnvps2`.

use crate::font;
use room::font::{Glyph, Picture as Sheet, Size, CHARACTERS};

pub const SHEET: [usize; 2] = [512, 256];
/// The last corner of the sheet stays empty: the engine puts the picture of what is selected there.
const PLACE: [usize; 2] = [128, 64];
/// Texels of the picture of a thing. A texel is stretched as the thing wants it.
pub const PICTURE: [usize; 2] = [80, 96];
/// How dark the edge of a letter is, of 1.
const EDGE: f32 = 0.92;
/// Bytes of a name, with the 0 at its end.
const NAME: usize = 64;
/// Bytes of the optional short aimed-fire mode name, including trailing NUL (`#213.2`).
pub const AIM_NAME: usize = 12;
/// How many pages a disc may show before its opening film, and the least and most tenths of a second that one may stand (`format/style.md`).
pub const PAGES: usize = 4;
pub const PAGE_TIME: [u32; 2] = [10, 600];
/// Before the number of an attribute or a skill, in the table of pictures.
pub const VALUE: u32 = 0xfffe_0000;

/// How much of each texel is covered, 0 to 255, row by row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cover {
    pub width: usize,
    pub height: usize,
    pub cover: Vec<u8>,
}

/// One letter: where it lies from the pen and from the line's top, and how far the pen goes on. Across in dots of the picture.
#[derive(Debug, Clone, Default)]
pub struct Letter {
    pub cover: Cover,
    pub left: i32,
    pub top: i32,
    pub advance: u8,
}
pub struct Letters {
    pub line: u32,
    pub base: u32,
    /// `CHARACTERS` of them.
    pub letters: Vec<Letter>,
}

/// A piece of the frame. Where `edge` covers and the piece does not, it is dark, whatever colour it is given.
#[derive(Debug, Clone)]
pub struct Piece {
    pub cover: Cover,
    pub edge: Vec<u8>,
}

/// In the order of `StylePart` in runtime/core/style.h, without the four fades and the two shades.
pub struct Pieces {
    pub signs: [Piece; 4],
    pub sight: Piece,
    pub tick: Piece,
    /// 512 texels are once around, from the north by the east.
    pub strip: Piece,
    pub left: Piece,
    pub right: Piece,
}

/// In the order of `StyleColor`: red, green, blue, and how much it covers, of 128.
pub type Colors = [[u8; 4]; 21];

/// The picture of a thing, 4 bits a texel, and its true shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub of: u32,
    pub shape: [u16; 2],
    pub levels: Vec<u8>,
}

/// A page of words that a disc shows before its opening film: how long it stands, in tenths of a second; a large sentence, and a small one under it,
/// which may be empty. The words are the disc's: ours has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub tenths: u32,
    pub large: String,
    pub small: String,
}

pub struct Style {
    pub letters: [Letters; 2],
    pub pieces: Pieces,
    pub colors: Colors,
    /// Of the game, for its title: a name, which may be empty where a picture says it, and a small line.
    pub names: [String; 2],
    /// Optional short aimed-fire mode name read from the player's copy (`#213.2`); empty for Kilnlight.
    pub aim_name: String,
    /// What lies behind the title, 512 x 256, and the name of the game on it, 256 x 64.
    pub title: Option<[room::Image; 2]>,
    /// What the disc says before its opening film, page after page. At most four.
    pub pages: Vec<Page>,
    pub pictures: Vec<Picture>,
}

impl Cover {
    #[must_use]
    pub fn new(width: usize, height: usize) -> Cover {
        Cover { width, height, cover: vec![0; width * height] }
    }
    /// What `inside` says of points, in pixels: a texel is one line high and a dot wide, which is 1.25 pixels.
    pub fn drawn(width: usize, height: usize, inside: impl Fn(f32, f32) -> bool) -> Cover {
        const K: usize = 4;
        let at = |i: usize, k: usize| i as f32 + (k as f32 + 0.5) / K as f32;
        let texel = |x: usize, y: usize| (0..K * K).filter(|k| inside(at(x, k % K) * 1.25, at(y, k / K))).count() * 255 / (K * K);
        Cover { width, height, cover: (0..width * height).map(|i| texel(i % width, i / width) as u8).collect() }
    }
    fn at(&self, x: isize, y: isize) -> u8 {
        if x < 0 || y < 0 || x >= self.width as isize || y >= self.height as isize { 0 } else { self.cover[y as usize * self.width + x as usize] }
    }
    /// A part of it; what lies outside is empty.
    #[must_use]
    pub fn part(&self, x: isize, y: isize, width: usize, height: usize) -> Cover {
        Cover { width, height, cover: (0..width * height).map(|i| self.at(x + (i % width) as isize, y + (i / width) as isize)).collect() }
    }
    /// Without the empty rows and columns around it: what covers at most `least` is empty. None: all of it is.
    #[must_use]
    pub fn tight(&self, least: u8) -> Option<Cover> {
        self.within(least).map(|(_, c)| c)
    }
    /// The same, and where its corner was.
    #[must_use]
    pub fn within(&self, least: u8) -> Option<([usize; 2], Cover)> {
        let used = || (0..self.cover.len()).filter(|&i| self.cover[i] > least);
        let (x0, x1) = (used().map(|i| i % self.width).min()?, used().map(|i| i % self.width).max()?);
        let (y0, y1) = (used().next()? / self.width, used().next_back()? / self.width);
        Some(([x0, y0], self.part(x0 as isize, y0 as isize, x1 - x0 + 1, y1 - y0 + 1)))
    }
    /// Each texel the mean of what lies under it, from a corner that may lie between two texels: `step` of ours are one of the new ones.
    #[must_use]
    pub fn sampled(&self, corner: [f32; 2], step: [f32; 2], width: usize, height: usize) -> Cover {
        let under = |from: f32, step: f32, k: isize| ((from + step).min(k as f32 + 1.0) - from.max(k as f32)).max(0.0);
        let texel = |i: usize| {
            let (x, y) = (corner[0] + (i % width) as f32 * step[0], corner[1] + (i / width) as f32 * step[1]);
            let (columns, rows) = (x.floor() as isize..=(x + step[0]).floor() as isize, y.floor() as isize..=(y + step[1]).floor() as isize);
            let sum: f32 = rows.flat_map(|b| columns.clone().map(move |a| (a, b))).map(|(a, b)| f32::from(self.at(a, b)) * under(x, step[0], a) * under(y, step[1], b)).sum();
            (sum / (step[0] * step[1])).round().min(255.0) as u8
        };
        Cover { width, height, cover: (0..width * height).map(texel).collect() }
    }
    /// The same for all of it, into so many texels.
    #[must_use]
    pub fn sized(&self, width: usize, height: usize) -> Cover {
        // Which of `from` lie under each of `to`, and with what weight, in whole numbers: the same on every PC.
        let under = |from: usize, to: usize| -> Vec<Vec<(usize, u64)>> {
            (0..to).map(|i| (i * from / to..((i + 1) * from).div_ceil(to)).map(|k| (k, (((k + 1) * to).min((i + 1) * from) - (k * to).max(i * from)) as u64)).collect()).collect()
        };
        let (across, down) = (under(self.width, width), under(self.height, height));
        let all = (self.width * self.height) as u64;
        let texel = |i: usize| {
            let sum: u64 = down[i / width].iter().flat_map(|&(y, a)| across[i % width].iter().map(move |&(x, b)| (y * self.width + x, a * b))).map(|(at, w)| u64::from(self.cover[at]) * w).sum();
            ((sum + all / 2) / all) as u8
        };
        Cover { width, height, cover: (0..width * height).map(texel).collect() }
    }
    /// The most of what each texel and its neighbours have.
    fn wider(&self) -> Vec<u8> {
        (0..self.cover.len()).map(|i| (0..9).map(|k| self.at((i % self.width) as isize + k % 3 - 1, (i / self.width) as isize + k / 3 - 1)).max().unwrap_or(0)).collect()
    }
}

impl Piece {
    /// With a dark edge of one texel, for which it grows on all sides.
    #[must_use]
    pub fn edged(c: &Cover) -> Piece {
        Piece::edged_within(c.part(-1, -1, c.width + 2, c.height + 2))
    }
    /// The same without growing. Only what covers more than half has an edge: a glow has none.
    #[must_use]
    pub fn edged_within(c: Cover) -> Piece {
        let firm = Cover { cover: c.cover.iter().map(|&v| v.saturating_sub(128) * 2).collect(), ..c.clone() };
        Piece { edge: firm.wider(), cover: c }
    }
    fn letter(c: &Cover) -> Piece {
        let cover = c.part(-1, -1, c.width + 2, c.height + 2);
        Piece { edge: cover.wider(), cover }
    }
    fn plain(c: Cover) -> Piece {
        Piece { edge: vec![0; c.cover.len()], cover: c }
    }
    /// The number of a texel's colour: how much the edge covers, then the piece, 0 to 15 each.
    fn texel(&self, i: usize) -> u8 {
        level(self.edge[i]) << 4 | level(self.cover.cover[i])
    }
}

fn level(cover: u8) -> u8 {
    ((u32::from(cover) * 15 + 127) / 255) as u8
}

impl Picture {
    /// Cut to what is there and fitted into the texels, with an empty border: the GS mixes neighbours. None: there is nothing.
    #[must_use]
    pub fn of(of: u32, whole: &Cover) -> Option<Picture> {
        let c = whole.tight(24)?;
        let fitted = c.sized(PICTURE[0] - 2, PICTURE[1] - 2).part(-1, -1, PICTURE[0], PICTURE[1]);
        Some(Picture { of, shape: [c.width as u16, c.height as u16], levels: fitted.cover.into_iter().map(level).collect() })
    }
}

/// Where the first of the pieces that still fit goes: highest first, each as far up and then left as there is room.
struct Room {
    /// The first free row of every column.
    free: Vec<usize>,
}
impl Room {
    fn place(&mut self, width: usize, height: usize) -> Option<[usize; 2]> {
        // Nothing between two: only what is stretched takes in its neighbours, and that has its ends twice.
        let (w, h) = (width, height);
        let fits = |x: usize, y: usize| y + h <= if x + w > SHEET[0] - PLACE[0] { SHEET[1] - PLACE[1] } else { SHEET[1] };
        let (y, x) = (0..=SHEET[0] - w).map(|x| (self.free[x..x + w].iter().copied().max().unwrap_or(0), x)).filter(|&(y, x)| fits(x, y)).min()?;
        self.free[x..x + w].fill(y + h);
        Some([x, y])
    }
}

/// The GS keeps the colours 8 to 15 and 16 to 23 of every 32 the other way round.
pub(crate) fn gs_index(i: usize) -> usize {
    i & !0x18 | (i & 8) << 1 | (i & 16) >> 1
}

/// How well two colours can be told apart, 1 to 21, as WCAG 2 has it.
#[must_use]
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let light = |c: [f32; 3]| {
        let l = c.map(|v| v / 255.0).map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Whether what is read can be read, whatever lies behind it: words at 4.5, what is out of reach at 3, and the bar with its letters.
pub fn legible(c: &Colors) -> Result<(), String> {
    let over = |[r, g, b, a]: [u8; 4], part: f32, behind: [f32; 3]| {
        let a = f32::from(a) / 128.0 * part;
        std::array::from_fn(|k| f32::from([r, g, b][k]) * a + behind[k] * (1.0 - a))
    };
    let mut wrong = vec![];
    for white in [0.0, 255.0f32] {
        // While walking a letter has only its own edge around it, on a page the page's colour and the edge.
        let edge = [white * (1.0 - EDGE); 3];
        let page = over(c[7], 1.0, [white; 3]).map(|v| v * (1.0 - EDGE));
        for (which, least) in [(0, 4.5), (1, 4.5), (2, 3.0), (3, 4.5), (4, 4.5), (5, 4.5)] {
            for behind in [edge, page] {
                let k = contrast(over(c[which], 1.0, behind), behind);
                if k < least {
                    wrong.push(format!("colour {which} is at {k:.1} : 1"));
                }
            }
        }
        // The bar is three quarters full at its right end.
        let bar = over(c[10], 0.75, over(c[7], 1.0, [white; 3]));
        for (which, least) in [(11, 4.5), (12, 3.0)] {
            let k = contrast(over(c[which], 1.0, bar), bar);
            if k < least {
                wrong.push(format!("colour {which} on the bar is at {k:.1} : 1"));
            }
        }
    }
    let key = contrast(over(c[19], 1.0, [0.0; 3]), over(c[20], 1.0, [0.0; 3]));
    if key < 4.5 {
        wrong.push(format!("a word on a key is at {key:.1} : 1"));
    }
    if wrong.is_empty() { Ok(()) } else { Err(format!("not to be read: {}", wrong.join(", "))) }
}

impl Style {
    pub fn write(&self) -> Result<Vec<u8>, String> {
        legible(&self.colors)?;
        // Everything that lies in the sheet: letters of both heights, then the pieces.
        let mut all: Vec<Piece> = self.letters.iter().flat_map(|l| &l.letters).map(|l| if l.cover.cover.is_empty() { Piece::plain(Cover::default()) } else { Piece::letter(&l.cover) }).collect();
        let first = all.len();
        // The ends of a fade are there twice, so that a stretched one has nothing of its neighbours.
        let fade = |back: bool| Piece::plain(Cover { width: 18, height: 4, cover: (0..72).map(|i| (if back { i % 18 } else { 17 - i % 18 }).clamp(1, 16)).map(|k| (k as u8 - 1) * 17).collect() });
        let p = &self.pieces;
        let turned = |p: Piece| Piece::plain(Cover { width: 4, height: 18, cover: (0..72).map(|i| p.cover.cover[i / 4]).collect() });
        all.extend([fade(false), fade(true), turned(fade(false)), turned(fade(true))]);
        // Behind words: soft on all sides, and long where the words end.
        let shade = |back: bool| {
            let ramp = |d: usize, n: f32| (d as f32 / n).min(1.0);
            let texel = |i: usize| {
                let (x, y) = (if back { 17 - i % 18 } else { i % 18 }, i / 18);
                (ramp(x, 2.0) * ramp(17 - x, 11.0) * ramp(y.min(17 - y), 4.0) * 255.0).round() as u8
            };
            Piece::plain(Cover { width: 18, height: 18, cover: (0..18 * 18).map(texel).collect() })
        };
        all.extend([shade(false), shade(true)]);
        all.extend(p.signs.iter().chain([&p.sight, &p.tick, &p.strip, &p.left, &p.right]).cloned());
        // Bytes that look alike share a letter.
        let same: Vec<usize> = (0..all.len()).map(|i| (0..i).find(|&k| all[k].cover == all[i].cover && all[k].edge == all[i].edge).unwrap_or(i)).collect();
        let mut order: Vec<usize> = (0..all.len()).filter(|&i| same[i] == i && !all[i].cover.cover.is_empty()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse((all[i].cover.height, all[i].cover.width)), i));
        let mut room = Room { free: vec![0; SHEET[0]] };
        let mut at = vec![[0; 2]; all.len()];
        let mut texels = vec![0u8; SHEET[0] * SHEET[1]];
        for i in order {
            let c = &all[i].cover;
            let [x, y] = room.place(c.width, c.height).ok_or("letters and pieces do not fit into the sheet")?;
            at[i] = [x, y];
            (0..c.cover.len()).for_each(|k| texels[(y + k / c.width) * SHEET[0] + x + k % c.width] = all[i].texel(k));
        }
        (0..all.len()).for_each(|i| at[i] = at[same[i]]);
        let mut sizes = vec![];
        for (n, l) in self.letters.iter().enumerate() {
            let glyph = |(k, letter): (usize, &Letter)| {
                let (i, away) = (n * CHARACTERS + k, || format!("letter {} lies too far from its place", k + 32));
                let (c, near) = (&all[i].cover, |v: i32| i8::try_from(v).map_err(|_| away()));
                let empty = c.cover.is_empty();
                Ok::<_, String>(Glyph {
                    x: at[i][0] as u16,
                    y: at[i][1] as u8,
                    width: u8::try_from(c.width).map_err(|_| away())?,
                    height: c.height as u8,
                    left: if empty { 0 } else { near(letter.left - 1)? },
                    top: if empty { 0 } else { near(letter.top - 1)? },
                    advance: letter.advance,
                })
            };
            sizes.push(Size { line: l.line, base: l.base, glyphs: l.letters.iter().enumerate().map(glyph).collect::<Result<_, _>>()? });
        }
        let mut font = room::font::write(&Sheet { width: SHEET[0], height: SHEET[1], cover: texels }, &sizes);
        let palette = u32::from_le_bytes(font[24..28].try_into().expect("four bytes")) as usize;
        for i in 0..256 {
            // The piece lies over its edge, which is black; both in one colour that is laid over the picture once.
            let (edge, piece) = ((gs_index(i) >> 4) as f32 / 15.0 * EDGE, (gs_index(i) & 15) as f32 / 15.0);
            let both = piece + (1.0 - piece) * edge;
            let grey = if edge > 0.0 { (128.0 * piece / both).round() as u8 } else { 128 };
            font[palette + i * 4..][..4].copy_from_slice(&[grey, grey, grey, (128.0 * both).round() as u8]);
        }

        let mut pictures: Vec<&Picture> = self.pictures.iter().collect();
        pictures.sort_by_key(|p| p.of);
        if pictures.windows(2).any(|p| p[0].of == p[1].of) {
            return Err("two pictures of one thing".into());
        }
        // Many things have the same picture.
        let mut cuts: Vec<&[u8]> = vec![];
        let which: Vec<usize> = pictures.iter().map(|p| cuts.iter().position(|c| *c == p.levels).unwrap_or_else(|| (cuts.push(&p.levels), cuts.len() - 1).1)).collect();
        let colors = 64;
        let pieces = colors + self.colors.len() * 4;
        let names = pieces + (all.len() - first) * 8;
        let table = names + 2 * NAME;
        let behind = table + pictures.len() * 12;
        let palettes = (behind + if self.title.is_some() { 32 } else { 0 }).next_multiple_of(16);
        let cut = palettes + 1088;
        let title = cut + cuts.len() * PICTURE[0] * PICTURE[1] / 2;
        let (title_table, title_data) = self.title.as_ref().map_or(Ok(Default::default()), |t| title_pictures(t, title))?;
        let (pages_at, (pages_table, pages_words)) = (title + title_data.len(), pages_bytes(&self.pages, title + title_data.len())?);
        if !self.aim_name.is_ascii() || self.aim_name.len() >= AIM_NAME || self.aim_name.bytes().any(|b| !(32..127).contains(&b)) {
            return Err(format!("{:?} cannot be the aimed-fire name", self.aim_name));
        }
        let aim_name_at = if self.aim_name.is_empty() { 0 } else { pages_at + pages_table.len() + pages_words.len() };
        let aim_bytes: Vec<u8> = if self.aim_name.is_empty() { vec![] } else { self.aim_name.bytes().chain(std::iter::once(0)).collect() };
        let letters = (pages_at + pages_table.len() + pages_words.len() + aim_bytes.len()).next_multiple_of(16);
        let mut w = b"STYL".to_vec();
        w.extend([1, letters, font.len(), palettes, colors, pieces, table, pictures.len(), cut, cuts.len(), names, if self.title.is_some() { behind } else { 0 }, if self.pages.is_empty() { 0 } else { pages_at }, self.pages.len(), aim_name_at].iter().flat_map(|v| (*v as u32).to_le_bytes()));
        w.extend(self.colors.iter().flatten());
        for (i, [x, y]) in at.iter().enumerate().skip(first) {
            let c = &all[i].cover;
            let piece = if i < first + 2 { [x + 1, y + 1, 16, 2] } else if i < first + 4 { [x + 1, y + 1, 2, 16] } else if i < first + 6 { [x + 1, y + 1, 16, 16] } else { [*x, *y, c.width, c.height] };
            w.extend(piece.iter().flat_map(|v| (*v as u16).to_le_bytes()));
        }
        for name in &self.names {
            if !name.is_ascii() || name.len() >= NAME {
                return Err(format!("{name:?} cannot be the name of a game"));
            }
            w.extend(name.bytes().chain(std::iter::repeat(0)).take(NAME));
        }
        for (p, cut) in pictures.iter().zip(which) {
            w.extend(p.of.to_le_bytes());
            w.extend([p.shape[0], p.shape[1], cut as u16, 0].iter().flat_map(|v| v.to_le_bytes()));
        }
        w.extend(title_table);
        w.resize(palettes, 0);
        let grey = |level: usize| [128, 128, 128, (level * 128).div_ceil(15) as u8];
        w.extend((0..256).flat_map(|i| grey(gs_index(i) & 15)));
        w.extend((0..16).flat_map(grey));
        // The left one of two texels is in the lower half of its byte.
        w.extend(cuts.iter().flat_map(|c| c.chunks(2).map(|t| t[0] | t[1] << 4)));
        w.extend(title_data);
        w.extend(pages_table);
        w.extend(pages_words);
        w.extend(aim_bytes);
        w.resize(letters, 0);
        w.extend(font);
        Ok(w)
    }
}

/// The table of the pages before the film and their sentences, which will lie at `at`.
fn pages_bytes(pages: &[Page], at: usize) -> Result<(Vec<u8>, Vec<u8>), String> {
    if pages.len() > PAGES {
        return Err(format!("{} pages before the film, at most {PAGES}", pages.len()));
    }
    let (mut table, mut words) = (vec![], vec![]);
    let mut place = at + pages.len() * 12;
    let letters = |s: &str| s.bytes().all(|b| (32..127).contains(&b));
    for p in pages {
        if !(PAGE_TIME[0]..=PAGE_TIME[1]).contains(&p.tenths) {
            return Err(format!("{} tenths of a second for a page", p.tenths));
        }
        if p.large.is_empty() || !letters(&p.large) || !letters(&p.small) {
            return Err(format!("{p:?} cannot be a page before the film"));
        }
        let large = place;
        words.extend(p.large.bytes().chain([0]));
        place += p.large.len() + 1;
        let small = place;
        words.extend(p.small.bytes().chain([0]));
        place += p.small.len() + 1;
        table.extend([p.tenths, large as u32, small as u32].iter().flat_map(|v| v.to_le_bytes()));
    }
    Ok((table, words))
}

/// The two entries for the pictures of the title, and their palettes and texels, which will lie at `at`.
fn title_pictures(pictures: &[room::Image; 2], mut at: usize) -> Result<(Vec<u8>, Vec<u8>), String> {
    let (mut table, mut data) = (vec![], vec![]);
    for (p, [width, height], alpha) in [(&pictures[0], [512, 256], room::Alpha::Opaque), (&pictures[1], [256, 64], room::Alpha::Blend)] {
        if [p.width, p.height] != [width, height] {
            return Err(format!("a picture of {} x {} for the title", p.width, p.height));
        }
        let i = p.index(alpha);
        table.extend([width as u16, height as u16].iter().flat_map(|v| v.to_le_bytes()));
        table.extend([0, at, at + 1024].iter().flat_map(|v| (*v as u32).to_le_bytes()));
        for k in 0..256 {
            let [r, g, b, a] = i.palette[gs_index(k)];
            data.extend([r, g, b, (u32::from(a) * 128).div_ceil(255) as u8]);
        }
        data.extend(&i.indices);
        at += 1024 + (width * height) as usize;
    }
    Ok((table, data))
}

/// The controller's own four signs on a dark key, for every style.
#[must_use]
pub fn signs() -> [Piece; 4] {
    let near = |x: f32, y: f32, lines: &[[f32; 4]]| {
        lines.iter().any(|&[ax, ay, bx, by]| {
            let (dx, dy) = (bx - ax, by - ay);
            let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - dx * k).hypot(y - ay - dy * k) <= 1.35
        })
    };
    let key = Cover::drawn(16, 20, |x, y| (x - 10.0).hypot(y - 10.0) <= 10.0).cover;
    let sign = |inside: &dyn Fn(f32, f32) -> bool| Piece { cover: Cover::drawn(16, 20, inside), edge: key.clone() };
    [
        sign(&|x, y| near(x, y, &[[6.0, 6.0, 14.0, 14.0], [14.0, 6.0, 6.0, 14.0]])),
        sign(&|x, y| ((x - 10.0).hypot(y - 10.0) - 4.9).abs() <= 1.35),
        sign(&|x, y| near(x, y, &[[5.8, 5.8, 14.2, 5.8], [14.2, 5.8, 14.2, 14.2], [14.2, 14.2, 5.8, 14.2], [5.8, 14.2, 5.8, 5.8]])),
        sign(&|x, y| near(x, y, &[[10.0, 4.4, 15.2, 13.4], [15.2, 13.4, 4.8, 13.4], [4.8, 13.4, 10.0, 4.4]])),
    ]
}
/// Their colours, as on the controller, then a key with a word on it.
pub const SIGNS: [[u8; 4]; 6] = [[124, 164, 232, 128], [232, 104, 92, 128], [226, 146, 200, 128], [96, 200, 160, 128], [196, 192, 186, 128], [24, 20, 18, 128]];

/// Kilnlight's own: burnt clay and glaze. No picture of anybody else's.
#[must_use]
pub fn ours() -> Style {
    let letters = font::letters(font::OURS).expect("our own font");
    let colors = [
        [250, 236, 208, 128], [206, 184, 148, 128], [150, 128, 100, 128], // read, beside it, out of reach
        [255, 128, 96, 128], [96, 196, 204, 128], [220, 124, 76, 128], [140, 104, 78, 112],
        [34, 22, 18, 114], [92, 56, 40, 120], [18, 12, 10, 122],
        [250, 236, 208, 128], [34, 22, 18, 128], [104, 74, 52, 128], // selected
        [26, 14, 10, 80], [200, 60, 10, 128],
        SIGNS[0], SIGNS[1], SIGNS[2], SIGNS[3], SIGNS[4], SIGNS[5],
    ];
    // A brush went along the shelf, and the glaze ran down from it here and there.
    let frame = |width: usize, post: f32, drops: &'static [(f32, f32, f32)]| {
        Piece::edged(&Cover::drawn(width - 2, 58, |x, y| {
            let edge = 1.2 * (x * 0.09).sin();
            (y - 29.0).abs() < 2.0 + 0.6 * edge || ((x - post).abs() < 2.2 && (2.0..56.0).contains(&y)) || drops.iter().any(|&(at, wide, long)| y > 28.0 && y < 29.0 + long && (x - at).abs() < wide * (1.0 - (y - 29.0) / long * 0.35))
        }))
    };
    let small = &letters[0];
    let mut strip = Cover::drawn(512, 22, |x, y| (13.0..15.4).contains(&y) || ((x + 5.0).rem_euclid(20.0) < 2.6 && (8.0..14.0).contains(&y)));
    for (i, name) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"].iter().enumerate() {
        let letters: Vec<&Letter> = name.bytes().map(|b| &small.letters[usize::from(b) - 32]).collect();
        let wide: i32 = letters.iter().map(|l| i32::from(l.advance)).sum();
        let mut pen = i as i32 * 64 - wide / 2;
        let mut put = |x: i32, y: usize, v: u8| strip.cover[y * 512 + x.rem_euclid(512) as usize] = v;
        (pen - 1..=pen + wide).for_each(|x| (0..22).for_each(|y| put(x, y, 0)));
        for l in letters {
            for (k, &v) in l.cover.cover.iter().enumerate() {
                put(pen + l.left + (k % l.cover.width) as i32, k / l.cover.width + 4, v);
            }
            pen += i32::from(l.advance);
        }
    }
    let pieces = Pieces {
        signs: signs(),
        sight: Piece::edged(&Cover::drawn(18, 21, |x, y| {
            let (x, y) = ((x - 11.25).abs(), (y - 10.5).abs());
            (y < 1.2 && (4.0..11.0).contains(&x)) || (x < 1.2 && (4.0..10.5).contains(&y))
        })),
        tick: Piece::edged(&Cover::drawn(3, 12, |x, y| ((x - 1.875) / 1.9).hypot((y - 6.0) / 6.0) <= 1.0)),
        strip: Piece::edged_within(strip.part(0, -1, 512, 24)),
        left: frame(173, 5.0, &[(38.0, 4.0, 12.0), (52.0, 3.0, 7.0), (150.0, 4.0, 16.0)]),
        right: frame(125, 148.0, &[(30.0, 4.0, 10.0), (96.0, 5.0, 17.0), (110.0, 3.0, 8.0)]),
    };
    Style { letters, pieces, colors, names: ["Kilnlight".into(), "stories by the fire".into()], aim_name: String::new(), title: None, pages: vec![], pictures: vec![] }
}

/// Our own with pictures of things, each given by its form's number and its type as `runtime/story/file.h` counts them: one plain sign for each type.
#[must_use]
pub fn ours_with(things: &[(u32, u8)]) -> Style {
    Style { pictures: things.iter().filter_map(|&(of, kind)| Picture::of(of, &sign(kind))).collect(), ..ours() }
}

/// A jar, a poker, a shirt, a bottle, balls of clay, a key, a tablet with writing. Points in parts of a square.
fn sign(kind: u8) -> Cover {
    let shapes: &[&[[f32; 2]]] = match kind {
        1 => &[&[[0.1, 0.02], [0.3, 0.02], [0.3, 0.12], [0.2, 0.12], [0.96, 0.88], [0.88, 0.96], [0.1, 0.18]]],
        2 => &[&[[0.1, 0.26], [0.36, 0.12], [0.44, 0.2], [0.56, 0.2], [0.64, 0.12], [0.9, 0.26], [0.8, 0.46], [0.7, 0.4], [0.72, 0.9], [0.28, 0.9], [0.3, 0.4], [0.2, 0.46]]],
        3 => &[&[[0.42, 0.06], [0.58, 0.06], [0.58, 0.34], [0.72, 0.5], [0.72, 0.92], [0.28, 0.92], [0.28, 0.5], [0.42, 0.34]]],
        4 => &[],
        5 => &[&[[0.4, 0.45], [0.92, 0.45], [0.92, 0.7], [0.84, 0.7], [0.84, 0.55], [0.78, 0.55], [0.78, 0.74], [0.7, 0.74], [0.7, 0.55], [0.4, 0.55]]],
        6 => &[&[[0.2, 0.1], [0.8, 0.1], [0.8, 0.9], [0.2, 0.9]]],
        _ => &[&[[0.34, 0.12], [0.66, 0.12], [0.62, 0.24], [0.84, 0.46], [0.8, 0.74], [0.64, 0.92], [0.36, 0.92], [0.2, 0.74], [0.16, 0.46], [0.38, 0.24]]],
    };
    let ball = |x: f32, y: f32, [a, b]: [f32; 2], r: f32| (x - a).hypot(y - b) <= r;
    let inside = |x: f32, y: f32| {
        let (x, y) = (x / 160.0, y / 160.0);
        let in_shape = shapes.iter().any(|s| {
            let crossed = (0..s.len()).map(|i| (s[i], s[(i + 1) % s.len()])).filter(|([ax, ay], [bx, by])| (*ay > y) != (*by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax);
            crossed.count() % 2 == 1
        });
        match kind {
            4 => [[0.3, 0.7], [0.7, 0.7], [0.5, 0.35]].iter().any(|&at| ball(x, y, at, 0.18)),
            5 => in_shape || (ball(x, y, [0.26, 0.5], 0.18) && !ball(x, y, [0.26, 0.5], 0.09)),
            6 => in_shape && !((0.3..0.7).contains(&x) && (0.2..0.8).contains(&y) && (y * 10.0).fract() < 0.4),
            _ => in_shape,
        }
    };
    Cover::drawn(128, 160, inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_sheet_has_every_letter_and_nothing_touches_another() {
        let d = ours().write().unwrap();
        assert_eq!(d, ours().write().unwrap(), "the same twice");
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        let half = |at: usize| usize::from(u16::from_le_bytes([d[at], d[at + 1]]));
        let (font, table) = (u(8), u(24));
        let texels = &d[font + u(font + 28)..][..SHEET[0] * SHEET[1]];
        println!("{} bytes, {} of them kept in main memory", d.len(), font + u(font + 24));
        let mut places = std::collections::BTreeSet::new();
        for size in 0..2 {
            let at = font + u(font + 12) + size * 16;
            let (line, base, glyphs) = (u(at), u(at + 4), font + u(at + 8));
            for i in 0..CHARACTERS {
                let g = &d[glyphs + i * 8..][..8];
                let (x, y, w, h) = (half(glyphs + i * 8), usize::from(g[2]), usize::from(g[3]), usize::from(g[4]));
                let blank = i == 0 || i == 128;
                assert_eq!(w * h == 0, blank, "character {}", i + 32);
                // With its edge a letter reaches one line further than it did.
                let (top, bottom) = (i32::from(g[6] as i8), i32::from(g[6] as i8) + h as i32);
                assert!(g[7] > 0 && top >= -2 && bottom <= line as i32 + 1, "character {} from {top} to {bottom} of {line}", i + 32);
                if i + 32 == usize::from(b'x') || i + 32 == usize::from(b'H') {
                    assert_eq!(bottom, base as i32 + 1, "letters stand on the base line");
                }
                if !blank {
                    places.insert([x, y, w, h]);
                }
            }
        }
        for i in 0..(u(44) - table) / 8 {
            let p: [usize; 4] = std::array::from_fn(|k| half(table + i * 8 + 2 * k));
            // What is stretched has its ends twice.
            places.insert(if i < 6 { [p[0] - 1, p[1] - 1, p[2] + 2, p[3] + 2] } else { p });
        }
        let mut taken = vec![false; SHEET[0] * SHEET[1]];
        for [x, y, w, h] in places {
            for i in (y..y + h).flat_map(|y| (x..x + w).map(move |x| y * SHEET[0] + x)) {
                assert!(!std::mem::replace(&mut taken[i], true), "two things at {x}, {y}");
            }
        }
        assert!(taken.iter().zip(texels).all(|(t, v)| *t || *v == 0), "something belongs to nothing");
        let corner = (0..taken.len()).filter(|i| i % SHEET[0] >= SHEET[0] - PLACE[0] && i / SHEET[0] >= SHEET[1] - PLACE[1]);
        assert!(corner.clone().count() == PLACE[0] * PLACE[1] && corner.into_iter().all(|i| !taken[i]), "the place for a picture is not free");
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        legible(&ours().colors).unwrap();
        for (which, color) in [(0, [120, 60, 30, 128]), (1, [90, 80, 70, 128]), (2, [70, 60, 50, 128]), (11, [200, 190, 180, 128]), (20, [170, 170, 170, 128])] {
            let mut style = ours();
            style.colors[which] = color;
            assert!(style.write().is_err(), "colour {which}");
        }
        assert!((contrast([255.0; 3], [0.0; 3]) - 21.0).abs() < 0.01);
    }

    #[test]
    fn a_picture_is_cut_and_keeps_its_shape() {
        let p = Picture::of(5, &Cover::drawn(100, 60, |x, y| (25.0..75.0).contains(&x) && (10.0..30.0).contains(&y))).unwrap();
        assert_eq!((p.shape, p.levels.len()), ([40, 20], 80 * 96));
        let border = |i: usize| i % 80 == 0 || i % 80 == 79 || i / 80 == 0 || i / 80 == 95;
        assert!((0..p.levels.len()).all(|i| p.levels[i] == if border(i) { 0 } else { 15 }));
        assert!(Picture::of(5, &Cover::new(9, 9)).is_none());
        let mut style = ours();
        style.pictures = vec![p.clone(), p];
        assert!(style.write().is_err(), "two of one thing");
    }
}
