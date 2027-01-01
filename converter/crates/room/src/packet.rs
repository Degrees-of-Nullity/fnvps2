//! Batches as they lie in room and model files: each is the packet that VU1 gets, its places and texture coordinates in whole steps.
//! Layout in `format/room.md`; the words that order something are left zero, for the engine to write.

use crate::file::{floats, BATCH_VERTICES};
use crate::Vertex;
use std::collections::HashMap;

pub const BATCH: usize = 48;
/// No batch reaches over more steps than this, so that every corner is less than 32,768 of them from its middle.
const MOST_STEPS: i64 = 65_534;
/// Up to here an f32 holds every whole number, with one bit to spare.
const FARTHEST: i64 = 1 << 23;
/// Nothing finer: this is what an f32 can tell apart in a room 32,000 units from the origin.
const FINEST: f64 = 1.0 / 256.0;

/// One batch in whole steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Packed {
    /// What 1 means in a place; a power of two.
    pub step: f32,
    /// How many steps of `uv` are a whole picture; a power of two.
    pub whole: f32,
    /// The box of its corners, in steps.
    pub low: [i32; 3],
    pub high: [i32; 3],
    /// Counted from `begin()`.
    pub places: Vec<[i16; 3]>,
    pub uv: Vec<[i16; 2]>,
    pub colors: Vec<[u8; 4]>,
}

fn begin(low: [i32; 3], high: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|i| (low[i] + high[i]) >> 1)
}

impl Packed {
    pub fn bounds(&self) -> [[f32; 3]; 2] {
        [self.low, self.high].map(|v| v.map(|v| v as f32 * self.step))
    }
    /// The corners as floats: exactly what VU1 gets.
    pub fn corners(&self) -> Vec<Vertex> {
        let from = begin(self.low, self.high);
        self.places
            .iter()
            .zip(&self.uv)
            .zip(&self.colors)
            .map(|((p, uv), &color)| Vertex { position: std::array::from_fn(|i| (from[i] + i32::from(p[i])) as f32 * self.step), uv: uv.map(|v| f32::from(v) / self.whole), color })
            .collect()
    }
}

/// Batches that are drawn in one space. Each takes the finest step with which it fits, and a corner that several of them have is put
/// where the coarsest of these has a step: so it is at the same place in all of them, and no gap opens.
pub fn pack(batches: &[&[Vertex]]) -> Vec<Packed> {
    let key = |v: &Vertex| v.position.map(|p| (p + 0.0).to_bits()); // -0 is 0
    let mut steps = vec![FINEST; batches.len()];
    loop {
        let mut coarsest = HashMap::<[u32; 3], f64>::new();
        for (b, &step) in batches.iter().zip(&steps) {
            for v in *b {
                coarsest.entry(key(v)).and_modify(|s| *s = s.max(step)).or_insert(step);
            }
        }
        let place = |v: &Vertex, step: f64| {
            let shared = coarsest[&key(v)];
            v.position.map(|p| ((f64::from(p) / shared).round() * (shared / step)) as i64)
        };
        let mut fits = true;
        for (b, step) in batches.iter().zip(&mut steps) {
            loop {
                let (low, high) = bounds(b.iter().map(|v| place(v, *step)));
                if (0..3).all(|i| high[i] - low[i] <= MOST_STEPS && low[i] >= -FARTHEST && high[i] <= FARTHEST) {
                    break;
                }
                *step *= 2.0;
                fits = false;
            }
        }
        if fits {
            return batches.iter().zip(&steps).map(|(b, &step)| whole(b, step, |v| place(v, step))).collect();
        }
    }
}

fn bounds(places: impl Iterator<Item = [i64; 3]>) -> ([i64; 3], [i64; 3]) {
    places.fold(([i64::MAX; 3], [i64::MIN; 3]), |(l, h), p| (std::array::from_fn(|i| l[i].min(p[i])), std::array::from_fn(|i| h[i].max(p[i]))))
}

fn whole(b: &[Vertex], step: f64, place: impl Fn(&Vertex) -> [i64; 3]) -> Packed {
    let places: Vec<[i64; 3]> = b.iter().map(place).collect();
    let (low, high) = bounds(places.iter().copied());
    let (low, high) = (low.map(|v| v as i32), high.map(|v| v as i32));
    let from = begin(low, high);
    // Pictures repeat, so each triangle is moved by whole ones to where its numbers are the smallest.
    let uv: Vec<[f64; 2]> = b
        .chunks(3)
        .flat_map(|t| {
            let of = |i: usize| t.iter().map(move |v| if v.uv[i].is_finite() { f64::from(v.uv[i]) } else { 0.0 });
            let off = [0, 1].map(|i| ((of(i).fold(f64::MAX, f64::min) + of(i).fold(f64::MIN, f64::max)) / 2.0 + 0.5).floor());
            of(0).zip(of(1)).map(move |(u, v)| [u - off[0], v - off[1]]).collect::<Vec<_>>()
        })
        .collect();
    let most = uv.iter().flatten().fold(0.0, |m: f64, v| m.max(v.abs()));
    let mut whole = 32768.0;
    while (most * whole).round() > 32767.0 {
        whole /= 2.0;
    }
    Packed {
        step: step as f32,
        whole: whole as f32,
        low,
        high,
        places: places.iter().map(|p| std::array::from_fn(|i| (p[i] - i64::from(from[i])) as i16)).collect(),
        uv: uv.iter().map(|v| v.map(|v| (v * whole).round() as i16)).collect(),
        colors: b.iter().map(|v| v.color).collect(),
    }
}

/// Where places, texture coordinates and colours begin in the packet of `n` corners, and its size, in bytes.
fn layout(n: usize) -> [usize; 4] {
    let uv = 28 + (6 * n).next_multiple_of(4) + 8;
    let colors = uv + 4 * n + 4;
    [28, uv, colors, (colors + 4 * n + 4 + 32 + 4).next_multiple_of(16)]
}

/// The bytes of a packet of `n` corners.
pub fn size(n: usize) -> usize {
    layout(n)[3]
}

/// Writes the table of the batches and their packets, which will lie at `at`. Each batch with its texture.
pub fn write(batches: &[(u32, &Packed)], mut at: usize) -> (Vec<u8>, Vec<u8>) {
    let (mut table, mut packets) = (vec![], vec![]);
    for (texture, p) in batches {
        let n = p.places.len();
        for v in [*texture, at as u32, n as u32] {
            table.extend(v.to_le_bytes());
        }
        let [low, high] = p.bounds();
        floats(&mut table, &[p.whole, low[0], low[1], low[2], p.step, high[0], high[1], high[2], 0.0]);
        let [places, uv, colors, size] = layout(n);
        let start = packets.len();
        packets.resize(start + places, 0);
        packets.extend(p.places.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
        packets.resize(start + uv, 0);
        packets.extend(p.uv.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
        packets.resize(start + colors, 0);
        packets.extend(p.colors.as_flattened());
        packets.resize(start + size, 0);
        at += size;
    }
    (table, packets)
}

/// Reads a batch back: its texture and what is in it.
pub(crate) fn read(d: &[u8], entry: usize) -> Result<(u32, Packed), String> {
    let short = "a batch lies outside of the file";
    let e = d.get(entry..entry + BATCH).ok_or(short)?;
    let u = |i: usize| u32::from_le_bytes([e[i * 4], e[i * 4 + 1], e[i * 4 + 2], e[i * 4 + 3]]);
    let f = |i: usize| f32::from_bits(u(i));
    let (texture, at, n, whole, step) = (u(0), u(1) as usize, u(2) as usize, f(3), f(7));
    let power = |v: f32| v.to_bits() & 0x807f_ffff == 0 && (1.0 / 65536.0..=1_048_576.0).contains(&v);
    if n == 0 || n > BATCH_VERTICES || n % 3 != 0 || !power(whole) || !power(step) {
        return Err("a batch with wrong numbers".into());
    }
    let box_of = |from: usize| [0, 1, 2].map(|i| (f(from + i) / step) as i32);
    let (low, high) = (box_of(4), box_of(8));
    if (0..3).any(|i| i64::from(high[i]) - i64::from(low[i]) > MOST_STEPS || low[i] > high[i] || i64::from(low[i]) < -FARTHEST || i64::from(high[i]) > FARTHEST) {
        return Err("a batch with a wrong box".into());
    }
    let [places, uv, colors, size] = layout(n);
    let p = at.checked_add(size).and_then(|end| d.get(at..end)).ok_or(short)?;
    let short = |at: usize| i16::from_le_bytes([p[at], p[at + 1]]);
    Ok((texture, Packed {
        step, whole, low, high,
        places: (0..n).map(|k| [0, 1, 2].map(|i| short(places + 6 * k + 2 * i))).collect(),
        uv: (0..n).map(|k| [0, 1].map(|i| short(uv + 4 * k + 2 * i))).collect(),
        colors: (0..n).map(|k| std::array::from_fn(|i| p[colors + 4 * k + i])).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Random(u64);
    impl Random {
        fn unit(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % 1_000_003) as f32 / 1_000_003.0
        }
        fn around(&mut self, size: f32) -> f32 {
            (self.unit() * 2.0 - 1.0) * size
        }
    }

    /// 18.1 and 18.2: a corner is at most half a step from where it was, the same step for all who share it, and then at one place.
    #[test]
    fn corners_stay_within_half_a_step_and_together() {
        let mut r = Random(77);
        let (mut shared, mut coarse) = (0, 0);
        for round in 0..300 {
            let middle: [f32; 3] = std::array::from_fn(|_| r.around([0.0, 900.0, 32_000.0][round % 3]));
            // Batches of very different sizes, from one heap of corners.
            let sizes = [3.0, 60.0, 900.0, 9_000.0, 90_000.0];
            let heap: Vec<[f32; 3]> = (0..60).map(|i| std::array::from_fn(|k| middle[k] + r.around(sizes[i % 5]))).collect();
            let batches: Vec<Vec<Vertex>> = (0..12)
                .map(|b| {
                    (0..3 * (1 + (r.unit() * 23.9) as usize))
                        .map(|_| {
                            let i = (r.unit() * 11.9) as usize * 5 + b % 5;
                            let i = if r.unit() < 0.1 { (r.unit() * 59.9) as usize } else { i };
                            Vertex { position: heap[i], uv: [r.around(3.0), r.around(40.0)], color: [round as u8, b as u8, 3, 128] }
                        })
                        .collect()
                })
                .collect();
            let packed = pack(&batches.iter().map(Vec::as_slice).collect::<Vec<_>>());
            let mut places = HashMap::<[u32; 3], ([f32; 3], f32)>::new();
            for (b, p) in batches.iter().zip(&packed) {
                for v in b {
                    let step = &mut places.entry(v.position.map(f32::to_bits)).or_insert(([f32::NAN; 3], 0.0)).1;
                    *step = step.max(p.step);
                }
            }
            for (b, p) in batches.iter().zip(&packed) {
                let [low, high] = p.bounds();
                assert!(b.len() == p.corners().len() && b.len() % 3 == 0);
                for (t, u) in b.chunks(3).zip(p.corners().chunks(3)) {
                    let off = [0, 1].map(|i| (t[0].uv[i] - u[0].uv[i]).round());
                    for (v, u) in t.iter().zip(u) {
                        let (at, step) = places.get_mut(&v.position.map(f32::to_bits)).unwrap();
                        for i in 0..3 {
                            assert!((f64::from(v.position[i]) - f64::from(u.position[i])).abs() <= f64::from(*step) / 2.0, "{v:?} became {u:?}, step {step}");
                            assert!((low[i]..=high[i]).contains(&u.position[i]));
                        }
                        if at[0].is_nan() {
                            *at = u.position;
                        } else {
                            shared += 1;
                            coarse += usize::from(*step > p.step);
                        }
                        assert_eq!(*at, u.position, "a gap");
                        for i in 0..2 {
                            assert!((v.uv[i] - off[i] - u.uv[i]).abs() <= 0.5 / p.whole + 1e-6 * v.uv[i].abs(), "{v:?} became {u:?}");
                        }
                        assert_eq!(v.color, u.color);
                    }
                }
                // Not coarser than it has to be.
                let wide = (0..3).map(|i| high[i] - low[i]).fold(0.0, f32::max);
                assert!(p.step == 1.0 / 256.0 || wide > p.step * 32_000.0 || high.iter().chain(&low).any(|v| v.abs() > p.step * 4.0e6), "{wide} wide, step {}", p.step);
            }
            // What was packed once does not move any more.
            let again: Vec<Vec<Vertex>> = packed.iter().map(Packed::corners).collect();
            for (a, b) in pack(&again.iter().map(Vec::as_slice).collect::<Vec<_>>()).iter().zip(&again) {
                for (a, b) in a.corners().iter().zip(b) {
                    let off = [0, 1].map(|i| a.uv[i] - b.uv[i]);
                    assert!(a.position == b.position && off.iter().all(|v| v.fract() == 0.0), "{b:?} became {a:?}");
                }
            }
        }
        println!("{shared} corners shared, {coarse} of them by a batch with a finer step");
        assert!(shared > 10_000 && coarse > 300, "{shared} {coarse}");
    }

    #[test]
    fn a_full_batch_takes_1088_bytes() {
        assert_eq!(layout(72), [28, 28 + 432 + 8, 28 + 432 + 8 + 288 + 4, 1088]);
        assert!((3..=72).step_by(3).all(|n| layout(n)[3] >= 80 + 14 * n && layout(n)[3] < 80 + 14 * n + 18));
    }
}
