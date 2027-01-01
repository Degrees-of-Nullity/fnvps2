//! Hoods, scarves, masks and caps lie close to a face, and `wrap` makes them anew in cells and with few triangles: one of those soon lies over an eye,
//! or skin comes through a hood. Here the game's own head says where its face is bare and where not, and what was made is held against that.

use crate::maths::{cross, length, sub, V3};
use crate::reduce::{Body, Group};

/// What is worn so far over the skin covers it, in units.
const OVER: f32 = 6.0;
/// So near to a rim the skin is not told to be bare: what is worn needs an edge.
const RIM: f32 = 1.0;
/// The head is looked at from ahead and from both sides, so far round.
const ROUND: [f32; 3] = [0.0, std::f32::consts::FRAC_PI_4, -std::f32::consts::FRAC_PI_4];
/// Dots of a view: how large one is, in units, and how many there are across and up.
const DOT: f32 = 0.25;
const SIDE: usize = 96;
/// Skin that is covered was moved so far down, and more: what is worn may be as deep.
const SUNK: f32 = 0.6;

/// One triangle of the game's skin of a head: its corners, where it faces, and whether something worn lies over it or ends there.
struct Place { corners: [V3; 3], middle: V3, out: V3, covered: bool, near_rim: bool }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dot { Nothing, Bare(f32), Eye(f32), Covered(f32) }

/// The game's head: skin and what is worn on it.
pub struct Face { places: Vec<Place>, from: V3, views: Vec<Vec<Dot>> }

impl Face {
    /// `skin`: triangles of a head. `worn`: what is on it, `clear` where its picture shows nothing. `all`: that and the clothes, which may lie over it too.
    pub fn new(body: &Body, skin: &[usize], worn: &[usize], all: &[usize], clear: &dyn Fn(usize, [f32; 3]) -> bool) -> Option<Face> {
        if skin.is_empty() || worn.is_empty() { return None }
        let corners = |i: usize| body.triangles[i].map(|v| body.vertices[v as usize].position);
        let on: Vec<(usize, [V3; 3])> = worn.iter().map(|&i| (i, corners(i))).collect();
        let mut places: Vec<Place> = skin.iter().map(|&i| {
            let p = corners(i);
            let v = body.triangles[i].map(|v| body.vertices[v as usize].normal);
            let out = unit(std::array::from_fn(|k| v[0][k] + v[1][k] + v[2][k]));
            let middle: V3 = std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
            let covered = on.iter().any(|(t, w)| ray(middle, out, w).is_some_and(|(far, at)| far > -0.3 && far < OVER && !clear(*t, at)));
            Place { corners: p, middle, out, covered, near_rim: false }
        }).collect();
        let under: Vec<V3> = places.iter().filter(|p| p.covered).map(|p| p.middle).collect();
        for p in places.iter_mut().filter(|p| !p.covered) { p.near_rim = under.iter().any(|q| length(sub(*q, p.middle)) < RIM) }

        let (low, high) = skin.iter().flat_map(|&i| corners(i)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (std::array::from_fn(|k| l[k].min(p[k])), std::array::from_fn(|k| h[k].max(p[k]))));
        let from: V3 = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let of = |groups: &[Group]| -> Vec<(usize, [V3; 3])> { (0..body.triangles.len()).filter(|&i| groups.contains(&body.vertices[body.triangles[i][0] as usize].group)).map(|i| (i, corners(i))).collect() };
        let (skin, eyes, hair) = (skin.iter().map(|&i| (i, corners(i))).collect::<Vec<_>>(), of(&[Group::Eye, Group::Mouth]), of(&[Group::Hair]));
        let all: Vec<(usize, [V3; 3])> = all.iter().map(|&i| (i, corners(i))).collect();
        let views = ROUND.iter().map(|&round| {
            let [skin, eyes, hair] = [&skin, &eyes, &hair].map(|t| nearest(t, from, round, &|_, _| false));
            let on = nearest(&all, from, round, clear);
            (0..SIDE * SIDE).map(|i| {
                let (near, is_eye) = if eyes[i] > skin[i] { (eyes[i], true) } else { (skin[i], false) };
                // What the hair hides says nothing.
                if near == f32::MIN || (hair[i] > near && hair[i] > on[i]) { Dot::Nothing } else if on[i] > near { Dot::Covered(near) } else if is_eye { Dot::Eye(near) } else { Dot::Bare(near) }
            }).collect()
        }).collect();
        Some(Face { places, from, views })
    }

    /// Places in the skin that is seen from one of the sides, no farther than `step` from each other, and where it faces there.
    pub fn bare(&self, step: f32) -> Vec<(V3, V3)> {
        let seen = |p: V3| self.views.iter().zip(&ROUND).any(|(view, &round)| {
            let [x, y, near] = turned(sub(p, self.from), round);
            let (x, y) = (x as usize, y as usize);
            x < SIDE && y < SIDE && matches!(view[y * SIDE + x], Dot::Bare(at) if near > at - DOT * 2.0)
        });
        let mut out = vec![];
        for (p, n) in self.places.iter().filter(|p| !p.covered && !p.near_rim && seen(p.middle)).map(|p| (p.corners, p.out)) {
            let steps = ([sub(p[1], p[0]), sub(p[2], p[0]), sub(p[2], p[1])].map(length).into_iter().fold(0.0, f32::max) / step).ceil().max(1.0) as usize;
            for (a, b) in (0..=steps).flat_map(|a| (0..=steps - a).map(move |b| (a as f32 / steps as f32, b as f32 / steps as f32))) {
                out.push((std::array::from_fn(|k| p[0][k] + (p[1][k] - p[0][k]) * a + (p[2][k] - p[0][k]) * b), n));
            }
        }
        out
    }

    /// Three shares, each from where it is the most: of the bare skin what lies behind what was `made`, the same of eyes and mouth, and how much skin shows where the game has it covered.
    pub fn wrong(&self, made: &[&Body]) -> [f32; 3] {
        let cloth: Vec<(usize, [V3; 3])> = made.iter().flat_map(|b| b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group != Group::Cap).map(|t| (0, t.map(|i| b.vertices[i as usize].position)))).collect();
        let mut out = [0.0f32; 3];
        for (view, &round) in self.views.iter().zip(&ROUND) {
            let on = nearest(&cloth, self.from, round, &|_, _| false);
            let (mut n, mut all) = ([0usize; 3], [0usize; 2]);
            for (dot, &on) in view.iter().zip(&on) {
                match *dot {
                    Dot::Nothing => {}
                    Dot::Bare(at) => { all[0] += 1; n[0] += usize::from(on > at) }
                    Dot::Eye(at) => { all[1] += 1; n[1] += usize::from(on > at) }
                    Dot::Covered(at) => n[2] += usize::from(on < at - SUNK),
                }
            }
            let of = [all[0], all[1], all[0] + all[1]];
            for k in 0..3 { out[k] = out[k].max(n[k] as f32 / of[k].max(1) as f32) }
        }
        out
    }
}

/// Where in a view something is that lies at `d` from its middle: across, up, both in dots, and how near.
fn turned(d: V3, round: f32) -> V3 {
    let (s, c) = round.sin_cos();
    [(d[0] * c - d[1] * s) / DOT + SIDE as f32 / 2.0, d[2] / DOT + SIDE as f32 / 2.0, d[0] * s + d[1] * c]
}

/// Dot by dot how near the nearest of the triangles is, seen from `round` the head at `from`; a person looks along +y.
fn nearest(of: &[(usize, [V3; 3])], from: V3, round: f32, clear: &dyn Fn(usize, [f32; 3]) -> bool) -> Vec<f32> {
    let mut out = vec![f32::MIN; SIDE * SIDE];
    for (i, t) in of {
        let p = t.map(|p| turned(sub(p, from), round));
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-6 { continue }
        let span = |k: usize| { let v = p.map(|p| p[k]); (v[0].min(v[1]).min(v[2]).max(0.0) as usize, (v[0].max(v[1]).max(v[2]).max(0.0) as usize + 1).min(SIDE)) };
        let (across, up) = (span(0), span(1));
        for y in up.0..up.1 { for x in across.0..across.1 {
            let q = [x as f32 + 0.5, y as f32 + 0.5];
            let a = ((p[1][0] - q[0]) * (p[2][1] - q[1]) - (p[1][1] - q[1]) * (p[2][0] - q[0])) / area;
            let b = ((p[2][0] - q[0]) * (p[0][1] - q[1]) - (p[2][1] - q[1]) * (p[0][0] - q[0])) / area;
            let w = [a, b, 1.0 - a - b];
            if w.iter().any(|w| *w < 0.0) { continue }
            let near = p[0][2] * w[0] + p[1][2] * w[1] + p[2][2] * w[2];
            let to = &mut out[y * SIDE + x];
            if near > *to && !clear(*i, w) { *to = near }
        } }
    }
    out
}

/// How far along `way` from `p` the triangle is, if it is there, and the weights of its corners.
pub fn ray(p: V3, way: V3, t: &[V3; 3]) -> Option<(f32, [f32; 3])> {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, b, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let h = cross(way, b);
    let area = dot(a, h);
    if area.abs() < 1e-9 { return None }
    let q = cross(d, a);
    let (u, v) = (dot(d, h) / area, dot(way, q) / area);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| (dot(b, q) / area, [1.0 - u - v, u, v]))
}

fn unit(v: V3) -> V3 { let l = length(v).max(1e-6); v.map(|x| x / l) }

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reduce::Vertex;
    use gamedata::{Skeleton, Transform};

    const HEAD: V3 = [0.0, 0.0, 110.0];

    /// An egg with two eyes that looks along +y, a trunk below it, and a hood close around the egg and down to the trunk that leaves its face free.
    pub(crate) fn hooded() -> (Body, Skeleton) { dressed(false) }

    /// The same egg under a hat with a flat brim, all round and just above its eyes.
    pub(crate) fn hatted() -> (Body, Skeleton) { dressed(true) }

    /// The same with goggles before both eyes, `up` higher than they are, and their strap from the one end round the back of the head to the other; and the picture that hat and goggles
    /// share: its left half is the cloth, its right half a red frame that is open at both eyes.
    pub(crate) fn goggled(up: f32) -> (Body, Skeleton, room::Image) {
        let (mut b, skeleton) = dressed(true);
        b.vertices.iter_mut().for_each(|v| v.uv = [0.25, 0.5]);
        let mut put = |middle: f32, round: f32, across: u32, off: f32, low: f32, high: f32, uv: &dyn Fn(f32, f32) -> [f32; 2]| {
            let first = b.vertices.len() as u32;
            for (r, c) in (0..2u32).flat_map(|r| (0..=across).map(move |c| (r, c))) {
                let (u, a) = (c as f32 / across as f32, middle + (c as f32 / across as f32 - 0.5) * round);
                let z = if r == 0 { low } else { high };
                let wide = (1.0 - ((z - HEAD[2]) / 9.0f32).powi(2)).sqrt();
                let position = [a.sin() * (6.0 * wide + off), a.cos() * (7.0 * wide + off), z + up];
                b.vertices.push(Vertex { position, drawn: position, normal: [a.sin(), a.cos(), 0.0], uv: uv(u, r as f32), holds: vec![(0, 1.0, position)], group: Group::Rest, ..b.vertices[0].clone() });
            }
            for c in (0..across).map(|c| first + c) { for t in [[c, c + across + 1, c + 1], [c + 1, c + across + 1, c + across + 2]] { b.triangles.push(t); b.tri_tags.push(2) } }
        };
        put(0.0, 1.5, 24, 1.0, 109.6, 112.9, &|u, v| [0.5 + 0.499 * u, 0.999 * v]);
        put(std::f32::consts::PI, 4.9, 40, 0.5, 110.9, 111.7, &|_, _| [0.75, 0.5]);
        // The frame is in the middle, at both ends, and a little above and below.
        let picture = room::Image::from_fn(64, 32, |x, y| match x as i32 - 32 { ..0 => [90, 90, 120, 255], x => [200, 20, 20, if (3..29).contains(&x) && !(14..18).contains(&x) && (5..27).contains(&y) { 0 } else { 255 }] });
        (b, skeleton, picture)
    }

    /// The same without a hat, with glasses of thin wire: a rim round each eye, a bar over the nose, and arms that go up on the way to the ears.
    pub(crate) fn spectacles() -> (Body, Skeleton) {
        let (mut b, skeleton) = dressed(true);
        let worn: Vec<bool> = (0..b.triangles.len()).map(|t| b.tri_tags[t] == 2 && b.vertices[b.triangles[t][0] as usize].group == Group::Rest).collect();
        let (mut a, mut c) = (worn.iter(), worn.iter());
        b.triangles.retain(|_| !*a.next().unwrap());
        b.tri_tags.retain(|_| !*c.next().unwrap());
        // A line of points as (how far round, how high), as a ribbon `thin` high and wide.
        let mut wire = |line: &[(f32, f32)], inner: &[(f32, f32)]| {
            let first = b.vertices.len() as u32;
            for (a, z) in line.iter().chain(inner) {
                let wide = (1.0 - ((z - HEAD[2]) / 9.0f32).powi(2)).sqrt();
                let position = [a.sin() * (6.0 * wide + 1.0), a.cos() * (7.0 * wide + 1.0), *z];
                b.vertices.push(Vertex { position, drawn: position, normal: [a.sin(), a.cos(), 0.0], holds: vec![(0, 1.0, position)], group: Group::Rest, ..b.vertices[0].clone() });
            }
            let n = line.len() as u32;
            for c in 0..n - 1 { for t in [[first + c, first + c + n, first + c + 1], [first + c + 1, first + c + n, first + c + n + 1]] { b.triangles.push(t); b.tri_tags.push(2) } }
        };
        let ring = |to: f32, by: f32| (0..=16).map(|k| k as f32 * std::f32::consts::TAU / 16.0).map(|t| (to + (0.32 + by * 0.14) * t.cos(), 111.2 + (1.4 + by) * t.sin())).collect::<Vec<_>>();
        for to in [-0.42, 0.42] { wire(&ring(to, 0.0), &ring(to, -0.12)) }
        wire(&[(-0.09, 111.9), (0.09, 111.9)], &[(-0.09, 111.78), (0.09, 111.78)]);
        for to in [-1.0f32, 1.0] { let arm = |up: f32| (0..=8).map(|k| k as f32 / 8.0).map(|t| (to * (0.76 + 1.2 * t), 112.0 + t + up)).collect::<Vec<_>>(); wire(&arm(0.0), &arm(-0.12)) }
        (b, skeleton)
    }

    fn dressed(hat: bool) -> (Body, Skeleton) {
        let mut b = Body::default();
        let mut sheet = |group: Group, tag: u32, across: usize, up: usize, at: &dyn Fn(f32, f32) -> (V3, V3), is: &dyn Fn(V3) -> bool| {
            let first = b.vertices.len() as u32;
            for (r, c) in (0..=up).flat_map(|r| (0..=across).map(move |c| (r, c))) {
                let (position, normal) = at(c as f32 / across as f32, r as f32 / up as f32);
                b.vertices.push(Vertex { position, drawn: position, normal, uv: [0.5; 2], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, position)], group, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            for (r, c) in (0..up).flat_map(|r| (0..across).map(move |c| (r, c))) {
                let c = first + (r * (across + 1) + c) as u32;
                let row = across as u32 + 1;
                for t in [[c, c + 1, c + row], [c + 1, c + row + 1, c + row]] {
                    let p = t.map(|i| b.vertices[i as usize].position);
                    if is(std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0)) { b.triangles.push(t); b.tri_tags.push(tag) }
                }
            }
        };
        let egg = |u: f32, v: f32| {
            let (a, h) = (u * std::f32::consts::TAU, (v - 0.5) * std::f32::consts::PI);
            let n = [a.cos() * h.cos(), a.sin() * h.cos(), h.sin()];
            (std::array::from_fn(|k| HEAD[k] + n[k] * [6.0, 7.0, 9.0][k]), n)
        };
        let tube = |wide: f32, low: f32, high: f32| move |u: f32, v: f32| {
            let a = u * std::f32::consts::TAU;
            let n = [a.cos(), a.sin(), 0.0];
            ([n[0] * wide, n[1] * wide, low + v * (high - low)], n)
        };
        sheet(Group::Face, 2, 40, 24, &egg, &|_| true);
        for x in [-2.5, 2.5] { sheet(Group::Eye, 2, 1, 1, &|u, v| ([x + 1.6 * u - 0.8, 7.2, 111.0 + v], [0.0, 1.0, 0.0]), &|_| true) }
        // The face is free where it looks ahead; above it goggles stand out, and below the chin the hood goes on all round, as a scarf.
        let hood = |u: f32, v: f32| {
            let (a, z) = (u * std::f32::consts::TAU, 92.0 + v * 27.7);
            let wide = (1.0 - ((z - 110.0) / 9.7f32).powi(2)).max(0.0).sqrt().max(if z < 103.0 || (115.0..118.0).contains(&z) { 1.15 } else { 0.0 });
            ([6.7 * wide * a.cos(), 7.7 * wide * a.sin(), z], [a.cos(), a.sin(), 0.0])
        };
        // From the crown down the outside of the hat, out along the brim, and back below it.
        let brim = |u: f32, v: f32| {
            let a = u * std::f32::consts::TAU;
            const WAY: [[f32; 2]; 5] = [[0.1, 121.0], [6.6, 119.5], [7.4, 114.4], [13.0, 113.4], [7.0, 113.0]];
            let (k, f) = (((v * 4.0) as usize).min(3), v * 4.0 - ((v * 4.0) as usize).min(3) as f32);
            let [wide, z]: [f32; 2] = std::array::from_fn(|i| WAY[k][i] + (WAY[k + 1][i] - WAY[k][i]) * f);
            let up = [0.4, 0.8, 0.9, -1.0][k];
            ([wide * a.cos(), wide * 1.1 * a.sin(), z], [a.cos() * (1.0 - f32::abs(up)), a.sin() * (1.0 - f32::abs(up)), up])
        };
        if hat { sheet(Group::Rest, 2, 40, 32, &brim, &|_| true) } else { sheet(Group::Rest, 2, 40, 40, &hood, &|p| p[1] < 3.0 || p[2] < 102.0 || p[2] > 115.0) }
        sheet(Group::Rest, 0, 40, 16, &tube(10.0, 60.0, 92.0), &|_| true);
        (b, Skeleton { names: vec!["Bip01".into()], parents: vec![None], locals: vec![Transform::IDENTITY], bind: vec![Transform::IDENTITY] })
    }

    pub(crate) fn of(b: &Body, group: Group) -> Vec<usize> { (0..b.triangles.len()).filter(|&t| b.vertices[b.triangles[t][0] as usize].group == group).collect() }

    fn part(b: &Body, group: Group) -> Body { Body { vertices: b.vertices.clone(), triangles: of(b, group).into_iter().map(|t| b.triangles[t]).collect(), ..Default::default() } }

    /// 55.16. What the game has worn is right against itself; something before an eye is told, and so is a hood that is not there.
    #[test]
    fn what_lies_over_a_face_is_told_and_what_should_but_does_not() {
        let (b, _) = hooded();
        let worn = of(&b, Group::Rest);
        let face = Face::new(&b, &of(&b, Group::Face), &worn, &worn, &|_, _| false).unwrap();
        let own = part(&b, Group::Rest);
        assert_eq!(face.wrong(&[&own]), [0.0; 3]);
        assert!(face.wrong(&[])[2] > 0.2, "{:?}", face.wrong(&[]));
        // One triangle before the right eye, as when two corners of a rim became one.
        let mut flap = own.clone();
        let first = flap.vertices.len() as u32;
        for p in [[1.0, 8.0, 110.5], [4.5, 8.0, 110.5], [2.5, 8.0, 114.0]] { flap.vertices.push(Vertex { position: p, ..own.vertices[0].clone() }) }
        flap.triangles.push([first, first + 1, first + 2]);
        let told = face.wrong(&[&flap]);
        assert!(told[1] > 0.3 && told[0] > 0.0 && told[2] == 0.0, "{told:?}");
        // The same behind the head covers nothing.
        for v in &mut flap.vertices[first as usize..] { v.position[1] = -3.0 }
        assert_eq!(face.wrong(&[&flap]), [0.0; 3]);
    }

    /// 55.17. Bare is what nothing lies over, no place of it is left out, and at the rim it is not said.
    #[test]
    fn bare_places_are_close_together_and_not_at_the_rim() {
        let (b, _) = hooded();
        let worn = of(&b, Group::Rest);
        let face = Face::new(&b, &of(&b, Group::Face), &worn, &worn, &|_, _| false).unwrap();
        let bare = face.bare(0.5);
        let under = bare.iter().find(|(p, n)| p[1] < 2.0 && p[2] > 103.0 || (length(*n) - 1.0).abs() > 1e-3);
        assert!(under.is_none(), "none under the hood: {under:?}");
        for (x, z) in [(0.0, 110.0), (2.0, 113.0), (-3.0, 108.0), (0.4, 105.0)] {
            let y = 7.0 * (1.0f32 - (x / 6.0f32).powi(2) - ((z - 110.0) / 9.0f32).powi(2)).sqrt();
            assert!(bare.iter().any(|(p, _)| length(sub(*p, [x, y, z])) < 0.5), "a hole at {x} {z}");
        }
        assert!(Face::new(&b, &of(&b, Group::Face), &[], &worn, &|_, _| false).is_none(), "who wears nothing has no such face");
    }
}
