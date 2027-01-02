//! The law of the levels: what a level shows at the smallest distance at which a list uses it, against the game's own mesh at the same distance,
//! drawn from eight sides. A number for the whole picture is blind to a house without its front wall; this is not. The levels are made with it (`Court`),
//! and every list can be judged by it afterwards.

use super::give::{Given, Listed, TILES};
use super::*;
use crate::trial::Shown;
use std::sync::atomic::Ordering::Relaxed;

const WIDE: usize = 960;
const TALL: usize = 640;
pub const SIDES: usize = 8;
/// Nobody is nearer to a thing than this, in units, and so high are his eyes over its foot.
pub(super) const NEAREST: f32 = 100.0;
const EYE: f32 = 114.0;
/// A dot is open where so many times fewer dots around it are there as in the game's own mesh. Around: this many to each side, so an edge may
/// move by two dots, and a thin line anywhere within them.
const FEWER: f32 = 0.35;
const AROUND: usize = 2;
/// What lies so many dots behind the surface of the game, and this part of the whole depth of the shape, is not that surface: one looks through a
/// hole at the wall behind. A rock may be flatter by less than that.
const BEHIND: f32 = 8.0;
const DEEP: f32 = 0.15;
/// Side of the squares whose mean colours are compared, how many dots of one must be there in both, and from which difference on it is wrong.
const TILE_DOTS: usize = 8;
const ENOUGH: u32 = 20;
pub const WRONG: f32 = 32.0;
/// A single part is judged from where one sees so much of it.
const SEEN_OF_IT: f32 = 0.4;

/// What a level may lack, by how far away it is seen (up to so many units): the largest hole and the largest patch of wrong colour, against the root of
/// the dots that the game covers, and how much of these may be open in all. A level is made for `Aim` and must never be worse than `Law`. These are the
/// numbers of the land in pieces of version 0.1.0, of 1,990 levels in 64 places of a town: for `Law` those that 95 of 100 of its things keep, for `Aim`
/// 90 of 100 (but never half of a thing open). Plants have their own, for some of their leaves stand for all.
type Limits = (f32, [f32; 3], [f32; 3]);
const THINGS: [Limits; 5] = [
    (150.0, [31.0, 9.6, 0.31], [46.0, 19.8, 0.44]),
    (400.0, [14.0, 3.5, 0.27], [21.4, 4.8, 0.56]),
    (1200.0, [13.0, 2.6, 0.34], [18.7, 4.2, 0.56]),
    (3000.0, [17.6, 1.6, 0.5], [24.0, 2.9, 0.8]),
    (f32::MAX, [19.8, 1.4, 0.5], [23.9, 2.3, 0.8]),
];
const PLANTS: [Limits; 5] = [
    (150.0, [30.7, 9.5, 0.5], [36.5, 10.7, 0.64]),
    (400.0, [10.2, 8.2, 0.44], [13.9, 11.1, 0.49]),
    (1200.0, [4.4, 3.5, 0.31], [7.2, 5.4, 0.36]),
    (3000.0, [2.3, 3.4, 0.14], [3.3, 3.7, 0.22]),
    (f32::MAX, [2.3, 3.4, 0.14], [3.3, 3.7, 0.22]),
];
/// A plant may cover so many more dots beside those that the game covers, against these: its leaves are not made larger to stand for others.
const BESIDES: [f32; 2] = [0.2, 0.3];
/// What is smaller than this does not count: a hole of so many dots, two squares of wrong colour, and so many dots open in all.
const SMALL: [f32; 3] = [64.0, 128.0, 300.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Aim,
    Law,
}

impl Fault {
    /// How many times more it lacks than it may, by the worst of the four. From 1 on it is refused.
    #[must_use]
    pub fn over(&self, far: f32, plant: bool, which: Which) -> f32 {
        self.each(far, plant, which).into_iter().fold(0.0, f32::max)
    }

    /// The same for each: the hole, the wrong colour, all that is open, and of a plant what it covers besides.
    #[must_use]
    pub fn each(&self, far: f32, plant: bool, which: Which) -> [f32; 4] {
        let l = if plant { &PLANTS } else { &THINGS }.iter().find(|l| far < l.0).unwrap_or(&THINGS[4]);
        let l = if which == Which::Aim { l.1 } else { l.2 };
        let root = (self.dots.max(1) as f32).sqrt();
        let of = |v: u32, may: f32, small: f32| v as f32 / may.max(small);
        [of(self.patch, l[0] * root, SMALL[0]), of(self.wrong_patch, l[1] * root, SMALL[1]), of(self.open, l[2] * self.dots as f32, SMALL[2]), if plant { of(self.more, BESIDES[which as usize] * self.dots as f32, SMALL[2]) } else { 0.0 }]
    }
}

type V3 = [f32; 3];

fn dot(a: V3, b: V3) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// A picture in ever smaller sizes: colours, and which of its dots are there.
pub struct Small {
    sizes: Vec<(usize, usize, Vec<V3>)>,
    there: Vec<bool>,
}

impl Small {
    pub(super) fn new(p: &Shown) -> Small {
        let i = &p.image;
        let there = i.rgba.iter().map(|c| p.alpha == Alpha::Opaque || c[3] >= 128).collect();
        let mut sizes = vec![(i.width as usize, i.height as usize, i.rgba.iter().map(|c| [0, 1, 2].map(|k| f32::from(c[k]))).collect::<Vec<_>>())];
        while let Some((w, h, of)) = sizes.last().filter(|s| s.0 > 1 && s.1 > 1) {
            let (w, h) = (*w, *h);
            let next = (0..h / 2).flat_map(|y| (0..w / 2).map(move |x| (x, y))).map(|(x, y)| std::array::from_fn(|k| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| of[(2 * y + b) * w + 2 * x + a][k]).sum::<f32>() / 4.0)).collect();
            sizes.push((w / 2, h / 2, next));
        }
        Small { sizes, there }
    }

    pub(super) fn at(&self, uv: [f32; 2], size: usize) -> Option<V3> {
        let of = |(w, h): (usize, usize)| {
            let c = |v: f32, n: usize| ((v - v.floor()) * n as f32) as usize % n;
            c(uv[1], h) * w + c(uv[0], w)
        };
        let (w, h, _) = self.sizes[0];
        if !self.there[of((w, h))] {
            return None;
        }
        let (w, h, colours) = &self.sizes[size.min(self.sizes.len() - 1)];
        Some(colours[of((*w, *h))])
    }
}

/// What is drawn: triangles with their light, and their picture.
pub struct Mould {
    pub picture: usize,
    pub corners: Vec<Point>,
}

/// One look at something.
#[derive(Clone)]
pub struct Look {
    pub depth: Vec<f32>,
    pub colours: Vec<[u8; 3]>,
    /// The part of the picture in which anything is.
    pub low: [usize; 2],
    pub high: [usize; 2],
    deep: f32,
}

pub struct Eye {
    at: V3,
    right: V3,
    up: V3,
    ahead: V3,
    /// How far something may lie behind where it should.
    deep: f32,
}

impl Eye {
    /// From this side of a box, so far from it.
    pub fn new(low: &V3, high: &V3, side: usize, far: f32) -> Eye {
        let a = side as f32 * std::f32::consts::TAU / SIDES as f32;
        let (s, c) = a.sin_cos();
        let m: V3 = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
        let half = [0, 1].map(|i| (high[i] - low[i]) / 2.0);
        // To the border of the box in this direction, not of its circle.
        let to = (half[0] / s.abs().max(1e-6)).min(half[1] / c.abs().max(1e-6));
        let off = to + far.max(NEAREST);
        let at = [m[0] - s * off, m[1] - c * off, low[2] + EYE];
        let d: V3 = std::array::from_fn(|i| m[i] - at[i]);
        let n = dot(d, d).sqrt().max(1e-6);
        let ahead = d.map(|v| v / n);
        let flat = ahead[0].hypot(ahead[1]).max(1e-6);
        let right = [ahead[1] / flat, -ahead[0] / flat, 0.0];
        let up = [right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]];
        Eye { at, right, up, ahead, deep: 2.0 * DEEP * (half[0] * s.abs() + half[1] * c.abs()) }
    }

    pub fn place(&self) -> V3 {
        self.at
    }

    pub fn look(&self, of: &[Mould], small: &dyn Fn(usize) -> Arc<Small>) -> Look {
        let mut l = Look { depth: vec![0.0; WIDE * TALL], colours: vec![[0; 3]; WIDE * TALL], low: [WIDE, TALL], high: [0, 0], deep: self.deep };
        for m in of {
            let small = small(m.picture);
            for t in m.corners.as_chunks::<3>().0 {
                self.draw(t, &small, &mut l);
            }
        }
        l
    }

    fn draw(&self, t: &[Point; 3], small: &Small, l: &mut Look) {
        const NEAR: f32 = 6.0;
        // Right, up, ahead, picture, light.
        let c = t.map(|p| {
            let d: V3 = std::array::from_fn(|i| p.position[i] - self.at[i]);
            [dot(d, self.right), dot(d, self.up), dot(d, self.ahead), p.uv[0], p.uv[1], p.color[0], p.color[1], p.color[2]]
        });
        if c.iter().all(|c| c[2] < NEAR) {
            return;
        }
        let mut cut: Vec<[f32; 8]> = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (c[k], c[(k + 1) % 3]);
            if a[2] >= NEAR {
                cut.push(a);
            }
            if (a[2] >= NEAR) != (b[2] >= NEAR) {
                let s = (NEAR - a[2]) / (b[2] - a[2]);
                cut.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * s));
            }
        }
        // On the screen, and everything by its distance.
        let p: Vec<[f32; 8]> = cut.iter().map(|c| {
            let w = 1.0 / c[2];
            [WIDE as f32 / 2.0 + c[0] * w * FOCAL, TALL as f32 / 2.0 - c[1] * w * FOCAL, w, c[3] * w, c[4] * w, c[5] * w, c[6] * w, c[7] * w]
        }).collect();
        for k in 1..p.len().saturating_sub(1) {
            self.fill([&p[0], &p[k], &p[k + 1]], small, l);
        }
    }

    fn fill(&self, [a, b, c]: [&[f32; 8]; 3], small: &Small, l: &mut Look) {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            return;
        }
        let of = |i: usize, most: usize| {
            let low = a[i].min(b[i]).min(c[i]).ceil().max(0.0) as usize;
            let high = a[i].max(b[i]).max(c[i]).floor().min(most as f32 - 1.0);
            (low, if high < 0.0 { 0 } else { high as usize + 1 })
        };
        let ((x0, x1), (y0, y1)) = (of(0, WIDE), of(1, TALL));
        let uv = [a, b, c].map(|p| [p[3] / p[2] * small.sizes[0].0 as f32, p[4] / p[2] * small.sizes[0].1 as f32]);
        let texels = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0])).abs();
        let size = (0.5 * (texels / area.abs()).max(1e-6).log2()).round().max(0.0) as usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32, y as f32);
                let u = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / area;
                let v = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area;
                if u < 0.0 || v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let at = |i: usize| a[i] + (b[i] - a[i]) * u + (c[i] - a[i]) * v;
                let w = at(2);
                let n = y * WIDE + x;
                if w <= l.depth[n] {
                    continue;
                }
                let Some(colour) = small.at([at(3) / w, at(4) / w], size) else { continue };
                l.depth[n] = w;
                l.colours[n] = std::array::from_fn(|k| (colour[k] * at(5 + k) / w).min(255.0) as u8);
                l.low = [l.low[0].min(x), l.low[1].min(y)];
                l.high = [l.high[0].max(x + 1), l.high[1].max(y + 1)];
            }
        }
    }
}

/// What is wrong with a look.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fault {
    /// Dots that the game covers, those of them that are open, and the most of these that hang together.
    pub dots: u32,
    pub open: u32,
    pub patch: u32,
    /// Dots that only the level covers, and the most that hang together.
    pub more: u32,
    pub more_patch: u32,
    /// The mean difference of the colours of the squares, 0 to 255, the dots of those that are wrong, and the most that hang together.
    pub off: f32,
    pub wrong: u32,
    pub wrong_patch: u32,
}

/// What somebody who stands before a thing sees at once: the largest patch where the surface of the game is gone, or another one is seen in its place,
/// and the largest patch of another colour. Of every second dot, but counted in dots.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Close {
    pub dots: u32,
    pub other: u32,
    pub colour: u32,
}

/// Every so many dots of a look, how far a surface may be from where the game has it, and the side of the squares whose colours are compared.
const EVERY: usize = 2;
const NEARBY: f32 = 6.0;
const SQUARE: usize = 8;
/// How much the colours of two squares may differ, and how large a patch may be.
const TINGE: f32 = 16.0;
const PATCH: [f32; 2] = [1600.0, 3584.0];

pub fn close(game: &Look, level: &Look) -> Close {
    let low = [0, 1].map(|i| game.low[i].min(level.low[i]) / (EVERY * SQUARE) * (EVERY * SQUARE));
    let high = [game.high[0].max(level.high[0]), game.high[1].max(level.high[1])];
    if high[0] <= low[0] || high[1] <= low[1] { return Close::default() }
    let (w, h) = ((high[0] - low[0]).div_ceil(EVERY), (high[1] - low[1]).div_ceil(EVERY));
    let at = |n: usize| (n / w * EVERY + low[1]) * WIDE + n % w * EVERY + low[0];
    // The nearest and the farthest of each and those beside it.
    let around = |l: &Look| -> Vec<[f32; 2]> {
        let own: Vec<[f32; 2]> = (0..w * h).map(|n| Some(l.depth[at(n)]).filter(|d| *d > 0.0).map_or([f32::MAX, 0.0], |d| [1.0 / d; 2])).collect();
        let both = |a: [f32; 2], b: [f32; 2]| [a[0].min(b[0]), a[1].max(b[1])];
        let across: Vec<[f32; 2]> = (0..w * h).map(|n| { let x = n % w; let v = if x > 0 { both(own[n], own[n - 1]) } else { own[n] }; if x + 1 < w { both(v, own[n + 1]) } else { v } }).collect();
        (0..w * h).map(|n| { let v = if n >= w { both(across[n], across[n - w]) } else { across[n] }; if n + w < w * h { both(v, across[n + w]) } else { v } }).collect()
    };
    let (its, now) = (around(game), around(level));
    let here = |n: usize| game.depth[at(n)] > 0.0;
    let other: Vec<bool> = (0..w * h).map(|n| here(n) && (now[n][1] == 0.0 || now[n][0] > its[n][1] + NEARBY || now[n][1] < its[n][0] - NEARBY)).collect();
    let (across, down) = (w.div_ceil(SQUARE), h.div_ceil(SQUARE));
    let mut sums = vec![([0.0f32; 3], 0u32); across * down];
    for n in (0..w * h).filter(|&n| here(n) && level.depth[at(n)] > 0.0) {
        let s = &mut sums[n / w / SQUARE * across + n % w / SQUARE];
        s.1 += 1;
        (0..3).for_each(|k| s.0[k] += f32::from(game.colours[at(n)][k]) - f32::from(level.colours[at(n)][k]));
    }
    let wrong: Vec<bool> = sums.iter().map(|(s, n)| *n as usize * 2 >= SQUARE * SQUARE && s.iter().map(|v| (v / *n as f32).powi(2)).sum::<f32>() > 3.0 * TINGE * TINGE).collect();
    let all = (EVERY * EVERY) as u32;
    Close { dots: (0..w * h).filter(|&n| here(n)).count() as u32 * all, other: patch(&other, w) * all, colour: patch(&wrong, across) * (SQUARE * SQUARE) as u32 * all }
}

/// The most of these that hang together, also over a corner.
fn patch(open: &[bool], wide: usize) -> u32 {
    let mut left = open.to_vec();
    let mut most = 0;
    let mut stack = vec![];
    for n in 0..open.len() {
        if !std::mem::take(&mut left[n]) {
            continue;
        }
        stack.push(n);
        let mut count = 0;
        while let Some(n) = stack.pop() {
            count += 1;
            let (x, y) = (n % wide, n / wide);
            for (a, b) in (y.saturating_sub(1)..(y + 2).min(open.len() / wide)).flat_map(|b| (x.saturating_sub(1)..(x + 2).min(wide)).map(move |a| (a, b))) {
                if std::mem::take(&mut left[b * wide + a]) {
                    stack.push(b * wide + a);
                }
            }
        }
        most = most.max(count);
    }
    most
}

pub fn compare(game: &Look, level: &Look) -> Fault {
    let low = [0, 1].map(|i| game.low[i].min(level.low[i]).saturating_sub(AROUND) / TILE_DOTS * TILE_DOTS);
    let high = [(game.high[0].max(level.high[0]) + AROUND).min(WIDE), (game.high[1].max(level.high[1]) + AROUND).min(TALL)];
    if high[0] <= low[0] || high[1] <= low[1] {
        return Fault::default();
    }
    let (w, h) = (high[0] - low[0], high[1] - low[1]);
    let at = |x: usize, y: usize| (y + low[1]) * WIDE + x + low[0];
    let around = move |x: usize, y: usize, n: usize| (y.saturating_sub(n)..(y + n + 1).min(h)).flat_map(move |b| (x.saturating_sub(n)..(x + n + 1).min(w)).map(move |a| (a, b)));
    let here: Vec<bool> = (0..w * h).map(|n| game.depth[at(n % w, n / w)] > 0.0).collect();
    let there: Vec<bool> = (0..w * h).map(|n| {
        let d = level.depth[at(n % w, n / w)];
        // The farthest that the game has right here.
        let far = around(n % w, n / w, 1).map(|(x, y)| game.depth[at(x, y)]).filter(|d| *d > 0.0).fold(f32::MAX, f32::min);
        d > 0.0 && (far == f32::MAX || 1.0 / d <= (1.0 / far) + (BEHIND / FOCAL / far).max(game.deep))
    }).collect();
    let sums = |of: &[bool]| -> Vec<u32> {
        let mut rows = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                row += u32::from(of[y * w + x]);
                rows[(y + 1) * (w + 1) + x + 1] = rows[y * (w + 1) + x + 1] + row;
            }
        }
        (0..w * h).map(|n| {
            let (x, y) = (n % w, n / w);
            let (x0, x1, y0, y1) = (x.saturating_sub(AROUND), (x + AROUND + 1).min(w), y.saturating_sub(AROUND), (y + AROUND + 1).min(h));
            rows[y1 * (w + 1) + x1] + rows[y0 * (w + 1) + x0] - rows[y0 * (w + 1) + x1] - rows[y1 * (w + 1) + x0]
        }).collect()
    };
    let (many, left) = (sums(&here), sums(&there));
    let open: Vec<bool> = (0..w * h).map(|n| here[n] && (left[n] as f32) < FEWER * many[n] as f32).collect();
    let more: Vec<bool> = (0..w * h).map(|n| there[n] && !here[n] && (many[n] as f32) < FEWER * left[n] as f32).collect();
    let (across, down) = (w.div_ceil(TILE_DOTS), h.div_ceil(TILE_DOTS));
    let (mut wrong, mut dots, mut off, mut all) = (vec![false; across * down], vec![0u32; across * down], 0.0, 0u32);
    for n in 0..across * down {
        let (mut a, mut b, mut count) = ([0.0f32; 3], [0.0f32; 3], 0);
        for (x, y) in (n / across * TILE_DOTS..((n / across + 1) * TILE_DOTS).min(h)).flat_map(|y| (n % across * TILE_DOTS..((n % across + 1) * TILE_DOTS).min(w)).map(move |x| (x, y))) {
            if here[y * w + x] && there[y * w + x] {
                count += 1;
                (0..3).for_each(|k| { a[k] += f32::from(game.colours[at(x, y)][k]); b[k] += f32::from(level.colours[at(x, y)][k]) });
            }
        }
        if count >= ENOUGH {
            let d = (0..3).map(|k| ((a[k] - b[k]) / count as f32).powi(2)).sum::<f32>().sqrt() / 3f32.sqrt();
            off += d * count as f32;
            all += count;
            (wrong[n], dots[n]) = (d > WRONG, count);
        }
    }
    let of = |v: &[bool]| v.iter().filter(|v| **v).count() as u32;
    Fault {
        dots: of(&here), open: of(&open), patch: patch(&open, w), more: of(&more), more_patch: patch(&more, w),
        off: off / all.max(1) as f32, wrong: wrong.iter().zip(&dots).filter(|w| *w.0).map(|w| w.1).sum(), wrong_patch: patch(&wrong, across) * (TILE_DOTS * TILE_DOTS) as u32,
    }
}

/// Dots of the console's picture for one of a `Look`: that has 333.6 of them across and 389.2 up for what is as far away as it is large, this one `FOCAL`
/// both ways.
pub(super) const CONSOLE: f32 = 333.6 * 389.2 / (FOCAL * FOCAL);
/// So many of them may be others when one level takes the place of another: 0.17 % of the picture.
pub const UNSEEN: f32 = 400.0;

/// How many dots are others when one of two looks takes the place of the other: in the other one nothing like them is right there or beside it.
pub fn exchanged(a: &Look, b: &Look) -> u32 {
    /// So much of 255 is another colour.
    const LIKE: i32 = 28;
    let low = [0, 1].map(|i| a.low[i].min(b.low[i]));
    let high = [0, 1].map(|i| a.high[i].max(b.high[i]));
    let other = |a: &Look, b: &Look, x: usize, y: usize| {
        let n = y * WIDE + x;
        let like = |m: usize| match (a.depth[n] > 0.0, b.depth[m] > 0.0) {
            (true, true) => (0..3).all(|k| (i32::from(a.colours[n][k]) - i32::from(b.colours[m][k])).abs() < LIKE),
            (a, b) => a == b,
        };
        !(y.saturating_sub(1)..(y + 2).min(TALL)).any(|v| (x.saturating_sub(1)..(x + 2).min(WIDE)).any(|u| like(v * WIDE + u)))
    };
    (low[1]..high[1].max(low[1])).flat_map(|y| (low[0]..high[0].max(low[0])).map(move |x| (x, y))).filter(|&(x, y)| other(a, b, x, y) || other(b, a, x, y)).count() as u32
}

/// A level that lists use, from how near in the model's own units, and by which thing from which place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Used {
    pub model: u32,
    pub shape: u8,
    pub level: u8,
    pub near: f32,
    pub id: u32,
    pub square: (i32, i32),
    pub places: u32,
}

impl Given<'_> {
    /// Every level that these lists use, at the smallest distance. Cards have a rule of their own.
    pub fn used(&self, lists: &[Listed]) -> Vec<Used> {
        let mut all: HashMap<(u32, u8, u8), Used> = HashMap::new();
        for some in lists.par_iter().map(|l| (l.square, self.named(l).0)).collect::<Vec<_>>() {
            for m in some.1.iter().filter(|m| m.level != CARDS) {
                let near = m.near / m.scale;
                let new = Used { model: m.model, shape: m.shape, level: m.level, near, id: self.id_of(m.thing), square: some.0, places: 0 };
                let u = all.entry((m.model, m.shape, m.level)).or_insert(new);
                *u = Used { places: u.places + 1, ..if near < u.near { new } else { *u } };
            }
        }
        let mut all: Vec<_> = all.into_values().collect();
        all.sort_by_key(|u| (u.model, u.shape, u.level));
        all
    }

    pub fn call(&self, u: &Used) -> String {
        match self.s.path(u.model) {
            Some(p) => p.clone(),
            None => format!("{} {:08x}", if u.id >= TILES { "tile" } else { "on another" }, u.id),
        }
    }

    pub fn moulds(&self, u: &Used) -> Vec<Mould> {
        self.level(u.model as usize, u.shape as usize, u.level as usize).batches.into_iter().map(|(t, own, c)| lit(&self.day, t as usize, &own, c.into_iter())).collect()
    }

    /// The game's own mesh of all shapes of a model, in the order of the shapes. Of merged things and of what lies on others only while they are kept.
    pub fn whole(&self, model: u32) -> Option<Whole> {
        let m = &self.s.models[model as usize];
        if let Some(w) = &m.whole {
            let shapes = if m.carried { m.shapes.iter().map(|s| s.parts.iter().map(|&n| n as usize).collect()).collect() } else { vec![(0..w.len()).collect()] };
            return Some(Whole { shapes, source: None, meshes: w.clone() });
        }
        let i = m.of.filter(|_| !m.carried)? as usize;
        let mut s = Source::new(self.game, &self.s.world.models[i], self.s.world.lit[i], 128, &self.s.pictures)?;
        front::copy_windows(&mut s);
        Some(Whole { shapes: m.shapes.iter().map(|sh| sh.parts.iter().map(|&n| n as usize).collect()).collect(), meshes: Arc::new(s.parts.iter().map(|p| (p.mesh.clone(), p.own)).collect()), source: Some(s) })
    }

    pub fn shape_of(&self, w: &Whole, shape: u8) -> Vec<Mould> {
        w.shapes[shape as usize].iter().map(|&n| mesh(&self.day, &w.meshes[n].0, &w.meshes[n].1)).collect()
    }

    /// The same as the land in pieces has it from one point.
    pub(super) fn old_of(&self, w: &Whole, shape: u8, rule: &Rule, eye: &Eye, rough: Rough) -> Vec<Mould> {
        let spot = Spot { low: [eye.at[0], eye.at[1]], high: [eye.at[0], eye.at[1]] };
        let Some(source) = &w.source else { return vec![] };
        let of: HashSet<*const Part> = w.shapes[shape as usize].iter().map(|&n| &source.parts[n]).filter(|p| front::copy_of(p).is_none()).map(std::ptr::from_ref).collect();
        source.left(rule, &Transform::IDENTITY, &spot, rough).into_iter()
            .filter(|(p, _, _)| of.contains(&std::ptr::from_ref(*p)))
            .map(|(p, _, m)| mesh(&self.day, &m, &p.own)).collect()
    }

    /// Of every level the worst of the eight looks, by each measure; with `old` that of the land in pieces in its place.
    pub fn judge(&self, used: &[Used], old: Option<Old>) -> Vec<Judged> {
        let court = Court::new(&self.s.pictures, &self.day);
        let small = |n: usize| court.small(n);
        let models: Vec<&[Used]> = used.chunk_by(|a, b| a.model == b.model).collect();
        let rule = Rule::new(20_000);
        models.par_iter().flat_map_iter(|of| {
            let Some(whole) = self.whole(of[0].model) else { return vec![] };
            of.iter().map(|u| {
                let shape = &self.s.models[u.model as usize].shapes[u.shape as usize];
                let (mine, its) = (self.moulds(u), self.shape_of(&whole, u.shape));
                let looks = [0; SIDES].iter().enumerate().map(|(side, _)| {
                    let eye = Eye::new(&shape.low, &shape.high, side, u.near);
                    let level = match old {
                        Some(old) => eye.look(&self.old_of(&whole, u.shape, &rule, &eye, old.0), &small),
                        None => eye.look(&mine, &small),
                    };
                    compare(&eye.look(&its, &small), &level)
                }).collect::<Vec<_>>();
                Judged { used: *u, triangles: mine.iter().map(|m| m.corners.len() as u32 / 3).sum(), error: shape.levels[u.level as usize].error, looks }
            }).collect()
        }).collect()
    }

    /// The looks of the game and of the level from one side, for a picture.
    pub fn pair(&self, u: &Used, side: usize, old: Option<Old>) -> Option<(Look, Look)> {
        let whole = self.whole(u.model)?;
        let small = |n: usize| Arc::new(Small::new(&self.s.pictures.at(n)));
        let shape = &self.s.models[u.model as usize].shapes[u.shape as usize];
        let eye = Eye::new(&shape.low, &shape.high, side, u.near);
        let of = old.map_or_else(|| self.moulds(u), |old| self.old_of(&whole, u.shape, &Rule::new(20_000), &eye, old.0));
        Some((eye.look(&self.shape_of(&whole, u.shape), &small), eye.look(&of, &small)))
    }
}

/// What is left of a single part in a level, by the worst side: a house may lack a window and keep the law, for that is small against the house.
#[derive(Debug, Clone, Copy)]
pub struct Single {
    pub used: Used,
    pub part: u32,
    pub picture: u32,
    /// Its sides in dots, where it is nearest.
    pub sides: [f32; 2],
    /// It faces one way, and it lies on something.
    pub flat: bool,
    pub rests: bool,
    pub side: usize,
    /// Of what of it one sees in the game: how much there is, how much is open, and how much has another colour.
    pub dots: u32,
    pub open: u32,
    pub wrong: u32,
    /// The part of the picture in which it is.
    pub low: [usize; 2],
    pub high: [usize; 2],
}

impl Single {
    #[must_use]
    pub fn lost(&self) -> f32 {
        (self.open + self.wrong) as f32 / self.dots.max(1) as f32
    }
}

impl Given<'_> {
    /// Each part that looks as large as a window, by itself, from the sides from which the rest of the shape does not hide most of it. No leaves.
    pub fn singles(&self, used: &[Used]) -> Vec<Single> {
        let court = Court::new(&self.s.pictures, &self.day);
        let small = |n: usize| court.small(n);
        used.chunk_by(|a, b| a.model == b.model).collect::<Vec<_>>().par_iter().flat_map_iter(|of| {
            let Some(whole) = self.whole(of[0].model) else { return vec![] };
            of.iter().flat_map(|u| {
                let shape = &self.s.models[u.model as usize].shapes[u.shape as usize];
                let near = u.near.max(NEAREST);
                let large: Vec<(usize, [f32; 2])> = whole.shapes[u.shape as usize].iter().filter(|&&n| whole.source.as_ref().is_none_or(|s| s.parts[n].crown.is_none())).filter_map(|&n| {
                    let m = &whole.meshes[n].0;
                    let s = sides(m, area(m)).map(|s| s * FOCAL / near);
                    (s[1] >= WINDOW).then_some((n, s))
                }).collect();
                let (mine, its) = (self.moulds(u), self.shape_of(&whole, u.shape));
                let mut worst: Vec<Option<Single>> = vec![None; large.len()];
                for side in 0..if large.is_empty() { 0 } else { SIDES } {
                    let eye = Eye::new(&shape.low, &shape.high, side, u.near);
                    let (game, level) = (eye.look(&its, &small), eye.look(&mine, &small));
                    for (&(n, sides), worst) in large.iter().zip(&mut worst) {
                        let (m, own) = &whole.meshes[n];
                        let mut one = eye.look(&[mesh(&self.day, m, own)], &small);
                        if one.high[0] <= one.low[0] { continue }
                        // Only what nothing else of the shape covers, and nothing far behind it stands for it.
                        let all = one.depth.iter().filter(|d| **d > 0.0).count() as f32;
                        one.depth.iter_mut().zip(&game.depth).for_each(|(d, g)| if *d < g * 0.9999 { *d = 0.0 });
                        one.deep = 0.0;
                        let f = compare(&one, &Look { low: one.low, high: one.high, ..level.clone() });
                        if (f.dots as f32) < (WINDOW * WINDOW / 2.0).max(SEEN_OF_IT * all) || worst.is_some_and(|w| w.lost() >= (f.open + f.wrong) as f32 / f.dots as f32) { continue }
                        let rests = whole.source.as_ref().is_some_and(|s| s.rests[n].is_some());
                        *worst = Some(Single { used: *u, part: n as u32, picture: m.texture as u32, sides, flat: room::rest::facing(m).is_some(), rests, side, dots: f.dots, open: f.open, wrong: f.wrong, low: one.low, high: one.high });
                    }
                }
                worst.into_iter().flatten().collect::<Vec<_>>()
            }).collect()
        }).collect()
    }
}

/// How coarse the piece of a square of the land in pieces is.
#[derive(Debug, Clone, Copy)]
pub struct Old(Rough);

impl Old {
    pub fn new(land: &Land, spot: &Spot) -> Result<Old, Box<dyn Error + Send + Sync>> {
        Ok(Old(land.piece(spot)?.rough))
    }
}

pub struct Whole {
    source: Option<Source>,
    meshes: Arc<Vec<(Mesh, model::Own)>>,
    shapes: Vec<Vec<usize>>,
}

fn lit(day: &Day, picture: usize, own: &model::Own, corners: impl Iterator<Item = Point>) -> Mould {
    Mould { picture, corners: corners.map(|p| { let l = trial::lit(day, own, p.normal); Point { color: std::array::from_fn(|i| p.color[i] * l[i]), ..p } }).collect() }
}

fn mesh(day: &Day, m: &Mesh, own: &model::Own) -> Mould {
    lit(day, m.texture, own, m.triangles.iter().flatten().map(|&i| m.points[i as usize]))
}

/// What judges levels while they are made.
pub struct Court<'a> {
    pictures: &'a Pictures,
    day: &'a Day,
    small: RwLock<HashMap<usize, Arc<Small>>>,
}

/// A shape before the court: the game's own mesh.
pub(super) struct Trial<'a> {
    court: &'a Court<'a>,
    its: Vec<Mould>,
    low: V3,
    high: V3,
    plant: bool,
}

/// How the game shows it from some distances, from all sides; the one from which something was refused last comes first.
pub(super) struct Looks {
    of: Vec<(Eye, Look, f32)>,
    first: std::sync::atomic::AtomicUsize,
}

impl<'a> Court<'a> {
    pub fn new(pictures: &'a Pictures, day: &'a Day) -> Court<'a> {
        Court { pictures, day, small: RwLock::default() }
    }

    fn small(&self, n: usize) -> Arc<Small> {
        if let Some(s) = self.small.read().unwrap().get(&n) { return s.clone() }
        let made = Arc::new(Small::new(&self.pictures.at(n)));
        self.small.write().unwrap().entry(n).or_insert(made).clone()
    }

    /// A level of a shape as it is drawn by day.
    pub(super) fn moulds(&self, l: &Level) -> Vec<Mould> {
        l.batches.iter().map(|b| lit(self.day, b.texture as usize, &b.own, l.corners[b.first as usize..(b.first + b.count) as usize].iter().copied())).collect()
    }

    pub(super) fn look(&self, eye: &Eye, of: &[Mould]) -> Look {
        eye.look(of, &|n| self.small(n))
    }

    pub(super) fn trial<'b>(&'a self, of: impl Iterator<Item = (&'b Mesh, model::Own)>, plant: bool) -> Option<Trial<'a>> {
        let its: Vec<Mould> = of.map(|(m, own)| mesh(self.day, m, &own)).collect();
        let (low, high) = bounds(its.iter().flat_map(|m| &m.corners).map(|p| &p.position))?;
        Some(Trial { court: self, its, low, high, plant })
    }
}

impl Trial<'_> {
    pub(super) fn looks(&self, far: &[f32]) -> Looks {
        let all: Vec<(f32, usize)> = far.iter().flat_map(|&far| (0..SIDES).map(move |side| (far, side))).collect();
        let of = all.into_par_iter().map(|(far, side)| {
            let e = Eye::new(&self.low, &self.high, side, far);
            let l = e.look(&self.its, &|n| self.court.small(n));
            (e, l, far)
        }).collect();
        Looks { of, first: 0.into() }
    }

    pub(super) fn passes(&self, looks: &Looks, level: &[Coat], which: Which) -> bool {
        let level: Vec<Mould> = level.iter().map(|(m, own, ..)| mesh(self.court.day, m, own)).collect();
        let first = looks.first.load(Relaxed);
        let good = |n: usize| {
            let (e, game, far) = &looks.of[n];
            let good = compare(game, &e.look(&level, &|n| self.court.small(n))).over(*far, self.plant, which) < 1.0;
            if !good { looks.first.store(n, Relaxed) }
            good
        };
        good(first) && (0..looks.of.len()).into_par_iter().filter(|n| *n != first).all(good)
    }

    /// How many dots of the console's picture a level has otherwise than the game from so far away, by the worst side.
    pub(super) fn changed(&self, looks: &Looks, far: f32, level: &[Coat]) -> f32 {
        let level: Vec<Mould> = level.iter().map(|(m, own, ..)| mesh(self.court.day, m, own)).collect();
        looks.of.par_iter().filter(|l| l.2 == far).map(|(e, game, _)| exchanged(game, &self.court.look(e, &level))).max().unwrap_or_default() as f32 * CONSOLE
    }

    /// How many times more than it may somebody sees of it who stands before it, by the worst side: another surface, another colour.
    pub(super) fn close(&self, looks: &Looks, far: f32, level: &[Coat]) -> [f32; 2] {
        let level: Vec<Mould> = level.iter().map(|(m, own, ..)| mesh(self.court.day, m, own)).collect();
        looks.of.par_iter().filter(|l| l.2 == far).map(|(e, game, _)| { let c = close(game, &e.look(&level, &|n| self.court.small(n))); [c.other as f32 / PATCH[0], c.colour as f32 / PATCH[1]] })
            .reduce(|| [0.0; 2], |a, b| std::array::from_fn(|i| a[i].max(b[i])))
    }

    /// How many times more than it may a level lacks, of each by the worst side; against the law, not the aim.
    pub(super) fn each(&self, looks: &Looks, level: &[Coat]) -> [f32; 4] {
        let level: Vec<Mould> = level.iter().map(|(m, own, ..)| mesh(self.court.day, m, own)).collect();
        looks.of.par_iter().map(|(e, game, far)| compare(game, &e.look(&level, &|n| self.court.small(n))).each(*far, self.plant, Which::Law)).reduce(|| [0.0; 4], |a, b| std::array::from_fn(|i| a[i].max(b[i])))
    }

    /// How near a level that was made for a distance may come before it breaks the law, tried by tenths.
    pub(super) fn least(&self, from: f32, level: &[Coat]) -> f32 {
        let at = |n: u8| from * PULL.powi(n.into());
        // One after the other: it may break the law at one distance and keep it nearer by.
        at((1..=PULLS).find(|&n| !self.passes(&self.looks(&[at(n)]), level, Which::Law)).unwrap_or(PULLS + 1) - 1)
    }
}

pub struct Judged {
    pub used: Used,
    pub triangles: u32,
    pub error: f32,
    pub looks: Vec<Fault>,
}

impl Judged {
    /// The worst look by a measure, and the side.
    pub fn worst(&self, by: impl Fn(&Fault) -> f32) -> (usize, Fault) {
        self.looks.iter().copied().enumerate().max_by(|a, b| by(&a.1).total_cmp(&by(&b.1))).unwrap_or_default()
    }
}

impl Look {
    /// A part of it as bytes, with a plain ground.
    pub fn bytes(&self, low: [usize; 2], high: [usize; 2]) -> Vec<u8> {
        (low[1]..high[1]).flat_map(|y| (low[0]..high[0]).map(move |x| y * WIDE + x)).flat_map(|n| if self.depth[n] > 0.0 { self.colours[n] } else { [90, 110, 200] }).collect()
    }
}
