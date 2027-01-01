//! Heads as Wavefront `.obj`, which any 3D program opens. What is written is the player's own copy's: not to be given away.

use crate::heads::Heads;
use actor::maths::{length, V3};
use actor::net::Net;
use std::collections::BTreeMap;
use std::fmt::Write;

pub fn text(places: &[V3], uvs: &[[f32; 2]], triangles: &[[usize; 3]]) -> String {
    let mut out = String::new();
    // `+ 0.0`: no minus in front of a nothing. The picture's `v` goes down, that of an .obj up.
    for p in places { let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0] + 0.0, p[1] + 0.0, p[2] + 0.0); }
    for t in uvs { let _ = writeln!(out, "vt {:.6} {:.6}", t[0] + 0.0, 1.0 - t[1]); }
    for t in triangles { let [a, b, c] = t.map(|i| i + 1); let _ = writeln!(out, "f {a}/{a} {b}/{b} {c}/{c}"); }
    out
}

/// The first head of `h` as the game has it.
pub fn fine(h: &Heads, mouth: f32, lids: f32) -> String { text(&h.people[0].at(mouth, lids), &h.uvs, &h.triangles) }

/// The same head with only the points and triangles of `net`. The converter goes on from there: it draws the skin in under hair and hats, and lets the neck
/// end inside the body.
pub fn with_net(h: &Heads, net: &Net, mouth: f32, lids: f32) -> Result<String, String> {
    let fine: Vec<[u32; 3]> = h.triangles.iter().map(|t| t.map(|i| i as u32)).collect();
    if (h.uvs.len(), h.triangles.len(), actor::net::mark(&h.uvs, &fine)) != net.of { return Err("this net was made for another head".into()) }
    let image = crate::net::net(h).image;
    let one = &h.people[0];
    let mut same: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for c in &net.cuts { same.entry(c[0] as usize).or_default().push(c[1] as usize) }
    let first = |i: usize| same.iter().find(|s| s.1.contains(&i)).map_or(i, |s| *s.0);
    let mut lift: BTreeMap<usize, f32> = BTreeMap::new();
    for (&i, &l) in &net.lifts { for i in [i as usize, image[i as usize]] { lift.insert(first(i), l); } }
    let area = |t: &[usize; 3]| crate::search::area2(t.map(|i| h.uvs[i]));
    let way = h.triangles.iter().map(area).sum::<f32>();
    let half = net.triangles.iter().map(|t| t.map(|i| i as usize));
    let all: Vec<[usize; 3]> = half.clone().chain(half.map(|t| t.map(|i| image[i]))).map(|t| if area(&t) * way < 0.0 { [t[0], t[2], t[1]] } else { t }).collect();
    let mut number: BTreeMap<usize, usize> = all.iter().flatten().map(|i| (*i, 0)).collect();
    number.values_mut().enumerate().for_each(|(n, v)| *v = n);
    let at = one.at(mouth, lids);
    let places: Vec<V3> = number.keys().map(|&i| {
        let p = first(i);
        let n = same.get(&p).into_iter().flatten().fold(one.normals[p], |a, &j| std::array::from_fn(|k| a[k] + one.normals[j][k]));
        let by = lift.get(&p).copied().unwrap_or(0.0) / length(n).max(1e-9);
        std::array::from_fn(|k| at[i][k] + n[k] * by)
    }).collect();
    let uvs: Vec<[f32; 2]> = number.keys().map(|&i| h.uvs[i]).collect();
    Ok(text(&places, &uvs, &all.iter().map(|t| t.map(|i| number[&i])).collect::<Vec<_>>()))
}
