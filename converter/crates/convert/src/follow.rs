//! The console lights corners and nothing between them. Where a lamp shines on the middle of a wall, or the light falls off faster than a straight line
//! from corner to corner, the triangles there are cut, on both sides of an edge alike, so that nothing opens between them.

use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// How unlike the light in the middle of an edge may be to what its two ends make of it, where 1 is the picture as it is; before a dark room is brightened.
const BEND: f32 = 0.06;
/// An edge this short is not cut, in units.
const SHORT: f32 = 96.0;
/// An edge is cut in two so many times at most.
const ROUNDS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// What the model itself is coloured with there.
    pub color: [f32; 3],
}

/// What is lit in one way: a part of a thing where it stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lit {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[u32; 3]>,
}

type Edge = [[i32; 3]; 2];

/// The same for whatever has an edge there, as in `seams`.
fn edge(a: &Corner, b: &Corner) -> Edge {
    let mut of = [a, b].map(|c| c.position.map(|v| (v * 8.0).round() as i32));
    of.sort_unstable();
    of
}

fn amid<const N: usize>(of: [&Corner; N]) -> Corner {
    let mean = |v: &dyn Fn(&Corner) -> f32| of.iter().map(|c| v(c)).sum::<f32>() / N as f32;
    let normal: [f32; 3] = std::array::from_fn(|i| mean(&|c| c.normal[i]));
    let long = normal.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    Corner { position: std::array::from_fn(|i| mean(&|c| c.position[i])), normal: normal.map(|v| v / long), uv: std::array::from_fn(|i| mean(&|c| c.uv[i])), color: std::array::from_fn(|i| mean(&|c| c.color[i])) }
}

fn apart(a: &Corner, b: &Corner) -> f32 {
    (0..3).map(|i| (a.position[i] - b.position[i]).powi(2)).sum::<f32>().sqrt()
}

/// Law 1.15: cuts what `light` makes necessary; it gives the colour of a corner of the part of that number. Says how many triangles came.
pub fn follow(parts: &mut [Lit], light: impl Fn(usize, &Corner) -> [f32; 3] + Sync) -> usize {
    let count = |parts: &[Lit]| parts.iter().map(|p| p.triangles.len()).sum::<usize>();
    let before = count(parts);
    for _ in 0..ROUNDS {
        let edges: HashSet<Edge> = parts.par_iter().enumerate().flat_map_iter(|(n, p)| wanted(p, |c| light(n, c))).collect();
        if edges.is_empty() {
            break;
        }
        parts.par_iter_mut().for_each(|p| cut(p, &edges));
    }
    count(parts) - before
}

/// The edges along which the light bends, and for a triangle that has none but another light in its middle, its longest.
fn wanted(p: &Lit, light: impl Fn(&Corner) -> [f32; 3]) -> Vec<Edge> {
    let lit: Vec<[f32; 3]> = p.corners.iter().map(&light).collect();
    let bends = |of: &[usize], there: &Corner| {
        let here = light(there);
        (0..3).any(|k| (here[k] - of.iter().map(|&i| lit[i][k]).sum::<f32>() / of.len() as f32).abs() > BEND)
    };
    let mut found = vec![];
    for t in &p.triangles {
        let t = t.map(|i| i as usize);
        let sides = [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].map(|s| (apart(&p.corners[s[0]], &p.corners[s[1]]), s));
        let of = |s: [usize; 2]| [&p.corners[s[0]], &p.corners[s[1]]];
        let before = found.len();
        found.extend(sides.iter().filter(|(long, s)| *long > SHORT && bends(s, &amid(of(*s)))).map(|(_, s)| edge(of(*s)[0], of(*s)[1])));
        let longest = sides.iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("three sides");
        if found.len() == before && longest.0 > SHORT && bends(&t, &amid(t.map(|i| &p.corners[i]))) {
            found.push(edge(of(longest.1)[0], of(longest.1)[1]));
        }
    }
    found
}

fn cut(p: &mut Lit, edges: &HashSet<Edge>) {
    let Lit { corners, triangles } = p;
    let mut made: HashMap<[u32; 2], u32> = HashMap::new();
    let mut middle = |a: u32, b: u32| {
        let [x, y] = [a, b].map(|i| corners[i as usize]);
        if !edges.contains(&edge(&x, &y)) { return None }
        Some(*made.entry([a.min(b), a.max(b)]).or_insert_with(|| { corners.push(amid([&x, &y])); corners.len() as u32 - 1 }))
    };
    *triangles = triangles.iter().flat_map(|&[a, b, c]| {
        // Turned until the first side is cut, and of two the one before the last is.
        let of = [middle(a, b), middle(b, c), middle(c, a)];
        let turn = (0..3).find(|&k| of[k].is_some() && (of[(k + 2) % 3].is_none() || of[(k + 1) % 3].is_some())).unwrap_or(0);
        let [a, b, c] = [0, 1, 2].map(|k| [a, b, c][(k + turn) % 3]);
        match [0, 1, 2].map(|k| of[(k + turn) % 3]) {
            [Some(ab), Some(bc), Some(ca)] => vec![[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]],
            [Some(ab), Some(bc), None] => vec![[ab, b, bc], [a, ab, bc], [a, bc, c]],
            [Some(ab), None, _] => vec![[a, ab, c], [ab, b, c]],
            _ => vec![[a, b, c]],
        }
    }).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall of two triangles that is seen from where y is smaller, `wide` and `high`, its corner at `x`.
    fn wall(x: f32, wide: f32, high: f32) -> Lit {
        let corner = |u: f32, v: f32| Corner { position: [x + u * wide, 0.0, v * high], normal: [0.0, -1.0, 0.0], uv: [u, v], color: [1.0; 3] };
        Lit { corners: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], triangles: vec![[0, 1, 2], [0, 2, 3]] }
    }

    /// A lamp as `Light::at` has them.
    fn lamp(at: [f32; 3], radius: f32) -> impl Fn(&Corner) -> [f32; 3] + Sync {
        move |c| {
            let d: [f32; 3] = std::array::from_fn(|i| at[i] - c.position[i]);
            let far = d.iter().map(|v| v * v).sum::<f32>().sqrt();
            let falls = (0..3).map(|i| d[i] * c.normal[i]).sum::<f32>() / far.max(1e-3);
            [if far >= radius { 0.1 } else { 0.1 + falls.max(0.0) * (1.0 - (far / radius).powi(2)) }; 3]
        }
    }

    /// How far the light that the corners make is from what falls there, at the worst of many points of a wall.
    fn off(p: &Lit, light: impl Fn(&Corner) -> [f32; 3]) -> f32 {
        let steps = 12;
        p.triangles.iter().flat_map(|t| (0..=steps).flat_map(move |i| (0..=steps - i).map(move |k| (t, [i, k, steps - i - k].map(|v| v as f32 / steps as f32))))).map(|(t, w)| {
            let of = t.map(|i| p.corners[i as usize]);
            let mut here = of[0];
            here.position = std::array::from_fn(|i| (0..3).map(|k| of[k].position[i] * w[k]).sum());
            ((0..3).map(|k| light(&of[k])[0] * w[k]).sum::<f32>() - light(&here)[0]).abs()
        }).fold(0.0, f32::max)
    }

    fn area(p: &Lit) -> f32 {
        p.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|i| p.corners[i as usize].position);
            // Seen from where y is smaller: turned the other way it would count against the rest.
            ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])) / 2.0
        }).sum()
    }

    /// Law 1.15.
    #[test]
    fn a_lamp_before_the_middle_of_a_wall_lights_its_middle() {
        let light = lamp([300.0, -120.0, 150.0], 400.0);
        let mut walls = [wall(0.0, 600.0, 300.0)];
        let before = off(&walls[0], &light);
        let more = follow(&mut walls, |_, c| light(c));
        let after = off(&walls[0], &light);
        assert!(before > 0.5 && after < 0.2, "{before} {after} with {more} more");
        assert!(more > 4 && more < 120, "{more}");
        assert!((area(&walls[0]) - 180_000.0).abs() < 10.0, "{}", area(&walls[0]));
        for c in &walls[0].corners { assert!((c.uv[0] * 600.0 - c.position[0]).abs() < 0.01 && c.color == [1.0; 3] && c.normal == [0.0, -1.0, 0.0], "{c:?}") }
    }

    /// Only the left one of two walls is lit by the lamp, and their edge is cut in both.
    #[test]
    fn what_is_cut_is_cut_on_both_sides() {
        let light = lamp([380.0, -60.0, 150.0], 250.0);
        let mut walls = [wall(0.0, 400.0, 300.0), wall(400.0, 400.0, 300.0)];
        follow(&mut walls, |n, c| if n == 0 { light(c) } else { [0.1; 3] });
        let [left, right] = walls.map(|p| { let mut z: Vec<i32> = p.corners.iter().filter(|c| c.position[0] == 400.0).map(|c| c.position[2] as i32).collect(); z.sort_unstable(); z.dedup(); z });
        assert!(left.len() > 2, "{left:?}");
        assert_eq!(left, right);
    }

    #[test]
    fn even_light_cuts_nothing() {
        let was = [wall(0.0, 900.0, 300.0), wall(900.0, 900.0, 300.0)];
        let mut walls = was.clone();
        // As the sun, and light that grows evenly.
        assert_eq!(follow(&mut walls, |_, c| [0.7, c.position[0] * 0.001, 0.2 + c.position[2] * 0.002]), 0);
        assert_eq!(walls, was);
    }
}
