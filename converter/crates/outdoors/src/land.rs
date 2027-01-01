//! Landscape: how far a coarser grid leaves the ground, and what its layers amount to.

use gamedata::{Land, SIDE};

/// Grid steps tried, in the landscape's own squares of 128 units.
pub const STEPS: [usize; 6] = [1, 2, 4, 8, 16, 32];
/// Squares along a patch, the piece whose detail is chosen on its own; four patches make a cell's side.
pub const PATCH: usize = 8;

/// Largest distance, up or down, between the ground and one drawn with every `step`-th point, in
/// the squares from (`x`, `y`) over `size` squares.
pub fn error(h: &[f32], step: usize, x: usize, y: usize, size: usize) -> f32 {
    let at = |x: usize, y: usize| h[y * SIDE + x];
    let mut most = 0.0f32;
    for gy in y..=y + size {
        for gx in x..=x + size {
            let (x0, y0) = ((gx / step * step).min(SIDE - 1 - step), (gy / step * step).min(SIDE - 1 - step));
            let (u, v) = ((gx - x0) as f32 / step as f32, (gy - y0) as f32 / step as f32);
            let (sw, se, nw, ne) = (at(x0, y0), at(x0 + step, y0), at(x0, y0 + step), at(x0 + step, y0 + step));
            // Split from south-west to north-east, like the drawn triangles.
            let flat = if u >= v { sw + (se - sw) * u + (ne - se) * v } else { sw + (nw - sw) * v + (ne - nw) * u };
            most = most.max((at(gx, gy) - flat).abs());
        }
    }
    most
}

#[derive(Debug, Clone)]
pub struct Ground {
    /// Error of each patch, south to north and west to east, for the steps up to 8.
    pub patches: Vec<[f32; 4]>,
    /// Error of the whole cell for the steps 16 and 32.
    pub whole: [f32; 2],
    /// The most textures that one quadrant blends.
    pub layers: usize,
    /// Of the 1,024 squares, how many mix 1, 2, 3 or more textures by more than a tenth.
    pub mixed: [u32; 4],
}

pub fn ground(l: &Land) -> Option<Ground> {
    let h = l.heights.as_ref()?;
    let patches = (0..16).map(|i| std::array::from_fn(|s| error(h, STEPS[s], i % 4 * PATCH, i / 4 * PATCH, PATCH))).collect();
    let mut mixed = [0; 4];
    for q in 0..4u8 {
        let w = weights(l, q);
        for y in 0..16 {
            for x in 0..16 {
                let n = w.iter().filter(|(_, a)| [0, 1, 17, 18].iter().any(|d| a[y * 17 + x + d] > 0.1)).count();
                mixed[n.clamp(1, 4) - 1] += 1;
            }
        }
    }
    Some(Ground {
        patches,
        whole: [error(h, 16, 0, 0, SIDE - 1), error(h, 32, 0, 0, SIDE - 1)],
        layers: (0..4).map(|q| l.layers.iter().filter(|l| l.quadrant == q).count()).max().unwrap_or(0),
        mixed,
    })
}

/// What share of each point of a quadrant (17 x 17) every texture has in the end.
pub fn weights(l: &Land, quadrant: u8) -> Vec<(Option<u32>, Vec<f32>)> {
    let base = l.layers.iter().find(|l| l.quadrant == quadrant && l.base).and_then(|l| l.texture);
    let mut out: Vec<(Option<u32>, Vec<f32>)> = vec![(base, vec![1.0; 289])];
    let mut over: Vec<_> = l.layers.iter().filter(|l| l.quadrant == quadrant && !l.base).collect();
    over.sort_by_key(|l| l.layer);
    for layer in over {
        let mut a = vec![0.0f32; 289];
        for &(p, o) in &layer.alpha {
            if let Some(a) = a.get_mut(p as usize) {
                *a = o.clamp(0.0, 1.0);
            }
        }
        for (_, w) in &mut out {
            w.iter_mut().zip(&a).for_each(|(w, a)| *w *= 1.0 - a);
        }
        match out.iter_mut().find(|o| o.0 == layer.texture) {
            Some((_, w)) => w.iter_mut().zip(&a).for_each(|(w, a)| *w += a),
            None => out.push((layer.texture, a)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamedata::Layer;

    #[test]
    fn a_slope_needs_one_square_and_a_bump_does_not_vanish() {
        let mut h: Vec<f32> = (0..SIDE * SIDE).map(|i| (i % SIDE * 8 + i / SIDE * 3) as f32).collect();
        assert!(STEPS.iter().all(|&s| error(&h, s, 0, 0, SIDE - 1) < 1e-3));
        h[5 * SIDE + 5] += 40.0;
        assert_eq!(error(&h, 1, 0, 0, SIDE - 1), 0.0);
        assert!((error(&h, 2, 0, 0, SIDE - 1) - 40.0).abs() < 1e-3);
        assert_eq!(error(&h, 2, 16, 16, 8), 0.0);
    }

    #[test]
    fn shares_of_the_textures_add_up_to_one() {
        let layer = |texture, layer, base, alpha| Layer { quadrant: 1, texture: Some(texture), layer, base, alpha };
        let l = Land { layers: vec![layer(7, -1, true, vec![]), layer(8, 0, false, vec![(3, 0.5)]), layer(9, 1, false, vec![(3, 0.5), (4, 1.0)])], ..Default::default() };
        let w = weights(&l, 1);
        let at = |i: usize| w.iter().map(|w| w.1[i]).collect::<Vec<_>>();
        assert_eq!((at(0), at(3), at(4)), (vec![1.0, 0.0, 0.0], vec![0.25, 0.25, 0.5], vec![0.0, 0.0, 1.0]));
    }
}
