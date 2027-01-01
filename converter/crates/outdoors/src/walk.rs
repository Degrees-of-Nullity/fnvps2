//! M4 of `docs/map.md`: walks over the whole map with a store of shapes, a slow drive, music and speech. Reads the book of `pieces::shared::map`.
//! Nothing here is the engine's: it says whether the design can keep up before there is an engine for it.

use crate::game::Grid;
use crate::pieces::shared::{around, PLACE};
use rayon::prelude::*;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::error::Error;
use std::path::Path;

/// Units a second somebody runs, and pictures a second.
const SPEED: f32 = 344.0;
const PICTURES: usize = 30;
const SECONDS: usize = 180;
/// The drive where it is slowest: bytes a second, and seconds for a seek within `NEAR` bytes and beyond.
const DISC: f64 = 2.1e6;
const SEEKS: [f64; 2] = [0.040, 0.160];
const NEAR: u64 = 29 << 20;
/// Bytes of a whole disc, over which a seek takes the longer time if it depends on the way (`Seek::Way`).
const WHOLE: f64 = 4.4e9;
/// Seconds before something is needed for which it goes before the lift's order (`Order::Both`).
const URGENT: f32 = 1.0;

/// Which read comes next: what is needed soonest; the lift, always forward over the disc and then back to its beginning; the lift unless something is urgent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order { Soon, Lift, Both }

/// What a seek costs beyond `NEAR`: always the most, or the more the longer the way is. Nobody has measured a console.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seek { Most, Way }

fn seek(how: Seek, from: u64, to: u64) -> f64 {
    let way = from.abs_diff(to);
    if way == 0 { 0.0 } else if way <= NEAR { SEEKS[0] } else if how == Seek::Most { SEEKS[1] } else { SEEKS[0] + (SEEKS[1] - SEEKS[0]) * (((way - NEAR) as f64 / WHOLE).min(1.0)).sqrt() }
}
/// `READ_MOST` of runtime/core/reads.h, in bytes: speech never waits for more than one such piece.
const PIECE: u64 = 64 * 2048;
/// Bytes that are unpacked in a picture: 1.7 ms at the 44 KB/ms expected of a console (packing.md).
const UNPACKED: f64 = 75_000.0;
/// Sound at 16 kHz takes so many bytes a second; speech is read in pieces of 16 KiB, music of 32 into a ring of 64 (stream.h, voices.h).
const SOUND: f64 = 16_000.0 / 28.0 * 16.0;
const SPEECH: f64 = 16_384.0;
const MUSIC: f64 = 32_768.0;
/// Music is read when nobody else wants anything, as now, but goes before the shapes when it has less than this left, in seconds.
const MUSIC_LEAST: f64 = 1.6;
/// The coarsest level is asked for as if it were needed so much earlier.
const SOONER: f32 = 4.0;
/// Where somebody turns round, what lies behind is this many times as far.
const BEHIND: f32 = 2.0;

struct Unit {
    kind: u32,
    ram: u32,
    disc: u32,
    base: u32,
}

pub struct Book {
    units: Vec<Unit>,
    lists: HashMap<(i32, i32), Vec<u32>>,
}

impl Book {
    pub fn read(file: &Path) -> Result<Book, Box<dyn Error>> {
        let d = std::fs::read(file)?;
        let mut at = d.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b));
        let mut next = || at.next().ok_or("the book ends too soon");
        let units = (0..next()?).map(|_| Ok(Unit { kind: next()?, ram: next()?, disc: next()?, base: next()? })).collect::<Result<_, &str>>()?;
        let lists = (0..next()?).map(|_| { let q = (next()? as i32, next()? as i32); Ok((q, (0..next()?).map(|_| next()).collect::<Result<_, _>>()?)) }).collect::<Result<_, &str>>()?;
        Ok(Book { units, lists })
    }
}

/// What lies where on the disc; a unit may lie there several times.
struct Disc {
    order: Vec<(u64, u32)>,
    of: Vec<Vec<u32>>,
    bytes: u64,
    /// Where music and speech lie: behind everything, or between two copies.
    sound: u64,
}

impl Disc {
    /// `side`: squares along a side of the regions that each have a copy of all they need; 0: everything lies there once, near what it is used with; -1: that twice.
    fn new(book: &Book, side: i32) -> Disc {
        let mut order: Vec<u32> = vec![];
        let curve = |q: (i32, i32)| crate::pieces::curve((q.0 + 4096) as u32, (q.1 + 4096) as u32);
        if side <= 0 {
            let mut middle = vec![(0i64, 0i64, 0i64); book.units.len()];
            for (q, l) in &book.lists {
                for &u in l {
                    for u in [u, book.units[u as usize].base] {
                        let m = &mut middle[u as usize];
                        *m = (m.0 + i64::from(q.0), m.1 + i64::from(q.1), m.2 + 1);
                    }
                }
            }
            order.extend(0..book.units.len() as u32);
            order.sort_by_key(|&u| { let m = middle[u as usize]; (curve(((m.0 / m.2.max(1)) as i32, (m.1 / m.2.max(1)) as i32)), u) });
            if side < 0 { order.extend_from_within(..) }
        } else {
            let mut regions: BTreeMap<u32, HashMap<u32, (u32, u32)>> = BTreeMap::new();
            for (q, l) in &book.lists {
                let r = regions.entry(curve((q.0.div_euclid(side), q.1.div_euclid(side)))).or_default();
                for &u in l {
                    // The coarsest first, then by where in the region it is needed.
                    for (u, first) in [(u, 1), (book.units[u as usize].base, 0)] {
                        let k = (if book.units[u as usize].base == u { 0 } else { first }, curve(*q));
                        r.entry(u).and_modify(|e| *e = (*e).min(k)).or_insert(k);
                    }
                }
            }
            // What is dear to copy lies only once, in the region in the middle of those that need it.
            let most: f64 = std::env::var("COPIES").ok().and_then(|v| v.parse().ok()).unwrap_or(f64::MAX) * 1048576.0;
            let mut users: Vec<Vec<u32>> = vec![vec![]; book.units.len()];
            for (r, of) in &regions { for &u in of.keys() { users[u as usize].push(*r) } }
            let mut cheap: Vec<u32> = (0..book.units.len() as u32).filter(|&u| users[u as usize].len() > 1).collect();
            cheap.sort_by_key(|&u| (book.units[u as usize].disc, u));
            let (mut taken, mut once) = (book.units.iter().map(|u| f64::from(u.disc.next_multiple_of(16))).sum::<f64>(), HashSet::new());
            for u in cheap {
                let more = f64::from(book.units[u as usize].disc.next_multiple_of(16)) * (users[u as usize].len() - 1) as f64;
                if taken + more <= most { taken += more } else { once.insert(u); }
            }
            for (at, r) in regions {
                let mut all: Vec<_> = r.into_iter().filter(|e| !once.contains(&e.0) || users[e.0 as usize][users[e.0 as usize].len() / 2] == at).collect();
                all.sort_by_key(|u| (u.1, u.0));
                order.extend(all.into_iter().map(|u| u.0));
            }
        }
        let (mut at, mut of, mut out) = (0u64, vec![vec![]; book.units.len()], vec![]);
        for u in order {
            of[u as usize].push(out.len() as u32);
            out.push((at, u));
            at += u64::from(book.units[u as usize].disc.next_multiple_of(16));
        }
        Disc { order: out, of, bytes: at, sound: if side < 0 { at / 2 } else { at } }
    }

    fn nearest(&self, u: u32, head: u64) -> u32 {
        *self.of[u as usize].iter().min_by_key(|&&i| self.order[i as usize].0.abs_diff(head)).expect("everything lies on the disc")
    }
}

/// The floor of the game's walking maps, and ways over it.
struct Floor {
    middle: Vec<[f32; 3]>,
    beside: Vec<[Option<u32>; 3]>,
    area: Vec<u32>,
    large: HashSet<u32>,
    squares: BTreeMap<(i32, i32), Vec<u32>>,
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Floor {
    fn new(f: &gamedata::Floor) -> Floor {
        let middle: Vec<[f32; 3]> = f.triangles.iter().map(|t| std::array::from_fn(|i| t.corners.iter().map(|&c| f.points.get(c as usize).map_or(0.0, |p| p[i])).sum::<f32>() / 3.0)).collect();
        let beside: Vec<_> = f.triangles.iter().map(|t| t.beside).collect();
        let mut area = vec![u32::MAX; middle.len()];
        let mut large = HashSet::new();
        for i in 0..middle.len() {
            if area[i] != u32::MAX {
                continue;
            }
            let (mut left, mut n) = (vec![i], 0);
            area[i] = i as u32;
            while let Some(t) = left.pop() {
                n += 1;
                for b in beside[t].into_iter().flatten().map(|b| b as usize) {
                    if area[b] == u32::MAX { area[b] = i as u32; left.push(b) }
                }
            }
            if n > 3000 { large.insert(i as u32); }
        }
        let mut squares: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for (i, m) in middle.iter().enumerate().filter(|m| large.contains(&area[m.0])) {
            squares.entry(((m[0] / PLACE).floor() as i32, (m[1] / PLACE).floor() as i32)).or_default().push(i as u32);
        }
        Floor { middle, beside, area, large, squares }
    }

    fn way(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let mut known: HashMap<u32, (f32, u32)> = HashMap::from([(from, (0.0, from))]);
        let mut next = BinaryHeap::from([(std::cmp::Reverse(0u32), from)]);
        while let Some((_, t)) = next.pop() {
            if t == to {
                let mut out = vec![t];
                while *out.last()? != from { out.push(known[out.last()?].1) }
                out.reverse();
                return Some(out);
            }
            let far = known[&t].0;
            for b in self.beside[t as usize].into_iter().flatten() {
                let d = far + flat(self.middle[t as usize], self.middle[b as usize]);
                if known.get(&b).is_none_or(|k| d < k.0 - 0.1) {
                    known.insert(b, (d, t));
                    next.push((std::cmp::Reverse((d + flat(self.middle[b as usize], self.middle[to as usize])) as u32), b));
                }
            }
        }
        None
    }

    /// The triangle nearest to a point among those that hang together with `area`, within two squares.
    fn near(&self, p: [f32; 3], area: u32) -> Option<u32> {
        let q = ((p[0] / PLACE).floor() as i32, (p[1] / PLACE).floor() as i32);
        (-2..=2).flat_map(|y| (-2..=2).map(move |x| (q.0 + x, q.1 + y))).filter_map(|q| self.squares.get(&q)).flatten().copied().filter(|&t| self.area[t as usize] == area).min_by(|&a, &b| flat(self.middle[a as usize], p).total_cmp(&flat(self.middle[b as usize], p)))
    }
}

struct Dice(u64);
impl Dice {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Where somebody is in each picture. `kind`: 0 straight on, 1 turning, 2 to and fro.
fn walk(f: &Floor, seed: u64, kind: usize) -> Vec<[f32; 3]> {
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let squares: Vec<&Vec<u32>> = f.squares.values().collect();
    let steps = SECONDS * PICTURES;
    'again: loop {
        let some = squares[(dice.unit() * squares.len() as f32) as usize % squares.len()];
        let mut at = some[(dice.unit() * some.len() as f32) as usize % some.len()];
        let area = f.area[at as usize];
        let mut heading = dice.unit() * std::f32::consts::TAU;
        let mut line: Vec<[f32; 3]> = vec![f.middle[at as usize]];
        let mut long = 0.0;
        let (mut tries, need) = (0, SPEED * SECONDS as f32 + 100.0);
        while long < need {
            tries += 1;
            if tries > 60 { continue 'again }
            let (far, turn) = match kind { 0 => (20_000.0, 0.5), 1 => (2000.0 + dice.unit() * 6000.0, 6.3), _ => (1200.0 + dice.unit() * 1500.0, 6.3) };
            if tries > 1 { heading += (dice.unit() - 0.5) * turn * if kind == 0 && tries > 20 { 6.0 } else { 1.0 } }
            let from = f.middle[at as usize];
            let Some(to) = f.near([from[0] + heading.cos() * far, from[1] + heading.sin() * far, 0.0], area).filter(|&t| t != at) else { continue };
            let Some(way) = f.way(at, to) else { continue };
            // Nobody goes three times around for it.
            let points: Vec<[f32; 3]> = way.iter().map(|&t| f.middle[t as usize]).collect();
            let length: f32 = points.windows(2).map(|p| flat(p[0], p[1])).sum();
            if length > 3.0 * flat(points[0], points[points.len() - 1]) + 2000.0 { continue }
            let times = if kind == 2 { 5 } else { 1 };
            for k in 0..times {
                if k % 2 == 0 { line.extend(&points[1..]) } else { line.extend(points.iter().rev().skip(1)) }
                long += length;
            }
            at = to;
        }
        let (mut out, mut done, mut gone) = (vec![], 0.0, 0.0f32);
        for p in line.windows(2) {
            let l = flat(p[0], p[1]);
            while out.len() < steps && gone <= done + l {
                let k = (gone - done) / l.max(1e-3);
                out.push(std::array::from_fn(|i| p[0][i] + (p[1][i] - p[0][i]) * k));
                gone += SPEED / PICTURES as f32;
            }
            done += l;
        }
        if out.len() == steps { return out }
    }
}

#[derive(Default, Clone, Debug)]
pub struct Went {
    pub kind: usize,
    /// Pictures in which something was not there at all, in which a wanted level was missing for more than a second, and at all.
    pub none: u32,
    pub late: u32,
    pub missing: u32,
    /// Where the first two were worst: how long, and the place.
    pub longest: (u32, [f32; 3]),
    pub gone: Option<([f32; 3], u32, f32)>,
    /// Pictures in which music or speech had nothing left.
    pub silent: u32,
    pub read: u64,
    pub busy: f64,
    pub most: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Is { Away, Comes, There }

struct Store<'a> {
    book: &'a Book,
    disc: &'a Disc,
    /// Bytes for everything, and what is taken.
    room: u64,
    taken: u64,
    is: Vec<Is>,
    used: Vec<u32>,
    there: Vec<u32>,
    /// What is wanted, and how soon: seconds.
    wants: HashMap<u32, f32>,
}

impl Store<'_> {
    /// Asks anew for what the lists around a place name.
    fn ask(&mut self, p: [f32; 3], way: [f32; 2], now: u32) {
        self.wants.clear();
        let q = ((p[0] / PLACE).floor() as i32, (p[1] / PLACE).floor() as i32);
        for s in around(q) {
            let Some(l) = self.book.lists.get(&s) else { continue };
            let low = [s.0 as f32 * PLACE, s.1 as f32 * PLACE];
            let near: [f32; 2] = std::array::from_fn(|i| p[i].clamp(low[i], low[i] + PLACE) - p[i]);
            let gap = near[0].hypot(near[1]);
            let ahead = if gap > 0.0 { (near[0] * way[0] + near[1] * way[1]) / gap } else { 1.0 };
            let soon = gap / SPEED * (1.0 + (BEHIND - 1.0) * (1.0 - ahead) / 2.0);
            for &u in l {
                let e = self.wants.entry(u).or_insert(f32::MAX);
                *e = e.min(soon);
                let b = self.book.units[u as usize].base;
                let e = self.wants.entry(b).or_insert(f32::MAX);
                *e = e.min(soon - SOONER);
            }
        }
        for &u in self.wants.keys() { self.used[u as usize] = now }
    }

    /// Room for so many bytes that are needed so soon; what nobody wants goes first, then what is wanted last.
    fn free(&mut self, bytes: u64, soon: f32) -> bool {
        if self.taken + bytes <= self.room { return true }
        let mut out: Vec<(f32, u32, u32)> = self.there.iter().filter_map(|&u| {
            let w = self.wants.get(&u).copied();
            w.is_none_or(|w| w > soon + 0.5).then_some((w.unwrap_or(1e9), u32::MAX - self.used[u as usize], u))
        }).collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        let can: u64 = out.iter().map(|o| u64::from(self.book.units[o.2 as usize].ram)).sum();
        if self.taken + bytes > self.room + can { return false }
        let mut gone = HashSet::new();
        for o in out {
            if self.taken + bytes <= self.room { break }
            self.taken -= u64::from(self.book.units[o.2 as usize].ram);
            self.is[o.2 as usize] = Is::Away;
            gone.insert(o.2);
        }
        self.there.retain(|u| !gone.contains(u));
        true
    }

    /// The next read: from where, how many bytes, and what comes with it. `last`: where the last one of these ended.
    fn next(&mut self, head: u64, last: u64, order: Order) -> Option<(u64, u64, Vec<u32>)> {
        let first = self.wants.iter().filter(|w| self.is[*w.0 as usize] == Is::Away).map(|w| (*w.1, *w.0)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
        if order == Order::Lift || order == Order::Both && first.0 > URGENT {
            let away = self.wants.keys().filter(|u| self.is[**u as usize] == Is::Away).flat_map(|u| &self.disc.of[*u as usize]);
            let at = away.min_by_key(|&&i| { let o = self.disc.order[i as usize].0; (o < last, o) }).copied()?;
            if let Some(r) = self.from(at as usize) { return Some(r) }
        }
        self.from(self.disc.nearest(first.1, head) as usize)
    }

    fn from(&mut self, at: usize) -> Option<(u64, u64, Vec<u32>)> {
        let from = self.disc.order[at].0;
        let mut out = vec![];
        let mut end = from;
        for &(o, u) in &self.disc.order[at..] {
            let unit = &self.book.units[u as usize];
            if o + u64::from(unit.disc) > from + PIECE && !out.is_empty() { break }
            // What lies between is read too; no more than it takes to seek over it.
            if (o - end) as f64 > DISC * SEEKS[0] { break }
            let Some(&soon) = self.wants.get(&u).filter(|_| self.is[u as usize] == Is::Away) else { continue };
            if !self.free(u64::from(unit.ram), soon) { if out.is_empty() { return None } else { break } }
            self.taken += u64::from(unit.ram);
            self.is[u as usize] = Is::Comes;
            out.push(u);
            end = o + u64::from(unit.disc);
        }
        Some((from, end - from, out))
    }

    /// Whether something stands for a unit, and whether it is as fine as wanted.
    fn shown(&self, u: u32) -> (bool, bool) {
        let unit = &self.book.units[u as usize];
        if self.is[u as usize] == Is::There { return (true, true) }
        // Levels of a shape or a picture lie side by side: shapes the finest first, pictures the coarsest.
        let same = |v: &u32| self.book.units[*v as usize].base == unit.base && self.is[*v as usize] == Is::There;
        let finer = match unit.kind { 0 | 7 => (u.saturating_sub(5)..u).any(|v| same(&v)), 2 => (u + 1..(u + 4).min(self.book.units.len() as u32)).any(|v| same(&v)), _ => false };
        (finer || same(&unit.base) || matches!(unit.kind, 0 | 7) && (u..unit.base).any(|v| same(&v)) || unit.kind == 2 && (unit.base..u).any(|v| same(&v)), finer)
    }
}

fn go(book: &Book, disc: &Disc, room: u64, (order, how): (Order, Seek), path: &[[f32; 3]], kind: usize, seed: u64) -> Went {
    let n = book.units.len();
    let mut s = Store { book, disc, room, taken: 0, is: vec![Is::Away; n], used: vec![0; n], there: vec![], wants: HashMap::new() };
    let mut w = Went { kind, ..Default::default() };
    let mut dice = Dice(seed * 77 + 5);
    let step = 1.0 / PICTURES as f64;
    // Who stands at the start has waited for it.
    s.ask(path[0], [0.0; 2], 0);
    let mut first: Vec<_> = s.wants.iter().map(|(&u, &t)| (t, u)).collect();
    first.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, u) in first {
        let b = u64::from(book.units[u as usize].ram);
        if s.taken + b <= room { s.taken += b; s.is[u as usize] = Is::There; s.there.push(u) }
    }
    let (mut free, mut head, mut last) = (0.0f64, 0u64, 0u64); // when the drive is free, where it stands, and where it ended to read this
    let mut coming: Option<Vec<u32>> = None;
    let mut unpack: std::collections::VecDeque<(u32, f64)> = Default::default();
    // Seconds of sound that are left; somebody speaks for some seconds, and is still for some.
    let (mut music, mut speech, mut speaks, mut until) = (7.0f64, 1.8f64, false, 3.0f64);
    let mut waits: HashMap<u32, u32> = HashMap::new();
    let mut quiet = 0.0;
    let empty = vec![];
    for (i, p) in path.iter().enumerate() {
        let now = i as f64 * step;
        if i % 6 == 0 {
            let q = path[i.saturating_sub(15)];
            let d = [p[0] - q[0], p[1] - q[1]];
            let l = d[0].hypot(d[1]).max(1e-3);
            s.ask(*p, d.map(|v| v / l), i as u32);
        }
        music -= step;
        if speaks { speech -= step }
        if now > until {
            speaks = !speaks;
            until = now + if speaks { 2.0 + 5.0 * f64::from(dice.unit()) } else { 1.0 + 9.0 * f64::from(dice.unit()) };
            speech = 0.45; // the first piece may take so long before it is noticed
        }
        // The drive: several short reads may end within one picture.
        while free <= now {
            if let Some(c) = coming.take() { unpack.extend(c.into_iter().map(|u| (u, f64::from(book.units[u as usize].ram)))) }
            let begin = free.max(now - step);
            if speaks && speech < 1.8 {
                free = begin + seek(how, head, disc.sound).max(SEEKS[0]) + SPEECH / DISC;
                speech += SPEECH / SOUND;
                head = disc.sound;
            } else if music < MUSIC_LEAST || music < 3.5 && quiet > 0.4 {
                free = begin + seek(how, head, disc.sound).max(SEEKS[0]) + MUSIC / DISC;
                music += MUSIC / SOUND;
                head = disc.sound;
            } else if let Some((from, bytes, units)) = s.next(head, last, order).filter(|_| unpack.len() < 200) {
                let time = seek(how, head, from) + bytes as f64 / DISC;
                free = begin + time;
                w.busy += time;
                w.read += bytes;
                head = from + bytes;
                last = head;
                coming = Some(units);
                quiet = 0.0;
                continue;
            } else {
                quiet += step;
                break;
            }
            w.busy += free - begin;
        }
        w.silent += u32::from(music < 0.0 || speaks && speech < 0.0);
        let mut left = UNPACKED;
        while let Some(u) = unpack.front_mut() {
            if u.1 > left { u.1 -= left; break }
            left -= u.1;
            s.is[u.0 as usize] = Is::There;
            s.there.push(u.0);
            unpack.pop_front();
        }
        w.most = w.most.max(s.taken);
        let q = ((p[0] / PLACE).floor() as i32, (p[1] / PLACE).floor() as i32);
        let list = book.lists.get(&q).unwrap_or(&empty);
        let (mut none, mut late, mut missing) = (None, 0, false);
        let mut waiting = HashMap::new();
        for &u in list {
            let (some, fine) = s.shown(u);
            if !fine {
                let t = waits.get(&u).copied().unwrap_or(0) + 1;
                waiting.insert(u, t);
                late = late.max(t);
                missing = true;
            }
            if !some { none = Some(u) }
        }
        waits = waiting;
        if let Some(u) = none {
            w.none += 1;
            if w.gone.is_none() { w.gone = Some((*p, book.units[u as usize].kind, now as f32)) }
        }
        w.missing += u32::from(missing);
        w.late += u32::from(late as usize > PICTURES);
        if late > w.longest.0 { w.longest = (late, *p) }
    }
    w
}

/// `soon,most` and the like.
pub fn way(words: &str) -> Option<(Order, Seek)> {
    let (order, how) = words.split_once(',')?;
    Some((match order { "soon" => Order::Soon, "lift" => Order::Lift, "both" => Order::Both, _ => return None }, match how { "most" => Seek::Most, "way" => Seek::Way, _ => return None }))
}

/// So many walks, a third of each kind, for each way to lay out the disc and each size of the store in MiB.
pub fn walks(places: &gamedata::Places, name: &str, (low, high): (Grid, Grid), book: &Path, count: usize, sides: &[i32], rooms: &[f64], ways: &[(Order, Seek)]) -> Result<(), Box<dyn Error>> {
    let book = Book::read(book)?;
    let w = places.world(name).ok_or("no such world")?;
    let cells = w.squares.iter().filter(|(g, _)| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1)).map(|c| *c.1).collect();
    let floor = Floor::new(&places.floors(&[cells])[0]);
    println!("{} triangles to walk on, {} in {} large areas; {} squares", floor.middle.len(), floor.squares.values().map(Vec::len).sum::<usize>(), floor.large.len(), floor.squares.len());
    let seed: u64 = std::env::var("SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let paths: Vec<(usize, Vec<[f32; 3]>)> = (0..count).into_par_iter().map(|i| (i % 3, walk(&floor, i as u64 + 1 + seed, i % 3))).collect();
    let been: HashSet<(i32, i32)> = paths.iter().flat_map(|p| p.1.iter().map(|p| ((p[0] / PLACE).floor() as i32, (p[1] / PLACE).floor() as i32))).collect();
    println!("{count} walks of {SECONDS} s come through {} squares, {} of them without a list", been.len(), been.iter().filter(|q| !book.lists.contains_key(q)).count());
    for &side in sides {
        let disc = Disc::new(&book, side);
        for (&room, &way) in rooms.iter().flat_map(|r| ways.iter().map(move |w| (r, w))) {
            let all: Vec<Went> = paths.par_iter().enumerate().map(|(i, (kind, p))| go(&book, &disc, (room * 1048576.0) as u64, way, p, *kind, i as u64 + 1)).collect();
            let steps = (count * SECONDS * PICTURES) as f64;
            let sum = |f: &dyn Fn(&Went) -> f64| all.iter().map(f).sum::<f64>();
            println!("\nregions of {side} squares a side (0: all once, -1: all twice), {:.0} MiB on the disc; a store of {room} MiB; {way:?}", disc.bytes as f64 / 1048576.0);
            println!("  nothing there: {:.4}% of the steps, in {} walks; wanted level later than 1 s: {:.3}%, not there at once: {:.1}%; sound breaks off {:.4}%", 100.0 * sum(&|w| w.none.into()) / steps, all.iter().filter(|w| w.none > 0).count(), 100.0 * sum(&|w| w.late.into()) / steps, 100.0 * sum(&|w| w.missing.into()) / steps, 100.0 * sum(&|w| w.silent.into()) / steps);
            println!("  the drive is busy {:.0}% of the time, {:.0} KiB/s; most in the store {:.1} MiB", 100.0 * sum(&|w| w.busy) / (count * SECONDS) as f64, sum(&|w| w.read as f64) / (count * SECONDS) as f64 / 1024.0, all.iter().map(|w| w.most).max().unwrap_or(0) as f64 / 1048576.0);
            for (k, name) in ["straight", "turning", "to and fro"].iter().enumerate() {
                let of: Vec<&Went> = all.iter().filter(|w| w.kind == k).collect();
                let steps = (of.len() * SECONDS * PICTURES) as f64;
                println!("  {name}: nothing there {:.4}%, late {:.3}%", 100.0 * of.iter().map(|w| f64::from(w.none)).sum::<f64>() / steps, 100.0 * of.iter().map(|w| f64::from(w.late)).sum::<f64>() / steps);
            }
            let mut order: Vec<usize> = (0..all.len()).collect();
            order.sort_by_key(|&i| std::cmp::Reverse((all[i].none, all[i].late)));
            for &i in order.iter().take(4) {
                let w = &all[i];
                println!("    walk {i}: nothing {} pictures{}, late {}, the longest {:.1} s at {:.0} {:.0}", w.none, w.gone.map_or(String::new(), |g| format!(" (first a unit of kind {} at {:.0} {:.0}, {:.0} s)", g.1, g.0[0], g.0[1], g.2)), w.late, w.longest.0 as f32 / PICTURES as f32, w.longest.1[0], w.longest.1[1]);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_way_costs_the_most_or_as_much_as_it_is_long() {
        assert_eq!([seek(Seek::Most, 7, 7), seek(Seek::Most, 0, NEAR), seek(Seek::Most, 0, NEAR + 1)], [0.0, SEEKS[0], SEEKS[1]]);
        let ways = [0, NEAR, 200 << 20, 900 << 20, 1 << 33].map(|to| seek(Seek::Way, 0, to));
        assert!(ways.windows(2).all(|w| w[0] < w[1]) && ways[4] == SEEKS[1], "{ways:?}");
    }

    /// Three units far from each other, wanted in 5, 3 and 2 seconds; the last read ended behind the first.
    fn next(order: Order, soonest: f32, room: u64) -> Option<Vec<u32>> {
        let book = Book { units: (0..3).map(|_| Unit { kind: 0, ram: 100, disc: 2048, base: 0 }).collect(), lists: HashMap::new() };
        let disc = Disc { order: vec![(0, 0), (100 << 20, 1), (200 << 20, 2)], of: vec![vec![0], vec![1], vec![2]], bytes: 0, sound: 0 };
        let mut store = Store { book: &book, disc: &disc, room, taken: 0, is: (0..3).map(|_| Is::Away).collect(), used: vec![0; 3], there: vec![], wants: HashMap::from([(0, 5.0), (1, 3.0), (2, soonest)]) };
        store.next(150 << 20, 50 << 20, order).map(|r| r.2)
    }

    #[test]
    fn the_lift_goes_on_forward_unless_something_is_urgent() {
        assert_eq!(next(Order::Soon, 2.0, 1000), Some(vec![2]));
        assert_eq!(next(Order::Lift, 2.0, 1000), Some(vec![1]));
        assert_eq!(next(Order::Both, 2.0, 1000), Some(vec![1]));
        assert_eq!(next(Order::Both, URGENT, 1000), Some(vec![2]));
        assert_eq!(next(Order::Lift, URGENT, 1000), Some(vec![1]));
        assert_eq!(next(Order::Both, 2.0, 99), None, "nothing is read for which there is no room");
    }
}
