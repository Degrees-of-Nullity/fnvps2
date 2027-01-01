//! Several pictures in one texture. Every texture takes a palette and a change of texture while drawing, so small ones share.

use crate::Image;

/// A picture, or the part of it that is used.
#[derive(Debug, Clone)]
pub struct Piece {
    pub image: Image,
    /// The corners of what is used, counted in repeats of the picture: beyond 0 to 1 it goes on with the next one.
    pub low: [f32; 2],
    pub high: [f32; 2],
    /// How many texels it should have, against the others.
    pub weight: f32,
}

/// Where a piece came to lie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    at: [f32; 2],
    size: [f32; 2],
    low: [f32; 2],
    high: [f32; 2],
}

/// Least texels on a side.
const LEAST: u32 = 4;

impl Spot {
    /// Coordinates in the picture as coordinates in the sheet. What is outside of the used part stays at its edge.
    #[must_use]
    pub fn uv(&self, uv: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|k| self.at[k] + ((uv[k] - self.low[k]) / (self.high[k] - self.low[k])).clamp(0.0, 1.0) * self.size[k])
    }
}

/// The repeat of the picture that a triangle is on: take it off, and most triangles lie between 0 and 1.
#[must_use]
pub fn tile(uvs: [[f32; 2]; 3]) -> [f32; 2] {
    std::array::from_fn(|k| (uvs.iter().map(|uv| uv[k]).fold(f32::MAX, f32::min) + 0.02).floor())
}

/// The corners of what these triangles use of a picture, each on its own repeat.
#[must_use]
pub fn used(triangles: impl Iterator<Item = [[f32; 2]; 3]>) -> ([f32; 2], [f32; 2]) {
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for t in triangles {
        let first = tile(t);
        for k in 0..2 {
            low[k] = t.iter().map(|uv| uv[k] - first[k]).fold(low[k], f32::min);
            high[k] = t.iter().map(|uv| uv[k] - first[k]).fold(high[k], f32::max);
        }
    }
    for k in 0..2 {
        if high[k] - low[k] < 1e-3 {
            (low[k], high[k]) = (low[k].min(1.0) - 1e-3, low[k].min(1.0) + 1e-3);
        }
    }
    (low, high)
}

/// Texels of the picture itself that a piece uses.
fn own(p: &Piece) -> [f32; 2] {
    let side = [p.image.width as f32, p.image.height as f32];
    std::array::from_fn(|k| (side[k] * (p.high[k] - p.low[k])).max(1.0))
}

/// A sheet of `width` by `height` with all pieces on it, as large as they fit, and where each is. `None` when there are too many.
#[must_use]
pub fn pack(pieces: &[Piece], width: u32, height: u32) -> Option<(Image, Vec<Spot>)> {
    // Never larger than the picture itself, and never less than a few texels.
    let sizes = |scale: f32| -> Vec<[u32; 2]> {
        let size = |p: &Piece| {
            let own = own(p);
            let shrink = (scale * p.weight / (own[0] * own[1])).sqrt().min(1.0);
            [width, height].iter().zip(own).map(|(&most, o)| ((o * shrink).round() as u32).clamp(LEAST, most)).collect::<Vec<_>>()
        };
        pieces.iter().map(|p| size(p).try_into().expect("two sides")).collect()
    };
    let (mut low, mut high) = (0.0f32, 1.0f32);
    let mut best = place(&sizes(0.0), width, height)?;
    let mut taken = sizes(0.0);
    let total = pieces.iter().map(|p| own(p).iter().product::<f32>() / p.weight.max(1e-9)).fold(0.0, f32::max);
    while high < total && place(&sizes(high), width, height).is_some() {
        high *= 2.0;
    }
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        match place(&sizes(middle), width, height) {
            Some(p) => (low, best, taken) = (middle, p, sizes(middle)),
            None => high = middle,
        }
    }
    let mut sheet = Image::from_fn(width, height, |_, _| [0, 0, 0, 255]);
    let mut spots = vec![];
    for ((p, at), size) in pieces.iter().zip(&best).zip(&taken) {
        let small = shrink(p, *size);
        for (row, line) in small.rgba.chunks(size[0] as usize).enumerate() {
            let to = ((at[1] + row as u32) * width + at[0]) as usize;
            sheet.rgba[to..to + line.len()].copy_from_slice(line);
        }
        // From the middle of the first texel to that of the last, so that nothing of a neighbour shows.
        let whole = [width as f32, height as f32];
        spots.push(Spot { at: std::array::from_fn(|k| (at[k] as f32 + 0.5) / whole[k]), size: std::array::from_fn(|k| (size[k] - 1) as f32 / whole[k]), low: p.low, high: p.high });
    }
    Some((sheet, spots))
}

/// Places for rectangles, each as low as it goes, the highest first.
fn place(sizes: &[[u32; 2]], width: u32, height: u32) -> Option<Vec<[u32; 2]>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sizes[i][1]), std::cmp::Reverse(sizes[i][0]), i));
    let mut filled = vec![0u32; width as usize];
    let mut out = vec![[0; 2]; sizes.len()];
    for i in order {
        let [w, h] = sizes[i];
        let (y, x) = (0..=width.checked_sub(w)?).map(|x| (filled[x as usize..(x + w) as usize].iter().copied().max().unwrap_or(0), x)).min()?;
        if y + h > height {
            return None;
        }
        filled[x as usize..(x + w) as usize].fill(y + h);
        out[i] = [x, y];
    }
    Some(out)
}

/// The used part of a picture on fewer texels: each the mean of what it covers, see-through texels without a say in the colour.
fn shrink(p: &Piece, size: [u32; 2]) -> Image {
    let side = [p.image.width as i32, p.image.height as i32];
    // The first and last texel stand on the corners of the used part.
    let range = |i: u32, k: usize| -> (i32, i32) {
        let step = (p.high[k] - p.low[k]) / (size[k] - 1) as f32 * side[k] as f32;
        let middle = p.low[k] * side[k] as f32 + i as f32 * step;
        let (from, to) = ((middle - step / 2.0).round() as i32, (middle + step / 2.0).round() as i32);
        // Only what is used, or its neighbours would show at the edge.
        let (low, high) = ((p.low[k] * side[k] as f32 + 0.01).floor() as i32, ((p.high[k] * side[k] as f32 - 0.01).ceil() as i32));
        let (from, to) = (from.clamp(low, (high - 1).max(low)), to.min(high.max(low + 1)));
        (from, to.max(from + 1))
    };
    let across: Vec<(i32, i32)> = (0..size[0]).map(|i| range(i, 0)).collect();
    let down: Vec<(i32, i32)> = (0..size[1]).map(|i| range(i, 1)).collect();
    Image::from_fn(size[0], size[1], |x, y| {
        let (mut sum, mut alpha, mut n) = ([0u64; 3], 0u64, 0u64);
        for v in down[y as usize].0..down[y as usize].1 {
            for u in across[x as usize].0..across[x as usize].1 {
                let t = p.image.rgba[(v.rem_euclid(side[1]) * side[0] + u.rem_euclid(side[0])) as usize];
                (0..3).for_each(|c| sum[c] += u64::from(t[c]) * u64::from(t[3]));
                alpha += u64::from(t[3]);
                n += 1;
            }
        }
        let c = |i: usize| (sum[i] + alpha / 2).checked_div(alpha).unwrap_or(0) as u8;
        [c(0), c(1), c(2), ((alpha + n / 2) / n.max(1)) as u8]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(color: [u8; 4], width: u32, height: u32, weight: f32) -> Piece {
        Piece { image: Image::from_fn(width, height, |_, _| color), low: [0.0; 2], high: [1.0; 2], weight }
    }
    /// What a console shows there: four texels mixed.
    fn look(i: &Image, uv: [f32; 2]) -> [f32; 3] {
        let p = [uv[0] * i.width as f32 - 0.5, uv[1] * i.height as f32 - 0.5];
        let texel = |x: i32, y: i32| i.rgba[(y.rem_euclid(i.height as i32) * i.width as i32 + x.rem_euclid(i.width as i32)) as usize];
        let (x, y) = (p[0].floor(), p[1].floor());
        let mut out = [0.0; 3];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let part = |d: i32, f: f32| if d == 1 { f } else { 1.0 - f };
            let share = part(dx, p[0] - x) * part(dy, p[1] - y);
            (0..3).for_each(|c| out[c] += share * f32::from(texel(x as i32 + dx, y as i32 + dy)[c]));
        }
        out
    }

    #[test]
    fn nothing_of_a_neighbour_shows() {
        let colors: Vec<[u8; 4]> = (0..23u8).map(|i| [i * 11, 255 - i * 9, i * 7 % 200, 255]).collect();
        let pieces: Vec<Piece> = colors.iter().enumerate().map(|(i, c)| plain(*c, 16 << (i % 4), 32 << (i % 3), 1.0 + i as f32)).collect();
        for (w, h) in [(128, 128), (256, 128), (64, 64)] {
            let (sheet, spots) = pack(&pieces, w, h).unwrap();
            for (c, s) in colors.iter().zip(&spots) {
                for uv in [[0.0, 0.0], [1.0, 1.0], [0.3, 1.0], [0.0, 0.7], [-3.0, 9.0]] {
                    let got = look(&sheet, s.uv(uv));
                    assert!((0..3).all(|k| (got[k] - f32::from(c[k])).abs() < 0.6), "{c:?} {got:?} at {uv:?} in {w} x {h}");
                }
            }
        }
        assert!(pack(&pieces, 8, 8).is_none());
    }

    #[test]
    fn a_heavier_piece_gets_more_and_the_sheet_is_used() {
        let (_, s) = pack(&[plain([9; 4], 256, 256, 3.0), plain([8; 4], 256, 256, 1.0), plain([7; 4], 256, 256, 1.0)], 128, 128).unwrap();
        let area = |s: &Spot| s.size[0] * s.size[1];
        assert!((area(&s[0]) / area(&s[1]) - 3.0).abs() < 0.3, "{s:?}");
        assert!(s.iter().map(area).sum::<f32>() > 0.6);
        // No picture is blown up.
        let (_, s) = pack(&[plain([9; 4], 16, 16, 1.0)], 128, 128).unwrap();
        assert_eq!(s[0].size, [15.0 / 128.0; 2]);
    }

    #[test]
    fn a_picture_that_repeats_goes_on() {
        // Left half dark, right half light, used from 0.5 to 1.5: light first.
        let image = Image::from_fn(32, 32, |x, _| if x < 16 { [10, 10, 10, 255] } else { [240, 240, 240, 255] });
        let (low, high) = used([[[2.5, 0.0], [3.5, 0.0], [2.5, 1.0]]].into_iter());
        assert_eq!((low, high), ([0.5, 0.0], [1.5, 1.0]));
        let (sheet, s) = pack(&[Piece { image, low, high, weight: 1.0 }], 64, 64).unwrap();
        assert!(look(&sheet, s[0].uv([0.6, 0.5]))[0] > 235.0 && look(&sheet, s[0].uv([1.4, 0.5]))[0] < 15.0);
    }
}
