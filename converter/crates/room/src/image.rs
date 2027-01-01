//! Textures: shrinking and conversion to 8-bit indexed colour.

use std::collections::HashMap;

/// Straight RGBA8, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<[u8; 4]>,
}

/// What a texture's alpha means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Alpha {
    /// Nothing: every texel covers.
    Opaque,
    /// Texels below one half are not drawn.
    Cutout,
    /// How much of the background is replaced.
    Blend,
    /// How much of the colour is added to the background.
    Add,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Indexed {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8 in index order, always 256 entries.
    pub palette: Vec<[u8; 4]>,
    pub indices: Vec<u8>,
    pub alpha: Alpha,
}

impl Image {
    pub fn from_fn(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let rgba = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| f(x, y)).collect();
        Image { width, height, rgba }
    }

    /// Every colour becomes `by` times what it was.
    pub fn mix(&mut self, by: &[[f32; 3]; 3]) {
        for p in &mut self.rgba {
            let c = [p[0], p[1], p[2]].map(f32::from);
            for (to, r) in p.iter_mut().zip(by) {
                *to = (r[0] * c[0] + r[1] * c[1] + r[2] * c[2]).round() as u8;
            }
        }
    }

    /// Halve until neither side is longer than `side`.
    pub fn fit(mut self, side: u32) -> Image {
        while self.width.max(self.height) > side.max(1) {
            self = self.halve();
        }
        self
    }

    fn halve(&self) -> Image {
        let (w, h) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let (sx, sy) = (self.width / w, self.height / h);
        Image::from_fn(w, h, |x, y| {
            // Weighted by alpha, so that see-through texels do not bleed their colour.
            let (mut sum, mut alpha, mut n) = ([0u32; 3], 0u32, 0u32);
            for dy in 0..sy {
                for dx in 0..sx {
                    let p = self.rgba[((y * sy + dy) * self.width + x * sx + dx) as usize];
                    let a = u32::from(p[3]);
                    for c in 0..3 {
                        sum[c] += u32::from(p[c]) * a;
                    }
                    alpha += a;
                    n += 1;
                }
            }
            let c = |i: usize| (sum[i] + alpha / 2).checked_div(alpha).unwrap_or(0) as u8;
            [c(0), c(1), c(2), ((alpha + n / 2) / n) as u8]
        })
    }

    pub fn index(&self, alpha: Alpha) -> Indexed {
        self.index_to(alpha, 256)
    }

    /// With so many colours at most. The palette still has 256 entries.
    pub fn index_to(&self, alpha: Alpha, most: usize) -> Indexed {
        let texel = |p: &[u8; 4]| match alpha {
            Alpha::Blend | Alpha::Add if p[3] < 2 => [0; 4],
            Alpha::Blend | Alpha::Add => *p,
            Alpha::Cutout if p[3] < 128 => [0; 4],
            _ => [p[0], p[1], p[2], 255],
        };
        let texels: Vec<[u8; 4]> = self.rgba.iter().map(texel).collect();
        let mut counts: HashMap<[u8; 4], u32> = HashMap::new();
        for t in &texels {
            *counts.entry(*t).or_default() += 1;
        }
        let mut colors: Vec<([u8; 4], u32)> = counts.into_iter().collect();
        colors.sort_unstable();
        // The see-through entry must not be averaged with a visible colour.
        let clear = colors.first().is_some_and(|c| c.0[3] == 0);
        let mut palette = if clear { vec![[0; 4]] } else { vec![] };
        palette.extend(median_cut(colors.split_off(usize::from(clear)), most - usize::from(clear)));
        let mut nearest: HashMap<[u8; 4], u8> = HashMap::new();
        let indices = texels
            .iter()
            .map(|t| *nearest.entry(*t).or_insert_with(|| (0..palette.len()).min_by_key(|&i| distance(&palette[i], t)).unwrap_or(0) as u8))
            .collect();
        palette.resize(256, [0; 4]);
        Indexed { width: self.width, height: self.height, palette, indices, alpha }
    }
}

fn distance(a: &[u8; 4], b: &[u8; 4]) -> u32 {
    (0..4).map(|i| u32::from(a[i].abs_diff(b[i])).pow(2) * if i == 3 { 16 } else { 1 }).sum()
}

fn median_cut(colors: Vec<([u8; 4], u32)>, most: usize) -> Vec<[u8; 4]> {
    let widest = |b: &[([u8; 4], u32)]| {
        (0..4)
            .map(|c| {
                let v = b.iter().map(|x| x.0[c]);
                (v.clone().max().unwrap_or(0) - v.min().unwrap_or(0), c)
            })
            .max()
            .unwrap_or((0, 0))
    };
    let mut boxes = if colors.is_empty() { vec![] } else { vec![colors] };
    while boxes.len() < most {
        let pick = (0..boxes.len()).filter(|&i| boxes[i].len() > 1).max_by_key(|&i| u64::from(widest(&boxes[i]).0) * boxes[i].iter().map(|c| u64::from(c.1)).sum::<u64>());
        let Some(i) = pick else { break };
        let mut b = boxes.swap_remove(i);
        let c = widest(&b).1;
        b.sort_unstable_by_key(|x| (x.0[c], x.0));
        let half = b.iter().map(|x| u64::from(x.1)).sum::<u64>() / 2;
        let mut seen = 0;
        let cut = b.iter().position(|x| { seen += u64::from(x.1); seen > half }).unwrap_or(0).clamp(1, b.len() - 1);
        let rest = b.split_off(cut);
        boxes.push(b);
        boxes.push(rest);
    }
    boxes
        .iter()
        .map(|b| {
            let n: u64 = b.iter().map(|c| u64::from(c.1)).sum();
            std::array::from_fn(|i| ((b.iter().map(|c| u64::from(c.0[i]) * u64::from(c.1)).sum::<u64>() + n / 2) / n) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn few_colours_survive_exactly() {
        let img = Image::from_fn(16, 16, |x, y| [x as u8 * 16, y as u8 * 16, 7, 255]);
        let out = img.index(Alpha::Opaque);
        let back: Vec<[u8; 4]> = out.indices.iter().map(|&i| out.palette[i as usize]).collect();
        assert_eq!(back, img.rgba);
    }

    #[test]
    fn many_colours_stay_close() {
        let img = Image::from_fn(128, 128, |x, y| [x as u8 * 2, y as u8 * 2, (x ^ y) as u8, 255]);
        let out = img.index(Alpha::Opaque);
        let worst = out.indices.iter().zip(&img.rgba).map(|(&i, p)| distance(&out.palette[i as usize], p)).max().unwrap();
        assert!(worst < 48 * 48, "{worst}");
    }

    #[test]
    fn cutouts_keep_one_clear_entry() {
        let img = Image::from_fn(8, 8, |x, _| if x < 4 { [200, 10, 10, 20] } else { [10, 200, 10, 250] });
        let out = img.index(Alpha::Cutout);
        assert_eq!(out.palette[out.indices[0] as usize], [0; 4]);
        assert_eq!(out.palette[out.indices[7] as usize], [10, 200, 10, 255]);
    }

    #[test]
    fn blended_textures_keep_their_alpha() {
        let img = Image::from_fn(64, 4, |x, _| [90, 90, 90, x as u8 * 4]);
        let out = img.index(Alpha::Blend);
        assert!((1..64).all(|x| out.palette[out.indices[x] as usize][3] == x as u8 * 4));
    }

    #[test]
    fn shrinking_ignores_the_colour_of_clear_texels() {
        let img = Image::from_fn(2, 2, |x, _| if x == 0 { [255, 0, 0, 0] } else { [0, 100, 0, 255] });
        assert_eq!(img.fit(1).rgba, vec![[0, 100, 0, 128]]);
    }
}
