//! The relief of a picture, put into the picture itself (law 57.27). The game lights each dot by its relief; the engine lights corners, and what the game shows as
//! cracks and broken edges would be gone: a cliff of it is a potato. So creases are darker in the picture and edges brighter, the same from whatever
//! side the light comes, for a rock may stand on its head. On the average the picture is as bright as it was.

use room::Image;

/// How much a crease is darker, or an edge brighter, where it is as strong as they are on the average (the root of the mean square).
const STRENGTH: f32 = 0.14;
/// How much of what shrinking takes from the difference between a dot and those about it is given back.
const SHARP: f32 = 0.6;
/// Creases so many dots wide at 1,024 a side, and how much each width counts: the widest are the layers of the rock, which one sees from afar.
const WIDTHS: [(usize, f32); 6] = [(1, 0.6), (2, 0.8), (4, 1.0), (8, 1.0), (16, 1.3), (32, 1.3)];
/// What a dot is compared with to say whether the picture itself is dark there.
const ABOUT: usize = 8;

/// The name of a half of a picture each way, which repeats itself, with that relief in it.
pub fn named(path: &str, relief: &str) -> String {
    format!("{path}^{relief}")
}

/// One number a dot, which goes on at the other border.
struct Field {
    wide: usize,
    high: usize,
    of: Vec<f32>,
}

impl Field {
    fn new(i: &Image, of: impl Fn(&[u8; 4]) -> f32) -> Field {
        Field { wide: i.width as usize, high: i.height as usize, of: i.rgba.iter().map(of).collect() }
    }

    fn at(&self, x: usize, y: usize) -> f32 {
        self.of[y % self.high * self.wide + x % self.wide]
    }

    /// The mean of the dots up to `r` away, each way.
    fn blurred(&self, r: usize) -> Field {
        let line = |n: usize, get: &dyn Fn(usize) -> f32| {
            let mut sum: f64 = (0..=2 * r).map(|k| f64::from(get((k + n * r.div_ceil(n) - r) % n))).sum();
            (0..n).map(|x| {
                let mean = sum / (2 * r + 1) as f64;
                sum += f64::from(get((x + r + 1) % n)) - f64::from(get((x + n * r.div_ceil(n) - r) % n));
                mean as f32
            }).collect::<Vec<f32>>()
        };
        let across: Vec<f32> = (0..self.high).flat_map(|y| line(self.wide, &|x| self.of[y * self.wide + x])).collect();
        let mut of = vec![0.0; across.len()];
        for x in 0..self.wide {
            for (y, v) in line(self.high, &|y| across[y * self.wide + x]).into_iter().enumerate() { of[y * self.wide + x] = v }
        }
        Field { of, ..*self }
    }

    /// How much more it is `k` dots on than `k` dots back, to the right or down.
    fn rises(&self, k: usize, down: bool) -> Vec<f32> {
        let (w, h) = (self.wide, self.high);
        (0..w * h).map(|n| { let (x, y) = (n % w, n / w); if down { self.at(x, y + k) - self.at(x, y + h - k % h) } else { self.at(x + k, y) - self.at(x + w - k % w, y) } }).collect()
    }
}

/// Of each dot how much it is an edge (more than 0) or a crease (less), 1 in the root of the mean square.
fn edges(image: &Image, relief: &Image) -> Vec<f32> {
    let light = Field::new(image, |p| f32::from(p[0]) * 0.299 + f32::from(p[1]) * 0.587 + f32::from(p[2]) * 0.114);
    let about = light.blurred(ABOUT);
    let own: Vec<f32> = light.of.iter().zip(&about.of).map(|(a, b)| a - b).collect();
    let mut sum = vec![0.0; own.len()];
    for (c, down) in [(0, false), (1, true)] {
        let lean = Field::new(relief, |p| { let n = [p[0], p[1], p[2]].map(|v| f32::from(v) / 127.5 - 1.0); n[c] / n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3) });
        // Not all reliefs of the game count the same way as positive; a crease is dark in the picture itself too.
        let sign = lean.rises(1, down).iter().zip(&own).map(|(a, b)| a * b).sum::<f32>().signum();
        for (k, much) in WIDTHS { lean.blurred(if k == 1 { 0 } else { k }).rises(k, down).iter().zip(&mut sum).for_each(|(v, s)| *s += v * much * sign) }
    }
    let all = (sum.iter().map(|v| v * v).sum::<f32>() / sum.len().max(1) as f32).sqrt().max(1e-6);
    sum.iter().map(|v| v / all).collect()
}

/// A half of it each way that goes on at its other border: the one of 64 that is most even, for what stands out in it would be seen again and again.
fn half(i: &Image) -> Image {
    let (w, h) = (i.width, i.height);
    let coarse = i.clone().fit(8);
    let (cw, ch) = (coarse.width, coarse.height);
    let bright = |x: u32, y: u32| coarse.rgba[(y % ch * cw + x % cw) as usize][..3].iter().map(|&v| f32::from(v)).sum::<f32>();
    let mean = (0..cw * ch).map(|k| bright(k % cw, k / cw)).sum::<f32>() / (cw * ch) as f32;
    let uneven = |at: u32| (0..cw / 2 * (ch / 2)).map(|k| (bright(at % cw + k % (cw / 2), at / cw + k / (cw / 2)) - mean).powi(2)).sum::<f32>();
    let at = (0..cw * ch).min_by(|a, b| uneven(*a).total_cmp(&uneven(*b))).unwrap_or(0);
    let (x0, y0) = (at % cw * (w / cw), at / cw * (h / ch));
    let (hw, hh) = (w / 2, h / 2);
    let get = |x: u32, y: u32| i.rgba[((y0 + y) % h * w + (x0 + x) % w) as usize].map(f32::from);
    // Its last quarter becomes what lies before its first.
    let share = |v: u32, n: u32| (v as f32 - (n - n / 4) as f32).max(0.0) / (n / 4) as f32;
    Image::from_fn(hw, hh, |x, y| {
        let (a, b) = (share(x, hw), share(y, hh));
        let four = [get(x, y), get(x + w - hw, y), get(x, y + h - hh), get(x + w - hw, y + h - hh)];
        std::array::from_fn(|c| ((four[0][c] * (1.0 - a) + four[1][c] * a) * (1.0 - b) + (four[2][c] * (1.0 - a) + four[3][c] * a) * b).round() as u8)
    })
}

/// Half of the picture each way with its relief in it, with sides of at most `side`: it lies there twice as often, and its dots are half as wide.
pub fn with_relief(image: Image, relief: &Image, side: u32) -> Image {
    let (w, h) = (image.width.min(relief.width), image.height.min(relief.height));
    let (mut image, relief) = (image.fit(w.max(h)), relief.clone().fit(w.max(h)));
    if (image.width, image.height) != (relief.width, relief.height) { return half(&image).fit(side) }
    let mean = |i: &Image| -> [f32; 3] { std::array::from_fn(|c| i.rgba.iter().map(|p| f32::from(p[c])).sum::<f32>() / i.rgba.len() as f32) };
    let before = mean(&image);
    let edges = edges(&image, &relief);
    for (p, e) in image.rgba.iter_mut().zip(edges) {
        let by = (1.0 + STRENGTH * e).clamp(0.35, 1.9);
        p[..3].iter_mut().for_each(|v| *v = (f32::from(*v) * by).round().min(255.0) as u8);
    }
    let mut small = half(&image).fit(side);
    let about: [Field; 3] = std::array::from_fn(|c| Field::new(&small, |p| f32::from(p[c])).blurred(2));
    let after = mean(&small);
    for (k, p) in small.rgba.iter_mut().enumerate() {
        for c in 0..3 {
            let v = f32::from(p[c]);
            p[c] = (v + SHARP * (v - about[c].of[k]) + before[c] - after[c]).round().clamp(0.0, 255.0) as u8;
        }
    }
    small
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall of bricks: flat, with a groove every 32 dots, whose sides lean towards its middle. `way`: what counts as down in the relief.
    fn bricks(way: f32) -> (Image, Image) {
        let groove = |x: u32| match x % 32 { 14 | 15 => 1.0, 17 | 18 => -1.0, _ => 0.0f32 };
        let lean = |v: f32| (127.5 + 90.0 * v).round() as u8;
        (Image::from_fn(128, 128, |x, y| if x % 32 == 16 || y % 32 == 16 { [90, 80, 70, 255] } else { [110, 100, 90, 255] }), Image::from_fn(128, 128, |x, y| [lean(groove(x)), lean(groove(y) * way), 220, 255]))
    }

    fn bright(i: &Image) -> f32 {
        i.rgba.iter().map(|p| f32::from(p[0])).sum::<f32>() / i.rgba.len() as f32
    }

    /// Law 57.27.
    #[test]
    fn creases_are_darker_whichever_way_the_relief_counts() {
        let (image, relief) = bricks(1.0);
        let made = with_relief(image.clone(), &relief, 128);
        let other = with_relief(image.clone(), &bricks(-1.0).1, 128);
        assert!(made.rgba.iter().flatten().zip(other.rgba.iter().flatten()).all(|(a, b)| a.abs_diff(*b) <= 2), "but for rounding");
        // Of an even wall the first quarter is taken, and its first bricks are as they were.
        let at = |i: &Image, x: u32, y: u32| i32::from(i.rgba[(y * i.width + x) as usize][0]);
        assert_eq!((made.width, made.height), (64, 64));
        let (before, after) = (at(&image, 4, 4) - at(&image, 16, 4), at(&made, 4, 4) - at(&made, 16, 4));
        assert!(after > before + 10, "{after} {before}");
        assert!((bright(&made) - bright(&image)).abs() < 0.6, "{} {}", bright(&made), bright(&image));
    }

    #[test]
    fn half_of_it_goes_on_at_its_other_border() {
        let wave = Image::from_fn(128, 128, |x, y| [(100.0 + 40.0 * (x as f32 * std::f32::consts::TAU / 128.0).sin()) as u8, (y * 2) as u8, 90, 255]);
        let made = half(&wave);
        assert_eq!((made.width, made.height), (64, 64));
        for k in 0..64 {
            let (a, b) = (made.rgba[k * 64 + 63], made.rgba[k * 64]);
            assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 12), "{a:?} {b:?}");
        }
    }
}
