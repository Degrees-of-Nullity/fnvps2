//! Cloth of the game has a side for outside and one for inside, at the same places or a finger's breadth apart, and some of it is there twice.
//! The console draws every triangle from both sides, so one is enough. Left in, both sides together look like a body that is closed: it has
//! no hem, so a reduction folds it up for nothing and a skirt is gone; and where the two lose other points the dark inside comes through.

use crate::maths::{cross, dot, length, sub, V3};
use crate::reduce::{Body, Vertex};
use crate::shape::at;
use gamedata::Transform;
use std::collections::HashMap;

/// The two sides of one cloth are at most so far apart, in units; in a pose it may be twice as much.
pub const GAP: f32 = 2.0;
/// What is tried one after the other where the judge is not content. 0: all is as the game has it.
pub const GAPS: [f32; 3] = [GAP, GAP / 2.0, 0.0];
/// They face away from each other: the cosine between them.
const AWAY: f32 = -0.6;
/// A side lies behind the other one, but for so much.
const BEHIND: f32 = 0.05;
/// Of the ways out from a place: the outside has so many more of them free than the inside, as a part of all.
const MORE: f32 = 0.08;
/// How far something is looked for that is in the way.
const FAR: f32 = 45.0;
const CELL: f32 = 4.0;
/// Tags of lids on what can be cut off.
const LIDS: u32 = 8 | 16;

fn cell(p: V3) -> [i32; 3] {
    p.map(|v| (v / CELL).floor() as i32)
}

struct Grid {
    triangles: Vec<[V3; 3]>,
    normals: Vec<V3>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl Grid {
    fn new(triangles: Vec<[V3; 3]>) -> Grid {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, t) in triangles.iter().enumerate() {
            let bound = |f: fn(f32, f32) -> f32| cell(std::array::from_fn(|k| f(f(t[0][k], t[1][k]), t[2][k])));
            let (low, high) = (bound(f32::min), bound(f32::max));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    (low[2]..=high[2]).for_each(|z| cells.entry([x, y, z]).or_default().push(i as u32));
                }
            }
        }
        let normals = triangles.iter().map(|t| { let n = cross(sub(t[1], t[0]), sub(t[2], t[0])); let l = length(n).max(1e-9); n.map(|v| v / l) }).collect();
        Grid { triangles, normals, cells }
    }

    /// The nearest other side of the cloth at `p`, whose own side faces along `n`: which triangle, and where on it.
    fn behind(&self, p: V3, n: V3, gap: f32, may: impl Fn(usize) -> bool) -> Option<(usize, V3)> {
        let (low, high) = (cell(p.map(|v| v - gap)), cell(p.map(|v| v + gap)));
        let mut best: Option<(f32, usize, V3)> = None;
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    for &i in self.cells.get(&[x, y, z]).into_iter().flatten() {
                        let i = i as usize;
                        if dot(self.normals[i], n) > AWAY || !may(i) {
                            continue;
                        }
                        let q = nearest(p, &self.triangles[i]);
                        let d = sub(q, p);
                        if length(d) <= gap && dot(d, n) <= BEHIND && best.is_none_or(|b| (length(d), i) < (b.0, b.1)) {
                            best = Some((length(d), i, q));
                        }
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The part of all ways away from `p`, on the side of `n`, on which nothing is in the way.
    fn open(&self, p: V3, n: V3) -> f32 {
        let from: V3 = std::array::from_fn(|k| p[k] + n[k] * 0.02);
        let (mut all, mut free) = (0, 0);
        for i in 0..27 {
            let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(|v| v as f32);
            let l = length(d);
            if l < 0.5 || dot(d, n) < 0.2 * l {
                continue;
            }
            all += 1;
            free += usize::from(!self.hits(from, d.map(|v| v / l)));
        }
        free as f32 / all.max(1) as f32
    }

    fn hits(&self, from: V3, way: V3) -> bool {
        let mut c = cell(from);
        let step = way.map(|w| if w > 0.0 { 1 } else { -1 });
        let each = way.map(|w| if w.abs() < 1e-6 { f32::MAX } else { CELL / w.abs() });
        let mut next: V3 = std::array::from_fn(|k| if way[k].abs() < 1e-6 { f32::MAX } else { ((c[k] + i32::from(step[k] > 0)) as f32 * CELL - from[k]) / way[k] });
        loop {
            if self.cells.get(&c).into_iter().flatten().any(|&i| hit(&self.triangles[i as usize], from, way)) {
                return true;
            }
            let k = (0..3).min_by(|a, b| next[*a].total_cmp(&next[*b])).unwrap_or(0);
            if next[k] > FAR {
                return false;
            }
            c[k] += step[k];
            next[k] += each[k];
        }
    }
}

fn hit([a, b, c]: &[V3; 3], from: V3, way: V3) -> bool {
    let (e, f) = (sub(*b, *a), sub(*c, *a));
    let p = cross(way, f);
    let d = dot(e, p);
    if d.abs() < 1e-9 {
        return false;
    }
    let s = sub(from, *a);
    let q = cross(s, e);
    let (u, v, t) = (dot(s, p) / d, dot(way, q) / d, dot(f, q) / d);
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (1e-3..FAR).contains(&t)
}

/// The place of a triangle that is nearest to `p`.
fn nearest(p: V3, [a, b, c]: &[V3; 3]) -> V3 {
    let mix = |f: V3, g: V3, t: f32| -> V3 { std::array::from_fn(|k| f[k] + (g[k] - f[k]) * t) };
    let (e, f, d) = (sub(*b, *a), sub(*c, *a), sub(p, *a));
    let (ee, ef, ff, de, df) = (dot(e, e), dot(e, f), dot(f, f), dot(d, e), dot(d, f));
    let below = ee * ff - ef * ef;
    if below > 1e-9 {
        let (v, w) = ((ff * de - ef * df) / below, (ee * df - ef * de) / below);
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return std::array::from_fn(|k| a[k] + e[k] * v + f[k] * w);
        }
    }
    let edge = |f: V3, g: V3| { let w = sub(g, f); mix(f, g, (dot(sub(p, f), w) / dot(w, w).max(1e-12)).clamp(0.0, 1.0)) };
    [edge(*a, *b), edge(*b, *c), edge(*c, *a)].into_iter().min_by(|x, y| length(sub(*x, p)).total_cmp(&length(sub(*y, p)))).unwrap_or(*a)
}

/// Leaves one side of every cloth, the one that is seen from outside, and each triangle once. `cloth` says of a vertex whether it is that.
/// `gap`: as far apart are its sides at most. How many triangles were there twice, and how many were an inside.
pub fn one_side(body: &mut Body, poses: &[Vec<Transform>], gap: f32, cloth: impl Fn(&Vertex) -> bool) -> (usize, usize) {
    let tag = |i: usize| body.tri_tags.get(i).copied().unwrap_or(0);
    let bits = |i: u32| body.vertices[i as usize].position.map(|x| (x + 0.0).to_bits());
    let own: Vec<bool> = body.triangles.iter().enumerate().map(|(i, t)| tag(i) & LIDS == 0 && t.iter().all(|&v| cloth(&body.vertices[v as usize]))).collect();
    let mut gone = vec![false; own.len()];
    let mut known: HashMap<([[u32; 3]; 3], usize, u32), Vec<usize>> = HashMap::new();
    let first = |t: &[u32; 3]| (0..3).min_by_key(|&k| bits(t[k])).unwrap_or(0);
    for (i, t) in body.triangles.iter().enumerate().filter(|(i, _)| own[*i]) {
        let k = first(t);
        let turned = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
        let same = known.entry((turned.map(bits), body.vertices[t[0] as usize].texture, tag(i))).or_default();
        let picture = |t: [u32; 3]| t.map(|v| body.vertices[v as usize].uv);
        let twice = same.iter().any(|&j| {
            let o = &body.triangles[j];
            let k = first(o);
            picture([o[k], o[(k + 1) % 3], o[(k + 2) % 3]]).as_flattened().iter().zip(picture(turned).as_flattened()).all(|(a, b)| (a - b).abs() < 0.01)
        });
        if twice { gone[i] = true } else { same.push(i) }
    }
    let doubles = gone.iter().filter(|g| **g).count();

    let grid = Grid::new(body.triangles.iter().map(|t| t.map(|v| body.vertices[v as usize].position)).collect());
    let place = |i: usize, b: V3, w: &[Transform]| -> V3 {
        let t = body.triangles[i].map(|v| at(&body.vertices[v as usize].holds, w));
        std::array::from_fn(|k| (0..3).map(|c| t[c][k] * b[c]).sum())
    };
    let sides: Vec<Option<usize>> = (0..own.len()).map(|i| {
        if !own[i] || gone[i] || length(grid.normals[i]) < 0.5 {
            return None;
        }
        let (t, n) = (&grid.triangles[i], grid.normals[i]);
        let mut other = None;
        for b in [[1.0 / 3.0; 3], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]] {
            let p: V3 = std::array::from_fn(|k| (0..3).map(|c| t[c][k] * b[c]).sum());
            let (o, q) = grid.behind(p, n, gap, |o| own[o] && !gone[o] && tag(o) == tag(i))?;
            // Together in every pose, too.
            let near = |w: &Vec<Transform>| {
                let there = body.triangles[o].map(|v| at(&body.vertices[v as usize].holds, w));
                let p = place(i, b, w);
                length(sub(nearest(p, &there), p)) <= 2.0 * gap
            };
            if !poses.iter().all(near) {
                return None;
            }
            other = other.or(Some((o, p, q)));
        }
        let (o, p, q) = other?;
        let (mine, its) = (grid.open(p, n), grid.open(q, grid.normals[o]));
        // A sheet that hangs free is seen from both sides alike: one is as good as the other where both have one picture.
        let alike = || {
            let uv = |t: &[u32; 3]| { let mut a = t.map(|v| (bits(v), body.vertices[v as usize].uv.map(|x| (x * 100.0).round() as i32))); a.sort_unstable(); a };
            uv(&body.triangles[i]) == uv(&body.triangles[o])
        };
        (mine + MORE < its || (mine - its).abs() <= MORE && i > o && alike()).then_some(o)
    }).collect();
    let inner = sides.iter().filter(|s| s.is_some()).count();
    gone.iter_mut().zip(&sides).for_each(|(g, s)| *g |= s.is_some());
    let kept = |i: &usize| !gone[*i];
    let triangles = (0..own.len()).filter(kept).map(|i| body.triangles[i]).collect();
    if body.tri_tags.len() == own.len() {
        body.tri_tags = (0..own.len()).filter(kept).map(|i| body.tri_tags[i]).collect();
    }
    body.triangles = triangles;
    body.compact();
    (doubles, inner)
}
