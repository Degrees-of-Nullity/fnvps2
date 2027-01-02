//! The ground. On the disc lie the heights and colours of whole cells, one unit for what is near and one for what is far away, and in the index a few
//! numbers of every cell; from these the console makes each patch as it draws it (`terrain_make`). Here the same is done by the same rule, to the
//! byte: what a patch comes to stands in its entry.

use crate::file::NONE;
use crate::payload::{height, words, HEIGHT, SIDE};
use crate::Name;
use room::file::BATCH_VERTICES;
use room::packet::{self, Packed, BATCH};
use std::collections::BTreeSet;

/// The patch that is a whole cell, and the two that are what the others are made from.
pub const WHOLE: u8 = 16;
pub const NEAR: u8 = 17;
pub const FAR: u8 = 18;
/// Textures of a cell.
pub const TEXTURES: usize = 16;
/// Points along a side of what is far away: every second one.
pub const FAR_SIDE: usize = 17;
/// Bytes of a cell in the index.
pub const COARSE: usize = 48;
/// Steps of the squares whose textures are kept, and where each begins among the bytes of all.
const STEPS: [(usize, usize); 4] = [(1, 0), (2, 512), (4, 640), (8, 672)];
const SQUARES: usize = 680;

/// What the patches near by are made from. `heights` and `colors` are those of all 33 x 33 points, from south to north and in each row from west to
/// east. A colour is what the screen is to show; `textures` are numbers with what a colour is multiplied by where that one lies (`factor`).
/// `squares`: for steps of 1, 2, 4 and 8 the texture of each square, by its place in `textures`.
pub struct Near<'a> {
    pub cell: (i16, i16),
    pub textures: &'a [(u32, [u16; 3])],
    pub heights: &'a [f32],
    pub colors: &'a [[u8; 3]],
    pub squares: [&'a [u8]; 4],
}

/// What a colour of 0 to 255 is multiplied by, in 256ths, so that a texture of this mean (0 to 1) shows it: 128 leaves a texture as it is.
#[must_use]
pub fn factor(mean: f32) -> u16 {
    (256.0 * 128.0 / (f64::from(mean) * 255.0)).round().clamp(1.0, 65535.0) as u16
}

fn whole(heights: &[f32], colors: usize, points: usize) -> Result<(), String> {
    if heights.len() == SIDE * SIDE && colors == points { Ok(()) } else { Err(format!("ground with {} heights and {colors} colours", heights.len())) }
}

fn end(mut w: Vec<u8>) -> Vec<u8> {
    w.resize(w.len().next_multiple_of(16), 0);
    w
}

pub fn near(n: &Near) -> Result<Vec<u8>, String> {
    whole(n.heights, n.colors.len(), SIDE * SIDE)?;
    if n.textures.is_empty() || n.textures.len() > TEXTURES || !n.textures.is_sorted_by(|a, b| a.0 < b.0) || n.textures.iter().any(|t| t.0 == NONE) {
        return Err(format!("ground with {} textures, 1 to {TEXTURES} are possible, in the order of their numbers", n.textures.len()));
    }
    if n.squares.iter().zip(STEPS).any(|(s, (step, _))| s.len() != (32 / step) * (32 / step) || s.iter().any(|&t| usize::from(t) >= n.textures.len())) {
        return Err("ground with a square that shows none of its textures".into());
    }
    let mut w = b"GNEA".to_vec();
    w.extend([n.cell.0, n.cell.1].iter().flat_map(|v| v.to_le_bytes()));
    w.extend([n.textures.len() as u8, 0, 0, 0, 0, 0, 0, 0]);
    for (key, k) in n.textures {
        words(&mut w, &[*key]);
        w.extend([k[0], k[1], k[2], 0].iter().flat_map(|v| v.to_le_bytes()));
    }
    for h in n.heights {
        w.extend(height(*h)?.to_le_bytes());
    }
    w.extend(n.colors.as_flattened());
    w.extend(n.squares.iter().flat_map(|s| s.chunks(2)).map(|s| s[0] | s[1] << 4));
    Ok(end(w))
}

/// What the patches far away are made from. `heights` of all points; the colours only of every second one.
pub fn far(cell: (i16, i16), heights: &[f32], colors: &[[u8; 3]]) -> Result<Vec<u8>, String> {
    whole(heights, colors.len(), FAR_SIDE * FAR_SIDE)?;
    let mut w = b"GFAR".to_vec();
    w.extend([cell.0, cell.1, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
    for (j, i) in (0..SIDE).step_by(2).flat_map(|j| (0..SIDE).step_by(2).map(move |i| (j, i))) {
        w.extend(height(heights[j * SIDE + i])?.to_le_bytes());
    }
    w.extend(colors.as_flattened());
    Ok(end(w))
}

/// What the index says of a cell: its heights, of all points, and the colours from afar at every sixteenth.
pub fn coarse(heights: &[f32], colors: &[[u8; 3]; 9]) -> Result<[u8; COARSE], String> {
    whole(heights, 9, 9)?;
    let mut w = [0; COARSE];
    for k in 0..9 {
        w[2 * k..2 * k + 2].copy_from_slice(&height(heights[k / 3 * 16 * SIDE + k % 3 * 16])?.to_le_bytes());
        w[18 + 3 * k..21 + 3 * k].copy_from_slice(&colors[k]);
    }
    w[45] = 1;
    Ok(w)
}

/// The heights and colours that a patch is made from, wherever they come from.
struct Earth<'a> {
    heights: &'a [u8],
    colors: &'a [u8],
    /// Points along a side, and steps of the ground from one to the next.
    side: usize,
    every: usize,
    /// The table of the textures, and the squares of the step.
    textures: &'a [u8],
    squares: &'a [u8],
}

/// Makes a patch: `from` is the payload of the unit of its cell that it is made from; of a whole cell what the index says of it.
///
/// The squares lie row by row; each is two triangles, (i, j) (i + s, j) (i + s, j + s) and (i, j) (i + s, j + s) (i, j + s). By textures in the order
/// of the table, `BATCH_VERTICES / 6` squares to a batch. All numbers are whole ones: a step is one unit, 4096 are a picture.
pub fn patch(name: Name, from: &[u8]) -> Result<Vec<u8>, String> {
    name.check()?;
    let Name::Ground(x, y, patch, step, distant) = name else { return Err(format!("{name:?} is no ground")) };
    if !name.made() {
        return Err(format!("{name:?} is not made from anything"));
    }
    let (magic, count) = if patch == WHOLE { (None, 0) } else if distant { (Some(b"GFAR"), 0) } else { (Some(b"GNEA"), from.get(8).copied().unwrap_or(0).into()) };
    let (side, every, head) = if patch == WHOLE { (3, 16, 0) } else if distant { (FAR_SIDE, 2, 16) } else { (SIDE, 1, 16 + 12 * count) };
    let points = side * side;
    let need = head + 5 * points + if count > 0 { SQUARES } else { 0 };
    let right = match magic {
        Some(m) => from.starts_with(m) && from.len() == need.next_multiple_of(16) && from[4..8] == [x.to_le_bytes(), y.to_le_bytes()].concat()[..] && distant == (count == 0),
        None => from.len() == COARSE && from[45] == 1,
    };
    if !right {
        return Err(format!("{name:?} cannot be made from this"));
    }
    let step = usize::from(step);
    let e = Earth { heights: &from[head..head + 2 * points], colors: &from[head + 2 * points..head + 5 * points], side, every, textures: &from[head - 12 * count..head], squares: if count > 0 { let (_, at) = STEPS[step.trailing_zeros() as usize]; &from[head + 5 * points + at..] } else { &[] } };
    let (px, py, n) = if patch == WHOLE { (0, 0, SIDE - 1) } else { (usize::from(patch) % 4 * 8, usize::from(patch) / 4 * 8, 8) };
    let (low, across) = ([x, y].map(|v| i64::from(v) * (SIDE as i64 - 1) * 128), (SIDE - 1) / step);
    let kind = |(i, j): (usize, usize)| { let k = j / step * across + i / step; e.squares.get(k / 2).map_or(0, |b| usize::from(b >> (4 * (k % 2)) & 15)) };
    let squares: Vec<(usize, usize)> = (py..py + n).step_by(step).flat_map(|j| (px..px + n).step_by(step).map(move |i| (i, j))).collect();
    let mut batches = vec![];
    for t in 0..count.max(1) {
        let (key, factor) = match e.textures.get(12 * t..12 * t + 12) {
            Some(b) => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), Some([4, 6, 8].map(|k| u32::from(u16::from_le_bytes([b[k], b[k + 1]]))))),
            None => (NONE, None),
        };
        let of: Vec<_> = squares.iter().filter(|s| kind(**s) == t).collect();
        for some in of.chunks(BATCH_VERTICES / 6) {
            let corners: Vec<_> = some.iter().flat_map(|&&(i, j)| [(i, j), (i + step, j), (i + step, j + step), (i, j), (i + step, j + step), (i, j + step)]).collect();
            let places: Vec<[i64; 3]> = corners.iter().map(|&(i, j)| {
                let k = 2 * (j / e.every * e.side + i / e.every);
                [low[0] + 128 * i as i64, low[1] + 128 * j as i64, i64::from(i16::from_le_bytes([e.heights[k], e.heights[k + 1]])) * HEIGHT as i64]
            }).collect();
            let (least, most) = (0..3).map(|a| (places.iter().map(|p| p[a]).min().unwrap_or(0), places.iter().map(|p| p[a]).max().unwrap_or(0))).fold((vec![], vec![]), |mut v, (l, h)| { v.0.push(l as i32); v.1.push(h as i32); v });
            batches.push((key, Packed {
                step: 1.0,
                whole: 4096.0,
                low: [least[0], least[1], least[2]],
                high: [most[0], most[1], most[2]],
                places: places.iter().map(|p| std::array::from_fn(|a| (p[a] - (i64::from(least[a]) + i64::from(most[a]) >> 1)) as i16)).collect(),
                uv: corners.iter().map(|&(i, j)| if factor.is_some() { [i - px, j - py].map(|v| v as i16 * 2048 - 8192) } else { [i, j].map(|v| v as i16 * 256 - 4096) }).collect(),
                colors: corners.iter().map(|&(i, j)| {
                    let k = 3 * (j / e.every * e.side + i / e.every);
                    let c = |a: usize| factor.map_or(u32::from(e.colors[k + a]), |f| (u32::from(e.colors[k + a]) * f[a] + 128) >> 8).min(255) as u8;
                    [c(0), c(1), c(2), 128]
                }).collect(),
            }));
        }
    }
    let at = 32 + batches.len() * BATCH;
    let (table, packets) = packet::write(&batches.iter().map(|b| (b.0, &b.1)).collect::<Vec<_>>(), at);
    let mut w = b"GRND".to_vec();
    words(&mut w, &[1]);
    w.extend([x, y].iter().flat_map(|v| v.to_le_bytes()));
    w.extend([patch, step as u8, u8::from(distant), 0]);
    words(&mut w, &[batches.len() as u32, squares.len() as u32 * 6, at as u32, 0]);
    w.extend(table);
    w.extend(packets);
    Ok(w)
}

/// The textures that a patch shows.
#[must_use]
pub fn shows(patch: &[u8]) -> BTreeSet<u32> {
    let word = |at: usize| u32::from_le_bytes([patch[at], patch[at + 1], patch[at + 2], patch[at + 3]]);
    (0..word(16) as usize).map(|b| word(32 + BATCH * b)).filter(|t| *t != NONE).collect()
}
