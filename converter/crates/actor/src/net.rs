//! Heads drawn once for everybody: `heads/*.net`. All heads of people in the game share one fine net and one layout, so a net of few
//! triangles over it fits each of them, and what the shaping, the mouth and the lids do to a point of the fine net they do to the same
//! point here. A file holds only numbers: which points stay, how far they stand off the skin, which triangles they make.

use crate::worn::ray;
use crate::maths::{cross, length, sub, V3};
use crate::reduce::{Body, Group, Vertex};
use gamedata::{turn, Transform};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Net {
    /// Points and triangles of the fine net that it is drawn on, and `mark` of it.
    pub of: (usize, usize, u64),
    /// Triangles of one half; the other is its image.
    pub triangles: Vec<[u32; 3]>,
    /// How far a point stands off the skin, in units, along the normal there.
    pub lifts: BTreeMap<u32, f32>,
    /// Two points at one place, on both sides of where the layout is cut.
    pub cuts: Vec<[u32; 2]>,
}

/// A number that is another one for another net or another layout. The order in which a triangle names its corners does not matter.
pub fn mark(uvs: &[[f32; 2]], triangles: &[[u32; 3]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut take = |v: u32| for b in v.to_le_bytes() { h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3) };
    uvs.iter().flatten().for_each(|v| take((v + 0.0).to_bits()));
    for t in triangles { let mut t = *t; t.sort_unstable(); t.into_iter().for_each(&mut take) }
    h
}

/// Lines of `n` (points, triangles and mark of the fine net), `l` (point, thousandths of a unit), `c` (two points) and `t` (three points).
pub fn read(text: &str) -> Result<Net, String> {
    let mut out = Net::default();
    for (at, line) in text.lines().enumerate().filter(|l| !l.1.is_empty() && !l.1.starts_with('#')) {
        let wrong = || format!("line {} of a net is not understood: {line}", at + 1);
        let mut words = line.split_whitespace();
        let what = words.next().ok_or_else(wrong)?;
        let n: Vec<i128> = words.map(|w| w.parse().map_err(|_| wrong())).collect::<Result<_, _>>()?;
        let point = |k: usize| n.get(k).and_then(|v| u32::try_from(*v).ok()).filter(|v| (*v as usize) < out.of.0).ok_or_else(wrong);
        match (what, n.len()) {
            ("n", 3) => out.of = (usize::try_from(n[0]).map_err(|_| wrong())?, usize::try_from(n[1]).map_err(|_| wrong())?, u64::try_from(n[2]).map_err(|_| wrong())?),
            ("l", 2) if n[1].abs() <= 1000 => { let p = point(0)?; out.lifts.insert(p, n[1] as f32 / 1000.0); }
            ("c", 2) => { let c = [point(0)?, point(1)?]; out.cuts.push(c) }
            ("t", 3) => { let t = [point(0)?, point(1)?, point(2)?]; out.triangles.push(t) }
            _ => return Err(wrong()),
        }
    }
    if out.triangles.is_empty() { return Err("a net without triangles".into()) }
    Ok(out)
}

/// Our nets: one of 636 triangles for who is talked to, one of 404 for who is met, and one of 190 for a crowd, whose lips are one skin.
pub fn all() -> &'static [Net; 3] {
    static NETS: OnceLock<[Net; 3]> = OnceLock::new();
    NETS.get_or_init(|| [include_str!("heads/talk.net"), include_str!("heads/middle.net"), include_str!("heads/far.net")].map(|t| read(t).expect("our own nets can be read")))
}

/// Those that a body can have, the largest first. A mouth that opens needs its hole, one that never does needs none.
pub fn of(crowd: bool) -> &'static [Net] { if crowd { &all()[2..] } else { &all()[..2] } }

fn area(p: [[f32; 2]; 3]) -> f32 { (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]) }

fn shares(p: [[f32; 2]; 3], at: [f32; 2]) -> [f32; 3] {
    let all = area(p);
    let (b, c) = (area([at, p[1], p[2]]) / all, area([p[0], at, p[2]]) / all);
    [b, c, 1.0 - b - c]
}

fn unit(v: V3) -> V3 { let l = length(v).max(1e-9); v.map(|x| x / l) }

fn mix(b: [f32; 3], of: [V3; 3]) -> V3 { std::array::from_fn(|k| (0..3).map(|i| b[i] * of[i][k]).sum()) }

/// Puts the net in the place of a body's face. `uvs` and `fine`: layout and triangles of the head's file; `bind`: the bones while nothing moves.
/// `false`, and nothing is changed, when this is not the head the net was drawn on: then somebody has brought another one.
pub fn put(body: &mut Body, uvs: &[[f32; 2]], fine: &[[u32; 3]], net: &Net, bind: &[Transform]) -> bool {
    if (uvs.len(), fine.len(), mark(uvs, fine)) != net.of { return false }
    let of_face = |i: usize| body.vertices[body.triangles[i][0] as usize].group == Group::Face && body.tri_tags.get(i).is_none_or(|t| t & 24 == 0);
    let own: Vec<usize> = (0..body.triangles.len()).filter(|&i| of_face(i)).collect();
    let Some(first) = own.iter().flat_map(|&i| body.triangles[i]).min() else { return false };
    let tags: Vec<u32> = own.iter().filter_map(|&i| body.tri_tags.get(i).copied()).collect();
    if own.len() != fine.len() || tags.windows(2).any(|t| t[0] != t[1]) || own.iter().zip(fine).any(|(&i, t)| body.triangles[i] != t.map(|v| v + first)) { return false }
    let head = first as usize..first as usize + uvs.len();
    let Some(of) = body.vertices.get(head.clone()) else { return false };
    let Some(image) = of.iter().map(|v| v.other.map(|o| (o.0 as usize).wrapping_sub(first as usize)).filter(|o| *o < uvs.len())).collect::<Option<Vec<usize>>>() else { return false };

    let right = net.triangles.iter().map(|t| t.map(|i| image[i as usize] as u32));
    let mut triangles: Vec<[u32; 3]> = net.triangles.iter().copied().chain(right).collect();
    // As the file has them: a mirror turns its image over.
    let turn_of = |t: &[u32; 3]| area(t.map(|i| uvs[i as usize])) > 0.0;
    let ahead = fine.iter().filter(|t| turn_of(t)).count() * 2 > fine.len();
    triangles.iter_mut().filter(|t| turn_of(t) != ahead).for_each(|t| t.swap(1, 2));

    // One place is one point, on both sides of a cut and, where the layout is cut in the middle, of the two halves.
    let mut place: Vec<usize> = (0..uvs.len()).collect();
    let mut same = |a: usize, b: usize| { let (a, b) = (place[a].min(place[b]), place[a].max(place[b])); place.iter_mut().filter(|p| **p == b).for_each(|p| *p = a) };
    net.cuts.iter().for_each(|c| same(c[0] as usize, c[1] as usize));
    let mut out: BTreeMap<usize, V3> = BTreeMap::new();
    for (i, v) in of.iter().enumerate() { let s = out.entry(place[i]).or_default(); (0..3).for_each(|k| s[k] += v.normal[k]) }

    // The normals that between the points are nearest to the fine head's: what the skin has right at a point is often a small dent of its own.
    let corners: Vec<[[f32; 2]; 3]> = triangles.iter().map(|t| t.map(|i| uvs[i as usize])).collect();
    let boxes: Vec<[f32; 4]> = corners.iter().map(|p| { let side = |k: usize| p.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v[k]), a.1.max(v[k]))); let (u, v) = (side(0), side(1)); [u.0, u.1, v.0, v.1] }).collect();
    let mut near: BTreeMap<usize, BTreeMap<usize, f32>> = BTreeMap::new();
    let mut sums: BTreeMap<usize, V3> = BTreeMap::new();
    for t in fine {
        let v = t.map(|i| &of[i as usize]);
        let size = length(cross(sub(v[1].position, v[0].position), sub(v[2].position, v[0].position)));
        for b in [[1.0 / 3.0; 3], [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0], [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0], [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0]] {
            let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|i| b[i] * uvs[t[i] as usize][k]).sum());
            let covers = |i: &usize| boxes[*i][0] <= uv[0] && uv[0] <= boxes[*i][1] && boxes[*i][2] <= uv[1] && uv[1] <= boxes[*i][3];
            let on = (0..triangles.len()).filter(covers).map(|i| (i, shares(corners[i], uv))).find(|s| s.1.iter().all(|s| *s >= -1e-3));
            let Some((i, s)) = on else { continue };
            let n = unit(mix(b, v.map(|v| v.normal)));
            let q = triangles[i].map(|i| place[i as usize]);
            for a in 0..3 {
                let to = sums.entry(q[a]).or_default();
                (0..3).for_each(|k| to[k] += n[k] * s[a] * size);
                for c in 0..3 { *near.entry(q[a]).or_default().entry(q[c]).or_default() += s[a] * s[c] * size }
            }
        }
    }
    let mut light: BTreeMap<usize, V3> = near.keys().map(|p| (*p, unit(out[p]))).collect();
    for _ in 0..12 {
        for (p, row) in &near {
            let own = row[p];
            if own <= 1e-7 { continue }
            let mut to = sums[p];
            for (q, w) in row.iter().filter(|x| x.0 != p) { let l = light[q]; (0..3).for_each(|k| to[k] -= l[k] * w) }
            let skin = unit(out[p]);
            light.insert(*p, std::array::from_fn(|k| to[k] / (own * 1.05) + skin[k] * 0.05 / 1.05));
        }
    }
    let mut lift: BTreeMap<usize, f32> = BTreeMap::new();
    for (&i, &l) in &net.lifts { for i in [i as usize, image[i as usize]] { lift.insert(place[i], l); } }

    let used: BTreeSet<usize> = triangles.iter().flatten().map(|i| *i as usize).collect();
    // Skin right under hair, a hood or a hat lies deeper: they are reduced by themselves, and it would come through them.
    // Not a rim: the neck goes on in the body, and what moves lies on something.
    let mut sides: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    for t in &triangles { for k in 0..3 { let (a, b) = (place[t[k] as usize], place[t[(k + 1) % 3] as usize]); *sides.entry([a.min(b), a.max(b)]).or_default() += 1 } }
    let edges: Vec<[usize; 2]> = sides.into_iter().filter(|s| s.1 == 1).map(|s| s.0).collect();
    let rim: BTreeSet<usize> = edges.iter().flatten().copied().collect();
    // The neck's is the lowest of the rims.
    let high = |p: usize| body.vertices[first as usize + p].position[2];
    let mut neck: BTreeSet<usize> = rim.iter().copied().min_by(|a, b| high(*a).total_cmp(&high(*b))).into_iter().collect();
    while let Some(next) = edges.iter().find(|e| neck.contains(&e[0]) != neck.contains(&e[1])) { neck.extend(next) }
    let worn = |of: &[Group]| -> Vec<[V3; 3]> { body.triangles.iter().enumerate().filter(|(i, t)| of.contains(&body.vertices[t[0] as usize].group) && body.tri_tags.get(*i).is_none_or(|t| t & 24 == 0))
        .map(|(_, t)| t.map(|i| body.vertices[i as usize].position)).collect() };
    let lies_under = |p: V3, n: V3, over: &[[V3; 3]], far: &std::ops::Range<f32>| over.iter().any(|t| ray(p, n, t).is_some_and(|(at, _)| far.contains(&at)));
    let (over, cloth) = (worn(&[Group::Hair, Group::Rest]), worn(&[Group::Rest]));
    // Well under cloth, that is with everything around it, still deeper: what is worn is made anew in cells.
    // At the edge of the hair it stays where it is: more of the skin would lie behind it.
    let (mut well, mut some): (BTreeSet<usize>, BTreeSet<usize>) = (out.keys().copied().collect(), out.keys().copied().collect());
    for t in &triangles {
        let v = t.map(|i| &body.vertices[first as usize + i as usize]);
        let n = unit(std::array::from_fn(|k| v.iter().map(|v| v.normal[k]).sum()));
        for (set, over, far) in [(&mut well, &cloth, &WELL_COVERED), (&mut some, &over, &WELL_COVERED)] {
            let all = [[1.0 / 3.0; 3], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]].iter().all(|b| lies_under(mix(*b, v.map(|v| v.position)), n, over, far));
            if !all { t.iter().for_each(|i| { set.remove(&place[*i as usize]); }) }
        }
    }
    for &i in &used {
        let v = &body.vertices[first as usize + i];
        let n = unit(out[&place[i]]);
        if !rim.contains(&place[i]) && well.contains(&place[i]) { lift.insert(place[i], -WELL_DEEPER); continue }
        if !rim.contains(&place[i]) && some.contains(&place[i]) && v.shift.iter().all(|s| length(*s) < 1e-3) && lies_under(v.position, n, &over, &COVERED) { lift.insert(place[i], -DEEPER); }
    }
    for i in used {
        let v = &mut body.vertices[first as usize + i];
        v.keep = true;
        if let Some(l) = light.get(&place[i]) { v.normal = unit(*l) }
        let n = unit(out[&place[i]]);
        if neck.contains(&place[i]) {
            // Both sides of a neck are reduced by themselves, so the head's goes on a little under that of the body.
            let down = unit([n[0] * n[2], n[1] * n[2], n[2] * n[2] - 1.0]);
            shift(v, std::array::from_fn(|k| down[k] * INTO_BODY - n[k] * INTO_BODY * 0.2), bind);
            continue;
        }
        let Some(&high) = lift.get(&place[i]) else { continue };
        shift(v, n.map(|x| x * high), bind);
    }
    let gone: BTreeSet<usize> = own.into_iter().collect();
    let tagged = body.tri_tags.len() == body.triangles.len();
    let mut at = 0..;
    body.triangles.retain(|_| !gone.contains(&at.next().expect("endless")));
    if tagged {
        let mut at = 0..;
        body.tri_tags.retain(|_| !gone.contains(&at.next().expect("endless")));
        body.tri_tags.extend(vec![tags[0]; triangles.len()]);
    }
    body.triangles.extend(triangles.iter().map(|t| t.map(|i| i + first)));
    body.compact();
    true
}

/// Moves a point of a body that has not been posed yet.
fn shift(v: &mut Vertex, by: V3, bind: &[Transform]) {
    (0..3).for_each(|k| { v.position[k] += by[k]; v.drawn[k] += by[k] });
    for h in &mut v.holds {
        let own = bind[h.0].inverse();
        let to = turn(&own.rotation, by).map(|x| x * own.scale);
        (0..3).for_each(|k| h.2[k] += to[k]);
    }
}

/// What is so far over the skin, in units, covers it, and it lies so much deeper there.
const COVERED: std::ops::Range<f32> = -0.05..0.8;
const DEEPER: f32 = 0.25;
/// The same for skin with cloth over everything around it.
const WELL_COVERED: std::ops::Range<f32> = -0.05..1.5;
const WELL_DEEPER: f32 = 0.8;
/// How far the neck's rim goes down into the body, in units: the net's rim and the body's are nowhere so far from each other.
const INTO_BODY: f32 = 0.4;
