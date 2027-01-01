//! The small land that the tests are made on.
#![allow(dead_code)] // no test has a use for all of it

use room::{Alpha, Collision, Image, Vertex};
use shapesfile::check::{self, Bytes, Read};
use shapesfile::file::{File, Model, Place, Use, CARD};
use shapesfile::ground::{self, Near, FAR, FAR_SIDE, NEAR, WHOLE};
use shapesfile::payload::{self, Batch, Thing, SIDE};
use shapesfile::{Name, SECTOR};
use std::collections::BTreeMap;

/// `count` corners of triangles that lie about in a box, no two alike.
pub fn corners(count: usize, seed: u32, size: f32) -> Vec<Vertex> {
    let r = |k: u32| (k.wrapping_mul(2_654_435_761).wrapping_add(seed.wrapping_mul(40_503)) >> 16 & 0xfff) as f32 / 4095.0;
    (0..count as u32)
        .map(|k| Vertex { position: [r(3 * k), r(3 * k + 1), r(3 * k + 2)].map(|v| (v - 0.5) * size), uv: [r(k + 7), r(k + 9)], color: [k as u8, seed as u8, 3 * k as u8, k as u8 & 127] })
        .collect()
}

/// The heights and colours of the ground of a cell, no two rows alike; cells beside each other have the same edge.
pub fn heights((x, y): (i16, i16)) -> Vec<f32> {
    (0..SIDE * SIDE).map(|k| { let (i, j) = ((k % SIDE) as i32 + 32 * i32::from(x), (k / SIDE) as i32 + 32 * i32::from(y)); ((i * i + 3 * j * i + 7 * j) % 401 - 200) as f32 * 8.0 }).collect()
}
pub fn colors(count: usize) -> Vec<[u8; 3]> {
    (0..count).map(|k| [(k * 5) as u8, (k * 11 + 3) as u8, 255 - (k * 3) as u8]).collect()
}
pub const TWO: [(u32, [u16; 3]); 2] = [(0, [256, 512, 129]), (1, [65535, 1, 300])];

/// The squares of each step by turns with one of `kinds` textures, but none of the last two rows with another than the first.
pub fn squares(kinds: usize) -> [Vec<u8>; 4] {
    [32, 16, 8, 4].map(|n| (0..n * n).map(|k| if k / n + 2 < n { (k * 7 / 3 % kinds) as u8 } else { 0 }).collect())
}
pub fn near(cell: (i16, i16), textures: &[(u32, [u16; 3])]) -> Result<Vec<u8>, String> {
    let s = squares(textures.len().max(1));
    ground::near(&Near { cell, textures, heights: &heights(cell), colors: &colors(SIDE * SIDE), squares: s.each_ref().map(|s| &s[..]) })
}
/// All of the ground of a cell: what lies on the disc, every patch that there can be, and what the index says of it.
pub fn land(f: &mut File, cell: (i16, i16)) {
    let (x, y) = cell;
    f.units.push((Name::Ground(x, y, NEAR, 1, false), near(cell, &TWO).unwrap()));
    f.units.push((Name::Ground(x, y, FAR, 1, true), ground::far(cell, &heights(cell), &colors(FAR_SIDE * FAR_SIDE)).unwrap()));
    f.patches.extend((0..WHOLE).flat_map(|p| [1, 2, 4, 8].map(|s| Name::Ground(x, y, p, s, false)).into_iter().chain([2, 4, 8].map(|s| Name::Ground(x, y, p, s, true)))));
    f.patches.extend([16, 32].map(|s| Name::Ground(x, y, WHOLE, s, true)));
    f.coarse.insert(cell, ground::coarse(&heights(cell), colors(9).as_slice().try_into().unwrap()).unwrap());
}

pub fn batch(count: usize, texture: u32, seed: u32) -> Batch {
    Batch { texture, unlit: seed % 2 == 1, lies: (seed % 4) as u8, hue: [(seed * 37 % 97) as u8, (seed * 11 % 95) as u8], corners: corners(count, seed, 200.0) }
}

pub fn picture(width: u32, height: u32, few: bool, seed: u32) -> Vec<u8> {
    let i = Image::from_fn(width, height, |x, y| [(x * 8 + seed) as u8, (y * 8) as u8, (x * y) as u8, 255]);
    payload::texture(&i.index_to(Alpha::Opaque, if few { 16 } else { 256 }), few).unwrap()
}

pub fn slab(triangles: usize) -> Collision {
    let t: Vec<_> = (0..triangles).map(|i| { let x = (i % 100) as f32 * 8.0; let y = (i / 100) as f32 * 8.0; [[x, y, 0.0], [x + 8.0, y, 0.0], [x, y + 8.0, 8.0]] }).collect();
    Collision::build(&t).unwrap()
}

/// The things of the first cell are numbered from here, those of the second from 100 more: larger than every unit, as those of the game are.
pub const FIRST: u32 = 1_193_000;

pub fn shape(level: u8, parts: &[usize], seed: u32) -> Vec<u8> {
    let n: usize = parts.iter().sum();
    payload::shape(f32::from(level) * 5.0, parts, &(0..n as u32).map(|b| batch(if level == 0 { 72 } else { 9 }, b % 2, seed + b)).collect::<Vec<_>>()).unwrap()
}

/// Three models: 0 has two shapes in three levels and a solid, 1 is only a card, 2 is a merged tile. Two cells beside each other, and places in four blocks.
pub fn small() -> File {
    let mut units = vec![];
    for (s, parts) in [(0u8, &[2usize, 1, 3][..]), (1, &[1; 9][..])] {
        units.extend((0..3).map(|l| (Name::Shape(0, s, l), shape(l, parts, u32::from(s) * 100 + u32::from(l) * 10))));
    }
    units.push((Name::Shape(2, 0, 1), shape(1, &[1, 1], 900)));
    units.push((Name::Shape(2, 0, 2), shape(2, &[1, 1], 950)));
    let tree = Image::from_fn(32, 64, |x, y| [40, (y * 3) as u8, 20, if x > 8 { 255 } else { 0 }]).index_to(Alpha::Cutout, 16);
    units.push((Name::Card(1), payload::card(&tree, 60.0, 300.0).unwrap()));
    for t in 0..2 {
        units.extend((0..4u8).map(|s| (Name::Texture(t, s), picture(16 << s, 16 << s, t == 1, t * 50))));
    }
    for (x, y) in [(-1i16, 0i16), (0, 0)] {
        let own = FIRST + u32::from(x == 0) * 100;
        let thing = |id, model, at: f32| Thing { id, model, at: [f32::from(x) * 4096.0 + at, at, 10.5], scale: 1.25, turn: [0.0, 0.0, 0.6, 0.8] };
        let heights: Vec<f32> = (0..SIDE * SIDE).map(|i| ((i % SIDE) as f32 - 9.0) * 16.0 + (i / SIDE) as f32 * 8.0).collect();
        // The tile stands in no cell: it is in both.
        units.push((Name::Cell(x, y), payload::cell((x, y), &[thing(own + 1, 0, 900.0), thing(own + 2, 1, 2000.0), thing(0xfe00_0001, 2, 0.0)], if x == 0 { Some(&heights) } else { None }).unwrap()));
    }
    units.push((Name::Solid(0), payload::solid(&slab(40)).unwrap()));
    let place = |x: i32, y: i32| {
        let far = FIRST + u32::from(x >= 0) * 100;
        let g = if x < 0 { -1i16 } else { 0 };
        let level = (x.rem_euclid(3)) as u8;
        Place {
            square: (x, y),
            uses: vec![
                Use { thing: far + 2, shape: 0, level: CARD, mask: 0 },
                Use { thing: far + 1, shape: 0, level, mask: 0b101 },
                Use { thing: far + 1, shape: 1, level, mask: 0b1_0100_0001 },
                Use { thing: 0xfe00_0001, shape: 0, level: 1 + (y & 1) as u8, mask: 0b10 },
            ],
            needs: vec![Name::Texture(0, 2), Name::Texture(1, (x & 3) as u8), Name::Ground(g, 0, (y / 2 * 4 + x.rem_euclid(8) / 2) as u8, 1 << (2 * (x & 1)), false), Name::Ground(g, 0, 16, 32, true), Name::Solid(0)],
        }
    };
    let model = |low: f32, high: f32| Model { low: [low; 3], high: [high; 3], shapes: 1, ..Default::default() };
    let mut f = File {
        place: 512.0,
        cell: 4096.0,
        reach: 1536.0,
        store: 1 << 20,
        start: [100.0, 200.0, 30.0],
        yaw: 1.5,
        light: [1, 2, 3, 4, 5, 6, 7, 0],
        sun: [[0.25, 0.5, 0.75], [1.5, 1.25, 1.0], [0.6, 0.0, -0.8]],
        models: vec![Model { shapes: 2, solid: true, wall: true, ..model(-100.0, 100.0) }, Model { shapes: 0, plant: true, ..model(-60.0, 60.0) }, Model { far: true, ..model(-2048.0, 2048.0) }],
        units,
        patches: vec![],
        coarse: BTreeMap::new(),
        places: [(-3, 1), (-2, 1), (-1, 1), (0, 1), (1, 1), (5, 6), (4, 1), (0, 0), (-1, 5)].map(|(x, y)| place(x, y)).to_vec(),
        side: 4,
        most: u64::MAX,
        order: None,
    };
    land(&mut f, (-1, 0));
    land(&mut f, (0, 0));
    f
}

pub fn written(f: &File) -> Result<Bytes, String> {
    let mut w = vec![];
    let say = f.write(&mut w)?;
    assert_eq!((say.bytes as usize, say.index % SECTOR), (w.len(), 0));
    Ok(Bytes::of(&w))
}

/// Written, and taken by the reader.
pub fn taken(f: &File) -> Bytes {
    let b = written(f).unwrap();
    check::whole(&b).unwrap();
    b
}

pub fn refused(f: &File) -> String {
    match written(f) {
        Ok(_) => panic!("the writer wrote it"),
        Err(e) => e,
    }
}

/// A land of nothing but these places, with cells of 16 places.
pub fn empty(squares: &[(i32, i32)]) -> File {
    let mut f = small();
    f.cell = 512.0 * 16.0;
    f.units.clear();
    f.patches.clear();
    f.coarse.clear();
    f.models.clear();
    f.places = squares.iter().map(|q| Place { square: *q, ..Default::default() }).collect();
    f
}

/// The file with other bytes in a unit that is not packed, in all its copies, and with its new checksum.
pub fn changed(file: &Bytes, unit: u32, change: &dyn Fn(&mut [u8])) -> Bytes {
    let r = Read::new(file).unwrap();
    let u = r.units[unit as usize];
    assert!(!u.packed);
    let mut c = Bytes::of(file.as_ref());
    for copy in 0..u.copies {
        let from = r.copies[(u.first + copy) as usize].0 as usize * SECTOR;
        let p = &mut c.as_mut()[from..from + u.ram as usize];
        change(p);
        let crc = shapesfile::crc32(p);
        c.as_mut()[r.word(68) as usize + 32 * unit as usize + 28..][..4].copy_from_slice(&crc.to_le_bytes());
    }
    c
}
