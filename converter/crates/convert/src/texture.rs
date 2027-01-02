//! Textures: pictures of the game with sides that are powers of two.

use gamedata::{Game, Mirror, Picture};
use rayon::prelude::*;
use room::Image;
use std::collections::BTreeMap;

/// How strong light of its own may be at most in a picture, for the light that falls on it: more would take too much from what is dark.
const GLOWS: f32 = 2.0;

/// The name of a picture that shines where another is bright, for what has about `level` of light on it; and how much more of that it needs,
/// because its picture is darker.
pub fn glowing(path: &str, glow: &str, shine: [f32; 3], level: f32) -> (String, f32) {
    let most = shine.iter().fold(0.0f32, |m, v| m.max(*v)).min(GLOWS * level);
    (format!("{path}|{glow}|{:.3}|{:.3}|{:.3}|{level:.3}", shine[0], shine[1], shine[2]), (level + most) / level)
}

/// The picture itself with that light in it. More light than the picture has room for is cut off.
pub fn with_glow(mut image: Image, glow: &Image, shine: [f32; 3], level: f32) -> Image {
    let gain = glowing("", "", shine, level).1;
    let (w, h) = (image.width, image.height);
    for (i, p) in image.rgba.iter_mut().enumerate() {
        let (x, y) = (i as u32 % w * glow.width / w, i as u32 / w * glow.height / h);
        let own = glow.rgba[(y * glow.width + x) as usize];
        for c in 0..3 {
            let all = (level + shine[c] * f32::from(own[c]) / 255.0) / (level * gain);
            p[c] = (f32::from(p[c]) * all.min(1.0)).round() as u8;
        }
    }
    image
}

/// The name of a picture with what its metal reflects in it.
pub fn mirroring(path: &str, m: &Mirror) -> String {
    format!("{path}>{}>{}>{}>{:.3}", m.around, m.mask, u8::from(m.alpha), m.scale)
}

/// The file of a picture, whatever is added to it.
pub fn file(name: &str) -> &str {
    name.split(['|', '>', '^']).next().unwrap_or(name)
}

/// The picture itself with `around` added where the mask is bright, or where its alpha is. The engine draws no reflections, so what one would
/// see of them on average is in the picture, and light falls on it as on the rest.
pub fn with_mirror(mut image: Image, mask: &Image, alpha: bool, around: [f32; 3]) -> Image {
    let (w, h) = (image.width, image.height);
    for (i, p) in image.rgba.iter_mut().enumerate() {
        let (x, y) = (i as u32 % w * mask.width / w, i as u32 / w * mask.height / h);
        let there = mask.rgba[(y * mask.width + x) as usize];
        for c in 0..3 {
            p[c] = (f32::from(p[c]) + around[c] * f32::from(there[if alpha { 3 } else { c }])).round().min(255.0) as u8;
        }
    }
    image
}

/// `clear`: its alpha says where one sees through it; else it says nothing, and is 255 in what comes back.
pub fn read(game: &Game, path: &str, side: u32, clear: bool) -> Result<Image, String> {
    if let [path, glow, r, g, b, level] = path.split('|').collect::<Vec<_>>()[..] {
        let number = |v: &str| v.parse::<f32>().map_err(|e| e.to_string());
        let own = read(game, path, side, clear)?;
        // Without the second one nothing of it shines, but the light on it is as strong.
        let glow = read(game, glow, side, false).unwrap_or_else(|_| Image::from_fn(8, 8, |_, _| [0, 0, 0, 255]));
        return Ok(with_glow(own, &glow, [number(r)?, number(g)?, number(b)?], number(level)?));
    }
    if let [path, around, mask, alpha, scale] = path.split('>').collect::<Vec<_>>()[..] {
        let own = read(game, path, side, clear)?;
        let scale = scale.parse::<f32>().map_err(|e| e.to_string())?;
        // Without one of the two nothing is reflected.
        let (Ok(around), Ok(mask)) = (game.around(around), game.picture(mask, side)) else { return Ok(own) };
        let mask = Image { width: mask.width, height: mask.height, rgba: mask.rgba };
        return Ok(with_mirror(own, &mask, alpha == "1", around.map(|v| v * scale)));
    }
    if let [path, relief] = path.split('^').collect::<Vec<_>>()[..] {
        let Ok(relief) = game.picture(relief, u32::MAX) else { return read(game, path, side, clear) };
        let Picture { width, height, mut rgba } = game.picture(path, u32::MAX)?;
        rgba.iter_mut().for_each(|p| p[3] = 255);
        let relief = Image { width: relief.width, height: relief.height, rgba: relief.rgba };
        return Ok(even(&crate::relief::with_relief(Image { width, height, rgba }, &relief, side)));
    }
    let stored = |side| game.picture(path, side).map(|Picture { width, height, rgba }| Image { width, height, rgba });
    let mut image = stored(side)?;
    if !clear {
        image.rgba.iter_mut().for_each(|p| p[3] = 255);
    } else if image.rgba.iter().any(|p| p[3] < THERE) {
        // The smaller versions in the game's files have the colour of the clear texels mixed in, mostly black: a bush of 59 is 37.
        image = stored(u32::MAX)?;
    }
    let small = smaller(image, side);
    // Larger ones are only for sheets, which take any size.
    Ok(if side > 256 { small } else { even(&small) })
}

/// Texels with at least this alpha are drawn.
const THERE: u8 = 128;

/// Halved until neither side is longer than `side`. As much of it is there as before: leaves and wires would vanish otherwise.
pub fn smaller(image: Image, side: u32) -> Image {
    let there = |i: &Image| i.rgba.iter().filter(|p| p[3] >= THERE).count();
    let (before, all) = (there(&image), image.rgba.len());
    if before == all || image.width.max(image.height) <= side || soft(&image) {
        return image.fit(side);
    }
    let mut small = image.fit(side);
    let mut alphas: Vec<u8> = small.rgba.iter().map(|p| p[3]).collect();
    alphas.sort_unstable_by(|a, b| b.cmp(a));
    let wanted = (before * alphas.len()).div_ceil(all);
    if let Some(least) = wanted.checked_sub(1).map(|i| f32::from(alphas[i].max(1))) {
        small.rgba.iter_mut().for_each(|p| p[3] = (f32::from(p[3]) * f32::from(THERE) / least).round().min(255.0) as u8);
    }
    small
}

/// Nearest sizes that are powers of two from 8 to 256.
pub fn even(image: &Image) -> Image {
    let size = |v: u32| (((v as f32).log2().round().exp2()) as u32).clamp(8, 256);
    let (w, h) = (size(image.width), size(image.height));
    if (w, h) == (image.width, image.height) {
        return image.clone();
    }
    Image::from_fn(w, h, |x, y| image.rgba[((y * image.height / h) * image.width + x * image.width / w) as usize])
}

/// Average brightness of what can be seen of it, 0 to 1.
pub fn brightness(image: &Image) -> f32 {
    let (sum, alpha) = image.rgba.iter().fold((0u64, 0u64), |(s, a), p| {
        let light = p[..3].iter().map(|&c| u64::from(c)).sum::<u64>();
        (s + light * u64::from(p[3]), a + u64::from(p[3]))
    });
    sum as f32 / (alpha.max(1) as f32 * 765.0)
}

/// A picture darker than this, on average and from 0 to 1, is lightened, up to so many times: what is in one's hand is seen all the time, and
/// on a television a rifle of 21 of 255 is a hole in the picture. The colours stay to each other as they are.
const DIM: f32 = 40.0 / 255.0;
const LIGHTENED: f32 = 1.7;

pub fn in_hand(image: &mut Image) {
    let more = (DIM / brightness(image).max(1e-3)).min(LIGHTENED);
    if more <= 1.0 {
        return;
    }
    for p in &mut image.rgba {
        // The bright spots of a dark picture keep their colour too.
        let most = f32::from(p[0].max(p[1]).max(p[2]).max(1));
        let more = more.min(255.0 / most);
        p[..3].iter_mut().for_each(|c| *c = (f32::from(*c) * more).round() as u8);
    }
}

/// GS memory of an indexed texture and its palette.
pub fn cost(image: &Image) -> usize {
    room::gsmem::texture(image.width, image.height)
}

/// How somebody sees a texture: how many pixels of the pictures show it, by how many of them one whole texture is wide there,
/// in half powers of two.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen(BTreeMap<i32, f32>);

impl Seen {
    pub fn add(&mut self, pixels: f32, wide: f32) {
        *self.0.entry((wide.max(1e-3).log2() * 2.0).round() as i32).or_default() += pixels;
    }
    /// Pixels in which one misses something when a texture of this side is halved. With two texels in a pixel nobody does.
    fn missed(&self, side: f32) -> f32 {
        self.0.iter().map(|(&wide, pixels)| pixels * (1.0 - (side.log2() - wide as f32 / 2.0)).clamp(0.0, 1.0)).sum()
    }
}

/// How much of what one sees in a picture is in its finest details, which are gone when it is halved; from 0 to 1.
fn finest(image: &Image) -> f32 {
    /// Of the structural similarity, as in `outdoors against`: contrasts below its root hardly count.
    const FAINT: f32 = 58.5;
    // What one sees through a hole is as bright as most things.
    let bright = |x: u32, y: u32| {
        let [r, g, b, a] = image.rgba[(y * image.width + x) as usize].map(f32::from);
        (0.299 * r + 0.587 * g + 0.114 * b) * a / 255.0 + 90.0 * (1.0 - a / 255.0)
    };
    // The differences within squares of so many texels.
    let within = |n: u32| {
        let squares = (0..image.height / n).flat_map(|y| (0..image.width / n).map(move |x| (x * n, y * n)));
        let of = |(x, y): (u32, u32)| {
            let (sum, both) = (0..n * n).map(|i| bright(x + i % n, y + i / n)).fold((0.0, 0.0), |(s, b), v| (s + v, b + v * v));
            both / (n * n) as f32 - (sum / (n * n) as f32).powi(2)
        };
        squares.map(of).sum::<f32>() / (image.width / n * (image.height / n)).max(1) as f32
    };
    let (fine, all) = (within(2), within(8));
    fine / (2.0 * all - fine + FAINT).max(1.0)
}

/// Halves what is missed least for each byte that it frees, until all together take at most `most`. False when that is impossible.
pub fn squeeze_seen(images: &mut [Image], seen: &[Seen], most: usize) -> bool {
    // The next smaller picture that frees anything, and what that costs.
    let smaller = |i: &Image, s: &Seen| {
        let mut small = i.clone();
        while cost(&small) >= cost(i) {
            let side = small.width.max(small.height);
            small = (side > 8).then(|| even(&smaller(small, side / 2)))?;
        }
        Some((s.missed((i.width as f32 * i.height as f32).sqrt()) * finest(i) / (cost(i) - cost(&small)) as f32, small))
    };
    let mut all: usize = images.iter().map(cost).sum();
    let mut next: Vec<Option<(f32, Image)>> = images.par_iter().zip(seen).map(|(i, s)| smaller(i, s)).collect();
    while all > most {
        let least = next.iter().enumerate().filter_map(|(n, c)| Some((n, c.as_ref()?.0))).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((n, small)) = least.and_then(|(n, _)| Some((n, next[n].take()?.1))) else { return false };
        all = all - cost(&images[n]) + cost(&small);
        next[n] = smaller(&small, &seen[n]);
        images[n] = small;
    }
    true
}

/// Halve the costliest until all together take at most `most`. False when that is impossible.
pub fn squeeze(images: &mut [Image], most: usize) -> bool {
    while images.iter().map(cost).sum::<usize>() > most {
        let Some(i) = (0..images.len()).filter(|&i| images[i].width.max(images[i].height) > 8).max_by_key(|&i| (cost(&images[i]), images[i].width)) else { return false };
        let side = images[i].width.max(images[i].height) / 2;
        images[i] = even(&smaller(images[i].clone(), side));
    }
    true
}

/// Whether most of what is there is half see-through, as in smoke; leaves are so only at their edges.
pub fn soft(image: &Image) -> bool {
    let there = image.rgba.iter().filter(|p| p[3] >= 12).count();
    let half = image.rgba.iter().filter(|p| (12..200).contains(&p[3])).count();
    half * 10 > there * 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_become_powers_of_two() {
        let i = even(&Image::from_fn(100, 3, |x, _| [x as u8, 0, 0, 255]));
        assert_eq!((i.width, i.height), (128, 8));
        assert_eq!(i.rgba[127][0], 99);
    }

    #[test]
    fn metal_shows_what_is_around_it() {
        // A dark barrel beside wood; its mask is half as wide.
        let gun = Image::from_fn(16, 8, |x, _| if x < 8 { [20, 20, 20, 255] } else { [60, 40, 20, 200] });
        let mask = Image::from_fn(8, 8, |x, _| if x < 4 { [128, 128, 128, 0] } else { [0, 0, 0, 255] });
        let seen = with_mirror(gun.clone(), &mask, false, [0.4, 0.5, 2.5]);
        assert_eq!((seen.rgba[0], seen.rgba[7]), ([71, 84, 255, 255], [71, 84, 255, 255]), "and no more than white");
        assert_eq!(seen.rgba[8], gun.rgba[8], "wood does not");
        // The same picture as one of bumps, whose alpha counts.
        let seen = with_mirror(gun.clone(), &mask, true, [0.4, 0.5, 2.5]);
        assert_eq!((seen.rgba[0], seen.rgba[8]), (gun.rgba[0], [162, 168, 255, 200]));
    }

    #[test]
    fn a_weapon_can_be_told_apart() {
        let of = |r, g, b| Image::from_fn(8, 8, |x, _| if x == 0 { [200, 100, 50, 255] } else { [r, g, b, 255] });
        let held = |mut i: Image| { in_hand(&mut i); (i.rgba[0], i.rgba[1]) };
        // (7 * 60 + 350) / 24 = 32.1 of 255 becomes 40: 1.247 times.
        assert_eq!(held(of(30, 20, 10)), ([249, 125, 62, 255], [37, 25, 12, 255]));
        assert_eq!(held(of(6, 4, 2)), ([255, 128, 64, 255], [10, 7, 3, 255]), "no more than 1.7 times");
        assert_eq!(held(of(60, 50, 40)), ([200, 100, 50, 255], [60, 50, 40, 255]), "bright enough");
    }

    #[test]
    fn leaves_stay_when_a_picture_gets_smaller() {
        // Round leaves of many sizes here and there on black that cannot be seen.
        let leaf = |x: u32, y: u32| (0..90u32).any(|i| {
            let at = [i * 7919 % 256, i * 104_729 % 256].map(|v| v as f32);
            (x as f32 - at[0]).hypot(y as f32 - at[1]) < 1.0 + (i % 11) as f32
        });
        let leaves = Image::from_fn(256, 256, |x, y| if leaf(x, y) { [90, 80, 40, 255] } else { [0, 0, 0, 0] });
        let there = |i: &Image| i.rgba.iter().filter(|p| p[3] >= THERE).count() as f32 / i.rgba.len() as f32;
        for side in [128, 64, 32] {
            let small = smaller(leaves.clone(), side);
            assert!((there(&small) - there(&leaves)).abs() < 0.02, "{side}: {} of {}", there(&small), there(&leaves));
            assert!(small.rgba.iter().filter(|p| p[3] >= THERE).all(|p| p[..3] == [90, 80, 40]), "{side}: another colour");
        }
    }

    #[test]
    fn a_wire_is_whole_in_a_smaller_picture() {
        let wire = Image::from_fn(256, 256, |x, _| if x == 77 { [50, 50, 50, 255] } else { [0; 4] });
        for side in [128, 64, 32] {
            let small = smaller(wire.clone(), side);
            assert!((0..small.height).all(|y| small.rgba[(y * small.width + 77 * small.width / 256) as usize][3] >= THERE), "{side}");
        }
    }

    #[test]
    fn smoke_keeps_how_thick_it_is() {
        let smoke = Image::from_fn(64, 64, |x, _| [200, 200, 200, (x * 2) as u8]);
        assert_eq!(smaller(smoke.clone(), 32), smoke.fit(32));
    }

    #[test]
    fn what_nobody_sees_so_finely_is_halved_first() {
        // Boards one texel wide, seen from near by, from far away, and not at all; and a plain wall seen from near by.
        let boards = Image::from_fn(128, 128, |x, _| [if x % 2 == 0 { 40 } else { 160 }, 90, 90, 255]);
        let plain = Image::from_fn(128, 128, |_, _| [90, 90, 90, 255]);
        let from = |pixels, wide| {
            let mut s = Seen::default();
            s.add(pixels, wide);
            s
        };
        let seen = [from(5000.0, 400.0), from(5000.0, 40.0), Seen::default(), from(5000.0, 400.0)];
        let mut v = vec![boards.clone(), boards.clone(), boards, plain];
        let sides = |v: &[Image]| v.iter().map(|i| i.width).collect::<Vec<_>>();
        let whole = cost(&v[0]);
        assert!(squeeze_seen(&mut v, &seen, whole * 4 - 1) && sides(&v)[0] == 128 && sides(&v).iter().filter(|w| **w == 64).count() == 1);
        assert!(squeeze_seen(&mut v, &seen, whole + 3 * cost(&Image::from_fn(32, 32, |_, _| [9; 4]))));
        assert_eq!(v[0].width, 128, "{:?}", sides(&v));
        assert!(v[1..].iter().all(|i| i.width <= 64), "{:?}", sides(&v));
        assert!(!squeeze_seen(&mut v, &seen, 100));
    }

    #[test]
    fn squeezing_starts_with_the_largest() {
        let mut v = vec![Image::from_fn(256, 256, |_, _| [9; 4]), Image::from_fn(128, 64, |_, _| [9; 4])];
        assert!(squeeze(&mut v, 30_000));
        assert_eq!((v[0].width, v[1].width), (128, 128));
        assert!(!squeeze(&mut v, 100));
    }
}
