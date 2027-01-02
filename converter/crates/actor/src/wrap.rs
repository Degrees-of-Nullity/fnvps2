//! One closed skin around everything that somebody wears. The game's people are thin layers over each other, and with the triangles that a
//! console can draw each falls to pieces. Here the outermost surface is found in a grid of cells, reduced as one thing, and what lay on it is
//! painted into its picture. Arms and legs are of one piece with the trunk, so nothing opens at a joint; only then it is settled which
//! triangle comes off with what (`tri_tags`), and both sides of each cut get an end that is drawn when something has come off.

use crate::maths::{cross, dot, length, sub, V3};
use crate::reduce::{Body, Group, Vertex};
use crate::shape::{at, Holds};
use crate::glasses;
use crate::worn::Face;
use gamedata::{Skeleton, Transform};
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use room::sheet::Piece;
use room::Image;
use std::collections::HashMap;

/// Sides of a cell, in units.
const CELL: f32 = 0.75;
/// Gaps up to twice this are closed, in cells: between fingers, straps and cloth, under a hem.
const CLOSE: f32 = 1.8;
/// What is thinner than twice this is no body: flaps, hems and belts that stand off. In cells.
const OPEN: f32 = 1.2;
/// A hat's cells were made thicker by about this, in units, and a little stays: the head is not to come through.
const THICKER: f32 = 0.4;
/// Minimum triangle budget reserved when simplifying headgear separately, capped at budget / 3.
const HAT_MIN_TRIS: usize = 64;
/// As many over glasses: with fewer its brim hangs down before them on one side.
const HAT_WITH_GLASSES: usize = 80;
/// So many times more of the sheet than their size glasses get: frame and glass are to be told apart.
const GLASSES: f32 = 14.0;
/// Triangles that a body has fewer for the points of glasses.
const POINTS: usize = 4;
/// So much narrower the skin is where it goes into a neck, in units.
const INTO_NECK: f32 = 1.0;
/// How far the trunk and what is worn on a head reach into each other, in cells.
const OVER: usize = 3;
/// Parts that can come off: `ActorBatch::zero`. The skin of a head is not made here.
const PARTS: usize = 7;
const HEAD_PART: u8 = 2;
/// What the points of a skin that is made of a hat have as their texture until they are painted; the others have 0.
const HAT: usize = 1;
/// From so far under bare skin to so far before it nothing is left of what is worn on a head, in units.
const BARE: (f32, f32) = (-2.0, 5.0);
/// So much of the bare face and of the eyes may be covered, and so much covered skin may show, before a hood or a hat gets more triangles. And how much each of them counts.
const WRONG: [(f32, f32); 3] = [(0.01, 2.0), (0.01, 1.0), (0.02, 1.0)];
/// What was cut free is taken if at most so much is left of what was wrong before.
const CUT: f32 = 0.7;
/// What stands out from a head so far on both sides has a brim, in units.
const BRIM: f32 = 3.5;
/// How many times the triangles a hood and a hat have elsewhere are tried.
const MORE: [f32; 7] = [1.0, 1.1, 1.2, 1.35, 1.5, 1.75, 2.0];
const CAPS: u32 = 8 | 16;
/// Texels a unit in the pictures that are painted, before they are made smaller for the sheet; and the most on a side.
const TEXELS: f32 = 2.5;
const LONGEST: f32 = 256.0;
/// The same for what is worn on a head: one stands before it and talks to it.
const WORN_TEXELS: f32 = 8.0;
/// From where what is worn on a head is laid out flat: the way out of its picture, the way to the right in it, and how much more or less than its
/// surface it counts when the texels are shared out. Ahead, left, right, behind, from above, from below.
const SIX: [(V3, V3, f32); 6] = [([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 8.0), ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], 2.5), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2.5), ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], 1.2), ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 1.0), ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.5)];
/// What stands aslant to two of them is rather on the picture from ahead.
const AHEAD: f32 = 1.5;
/// What lies so far under something else in a picture has one of its own, in units.
const UNDER: f32 = 0.5;
/// So much less than what is over it that counts.
const UNDER_SHARE: f32 = 0.4;
/// From so far outside one looks for what lies on the skin, and so far in, in units.
const LOOK: f32 = 3.0;
/// Farther in than this it is not on the skin any more.
const DEEP: f32 = 1.2;
/// What is worn on a head has a colour only from what lies so near, in units.
const NEAR: f32 = 1.5;
/// Flesh, where a part closes inside its neighbour.
const MEAT: [u8; 4] = [90, 30, 26, 255];
/// Where a skin ends, cloth so near, in units, is what one sees, and the rest is flesh: of a trunk at the neck, and of what is worn on a head.
const RIM: [f32; 2] = [2.5, 1.5];
/// How much stronger than it is the small light and dark of a picture is painted.
const CONTRAST: f32 = 1.2;
/// Limbs that differ less than this from each other share a picture, of 255.
const SAME: f32 = 12.0;
/// One looks at a chest and a back first: so many times more texels they get than arms and legs.
const TRUNK: f32 = 2.0;
/// What of a trunk lies so near to the neck, in units, has two pictures of its own, from ahead and above and from behind and above: round a strip a
/// collar was pulled long, and it is next to the face to which one talks. So many times more than the rest of the trunk it counts.
const COLLAR: f32 = 20.0;
const COLLAR_SHARE: f32 = 3.0;
/// A triangle is lost if no skin is so near, in cells; and so much that hangs by itself has to be lost, in square units, before it gets triangles of its own.
const FAR_OFF: f32 = 2.0;
const SHEET: f32 = 150.0;
/// What of a trunk faces down, as the inside of a skirt when somebody sits, has a picture from below if it is so large, in square units: in a strip it
/// would be a line. So many times less than the rest of the trunk it counts.
const HEM: f32 = 250.0;
const HEM_SHARE: f32 = 0.2;
/// What faces neither of these two ways more than so stays in the strip.
const ASIDE: f32 = 0.35;
/// How much denser than by its angles the front and back of a trunk are, and how much thinner its sides.
const FLAT: f32 = 0.5;
/// How bright the inside of a skirt is, and how far from it nothing of the game's is, in units.
const INSIDE: f32 = 0.4;
const HOLLOW: f32 = 1.5;
/// Two limbs are not alike if so much of them, in squares of a unit or two, is so far apart, of 255: one sleeve is torn, one arm has a band.
const SOME: f32 = 0.06;
const OTHER: f32 = 30.0;
/// The ball that clears the space between two legs is no smaller than this, the square of its size in cells: else one cell of air is none when the skin is smoothed.
const BETWEEN: f32 = 1.5;
/// What a point loses in facing another way, and in being elsewhere in a pose, against being elsewhere at rest. With less for the poses an armpit is a
/// few large triangles from the chest to the arm, dark as the place under it.
const FACING: f32 = 0.25;
const MOVED: f32 = 2.0;

/// A picture as something is painted from it.
pub struct Paint<'a> {
    pub image: &'a Image,
    pub skin: bool,
}

struct Grid {
    low: V3,
    n: [usize; 3],
}
impl Grid {
    fn len(&self) -> usize { self.n[0] * self.n[1] * self.n[2] }
    fn cell(&self, p: V3) -> [usize; 3] { std::array::from_fn(|k| (((p[k] - self.low[k]) / CELL) as usize).min(self.n[k] - 1)) }
    fn at(&self, c: [usize; 3]) -> usize { (c[2] * self.n[1] + c[1]) * self.n[0] + c[0] }
    /// Squared distance in cells from each to the nearest that is set (Felzenszwalb), and which that is.
    fn distance(&self, set: &[bool]) -> (Vec<f32>, Vec<u32>) {
        let mut d: Vec<f32> = set.iter().map(|&s| if s { 0.0 } else { 1e12 }).collect();
        let mut near: Vec<u32> = (0..set.len() as u32).collect();
        let step = [1, self.n[0], self.n[0] * self.n[1]];
        for k in 0..3 {
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            let n = self.n[k];
            let (mut v, mut z) = (vec![0usize; n], vec![0f32; n + 1]);
            for (i, j) in (0..self.n[a]).flat_map(|i| (0..self.n[b]).map(move |j| (i, j))) {
                let first = i * step[a] + j * step[b];
                let f: Vec<(f32, u32)> = (0..n).map(|q| (d[first + q * step[k]], near[first + q * step[k]])).collect();
                if f.iter().all(|f| f.0 >= 1e12) { continue }
                let mut last = 0;
                (v[0], z[0], z[1]) = (0, f32::MIN, f32::MAX);
                for q in 1..n {
                    let meet = |p: usize| ((f[q].0 + (q * q) as f32) - (f[p].0 + (p * p) as f32)) / (2.0 * (q - p) as f32);
                    let mut s = meet(v[last]);
                    while s <= z[last] && last > 0 {
                        last -= 1;
                        s = meet(v[last]);
                    }
                    if s <= z[last] { v[last] = q } else { last += 1; (v[last], z[last]) = (q, s) }
                    z[last + 1] = f32::MAX;
                }
                let mut p = 0;
                for q in 0..n {
                    while z[p + 1] < q as f32 { p += 1 }
                    let at = first + q * step[k];
                    d[at] = (q as f32 - v[p] as f32).powi(2) + f[v[p]].0;
                    near[at] = f[v[p]].1;
                }
            }
        }
        (d, near)
    }
}

/// Triangles by where they are, to be found from outside.
struct Found<'a> {
    body: &'a Body,
    triangles: Vec<[u32; 3]>,
    cells: HashMap<[i32; 3], Vec<u32>>,
    side: f32,
}
/// Sides of the boxes that hold them, in units: large triangles of the game's, and small ones of a full skin.
const BOX: f32 = 3.0;
const SMALL_BOX: f32 = 1.2;
impl<'a> Found<'a> {
    fn new(body: &'a Body, triangles: Vec<[u32; 3]>, size: f32) -> Found<'a> {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, t) in triangles.iter().enumerate() {
            let p = t.map(|i| body.vertices[i as usize].position);
            let side = |f: fn(f32, f32) -> f32, k: usize| (f(f(p[0][k], p[1][k]), p[2][k]) / size).floor() as i32;
            for x in side(f32::min, 0)..=side(f32::max, 0) {
                for y in side(f32::min, 1)..=side(f32::max, 1) {
                    (side(f32::min, 2)..=side(f32::max, 2)).for_each(|z| cells.entry([x, y, z]).or_default().push(i as u32));
                }
            }
        }
        Found { body, triangles, cells, side: size }
    }
    fn corners(&self, i: u32) -> [V3; 3] { self.triangles[i as usize].map(|v| self.body.vertices[v as usize].position) }

    /// The nearest triangle within about `far`, and the weights of its corners there.
    fn nearest(&self, p: V3, far: f32) -> Option<(u32, [f32; 3])> { self.nearest_of(p, far, |_| true) }

    /// The same, and no farther than `far`.
    fn within(&self, p: V3, far: f32) -> Option<(u32, [f32; 3])> {
        self.nearest(p, far).filter(|(t, w)| { let c = self.corners(*t); let o: V3 = std::array::from_fn(|k| (0..3).map(|i| c[i][k] * w[i]).sum::<f32>() - p[k]); dot(o, o) <= far * far })
    }

    /// The same of those that `may` be it.
    fn nearest_of(&self, p: V3, far: f32, may: impl Fn(u32) -> bool) -> Option<(u32, [f32; 3])> {
        let c = p.map(|v| (v / self.side).floor() as i32);
        let mut best: Option<(f32, u32, [f32; 3])> = None;
        for ring in 0..=(far / self.side).ceil() as i32 {
            if best.is_some_and(|b| b.0.sqrt() < (ring - 1) as f32 * self.side) { break }
            for (x, y, z) in (-ring..=ring).flat_map(|x| (-ring..=ring).flat_map(move |y| (-ring..=ring).map(move |z| (x, y, z)))).filter(|(x, y, z)| x.abs().max(y.abs()).max(z.abs()) == ring) {
                for &i in self.cells.get(&[c[0] + x, c[1] + y, c[2] + z]).into_iter().flatten() {
                    if !may(i) { continue }
                    let (d, w) = closest(p, &self.corners(i));
                    if best.is_none_or(|b| d < b.0) { best = Some((d, i, w)) }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// All that lies on the way from `from` along `n`, nearest first: how far, which, and the weights of its corners.
    fn along(&self, from: V3, n: V3, reach: f32) -> Vec<(f32, u32, [f32; 3])> {
        let mut seen: Vec<[i32; 3]> = vec![];
        let steps = (reach / self.side * 4.0).ceil() as usize;
        for s in 0..=steps {
            let c = std::array::from_fn(|k| ((from[k] + n[k] * reach * s as f32 / steps as f32) / self.side).floor() as i32);
            if !seen.contains(&c) { seen.push(c) }
        }
        let mut hits: Vec<(f32, u32, [f32; 3])> = vec![];
        for &i in seen.iter().filter_map(|c| self.cells.get(c)).flatten() {
            if hits.iter().any(|h| h.1 == i) { continue }
            let [a, b, c] = self.corners(i);
            let (e, f) = (sub(b, a), sub(c, a));
            let p = cross(n, f);
            let d = dot(e, p);
            if d.abs() < 1e-9 { continue }
            let s = sub(from, a);
            let q = cross(s, e);
            let (u, v, t) = (dot(s, p) / d, dot(n, q) / d, dot(f, q) / d);
            if u >= -1e-3 && v >= -1e-3 && u + v <= 1.002 && (0.0..=reach).contains(&t) { hits.push((t, i, [1.0 - u - v, u, v])) }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        hits
    }
}

/// Squared distance to a triangle, and the weights of its corners at the nearest place.
fn closest(p: V3, t: &[V3; 3]) -> (f32, [f32; 3]) {
    let (e, f, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let n = cross(e, f);
    let nn = dot(n, n);
    if nn > 1e-12 {
        let (u, v) = (dot(cross(d, f), n) / nn, dot(cross(e, d), n) / nn);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 { return (dot(d, n).powi(2) / nn, [1.0 - u - v, u, v]) }
    }
    (0..3).map(|i| {
        let j = (i + 1) % 3;
        let (e, d) = (sub(t[j], t[i]), sub(p, t[i]));
        let k = (dot(d, e) / dot(e, e).max(1e-12)).clamp(0.0, 1.0);
        let q: V3 = std::array::from_fn(|a| d[a] - e[a] * k);
        let mut w = [0.0; 3];
        (w[i], w[j]) = (1.0 - k, k);
        (dot(q, q), w)
    }).min_by(|a, b| a.0.total_cmp(&b.0)).expect("three sides")
}

fn unit(v: V3) -> V3 { let l = length(v).max(1e-6); v.map(|x| x / l) }

/// What is made: the skin, reduced to `budget` triangles, on pictures from the number `texture` on; and those pictures.
/// `inside`: triangles whose vertices are of it. `lid`: such as only close a gap, as the skin of a head. `detail`: as in `Body::simplify`.
pub struct Wrapped {
    pub body: Body,
    pub pictures: Vec<Image>,
    /// How much more or less than its surface each counts when the texels are shared out.
    pub shares: Vec<f32>,
    /// Which of them are of what is worn on the head.
    pub worn: Vec<bool>,
}

#[allow(clippy::too_many_arguments)]
pub fn wrap(body: &Body, inside: &dyn Fn(usize) -> bool, hat: &dyn Fn(usize) -> bool, lid: &dyn Fn(usize) -> bool, skeleton: &Skeleton, poses: &[Vec<Transform>], budget: usize, texture: usize, paints: &[Option<Paint>], detail: &dyn Fn(&Vertex) -> V3, open: bool) -> Option<Wrapped> {
    let of = |f: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..body.triangles.len()).filter(|&i| f(i) && body.tri_tags.get(i).is_none_or(|t| t & CAPS == 0)).collect() };
    // Where a ragged hem is cut out of its cloth there is nothing.
    let holes: Vec<bool> = paints.iter().map(|p| p.as_ref().is_some_and(|p| p.image.rgba.iter().any(|c| c[3] < 128))).collect();
    let clear = |i: usize, w: [f32; 3]| {
        let v = body.triangles[i].map(|v| &body.vertices[v as usize]);
        let Some(image) = paints[v[0].texture].as_ref().filter(|_| holes[v[0].texture]).map(|p| p.image) else { return false };
        let [x, y] = std::array::from_fn(|k| { let n = [image.width, image.height][k]; (((0..3).map(|i| v[i].uv[k] * w[i]).sum::<f32>()).rem_euclid(1.0) * n as f32) as u32 % n });
        image.rgba[(y * image.width + x) as usize][3] < 128
    };
    let skin = Found::new(body, of(inside).iter().map(|&i| body.triangles[i]).collect(), BOX);
    let is_skin = |i: usize| paints[body.vertices[body.triangles[i][0] as usize].texture].as_ref().is_some_and(|p| p.skin);
    let cloth = Found::new(body, of(inside).iter().copied().filter(|&i| !is_skin(i)).map(|i| body.triangles[i]).collect(), BOX);
    // Glasses become a band of their own, and a hat is what is left.
    let glass = if open { glasses::find(body, &of(hat), &of(lid)) } else { None };
    let glass = glass.and_then(|(front, strap)| {
        let colour = |i: usize, w: [f32; 3]| if clear(i, w) { None } else { shows(body, body.triangles[i], w, paints) };
        glasses::band(body, &front, &strap, &of(lid), skeleton, &colour).map(|band| (front.into_iter().chain(strap).collect::<std::collections::HashSet<usize>>(), band))
    });
    let hat = |i: usize| hat(i) && glass.as_ref().is_none_or(|g| !g.0.contains(&i));
    let hat: &dyn Fn(usize) -> bool = &hat;
    // They and a finer brim are paid for by the body, with a little more for their points: nobody gets longer.
    let seen_through = glass.as_ref().map_or(0, |g| g.1.0.triangles.len() + POINTS);
    let (budget, most_hat) = (budget.saturating_sub(seen_through), if glass.is_some() { HAT_WITH_GLASSES } else { HAT_MIN_TRIS });
    let on = Found::new(body, of(hat).iter().map(|&i| body.triangles[i]).collect(), BOX);
    let whole = |bare: &[(V3, V3)]| -> Option<(Body, usize, Vec<usize>)> {
        let (mut made, mut lost) = (Body::default(), vec![]);
        solid(body, &of(inside), &of(lid), bare, false, &skin, &clear, skeleton, &mut made, &mut lost)?;
        let (hat_first, first) = (made.triangles.len(), made.vertices.len());
        for own in apart(body, &of(hat)) { solid(body, &own, &[], bare, true, &on, &clear, skeleton, &mut made, &mut vec![])? }
        made.vertices[first..].iter_mut().for_each(|v| v.texture = HAT);
        Some((made, hat_first, lost))
    };
    let on_head: Vec<usize> = of(inside).into_iter().filter(|&i| body.tri_tags.get(i).is_some_and(|t| t & 7 == u32::from(HEAD_PART))).chain(of(hat)).collect();
    let face = if open { Face::new(body, &of(lid), &on_head, &of(&|i| inside(i) || hat(i)), &clear) } else { None };
    let (mut made, hat_first, lost) = whole(&[])?;
    let sheets = sheets(body, &lost, &made, budget, poses, detail);
    let budget = budget - sheets.as_ref().map_or(0, |s| s.triangles.len());
    let hat_end = made.triangles.len();
    let mut dense = made.clone();
    if let Some(face) = &face {
        let lessen = |b: &mut Body, n: usize| fewer(b, n, poses, detail);
        let (off, kept) = close_to(&made, hat_first, [budget, most_hat], face, &MORE[..1], &lessen);
        made = kept;
        // Only where that lies over the face, and much less after it, it is cut free: a rim that nobody cut is the smoother one, and goggles that
        // are one with a hat would be cut in pieces. A brim never: with a piece gone it is crooked, and that is seen from afar.
        if off > 0.0 && stands_out(body, &of(lid), &on_head) < BRIM {
            let (cut, hat_first, _) = whole(&face.bare(CELL / 2.0))?;
            let (now, kept) = close_to(&cut, hat_first, [budget, most_hat], face, &MORE, &lessen);
            if now < off * CUT { (made, dense) = (kept, cut) }
        }
    } else if hat_end > hat_first {
        let mut hat_body = extract_tri_range(&made, hat_first, hat_end);
        let mut body_only = extract_tri_range(&made, 0, hat_first);
        let hat_budget = most_hat.min(budget / 3);
        fewer(&mut hat_body, hat_budget, poses, detail);
        let body_budget = budget.saturating_sub(hat_body.triangles.len());
        fewer(&mut body_only, body_budget, poses, detail);
        made = body_only;
        let offset = made.vertices.len() as u32;
        made.vertices.extend(hat_body.vertices);
        made.triangles.extend(hat_body.triangles.iter().map(|t| t.map(|i| i + offset)));
        made.tri_tags.extend(hat_body.tri_tags);
    } else {
        fewer(&mut made, budget, poses, detail);
    }
    cut(&mut made, body, &skin, &of(inside));
    let limbs = limbs(&made, skeleton);
    let (mut pictures, mut shares, mut worn) = paint(&mut made, &limbs, &dense, [&skin, &on], &cloth, skeleton, paints);
    if let Some((_, (band, picture))) = glass {
        let first = made.vertices.len() as u32;
        made.vertices.extend(band.vertices.into_iter().map(|v| Vertex { texture: pictures.len(), ..v }));
        made.triangles.extend(band.triangles.iter().map(|t| t.map(|i| i + first)));
        made.tri_tags.resize(made.triangles.len(), u32::from(HEAD_PART));
        pictures.push(picture);
        shares.push(GLASSES);
        worn.push(false);
    }
    made.vertices.iter_mut().for_each(|v| (v.group, v.texture) = (Group::Rest, v.texture + texture));
    if let Some(sheets) = sheets {
        let first = made.vertices.len() as u32;
        made.vertices.extend(sheets.vertices);
        made.triangles.extend(sheets.triangles.iter().map(|t| t.map(|i| i + first)));
        made.tri_tags.extend(sheets.tri_tags);
    }
    Some(Wrapped { body: made, pictures, shares, worn })
}

/// What a skin has lost of thin cloth that hangs by itself, as a cloak: it stays what it was, with the game's picture, one side of it and with few
/// triangles. Nothing if that is less than `SHEET` in all: seams, tips and straps.
fn sheets(body: &Body, lost: &[usize], skin: &Body, budget: usize, poses: &[Vec<Transform>], detail: &dyn Fn(&Vertex) -> V3) -> Option<Body> {
    let corners = |b: &Body, t: [u32; 3]| t.map(|i| b.vertices[i as usize].position);
    let size = |b: &Body, t: [u32; 3]| { let p = corners(b, t); length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / 2.0 };
    if lost.iter().map(|&t| size(body, body.triangles[t])).sum::<f32>() < SHEET { return None }
    // With what is next to it, or one sees between it and the skin where it goes in.
    let place = |i: u32| (body.vertices[i as usize].texture, body.vertices[i as usize].position.map(|x| (x + 0.0).to_bits()));
    let at_it: std::collections::HashSet<_> = lost.iter().flat_map(|&t| body.triangles[t]).map(place).collect();
    let all: Vec<usize> = (0..body.triangles.len()).filter(|&t| body.triangles[t].iter().any(|&i| at_it.contains(&place(i)))).collect();
    let mut out = Body { vertices: body.vertices.clone(), triangles: all.iter().map(|&t| body.triangles[t]).collect(), tri_tags: all.iter().map(|&t| body.tri_tags.get(t).copied().unwrap_or(0)).collect(), ..Default::default() };
    out.compact();
    // Law 55.24 applies to cloth that hangs by itself on a closed skin (law 55.38).
    crate::lining::one_side(&mut out, poses, crate::lining::GAP, |_| true);
    let area: f32 = out.triangles.iter().map(|t| size(&out, *t)).sum();
    fewer(&mut out, ((area / 20.0) as usize).clamp(16, 120).min(budget / 8), poses, detail);
    out.compact();
    let on = Found::new(skin, skin.triangles.clone(), BOX);
    for v in &mut out.vertices {
        v.group = Group::Rest;
        // The light falls on it from outside, as on the skin under it, whichever side of the cloth is left.
        let Some((t, _)) = on.nearest(v.position, 60.0) else { continue };
        let n = skin.vertices[on.triangles[t as usize][0] as usize].normal;
        if (0..3).map(|k| n[k] * v.normal[k]).sum::<f32>() < 0.0 { v.normal = v.normal.map(|n| -n) }
    }
    Some(out)
}

/// How far what is `worn` on a head is wider than its `skin`, on the side where it is less so. Only from the middle of the skin upwards: a hood goes on as a scarf.
fn stands_out(body: &Body, skin: &[usize], worn: &[usize]) -> f32 {
    let places = |of: &[usize]| -> Vec<V3> { of.iter().flat_map(|&t| body.triangles[t]).map(|v| body.vertices[v as usize].position).collect() };
    let ends = |p: &[V3], k: usize| p.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
    let (skin, mut worn) = (places(skin), places(worn));
    let (left, right) = ends(&skin, 0);
    let (low, high) = ends(&skin, 2);
    worn.retain(|p| p[2] > (low + high) / 2.0);
    let (a, b) = ends(&worn, 0);
    if skin.is_empty() || worn.is_empty() { 0.0 } else { (left - a).min(b - right) }
}

/// Reduced to `budget`; what is worn close to a face gets so many times `more` of it until the `face` is as bare as the game's. Its triangles come
/// last, and nobody gives them up later. The number says how far from the game's it still is.
fn close_to(made: &Body, hat_first: usize, [budget, most_hat]: [usize; 2], face: &Face, more: &[f32], fewer: &dyn Fn(&mut Body, usize)) -> (f32, Body) {
    let part = |of: &dyn Fn(usize) -> bool| {
        let mut out = Body { vertices: made.vertices.clone(), ..Default::default() };
        (0..made.triangles.len()).filter(|&i| of(i)).for_each(|i| { out.triangles.push(made.triangles[i]); out.tri_tags.push(made.tri_tags[i]) });
        out.compact();
        out
    };
    let is_hood = |i: usize| i < hat_first && made.tri_tags[i] == u32::from(HEAD_PART);
    let whole = [part(&|i| i < hat_first && !is_hood(i)), part(&is_hood), part(&|i| i >= hat_first)];
    // As much for a hood as it would have if all were reduced alike.
    let mut alike = part(&|i| i < hat_first);
    let hat = if whole[2].triangles.is_empty() { 0 } else { most_hat.min(budget / 3) };
    fewer(&mut alike, budget - hat);
    let hood = alike.tri_tags.iter().filter(|t| **t == u32::from(HEAD_PART)).count();
    let mut best: Option<(f32, [Body; 2])> = None;
    for by in more {
        let mut worn = [whole[1].clone(), whole[2].clone()];
        for (b, n) in worn.iter_mut().zip([hood, hat]) { if n > 0 { fewer(b, (n as f32 * by) as usize) } }
        let off = face.wrong(&[&whole[0], &worn[0], &worn[1]]);
        let sum: f32 = off.iter().zip(WRONG).map(|(off, (free, by))| (off - free).max(0.0) * by).sum();
        if best.as_ref().is_none_or(|b| sum < b.0) { best = Some((sum, worn)) }
        if sum == 0.0 { break }
    }
    let (off, worn) = best.expect("one was tried");
    let [mut out, ..] = whole;
    fewer(&mut out, budget.saturating_sub(worn.iter().map(|b| b.triangles.len()).sum()));
    for mut b in worn {
        b.vertices.iter_mut().for_each(|v| v.keep = true);
        let first = out.vertices.len() as u32;
        out.vertices.extend(b.vertices);
        out.triangles.extend(b.triangles.iter().map(|t| t.map(|i| i + first)));
        out.tri_tags.extend(b.tri_tags);
    }
    (off, out)
}

fn extract_tri_range(src: &Body, start: usize, end: usize) -> Body {
    let mut out = Body::default();
    let mut remap: HashMap<u32, u32> = HashMap::new();
    for i in start..end {
        let t = src.triangles[i].map(|vi| {
            *remap.entry(vi).or_insert_with(|| {
                let idx = out.vertices.len() as u32;
                out.vertices.push(src.vertices[vi as usize].clone());
                idx
            })
        });
        out.triangles.push(t);
        if i < src.tri_tags.len() {
            out.tri_tags.push(src.tri_tags[i]);
        }
    }
    out
}

/// What is worn on a head, and by itself what is worn lower: glasses under a hat are not filled up to its top.
fn apart(body: &Body, of: &[usize]) -> Vec<Vec<usize>> {
    let mut by: std::collections::BTreeMap<usize, (Vec<usize>, f32, f32, f32)> = std::collections::BTreeMap::new();
    for &i in of {
        let v = body.triangles[i].map(|v| &body.vertices[v as usize]);
        let e = by.entry(v[0].texture).or_insert((vec![], 0.0, f32::MAX, f32::MIN));
        e.0.push(i);
        e.1 += length(cross(sub(v[1].position, v[0].position), sub(v[2].position, v[0].position)));
        for v in v { (e.2, e.3) = (e.2.min(v.position[2]), e.3.max(v.position[2])) }
    }
    let Some(most) = by.values().max_by(|a, b| a.1.total_cmp(&b.1)).cloned() else { return vec![] };
    let (low, high): (Vec<_>, Vec<_>) = by.into_values().partition(|g| (g.2 + g.3) / 2.0 < most.2 + (most.3 - most.2) * 0.4);
    let all = |g: Vec<(Vec<usize>, f32, f32, f32)>| g.into_iter().flat_map(|g| g.0).collect::<Vec<_>>();
    [all(high), all(low)].into_iter().filter(|g| !g.is_empty()).collect()
}

/// Closed skins around the triangles `of`, one for each part that can come off, or one for a hat. `lost`: those that no skin comes near.
#[allow(clippy::too_many_arguments)]
fn solid(body: &Body, of: &[usize], lids: &[usize], bare: &[(V3, V3)], is_hat: bool, found: &Found, clear: &dyn Fn(usize, [f32; 3]) -> bool, skeleton: &Skeleton, made: &mut Body, lost: &mut Vec<usize>) -> Option<()> {
    let tag = |i: usize| body.tri_tags.get(i).copied().unwrap_or(0);
    if of.is_empty() { return None }
    let corners = |i: usize| body.triangles[i].map(|v| body.vertices[v as usize].position);
    // The grid, with space around for the outside to go round.
    let all = of.iter().chain(lids).flat_map(|&i| corners(i));
    let (low, high) = all.fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (std::array::from_fn(|k| l[k].min(p[k])), std::array::from_fn(|k| h[k].max(p[k]))));
    let edge = (CLOSE + 3.0) * CELL;
    let grid = Grid { low: low.map(|v| v - edge), n: std::array::from_fn(|k| ((high[k] - low[k] + 2.0 * edge) / CELL).ceil() as usize + 1) };
    // Cells that the surface goes through, and the part of each.
    let (mut wall, mut part) = (vec![false; grid.len()], vec![0u8; grid.len()]);
    // Cells where the inside of a leg is: 1 of the one that lies lower, which faces up along the first axis, 2 of the other.
    let mut inner = vec![0u8; grid.len()];
    let carve = !is_hat;
    let legs: Vec<u8> = { let side = |w: &str| skeleton.find(w).map(|b| skeleton.bind[b].translation[0]);
        let low = if side("Bip01 L Thigh") < side("Bip01 R Thigh") { [" L ", " R "] } else { [" R ", " L "] };
        skeleton.names.iter().map(|n| if !["Thigh", "Calf", "Foot", "Toe"].iter().any(|w| n.contains(w)) { 0 } else if n.contains(low[0]) { 1 } else if n.contains(low[1]) { 2 } else { 0 }).collect() };
    for (&i, lid) in of.iter().map(|i| (i, false)).chain(lids.iter().map(|i| (i, true))) {
        let [a, b, c] = corners(i);
        let across: f32 = body.triangles[i].iter().map(|&v| body.vertices[v as usize].normal[0]).sum::<f32>() / 3.0;
        let of_leg = |leg: u8| body.triangles[i].iter().map(|&v| body.vertices[v as usize].holds.iter().filter(|h| legs[h.0] == leg).map(|h| h.1).sum::<f32>()).sum::<f32>() / 3.0;
        let faces = if lid || !carve { 0 } else if across > 0.3 && of_leg(1) > 0.4 { 1 } else if across < -0.3 && of_leg(2) > 0.4 { 2 } else { 0 };
        let steps = ([sub(b, a), sub(c, a), sub(c, b)].map(length).into_iter().fold(0.0, f32::max) / CELL * 2.0).ceil().max(1.0) as usize;
        for (u, v) in (0..=steps).flat_map(|u| (0..=steps - u).map(move |v| (u, v))) {
            let (u, v) = (u as f32 / steps as f32, v as f32 / steps as f32);
            let at = grid.at(grid.cell(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v)));
            if lid && wall[at] || !lid && clear(i, [1.0 - u - v, u, v]) { continue }
            wall[at] = true;
            inner[at] |= faces;
            part[at] = if lid { PARTS as u8 } else { (tag(i) & 7) as u8 };
        }
    }
    if is_hat {
        // Full from its top down to its rim: nobody sees into it.
        for (x, y) in (0..grid.n[0]).flat_map(|x| (0..grid.n[1]).map(move |y| (x, y))) {
            let column: Vec<usize> = (0..grid.n[2]).map(|z| grid.at([x, y, z])).collect();
            let set = column.iter().position(|i| wall[*i]).zip(column.iter().rposition(|i| wall[*i]));
            if let Some((a, b)) = set { column[a..=b].iter().for_each(|i| wall[*i] = true) }
        }
        part.fill(2);
        // A brim of one cell would melt away; and a hat stands off the head.
        wall = grid.distance(&wall).0.iter().map(|d| *d <= 1.0).collect();
    }
    let (far, near) = grid.distance(&wall);
    let hips = [skeleton.find("Bip01 L Thigh"), skeleton.find("Bip01 R Thigh")].map(|b| b.map(|b| skeleton.bind[b].translation));
    let hips = if let ([Some(a), Some(b)], false) = (hips, is_hat) { Some(grid.cell(std::array::from_fn(|k| (a[k] + b[k]) / 2.0))) } else { None };
    let floor = hips.map_or(0, |h| h[2]);
    // From the corner of the grid: the outside, where a ball of that size fits, and what the ball touches. Not from under a skirt: the game leaves trunks
    // open there, and a shell is too thin to stay.
    let mut out = vec![false; grid.len()];
    let mut todo = vec![[0, 0, floor]];
    out[grid.at([0, 0, floor])] = true;
    while let Some(c) = todo.pop() {
        for (k, up) in (0..3).flat_map(|k| [(k, false), (k, true)]) {
            let mut d = c;
            if up { if d[k] + 1 >= grid.n[k] { continue } d[k] += 1 } else { if d[k] == if k == 2 { floor } else { 0 } { continue } d[k] -= 1 }
            let i = grid.at(d);
            if !out[i] && far[i] > CLOSE * CLOSE { out[i] = true; todo.push(d) }
        }
    }
    // Below the hips one goes round in each layer by itself: a skirt is full, though it is open below.
    let mut air = vec![];
    if let Some(hips) = hips {
        let round = |z: usize, free: &dyn Fn(usize) -> bool| -> Vec<bool> {
            let mut seen = vec![false; grid.n[0] * grid.n[1]];
            let mut todo = vec![[0usize; 2]];
            seen[0] = true;
            while let Some([x, y]) = todo.pop() {
                for [x, y] in [[x + 1, y], [x.wrapping_sub(1), y], [x, y + 1], [x, y.wrapping_sub(1)]] {
                    if x >= grid.n[0] || y >= grid.n[1] || seen[y * grid.n[0] + x] || !free(grid.at([x, y, z])) { continue }
                    seen[y * grid.n[0] + x] = true;
                    todo.push([x, y]);
                }
            }
            seen
        };
        for z in 0..hips[2] {
            let first = grid.at([0, 0, z]);
            out[first..first + grid.n[0] * grid.n[1]].copy_from_slice(&round(z, &|i| far[i] > CLOSE * CLOSE));
            // Between two legs that nearly touch there is still air: there balls count that are only as large as fit.
            let mut thin = round(z, &|i| !wall[i]);
            if carve {
                let mut free = vec![false; grid.n[0] * grid.n[1]];
                for (x, y) in (0..grid.n[0]).flat_map(|x| (0..grid.n[1]).map(move |y| (x, y))) {
                    if inner[grid.at([x, y, z])] & 1 == 0 { continue }
                    // The other leg's inside is before it, or a little behind it where the cloth of both is in the same place.
                    if let Some(to) = (x.saturating_sub(2)..(x + 9).min(grid.n[0])).find(|&to| inner[grid.at([to, y, z])] & 2 != 0) { (x.min(to)..=x.max(to).max(x.min(to) + 1)).for_each(|x| free[y * grid.n[0] + x] = true) }
                }
                let mut todo: Vec<usize> = (0..free.len()).filter(|&i| free[i] && !thin[i] && [1, grid.n[0]].iter().any(|s| thin[i - s] || thin[i + s])).collect();
                while let Some(i) = todo.pop() {
                    if thin[i] { continue }
                    thin[i] = true;
                    for s in [1, grid.n[0]] { for j in [i - s, i + s] { if free[j] && !thin[j] { todo.push(j) } } }
                }
            }
            // And only where one gets through from ahead to behind, a cell aside in each step at most: behind a slit in the front of a skirt there is none.
            let through = |from_behind: bool| -> Vec<bool> {
                let wide = grid.n[0];
                let mut ok = vec![false; thin.len()];
                for step in 0..grid.n[1] {
                    let (y, last) = if from_behind { let y = grid.n[1] - 1 - step; (y, y + 1) } else { (step, step.wrapping_sub(1)) };
                    // Aslant only round a corner, and not between two cells of a wall.
                    let from = |x: usize, to: usize| ok[last * wide + x] && (x == to || thin[y * wide + x] || thin[last * wide + to]);
                    let row: Vec<bool> = (0..wide).map(|x| thin[y * wide + x] && (step == 0 || (x.saturating_sub(1)..=(x + 1).min(wide - 1)).any(|o| from(o, x)))).collect();
                    ok[y * wide..(y + 1) * wide].copy_from_slice(&row);
                }
                ok
            };
            let (ahead, behind) = (through(false), through(true));
            thin.iter_mut().zip(ahead.iter().zip(&behind)).for_each(|(t, (a, b))| *t &= a & b);
            for (x, y) in (hips[0].saturating_sub(4)..(hips[0] + 5).min(grid.n[0])).flat_map(|x| (0..grid.n[1]).map(move |y| (x, y))) {
                if thin[y * grid.n[0] + x] { air.push([x, y, z]) }
            }
        }
    }
    let mut solid: Vec<bool> = grid.distance(&out).0.iter().map(|d| *d > CLOSE * CLOSE).collect();
    for c in air {
        // Where the walls of both sides are next to it a ball that only fits would clear nothing but this cell. In the wall itself that is enough: there
        // are always two such cells side by side, and one sees no gap where the game has none.
        let beside = |up: bool| (1..=2).any(|s| { let x = if up { c[0] + s } else { c[0].wrapping_sub(s) }; x < grid.n[0] && wall[grid.at([x, c[1], c[2]])] });
        let narrow = beside(false) && beside(true);
        let size = far[grid.at(c)].min((CLOSE + 1.0).powi(2)).max(if narrow { BETWEEN } else if wall[grid.at(c)] { 1.0 } else { 0.0 });
        let r = size.sqrt().ceil() as usize;
        let near = |k: usize| c[k].saturating_sub(r)..(c[k] + r + 1).min(grid.n[k]);
        for (x, y, z) in near(0).flat_map(|x| near(1).flat_map(move |y| near(2).map(move |z| (x, y, z)))) {
            let d: usize = [x, y, z].iter().zip(c).map(|(a, b)| a.abs_diff(b).pow(2)).sum();
            if (d as f32) < size { solid[grid.at([x, y, z])] = false }
        }
    }
    // What is too thin goes, but for hands.
    let core: Vec<bool> = grid.distance(&solid.iter().map(|s| !s).collect::<Vec<_>>()).0.iter().map(|d| *d > OPEN * OPEN).collect();
    let back = grid.distance(&core).0;
    let slim: Vec<bool> = slim(body, skeleton);
    let mut thin = HashMap::new();
    let mut hand = |i: usize, c: [usize; 3]| *thin.entry(near[i]).or_insert_with(|| {
        let p: V3 = std::array::from_fn(|k| grid.low[k] + (c[k] as f32 + 0.5) * CELL);
        found.nearest(p, 6.0).is_some_and(|(t, _)| slim[found.triangles[t as usize][0] as usize])
    });
    let mut full = vec![false; grid.len()];
    for z in 0..grid.n[2] { for y in 0..grid.n[1] { for x in 0..grid.n[0] {
        let i = grid.at([x, y, z]);
        full[i] = solid[i] && (is_hat || back[i] <= (OPEN + 0.5) * (OPEN + 0.5) || hand(i, [x, y, z]));
    } } }

    let deep = grid.distance(&full.iter().map(|f| !f).collect::<Vec<_>>()).0;
    let begin = made.vertices.len();
    // All but what is worn on the head is one skin; where it is cut is settled when it has lost its triangles.
    let one = !is_hat;
    let mut there = vec![false; grid.len()];
    for p in if one { vec![0, HEAD_PART] } else { (0..PARTS as u8).collect() } {
        let mine = |of: u8| of == p || one && p == 0 && of != HEAD_PART && of != PARTS as u8;
        let mut own: Vec<bool> = (0..grid.len()).map(|i| full[i] && mine(part[near[i] as usize])).collect();
        if own.iter().filter(|o| **o).count() < 60 { continue }
        let reach = grid.distance(&own).0;
        for i in 0..own.len() { own[i] = own[i] || full[i] && reach[i] <= (OVER * OVER) as f32 }
        if p == HEAD_PART {
            // What is worn there goes on behind the skin, or down to its rim: where the game shows a face nothing of it is left.
            for ((q, n), step) in bare.iter().flat_map(|b| (0..=((BARE.1 - BARE.0) / CELL * 2.0) as usize).map(move |s| (b, s))) {
                let q: V3 = std::array::from_fn(|k| q[k] + n[k] * (BARE.0 + step as f32 * CELL / 2.0));
                if (0..3).all(|k| q[k] >= grid.low[k] && q[k] < grid.low[k] + grid.n[k] as f32 * CELL) { own[grid.at(grid.cell(q))] = false }
            }
        }
        let own = largest(&grid, own);
        there.iter_mut().zip(&own).for_each(|(t, o)| *t |= o);
        let first = made.triangles.len();
        let point = made.vertices.len();
        nets(&grid, &soft(&grid, &own), made);
        // What is seen only when a neighbour is off: marked until the picture is painted.
        for v in &mut made.vertices[point..] {
            let i = grid.at(grid.cell(v.position));
            // Around a neck it goes in, not over the skin of the head.
            if part[near[i] as usize] == PARTS as u8 { (0..3).for_each(|k| v.position[k] -= v.normal[k] * INTO_NECK) }
            if is_hat { (0..3).for_each(|k| v.position[k] -= v.normal[k] * THICKER) }
            if reach[i] > (OVER as f32 - 0.8).powi(2) && deep[i] > 4.0 { v.group = Group::Cap }
        }
        made.tri_tags.resize(made.triangles.len(), u32::from(p));
        debug_assert!(made.triangles.len() >= first);
    }
    if one {
        let off = grid.distance(&there).0;
        lost.extend(of.iter().copied().filter(|&i| {
            let [a, b, c] = corners(i);
            let far = [[1.0 / 3.0; 3], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]].into_iter().filter(|w| !clear(i, *w)).map(|w| off[grid.at(grid.cell(std::array::from_fn(|k| a[k] * w[0] + b[k] * w[1] + c[k] * w[2])))] > FAR_OFF * FAR_OFF);
            let (n, all) = far.fold((0, 0), |(n, all), f| (n + usize::from(f), all + 1));
            n * 2 > all
        }));
    }
    // Everything of a point but its place comes from the nearest of the game's.
    // But never from the other leg: what faces it hangs on its own, also where the cloth of both is in the same place.
    let of_leg = |t: &[u32; 3], leg: u8| t.iter().map(|&v| body.vertices[v as usize].holds.iter().filter(|h| legs[h.0] == leg).map(|h| h.1).sum::<f32>()).sum::<f32>() > 1.5;
    let without = [2, 1].map(|leg| if carve { Some(Found::new(body, found.triangles.iter().copied().filter(|t| !of_leg(t, leg)).collect(), BOX)) } else { None });
    let (middle, top) = hips.map_or((0.0, f32::MIN), |h| (grid.low[0] + (h[0] as f32 + 0.5) * CELL, grid.low[2] + h[2] as f32 * CELL));
    for v in &mut made.vertices[begin..] {
        let own = without[usize::from(v.normal[0] < 0.0)].as_ref().filter(|_| v.position[2] < top && (v.position[0] - middle).abs() < 6.0 && v.normal[0].abs() > 0.3);
        let found = own.unwrap_or(found);
        let (t, w) = found.nearest(v.position, 12.0)?;
        v.holds = hold(body, found.triangles[t as usize], w, v.position, skeleton);
    }
    Some(())
}

/// The colour that a triangle of the game's shows at a place.
fn shows(body: &Body, t: [u32; 3], w: [f32; 3], paints: &[Option<Paint>]) -> Option<V3> {
    let v = t.map(|i| &body.vertices[i as usize]);
    let image = paints[v[0].texture].as_ref()?.image;
    let [x, y] = std::array::from_fn(|k| { let n = [image.width, image.height][k]; ((0..3).map(|i| v[i].uv[k] * w[i]).sum::<f32>().rem_euclid(1.0) * n as f32) as u32 % n });
    let c = image.rgba[(y * image.width + x) as usize];
    Some(std::array::from_fn(|k| f32::from(c[k]) * (0..3).map(|i| v[i].color[k] * w[i]).sum::<f32>()))
}

/// How many pieces there are of what is `of` one kind, and how many of their edges have not two sides: holes. By places, for a picture has seams.
/// What closes an end that is only there when something has come off is not asked.
pub fn pieces(b: &Body, of: impl Fn(&Vertex) -> bool) -> (usize, usize) {
    hang_together(b, |t| b.tri_tags[t] & CAPS == 0 && of(&b.vertices[b.triangles[t][0] as usize]))
}

/// The same of those triangles that are `of` it.
fn hang_together(b: &Body, of: impl Fn(usize) -> bool) -> (usize, usize) {
    let mut number: HashMap<[u32; 3], usize> = HashMap::new();
    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    let mut up: Vec<usize> = vec![];
    fn top(up: &[usize], mut i: usize) -> usize { while up[i] != i { i = up[i] } i }
    for (_, t) in b.triangles.iter().enumerate().filter(|(t, _)| of(*t)) {
        let p = t.map(|i| { let n = number.len(); *number.entry(b.vertices[i as usize].position.map(|x| (x + 0.0).to_bits())).or_insert(n) });
        up.extend(up.len()..number.len());
        for (i, j) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
            *edges.entry((i.min(j), i.max(j))).or_default() += if i < j { 1 } else { -1 };
            let (a, c) = (top(&up, i), top(&up, j));
            up[a] = c;
        }
    }
    ((0..up.len()).filter(|&i| up[i] == i).count(), edges.values().filter(|e| **e != 0).count())
}

/// Vertices of hands.
fn slim(body: &Body, skeleton: &Skeleton) -> Vec<bool> {
    let hand: Vec<bool> = skeleton.names.iter().map(|n| ["Hand", "Finger", "Thumb"].iter().any(|w| n.contains(w))).collect();
    body.vertices.iter().map(|v| v.holds.iter().filter(|h| hand[h.0]).map(|h| h.1).sum::<f32>() > 0.5).collect()
}

/// Of what hangs together only the largest: a skin has no crumbs.
fn largest(grid: &Grid, mut set: Vec<bool>) -> Vec<bool> {
    let mut best: Vec<usize> = vec![];
    for first in 0..set.len() {
        if !set[first] { continue }
        let mut all = vec![first];
        set[first] = false;
        let mut i = 0;
        while i < all.len() {
            let a = all[i];
            let c = [a % grid.n[0], a / grid.n[0] % grid.n[1], a / grid.n[0] / grid.n[1]];
            let step = [1, grid.n[0], grid.n[0] * grid.n[1]];
            for k in 0..3 {
                if c[k] > 0 && set[a - step[k]] { set[a - step[k]] = false; all.push(a - step[k]) }
                if c[k] + 1 < grid.n[k] && set[a + step[k]] { set[a + step[k]] = false; all.push(a + step[k]) }
            }
            i += 1;
        }
        if all.len() > best.len() { best = all }
    }
    let mut out = vec![false; set.len()];
    best.into_iter().for_each(|i| out[i] = true);
    out
}

/// How full each cell and those around it are, 0 to 1: the surface where it is a half has no steps.
fn soft(grid: &Grid, set: &[bool]) -> Vec<f32> {
    let mut v: Vec<f32> = set.iter().map(|&s| f32::from(u8::from(s))).collect();
    for _ in 0..2 {
        for step in [1, grid.n[0], grid.n[0] * grid.n[1]] {
            let old = v.clone();
            for i in step..v.len() - step { v[i] = (old[i - step] + 2.0 * old[i] + old[i + step]) / 4.0 }
        }
    }
    v
}

/// The surface where `v` is a half, closed, as one point in each cell that it goes through (surface nets).
fn nets(grid: &Grid, v: &[f32], out: &mut Body) {
    let step = [1, grid.n[0], grid.n[0] * grid.n[1]];
    let mut point: HashMap<usize, u32> = HashMap::new();
    let mut place = |i: usize, out: &mut Body| *point.entry(i).or_insert_with(|| {
        let c = [i % grid.n[0], i / grid.n[0] % grid.n[1], i / grid.n[0] / grid.n[1]];
        let (mut sum, mut n) = ([0.0f32; 3], 0.0);
        for (k, a, b) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let from = i + x * step[a] + y * step[b];
                let (p, q) = (v[from], v[from + step[k]]);
                if (p > 0.5) == (q > 0.5) { continue }
                let mut at = [0.0; 3];
                (at[a], at[b], at[k]) = (x as f32, y as f32, (0.5 - p) / (q - p));
                (0..3).for_each(|k| sum[k] += at[k]);
                n += 1.0;
            }
        }
        let p: V3 = std::array::from_fn(|k| grid.low[k] + (c[k] as f32 + 0.5 + sum[k] / n) * CELL);
        // Towards where it is empty.
        let g: V3 = std::array::from_fn(|k| { let (a, b) = ((k + 1) % 3, (k + 2) % 3); [0, step[a], step[b], step[a] + step[b]].iter().map(|s| v[i + s] - v[i + s + step[k]]).sum() });
        out.vertices.push(Vertex { position: p, drawn: p, normal: unit(g), uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![], group: Group::Rest, keep: true, shift: [[0.0; 3]; 2], other: None });
        out.vertices.len() as u32 - 1
    });
    for z in 1..grid.n[2] - 1 { for y in 1..grid.n[1] - 1 { for x in 1..grid.n[0] - 1 {
        let i = grid.at([x, y, z]);
        for (k, a, b) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            let (p, q) = (v[i] > 0.5, v[i + step[k]] > 0.5);
            if p == q { continue }
            let c = [i - step[a] - step[b], i - step[b], i, i - step[a]].map(|i| place(i, out));
            let c = if p { c } else { [c[0], c[3], c[2], c[1]] };
            out.triangles.extend([[c[0], c[1], c[2]], [c[0], c[2], c[3]]]);
        }
    } } }
}

/// What a place on a triangle of the game's hangs on.
fn hold(body: &Body, t: [u32; 3], w: [f32; 3], p: V3, skeleton: &Skeleton) -> Holds {
    let mut sums: Vec<(usize, f32)> = vec![];
    for (i, w) in t.iter().zip(w) {
        for h in &body.vertices[*i as usize].holds {
            match sums.iter_mut().find(|s| s.0 == h.0) { Some(s) => s.1 += h.1 * w, None => sums.push((h.0, h.1 * w)) }
        }
    }
    sums.retain(|s| s.1 > 0.02);
    let sum: f32 = sums.iter().map(|s| s.1).sum();
    sums.iter().map(|&(b, w)| (b, w / sum, skeleton.bind[b].inverse().place(p))).collect()
}

/// At most `budget` triangles; the skins stay closed, for only points are joined.
fn fewer(b: &mut Body, budget: usize, poses: &[Vec<Transform>], detail: &dyn Fn(&Vertex) -> V3) {
    let places: Vec<V3> = b.vertices.iter().map(detail).collect();
    let poses = &poses[..poses.len().min(6)];
    let each = 3 + 3 * poses.len();
    let mut more: Vec<f32> = Vec::with_capacity(places.len() * each);
    for v in &b.vertices {
        more.extend(v.normal);
        poses.iter().for_each(|w| more.extend(at(&v.holds, w)));
    }
    let size = (0..3).map(|k| places.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - places.iter().map(|p| p[k]).fold(f32::MAX, f32::min)).fold(1.0, f32::max);
    let mut weights = vec![FACING / size; 3];
    weights.resize(each, MOVED / size);
    let locks = vec![SimplifyVertex::None; places.len()];
    // Each part apart for its number, but all to the same error.
    let parts: Vec<u32> = (0..PARTS as u32).filter(|p| b.tri_tags.contains(p)).collect();
    // Where two of them lie on each other they have points at the same places, and those could not be joined.
    let own: Vec<(u32, Vec<u32>, Vec<u32>)> = parts.iter().map(|&p| {
        let mut number: HashMap<u32, u32> = HashMap::new();
        let mut of = vec![];
        let t = b.triangles.iter().zip(&b.tri_tags).filter(|t| *t.1 == p).flat_map(|t| *t.0).map(|i| *number.entry(i).or_insert_with(|| { of.push(i); of.len() as u32 - 1 })).collect();
        (p, of, t)
    }).collect();
    let numbers: Vec<(Vec<V3>, Vec<f32>)> = own.iter().map(|o| (o.1.iter().map(|&i| places[i as usize]).collect(), o.1.iter().flat_map(|&i| more[i as usize * each..(i as usize + 1) * each].iter().copied()).collect())).collect();
    let try_with = |error: f32| -> (Vec<[u32; 3]>, Vec<u32>) {
        let (mut all, mut tags) = (vec![], vec![]);
        for ((p, of, t), (places, more)) in own.iter().zip(&numbers) {
            let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(places), 12, 0).expect("three floats a point");
            let less = meshopt::simplify_with_attributes_and_locks(t, &adapter, more, &weights, each * 4, &locks[..places.len()], 36, error, SimplifyOptions::ErrorAbsolute, None);
            all.extend(less.as_chunks::<3>().0.iter().map(|t| t.map(|i| of[i as usize])));
            tags.resize(all.len(), *p);
        }
        (all, tags)
    };
    let (mut low, mut high) = (0.05f32, 40.0f32);
    let mut best = try_with(high);
    for _ in 0..12 {
        let middle = (low * high).sqrt();
        let some = try_with(middle);
        if some.0.len() <= budget { (high, best) = (middle, some) } else { low = middle }
    }
    (b.triangles, b.tri_tags) = best;
    b.compact();
}

/// A strip of the picture that goes round one part along a line.
struct Chart {
    middle: V3,
    along: V3,
    /// Across, ahead first: the seam is opposite to it.
    side: [V3; 2],
    /// Half its size that way.
    half: [f32; 2],
    /// The part, and whether it is its foot.
    kind: (u32, bool),
    from: f32,
    to: f32,
    /// At its lower end other strips go on: a trunk, or a leg above its foot.
    goes_on: bool,
    /// Seen from one of the six sides: what is worn on a head. Or a collar, or what is under a hem.
    flat: Option<usize>,
    collar: bool,
    hem: bool,
    /// There, something else lies over it.
    under: bool,
    triangles: Vec<usize>,
}
impl Chart {
    fn worn(&self) -> bool { self.flat.is_some() && !self.collar && !self.hem }

    /// Turns round it, from -0.5 to 0.5, and units along it. The ends bend over, so that a shoulder or a toe is no single line.
    fn uv(&self, p: V3) -> [f32; 2] {
        if self.flat.is_some() { return [dot(p, self.side[0]), dot(p, self.along)] }
        let d = sub(p, self.middle);
        let [x, y] = self.side.map(|s| dot(d, s));
        let turn = (y / self.half[1]).atan2(x / self.half[0]) / std::f32::consts::TAU;
        // By angles the flat front and back of a trunk would get fewer texels than its sides, on which the arms hang.
        let turn = if self.kind.0 == 0 { turn + FLAT * (2.0 * std::f32::consts::TAU * turn).sin() / (2.0 * std::f32::consts::TAU) } else { turn };
        let (a, r) = (dot(d, self.along), x.hypot(y));
        let k = ((a - self.from) / (self.to - self.from).max(1e-3)).clamp(0.0, 1.0);
        let bend = if k > 0.7 { -(k - 0.7) / 0.3 } else if k < 0.3 && !self.goes_on { (0.3 - k) / 0.3 } else { 0.0 };
        [turn, a + 0.7 * bend * r]
    }

    /// How far out a place is: of two that lie over each other in the picture the outer one is seen.
    fn out(&self, p: V3) -> f32 {
        if self.flat.is_some() { return dot(p, self.side[1]) }
        let [x, y] = self.side.map(|s| dot(sub(p, self.middle), s));
        x.hypot(y)
    }
}

/// The way a triangle faces, by its corners and not as it is lit.
fn faces(b: &Body, t: usize) -> V3 {
    let v = b.triangles[t].map(|i| &b.vertices[i as usize]);
    let n = unit(cross(sub(v[1].position, v[0].position), sub(v[2].position, v[0].position)));
    let out: V3 = std::array::from_fn(|k| v.iter().map(|v| v.normal[k]).sum());
    if dot(n, out) < 0.0 { n.map(|v| -v) } else { n }
}

/// From which of the six sides a triangle is seen best. From one place in the middle what runs away from it is a line: the slope from a forehead to the
/// goggles on it, a brim.
fn best_side(b: &Body, t: usize) -> usize {
    let n = faces(b, t);
    let faces = |k: usize| dot(n, SIX[k].0) * if k == 0 { AHEAD } else { 1.0 };
    (0..6).max_by(|a, b| faces(*a).total_cmp(&faces(*b)).then(b.cmp(a))).expect("six sides")
}

/// Whether something of `all` lies over a triangle in the picture with these ways to the right, up and out: the shoulder of a hood under a helmet.
fn hidden(b: &Body, t: usize, all: &[usize], ways: [V3; 3]) -> bool {
    let flat = |t: usize| b.triangles[t].map(|i| ways.map(|w| dot(b.vertices[i as usize].position, w)));
    let own = flat(t);
    [[1.0 / 3.0; 3], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]].iter().any(|w| {
        let p: V3 = std::array::from_fn(|k| (0..3).map(|i| own[i][k] * w[i]).sum());
        all.iter().filter(|o| **o != t).any(|&o| {
            let q = flat(o);
            let edge = |a: V3, c: V3| (c[0] - a[0]) * (p[1] - a[1]) - (c[1] - a[1]) * (p[0] - a[0]);
            let [x, y, z] = [edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1])];
            let sum = x + y + z;
            sum.abs() > 1e-6 && x / sum >= 0.0 && y / sum >= 0.0 && z / sum >= 0.0 && (q[0][2] * x + q[1][2] * y + q[2][2] * z) / sum > p[2] + UNDER
        })
    })
}

/// A triangle in a strip that begins `seam` later; one across the seam goes on beyond it.
fn around(mut uv: [[f32; 2]; 3], seam: f32) -> [[f32; 2]; 3] {
    uv.iter_mut().filter(|u| u[0] < seam - 0.5).for_each(|u| u[0] += 1.0);
    let least = uv.iter().map(|u| u[0]).fold(f32::MAX, f32::min);
    uv.iter_mut().filter(|u| u[0] - least > 0.5).for_each(|u| u[0] -= 1.0);
    uv
}

/// Says of each triangle of the one skin to which part it belongs, and closes both sides of every cut: what closes them is only drawn when something
/// has come off. `of`: the triangles in `game`, in its order.
fn cut(b: &mut Body, body: &Body, game: &Found, of: &[usize]) {
    let own: Vec<usize> = (0..b.triangles.len()).filter(|&t| b.tri_tags[t] == 0 && b.vertices[b.triangles[t][0] as usize].texture != HAT).collect();
    let mut tag: Vec<u32> = own.iter().map(|&t| {
        let p = b.triangles[t].map(|i| b.vertices[i as usize].position);
        let middle: V3 = std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
        let part = game.nearest(middle, 15.0).map_or(0, |(t, _)| body.tri_tags.get(of[t as usize]).copied().unwrap_or(0) & 7);
        if part == u32::from(HEAD_PART) || part == 1 { 0 } else { part }
    }).collect();
    // Who is beside whom, by places.
    let mut number: HashMap<[u32; 3], usize> = HashMap::new();
    let points: Vec<[usize; 3]> = own.iter().map(|&t| b.triangles[t].map(|i| { let n = number.len(); *number.entry(b.vertices[i as usize].position.map(|x| (x + 0.0).to_bits())).or_insert(n) })).collect();
    let mut edges: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (t, p) in points.iter().enumerate() { for (i, j) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] { edges.entry((i.min(j), i.max(j))).or_default().push(t) } }
    let beside: Vec<Vec<usize>> = points.iter().enumerate().map(|(t, p)| [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])].iter().flat_map(|(i, j)| edges[&(*i.min(j), *i.max(j))].iter().copied()).filter(|o| *o != t).collect()).collect();
    // Of each part only the largest piece; the others belong to what is round them.
    for part in [3, 4, 5, 6, 0] {
        let mut seen = vec![false; own.len()];
        let mut all: Vec<Vec<usize>> = vec![];
        for first in 0..own.len() {
            if seen[first] || tag[first] != part { continue }
            let (mut piece, mut i) = (vec![first], 0);
            seen[first] = true;
            while i < piece.len() { for &o in &beside[piece[i]] { if !seen[o] && tag[o] == part { seen[o] = true; piece.push(o) } } i += 1 }
            all.push(piece);
        }
        all.sort_by_key(|p| std::cmp::Reverse(p.len()));
        for piece in all.iter().skip(1) {
            if let Some(round) = piece.iter().flat_map(|&t| &beside[t]).map(|&o| tag[o]).find(|o| *o != part) { piece.iter().for_each(|&t| tag[t] = round) }
        }
    }
    for (&t, &tag) in own.iter().zip(&tag) { b.tri_tags[t] = tag }
    for part in 3..PARTS as u32 {
        // The rim, as the part goes round it.
        let mut next: std::collections::BTreeMap<usize, Vec<(usize, u32)>> = Default::default();
        for (k, p) in points.iter().enumerate().filter(|(k, _)| tag[*k] == part) {
            for c in 0..3 {
                let (i, j) = (p[c], p[(c + 1) % 3]);
                if edges[&(i.min(j), i.max(j))].iter().all(|&o| tag[o] == part) { continue }
                next.entry(i).or_default().push((j, b.triangles[own[k]][c]));
            }
        }
        while let Some(&first) = next.keys().next() {
            let (mut ring, mut at) = (vec![], first);
            while let Some(to) = next.get_mut(&at) {
                let (j, i) = to.pop().expect("empty ones are taken out");
                if to.is_empty() { next.remove(&at); }
                ring.push(i);
                at = j;
                if at == first { break }
            }
            if ring.len() < 3 { continue }
            let p = |i: usize| b.vertices[ring[i] as usize].position;
            let middle: V3 = std::array::from_fn(|k| (0..ring.len()).map(|i| p(i)[k]).sum::<f32>() / ring.len() as f32);
            let out = unit((0..ring.len()).fold([0.0; 3], |n, i| { let c = cross(sub(p(i), middle), sub(p((i + 1) % ring.len()), middle)); std::array::from_fn(|k| n[k] - c[k]) }));
            for (side, turn) in [(8, 1.0), (16, -1.0f32)] {
                let begin = b.vertices.len() as u32;
                let lid: Vec<Vertex> = ring.iter().map(|&i| Vertex { group: Group::Cap, normal: out.map(|v| -v * turn), ..b.vertices[i as usize].clone() }).collect();
                b.vertices.extend(lid);
                for i in 1..ring.len() as u32 - 1 {
                    b.triangles.push(if side == 8 { [begin, begin + i, begin + i + 1] } else { [begin, begin + i + 1, begin + i] });
                    b.tri_tags.push(part | side);
                }
            }
        }
    }
}

fn flesh(b: &Body, t: usize) -> bool { b.triangles[t].iter().all(|&i| b.vertices[i as usize].group == Group::Cap) }

/// What the painter looks at: the skin before it was reduced, by its parts, last what is made of hats, and what the game draws there.
struct Seen<'a> {
    dense: Vec<Found<'a>>,
    /// The same without the flesh at their ends.
    clad: Vec<Found<'a>>,
    game: [&'a Found<'a>; 2],
    cloth: &'a Found<'a>,
}

impl<'a> Seen<'a> {
    fn new(dense: &'a Body, game: [&'a Found<'a>; 2], cloth: &'a Found<'a>) -> Seen<'a> {
        let is_hat = |t: usize| dense.vertices[dense.triangles[t][0] as usize].texture == HAT;
        let of = |p: usize, ends: bool| {
            let all = (0..dense.triangles.len()).filter(|&t| if p == PARTS { is_hat(t) } else { dense.tri_tags[t] as usize == p && !is_hat(t) });
            Found::new(dense, all.filter(|&t| ends || !flesh(dense, t)).map(|t| dense.triangles[t]).collect(), SMALL_BOX)
        };
        Seen { dense: (0..=PARTS).map(|p| of(p, true)).collect(), clad: (0..=PARTS).map(|p| of(p, false)).collect(), game, cloth }
    }

    /// The place of the full skin of a part that a place of the low one stands for, if there is one near by. None: there is flesh.
    #[allow(clippy::type_complexity)]
    fn skin(&self, place: V3, part: usize) -> Option<(&Found<'a>, Option<(u32, [f32; 3])>)> {
        let full = &self.dense[part];
        let nearest = full.nearest(place, 15.0);
        if !nearest.is_some_and(|(t, _)| full.triangles[t as usize].iter().all(|&i| full.body.vertices[i as usize].group == Group::Cap)) { return Some((full, nearest)) }
        self.clad[part].within(place, RIM[usize::from(part != 0)]).map(|n| (&self.clad[part], Some(n)))
    }
}

/// On which picture each triangle is: a limb has one of its own from the body to its end, wherever it is cut. Numbers as in `tri_tags`.
fn limbs(b: &Body, skeleton: &Skeleton) -> Vec<u32> {
    let of: Vec<u32> = skeleton.names.iter().map(|n| {
        let limb = if ["UpperArm", "ForeTwist", "Forearm", "Hand", "Finger", "Thumb"].iter().any(|w| n.contains(w)) { 3 } else if ["Thigh", "Calf", "Foot", "Toe"].iter().any(|w| n.contains(w)) { 5 } else { return 0 };
        if n.contains(" L ") { limb } else if n.contains(" R ") { limb + 1 } else { 0 }
    }).collect();
    (0..b.triangles.len()).map(|t| {
        if b.tri_tags[t] != 0 || b.vertices[b.triangles[t][0] as usize].texture == HAT { return b.tri_tags[t] }
        let v = b.triangles[t].map(|i| &b.vertices[i as usize]);
        let mut sums = [0.0f32; PARTS];
        v.iter().flat_map(|v| &v.holds).for_each(|h| sums[of[h.0] as usize] += h.1);
        // A skirt hangs on the legs, too. But what faces the other leg is no skirt.
        let across = v.iter().map(|v| v.normal[0]).sum::<f32>() / 3.0;
        let middle = v.iter().map(|v| v.position[0]).sum::<f32>() / 3.0;
        let inward = across * middle < 0.0 && across.abs() > 0.3;
        (1..PARTS).find(|&l| sums[l] > 1.5 && (l < 5 || inward)).unwrap_or(0) as u32
    }).collect()
}

fn paint(b: &mut Body, limbs: &[u32], dense: &Body, game: [&Found; 2], cloth: &Found, skeleton: &Skeleton, paints: &[Option<Paint>]) -> (Vec<Image>, Vec<f32>, Vec<bool>) {
    let seen = Seen::new(dense, game, cloth);
    let bone = |n: &str| skeleton.find(n).map(|b| skeleton.bind[b].translation);
    // Charts: the trunk, arms, legs down to the ankle, feet.
    let mut charts: Vec<Chart> = vec![];
    let place = |b: &Body, t: usize| -> V3 { let p = b.triangles[t].map(|i| b.vertices[i as usize].position); std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0) };
    for part in 0..PARTS as u32 {
        let own: Vec<usize> = (0..b.triangles.len()).filter(|&t| limbs[t] == part && !flesh(b, t)).collect();
        if own.is_empty() { continue }
        if part == u32::from(HEAD_PART) {
            for (k, (out, right, _)) in SIX.into_iter().enumerate() {
                let seen: Vec<usize> = own.iter().copied().filter(|&t| best_side(b, t) == k).collect();
                let along = cross(out, right);
                let (under, over): (Vec<usize>, Vec<usize>) = seen.iter().partition(|&&t| hidden(b, t, &seen, [right, along, out]));
                for (triangles, under) in [(over, false), (under, true)] {
                    if triangles.is_empty() { continue }
                    charts.push(Chart { middle: [0.0; 3], along, side: [right, out], half: [1.0; 2], kind: (part, false), from: 0.0, to: 0.0, goes_on: false, flat: Some(k), collar: false, hem: false, under, triangles });
                }
            }
            continue;
        }
        // A collar.
        let mut own = own;
        if let Some(neck) = bone(crate::make::NECK).filter(|_| part == 0) {
            for (out, right) in [([0.0, 1.0, 1.0], [-1.0, 0.0, 0.0]), ([0.0, -1.0, 1.0], [1.0, 0.0, 0.0])].map(|(o, r)| (unit(o), r)) {
                let here = |t: &usize| length(sub(place(b, *t), neck)) < COLLAR && { let n = faces(b, *t); dot(n, out) > ASIDE && dot(n, out) >= dot([n[0], -n[1], n[2]], out) };
                let (triangles, rest): (Vec<usize>, Vec<usize>) = own.into_iter().partition(here);
                own = rest;
                if !triangles.is_empty() {
                    charts.push(Chart { middle: [0.0; 3], along: cross(out, right), side: [right, out], half: [1.0; 2], kind: (part, false), from: 0.0, to: 0.0, goes_on: false, flat: Some(4), collar: true, hem: false, under: false, triangles });
                }
            }
        }
        if part == 0 {
            let (triangles, rest): (Vec<usize>, Vec<usize>) = own.iter().partition(|&&t| faces(b, t)[2] < -0.7);
            let area = |t: &usize| { let p = b.triangles[*t].map(|i| b.vertices[i as usize].position); length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / 2.0 };
            if triangles.iter().map(area).sum::<f32>() > HEM {
                own = rest;
                charts.push(Chart { middle: [0.0; 3], along: [0.0, -1.0, 0.0], side: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0]], half: [1.0; 2], kind: (part, false), from: 0.0, to: 0.0, goes_on: false, flat: Some(5), collar: false, hem: true, under: false, triangles });
            }
        }
        let ends = match part {
            3 => bone("Bip01 L UpperArm").zip(bone("Bip01 L Hand")),
            4 => bone("Bip01 R UpperArm").zip(bone("Bip01 R Hand")),
            _ => None,
        };
        let foot = match part { 5 => bone("Bip01 L Foot"), 6 => bone("Bip01 R Foot"), _ => None }.map(|f| f[2]);
        let (feet, rest): (Vec<usize>, Vec<usize>) = own.into_iter().partition(|&t| foot.is_some_and(|f| place(b, t)[2] < f));
        for (triangles, along) in [(rest, ends.map_or([0.0, 0.0, 1.0], |(a, b)| unit(sub(b, a)))), (feet, [0.0, 1.0, 0.0])] {
            if triangles.is_empty() { continue }
            // The outer side of an arm, the front of the rest, the top of a foot.
            let ahead = if ends.is_some() || along[1] > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
            let x = unit(std::array::from_fn(|k| ahead[k] - along[k] * dot(ahead, along)));
            // Round the right limbs the other way: so they are in their pictures as the left ones are.
            let mirrored = matches!(part, 4 | 6);
            let side = [x, cross(along, x).map(|v| if mirrored { -v } else { v })];
            let points: Vec<V3> = triangles.iter().flat_map(|&t| b.triangles[t]).map(|i| b.vertices[i as usize].position).collect();
            let range = |n: V3| points.iter().map(|p| dot(*p, n)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            let [s, t, a] = [side[0], side[1], along].map(range);
            let middle: V3 = std::array::from_fn(|k| side[0][k] * (s.0 + s.1) / 2.0 + side[1][k] * (t.0 + t.1) / 2.0);
            charts.push(Chart { middle, along, side, half: [(s.1 - s.0) / 2.0, (t.1 - t.0) / 2.0].map(|v| v.max(0.5)), kind: (part, along[1] > 0.9 && ends.is_none()), from: a.0, to: a.1, goes_on: along[2] > 0.9, flat: None, collar: false, hem: false, under: false, triangles });
        }
    }
    let meat: Vec<usize> = (0..b.triangles.len()).filter(|&t| flesh(b, t)).collect();
    // Where every corner lies in its strip; a triangle across the seam goes on beyond it.
    let mut corners: Vec<(usize, usize, [[f32; 2]; 3])> = vec![];
    let mut sizes = vec![];
    for (c, chart) in charts.iter().enumerate() {
        // Triangles across the seam make the strip longer: it is where they are shortest.
        let all: Vec<[[f32; 2]; 3]> = chart.triangles.iter().map(|&t| b.triangles[t].map(|i| chart.uv(b.vertices[i as usize].position))).collect();
        let long = |seam: f32| {
            let ends = all.iter().map(|t| around(*t, seam)).fold((f32::MAX, f32::MIN), |e, t| t.iter().fold(e, |e, u| (e.0.min(u[0]), e.1.max(u[0]))));
            ends.1 - ends.0
        };
        // Both limbs of a pair have it at the same place.
        let around = |uv: [[f32; 2]; 3], seam: f32| if chart.flat.is_some() { uv } else { around(uv, seam) };
        let seam = if chart.kind.0 > 2 || chart.flat.is_some() { 0.0 } else { (0..32).map(|k| k as f32 / 32.0).min_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap_or(0.0) };
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for &t in &chart.triangles {
            let uv = around(b.triangles[t].map(|i| chart.uv(b.vertices[i as usize].position)), seam);
            for u in &uv { for k in 0..2 { (low[k], high[k]) = (low[k].min(u[k]), high[k].max(u[k])) } }
            corners.push((c, t, uv));
        }
        let round = std::f32::consts::PI * (1.5 * (chart.half[0] + chart.half[1]) - (chart.half[0] * chart.half[1]).sqrt());
        sizes.push((low, high, [(high[0] - low[0]) * if chart.flat.is_some() { 1.0 } else { round }, high[1] - low[1]]));
    }
    // The left limb that a right one may share its picture with; both have the same strip for it.
    let left: Vec<Option<usize>> = charts.iter().map(|c| charts.iter().position(|o| matches!(c.kind.0, 4 | 6) && o.kind == (c.kind.0 - 1, c.kind.1))).collect();
    for (r, l) in left.iter().enumerate().filter_map(|(r, l)| l.map(|l| (r, l))) {
        let (a, b) = (sizes[r], sizes[l]);
        let (low, high): ([f32; 2], [f32; 2]) = (std::array::from_fn(|k| a.0[k].min(b.0[k])), std::array::from_fn(|k| a.1[k].max(b.1[k])));
        let both = (low, high, std::array::from_fn(|k| (a.2[k] / (a.1[k] - a.0[k]).max(1e-6)).max(b.2[k] / (b.1[k] - b.0[k]).max(1e-6)) * (high[k] - low[k])));
        (sizes[r], sizes[l]) = (both, both);
    }
    let mut pictures: Vec<Image> = sizes.iter().zip(&charts).map(|(s, c)| { let [w, h] = s.2.map(|v| (v * if c.flat.is_some() { WORN_TEXELS } else { TEXELS }).clamp(8.0, LONGEST) as u32); Image::from_fn(w, h, |_, _| [0; 4]) }).collect();
    let mut depths: Vec<Vec<f32>> = pictures.iter().map(|p| vec![f32::MIN; p.rgba.len()]).collect();
    let (mut vertices, mut triangles) = (vec![], vec![[0u32; 3]; b.triangles.len()]);
    let mut own = |v: &[Vertex; 3], uv: [[f32; 2]; 3], texture: usize| std::array::from_fn(|k| { vertices.push(Vertex { uv: uv[k], texture, ..v[k].clone() }); vertices.len() as u32 - 1 });
    for (c, t, uv) in &corners {
        let (low, high, _) = sizes[*c];
        let on = uv.map(|u| std::array::from_fn::<f32, 2, _>(|k| (u[k] - low[k]) / (high[k] - low[k]).max(1e-6)));
        let v = b.triangles[*t].map(|i| b.vertices[i as usize].clone());
        fill(&mut pictures[*c], &mut depths[*c], &charts[*c], on, &v, &seen, b.tri_tags[*t] as usize, paints);
        triangles[*t] = own(&v, on, *c);
    }
    for t in meat { triangles[t] = own(&b.triangles[t].map(|i| b.vertices[i as usize].clone()), [[0.4, 0.4], [0.6, 0.4], [0.4, 0.6]], pictures.len()) }
    (b.vertices, b.triangles) = (vertices, triangles);
    let mut shares: Vec<f32> = charts.iter().map(|c| c.flat.filter(|_| c.worn()).map_or(if c.collar { TRUNK * COLLAR_SHARE } else if c.hem { TRUNK * HEM_SHARE } else if c.kind.0 == 0 { TRUNK } else { 1.0 }, |k| SIX[k].2 * if c.under { UNDER_SHARE } else { 1.0 })).chain([1.0]).collect();
    let worn = charts.iter().map(Chart::worn).chain([false]).collect();
    // Two limbs that look the same need one picture, and the rest gets the texels.
    for (r, l) in left.iter().enumerate().filter_map(|(r, l)| l.map(|l| (r, l))) {
        if unlike(&pictures[l], &pictures[r]) > SAME { continue }
        shares[l] = 0.5;
        let more = pictures[r].rgba.clone();
        // One may end higher than the other: then the flesh of its end would be a red ring round the other.
        pictures[l].rgba.iter_mut().zip(more).filter(|(a, b)| a[3] == 0 || **a == MEAT && b[3] != 0).for_each(|(a, b)| *a = b);
        b.vertices.iter_mut().filter(|v| v.texture == r).for_each(|v| v.texture = l);
    }
    pictures.iter_mut().zip(&charts).for_each(|(p, c)| { spread(p, if c.flat.is_some() { 64 } else { 12 }); stronger(p) });
    pictures.push(Image::from_fn(8, 8, |_, _| MEAT));
    (pictures, shares, worn)
}

/// Law 55.36: how far two pictures are from each other on average where both show something, of 255: of squares of a unit or two, for no two arms have the same spots.
fn unlike(a: &Image, b: &Image) -> f32 {
    const SQUARE: u32 = 4;
    let (mut sum, mut n, mut far) = (0.0, 0.0, 0.0f32);
    for (y, x) in (0..a.height.min(b.height) / SQUARE).flat_map(|y| (0..a.width.min(b.width) / SQUARE).map(move |x| (y * SQUARE, x * SQUARE))) {
        let all = |i: &Image| -> Option<[f32; 3]> {
            let c: Vec<[u8; 4]> = (0..SQUARE * SQUARE).map(|k| i.rgba[((y + k / SQUARE) * i.width + x + k % SQUARE) as usize]).collect();
            c.iter().all(|c| c[3] != 0 && *c != MEAT).then(|| std::array::from_fn(|k| c.iter().map(|c| f32::from(c[k])).sum::<f32>() / c.len() as f32))
        };
        let (Some(ca), Some(cb)) = (all(a), all(b)) else { continue };
        let off = (0..3).map(|k| (ca[k] - cb[k]).abs()).sum::<f32>() / 3.0;
        sum += off;
        if off > OTHER { far += 1.0 }
        n += 1.0;
    }
    if n > 0.0 && far / n < SOME { sum / n } else { f32::MAX }
}

/// Paints the texels under a triangle, and a little around it, with what is seen there from outside. Where two lie over each other in the strip, as
/// the insides of two thighs do, the outer one counts.
#[allow(clippy::too_many_arguments)]
fn fill(picture: &mut Image, depth: &mut [f32], chart: &Chart, on: [[f32; 2]; 3], v: &[Vertex; 3], with: &Seen, part: usize, paints: &[Option<Paint>]) {
    let side = [picture.width as f32, picture.height as f32];
    let p = on.map(|u| [u[0] * side[0], u[1] * side[1]]);
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
    if area.abs() < 1e-6 { return }
    let range = |k: usize| (p.iter().map(|p| p[k]).fold(f32::MAX, f32::min) - 1.5).max(0.0) as u32..((p.iter().map(|p| p[k]).fold(f32::MIN, f32::max) + 1.5).min(side[k])) as u32;
    for (y, x) in range(1).flat_map(|y| range(0).map(move |x| (y, x))) {
        let q = [x as f32 + 0.5, y as f32 + 0.5];
        let edge = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / area;
        let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
        let at = (y * picture.width + x) as usize;
        let texel = &mut picture.rgba[at];
        let within = w.iter().all(|w| *w >= 0.0);
        if !within && (texel[3] != 0 || w.iter().any(|w| *w < -0.2)) { continue }
        let place: V3 = std::array::from_fn(|k| (0..3).map(|i| v[i].position[k] * w[i]).sum());
        let far = chart.out(place) + if within { 0.0 } else { -1e3 };
        if texel[3] != 0 && far <= depth[at] { continue }
        depth[at] = far;
        let n = unit(std::array::from_fn(|k| (0..3).map(|i| v[i].normal[k] * w[i]).sum()));
        // From the low skin to the full one, and there to what lies on it.
        // A hat takes its colours from hats, and the hood under it from hoods: whichever is nearest may be the dark side that nobody sees.
        let hat = v[0].texture == HAT;
        let Some((full, nearest)) = with.skin(place, if hat { PARTS } else if part != usize::from(HEAD_PART) { 0 } else { part }) else {
            *texel = MEAT;
            continue;
        };
        // A collar all from one side: the folds of cloth look every way, and its edges would be ragged.
        let (place, out) = if chart.collar { (place, chart.side[1]) } else { nearest.map_or((place, n), |(t, w)| {
            let v = full.triangles[t as usize].map(|i| &full.body.vertices[i as usize]);
            let mix = |f: fn(&Vertex) -> V3| -> V3 { std::array::from_fn(|k| (0..3).map(|i| f(v[i])[k] * w[i]).sum()) };
            // Never from right below: under a hem there are only legs.
            let out = mix(|v| v.normal);
            (mix(|v| v.position), unit([out[0], out[1], out[2].max(-0.3)]))
        }) };
        // A skirt is full, and who sits shows that from below. The game has nothing there, one sees into the dark of its cloth.
        let hollow = !hat && !chart.collar && n[2] < -0.3 && with.game[0].within(place, hollow_from(chart.kind.0, place[0], chart.middle[0])).is_none();
        if let Some((t, w)) = with.cloth.nearest(place, 15.0).filter(|_| hollow) {
            let c = with.cloth.corners(t);
            let c = seen(std::array::from_fn(|k| (0..3).map(|i| c[i][k] * w[i]).sum()), n, n, with.cloth, None, paints, 255, false);
            let [r, g, b] = [c[0], c[1], c[2]].map(|c| (f32::from(c) * INSIDE) as u8);
            *texel = [r, g, b, if within { 255 } else { 254 }];
            continue;
        }
        // What one sees from there, and not the shadow under a rim that stands out.
        let out = if chart.worn() && !chart.under { toward(out) } else { out };
        *texel = seen(place, out, n, with.game[usize::from(hat)], if hat { None } else { Some(with.cloth) }, paints, if within { 255 } else { 254 }, chart.worn());
    }
}

/// How far from all that the game draws it has to be, if what looks down is the dark inside of a skirt. Of a leg that is what looks to the other one,
/// and what is well away from both: close beside a knee there is skin. `middle`: where the leg is, to the side.
fn hollow_from(part: u32, x: f32, middle: f32) -> f32 {
    if part == 0 || part > 4 && x * middle < middle * middle { HOLLOW } else { 2.0 * HOLLOW }
}

/// A way out of a head, turned towards the side it belongs to; the less, the nearer it is to belonging to another. So a place has the same colour in
/// both pictures that meet there.
fn toward(out: V3) -> V3 {
    let of = |k: usize| dot(out, SIX[k].0) * if k == 0 { AHEAD } else { 1.0 };
    let mut sides: Vec<usize> = (0..SIX.len()).collect();
    sides.sort_by(|&a, &b| of(b).total_cmp(&of(a)));
    let much = ((of(sides[0]) - of(sides[1])) * 2.0).clamp(0.0, 1.0);
    unit(std::array::from_fn(|k| out[k] + SIX[sides[0]].0[k] * much))
}

/// Skin that is so near the edge of cloth, in units, is a seam that gapes, and has the colour of the cloth.
const SEAM: f32 = 0.6;
/// The colour of what one sees at a place of the skin. `front`: what faces away is not seen if anything else is, also of what is only near: the inside
/// of goggles and of a helmet is dark. And where nothing is, as in the gap between goggles and a forehead, there is no colour: the last number is 0.
fn seen(p: V3, out: V3, n: V3, found: &Found, cloth: Option<&Found>, paints: &[Option<Paint>], mark: u8, front: bool) -> [u8; 4] {
    let look_on = |f: &Found, t: u32, w: [f32; 3]| -> Option<([f32; 3], f32)> {
        let v = f.triangles[t as usize].map(|i| &f.body.vertices[i as usize]);
        let image = paints[v[0].texture].as_ref()?.image;
        let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|i| v[i].uv[k] * w[i]).sum());
        // The mean of a few texels: the picture that is painted is much smaller.
        let (mut sum, mut all) = ([0.0f32; 3], 0.0f32);
        for (dx, dy) in [(0.0, 0.0), (0.75, 0.0), (0.0, 0.75), (-0.75, 0.0), (0.0, -0.75)] {
            let x = (uv[0] * image.width as f32 + dx).floor().rem_euclid(image.width as f32) as u32;
            let y = (uv[1] * image.height as f32 + dy).floor().rem_euclid(image.height as f32) as u32;
            let c = image.rgba[(y * image.width + x) as usize];
            let a = f32::from(c[3]) / 255.0;
            (0..3).for_each(|k| sum[k] += f32::from(c[k]) * a);
            all += a;
        }
        let bent = unit(std::array::from_fn(|k| (0..3).map(|i| v[i].normal[k] * w[i]).sum()));
        let shade = (crate::make::slope(bent, n)).clamp(0.6, 1.4);
        Some((std::array::from_fn(|k| sum[k] / all.max(1e-3) * (0..3).map(|i| v[i].color[k] * w[i]).sum::<f32>() * shade), all / 5.0))
    };
    let is_skin_tri = |f: &Found, t: u32| paints[f.body.vertices[f.triangles[t as usize][0] as usize].texture].as_ref().is_some_and(|p| p.skin);
    let near_cloth = |p: V3| -> Option<([f32; 3], f32)> {
        let cf = cloth?;
        let (t, w) = cf.nearest(p, 1.5)?;
        let c = cf.corners(t);
        let to: V3 = std::array::from_fn(|k| (0..3).map(|i| c[i][k] * w[i]).sum::<f32>() - p[k]);
        // Skin comes through cloth that is over or under it, and through a narrow seam. What is beside cloth is bare: between two straps.
        let beside = length(std::array::from_fn(|k| to[k] - out[k] * dot(to, out)));
        (length(to) < 1.5 && beside < SEAM).then(|| look_on(cf, t, w)).flatten().filter(|c| c.1 >= 0.5)
    };
    let faces = |t: u32| (0..3).map(|k| found.triangles[t as usize].iter().map(|&i| found.body.vertices[i as usize].normal[k]).sum::<f32>() * out[k]).sum::<f32>() > 0.0;
    let nearest = |p: V3, far: f32| if front { found.nearest_of(p, far, faces) } else { found.nearest(p, far) };
    let close = if front { NEAR } else { 2.0 * DEEP };
    // What lies on the skin; else what is nearest. Prefer close cloth over poking or seam-exposed skin.
    let on = |p: V3| -> Option<([f32; 3], f32)> {
        let from: V3 = std::array::from_fn(|k| p[k] + out[k] * LOOK);
        let mut hits = found.along(from, out.map(|v| -v), LOOK + DEEP);
        // Cloth has two sides in one place, and the inner one may have another picture: what faces away counts only where nothing else is.
        if hits.iter().any(|h| faces(h.1)) { hits.retain(|h| faces(h.1)) }
        // Composite soft non-skin hits (brows, lashes, hair cards) front-to-back over cloth or skin behind.
        // Skip duplicate hits at the same texture and distance (shared diagonal edges or coplanar double-sided cards).
        let mut acc = [0.0f32; 3];
        let mut acc_a = 0.0f32;
        let mut seen_hits: Vec<(usize, f32)> = Vec::new();
        for &(dist, t, w) in &hits {
            let tex = found.body.vertices[found.triangles[t as usize][0] as usize].texture;
            if seen_hits.iter().any(|&(pt, pd)| pt == tex && (pd - dist).abs() < 0.02) {
                continue;
            }
            seen_hits.push((tex, dist));
            if is_skin_tri(found, t) {
                if let Some((bg, ba)) = look_on(found, t, w).filter(|c| c.1 >= 0.5) {
                    if acc_a > 0.0 {
                        let rem = 1.0 - acc_a;
                        return Some((std::array::from_fn(|k| acc[k] + bg[k] * rem), acc_a + ba * rem));
                    }
                    // No soft layer above skin: prefer close cloth over poking skin.
                    return near_cloth(p).or(Some((bg, ba)));
                }
                continue;
            }
            let Some((fg, a)) = look_on(found, t, w) else { continue };
            if a <= 0.02 {
                continue;
            }
            let rem = 1.0 - acc_a;
            let take = a.min(1.0) * rem;
            (0..3).for_each(|k| acc[k] += fg[k] * take);
            acc_a += take;
            if acc_a >= 0.99 {
                return Some((acc, 1.0));
            }
        }
        let fallback_bg = || {
            near_cloth(p).or_else(|| {
                nearest(p, close).filter(|(t, w)| {
                    let c = found.corners(*t);
                    length(std::array::from_fn(|k| (0..3).map(|i| c[i][k] * w[i]).sum::<f32>() - p[k])) < close
                }).and_then(|(t, w)| look_on(found, t, w)).filter(|c| c.1 >= 0.5)
            })
        };
        if acc_a > 0.0 {
            let rem = 1.0 - acc_a;
            return fallback_bg()
                .map(|(b, ba)| (std::array::from_fn(|k| acc[k] + b[k] * rem), acc_a + ba * rem))
                .or_else(|| (acc_a >= 0.5).then_some((std::array::from_fn(|k| acc[k] / acc_a), acc_a)));
        }
        fallback_bg()
    };
    let color = (0..5).find_map(|k| on([p[0], p[1], p[2] + k as f32])).or_else(|| nearest(p, 9.0).filter(|_| !front).and_then(|(t, w)| look_on(found, t, w)));
    if front && color.is_none() { return [0; 4] }
    let color = color.map_or([90.0, 30.0, 26.0], |c| c.0);
    let [r, g, b] = color.map(|v| v.round().clamp(0.0, 255.0) as u8);
    [r, g, b, mark]
}

/// Texels that nothing covers take the colour of those beside them, `far` texels away at most.
fn spread(i: &mut Image, far: usize) {
    let (w, h) = (i.width as i32, i.height as i32);
    for _ in 0..far {
        let old = i.rgba.clone();
        for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
            let at = (y * w + x) as usize;
            if old[at][3] != 0 { continue }
            let near: Vec<[u8; 4]> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dy)| (0..w).contains(&(x + dx)) && (0..h).contains(&(y + dy))).map(|(dx, dy)| old[((y + dy) * w + x + dx) as usize]).filter(|c| c[3] != 0).collect();
            if !near.is_empty() { i.rgba[at] = std::array::from_fn(|k| if k == 3 { 253 } else { (near.iter().map(|c| u32::from(c[k])).sum::<u32>() / near.len() as u32) as u8 }) }
        }
    }
    i.rgba.iter_mut().for_each(|c| c[3] = 255);
}

/// The small light and dark, against what is around it, a little stronger.
fn stronger(i: &mut Image) {
    let (w, h) = (i.width as i32, i.height as i32);
    const FAR: i32 = 6;
    let old = i.rgba.clone();
    let blur = |from: &[[f32; 3]], (dx, dy): (i32, i32)| -> Vec<[f32; 3]> {
        (0..h).flat_map(|y| (0..w).map(move |x| (y, x))).map(|(y, x)| {
            let mut sum = [0.0; 3];
            for d in -FAR..=FAR {
                let c = from[((y + d * dy).clamp(0, h - 1) * w + (x + d * dx).clamp(0, w - 1)) as usize];
                (0..3).for_each(|k| sum[k] += c[k]);
            }
            sum.map(|v| v / (2 * FAR + 1) as f32)
        }).collect()
    };
    let whole: Vec<[f32; 3]> = old.iter().map(|c| [c[0], c[1], c[2]].map(f32::from)).collect();
    let mean = blur(&blur(&whole, (1, 0)), (0, 1));
    for (c, m) in i.rgba.iter_mut().zip(&mean) {
        (0..3).for_each(|k| c[k] = (m[k] + (f32::from(c[k]) - m[k]) * CONTRAST).round().clamp(0.0, 255.0) as u8);
    }
}

/// Lays those `free` pieces on their side with which all get more texels, and says which: a sheet is small, and no texel may lie idle.
pub fn turns(pieces: &mut [Piece], free: &[usize], width: u32, height: u32) -> Vec<usize> {
    let mut own: Vec<[f32; 2]> = pieces.iter().map(|p| [p.image.width as f32 * (p.high[0] - p.low[0]), p.image.height as f32 * (p.high[1] - p.low[1])]).collect();
    let mut turned = vec![false; pieces.len()];
    // How many texels for a weight of 1 fit, with the way that `sheet::pack` places them.
    let fits = |own: &[[f32; 2]], pieces: &[Piece], turned: &[bool]| -> f32 {
        let place = |scale: f32| -> bool {
            let mut sizes: Vec<[u32; 2]> = own.iter().zip(pieces).zip(turned).map(|((o, p), t)| {
                let shrink = (scale * p.weight / (o[0] * o[1]).max(1e-6)).sqrt().min(1.0);
                let s = o.map(|v| ((v * shrink).round() as u32).max(4));
                if *t { [s[1], s[0]] } else { s }
            }).collect();
            sizes.sort_by_key(|s| std::cmp::Reverse([s[1], s[0]]));
            let mut filled = vec![0u32; width as usize];
            sizes.iter().all(|&[w, h]| {
                let Some(y) = width.checked_sub(w).and_then(|last| (0..=last).map(|x| (filled[x as usize..(x + w) as usize].iter().copied().max().unwrap_or(0), x)).min()) else { return false };
                filled[y.1 as usize..(y.1 + w) as usize].fill(y.0 + h);
                y.0 + h <= height
            })
        };
        let (mut low, mut high) = (0.0f32, 64.0f32);
        for _ in 0..14 { let middle = (low + high) / 2.0; if place(middle) { low = middle } else { high = middle } }
        low
    };
    let mut best = fits(&own, pieces, &turned);
    for _ in 0..3 {
        for (n, &i) in free.iter().enumerate() {
            for &j in &free[n..] {
                let mut other = turned.clone();
                other[i] = !other[i];
                if j != i { other[j] = !other[j] }
                let now = fits(&own, pieces, &other);
                if now > best * 1.001 { (best, turned) = (now, other) }
            }
        }
    }
    let all: Vec<usize> = (0..pieces.len()).filter(|&i| turned[i]).collect();
    // Give remaining idle sheet space to closed-skin strips without hurting any other piece.
    let first = own.clone();
    for (_, &i, k) in (0..12).flat_map(|n| free.iter().flat_map(move |i| (0..2).map(move |k| (n, i, k)))) {
        if first[i][0] <= 0.0 || first[i][1] <= 0.0 { continue }
        let old = (own[i], pieces[i].weight);
        own[i][k] *= 1.08;
        pieces[i].weight *= 1.08;
        let by: [f32; 2] = std::array::from_fn(|k| own[i][k] / first[i][k]);
        if by[k] / by[1 - k] > 1.6 || fits(&own, pieces, &turned) < best * 0.998 { (own[i], pieces[i].weight) = old }
    }
    for &i in free {
        if first[i][0] <= 0.0 || first[i][1] <= 0.0 { continue }
        let p = &mut pieces[i];
        let side = [p.image.width, p.image.height];
        let to: [u32; 2] = std::array::from_fn(|k| ((side[k] as f32 * own[i][k] / first[i][k]).round() as u32).max(4));
        if to == side { continue }
        let src = p.image.clone();
        p.image = Image::from_fn(to[0], to[1], |x, y| {
            let sx = ((x as f32 + 0.5) * src.width as f32 / to[0] as f32 - 0.5).clamp(0.0, (src.width - 1) as f32);
            let sy = ((y as f32 + 0.5) * src.height as f32 / to[1] as f32 - 0.5).clamp(0.0, (src.height - 1) as f32);
            let (x0, y0) = (sx.floor() as u32, sy.floor() as u32);
            let (x1, y1) = ((x0 + 1).min(src.width - 1), (y0 + 1).min(src.height - 1));
            let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
            let c00 = src.rgba[(y0 * src.width + x0) as usize];
            let c10 = src.rgba[(y0 * src.width + x1) as usize];
            let c01 = src.rgba[(y1 * src.width + x0) as usize];
            let c11 = src.rgba[(y1 * src.width + x1) as usize];
            std::array::from_fn(|k| {
                let top = f32::from(c00[k]) * (1.0 - fx) + f32::from(c10[k]) * fx;
                let bot = f32::from(c01[k]) * (1.0 - fx) + f32::from(c11[k]) * fx;
                (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8
            })
        });
    }
    for &i in &all {
        let p = &mut pieces[i];
        p.image = Image::from_fn(p.image.height, p.image.width, |x, y| p.image.rgba[(x * p.image.width + y) as usize]);
        p.low.reverse();
        p.high.reverse();
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trunk and a leg that are two parts, open where they meet, a strap of a cloth that stands off the trunk by a unit, and a badge of two
    /// triangles in the air: tubes along z, all on one bone.
    fn dressed() -> (Body, Skeleton) {
        let mut b = Body::default();
        let mut tube = |low: f32, high: f32, wide: f32, texture: usize, tag: u32, from: f32| {
            const ROUND: u32 = 32;
            let rings = ((high - low) / 2.0) as u32;
            let first = b.vertices.len() as u32;
            for (ring, i) in (0..=rings).flat_map(|r| (0..=ROUND).map(move |i| (r, i))) {
                let a = i as f32 / ROUND as f32 * std::f32::consts::TAU;
                let p = [wide * a.cos(), wide * a.sin(), low + ring as f32 * (high - low) / rings as f32];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [a.cos(), a.sin(), 0.0], uv: [0.5; 2], color: [1.0; 3], texture, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            for (ring, i) in (0..rings).flat_map(|r| ((ROUND as f32 * from) as u32..ROUND).map(move |i| (r, i))) {
                let c = first + ring * (ROUND + 1) + i;
                b.triangles.extend([[c, c + 1, c + ROUND + 1], [c + 1, c + ROUND + 2, c + ROUND + 1]]);
                b.tri_tags.extend([tag; 2]);
            }
        };
        tube(40.0, 80.0, 10.0, 0, 0, 0.0);
        tube(0.0, 40.0, 8.5, 0, 5, 0.0);
        tube(56.0, 62.0, 11.0, 1, 0, 0.0);
        tube(66.0, 68.0, 16.0, 1, 0, 0.96);
        // The sole, and the skin of a neck: a lid that is not of it.
        for (z, wide, tag) in [(0.0, 8.5, 5), (80.0, 10.0, 0)] {
            let first = b.vertices.len() as u32;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = [x * wide * 0.75, y * wide * 0.75, z];
                b.vertices.push(Vertex { position: p, normal: [0.0, 0.0, if z > 0.0 { 1.0 } else { -1.0 }], holds: vec![(0, 1.0, p)], group: if z > 0.0 { Group::Face } else { Group::Rest }, texture: 0, ..b.vertices[0].clone() });
            }
            b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            b.tri_tags.extend([tag; 2]);
        }
        // A stiff flap that stands off the trunk, thinner than a body can be.
        let first = b.vertices.len() as u32;
        for (y, z) in [(9.0, 68.0), (18.0, 68.0), (18.0, 76.0), (9.0, 76.0)] {
            let p = [0.0, y, z];
            b.vertices.push(Vertex { position: p, normal: [1.0, 0.0, 0.0], holds: vec![(0, 1.0, p)], ..b.vertices[0].clone() });
        }
        b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        b.tri_tags.extend([0; 2]);
        (b, Skeleton { names: vec!["Bip01".into()], parents: vec![None], locals: vec![Transform::IDENTITY], bind: vec![Transform::IDENTITY] })
    }

    /// 19.33. Whatever lies on it is painted: one piece, no open edge, nothing in the air.
    #[test]
    fn layers_become_one_closed_skin_with_what_lies_on_it_painted() {
        let (b, skeleton) = dressed();
        let plain = |c: [u8; 4]| Image::from_fn(16, 16, |_, _| c);
        let (skin, strap) = (plain([200, 150, 100, 255]), plain([20, 30, 200, 255]));
        let paints = [Some(Paint { image: &skin, skin: false }), Some(Paint { image: &strap, skin: false })];
        let lid = |t: usize| b.vertices[b.triangles[t][0] as usize].group == Group::Face;
        let made = wrap(&b, &|t| !lid(t), &|_| false, &lid, &skeleton, &[vec![Transform::IDENTITY]], 160, 2, &paints, &|v| v.position, false).unwrap();
        assert_eq!(pieces(&made.body, |_| true), (1, 0), "a trunk with its leg, closed");
        let drawn = made.body.tri_tags.iter().filter(|t| **t & CAPS == 0).count();
        assert!((60..=160).contains(&drawn), "{drawn}");
        for v in &made.body.vertices {
            let [x, y, z] = v.position;
            assert!(x.hypot(y) < 12.5 && (-2.0..82.0).contains(&z), "in the air: {:?}", v.position);
        }
        // What is painted at a height, on the outside.
        let (mut blue, mut brown, mut red) = (0, 0, 0);
        for (t, tag) in made.body.triangles.iter().zip(&made.body.tri_tags) {
            let v = t.map(|i| &made.body.vertices[i as usize]);
            let p = &made.pictures[v[0].texture - 2];
            for w in [[0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6], [0.34, 0.33, 0.33]] {
                let mix = |f: &dyn Fn(&Vertex) -> f32| (0..3).map(|i| f(v[i]) * w[i]).sum::<f32>();
                let (z, out) = (mix(&|v| v.position[2]), mix(&|v| v.position[0]).hypot(mix(&|v| v.position[1])));
                let c = p.rgba[(mix(&|v| v.uv[1]) * (p.height - 1) as f32) as usize * p.width as usize + (mix(&|v| v.uv[0]) * (p.width - 1) as f32) as usize];
                if (57.5..60.5).contains(&z) && out > 7.0 { assert!(c[2] > 120 && c[0] < 90, "no strap at {z}: {c:?}"); blue += 1 }
                // The ends at the cut are seen when one of both is gone: flesh.
                if tag & CAPS != 0 { assert_eq!(c, MEAT); red += 1; continue }
                if ((5.0..35.0).contains(&z) || (45.0..53.0).contains(&z)) && out > 5.0 { assert!(c[0] > 120 && c[2] < 140, "no skin at {z}: {c:?}"); brown += 1 }
            }
        }
        assert!(brown > 10 && blue > 0 && red > 0, "{blue} {brown} {red}");
    }

    /// Every triangle of what was made that `is` asks for, at a few places in it: where it is, and the colour that is painted there.
    fn painted(made: &Wrapped, is: impl Fn(&[&Vertex; 3], u32) -> bool) -> Vec<(V3, [u8; 4])> {
        let mut all = vec![];
        for (t, tag) in made.body.triangles.iter().zip(&made.body.tri_tags) {
            let v = t.map(|i| &made.body.vertices[i as usize]);
            if !is(&v, *tag) { continue }
            let p = &made.pictures[v[0].texture - 2];
            for w in [[0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8], [0.34, 0.33, 0.33]] {
                let mix = |f: &dyn Fn(&Vertex) -> f32| (0..3).map(|i| f(v[i]) * w[i]).sum::<f32>();
                let [x, y] = [mix(&|v| v.uv[0]) * (p.width - 1) as f32, mix(&|v| v.uv[1]) * (p.height - 1) as f32];
                all.push((std::array::from_fn(|k| mix(&|v| v.position[k])), p.rgba[y as usize * p.width as usize + x as usize]));
            }
        }
        all
    }

    fn worn_by(skeleton: &Skeleton, b: &Body) -> Wrapped {
        let plain = |c: [u8; 4]| Image::from_fn(16, 16, |_, _| c);
        let (skin, strap) = (plain([200, 150, 100, 255]), plain([20, 30, 200, 255]));
        let paints = [Some(Paint { image: &skin, skin: false }), Some(Paint { image: &strap, skin: false })];
        let lid = |t: usize| b.vertices[b.triangles[t][0] as usize].group == Group::Face;
        wrap(b, &|t| !lid(t), &|_| false, &lid, skeleton, &[vec![Transform::IDENTITY]], 160, 2, &paints, &|v| v.position, false).unwrap()
    }

    /// 55.30. The ends of a trunk come out at the hips of who sits, with the cloth around them; of what was cut off one sees the end.
    #[test]
    fn flesh_is_only_in_the_middle_of_an_end() {
        // The end of a part, flat at a height of 0, and its side of cloth, which goes down from there.
        let mut b = Body::default();
        for (at, normal, group) in [([[0.0, -20.0, 0.0], [0.0, 20.0, 0.0], [-20.0, 0.0, 0.0]], [0.0, 0.0, 1.0], Group::Cap), ([[0.0, -20.0, 0.0], [0.0, 20.0, 0.0], [0.0, 0.0, -20.0]], [1.0, 0.0, 0.0], Group::Rest)] {
            let first = b.vertices.len() as u32;
            b.vertices.extend(at.map(|p| Vertex { position: p, drawn: p, normal, uv: [0.5; 2], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group, keep: false, shift: [[0.0; 3]; 2], other: None }));
            b.triangles.push([first, first + 1, first + 2]);
        }
        for (part, width) in [(0u32, RIM[0]), (u32::from(HEAD_PART), RIM[1])] {
            b.tri_tags = vec![part; 2];
            let none = Found::new(&b, vec![], BOX);
            let seen = Seen::new(&b, [&none, &none], &none);
            let at = |x: f32| seen.skin([-x, 0.0, 0.1], part as usize);
            let cloth = |x: f32| at(x).is_some_and(|(full, hit)| full.triangles[hit.unwrap().0 as usize][0] == 3);
            assert!(cloth(0.5) && cloth(width - 0.1), "part {part}: the edge of an end is cloth");
            assert!(at(width + 0.1).is_none() && at(5.0).is_none(), "part {part}: the middle is flesh");
        }
        assert!(RIM[0] > RIM[1], "one sees more of the ends of a trunk");
    }

    /// 55.33. A leg is of one piece with the trunk. When it is off, both have an end that is flat, closed and red, and nothing else is red.
    #[test]
    fn a_limb_is_of_one_piece_with_the_trunk_and_both_have_an_end_where_it_comes_off() {
        let (b, skeleton) = dressed();
        let made = worn_by(&skeleton, &b);
        let tags = &made.body.tri_tags;
        assert_eq!(pieces(&made.body, |_| true), (1, 0));
        assert!(tags.iter().filter(|t| **t == 5).count() > 12 && tags.iter().filter(|t| **t == 0).count() > 12);
        // The leg with the end that it takes along, and the trunk with the one that stays.
        assert_eq!(hang_together(&made.body, |t| [5, 5 | 16].contains(&tags[t])), (1, 0), "the leg");
        assert_eq!(hang_together(&made.body, |t| [0, 5 | 8].contains(&tags[t])), (1, 0), "the trunk");
        let cut: Vec<V3> = made.body.triangles.iter().zip(tags).filter(|(_, t)| **t & CAPS != 0).flat_map(|(t, _)| t.map(|i| made.body.vertices[i as usize].position)).collect();
        assert!(!cut.is_empty() && cut.iter().all(|p| (32.0..48.0).contains(&p[2])), "where the game has it, at 40: {cut:?}");
        assert!(painted(&made, |_, tag| tag & CAPS != 0).iter().all(|(_, c)| *c == MEAT), "an end is red");
        // There is no head on this figure: in the middle of its neck one sees flesh.
        let red: Vec<V3> = painted(&made, |_, tag| tag & CAPS == 0).iter().filter(|(p, c)| !(p[2] > 70.0 && p[0].hypot(p[1]) < 8.0) && *c == MEAT).map(|(p, _)| *p).collect();
        assert!(red.is_empty(), "red where nothing is off: {red:?}");
        // The end that goes with the leg looks up out of it, the other down out of the trunk.
        for (side, up) in [(16, true), (8, false)] {
            assert!(made.body.triangles.iter().zip(tags).filter(|(_, t)| **t & CAPS == side).all(|(t, _)| (made.body.vertices[t[0] as usize].normal[2] > 0.5) == up), "{side}");
        }
    }

    /// Tubes of cloth around `(middle, low, high, radius below, radius above, texture, bone)`, and a skeleton with both thighs at a height of 40. What
    /// hangs on a thigh is flat where it is farther from its middle to the sides than three quarters of its radius.
    fn tubes(all: &[(f32, f32, f32, f32, f32, usize, usize)]) -> (Body, Skeleton) {
        const ROUND: u32 = 32;
        let mut b = Body::default();
        for &(middle, low, high, below, above, texture, bone) in all {
            let (first, rings) = (b.vertices.len() as u32, ((high - low) / 2.0) as u32);
            for (ring, i) in (0..=rings).flat_map(|r| (0..=ROUND).map(move |i| (r, i))) {
                let (a, up) = (i as f32 / ROUND as f32 * std::f32::consts::TAU, ring as f32 / rings as f32);
                let wide = below + (above - below) * up;
                let flat = bone != 0 && a.cos().abs() > 0.75;
                let p = [middle + wide * if flat { 0.75 * a.cos().signum() } else { a.cos() }, wide * a.sin(), low + (high - low) * up];
                b.vertices.push(Vertex { position: p, drawn: p, normal: if flat { [a.cos().signum(), 0.0, 0.0] } else { [a.cos(), a.sin(), 0.0] }, uv: [0.5; 2], color: [1.0; 3], texture, holds: vec![(bone, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            for (ring, i) in (0..rings).flat_map(|r| (0..ROUND).map(move |i| (r, i))) {
                let c = first + ring * (ROUND + 1) + i;
                b.triangles.extend([[c, c + 1, c + ROUND + 1], [c + 1, c + ROUND + 2, c + ROUND + 1]]);
                b.tri_tags.extend([0; 2]);
            }
        }
        let at = |x: f32| Transform { translation: [x, 0.0, 40.0], ..Transform::IDENTITY };
        (b, Skeleton { names: vec!["Bip01".into(), "Bip01 L Thigh".into(), "Bip01 R Thigh".into()], parents: vec![None, Some(0), Some(0)], locals: vec![Transform::IDENTITY; 3], bind: vec![Transform::IDENTITY, at(-6.0), at(6.0)] })
    }

    /// `skin`: what has the first picture is no cloth.
    fn made_of(b: &Body, skeleton: &Skeleton, skin: bool) -> Wrapped {
        let plain = |c: [u8; 4]| Image::from_fn(16, 16, |_, _| c);
        let (cloth, skirt) = (plain([200, 150, 100, 255]), plain([50, 100, 200, 255]));
        let paints = [Some(Paint { image: &cloth, skin }), Some(Paint { image: &skirt, skin: false })];
        wrap(b, &|_| true, &|_| false, &|_| false, skeleton, &[vec![Transform::IDENTITY; 3]], 300, 2, &paints, &|v| v.position, false).unwrap()
    }

    /// 55.34. Two legs whose cloth is closer than a cell of the grid are two legs, and what faces the other one hangs on its own.
    #[test]
    fn two_legs_that_touch_are_two_legs() {
        // Apart by half a unit, touching, and one in the other by half a unit.
        for middle in [4.75, 4.5, 4.25] {
            let (b, skeleton) = tubes(&[(-middle, 0.0, 42.0, 6.0, 6.0, 0, 1), (middle, 0.0, 42.0, 6.0, 6.0, 0, 2), (0.0, 38.0, 70.0, 12.0, 12.0, 0, 0), (0.0, 70.0, 80.0, 12.0, 0.5, 0, 0)]);
            let made = made_of(&b, &skeleton, false);
            assert_eq!(pieces(&made.body, |_| true), (1, 0), "{middle}");
            for (side, bone) in [(1.0, 1), (-1.0, 2)] {
                // What is between the legs at half of their height and faces the other one.
                let all: Vec<[&Vertex; 3]> = (0..made.body.triangles.len()).map(|t| (made.body.triangles[t].map(|i| &made.body.vertices[i as usize]), faces(&made.body, t))).filter(|(v, n)| {
                    let [x, z] = [0, 2].map(|k| v.map(|v| v.position[k]));
                    z.iter().any(|z| *z < 20.0) && z.iter().any(|z| *z > 20.0) && x.iter().sum::<f32>().abs() < 9.0 && n[0] * side > 0.5
                }).map(|(v, _)| v).collect();
                assert!(!all.is_empty(), "{middle}: the leg that bone {bone} moves has no inside");
                assert!(all.iter().flatten().filter(|v| v.position[2] < 30.0).all(|v| v.holds.iter().all(|h| h.0 == bone)), "{middle}: what is inside goes with the other leg");
            }
        }
    }

    /// 55.35. A skirt is full, and who sits shows that from below: as the dark inside of its cloth, and not as a sheet of skin between the legs.
    #[test]
    fn from_below_a_skirt_is_dark_inside() {
        let (b, skeleton) = tubes(&[(-4.0, 0.0, 42.0, 3.0, 3.0, 0, 1), (4.0, 0.0, 42.0, 3.0, 3.0, 0, 2), (0.0, 12.0, 40.0, 16.0, 12.0, 1, 0), (0.0, 38.0, 70.0, 12.0, 12.0, 0, 0)]);
        let made = made_of(&b, &skeleton, true);
        let below = painted(&made, |v, _| v.iter().all(|v| v.normal[2] < -0.7 && v.position[2] > 8.0));
        let between: Vec<_> = below.iter().filter(|(p, _)| p[1].abs() > 6.0 && p[0].hypot(p[1]) < 13.0).collect();
        assert!(between.len() > 4, "{}", between.len());
        let bright: Vec<_> = between.iter().filter(|(_, c)| !(c[2] < 110 && c[2] > c[0])).collect();
        assert!(bright.len() * 20 < between.len(), "{} of {}: {bright:?}", bright.len(), between.len());
        // From outside it is as bright as ever.
        let round = painted(&made, |v, _| v.iter().all(|v| v.normal[2].abs() < 0.5 && (16.0..34.0).contains(&v.position[2])));
        assert!(round.iter().filter(|(p, _)| p[0].hypot(p[1]) > 11.0).all(|(_, c)| c[2] > 160), "the outside of the skirt");
    }

    /// 55.35. Beside a knee there is skin and no dark spot: there it takes twice the distance from what the game draws.
    #[test]
    fn a_leg_is_dark_where_it_looks_to_the_other_one() {
        for (part, side) in [(5, 1.0), (6, -1.0)] {
            assert_eq!([0.0, 3.0, -2.0].map(|x| hollow_from(part, side * x, side * 4.0)), [HOLLOW; 3], "{part}: between the legs");
            assert_eq!([4.5, 8.0].map(|x| hollow_from(part, side * x, side * 4.0)), [2.0 * HOLLOW; 2], "{part}: beside a knee");
        }
        assert_eq!([-9.0, 0.0, 9.0].map(|x| hollow_from(0, x, 0.0)), [HOLLOW; 3], "under the trunk");
    }

    /// 55.37. Nobody sees what is under a skirt, and the game leaves the trunk open there: it is full all the same, and not a shell too thin to stay.
    #[test]
    fn a_trunk_that_is_open_under_a_skirt_is_there() {
        // Shoulders go in to a neck that is narrower than the ball; only the ends below are open, the skirt's and the trunk's.
        for shirt in [44.0, 60.0] {
            let (b, skeleton) = tubes(&[(-4.0, 0.0, 30.0, 3.0, 3.0, 0, 1), (4.0, 0.0, 30.0, 3.0, 3.0, 0, 2), (0.0, 12.0, 62.0, 16.0, 12.5, 1, 0), (0.0, shirt, 70.0, 12.0, 12.0, 0, 0), (0.0, 70.0, 80.0, 12.0, 0.5, 0, 0)]);
            let made = made_of(&b, &skeleton, false);
            let high = made.body.triangles.iter().filter(|t| t.iter().any(|&i| made.body.vertices[i as usize].position[2] > 66.0)).count();
            assert!(high > 12, "{shirt}: {high} triangles are left above the skirt");
        }
    }

    /// What one sees first at a height from ahead: how far ahead of the middle it is, and of which picture.
    fn first_ahead(b: &Body, x: f32, z: f32) -> Option<(f32, usize)> {
        b.triangles.iter().enumerate().filter(|(t, _)| b.tri_tags[*t] & CAPS == 0).filter_map(|(_, t)| {
            let v = t.map(|i| &b.vertices[i as usize]);
            crate::worn::ray([x, 60.0, z], [0.0, -1.0, 0.0], &v.map(|v| v.position)).map(|h| (60.0 - h.0, v[0].texture))
        }).max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// 55.34. Behind a slit in the front of a skirt there are two legs, but no gap between them that one sees through: the skirt stays full.
    #[test]
    fn a_slit_in_a_skirt_is_no_way_between_the_legs() {
        let (mut b, skeleton) = tubes(&[(-4.0, 0.0, 42.0, 3.6, 3.6, 0, 1), (4.0, 0.0, 42.0, 3.6, 3.6, 0, 2), (0.0, 12.0, 40.0, 14.0, 12.0, 1, 0), (0.0, 38.0, 70.0, 12.0, 12.0, 0, 0), (0.0, 70.0, 80.0, 12.0, 0.5, 0, 0)]);
        for v in b.vertices.iter_mut().filter(|v| v.texture == 1) { v.uv = [0.5 + v.position[0] / 64.0, if v.position[1] > 0.0 { 0.25 } else { 0.75 }] }
        let cloth = Image::from_fn(16, 16, |_, _| [200, 150, 100, 255]);
        // In the front alone, of one unit and of one and a half, and at four places against the cells: one of them lies open.
        for (first, wide) in (61..65).flat_map(|first| [(first, 2), (first, 3)]) {
            let skirt = Image::from_fn(128, 16, |x, y| [50, 100, 200, if (first..first + wide).contains(&x) && y < 8 { 0 } else { 255 }]);
            let paints = [Some(Paint { image: &cloth, skin: true }), Some(Paint { image: &skirt, skin: false })];
            let made = wrap(&b, &|_| true, &|_| false, &|_| false, &skeleton, &[vec![Transform::IDENTITY; 3]], 300, 2, &paints, &|v| v.position, false).unwrap();
            for (x, z) in [-3.0, 3.0].into_iter().flat_map(|x| [16.0, 22.0, 28.0].map(move |z| (x, z))) {
                let (y, _) = first_ahead(&made.body, x, z).unwrap();
                assert!(y > 9.0, "slit {first}, {wide}: at {x}, {z} one sees what is {y} ahead, and the skirt is at 12");
            }
        }
    }

    /// 55.38. A cloak is thinner than a skin can be, and hangs by itself: it stays, with the game's picture, and the skin is closed without it.
    #[test]
    fn a_cloak_hangs_behind_a_skin() {
        for doubled in [false, true] {
            let (mut b, skeleton) = tubes(&[(-4.0, 0.0, 42.0, 3.0, 3.0, 0, 1), (4.0, 0.0, 42.0, 3.0, 3.0, 0, 2), (0.0, 38.0, 70.0, 12.0, 12.0, 0, 0), (0.0, 70.0, 80.0, 12.0, 0.5, 0, 0)]);
            for side in if doubled { vec![1.0, -1.0] } else { vec![1.0] } {
                let first = b.vertices.len() as u32;
                for (i, j) in (0..=16).flat_map(|i| (0..=16).map(move |j| (i, j))) {
                    let p = [i as f32 * 2.0 - 16.0, 20.0 - side * 0.05, 30.0 + 2.0 * j as f32];
                    b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, side, 0.0], uv: [0.5; 2], color: [1.0; 3], texture: 1, holds: vec![(0, 1.0, p)], ..b.vertices[0].clone() });
                }
                for (i, j) in (0..16).flat_map(|i| (0..16).map(move |j| (i, j))) {
                    let c = first + i * 17 + j;
                    b.triangles.extend([[c, c + 1, c + 17], [c + 1, c + 18, c + 17]]);
                    b.tri_tags.extend([0; 2]);
                }
            }
            let made = made_of(&b, &skeleton, false).body;
            for (x, z) in [(-12.0, 34.0), (0.0, 46.0), (12.0, 58.0)] {
                let (y, picture) = first_ahead(&made, x, z).unwrap();
                assert!((y - 20.0).abs() < 1.0 && picture == 1, "{doubled}: {y}, {picture}");
            }
            let of_it = made.triangles.iter().filter(|t| made.vertices[t[0] as usize].texture == 1).count();
            assert!(made.vertices.iter().filter(|v| v.texture == 1).all(|v| v.normal[1] > 0.0), "{doubled}: the light falls on it from outside");
            assert!((2..=120).contains(&of_it) && made.tri_tags.iter().filter(|t| **t & CAPS == 0).count() <= 300, "{of_it}");
            assert_eq!(pieces(&made, |v| v.texture > 1), (1, 0));
        }
    }

    /// 55.32. One stands before somebody and talks to them: a collar is next to the face.
    #[test]
    fn round_a_neck_the_picture_is_finer_and_seen_from_ahead_and_behind() {
        let (b, mut skeleton) = dressed();
        let count = |s: &Skeleton| worn_by(s, &b).pictures.len();
        let before = count(&skeleton);
        skeleton.names.push("Bip01 Neck1".into());
        skeleton.parents.push(Some(0));
        skeleton.locals.push(Transform::IDENTITY);
        skeleton.bind.push(Transform { translation: [0.0, 0.0, 78.0], ..Transform::IDENTITY });
        let made = worn_by(&skeleton, &b);
        assert_eq!(made.pictures.len(), before + 2, "one from ahead and one from behind");
        // How many dots of its picture, as they are shared out, a unit of the surface gets.
        let fine = |t: &[u32; 3]| {
            let v = t.map(|i| &made.body.vertices[i as usize]);
            let (p, share) = (&made.pictures[v[0].texture - 2], made.shares[v[0].texture - 2]);
            let on = v.map(|v| [v.uv[0] * p.width as f32, v.uv[1] * p.height as f32]);
            let dots = ((on[1][0] - on[0][0]) * (on[2][1] - on[0][1]) - (on[1][1] - on[0][1]) * (on[2][0] - on[0][0])).abs();
            let scale = (p.width * p.height) as f32 / share / extent(&made, v[0].texture);
            dots / length(cross(sub(v[1].position, v[0].position), sub(v[2].position, v[0].position))).max(1e-3) / scale
        };
        let of = |range: std::ops::Range<f32>| {
            let mut all: Vec<f32> = made.body.triangles.iter().zip(&made.body.tri_tags).filter(|(t, tag)| **tag == 0 && t.iter().all(|&i| { let p = made.body.vertices[i as usize].position; range.contains(&p[2]) && p[0].hypot(p[1]) > 8.0 })).map(|(t, _)| fine(t)).collect();
            all.sort_by(f32::total_cmp);
            all
        };
        let (near, far) = (of(62.0..90.0), of(40.0..58.0));
        assert!(near.len() > 4 && far.len() > 4, "{} {}", near.len(), far.len());
        assert!(near[near.len() / 2] > 1.5 * far[far.len() / 2], "near {near:?} far {far:?}");
        // What faces neither way is not drawn out to a line.
        assert!(near[0] > 0.3 * far[far.len() / 2], "{near:?}");
        // And it shows what is there: the strap's colour at its height, all round.
        let strap = painted(&made, |v, tag| tag == 0 && v.iter().all(|v| v.position[2] < 72.0));
        let blue = strap.iter().filter(|(p, c)| (57.5..60.5).contains(&p[2]) && p[0].hypot(p[1]) > 7.0 && !(c[2] > 120 && c[0] < 90)).count();
        assert_eq!(blue, 0, "places on the strap that are not blue");
    }

    /// The surface that a picture shows, in square units.
    fn extent(made: &Wrapped, texture: usize) -> f32 {
        made.body.triangles.iter().filter(|t| made.body.vertices[t[0] as usize].texture == texture).map(|t| { let p = t.map(|i| made.body.vertices[i as usize].position); length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / 2.0 }).sum()
    }

    /// 55.16 and 55.18. A hood is filled from its top down to its rim, and that is below the chin: the face would be behind it.
    #[test]
    fn a_hood_leaves_the_face_bare_that_the_game_shows() {
        let (b, skeleton) = crate::worn::tests::hooded();
        let cloth = Image::from_fn(16, 16, |_, _| [90, 90, 120, 255]);
        let paints = [Some(Paint { image: &cloth, skin: false })];
        let is = |t: usize, g: Group| b.vertices[b.triangles[t][0] as usize].group == g;
        let tag = |t: usize| b.tri_tags[t];
        let (lid, hat, inside) = (|t: usize| is(t, Group::Face), |t: usize| is(t, Group::Rest) && tag(t) == 2, |t: usize| is(t, Group::Rest) && tag(t) != 2);
        let of = |f: &dyn Fn(usize) -> bool| (0..b.triangles.len()).filter(|&t| f(t)).collect::<Vec<_>>();
        let face = Face::new(&b, &of(&lid), &of(&hat), &of(&|t| is(t, Group::Rest)), &|_, _| false).unwrap();
        let make = |open: bool| wrap(&b, &inside, &hat, &lid, &skeleton, &[vec![Transform::IDENTITY]], 300, 1, &paints, &|v| v.position, open).unwrap().body;
        let (closed, open) = (make(false), make(true));
        let (before, after) = (face.wrong(&[&closed]), face.wrong(&[&open]));
        assert!(before[0] > 0.5 && before[1] > 0.5, "the fault is there to be found: {before:?}");
        assert!(after[0] < 0.1 && after[1] < 0.01 && after[2] < 0.1, "{after:?}");
        assert!(open.triangles.len() <= 300, "{}", open.triangles.len());
        assert!(open.vertices.iter().filter(|v| v.holds.len() == 1).all(|v| length(sub(v.holds[0].2, v.position)) < 1e-3));
        assert_eq!(pieces(&open, |v| v.texture > 0).1, 0, "it is closed");
    }

    /// 55.21. Hat and goggles in one lump hide the eyes. Made apart one looks through the glass at them, and frame, strap and brim are where they were.
    #[test]
    fn one_looks_through_goggles_that_are_worn_with_a_hat() {
        let (b, skeleton, picture) = crate::worn::tests::goggled(0.0);
        let paints = [Some(Paint { image: &picture, skin: false })];
        let is = |t: usize, g: Group| b.vertices[b.triangles[t][0] as usize].group == g;
        let (lid, hat, inside) = (|t: usize| is(t, Group::Face), |t: usize| is(t, Group::Rest) && b.tri_tags[t] == 2, |t: usize| is(t, Group::Rest) && b.tri_tags[t] != 2);
        let made = wrap(&b, &inside, &hat, &lid, &skeleton, &[vec![Transform::IDENTITY]], 300, 1, &paints, &|v| v.position, true).unwrap();
        // What one sees first from a place outside: how far it is, and the colour there.
        let look = |from: V3, way: V3| -> Option<(f32, [u8; 4])> {
            let of = &made.body;
            of.triangles.iter().filter_map(|t| {
                let v = t.map(|i| &of.vertices[i as usize]);
                let (far, w) = crate::worn::ray(from, way, &v.map(|v| v.position)).filter(|h| h.0 > 0.0)?;
                let i = &made.pictures[v[0].texture - 1];
                let [x, y] = std::array::from_fn(|k| { let n = [i.width, i.height][k]; (((0..3).map(|c| v[c].uv[k] * w[c]).sum::<f32>() * n as f32) as u32).min(n - 1) });
                Some((far, i.rgba[(y * i.width + x) as usize]))
            }).filter(|h| h.1[3] >= 128).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let red = |c: [u8; 4]| c[0] > 150 && c[1] < 60;
        for x in [-2.5, 2.5] {
            let seen = look([x, 40.0, 111.4], [0.0, -1.0, 0.0]);
            assert!(seen.is_none_or(|s| 40.0 - s.0 < 7.0), "an eye is at 7.2, and before it is {seen:?}");
            assert!(look([x, 40.0, 109.8], [0.0, -1.0, 0.0]).is_some_and(|s| red(s.1)), "the frame below it");
        }
        assert!(look([0.0, 40.0, 111.4], [0.0, -1.0, 0.0]).is_some_and(|s| red(s.1)), "the frame between them");
        for x in [-40.0f32, 40.0] { assert!(look([x, 0.5, 111.3], [-x.signum(), 0.0, 0.0]).is_some_and(|s| red(s.1)), "the strap at the side") }
        assert!(look([0.0, 40.0, 113.6], [0.0, -1.0, 0.0]).is_some_and(|s| !red(s.1) && 40.0 - s.0 > 11.0), "the brim, above them");
        assert!(made.body.triangles.len() <= 300, "{}", made.body.triangles.len());
        assert!(made.body.vertices.iter().filter(|v| v.holds.len() == 1).all(|v| length(sub(v.holds[0].2, v.position)) < 1e-3));
    }

    /// 55.20. A brim low over the eyes covers more than the game's when it is made coarser; it stays the hat that it was, whole, and is not cut like a hood.
    #[test]
    fn a_hat_with_a_brim_is_made_as_ever() {
        let (b, skeleton) = crate::worn::tests::hatted();
        let cloth = Image::from_fn(16, 16, |_, _| [90, 90, 120, 255]);
        let paints = [Some(Paint { image: &cloth, skin: false })];
        let is = |t: usize, g: Group| b.vertices[b.triangles[t][0] as usize].group == g;
        let tag = |t: usize| b.tri_tags[t];
        let (lid, hat, inside) = (|t: usize| is(t, Group::Face), |t: usize| is(t, Group::Rest) && tag(t) == 2, |t: usize| is(t, Group::Rest) && tag(t) != 2);
        let of = |f: &dyn Fn(usize) -> bool| (0..b.triangles.len()).filter(|&t| f(t)).collect::<Vec<_>>();
        assert!(stands_out(&b, &of(&lid), &of(&hat)) > BRIM);
        let (hood, _) = crate::worn::tests::hooded();
        let on = |g: Group| (0..hood.triangles.len()).filter(|&t| hood.vertices[hood.triangles[t][0] as usize].group == g && hood.tri_tags[t] == 2).collect::<Vec<_>>();
        assert!(stands_out(&hood, &on(Group::Face), &on(Group::Rest)) < BRIM, "a hood that is a wide scarf below the chin has no brim");
        let make = |open: bool| wrap(&b, &inside, &hat, &lid, &skeleton, &[vec![Transform::IDENTITY]], 300, 1, &paints, &|v| v.position, open).unwrap().body;
        let face = Face::new(&b, &of(&lid), &of(&hat), &of(&|t| is(t, Group::Rest)), &|_, _| false).unwrap();
        let (before, after) = (make(false), make(true));
        assert!(face.wrong(&[&before])[0] > WRONG[0].0, "it does cover a bare forehead: {:?}", face.wrong(&[&before]));
        let worn = |b: &Body| {
            let mut all: Vec<[[i32; 3]; 3]> = (0..b.triangles.len()).filter(|&t| b.tri_tags[t] == 2).map(|t| b.triangles[t].map(|i| b.vertices[i as usize].position.map(|x| (x * 1000.0).round() as i32))).collect();
            all.sort_unstable();
            all
        };
        assert!(!worn(&before).is_empty());
        assert_eq!(worn(&before), worn(&after));
    }

    /// A hood, and over it a helmet with a block before it as goggles are, which stands out by 3 units: the hood blue, the helmet with stripes
    /// every 2 units, dark inside.
    fn helmeted() -> (Body, Skeleton) {
        let mut b = Body::default();
        let mut tube = |low: f32, high: f32, wide: &dyn Fn(f32, f32) -> f32, texture: usize, group: Group, holds: usize| {
            const ROUND: u32 = 48;
            let rings = ((high - low) / 0.5) as u32;
            let first = b.vertices.len() as u32;
            for (ring, i) in (0..=rings).flat_map(|r| (0..=ROUND).map(move |i| (r, i))) {
                let (a, z) = (i as f32 / ROUND as f32 * std::f32::consts::TAU, low + ring as f32 * (high - low) / rings as f32);
                let r = wide(a, z);
                let p = [r * a.cos(), r * a.sin(), z];
                let hold = if holds == 1 { vec![(1, 1.0, p)] } else { vec![(1, 0.8, p), (0, 0.2, p)] };
                b.vertices.push(Vertex { position: p, drawn: p, normal: [a.cos(), a.sin(), 0.0], uv: [i as f32 / ROUND as f32, z / 4.0], color: [1.0; 3], texture, holds: hold, group, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            for (ring, i) in (0..rings).flat_map(|r| (0..ROUND).map(move |i| (r, i))) {
                let c = first + ring * (ROUND + 1) + i;
                b.triangles.extend([[c, c + 1, c + ROUND + 1], [c + 1, c + ROUND + 2, c + ROUND + 1]]);
                b.tri_tags.extend([2; 2]);
            }
        };
        let dome = |z: f32| (1.0 - ((z - 112.0) / 14.0).powi(2)).max(0.0).sqrt() * 8.5;
        let block = |a: f32, z: f32| if (117.0..=121.0).contains(&z) && a.sin() > 0.75 { 3.0 } else { 0.0 };
        tube(98.0, 124.5, &|_, z| if z > 112.0 { dome(z) - 1.6 } else { 6.9 }, 0, Group::Rest, 2);
        tube(112.0, 126.0, &|a, z| dome(z) + block(a, z), 1, Group::Rest, 1);
        tube(112.0, 125.0, &|_, z| dome(z) - 0.8, 2, Group::Rest, 1);
        // A hood is closed by the head in it and by a body below it.
        for (z, up) in [(98.0, -1.0), (124.5, 1.0)] {
            let first = b.vertices.len() as u32;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let r = if up < 0.0 { 4.9 } else { 2.0 };
                let p = [x * r, y * r, z];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, up], uv: [0.5; 2], texture: 0, holds: vec![(1, 0.8, p), (0, 0.2, p)], ..b.vertices[0].clone() });
            }
            b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            b.tri_tags.extend([2; 2]);
        }
        (b, Skeleton { names: vec!["Bip01".into(), "Bip01 Head".into()], parents: vec![None, Some(0)], locals: vec![Transform::IDENTITY; 2], bind: vec![Transform::IDENTITY; 2] })
    }

    /// 55.27. From one place in its middle a helmet that stands out before the forehead is seen along its surface: a row of texels was pulled long over
    /// it. And a hood under it took its colours from the helmet's inside.
    #[test]
    fn what_is_worn_on_a_head_is_not_pulled_long_and_has_its_own_colours() {
        let (b, skeleton) = helmeted();
        let plain = |c: [u8; 4]| Image::from_fn(16, 16, |_, _| c);
        let (hood, lining) = (plain([40, 60, 200, 255]), plain([10, 10, 10, 255]));
        let stripes = Image::from_fn(16, 32, |_, y| if y / 16 == 0 { [220, 220, 220, 255] } else { [150, 40, 30, 255] });
        let paints = [Some(Paint { image: &hood, skin: false }), Some(Paint { image: &stripes, skin: false }), Some(Paint { image: &lining, skin: false })];
        let texture = |t: usize| b.vertices[b.triangles[t][0] as usize].texture;
        let made = wrap(&b, &|t| texture(t) == 0, &|t| texture(t) != 0, &|_| false, &skeleton, &[vec![Transform::IDENTITY; 2]], 300, 3, &paints, &|v| v.position, false).unwrap();
        let (mut all, mut long, mut few) = (0.0f32, 0.0f32, 0.0f32);
        let (mut below, mut blue) = (0, 0);
        for t in &made.body.triangles {
            let v = t.map(|i| &made.body.vertices[i as usize]);
            let i = &made.pictures[v[0].texture - 3];
            if i.width <= 8 { continue }
            let [most, least] = texels(&v.map(|v| v.position), &v.map(|v| [v.uv[0] * i.width as f32, v.uv[1] * i.height as f32]));
            let area = length(cross(sub(v[1].position, v[0].position), sub(v[2].position, v[0].position))) / 2.0;
            all += area;
            if most > 3.0 * least { long += area }
            if least < 3.0 { few += area }
            for w in [[0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]] {
                let mix = |f: &dyn Fn(&Vertex) -> f32| (0..3).map(|i| f(v[i]) * w[i]).sum::<f32>();
                let c = i.rgba[(mix(&|v| v.uv[1]) * (i.height - 1) as f32) as usize * i.width as usize + (mix(&|v| v.uv[0]) * (i.width - 1) as f32) as usize];
                if (100.0..109.0).contains(&mix(&|v| v.position[2])) { below += 1; blue += i32::from(c[2] > 120 && c[0] < 100) }
            }
        }
        assert!(below > 20, "there is no hood in it: {below}");
        println!("{all:.0} square units; {:.0} % pulled long, {:.0} % with fewer than 3 texels a unit; {blue} of {below} places of the hood are blue", long / all * 100.0, few / all * 100.0);
        assert!(long < all * 0.02, "{:.0} % of it is three times as long one way as the other", long / all * 100.0);
        assert!(few < all * 0.05, "{:.0} % of it has fewer than 3 texels a unit", few / all * 100.0);
        assert!(blue * 20 >= below * 19, "{blue} of {below} places of the hood have its colour");
    }

    /// 55.27. Goggles stand out: seen from ahead there is another place of them behind a point of the skin than seen from the side. Where the two pictures
    /// met there was a step in them.
    #[test]
    fn a_place_has_the_same_colour_in_both_pictures_that_meet_there() {
        let apart = |a: V3, b: V3| length(sub(a, b));
        let (mut before, mut now) = (0.0f32, 0.0f32);
        for i in 0..20_000 {
            // Evenly over a ball.
            let (z, a) = (1.0 - (i as f32 + 0.5) / 10_000.0, i as f32 * 2.399_963);
            let r = (1.0 - z * z).sqrt();
            let p = [r * a.cos(), r * a.sin(), z];
            let q = unit([p[0] + 0.004, p[1] - 0.003, p[2] + 0.002]);
            let side = |p: V3| (0..SIX.len()).max_by(|&a, &b| dot(p, SIX[a].0).total_cmp(&dot(p, SIX[b].0))).unwrap();
            let straight = |p: V3| unit(std::array::from_fn(|k| p[k] + SIX[side(p)].0[k]));
            before = before.max(apart(straight(p), straight(q)));
            now = now.max(apart(toward(p), toward(q)));
        }
        println!("two places that are 0.005 apart are looked at from ways that are {before:.2} apart, each from its side; now {now:.3}");
        assert!(before > 0.5, "the fault is not in it: {before}");
        assert!(now < 0.05, "{now}");
        assert!(dot(toward(SIX[0].0), SIX[0].0) > 0.999 && toward(unit([-0.3, 0.9, 0.1]))[1] > 0.95, "from ahead one looks from ahead");
    }

    /// Texels a unit on a triangle, the way it has the most and the way it has the fewest.
    fn texels(p: &[V3; 3], q: &[[f32; 2]; 3]) -> [f32; 2] {
        let (e, f) = (sub(p[1], p[0]), sub(p[2], p[0]));
        let (x, n) = (unit(e), cross(e, f));
        let y = unit(cross(n, x));
        let (ex, fx, fy) = (dot(e, x), dot(f, x), dot(f, y));
        if ex.abs() < 1e-4 || fy.abs() < 1e-4 { return [1.0; 2] }
        let a: [f32; 2] = std::array::from_fn(|k| (q[1][k] - q[0][k]) / ex);
        let c: [f32; 2] = std::array::from_fn(|k| ((q[2][k] - q[0][k]) - a[k] * fx) / fy);
        let (aa, cc, ac) = (a[0] * a[0] + a[1] * a[1], c[0] * c[0] + c[1] * c[1], a[0] * c[0] + a[1] * c[1]);
        let root = ((aa - cc).powi(2) / 4.0 + ac * ac).sqrt();
        [((aa + cc) / 2.0 + root).sqrt(), ((aa + cc) / 2.0 - root).max(0.0).sqrt()]
    }

    #[test]
    fn hips_at_the_edge_of_a_body_are_no_place_outside_the_grid() {
        let (b, mut skeleton) = dressed();
        for side in ["L", "R"] {
            skeleton.names.push(format!("Bip01 {side} Thigh"));
            skeleton.parents.push(Some(0));
            skeleton.locals.push(Transform::IDENTITY);
            skeleton.bind.push(Transform { translation: [100.0, 100.0, 40.0], ..Transform::IDENTITY });
        }
        let skin = Image::from_fn(16, 16, |_, _| [200, 150, 100, 255]);
        let paints = [Some(Paint { image: &skin, skin: false }), Some(Paint { image: &skin, skin: false })];
        let lid = |t: usize| b.vertices[b.triangles[t][0] as usize].group == Group::Face;
        let made = wrap(&b, &|t| !lid(t), &|_| false, &lid, &skeleton, &[vec![Transform::IDENTITY; 3]], 160, 2, &paints, &|v| v.position, false).unwrap();
        assert_eq!(pieces(&made.body, |_| true), (1, 0));
    }

    #[test]
    fn extract_tri_range_remaps_vertices_and_keeps_tags() {
        let mut b = Body::default();
        for x in 0..4 {
            let p = [x as f32, 0.0, 0.0];
            b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
        }
        b.triangles = vec![[0, 1, 2], [2, 3, 0]];
        b.tri_tags = vec![1, 2];
        let hat = extract_tri_range(&b, 1, 2);
        assert_eq!(hat.triangles.len(), 1);
        assert_eq!(hat.vertices.len(), 3);
        assert_eq!(hat.tri_tags, vec![2]);
        assert!(hat.triangles[0].iter().all(|&i| (i as usize) < hat.vertices.len()));
    }

    #[test]
    fn around_keeps_seam_triangle_compact() {
        let uv = around([[0.95, 0.0], [0.05, 0.0], [0.02, 0.5]], 0.8);
        let (min_u, max_u) = uv.iter().fold((f32::MAX, f32::MIN), |e, p| (e.0.min(p[0]), e.1.max(p[0])));
        assert!(max_u - min_u < 0.2 && min_u >= 0.8 - 0.5, "expected compact seam span near seam 0.8, got [{min_u}, {max_u}]");
    }

    /// 55.36.
    #[test]
    fn unlike_distinguishes_matching_and_different_limbs() {
        let a = Image::from_fn(8, 8, |_, _| [100, 120, 140, 255]);
        let same = Image::from_fn(8, 8, |_, _| [104, 122, 138, 255]);
        let diff = Image::from_fn(8, 8, |_, _| [20, 200, 40, 255]);
        assert!(unlike(&a, &same) < SAME, "near-identical limbs should share");
        assert!(unlike(&a, &diff) > SAME, "distinct limbs must stay separate");
        // One arm has a band of an eighth of its length: on the average that is little.
        let [bare, band] = [0, 4].map(|wide| Image::from_fn(8, 32, |_, y| if y < wide { [190, 200, 210, 255] } else { [100, 120, 140, 255] }));
        assert!(unlike(&bare, &band) > SAME, "a band on one arm must not be lost");
        // Where one ends higher there is flesh: that says nothing about the sleeves.
        let end = Image::from_fn(8, 32, |_, y| if y < 4 { MEAT } else { [100, 120, 140, 255] });
        assert!(unlike(&bare, &end) < SAME, "both sleeves are the same");
    }

    #[test]
    fn turns_expands_idle_space_without_excess_distortion() {
        let mut pieces = vec![
            Piece { image: Image::from_fn(16, 16, |x, y| [(x * 16) as u8, (y * 16) as u8, 80, 255]), low: [0.0; 2], high: [1.0; 2], weight: 1.0 },
        ];
        let _ = turns(&mut pieces, &[0], 64, 32);
        let (w, h) = (pieces[0].image.width as f32, pieces[0].image.height as f32);
        assert!(w >= 16.0 && h >= 16.0 && (w / h).max(h / w) <= 1.65, "unexpected resized piece {w}x{h}");
    }

    /// 55.40. A cape is dark inside, and its two sides are in one place: one sees the outer one.
    #[test]
    fn cloth_has_the_colour_of_the_side_that_one_sees() {
        let mut b = Body::default();
        for (x, out, texture) in [(0.5, 1.0, 1), (0.55, -1.0, 0)] {
            let first = b.vertices.len() as u32;
            for (y, z) in [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)] {
                let p = [x, y, z];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [out, 0.0, 0.0], uv: [0.5; 2], color: [1.0; 3], texture, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            b.tri_tags.extend([0; 2]);
        }
        let [inside, outside] = [[40, 30, 20, 255], [200, 190, 150, 255]].map(|c| Image::from_fn(8, 8, |_, _| c));
        let paints = [Some(Paint { image: &inside, skin: false }), Some(Paint { image: &outside, skin: false })];
        let all = Found::new(&b, b.triangles.clone(), BOX);
        let n = [1.0, 0.0, 0.0];
        let got = seen([0.0, 0.0, 0.0], n, n, &all, None, &paints, 255, false);
        assert!(got[0] > 150, "{got:?}");
        // From behind it is the other one.
        let back = seen([1.0, 0.0, 0.0], n.map(|v| -v), n.map(|v| -v), &all, None, &paints, 255, false);
        assert!(back[0] < 90, "{back:?}");
    }

    /// 55.39. Skin under cloth and in a narrow seam has the colour of the cloth, and between two straps its own.
    #[test]
    fn close_cloth_hides_poking_and_seam_skin_without_covering_bare_chest() {
        let mut b = Body::default();
        let mut quad = |y0: f32, y1: f32, z0: f32, z1: f32, x: f32, texture: usize| {
            let first = b.vertices.len() as u32;
            for (y, z) in [(y0, z0), (y1, z0), (y1, z1), (y0, z1)] {
                let p = [x, y, z];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [1.0, 0.0, 0.0], uv: [0.5; 2], color: [1.0; 3], texture, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            b.tri_tags.extend([0; 2]);
        };
        // Skin wall at x = 10; poking skin patch at x = 11.2 over cloth at x = 10.6; 1.0u cloth seam gap at z in 58..59; bare chest at z = 72.
        quad(-5.0, 5.0, 40.0, 80.0, 10.0, 0);
        quad(-3.0, 3.0, 50.0, 58.0, 10.6, 1);
        quad(-3.0, 3.0, 59.0, 66.0, 10.6, 1);
        quad(-1.5, 1.5, 52.0, 55.0, 11.2, 0);
        // And two straps, with three units of bare skin between them.
        quad(-3.0, 3.0, 42.0, 44.0, 10.6, 1);
        quad(-3.0, 3.0, 47.0, 49.0, 10.6, 1);
        let skin = Image::from_fn(8, 8, |_, _| [220, 160, 120, 255]);
        let cloth_img = Image::from_fn(8, 8, |_, _| [30, 60, 200, 255]);
        let paints = [Some(Paint { image: &skin, skin: true }), Some(Paint { image: &cloth_img, skin: false })];
        let all = Found::new(&b, b.triangles.clone(), BOX);
        let cloth = Found::new(&b, b.triangles.iter().copied().filter(|t| b.vertices[t[0] as usize].texture == 1).collect(), BOX);
        let n = [1.0, 0.0, 0.0];
        let poking = seen([10.5, 0.0, 53.5], n, n, &all, Some(&cloth), &paints, 255, false);
        let seam = seen([10.5, 0.0, 58.5], n, n, &all, Some(&cloth), &paints, 255, false);
        let bare = seen([10.0, 0.0, 72.0], n, n, &all, Some(&cloth), &paints, 255, false);
        assert!(poking[2] > 150 && poking[0] < 80, "poking skin leaked through cloth: {poking:?}");
        assert!(seam[2] > 150 && seam[0] < 80, "narrow seam gap leaked skin: {seam:?}");
        assert!(bare[0] > 180 && bare[2] < 150, "bare chest was overwritten by cloth: {bare:?}");
        for z in [44.8, 45.5, 46.2] {
            let between = seen([10.5, 0.0, z], n, n, &all, Some(&cloth), &paints, 255, false);
            assert!(between[0] > 180 && between[2] < 150, "{z}: bare skin between two straps was overwritten by cloth: {between:?}");
        }
    }

    #[test]
    fn seen_blends_soft_non_skin_alpha_over_skin() {
        let mut b = Body::default();
        let mut quad = |x: f32, texture: usize| {
            let first = b.vertices.len() as u32;
            for (y, z) in [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)] {
                let p = [x, y, z];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [1.0, 0.0, 0.0], uv: [0.5; 2], color: [1.0; 3], texture, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            b.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            b.tri_tags.extend([2; 2]);
        };
        quad(0.0, 0); // skin [200, 160, 120, 255]
        quad(0.4, 1); // soft brow card [20, 10, 10, 128] (~50% alpha)
        quad(0.8, 2); // very soft lash edge [0, 0, 0, 64] (~25% alpha)
        let skin = Image::from_fn(8, 8, |_, _| [200, 160, 120, 255]);
        let brow = Image::from_fn(8, 8, |_, _| [20, 10, 10, 128]);
        let lash = Image::from_fn(8, 8, |_, _| [0, 0, 0, 64]);
        let paints = [Some(Paint { image: &skin, skin: true }), Some(Paint { image: &brow, skin: false }), Some(Paint { image: &lash, skin: false })];
        let all = Found::new(&b, b.triangles.clone(), BOX);
        let n = [1.0, 0.0, 0.0];
        let got = seen([0.0, 0.0, 0.0], n, n, &all, None, &paints, 255, false);
        // Expected: lash 0.25 over (brow 0.5 over skin 200) -> ~0.75 * (0.5*20 + 0.5*200) = ~82 R (not 20 solid bar or 200 dropped!).
        assert!(got[0] >= 62 && got[0] <= 105, "expected blended brow+lash over skin (~82 R), got {got:?}");
    }
}
