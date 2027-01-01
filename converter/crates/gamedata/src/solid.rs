//! What one cannot walk through, as triangles.

use fnv_collide::shape::{CollisionObject, Iso, Motion, Shape};

/// Anticlockwise when seen from outside.
pub type Triangle = [[f32; 3]; 3];

/// Layers that stop the player, by the names nif.xml gives them: static, animated static,
/// transparent, clutter, trees, props, terrain, trap, ground, large debris, small transparent,
/// invisible wall, small animated transparent. The rest are triggers, zones, water, actors, shots.
const SOLID_LAYERS: [u8; 13] = [1, 2, 3, 4, 9, 10, 13, 14, 17, 20, 26, 27, 28];

/// A triangle and the code of what it is made of.
pub(crate) type Made = (Triangle, Option<u32>);

/// The object's triangles in the frame of the model's root; none when one can walk through it.
pub(crate) fn triangles(o: &CollisionObject) -> Vec<Made> {
    let mut out = vec![];
    if o.motion != Motion::Dynamic && SOLID_LAYERS.contains(&o.layer) {
        add(&o.shape, &o.node_transform.compose(&o.body_transform), o.material, &mut out);
    }
    out
}

/// A wall that is not drawn: a box of these half sizes, or a ball with the first as its radius.
pub(crate) fn unseen(half: [f32; 3], round: bool) -> Vec<Triangle> {
    let half = half.map(f32::abs);
    let mut out = vec![];
    add(&if round { Shape::Sphere { radius: half[0] } } else { Shape::Box { half_extents: half } }, &Iso::IDENTITY, None, &mut out);
    out.into_iter().map(|t| t.0).collect()
}

fn add(shape: &Shape, at: &Iso, of: Option<u32>, out: &mut Vec<Made>) {
    let mut hulled = |points: &[[f32; 3]]| out.extend(hull(points).into_iter().map(|t| (t.map(|p| at.apply(p)), of)));
    match shape {
        Shape::Box { half_extents: h } => {
            hulled(&(0..8).map(|i| std::array::from_fn(|k| if i >> k & 1 == 1 { h[k] } else { -h[k] })).collect::<Vec<_>>());
        }
        Shape::Sphere { radius } => hulled(&ball([0.0; 3], *radius)),
        Shape::Capsule { a, b, radius } => hulled(&[ball(*a, *radius), ball(*b, *radius)].concat()),
        Shape::ConvexHull { points } => hulled(points),
        Shape::TriMesh { vertices, triangles, materials } => {
            let corner = |i: u32| vertices.get(i as usize).map(|p| at.apply(*p));
            out.extend(triangles.iter().enumerate().filter_map(|(i, t)| Some(([corner(t[0])?, corner(t[1])?, corner(t[2])?], materials.get(i).copied().or(of)))));
        }
        Shape::Compound { children } => {
            for (iso, s) in children {
                add(s, &at.compose(iso), of, out);
            }
        }
    }
}

/// The corners of an icosahedron around `c`.
fn ball(c: [f32; 3], r: f32) -> Vec<[f32; 3]> {
    let (a, b) = (0.525_731_1 * r, 0.850_650_8 * r);
    let mut v = vec![];
    for (s, t) in [(a, b), (a, -b), (-a, b), (-a, -b)] {
        v.extend([[s, t, 0.0], [0.0, s, t], [t, 0.0, s]].map(|p| std::array::from_fn(|i| p[i] + c[i])));
    }
    v
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Faces of the convex hull: every plane through three points with all others behind it.
fn hull(points: &[[f32; 3]]) -> Vec<Triangle> {
    let mut p: Vec<[f32; 3]> = vec![];
    for q in points {
        if !p.iter().any(|o| dot(sub(*q, *o), sub(*q, *o)) < 1e-4) {
            p.push(*q);
        }
    }
    if p.len() > 72 {
        p = extremes(&p);
    }
    let size = p.iter().map(|q| dot(sub(*q, p[0]), sub(*q, p[0]))).fold(0.0, f32::max).sqrt();
    let near = (size * 1e-3).max(1e-3);
    let mut planes: Vec<([f32; 3], f32)> = vec![];
    let mut out = vec![];
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            for k in j + 1..p.len() {
                let n = cross(sub(p[j], p[i]), sub(p[k], p[i]));
                let len = dot(n, n).sqrt();
                if len < size * 1e-3 {
                    continue;
                }
                for n in [n.map(|v| v / len), n.map(|v| -v / len)] {
                    let d = dot(n, p[i]);
                    if p.iter().any(|q| dot(n, *q) > d + near) || planes.iter().any(|(m, e)| dot(n, *m) > 0.999 && (d - e).abs() < near * 4.0) {
                        continue;
                    }
                    planes.push((n, d));
                    let face: Vec<_> = p.iter().filter(|q| dot(n, **q) > d - near).copied().collect();
                    let ring = outline(&face, n);
                    out.extend((2..ring.len()).map(|c| [ring[0], ring[c - 1], ring[c]]));
                }
            }
        }
    }
    out
}

/// The points that lie furthest out in directions spread over a sphere.
fn extremes(p: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut picked: Vec<usize> = (0..64)
        .filter_map(|i| {
            let z = 1.0 - (i as f32 + 0.5) / 32.0;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let r = (1.0 - z * z).sqrt();
            (0..p.len()).max_by(|&a, &b| dot(p[a], [r * c, r * s, z]).total_cmp(&dot(p[b], [r * c, r * s, z])))
        })
        .collect();
    picked.sort_unstable();
    picked.dedup();
    picked.into_iter().map(|i| p[i]).collect()
}

/// Convex outline, anticlockwise seen from the side `n` points to.
fn outline(face: &[[f32; 3]], n: [f32; 3]) -> Vec<[f32; 3]> {
    let side = if n[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = cross(side, n);
    let v = cross(n, u);
    let mut flat: Vec<([f32; 2], [f32; 3])> = face.iter().map(|q| ([dot(*q, u), dot(*q, v)], *q)).collect();
    flat.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
    let half = |points: &mut dyn Iterator<Item = &([f32; 2], [f32; 3])>| {
        let mut h: Vec<([f32; 2], [f32; 3])> = vec![];
        for q in points {
            while let [.., a, b] = h[..] {
                if (b.0[0] - a.0[0]) * (q.0[1] - a.0[1]) - (b.0[1] - a.0[1]) * (q.0[0] - a.0[0]) > 1e-4 {
                    break;
                }
                h.pop();
            }
            h.push(*q);
        }
        h.pop();
        h
    };
    let mut ring = half(&mut flat.iter());
    ring.extend(half(&mut flat.iter().rev()));
    ring.into_iter().map(|q| q.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(t: &[Triangle]) -> f32 {
        t.iter().map(|t| dot(t[0], cross(t[1], t[2])) / 6.0).sum()
    }

    #[test]
    fn a_box_has_twelve_triangles_facing_out() {
        let mut out = vec![];
        add(&Shape::Box { half_extents: [1.0, 2.0, 3.0] }, &Iso::IDENTITY, Some(9), &mut out);
        assert_eq!(out.len(), 12);
        assert!(out.iter().all(|t| t.1 == Some(9)));
        let out: Vec<Triangle> = out.into_iter().map(|t| t.0).collect();
        assert!((volume(&out) - 48.0).abs() < 1e-2, "{}", volume(&out));
    }

    #[test]
    fn a_mesh_says_for_each_triangle_what_it_is_made_of() {
        let vertices = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mut out = vec![];
        add(&Shape::TriMesh { vertices, triangles: vec![[0, 1, 2], [0, 1, 7], [0, 2, 1]], materials: vec![9, 4, 5] }, &Iso::IDENTITY, Some(1), &mut out);
        assert_eq!(out.iter().map(|t| t.1).collect::<Vec<_>>(), [Some(9), Some(5)]);
    }

    #[test]
    fn points_inside_a_hull_do_not_matter() {
        let mut p: Vec<[f32; 3]> = (0..8).map(|i| [(i & 1) as f32 * 10.0, (i >> 1 & 1) as f32 * 10.0, (i >> 2) as f32 * 10.0]).collect();
        p.extend([[5.0; 3], [5.0, 5.0, 0.0], [5.0, 0.0, 0.0]]);
        assert!((volume(&hull(&p)) - 1000.0).abs() < 1.0);
    }

    #[test]
    fn an_unseen_wall_is_solid_even_without_thickness() {
        assert!((volume(&unseen([239.0, -1.0, 153.0], false)) - 8.0 * 239.0 * 153.0).abs() < 300.0);
        let flat = unseen([239.0, 0.0, 153.0], false);
        assert_eq!(flat.len(), 4, "two triangles for each side");
        assert!(flat.iter().flatten().all(|p| p[1] == 0.0 && p[0].abs() == 239.0 && p[2].abs() == 153.0));
        assert_eq!(unseen([10.0, 0.0, 0.0], true).len(), 20);
    }

    #[test]
    fn a_ball_has_twenty_faces() {
        assert_eq!(hull(&ball([3.0, 4.0, 5.0], 10.0)).len(), 20);
    }
}
