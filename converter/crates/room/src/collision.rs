//! Solid triangles in a flat grid, so that the console only looks at those near the player.

/// Side of a grid cell, in the room's units.
const CELL: f32 = 64.0;
/// Rooms larger than this get larger cells.
const MOST_CELLS: f32 = 96.0;
/// Corners are counted in 16 bits from the least one.
const MOST_STEPS: f64 = 65_535.0;
const FINEST: f64 = 1.0 / 256.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Collision {
    /// The least of all corners. It and all of them are whole steps, and a step is a power of two.
    pub origin: [f32; 3],
    pub step: f32,
    pub cell: f32,
    pub size: [u32; 2],
    /// Where each cell's list begins in `indices`, and one more entry for the end.
    pub starts: Vec<u32>,
    pub indices: Vec<u16>,
    pub triangles: Vec<[[f32; 3]; 3]>,
}

impl Collision {
    /// Corners are moved to the nearest whole step, the finest with which all fit: at most half a step, and those that were in one place stay in
    /// one. Triangles without area are left out then. An error when there are too many to index.
    pub fn build(triangles: &[[[f32; 3]; 3]]) -> Result<Collision, String> {
        let good: Vec<_> = triangles.iter().filter(|t| normal(t).is_some()).copied().collect();
        let mut step = FINEST;
        let on = |v: f32, step: f64| (f64::from(v) / step).round();
        let fits = |step: f64| {
            (0..3).all(|i| {
                let (low, high) = good.iter().flatten().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(on(p[i], step)), h.max(on(p[i], step))));
                good.is_empty() || (high - low <= MOST_STEPS && low >= -8_388_608.0 && high <= 8_388_608.0)
            })
        };
        while !fits(step) {
            step *= 2.0;
        }
        let triangles: Vec<_> = good.iter().map(|t| t.map(|p| p.map(|v| (on(v, step) * step) as f32 + 0.0))).filter(|t| normal(t).is_some()).collect();
        if triangles.len() > usize::from(u16::MAX) {
            return Err(format!("{} collision triangles, at most {} are possible", triangles.len(), u16::MAX));
        }
        let bound = |axis: usize, f: fn(f32, f32) -> f32| triangles.iter().flatten().map(|p| p[axis]).reduce(f).unwrap_or(0.0);
        let origin = [0, 1, 2].map(|i| bound(i, f32::min));
        let extent = [bound(0, f32::max) - origin[0], bound(1, f32::max) - origin[1]];
        let cell = CELL.max(extent[0].max(extent[1]) / MOST_CELLS);
        let size = extent.map(|e| (e / cell) as u32 + 1);
        let mut cells = vec![Vec::new(); (size[0] * size[1]) as usize];
        for (i, t) in triangles.iter().enumerate() {
            let range = |axis: usize| {
                let at = |f: fn(f32, f32) -> f32| ((t.iter().map(|p| p[axis]).reduce(f).unwrap() - origin[axis]) / cell) as u32;
                at(f32::min)..=at(f32::max).min(size[axis] - 1)
            };
            for y in range(1) {
                for x in range(0) {
                    cells[(y * size[0] + x) as usize].push(i as u16);
                }
            }
        }
        let mut starts = vec![0];
        for c in &cells {
            starts.push(starts.last().unwrap() + c.len() as u32);
        }
        Ok(Collision { origin, step: step as f32, cell, size, starts, indices: cells.concat(), triangles })
    }

    /// Whether something solid lies between two points.
    #[must_use]
    pub fn between(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let at = |v: f32, i: usize| (((v - self.origin[i]) / self.cell).max(0.0) as u32).min(self.size[i] - 1);
        let range = |i: usize| at(a[i].min(b[i]), i)..=at(a[i].max(b[i]), i);
        range(1).flat_map(|y| range(0).map(move |x| (y * self.size[0] + x) as usize)).any(|c| {
            self.indices[self.starts[c] as usize..self.starts[c + 1] as usize].iter().any(|&t| crosses(&self.triangles[usize::from(t)], a, b))
        })
    }
}

fn crosses(t: &[[f32; 3]; 3], a: [f32; 3], b: [f32; 3]) -> bool {
    let less = |p: [f32; 3], q: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - q[i]) };
    let cross = |p: [f32; 3], q: [f32; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (u, v, d, s) = (less(t[1], t[0]), less(t[2], t[0]), less(b, a), less(a, t[0]));
    let n = cross(d, v);
    let det = dot(u, n);
    if det.abs() < 1e-6 {
        return false;
    }
    let (x, q) = (dot(s, n) / det, cross(s, u));
    let (y, k) = (dot(d, q) / det, dot(v, q) / det);
    x >= 0.0 && y >= 0.0 && x + y <= 1.0 && (0.0..=1.0).contains(&k)
}

/// Unit normal; `None` for a triangle without area.
pub fn normal(t: &[[f32; 3]; 3]) -> Option<[f32; 3]> {
    let e = |i: usize| -> [f32; 3] { std::array::from_fn(|k| t[i][k] - t[0][k]) };
    let (a, b) = (e(1), e(2));
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    (len > 1e-3 && len.is_finite()).then(|| n.map(|v| v / len))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against a wall it is known, and among many triangles the grid finds what looking at every one of them finds.
    #[test]
    fn what_lies_between_two_points() {
        let wall = [[[100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [100.0, 0.0, 100.0]]];
        let c = Collision::build(&wall).unwrap();
        for (a, b, want) in [
            ([0.0, 20.0, 20.0], [200.0, 20.0, 20.0], true), ([200.0, 20.0, 20.0], [0.0, 20.0, 20.0], true),
            ([0.0, 20.0, 20.0], [99.0, 20.0, 20.0], false), ([101.0, 20.0, 20.0], [200.0, 20.0, 20.0], false), // before it, and behind it
            ([0.0, 60.0, 60.0], [200.0, 60.0, 60.0], false), ([0.0, -5.0, 20.0], [200.0, -5.0, 20.0], false), ([0.0, 20.0, -5.0], [200.0, 20.0, -5.0], false), // past each side
        ] {
            assert_eq!(c.between(a, b), want, "{a:?} {b:?}");
        }
        let mut x = 9u64;
        let mut unit = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 10_000) as f32 / 10_000.0 };
        let many: Vec<[[f32; 3]; 3]> = (0..300).map(|_| {
            let at: [f32; 3] = [unit() * 3000.0 - 1500.0, unit() * 3000.0 - 1500.0, unit() * 300.0];
            std::array::from_fn(|_| at.map(|v| v + unit() * 200.0 - 100.0))
        }).collect();
        let c = Collision::build(&many).unwrap();
        let mut hits = 0;
        for _ in 0..4000 {
            let [a, b] = [0, 1].map(|_| [unit() * 3600.0 - 1800.0, unit() * 3600.0 - 1800.0, unit() * 300.0]);
            let slow = c.triangles.iter().any(|t| crosses(t, a, b));
            assert_eq!(c.between(a, b), slow, "{a:?} {b:?}");
            hits += u32::from(slow);
        }
        assert!((400..3600).contains(&hits), "{hits}");
    }

    #[test]
    fn every_triangle_is_listed_wherever_it_reaches() {
        let t = |x: f32, y: f32, s: f32| [[x, y, 0.0], [x + s, y, 0.0], [x, y + s, 1.0]];
        let c = Collision::build(&[t(0.0, 0.0, 10.0), t(-300.0, 50.0, 700.0), t(390.0, 740.0, 5.0), [[1.0; 3]; 3]]).unwrap();
        assert_eq!(c.triangles.len(), 3);
        let at = |x: f32, y: f32| {
            let i = (((y - c.origin[1]) / c.cell) as u32 * c.size[0] + ((x - c.origin[0]) / c.cell) as u32) as usize;
            c.indices[c.starts[i] as usize..c.starts[i + 1] as usize].to_vec()
        };
        assert_eq!(at(1.0, 1.0), [0, 1]);
        assert_eq!(at(392.0, 742.0), [1, 2]);
        assert_eq!(at(-290.0, 700.0), [1]);
        assert_eq!(*c.starts.last().unwrap() as usize, c.indices.len());
    }

    /// 18.5: nothing moves by more than half a step, what touched still touches, and a second time nothing moves.
    #[test]
    fn solids_keep_their_places() {
        let mut x = 5u64;
        let mut unit = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 100_003) as f32 / 100_003.0 };
        for (size, least) in [(100.0, 1.0 / 256.0), (4000.0, 0.125), (8000.0, 0.25), (90_000.0, 4.0)] {
            let middle: [f32; 3] = std::array::from_fn(|_| unit() * 30_000.0);
            let heap: Vec<[f32; 3]> = (0..80).map(|i| std::array::from_fn(|k| middle[k] + if i < 2 { [-size, size][i] } else { (unit() * 2.0 - 1.0) * size })).collect();
            let t: Vec<[[f32; 3]; 3]> = (0..400).map(|i| std::array::from_fn(|k| heap[if i == 0 { [0, 1, 2][k] } else { ((unit() * 26.0) as usize * 3 + k).min(79) }])).collect();
            let c = Collision::build(&t).unwrap();
            assert_eq!((c.step, c.triangles.len()), (least, 400));
            for (a, b) in t.as_flattened().iter().zip(c.triangles.as_flattened()) {
                assert!((0..3).all(|i| (f64::from(a[i]) - f64::from(b[i])).abs() <= f64::from(c.step) / 2.0), "{a:?} {b:?}");
                assert!((0..3).all(|i| ((b[i] - c.origin[i]) / c.step).fract() == 0.0 && (0.0..=65_535.0).contains(&((b[i] - c.origin[i]) / c.step))));
            }
            let place: std::collections::HashMap<_, _> = t.as_flattened().iter().zip(c.triangles.as_flattened()).map(|(a, b)| (a.map(f32::to_bits), *b)).collect();
            assert!(t.as_flattened().iter().zip(c.triangles.as_flattened()).all(|(a, b)| place[&a.map(f32::to_bits)] == *b));
            assert_eq!(Collision::build(&c.triangles).unwrap(), c);
        }
    }

    #[test]
    fn an_empty_room_is_allowed() {
        let c = Collision::build(&[]).unwrap();
        assert_eq!((c.size, c.starts.len()), ([1, 1], 2));
    }
}
