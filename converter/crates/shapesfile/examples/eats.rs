//! What the triangles of a file are spent on: eats <game> <file.dat> <file.txt> [every how many places [groups | seen | <other.dat>]].
//! For each place everything that its list draws all around: by kind, how many triangles, how many dots of the console's picture they give from the
//! middle of the place (all the way around, up and down), and how many lie wholly under the ground.
//! `groups`: also how many would be drawn if the triangles of each shape were put into its groups in another order.
//! `seen`: the same with groups by where their triangles are seen. `<other.dat>`: what one sees otherwise with that file, which has the same places.

use outdoors::game::{World, CELL};
use rayon::prelude::*;
use shapesfile::check::{Bytes, Corner, Entry, Read};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

const PLACE: f32 = 512.0;
/// Dots along a side of each of the six pictures; the console's has 417 for as much as it is deep, so one with this side has a quarter of its dots.
const SIDE: usize = 417;
const DOTS: f64 = 4.0;
const NEAR: f32 = 8.0;
/// So far under the ground is under it.
const UNDER: f32 = 2.0;

const KINDS: [&str; 13] = ["ground, near", "ground, far", "roads, pavement, floors", "rocks, cliffs, rubble", "houses and walls", "trees, cacti, bushes, grass", "fences, rails, poles, wires", "vehicles", "signs, lamps, lights", "small things", "far tiles (merged)", "cards of plants", "cards of the rest"];

/// The kind of a model by the words in its path.
fn kind(path: &str) -> usize {
    let p = path.to_ascii_lowercase().replace("streetdressing", "");
    let has = |w: &[&str]| w.iter().any(|w| p.contains(w));
    if has(&["roadchunk", "\\road", "scolroad", "pavement", "sidewalk", "curb", "parkinglot", "highway", "overpass", "bridge", "platform", "traintrack", "railroad", "\\rr"]) { 2 }
    else if has(&["rock", "boulder", "cliff", "canyon", "rubble", "mound", "cave", "crater", "stone"]) && !has(&["architecture", "sign"]) { 3 }
    else if has(&["\\trees\\", "tree", "cactus", "bush", "yucca", "plant", "grass", "shrub", "weed", "joshua", "stump", "brush", ".spt", "flora", "maize"]) { 5 }
    else if has(&["fence", "picket", "pole", "wire", "rail", "barbed", "cable", "flagpole", "chainlink", "guard"]) { 6 }
    else if has(&["vehicle", "\\car", "truck", "trailer", "mobilehome", "\\bus", "tractor", "motorcycle", "train", "wagon"]) { 7 }
    else if has(&["sign", "neon", "lamp", "light", "billboard", "banner", "poster"]) { 8 }
    else if has(&["architecture", "house", "home", "shack", "saloon", "building", "tower", "scol\\", "wall", "dungeon", "windmill", "barn", "tent"]) { 4 }
    else { 9 }
}

struct Shown {
    wide: usize,
    high: usize,
    /// 0 hides, 1 with holes, more: seen through.
    kind: u8,
    solid: Vec<bool>,
}

fn picture(p: &[u8]) -> Shown {
    let half = |at: usize| usize::from(p[at]) + 256 * usize::from(p[at + 1]);
    let (at, few, kind) = if p.starts_with(b"STEX") { (16, p[12] == 4, p[13]) } else { (24, true, 1) };
    let colours = if few { 16 } else { 256 };
    let of = |k: usize| if few { usize::from(p[at + 64 + k / 2] >> (4 * (k % 2)) & 15) } else { let k = usize::from(p[at + 4 * colours + k]); k & 0xe7 | (k & 8) << 1 | (k & 16) >> 1 };
    Shown { wide: half(8), high: half(10), kind, solid: (0..half(8) * half(10)).map(|k| p[at + 4 * of(k) + 3] >= 64).collect() }
}

type Point = ([f32; 3], [f32; 2]);

/// The six pictures around an eye: who is seen in each dot, and how far one over it is.
struct Around {
    who: Vec<u32>,
    depth: Vec<f32>,
    over: HashMap<u32, u32>,
}

impl Around {
    fn draw(&mut self, who: u32, eye: [f32; 3], t: [Point; 3], shown: Option<&Shown>) {
        let half = SIDE as f32 / 2.0;
        let c = t.map(|p| (std::array::from_fn::<f32, 3, _>(|i| p.0[i] - eye[i]), p.1));
        for face in 0..6 {
            let (a, sign) = (face / 2, if face % 2 == 0 { 1.0 } else { -1.0 });
            let v = c.map(|(d, uv)| [d[(a + 1) % 3], d[(a + 2) % 3], d[a] * sign, uv[0], uv[1]]);
            // Beside the picture as a whole?
            if v.iter().all(|v| v[2] < NEAR) || (0..2).any(|k| v.iter().all(|v| v[k] > v[2].max(0.0)) || v.iter().all(|v| v[k] < -v[2].max(0.0))) { continue }
            let mut clip: Vec<[f32; 5]> = Vec::with_capacity(4);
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
                        if let Some(t) = shown.filter(|t| t.kind > 0) {
                            let uv = [3, 4].map(|k| (b0 * w[0] * v[0][k] + b1 * w[1] * v[1][k] + b2 * w[2] * v[2][k]) / one);
                            let of = |v: f32, n: usize| ((v * n as f32).floor() as i64).rem_euclid(n as i64) as usize;
                            if t.kind > 1 { *self.over.entry(who).or_default() += 1; continue }
                            if !t.solid[of(uv[1], t.high) * t.wide + of(uv[0], t.wide)] { continue }
                        }
                        self.depth[at] = one;
                        self.who[at] = who;
                    }
                }
            }
        }
    }
}

struct Thing {
    model: usize,
    at: [f32; 3],
    scale: f32,
    turn: [f32; 4],
}

impl Thing {
    fn place(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.turn;
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let v = [x, y, z];
        let t = cross(v, p);
        let t = cross(v, std::array::from_fn(|i| t[i] + w * p[i]));
        std::array::from_fn(|i| (p[i] + 2.0 * t[i]) * self.scale + self.at[i])
    }
}

/// Of one kind or model, summed over places: triangles drawn, under the ground, drawn that show a dot, dots, and bytes of the store.
type Sum = [f64; 5];

struct Of<'a> {
    solids: Mutex<HashMap<u32, Arc<Vec<[[f32; 3]; 3]>>>>,
    r: Read<'a>,
    boxes: Vec<([f32; 3], [f32; 3], bool)>,
    /// By unit: its groups as first and end triangle, and per triangle texture and corners.
    #[allow(clippy::type_complexity)]
    shapes: Mutex<HashMap<u32, Arc<(Vec<(usize, usize)>, Vec<(u32, [Corner; 3])>)>>>,
    pictures: Mutex<HashMap<u32, Arc<Shown>>>,
    under: Mutex<HashMap<(u32, u32), Arc<Vec<bool>>>>,
    cells: HashMap<(i32, i32), Bytes>,
    /// By unit and way: the groups, each with its triangles and batches.
    #[allow(clippy::type_complexity)]
    ways: Mutex<HashMap<u32, Arc<Vec<Vec<(Vec<usize>, usize)>>>>>,
    always: Mutex<HashMap<u32, Arc<Vec<bool>>>>,
    items: Mutex<HashMap<String, Arc<Vec<gamedata::Transform>>>>,
}

fn word(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}
fn real(p: &[u8], at: usize) -> f32 {
    f32::from_bits(word(p, at))
}

impl<'a> Of<'a> {
    fn new(r: Read<'a>, homes: &[(i32, i32)]) -> Result<Of<'a>, String> {
        let boxes = (0..r.word(80) as usize).map(|m| { let at = r.word(84) as usize + 32 * m; let v = |k: usize| f32::from_bits(r.word(at + 4 * k)); ([v(0), v(1), v(2)], [v(3), v(4), v(5)], r.word(at + 24) & 0xffff != 0) }).collect();
        let mut cells = HashMap::new();
        for h in homes {
            let at = r.word(r.word(96) as usize + 4 * ((h.1 - r.word(44) as i32) * r.word(48) as i32 + h.0 - r.word(40) as i32) as usize);
            cells.insert(*h, r.payload(at, 0)?);
        }
        Ok(Of { ways: Mutex::default(), always: Mutex::default(), items: Mutex::default(), solids: Mutex::default(), r, boxes, shapes: Mutex::default(), pictures: Mutex::default(), under: Mutex::default(), cells })
    }
}

impl Of<'_> {
    fn unit(&self, at: u32) -> Arc<(Vec<(usize, usize)>, Vec<(u32, [Corner; 3])>)> {
        if let Some(u) = self.shapes.lock().unwrap().get(&at) { return u.clone() }
        let p = self.r.payload(at, 0).expect("a sound file");
        let batches = self.r.batches(&p);
        let mut starts = vec![0];
        let mut all = vec![];
        for (texture, _, corners) in batches {
            let mut it = corners.into_iter();
            while let (Some(a), Some(b), Some(c)) = (it.next(), it.next(), it.next()) { all.push((texture, [a, b, c])) }
            starts.push(all.len());
        }
        let b = p.as_ref();
        let groups = if b.starts_with(b"SHPL") { (0..word(b, 8) as usize).map(|g| { let (f, n) = (word(b, 32 + 32 * g) as usize, word(b, 36 + 32 * g) as usize); (starts[f], starts[f + n]) }).collect() } else { vec![(0, all.len())] };
        let u = Arc::new((groups, all));
        self.shapes.lock().unwrap().insert(at, u.clone());
        u
    }
    fn shown(&self, at: u32) -> Arc<Shown> {
        self.pictures.lock().unwrap().entry(at).or_insert_with(|| Arc::new(picture(self.r.payload(at, 0).expect("a sound file").as_ref()))).clone()
    }
    fn thing(&self, home: (i32, i32), id: u32) -> Thing {
        self.there(home, id).expect("a sound file")
    }
    fn there(&self, home: (i32, i32), id: u32) -> Option<Thing> {
        let p = self.cells[&home].as_ref();
        let (mut low, mut high) = (0, word(p, 12) as usize);
        while low < high {
            let m = usize::midpoint(low, high);
            if word(p, 24 + 32 * m) < id { low = m + 1 } else { high = m }
        }
        let e = 24 + 32 * low;
        if low == word(p, 12) as usize || word(p, e) != id { return None }
        let q = |k: usize| f32::from(i16::from_le_bytes([p[e + 24 + 2 * k], p[e + 25 + 2 * k]])) / 32767.0;
        Some(Thing { model: word(p, e + 4) as usize, at: [0, 1, 2].map(|k| real(p, e + 8 + 4 * k)), scale: real(p, e + 20), turn: [0, 1, 2, 3].map(q) })
    }
}

impl Of<'_> {
    /// Whether something solid that the cell names is nearer than 18 to somebody with this eye, somewhere between 34 and 124 over the floor.
    fn stops(&self, home: (i32, i32), eye: [f32; 3]) -> bool {
        let p = self.cells[&home].as_ref();
        (0..word(p, 12) as usize).any(|i| {
            let t = self.there(home, word(p, 24 + 32 * i)).expect("it is in this cell");
            let unit = self.r.word(self.r.word(84) as usize + 32 * t.model + 28);
            let (low, high, _) = self.boxes[t.model];
            let (m, long) = (t.place([0, 1, 2].map(|k| (low[k] + high[k]) / 2.0)), (0..3).map(|k| (high[k] - low[k]).powi(2)).sum::<f32>().sqrt() / 2.0 * t.scale);
            if unit == u32::MAX || (m[0] - eye[0]).hypot(m[1] - eye[1]) > 2.0 * long + 100.0 { return false }
            let known = self.solids.lock().unwrap().get(&unit).cloned();
            let all = known.unwrap_or_else(|| {
                let p = self.r.payload(unit, 0).expect("a solid");
                let p = p.as_ref();
                let (low, step) = ([real(p, 16), real(p, 20), real(p, 52)], real(p, 56));
                let at = word(p, 48) as usize;
                let v: Vec<[[f32; 3]; 3]> = (0..word(p, 36) as usize).map(|n| [0, 1, 2].map(|c| [0, 1, 2].map(|k| { let b = at + 24 * n + 6 * c + 2 * k; low[k] + f32::from(u16::from_le_bytes([p[b], p[b + 1]])) * step }))).collect();
                let v = Arc::new(v);
                self.solids.lock().unwrap().insert(unit, v.clone());
                v
            });
            all.iter().any(|tri| {
                let c = tri.map(|p| t.place(p));
                if (0..2).any(|k| c.iter().all(|p| p[k] > eye[k] + 18.0) || c.iter().all(|p| p[k] < eye[k] - 18.0)) { return false }
                // Cut by a level at every third unit.
                (0..=30).map(|k| eye[2] - 80.0 + 3.0 * k as f32).any(|z| {
                    let cut: Vec<[f32; 2]> = (0..3).filter_map(|i| {
                        let (a, b) = (c[i], c[(i + 1) % 3]);
                        ((a[2] < z) != (b[2] < z)).then(|| { let f = (z - a[2]) / (b[2] - a[2]); [a[0] + (b[0] - a[0]) * f - eye[0], a[1] + (b[1] - a[1]) * f - eye[1]] })
                    }).collect();
                    let [a, b] = cut[..] else { return false };
                    let u = [b[0] - a[0], b[1] - a[1]];
                    let f = (-(a[0] * u[0] + a[1] * u[1]) / (u[0] * u[0] + u[1] * u[1]).max(1e-9)).clamp(0.0, 1.0);
                    (a[0] + u[0] * f).hypot(a[1] + u[1] * f) < 18.0
                })
            })
        })
    }

    /// The triangles of a card.
    fn card(&self, t: &Thing) -> Vec<[Point; 3]> {
        let (low, high, sides) = self.boxes[t.model];
        let (mid, beside) = (std::array::from_fn::<f32, 3, _>(|i| (low[i] + high[i]) / 2.0), high[2] - low[2] > (high[0] - low[0]).max(high[1] - low[1]));
        (0..2).flat_map(|side| {
            let at = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(su, up)| {
                let mut p = [mid[0], mid[1], low[2] + (high[2] - low[2]) * up];
                p[side] = low[side] + (high[side] - low[side]) * su;
                let s = side as f32;
                let uv = if !sides { [su, 0.999 - 0.998 * up] } else if beside { [(s + 0.02 + 0.96 * su) / 2.0, 0.99 - 0.98 * up] } else { [0.01 + 0.98 * su, (s + 0.02 + 0.96 * (1.0 - up)) / 2.0] };
                (t.place(p), uv)
            });
            [[0, 1, 2], [0, 2, 3]].map(|c| c.map(|i| at[i]))
        }).collect()
    }
}

struct Found {
    kinds: Vec<Sum>,
    models: HashMap<String, Sum>,
    /// Bytes of shapes in the store: all; of triangles that are under the ground in each use that draws them; in groups that no use draws.
    store: [f64; 3],
    /// Dots with nothing: the sky.
    sky: f64,
    /// Triangles under the ground in groups by how much of the group is: up to a quarter, half, three quarters, less than all, all.
    parts: [f64; 5],
    triangles: f64,
    /// Dots shown by triangles that are said to be under the ground.
    wrong: f64,
    ways: Vec<Way>,
    /// Each use: thing, unit, mask, and which of its triangles is seen, a bit each.
    seen: Vec<(u32, u32, u64, Vec<u8>)>,
    /// Triangles drawn that are under the ground wherever their model stands in the world that was read.
    always: f64,
    /// Bytes of the shapes of rocks in the store; and if each rock had one of its own without what is under the ground there.
    rocks: [f64; 2],
    /// Triangles by kind and level.
    levels: Vec<[f64; 6]>,
}

/// Of things that are neither ground nor merged: triangles, batches, triangles under the ground and bytes of masks that would be drawn.
type Way = [f64; 4];

fn place(o: &Of, world: &World, names: &HashMap<u32, String>, e: &Entry, feet: [f32; 3]) -> Found {
    let eye = [feet[0], feet[1], feet[2] + 114.0];
    let mut a = Around { who: vec![u32::MAX; 6 * SIDE * SIDE], depth: vec![0.0; 6 * SIDE * SIDE], over: HashMap::new() };
    let mut f = Found { kinds: vec![Sum::default(); KINDS.len()], models: HashMap::new(), store: [0.0; 3], sky: 0.0, parts: [0.0; 5], triangles: 0.0, wrong: 0.0, ways: vec![], seen: vec![], always: 0.0, rocks: [0.0; 2], levels: vec![[0.0; 6]; KINDS.len()] };
    let here: HashMap<u32, Arc<Shown>> = e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 2).map(|&u| (o.r.units[u as usize].key, o.shown(u))).collect();
    // The kind and the thing of each triangle that is drawn, by the number that the pictures know it by.
    let mut whose: Vec<(usize, u32)> = vec![];
    let mut buried: Vec<usize> = vec![];
    let home = (e.square.0.div_euclid((CELL / PLACE) as i32), e.square.1.div_euclid((CELL / PLACE) as i32));
    for &u in e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 3 && o.r.units[u as usize].made) {
        let kind = (o.r.units[u as usize].key & 1) as usize;
        for (texture, t) in &o.unit(u).1 {
            whose.push((kind, u32::MAX));
            a.draw(whose.len() as u32 - 1, eye, [0, 1, 2].map(|k| (t[k].position, t[k].uv)), here.get(texture).map(|t| &**t).filter(|_| false));
        }
    }
    let mut used: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
    for (id, shape, level, mask) in e.drawn().expect("a sound file") {
        let t = o.thing(home, id);
        let far = id >> 24 == 0xfe;
        let name = if far { "merged" } else { names.get(&id).map_or("?", |n| n) };
        let k = if far { 10 } else { kind(name) };
        if level == 15 {
            let k = if k == 5 { 11 } else { 12 };
            let shown = o.shown(o.r.find(1, t.model as u32, 0).expect("a card"));
            for c in o.card(&t) {
                whose.push((k, id));
                a.draw(whose.len() as u32 - 1, eye, c, Some(&shown));
            }
            continue;
        }
        let u = o.r.find(0, (t.model as u32) << 8 | u32::from(shape), level).expect("a shape");
        used.entry(u).or_default().push((id, mask));
        let unit = o.unit(u);
        let known = o.under.lock().unwrap().get(&(id, u)).cloned();
        let under = known.unwrap_or_else(|| {
            let w = Arc::new(unit.1.iter().map(|c| c.1.iter().all(|c| { let p = t.place(c.position); world.ground(p[0], p[1]).is_some_and(|g| p[2] < g - UNDER) })).collect::<Vec<_>>());
            o.under.lock().unwrap().insert((id, u), w.clone());
            w
        });
        for (g, &(from, to)) in unit.0.iter().enumerate() {
            if mask >> g & 1 == 0 { continue }
            let low = under[from..to].iter().filter(|u| **u).count();
            let share = low as f64 / (to - from) as f64;
            f.parts[if share <= 0.25 { 0 } else if share <= 0.5 { 1 } else if share <= 0.75 { 2 } else if share < 1.0 { 3 } else { 4 }] += low as f64;
            f.kinds[k][1] += low as f64;
            f.levels[k][usize::from(level)] += (to - from) as f64;
            f.models.entry(name.to_string()).or_default()[1] += low as f64;
            for (nth, (texture, c)) in (from..).zip(&unit.1[from..to]) {
                if under[nth] { buried.push(whose.len()) }
                whose.push((k, id));
                a.draw(whose.len() as u32 - 1, eye, [0, 1, 2].map(|i| (t.place(c[i].position), c[i].uv)), here.get(texture).map(|t| &**t));
            }
        }
    }
    let mut dots = vec![0u32; whose.len()];
    for &w in &a.who {
        if w == u32::MAX { f.sky += DOTS } else { dots[w as usize] += 1 }
    }
    a.over.iter().for_each(|(&w, n)| dots[w as usize] += n);
    f.wrong = buried.iter().map(|&b| f64::from(dots[b]) * DOTS).sum();
    let known: HashMap<u32, &str> = whose.iter().map(|w| w.1).collect::<HashSet<_>>().into_iter().map(|id| (id, if id == u32::MAX { "the ground" } else if id >> 24 == 0xfe { "merged" } else { names.get(&id).map_or("?", |n| n) })).collect();
    for (&(k, id), &n) in whose.iter().zip(&dots) {
        let m = f.models.entry(known[&id].to_string()).or_default();
        for s in [&mut f.kinds[k], m] {
            s[0] += 1.0;
            s[2] += f64::from(n > 0);
            s[3] += f64::from(n) * DOTS;
        }
    }
    f.triangles = whose.len() as f64;
    for (u, uses) in used {
        let unit = o.unit(u);
        let ram = f64::from(o.r.units[u as usize].memory());
        let each = ram / unit.1.len() as f64;
        let id = uses[0].0;
        let k = if id >> 24 == 0xfe { 10 } else { kind(known[&id]) };
        f.store[0] += ram;
        if k == 3 {
            f.rocks[0] += ram;
            f.rocks[1] += uses.iter().map(|x| { let b = o.under.lock().unwrap()[&(x.0, u)].clone(); each * b.iter().filter(|b| !**b).count() as f64 }).sum::<f64>();
        }
        f.kinds[k][4] += ram;
        f.models.entry(known[&id].to_string()).or_default()[4] += ram;
        for (g, &(from, to)) in unit.0.iter().enumerate() {
            let by: Vec<_> = uses.iter().filter(|u| u.1 >> g & 1 == 1).map(|x| o.under.lock().unwrap()[&(x.0, u)].clone()).collect();
            if by.is_empty() { f.store[2] += each * (to - from) as f64 } else { f.store[1] += each * (from..to).filter(|&t| by.iter().all(|b| b[t])).count() as f64 }
        }
    }
    f
}

const WAYS: [&str; 8] = ["each triangle for itself (nothing can do better)", "as they are", "as they are, groups of one batch", "bands of height, 4", "how often it is under the ground, 4 classes", "the same, groups of one batch", "like with like, by where it is under it", "the same, groups of one batch"];

/// The groups of a shape with its triangles in another order. The triangles of a picture stay together, 24 to a batch.
fn ways(o: &Of, world: &World, name: &str, u: u32) -> Arc<Vec<Vec<(Vec<usize>, usize)>>> {
    if let Some(w) = o.ways.lock().unwrap().get(&u) { return w.clone() }
    let unit = o.unit(u);
    let items = o.items.lock().unwrap().entry(name.to_string()).or_insert_with(|| Arc::new(world.cells.values().flat_map(|c| &c.items).filter(|i| world.models[i.model] == name).map(|i| i.at).collect())).clone();
    // Where each triangle is under the ground, of all the places where the model stands; those where all or nothing is say nothing.
    let mut sign: Vec<Vec<bool>> = vec![vec![]; unit.1.len()];
    let mut always = vec![!items.is_empty(); unit.1.len()];
    for at in items.iter() {
        let low: Vec<bool> = unit.1.iter().map(|c| c.1.iter().all(|c| { let p = at.place(c.position); world.ground(p[0], p[1]).is_some_and(|g| p[2] < g - UNDER) })).collect();
        always.iter_mut().zip(&low).for_each(|(a, l)| *a &= l);
        if low.iter().any(|l| *l) && !low.iter().all(|l| *l) { sign.iter_mut().zip(low).for_each(|(s, l)| s.push(l)) }
    }
    o.always.lock().unwrap().insert(u, Arc::new(always));
    let (low, high) = unit.1.iter().flat_map(|t| &t.1).fold((f32::MAX, f32::MIN), |r, c| (r.0.min(c.position[2]), r.1.max(c.position[2])));
    let band = |t: usize| (((unit.1[t].1.iter().map(|c| c.position[2]).sum::<f32>() / 3.0 - low) / (high - low).max(1.0) * 4.0) as usize).min(3);
    let often = |t: usize| { let n = sign[t].iter().filter(|s| **s).count(); if n == 0 { 0 } else { 1 + (n * 3 / (sign[t].len() + 1)).min(2) } };
    let mut kinds: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    unit.1.iter().enumerate().for_each(|(t, c)| kinds.entry(c.0).or_default().push(t));
    let made = |order: &dyn Fn(&[usize], usize) -> Vec<usize>, one: bool| {
        let least = if one { 1 } else { 2 };
        let batches: Vec<Vec<usize>> = kinds.values().flat_map(|k| order(k, 24 * least).chunks(24).map(<[usize]>::to_vec).collect::<Vec<_>>()).collect();
        let most = least.max(batches.len().div_ceil(64));
        batches.chunks(most).map(|b| (b.concat(), b.len())).collect::<Vec<_>>()
    };
    let same = |k: &[usize], _| k.to_vec();
    let bands = |k: &[usize], _| { let mut k = k.to_vec(); k.sort_by_key(|&t| band(t)); k };
    let classes = |k: &[usize], _| { let mut k = k.to_vec(); k.sort_by_key(|&t| often(t)); k };
    let like = |k: &[usize], n: usize| {
        let mut left = k.to_vec();
        left.sort_by_key(|&t| std::cmp::Reverse(often(t)));
        let mut out = vec![];
        while let Some(&first) = left.first() {
            let mut near: Vec<(usize, usize)> = left.iter().enumerate().map(|(i, &t)| (sign[t].iter().zip(&sign[first]).filter(|s| s.0 != s.1).count(), i)).collect();
            near.sort_unstable();
            near.truncate(n);
            let took: HashSet<usize> = near.iter().map(|n| n.1).collect();
            out.extend(near.iter().map(|n| left[n.1]));
            left = left.into_iter().enumerate().filter(|t| !took.contains(&t.0)).map(|t| t.1).collect();
        }
        out
    };
    let alone = (0..unit.1.len()).map(|t| (vec![t], 0)).collect();
    let w = Arc::new(vec![alone, made(&same, false), made(&same, true), made(&bands, false), made(&classes, false), made(&classes, true), made(&like, false), made(&like, true)]);
    o.ways.lock().unwrap().insert(u, w.clone());
    w
}

/// Where one can stand in a place, as `Shared::eyes` has it.
fn eyes(world: &World, q: (i32, i32), most: usize) -> Vec<[f32; 3]> {
    let low = [q.0 as f32 * PLACE, q.1 as f32 * PLACE];
    let g = [low[0], low[1]].map(|v| (v / CELL).floor() as i32);
    let gap = |f: &[f32; 3]| (0..2).map(|i| (low[i] - f[i]).max(f[i] - low[i] - PLACE).max(0.0).powi(2)).sum::<f32>().sqrt();
    let floors: Vec<[f32; 3]> = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (g[0] + x, g[1] + y))).filter_map(|g| world.cells.get(&g)).flat_map(|c| &c.floors).filter(|f| gap(f) < 100.0).copied().collect();
    let (mut out, mut far): (Vec<[f32; 3]>, _) = (vec![], vec![f32::MAX; floors.len()]);
    while out.len() < most {
        let Some((i, d)) = far.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { break };
        if *d < 60.0 { break }
        let p = floors[i];
        floors.iter().zip(&mut far).for_each(|(f, d)| *d = d.min((0..3).map(|i| (f[i] - p[i]).powi(2)).sum::<f32>().sqrt()));
        out.push([p[0], p[1], p[2] + if out.len() % 2 == 0 { 114.0 } else { 185.0 }]);
    }
    out
}

/// All that is in the list of a place with all of its groups, and the uses: thing, unit, mask, and their first triangle in it.
fn staged(o: &Of, e: &Entry) -> (room::Room, Vec<(u32, u32, u64, usize)>) {
    let blank = |alpha| room::Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha };
    let mut room = room::Room { id: 0, doors: vec![], visible: None, light: None, spawn: [0.0; 3], yaw: 0.0, background: [0; 3], collision: room::Collision::build(&[]).expect("nothing"), opaque: 0, textures: vec![blank(room::Alpha::Opaque), blank(room::Alpha::Cutout)], batches: vec![], vertices: vec![], loose: vec![] };
    let here: HashMap<u32, u8> = e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 2).map(|&u| (o.r.units[u as usize].key, o.shown(u).kind)).collect();
    let add = |room: &mut room::Room, all: &[(u32, [Corner; 3])], at: &dyn Fn([f32; 3]) -> [f32; 3], ground: bool| {
        for some in all.chunks(24) {
            let first = room.vertices.len();
            room.vertices.extend(some.iter().flat_map(|t| &t.1).map(|c| room::Vertex { position: at(c.position), uv: [0.0; 2], color: [128; 4] }));
            let (min, max) = room.vertices[first..].iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), v| (std::array::from_fn(|i| l[i].min(v.position[i])), std::array::from_fn(|i| h[i].max(v.position[i]))));
            let holes = !ground && some.iter().any(|t| here.get(&t.0).is_some_and(|k| *k > 0));
            room.batches.push(room::Batch { texture: u32::from(holes), first: first as u32, count: some.len() as u32 * 3, min, max });
        }
    };
    for &u in e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 3 && o.r.units[u as usize].made) { add(&mut room, &o.unit(u).1, &|p| p, true) }
    let home = (e.square.0.div_euclid(8), e.square.1.div_euclid(8));
    let mut uses = vec![];
    let mut first = room.vertices.len() / 3;
    for (id, shape, level, mask) in e.drawn().expect("a sound file") {
        if level == 15 { continue }
        let t = o.thing(home, id);
        let u = o.r.find(0, (t.model as u32) << 8 | u32::from(shape), level).expect("a shape");
        let unit = o.unit(u);
        add(&mut room, &unit.1, &|p| t.place(p), false);
        uses.push((id, u, mask, first));
        first += unit.1.len();
    }
    (room, uses)
}

/// What each way would draw here: a group is drawn when one of its triangles is seen from one of the eyes.
fn regrouped(o: &Of, world: &World, names: &HashMap<u32, String>, e: &Entry) -> (Vec<Way>, f64, Vec<(u32, u32, u64, Vec<u8>)>) {
    let home = (e.square.0.div_euclid(8), e.square.1.div_euclid(8));
    let (room, uses) = staged(o, e);
    let look: Vec<_> = eyes(world, e.square, 5).into_iter().map(|e| (e, 1)).collect();
    let seen = room::visible::triangles(&room, &look);
    let kept = uses.iter().map(|&(id, u, mask, first)| (id, u, mask, seen[first..first + o.unit(u).1.len()].chunks(8).map(|c| c.iter().enumerate().fold(0u8, |b, s| b | u8::from(*s.1 != 0) << s.0)).collect())).collect();
    let mut out = vec![Way::default(); WAYS.len() + 1];
    let mut always = 0.0;
    for (id, u, mask, first) in uses.into_iter().filter(|u| u.0 >> 24 != 0xfe) {
        let Some(name) = names.get(&id) else { continue };
        let unit = o.unit(u);
        let t = o.thing(home, id);
        let under: Vec<bool> = unit.1.iter().map(|c| c.1.iter().all(|c| { let p = t.place(c.position); world.ground(p[0], p[1]).is_some_and(|g| p[2] < g - UNDER) })).collect();
        // As the masks of the file have it, then the ways.
        for &(from, to) in unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| g.1) {
            out[0][0] += (to - from) as f64;
            out[0][1] += (to - from).div_ceil(24) as f64;
            out[0][2] += under[from..to].iter().filter(|u| **u).count() as f64;
        }
        let made = ways(o, world, name, u);
        let low = o.always.lock().unwrap()[&u].clone();
        always += unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| low[g.1.0..g.1.1].iter().filter(|l| **l).count()).sum::<usize>() as f64;
        for (w, way) in made.iter().enumerate() {
            let mut last = 0;
            for (g, (all, batches)) in way.iter().enumerate().filter(|g| g.1.0.iter().any(|&t| seen[first + t] != 0)) {
                last = g / 8 + 1;
                out[w + 1][0] += all.len() as f64;
                out[w + 1][1] += *batches as f64;
                out[w + 1][2] += all.iter().filter(|&&t| under[t]).count() as f64;
            }
            out[w + 1][3] += last as f64;
        }
    }
    (out, always, kept)
}

/// If each thing had shapes of its own, without what is under the ground there, or without what nobody sees from any place: per kind.
fn own(o: &Of, inside: &HashMap<u32, bool>, map: &[usize], names: &HashMap<u32, String>, all: &[Found]) {
    let of = |id: u32| if id >> 24 == 0xfe { 10 } else { names.get(&id).map_or(9, |n| kind(n)) };
    let mut ever: HashMap<(u32, u32), Vec<u8>> = HashMap::new();
    for (id, u, _, seen) in all.iter().flat_map(|f| &f.seen) {
        let e = ever.entry((*id, *u)).or_insert_with(|| vec![0; seen.len()]);
        e.iter_mut().zip(seen).for_each(|(e, s)| *e |= s);
    }
    let bit = |b: &[u8], t: usize| b[t / 8] >> (t % 8) & 1 == 1;
    let under = o.under.lock().unwrap();
    // Per thing and unit: the groups of what is left, first without what is under the ground, then only what is ever seen.
    type Left = [(Vec<Vec<usize>>, usize); 2];
    let left: HashMap<(u32, u32), Left> = ever.iter().map(|(&(id, u), seen)| {
        let unit = o.unit(u);
        let made = |keep: &dyn Fn(usize) -> bool| {
            let mut kinds: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            unit.1.iter().enumerate().filter(|t| keep(t.0)).for_each(|(t, c)| kinds.entry(c.0).or_default().push(t));
            let batches: Vec<Vec<usize>> = kinds.values().flat_map(|k| k.chunks(24).map(<[usize]>::to_vec)).collect();
            (batches.chunks(2.max(batches.len().div_ceil(64))).map(<[Vec<usize>]>::concat).collect::<Vec<_>>(), kinds.values().map(Vec::len).sum())
        };
        let low = &under[&(id, u)];
        ((id, u), [made(&|t| !low[t]), made(&|t| bit(seen, t))])
    }).collect();
    drop(under);
    let n = all.len() as f64;
    let share = |u: u32, k: usize| k as f64 / o.unit(u).1.len() as f64;
    let ram = |u: u32| f64::from(o.r.units[u as usize].memory()) / 1024.0;
    let disc = |u: u32| f64::from(o.r.copies[o.r.units[u as usize].first as usize].1) / 1_048_576.0;
    println!("things of the area and of the whole map, by kind: {}", (2..10).map(|k| format!("{} {} of {}", KINDS[k], inside.iter().filter(|i| *i.1 && of(*i.0) == k).count(), map[k])).collect::<Vec<_>>().join("; "));
    println!("shapes of their own for each thing: A without what is under the ground there, B only with what is seen from one of the {} places (five eyes each)\n{:30} {:>27} {:>21} {:>23} {:>28} {:>17} {:>7} {:>7} {:>7}\n{:30} {:>8} {:>8} {:>9} {:>7} {:>6} {:>6} {:>7} {:>7} {:>7} {:>8} {:>9} {:>9} {:>8} {:>8}", all.len(), "", "triangles drawn in a place", "batches in a place", "KiB in the store", "MiB on the disc, once each", "of the area's own", "things", "units", "own", "", "now", "A", "B", "now", "A", "B", "now", "A", "B", "now", "A", "B", "A", "B");
    for (k, name) in KINDS.iter().enumerate().filter(|k| (2..11).contains(&k.0)) {
        let (mut drawn, mut store, mut whole, mut batches, mut here) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 2]);
        for f in all {
            let mut units = HashSet::new();
            for (id, u, mask, seen) in f.seen.iter().filter(|s| of(s.0) == k) {
                let unit = o.unit(*u);
                drawn[0] += unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| g.1.1 - g.1.0).sum::<usize>() as f64 / n;
                batches[0] += unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| (g.1.1 - g.1.0).div_ceil(24)).sum::<usize>() as f64 / n;
                if units.insert(*u) { store[0] += ram(*u) / n }
                for (w, (groups, all)) in left[&(*id, *u)].iter().enumerate() {
                    drawn[w + 1] += groups.iter().filter(|g| g.iter().any(|&t| bit(seen, t))).map(Vec::len).sum::<usize>() as f64 / n;
                    batches[w + 1] += groups.iter().filter(|g| g.iter().any(|&t| bit(seen, t))).map(|g| g.len().div_ceil(24)).sum::<usize>() as f64 / n;
                    store[w + 1] += ram(*u) * share(*u, *all) / n;
                }
            }
        }
        let mine: Vec<_> = left.iter().filter(|l| of(l.0.0) == k).collect();
        let units: HashSet<u32> = mine.iter().map(|m| m.0.1).collect();
        whole[0] = units.iter().map(|&u| disc(u)).sum();
        for (&(id, u), l) in &mine {
            (0..2).for_each(|w| { let d = disc(u) * share(u, l[w].1); whole[w + 1] += d; if inside.get(&id) == Some(&true) { here[w] += d } });
        }
        println!("{name:30} {:8.0} {:8.0} {:9.0} {:7.0} {:6.0} {:6.0} {:7.0} {:7.0} {:7.0} {:8.1} {:9.1} {:9.1} {:8.1} {:8.1} {:7} {:7} {:7}", drawn[0], drawn[1], drawn[2], batches[0], batches[1], batches[2], store[0], store[1], store[2], whole[0], whole[1], whole[2], here[0], here[1], mine.iter().map(|m| m.0.0).collect::<HashSet<_>>().len(), units.len(), mine.len());
    }
    // Only for rocks of which so much is under the ground, the others share theirs as now.
    println!("\nrocks with a shape of their own (A) only where at least so much of it is under the ground\n{:>9} {:>9} {:>8} {:>10} {:>14} {:>17} {:>7}", "at least", "triangles", "batches", "KiB, store", "MiB, all once", "MiB, area's own", "own");
    let mine: Vec<_> = left.keys().filter(|l| of(l.0) == 3).collect();
    for least in [2.0, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0] {
        let own = |id: u32, u: u32| 1.0 - share(u, left[&(id, u)][0].1) >= least;
        let (mut drawn, mut batches, mut store) = (0.0, 0.0, 0.0);
        for f in all {
            let mut units = HashSet::new();
            for (id, u, mask, seen) in f.seen.iter().filter(|s| of(s.0) == 3) {
                let add: Vec<usize> = if own(*id, *u) {
                    store += ram(*u) * share(*u, left[&(*id, *u)][0].1) / n;
                    left[&(*id, *u)][0].0.iter().filter(|g| g.iter().any(|&t| bit(seen, t))).map(Vec::len).collect()
                } else {
                    if units.insert(*u) { store += ram(*u) / n }
                    o.unit(*u).0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| g.1.1 - g.1.0).collect()
                };
                drawn += add.iter().sum::<usize>() as f64 / n;
                batches += add.iter().map(|a| a.div_ceil(24)).sum::<usize>() as f64 / n;
            }
        }
        let shared: f64 = mine.iter().filter(|m| !own(m.0, m.1)).map(|m| m.1).collect::<HashSet<_>>().into_iter().map(disc).sum();
        let some: Vec<_> = mine.iter().filter(|m| own(m.0, m.1)).collect();
        let size = |inner: bool| some.iter().filter(|m| !inner || inside.get(&m.0) == Some(&true)).map(|m| disc(m.1) * share(m.1, left[&(m.0, m.1)][0].1)).sum::<f64>();
        println!("{:>8.0} % {drawn:9.0} {batches:8.0} {store:10.0} {:14.1} {:17.1} {:7}", 100.0 * least, shared + size(false), size(true), some.len());
    }
    println!();
}

/// A use of a place: thing, unit, mask of the file, which triangles are seen from the five eyes, and how many dots of them from two others.
struct Seen {
    id: u32,
    u: u32,
    mask: u64,
    seen: Vec<u64>,
    dots: Vec<(u32, u32)>,
}

fn bit(b: &[u64], t: usize) -> bool {
    b[t / 64] >> (t % 64) & 1 == 1
}

const TIGHT: [&str; 5] = ["as they are, one batch", "by where it is buried, one batch", "by where it is seen, one batch", "by where it is seen, eighths of the shape kept apart", "by where it is seen, the most alike, eighths apart"];

/// Groups of one batch by where their triangles are seen over all places of the file, against those by where they are under the ground; and how many
/// dots are missing from two eyes in every fourth place that are none of the five for which the masks are made.
fn tight(o: &Of, world: &World, names: &HashMap<u32, String>, entries: &[Entry], most: usize) {
    let places: Vec<Vec<Seen>> = entries.par_iter().enumerate().map(|(n, e)| {
        let (room, uses) = staged(o, e);
        let look: Vec<_> = eyes(world, e.square, most).into_iter().map(|e| (e, 1)).collect();
        let seen = room::visible::triangles(&room, &look);
        let mut dots = vec![0u32; seen.len()];
        if n % 4 == 0 {
            let g = [e.square.0, e.square.1].map(|v| v.div_euclid(8));
            let floors: Vec<_> = world.cells.get(&(g[0], g[1])).into_iter().flat_map(|c| &c.floors).filter(|f| ((f[0] / PLACE).floor() as i32, (f[1] / PLACE).floor() as i32) == e.square).collect();
            let here: HashMap<u32, Arc<Shown>> = e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 2).map(|&u| (o.r.units[u as usize].key, o.shown(u))).collect();
            // The picture of each triangle.
            let mut shows: Vec<Option<u32>> = vec![None; uses.first().map_or(seen.len(), |u| u.3)];
            uses.iter().for_each(|u| shows.extend(o.unit(u.1).1.iter().map(|t| Some(t.0))));
            for k in 0..2 {
                let Some(f) = floors.get((n * 7919 + k * 104_729 + 13) % floors.len().max(1)) else { continue };
                // Between two of the points that eyes are chosen from.
                let off = |g: &[f32; 3]| (g[0] - f[0]).hypot(g[1] - f[1]);
                let other = floors.iter().filter(|g| off(g) > 1.0).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(f);
                let f: [f32; 3] = std::array::from_fn(|i| (f[i] + other[i]) / 2.0);
                let eye = [f[0], f[1], f[2] + if k == 0 { 114.0 } else { 185.0 }];
                let mut a = Around { who: vec![u32::MAX; 6 * SIDE * SIDE], depth: vec![0.0; 6 * SIDE * SIDE], over: HashMap::new() };
                // In the order of the room; the pictures' own places are needed for the holes.
                let mut first = 0;
                for b in room.vertices.chunks(3).take(shows.len() - uses.iter().map(|u| o.unit(u.1).1.len()).sum::<usize>()) {
                    a.draw(first, eye, [0, 1, 2].map(|i| (b[i].position, [0.0; 2])), None);
                    first += 1;
                }
                for u in &uses {
                    for (t, c) in &o.unit(u.1).1 {
                        let v = &room.vertices[3 * first as usize..];
                        a.draw(first, eye, [0, 1, 2].map(|i| (v[i].position, c[i].uv)), here.get(t).map(|t| &**t));
                        first += 1;
                    }
                }
                a.who.iter().filter(|w| **w != u32::MAX).for_each(|w| dots[*w as usize] += 1);
                a.over.iter().for_each(|(w, n)| dots[*w as usize] += n);
            }
        }
        uses.into_iter().map(|(id, u, mask, first)| {
            let n = o.unit(u).1.len();
            let mut bits = vec![0u64; n.div_ceil(64)];
            (0..n).filter(|t| seen[first + t] != 0).for_each(|t| bits[t / 64] |= 1 << (t % 64));
            Seen { id, u, mask, seen: bits, dots: (0..n).filter(|t| dots[first + t] > 0).map(|t| (t as u32, dots[first + t])).collect() }
        }).collect()
    }).collect();
    let mut of: BTreeMap<u32, Vec<&Seen>> = BTreeMap::new();
    places.iter().flatten().for_each(|s| of.entry(s.u).or_default().push(s));
    // By unit and way the groups: triangles and batches.
    let made: HashMap<u32, Vec<Vec<(Vec<usize>, usize)>>> = of.par_iter().map(|(&u, uses)| {
        let unit = o.unit(u);
        let n = unit.1.len();
        let words = uses.len().div_ceil(64);
        let mut sign = vec![vec![0u64; words]; n];
        for (k, s) in uses.iter().enumerate() {
            for t in (0..n).filter(|&t| bit(&s.seen, t)) { sign[t][k / 64] |= 1 << (k % 64) }
        }
        let mut kinds: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        unit.1.iter().enumerate().for_each(|(t, c)| kinds.entry(c.0).or_default().push(t));
        let (low, high) = unit.1.iter().flat_map(|t| &t.1).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), c| (std::array::from_fn(|i| l[i].min(c.position[i])), std::array::from_fn(|i| h[i].max(c.position[i]))));
        let eighth = |t: usize| (0..3).fold(0, |k, i| k * 2 + usize::from(unit.1[t].1.iter().map(|c| c.position[i]).sum::<f32>() / 3.0 > (low[i] + high[i]) / 2.0));
        let like = |k: &[usize], sign: &[Vec<u64>], apart: bool, alike: bool| {
            let count: Vec<u32> = sign.iter().map(|s| s.iter().map(|w| w.count_ones()).sum()).collect();
            let mut left = k.to_vec();
            let mut out = vec![];
            while !left.is_empty() {
                let first = left.iter().enumerate().max_by_key(|t| (count[*t.1], std::cmp::Reverse(t.0))).expect("some are left").0;
                let mut t = left.remove(first);
                let part = eighth(t);
                let mut all = sign[t].clone();
                out.push(t);
                for _ in 1..24 {
                    let share = |t: usize| { let (both, any) = sign[t].iter().zip(&all).fold((0, 0), |n, (s, a)| (n.0 + (s & a).count_ones(), n.1 + (s | a).count_ones())); if alike { u64::from(any - both) * 1_000_000 / u64::from(any.max(1)) } else { 0 } };
                    let best = left.iter().enumerate().min_by_key(|(i, &t)| (apart && eighth(t) != part, share(t), sign[t].iter().zip(&all).map(|(s, a)| (s & !a).count_ones()).sum::<u32>(), std::cmp::Reverse(count[t]), *i));
                    let Some((i, _)) = best else { break };
                    t = left.remove(i);
                    all.iter_mut().zip(&sign[t]).for_each(|(a, s)| *a |= s);
                    out.push(t);
                }
            }
            out
        };
        let groups = |order: &dyn Fn(&[usize]) -> Vec<usize>| {
            let batches: Vec<Vec<usize>> = kinds.values().flat_map(|k| order(k).chunks(24).map(<[usize]>::to_vec).collect::<Vec<_>>()).collect();
            batches.chunks(batches.len().div_ceil(64)).map(|b| (b.concat(), b.len())).collect::<Vec<_>>()
        };
        let low = names.get(&uses[0].id).map(|n| ways(o, world, n, u)[7].clone());
        (u, vec![groups(&|k| k.to_vec()), low.unwrap_or_else(|| groups(&|k| k.to_vec())), groups(&|k| like(k, &sign, false, false)), groups(&|k| like(k, &sign, true, false)), groups(&|k| like(k, &sign, true, true))])
    }).collect();
    let n = places.len() as f64;
    let checked = places.len().div_ceil(4) as f64;
    println!("groups by where their triangles are seen, all but ground and cards; far tiles by themselves\n{:52} {:>9} {:>8} {:>10} {:>12} {:>12} {:>14} {:>14}", "", "triangles", "batches", "mask bytes", "KiB in store", "of it unused", "MiB never used", "dots missing");
    let old: HashMap<u32, Vec<(Vec<usize>, usize)>> = of.keys().map(|&u| (u, o.unit(u).0.iter().map(|g| ((g.0..g.1).collect(), (g.1 - g.0).div_ceil(24))).collect())).collect();
    for far in [false, true] {
        println!("{}", if far { "far tiles" } else { "things" });
        for w in 0..=TIGHT.len() {
            let of_unit = |u: u32| if w == 0 { &old[&u] } else { &made[&u][w - 1] };
            let ever: HashMap<u32, Vec<bool>> = of.iter().map(|(&u, uses)| (u, of_unit(u).iter().enumerate().map(|(g, all)| uses.iter().any(|s| if w == 0 { s.mask >> g & 1 == 1 } else { all.0.iter().any(|&t| bit(&s.seen, t)) })).collect())).collect();
            let each = |u: u32| f64::from(o.r.units[u as usize].memory()) / 1024.0 / o.unit(u).1.len() as f64;
            let sums: [f64; 6] = places.par_iter().map(|p| {
                let mut s = [0.0; 6];
                let mut units = HashSet::new();
                for x in p.iter().filter(|x| (x.id >> 24 == 0xfe) == far) {
                    let mut last = 0;
                    let mut hidden = HashSet::new();
                    for (g, (all, batches)) in of_unit(x.u).iter().enumerate() {
                        if if w == 0 { x.mask >> g & 1 == 1 } else { all.iter().any(|&t| bit(&x.seen, t)) } {
                            last = g / 8 + 1;
                            s[0] += all.len() as f64;
                            s[1] += *batches as f64;
                        } else {
                            hidden.extend(all.iter().map(|t| *t as u32));
                        }
                    }
                    s[2] += last as f64;
                    s[5] += x.dots.iter().filter(|d| hidden.contains(&d.0)).map(|d| f64::from(d.1)).sum::<f64>() * DOTS / 2.0;
                    if units.insert(x.u) {
                        s[3] += each(x.u) * o.unit(x.u).1.len() as f64;
                        s[4] += each(x.u) * of_unit(x.u).iter().zip(&ever[&x.u]).filter(|g| !g.1).map(|g| g.0.0.len()).sum::<usize>() as f64;
                    }
                }
                s
            }).reduce(|| [0.0; 6], |a, b| std::array::from_fn(|i| a[i] + b[i]));
            let never: f64 = of.iter().filter(|x| (x.1[0].id >> 24 == 0xfe) == far).map(|(&u, _)| {
                let lost = of_unit(u).iter().zip(&ever[&u]).filter(|g| !g.1).map(|g| g.0.0.len()).sum::<usize>() as f64;
                f64::from(o.r.copies[o.r.units[u as usize].first as usize].1) / 1_048_576.0 * lost / o.unit(u).1.len() as f64
            }).sum();
            println!("{:52} {:9.0} {:8.0} {:10.0} {:12.0} {:12.0} {:14.2} {:14.0}", if w == 0 { "the file, groups of two batches" } else { TIGHT[w - 1] }, sums[0] / n, sums[1] / n, sums[2] / n, sums[3] / n, sums[4] / n, never, sums[5] / checked);
        }
    }
    // How what is never used shrinks when more places use it: the file as it is, with every so manieth place.
    for step in [8, 4, 2, 1] {
        let some: Vec<&Vec<Seen>> = places.iter().step_by(step).collect();
        let mut ever: HashMap<u32, u64> = HashMap::new();
        some.iter().flat_map(|p| p.iter()).for_each(|s| *ever.entry(s.u).or_default() |= s.mask);
        let (mut all, mut idle) = (0.0, 0.0);
        for p in &some {
            for u in p.iter().map(|s| s.u).collect::<HashSet<_>>() {
                let (unit, ram) = (o.unit(u), f64::from(o.r.units[u as usize].memory()) / 1024.0);
                all += ram;
                idle += ram * unit.0.iter().enumerate().filter(|g| ever[&u] >> g.0 & 1 == 0).map(|g| g.1.1 - g.1.0).sum::<usize>() as f64 / unit.1.len() as f64;
            }
        }
        println!("{:5} places: {:.0} KiB of shapes in the store, {:.0} KiB in groups that none of them draws", some.len(), all / some.len() as f64, idle / some.len() as f64);
    }
}

/// Middles of the triangles of a shape, to find them again in another file.
type Middles = HashMap<[i32; 3], Vec<[f32; 3]>>;

fn middle(t: &[Corner; 3]) -> [f32; 3] {
    std::array::from_fn(|i| t.iter().map(|c| c.position[i]).sum::<f32>() / 3.0)
}

/// What one sees from an eye of what the list of a place names: for each dot how far one over it is, and what it is: thing (0: the ground), shape and
/// level, and which triangle of these.
#[allow(clippy::type_complexity)]
fn view(o: &Of, e: &Entry, eye: [f32; 3]) -> (Vec<f32>, Vec<u32>, Vec<(u32, u8, u8, u32)>) {
    let mut a = Around { who: vec![u32::MAX; 6 * SIDE * SIDE], depth: vec![0.0; 6 * SIDE * SIDE], over: HashMap::new() };
    let here: HashMap<u32, Arc<Shown>> = e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 2).map(|&u| (o.r.units[u as usize].key, o.shown(u))).collect();
    let mut whose = vec![(0, 0, 0, 0)];
    for &u in e.units.iter().filter(|&&u| o.r.units[u as usize].kind == 3 && o.r.units[u as usize].made) {
        o.unit(u).1.iter().for_each(|(_, t)| a.draw(0, eye, [0, 1, 2].map(|k| (t[k].position, t[k].uv)), None));
    }
    let home = (e.square.0.div_euclid(8), e.square.1.div_euclid(8));
    for (id, shape, level, mask) in e.drawn().expect("a sound file") {
        let t = o.thing(home, id);
        if level == 15 {
            let shown = o.shown(o.r.find(1, t.model as u32, 0).expect("a card"));
            whose.push((id, 0, 15, 0));
            o.card(&t).into_iter().for_each(|c| a.draw(whose.len() as u32 - 1, eye, c, Some(&shown)));
            continue;
        }
        let unit = o.unit(o.r.find(0, (t.model as u32) << 8 | u32::from(shape), level).expect("a shape"));
        for n in unit.0.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).flat_map(|g| g.1.0..g.1.1) {
            let (texture, c) = &unit.1[n];
            whose.push((id, shape, level, n as u32));
            a.draw(whose.len() as u32 - 1, eye, [0, 1, 2].map(|i| (t.place(c[i].position), c[i].uv)), here.get(texture).map(|t| &**t));
        }
    }
    (a.depth, a.who, whose)
}

/// Two files with the same lists: how many dots show something else, from the middle of each place and from a point between those that its eyes are
/// chosen from. What is gone is either not in the shapes of the other file, or left out by its masks.
fn against(o: &Of, other: &Of, world: &World, names: &HashMap<u32, String>, entries: &[Entry], others: &HashMap<(i32, i32), Entry>, feet: &HashMap<(i32, i32), [f32; 3]>) {
    let kinds = |id: u32| if id == 0 { 0 } else if id >> 24 == 0xfe { 10 } else { names.get(&id).map_or(9, |n| kind(n)) };
    let middles: Mutex<HashMap<u32, Arc<Middles>>> = Mutex::default();
    // By kind: seen; gone and not in the shape, gone by the mask, and new, each with the most of one thing in one picture and where.
    type Sums = Vec<(u64, [(u64, u32, (i32, i32)); 3])>;
    let none = || vec![(0, [(0, 0, (0, 0)); 3]); KINDS.len()];
    let all: Vec<[Sums; 2]> = entries.par_iter().enumerate().filter_map(|(n, e)| {
        let f = feet.get(&e.square)?;
        let home = (e.square.0.div_euclid(8), e.square.1.div_euclid(8));
        let floors: Vec<_> = world.cells.get(&home).into_iter().flat_map(|c| &c.floors).filter(|f| ((f[0] / PLACE).floor() as i32, (f[1] / PLACE).floor() as i32) == e.square).collect();
        let g = floors.get((n * 7919 + 13) % floors.len().max(1)).copied().unwrap_or(f);
        let off = |a: &[f32; 3]| (g[0] - a[0]).hypot(g[1] - a[1]);
        let h = floors.iter().copied().filter(|a| off(a) > 1.0).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(g);
        Some([[f[0], f[1], f[2] + 114.0], [(g[0] + h[0]) / 2.0, (g[1] + h[1]) / 2.0, (g[2] + h[2]) / 2.0 + 114.0]].map(|eye| {
            // Nobody looks out of the land, or stands in something solid.
            if world.ground(eye[0], eye[1]).is_some_and(|g| eye[2] < g) || o.stops(home, eye) { return none() }
            let ((a, who, whose), (b, now, mine)) = (view(o, e, eye), view(other, &others[&e.square], eye));
            let mut one: HashMap<(u32, usize), u32> = HashMap::new();
            let mut sums = none();
            for i in 0..a.len() {
                let (was, is) = (whose.get(who[i] as usize), mine.get(now[i] as usize));
                if let Some(w) = was { sums[kinds(w.0)].0 += 1 }
                if was.map(|w| w.0) == is.map(|w| w.0) || (a[i] - b[i]).abs() <= 0.02 * a[i].max(b[i]) { continue }
                if b[i] > a[i] {
                    *one.entry((is.expect("something is there").0, 2)).or_default() += 1;
                    continue;
                }
                let w = was.expect("something was there");
                let there = w.2 != 15 && w.0 != 0 && {
                    let u = o.r.find(0, (o.thing(home, w.0).model as u32) << 8 | u32::from(w.1), w.2).expect("a shape");
                    let m = middle(&o.unit(u).1[w.3 as usize].1);
                    let known = middles.lock().unwrap().get(&u).cloned();
                    let known = known.unwrap_or_else(|| {
                        let mut all = Middles::new();
                        if let Some(v) = other.there(home, w.0).and_then(|t| other.r.find(0, (t.model as u32) << 8 | u32::from(w.1), w.2)) {
                            other.unit(v).1.iter().map(|t| middle(&t.1)).for_each(|m| all.entry(m.map(|v| (v / 8.0).floor() as i32)).or_default().push(m));
                        }
                        let all = Arc::new(all);
                        middles.lock().unwrap().insert(u, all.clone());
                        all
                    });
                    let at = m.map(|v| (v / 8.0).floor() as i32);
                    (0..27).any(|k| known.get(&[at[0] + k % 3 - 1, at[1] + k / 3 % 3 - 1, at[2] + k / 9 - 1]).into_iter().flatten().any(|c| (0..3).all(|i| (c[i] - m[i]).abs() < 1.0)))
                };
                *one.entry((w.0, usize::from(there))).or_default() += 1;
            }
            for ((id, what), n) in one {
                let c = &mut sums[kinds(id)].1[what];
                c.0 += u64::from(n);
                if n > c.1 { (c.1, c.2) = (n, e.square) }
            }
            sums
        }))
    }).collect();
    for (k, from) in ["the middle of the place", "a point between two others"].iter().enumerate() {
        let n = all.iter().filter(|a| a[k].iter().any(|s| s.0 > 0)).count() as f64;
        let mut sums = none();
        for (s, t) in all.iter().flat_map(|a| a[k].iter().enumerate()) {
            sums[s].0 += t.0;
            for w in 0..3 {
                sums[s].1[w].0 += t.1[w].0;
                if t.1[w].1 > sums[s].1[w].1 { (sums[s].1[w].1, sums[s].1[w].2) = (t.1[w].1, t.1[w].2) }
            }
        }
        println!("dots of a picture all around from {from}, mean of {n} places; in brackets the most of one thing in one picture, and in which place\n{:28} {:>9} {:>34} {:>34} {:>34}", "", "seen", "gone: not in the shape", "gone: not in the mask", "new");
        for (name, s) in KINDS.iter().zip(&sums).filter(|s| s.1.0 > 0) {
            println!("{name:28} {:9.0} {}", s.0 as f64 * DOTS / n, s.1.map(|c| format!("{:>34}", format!("{:.1} ({:.0} at {} {})", c.0 as f64 * DOTS / n, f64::from(c.1) * DOTS, c.2.0, c.2.1))).join(" "));
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let every: usize = a.get(3).map_or(Ok(1), |n| n.parse())?;
    let file = Bytes::read(std::path::Path::new(&a[1]))?;
    let r = Read::new(&file)?;
    let feet: HashMap<(i32, i32), [f32; 3]> = std::fs::read_to_string(&a[2])?.lines().map(|l| { let v: Vec<f32> = l.split_whitespace().map(|n| n.parse().expect("a number")).collect(); ([v[0], v[1]].map(|v| (v / PLACE).floor() as i32), [v[0], v[1], v[2]]) }).map(|(q, p)| ((q[0], q[1]), p)).collect();
    let mut entries = vec![];
    for (i, _) in r.units.iter().enumerate().filter(|u| u.1.kind == 6) {
        entries.extend(Read::entries(&r.payload(i as u32, 0)?));
    }
    entries.sort_by_key(|e| e.square);
    let entries: Vec<Entry> = entries.into_iter().step_by(every).collect();
    let homes: Vec<(i32, i32)> = entries.iter().map(|e| (e.square.0.div_euclid(8), e.square.1.div_euclid(8))).collect::<HashSet<_>>().into_iter().collect();
    let corners = homes.clone();
    let of = |f: fn(i32, i32) -> i32, k: usize| corners.iter().map(|h| if k == 0 { h.0 } else { h.1 }).reduce(f).expect("a place");
    let game = gamedata::Game::open(std::path::Path::new(&a[0]))?;
    let world = World::read(&game.places()?, "WastelandNV", (of(i32::min, 0) - 12, of(i32::min, 1) - 12), (of(i32::max, 0) + 12, of(i32::max, 1) + 12))?;
    let names: HashMap<u32, String> = world.cells.values().flat_map(|c| &c.items).map(|i| (i.id, world.models[i.model].clone())).collect();
    let o = Of::new(r, &homes)?;
    if let Some(file) = a.get(4).filter(|f| f.to_ascii_lowercase().ends_with(".dat")) {
        let file = Bytes::read(std::path::Path::new(file))?;
        let r = Read::new(&file)?;
        let mut others = HashMap::new();
        for i in (0..r.units.len()).filter(|&i| r.units[i].kind == 6) {
            others.extend(Read::entries(&r.payload(i as u32, 0)?).into_iter().map(|e| (e.square, e)));
        }
        against(&o, &Of::new(r, &homes)?, &world, &names, &entries, &others, &feet);
        return Ok(());
    }
    if a.get(4).is_some_and(|g| g == "seen") {
        let most = a.get(5).map_or(Ok(5), |n| n.parse())?;
        println!("masks from {most} eyes");
        tight(&o, &world, &names, &entries, most);
        return Ok(());
    }
    let groups = a.get(4).is_some_and(|g| g == "groups");
    let all: Vec<Found> = entries.par_iter().filter_map(|e| { let mut f = place(&o, &world, &names, e, *feet.get(&e.square)?); if groups { (f.ways, f.always, f.seen) = regrouped(&o, &world, &names, e) } Some(f) }).collect();
    let n = all.len() as f64;
    let mut kinds = vec![Sum::default(); KINDS.len()];
    let mut models: BTreeMap<String, Sum> = BTreeMap::new();
    let (mut store, mut parts, mut sky) = ([0.0; 3], [0.0; 5], 0.0);
    for f in &all {
        for (s, k) in kinds.iter_mut().zip(&f.kinds) { (0..5).for_each(|i| s[i] += k[i] / n) }
        for (m, k) in &f.models { let s = models.entry(m.clone()).or_default(); (0..5).for_each(|i| s[i] += k[i] / n) }
        (0..3).for_each(|i| store[i] += f.store[i] / n);
        (0..5).for_each(|i| parts[i] += f.parts[i] / n);
        sky += f.sky / n;
    }
    let sum = |i: usize| kinds.iter().map(|k| k[i]).sum::<f64>();
    let (drawn, under, dots) = (sum(0), sum(1), sum(3));
    println!("{} places of {}; mean of a place, all the way around; dots as large as the console's in the middle of its picture, from the middle of the place", all.len(), a[1].rsplit(['/', '\\']).next().unwrap_or_default());
    println!("{drawn:.0} triangles drawn, {dots:.0} dots ({sky:.0} more of sky)\n");
    println!("(1) UNDER THE GROUND (all three corners more than {UNDER} units)");
    println!("{under:.0} triangles, {:.1} % of all drawn, {:.1} % of those that are not ground", 100.0 * under / drawn, 100.0 * under / (drawn - kinds[0][0] - kinds[1][0]));
    println!("to check: these show {:.0} dots of the {dots:.0}, where the ground that is drawn is lower than the land itself", all.iter().map(|f| f.wrong).sum::<f64>() / n);
    println!("by how much of their group lies under it: up to 1/4 {:.0}, to 1/2 {:.0}, to 3/4 {:.0}, less than all {:.0}, all {:.0}", parts[0], parts[1], parts[2], parts[3], parts[4]);
    println!("store: shapes of a place {:.0} KiB; of it triangles under the ground in every use that draws them {:.0} KiB, groups that no use draws {:.0} KiB\n", store[0] / 1024.0, store[1] / 1024.0, store[2] / 1024.0);
    let mut by: Vec<_> = models.iter().filter(|m| m.1[1] > 0.0).collect();
    by.sort_by(|a, b| b.1[1].total_cmp(&a.1[1]));
    println!("the thirty models with most of them\n{:>7} {:>7} {:>6}  {:28} model", "under", "drawn", "share", "kind");
    for (m, s) in by.iter().take(30) {
        println!("{:7.1} {:7.1} {:4.0} %  {:28} {m}", s[1], s[0], 100.0 * s[1] / s[0], if m.as_str() == "merged" { KINDS[10] } else { KINDS[kind(m)] });
    }
    println!("those thirty: {:.0} of {under:.0}\n", by.iter().take(30).map(|m| m.1[1]).sum::<f64>());
    if groups {
        println!("other orders of the triangles in the groups of a shape, for all that is neither ground nor merged; a group is drawn when one of its triangles is seen from one of five eyes\n{:48} {:>9} {:>7} {:>9} {:>5} {:>10}", "", "triangles", "batches", "under", "share", "mask bytes");
        for (w, name) in ["as the masks of the file have it"].iter().chain(&WAYS).enumerate() {
            let s: Way = std::array::from_fn(|i| all.iter().map(|f| f.ways[w][i]).sum::<f64>() / n);
            println!("{name:48} {:9.0} {:7.0} {:9.0} {:3.1} % {:10.0}", s[0], s[1], s[2], 100.0 * s[2] / s[0], s[3]);
        }
        println!("of those that are drawn, under the ground wherever their model stands (so nobody needs them at all): {:.0}", all.iter().map(|f| f.always).sum::<f64>() / n);
        println!("store: the shapes of rocks {:.0} KiB; if each rock had one of its own without what is under the ground {:.0} KiB\n", all.iter().map(|f| f.rocks[0]).sum::<f64>() / n / 1024.0, all.iter().map(|f| f.rocks[1]).sum::<f64>() / n / 1024.0);
    }
    if groups {
        let (low, high) = ((of(i32::min, 0), of(i32::min, 1)), (of(i32::max, 0), of(i32::max, 1)));
        let inside = world.cells.iter().flat_map(|(g, c)| c.items.iter().map(|i| (i.id, (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1)))).collect();
        let whole = World::read(&game.places()?, "WastelandNV", (-64, -64), (63, 63))?;
        let mut map = vec![0; KINDS.len()];
        whole.cells.values().flat_map(|c| &c.items).for_each(|i| map[kind(&whole.models[i.model])] += 1);
        own(&o, &inside, &map, &names, &all);
    }
    println!("(2) WHO EATS\n{:30} {:>9} {:>6} {:>9} {:>6} {:>10} {:>9} {:>11} {:>7}", "kind", "triangles", "share", "dots", "share", "tri/1000", "under", "show a dot", "KiB");
    let line = |name: &str, s: &Sum| println!("{name:30} {:9.0} {:4.1} % {:9.0} {:4.1} % {:10.2} {:7.1} % {:9.1} % {:7.0}", s[0], 100.0 * s[0] / drawn, s[3], 100.0 * s[3] / dots, 1000.0 * s[0] / s[3].max(1.0), 100.0 * s[1] / s[0].max(1e-9), 100.0 * s[2] / s[0].max(1e-9), s[4] / 1024.0);
    KINDS.iter().zip(&kinds).for_each(|(n, s)| line(n, s));
    line("all", &std::array::from_fn(sum));
    println!("\ntriangles by level (0 the finest)\n{:30} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}", "", 0, 1, 2, 3, 4, 5);
    for (k, name) in KINDS.iter().enumerate().filter(|k| (2..11).contains(&k.0)) {
        let s: [f64; 6] = std::array::from_fn(|l| all.iter().map(|f| f.levels[k][l]).sum::<f64>() / n);
        println!("{name:30} {}", s.map(|s| format!("{s:8.0}")).join(" "));
    }
    let mut by: Vec<_> = models.iter().collect();
    by.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]));
    println!("\nthe sixty models that eat most (their cards counted with them)");
    for (m, s) in by.iter().take(60) { line(&format!("{} | {m}", if m.as_str() == "merged" { "far" } else if m.as_str() == "the ground" { "" } else { KINDS[kind(m)] }), s) }
    Ok(())
}
