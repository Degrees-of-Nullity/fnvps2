//! Triangle meshes and their reduction to a triangle budget.

use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::{HashMap, HashSet};

/// How many units of movement a normal, a colour or a texture coordinate that is wrong by 1 counts as.
const NORMAL_WEIGHT: f32 = 0.5;
const COLOR_WEIGHT: f32 = 16.0;
const UV_WEIGHT: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Point {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// 1.0 leaves the texture as it is.
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub texture: usize,
    pub points: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// Share identical points and drop triangles without area.
    pub fn weld(&self) -> Mesh {
        let mut known: HashMap<[u32; 11], u32> = HashMap::new();
        let mut points = Vec::new();
        let map: Vec<u32> = self
            .points
            .iter()
            .map(|p| {
                let v = [p.position.as_slice(), &p.normal, &p.uv, &p.color].concat();
                // Adding zero turns -0.0 into 0.0.
                *known.entry(std::array::from_fn(|i| (v[i] + 0.0).to_bits())).or_insert_with(|| {
                    points.push(*p);
                    points.len() as u32 - 1
                })
            })
            .collect();
        let at = |i: u32| points[i as usize].position;
        let triangles = self
            .triangles
            .iter()
            .map(|t| t.map(|i| map[i as usize]))
            .filter(|t| at(t[0]) != at(t[1]) && at(t[1]) != at(t[2]) && at(t[2]) != at(t[0]))
            .collect();
        Mesh { texture: self.texture, points, triangles }
    }

    /// Remove triangles while the surface moves by no more than `error`, in the mesh's units.
    /// Call on a welded mesh.
    pub fn simplify(&self, error: f32) -> Mesh {
        self.simplify_around(error, &[], None)
    }

    /// The same, but the points marked in `fixed` stay; it is as long as `points`, or empty. The edges of the picture stay too,
    /// unless it is `loose`: then it may move, and this many times less than for a room.
    fn simplify_around(&self, error: f32, fixed: &[bool], loose: Option<f32>) -> Mesh {
        if self.triangles.is_empty() || error <= 0.0 {
            return self.clone();
        }
        let floats: Vec<[f32; 3]> = self.points.iter().map(|p| p.position).collect();
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&floats), 12, 0).expect("three floats a point");
        let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive;
        let attributes: Vec<[f32; 8]> = self
            .points
            .iter()
            .map(|p| [p.normal[0], p.normal[1], p.normal[2], p.color[0], p.color[1], p.color[2], p.uv[0], p.uv[1]])
            .collect();
        // meshopt measures attributes against a mesh of size one, the error is in our units.
        let size: [f32; 3] = std::array::from_fn(|i| {
            let v = floats.iter().map(|p| p[i]);
            v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min)
        });
        let extent = size.iter().copied().fold(1e-3, f32::max);
        let (n, c, t) = (NORMAL_WEIGHT / extent, COLOR_WEIGHT / extent, UV_WEIGHT * loose.unwrap_or(1.0) / extent);
        // Hard edges of light may be given up, edges of the picture never: that twists it. By
        // roomtool's `compare`, large rooms come out nearer to the full ones so, small ones the same.
        let mut lock = vec![SimplifyVertex::None; floats.len()];
        let mut first: HashMap<[u32; 3], usize> = HashMap::new();
        for (i, p) in self.points.iter().enumerate() {
            let f = *first.entry(p.position.map(|v| (v + 0.0).to_bits())).or_insert(i);
            if loose.is_none() && self.points[f].uv != p.uv {
                lock[f] = SimplifyVertex::Protect;
                lock[i] = SimplifyVertex::Protect;
            }
        }
        for (l, _) in lock.iter_mut().zip(fixed).filter(|(_, f)| **f) {
            *l |= SimplifyVertex::Lock;
        }
        let out = meshopt::simplify_with_attributes_and_locks(
            self.triangles.as_flattened(), &adapter, attributes.as_flattened(), &[n, n, n, c, c, c, t, t], 32,
            &lock, 0, error, options, None,
        );
        Mesh { texture: self.texture, points: self.points.clone(), triangles: out.as_chunks::<3>().0.to_vec() }
    }

    /// A sheet that is there twice, front and back at the same place with the same picture, is a body without thickness: the first reduction leaves
    /// nothing of it. One is enough, for both sides of everything are drawn.
    #[must_use]
    pub fn one_sided(mut self) -> Mesh {
        let mut known = HashSet::new();
        let points = &self.points;
        self.triangles.retain(|t| {
            let mut corners = t.map(|i| { let p = &points[i as usize]; [p.position[0], p.position[1], p.position[2], p.uv[0], p.uv[1]].map(|v| (v + 0.0).to_bits()) });
            corners.sort_unstable();
            known.insert(corners)
        });
        self
    }

    /// The parts that are not joined to each other, each with only its own points.
    pub fn pieces(&self) -> Vec<Mesh> {
        fn root(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i {
                up[i as usize] = up[up[i as usize] as usize];
                i = up[i as usize];
            }
            i
        }
        // Points at the same place are joined, whatever else differs.
        let mut places: HashMap<[u32; 3], u32> = HashMap::new();
        let mut up: Vec<u32> = (0..self.points.len() as u32).map(|i| *places.entry(self.points[i as usize].position.map(|v| (v + 0.0).to_bits())).or_insert(i)).collect();
        for t in &self.triangles {
            let r = t.map(|i| root(&mut up, i));
            let least = r[0].min(r[1]).min(r[2]);
            for r in r {
                up[r as usize] = least;
            }
        }
        let mut out: Vec<Mesh> = vec![];
        let mut known: HashMap<u32, usize> = HashMap::new();
        let mut moved = vec![u32::MAX; self.points.len()];
        for t in &self.triangles {
            let n = *known.entry(root(&mut up, t[0])).or_insert_with(|| {
                out.push(Mesh { texture: self.texture, ..Default::default() });
                out.len() - 1
            });
            let triangle = t.map(|i| {
                if moved[i as usize] == u32::MAX {
                    moved[i as usize] = out[n].points.len() as u32;
                    out[n].points.push(self.points[i as usize]);
                }
                moved[i as usize]
            });
            out[n].triangles.push(triangle);
        }
        out
    }

    /// How thick a closed piece is: the width of its bars if it is made of bars. `None` for an open one.
    fn thickness(&self) -> Option<f32> {
        let origin = self.points.first()?.position;
        let (mut area, mut volume, mut open) = (0.0, 0.0, [0.0f32; 3]);
        for t in &self.triangles {
            let p = t.map(|i| -> [f32; 3] { std::array::from_fn(|k| self.points[i as usize].position[k] - origin[k]) });
            let e = |i: usize| -> [f32; 3] { std::array::from_fn(|k| p[i][k] - p[0][k]) };
            let (u, v) = (e(1), e(2));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            area += n[0].hypot(n[1]).hypot(n[2]) / 2.0;
            volume += (0..3).map(|k| p[0][k] * n[k]).sum::<f32>() / 6.0;
            (0..3).for_each(|k| open[k] += n[k] / 2.0);
        }
        // A long round bar has 4 times its volume over its surface as its width.
        (open[0].hypot(open[1]).hypot(open[2]) < area * 0.05).then(|| 4.0 * volume.abs() / area.max(1e-6))
    }

    /// `simplify` for one of the `pieces`: a thin or small one loses its detail long before it
    /// loses its shape, and is dropped only when it is itself smaller than the error. The points
    /// marked in `fixed` stay, so that no gap opens to a neighbour that has them too.
    pub fn simplify_piece(&self, error: f32, fixed: &[bool]) -> Mesh {
        self.simplify_part(error, fixed, None)
    }

    /// The same for what is far away: the edges of its picture may go as well, by the same measure. That leaves less
    /// than half of a house or a road. `picture`: how many times more the picture counts than for a room.
    pub fn simplify_far(&self, error: f32, picture: f32) -> Mesh {
        crate::paint::repaint(&self.simplify_part(error, &[], Some(picture)), self)
    }

    fn simplify_part(&self, error: f32, fixed: &[bool], loose: Option<f32>) -> Mesh {
        let mut size: [f32; 3] = std::array::from_fn(|i| {
            let v = self.points.iter().map(|p| p.position[i]);
            v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min)
        });
        size.sort_by(f32::total_cmp);
        if size[2] < error * 0.5 {
            return Mesh { texture: self.texture, ..Default::default() };
        }
        let bulk = self.thickness().map_or(size[1] * 0.2, |t| (t * 0.4).min(size[1] * 0.2));
        self.simplify_around(error.min(bulk.max(error * 0.15)), fixed, loose)
    }
}

/// The smallest error at which the scene has at most `budget` triangles. `count` gives the
/// scene's triangles at an error. `None` when even `most` is not enough.
pub fn error_for(budget: usize, most: f32, count: impl Fn(f32) -> usize) -> Option<f32> {
    if count(0.0) <= budget {
        return Some(0.0);
    }
    if count(most) > budget {
        return None;
    }
    let (mut low, mut high) = (0.0, most);
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        if count(mid) > budget {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some(high)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat square of n x n cells with every triangle's points separate.
    fn sheet(n: u32) -> Mesh {
        let mut m = Mesh::default();
        for y in 0..n {
            for x in 0..n {
                for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                    let (px, py) = ((x + dx) as f32, (y + dy) as f32);
                    m.points.push(Point { position: [px, py, 0.0], normal: [0.0, 0.0, 1.0], uv: [px, py], color: [1.0; 3] });
                }
                let b = m.points.len() as u32 - 6;
                m.triangles.extend([[b, b + 1, b + 2], [b + 3, b + 4, b + 5]]);
            }
        }
        m
    }

    fn area(m: &Mesh) -> f32 {
        let p = |i: u32| m.points[i as usize].position;
        m.triangles.iter().map(|t| {
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
        }).sum()
    }

    #[test]
    fn welding_shares_points() {
        assert_eq!(sheet(8).weld().points.len(), 81);
    }

    #[test]
    fn a_flat_sheet_needs_few_triangles_and_keeps_its_area() {
        let m = sheet(8).weld().simplify(0.01);
        assert!(m.triangles.len() <= 8, "{}", m.triangles.len());
        assert!((area(&m) - 64.0).abs() < 1e-3);
    }

    #[test]
    fn an_edge_of_light_is_kept() {
        let mut m = sheet(8);
        for p in &mut m.points {
            p.color = [if p.position[0] < 4.0 { 0.2 } else { 1.0 }; 3];
        }
        let m = m.weld().simplify(0.5);
        let at = |x: f32| m.triangles.as_flattened().iter().any(|&i| m.points[i as usize].position[0] == x);
        assert!(at(3.0) && at(4.0), "{}", m.triangles.len());
    }

    /// A closed box of n x n cells a side.
    fn cube(n: u32, at: f32, size: [f32; 3]) -> Mesh {
        let mut m = Mesh::default();
        for side in 0..6 {
            let (axis, far) = (side / 2, side % 2 == 1);
            for t in sheet(n).triangles {
                for i in if far { t } else { [t[0], t[2], t[1]] } {
                    let q = sheet(n).points[i as usize].position.map(|v| v / n as f32);
                    let mut p = [0.0; 3];
                    p[axis] = f32::from(u8::from(far));
                    p[(axis + 1) % 3] = q[0];
                    p[(axis + 2) % 3] = q[1];
                    let position = std::array::from_fn(|k| p[k] * size[k] + if k == 0 { at } else { 0.0 });
                    m.points.push(Point { position, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] });
                }
                let b = m.points.len() as u32 - 3;
                m.triangles.push([b, b + 1, b + 2]);
            }
        }
        m
    }

    #[test]
    fn thin_pieces_keep_their_shape() {
        let (leg, seat) = (cube(4, 0.0, [2.0, 2.0, 40.0]), cube(4, 10.0, [40.0, 40.0, 5.0]));
        let mut chair = leg.clone();
        chair.triangles.extend(seat.triangles.iter().map(|t| t.map(|i| i + leg.points.len() as u32)));
        chair.points.extend(seat.points);
        let pieces = chair.weld().pieces();
        assert_eq!(pieces.iter().map(|p| p.triangles.len()).collect::<Vec<_>>(), [192, 192]);
        let small = pieces[0].simplify_piece(3.0, &[]);
        assert!((4..=24).contains(&small.triangles.len()), "{}", small.triangles.len());
        let top = small.triangles.as_flattened().iter().map(|&i| small.points[i as usize].position[2]).fold(0.0, f32::max);
        assert!(top > 38.0, "{top}");
        assert!(pieces[0].simplify_piece(100.0, &[]).triangles.is_empty());
    }

    #[test]
    fn thickness_is_that_of_the_bars() {
        let t = |m: Mesh| m.weld().thickness();
        assert!((t(cube(2, 5.0, [2.0, 2.0, 400.0])).unwrap() - 2.0).abs() < 0.1);
        assert!(t(cube(2, 5.0, [40.0, 60.0, 0.5])).unwrap() < 1.1);
        assert_eq!(t(sheet(4)), None);
    }

    #[test]
    fn fixed_points_stay() {
        let m = sheet(8).weld();
        let edge: Vec<bool> = m.points.iter().map(|p| p.position[0] == 0.0).collect();
        let used: std::collections::HashSet<u32> = m.simplify_piece(1.0, &edge).triangles.into_flattened().into_iter().collect();
        assert!((0..edge.len()).filter(|&i| edge[i]).all(|i| used.contains(&(i as u32))));
    }

    #[test]
    fn budget_search() {
        let count = |e: f32| (1000.0 / (1.0 + e)) as usize;
        let e = error_for(100, 1000.0, count).unwrap();
        assert!(count(e) <= 100 && count(e * 0.99) >= 100);
        assert_eq!(error_for(2000, 10.0, count), Some(0.0));
        assert_eq!(error_for(1, 10.0, count), None);
    }
}
