//! What a reduced mesh shows: its place in the picture, and which way it faces for the light.
//!
//! When triangles that show different parts of a picture become one, its corners keep what they had, and between them the picture is
//! twisted: planks run in diamonds. A corner that belonged to the wall below makes half a roof dark in the same way. But every
//! triangle is sent with corners of its own, so each can have what the surface has that it stands for.

use crate::{Mesh, Point};
use std::collections::HashMap;

type V3 = [f32; 3];

/// A picture that is wrong by less than this part of itself stays as it is, and so do a direction and a colour.
const RIGHT: f32 = 0.02;
const FACES: f32 = 0.2;
const COLOUR: f32 = 0.05;
/// Places in a triangle that are compared, in rows of this many.
const ROWS: usize = 4;

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normal([a, b, c]: [V3; 3]) -> V3 {
    let n = cross(sub(b, a), sub(c, a));
    n.map(|v| v / dot(n, n).sqrt().max(1e-12))
}

/// The point of a triangle that is nearest to `p`, as parts of its corners.
fn nearest([a, b, c]: [V3; 3], p: V3) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let all = (va + vb + vc).recip();
    let (v, w) = (vb * all, vc * all);
    [1.0 - v - w, v, w]
}

struct Node {
    low: V3,
    high: V3,
    first: u32,
    count: u32,
    /// The second half; the first follows its parent. 0: these triangles are not halved.
    second: u32,
}

struct Surface<'a> {
    mesh: &'a Mesh,
    order: Vec<u32>,
    nodes: Vec<Node>,
    normals: Vec<V3>,
    /// Triangles whose picture goes on from one to the next have the same number.
    charts: Vec<u32>,
}

impl<'a> Surface<'a> {
    fn new(mesh: &'a Mesh) -> Surface<'a> {
        let mut s = Surface { mesh, order: (0..mesh.triangles.len() as u32).collect(), nodes: vec![], normals: vec![], charts: charts(mesh) };
        s.normals = (0..mesh.triangles.len()).map(|t| normal(s.corners(t))).collect();
        s.halve(0, mesh.triangles.len());
        s
    }

    fn corners(&self, t: usize) -> [V3; 3] {
        self.mesh.triangles[t].map(|i| self.mesh.points[i as usize].position)
    }

    fn halve(&mut self, first: usize, count: usize) {
        let all = self.order[first..first + count].iter().flat_map(|&t| self.corners(t as usize));
        let (low, high) = all.fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (std::array::from_fn(|i| l[i].min(p[i])), std::array::from_fn(|i| h[i].max(p[i]))));
        let at = self.nodes.len();
        self.nodes.push(Node { low, high, first: first as u32, count: count as u32, second: 0 });
        if count <= 4 {
            return;
        }
        let axis = (0..3).max_by(|a, b| (high[*a] - low[*a]).total_cmp(&(high[*b] - low[*b]))).unwrap_or(0);
        let mut part = self.order[first..first + count].to_vec();
        part.sort_by(|a, b| {
            let middle = |t: u32| self.corners(t as usize).iter().map(|p| p[axis]).sum::<f32>();
            middle(*a).total_cmp(&middle(*b)).then(a.cmp(b))
        });
        self.order[first..first + count].copy_from_slice(&part);
        self.halve(first, count / 2);
        self.nodes[at].second = self.nodes.len() as u32;
        self.halve(first + count / 2, count - count / 2);
    }

    /// The nearest triangle of those that look the same way as `n`, and the parts of its corners.
    fn nearest(&self, p: V3, n: V3) -> Option<(usize, V3)> {
        let mut best: Option<(f32, usize, V3)> = None;
        let mut open = vec![0u32];
        while let Some(i) = open.pop() {
            let node = &self.nodes[i as usize];
            let away: V3 = std::array::from_fn(|k| (node.low[k] - p[k]).max(p[k] - node.high[k]).max(0.0));
            if best.is_some_and(|b| dot(away, away) >= b.0) {
                continue;
            }
            if node.second != 0 {
                open.extend([node.second, i + 1]);
                continue;
            }
            for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                let t = t as usize;
                if dot(self.normals[t], n) < 0.2 {
                    continue;
                }
                let corners = self.corners(t);
                let parts = nearest(corners, p);
                let away = sub(at(corners, parts), p);
                if best.is_none_or(|b| dot(away, away) < b.0) {
                    best = Some((dot(away, away), t, parts));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    fn uv(&self, t: usize) -> [[f32; 2]; 3] {
        self.mesh.triangles[t].map(|i| self.mesh.points[i as usize].uv)
    }
}

fn at<const N: usize>(corners: [[f32; N]; 3], parts: V3) -> [f32; N] {
    std::array::from_fn(|k| (0..3).map(|i| corners[i][k] * parts[i]).sum())
}

fn charts(mesh: &Mesh) -> Vec<u32> {
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let mut known: HashMap<[u32; 5], u32> = HashMap::new();
    let same: Vec<u32> = (0..).zip(&mesh.points).map(|(i, p)| *known.entry([p.position[0], p.position[1], p.position[2], p.uv[0], p.uv[1]].map(|v| (v + 0.0).to_bits())).or_insert(i)).collect();
    let mut up: Vec<u32> = (0..mesh.triangles.len() as u32).collect();
    let mut edges: HashMap<[u32; 2], u32> = HashMap::new();
    for (n, t) in (0..).zip(&mesh.triangles) {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (same[t[a] as usize], same[t[b] as usize]);
            let other = *edges.entry([a.min(b), a.max(b)]).or_insert(n);
            let (a, b) = (root(&mut up, n), root(&mut up, other));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    (0..up.len() as u32).map(|i| root(&mut up, i)).collect()
}

/// Places all over a triangle, each for the same area.
fn places() -> impl Iterator<Item = V3> {
    let n = ROWS as f32;
    (0..ROWS).flat_map(move |i| (0..ROWS - i).flat_map(move |j| {
        let up = [i as f32 + 1.0 / 3.0, j as f32 + 1.0 / 3.0];
        let down = (i + j + 1 < ROWS).then_some([i as f32 + 2.0 / 3.0, j as f32 + 2.0 / 3.0]);
        [Some(up), down].into_iter().flatten().map(move |[a, b]| [a / n, b / n, 1.0 - (a + b) / n])
    }))
}

/// The corners of a triangle that is right at these places, as near as can be. `None` when they are too few or on a line.
fn fit<const N: usize>(there: &[(V3, [f32; N])]) -> Option<[[f32; N]; 3]> {
    let mut m = [[0.0f64; 3]; 3];
    let mut r = [[0.0f64; N]; 3];
    for (b, uv) in there {
        for i in 0..3 {
            (0..3).for_each(|k| m[i][k] += f64::from(b[i] * b[k]));
            (0..N).for_each(|k| r[i][k] += f64::from(b[i] * uv[k]));
        }
    }
    let minor = |i: usize, k: usize| {
        let (a, b, c, d) = ((i + 1) % 3, (i + 2) % 3, (k + 1) % 3, (k + 2) % 3);
        m[a][c] * m[b][d] - m[a][d] * m[b][c]
    };
    let det: f64 = (0..3).map(|k| m[0][k] * minor(0, k)).sum();
    // All places of a triangle together give about n^3 / 500.
    (det > (there.len() as f64).powi(3) * 1e-5).then(|| std::array::from_fn(|i| std::array::from_fn(|k| ((0..3).map(|j| minor(j, i) * r[j][k]).sum::<f64>() / det) as f32)))
}

/// How far a triangle with these corners is from what is wanted at some of its places.
fn wrong<const N: usize>(corners: [[f32; N]; 3], there: &[(V3, [f32; N])]) -> f32 {
    let one = |(b, want): &(V3, [f32; N])| at(corners, *b).iter().zip(want).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
    (there.iter().map(one).sum::<f32>() / there.len().max(1) as f32).sqrt()
}

/// The three corners that are right at these places, when those that are there are wrong by more than `most` and these by less than half of it.
fn better<const N: usize>(own: [[f32; N]; 3], there: &[(V3, [f32; N])], most: f32) -> Option<[[f32; N]; 3]> {
    let before = wrong(own, there);
    fit(there).filter(|new| before > most && wrong(*new, there) < before / 2.0)
}

/// One coordinate of a picture of which only `low` to `high` belongs to this surface: larger, when the triangle is larger than
/// that, but never twisted. A surface that has the whole picture may go on.
fn within(mut v: V3, low: f32, high: f32) -> V3 {
    let (from, to) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
    if high - low > 0.99 || from >= low && to <= high {
        return v;
    }
    let scale = ((high - low) / (to - from).max(1e-6)).min(1.0);
    let start = if scale < 1.0 { low } else { from.clamp(low, (high - (to - from)).max(low)) };
    v.iter_mut().for_each(|v| *v = start + (*v - from) * scale);
    v
}

/// `mesh`, made of `whole` by leaving out triangles, with the picture and the light where `whole` has them.
#[must_use]
pub fn repaint(mesh: &Mesh, whole: &Mesh) -> Mesh {
    let mut out = mesh.clone();
    if mesh.triangles.is_empty() || mesh.triangles.len() == whole.triangles.len() {
        return out;
    }
    let surface = Surface::new(whole);
    let mut limits: HashMap<u32, [[f32; 2]; 2]> = HashMap::new();
    for (t, chart) in surface.charts.iter().enumerate() {
        let l = limits.entry(*chart).or_insert([[f32::MAX, f32::MIN]; 2]);
        surface.uv(t).iter().for_each(|uv| (0..2).for_each(|k| l[k] = [l[k][0].min(uv[k]), l[k][1].max(uv[k])]));
    }
    for t in &mut out.triangles {
        let own = t.map(|i| mesh.points[i as usize]);
        let corners = own.map(|p| p.position);
        let n = normal(corners);
        let seen: Vec<(V3, usize, V3)> = places().filter_map(|b| surface.nearest(at(corners, b), n).map(|(t, parts)| (b, t, parts))).collect();
        let mut most: HashMap<u32, usize> = HashMap::new();
        seen.iter().for_each(|s| *most.entry(surface.charts[s.1]).or_default() += 1);
        let Some((&chart, _)) = most.iter().max_by_key(|(c, n)| (**n, std::cmp::Reverse(**c))) else { continue };
        let there: Vec<(V3, [f32; 2])> = seen.iter().filter(|s| surface.charts[s.1] == chart).map(|(b, t, parts)| (*b, at(surface.uv(*t), *parts))).collect();
        let mut new = own;
        if let Some(uv) = better(own.map(|p| p.uv), &there, RIGHT) {
            let [u, v] = std::array::from_fn(|k| within(uv.map(|c| c[k]), limits[&chart][k][0], limits[&chart][k][1]));
            (0..3).for_each(|i| new[i].uv = [u[i], v[i]]);
        }
        let of = |f: fn(&Point) -> V3| -> Vec<(V3, V3)> { seen.iter().map(|(b, t, parts)| (*b, at(whole.triangles[*t].map(|i| f(&whole.points[i as usize])), *parts))).collect() };
        if let Some(n) = better(own.map(|p| p.normal), &of(|p| p.normal), FACES) {
            (0..3).for_each(|i| new[i].normal = n[i].map(|v| v / dot(n[i], n[i]).sqrt().max(1e-6)));
        }
        if let Some(c) = better(own.map(|p| p.color), &of(|p| p.color), COLOUR) {
            (0..3).for_each(|i| new[i].color = c[i].map(|v| v.max(0.0)));
        }
        if new != own {
            let first = out.points.len() as u32;
            out.points.extend(new);
            *t = [first, first + 1, first + 2];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall of boards: every board has its own piece of the picture, every other one upside down.
    fn boards(across: usize, up: usize, wide: f32) -> Mesh {
        let mut m = Mesh::default();
        for (x, y) in (0..across).flat_map(|x| (0..up).map(move |y| (x, y))) {
            for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                let position = [(x + dx) as f32 * wide, 0.0, (y + dy) as f32 * wide];
                let (u, v) = (dx as f32, (y + dy) as f32 / up as f32);
                m.points.push(Point { position, normal: [0.0, -1.0, 0.0], uv: if x % 2 == 0 { [u, v] } else { [1.0 - u, 1.0 - v] }, color: [1.0; 3] });
            }
            let b = m.points.len() as u32 - 6;
            m.triangles.extend([[b, b + 1, b + 2], [b + 3, b + 4, b + 5]]);
        }
        m.weld()
    }

    /// How the picture lies on a triangle of the wall: its movement for one unit to the side and one up.
    fn lies(m: &Mesh, t: &[u32; 3]) -> [[f32; 2]; 2] {
        let p = t.map(|i| m.points[i as usize]);
        let (x, z) = ([1, 2].map(|i| p[i].position[0] - p[0].position[0]), [1, 2].map(|i| p[i].position[2] - p[0].position[2]));
        let det = x[0] * z[1] - x[1] * z[0];
        let d = |k: usize| [1, 2].map(|i| p[i].uv[k] - p[0].uv[k]);
        let side = std::array::from_fn(|k| (d(k)[0] * z[1] - d(k)[1] * z[0]) / det);
        let up = std::array::from_fn(|k| (d(k)[1] * x[0] - d(k)[0] * x[1]) / det);
        [side, up]
    }

    #[test]
    fn a_picture_is_not_twisted_where_boards_are_joined() {
        let wall = boards(8, 4, 32.0);
        let small = wall.simplify_far(40.0, 1.0);
        assert!(!small.triangles.is_empty() && small.triangles.len() * 4 <= wall.triangles.len(), "{} of {}", small.triangles.len(), wall.triangles.len());
        for t in &small.triangles {
            let [side, up] = lies(&small, t);
            let right = [1.0, -1.0].iter().any(|s| (side[0] - s / 32.0).abs() < 1e-3 && side[1].abs() < 1e-3 && up[0].abs() < 1e-3 && (up[1] - s / 128.0).abs() < 1e-3);
            assert!(right, "to the side {side:?}, up {up:?}");
        }
    }

    /// A roof on a wall: whoever takes a corner of the wall for the roof makes it dark.
    #[test]
    fn a_roof_has_no_light_of_the_wall_below() {
        let mut house = boards(8, 4, 32.0);
        let wall = house.points.len() as u32;
        let roof = boards(8, 4, 32.0);
        // Lies on the upper edge of the wall, and goes back from it.
        house.points.extend(roof.points.iter().map(|p| Point { position: [p.position[0], p.position[2], 128.0], normal: [0.0, 0.0, 1.0], ..*p }));
        house.triangles.extend(roof.triangles.iter().map(|t| t.map(|i| i + wall)));
        let small = house.weld().simplify_far(40.0, 1.0);
        assert!(!small.triangles.is_empty() && small.triangles.len() * 4 <= house.triangles.len(), "{} of {}", small.triangles.len(), house.triangles.len());
        for t in &small.triangles {
            let p = t.map(|i| small.points[i as usize]);
            let faces = normal(p.map(|p| p.position));
            assert!(p.iter().all(|p| dot(p.normal, faces) > 0.9), "faces {faces:?}, has the light of {:?}", p.map(|p| p.normal));
        }
    }

    #[test]
    fn what_is_wider_than_its_part_of_the_picture_shows_it_larger() {
        assert_eq!(within([0.3, 0.4, 0.5], 0.25, 0.5), [0.3, 0.4, 0.5]);
        for (had, want) in [([0.2, 0.3, 0.4], [0.25, 0.35, 0.45]), ([0.0, 0.5, 1.0], [0.25, 0.375, 0.5])] {
            let has = within(had, 0.25, 0.5);
            assert!(has.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{had:?} became {has:?}");
        }
        assert_eq!(within([-3.0, 0.5, 7.0], 0.0, 1.0), [-3.0, 0.5, 7.0], "a picture that goes on");
    }

    #[test]
    fn the_nearest_point_of_a_triangle_is_the_nearest() {
        let t = [[0.0, 0.0, 0.0], [4.0, 0.0, 1.0], [1.0, 3.0, 0.0]];
        let mut r = 7u32;
        let mut random = || {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (r >> 8) as f32 / (1 << 24) as f32
        };
        for _ in 0..2000 {
            let p: V3 = std::array::from_fn(|_| random() * 10.0 - 4.0);
            let away = |b: V3| dot(sub(at(t, b), p), sub(at(t, b), p)).sqrt();
            let found = nearest(t, p);
            assert!(found.iter().all(|v| (-1e-5..=1.00001).contains(v)) && (found.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{found:?}");
            let (a, b) = (random(), random());
            let other = if a + b > 1.0 { [1.0 - a, 1.0 - b, a + b - 1.0] } else { [a, b, 1.0 - a - b] };
            assert!(away(found) <= away(other) + 1e-4, "{p:?}: {found:?} is farther than {other:?}");
        }
    }

    #[test]
    fn the_tree_finds_what_looking_at_all_finds() {
        let m = boards(9, 7, 10.0);
        let s = Surface::new(&m);
        for i in 0..500 {
            let p = [(i * 37 % 1000) as f32 / 8.0 - 15.0, (i % 11) as f32 - 5.0, (i * 91 % 900) as f32 / 9.0 - 15.0];
            let away = |t: usize| {
                let d = sub(at(s.corners(t), nearest(s.corners(t), p)), p);
                dot(d, d)
            };
            let best = (0..m.triangles.len()).map(away).fold(f32::MAX, f32::min);
            let (t, _) = s.nearest(p, [0.0, -1.0, 0.0]).unwrap();
            assert!((away(t) - best).abs() <= best * 1e-4 + 1e-4);
            assert!(s.nearest(p, [0.0, 1.0, 0.0]).is_none(), "the wall has no back");
        }
    }

    #[test]
    fn places_are_all_over_the_triangle() {
        let all: Vec<V3> = places().collect();
        assert_eq!(all.len(), ROWS * ROWS);
        for k in 0..3 {
            assert!((all.iter().map(|b| b[k]).sum::<f32>() / all.len() as f32 - 1.0 / 3.0).abs() < 1e-5);
        }
    }
}
