//! Skin that nobody sees: what lies close under cloth in every pose. Left in, it comes through the cloth, which has fewer
//! triangles than the game's and moves otherwise. And cloth under cloth, which may be seen in another pose: that is drawn in.

use crate::maths::{cross, dot, length, sub, V3};
use crate::reduce::{Body, Vertex};
use crate::shape::at;
use gamedata::{turn, Transform};
use std::collections::HashMap;

/// Cloth covers what is so far under it, or so far through it already, in units.
const UNDER: f32 = 3.0;
const THROUGH: f32 = 0.6;
/// Skin goes on so far under a hem, and more where the cloth is loose: for who looks into a sleeve.
const HEM: f32 = 0.5;
const LOOSE: f32 = 1.0;
const CELL: f32 = 4.0;
/// What is under cloth is drawn in until it is so far under it, in units, but by no more than this part of how thick it is there.
const DEEP: f32 = 5.0;
const THIN: f32 = 0.3;
/// By no more than this part of how far it is along the surface to where it is seen, so nothing moves there; and what would move less than this stays.
const SEEN: f32 = 0.5;
const LEAST: f32 = 0.1;
/// Nearer than this is the same surface.
const APART: f32 = 0.15;

/// Take out the triangles of `skin` that `cloth` covers in all `poses`; both say of a vertex whether it is that. `facing`: where one faces
/// in a pose. How many triangles of skin there were, and how many are gone.
pub fn undress(body: &mut Body, poses: &[Vec<Transform>], skin: impl Fn(&Vertex) -> bool, cloth: impl Fn(&Vertex) -> bool, facing: impl Fn(&Vertex, &[Transform]) -> V3) -> (usize, usize) {
    let of = |what: &dyn Fn(&Vertex) -> bool| -> Vec<[u32; 3]> { body.triangles.iter().filter(|t| what(&body.vertices[t[0] as usize])).copied().collect() };
    let (bare, over) = (of(&skin), of(&cloth));
    if bare.is_empty() || over.is_empty() {
        return (bare.len(), 0);
    }
    // How far below the cloth, at most in any pose. None: something of it is seen.
    let mut covered: Vec<Option<f32>> = vec![None; body.vertices.len()];
    bare.iter().flatten().for_each(|&i| covered[i as usize] = Some(0.0));
    let mut inside = vec![true; bare.len()];
    let used: Vec<usize> = (0..covered.len()).filter(|&i| covered[i].is_some()).collect();
    for pose in poses {
        let places: Vec<V3> = body.vertices.iter().map(|v| at(&v.holds, pose)).collect();
        let above = Above::new(over.iter().map(|t| t.map(|i| places[i as usize])).collect());
        let normals: HashMap<usize, V3> = used.iter().map(|&i| (i, facing(&body.vertices[i], pose))).collect();
        for &i in &used {
            covered[i] = covered[i].and_then(|gap| Some(above.gap(places[i], normals[&i])?.max(gap)));
        }
        for (t, inside) in bare.iter().zip(&mut inside) {
            let t = t.map(|i| i as usize);
            let mean = |f: &dyn Fn(usize) -> V3| -> V3 { std::array::from_fn(|k| t.iter().map(|&i| f(i)[k]).sum::<f32>() / 3.0) };
            *inside = *inside && t.iter().all(|&i| covered[i].is_some()) && {
                let n = mean(&|i| normals[&i]);
                above.gap(mean(&|i| places[i]), n.map(|v| v / length(n).max(1e-6))).is_some()
            };
        }
    }
    let seen: Vec<V3> = used.iter().filter(|&&i| covered[i].is_none()).map(|&i| body.vertices[i].position).collect();
    let hem = |i: u32| {
        let far = HEM + LOOSE * covered[i as usize].unwrap_or(0.0);
        seen.iter().any(|p| length(sub(*p, body.vertices[i as usize].position)) < far)
    };
    let gone: std::collections::HashSet<[u32; 3]> = bare.iter().zip(&inside).filter(|(t, inside)| **inside && !t.iter().any(|&i| hem(i))).map(|(t, _)| *t).collect();
    let before = body.triangles.len();
    if body.tri_tags.len() == body.triangles.len() {
        let mut tris = Vec::with_capacity(before);
        let mut tags = Vec::with_capacity(before);
        for (&t, &tag) in body.triangles.iter().zip(&body.tri_tags) {
            if tag & (8 | 16) != 0 || !gone.contains(&t) {
                tris.push(t);
                tags.push(tag);
            }
        }
        body.triangles = tris;
        body.tri_tags = tags;
    } else {
        body.triangles.retain(|t| !gone.contains(t));
    }
    (bare.len(), before - body.triangles.len())
}

type Place = [u32; 3];

fn place(v: &Vertex) -> Place {
    v.position.map(|x| (x + 0.0).to_bits())
}

/// How far what lies under `cloth` is to be drawn in, by its place: the reduction moves both by some units, and then the lower one comes
/// through. For that the lower one can do nothing but give way, as it may be seen in another pose. `under` says what may be moved.
pub fn under(body: &Body, pose: &[Transform], cloth: impl Fn(&Vertex) -> bool, under: impl Fn(&Vertex) -> bool, facing: impl Fn(&Vertex, &[Transform]) -> V3) -> HashMap<Place, V3> {
    let places: Vec<V3> = body.vertices.iter().map(|v| at(&v.holds, pose)).collect();
    let of = |what: &dyn Fn(&Vertex) -> bool| -> Vec<[u32; 3]> {
        let lid = |i: usize| body.tri_tags.get(i).is_some_and(|t| t & 24 != 0);
        body.triangles.iter().enumerate().filter(|(i, t)| !lid(*i) && t.iter().all(|&v| what(&body.vertices[v as usize]))).map(|t| *t.1).collect()
    };
    let corners = |t: &[[u32; 3]]| Above::new(t.iter().map(|t| t.map(|i| places[i as usize])).collect());
    let movable = of(&under);
    let (above, all) = (corners(&of(&cloth)), corners(&movable));
    // Of a place: where it is, which way it faces, and the same while nothing moves. A place moves as one, or not at all.
    let mut points: std::collections::BTreeMap<Place, (V3, V3, V3)> = Default::default();
    for &i in movable.iter().flatten() {
        let v = &body.vertices[i as usize];
        let n = facing(v, pose);
        let p = points.entry(place(v)).or_insert((places[i as usize], [0.0; 3], [0.0; 3]));
        (0..3).for_each(|k| { p.1[k] += n[k]; p.2[k] += v.normal[k] });
    }
    body.vertices.iter().filter(|v| !under(v)).for_each(|v| { points.remove(&place(v)); });
    let one = |n: V3| n.map(|v| v / length(n).max(1e-6));
    let (mut deep, mut seen, mut next) = (vec![], HashMap::new(), std::collections::BinaryHeap::new());
    for (p, (at, n, still)) in points {
        match above.over(at, one(n)) {
            Some(gap) => deep.push((p, one(still), (DEEP - gap).min(all.through(at, one(n)) * THIN))),
            None => { seen.insert(p, 0.0f32); next.push((std::cmp::Reverse(0u32), p)) }
        }
    }
    let mut beside: HashMap<Place, Vec<(Place, f32)>> = HashMap::new();
    for t in &body.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| (a as usize, b as usize)) {
            let far = length(sub(places[a], places[b]));
            let (a, b) = (place(&body.vertices[a]), place(&body.vertices[b]));
            beside.entry(a).or_default().push((b, far));
            beside.entry(b).or_default().push((a, far));
        }
    }
    // The nearest first, in thousandths of a unit.
    while let Some((std::cmp::Reverse(so_far), p)) = next.pop() {
        let so_far = so_far as f32 / 1000.0;
        if so_far > seen[&p] + 0.002 || so_far > DEEP / SEEN { continue }
        for (q, far) in beside.get(&p).into_iter().flatten().map(|(q, far)| (*q, so_far + far)) {
            if seen.get(&q).is_none_or(|n| far < *n) {
                seen.insert(q, far);
                next.push((std::cmp::Reverse((far * 1000.0) as u32), q));
            }
        }
    }
    deep.into_iter().filter_map(|(p, n, most)| {
        let far = most.min(seen.get(&p).map_or(f32::MAX, |n| n * SEEN));
        (far > LEAST).then(|| (p, n.map(|v| -v * far)))
    }).collect()
}

/// Moves what `under` has found, which is still where it was, with its bones as they are while nothing moves.
pub fn draw_in(body: &mut Body, by: &HashMap<Place, V3>, bind: &[Transform]) {
    for v in &mut body.vertices {
        let Some(by) = by.get(&place(v)) else { continue };
        for h in &mut v.holds {
            let b = &bind[h.0];
            let own = turn(&b.inverse().rotation, *by);
            (0..3).for_each(|k| h.2[k] += own[k] / b.scale.max(1e-6));
        }
        (0..3).for_each(|k| v.position[k] += by[k]);
    }
}

/// Triangles by where they are.
struct Above {
    triangles: Vec<[V3; 3]>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

fn cell(p: V3) -> [i32; 3] {
    p.map(|v| (v / CELL).floor() as i32)
}

impl Above {
    fn new(triangles: Vec<[V3; 3]>) -> Above {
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
        Above { triangles, cells }
    }

    /// How far above `p` along `n` the nearest is, if it is near enough to cover it.
    fn gap(&self, p: V3, n: V3) -> Option<f32> {
        let near = self.first(std::array::from_fn(|k| p[k] - n[k] * THROUGH), n, THROUGH + UNDER, |_| true)?;
        Some((near - THROUGH).max(0.0))
    }

    /// The same for what faces as `p` does, `p`'s own surface left out.
    fn over(&self, p: V3, n: V3) -> Option<f32> {
        self.first(std::array::from_fn(|k| p[k] + n[k] * APART), n, DEEP - APART, |m| dot(m, n) > 0.3 * length(m)).map(|t| t + APART)
    }

    /// How thick it is at `p`: how far from there to what faces the other way.
    fn through(&self, p: V3, n: V3) -> f32 {
        let (most, back) = (DEEP / THIN, n.map(|v| -v));
        self.first(std::array::from_fn(|k| p[k] + back[k] * APART), back, most, |m| dot(m, back) > 0.3 * length(m)).unwrap_or(most)
    }

    /// How far the first is on the way along `n` of those that face as `may` wants it.
    fn first(&self, from: V3, n: V3, reach: f32, may: impl Fn(V3) -> bool) -> Option<f32> {
        let to: V3 = std::array::from_fn(|k| from[k] + n[k] * reach);
        let (a, b) = (cell(from), cell(to));
        let range = |k: usize| a[k].min(b[k])..=a[k].max(b[k]);
        let cells = range(0).flat_map(|x| range(1).flat_map(move |y| range(2).map(move |z| [x, y, z])));
        cells.filter_map(|c| self.cells.get(&c)).flatten().map(|&i| &self.triangles[i as usize]).filter(|t| may(cross(sub(t[1], t[0]), sub(t[2], t[0])))).filter_map(|t| hit(t, from, n, reach)).reduce(f32::min)
    }
}

fn hit([a, b, c]: &[V3; 3], from: V3, n: V3, reach: f32) -> Option<f32> {
    let (e, f) = (sub(*b, *a), sub(*c, *a));
    let p = cross(n, f);
    let d = dot(e, p);
    if d.abs() < 1e-9 {
        return None;
    }
    let s = sub(from, *a);
    let q = cross(s, e);
    let (u, v, t) = (dot(s, p) / d, dot(n, q) / d, dot(f, q) / d);
    (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && (0.0..=reach).contains(&t)).then_some(t)
}
