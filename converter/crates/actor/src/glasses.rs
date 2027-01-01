//! Glasses that are worn with a hat (55.21). Filled up like a hat they would be one lump with its brim, and what one looks through would be a
//! blot. They become a band before the eyes instead, with a picture that is open where the game's glass is.

use crate::maths::{V3, length, sub};
use crate::reduce::{Body, Group, Vertex};
use crate::worn::ray;
use gamedata::Skeleton;
use room::Image;
use std::collections::{BTreeMap, HashMap};

/// Pieces of the band before the eyes, and one more on each side where a strap goes on.
const PIECES: usize = 4;
/// How far round the head a strap is made, in radians from ahead: there an ear and the hair hide it.
const ROUND: f32 = 1.7;
/// A strap gets so much less of the picture than what is before the eyes.
const STRAP: f32 = 0.4;
/// Texels for a unit, before the sheet is packed; and rays for a texel, each way.
const TEXELS: f32 = 6.0;
const RAYS: usize = 3;
/// How much higher or lower than the glass a wire of glasses may go.
const HIGHER: f32 = 0.6;
/// How far the band stands off what the game has there: between two of its edges it is flat.
const OFF: f32 = 0.15;

/// Of what is worn on a head the triangles of glasses: a piece that hangs together, lies ahead of the middle of the `skin`, is no wider than it and
/// covers both eyes; and what lies no higher and no lower than that: its strap. The first says how many are of the piece itself.
pub fn find(body: &Body, worn: &[usize], skin: &[usize]) -> Option<(Vec<usize>, Vec<usize>)> {
    let range = |of: &mut dyn Iterator<Item = V3>| of.fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (std::array::from_fn(|k| l[k].min(p[k])), std::array::from_fn(|k| h[k].max(p[k]))));
    let places = |of: &[usize]| range(&mut of.iter().flat_map(|&t| body.triangles[t]).map(|i| body.vertices[i as usize].position));
    let eyes = range(&mut body.triangles.iter().flatten().map(|&i| &body.vertices[i as usize]).filter(|v| v.group == Group::Eye).map(|v| v.position));
    let head = places(skin);
    if eyes.0[0] > eyes.1[0] || head.0[0] > head.1[0] { return None }
    let pieces: Vec<(Vec<usize>, (V3, V3))> = pieces(body, worn).into_iter().map(|p| { let r = places(&p); (p, r) }).collect();
    let is_glass = |(low, high): &(V3, V3)| {
        low[1] > (head.0[1] + head.1[1]) / 2.0 && low[0] > head.0[0] && high[0] < head.1[0] && low[0] < eyes.0[0] && high[0] > eyes.1[0] && low[2] < eyes.0[2] && high[2] > eyes.1[2]
    };
    // One piece, or, of wires, several with one picture that lie before the eyes together.
    let picture = |p: &(Vec<usize>, (V3, V3))| body.vertices[body.triangles[p.0[0]][0] as usize].texture;
    let ahead = |(low, high): &(V3, V3)| low[1] > (head.0[1] + head.1[1]) / 2.0 && low[2] < eyes.1[2] + HIGHER && high[2] > eyes.0[2];
    let together = |of: &[usize]| of.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), &i| { let (a, b) = pieces[i].1; (std::array::from_fn(|k| l[k].min(a[k])), std::array::from_fn(|k| h[k].max(b[k]))) });
    let at = pieces.iter().position(|p| is_glass(&p.1)).map(|i| vec![i]).or_else(|| (0..pieces.len()).find_map(|i| {
        let all: Vec<usize> = (0..pieces.len()).filter(|&j| picture(&pieces[j]) == picture(&pieces[i]) && ahead(&pieces[j].1)).collect();
        is_glass(&together(&all)).then_some(all)
    }))?;
    let (low, high) = together(&at);
    let loose = if at.len() > 1 { HIGHER } else { 0.0 };
    let of = |f: &dyn Fn(usize) -> bool| -> Vec<usize> { pieces.iter().enumerate().filter(|(i, _)| f(*i)).flat_map(|(_, p)| p.0.iter().copied()).collect() };
    Some((of(&|i| at.contains(&i)), of(&|i| !at.contains(&i) && pieces[i].1.0[2] >= low[2] - loose && pieces[i].1.1[2] <= high[2] + loose)))
}

/// What hangs together by its places and has one picture.
fn pieces(body: &Body, of: &[usize]) -> Vec<Vec<usize>> {
    fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i] } i }
    let mut up: Vec<usize> = (0..of.len()).collect();
    let mut at: HashMap<(usize, [u32; 3]), usize> = HashMap::new();
    for (i, &t) in of.iter().enumerate() {
        for v in body.triangles[t].map(|v| &body.vertices[v as usize]) {
            let j = *at.entry((v.texture, v.position.map(|x| (x + 0.0).to_bits()))).or_insert(i);
            let (a, b) = (root(&mut up, i), root(&mut up, j));
            up[a.max(b)] = a.min(b);
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &t) in of.iter().enumerate() { out.entry(root(&mut up, i)).or_default().push(t) }
    out.into_values().collect()
}

/// The band in the place of the glasses `front` and their `strap`, and its picture. `colour`: what a triangle shows at a place, with nothing where one looks through.
pub fn band(body: &Body, front: &[usize], strap: &[usize], skin: &[usize], skeleton: &Skeleton, colour: &dyn Fn(usize, [f32; 3]) -> Option<V3>) -> Option<(Body, Image)> {
    let corners = |&i: &usize| (i, body.triangles[i].map(|v| body.vertices[v as usize].position));
    let [skin, own]: [Vec<(usize, [V3; 3])>; 2] = [skin.iter().map(corners).collect(), front.iter().chain(strap).map(corners).collect()];
    let ends = |of: &[(usize, [V3; 3])], k: usize| of.iter().flat_map(|t| t.1).fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
    let middle = [0, 1].map(|k| { let (a, b) = ends(&skin, k); (a + b) / 2.0 });
    let (before, behind) = own.split_at(front.len());
    let (low, high) = ends(before, 2);
    let turn = |p: V3| (p[0] - middle[0]).atan2(p[1] - middle[1]);
    let (left, right) = before.iter().flat_map(|t| t.1).map(turn).fold((f32::MAX, f32::MIN), |a, t| (a.0.min(t), a.1.max(t)));
    let out = |turn: f32| -> V3 { [turn.sin(), turn.cos(), 0.0] };
    const FAR: f32 = 40.0;
    // From outside to the middle of the head: everything hit, the outermost first, as far as the skin.
    let hits = |turn: f32, z: f32| -> Vec<(f32, usize, [f32; 3])> {
        let way = out(turn);
        let from = [middle[0] + way[0] * FAR, middle[1] + way[1] * FAR, z];
        let hit = |t: &(usize, [V3; 3])| ray(from, way.map(|v| -v), &t.1).filter(|(d, _)| (0.0..FAR).contains(d)).map(|(d, w)| (FAR - d, t.0, w));
        let mut all: Vec<_> = own.iter().filter_map(hit).collect();
        if all.is_empty() { return all }
        let bare = skin.iter().filter_map(hit).map(|h| h.0).fold(0.0, f32::max);
        all.retain(|h| h.0 > bare - OFF);
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    };
    // Its edges: how far round, how far out below and above, from where to where.
    let find = |turn: f32, z: (f32, f32), n: usize| (0..n).filter_map(|k| hits(turn, z.0 + (z.1 - z.0) * (k as f32 + 0.5) / n as f32).first().map(|h| h.0)).reduce(f32::max);
    // A wire is thin.
    let far = |turn: f32, z: (f32, f32)| find(turn, z, 8).or_else(|| find(turn, z, 64));
    let mut edges: Vec<(f32, f32, V3, V3)> = vec![];
    let put = |turn: f32, z: (f32, f32), r: (f32, f32)| { let way = out(turn); [(z.0, r.0), (z.1, r.1)].map(|(z, r)| [middle[0] + way[0] * (r + OFF), middle[1] + way[1] * (r + OFF), z]) };
    let half = (low + high) / 2.0;
    let mut along = 0.0;
    for k in 0..=PIECES {
        let t = left + (right - left) * k as f32 / PIECES as f32;
        // At its very ends a ray goes by.
        let inner = t.clamp(left + (right - left) * 0.03, right - (right - left) * 0.03);
        let (a, b) = (far(inner, (low, half)), far(inner, (half, high)));
        let r = (a.or(b)?, b.or(a)?);
        let [p, q] = put(t, (low, high), r);
        if let Some(last) = edges.last() { along += (length(sub(p, last.2)) + length(sub(q, last.3))) / 2.0 }
        edges.push((t, along, p, q));
    }
    let (thin, thick) = ends(behind, 2);
    let side = |t: f32| far(t, (thin, thick)).map(|r| put(t, (thin, thick), (r, r)));
    if let (false, Some([a, b]), Some([c, d])) = (behind.is_empty() || left < -ROUND || right > ROUND, side(-ROUND), side(ROUND)) {
        let first = edges[0];
        let long = length(sub(a, first.2)) * STRAP;
        edges.iter_mut().for_each(|e| e.1 += long);
        edges.insert(0, (-ROUND, 0.0, a, b));
        let last = edges[edges.len() - 1];
        edges.push((ROUND, last.1 + length(sub(c, last.2)) * STRAP, c, d));
    }
    // The picture is as high as all that is on it: past its end it would begin again.
    let (low, high) = edges.iter().fold((low, high), |a, e| (a.0.min(e.2[2]), a.1.max(e.3[2])));
    let long = edges[edges.len() - 1].1;
    // What is there at all of a wire is seen: else it would be in pieces.
    let wires = pieces(body, front).len() > 1;
    let size = [long, high - low].map(|v| ((v * TEXELS).ceil() as u32).clamp(4, 256));
    let picture = Image::from_fn(size[0], size[1], |x, y| {
        let (mut sum, mut n, mut all) = ([0.0f32; 3], 0, 0);
        for (i, j) in (0..RAYS).flat_map(|i| (0..RAYS).map(move |j| (i, j))) {
            let at = |v: u32, i: usize, n: u32| (v as f32 + (i as f32 + 0.5) / RAYS as f32) / n as f32;
            let u = at(x, i, size[0]) * long;
            let e = edges.windows(2).find(|e| u <= e[1].1).unwrap_or(&edges[edges.len() - 2..]);
            let turn = e[0].0 + (e[1].0 - e[0].0) * (u - e[0].1) / (e[1].1 - e[0].1).max(1e-6);
            all += 1;
            if let Some(c) = hits(turn, low + (high - low) * at(y, j, size[1])).iter().find_map(|h| colour(h.1, h.2)) {
                (0..3).for_each(|k| sum[k] += c[k]);
                n += 1;
            }
        }
        let c = sum.map(|v| (v / n.max(1) as f32).round().clamp(0.0, 255.0) as u8);
        [c[0], c[1], c[2], if 2 * n >= all || wires && n > 0 { 255 } else if n > 0 { 1 } else { 0 }]
    });
    let mut made = Body::default();
    let bones: Vec<usize> = body.vertices[body.triangles[front[0]][0] as usize].holds.iter().map(|h| h.0).collect();
    let bone = *bones.first()?;
    for (turn, along, p, q) in &edges {
        for p in [p, q] {
            let holds = vec![(bone, 1.0, skeleton.bind[bone].inverse().place(*p))];
            made.vertices.push(Vertex { position: *p, drawn: *p, normal: out(*turn), uv: [along / long, (p[2] - low) / (high - low)], color: [1.0; 3], holds, texture: 0, group: Group::Rest, keep: true, shift: [[0.0; 3]; 2], other: None });
        }
    }
    for i in (0..edges.len() as u32 - 1).map(|i| 2 * i) { made.triangles.extend([[i, i + 1, i + 3], [i, i + 3, i + 2]]) }
    // As all others face outwards.
    let t = made.triangles[0].map(|i| made.vertices[i as usize].position);
    let n = crate::maths::cross(sub(t[1], t[0]), sub(t[2], t[0]));
    if crate::maths::dot(n, made.vertices[0].normal) < 0.0 { made.triangles.iter_mut().for_each(|t| t.swap(1, 2)) }
    Some((made, holes(picture)))
}

/// What is open gets the colour of what is next to it: when the picture is made smaller, that is mixed in.
fn holes(mut i: Image) -> Image {
    let (w, h) = (i.width as i32, i.height as i32);
    let open: Vec<bool> = i.rgba.iter().map(|c| c[3] < 255).collect();
    i.rgba.iter_mut().filter(|c| c[3] == 1).for_each(|c| c[3] = 255);
    while i.rgba.iter().any(|c| c[3] != 0) && i.rgba.iter().any(|c| c[3] == 0) {
        let old = i.rgba.clone();
        for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
            let at = (y * w + x) as usize;
            if old[at][3] != 0 { continue }
            let near: Vec<[u8; 4]> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dy)| (0..w).contains(&(x + dx)) && (0..h).contains(&(y + dy))).map(|(dx, dy)| old[((y + dy) * w + x + dx) as usize]).filter(|c| c[3] != 0).collect();
            if !near.is_empty() { i.rgba[at] = std::array::from_fn(|k| (near.iter().map(|c| u32::from(c[k])).sum::<u32>() / near.len() as u32) as u8) }
        }
    }
    i.rgba.iter_mut().zip(open).for_each(|(c, open)| c[3] = if open { 0 } else { 255 });
    i
}

/// A shape with up to eight straight sides: for each the direction it faces, in radians, and how far it is from `middle`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sides { middle: [f32; 2], sides: [(f32, f32); 8] }

/// How many texels a wire is broad.
const WIRE: f32 = 1.4;
/// So far away a side is none.
const NONE: f32 = 1000.0;

impl Sides {
    /// How far outside a place is: along the side that is passed the most. Less than nothing inside.
    fn off(&self, x: f32, y: f32) -> f32 { self.sides.iter().map(|(a, d)| (x - self.middle[0]) * a.cos() + (y - self.middle[1]) * a.sin() - d).fold(f32::MIN, f32::max) }
    /// How much of a texel is inside. Between two texels the console mixes that, and draws what has at least one half: a straight line.
    fn part(&self, x: f32, y: f32) -> f32 { (0.5 - self.off(x, y)).clamp(0.0, 1.0) }
    /// Around those places, with its sides in eight directions.
    fn around(of: &[[f32; 2]]) -> Sides {
        let middle = [0, 1].map(|k| of.iter().map(|p| p[k]).sum::<f32>() / of.len() as f32);
        let sides = std::array::from_fn(|k| { let a = k as f32 * std::f32::consts::FRAC_PI_4; (a, of.iter().map(|p| (p[0] - middle[0]) * a.cos() + (p[1] - middle[1]) * a.sin()).fold(0.0, f32::max) + 0.5) });
        Sides { middle, sides }
    }
    /// The one that is `wrong` the least: each side is moved and turned as long as that helps.
    fn nearest(mut self, wrong: &dyn Fn(&Sides) -> f32) -> Sides {
        let mut least = wrong(&self);
        for step in [2.0f32, 1.0, 0.5, 0.25] {
            loop {
                let old = least;
                for (k, by, turn) in (0..8).flat_map(|k| [(k, step, 0.0), (k, -step, 0.0), (k, 0.0, step * 0.15), (k, 0.0, -step * 0.15), (k, step, step * 0.15), (k, -step, -step * 0.15), (k, step, -step * 0.15), (k, -step, step * 0.15)]) {
                    let mut e = self;
                    if e.sides[k].1 >= NONE { continue }
                    e.sides[k] = (e.sides[k].0 + turn, e.sides[k].1 + by);
                    let n = wrong(&e);
                    if n + 1e-4 < least { (self, least) = (e, n) }
                }
                if old - least < 1e-3 { break }
            }
        }
        self
    }
}

/// The picture of glasses as it lies on the finished sheet, `at` that place and of that `size`: both openings get the same straight sides, one
/// the image of the other, and the frame around them too. A rim that is cut texel by texel looks frayed near by. Left as it is where there
/// are no two openings that are alike. What is on an edge is open in part (55.23).
pub fn straighten(sheet: &mut Image, at: [usize; 2], size: [usize; 2]) -> bool {
    // The picture was made smaller: a wire is only a part of its texels by now, and with one half as the limit it has gaps.
    [128, 64, 32].into_iter().any(|limit| straight(sheet, at, size, limit))
}

/// The same, where what is closed less than `limit` of 255 is open.
fn straight(sheet: &mut Image, at: [usize; 2], size: [usize; 2], limit: u8) -> bool {
    // Along the glasses is x, however the picture was laid.
    let (lies, wide) = (size[0] >= size[1], sheet.width as usize);
    let (w, h) = if lies { (size[0] as i32, size[1] as i32) } else { (size[1] as i32, size[0] as i32) };
    let place = |x: i32, y: i32| { let (x, y) = if lies { (x, y) } else { (y, x) }; (at[1] + y as usize) * wide + at[0] + x as usize };
    let inside = |x: i32, y: i32| (0..w).contains(&x) && (0..h).contains(&y);
    let all: Vec<(i32, i32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect();
    let i = |x: i32, y: i32| (y * w + x) as usize;
    let old: Vec<[u8; 4]> = all.iter().map(|&(x, y)| sheet.rgba[place(x, y)]).collect();
    let open = |x: i32, y: i32| old[i(x, y)][3] < limit;
    let round = |p: (i32, i32)| (0..9).map(move |k| (p.0 + k % 3 - 1, p.1 + k / 3 - 1));
    // The openings: what is open and has no way out.
    let mut of = vec![0; old.len()];
    let mut holes: Vec<Vec<(i32, i32)>> = vec![];
    for &(x, y) in &all {
        if of[i(x, y)] != 0 || !open(x, y) { continue }
        let name = holes.len() + 1;
        of[i(x, y)] = name;
        let mut own = vec![(x, y)];
        let mut next = 0;
        while let Some(&(x, y)) = own.get(next) {
            next += 1;
            for (x, y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)].into_iter().filter(|p| inside(p.0, p.1) && open(p.0, p.1)) {
                if of[i(x, y)] == 0 { of[i(x, y)] = name; own.push((x, y)) }
            }
        }
        holes.push(own);
    }
    let closed_in = |h_: &&Vec<(i32, i32)>| h_.iter().all(|p| p.0 > 0 && p.1 > 0 && p.0 < w - 1 && p.1 < h - 1);
    let mut two: Vec<&Vec<(i32, i32)>> = holes.iter().filter(closed_in).collect();
    two.sort_by_key(|h| std::cmp::Reverse(h.len()));
    let [one, two, ..] = two[..] else { return false };
    if two.len() * 2 < one.len() || two.len() < 6 { return false }
    let middle = |of: &[(i32, i32)]| of.iter().map(|p| p.0 as f32).sum::<f32>() / of.len() as f32;
    let (left, right) = if middle(one) < middle(two) { (one, two) } else { (two, one) };
    if left.iter().map(|p| p.0).max() >= right.iter().map(|p| p.0).min() { return false }
    // `turned - x` is the same place on the other side.
    let turned = middle(left) + middle(right);
    let near = |x: i32| (x as f32).min(turned - x as f32);
    // How much of each texel is open: of an opening, and of everything around the glasses.
    let names = [of[i(left[0].0, left[0].1)], of[i(right[0].0, right[0].1)]];
    let glass: Vec<f32> = all.iter().map(|&p| if round(p).any(|q| inside(q.0, q.1) && names.contains(&of[i(q.0, q.1)])) { 1.0 - f32::from(old[i(p.0, p.1)][3]) / 255.0 } else { 0.0 }).collect();
    let body: Vec<f32> = all.iter().zip(&glass).map(|(p, g)| (f32::from(old[i(p.0, p.1)][3]) / 255.0 + g).min(1.0)).collect();
    let both: Vec<[f32; 2]> = left.iter().chain(right).map(|p| [near(p.0), p.1 as f32]).collect();
    let hole = Sides::around(&both).nearest(&|e| all.iter().zip(&glass).map(|(p, g)| (e.part(near(p.0), p.1 as f32) - g).abs()).sum());
    // The frame is as broad as it is under the openings, and has its own sides from there on. Towards the nose it has none: there is the other half.
    let usual = |mut of: Vec<i32>| { of.sort_unstable(); of.get(of.len() / 2).copied() };
    let low = |x: i32| { let y = both.iter().map(|p| p[1] as i32).max().unwrap_or(0); (y + 1..h).take_while(|&y| !open(x, y)).count() as i32 };
    let Some(broad) = usual(left.iter().chain(right).map(|p| low(p.0)).collect()).filter(|b| *b > 0) else { return false };
    let first = both.iter().fold(f32::MAX, |a, p| a.min(p[0])) - broad as f32;
    // What is closed beside the frame is a strap: from where to where, in parts of texels too.
    let rows = |from: i32, to: i32| {
        let one = |x: i32| { let (n, m) = (0..h).map(|y| (y as f32, f32::from(old[i(x, y)][3]) / 255.0)).fold((0.0, 0.0), |a, (y, c)| (a.0 + c, a.1 + c * y)); [m / n, n] };
        let all: Vec<[f32; 2]> = (from.max(0)..to.min(w)).filter(|&x| (0..h).any(|y| !open(x, y))).map(one).collect();
        let usual = |k: usize| { let mut of: Vec<f32> = all.iter().map(|r| r[k]).collect(); of.sort_unstable_by(f32::total_cmp); of.get(of.len() / 2).copied() };
        let (middle, thick) = (usual(0)?, usual(1)?);
        Some([middle - thick / 2.0, middle + thick / 2.0])
    };
    // A wire is as thin as can be drawn without gaps, both arms are one line at the same height, and a bar over the nose holds the glasses.
    let wire = broad <= 2;
    let line = |r: [f32; 2]| { let y = ((r[0] + r[1]) / 2.0).round(); [y - 0.5, y + 0.5] };
    let mut straps = [rows(0, first as i32 - 1), rows((turned - first) as i32 + 2, w)];
    if let ([Some(a), Some(b)], true) = (straps, wire) { straps = [Some(line([a[0].min(b[0]), a[1].max(b[1])])); 2] }
    let part = |r: Option<[f32; 2]>, y: i32| r.map_or(0.0, |r| (r[1].min(y as f32 + 0.5) - r[0].max(y as f32 - 0.5)).clamp(0.0, 1.0));
    let strap = |x: i32, y: i32| if near(x) < hole.middle[0] { part(straps[usize::from(x as f32 > turned / 2.0)], y) } else { 0.0 };
    let inner = both.iter().fold(0.0f32, |a, p| a.max(p[0]));
    let bar = if wire { rows(inner as i32 + 2, (turned - inner) as i32).map(line) } else { None };
    let mut frame = hole;
    for s in &mut frame.sides { s.1 = if wire { s.1 + WIRE } else if s.0.cos() > 0.9 || s.0.cos() > 0.5 && s.0.sin() < 0.0 { NONE } else { s.1 + broad as f32 } }
    if !wire { frame = frame.nearest(&|e| all.iter().zip(&body).filter(|(p, _)| near(p.0) >= first - 2.0 && !(near(p.0) < first + 1.0 && strap(p.0, p.1) > 0.0)).map(|(p, b)| (e.part(near(p.0), p.1 as f32) - b).abs()).sum()) }
    let bar = |x: i32, y: i32| if near(x) > inner { part(bar, y) } else { 0.0 };

    // How far each closed place was from an opening: along the rim its colour goes on without strokes.
    let mut was = vec![i32::MAX; old.len()];
    let mut line: Vec<(i32, i32)> = left.iter().chain(right).copied().collect();
    line.iter().for_each(|p| was[i(p.0, p.1)] = 0);
    for step in 1..=broad {
        let mut next = vec![];
        for (x, y) in line.iter().flat_map(|p| round(*p)).filter(|p| inside(p.0, p.1) && !open(p.0, p.1)) {
            if was[i(x, y)] == i32::MAX { was[i(x, y)] = step; next.push((x, y)) }
        }
        line = next;
    }
    // The colour so many texels from the glass, of what is near along the rim. Next to it the lighter third: there is metal, between dark lines
    // that are finer than a texel.
    let rim = |x: i32, y: i32, step: i32| -> Option<[f32; 3]> {
        const REACH: i32 = 5;
        let mut like: Vec<[u8; 4]> = (-REACH..=REACH).flat_map(|b| (-REACH..=REACH).map(move |a| (x + a, y + b))).filter(|p| inside(p.0, p.1) && was[i(p.0, p.1)] == step).map(|p| old[i(p.0, p.1)]).collect();
        like.sort_by_key(|c| c[..3].iter().map(|v| u32::from(*v)).sum::<u32>());
        let of = &like[if step == 1 { like.len() * 2 / 3 } else { 0 }..];
        (!of.is_empty()).then(|| std::array::from_fn(|k| of.iter().map(|c| f32::from(c[k])).sum::<f32>() / of.len() as f32))
    };
    for &(x, y) in &all {
        let off = hole.off(near(x), y as f32);
        let mut c = old[i(x, y)];
        if off < broad as f32 {
            let far = (off + 0.6).clamp(1.0, broad as f32);
            let (a, b) = (rim(x, y, far as i32), rim(x, y, (far as i32 + 1).min(broad)));
            if let (Some(a), Some(b)) = (a.or(b), b.or(a)) { (0..3).for_each(|k| c[k] = (a[k] + (b[k] - a[k]) * far.fract()).round() as u8) }
        } else if open(x, y) && strap(x, y) > 0.0 {
            if let Some(q) = (0..h).filter(|&q| !open(x, q)).min_by_key(|q| (q - y).abs()) { c = old[i(x, q)] }
        }
        let shut = (1.0 - hole.part(near(x), y as f32)).min(frame.part(near(x), y as f32).max(strap(x, y)).max(bar(x, y)));
        // A trace is left where it is next to an edge: what is open at all has no colour, and that would be mixed in.
        c[3] = ((shut * 15.0).round() as u8 * 17).max(if off > -1.5 { 2 } else { 0 });
        sheet.rgba[place(x, y)] = c;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worn::tests::{goggled, hatted, hooded, of, spectacles};

    /// Two round openings in a frame, all edges frayed by a texel here and there, and a strap on both sides. `turn`: lying on its side.
    fn frayed(turn: bool) -> Image {
        let [w, h] = [44i32, 15];
        let fray = |x: i32, y: i32| ((x * 7 + y * 13) % 5 == 0) as i32 as f32 * 0.9;
        let at = move |x: i32, y: i32| {
            let r = |c: f32| (((x as f32 - c) / 8.0).powi(2) + ((y as f32 - 7.0) / 5.0).powi(2)).sqrt();
            let near = r(12.0).min(r(31.0)) + fray(x, y) / 8.0;
            let strap = (5..=8).contains(&y) && !(8..36).contains(&x);
            let shut = near > 0.75 && (near < 1.2 || strap || (12..32).contains(&x) && (3..=9).contains(&y));
            [if shut { 200 } else { 60 }, 90, (4 * x) as u8, if shut { 255 } else { 0 }]
        };
        if turn { Image::from_fn(h as u32, w as u32, |x, y| at(y as i32, x as i32)) } else { Image::from_fn(w as u32, h as u32, |x, y| at(x as i32, y as i32)) }
    }

    /// 55.23.
    #[test]
    fn the_glass_has_straight_edges_and_both_are_alike() {
        // As the console mixes four texels, and draws what has at least one half.
        let seen = |i: &Image, turn: bool, x: f32, y: f32| {
            let (x, y) = if turn { (y, x) } else { (x, y) };
            let at = |a: f32, b: f32| f32::from(i.rgba[(b as u32 * i.width + a as u32) as usize][3]);
            let (a, b, p, q) = (x.floor(), y.floor(), x.fract(), y.fract());
            (at(a, b) * (1.0 - p) + at(a + 1.0, b) * p) * (1.0 - q) + (at(a, b + 1.0) * (1.0 - p) + at(a + 1.0, b + 1.0) * p) * q >= 127.5
        };
        // Where the glass of a half begins, on the way down.
        let edge = |i: &Image, turn: bool, from: f32, by: f32| -> Vec<f32> { (0..61).map(|k| 4.0 + k as f32 * 0.1).map(|y| (0..450).map(|n| n as f32 * 0.02).find(|n| seen(i, turn, from + n * by, y)).unwrap_or(9.0)).collect() };
        // How often its slope changes: what goes in and out is frayed.
        let bends = |e: &[f32]| { let s: Vec<f32> = e.windows(6).map(|w| w[5] - w[0]).collect(); s.windows(6).filter(|w| w[5] - w[0] < -0.25).count() };
        for turn in [false, true] {
            let before = frayed(turn);
            let mut i = before.clone();
            assert!(straighten(&mut i, [0, 0], [before.width as usize, before.height as usize]));
            let area = |i: &Image| (0..300).flat_map(|y| (0..860).map(move |x| (x as f32 * 0.05, y as f32 * 0.0466))).filter(|&(x, y)| (3.0..11.0).contains(&y) && ((x - 12.0).abs() < 6.5 || (x - 31.0).abs() < 6.5) && !seen(i, turn, x, y)).count();
            let (was, now) = (area(&before), area(&i));
            assert!(was.abs_diff(now) * 8 < was, "as large as before: {was} and {now}");
            // From the middle of the glass outwards.
            let sides = [(12.0f32, -1.0f32), (12.0, 1.0), (31.0, -1.0), (31.0, 1.0)];
            let bent = |i: &Image| -> usize { sides.iter().map(|&(from, by)| bends(&edge(i, turn, from, by).iter().map(|v| -v).collect::<Vec<_>>())).sum() };
            assert!(bent(&before) > 12, "the shape was straight already: {}", bent(&before));
            assert_eq!(bent(&i), 0, "an edge goes in and out");
            let (l, r) = (edge(&i, turn, 12.0, -1.0), edge(&i, turn, 31.0, 1.0));
            assert!(l.iter().zip(&r).all(|(l, r)| (l - r).abs() < 0.8), "one is the image of the other: {l:?} {r:?}");
            // What shows has the frame's colour, and nothing of the glass's.
            assert!(i.rgba.iter().filter(|c| c[3] > 127).filter(|c| c[0] > 130).count() * 10 > i.rgba.iter().filter(|c| c[3] > 127).count() * 9);
        }
        let mut plain = Image::from_fn(20, 8, |_, _| [9, 9, 9, 255]);
        assert!(!straighten(&mut plain, [0, 0], [20, 8]) && plain.rgba.iter().all(|c| *c == [9, 9, 9, 255]), "no glass, no change");
    }

    /// 55.21. Goggles before both eyes with their strap, and nothing else: no brim, no hood, no goggles that are worn on the hat.
    #[test]
    fn only_what_is_before_both_eyes_is_glasses() {
        let found = |b: &Body| {
            let worn: Vec<usize> = of(b, Group::Rest).into_iter().filter(|&t| b.tri_tags[t] == 2).collect();
            find(b, &worn, &of(b, Group::Face)).map(|(front, strap)| (front.len(), strap.len()))
        };
        assert_eq!(found(&goggled(0.0).0), Some((48, 80)));
        assert_eq!(found(&goggled(5.0).0), None, "worn on the hat");
        assert_eq!(found(&hatted().0), None);
        assert_eq!(found(&hooded().0), None);
        // A hat is not needed for it.
        let mut b = goggled(0.0).0;
        let hat = of(&hatted().0, Group::Rest).into_iter().filter(|&t| b.tri_tags[t] == 2).count();
        let first = b.tri_tags.len() - 48 - 80 - of(&b, Group::Rest).iter().filter(|&&t| b.tri_tags[t] == 0).count() - hat;
        b.triangles.drain(first..first + hat);
        b.tri_tags.drain(first..first + hat);
        assert_eq!(found(&b), Some((48, 80)));
    }

    /// 55.21, 55.23. Two rims, a bar and two arms, all of thin wire and none hanging together with another; the arms go higher than the rims.
    #[test]
    fn glasses_of_wire_are_whole_and_leave_the_eyes_free() {
        let (b, skeleton) = spectacles();
        let (worn, skin): (Vec<usize>, _) = (of(&b, Group::Rest).into_iter().filter(|&t| b.tri_tags[t] == 2).collect(), of(&b, Group::Face));
        let (front, strap) = find(&b, &worn, &skin).expect("glasses");
        assert_eq!((pieces(&b, &front).len(), pieces(&b, &strap).len(), front.len() + strap.len()), (3, 2, worn.len()));
        let (made, picture) = band(&b, &front, &strap, &skin, &skeleton, &|_, _| Some([200.0, 20.0, 20.0])).expect("a band");
        assert_eq!(made.triangles.len(), 12);
        assert!(made.vertices.iter().flat_map(|v| v.uv).all(|v| (0.0..=1.0).contains(&v)), "past the picture's end it begins again");
        // On a sheet it is smaller.
        let half = [picture.width / 2, picture.height / 2 + 1];
        let (mut sheet, _) = room::sheet::pack(&[room::sheet::Piece { image: picture, low: [0.0; 2], high: [1.0; 2], weight: 1.0 }], half[0], half[1]).unwrap();
        assert!(straighten(&mut sheet, [0, 0], half.map(|v| v as usize)));
        let shut = |x: f32, z: f32| {
            // Where a ray from ahead meets the band, and what is there in the picture.
            let Some((_, t, w)) = made.triangles.iter().filter_map(|t| ray([x, 60.0, z], [0.0, -1.0, 0.0], &t.map(|i| made.vertices[i as usize].position)).map(|(d, w)| (d, t, w))).min_by(|a, b| a.0.total_cmp(&b.0)) else { return false };
            let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|c| made.vertices[t[c] as usize].uv[k] * w[c]).sum());
            let [u, v] = [(uv[0] * half[0] as f32) as u32, (uv[1] * half[1] as f32) as u32];
            sheet.rgba[(v.min(half[1] - 1) * half[0] + u.min(half[0] - 1)) as usize][3] >= 128
        };
        let rows = |x: f32| (0..60).map(|k| 109.6 + 0.055 * k as f32).map(|z| shut(x, z)).collect::<Vec<_>>();
        for x in [-2.5f32, 2.5] {
            let down = rows(x);
            assert!(!shut(x, 111.2), "the eye is behind something");
            assert!(down[..30].contains(&true) && down[30..].contains(&true), "a rim has a gap at {x}");
        }
        assert!(rows(0.0).contains(&true), "nothing over the nose");
    }
}
