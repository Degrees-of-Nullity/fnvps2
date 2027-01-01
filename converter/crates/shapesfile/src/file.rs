//! Writes the whole file: the index, and every unit once or in several copies.

use crate::layout::{self, Item, Order};
use crate::{crc32, ground, Name, INDEX, SECTOR};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

/// Bytes in front of the first table.
pub const HEAD: usize = 176;
pub const NONE: u32 = u32::MAX;
/// The level of a use that is a card. In the file it is `CARD_LEVEL`: four bits.
pub const CARD: u8 = 255;
const CARD_LEVEL: u8 = 15;

#[derive(Debug, Clone, Copy, Default)]
pub struct Model {
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// How many shapes it is divided into; 0: it is only ever a card.
    pub shapes: u16,
    pub plant: bool,
    pub wall: bool,
    pub road: bool,
    pub far: bool,
    /// The file has a unit `Solid` for it.
    pub solid: bool,
}

/// A thing that a place draws: at a level of one of its shapes, or as a card. It must be in the unit of the cell that the place lies in, whether it stands
/// there or in another one: the reader looks for it only in the cells of the place and its eight neighbours, and one draws farther than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Use {
    pub thing: u32,
    pub shape: u8,
    pub level: u8,
    /// The parts that are seen. Of a card nobody asks.
    pub mask: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Place {
    pub square: (i32, i32),
    pub uses: Vec<Use>,
    /// What else has to be there: textures, ground, solids, other cells. What it uses, what its ground is made from, its own cell and its list are added.
    pub needs: Vec<Name>,
}

pub struct File {
    pub place: f32,
    pub cell: f32,
    pub reach: f32,
    pub store: u32,
    pub start: [f32; 3],
    pub yaw: f32,
    pub light: [u8; 8],
    /// The light of the day, after its grade: from all sides, from the sun, and the unit vector to it.
    pub sun: [[f32; 3]; 3],
    pub models: Vec<Model>,
    /// Payloads, in any order; lists are made from the places.
    pub units: Vec<(Name, Vec<u8>)>,
    /// Patches of the ground that places need. The console makes them; so are they here, for what the index says of them.
    pub patches: Vec<Name>,
    /// Cells with what the index says of each (`ground::coarse`): all in which there is any ground of the file.
    pub coarse: BTreeMap<(i16, i16), [u8; ground::COARSE]>,
    pub places: Vec<Place>,
    /// Places along a side of a region with its own copies, and bytes that all copies together may take.
    pub side: i32,
    pub most: u64,
    /// How they lie in a region; nothing: the coarsest first.
    pub order: Option<Order>,
}

/// A unit as it lies on the disc.
struct Stored {
    bytes: Vec<u8>,
    ram: u32,
    /// 0: it is not packed.
    room: u32,
    crc: u32,
    /// It does not lie there at all.
    made: bool,
}

/// What the file came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    pub index: usize,
    pub bytes: u64,
    pub units: usize,
    pub copies: usize,
}

fn sectors(bytes: usize) -> u32 {
    bytes.div_ceil(SECTOR) as u32
}

impl Stored {
    /// Packed when that takes fewer sectors, and when it can be unpacked in `most` bytes.
    fn new(raw: Vec<u8>, most: usize) -> Stored {
        let (ram, crc) = (raw.len() as u32, crc32(&raw));
        if raw.len() > SECTOR {
            let packed = pack::whole(&raw);
            let room = u32::from_le_bytes([packed[8], packed[9], packed[10], packed[11]]);
            let s = Stored { bytes: packed, ram, room, crc, made: false };
            if sectors(s.bytes.len()) < sectors(raw.len()) && s.memory() <= most {
                return s;
            }
        }
        Stored { bytes: raw, ram, room: 0, crc, made: false }
    }

    fn made(raw: &[u8]) -> Stored {
        Stored { bytes: vec![], ram: raw.len() as u32, room: 0, crc: crc32(raw), made: true }
    }

    /// The memory in which it is read and unpacked: the drive writes whole sectors, from a multiple of 64 on.
    fn memory(&self) -> usize {
        let read = self.bytes.len().next_multiple_of(SECTOR);
        if self.room == 0 { return self.ram as usize }
        ((self.room as usize - self.bytes.len()).next_multiple_of(64) + read).max(self.room as usize)
    }
}

fn put(w: &mut Vec<u8>, v: &[u32]) {
    w.extend(v.iter().flat_map(|v| v.to_le_bytes()));
}

fn short(v: i32) -> Result<i16, String> {
    i16::try_from(v).map_err(|_| format!("a place or cell of number {v}"))
}

/// The least and how many, of numbers from the first to the last.
fn span(v: impl Iterator<Item = i32> + Clone, most: u32, what: &str) -> Result<(i32, u32), String> {
    let (Some(low), Some(high)) = (v.clone().min(), v.max()) else { return Err("a file without places".into()) };
    let across = (i64::from(high) - i64::from(low) + 1) as u64;
    if across > u64::from(most) { Err(format!("{across} {what} in a row, at most {most} are possible")) } else { Ok((low, across as u32)) }
}

/// What a cell unit says of its things: model by number.
fn things(payload: &[u8]) -> HashMap<u32, u32> {
    let word = |at: usize| u32::from_le_bytes([payload[at], payload[at + 1], payload[at + 2], payload[at + 3]]);
    (0..word(12) as usize).map(|i| (word(24 + 32 * i), word(28 + 32 * i))).collect()
}

impl File {
    /// Writes everything, or says what the format has no room for.
    pub fn write(&self, out: &mut impl Write) -> Result<Written, String> {
        let per_cell = f64::from(self.cell) / f64::from(self.place);
        if !(self.place >= 256.0 && self.cell >= 256.0 && self.reach >= 256.0 && per_cell >= 1.0 && per_cell.fract() == 0.0 && self.reach.is_finite() && self.cell.is_finite()) {
            return Err(format!("places of {}, cells of {} and a reach of {}", self.place, self.cell, self.reach));
        }
        if !self.start.iter().all(|v| v.is_finite()) || !self.yaw.is_finite() || self.yaw.abs() >= 100.0 || self.light[7] != 0 {
            return Err("a start that is nowhere".into());
        }
        let [ambient, sun, towards] = &self.sun;
        if !ambient.iter().chain(sun).all(|v| (0.0..=8.0).contains(v)) || !(0.99..=1.01).contains(&towards.iter().map(|v| v * v).sum::<f32>().sqrt()) {
            return Err(format!("a day with the light {:?}", self.sun));
        }
        if self.store > 32 << 20 {
            return Err(format!("a store of {} bytes", self.store));
        }
        if self.places.is_empty() {
            return Err("a file without places".into());
        }
        let cell_of = |q: i32| (f64::from(q) / per_cell).floor() as i32;

        // Every unit by its name, the lists among them; their numbers are their places in this order.
        let mut payloads: BTreeMap<(u8, u32, u8), (Name, Option<&Vec<u8>>)> = BTreeMap::new();
        for (name, payload) in &self.units {
            name.check()?;
            if name.made() {
                return Err(format!("{name:?} is given, and the console makes it"));
            }
            if matches!(name, Name::List(..)) || payloads.insert(name.order(), (*name, Some(payload))).is_some() {
                return Err(format!("{name:?} is there twice, or is a list"));
            }
        }
        // The ground: patches are made from units that are there, or from the table of the index.
        let made: Vec<(Name, Vec<u8>)> = self.patches.par_iter().map(|&name| {
            let of = |n: Name| payloads.get(&n.order()).and_then(|p| p.1).map(|p| &p[..]);
            let from = match (name.source(), name) {
                (Some(n), _) => of(n).ok_or(format!("{name:?} is made from {n:?}, which is not in the file"))?,
                (None, Name::Ground(x, y, ..)) => &self.coarse.get(&(x, y)).ok_or(format!("{name:?} is in a cell of which the index says nothing"))?[..],
                _ => return Err(format!("{name:?} is no patch of the ground")),
            };
            Ok((name, ground::patch(name, from)?))
        }).collect::<Result<_, String>>()?;
        for (name, payload) in &made {
            if payloads.insert(name.order(), (*name, Some(payload))).is_some() {
                return Err(format!("{name:?} is there twice"));
            }
        }
        if let Some(n) = payloads.values().map(|p| p.0).find(|n| matches!(n, Name::Ground(x, y, ..) if !self.coarse.contains_key(&(*x, *y)))) {
            return Err(format!("{n:?} is in a cell of which the index says nothing"));
        }
        let mut blocks: BTreeMap<(i32, i32), Vec<&Place>> = BTreeMap::new();
        for p in &self.places {
            blocks.entry((p.square.1 >> 2, p.square.0 >> 2)).or_default().push(p);
        }
        for (y, x) in blocks.keys() {
            let name = Name::List(short(*x)?, short(*y)?);
            payloads.insert(name.order(), (name, None));
        }
        let number: HashMap<Name, u32> = payloads.values().enumerate().map(|(i, u)| (u.0, i as u32)).collect();
        let kinds: Vec<u8> = payloads.values().map(|u| u.0.kind()).collect();
        let crowds: HashMap<Name, HashMap<u32, u32>> = self.units.iter().filter(|u| matches!(u.0, Name::Cell(..))).map(|u| (u.0, things(&u.1))).collect();
        if let Some(m) = crowds.values().flat_map(|c| c.values()).find(|m| **m as usize >= self.models.len()) {
            return Err(format!("a thing of the model {m}, of which there are {}", self.models.len()));
        }

        // The lists, and what each place needs by number.
        let mut lists: Vec<Vec<u8>> = vec![];
        let mut table = vec![];
        let mut needs: Vec<((i32, i32), Vec<u32>)> = vec![];
        for (&(by, bx), places) in &mut blocks {
            places.sort_by_key(|p| (p.square.1, p.square.0));
            let bit = |p: &Place| (p.square.1 & 3) * 4 + (p.square.0 & 3);
            if places.windows(2).any(|p| p[0].square == p[1].square) {
                return Err(format!("a place twice in the block {bx} {by}"));
            }
            let own = Name::List(short(bx)?, short(by)?);
            let mut entries = vec![];
            for p in places.iter() {
                let home = Name::Cell(short(cell_of(p.square.0))?, short(cell_of(p.square.1))?);
                let of: Vec<u32> = p.needs.iter().flat_map(|n| [Some(*n), n.source()]).flatten().map(|n| number.get(&n).copied().ok_or(format!("the place {:?} needs {n:?}, which is not in the file", p.square))).collect::<Result<_, _>>()?;
                let mut units: Vec<u32> = of.into_iter().chain([number[&own]]).chain(number.get(&home).copied()).collect();
                let mut uses = vec![];
                // A console walks through this place and the one before at once: by the ids of the things, and before them the units of the ground.
                let mut sorted: Vec<&Use> = p.uses.iter().collect();
                sorted.sort_by_key(|u| u.thing);
                for u in sorted {
                    let model = crowds.get(&home).and_then(|c| c.get(&u.thing)).ok_or(format!("the place {:?} draws {:08x}, which is not in its cell", p.square, u.thing))?;
                    let name = if u.level == CARD { Name::Card(*model) } else { Name::Shape(*model, u.shape, u.level) };
                    if u.level > 6 && u.level != CARD {
                        return Err(format!("a use of the level {}", u.level));
                    }
                    let (at, payload) = number.get(&name).zip(payloads.get(&name.order()).and_then(|p| p.1)).ok_or(format!("the place {:?} draws {name:?}, which is not in the file", p.square))?;
                    let parts = if u.level == CARD { 0 } else { usize::from(payload[8]) };
                    if u.level != CARD && parts < 64 && u.mask >> parts != 0 {
                        return Err(format!("the place {:?} draws parts of {name:?} that it has not", p.square));
                    }
                    put(&mut uses, &[u.thing]);
                    // How long the mask is stands before it, so that a list can be read before its shapes are there.
                    let (level, mask, bytes) = if u.level == CARD { (CARD_LEVEL, 1, 1) } else { (u.level, u.mask, parts.div_ceil(8)) };
                    uses.extend([u.shape, level | (bytes as u8) << 4]);
                    uses.extend(&mask.to_le_bytes()[..bytes]);
                    units.push(*at);
                }
                units.sort_unstable();
                units.dedup();
                if let Some((g, u)) = units.iter().rfind(|&&u| kinds[u as usize] == 3).zip(p.uses.iter().map(|u| u.thing).min()).filter(|(g, u)| *u <= **g) {
                    return Err(format!("the place {:?} draws {u:08x}, which is not larger than the unit {g} of its ground", p.square));
                }
                let mut e = vec![];
                let count = |n: usize| u16::try_from(n).map_err(|_| format!("{n} uses or units in the place {:?}", p.square));
                for v in [short(p.square.0)? as u16, short(p.square.1)? as u16, count(p.uses.len())?, count(units.len())?] {
                    e.extend(v.to_le_bytes());
                }
                e.extend(uses);
                put(&mut e, &units);
                entries.push(e);
                needs.push((p.square, units));
            }
            let mut w = b"LIST".to_vec();
            let end = 16 + 4 * (entries.len() + 1);
            put(&mut w, &[1, entries.len() as u32, end as u32, end as u32]);
            let mut at = end;
            for e in &entries {
                at += e.len();
                put(&mut w, &[at as u32]);
            }
            w.extend(entries.concat());
            lists.push(w);
            let present = places.iter().fold(0u32, |m, p| m | 1 << bit(p));
            table.push([(short(bx)? as u16 as u32) | (short(by)? as u16 as u32) << 16, number[&own], present, 0]);
        }

        // As they lie on the disc.
        let half = self.store as usize / 2 / SECTOR * SECTOR;
        let names: Vec<Name> = payloads.values().map(|u| u.0).collect();
        let mut lists = lists.into_iter();
        let raw: Vec<(bool, Vec<u8>)> = payloads.values().map(|u| (u.0.made(), u.1.cloned().unwrap_or_else(|| lists.next().expect("one for each block")))).collect();
        let stored: Vec<Stored> = raw.into_par_iter().map(|(made, r)| if made { Stored::made(&r) } else { Stored::new(r, half) }).collect();
        let largest = stored.iter().zip(&names).max_by_key(|s| s.0.memory()).ok_or("a file without units")?;
        let memory = largest.0.memory().next_multiple_of(SECTOR);
        if memory > self.store as usize / 2 {
            return Err(format!("{:?} takes {memory} bytes to read, more than half of the store", largest.1));
        }
        let roots = roots(&names);
        let items: Vec<Item> = stored.iter().zip(&roots).map(|(s, r)| Item { sectors: sectors(s.bytes.len()), root: r.1 }).collect();
        needs.iter_mut().for_each(|n| n.1.retain(|&u| !stored[u as usize].made));
        let most = self.most / SECTOR as u64;
        let mut order = self.order.map_or_else(|| layout::lay(&items, &needs, self.side, most), |o| layout::spread(&items, &needs, self.side, o, most));
        order.retain(|&u| !stored[u as usize].made);

        // The index.
        let (place_x, place_y) = (|| self.places.iter().map(|p| p.square.0), || self.places.iter().map(|p| p.square.1));
        let ((x, across), (y, down)) = (span(place_x(), 4096, "places")?, span(place_y(), 4096, "places")?);
        let cells = || names.iter().filter_map(|n| if let Name::Cell(x, y) = n { Some((i32::from(*x), i32::from(*y))) } else { None });
        let (cell_x, cells_across) = span(cells().map(|c| c.0).chain(place_x().map(cell_of)), 256, "cells")?;
        let (cell_y, cells_down) = span(cells().map(|c| c.1).chain(place_y().map(cell_of)), 256, "cells")?;
        let mut copies: Vec<Vec<u32>> = vec![vec![]; names.len()];
        let units_at = HEAD;
        let copies_at = units_at + names.len() * 32;
        let models_at = (copies_at + order.len() * 8).next_multiple_of(16);
        let lists_at = models_at + self.models.len() * 32;
        let cells_at = lists_at + table.len() * 16;
        let coarse_at = (cells_at + (cells_across * cells_down) as usize * 4).next_multiple_of(16);
        let ((coarse_x, coarse_across), (coarse_y, coarse_down)) = if self.coarse.is_empty() { ((0, 0), (0, 0)) } else {
            (span(self.coarse.keys().map(|g| g.0.into()), 256, "cells of ground")?, span(self.coarse.keys().map(|g| g.1.into()), 256, "cells of ground")?)
        };
        let coarse = if self.coarse.is_empty() { 0 } else { 16 + (coarse_across * coarse_down) as usize * ground::COARSE };
        let index = (coarse_at + coarse).next_multiple_of(SECTOR);
        if index > INDEX {
            return Err(format!(
                "an index of {index} bytes, at most {INDEX} are possible: {} units take {}, their {} copies {}, {} models {}, {} blocks of places {}, {} cells {}, the ground {coarse}",
                names.len(), names.len() * 32, order.len(), order.len() * 8, self.models.len(), self.models.len() * 32, table.len(), table.len() * 16, cells_across * cells_down, cells_across * cells_down * 4
            ));
        }
        let mut next = sectors(index);
        for &u in &order {
            copies[u as usize].push(next);
            next = next.checked_add(items[u as usize].sectors).filter(|n| u64::from(*n) * (SECTOR as u64) < 1 << 32).ok_or("the file is larger than 4 GiB")?;
        }

        let mut w = b"SHAP".to_vec();
        put(&mut w, &[1, index as u32, self.place.to_bits(), self.cell.to_bits(), self.reach.to_bits(), x as u32, y as u32, across, down, cell_x as u32, cell_y as u32, cells_across, cells_down]);
        put(&mut w, &[self.store, memory as u32, names.len() as u32, units_at as u32, order.len() as u32, copies_at as u32, self.models.len() as u32, models_at as u32, table.len() as u32, lists_at as u32, cells_at as u32]);
        let standing = self.units.iter().filter(|u| matches!(u.0, Name::Cell(..))).map(|u| u32::from_le_bytes([u.1[12], u.1[13], u.1[14], u.1[15]])).sum();
        put(&mut w, &[standing, self.start[0].to_bits(), self.start[1].to_bits(), self.start[2].to_bits(), self.yaw.to_bits()]);
        w.extend(self.light);
        put(&mut w, &self.sun.concat().iter().map(|v| v.to_bits()).collect::<Vec<_>>());
        put(&mut w, &[if coarse > 0 { coarse_at as u32 } else { 0 }]);
        w.resize(HEAD, 0);
        let mut first = 0;
        for ((name, s), (root, c)) in names.iter().zip(&stored).zip(roots.iter().zip(&copies)) {
            // The coarsest level is worth keeping when something has to go.
            let base = root.0 == number[name];
            w.extend([name.kind(), name.level(), u8::from(s.room > 0) | u8::from(base) << 1 | u8::from(s.made) << 2, 0]);
            put(&mut w, &[name.key(), s.ram, s.room, root.0, if s.made { 0 } else { first }, c.len() as u32, s.crc]);
            first += c.len() as u32;
        }
        for (s, c) in stored.iter().zip(&copies) {
            c.iter().for_each(|&at| put(&mut w, &[at, s.bytes.len() as u32]));
        }
        w.resize(models_at, 0);
        for (i, m) in self.models.iter().enumerate() {
            let boxed = (0..3).all(|k| m.low[k] <= m.high[k] && m.low[k].is_finite() && m.high[k].is_finite());
            let solid = number.get(&Name::Solid(i as u32)).copied();
            if !boxed || m.solid != solid.is_some() {
                return Err(format!("the box of the model {i}, or its solid"));
            }
            put(&mut w, &[m.low, m.high].concat().iter().map(|v| v.to_bits()).collect::<Vec<_>>());
            w.extend(m.shapes.to_le_bytes());
            w.extend([u8::from(m.plant) | u8::from(m.wall) << 1 | u8::from(m.road) << 2 | u8::from(m.far) << 3, u8::from(m.solid)]);
            put(&mut w, &[solid.unwrap_or(NONE)]);
        }
        table.iter().for_each(|t| put(&mut w, t));
        for (y, x) in (0..cells_down as i32).flat_map(|y| (0..cells_across as i32).map(move |x| (y, x))) {
            put(&mut w, &[number.get(&Name::Cell(short(cell_x + x)?, short(cell_y + y)?)).copied().unwrap_or(NONE)]);
        }
        if coarse > 0 {
            w.resize(coarse_at, 0);
            put(&mut w, &[coarse_x as u32, coarse_y as u32, coarse_across, coarse_down]);
            for (y, x) in (0..coarse_down as i32).flat_map(|y| (0..coarse_across as i32).map(move |x| (y, x))) {
                w.extend(self.coarse.get(&(short(coarse_x + x)?, short(coarse_y + y)?)).unwrap_or(&[0; ground::COARSE]));
            }
        }
        w.resize(index, 0);
        let mut say = |b: &[u8]| out.write_all(b).map_err(|e| e.to_string());
        say(&w)?;
        for &u in &order {
            let b = &stored[u as usize].bytes;
            say(b)?;
            say(&[0; SECTOR][..b.len().next_multiple_of(SECTOR) - b.len()])?;
        }
        Ok(Written { index, bytes: u64::from(next) * SECTOR as u64, units: names.len(), copies: order.len() })
    }
}

/// Of each unit the one that stands for it when it is late, and the last of these; itself when it is that. `NONE` for what has no levels. The
/// names are in the order of the file. Of a patch of the ground it is the unit that it is made from.
fn roots(names: &[Name]) -> Vec<(u32, u32)> {
    let same = |a: usize, b: usize| names[a].kind() == names[b].kind() && names[a].key() == names[b].key();
    let mut out = vec![(NONE, 0); names.len()];
    for i in (0..names.len()).rev() {
        out[i] = match names[i] {
            Name::Shape(..) | Name::Far(..) if i + 1 < names.len() && same(i, i + 1) => (i as u32 + 1, out[i + 1].1),
            // It comes later in the same cell.
            Name::Ground(..) => names[i].source().map_or((NONE, i as u32), |from| { let at = i + names[i..].iter().position(|n| *n == from).expect("looked for before"); (at as u32, at as u32) }),
            Name::Shape(..) | Name::Far(..) => (i as u32, i as u32),
            _ => (NONE, i as u32),
        };
    }
    for i in 0..names.len() {
        if let Name::Texture(..) = names[i] {
            out[i] = if i > 0 && same(i - 1, i) { (i as u32 - 1, out[i - 1].1) } else { (i as u32, i as u32) };
        }
    }
    out
}
