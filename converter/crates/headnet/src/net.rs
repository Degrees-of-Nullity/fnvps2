//! What all heads share: the halves, the cuts, and the rings of eyes and mouth.

use crate::heads::Heads;
use actor::maths::{length, sub};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub struct Net {
    /// Each point's image on the other half; itself in the middle.
    pub image: Vec<usize>,
    /// The first point at the same place that moves alike: the two sides of a cut are one place. Of one half and the middle.
    pub place: Vec<usize>,
    /// In the middle, also behind, where the layout is cut.
    pub middle: Vec<bool>,
    /// Triangles of the half with `u` below one half, and the one that lies across the middle.
    pub half: Vec<[usize; 3]>,
    pub across: Vec<[usize; 3]>,
    /// How many edges a point is from a border of the skin at an eye, at the mouth, and at the neck (`usize::MAX`: far).
    pub from_eye: Vec<usize>,
    pub from_mouth: Vec<usize>,
    pub neck: Vec<bool>,
}

pub fn edges(triangles: &[[usize; 3]], place: impl Fn(usize) -> usize) -> BTreeMap<[usize; 2], usize> {
    let mut out = BTreeMap::new();
    for t in triangles { for k in 0..3 { let (a, b) = (place(t[k]), place(t[(k + 1) % 3])); *out.entry([a.min(b), a.max(b)]).or_default() += 1 } }
    out
}

pub fn net(h: &Heads) -> Net {
    let n = h.uvs.len();
    let mean = |k: usize, i: usize| h.people.iter().map(|p| p.places[i][k]).sum::<f32>() / h.people.len() as f32;
    let form: Vec<[f32; 3]> = (0..n).map(|i| [0, 1, 2].map(|k| mean(k, i))).collect();
    let axis = 0.4993;
    let image: Vec<usize> = (0..n).map(|i| {
        let (p, uv) = ([form[i][0], -form[i][1], form[i][2]], h.uvs[i]);
        let far = |j: usize| length(sub(form[j], p)) + 3.0 * (h.uvs[j][0] - 2.0 * axis + uv[0]).hypot(h.uvs[j][1] - uv[1]);
        (0..n).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap_or(i)
    }).collect();
    let mut known: HashMap<Vec<i32>, usize> = HashMap::new();
    let first = &h.people[0];
    // Points of the lower half of the numbers win, so the order of the file decides, not a hash.
    let place: Vec<usize> = (0..n).map(|i| {
        let key: Vec<i32> = [first.places[i], first.moves[0][i], h.people[h.people.len() - 1].places[i]].iter().flatten().map(|v| (v * 500.0).round() as i32).collect();
        *known.entry(key).or_insert(i)
    }).collect();
    let middle: Vec<bool> = (0..n).map(|i| place[i] == place[image[i]] || form[i][1].abs() < 0.02).collect();
    let side = |t: &[usize; 3]| t.iter().map(|&i| if middle[i] { 0 } else if h.uvs[i][0] < axis { -1 } else { 1 }).collect::<Vec<i32>>();
    let half = h.triangles.iter().filter(|t| { let s = side(t); s.iter().all(|v| *v <= 0) && s.iter().any(|v| *v < 0) }).copied().collect();
    let across = h.triangles.iter().filter(|t| { let s = side(t); s.contains(&-1) && s.contains(&1) }).copied().collect();
    let rim: Vec<[usize; 2]> = edges(&h.triangles, |i| place[i]).into_iter().filter(|e| e.1 == 1).map(|e| e.0).collect();
    let mut kind = [BTreeSet::new(), BTreeSet::new(), BTreeSet::new()];
    for &i in rim.iter().flatten() { let v = h.uvs[i][1]; kind[if v > 0.9 { 2 } else if v > 0.5 { 1 } else { 0 }].insert(i); }
    let all = edges(&h.triangles, |i| place[i]);
    let far = |from: &BTreeSet<usize>| {
        let mut out = vec![usize::MAX; n];
        from.iter().for_each(|&i| out[i] = 0);
        for step in 0..8 { for e in all.keys() { for [a, b] in [[e[0], e[1]], [e[1], e[0]]] { if out[a] == step && out[b] > step + 1 { out[b] = step + 1 } } } }
        (0..n).map(|i| out[place[i]]).collect::<Vec<_>>()
    };
    Net { from_eye: far(&kind[0]), from_mouth: far(&kind[1]), neck: (0..n).map(|i| kind[2].contains(&place[i])).collect(), image, place, middle, half, across }
}
