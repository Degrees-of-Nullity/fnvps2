//! The land as the console walks through it (`runtime/core/roam.h`, `terrain.h`, `chain.h`), on one that is made by formula: no file of the game is
//! needed. `corecheck/tests/shapeland.rs` asks the same of the real one, with `corecheck/src/shim_shapeland.cpp`, which is used here too.

mod made;

use made::*;
use room::{Alpha, Image, Vertex};
use shapesfile::check::{Bytes, Read};
use shapesfile::file::{File, Model, Place, Use, CARD};
use shapesfile::ground::WHOLE;
use shapesfile::payload::{self, Batch, Thing};
use shapesfile::Name;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::{c_char, CStr};
use std::sync::OnceLock;

#[repr(C)]
struct Land([u8; 0]);
extern "C" {
    fn land_new(file: *const u8, size: u32, store: u32) -> *mut Land;
    fn land_free(t: *mut Land);
    fn land_at(t: *mut Land, feet: *const f32, yaw: f32);
    fn land_off(t: *const Land, feet: *const f32) -> u32;
    fn land_read(t: *mut Land, out: *mut u32) -> bool;
    fn land_came(t: *mut Land) -> *const c_char;
    fn land_show(t: *mut Land, why: *mut *const c_char) -> u32;
    fn land_counts(t: *const Land, out: *mut u32);
    fn land_behind(t: *const Land) -> u32;
    fn land_make(t: *mut Land, most: u32) -> u32;
    fn land_waits(t: *const Land) -> bool;
    fn land_ground(t: *const Land, out: *mut f32, most: u32) -> u32;
    fn land_set(t: *const Land, which: u32, out: *mut u32, most: u32) -> u32;
    fn land_fading(t: *const Land) -> bool;
    fn land_room(t: *mut Land, blocks: u32);
    fn land_blocks(t: *const Land) -> u32;
    fn land_slice(t: *mut Land, slice: u32);
    fn land_loose(t: *const Land, all: *mut u32) -> u32;
    fn land_draw(t: *mut Land, eye: *const f32, yaw: f32, pitch: f32, haze: bool, out: *mut u32) -> *const c_char;
    fn land_purse(words: u32);
    fn reader_make(file: *const u8, key: u32, bytes: u32, from: *const u8, to: *mut u8) -> bool;
    fn land_take(t: *mut Land, every: u32) -> u32;
    fn land_draws(t: *const Land, of: *mut u8);
    fn land_seen(t: *const Land, marks: *mut u8) -> u32;
}

const PLACE: f32 = 512.0;
const CELL: i32 = 8; // places
/// The cells that have ground, and the places that one can be in: those of the cells in the middle, but for some that nobody can stand in.
const CELLS: std::ops::Range<i32> = -2..3;
const PLACES: std::ops::Range<i32> = -6..14;
fn hole(x: i32, y: i32) -> bool { (x, y) == (3, 4) || (x > 8 && y > 9) }

/// Corners of triangles that lie about in a box.
fn block(count: usize, (low, high): ([f32; 3], [f32; 3]), seed: u32) -> Vec<Vertex> {
    let mut all = corners(count, seed, 1.0);
    for v in &mut all { v.position = std::array::from_fn(|k| low[k] + (v.position[k] + 0.5) * (high[k] - low[k])) }
    all
}
const BOXES: [([f32; 3], [f32; 3]); 6] = [([-100.0; 3], [100.0; 3]), ([-60.0, -60.0, 0.0], [60.0, 60.0, 260.0]), ([0.0, 0.0, -30.0], [4096.0, 4096.0, 400.0]), ([-60.0, -60.0, 0.0], [60.0, 60.0, 500.0]), ([-200.0, -80.0, 0.0], [200.0, 80.0, 90.0]), ([-20.0, -90.0, 0.0], [20.0, 90.0, 120.0])];
/// Of a model: its shapes, and of each what every part shows. The tile (2) is as if all things of its cell were one; 5 is of glass that covers and that shines.
const PARTS: [&[&[&[u32]]]; 6] = [&[&[&[0, 1], &[1], &[0, 1, 4]], &[&[0], &[1], &[0], &[1], &[0], &[1], &[0], &[1], &[4]]], &[], &[&[&[0], &[1]]], &[&[&[0], &[4]]], &[&[&[1, 4]]], &[&[&[2], &[3, 2], &[0]]]];
const LEVELS: [std::ops::Range<u8>; 6] = [0..3, 0..0, 1..3, 0..3, 0..2, 0..2];
/// Levels further away of the model 3 show another picture where the first shows the leaves: one that covers, and one that shines.
fn shown(model: usize, level: u8, texture: u32) -> u32 { if (model, texture) == (3, 4) { [4, 2, 3][usize::from(level)] } else { texture } }
const CARDS: [u32; 3] = [1, 3, 4];
fn tile(x: i32, y: i32) -> u32 { 0xfe00_0000 | (y + 2048) as u32 * 4096 + (x + 2048) as u32 }

/// Things of the land: number, model and the place where each stands, in places.
fn things() -> Vec<(u32, u32, [f32; 2])> {
    (0..90u32).map(|k| (FIRST + k, [0, 1, 3, 4, 5, 1][k as usize % 6], [(k * 37 % 230) as f32 / 10.0 - 7.3, (k * 53 % 210) as f32 / 10.0 - 6.7])).collect()
}

/// Of a patch of the ground so many patches away, and of the cell that has it: the step, and whether it is of the kind for afar.
fn step(away: i32, cell: (i32, i32)) -> (u8, bool) {
    let near = (cell.0 + cell.1) & 1 == 0;
    match away { 0 | 1 => (1, false), 2 => (2, !near), 3 => (4, !near), _ => (8, true) }
}

fn place(x: i32, y: i32, things: &[(u32, u32, [f32; 2])]) -> Place {
    let at = [x as f32 + 0.5, y as f32 + 0.5];
    let home = (x.div_euclid(CELL), y.div_euclid(CELL));
    let mut uses = vec![];
    let mut pictures: BTreeMap<u32, u8> = BTreeMap::new();
    let mut show = |u: Use, model: u32, away: f32| {
        for t in PARTS[model as usize].get(usize::from(u.shape)).copied().unwrap_or_default().iter().enumerate().filter(|p| u.mask >> p.0 & 1 == 1).flat_map(|p| p.1.iter()) {
            let size = pictures.entry(shown(model as usize, u.level, *t)).or_default();
            *size = (*size).max(if away < 1.5 { 3 } else if away < 3.0 { 2 } else { u8::from(away < 6.0) });
        }
        uses.push(u);
    };
    let far = |c: (i32, i32)| (c.0 - home.0).abs().max((c.1 - home.1).abs()) > 1;
    for &(id, model, stands) in things {
        let away = (stands[0] - at[0]).hypot(stands[1] - at[1]);
        if far((stands[0] as i32 >> 3, stands[1] as i32 >> 3)) { continue }
        let levels = LEVELS[model as usize].clone();
        let level = levels.start + if away < 2.0 { 0 } else if away < 4.0 { 1 } else { 2 };
        if levels.contains(&level) {
            for shape in 0..PARTS[model as usize].len() as u8 {
                let all = PARTS[model as usize][usize::from(shape)].len();
                let mask = (1u64 << all) - 1;
                // From afar not all parts are seen, others from each side.
                show(Use { thing: id, shape, level, mask: if level == 0 || all == 1 { mask } else { mask & !(1 << ((x + y) & 1)) } }, model, away);
            }
        } else if CARDS.contains(&model) && away < 9.0 {
            uses_card(&mut show, id, model);
        }
    }
    for (cx, cy) in CELLS.flat_map(|y| CELLS.map(move |x| (x, y))).filter(|c| far(*c)) {
        show(Use { thing: tile(cx, cy), shape: 0, level: 1 + ((x + y) & 1) as u8, mask: 3 }, 2, 9.0);
    }
    let mut needs: Vec<Name> = vec![Name::Solid(0)];
    let own = (x.div_euclid(2), y.div_euclid(2)); // a patch is two places wide
    for (cx, cy) in CELLS.flat_map(|y| CELLS.map(move |x| (x, y))) {
        if far((cx, cy)) {
            let step = if (cx - home.0).abs().max((cy - home.1).abs()) > 2 { 32 } else { 16 };
            needs.push(Name::Ground(cx as i16, cy as i16, WHOLE, step, true));
            continue;
        }
        for p in 0..16 {
            let away = (cx * 4 + p % 4 - own.0).abs().max((cy * 4 + p / 4 - own.1).abs());
            let (s, afar) = step(away, (cx, cy));
            needs.push(Name::Ground(cx as i16, cy as i16, p as u8, s, afar));
            if !afar { for t in 0..2 { pictures.entry(t).or_insert(0); } }
        }
    }
    needs.extend(pictures.iter().map(|(t, s)| Name::Texture(*t, *s)));
    Place { square: (x, y), uses, needs }
}
fn uses_card(show: &mut impl FnMut(Use, u32, f32), thing: u32, model: u32) {
    show(Use { thing, shape: 0, level: CARD, mask: 0 }, model, 9.0); // of no part: what it shows is its own
}

fn wide() -> File {
    let mut f = empty(&[]);
    f.cell = PLACE * CELL as f32;
    f.store = 8 << 20;
    f.models = BOXES.iter().zip(PARTS).enumerate().map(|(k, (b, parts))| Model { low: b.0, high: b.1, shapes: parts.len() as u16, solid: k == 0, wall: k == 0, plant: k == 1, far: k == 2, road: false }).collect();
    for (m, parts) in PARTS.iter().enumerate() {
        for (s, of) in parts.iter().enumerate() {
            for level in LEVELS[m].clone() {
                let batches: Vec<Batch> = of.iter().flat_map(|p| p.iter()).enumerate().map(|(b, &texture)| {
                    let seed = (m * 100 + s * 30 + usize::from(level) * 10 + b) as u32;
                    Batch { texture: shown(m, level, texture), unlit: seed % 5 == 1, lies: (seed % 7 % 4) as u8, hue: [64, 60 + (seed % 9) as u8], corners: block([72, 36, 12][usize::from(level)], BOXES[m], seed) }
                }).collect();
                let counts: Vec<usize> = of.iter().map(|p| p.len()).collect();
                f.units.push((Name::Shape(m as u32, s as u8, level), payload::shape(f32::from(level), &counts, &batches).unwrap()));
            }
        }
    }
    let flat = |w, h, a: u8| Image::from_fn(w, h, move |x, y| [(x * 8) as u8, (y * 8) as u8, 90, a]);
    for m in CARDS { f.units.push((Name::Card(m), payload::card(&flat(32, 64, 255).index_to(Alpha::Cutout, 16), 60.0, 300.0).unwrap())) }
    for (t, kind) in [Alpha::Opaque, Alpha::Opaque, Alpha::Blend, Alpha::Add, Alpha::Cutout].into_iter().enumerate() {
        for s in 0..4u8 {
            let i = flat(16 << s, 16 << s, if t == 2 { 100 } else { 255 });
            f.units.push((Name::Texture(t as u32, s), payload::texture(&i.index_to(kind, if t == 1 { 16 } else { 256 }), t == 1).unwrap()));
        }
    }
    f.units.push((Name::Solid(0), payload::solid(&slab(40)).unwrap()));
    let all = things();
    let mut placed: Vec<Thing> = all.iter().map(|&(id, model, at)| Thing { id, model, at: [at[0] * PLACE, at[1] * PLACE, 40.0 + id as f32 % 7.0], scale: 1.0 + (id % 3) as f32 * 0.25, turn: [0.0, 0.0, 0.6, 0.8] }).collect();
    placed.extend(CELLS.flat_map(|y| CELLS.map(move |x| (x, y))).map(|(x, y)| Thing { id: tile(x, y), model: 2, at: [x as f32 * 4096.0, y as f32 * 4096.0, 0.0], scale: 1.0, turn: [0.0, 0.0, 0.0, 1.0] }));
    for (x, y) in CELLS.flat_map(|y| CELLS.map(move |x| (x as i16, y as i16))) {
        f.units.push((Name::Cell(x, y), payload::cell((x, y), &placed, None).unwrap()));
        land(&mut f, (x, y));
    }
    f.places = PLACES.flat_map(|y| PLACES.map(move |x| (x, y))).filter(|p| !hole(p.0, p.1)).map(|(x, y)| place(x, y, &all)).collect();
    f
}
fn file() -> &'static Bytes {
    static FILE: OnceLock<Bytes> = OnceLock::new();
    // On 64 bytes, as the console has it: none of the numbers in it is longer than eight.
    FILE.get_or_init(|| taken(&wide()))
}

/// Somebody who walks through it. Every call is one picture of the console, or part of one.
struct Walk { t: *mut Land, yaw: f32 }
impl Drop for Walk { fn drop(&mut self) { unsafe { land_free(self.t) } } }
type Set = Vec<[u32; 4]>;
fn feet((x, y): (i32, i32)) -> [f32; 3] { [(x as f32 + 0.5) * PLACE, (y as f32 + 0.5) * PLACE, 0.0] }
fn words(why: *const c_char) -> String { if why.is_null() { String::new() } else { unsafe { CStr::from_ptr(why) }.to_str().unwrap().into() } }
impl Walk {
    fn on(b: &Bytes, store: u32) -> Walk {
        let t = unsafe { land_new(b.as_ref().as_ptr(), b.as_ref().len() as u32, store) };
        assert!(!t.is_null());
        Walk { t, yaw: 0.0 }
    }
    fn new(store: u32) -> Walk { Walk::on(file(), store) }
    fn at(&self, p: (i32, i32)) { unsafe { land_at(self.t, feet(p).as_ptr(), self.yaw) } }
    fn shows(&self) -> Result<bool, String> {
        let mut why = std::ptr::null();
        match unsafe { land_show(self.t, &mut why) } { 0 => Ok(false), 1 => Ok(true), _ => Err(words(why)) }
    }
    /// The next read, if there is one, and all of it comes.
    fn read(&self) -> bool {
        let mut r = [0u32; 4];
        if !unsafe { land_read(self.t, r.as_mut_ptr()) } { return false }
        assert_eq!(words(unsafe { land_came(self.t) }), "");
        true
    }
    fn make(&self, most: u32) -> u32 { unsafe { land_make(self.t, most) } }
    /// Until the place is shown. How many reads it took.
    fn load(&self, p: (i32, i32)) -> Result<usize, String> {
        let mut reads = 0;
        for _ in 0..5_000 {
            self.at(p);
            if self.shows()? { return Ok(reads) }
            reads += usize::from(self.read());
            self.make(10_000);
        }
        Err(format!("{p:?} is never there: {:?}", self.counts()))
    }
    /// Until nothing is missing any more, no stand-in is drawn and nothing fades.
    fn calm(&self, p: (i32, i32)) {
        let mut quiet = 0;
        for _ in 0..20_000 {
            self.at(p);
            let shown = self.shows().unwrap();
            let read = self.read();
            quiet = if shown || read || self.make(10_000) > 0 { 0 } else { quiet + 1 };
            if quiet == 100 { break }
        }
        assert_eq!((quiet, self.waits(), self.fades(), self.counts()[8]), (100, false, false, 0), "{p:?}");
    }
    fn waits(&self) -> bool { unsafe { land_waits(self.t) } }
    fn fades(&self) -> bool { unsafe { land_fading(self.t) } }
    /// Things, batches, textures, fitted, used, thrown, wishes, full, stand-ins, blocks.
    fn counts(&self) -> [u32; 10] { let mut c = [0; 10]; unsafe { land_counts(self.t, c.as_mut_ptr()) }; c }
    /// 0: of the place; 1: of the one before; 2: what is whole now; 3: what is drawn at all; 4: what covers or shines.
    fn set(&self, which: u32) -> Set {
        let mut v = vec![[0u32; 4]; 6000];
        let n = unsafe { land_set(self.t, which, v.as_mut_ptr().cast(), 6000) };
        assert_ne!(n, u32::MAX, "something is drawn from what is not in the store");
        v.truncate(n as usize);
        v.sort_unstable();
        v
    }
    /// Batches whole, mixed, cut, words, words set aside, left out, triangles, batches.
    fn draw(&self, p: (i32, i32), yaw: f32, pitch: f32, haze: bool) -> [u32; 8] {
        let (f, mut out) = (feet(p), [0; 8]);
        let why = words(unsafe { land_draw(self.t, [f[0], f[1], f[2] + 112.0].as_ptr(), yaw, pitch, haze, out.as_mut_ptr()) });
        assert_eq!(why, "", "{p:?}, yaw {yaw}, pitch {pitch}, haze {haze}: {out:?}");
        out
    }
}
const ALL: u32 = 64 << 20; // a store in which everything has room
const TURN: f32 = std::f32::consts::TAU;
fn places() -> impl Iterator<Item = (i32, i32)> { PLACES.flat_map(|y| PLACES.map(move |x| (x, y))).filter(|p| !hole(p.0, p.1)) }

#[test]
fn every_place_is_there_and_is_what_its_list_says() {
    let r = Read::new(file()).unwrap();
    let lists: HashMap<(i32, i32), shapesfile::check::Entry> = (0..r.units.len() as u32).filter(|&i| r.units[i as usize].kind == 6).flat_map(|i| Read::entries(&r.payload(i, 0).unwrap())).map(|e| (e.square, e)).collect();
    for p in places().step_by(7) {
        let w = Walk::new(ALL);
        assert!(w.load(p).unwrap() > 0);
        w.calm(p);
        let (e, drawn) = (&lists[&p], w.set(0));
        // Every shape, card and patch that it names is drawn, and nothing else; each with a picture that it names, or none.
        let units: BTreeSet<u32> = drawn.iter().map(|d| d[1]).filter(|u| *u != u32::MAX).collect();
        let wanted: BTreeSet<u32> = e.units.iter().copied().filter(|&u| r.units[u as usize].kind == 0 || r.units[u as usize].made).collect();
        assert_eq!(units, wanted, "{p:?}");
        assert!(drawn.iter().all(|d| d[3] == u32::MAX || e.units.contains(&d[3])));
        let ids: BTreeSet<u32> = drawn.iter().filter(|d| d[0] >> 31 == 1).map(|d| d[0]).collect();
        assert_eq!(ids, e.drawn().unwrap().iter().map(|u| u.0 | 1 << 31).collect(), "{p:?}");
        // Parts that the mask leaves out are not there.
        let parts: usize = e.drawn().unwrap().iter().map(|u| {
            if u.2 == 15 { return 1 }
            let model = things().iter().find(|t| t.0 == u.0).map_or(2, |t| t.1);
            PARTS[model as usize][usize::from(u.1)].iter().enumerate().filter(|g| u.3 >> g.0 & 1 == 1).map(|g| g.1.len()).sum()
        }).sum();
        assert_eq!(drawn.iter().filter(|d| d[0] >> 31 == 1).count(), parts, "{p:?}");
    }
}

/// How far the ground is open along the lines between its patches, where there is some on both sides.
fn open(w: &Walk) -> (usize, f32) {
    let mut v = vec![0f32; 3 * 200_000];
    let n = unsafe { land_ground(w.t, v.as_mut_ptr(), 200_000) } as usize;
    let mut at: HashMap<(usize, i32, i32), [Vec<f32>; 2]> = HashMap::new();
    for tri in v[..3 * n].chunks(9) {
        let c: Vec<&[f32]> = tri.chunks(3).collect();
        for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for axis in 0..2 {
                let line = c[i][axis];
                if line != c[j][axis] || line % 1024.0 != 0.0 { continue }
                let (a, b) = if c[i][1 - axis] < c[j][1 - axis] { (c[i], c[j]) } else { (c[j], c[i]) };
                let (from, to) = (a[1 - axis] / 128.0, b[1 - axis] / 128.0);
                for p in from as i32..=to as i32 {
                    at.entry((axis, (line / 1024.0) as i32, p)).or_default()[usize::from(c[k][axis] > line)].push(a[2] + (b[2] - a[2]) * (p as f32 - from) / (to - from));
                }
            }
        }
    }
    let wide: Vec<f32> = at.values().filter_map(|s| s[0].iter().flat_map(|a| s[1].iter().map(move |b| (a - b).abs())).reduce(f32::min)).collect();
    (wide.len(), wide.into_iter().fold(0.0, f32::max))
}

/// Law 57.8, for every step of the ground beside every other that there is.
#[test]
fn patches_of_the_ground_meet() {
    for p in places().step_by(5) {
        let w = Walk::new(ALL);
        w.load(p).unwrap();
        let (points, widest) = open(&w);
        assert!(points > 1000 && w.counts()[3] > 0, "{p:?}: {points} points, {:?}", w.counts());
        assert!(widest <= 1.0, "{p:?}: the ground is open by {widest}"); // a height is a whole number
    }
}

/// Laws 57.1 to 57.3: what is drawn while it fades is the place before and this one, each exactly as it is alone; with less graphics memory than both
/// need all changes at once; and at the end only the place itself is there.
#[test]
fn one_place_passes_into_the_next() {
    let alone = |p| { let w = Walk::new(ALL); w.calm(p); (w.set(0), w.set(4), unsafe { land_blocks(w.t) }) };
    let (mut faded, mut at_once) = (0, 0);
    for (k, a) in places().enumerate().step_by(23) {
        let d = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1)][k % 5];
        let b = (a.0 + d.0, a.1 + d.1);
        if hole(b.0, b.1) || !PLACES.contains(&b.0) || !PLACES.contains(&b.1) { continue }
        let ((here, glass_here, _), (next, glass, blocks)) = (alone(a), alone(b));
        for room in [16_384, blocks + 3, blocks - 1] {
            let w = Walk::new(ALL);
            unsafe { land_room(w.t, room) };
            w.calm(a);
            assert_eq!(w.set(0), here);
            w.load(b).unwrap();
            assert_eq!(w.set(0), next, "{b:?} is another when it comes after {a:?}");
            if !w.fades() {
                assert!(room < 16_384 || here == next, "{a:?} to {b:?}: nothing fades, and there is room");
                assert_eq!(w.set(3), next);
                at_once += 1;
                continue;
            }
            faded += 1;
            assert!(room >= blocks && unsafe { land_blocks(w.t) } <= room);
            let was: Vec<_> = w.set(1).into_iter().filter(|x| !glass.contains(x)).collect();
            assert!(was.iter().all(|x| here.contains(x)), "it has what neither place has");
            assert!(here.iter().all(|x| was.contains(x) || glass.contains(x) || glass_here.contains(x)), "something of the place before is not kept");
            let mut pictures = 0;
            while w.fades() {
                let (whole, all): (HashSet<_>, _) = (w.set(2).into_iter().collect(), w.set(3));
                assert!(all.windows(2).all(|p| p[0] != p[1]), "something is drawn twice");
                // Each thing is whole in one of the two ways, if both have it; and the ground is.
                let ids: BTreeSet<u32> = next.iter().map(|x| x[0]).filter(|i| i >> 31 == 1 && *i < 0xfe00_0000 && here.iter().any(|x| x[0] == *i)).collect();
                for id in ids {
                    let covers = |s: &Set| s.iter().filter(|x| x[0] == id && !glass.contains(*x) && !glass_here.contains(*x)).all(|x| whole.contains(x));
                    assert!(covers(&next) || covers(&here), "{a:?} to {b:?}, picture {pictures}: {id:x} is whole in neither way");
                }
                let (_, widest) = open(&w);
                assert!(widest <= 1.0, "{a:?} to {b:?}, picture {pictures}: the ground is open by {widest}");
                w.at(b);
                pictures += 1;
                assert!(pictures < 100);
            }
            assert_eq!((w.set(3), pictures), (next.clone(), 40));
            // And back: what went is not in the way.
            w.calm(a);
            assert_eq!((w.set(0), w.set(3)), (here.clone(), here.clone()));
        }
    }
    assert!(faded > 5 && at_once > 5, "{faded} {at_once}");
}

/// Law 57.4, 57.7: with a store that is nearly too small, somebody who runs sees nothing that is not there; what is late has something that stands for
/// it; and who stops at last sees all as it is wanted.
#[test]
fn whoever_runs_with_a_small_store() {
    let (mut stood, mut late, mut full, mut thrown, mut loose) = (0, 0, 0, 0, 0);
    for (seed, store, slow) in [(1u64, 640u32, 6), (2, 640, 40), (3, 700, 15), (4, 800, 40), (5, 900, 40), (6, 1200, 15), (7, 1600, 40), (8, 560, 15)] {
        let mut dice = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut roll = |n: u64| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice >> 20) % n };
        let mut w = Walk::new(store << 10);
        unsafe { land_slice(w.t, [40, 150][seed as usize & 1]) };
        let mut p = (0, 0);
        w.load(p).unwrap();
        for picture in 0..6000 {
            if picture % 60 == 0 {
                let d = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][roll(8) as usize];
                let to = (p.0 + d.0, p.1 + d.1);
                if PLACES.contains(&to.0) && PLACES.contains(&to.1) && !hole(to.0, to.1) { p = to; w.yaw = (d.1 as f32).atan2(d.0 as f32) }
            }
            w.at(p);
            w.shows().unwrap();
            if roll(slow) == 0 { w.read(); } // a read takes some pictures
            w.make(12);
            let _ = (w.set(0), w.fades().then(|| w.set(1))); // which say so when something is not there; what has gone need not be
            let mut all = 0;
            loose += unsafe { land_loose(w.t, &mut all) };
            let c = w.counts();
            stood += c[8];
            full += u32::from(c[7] != 255);
            late += u32::from(w.waits());
            if picture % 50 == 0 { let _ = w.draw(p, w.yaw, 0.0, picture % 100 == 0); }
        }
        thrown += w.counts()[5];
        for _ in 0..3000 { w.at(p); w.shows().unwrap(); w.read(); w.make(100); }
        // With 560 KiB not every place has room; then the one before stays, and is whole.
        assert!(store < 640 || !w.waits() && !w.fades(), "the place itself is not shown with {store} KiB");
        assert_eq!(unsafe { land_behind(w.t) }, 0);
        if store > 1000 { assert_eq!(w.counts()[8], 0, "with {store} KiB a stand-in stays") }
    }
    assert!(stood > 0 && full > 0 && thrown > 0 && late > 0 && loose == 0, "{stood} {late} {full} {thrown} {loose}");
}

/// Law 57.11: whoever leaves what the file has keeps the last place; and who comes to stand outside has the nearest that there is.
#[test]
fn outside_of_the_file() {
    let w = Walk::new(ALL);
    w.calm((13, 0));
    for k in 1..4 {
        w.calm((13 + k, 0));
        assert_eq!(unsafe { land_off(w.t, feet((13 + k, 0)).as_ptr()) }, k as u32);
    }
    w.calm((13, -6));
    assert_eq!(unsafe { land_off(w.t, feet((15, -10)).as_ptr()) }, 4, "the longer of both ways");
    // A place that its list does not name, with others of the same list around it.
    let w = Walk::new(ALL);
    w.calm((3, 4));
    assert_eq!(unsafe { land_off(w.t, feet((3, 4)).as_ptr()) }, 1);
    for (p, far) in [((16, 0), 3), ((-9, -8), 3), ((13, 13), 4)] {
        let w = Walk::new(ALL);
        w.load(p).unwrap();
        assert_eq!(unsafe { land_off(w.t, feet(p).as_ptr()) }, far, "{p:?}");
    }
    // Too far away for any.
    let w = Walk::new(ALL);
    for _ in 0..50 { w.at((60, 60)); assert!(!w.shows().unwrap() && !w.read()) }
}

/// 57.5, 57.6, 57.14: a picture draws each batch that is seen once, in the way of its moment (`land_draw` says so of every one), and what is of the
/// table is in sight from somewhere.
#[test]
fn a_picture_draws_what_is_seen_once() {
    let (mut mixed, mut cut) = (0, 0);
    for (a, b) in [((0, 0), (1, 0)), ((7, 7), (8, 8)), ((-6, 3), (-5, 3)), ((12, -5), (12, -4))] {
        let w = Walk::new(ALL);
        w.calm(a);
        let mut marks = vec![0u8; 1 << 16];
        for yaw in 0..12 {
            for pitch in [-1.5f32, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5] {
                let o = w.draw(a, yaw as f32 * TURN / 12.0, pitch, yaw % 2 == 0);
                cut += o[2];
                unsafe { land_seen(w.t, marks.as_mut_ptr()) };
            }
        }
        let n = w.counts()[1] as usize;
        assert_eq!((0..n).filter(|k| marks[*k] == 0).count(), 0, "of {n} batches at {a:?} are in no look");
        w.load(b).unwrap();
        for k in 0..=40 {
            for look in 0..3 { mixed += w.draw(b, (k * 3 + look) as f32 * 0.7, [0.0, -0.6, 0.4][look as usize], (k + look) % 4 != 3)[1] }
            w.at(b);
        }
    }
    assert!(mixed > 100 && cut > 100, "{mixed} mixed, {cut} cut");
}

/// 57.10 and 57.12: what there is no room for is left out and counted; and of what was taken nothing is drawn, all else as before.
#[test]
fn what_is_left_out_of_a_picture() {
    let w = Walk::new(ALL);
    let p = (2, 2);
    w.calm(p);
    for k in 0..12 {
        let look = |purse: u32| { unsafe { land_purse(purse) }; w.draw(p, k as f32 * TURN / 12.0, [0.0, -0.6, 0.3][k % 3], k % 4 != 3) };
        let whole = look(200_000);
        assert_eq!(whole[5], 0);
        let mut before = 0;
        for purse in [1, 16, 100, 447, 448, 1_000, 3_000, 6_000, 12_000, 24_000, 100_000] {
            let o = look(purse);
            assert!(o[7] <= whole[7] && (purse > 1 || o[7] < whole[7]), "{} batches with {purse} words of {}", o[7], whole[7]);
            assert!(o[5] > 0 || (o[6], o[7], o[3]) == (whole[6], whole[7], whole[3]), "{o:?} is not {whole:?}, and nothing is said of it");
            before = o[7];
        }
        assert_eq!(before, whole[7]);
    }
    unsafe { land_purse(0) };
    let (mut without, mut with, mut left) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16], 0);
    for k in 0..8 {
        let look = |every| { let gone = unsafe { land_take(w.t, every) }; w.draw(p, k as f32 * TURN / 8.0, 0.0, false); gone };
        assert_eq!(look(0), 0);
        unsafe { land_draws(w.t, without.as_mut_ptr()) };
        assert!(look(3) > 0);
        unsafe { land_draws(w.t, with.as_mut_ptr()) };
        for (n, (was, is)) in without.iter().zip(&with).enumerate() {
            assert_eq!(is & 1, if is & 2 == 0 { was & 1 } else { 0 }, "look {k}, batch {n}");
            left += usize::from(was & 1 == 1 && is & 2 != 0);
        }
    }
    assert!(left > 20, "{left}");
}

/// Two places beside each other with nothing but what is given.
fn two(f: &mut File, uses: [Vec<Use>; 2], needs: &[Name]) {
    f.places = uses.into_iter().enumerate().map(|(k, uses)| Place { square: (k as i32, 0), uses, needs: needs.to_vec() }).collect();
}
fn more_things(f: &mut File, model: u32, ids: std::ops::Range<u32>) {
    let mut all: Vec<Thing> = ids.map(|id| Thing { id, model, at: [f32::from((id % 60) as u16) * 60.0, f32::from((id / 60 % 60) as u16) * 60.0, 0.0], scale: 1.0, turn: [0.0, 0.0, 0.0, 1.0] }).collect();
    all.sort_by_key(|t| t.id);
    *f.units.iter_mut().find(|u| u.0 == Name::Cell(0, 0)).unwrap() = (Name::Cell(0, 0), payload::cell((0, 0), &all, None).unwrap());
}
fn all_of(ids: std::ops::Range<u32>, level: u8, mask: u64) -> Vec<Use> { ids.map(|thing| Use { thing, shape: 0, level, mask }).collect() }
const TEXTURES: [Name; 2] = [Name::Texture(0, 1), Name::Texture(1, 1)];

/// What a list names has to be there. The reader cannot know it of a list by itself; the table says so, and the place is never shown.
#[test]
fn a_place_that_names_what_is_not_there() {
    let good = || { let mut f = wide(); more_things(&mut f, 3, FIRST..FIRST + 9); f };
    let uses = || all_of(FIRST..FIRST + 9, 0, 1);
    let says = |f: &File| Walk::on(&written(f).unwrap(), ALL).load((0, 0)).err();
    let mut f = good();
    two(&mut f, [uses(), uses()], &TEXTURES);
    assert_eq!(says(&f), None);
    let missing = |f: &File, what: &str| {
        let e = says(f).unwrap_or_else(|| panic!("{what}: it is shown"));
        assert_eq!(e, "the land: a unit of the place is not there", "{what}");
    };
    two(&mut f, [uses(), uses()], &TEXTURES[1..]);
    missing(&f, "a picture");
    two(&mut f, [uses(), uses()], &[]);
    missing(&f, "all pictures");
    let mut ground = TEXTURES[1..].to_vec();
    ground.push(Name::Ground(0, 0, 0, 1, false));
    two(&mut f, [vec![], vec![]], &ground);
    missing(&f, "a picture of the ground");
    // A card is a unit of the place as well, and so is the cell, but only for a place that draws something.
    let mut f = good();
    f.units.retain(|u| u.0 != Name::Cell(0, 0));
    two(&mut f, [vec![], vec![]], &TEXTURES);
    assert_eq!(says(&f), None, "a place without things in a cell without any");
    // The cell of the place has the thing by another number, smaller or larger; the writer writes neither.
    let mut f = good();
    let own = FIRST + 500; // in no other cell
    let one = Thing { id: own, model: 3, at: [1234.567, 2345.678, 34.5678], scale: 1.234567, turn: [0.182574, 0.365148, 0.547723, 0.730297] };
    *f.units.iter_mut().find(|u| u.0 == Name::Cell(0, 0)).unwrap() = (Name::Cell(0, 0), payload::cell((0, 0), &[one], None).unwrap());
    two(&mut f, [all_of(own..own + 1, 0, 1), vec![]], &TEXTURES);
    let b = written(&f).unwrap();
    let r = Read::new(&b).unwrap();
    let is = own.to_le_bytes();
    let of = |p: &[u8]| p.windows(4).position(|w| w == is);
    let cell = (0..r.units.len() as u32).find(|&i| r.units[i as usize].kind == 5 && of(r.payload(i, 0).unwrap().as_ref()).is_some()).unwrap();
    for id in [own - 1, own, own + 1] {
        let c = changed(&b, cell, &|p| { let at = of(p).unwrap(); p[at..at + 4].copy_from_slice(&id.to_le_bytes()) });
        let said = Walk::on(&c, ALL).load((0, 0)).err();
        assert_eq!(said.as_deref(), (id != own).then_some("the land: a unit of the place is not there"), "{id}");
    }
}

/// A table has so many things, batches and pictures and no more. A place with more is refused, and one with as many is shown.
#[test]
fn a_place_with_too_much() {
    let says = |f: &File| Walk::on(&written(f).unwrap(), ALL).load((0, 0)).err();
    let many = |f: &File, what: &str| {
        let e = says(f).unwrap_or_else(|| panic!("{what}: it is shown"));
        assert_eq!(e, "the land: more in a place than there is room for", "{what}");
    };
    let (mut f, last) = (wide(), FIRST + 1536);
    more_things(&mut f, 3, FIRST..last + 1);
    two(&mut f, [all_of(FIRST..last, 2, 1), all_of(FIRST..last, 2, 1)], &TEXTURES);
    assert_eq!(says(&f), None, "1,536 things");
    two(&mut f, [all_of(FIRST..last + 1, 2, 1), vec![]], &TEXTURES);
    many(&f, "1,537 things");
    two(&mut f, [all_of(FIRST..last, 2, 1), vec![]], &[TEXTURES[0], TEXTURES[1], Name::Ground(0, 0, 0, 1, false)]);
    many(&f, "a patch and 1,536 things");
    // Nine batches in each.
    let nine = |n: u32| {
        let mut f = wide();
        more_things(&mut f, 0, FIRST..FIRST + n);
        let uses: Vec<Use> = (FIRST..FIRST + n).map(|thing| Use { thing, shape: 1, level: 2, mask: 0x1ff }).collect();
        two(&mut f, [uses, vec![]], &[TEXTURES[0], TEXTURES[1], Name::Texture(4, 0)]);
        f
    };
    assert_eq!(says(&nine(512)), None, "4,608 batches");
    many(&nine(513), "4,617 batches");
    let pictures = |n: u32| {
        let mut f = wide();
        let small = |t: u32| payload::texture(&Image::from_fn(8, 8, |x, y| [(x * t) as u8, y as u8, 9, 255]).index_to(Alpha::Opaque, 16), false).unwrap();
        f.units.extend((10..n + 10).map(|t| (Name::Texture(t, 0), small(t))));
        two(&mut f, [vec![], vec![]], &(10..n + 10).map(|t| Name::Texture(t, 0)).collect::<Vec<_>>());
        f
    };
    assert_eq!(says(&pictures(320)), None, "320 pictures");
    many(&pictures(321), "321 pictures");
}

/// Each of two places has room, both together have not: all changes at once, and nothing of the place before is left.
#[test]
fn two_places_that_do_not_fit_together() {
    let (mut f, half) = (wide(), FIRST + 1000);
    more_things(&mut f, 3, FIRST..half + 1000);
    for (what, uses, fades) in [
        ("1,000 things each", [all_of(FIRST..half, 2, 1), all_of(half..half + 1000, 2, 1)], false),
        ("700 things each", [all_of(FIRST..FIRST + 700, 2, 1), all_of(half..half + 700, 2, 1)], true),
    ] {
        two(&mut f, uses, &TEXTURES);
        let b = written(&f).unwrap();
        let w = Walk::on(&b, ALL);
        w.calm((0, 0));
        w.load((1, 0)).unwrap();
        assert_eq!(w.fades(), fades, "{what}");
        if !fades { assert_eq!((w.set(3), w.counts()[0]), (w.set(0), 1000), "{what}") }
        w.calm((1, 0));
        assert_eq!(w.set(3), w.set(0), "{what}");
    }
}

/// The console makes a patch only of what there is, in a step that there is, and not longer than its entry says.
#[test]
fn a_patch_that_cannot_be_made() {
    let r = Read::new(file()).unwrap();
    let key = |x: i32, y: i32, patch: u32, step: u32, far: u32| ((y + 128) as u32) << 24 | ((x + 128) as u32) << 16 | patch << 8 | step << 1 | far;
    let from = |cell: (i32, i32), afar: u32| (0..r.units.len() as u32).find(|&i| { let u = r.units[i as usize]; u.kind == 3 && !u.made && u.key == key(cell.0, cell.1, 17 + afar, 0, afar) }).map(|i| r.payload(i, 0).unwrap()).unwrap();
    let (near, far) = (from((0, 0), 0), from((0, 0), 1));
    let make = |key: u32, bytes: u32, from: Option<&[u8]>| {
        let mut to = vec![0x55u8; 1 << 17];
        let made = unsafe { reader_make(file().as_ref().as_ptr(), key, bytes, from.map_or(std::ptr::null(), <[u8]>::as_ptr), to.as_mut_ptr()) };
        assert!(to[bytes as usize..].iter().all(|b| *b == 0x55), "it wrote behind the end");
        made
    };
    let (whole, a, b) = (key(1, 1, 16, 4, 1), key(0, 0, 5, 0, 0), key(0, 0, 5, 1, 1));
    let bytes = |k: u32| r.units.iter().find(|u| u.kind == 3 && u.made && u.key == k).unwrap_or_else(|| panic!("{k:x}")).ram;
    for (k, from) in [(whole, None), (a, Some(near.as_ref())), (b, Some(far.as_ref()))] {
        assert!(make(k, bytes(k), from), "{k:x}");
        assert!(!make(k, bytes(k) - 16, from), "{k:x} is longer than its entry says");
    }
    for (what, k, from) in [
        ("a whole cell in a step of 8", key(1, 1, 16, 3, 1), None),
        ("a cell west of all", key(-3, 1, 16, 4, 1), None),
        ("a cell east of all", key(3, 1, 16, 4, 1), None),
        ("a cell south of all", key(1, -3, 16, 4, 1), None),
        ("a cell north of all", key(1, 3, 16, 4, 1), None),
        ("a patch of nothing", a, None),
        ("one from near in a step of 16", key(0, 0, 5, 4, 0), Some(near.as_ref())),
        ("one from afar in a step of 1", key(0, 0, 5, 0, 1), Some(far.as_ref())),
        ("one from afar in a step of 16", key(0, 0, 5, 4, 1), Some(far.as_ref())),
    ] { assert!(!make(k, 1 << 16, from), "{what}") }
}
