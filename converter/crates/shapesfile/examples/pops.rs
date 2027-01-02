//! What the eye sees change when one enters the next place: pops <file.dat> <file.txt> [steps, 160] [<folder for pictures of the worst> [<file.txt> for whom it is]].
//! From where the way between the two crosses the border, all around, once as the place before draws it and once as this one does, with their pictures. A dot has changed when
//! nothing like it is within one dot of it, in either picture. Whose dots they are, how far off, and why.

//! `pops <file.dat> holes <spots.txt> [spots in each place, 2] [<folder for pictures of the worst>]`: how much of what is seen from spots where the player can stand
//! (x y z a line, as `playcheck traps` writes them) is nothing although one looks below the lowest ground before the end of the land.

use rayon::prelude::*;
use shapesfile::check::{Bytes, Corner, Entry, Read};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

/// Dots along a side of each of the four pictures; the console's has as many for as much as it is deep.
const SIDE: usize = 417;
const NEAR: f32 = 8.0;
const SUN: [f32; 3] = [0.45, -0.35, 0.82];
/// So much of 255 is another colour.
const LIKE: i32 = 28;
const RINGS: [f32; 7] = [1024.0, 1536.0, 2048.0, 4096.0, 8192.0, 16384.0, f32::MAX];

struct Shown {
    wide: usize,
    high: usize,
    holes: bool,
    dots: Vec<[u8; 4]>,
}

fn word(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}
fn real(p: &[u8], at: usize) -> f32 {
    f32::from_bits(word(p, at))
}
fn picture(p: &[u8]) -> Shown {
    let half = |at: usize| usize::from(p[at]) + 256 * usize::from(p[at + 1]);
    let (at, few, holes) = if p.starts_with(b"STEX") { (16, p[12] == 4, p[13] > 0) } else { (24, true, true) };
    let colours = if few { 16 } else { 256 };
    let of = |k: usize| if few { usize::from(p[at + 64 + k / 2] >> (4 * (k % 2)) & 15) } else { let k = usize::from(p[at + 4 * colours + k]); k & 0xe7 | (k & 8) << 1 | (k & 16) >> 1 };
    Shown { wide: half(8), high: half(10), holes, dots: (0..half(8) * half(10)).map(|k| std::array::from_fn(|c| p[at + 4 * of(k) + c])).collect() }
}

/// How far across and how far ahead, for each of the four pictures.
fn turned(d: [f32; 3], face: usize) -> [f32; 2] {
    [[-d[1], d[0]], [d[0], d[1]], [d[1], -d[0]], [-d[0], -d[1]]][face]
}

type Point = ([f32; 3], [f32; 2], f32);

struct Around {
    who: Vec<u32>,
    depth: Vec<f32>,
    colour: Vec<[u8; 3]>,
}

impl Around {
    fn new() -> Around {
        Around { who: vec![u32::MAX; 4 * SIDE * SIDE], depth: vec![0.0; 4 * SIDE * SIDE], colour: vec![[150, 160, 190]; 4 * SIDE * SIDE] }
    }
    fn draw(&mut self, who: u32, eye: [f32; 3], t: [Point; 3], shown: &Shown) {
        let half = SIDE as f32 / 2.0;
        let c = t.map(|p| (std::array::from_fn::<f32, 3, _>(|i| p.0[i] - eye[i]), p.1, p.2));
        for face in 0..4 {
            let v = c.map(|(d, uv, b)| { let [across, ahead] = turned(d, face); [across, -d[2], ahead, uv[0], uv[1], b] });
            if v.iter().all(|v| v[2] < NEAR) || (0..2).any(|k| v.iter().all(|v| v[k] > v[2].max(0.0)) || v.iter().all(|v| v[k] < -v[2].max(0.0))) { continue }
            let mut clip: Vec<[f32; 6]> = Vec::with_capacity(4);
            for k in 0..3 {
                let (p, q) = (v[k], v[(k + 1) % 3]);
                if p[2] >= NEAR { clip.push(p) }
                if (p[2] >= NEAR) != (q[2] >= NEAR) { let f = (NEAR - p[2]) / (q[2] - p[2]); clip.push(std::array::from_fn(|i| p[i] + (q[i] - p[i]) * f)) }
            }
            for k in 1..clip.len().saturating_sub(1) {
                let v = [clip[0], clip[k], clip[k + 1]];
                let w = v.map(|v| 1.0 / v[2]);
                let s: [[f32; 2]; 3] = std::array::from_fn(|i| [half + v[i][0] * w[i] * half, half + v[i][1] * w[i] * half]);
                let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
                if area.abs() < 1e-9 { continue }
                let range = |i: usize| { let (l, h) = s.iter().fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p[i]), r.1.max(p[i]))); (l - 0.5).ceil().clamp(0.0, SIDE as f32) as usize..((h - 0.5).floor() + 1.0).clamp(0.0, SIDE as f32) as usize };
                for y in range(1) {
                    for x in range(0) {
                        let (px, py) = (x as f32 + 0.5 - s[0][0], y as f32 + 0.5 - s[0][1]);
                        let b1 = (px * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * py) / area;
                        let b2 = ((s[1][0] - s[0][0]) * py - px * (s[1][1] - s[0][1])) / area;
                        let b0 = 1.0 - b1 - b2;
                        if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 { continue }
                        let one = b0 * w[0] + b1 * w[1] + b2 * w[2];
                        let at = (face * SIDE + y) * SIDE + x;
                        if one <= self.depth[at] { continue }
                        let of = |k: usize| (b0 * w[0] * v[0][k] + b1 * w[1] * v[1][k] + b2 * w[2] * v[2][k]) / one;
                        let dot = |v: f32, n: usize| ((v * n as f32).floor() as i64).rem_euclid(n as i64) as usize;
                        let c = shown.dots[dot(of(4), shown.high) * shown.wide + dot(of(3), shown.wide)];
                        if shown.holes && c[3] < 64 { continue }
                        self.depth[at] = one;
                        self.who[at] = who;
                        let light = of(5);
                        self.colour[at] = [0, 1, 2].map(|k| (f32::from(c[k]) * light).min(255.0) as u8);
                    }
                }
            }
        }
    }
    /// Which dots have nothing like them within one dot in the other picture.
    fn other(&self, b: &Around) -> Vec<bool> {
        (0..self.who.len()).map(|at| {
            let (x, y, face) = ((at % SIDE) as i64, (at / SIDE % SIDE) as i64, at / SIDE / SIDE);
            !(-1..=1).any(|dy| (-1..=1).any(|dx| {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= SIDE as i64 || y >= SIDE as i64 { return false }
                let c = b.colour[(face * SIDE + y as usize) * SIDE + x as usize];
                (0..3).all(|k| (i32::from(c[k]) - i32::from(self.colour[at][k])).abs() < LIKE)
            }))
        }).collect()
    }
}

struct Thing {
    model: usize,
    at: [f32; 3],
    scale: f32,
    turn: [f32; 4],
}

impl Thing {
    fn turned(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.turn;
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let v = [x, y, z];
        let t = cross(v, p);
        let t = cross(v, std::array::from_fn(|i| t[i] + w * p[i]));
        std::array::from_fn(|i| p[i] + 2.0 * t[i])
    }
    fn place(&self, p: [f32; 3]) -> [f32; 3] {
        let p = self.turned(p);
        std::array::from_fn(|i| p[i] * self.scale + self.at[i])
    }
}

/// The groups, each from where to where, and the triangles with their pictures.
type Unit = (Vec<(usize, usize)>, Vec<(u32, [Corner; 3])>);
/// What a dot belongs to: a thing's shape, or a patch of ground; and with which unit it is drawn there.
type Key = (u32, u8);

struct Of<'a> {
    r: Read<'a>,
    boxes: Vec<([f32; 3], [f32; 3], bool)>,
    units: Mutex<HashMap<u32, Arc<Unit>>>,
    pictures: Mutex<HashMap<u32, Arc<Shown>>>,
    cells: Mutex<HashMap<(i32, i32), Arc<Bytes>>>,
    per: i32,
}

impl Of<'_> {
    fn unit(&self, at: u32) -> Arc<Unit> {
        if let Some(u) = self.units.lock().unwrap().get(&at) { return u.clone() }
        let p = self.r.payload(at, 0).expect("a sound file");
        let (mut starts, mut all) = (vec![0], vec![]);
        for (texture, _, corners) in self.r.batches(&p) {
            all.extend(corners.chunks_exact(3).map(|c| (texture, [c[0], c[1], c[2]])));
            starts.push(all.len());
        }
        let b = p.as_ref();
        let groups = if b.starts_with(b"SHPL") { (0..word(b, 8) as usize).map(|g| { let (f, n) = (word(b, 32 + 32 * g) as usize, word(b, 36 + 32 * g) as usize); (starts[f], starts[f + n]) }).collect() } else { vec![(0, all.len())] };
        self.units.lock().unwrap().entry(at).or_insert_with(|| Arc::new((groups, all))).clone()
    }
    fn shown(&self, at: u32) -> Arc<Shown> {
        if let Some(s) = self.pictures.lock().unwrap().get(&at) { return s.clone() }
        let s = Arc::new(picture(self.r.payload(at, 0).expect("a sound file").as_ref()));
        self.pictures.lock().unwrap().entry(at).or_insert(s).clone()
    }
    fn thing(&self, home: (i32, i32), id: u32) -> Thing {
        let known = self.cells.lock().unwrap().get(&home).cloned();
        let p = known.unwrap_or_else(|| {
            let at = self.r.word(self.r.word(96) as usize + 4 * ((home.1 - self.r.word(44) as i32) * self.r.word(48) as i32 + home.0 - self.r.word(40) as i32) as usize);
            let p = Arc::new(self.r.payload(at, 0).expect("a sound file"));
            self.cells.lock().unwrap().entry(home).or_insert(p).clone()
        });
        let p = (*p).as_ref();
        let (mut low, mut high) = (0, word(p, 12) as usize);
        while low < high {
            let m = usize::midpoint(low, high);
            if word(p, 24 + 32 * m) < id { low = m + 1 } else { high = m }
        }
        let e = 24 + 32 * low;
        let q = |k: usize| f32::from(i16::from_le_bytes([p[e + 24 + 2 * k], p[e + 25 + 2 * k]])) / 32767.0;
        Thing { model: word(p, e + 4) as usize, at: [0, 1, 2].map(|k| real(p, e + 8 + 4 * k)), scale: real(p, e + 20), turn: [0, 1, 2, 3].map(q) }
    }
    fn card(&self, t: &Thing) -> Vec<[Point; 3]> {
        let (low, high, sides) = self.boxes[t.model];
        let (mid, beside) = (std::array::from_fn::<f32, 3, _>(|i| (low[i] + high[i]) / 2.0), high[2] - low[2] > (high[0] - low[0]).max(high[1] - low[1]));
        (0..2).flat_map(|side| {
            let at = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(su, up)| {
                let mut p = [mid[0], mid[1], low[2] + (high[2] - low[2]) * up];
                p[side] = low[side] + (high[side] - low[side]) * su;
                let s = side as f32;
                let uv = if !sides { [su, 0.999 - 0.998 * up] } else if beside { [(s + 0.02 + 0.96 * su) / 2.0, 0.99 - 0.98 * up] } else { [0.01 + 0.98 * su, (s + 0.02 + 0.96 * (1.0 - up)) / 2.0] };
                (t.place(p), uv, 0.9)
            });
            [[0, 1, 2], [0, 2, 3]].map(|c| c.map(|i| at[i]))
        }).collect()
    }
    /// The ground of a place at a point, the nearest to a height.
    fn floor(&self, e: &Entry, x: f32, y: f32, near: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for &u in e.units.iter().filter(|&&u| self.r.units[u as usize].kind == 3 && self.r.units[u as usize].made) {
            for (_, t) in &self.unit(u).1 {
                let [a, b, c] = [0, 1, 2].map(|k| t[k].position);
                let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                if area.abs() < 1e-3 { continue }
                let v = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
                let w = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
                if v < 0.0 || w < 0.0 || v + w > 1.0 { continue }
                let z = a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w;
                if best.is_none_or(|b| (z - near).abs() < (b - near).abs()) { best = Some(z) }
            }
        }
        best
    }
    /// All of a place as an eye sees it, whose each number is, with which unit.
    fn look(&self, e: &Entry, eye: [f32; 3]) -> (Around, Vec<(Key, (u32, u64))>) {
        let mut a = Around::new();
        let mut whose = vec![];
        let sizes: HashMap<u32, u32> = e.units.iter().filter(|&&u| self.r.units[u as usize].kind == 2).map(|&u| (self.r.units[u as usize].key, u)).collect();
        let plain = Arc::new(Shown { wide: 8, high: 8, holes: false, dots: vec![[128, 120, 100, 128]; 64] });
        let of = |t: u32| sizes.get(&t).map_or_else(|| plain.clone(), |&u| self.shown(u));
        let home = (e.square.0.div_euclid(self.per), e.square.1.div_euclid(self.per));
        for &u in e.units.iter().filter(|&&u| self.r.units[u as usize].kind == 3 && self.r.units[u as usize].made) {
            whose.push(((self.r.units[u as usize].key & !0xff, 254), (u, 1)));
            for (texture, t) in &self.unit(u).1 { a.draw(whose.len() as u32 - 1, eye, [0, 1, 2].map(|k| (t[k].position, t[k].uv, f32::from(t[k].color[0].max(t[k].color[1])) / 160.0)), &of(*texture)) }
        }
        for (id, shape, level, mask) in e.drawn().expect("a sound file") {
            let t = self.thing(home, id);
            if level == 15 {
                let u = self.r.find(1, t.model as u32, 0).expect("a card");
                whose.push(((id, shape), (u, 1)));
                for c in self.card(&t) { a.draw(whose.len() as u32 - 1, eye, c, &self.shown(u)) }
                continue;
            }
            let u = self.r.find(0, (t.model as u32) << 8 | u32::from(shape), level).expect("a shape");
            whose.push(((id, shape), (u, mask)));
            let unit = self.unit(u);
            for (_, &(from, to)) in unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1) {
                for (texture, c) in &unit.1[from..to] {
                    let light = |c: &Corner| { let n = t.turned([0, 1, 2].map(|k| f32::from(c.color[k] as i8) / 127.0)); (0.55 + 0.6 * (0..3).map(|k| n[k] * SUN[k]).sum::<f32>().max(0.0)) * f32::from(c.color[3]) / 128.0 };
                    a.draw(whose.len() as u32 - 1, eye, [0, 1, 2].map(|i| (t.place(c[i].position), c[i].uv, light(&c[i]))), &of(*texture));
                }
            }
        }
        (a, whose)
    }
}

/// The place before, this one, and this one darkened with red where it changed; as a plain picture without packing.
fn save(file: &str, a: &Around, b: &Around, wrong: &[bool]) -> std::io::Result<()> {
    let mut out = format!("P6 {} {} 255\n", 4 * SIDE, 3 * SIDE).into_bytes();
    let head = out.len();
    out.resize(head + 36 * SIDE * SIDE, 0);
    for at in 0..a.who.len() {
        let (x, y) = (at / SIDE / SIDE * SIDE + at % SIDE, at / SIDE % SIDE);
        for (row, c) in [a.colour[at], b.colour[at], if wrong[at] { [255, 40, 40] } else { b.colour[at].map(|c| c / 3) }].into_iter().enumerate() {
            let to = head + 3 * ((y + row * SIDE) * 4 * SIDE + x);
            out[to..to + 3].copy_from_slice(&c);
        }
    }
    std::fs::write(file, out)
}

/// So far down for each unit ahead: over the far hills and what the haze hides.
const DOWN: f32 = 0.04;
/// So far the ground is drawn round a place, wherever something of it is seen: ten cells.
const REACH: f32 = 40960.0;

/// For each place the share of dots under the horizon that show nothing, from the spot where it is most.
fn holes(o: &Of, places: &BTreeMap<(i32, i32), Entry>, side: f32, more: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let each = more.get(1).map_or(Ok(2), |n| n.parse::<usize>())?;
    let mut spots: BTreeMap<(i32, i32), Vec<[f32; 3]>> = BTreeMap::new();
    for l in std::fs::read_to_string(more.first().ok_or("holes: of which spots?")?)?.lines() {
        let n = l.split_whitespace().take(3).map(str::parse).collect::<Result<Vec<f32>, _>>()?;
        spots.entry((((n[0] / side).floor()) as i32, ((n[1] / side).floor()) as i32)).or_default().push([n[0], n[1], n[2]]);
    }
    let bare = |s: [f32; 3], e: &Entry| {
        let eye = [s[0], s[1], s[2] + 114.0];
        let (a, _) = o.look(e, eye);
        // Who looks down more than this looks below the lowest ground of the place before the land ends: there something is in the way.
        let ground = e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 3 && o.r.units[u as usize].made);
        let low = ground.flat_map(|&u| o.unit(u).1.iter().flat_map(|t| t.1.iter().map(|c| c.position[2])).reduce(f32::min)).fold(eye[2], f32::min);
        let down = DOWN.max((eye[2] - low) / REACH);
        let under = |at: &usize| { let (x, y) = ((at % SIDE) as f32 + 0.5, (at / SIDE % SIDE) as f32 + 0.5); let [x, y] = [x, y].map(|v| v / (SIDE as f32 / 2.0) - 1.0); y / x.hypot(1.0) };
        let wrong: Vec<bool> = (0..a.who.len()).map(|at| under(&at) > down && a.who[at] == u32::MAX).collect();
        let all = (0..a.who.len()).filter(|at| under(at) > DOWN).count();
        (100.0 * wrong.iter().filter(|w| **w).count() as f32 / all as f32, a, wrong)
    };
    let mut all: Vec<(f32, (i32, i32), [f32; 3])> = spots.par_iter().filter_map(|(q, of)| {
        let e = places.get(q)?;
        (0..each.min(of.len())).map(|k| of[(2 * k + 1) * of.len() / (2 * each.min(of.len()))]).map(|s| (bare(s, e).0, *q, s)).max_by(|a, b| a.0.total_cmp(&b.0))
    }).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let over = |much: f32| all.iter().filter(|a| a.0 > much).count();
    println!("{} places. More than 0.1 % of the dots under the horizon show nothing in {}, 1 % in {}, 5 % in {}, 20 % in {}", all.len(), over(0.1), over(1.0), over(5.0), over(20.0));
    for (much, q, s) in &all { println!("{much:.2} {} {} {} {} {}", q.0, q.1, s[0], s[1], s[2]) }
    if let Some(folder) = more.get(2) {
        for (k, (_, q, s)) in all.iter().take(4).enumerate() { let (_, a, wrong) = bare(*s, &places[q]); save(&format!("{folder}/hole-{k}.ppm"), &a, &a, &wrong)? }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [file, list, more @ ..] = &a[..] else { return Err("pops <file.dat> <file.txt> [steps] [folder]".into()) };
    let bytes = Bytes::read(file.as_ref())?;
    let r = Read::new(&bytes)?;
    let side = f32::from_bits(r.word(12));
    let per = (f32::from_bits(r.word(16)) / side) as i32;
    let boxes = (0..r.word(80) as usize).map(|m| { let at = r.word(84) as usize + 32 * m; let v = |k: usize| f32::from_bits(r.word(at + 4 * k)); ([v(0), v(1), v(2)], [v(3), v(4), v(5)], r.word(at + 24) >> 16 & 1 == 0) }).collect();
    let lists: Vec<u32> = (0..r.units.len() as u32).filter(|&u| r.units[u as usize].kind == 6).collect();
    let mut places: BTreeMap<(i32, i32), Entry> = BTreeMap::new();
    for u in lists { for e in Read::entries(&r.payload(u, 0)?) { places.insert(e.square, e); } }
    let o = Of { r, boxes, units: Mutex::default(), pictures: Mutex::default(), cells: Mutex::default(), per };
    if list == "holes" { return holes(&o, &places, side, more) }
    let steps = more.first().map_or(Ok(160), |n| n.parse::<usize>())?;
    let feet: HashMap<(i32, i32), [f32; 3]> = std::fs::read_to_string(list)?.lines().map(|l| { let n: Vec<f32> = l.split_whitespace().map(|w| w.parse().unwrap()).collect(); (((n[0] / side).floor() as i32, (n[1] / side).floor() as i32), [n[0], n[1], n[2]]) }).collect();
    let pairs: Vec<_> = places.keys().flat_map(|&q| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|w| ((q.0 + w.0, q.1 + w.1), q))).filter(|p| places.contains_key(&p.0) && feet.contains_key(&p.0) && feet.contains_key(&p.1)).collect();
    let some: Vec<_> = (0..steps.min(pairs.len())).map(|k| pairs[k * pairs.len() / steps.min(pairs.len())]).collect();
    // By ring and cause: dots that changed, of all.
    let all: Vec<_> = some.par_iter().filter_map(|&(from, to)| {
        let (f, g) = (feet[&from], feet[&to]);
        let axis = usize::from(from.0 == to.0);
        let border = side * [from.0.max(to.0), from.1.max(to.1)][axis] as f32;
        let part = ((border - f[axis]) / (g[axis] - f[axis])).clamp(0.0, 1.0);
        let at: [f32; 3] = std::array::from_fn(|k| f[k] + (g[k] - f[k]) * part);
        let z = o.floor(&places[&to], at[0], at[1], at[2])?;
        // A cliff between the two is no way.
        if (z - at[2]).abs() > 200.0 || (f[2] - g[2]).abs() > 350.0 { return None }
        let eye = [at[0], at[1], z + 114.0];
        let ((a, whose_a), (b, whose_b)) = (o.look(&places[&from], eye), o.look(&places[&to], eye));
        // Nobody goes through a rock: from here both spots have to be in sight.
        let open = [f, g].iter().all(|s| [&a, &b].iter().all(|a| {
            let d = [s[0] - eye[0], s[1] - eye[1], s[2] + 114.0 - eye[2]];
            let far = d[0].abs().max(d[1].abs());
            if far < 40.0 { return true }
            let face = (0..4).find(|&k| { let [across, ahead] = turned(d, k); ahead >= across.abs() }).unwrap();
            let [across, ahead] = turned(d, face);
            let dot = |v: f32| ((v / ahead + 1.0) * SIDE as f32 / 2.0).clamp(0.0, SIDE as f32 - 1.0) as usize;
            a.depth[(face * SIDE + dot(-d[2])) * SIDE + dot(across)] * (ahead - 30.0) < 1.0
        }));
        if !open { return None }
        let (mut wrong, back) = (b.other(&a), a.other(&b));
        let (drawn_a, drawn_b): (HashMap<Key, (u32, u64)>, HashMap<Key, (u32, u64)>) = (whose_a.iter().copied().collect(), whose_b.iter().copied().collect());
        let mut by: BTreeMap<(usize, &str), u32> = BTreeMap::new();
        let mut things: HashMap<(u32, &str), u32> = HashMap::new();
        let mut seen = 0u32;
        for at in 0..wrong.len() {
            seen += u32::from(b.who[at] != u32::MAX || a.who[at] != u32::MAX);
            wrong[at] |= back[at];
            if !wrong[at] { continue }
            // Whoever is nearer of the two is to blame when its own drawing is another one; else the other.
            let mut blame = [(a.who[at], a.depth[at], &whose_a, &drawn_b), (b.who[at], b.depth[at], &whose_b, &drawn_a)];
            blame.sort_by(|x, y| y.1.total_cmp(&x.1));
            let why = |(who, _, whose, other): (u32, f32, &Vec<(Key, (u32, u64))>, &HashMap<Key, (u32, u64)>)| -> Option<&'static str> {
                let (key, (unit, parts)) = *whose.get(who as usize)?;
                let ground = key.1 == 254;
                match other.get(&key) {
                    None if ground => Some("ground"),
                    None => Some("comes or goes"),
                    Some(&(u, _)) if u != unit && ground => Some("ground"),
                    Some(&(u, _)) if u != unit && (o.r.units[u as usize].kind == 1) != (o.r.units[unit as usize].kind == 1) => Some("card or shape"),
                    Some(&(u, _)) if u != unit => Some("level"),
                    Some(&(_, p)) if p != parts => Some("parts of it"),
                    _ => None,
                }
            };
            let near = blame[0].1.max(1e-9);
            let far = blame[1].1.max(1e-9);
            let (cause, whom) = why(blame[0]).map(|w| (w, 0)).or_else(|| why(blame[1]).map(|w| (w, 1))).unwrap_or(("only its picture", 0));
            // Ground that is where it was within three in a hundred has only another colour.
            let cause = if cause == "ground" && near / far < 1.03 { "ground's colour" } else { cause };
            *things.entry((blame[whom].2.get(blame[whom].0 as usize).map_or(0, |w| if w.0.1 == 254 { 0 } else { w.0.0 }), cause)).or_default() += 1;
            *by.entry((RINGS.iter().position(|&r| 1.0 / near < r).unwrap(), cause)).or_default() += 1;
        }
        let part = by.values().sum::<u32>() as f64 / f64::from(seen.max(1));
        Some((part, from, to, by, seen, a, b, wrong, things))
    }).fold(Vec::new, |mut v, x| { v.push(x); v.sort_by(|a: &(f64, _, _, _, _, _, _, _, _), b| b.0.total_cmp(&a.0)); let n = v.len(); for x in v.iter_mut().skip(4) { if n > 4 { x.5 = Around { who: vec![], depth: vec![], colour: vec![] }; x.6 = Around { who: vec![], depth: vec![], colour: vec![] }; x.7 = vec![] } } v }).reduce(Vec::new, |mut a, b| { a.extend(b); a });
    let mut all = all;
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let whole: f64 = all.iter().map(|a| f64::from(a.4)).sum();
    let mut sum: BTreeMap<(usize, &str), f64> = BTreeMap::new();
    for a in &all { for (k, n) in &a.3 { *sum.entry(*k).or_default() += f64::from(*n) } }
    println!("{} steps. Of all dots that show something this many change, in %: half of the steps {:.2}, one in ten {:.2}, the most {:.2}; all together {:.3}", all.len(), 100.0 * all[all.len() / 2].0, 100.0 * all[all.len() / 10].0, 100.0 * all[0].0, 100.0 * sum.values().sum::<f64>() / whole);
    let causes = ["level", "parts of it", "card or shape", "comes or goes", "ground", "ground's colour", "only its picture"];
    println!("{:>12} {}", "nearer than", causes.map(|c| format!("{c:>17}")).concat());
    for k in 0..RINGS.len() { println!("{:>12} {}", if RINGS[k] == f32::MAX { "the rest".into() } else { RINGS[k].to_string() }, causes.map(|c| format!("{:>17.3}", 100.0 * sum.get(&(k, c)).unwrap_or(&0.0) / whole)).concat()) }
    let mut whose: HashMap<(u32, &str), (f64, u32)> = HashMap::new();
    for a in &all { for (k, n) in &a.8 { let w = whose.entry(*k).or_default(); w.0 += f64::from(*n); w.1 += 1 } }
    let mut whose: Vec<_> = whose.into_iter().collect();
    whose.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    if let Some(file) = more.get(2) { std::fs::write(file, whose.iter().map(|w| format!("{:08x} {:.4} {} {}\n", w.0.0, 100.0 * w.1.0 / whole, w.1.1, w.0.1)).collect::<String>())? }
    for a in all.iter().take(6) { println!("worst: from {:?} to {:?}: {:.2} %", a.1, a.2, 100.0 * a.0) }
    if let Some(folder) = more.get(1) { for (k, a) in all.iter().filter(|a| !a.7.is_empty()).take(4).enumerate() { save(&format!("{folder}/pop-{k}.ppm"), &a.5, &a.6, &a.7)? } }
    Ok(())
}
