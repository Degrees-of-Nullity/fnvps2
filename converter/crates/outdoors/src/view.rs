//! What one would send to be drawn from a place, when detail follows the distance.

use crate::cost::{texture_bytes, Costs, ERRORS};
use crate::game::{grid_of, World, CELL};
use crate::land::{Ground, PATCH, STEPS};
use gamedata::turn;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::{PI, TAU};

/// Pixels a thing of one unit covers at a distance of one unit: 640 across 75 degrees.
pub const FOCAL: f32 = 417.0;
const EYE: f32 = 114.0;
const HALF_VIEW: f32 = 0.6545;
pub const TURNS: usize = 8;
/// Heights are stored in steps of 8 units, so finer ground shows nothing.
const GROUND_STEP: f32 = 8.0;

#[derive(Debug, Clone, Copy)]
pub struct Rule {
    /// Objects smaller than this many pixels are left out.
    pub least: f32,
    /// Objects and plants smaller than this are a picture on a card of two triangles.
    pub card: f32,
    pub plant: f32,
    /// Objects and ground end here, in cells.
    pub objects: f32,
    pub ground: f32,
    /// Reduce models as a whole where that leaves less.
    pub coarse: bool,
}

/// Something that may be drawn.
struct Thing {
    model: usize,
    near: f32,
    size: f32,
    scale: f32,
    seen: [bool; TURNS],
}

pub struct Scene<'a> {
    costs: &'a Costs,
    rule: Rule,
    things: Vec<Thing>,
    /// Errors for the steps that a piece of ground may have, its squares along a side, and its distance.
    ground: Vec<(&'a [f32], usize, usize, f32, [bool; TURNS])>,
}

#[derive(Debug, Clone, Default)]
pub struct Load {
    /// Objects drawn as meshes, their triangles, cards, and triangles of the ground.
    pub objects: u32,
    pub triangles: u32,
    pub cards: u32,
    pub ground: u32,
    /// Batches those objects take at most: one is begun for each picture of a model.
    pub batches: u32,
    /// Triangles of meshes nearer than a quarter, a half, one, two cells, and the rest.
    pub rings: [u32; 5],
}

impl Load {
    pub fn all(&self) -> u32 {
        self.triangles + self.cards * 2 + self.ground
    }
}

/// Whether something at this place and of this size is in view when looking each way.
pub fn seen(dx: f32, dy: f32, r: f32) -> [bool; TURNS] {
    let far = dx.hypot(dy);
    let slack = if far <= r { PI } else { (r / far).asin() };
    let angle = dy.atan2(dx);
    std::array::from_fn(|t| {
        let d = (angle - t as f32 * TAU / TURNS as f32).rem_euclid(TAU);
        d.min(TAU - d) <= HALF_VIEW + slack
    })
}

impl<'a> Scene<'a> {
    /// What can be drawn when one's feet are at that point: hills hide what is behind them, buildings do not.
    pub fn new(world: &World, costs: &'a Costs, grounds: &'a BTreeMap<(i32, i32), Ground>, [x, y, z]: [f32; 3], rule: Rule) -> Scene<'a> {
        let eye = [x, y, z + EYE];
        let mut s = Scene { costs, rule, things: vec![], ground: vec![] };
        let here = grid_of(x, y);
        let reach = rule.ground.max(rule.objects).ceil() as i32;
        let gap = |low: f32, side: f32, p: f32| (low - p).max(p - low - side).max(0.0);
        for (gx, gy) in (here.1 - reach..=here.1 + reach).flat_map(|gy| (here.0 - reach..=here.0 + reach).map(move |gx| (gx, gy))) {
            let Some(cell) = world.cells.get(&(gx, gy)) else { continue };
            let (cx, cy) = (gx as f32 * CELL, gy as f32 * CELL);
            let near = gap(cx, CELL, x).hypot(gap(cy, CELL, y));
            if let Some(g) = grounds.get(&(gx, gy)).filter(|_| near <= rule.ground * CELL) {
                if near > 3.0 * CELL {
                    s.ground.push((&g.whole, 32, 4, near, seen(cx + CELL / 2.0 - x, cy + CELL / 2.0 - y, CELL * 0.71)));
                } else {
                    let side = CELL / 4.0;
                    for (i, errors) in g.patches.iter().enumerate() {
                        let (px, py) = (cx + (i % 4) as f32 * side, cy + (i / 4) as f32 * side);
                        s.ground.push((errors, PATCH, 0, gap(px, side, x).hypot(gap(py, side, y)), seen(px + side / 2.0 - x, py + side / 2.0 - y, side * 0.71)));
                    }
                }
            }
            if near > rule.objects * CELL {
                continue;
            }
            for item in &cell.items {
                let Some(c) = &costs.models[item.model] else { continue };
                let (m, r) = (item.at.place(c.middle), c.radius * item.at.scale);
                let d: [f32; 3] = std::array::from_fn(|i| m[i] - eye[i]);
                let far = d[0].hypot(d[1]).hypot(d[2]);
                // From the eye to the box around the object, in the object's own frame.
                let b = item.at.rotation;
                let own = turn(&[b[0], b[3], b[6], b[1], b[4], b[7], b[2], b[5], b[8]], d);
                let out: [f32; 3] = std::array::from_fn(|i| (own[i].abs() - c.half[i] * item.at.scale).max(0.0));
                let near = out[0].hypot(out[1]).hypot(out[2]);
                let size = 2.0 * r * FOCAL / far.max(1.0);
                if near > rule.objects * CELL || size < rule.least || (far > r + 600.0 && hidden(world, eye, [m[0], m[1], m[2] + r * 0.7])) {
                    continue;
                }
                s.things.push(Thing { model: item.model, near, size, scale: item.at.scale.max(0.01), seen: seen(d[0], d[1], r) });
            }
        }
        s
    }

    fn card(&self, t: &Thing) -> bool {
        let c = self.costs.models[t.model].as_ref();
        t.size < if c.is_some_and(|c| c.plant) { self.rule.plant } else { self.rule.card }
    }

    /// The load of each way to look when surfaces may be wrong by `pixels` on the screen.
    pub fn loads(&self, pixels: f32) -> [Load; TURNS] {
        let mut out: [Load; TURNS] = Default::default();
        for t in &self.things {
            let Some(c) = &self.costs.models[t.model] else { continue };
            let allowed = (pixels * t.near / FOCAL).max(1.0) / t.scale;
            let level = ERRORS.iter().rposition(|e| *e <= allowed).unwrap_or(0);
            let n = if self.rule.coarse { c.coarse[level] } else { c.triangles[level] };
            let card = self.card(t) && n > 2;
            let ring = [0.25, 0.5, 1.0, 2.0].iter().position(|k| t.near <= k * CELL).unwrap_or(4);
            for o in out.iter_mut().zip(t.seen).filter(|(_, s)| *s && n > 0).map(|o| o.0) {
                if card {
                    o.cards += 1;
                } else {
                    o.objects += 1;
                    o.batches += c.textures.len() as u32 + n / 24;
                    o.triangles += n;
                    o.rings[ring] += n;
                }
            }
        }
        for (errors, squares, first, near, seen) in &self.ground {
            let allowed = (pixels * near / FOCAL).max(GROUND_STEP);
            let coarsest = (0..errors.len()).rev().find(|&s| errors[s] <= allowed).unwrap_or(0);
            let side = squares / STEPS[first + coarsest];
            for o in out.iter_mut().zip(seen).filter(|(_, s)| **s).map(|o| o.0) {
                o.ground += (side * side * 2) as u32;
            }
        }
        out
    }

    /// KiB of textures at 4 bits for all ways to look, no larger than each can appear: those of
    /// meshes, and pictures on cards of 32 x 64, one a model.
    pub fn textures(&self, side: u32) -> (u32, u32) {
        let mut sides: HashMap<&str, f32> = HashMap::new();
        let mut cards = BTreeSet::new();
        for t in &self.things {
            let Some(c) = &self.costs.models[t.model] else { continue };
            if self.card(t) {
                cards.insert(t.model);
                continue;
            }
            for p in &c.textures {
                let most = sides.entry(p).or_default();
                *most = most.max(2.0 * c.radius * t.scale * FOCAL / t.near.max(50.0));
            }
        }
        let bytes: u64 = sides
            .iter()
            .filter_map(|(p, size)| Some(texture_bytes(*self.costs.sizes.get(*p)?, (*size as u32).next_power_of_two().clamp(16, side))))
            .map(|b| (b - 1024) / 2 + 256)
            .sum();
        ((bytes / 1024) as u32, (cards.len() * (32 * 64 / 2 + 64) / 1024) as u32)
    }
}

/// Whether the ground rises above the line between two points.
fn hidden(world: &World, a: [f32; 3], b: [f32; 3]) -> bool {
    let d: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let steps = (d[0].hypot(d[1]) / 256.0) as usize;
    (1..steps).any(|i| {
        let k = i as f32 / steps as f32;
        world.ground(a[0] + d[0] * k, a[1] + d[1] * k).is_some_and(|g| g > a[2] + d[2] * k)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_behind_is_not_in_view_and_what_one_stands_in_is() {
        let v = seen(1000.0, 0.0, 10.0);
        assert!(v[0] && !v[4] && !v[2]);
        assert_eq!(seen(5.0, 0.0, 10.0), [true; TURNS]);
    }
}
