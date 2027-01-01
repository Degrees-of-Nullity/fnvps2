//! What changes when one goes one place on: changes <file.dat>. For all pairs of places that lie beside each other in the file, by how far a thing is:
//! how many of the things that both places draw have another level, and by how many dots of the console's picture the coarser one can be wrong there.
//! Then what it would cost if a thing kept one level for all places nearer than so much: its finest that any of these places asks for.

use rayon::prelude::*;
use shapesfile::check::{Bytes, Read};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// A unit so far away as this number of units is one dot.
const DOTS: f32 = 333.6;
const RINGS: [f32; 8] = [1024.0, 2048.0, 3072.0, 4096.0, 6144.0, 8192.0, 12288.0, f32::MAX];

fn word(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}
fn real(p: &[u8], at: usize) -> f32 {
    f32::from_bits(word(p, at))
}

/// Of a unit: how wrong it can be, and the triangles of each of its groups.
type Shape = (f32, Vec<u32>);
/// Of a thing in a place's list: level, mask, its unit, how far its nearest point is, and its size.
type Use = (u8, u64, u32, f32);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("changes <file.dat>")?;
    let bytes = Bytes::read(file.as_ref())?;
    let r = Read::new(&bytes)?;
    let side = f32::from_bits(r.word(12));
    let per = (f32::from_bits(r.word(16)) / side) as i32;
    let boxes: Vec<[[f32; 3]; 2]> = (0..r.word(80) as usize).map(|m| std::array::from_fn(|e| std::array::from_fn(|k| f32::from_bits(r.word(r.word(84) as usize + 32 * m + 12 * e + 4 * k))))).collect();
    let cells: Mutex<HashMap<(i32, i32), std::sync::Arc<HashMap<u32, ([f32; 3], f32, u32)>>>> = Mutex::default();
    let cell = |home: (i32, i32)| -> Result<_, String> {
        if let Some(c) = cells.lock().unwrap().get(&home) { return Ok(c.clone()) }
        let at = r.word(r.word(96) as usize + 4 * ((home.1 - r.word(44) as i32) * r.word(48) as i32 + home.0 - r.word(40) as i32) as usize);
        let p = r.payload(at, 0)?;
        let p = p.as_ref();
        let things = (0..word(p, 12) as usize).map(|i| {
            let e = 24 + 32 * i;
            let (model, scale) = (word(p, e + 4), real(p, e + 20));
            let b = &boxes[model as usize];
            let q: [f32; 4] = std::array::from_fn(|k| f32::from(i16::from_le_bytes([p[e + 24 + 2 * k], p[e + 25 + 2 * k]])) / 32767.0);
            let m: [f32; 3] = std::array::from_fn(|k| (b[0][k] + b[1][k]) / 2.0);
            let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let v = [q[0], q[1], q[2]];
            let t = cross(v, m);
            let t = cross(v, std::array::from_fn(|i| t[i] + q[3] * m[i]));
            let middle: [f32; 3] = std::array::from_fn(|i| (m[i] + 2.0 * t[i]) * scale + real(p, e + 8 + 4 * i));
            let radius = (0..3).map(|k| (b[1][k] - b[0][k]).powi(2)).sum::<f32>().sqrt() / 2.0 * scale;
            (word(p, e), (middle, radius, model))
        }).collect::<HashMap<_, _>>();
        Ok(cells.lock().unwrap().entry(home).or_insert_with(|| things.into()).clone())
    };
    let shapes: Mutex<HashMap<u32, std::sync::Arc<Shape>>> = Mutex::default();
    let shape = |at: u32| -> Result<std::sync::Arc<Shape>, String> {
        if let Some(s) = shapes.lock().unwrap().get(&at) { return Ok(s.clone()) }
        let p = r.payload(at, 0)?;
        let batches: Vec<u32> = r.batches(&p).iter().map(|b| b.2.len() as u32 / 3).collect();
        let b = p.as_ref();
        let groups = (0..word(b, 8) as usize).map(|g| { let (f, n) = (word(b, 32 + 32 * g) as usize, word(b, 36 + 32 * g) as usize); batches[f..f + n].iter().sum() }).collect();
        Ok(shapes.lock().unwrap().entry(at).or_insert_with(|| (real(b, 24), groups).into()).clone())
    };
    let lists: Vec<u32> = (0..r.units.len() as u32).filter(|&u| r.units[u as usize].kind == 6).collect();
    let places: BTreeMap<(i32, i32), HashMap<(u32, u8), Use>> = lists.par_iter().map(|&u| -> Result<Vec<_>, String> {
        let mut out = vec![];
        for e in Read::entries(&r.payload(u, 0)?) {
            let things = cell((e.square.0.div_euclid(per), e.square.1.div_euclid(per)))?;
            let eye = [(e.square.0 as f32 + 0.5) * side, (e.square.1 as f32 + 0.5) * side];
            let mut of = HashMap::new();
            for (id, k, level, mask) in e.drawn().ok_or("a list does not end where it should")? {
                let Some(&(at, radius, model)) = things.get(&id) else { continue };
                if level == 15 { continue }
                let Some(unit) = [0, 7].into_iter().find_map(|kind| r.find(kind, model << 8 | u32::from(k), level)) else { continue };
                let gap = ((at[0] - eye[0]).hypot(at[1] - eye[1]) - radius).max(0.0);
                of.insert((id, k), (level, mask, unit, gap));
            }
            out.push((e.square, of));
        }
        Ok(out)
    }).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();
    println!("{} places of {side}", places.len());
    let ring = |d: f32| RINGS.iter().position(|&r| d < r).unwrap();
    let mut sum = [[0f64; 6]; RINGS.len()]; // things in both; with another level; more than 2, 4, 8 dots wrong; pairs
    let mut pairs = 0u32;
    for (at, of) in &places {
        for way in [(1, 0), (0, 1)] {
            let Some(to) = places.get(&(at.0 + way.0, at.1 + way.1)) else { continue };
            pairs += 1;
            for (key, a) in of {
                let Some(b) = to.get(key) else { continue };
                let s = &mut sum[ring(a.3.min(b.3))];
                s[0] += 1.0;
                if a.0 == b.0 { continue }
                s[1] += 1.0;
                let wrong = shape(if a.0 > b.0 { a.2 } else { b.2 })?.0 / a.3.min(b.3).max(side / 2.0) * DOTS;
                for (k, most) in [2.0, 4.0, 8.0].into_iter().enumerate() { if wrong > most { s[2 + k] += 1.0 } }
            }
        }
    }
    println!("{pairs} steps from a place to the next. Of each step, by how near a thing is:\n{:>12} {:>8} {:>14} {:>8} {:>8} {:>8}", "nearer than", "things", "another level", "> 2 dots", "> 4", "> 8");
    for (k, s) in sum.iter().enumerate() {
        println!("{:>12} {:>8.1} {:>14.2} {:>8.2} {:>8.2} {:>8.2}", if RINGS[k] == f32::MAX { "the rest".into() } else { RINGS[k].to_string() }, s[0] / f64::from(pairs), s[1] / f64::from(pairs), s[2] / f64::from(pairs), s[3] / f64::from(pairs), s[4] / f64::from(pairs));
    }
    // Whoever goes straight past a thing should see it get finer and then coarser again, and nothing else.
    let mut lines: [(f64, f64); 4] = [(0.0, 0.0); 4]; // by how near it comes: levels gone through, and as few as would do
    for way in [(1, 0), (0, 1)] {
        for (at, of) in &places {
            for (key, first) in of {
                let next = |at: (i32, i32)| places.get(&at).and_then(|p| p.get(key));
                if next((at.0 - way.0, at.1 - way.1)).is_some() { continue }
                let (mut all, mut least, mut last, mut near, mut k) = (0i32, first.0, first.0, first.3, 1);
                while let Some(u) = next((at.0 + k * way.0, at.1 + k * way.1)) {
                    all += (i32::from(u.0) - i32::from(last)).abs();
                    (least, last, near, k) = (least.min(u.0), u.0, near.min(u.3), k + 1);
                }
                let l = &mut lines[if near < 1024.0 { 0 } else if near < 2048.0 { 1 } else if near < 4096.0 { 2 } else { 3 }];
                l.0 += f64::from(all);
                l.1 += f64::from(first.0 - least) + f64::from(last - least);
            }
        }
    }
    println!("\nLevels gone through in a step, and how many of them only because it goes back and forth, by how near one comes to the thing on that line:");
    for (l, near) in lines.iter().zip(["1024", "2048", "4096", "the rest"]) { println!("{near:>12} {:>8.2} {:>8.2}", l.0 / f64::from(pairs), (l.0 - l.1) / f64::from(pairs)) }
    let count = |u: &Use| -> Result<u32, String> { let s = shape(u.2)?; Ok(s.1.iter().enumerate().filter(|(g, _)| u.1 >> g & 1 == 1).map(|(_, n)| n).sum()) };
    let whole = |unit: u32| -> Result<u32, String> { Ok(shape(unit)?.1.iter().sum()) };
    println!("\nTriangles of what stands (no ground, no cards) all around a place, half of all places / one in twenty / the most:");
    let three = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); [50, 95, 100].map(|p| v[(v.len() - 1) * p / 100].round()) };
    let now: Vec<f64> = places.values().map(|of| Ok(f64::from(of.values().map(&count).sum::<Result<u32, String>>()?))).collect::<Result<_, String>>()?;
    println!("{:>24} {:?}", "as it is", three(now));
    for reach in [1024.0f32, 2048.0, 3072.0, 4096.0] {
        // The finest level that any place nearer than this asks for, by thing.
        let mut finest: HashMap<(u32, u8), (u8, u32)> = HashMap::new();
        for of in places.values() { for (key, u) in of { if u.3 < reach { let f = finest.entry(*key).or_insert((u.0, u.2)); if u.0 < f.0 { *f = (u.0, u.2) } } } }
        let then: Vec<f64> = places.values().map(|of| {
            let mut n = 0.0;
            for (key, u) in of {
                let is = f64::from(count(u)?);
                if u.3 >= reach || finest[key].0 == u.0 { n += is; continue }
                n += f64::from(whole(finest[key].1)?) * is / f64::from(whole(u.2)?.max(1)); // the same share of it is seen
            }
            Ok(n)
        }).collect::<Result<_, String>>()?;
        println!("{:>24} {:?}", format!("one level within {reach}"), three(then));
    }
    // Or: whatever is nearer than this has the coarsest level that is not more than so many units wrong, wherever one stands. And how much changes then.
    let steady = |key: (u32, u8), u: &Use, units: f32, all: &HashMap<(u32, u8), u32>| -> Result<(u8, u32), String> {
        let k = all[&key];
        let mut best: Option<(u8, u32)> = None;
        for level in 0..8 {
            let Some(at) = r.find(r.units[u.2 as usize].kind, k, level) else { continue };
            if best.is_none() || shape(at)?.0 <= units { best = Some((level, at)) }
        }
        best.ok_or_else(|| "a thing without a level".into())
    };
    let all: HashMap<(u32, u8), u32> = places.values().flatten().map(|(key, u)| (*key, r.units[u.2 as usize].key)).collect();
    println!("\n{:>10} {:>8}   triangles as above{:>12} things change in a step, > 4 dots", "within", "units", "");
    for reach in [2048.0f32, 3072.0, 4096.0] {
        for units in [4.0f32, 8.0, 16.0, 32.0] {
            let kept: HashMap<(u32, u8), (u8, u32)> = places.values().flatten().map(|(key, u)| Ok((*key, steady(*key, u, units, &all)?))).collect::<Result<_, String>>()?;
            let of = |key: &(u32, u8), u: &Use| if u.3 < reach { kept[key] } else { (u.0.max(kept[key].0), if u.0 < kept[key].0 { kept[key].1 } else { u.2 }) };
            let then: Vec<f64> = places.values().map(|list| {
                let mut n = 0.0;
                for (key, u) in list { n += f64::from(whole(of(key, u).1)?) * f64::from(count(u)?) / f64::from(whole(u.2)?.max(1)) }
                Ok(n)
            }).collect::<Result<_, String>>()?;
            let mut change = [0f64; 2];
            for (at, list) in &places {
                for way in [(1, 0), (0, 1)] {
                    let Some(to) = places.get(&(at.0 + way.0, at.1 + way.1)) else { continue };
                    for (key, a) in list {
                        let Some(b) = to.get(key) else { continue };
                        let (x, y) = (of(key, a), of(key, b));
                        if x.0 == y.0 { continue }
                        change[0] += 1.0;
                        if shape(if x.0 > y.0 { x.1 } else { y.1 })?.0 / a.3.min(b.3).max(side / 2.0) * DOTS > 4.0 { change[1] += 1.0 }
                    }
                }
            }
            println!("{reach:>10} {units:>8}   {:?}{:>12} {:.1}, {:.1}", three(then), "", change[0] / f64::from(pairs), change[1] / f64::from(pairs));
        }
    }
    // Or: nothing but how far it is says which level, the coarsest that is not more than so many units wrong in its ring.
    println!("\nRings (nearer than: units): triangles as above; changes in a step, > 2, > 4 dots");
    for rings in [
        vec![(2048.0f32, 8.0f32), (f32::MAX, 64.0)],
        vec![(2048.0, 16.0), (f32::MAX, 64.0)],
        vec![(3072.0, 16.0), (f32::MAX, 64.0)],
        vec![(2048.0, 16.0), (6144.0, 48.0), (f32::MAX, 128.0)],
        vec![(1536.0, 8.0), (4096.0, 24.0), (f32::MAX, 64.0)],
        vec![(1536.0, 8.0), (4096.0, 24.0), (10240.0, 64.0), (f32::MAX, 160.0)],
        vec![(1024.0, 8.0), (2048.0, 16.0), (4096.0, 32.0), (8192.0, 64.0), (f32::MAX, 128.0)],
        vec![(1024.0, 4.0), (2048.0, 8.0), (4096.0, 16.0), (8192.0, 32.0), (f32::MAX, 64.0)],
    ] {
        let level: Vec<HashMap<(u32, u8), (u8, u32)>> = rings.iter().map(|g| places.values().flatten().map(|(key, u)| Ok((*key, steady(*key, u, g.1, &all)?))).collect()).collect::<Result<_, String>>()?;
        let of = |key: &(u32, u8), u: &Use| level[rings.iter().position(|g| u.3 < g.0 || g.0 == f32::MAX).unwrap()][key];
        let then: Vec<f64> = places.values().map(|list| {
            let mut n = 0.0;
            for (key, u) in list { n += f64::from(whole(of(key, u).1)?) * f64::from(count(u)?) / f64::from(whole(u.2)?.max(1)) }
            Ok(n)
        }).collect::<Result<_, String>>()?;
        let mut change = [0f64; 3];
        for (at, list) in &places {
            for way in [(1, 0), (0, 1)] {
                let Some(to) = places.get(&(at.0 + way.0, at.1 + way.1)) else { continue };
                for (key, a) in list {
                    let Some(b) = to.get(key) else { continue };
                    let (x, y) = (of(key, a), of(key, b));
                    if x.0 == y.0 { continue }
                    let dots = shape(if x.0 > y.0 { x.1 } else { y.1 })?.0 / a.3.min(b.3).max(side / 2.0) * DOTS;
                    [0.0, 2.0, 4.0].iter().zip(&mut change).filter(|c| dots > *c.0).for_each(|c| *c.1 += 1.0);
                }
            }
        }
        println!("{:?}\n   {:?} {:?}", rings.iter().map(|g| (if g.0 == f32::MAX { 0.0 } else { g.0 }, g.1)).collect::<Vec<_>>(), three(then), change.map(|c| (c / f64::from(pairs) * 10.0).round() / 10.0));
    }
    Ok(())
}
