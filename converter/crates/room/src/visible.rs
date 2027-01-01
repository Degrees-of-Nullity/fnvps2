//! Which batches can be seen from where. The room is drawn from sample points of every place one
//! can stand, in all directions, with the batch's number in place of a colour. Sampled, so
//! something seen only through a gap between the samples can be missed.

use crate::cut::Places;
use crate::{Alpha, Collision, Room};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Side of a place across, and its height.
pub const PLACE: [f32; 3] = [256.0, 256.0, 128.0];
/// Distance between sample points.
pub const STEP: f32 = 64.0;
/// Height of the eye above the floor.
const EYE: f32 = 114.0;
/// Floors closer above each other than this are one, and a place knows what is seen from floors
/// this far above and below it.
const LAYER: f32 = 40.0;
/// Pixels along the side of each of the six pictures around a point.
const SIDE: usize = 160;
const NEAR: f32 = 2.0;

/// The batches seen from each place where one can stand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visible {
    pub origin: [f32; 3],
    /// Sides of a place.
    pub place: [f32; 3],
    pub size: [u32; 3],
    /// For each place, x first and z last, its set, or NOWHERE.
    pub places: Vec<u16>,
    /// One bit a batch, the lowest first.
    pub sets: Vec<Vec<u8>>,
}
pub const NOWHERE: u16 = u16::MAX;

impl Visible {
    /// The set for someone whose feet are at `p`.
    #[must_use]
    pub fn at(&self, p: [f32; 3]) -> Option<&[u8]> {
        let c: [f32; 3] = std::array::from_fn(|i| ((p[i] - self.origin[i]) / self.place[i]).floor());
        if (0..3).any(|i| c[i] < 0.0 || c[i] >= self.size[i] as f32) {
            return None;
        }
        let [x, y, z] = c.map(|c| c as u32);
        self.sets.get(usize::from(self.places[((z * self.size[1] + y) * self.size[0] + x) as usize])).map(Vec::as_slice)
    }
}

/// Points above every floor, on a square grid: the feet.
pub fn floors(solid: &Collision, origin: [f32; 3], shift: f32) -> Vec<[f32; 3]> {
    let mut found: BTreeMap<(i32, i32), Vec<f32>> = BTreeMap::new();
    for t in &solid.triangles {
        let Some(n) = crate::collision::normal(t).filter(|n| n[2].abs() > 0.5) else { continue };
        let range = |i: usize| {
            let at = |f: fn(f32, f32) -> f32| (t.iter().map(|c| c[i]).reduce(f).unwrap() - origin[i] - shift) / STEP;
            at(f32::min).ceil() as i32..=at(f32::max).floor() as i32
        };
        for gy in range(1) {
            for gx in range(0) {
                let p = [origin[0] + shift + gx as f32 * STEP, origin[1] + shift + gy as f32 * STEP];
                let side = |a: usize| {
                    let (a, b) = (t[a], t[(a + 1) % 3]);
                    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
                };
                let s = [side(0), side(1), side(2)];
                if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) {
                    found.entry((gx, gy)).or_default().push(t[0][2] - (n[0] * (p[0] - t[0][0]) + n[1] * (p[1] - t[0][1])) / n[2]);
                }
            }
        }
    }
    let mut out = vec![];
    for ((gx, gy), mut z) in found {
        z.sort_by(f32::total_cmp);
        for (i, &h) in z.iter().enumerate() {
            if z.get(i + 1).is_none_or(|above| above - h > LAYER) {
                out.push([origin[0] + shift + gx as f32 * STEP, origin[1] + shift + gy as f32 * STEP, h]);
            }
        }
    }
    out
}

/// The floors one may get to from the start or a door, by steps up and drops down; walls are not
/// looked at. Leaves out roofs and the tops of cupboards.
fn reached(points: Vec<[f32; 3]>, room: &Room) -> Vec<[f32; 3]> {
    // Between neighbours, so also a steep flight of stairs taken across.
    const UP: f32 = 110.0;
    const DOWN: f32 = 500.0;
    let key = |p: &[f32; 3]| ((p[0] / STEP).floor() as i32, (p[1] / STEP).floor() as i32);
    let mut beside: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        beside.entry(key(p)).or_default().push(i);
    }
    let around = |p: &[f32; 3]| {
        let (x, y) = key(p);
        (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy))).filter_map(|k| beside.get(&k)).flatten().copied().collect::<Vec<usize>>()
    };
    let mut found = vec![false; points.len()];
    let mut next: Vec<usize> = std::iter::once(room.spawn).chain(room.doors.iter().map(|d| d.at)).flat_map(|p| {
        around(&p).into_iter().filter(|i| (points[*i][2] - p[2]).abs() < 130.0).collect::<Vec<_>>()
    }).collect();
    while let Some(i) = next.pop() {
        if std::mem::replace(&mut found[i], true) {
            continue;
        }
        next.extend(around(&points[i]).into_iter().filter(|j| !found[*j] && (-DOWN..=UP).contains(&(points[*j][2] - points[i][2]))));
    }
    if !found.contains(&true) {
        return points;
    }
    points.into_iter().zip(found).filter(|p| p.1).map(|p| p.0).collect()
}

/// For every place, the triangles sent for the worst direction of a view 75 degrees wide, sorted.
#[must_use]
pub fn loads(room: &Room, v: &Visible) -> Vec<usize> {
    let mut out: Vec<usize> = (0..v.places.len())
        .into_par_iter()
        .filter_map(|place| {
            let set = v.sets.get(usize::from(v.places[place]))?;
            let at = [place as u32 % v.size[0], place as u32 / v.size[0] % v.size[1]];
            let eye: [f32; 2] = std::array::from_fn(|i| v.origin[i] + (at[i] as f32 + 0.5) * PLACE[i]);
            let load = |yaw: f32| -> usize {
                let sides = [-0.6545f32, 0.6545].map(|side| {
                    let (s, c) = (yaw + side).sin_cos();
                    if side < 0.0 { [-s, c] } else { [s, -c] }
                });
                let inside = |b: &crate::Batch| sides.iter().all(|n| (0..2).map(|k| n[k] * (if n[k] > 0.0 { b.max[k] } else { b.min[k] } - eye[k])).sum::<f32>() > 0.0);
                room.batches.iter().enumerate().filter(|(i, b)| set[i / 8] >> (i % 8) & 1 == 1 && inside(b)).map(|(_, b)| b.count as usize / 3).sum()
            };
            (0..16).map(|y| load(y as f32 * std::f32::consts::TAU / 16.0)).max()
        })
        .collect();
    out.sort_unstable();
    out
}

/// The points where one may stand, feet on the floor, on a square grid.
#[must_use]
pub fn standing(room: &Room) -> Vec<[f32; 3]> {
    let bound = |i: usize| room.collision.triangles.iter().flatten().map(|c| c[i]).fold(f32::MAX, f32::min);
    reached(floors(&room.collision, [bound(0), bound(1), bound(2)], 0.0), room)
}

/// What is seen from one point, all around.
#[must_use]
pub fn from(room: &Room, eye: [f32; 3]) -> Vec<bool> {
    weigh(room, eye).into_iter().map(|n| n > 0).collect()
}

/// How many pixels of the six pictures around a point show each batch. What does not hide the
/// things behind it counts as one pixel where it is in front.
#[must_use]
pub fn weigh(room: &Room, eye: [f32; 3]) -> Vec<u32> {
    let mut seen = vec![0; room.batches.len()];
    look(room, eye, &mut seen, false);
    seen
}

/// Who sees each triangle, in the order of the vertices: every eye stands for some places. The batches must lie one after the other.
#[must_use]
pub fn triangles(room: &Room, eyes: &[([f32; 3], Places)]) -> Vec<Places> {
    let none = || vec![0; room.vertices.len() / 3];
    let add = |mut all: Vec<Places>, (eye, places): &([f32; 3], Places)| {
        let mut seen = vec![0; all.len()];
        look(room, *eye, &mut seen, true);
        all.iter_mut().zip(seen).filter(|s| s.1 > 0).for_each(|(a, _)| *a |= places);
        all
    };
    eyes.par_iter().fold(none, add).reduce(none, |mut a, b| {
        a.iter_mut().zip(b).for_each(|(a, b)| *a |= b);
        a
    })
}

/// The table for places in one layer, x first. `batches`: who sees each batch.
#[must_use]
pub fn table(batches: &[Places], origin: [f32; 3], place: [f32; 3], size: [u32; 2]) -> Visible {
    let set = |at: u32| batches.chunks(8).map(|c| c.iter().enumerate().fold(0u8, |b, (i, s)| b | ((s >> at & 1) as u8) << i)).collect::<Vec<u8>>();
    let all: Vec<Vec<u8>> = (0..size[0] * size[1]).map(set).collect();
    let sets: Vec<Vec<u8>> = all.iter().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let places = all.iter().map(|s| sets.binary_search(s).expect("it is one of them") as u16).collect();
    Visible { origin, place, size: [size[0], size[1], 1], places, sets }
}

#[must_use]
pub fn find(room: &Room) -> Visible {
    sampled(room, &[0.0, STEP / 2.0])
}

/// The same from half as many points, for a first look.
#[must_use]
pub fn rough(room: &Room) -> Visible {
    sampled(room, &[0.0])
}

fn sampled(room: &Room, shifts: &[f32]) -> Visible {
    let corners = || room.collision.triangles.iter().flatten();
    let bound = |i: usize, f: fn(f32, f32) -> f32| corners().map(|c| c[i]).reduce(f).unwrap_or(0.0);
    let origin: [f32; 3] = std::array::from_fn(|i| bound(i, f32::min) - if i == 2 { LAYER } else { 0.0 });
    let size: [u32; 3] = std::array::from_fn(|i| ((bound(i, f32::max) - origin[i]) / PLACE[i]) as u32 + 1);
    let points: Vec<[f32; 3]> = shifts.iter().flat_map(|s| reached(floors(&room.collision, origin, *s), room)).collect();
    let seen: Vec<Vec<bool>> = points.par_iter().map(|p| from(room, [p[0], p[1], p[2] + EYE])).collect();
    // A point on the border belongs to the places on both sides.
    let mut places: BTreeMap<usize, Vec<bool>> = BTreeMap::new();
    for (p, seen) in points.iter().zip(&seen) {
        let range = |i: usize, slack: f32| {
            let at = |v: f32| ((v - origin[i]) / PLACE[i]).floor().clamp(0.0, size[i] as f32 - 1.0) as u32;
            at(p[i] - slack)..=at(p[i] + slack)
        };
        for z in range(2, LAYER) {
            for y in range(1, 0.5) {
                for x in range(0, 0.5) {
                    let at = ((z * size[1] + y) * size[0] + x) as usize;
                    let all = places.entry(at).or_insert_with(|| vec![false; seen.len()]);
                    all.iter_mut().zip(seen).for_each(|(a, s)| *a |= s);
                }
            }
        }
    }
    let pack = |s: &Vec<bool>| s.chunks(8).map(|c| c.iter().enumerate().fold(0u8, |b, (i, s)| b | u8::from(*s) << i)).collect::<Vec<u8>>();
    let sets: Vec<Vec<u8>> = places.values().map(pack).collect::<BTreeSet<_>>().into_iter().collect();
    let mut table = vec![NOWHERE; (size[0] * size[1] * size[2]) as usize];
    for (at, s) in &places {
        table[*at] = sets.binary_search(&pack(s)).map_or(NOWHERE, |i| i as u16);
    }
    Visible { origin, place: PLACE, size, places: table, sets }
}

/// Runs of zero bytes become a zero and their length; every other byte stays.
#[must_use]
pub fn squeeze(set: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut at = 0;
    while at < set.len() {
        let run = set[at..].iter().take(255).take_while(|b| **b == 0).count();
        if run > 0 {
            out.extend([0, run as u8]);
        } else {
            out.push(set[at]);
        }
        at += run.max(1);
    }
    out
}

/// `each`: counts triangles, not batches. What can be taken hides nothing: when it is gone, one sees what was behind it.
fn look(room: &Room, eye: [f32; 3], seen: &mut [u32], each: bool) {
    // The nearest first, so that most of what is hidden is found hidden as a whole.
    let mut order: Vec<(f32, u32)> = room.batches.iter().zip(0..).map(|(b, i)| {
        ((0..3).map(|k| (b.min[k] - eye[k]).max(eye[k] - b.max[k]).max(0.0).powi(2)).sum(), i)
    }).collect();
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut loose = vec![0u32; room.batches.len()]; // one bit a triangle
    for r in room.loose.iter().flat_map(|l| &l.runs) {
        loose[usize::from(r.batch)] |= ((1 << r.count) - 1) << r.from;
    }
    for face in 0..6 {
        let (axis, sign) = (face / 2, if face % 2 == 0 { 1.0 } else { -1.0 });
        let mut depth = vec![0.0f32; SIDE * SIDE]; // one over the distance
        let mut who = vec![u32::MAX; SIDE * SIDE];
        for solid in [true, false] {
            for i in order.iter().map(|o| o.1 as usize) {
                let b = &room.batches[i];
                let opaque = room.textures[b.texture as usize].alpha == Alpha::Opaque;
                if (solid && !opaque) || (!solid && opaque && loose[i] == 0) || (!solid && !each && seen[i] > 0) {
                    continue;
                }
                let far = if sign > 0.0 { b.max[axis] - eye[axis] } else { eye[axis] - b.min[axis] };
                let beside = |k: usize| b.min[k] - eye[k] > far || eye[k] - b.max[k] > far;
                if far < NEAR || beside((axis + 1) % 3) || beside((axis + 2) % 3) {
                    continue;
                }
                let near = if sign > 0.0 { b.min[axis] - eye[axis] } else { eye[axis] - b.max[axis] };
                if near >= NEAR && hidden([1, 2].map(|k| [b.min[(axis + k) % 3] - eye[(axis + k) % 3], b.max[(axis + k) % 3] - eye[(axis + k) % 3]]), near, far, &depth, solid) {
                    continue;
                }
                for (k, t) in room.vertices[b.first as usize..(b.first + b.count) as usize].as_chunks::<3>().0.iter().enumerate() {
                    if (opaque && loose[i] >> k & 1 == 0) != solid {
                        continue;
                    }
                    let n = if each { b.first as usize / 3 + k } else { i };
                    let v = t.map(|v| {
                        let d: [f32; 3] = std::array::from_fn(|k| v.position[k] - eye[k]);
                        [d[(axis + 1) % 3], d[(axis + 2) % 3], d[axis] * sign]
                    });
                    fill(&v, &mut depth, |at| if solid { who[at] = n as u32 } else { seen[n] = 1 }, solid);
                }
            }
        }
        for w in who.into_iter().filter(|w| *w != u32::MAX) {
            seen[w as usize] += 1;
        }
    }
}

/// Whether everything drawn so far covers a box.
fn hidden(sides: [[f32; 2]; 2], near: f32, far: f32, depth: &[f32], solid: bool) -> bool {
    let half = SIDE as f32 / 2.0;
    let [x, y] = sides.map(|[low, high]| {
        let low = half + low / (if low < 0.0 { near } else { far }) * half;
        let high = half + high / (if high > 0.0 { near } else { far }) * half;
        low.floor().clamp(0.0, SIDE as f32) as usize..high.ceil().clamp(0.0, SIDE as f32) as usize
    });
    let nearest = 1.0 / near * 1.0001;
    y.into_iter().all(|y| depth[y * SIDE..][x.clone()].iter().all(|d| if solid { nearest <= *d } else { nearest < *d * 0.999 }))
}

/// Calls `f` for the pixels where the triangle is in front; stores its depth when `solid`.
fn fill(v: &[[f32; 3]; 3], depth: &mut [f32], mut f: impl FnMut(usize), solid: bool) {
    let mut p = [[0.0f32; 3]; 4];
    let mut corners = 0;
    let half = SIDE as f32 / 2.0;
    let mut add = |v: [f32; 3]| {
        p[corners] = [half + v[0] / v[2] * half, half + v[1] / v[2] * half, 1.0 / v[2]];
        corners += 1;
    };
    for i in 0..3 {
        let (a, b) = (v[i], v[(i + 1) % 3]);
        if a[2] >= NEAR {
            add(a);
        }
        if (a[2] >= NEAR) != (b[2] >= NEAR) {
            let k = (NEAR - a[2]) / (b[2] - a[2]);
            add(std::array::from_fn(|j| a[j] + (b[j] - a[j]) * k));
        }
    }
    for i in 1..corners.saturating_sub(1) {
        let [a, b, c] = [p[0], p[i], p[i + 1]];
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let bound = |k: usize| {
            let (low, high) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            ((low - 0.5).ceil().max(0.0) as usize, (high - 0.5).floor().min(SIDE as f32 - 1.0))
        };
        let ((x0, x1), (y0, y1)) = (bound(0), bound(1));
        if x1 < 0.0 || y1 < 0.0 {
            continue;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let wb = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / area;
                let wc = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area;
                if wb < 0.0 || wc < 0.0 || wb + wc > 1.0 {
                    continue;
                }
                let d = a[2] + (b[2] - a[2]) * wb + (c[2] - a[2]) * wc;
                let at = y * SIDE + x;
                // What lies on a surface counts as seen too.
                if if solid { d > depth[at] } else { d >= depth[at] * 0.999 } {
                    if solid {
                        depth[at] = d;
                    }
                    f(at);
                }
            }
        }
    }
}

/// The other way round; `None` when it does not come to `size` bytes.
#[must_use]
pub fn unsqueeze(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(size);
    let mut it = packed.iter();
    while let Some(b) = it.next() {
        if *b == 0 { out.resize(out.len() + usize::from(*it.next()?), 0) } else { out.push(*b) }
    }
    (out.len() == size).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Collision, Image, Mesh, Point};

    /// Eleven batches, so that the last byte of a set is not full, and 5 x 3 places: each place gets who is seen from it.
    #[test]
    fn a_table_says_who_sees_what() {
        let batches: Vec<Places> = (0..11u32).map(|i| (0..15u32).filter(|p| (p * 7 + i * i) % 5 < 2).fold(0, |s, p| s | 1 << p)).collect();
        let v = table(&batches, [-100.0, 40.0, -1e6], [10.0, 20.0, 2e6], [5, 3]);
        for (i, b) in batches.iter().enumerate() {
            for p in 0..15u32 {
                let set = v.at([-95.0 + 10.0 * (p % 5) as f32, 50.0 + 20.0 * (p / 5) as f32, 77.0]).unwrap();
                assert_eq!((set.len(), set[i / 8] >> (i % 8) & 1), (2, (b >> p & 1) as u8), "batch {i} from place {p}");
            }
        }
        assert!(v.at([-101.0, 50.0, 0.0]).is_none() && v.at([-95.0, 101.0, 0.0]).is_none());
    }

    /// Two halls with a wall between them that has a doorway at one end.
    fn halls() -> Room {
        let mut m = Mesh::default();
        let mut quad = |a: [f32; 3], u: [f32; 3], v: [f32; 3]| {
            let n = 12;
            let first = m.points.len() as u32;
            for j in 0..=n {
                for i in 0..=n {
                    let position = std::array::from_fn(|k| a[k] + u[k] * i as f32 / n as f32 + v[k] * j as f32 / n as f32);
                    m.points.push(Point { position, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] });
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let a = first + j * (n + 1) + i;
                    m.triangles.extend([[a, a + 1, a + n + 1], [a + 1, a + n + 2, a + n + 1]]);
                }
            }
        };
        quad([0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [0.0, 1000.0, 0.0]);
        quad([1000.0, 0.0, 0.0], [0.0, 850.0, 0.0], [0.0, 0.0, 300.0]);
        for (a, u) in [([0.0; 3], [2000.0, 0.0, 0.0]), ([0.0, 1000.0, 0.0], [2000.0, 0.0, 0.0]), ([0.0; 3], [0.0, 1000.0, 0.0]), ([2000.0, 0.0, 0.0], [0.0, 1000.0, 0.0])] {
            quad(a, u, [0.0, 0.0, 300.0]);
        }
        let solid: Vec<_> = m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position)).collect();
        let grey = Image::from_fn(8, 8, |_, _| [90, 90, 90, 255]).index(Alpha::Opaque);
        Room::build([100.0, 100.0, 0.0], 0.0, vec![grey], &[m], Collision::build(&solid).unwrap())
    }

    #[test]
    fn walls_hide_and_nothing_seen_is_left_out() {
        let r = halls();
        let v = find(&r);
        let count = |s: &[u8]| s.iter().map(|b| b.count_ones()).sum::<u32>() as usize;
        assert!(count(v.at([100.0, 100.0, 0.0]).unwrap()) * 4 < r.batches.len() * 3);
        assert!(v.at([-900.0, 0.0, 0.0]).is_none());
        // From points that are not samples.
        let (mut missed, mut all) = (0, 0);
        for i in 0..60 {
            let p = [30.0 + (i * 397 % 1940) as f32, 25.0 + (i * 211 % 950) as f32, 0.0];
            let set = v.at(p).unwrap();
            for (b, seen) in from(&r, [p[0], p[1], EYE]).iter().enumerate() {
                all += usize::from(*seen);
                missed += usize::from(*seen && set[b / 8] >> (b % 8) & 1 == 0);
            }
        }
        assert!(missed * 500 <= all, "{missed} of {all} missed");
    }

    #[test]
    fn squeezed_sets_are_short() {
        assert_eq!(squeeze(&[5, 0, 0, 0, 7, 0]), [5, 0, 3, 7, 0, 1]);
        assert_eq!(squeeze(&[0; 300]), [0, 255, 0, 45]);
        assert_eq!(unsqueeze(&squeeze(&[5, 0, 0, 0, 7, 0]), 6).unwrap(), [5, 0, 0, 0, 7, 0]);
        assert!(unsqueeze(&[5, 0], 9).is_none());
    }
}
