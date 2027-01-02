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
        // The console mixes a texel with its neighbours, and a black one that cannot be seen darkens the edge of the leaf beside it. So each has the
        // colour of what is beside it, and they have entries of their own: they must not be averaged with a visible colour.
        let edges: Vec<Option<[u8; 4]>> = if counts.remove(&[0; 4]).is_some() { self.beside_holes(&texels) } else { vec![] };
        let mut palette = vec![];
        if !edges.is_empty() {
            let mut counts: HashMap<[u8; 4], u32> = HashMap::new();
            edges.iter().flatten().for_each(|c| *counts.entry(*c).or_default() += 1);
            let mut colors: Vec<([u8; 4], u32)> = counts.into_iter().collect();
            colors.sort_unstable();
            palette = best_colors(colors, CLEAR.min(most / 16).max(1));
            if palette.is_empty() { palette.push([0; 4]) }
        }
        let clear = palette.len();
        let mut colors: Vec<([u8; 4], u32)> = counts.into_iter().collect();
        colors.sort_unstable();
        palette.extend(best_colors(colors, most - clear));
        let closest = |range: std::ops::Range<usize>, t: &[u8; 4]| range.min_by_key(|&i| distance(&palette[i], t)).unwrap_or(0) as u8;
        let mut nearest: HashMap<[u8; 4], u8> = HashMap::new();
        let indices = texels
            .iter()
            .enumerate()
            .map(|(i, t)| match t {
                [0, 0, 0, 0] => edges[i].map_or(0, |c| closest(0..clear, &c)),
                _ => *nearest.entry(*t).or_insert_with(|| closest(clear..palette.len(), t)),
            })
            .collect();
        palette.resize(256, [0; 4]);
        Indexed { width: self.width, height: self.height, palette, indices, alpha }
    }

    /// For each see-through texel the mean colour of the visible ones that touch it, with no alpha; the picture goes on beyond its sides.
    fn beside_holes(&self, texels: &[[u8; 4]]) -> Vec<Option<[u8; 4]>> {
        let (w, h) = (self.width as usize, self.height as usize);
        (0..texels.len()).map(|i| {
            if texels[i][3] != 0 { return None }
            let (mut sum, mut all) = ([0u32; 3], 0u32);
            for (dx, dy) in [(0, 1), (1, 0), (1, 1), (1, 2), (2, 1), (0, 0), (0, 2), (2, 0), (2, 2)] {
                let t = texels[(i / w + h + dy - 1) % h * w + (i % w + w + dx - 1) % w];
                (0..3).for_each(|k| sum[k] += u32::from(t[k]) * u32::from(t[3]));
                all += u32::from(t[3]);
            }
            let [r, g, b] = sum.map(|s| (s + all / 2).checked_div(all).unwrap_or(0) as u8);
            (all > 0).then_some([r, g, b, 0])
        }).collect()
    }
}

/// At most so many entries for what cannot be seen: hair and a strap on one sheet, or leaf and flower.
const CLEAR: usize = 4;

/// How often the colours move; after that they get better by less than a hundredth.
const ROUNDS: usize = 6;

fn distance(a: &[u8; 4], b: &[u8; 4]) -> u32 {
    (0..4).map(|i| u32::from(a[i].abs_diff(b[i])).pow(2) * if i == 3 { 16 } else { 1 }).sum()
}

/// The colours that are together least wrong, each difference squared and as often as it is there. First the box that is most wrong is cut where that
/// helps most, until there are so many; then each colour goes to the nearest of them, and they to the middle of theirs.
fn best_colors(colors: Vec<([u8; 4], u32)>, most: usize) -> Vec<[u8; 4]> {
    struct Box { of: Vec<([u8; 4], u32)>, wrong: [f64; 4] }
    // Alpha counts as in `distance`.
    const COUNTS: [f64; 4] = [1.0, 1.0, 1.0, 16.0];
    let wrong = |n: f64, sum: f64, squares: f64| (squares - sum * sum / n).max(0.0);
    let new = |of: Vec<([u8; 4], u32)>| {
        let of_channel = |c: usize| {
            let (n, sum, squares) = of.iter().fold((0.0, 0.0, 0.0), |s, x| { let (v, n) = (f64::from(x.0[c]), f64::from(x.1)); (s.0 + n, s.1 + n * v, s.2 + n * v * v) });
            wrong(n, sum, squares) * COUNTS[c]
        };
        // (One colour alone is right, whatever the sums are rounded to.)
        Box { wrong: if of.len() < 2 { [0.0; 4] } else { std::array::from_fn(of_channel) }, of }
    };
    if colors.is_empty() { return vec![] }
    let mut boxes = vec![new(colors.clone())];
    while boxes.len() < most {
        let Some(i) = (0..boxes.len()).filter(|&i| boxes[i].of.len() > 1).max_by(|&a, &b| boxes[a].wrong.iter().sum::<f64>().total_cmp(&boxes[b].wrong.iter().sum()).then(b.cmp(&a))) else { break };
        let Box { mut of, wrong: by } = boxes.swap_remove(i);
        let c = (0..4).max_by(|&a, &b| by[a].total_cmp(&by[b]).then(b.cmp(&a))).unwrap_or(0);
        of.sort_unstable_by_key(|x| (x.0[c], x.0));
        let add = |s: (f64, f64, f64), x: &([u8; 4], u32)| { let (v, n) = (f64::from(x.0[c]), f64::from(x.1)); (s.0 + n, s.1 + n * v, s.2 + n * v * v) };
        let all = of.iter().fold((0.0, 0.0, 0.0), add);
        let (mut left, mut best) = ((0.0, 0.0, 0.0), (f64::MAX, 1));
        for (k, x) in of.iter().enumerate().take(of.len() - 1) {
            left = add(left, x);
            let both = wrong(left.0, left.1, left.2) + wrong(all.0 - left.0, all.1 - left.1, all.2 - left.2);
            if both < best.0 { best = (both, k + 1) }
        }
        let rest = of.split_off(best.1);
        boxes.extend([new(of), new(rest)]);
    }
    let middle = |of: &mut dyn Iterator<Item = &([u8; 4], u32)>| {
        let (sums, n) = of.fold(([0u64; 4], 0u64), |(s, n), x| (std::array::from_fn(|c| s[c] + u64::from(x.0[c]) * u64::from(x.1)), n + u64::from(x.1)));
        (n > 0).then(|| sums.map(|s| ((s + n / 2) / n) as u8))
    };
    let mut palette: Vec<[u8; 4]> = boxes.iter().filter_map(|b| middle(&mut b.of.iter())).collect();
    for _ in 0..ROUNDS {
        let mut of: Vec<Vec<([u8; 4], u32)>> = vec![vec![]; palette.len()];
        for x in &colors {
            of[(0..palette.len()).min_by_key(|&i| distance(&palette[i], &x.0)).unwrap_or(0)].push(*x);
        }
        let new: Vec<[u8; 4]> = palette.iter().zip(&of).map(|(old, of)| middle(&mut of.iter()).unwrap_or(*old)).collect();
        if new == palette { break }
        palette = new;
    }
    palette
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

    /// Law 1.17: a yellow number on a back was orange, for the face and its many shades took the colours.
    #[test]
    fn a_small_mark_keeps_its_colour() {
        let face = |n: u32| { let v = 60 + n * 7919 % 150; [v as u8 + 40, (v * 7 / 10) as u8 + (n % 9) as u8, (v / 2) as u8 + (n % 7) as u8, 255] };
        let cloth = |n: u32| { let v = (n * 104_729 % 90) as u8; [v / 2 + 10, v / 2 + 14, v + 40, 255] };
        let brown = |n: u32| { let v = (n * 31 % 120) as u8; [v + 90, v / 2 + 40, v / 5, 255] };
        let yellow = [230, 190, 40, 255];
        // Of 65,536 texels 100 are the number; the face counts twelve times, as on the sheet of a person.
        let img = Image::from_fn(256, 256, |x, y| { let n = y * 256 + x; if n % 655 == 0 { yellow } else if y < 150 { face(n) } else if y < 220 { cloth(n) } else { brown(n) } });
        for most in [256, 64] {
            let out = img.index_to(Alpha::Opaque, most);
            let got = out.palette[out.indices[0] as usize];
            assert!(distance(&got, &yellow) < 20 * 20, "{most} colours: {got:?}");
            let all: u64 = out.indices.iter().zip(&img.rgba).map(|(&i, p)| u64::from(distance(&out.palette[i as usize], p))).sum();
            println!("{most}: {:.2} off on the average", (all as f64 / img.rgba.len() as f64).sqrt());
        }
    }

    #[test]
    fn cutouts_keep_what_is_clear_apart() {
        let img = Image::from_fn(8, 8, |x, _| if x < 4 { [200, 10, 10, 20] } else { [10, 200, 10, 250] });
        let out = img.index(Alpha::Cutout);
        assert_eq!(out.palette[out.indices[0] as usize], [10, 200, 10, 0], "beside the visible half, where the picture begins anew");
        assert_eq!(out.palette[out.indices[1] as usize][3], 0);
        assert_eq!(out.palette[out.indices[7] as usize], [10, 200, 10, 255]);
    }

    /// Law 1.18: see-through texels were black, and the console mixes neighbours, so every leaf and strand of hair had a dark edge.
    #[test]
    fn what_has_holes_has_no_dark_edge() {
        let (green, straw) = ([90, 140, 60], [210, 190, 110]);
        // Small leaves of two colours with holes between, as far as the sides, for such a picture goes on and on.
        let leaf = |x: u32, y: u32| ((x / 3 + y / 5) % 2 == 0).then_some(if x < 32 { green } else { straw });
        for (alpha, full) in [(Alpha::Cutout, 255), (Alpha::Blend, 180)] {
            let out = Image::from_fn(64, 64, |x, y| leaf(x, y).map_or([0; 4], |c| [c[0], c[1], c[2], full])).index(alpha);
            let texel = |x: u32, y: u32| out.palette[out.indices[(y % 64 * 64 + x % 64) as usize] as usize].map(f32::from);
            for (x, y) in (0..64).flat_map(|y| (0..64).map(move |x| (x, y))) {
                for (u, v) in [(0.5, 0.0), (0.0, 0.5), (0.3, 0.1), (0.1, 0.4), (0.25, 0.25)] {
                    // What the console shows between four texels.
                    let four = [(0, 0, (1.0 - u) * (1.0 - v)), (1, 0, u * (1.0 - v)), (0, 1, (1.0 - u) * v), (1, 1, u * v)];
                    let seen: [f32; 4] = std::array::from_fn(|k| four.iter().map(|(dx, dy, s)| texel(x + dx, y + dy)[k] * s).sum());
                    if seen[3] < 0.5 * full as f32 { continue }
                    let of = |c: [u8; 3]| (0..3).map(|k| (seen[k] - f32::from(c[k])).abs()).fold(0.0, f32::max);
                    // Where both colours meet any mixture of them is right.
                    let near = (x + 2) % 32 < 4;
                    assert!(near || of(green).min(of(straw)) < 6.0, "{alpha:?} at {x} {y}: {seen:?}");
                }
            }
        }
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
