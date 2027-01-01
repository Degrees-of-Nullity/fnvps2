//! One place outdoors as a room file, to see what the design would look like: ground whose detail
//! follows the distance, objects reduced the same way, and the game's distant meshes behind them.

use crate::cost::{is_plant, meshes};
use crate::game::{grid_of, Grid, World, CELL};
use crate::land::{error, weights, PATCH};
use crate::view::{seen, FOCAL, TURNS};
use convert::{model, texture};
use gamedata::{turn, Day, Game, Transform, SIDE};
use rayon::prelude::*;
use room::preview;
use room::{Alpha, Collision, Image, Indexed, Mesh, Point, Room};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct Options {
    /// Triangles sent in the heaviest of 8 ways to look.
    pub budget: u32,
    /// Objects, the game's distant meshes and ground end at these distances, in cells.
    pub objects: f32,
    pub blocks: f32,
    pub ground: f32,
    pub texture_side: u32,
    /// Graphics memory for all textures.
    pub texture_bytes: usize,
    /// The cells with solid ground; none given: the one in the middle and those beside it.
    pub solid: Vec<Grid>,
    pub day: Day,
}

/// Objects and plants that look smaller than this, in pixels, are cards; nothing below `LEAST` is drawn.
pub const CARD: f32 = 48.0;
pub const PLANT: f32 = 64.0;
pub const LEAST: f32 = 12.0;
/// How far the ground may be wrong, in pixels, and in units near by.
const GROUND_ERROR: f32 = 6.0;
const GROUND_STEP: f32 = 8.0;
impl Default for Options {
    fn default() -> Options {
        Options { budget: 12_000, objects: 2.0, blocks: 8.0, ground: 10.0, texture_side: 128, texture_bytes: 2_700_000, solid: vec![], day: Day::default() }
    }
}

/// About so much light falls on what stands upright by day, for what shines in parts (`Model::amid`).
pub const AMID: f32 = 0.6;

/// Up to here the ground shows its own textures, further away the game's distant pictures. In cells.
const OWN_GROUND: f32 = 1.0;

/// The light on what faces `n`, as it goes onto corners.
pub fn light(day: &Day, n: [f32; 3]) -> [f32; 3] {
    day.grade.light(day.light(n))
}

/// The same with the light that it has of its own.
pub fn lit(day: &Day, own: &model::Own, n: [f32; 3]) -> [f32; 3] {
    day.grade.light(own.light(day.light(n)))
}

pub struct Shown {
    pub image: Image,
    pub alpha: Alpha,
    pub mean: [f32; 3],
    /// Orders pictures the same way in every run, whichever thread asks first.
    pub name: String,
}

/// Pictures by file and use, numbered in the order they are first asked for.
#[derive(Default)]
pub struct Pictures {
    all: Mutex<(HashMap<(String, Alpha), Option<usize>>, Vec<Arc<Shown>>)>,
    /// What is done to the colours of those that are read.
    colors: Option<[[f32; 3]; 3]>,
}

impl Pictures {
    pub fn new(day: &Day) -> Pictures {
        Pictures { colors: Some(day.grade.texture()), ..Default::default() }
    }
    pub fn get(&self, game: &Game, file: &str, alpha: Alpha, side: u32) -> Option<usize> {
        let key = (file.to_string(), alpha);
        if let Some(k) = self.all.lock().unwrap().0.get(&key) {
            return *k;
        }
        let mut read = texture::read(game, file, side, alpha != Alpha::Opaque).ok();
        read.iter_mut().zip(&self.colors).for_each(|(i, c)| i.mix(c));
        self.keep(key, read)
    }
    /// The number of one that was asked for before.
    pub fn known(&self, file: &str, alpha: Alpha) -> Option<usize> {
        self.all.lock().unwrap().0.get(&(file.to_string(), alpha)).copied().flatten()
    }
    /// One that was made here, not read, in its last colours.
    pub fn add(&self, name: &str, image: Image, alpha: Alpha) -> usize {
        self.keep((name.to_string(), alpha), Some(image)).unwrap()
    }
    /// The same, made only when it is first asked for.
    pub fn made(&self, name: &str, alpha: Alpha, make: impl FnOnce() -> Option<Image>) -> Option<usize> {
        let key = (name.to_string(), alpha);
        if let Some(k) = self.all.lock().unwrap().0.get(&key) {
            return *k;
        }
        self.keep(key, make())
    }
    fn keep(&self, key: (String, Alpha), image: Option<Image>) -> Option<usize> {
        let mut s = self.all.lock().unwrap();
        if let Some(k) = s.0.get(&key) {
            return *k; // another thread was faster
        }
        let n = image.map(|image| {
            s.1.push(Arc::new(Shown { mean: mean(&image), image, alpha: key.1, name: format!("{} {}", key.0, key.1 as u32) }));
            s.1.len() - 1
        });
        s.0.insert(key, n);
        n
    }
    pub fn at(&self, n: usize) -> Arc<Shown> {
        self.all.lock().unwrap().1[n].clone()
    }
    pub fn count_all(&self) -> usize {
        self.count()
    }
    fn count(&self) -> usize {
        self.all.lock().unwrap().1.len()
    }
}

fn mean(i: &Image) -> [f32; 3] {
    let n = i.rgba.len().max(1) as f32 * 255.0;
    std::array::from_fn(|c| i.rgba.iter().map(|p| f32::from(p[c])).sum::<f32>() / n)
}

/// Where one may stand: a rectangle, or a point.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    pub low: [f32; 2],
    pub high: [f32; 2],
}

impl Spot {
    pub fn point(p: [f32; 3]) -> Spot {
        Spot { low: [p[0], p[1]], high: [p[0], p[1]] }
    }
    pub fn middle(&self) -> [f32; 2] {
        std::array::from_fn(|i| (self.low[i] + self.high[i]) / 2.0)
    }
    /// How far a rectangle is away.
    pub fn gap(&self, low: [f32; 2], high: [f32; 2]) -> f32 {
        let g = |i: usize| (low[i] - self.high[i]).max(self.low[i] - high[i]).max(0.0);
        g(0).hypot(g(1))
    }
}

/// How a converted place came out.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub notes: Vec<String>,
    /// How far surfaces are wrong on the screen, in pixels.
    pub pixels: f32,
    /// Most triangles and batches sent when looking 16 ways.
    pub sent: (u32, usize),
    pub textures: usize,
}

pub fn build(game: &Game, world: &World, (x, y): (f32, f32), yaw: f32, o: &Options) -> Result<(Room, Outcome), Box<dyn Error>> {
    let mut notes = vec![];
    let ground_there = world.ground(x, y).ok_or("no ground there")?;
    // The nearest place that one can walk on.
    let flat = |p: &[f32; 3]| (p[0] - x).hypot(p[1] - y);
    let floors = world.cells.get(&grid_of(x, y)).map_or(&[][..], |c| &c.floors);
    let feet = floors.iter().copied().min_by(|a, b| flat(a).total_cmp(&flat(b))).unwrap_or([x, y, ground_there]);
    let [x, y, _] = feet;
    let pictures = Pictures::new(&o.day);
    let spot = Spot::point(feet);
    let ground = ground(game, world, &spot, o, GROUND_ERROR, &pictures);
    let count = |m: &[Mesh]| m.iter().map(|m| m.triangles.len()).sum::<usize>();
    notes.push(format!("ground: {} triangles, {} pictures", count(&ground), pictures.count()));

    // Everything that may be drawn, in the world's frame, with how far away it is.
    let mut parts: Vec<(Mesh, f32)> = vec![];
    let mut solid: Vec<[[f32; 3]; 3]> = vec![];
    let mut models: HashMap<usize, Option<model::Model>> = HashMap::new();
    let mut portraits: HashMap<usize, usize> = HashMap::new();
    let mut cards: Vec<Mesh> = vec![];
    for (g, cell) in &world.cells {
        for (i, item) in cell.items.iter().enumerate() {
            let path = &world.models[item.model];
            if let Some((size, file)) = world.trees.get(path) {
                let far = distance(item.at.translation, feet);
                let Some(t) = (far < o.objects * CELL).then(|| pictures.get(game, file, Alpha::Cutout, 64)).flatten() else { continue };
                parts.push((crossed(&item.at.translation, size.map(|s| s * item.at.scale), t, &o.day), far));
                continue;
            }
            let near = (g.0 as f32 * CELL - x).max(x - (g.0 + 1) as f32 * CELL).max((g.1 as f32 * CELL - y).max(y - (g.1 + 1) as f32 * CELL)).max(0.0);
            if near > o.objects * CELL {
                continue;
            }
            let m = models.entry(item.model).or_insert_with(|| game.model(path).ok().map(|m| model::read(&m).lit(world.lit[item.model]).amid(AMID)));
            let Some(m) = m else { continue };
            let mut stops = || solid.extend(m.collision.iter().map(|t| t.map(|p| item.at.place(p))));
            // However small it looks from the middle: who comes out of a door stands beside it.
            let door = cell.doors.iter().any(|d| d.item == Some(i));
            if door {
                stops();
            }
            let all = || m.parts.iter().flat_map(|p| &p.positions);
            if all().next().is_some() {
                let low: [f32; 3] = std::array::from_fn(|i| all().map(|p| p[i]).fold(f32::MAX, f32::min));
                let high: [f32; 3] = std::array::from_fn(|i| all().map(|p| p[i]).fold(f32::MIN, f32::max));
                let middle = item.at.place(std::array::from_fn(|i| (low[i] + high[i]) / 2.0));
                let size = distance(low, high) * item.at.scale * FOCAL / distance(middle, feet).max(1.0);
                if size < LEAST {
                    continue;
                }
                if size < if is_plant(path) { PLANT } else { CARD } {
                    let texture = *portraits.entry(item.model).or_insert_with(|| {
                        add_portrait(&pictures, path, portrait(game, m, low, high, &o.day))
                    });
                    let card = card(&item.at, low, high, texture, &o.day);
                    cards.push(card);
                    continue;
                }
            }
            for p in &m.parts {
                let Some(texture) = pictures.get(game, &p.texture, p.alpha, o.texture_side) else { continue };
                let one = model::Model { parts: vec![p.clone()], ..Default::default() };
                for (_, mut mesh) in meshes(&one) {
                    mesh.texture = texture;
                    for q in &mut mesh.points {
                        let lit = lit(&o.day, &p.own, turn(&item.at.rotation, q.normal));
                        *q = Point { position: item.at.place(q.position), normal: [0.0; 3], uv: q.uv, color: std::array::from_fn(|i| q.color[i] * lit[i]) };
                    }
                    for piece in mesh.weld().pieces() {
                        let far = piece.points.iter().map(|q| distance(q.position, feet)).fold(f32::MAX, f32::min);
                        if far < o.objects * CELL {
                            parts.push((piece, far));
                        }
                    }
                }
            }
            if !door && (near == 0.0 || distance(item.at.translation, feet) < CELL) {
                stops();
            }
        }
    }
    let near = parts.len();
    blocks(game, world, &spot, o, &pictures, &mut parts);
    notes.push(format!("{near} pieces of objects with {} triangles, {} pieces of distant meshes", parts[..near].iter().map(|p| p.0.triangles.len()).sum::<usize>(), parts.len() - near));

    // The error on the screen at which all fits.
    let reduce = |pixels: f32| -> Vec<Mesh> {
        parts
            .par_iter()
            .map(|(m, far)| {
                let allowed = pixels * far.max(150.0) / FOCAL;
                let mut size: [f32; 3] = std::array::from_fn(|i| m.points.iter().map(|p| p.position[i]).fold(f32::MIN, f32::max) - m.points.iter().map(|p| p.position[i]).fold(f32::MAX, f32::min));
                size.sort_by(f32::total_cmp);
                if size[2] < allowed * 4.0 { Mesh { texture: m.texture, ..Default::default() } } else { m.simplify_piece(allowed, &[]) }
            })
            .collect()
    };
    notes.push(format!("{} cards with {} pictures", cards.len(), portraits.len()));
    // How much each way to look sends of some meshes, given where they are.
    let views = |m: &Mesh| -> [bool; TURNS] {
        let bound = |i: usize, f: fn(f32, f32) -> f32| m.points.iter().map(|p| p.position[i]).reduce(f).unwrap_or(0.0);
        let (lx, hx, ly, hy) = (bound(0, f32::min), bound(0, f32::max), bound(1, f32::min), bound(1, f32::max));
        seen((lx + hx) / 2.0 - x, (ly + hy) / 2.0 - y, (hx - lx).hypot(hy - ly) / 2.0)
    };
    let heaviest = |n: &[(u32, [bool; TURNS])]| (0..TURNS).map(|t| n.iter().filter(|n| n.1[t]).map(|n| n.0).sum::<u32>()).max().unwrap_or(0);
    let single: Vec<(u32, [bool; TURNS])> = ground.iter().flat_map(|m| m.triangles.iter().map(|t| {
        let p = m.points[t[0] as usize].position;
        (1, seen(p[0] - x, p[1] - y, 300.0))
    })).chain(cards.iter().map(|c| (4, views(c)))).collect();
    let left = o.budget.saturating_sub(heaviest(&single));
    let turns: Vec<[bool; TURNS]> = parts.par_iter().map(|p| views(&p.0)).collect();
    let sent = |m: &[Mesh]| heaviest(&m.iter().zip(&turns).map(|(m, t)| (m.triangles.len() as u32, *t)).collect::<Vec<_>>());
    let mut pixels = 2.0;
    let mut objects = reduce(pixels);
    while sent(&objects) > left && pixels < 60.0 {
        pixels *= 1.25;
        objects = reduce(pixels);
    }
    notes.push(format!("objects: {} triangles, wrong by up to {pixels:.1} pixels of 640", count(&objects)));

    let mut all = ground;
    all.extend(cards);
    all.extend(sky(game, feet, &o.day, &pictures));
    all.extend(objects.into_iter().filter(|m| !m.triangles.is_empty()));
    let used: Vec<usize> = all.iter().map(|m| m.texture).collect::<BTreeSet<_>>().into_iter().collect();
    for m in &mut all {
        m.texture = used.binary_search(&m.texture).unwrap_or(0);
    }
    let mut images: Vec<Image> = used.iter().map(|&u| pictures.at(u).image.clone()).collect();
    let full: usize = images.iter().map(texture::cost).sum();
    if !texture::squeeze(&mut images, o.texture_bytes) {
        notes.push("the textures do not fit".into());
    }
    notes.push(format!("{} textures, {} KiB on the GS, {} before shrinking", images.len(), images.iter().map(texture::cost).sum::<usize>() / 1024, full / 1024));
    let texture_bytes = images.iter().map(texture::cost).sum::<usize>();
    let indexed: Vec<Indexed> = images.par_iter().zip(&used).map(|(i, &u)| i.index(pictures.at(u).alpha)).collect();

    let here = grid_of(x, y);
    let beside = || (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (here.0 + dx, here.1 + dy))).collect();
    for g in if o.solid.is_empty() { beside() } else { o.solid.clone() } {
        let Some(h) = world.cells.get(&g).and_then(|c| c.land.as_ref()?.heights.as_ref()) else { continue };
        let at = |i: usize, j: usize| [g.0 as f32 * CELL + i as f32 * 128.0, g.1 as f32 * CELL + j as f32 * 128.0, h[j * SIDE + i]];
        for (i, j) in (0..SIDE - 1).step_by(2).flat_map(|j| (0..SIDE - 1).step_by(2).map(move |i| (i, j))) {
            solid.push([at(i, j), at(i + 2, j), at(i + 2, j + 2)]);
            solid.push([at(i, j), at(i + 2, j + 2), at(i, j + 2)]);
        }
    }
    solid.sort_by_key(|t| distance(t[0], feet) as u32);
    notes.push(format!("{} collision triangles", solid.len()));
    solid.truncate(60_000);
    let mut room = Room::build(feet, yaw, indexed, &all, Collision::build(&solid)?);
    room.background = background(&o.day);
    // Whole batches are sent, so more than what ends up on the screen.
    let mut sent: Vec<(u32, usize)> = (0..16)
        .map(|t| {
            let (sin, cos) = (t as f32 * std::f32::consts::FRAC_PI_8).sin_cos();
            let v: Vec<u32> = room
                .batches
                .iter()
                .filter(|b| {
                    let d: [f32; 2] = std::array::from_fn(|i| (b.min[i] + b.max[i]) / 2.0 - feet[i]);
                    seen(d[0] * cos + d[1] * sin, d[1] * cos - d[0] * sin, (b.max[0] - b.min[0]).hypot(b.max[1] - b.min[1]) / 2.0)[0]
                })
                .map(|b| b.count / 3)
                .collect();
            (v.iter().sum(), v.len())
        })
        .collect();
    sent.sort_unstable();
    notes.push(format!("sent when looking 16 ways: median {} triangles, most {} in {} batches", sent[8].0, sent[15].0, sent[15].1));
    Ok((room, Outcome { notes, pixels, sent: sent[15], textures: texture_bytes }))
}

/// A model seen from the south and, below or beside that, from the east, lit, on a clear ground: 64 x 64 texels.
pub fn portrait(game: &Game, m: &model::Model, low: [f32; 3], high: [f32; 3], day: &Day) -> Image {
    portrait_in(game, m, low, high, day, |n| day.light(n))
}

/// The same in the light that a surface has on the average of all the ways in which a thing may stand: one picture is for all sides of a card,
/// and seen from the side of the sun and from the other it is as bright as the thing is on the average.
pub fn portrait_even(game: &Game, m: &model::Model, low: [f32; 3], high: [f32; 3], day: &Day) -> Image {
    portrait_in(game, m, low, high, day, |n| even_light(day, n))
}

/// The light on a surface that is turned this way, on the average of all the ways its thing may be turned about.
pub fn even_light(day: &Day, n: [f32; 3]) -> [f32; 3] {
    const WAYS: usize = 32;
    let mut sum = [0.0; 3];
    for k in 0..WAYS {
        let (s, c) = (k as f32 / WAYS as f32 * std::f32::consts::TAU).sin_cos();
        let light = day.light([n[0] * c - n[1] * s, n[0] * s + n[1] * c, n[2]]);
        (0..3).for_each(|i| sum[i] += light[i] / WAYS as f32);
    }
    sum
}

fn portrait_in(game: &Game, m: &model::Model, low: [f32; 3], high: [f32; 3], day: &Day, light: impl Fn([f32; 3]) -> [f32; 3]) -> Image {
    let own = Pictures::default();
    let mut all = vec![];
    for p in &m.parts {
        let Some(texture) = own.get(game, &p.texture, p.alpha.min(Alpha::Cutout), 128) else { continue };
        let points = (0..p.positions.len()).map(|i| Point { position: p.positions[i], normal: [0.0; 3], uv: p.uvs[i], color: std::array::from_fn(|c| p.colors[i][c] * p.own.light(light(p.normals[i]))[c]) }).collect();
        all.push(Mesh { texture, points, triangles: p.triangles.clone() });
    }
    let indexed: Vec<Indexed> = (0..own.count()).map(|i| own.at(i)).map(|p| p.image.index(p.alpha)).collect();
    let tall = (high[2] - low[2]).max(1.0);
    let beside = tall > (high[0] - low[0]).max(high[1] - low[1]);
    let (w, h) = if beside { (32, 64) } else { (64, 32) };
    let views = [0, 1].map(|east| {
        // The east is turned to the south.
        let turned = |p: [f32; 3]| if east == 1 { [p[1], -p[0], p[2]] } else { p };
        let (a, b) = (turned(low), turned(high));
        let (low, high): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| a[i].min(b[i])), std::array::from_fn(|i| a[i].max(b[i])));
        let mut all = all.clone();
        all.iter_mut().flat_map(|m| &mut m.points).for_each(|p| p.position = turned(p.position));
        let wide = (high[0] - low[0]).max(1.0);
        let far = 8.0 * wide.max(tall) + (high[1] - low[1]) / 2.0;
        let Ok(none) = Collision::build(&[]) else { return Image::from_fn(w, h, |_, _| [0; 4]) };
        // Enlarged on the way, because one looks from far away.
        let middle: [f32; 3] = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
        let scale = [far * 0.7 / wide, 1.0, far * 0.5 / tall];
        all.iter_mut().flat_map(|m| &mut m.points).for_each(|p| (0..3).for_each(|i| p.position[i] = (p.position[i] - middle[i]) * scale[i]));
        let room = Room::build([0.0; 3], 0.0, indexed.clone(), &all, none);
        let (rgb, _) = preview::draw(&room, &preview::Camera { eye: [0.0, -far, 0.0], yaw: std::f32::consts::FRAC_PI_2, pitch: 0.0 });
        let fx = preview::WIDTH as f32 / 2.0 / 37.5f32.to_radians().tan();
        let fy = fx * (preview::HEIGHT as f32 / 3.0) / (preview::WIDTH as f32 / 4.0);
        let (half_w, half_h) = (0.35 * fx, 0.25 * fy);
        let at = |v: u32, n: u32, half: f32, whole: usize| ((whole as f32 / 2.0 - half + (v as f32 + 0.5) / n as f32 * 2.0 * half) as usize).min(whole - 1);
        let fine = Image::from_fn(w * 4, h * 4, |x, y| {
            let i = (at(y, h * 4, half_h, preview::HEIGHT) * preview::WIDTH + at(x, w * 4, half_w, preview::WIDTH)) * 3;
            let c = [rgb[i], rgb[i + 1], rgb[i + 2]];
            [c[0], c[1], c[2], if c == [0; 3] { 0 } else { 255 }]
        });
        let mut small = fine.fit(w.max(h));
        // Thin branches would vanish from a picture this small.
        small.rgba.iter_mut().for_each(|p| p[3] = if p[3] > 60 { 255 } else { 0 });
        small
    });
    let mut both = Image::from_fn(64, 64, |x, y| views[if beside { x / w } else { y / h } as usize].rgba[(y % h * w + x % w) as usize]);
    both.mix(&day.grade.texture());
    both
}

/// Two crossed cards that stand for a model from far away, with the two halves of its portrait.
pub fn card(at: &Transform, low: [f32; 3], high: [f32; 3], texture: usize, day: &Day) -> Mesh {
    let mut m = Mesh { texture, ..Default::default() };
    let beside = high[2] - low[2] > (high[0] - low[0]).max(high[1] - low[1]);
    let middle: [f32; 3] = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    for side in 0..2 {
        let first = m.points.len() as u32;
        for (s, up) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let mut p = [middle[0], middle[1], low[2] + (high[2] - low[2]) * up];
            p[side] = low[side] + (high[side] - low[side]) * s;
            let inner = |v: f32, half: usize| (half as f32 + 0.02 + v * 0.96) / 2.0;
            let uv = if beside { [inner(s, side), 0.99 - up * 0.98] } else { [0.01 + s * 0.98, inner(1.0 - up, side)] };
            m.points.push(Point { position: at.place(p), normal: [0.0; 3], uv, color: day.grade.light([1.0; 3]) });
        }
        m.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    m
}

/// The light on people and things that move, as the land's index has it: that of the ground and the houses.
pub fn on_people(day: &Day) -> room::Spot {
    room::Spot::of(|n| light(day, n))
}

/// Where nothing at all is drawn.
pub fn background(day: &Day) -> [u8; 3] {
    day.grade.of(day.horizon).map(|v| (v.min(1.0) * 255.0) as u8)
}

/// The sky around who stands at `feet`.
pub fn sky(game: &Game, feet: [f32; 3], day: &Day, pictures: &Pictures) -> Vec<Mesh> {
    let half = |h| Some(crate::sky::dome([feet[0], feet[1], feet[2] + 114.0], pictures.made(&format!("sky {h}"), Alpha::Opaque, || crate::sky::picture(game, day, h))?, h));
    (0..crate::sky::HALVES).filter_map(half).collect()
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Two crossed cards standing on `at`.
pub fn crossed(at: &[f32; 3], size: [f32; 2], texture: usize, day: &Day) -> Mesh {
    let mut m = Mesh { texture, ..Default::default() };
    for (dx, dy) in [(0.5, 0.0), (0.0, 0.5)] {
        let first = m.points.len() as u32;
        for (s, up) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
            let position = [at[0] + dx * s * size[0], at[1] + dy * s * size[0], at[2] + up * size[1]];
            m.points.push(Point { position, normal: [0.0; 3], uv: [s / 2.0 + 0.5, 0.999 - up * 0.998], color: light(day, [0.0, 0.0, 1.0]).map(|c| c * 0.8) });
        }
        m.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    m
}

/// The game's merged distant objects, except those of cells whose own objects are drawn.
fn blocks(game: &Game, world: &World, spot: &Spot, o: &Options, pictures: &Pictures, parts: &mut Vec<(Mesh, f32)>) {
    for file in block_files(world, spot, o.blocks) {
        let Some(m) = game.model(&file).ok().map(|m| model::read(&m)) else { continue };
        for p in &m.parts {
            let Some(texture) = pictures.get(game, &p.texture, Alpha::Cutout, 256) else { continue };
            let points = (0..p.positions.len()).map(|i| Point { position: p.positions[i], normal: [0.0; 3], uv: p.uvs[i], color: light(&o.day, p.normals[i]) }).collect();
            for piece in (Mesh { texture, points, triangles: p.triangles.clone() }).weld().pieces() {
                let middle: [f32; 2] = std::array::from_fn(|i| piece.points.iter().map(|q| q.position[i]).sum::<f32>() / piece.points.len() as f32);
                let far = spot.gap(middle, middle);
                if far > o.objects * CELL && far < o.blocks * CELL {
                    parts.push((piece, far));
                }
            }
        }
    }
}

/// The south-western cell of the four by four that such a file is for.
pub fn block_of(file: &str) -> Option<Grid> {
    let (x, y) = file.strip_suffix(".nif")?.rsplit_once(".x")?.1.split_once(".y")?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// The files of merged distant objects up to `reach` cells away.
pub fn block_files(world: &World, spot: &Spot, reach: f32) -> Vec<String> {
    let (low, high) = (grid_of(spot.low[0], spot.low[1]), grid_of(spot.high[0], spot.high[1]));
    let reach = reach.ceil() as i32;
    let corner = |v: i32| v.div_euclid(4) * 4;
    let w = world.name.to_ascii_lowercase();
    let mut out = vec![];
    for by in (corner(low.1 - reach)..=high.1 + reach).step_by(4) {
        for bx in (corner(low.0 - reach)..=high.0 + reach).step_by(4) {
            out.push(format!("meshes\\landscape\\lod\\{w}\\blocks\\{w}.level4.x{bx}.y{by}.nif"));
        }
    }
    out
}

/// Height of the drawn ground at a point, counted in squares of 128 units. On the edge of a coarser
/// patch it is that of the edge, so that no gap opens.
fn height(world: &World, steps: &Patches, at: [i32; 2]) -> f32 {
    let n = PATCH as i32;
    let around = |v: i32| [v.div_euclid(n), (v - 1).div_euclid(n)];
    let step = around(at[0]).into_iter().flat_map(|x| around(at[1]).map(|y| steps.get(&(x, y)).copied().unwrap_or(1))).max().unwrap_or(1) as i32;
    let off = at.map(|v| v.rem_euclid(step));
    // Within a patch every point is on its own grid, so only one of the two can be off a coarser one's.
    let Some(k) = (0..2).find(|&k| off[k] != 0) else {
        let g = at.map(|v| v.div_euclid(32));
        let own = |g: [i32; 2]| Some(world.cells.get(&(g[0], g[1]))?.land.as_ref()?.heights.as_ref()?[((at[1] - g[1] * 32) * SIDE as i32 + at[0] - g[0] * 32) as usize]);
        let edge = at.map(|v| i32::from(v.rem_euclid(32) == 0));
        return own(g).or_else(|| own([g[0] - edge[0], g[1]])).or_else(|| own([g[0], g[1] - edge[1]])).or_else(|| own([g[0] - edge[0], g[1] - edge[1]])).unwrap_or(0.0);
    };
    let end = |v: i32| { let mut e = at; e[k] = v; height(world, steps, e) };
    let (a, t) = (end(at[k] - off[k]), off[k] as f32 / step as f32);
    a + (end(at[k] - off[k] + step) - a) * t
}

/// Beyond this the ground may be so many times more wrong: it is a third of all triangles, and nobody walks there.
const HAZE: (f32, f32) = (4096.0, 2.0);

/// How far the ground at a distance may be wrong, in units.
pub fn ground_error(pixels: f32, far: f32) -> f32 {
    let more = if far > HAZE.0 { HAZE.1 } else { 1.0 };
    (pixels * more * far / FOCAL).max(GROUND_STEP)
}

/// One patch: which cell and which squares, and how coarse.
type Patches = HashMap<(i32, i32), usize>;

pub fn ground(game: &Game, world: &World, spot: &Spot, o: &Options, pixels: f32, pictures: &Pictures) -> Vec<Mesh> {
    let side = CELL / 4.0;
    let far = |p: (i32, i32)| spot.gap([p.0 as f32 * side, p.1 as f32 * side], [(p.0 + 1) as f32 * side, (p.1 + 1) as f32 * side]);
    let cell = |p: (i32, i32)| (p.0.div_euclid(4), p.1.div_euclid(4));
    let land = |p: (i32, i32)| world.cells.get(&cell(p)).and_then(|c| c.land.as_ref()).filter(|l| l.heights.is_some());
    let reach = (o.ground * 4.0) as i32;
    let at = |p: [f32; 2]| p.map(|v| (v / side).floor() as i32);
    let (low, high) = (at(spot.low), at(spot.high));
    // A cell far away is one patch of its own; what counts then is where it begins.
    let of_cell = |g: Grid| spot.gap([g.0 as f32 * CELL, g.1 as f32 * CELL], [(g.0 + 1) as f32 * CELL, (g.1 + 1) as f32 * CELL]);
    let steps: Patches = (low[1] - reach..=high[1] + reach)
        .flat_map(|y| (low[0] - reach..=high[0] + reach).map(move |x| (x, y)))
        .filter(|p| of_cell(cell(*p)) < o.ground * CELL)
        .filter_map(|p| {
            let h = land(p)?.heights.as_ref()?;
            let whole = of_cell(cell(p));
            if whole > OWN_GROUND * CELL {
                if let Some(s) = [32, 16].into_iter().find(|&s| error(h, s, 0, 0, SIDE - 1) <= ground_error(pixels, whole)) {
                    return Some((p, s));
                }
            }
            let allowed = ground_error(pixels, far(p));
            let (sx, sy) = (p.0.rem_euclid(4) as usize * PATCH, p.1.rem_euclid(4) as usize * PATCH);
            Some((p, [8, 4, 2, 1].into_iter().find(|&s| error(h, s, sx, sy, PATCH) <= allowed).unwrap_or(1)))
        })
        .collect();

    let mut shares: HashMap<Grid, Vec<Vec<(Option<u32>, Vec<f32>)>>> = HashMap::new();
    let mut out: BTreeMap<usize, Mesh> = BTreeMap::new();
    let mut order: Vec<_> = steps.iter().collect();
    order.sort_unstable();
    for (&p, &step) in order {
        let Some(l) = land(p) else { continue };
        let g = cell(p);
        let (sx, sy) = (p.0.rem_euclid(4) as usize * PATCH, p.1.rem_euclid(4) as usize * PATCH);
        // A large square is drawn once, from the patch in its corner.
        if step > PATCH && (sx % step != 0 || sy % step != 0) {
            continue;
        }
        let height = |i: usize, j: usize| height(world, &steps, [p.0 * PATCH as i32 + i as i32, p.1 * PATCH as i32 + j as i32]);
        let place = |i: usize, j: usize| [p.0 as f32 * side + i as f32 * 128.0, p.1 as f32 * side + j as f32 * 128.0, height(i, j)];
        let lit = |i: usize, j: usize| {
            let n = (sy + j) * SIDE + sx + i;
            let own = l.colors.as_ref().map_or([1.0; 3], |c| c[n].map(|v| f32::from(v) / 255.0));
            (light(&o.day, l.normals.as_ref().map_or([0.0, 0.0, 1.0], |v| v[n].map(f32::from))), own)
        };
        let distant = if far(p) > OWN_GROUND * CELL { distant(game, world, g, pictures) } else { None };
        let shares = shares.entry(g).or_insert_with(|| (0..4).map(|q| weights(l, q)).collect());
        for j in (0..PATCH.max(step)).step_by(step) {
            for i in (0..PATCH.max(step)).step_by(step) {
                let corners = [(i, j), (i + step, j), (i + step, j + step), (i, j + step)];
                let (texture, points): (usize, [Point; 4]) = if let Some((t, chunk)) = distant {
                    // Column 0 of these pictures is in the east, row 0 in the south. Slopes are already
                    // in them as colour, but not the light.
                    let uv = |q: [f32; 3]| [1.0 - (q[0] - chunk.0 as f32 * CELL) / (4.0 * CELL), (q[1] - chunk.1 as f32 * CELL) / (4.0 * CELL)];
                    (t, corners.map(|(i, j)| Point { position: place(i, j), normal: [0.0; 3], uv: uv(place(i, j)), color: lit(i, j).0 }))
                } else {
                    let Some((t, tints)) = blend(game, world, shares, (sx, sy), corners, o.texture_side, pictures) else { continue };
                    let mut k = 0;
                    (t, corners.map(|(i, j)| {
                        let (light, own) = lit(i, j);
                        let q = place(i, j);
                        k += 1;
                        let local = [q[0] - g.0 as f32 * CELL, q[1] - g.1 as f32 * CELL];
                        Point { position: q, normal: [0.0; 3], uv: local.map(|v| v / 256.0), color: std::array::from_fn(|c| light[c] * own[c] * tints[k - 1][c]) }
                    }))
                };
                let m = out.entry(texture).or_insert_with(|| Mesh { texture, ..Default::default() });
                let first = m.points.len() as u32;
                m.points.extend(points);
                m.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            }
        }
    }
    out.into_values().collect()
}

/// The texture that covers most of a square, and at each corner the colour that turns its average
/// into that of all textures there: colours then run on across the edge to another texture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn blend(game: &Game, world: &World, shares: &[Vec<(Option<u32>, Vec<f32>)>], (sx, sy): (usize, usize), corners: [(usize, usize); 4], side: u32, pictures: &Pictures) -> Option<(usize, [[f32; 3]; 4])> {
    let (cx, cy) = (sx + corners[0].0, sy + corners[0].1);
    let (qx, qy) = (cx / 16, cy / 16);
    let q = &shares[qy * 2 + qx];
    let at = |(i, j): (usize, usize)| (sy + j - qy * 16) * 17 + sx + i - qx * 16;
    let main = q.iter().max_by(|a, b| {
        let sum = |w: &Vec<f32>| corners.iter().map(|&c| w[at(c)]).sum::<f32>();
        sum(&a.1).total_cmp(&sum(&b.1))
    })?;
    let mut colors = vec![];
    let mut texture = None;
    for (t, w) in q {
        let n = pictures.get(game, &world.grounds[t], Alpha::Opaque, side)?;
        if *t == main.0 {
            texture = Some(n);
        }
        colors.push((pictures.at(n).mean, w));
    }
    let texture = texture?;
    let own = pictures.at(texture).mean;
    Some((texture, corners.map(|c| std::array::from_fn(|k| colors.iter().map(|(m, w)| m[k] * w[at(c)]).sum::<f32>() / own[k].max(0.02)))))
}

/// Adds a rendered portrait cutout texture to `pictures` (distinct pictures under the same path get distinct entries).
pub fn add_portrait(pictures: &Pictures, path: &str, image: Image) -> usize {
    let hash = image
        .width
        .to_le_bytes()
        .into_iter()
        .chain(image.height.to_le_bytes())
        .chain(image.rgba.as_flattened().iter().copied())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    pictures.add(&format!("portrait of {path} {hash:016x}"), image, Alpha::Cutout)
}

/// The game's picture of the 4 x 4 cells around `g` from far away, and their south-west cell.
pub(crate) fn distant(game: &Game, world: &World, g: Grid, pictures: &Pictures) -> Option<(usize, Grid)> {
    let c = (g.0.div_euclid(4) * 4, g.1.div_euclid(4) * 4);
    let w = world.name.to_ascii_lowercase();
    let file = format!("textures\\landscape\\lod\\{w}\\diffuse\\{w}.n.level4.x{}.y{}.dds", c.0, c.1);
    Some((pictures.get(game, &file, Alpha::Opaque, 64)?, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_merged_things_says_where_it_is() {
        assert_eq!(block_of("meshes\\landscape\\lod\\a.x\\blocks\\a.x.level4.x-20.y4.nif"), Some((-20, 4)));
        assert_eq!(block_of("meshes\\landscape\\lod\\a\\blocks\\a.nif"), None);
    }

    #[test]
    fn distinct_portraits_under_one_path_do_not_collide() {
        let path = "meshes\\landscape\\nv_rocks\\nvn_rockcanyon16.nif";
        let a = Image::from_fn(2, 2, |x, _| if x == 0 { [10, 20, 30, 255] } else { [0; 4] });
        let b = Image::from_fn(2, 2, |x, _| if x == 1 { [40, 50, 60, 255] } else { [0; 4] });

        let p1 = Pictures::default();
        let id1_a = add_portrait(&p1, path, a.clone());
        let id1_b = add_portrait(&p1, path, b.clone());
        let id1_a2 = add_portrait(&p1, path, a.clone());
        assert_ne!(id1_a, id1_b, "distinct portraits under the same path must get distinct texture numbers");
        assert_eq!(id1_a, id1_a2, "identical portraits under the same path must share one texture number");

        let p2 = Pictures::default();
        let id2_b = add_portrait(&p2, path, b);
        let id2_a = add_portrait(&p2, path, a);
        assert_ne!(id2_a, id2_b);

        let mut names1 = vec![p1.at(id1_a).name.clone(), p1.at(id1_b).name.clone()];
        let mut names2 = vec![p2.at(id2_a).name.clone(), p2.at(id2_b).name.clone()];
        names1.sort();
        names2.sort();
        assert_eq!(names1, names2, "sorted portrait names must not depend on insertion order");
        assert_eq!(p1.at(id1_a).name, p2.at(id2_a).name);
        assert_eq!(p1.at(id1_b).name, p2.at(id2_b).name);
    }
}
