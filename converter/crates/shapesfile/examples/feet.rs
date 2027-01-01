//! Whether one stands on what one sees: feet <game> <folder with the disc's files> [how many of the worst to list, 20]
//! At each place of the walking maps the highest surface less than 60 over the map, once of what is solid (`LAND00.DAT`, the piece of its square) and once
//! of what is drawn (`TERRAIN.DAT`, the list of its place; then the lists of the places around it, from which others are seen there). As law 10.8 has it, which
//! was measured on the land in pieces, where both come from one file.

use outdoors::game::{World, CELL};
use outdoors::pieces::{self, Pieces};
use rayon::prelude::*;
use shapesfile::check::{Bytes, Entry, Read};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

type Tri = [[f32; 3]; 3];
/// The triangles of a unit in its groups, each with the picture that it shows.
type Unit = Arc<(Vec<(usize, usize)>, Vec<(u32, Tri)>)>;

/// How far over the walking map a surface may be to be the one that somebody stands on.
const HEAD: f32 = 60.0;
/// The thing that is the ground.
const GROUND: u32 = u32::MAX;

fn word(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}

fn real(p: &[u8], at: usize) -> f32 {
    f32::from_bits(word(p, at))
}

/// The height of a triangle over a point, if it is over it, not steeper than `least` allows, and no higher than `most`.
fn over(t: &Tri, p: [f32; 2], least: f32, most: f32) -> Option<f32> {
    if (0..2).any(|k| t.iter().all(|c| c[k] < p[k]) || t.iter().all(|c| c[k] > p[k])) { return None }
    let side = |i: usize| { let (a, b) = (t[i], t[(i + 1) % 3]); (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) };
    let s = [side(0), side(1), side(2)];
    if !(s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)) { return None }
    let n = room::collision::normal(t).filter(|n| n[2].abs() > least)?;
    Some(t[0][2] - (n[0] * (p[0] - t[0][0]) + n[1] * (p[1] - t[0][1])) / n[2]).filter(|z| *z <= most)
}

struct Of<'a> {
    r: Read<'a>,
    units: Mutex<HashMap<u32, Unit>>,
    whole: Mutex<HashMap<u32, bool>>,
    cells: HashMap<(i32, i32), Bytes>,
}

impl Of<'_> {
    fn unit(&self, at: u32) -> Unit {
        if let Some(u) = self.units.lock().unwrap().get(&at) { return u.clone() }
        let p = self.r.payload(at, 0).expect("a sound file");
        let (mut starts, mut all) = (vec![0], vec![]);
        for (texture, _, corners) in self.r.batches(&p) {
            all.extend(corners.chunks_exact(3).map(|c| (texture, [c[0].position, c[1].position, c[2].position])));
            starts.push(all.len());
        }
        let b = p.as_ref();
        let groups = if b.starts_with(b"SHPL") { (0..word(b, 8) as usize).map(|g| { let (f, n) = (word(b, 32 + 32 * g) as usize, word(b, 36 + 32 * g) as usize); (starts[f], starts[f + n]) }).collect() } else { vec![(0, all.len())] };
        let u: Unit = Arc::new((groups, all));
        self.units.lock().unwrap().insert(at, u.clone());
        u
    }

    /// Whether the picture of a list has no holes and lets nothing through.
    fn whole(&self, at: u32) -> bool {
        if let Some(w) = self.whole.lock().unwrap().get(&at) { return *w }
        let w = self.r.payload(at, 0).expect("a sound file").as_ref()[13] == 0;
        self.whole.lock().unwrap().insert(at, w);
        w
    }

    /// Everything that a place draws near `p`, whole or not, with the thing it belongs to.
    fn drawn(&self, e: &Entry, low: [f32; 2], high: [f32; 2], each: &mut dyn FnMut(u32, bool, Tri)) {
        let kind = |u: u32| self.r.units[u as usize];
        let holes: HashMap<u32, bool> = e.units.iter().filter(|&&u| kind(u).kind == 2).map(|&u| (kind(u).key, self.whole(u))).collect();
        let near = |t: &Tri| (0..2).all(|k| t.iter().any(|c| c[k] <= high[k]) && t.iter().any(|c| c[k] >= low[k]));
        for &u in e.units.iter().filter(|&&u| kind(u).kind == 3 && kind(u).made) {
            self.unit(u).1.iter().filter(|t| near(&t.1)).for_each(|t| each(GROUND, true, t.1));
        }
        let side = (CELL / pieces::shared::PLACE) as i32;
        let cell = self.cells[&(e.square.0.div_euclid(side), e.square.1.div_euclid(side))].as_ref();
        let things: HashMap<u32, usize> = (0..word(cell, 12) as usize).map(|i| (word(cell, 24 + 32 * i), 24 + 32 * i)).collect();
        for (id, shape, level, mask) in e.drawn().expect("a sound file").into_iter().filter(|u| u.2 != 15) {
            let t = things[&id];
            let (model, at, scale) = (word(cell, t + 4), [0, 1, 2].map(|k| real(cell, t + 8 + 4 * k)), real(cell, t + 20));
            let q = [0, 1, 2, 3].map(|k| f32::from(i16::from_le_bytes([cell[t + 24 + 2 * k], cell[t + 25 + 2 * k]])) / 32767.0);
            let unit = self.unit(self.r.find(0, model << 8 | u32::from(shape), level).expect("a shape"));
            for (_, &(from, to)) in unit.0.iter().enumerate().filter(|(g, _)| mask >> g & 1 == 1) {
                for (texture, c) in &unit.1[from..to] {
                    let t = c.map(|p| turned(q, p, scale, at));
                    if near(&t) { each(id, holes.get(texture).copied().unwrap_or(true), t) }
                }
            }
        }
    }
}

/// A corner of a model where its thing stands.
fn turned([x, y, z, w]: [f32; 4], p: [f32; 3], scale: f32, at: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross([x, y, z], p);
    let t = cross([x, y, z], std::array::from_fn(|i| t[i] + w * p[i]));
    std::array::from_fn(|i| (p[i] + 2.0 * t[i]) * scale + at[i])
}

/// The highest surface over each point: of `solid`, then of what is drawn, and whose that is. What has holes, such as a road, whose edges do, counts where
/// it carries somebody; elsewhere it may be a leaf.
fn tops(points: &[[f32; 3]], solid: &[Tri], drawn: &[(u32, bool, Tri)]) -> Vec<Option<(f32, f32, u32)>> {
    points.iter().map(|p| {
        let (q, most) = ([p[0], p[1]], p[2] + HEAD);
        let s = solid.iter().filter_map(|t| over(t, q, 0.2, most)).reduce(f32::max)?;
        let mut top = drawn.iter().filter(|d| d.1).filter_map(|d| Some((over(&d.2, q, 0.2, most)?, d.0))).reduce(|a, b| if b.0 > a.0 { b } else { a });
        for d in drawn.iter().filter(|d| !d.1) {
            let Some(z) = over(&d.2, q, 0.7, most) else { continue };
            if top.is_none_or(|t| z > t.0 && (z - s).abs() < (t.0 - s).abs()) { top = Some((z, d.0)) }
        }
        top.map(|t| (s, t.0, t.1))
    }).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [game, disc] = [0, 1].map(|i| a.get(i).map(std::path::PathBuf::from));
    let (game, disc) = game.zip(disc).ok_or("feet <game> <folder with the disc's files> [how many of the worst]")?;
    let list: usize = a.get(2).map_or(Ok(20), |n| n.parse())?;
    let place = pieces::shared::PLACE;
    let file = Bytes::read(&disc.join("TERRAIN.DAT"))?;
    let r = Read::new(&file)?;
    let mut entries = HashMap::new();
    for i in (0..r.units.len()).filter(|&i| r.units[i].kind == 6) {
        entries.extend(Read::entries(&r.payload(i as u32, 0)?).into_iter().map(|e| (e.square, e)));
    }
    let side = (CELL / place) as i32;
    let homes: std::collections::BTreeSet<(i32, i32)> = entries.keys().map(|e| (e.0.div_euclid(side), e.1.div_euclid(side))).collect();
    let mut cells = HashMap::new();
    for h in &homes {
        let at = r.word(r.word(96) as usize + 4 * ((h.1 - r.word(44) as i32) * r.word(48) as i32 + h.0 - r.word(40) as i32) as usize);
        cells.insert(*h, r.payload(at, 0)?);
    }
    let o = Of { r, units: Mutex::default(), whole: Mutex::default(), cells };
    let end = |f: fn(i32, i32) -> i32, k: usize| homes.iter().map(|h| [h.0, h.1][k]).reduce(f).expect("a place");
    let game = gamedata::Game::open(&game)?;
    let places = game.places()?;
    let world = World::read(&places, "WastelandNV", (end(i32::min, 0), end(i32::min, 1)), (end(i32::max, 0), end(i32::max, 1)))?;
    let floor = places.floors(&[world.cells.values().map(|c| c.id).collect()]).remove(0);
    let mut of: BTreeMap<(i32, i32), Vec<[f32; 3]>> = BTreeMap::new();
    for p in pieces::on_map(&floor.points, floor.triangles.iter().map(|t| t.corners)) {
        let q = ((p[0] / place).floor() as i32, (p[1] / place).floor() as i32);
        if entries.contains_key(&q) { of.entry(q).or_default().push(p) }
    }
    let land = Pieces::read(&disc.join("LAND00.DAT"))?;
    let names: HashMap<u32, &str> = world.cells.values().flat_map(|c| &c.items).map(|i| (i.id, world.models[i.model].as_str())).collect();
    for (name, around) in [("drawn by its own place", 0), ("drawn by the eight places around it", 1)] {
        let mut all: Vec<(f32, [f32; 3], u32)> = of.par_iter().flat_map_iter(|(&(x, y), points)| {
            let (low, high) = ([x, y].map(|v| v as f32 * place), [x + 1, y + 1].map(|v| v as f32 * place));
            let solid: Vec<Tri> = land.at(low[0] + 1.0, low[1] + 1.0).map(|p| p.0.collision.triangles.iter().filter(|t| (0..2).all(|k| t.iter().any(|c| c[k] <= high[k]) && t.iter().any(|c| c[k] >= low[k]))).copied().collect()).unwrap_or_default();
            let from = (-around..=around).flat_map(|j| (-around..=around).map(move |i| (i, j))).filter(|d| (around == 0) == (*d == (0, 0)));
            from.filter_map(|(i, j)| entries.get(&(x + i, y + j))).flat_map(|e| {
                let mut drawn = vec![];
                o.drawn(e, low, high, &mut |id, whole, t| drawn.push((id, whole, t)));
                tops(points, &solid, &drawn).into_iter().zip(points).filter_map(|(t, p)| t.map(|(s, d, id)| (d - s, *p, id))).collect::<Vec<_>>()
            }).collect::<Vec<_>>()
        }).collect();
        all.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        let at = |part: f32| all.get((all.len().saturating_sub(1) as f32 * part) as usize).map_or(0.0, |d| d.0.abs());
        let more = |v: f32| (all.iter().filter(|d| d.0 > v).count(), all.iter().filter(|d| d.0 < -v).count());
        println!("{name}: {} places, half within {:.1}, 95 of 100 {:.1}, 99 {:.1}, 999 of 1,000 {:.1}", all.len(), at(0.5), at(0.95), at(0.99), at(0.999));
        for v in [8.0, 20.0, 40.0] { let (up, down) = more(v); println!("  more than {v}: {up} where the drawn is above the feet, {down} where it is below") }
        let mut by: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for d in &all { let b = by.entry(if d.2 == GROUND { "the ground" } else { names.get(&d.2).copied().unwrap_or("merged, or not in the world") }).or_default(); b.0 += 1; b.1 += usize::from(d.0.abs() > 8.0) }
        let mut by: Vec<_> = by.into_iter().filter(|b| b.1.1 > 0).collect();
        by.sort_by_key(|b| std::cmp::Reverse(b.1.1));
        println!("  what is drawn there, places, more than 8 off:");
        by.iter().take(12).for_each(|(n, (a, b))| println!("    {a:6} {b:5}  {n}"));
        if around == 0 { all.iter().rev().take(list).for_each(|(d, p, id)| println!("    {d:6.1} at {:.0} {:.0} {:.0}  {id:08x} {}", p[0], p[1], p[2], names.get(id).copied().unwrap_or("-"))) }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(low: f32, high: f32, z: f32) -> [Tri; 2] {
        [[[low, 0.0, z], [high, 0.0, z], [high, 100.0, z]], [[low, 0.0, z], [high, 100.0, z], [low, 100.0, z]]]
    }

    #[test]
    fn what_is_drawn_is_told_from_what_carries() {
        let solid = flat(0.0, 200.0, 0.0);
        let drawn: Vec<(u32, bool, Tri)> = [(1, true, flat(0.0, 100.0, 5.0)), (2, true, flat(100.0, 200.0, -30.0)), (3, false, flat(0.0, 200.0, 40.0)), (4, false, flat(150.0, 200.0, 1.0)), (5, true, flat(0.0, 200.0, 90.0))].into_iter().flat_map(|(i, w, t)| t.map(|t| (i, w, t))).collect();
        let found = tops(&[[50.0, 30.0, 10.0], [120.0, 30.0, 10.0], [170.0, 30.0, 10.0], [500.0, 30.0, 10.0]], &solid, &drawn);
        assert_eq!(found, [Some((0.0, 5.0, 1)), Some((0.0, -30.0, 2)), Some((0.0, 1.0, 4)), None]);
    }

    #[test]
    fn a_wall_carries_nobody_and_a_slope_does() {
        let wall = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 1.0, 50.0]];
        assert_eq!(over(&wall, [80.0, 0.5], 0.2, 60.0), None);
        let slope = [[0.0, 0.0, 0.0], [100.0, 0.0, 50.0], [100.0, 100.0, 50.0]];
        assert!((over(&slope, [50.0, 10.0], 0.2, 60.0).unwrap() - 25.0).abs() < 0.01);
        assert_eq!(over(&slope, [50.0, 10.0], 0.2, 20.0), None);
        let other_way_round = [slope[0], slope[2], slope[1]];
        assert_eq!(over(&other_way_round, [50.0, 10.0], 0.2, 60.0), over(&slope, [50.0, 10.0], 0.2, 60.0));
    }

    #[test]
    fn a_thing_is_turned_and_then_moved() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let p = turned([0.0, 0.0, half, half], [10.0, 0.0, 1.0], 2.0, [100.0, 200.0, 300.0]);
        assert!([100.0, 220.0, 302.0].iter().zip(p).all(|(a, b)| (a - b).abs() < 0.001), "{p:?}");
    }
}
