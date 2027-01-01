//! The light on whoever stands somewhere: at places in rows, columns and layers over all floors, what a body gets there from all
//! sides, and what it gets from one side.

use crate::collision::normal;

/// How far above the feet a body is lit: `CHEST` in `runtime/core/glow.h`.
pub const CHEST: f32 = 60.0;
/// From one place to the next, in units; more in large rooms, so that there are at most so many.
const APART: f32 = 80.0;
const MOST: [f32; 3] = [24.0, 24.0, 6.0];

/// A surface of a body that faces along a unit vector n has `color` times (flat + (1 - flat) x what n has of `towards`, if that is
/// more than nothing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// 128 leaves the texture as it is.
    pub color: [u8; 3],
    /// 255 is all of the colour.
    pub flat: u8,
    /// Times 127.
    pub towards: [i8; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lights {
    /// The first place, and how far apart they are.
    pub origin: [f32; 3],
    pub cell: [f32; 3],
    pub size: [u32; 3],
    /// x first, z last.
    pub spots: Vec<Spot>,
}

impl Spot {
    /// The nearest to `light`, which says how bright a surface is that faces along a unit vector; 1 leaves the texture as it is. Exact for
    /// light from all sides and one lamp; of more lamps it keeps the direction in which they are strongest together, and how
    /// bright and how coloured a body is on average.
    pub fn of(light: impl Fn([f32; 3]) -> [f32; 3]) -> Spot {
        const WAYS: usize = 256;
        let all: Vec<([f32; 3], [f32; 3])> = (0..WAYS)
            .map(|i| {
                let z = 1.0 - (i as f32 + 0.5) / WAYS as f32 * 2.0;
                let ((s, c), r) = ((i as f32 * 2.399_963).sin_cos(), (1.0 - z * z).sqrt());
                let n = [r * c, r * s, z];
                (n, light(n))
            })
            .collect();
        let mean = |f: &dyn Fn(&([f32; 3], [f32; 3])) -> f32| all.iter().map(f).sum::<f32>() / WAYS as f32;
        let grey = |c: &[f32; 3]| c.iter().sum::<f32>() / 3.0;
        let sum: [f32; 3] = std::array::from_fn(|k| mean(&|a| grey(&a.1) * a.0[k]));
        let long = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
        // Light from all sides has no direction but that of the rounding.
        let towards = if long > mean(&|a| grey(&a.1)) * 1e-3 { sum.map(|v| v / long) } else { [0.0, 0.0, 1.0] };
        // The line through brightness over how far a surface is turned towards it: least squares.
        let facing = |n: &[f32; 3]| (0..3).map(|k| n[k] * towards[k]).sum::<f32>().max(0.0);
        let (x, y) = (mean(&|a| facing(&a.0)), mean(&|a| grey(&a.1)));
        let (xy, xx) = (mean(&|a| facing(&a.0) * grey(&a.1)), mean(&|a| facing(&a.0).powi(2)));
        let strong = ((xy - x * y) / (xx - x * x)).clamp(0.0, y / x);
        let flat = if y > 0.0 { (y - strong * x) / (y - strong * x + strong) } else { 1.0 };
        let share = flat + (1.0 - flat) * x;
        Spot {
            color: std::array::from_fn(|k| (mean(&|a| a.1[k]) / share * 128.0).round().clamp(0.0, 255.0) as u8),
            flat: (flat * 255.0).round() as u8,
            towards: towards.map(|v| (v * 127.0).round() as i8),
        }
    }

    /// What a surface that faces along `n` gets.
    #[must_use]
    pub fn on(&self, n: [f32; 3]) -> [f32; 3] {
        let (flat, facing) = (f32::from(self.flat) / 255.0, (0..3).map(|k| n[k] * f32::from(self.towards[k]) / 127.0).sum::<f32>());
        self.color.map(|c| f32::from(c) / 128.0 * (flat + (1.0 - flat) * facing.max(0.0)).min(1.0))
    }
}

impl Lights {
    /// Over all that one can stand on of `solid`. `light`: at a place, on a surface that faces along a unit vector.
    pub fn over(solid: &[[[f32; 3]; 3]], light: impl Fn([f32; 3], [f32; 3]) -> [f32; 3]) -> Lights {
        let floors: Vec<[f32; 3]> = solid.iter().filter(|t| normal(t).is_some_and(|n| n[2].abs() > 0.7)).flatten().copied().collect();
        let bound = |k: usize, f: fn(f32, f32) -> f32| floors.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0);
        let low: [f32; 3] = std::array::from_fn(|k| bound(k, f32::min) + if k == 2 { CHEST } else { 0.0 });
        let far: [f32; 3] = std::array::from_fn(|k| bound(k, f32::max) - bound(k, f32::min));
        let cell: [f32; 3] = std::array::from_fn(|k| (far[k] / (MOST[k] - 1.0)).max(APART));
        let size: [u32; 3] = std::array::from_fn(|k| (far[k] / cell[k]).round() as u32 + 1);
        let place = |i: u32| [i % size[0], i / size[0] % size[1], i / size[0] / size[1]];
        let spots = (0..size.iter().product()).map(|i| {
            let at: [f32; 3] = std::array::from_fn(|k| low[k] + place(i)[k] as f32 * cell[k]);
            Spot::of(|n| light(at, n))
        });
        Lights { origin: low, cell, size, spots: spots.collect() }
    }

    /// The middle of a place.
    #[must_use]
    pub fn at(&self, i: usize) -> [f32; 3] {
        let i = i as u32;
        let p = [i % self.size[0], i / self.size[0] % self.size[1], i / self.size[0] / self.size[1]];
        std::array::from_fn(|k| self.origin[k] + p[k] as f32 * self.cell[k])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(v: [f32; 3]) -> [f32; 3] {
        let l = v.iter().map(|v| v * v).sum::<f32>().sqrt();
        v.map(|c| c / l)
    }

    #[test]
    fn one_lamp_and_light_from_all_sides_are_kept_as_they_are() {
        for (i, to) in [[0.0, 0.0, 1.0], [1.0, 0.2, -0.4], [-0.3, -0.9, 0.1]].map(unit).into_iter().enumerate() {
            for (flat, strong) in [(0.1, 0.9), (0.5, 0.2), (0.0, 0.7), (0.6, 0.0)] {
                let light = |n: [f32; 3]| { let f = flat + strong * (0..3).map(|k| n[k] * to[k]).sum::<f32>().max(0.0); [f, f * 0.8, f * 0.5] };
                let s = Spot::of(light);
                for n in [to, to.map(|v| -v), unit([1.0, 1.0, 1.0]), unit([-1.0, 0.5, 0.0])] {
                    assert!((0..3).all(|k| (s.on(n)[k] - light(n)[k]).abs() < 0.02), "{i} {flat} {strong} {n:?}: {:?} {:?}", s.on(n), light(n));
                }
            }
        }
    }

    #[test]
    fn places_cover_the_floors() {
        let floor = |z: f32| [[[-500.0, 0.0, z], [700.0, 0.0, z], [-500.0, 300.0, z]]];
        let l = Lights::over(&[floor(10.0), floor(310.0)].concat(), |p, _| [p[2] / 1000.0; 3]);
        assert_eq!((l.origin, l.size[0] * l.size[1] * l.size[2], l.spots.len()), ([-500.0, 0.0, 70.0], 16 * 5 * 5, 16 * 5 * 5));
        let last = l.at(l.spots.len() - 1);
        assert!((0..3).all(|k| (last[k] - [700.0, 300.0, 370.0][k]).abs() <= l.cell[k] / 2.0), "{last:?}");
        assert!(l.spots.iter().enumerate().all(|(i, s)| (f32::from(s.color[0]) / 128.0 - l.at(i)[2] / 1000.0).abs() < 0.01));
        // A room of nothing has one place.
        assert_eq!(Lights::over(&[], |_, _| [1.0; 3]).spots, [Spot { color: [128; 3], flat: 255, towards: [0, 0, 127] }]);
    }
}
