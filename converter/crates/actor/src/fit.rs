//! How near what is made of a body is to the game's model, for each part of it, as it stands.

use crate::maths::V3;
use crate::reduce::{to_triangle, Body, Group, Vertex};
use crate::shape::at;
use gamedata::Transform;
use std::collections::HashMap;

/// Everything that the game draws, the same without the skin that cloth hides, and what is made of it.
pub struct Models {
    pub full: Body,
    pub dressed: Body,
    pub made: Body,
    pub still: Vec<Transform>,
    /// The names of all bones.
    pub bones: Vec<String>,
    /// Where the bones are while nothing moves.
    pub bind: Vec<Transform>,
}

#[derive(Debug, Clone)]
pub struct Fit {
    pub part: &'static str,
    pub triangles: usize,
    /// How many the game has.
    pub of: usize,
    /// The farthest that the game's surface is from ours, and ours from the game's, in units.
    pub lost: f32,
    pub grown: f32,
    /// Edges with one side only, far from any that the game's has.
    pub holes: usize,
}

impl std::fmt::Display for Fit {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:<6} {:>4} triangles of {:>4}, {:.2} lost, {:.2} grown, {} holes", self.part, self.triangles, self.of, self.lost, self.grown, self.holes)
    }
}

/// Hair is told by its group, the others by a word in the name of their bone.
const PARTS: [(&str, &[&str]); 7] = [("hair", &[]), ("feet", &["Foot", "Toe"]), ("legs", &["Thigh", "Calf"]), ("hands", &["Hand", "Finger", "Thumb"]), ("head", &["Head"]), ("arms", &["Arm", "Clavicle", "Fore"]), ("trunk", &[""])];
const HEAD: usize = 4;
/// An edge is where one of the game's is when it is so near, in units: across the round end of a sleeve ours go straight.
const NEAR: f32 = 2.0;

type Key = [u32; 3];
fn key(p: V3) -> Key {
    p.map(|x| (x + 0.0).to_bits())
}

/// The edges with a triangle on one side only; what lies at one place is one point.
fn open(b: &Body) -> Vec<(Key, [u32; 2])> {
    let mut sides: HashMap<[Key; 2], (usize, [u32; 2])> = HashMap::new();
    for (t, k) in b.triangles.iter().flat_map(|t| (0..3).map(move |k| (t, k))) {
        let e = [t[k], t[(k + 1) % 3]];
        let mut ends = e.map(|i| key(b.vertices[i as usize].position));
        ends.sort_unstable();
        sides.entry(ends).or_insert((0, e)).0 += 1;
    }
    let mut out: Vec<_> = sides.into_iter().filter(|(ends, s)| s.0 == 1 && ends[0] != ends[1]).map(|(ends, s)| (ends[0], s.1)).collect();
    out.sort_unstable();
    out
}

/// Drops hidden internal severing caps (`Group::Cap`) so `format/actor.md` measures the intact visible body.
fn without_caps(b: &Body) -> Body {
    let (triangles, tri_tags) = if !b.tri_tags.is_empty() && b.tri_tags.len() == b.triangles.len() {
        b.triangles
            .iter()
            .zip(&b.tri_tags)
            .filter(|(_, &tag)| tag & (8 | 16) == 0)
            .map(|(&t, &tag)| (t, tag))
            .unzip()
    } else {
        let tris = b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group != Group::Cap).copied().collect();
        (tris, vec![])
    };
    Body { vertices: b.vertices.clone(), triangles, tri_tags }
}

/// The part that the bone is of which holds most of a point.
fn by_bone(v: &Vertex, bones: &[String]) -> usize {
    let bone = v.holds.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or("", |h| &bones[h.0]);
    PARTS.iter().position(|p| p.1.iter().any(|n| bone.contains(n))).unwrap_or(PARTS.len() - 1)
}

/// Of which part a point is. A drawn net has points where the game has none, and all of it is face; so has a closed skin, and there its own bone tells.
fn part_of(v: &Vertex, known: &HashMap<Key, usize>, bones: &[String]) -> usize {
    match v.group {
        Group::Hair => 0,
        Group::Face | Group::Eye | Group::Mouth => HEAD,
        _ => known.get(&key(v.position)).copied().unwrap_or_else(|| by_bone(v, bones)),
    }
}

/// By the bone that holds most of a point; those of `made` are among the game's, before bones were given up.
pub fn fits(m: &Models) -> Vec<Fit> {
    let (full, dressed, made) = (without_caps(&m.full), without_caps(&m.dressed), without_caps(&m.made));
    let mut part: HashMap<Key, usize> = HashMap::new();
    for v in &full.vertices { part.entry(key(v.position)).or_insert_with(|| by_bone(v, &m.bones)); }
    let of = |b: &Body, i: u32| part_of(&b.vertices[i as usize], &part, &m.bones);
    let places = |b: &Body| -> Vec<V3> { b.vertices.iter().map(|v| at(&v.holds, &m.still)).collect() };
    let surface = |b: &Body| -> Vec<[V3; 3]> { let p = places(b); b.triangles.iter().map(|t| t.map(|i| p[i as usize])).collect() };
    let far = |p: V3, to: &[[V3; 3]]| to.iter().map(|t| to_triangle(p, t)).fold(f32::MAX, f32::min).sqrt();
    let count = |b: &Body| { let mut n = [0; PARTS.len()]; b.triangles.iter().for_each(|t| n[of(b, t[0])] += 1); n };
    // What cloth hides is lost on purpose.
    let farthest = |from: &Body, to: &Body| {
        let (points, target, mut most) = (places(from), surface(to), [0.0f32; PARTS.len()]);
        for t in &from.triangles {
            let p = t.map(|i| points[i as usize]);
            let middle = std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
            let n = of(from, t[0]);
            most[n] = p.into_iter().chain([middle]).map(|p| far(p, &target)).fold(most[n], f32::max);
        }
        most
    };
    let (lost, grown) = (farthest(&dressed, &made), farthest(&made, &full));
    let edges = |b: &Body| -> Vec<[V3; 3]> { let p = places(b); open(b).iter().map(|(_, e)| [p[e[0] as usize], p[e[1] as usize], p[e[1] as usize]]).collect() };
    let there = edges(&dressed);
    let p = places(&made);
    let mut holes = [0; PARTS.len()];
    for (_, e) in open(&made) {
        let middle = std::array::from_fn(|k| (p[e[0] as usize][k] + p[e[1] as usize][k]) / 2.0);
        holes[of(&made, e[0])] += usize::from(far(middle, &there) > NEAR);
    }
    let (made, game) = (count(&made), count(&full));
    (0..PARTS.len()).map(|i| Fit { part: PARTS[i].0, triangles: made[i], of: game[i], lost: lost[i], grown: grown[i], holes: holes[i] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The points of a net were once counted to the trunk, and a face of 406 triangles was one of 240.
    #[test]
    fn a_drawn_face_is_head_wherever_its_points_are() {
        let v = |group: Group, at: V3| Vertex { position: at, drawn: at, normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, at)], group, keep: false, shift: [[0.0; 3]; 2], other: None };
        let (there, elsewhere) = ([1.0, 2.0, 3.0], [9.0, 9.0, 9.0]);
        let known = HashMap::from([(key(there), 2)]);
        let parts = [Group::Hair, Group::Face, Group::Eye, Group::Mouth, Group::Rest].map(|g| [there, elsewhere].map(|at| PARTS[part_of(&v(g, at), &known, &["Bip01 Spine".into()])].0));
        assert_eq!(parts, [["hair"; 2], ["head"; 2], ["head"; 2], ["head"; 2], ["legs", "trunk"]]);
    }

    #[test]
    fn without_caps_uses_tri_tags_even_when_cap_vertex_is_first() {
        let make_v = |p: V3, group: Group| Vertex {
            position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3],
            texture: 0, holds: vec![(0, 1.0, p)], group, keep: group == Group::Cap, shift: [[0.0; 3]; 2], other: None,
        };
        let b = Body {
            vertices: vec![
                make_v([0.0, 0.0, 0.0], Group::Cap),
                make_v([1.0, 0.0, 0.0], Group::Rest),
                make_v([0.0, 1.0, 0.0], Group::Rest),
                make_v([2.0, 0.0, 0.0], Group::Rest),
            ],
            // Both triangles start with vertex 0 (Group::Cap): triangle 0 is body (tag=3), triangle 1 is torso cap (tag=3|8).
            triangles: vec![[0, 1, 2], [0, 1, 3]],
            tri_tags: vec![3, 3 | (1 << 3)],
        };
        let stripped = without_caps(&b);
        assert_eq!(stripped.triangles, vec![[0, 1, 2]], "must keep body tri and drop cap tri using tri_tags");
        assert_eq!(stripped.tri_tags, vec![3]);
    }
}
