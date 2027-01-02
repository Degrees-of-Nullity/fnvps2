//! The land in squares, each a room of everything that can be seen from inside it, and the file that
//! holds them all: `format/land.md`.
//!
//! What is near a border looks the same from both sides: every model is reduced once for each size of
//! error, in its own space, and the nearest things have the same error in every piece.

use crate::cost::{is_plant, meshes};
use crate::game::{CELL, Item, World, grid_of};
use crate::land::PATCH;
use crate::sight::Sight;
use crate::trial::{self, ground_error, Options, Pictures, Spot};
use crate::view::FOCAL;
use convert::{model, texture};
use gamedata::{turn, Day, Game, Places, Transform, Triangle, SIDE};
use rayon::prelude::*;
use room::preview;
use room::rest::{self, Rest};
use room::{Collision, Door, Indexed, Mesh, Point, Room};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

pub mod shared;

#[derive(Debug, Clone)]
pub struct Rule {
    /// Triangles sent at most, from wherever one looks. Never more than `MOST`.
    pub budget: u32,
    pub see: Options,
    /// Whatever is nearer than this is as fine as if it were this far away.
    pub near: f32,
    /// The solids of things go this far beyond a square, and the ground's go to `GROUND_REACH`.
    pub reach: f32,
    pub texture_bytes: usize,
    /// Of a whole piece, at most.
    pub bytes: usize,
}

impl Rule {
    pub fn new(budget: u32) -> Rule {
        Rule { budget: budget.min(MOST), see: Options { objects: 1.5, ..Default::default() }, near: 300.0, reach: 1536.0, texture_bytes: convert::ROOM_TEXTURES, bytes: 6_100_000 }
    }
}

/// docs/cost-model.md stops at 27,000 triangles where there is a fight. Six fighters near by have 1,200 each; the rest is for places
/// between those that are tried.
const MOST: u32 = 27_000 - 6 * 1_200 - 700;
/// A small part stays while it shows this many square pixels for each of its triangles.
const SHOWS: f32 = 50.0;
/// The console tells depths apart by this much times the distance squared (16 bits, `VIEW_NEAR` 6). Who looks is this much farther than the
/// border of the square, on average.
const DEPTH_STEP: f32 = 1.0 / (65_535.0 * 6.0);
const BETWEEN_EYES: f32 = 700.0;
/// So high over the floor somebody looks from, seen from behind or on a hill.
const EYES: f32 = 300.0;
/// People up to this far from the square still stand on something.
const GROUND_REACH: f32 = 2.0 * CELL;
/// The least error on the screen that is tried, in pixels, and how many half powers of two above it.
const LEAST_PIXELS: f32 = 4.0;
const STEPS: i32 = 9;
/// How far solids may be reduced, in units.
const SOLID_ERROR: f32 = 2.0;
/// Things that look smaller than this, in pixels, are cards.
const CARD: f32 = 48.0;
/// So is one of which less than this is left, by area: of many small boards one after the other would be gone, though together they are large.
const LEFT: f32 = 0.3;
/// But not sooner, however little room there is, when they are nearer than this.
const BESIDE: f32 = 700.0;
/// What can be taken is there however small it looks up to this far from the square: somebody who has its piece may stand a little beyond it.
const IN_REACH: f32 = 600.0;
/// From this error on, in the model's units, the edges of its pictures need not stay.
const WHOLE_PICTURE: f32 = 2.9;
/// But a wall, of more square units than this, keeps them for longer: with its picture twisted it is dark or gone.
const WALL: f32 = 60_000.0;
const WALLS: f32 = 250.0;
/// How much more than in a room the picture of a wall counts that is reduced further.
const PAINT: f32 = 30.0;
const WHOLE: f32 = 1000.0;
/// Whatever the budget says, surfaces are never wrong by more units than this, and this much more for each unit they are
/// away. Roads lie flat on the ground, which shows through them soon.
const NEAR: (f32, f32) = (12.0, 0.1);
const ROAD: (f32, f32) = (4.0, 0.06);
/// A part this long, against its whole model, is missed when it is left out, so it never is.
const MISSED: f32 = 0.3;
/// Neither is one that looks longer than this, in pixels: a tower of thin beams would be gone in one piece and there in the next.
const SEEN: f32 = 60.0;
/// Nearer to the square than this, parts are kept down to half the size.
const CLOSE: f32 = 700.0;
/// This many pieces of a plant with holes in their picture are leaves. They are there all together or not at all.
const CROWN: usize = 6;
/// One leaf in so many stays, everywhere: a plant near a border must look the same in both pieces.
const THIN: usize = 2;
/// Beyond `BESIDE` one of so many, larger ones, by the distance alone, so that all pieces agree, but no fewer than `LEAVES` of them.
/// Whole plants reach far with that: a card in place of a tree is seen, a leaf in place of two is not.
const THINNER: [(f32, usize); 2] = [(1400.0, 4), (f32::MAX, 8)];
const LEAVES: usize = 12;
/// But not those of a whole field, which is longer than this.
const FIELD: f32 = 900.0;
const WAYS: usize = 32;
/// Which share of the triangles is sent when only those are that can be seen from where one is: the first guess, and how often it is corrected.
const SHARE: f32 = 0.6;
const ROUNDS: usize = 4;
/// Bytes of a triangle in the file, with its share of a batch.
const TRIANGLE: usize = 56;

/// A part of a model that hangs together, in the model's space.
struct Part {
    mesh: Mesh,
    own: model::Own,
    middle: [f32; 3],
    radius: f32,
    long: f32,
    area: f32,
    wall: bool,
    /// One of many leaves: middle, radius and length of all of them together, and which one it is.
    crown: Option<([f32; 3], f32, f32, usize)>,
    /// Of how many.
    leaves: usize,
    /// It has holes, and of what is there the picture that is drawn shows less than half: what stands on it looks as if it stood on nothing.
    gone: bool,
    /// Reduced, by half steps of powers of two of the error.
    levels: Mutex<HashMap<(i32, i32), Arc<Mesh>>>,
}

struct Source {
    parts: Vec<Part>,
    /// For `utilitypole*` models, the index of the trunk part (largest area): while it survives, all other parts stay too.
    pole: Option<usize>,
    /// How the parts lie on each other, and how far what one lies on is before it at a level: part, which of them, level.
    rests: Vec<Option<Rest>>,
    over: Mutex<HashMap<(usize, usize, (i32, i32)), Option<f32>>>,
    solid: Vec<Triangle>,
    /// Of all its parts.
    area: f32,
    low: [f32; 3],
    high: [f32; 3],
    plant: bool,
    road: bool,
    rock: bool,
    model: model::Model,
    portrait: OnceLock<usize>,
}

fn bounds<'a>(p: impl Iterator<Item = &'a [f32; 3]>) -> Option<([f32; 3], [f32; 3])> {
    p.fold(None, |b, p| {
        let (l, h) = b.unwrap_or((*p, *p));
        Some((std::array::from_fn(|i| l[i].min(p[i])), std::array::from_fn(|i| h[i].max(p[i]))))
    })
}

fn length(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Middle, radius and the longest side.
fn extent(m: &Mesh) -> Option<([f32; 3], f32, f32)> {
    let (low, high) = bounds(m.points.iter().map(|p| &p.position))?;
    let middle = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    Some((middle, m.points.iter().map(|p| length(p.position, middle)).fold(0.0, f32::max), (0..3).map(|i| high[i] - low[i]).fold(0.0, f32::max)))
}

fn area(m: &Mesh) -> f32 {
    let sum = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| m.points[i as usize].position);
        let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
        (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt() / 2.0
    };
    m.triangles.iter().map(sum).sum()
}

impl Part {
    /// `picture`: how much more than in a room its picture counts. `WHOLE`: the edges of it stay.
    fn reduced(&self, error: f32, picture: f32) -> Arc<Mesh> {
        self.level(((error.max(0.01).log2() * 2.0).floor() as i32, picture as i32))
    }

    fn level(&self, key: (i32, i32)) -> Arc<Mesh> {
        if let Some(m) = self.levels.lock().unwrap().get(&key) {
            return m.clone();
        }
        let (error, picture) = ((key.0 as f32 / 2.0).exp2(), key.1 as f32);
        let m = Arc::new(if picture == WHOLE || error < WHOLE_PICTURE { self.mesh.simplify_piece(error, &[]) } else { self.mesh.simplify_far(error, picture) });
        self.levels.lock().unwrap().entry(key).or_insert(m).clone()
    }

    /// Steps the error level down while a pole part collapses to empty or under 90% of its original extent.
    fn level_kept(&self, mut key: (i32, i32)) -> ((i32, i32), Arc<Mesh>) {
        let mut own = self.level(key);
        while !self.mesh.triangles.is_empty() && (own.triangles.is_empty() || extent(&own).is_none_or(|e| e.2 < 0.9 * self.long)) {
            if key.0 <= -14 {
                return (key, Arc::new(self.mesh.clone()));
            }
            key.0 -= 1;
            own = self.level(key);
        }
        (key, own)
    }
}

fn thin(far: f32, leaves: usize) -> usize {
    let one = THINNER.iter().find(|t| far < t.0).map_or(THIN, |t| t.1);
    one.min(leaves / LEAVES).max(THIN)
}

/// A leaf that is there twice, front and back at the same place with the same picture, is a body without thickness: the first reduction leaves
/// nothing of it, and all yuccas were bare. One is enough, for both sides of everything are drawn.
fn one_sided(mut mesh: Mesh) -> Mesh {
    let mut known = HashSet::new();
    let points = &mesh.points;
    mesh.triangles.retain(|t| {
        let mut corners = t.map(|i| { let p = &points[i as usize]; [p.position[0], p.position[1], p.position[2], p.uv[0], p.uv[1]].map(|v| (v + 0.0).to_bits()) });
        corners.sort_unstable();
        known.insert(corners)
    });
    mesh
}

fn is_utility_pole(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase();
    name.starts_with("utilitypole") || name.contains("windmill") || name.contains("flagpole")
}

fn is_rock(path: &str) -> bool {
    path.contains("rock") || path.contains("cliff")
}

/// A picture that lies over more units than this, 6.4 m, has dots of more than 5 cm at 128 a side.
const STRETCHED: f32 = 460.0;
/// And only one with so many dots a side in the game has much to lose at 128: gravel of 512 flickers from afar as it is.
const RICH: u32 = 1024;

/// Law 57.27: where the picture of a rock is stretched it takes half of it, twice as often and with its relief in it: dots half as wide for the same memory.
fn rough(p: &mut model::Part, relief: impl Fn(&str) -> Option<String>) {
    let Some(r) = relief(&p.texture).filter(|_| p.alpha == room::Alpha::Opaque) else { return };
    let cross = |u: [f32; 3], v: [f32; 3]| (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt();
    let (mut real, mut shown) = (0.0, 0.0);
    for t in &p.triangles {
        let [a, b, c] = t.map(|i| (p.positions[i as usize], p.uvs[i as usize]));
        real += cross(std::array::from_fn(|i| b.0[i] - a.0[i]), std::array::from_fn(|i| c.0[i] - a.0[i]));
        shown += ((b.1[0] - a.1[0]) * (c.1[1] - a.1[1]) - (b.1[1] - a.1[1]) * (c.1[0] - a.1[0])).abs();
    }
    if real <= shown * STRETCHED * STRETCHED { return }
    p.uvs.iter_mut().flatten().for_each(|v| *v *= 2.0);
    p.texture = convert::relief::named(&p.texture, &r);
}

impl Source {
    fn new(game: &Game, path: &str, lit: Option<[f32; 3]>, side: u32, pictures: &Pictures) -> Option<Source> {
        let file = game.model(path).ok()?;
        let mut m = model::read(&file).lit(lit).amid(trial::AMID);
        if is_rock(path) {
            let relief = |t: &str| file.shapes.iter().find(|s| s.material.texture.as_deref() == Some(t))?.material.relief.clone().filter(|_| game.picture(t, u32::MAX).is_ok_and(|p| p.width.max(p.height) >= RICH));
            m.parts.iter_mut().for_each(|p| rough(p, relief));
        }
        Some(Source::of(m, path, |file, alpha| pictures.get(game, file, alpha, side)))
    }

    /// `picture`: the number of a texture; a part without one is not shown.
    fn of(mut m: model::Model, path: &str, picture: impl Fn(&str, room::Alpha) -> Option<usize>) -> Source {
        let parts: Vec<Part> = std::mem::take(&mut m.parts)
            .into_iter()
            .map(|p| model::Model { parts: vec![p], ..Default::default() })
            .flat_map(|one| {
                let (own, alpha) = (one.parts[0].own, one.parts[0].alpha);
                let texture = picture(&one.parts[0].texture, alpha);
                let found: Vec<Part> = meshes(&one)
                    .into_iter()
                    .filter_map(|(_, mesh)| Some(Mesh { texture: texture?, ..mesh }))
                    .flat_map(|mesh| {
                        let pieces = if alpha == room::Alpha::Cutout { one_sided(mesh.weld()) } else { mesh.weld() }.pieces();
                        let crown = if is_plant(path) && alpha == room::Alpha::Cutout && pieces.len() >= CROWN { extent(&mesh).filter(|e| e.2 < FIELD) } else { None };
                        let leaves = pieces.len();
                        pieces.into_iter().enumerate().map(move |(i, p)| (p, leaves, crown.map(|(m, r, l)| (m, r, l, i))))
                    })
                    .filter_map(|(mesh, leaves, crown)| {
                        let (middle, radius, long) = extent(&mesh)?;
                        let area = area(&mesh);
                        let wall = !path.contains("road") && !path.contains("rock") && area > WALL;
                        Some(Part { wall, crown, leaves, mesh, own, middle, radius, long, area, gone: false, levels: Mutex::default() })
                    })
                    .collect();
                m.parts.extend(one.parts); // its portrait needs them
                found
            })
            .collect();
        let points: Vec<Point> = m.collision.iter().flatten().map(|p| Point { position: *p, normal: [0.0; 3], uv: [0.0; 2], color: [0.0; 3] }).collect();
        let triangles = (0..points.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
        let solid = Mesh { texture: 0, points, triangles }.weld().pieces().iter().map(|p| p.simplify_piece(SOLID_ERROR, &[])).flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position)).collect::<Vec<_>>()).collect();
        let (low, high) = bounds(m.parts.iter().flat_map(|p| &p.positions)).unwrap_or_default();
        let none = Mesh::default();
        let rests = rest::rests(&parts.iter().map(|p| if p.crown.is_some() { &none } else { &p.mesh }).collect::<Vec<_>>());
        let pole = is_utility_pole(path)
            .then(|| parts.iter().enumerate().max_by(|a, b| a.1.area.total_cmp(&b.1.area)).map(|(i, _)| i))
            .flatten();
        let area = parts.iter().map(|p| p.area).sum();
        Source { area, parts, pole, rests, over: Mutex::default(), solid, low, high, plant: is_plant(path), road: path.contains("road"), rock: is_rock(path), model: m, portrait: OnceLock::new() }
    }

    /// Whether a card stands for it, when it looks so large from the nearest place in the square.
    fn is_card(&self, size: f32, far: f32, rough: Rough) -> bool {
        let below = if self.plant {
            trial::PLANT * if far < BESIDE { 1.0 } else { rough.plants }
        } else if far < BESIDE || self.pole.is_some() || self.parts.iter().any(|p| p.wall) {
            CARD
        } else {
            CARD * rough.cards
        };
        size < below && !self.parts.is_empty()
    }

    /// Whether enough is left of it to stand for the whole.
    fn is_there(&self, left: &[(&Part, f32, Arc<Mesh>)]) -> bool {
        // Some leaves stand for all.
        left.iter().map(|(p, _, _)| if p.crown.is_some() { self.area } else { p.area }).sum::<f32>() >= LEFT * self.area
    }

    /// The parts that are there as seen from the square, each reduced as much as it may be, and how far they are.
    fn left(&self, rule: &Rule, at: &Transform, spot: &Spot, rough: Rough) -> Vec<(&Part, f32, Arc<Mesh>)> {
        let mut levels: Vec<Option<(i32, i32)>> = vec![None; self.parts.len()];
        let mut left: Vec<(usize, f32, Arc<Mesh>)> = vec![];
        // How much larger the leaves of a crown are, by its middle and one of how many stays.
        let mut grown: Vec<([f32; 3], usize, f32)> = vec![];
        for (n, p) in self.parts.iter().enumerate() {
            let (far, allowed, kept) = self.error(rule, p, at, spot, rough);
            let looks = p.long * at.scale * FOCAL / far.max(rule.near);
            let error = allowed / at.scale.max(0.01);
            let count = |picture| p.reduced(error, picture).triangles.len() as f32;
            // Spared as long as it shows enough for what it costs.
            let picture = if !p.wall {
                1.0
            } else if looks > WALLS && looks * looks >= rough.worth * (count(WHOLE) - count(PAINT)) {
                WHOLE
            } else if looks * looks >= rough.worth * (count(PAINT) - count(1.0)) {
                PAINT
            } else {
                1.0
            };
            // Half of its surface is turned away, and it is seen at any angle.
            let shows = p.area / 4.0 * (at.scale * FOCAL / far.max(rule.near)).powi(2);
            let kept = kept || looks > SEEN && looks * looks >= rough.worth * count(picture) || p.crown.is_none() && shows >= SHOWS * count(picture);
            let thin = if p.crown.is_none() { 1 } else if far < BESIDE { THIN } else { thin(far, p.leaves).max(rough.thin) };
            if !kept || p.crown.is_some_and(|c| c.3 % thin != 0) {
                continue;
            }
            let level = ((error.max(0.01).log2() * 2.0).floor() as i32, picture as i32);
            let mut own = p.level(level);
            if own.triangles.is_empty() {
                continue;
            }
            if thin > 1 {
                // The leaves that stay are larger, so that together they cover as much.
                let of = p.crown.expect("only leaves are thinned").0;
                let more = match grown.iter().find(|g| (g.0, g.1) == (of, thin)) {
                    Some(g) => g.2,
                    None => {
                        let sum = |thin| self.parts.iter().filter(|p| p.crown.is_some_and(|c| c.0 == of && c.3 % thin == 0)).map(|p| p.area).sum::<f32>();
                        let more = (sum(1) / sum(thin).max(0.01)).sqrt();
                        grown.push((of, thin, more));
                        more
                    }
                };
                let own = Arc::make_mut(&mut own);
                own.points.iter_mut().for_each(|q| q.position = std::array::from_fn(|i| p.middle[i] + (q.position[i] - p.middle[i]) * more));
            }
            levels[n] = Some(level);
            left.push((n, far, own));
        }
        if let Some(trunk) = self.pole.filter(|&t| levels[t].is_some()) {
            // Keep every wire/fitting part of a utility pole at >= 90% length whenever its trunk survives.
            for (n, _, own) in &mut left {
                if let Some(level) = levels[*n].filter(|_| *n != trunk) {
                    let (new_level, kept_mesh) = self.parts[*n].level_kept(level);
                    levels[*n] = Some(new_level);
                    *own = kept_mesh;
                }
            }
            for (n, p) in self.parts.iter().enumerate() {
                if levels[n].is_some() || p.mesh.triangles.is_empty() {
                    continue;
                }
                let (far, allowed, _) = self.error(rule, p, at, spot, rough);
                let error = allowed / at.scale.max(0.01);
                let level = ((error.max(0.01).log2() * 2.0).floor() as i32, 1);
                let (new_level, own) = p.level_kept(level);
                levels[n] = Some(new_level);
                left.push((n, far, own));
            }
            left.sort_by_key(|l| l.0);
        }
        // What lies on a surface stays before it, by more where the console tells depths apart less well.
        let distance: HashMap<usize, f32> = left.iter().map(|l| (l.0, l.1)).collect();
        let gap = |i: usize| {
            let (Some(far), Some(rest)) = (distance.get(&i), &self.rests[i]) else { return 0.0 };
            let far = far + BETWEEN_EYES;
            // Who stands on a floor sees it at an angle, and what lies on it is that much farther before it.
            let angle = if turn(&at.rotation, rest.up)[2] > 0.7 { (EYES / far).min(1.0) } else { 1.0 };
            (far * far * DEPTH_STEP * 1.5 * angle + 0.3) / at.scale.max(0.01)
        };
        let forward = rest::forward(&self.rests, gap, |i, k| {
            let rest = self.rests[i].as_ref()?;
            let wall = rest.by[k].0;
            let key = (i, k, levels[wall]?);
            if let Some(&v) = self.over.lock().unwrap().get(&key) {
                return v;
            }
            let v = rest.over(k, &self.parts[wall].level(key.2));
            *self.over.lock().unwrap().entry(key).or_insert(v)
        });
        for (n, _, own) in left.iter_mut().filter(|l| forward[l.0] > 0.0) {
            let up = self.rests[*n].as_ref().map_or([0.0; 3], |r| r.up);
            Arc::make_mut(own).points.iter_mut().for_each(|q| (0..3).for_each(|i| q.position[i] += up[i] * forward[*n]));
        }
        left.into_iter().map(|(n, far, own)| (&self.parts[n], far, own)).collect()
    }

    /// How far a part is, how wrong it may be, and whether it is large enough to be there at all.
    fn error(&self, rule: &Rule, p: &Part, at: &Transform, spot: &Spot, rough: Rough) -> (f32, f32, bool) {
        let (middle, radius, long, _) = p.crown.unwrap_or((p.middle, p.radius, p.long, 0));
        let (m, r) = (at.place(middle), radius * at.scale);
        let far = (spot.gap([m[0], m[1]], [m[0], m[1]]) - r).max(0.0);
        let (cap, slope) = if self.road { ROAD } else { NEAR };
        let within = |cap: f32| (rough.pixels * far.max(rule.near) / FOCAL).min(cap + slope * far);
        let allowed = within(cap);
        let missed = long > MISSED * length(self.low, self.high) || p.crown.is_some() && long * at.scale * FOCAL / far.max(rule.near) > SEEN;
        let kept = missed || long * at.scale >= allowed * if far < rough.close { 2.0 } else { 4.0 };
        // No leaf is lost to its own error, and no small part to what `near` allows.
        let long = p.long * at.scale;
        (far, if p.crown.is_some() { allowed.min(long) } else { within(cap * rough.near).min(allowed.max(long * 0.15)) }, kept)
    }

    fn portrait(&self, game: &Game, path: &str, pictures: &Pictures, day: &Day) -> usize {
        *self.portrait.get_or_init(|| trial::add_portrait(pictures, path, trial::portrait(game, &self.model, self.low, self.high, day)))
    }
}

/// A flat thing right before another, as a pane before its house, is made part of it, so that it stays before it (`room::rest`): what each
/// of these goes to, if to anything.
fn belongs(items: &[(Transform, Option<&Source>)]) -> Vec<Option<usize>> {
    let balls: Vec<_> = items.iter().map(|(at, s)| s.map(|s| (at.place(std::array::from_fn(|i| (s.low[i] + s.high[i]) / 2.0)), length(s.low, s.high) * at.scale / 2.0))).collect();
    let size = |i: usize| items[i].1.map_or(0.0, |s| s.parts.iter().map(|p| p.area).sum::<f32>() * items[i].0.scale.powi(2));
    let sizes: Vec<f32> = (0..items.len()).map(size).collect();
    let one = |i: usize| {
        let (at, s, (middle, radius)) = (items[i].0, items[i].1?, balls[i]?);
        let mut own = Mesh::default();
        for p in &s.parts {
            let n = own.points.len() as u32;
            own.points.extend(&p.mesh.points);
            own.triangles.extend(p.mesh.triangles.iter().map(|t| t.map(|v| v + n)));
        }
        rest::facing(&own)?;
        let near = (0..items.len()).filter(|&j| sizes[j] > 2.0 * sizes[i] && balls[j].is_some_and(|(m, r)| length(m, middle) < r + radius + 50.0));
        let on = near.filter_map(|j| {
            let (to, wall) = (items[j].0.inverse().after(&at), items[j].1.filter(|w| !w.plant)?);
            let mut own = own.clone();
            own.points.iter_mut().for_each(|p| p.position = to.place(p.position));
            Some((rest::share(&own, &wall.parts.iter().map(|p| &p.mesh).collect::<Vec<_>>()), j))
        });
        on.filter(|o| o.0 >= rest::SHARE).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|o| o.1)
    };
    (0..items.len()).into_par_iter().map(one).collect()
}

/// The parts of a model where another one has them.
fn parts_at<'a>(s: &'a Source, to: &'a Transform) -> impl Iterator<Item = model::Part> + 'a {
    s.model.parts.iter().map(|p| {
        let positions = p.positions.iter().map(|v| to.place(*v)).collect();
        model::Part { positions, normals: p.normals.iter().map(|n| turn(&to.rotation, *n)).collect(), ..p.clone() }
    })
}

/// Everything that pieces share.
pub struct Land<'a> {
    places: &'a Places<'a>,
    pub(crate) world: &'a World,
    rule: Rule,
    pub(crate) pictures: Pictures,
    sources: Vec<Option<Source>>,
    blocks: Vec<Source>,
    /// The sky is around this place in every piece: it must not jump where one takes the place of another.
    middle: [f32; 3],
    indexed: Mutex<HashMap<(usize, u32), Arc<Indexed>>>,
    without: HashSet<u32>,
    /// Things with what lies on them, and what is part of another thing in this way.
    with: HashMap<u32, Source>,
    within: HashSet<u32>,
    /// What can be taken out of the picture (`Options::loose` in `convert`): it has its own triangles, is there from near by, and is not solid.
    loose: BTreeSet<u32>,
}

/// One piece and what is worth knowing about it.
pub struct Piece {
    pub room: Room,
    /// What the places of its vertices and batches are counted from.
    pub origin: [f32; 3],
    pub pixels: f32,
    /// How coarse it had to be.
    pub(crate) rough: Rough,
    /// Triangles that it might send and have before what nobody sees was taken out.
    pub(crate) spent: (u32, usize),
    /// Triangles and batches sent in the heaviest view.
    pub sent: (u32, usize),
    pub textures: usize,
    pub seconds: f32,
}

impl<'a> Land<'a> {
    /// `low` and `high`: the cells that will be cut into squares.
    pub fn new(places: &'a Places<'a>, world: &'a World, low: (i32, i32), high: (i32, i32), rule: Rule, without: HashSet<u32>, loose: BTreeSet<u32>) -> Land<'a> {
        let pictures = Pictures::new(&rule.see.day);
        let spot = Spot { low: [low.0 as f32 * CELL, low.1 as f32 * CELL], high: [(high.0 + 1) as f32 * CELL, (high.1 + 1) as f32 * CELL] };
        let reach = (rule.see.objects.max(rule.reach / CELL)).ceil() as i32;
        let near = |g: &(i32, i32)| (low.0 - reach..=high.0 + reach).contains(&g.0) && (low.1 - reach..=high.1 + reach).contains(&g.1);
        let used: BTreeSet<usize> = world.cells.iter().filter(|(g, _)| near(g)).flat_map(|(_, c)| c.items.iter().map(|i| i.model)).collect();
        let sources: Vec<Option<Source>> = world.models.par_iter().enumerate().map(|(i, path)| Source::new(places.game, path, world.lit[i], rule.see.texture_side, &pictures).filter(|_| used.contains(&i) && !world.trees.contains_key(path))).collect();
        let files = trial::block_files(world, &spot, rule.see.blocks);
        let blocks = files.par_iter().filter_map(|f| Source::new(places.game, f, None, 256, &pictures)).collect();
        let middle: [f32; 2] = std::array::from_fn(|i| (spot.low[i] + spot.high[i]) / 2.0);
        let middle = [middle[0], middle[1], world.ground(middle[0], middle[1]).unwrap_or(0.0)];
        let items: Vec<&Item> = world.cells.iter().filter(|(g, _)| near(g)).flat_map(|(_, c)| &c.items).filter(|i| !without.contains(&i.id) && !loose.contains(&i.id)).collect();
        let to = belongs(&items.iter().map(|i| (i.at, sources[i.model].as_ref())).collect::<Vec<_>>());
        let mut on: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in (0..items.len()).filter(|&i| to[i].is_some()) {
            let mut j = i;
            while let Some(k) = to[j] {
                j = k; // always larger, so this ends
            }
            on.entry(j).or_default().push(i);
        }
        let with = on.par_iter().filter_map(|(&j, on)| {
            let (wall, path) = (sources[items[j].model].as_ref()?, &world.models[items[j].model]);
            let from = items[j].at.inverse();
            let parts = parts_at(wall, &Transform::IDENTITY).chain(on.iter().flat_map(|&i| parts_at(sources[items[i].model].as_ref().unwrap_or(wall), &from.after(&items[i].at)).collect::<Vec<_>>()));
            let model = model::Model { parts: parts.collect(), ..Default::default() };
            Some((items[j].id, Source::of(model, path, |file, alpha| pictures.get(places.game, file, alpha, rule.see.texture_side))))
        }).collect();
        let within = on.values().flatten().map(|&i| items[i].id).collect();
        Land { places, world, rule, pictures, sources, blocks, middle, indexed: Mutex::default(), without, with, within, loose }
    }

    /// How deep a triangle lies under the ground, at its highest corner.
    fn depth(&self, t: &[[f32; 3]; 3]) -> f32 {
        t.iter().map(|p| self.world.ground(p[0], p[1]).map_or(-1e9, |g| g - p[2])).fold(f32::MAX, f32::min)
    }

    /// Whether somebody can be in this square: there is floor for people in it or right beside it.
    pub fn reached(&self, spot: &Spot) -> bool {
        self.world.reached(spot.low, spot.high)
    }

    /// Where somebody may look from who has this square's piece: all over it and a little beyond, because the next piece takes its time.
    fn eyes(&self, spot: &Spot) -> Vec<[f32; 3]> {
        const PARTS: [f32; 7] = [-0.05, 0.0, 0.25, 0.5, 0.75, 1.0, 1.05];
        let at = |i: usize, part: f32| spot.low[i] + (spot.high[i] - spot.low[i]) * part;
        PARTS.iter().flat_map(|&y| PARTS.map(|x| (at(0, x), at(1, y)))).flat_map(|(x, y)| {
            // On the ground, and on the highest thing close by that one can stand on.
            let ground = self.world.ground(x, y);
            let near = |v: f32| [v - 200.0, v + 200.0];
            let cells: BTreeSet<_> = near(x).into_iter().flat_map(|x| near(y).map(|y| grid_of(x, y))).collect();
            let floors: Vec<[f32; 3]> = cells.iter().filter_map(|g| self.world.cells.get(g)).flat_map(|c| c.floors.iter().copied()).collect();
            let high = floors.iter().filter(|f| (f[0] - x).hypot(f[1] - y) < 200.0).map(|f| f[2]).reduce(f32::max).filter(|h| ground.is_none_or(|g| *h > g + 50.0));
            [ground, high].into_iter().flatten().map(move |z| [x, y, z + 114.0])
        }).collect()
    }

    pub fn piece(&self, spot: &Spot) -> Result<Piece, Box<dyn Error + Send + Sync>> {
        let start = Instant::now();
        let eyes = self.eyes(spot);
        let sight = Sight::of(spot);
        let known: Vec<[f32; 3]> = self.world.cells.values().flat_map(|c| c.floors.iter().copied()).filter(|f| spot.gap([f[0], f[1]], [f[0], f[1]]) < CELL / 8.0).collect();
        // How much is sent when what cannot be seen is not is known afterwards: so a guess, and better ones.
        // So are the share of the triangles that stay and the bytes of the solids: guessed too high, a piece counts as full in the first round.
        let (mut share, mut kept, mut solids) = (SHARE, 0.72, 500_000);
        let mut best: Option<Found> = None;
        let mut spent = (0, 0);
        for _ in 0..ROUNDS {
            let most = (self.rule.bytes.saturating_sub(self.rule.texture_bytes + solids) / TRIANGLE) as f32 / kept;
            let now = ((self.rule.budget as f32 / share) as u32, most as usize);
            let mut f = self.fitted(spot, &eyes, now.0, now.1)?;
            let (plain, whole) = (f.sent.0, f.room.triangles());
            let solid = self.solids(spot, f.rough);
            f.lowest = solid.iter().flatten().copied().min_by(|a, b| a[2].total_cmp(&b[2])).ok_or("no ground")?;
            f.room.collision = Collision::build(&solid)?;
            solids = f.room.collision.triangles.len() * 24 + f.room.collision.indices.len() * 2;
            let feet = sight.feet(&f.room.collision, &known);
            sight.cut(&mut f.room, &feet);
            f.sent = heaviest(&f.room, &eyes);
            kept = f.room.triangles() as f32 / whole as f32;
            let (sent, full, last) = (f.sent.0, whole as f32 > 0.85 * most, share);
            share = (sent as f32 / plain as f32 * 1.03).min(1.0);
            let fits = sent <= self.rule.budget;
            if best.as_ref().is_none_or(|b| fits && (sent > b.sent.0 || b.sent.0 > self.rule.budget)) {
                (best, spent) = (Some(f), now);
            }
            if fits && (full || sent as f32 > 0.92 * self.rule.budget as f32 || (share / last - 1.0).abs() < 0.03) {
                break;
            }
        }
        let Found { mut room, used, sent, rough, lowest } = best.ok_or("no picture of the land")?;
        let mut images: Vec<room::Image> = used.iter().map(|&u| self.pictures.at(u).image.clone()).collect();
        if !texture::squeeze_seen(&mut images, &seen(&room, &eyes), self.rule.texture_bytes) {
            return Err("the textures do not fit".into());
        }
        let textures = images.iter().map(texture::cost).sum();
        room.textures = images.iter().zip(&used).map(|(i, &u)| (*self.index(u, i)).clone()).collect();

        // Who falls 1,000 units below the start is put back to it: so it is the lowest place there is.
        room.spawn = lowest;
        let middle = spot.middle();
        room.id = self.world.cells.get(&grid_of(middle[0], middle[1])).map_or(0, |c| c.id);
        room.background = trial::background(&self.rule.see.day);
        self.doors(spot, &mut room);
        let origin = [middle[0], middle[1], (lowest[2] / 64.0).round() * 64.0];
        for b in &mut room.batches {
            for i in 0..3 {
                b.min[i] -= origin[i];
                b.max[i] -= origin[i];
            }
        }
        for v in &mut room.vertices {
            (0..3).for_each(|i| v.position[i] -= origin[i]);
        }
        Ok(Piece { room, origin, pixels: rough.pixels, rough, spent, sent, textures, seconds: start.elapsed().as_secs_f32() })
    }

    /// The same with what is known from before that it may spend, and with all that nobody sees: for trying what is in it.
    pub(crate) fn quick(&self, spot: &Spot, spent: (u32, usize)) -> Result<Piece, Box<dyn Error + Send + Sync>> {
        let start = Instant::now();
        let Found { mut room, used, sent, rough, .. } = self.fitted(spot, &self.eyes(spot), spent.0, spent.1)?;
        room.collision = Collision::build(&self.solids(spot, rough))?;
        room.textures = used.iter().map(|&u| (*self.index(u, &self.pictures.at(u).image)).clone()).collect();
        Ok(Piece { room, origin: [0.0; 3], pixels: rough.pixels, rough, spent, sent, textures: 0, seconds: start.elapsed().as_secs_f32() })
    }

    /// The least error with which the heaviest look and the whole piece have at most so many triangles, in half powers of two as the levels
    /// of the models. What is small and close to the border is kept, because it would come and go when pieces are exchanged; if that is too
    /// much, it is not, and then more is given up in the order of `GIVE`.
    fn fitted(&self, spot: &Spot, eyes: &[[f32; 3]], budget: u32, whole: usize) -> Result<Found, Box<dyn Error + Send + Sync>> {
        let mut found = None;
        for give in GIVE {
            let (mut low, mut high) = (0, STEPS);
            found = None;
            while low < high || found.is_none() {
                let half = (low + high) / 2;
                let rough = Rough { pixels: LEAST_PIXELS * (half as f32 / 2.0).exp2(), ..give };
                let (mut meshes, whose) = self.meshes(spot, rough);
                let owners: Vec<u32> = whose.iter().map(|w| if self.loose.contains(&w.0) { w.0 } else { 0 }).collect();
                let used = self.renumber(&mut meshes);
                let blank = |&u: &usize| Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha: self.pictures.at(u).alpha };
                let room = Room::build_loose([0.0; 3], 0.0, used.iter().map(blank).collect(), &meshes, &owners, Collision::build(&[])?);
                let sent = heaviest(&room, eyes);
                let fits = sent.0 <= budget && room.triangles() <= whole;
                if fits || half == STEPS {
                    found = Some((fits, Found { room, used, sent, rough, lowest: [0.0; 3] }));
                    high = half;
                } else {
                    low = half + 1;
                }
            }
            if found.as_ref().is_some_and(|f| f.0) {
                break;
            }
        }
        Ok(found.ok_or("no picture of the land")?.1)
    }

    /// Counts the pictures of these meshes from zero, always in the same order, and says which they are.
    fn renumber(&self, meshes: &mut [Mesh]) -> Vec<usize> {
        let mut used: Vec<usize> = meshes.iter().map(|m| m.texture).collect::<BTreeSet<_>>().into_iter().collect();
        used.sort_by_cached_key(|&u| self.pictures.at(u).name.clone());
        let place: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &u)| (u, i)).collect();
        meshes.iter_mut().for_each(|m| m.texture = place[&m.texture]);
        used
    }

    fn index(&self, n: usize, image: &room::Image) -> Arc<Indexed> {
        let key = (n, image.width << 16 | image.height);
        if let Some(i) = self.indexed.lock().unwrap().get(&key) {
            return i.clone();
        }
        let made = Arc::new(image.index(self.pictures.at(n).alpha));
        self.indexed.lock().unwrap().entry(key).or_insert(made).clone()
    }

    /// The parts of a source as they look from the square, those of them that `wanted` says of how far they are.
    fn place(&self, left: Vec<(&Part, f32, Arc<Mesh>)>, at: &Transform, rough: Rough, wanted: impl Fn(f32) -> bool, out: &mut Vec<Mesh>) {
        for (p, far, own) in left {
            if !wanted(far) {
                continue;
            }
            let pixels = rough.pixels;
            let hidden = ground_error(pixels.min(rough.ground), far) + 8.0;
            let places: Vec<[f32; 3]> = own.points.iter().map(|q| at.place(q.position)).collect();
            let triangles: Vec<[u32; 3]> = own.triangles.iter().filter(|t| self.depth(&t.map(|i| places[i as usize])) < hidden).copied().collect();
            if triangles.is_empty() {
                continue;
            }
            let points = own.points.iter().zip(places).map(|(q, position)| {
                let lit = trial::lit(&self.rule.see.day, &p.own, turn(&at.rotation, q.normal));
                Point { position, normal: [0.0; 3], uv: q.uv, color: std::array::from_fn(|i| q.color[i] * lit[i]) }
            });
            out.push(Mesh { texture: own.texture, points: points.collect(), triangles });
        }
    }

    /// Also of which thing each is, 0 for none, and in what way it is there.
    pub(crate) fn meshes(&self, spot: &Spot, rough: Rough) -> (Vec<Mesh>, Vec<(u32, There)>) {
        let pixels = rough.pixels;
        let (game, day) = (self.places.game, &self.rule.see.day);
        let end = self.rule.see.objects * CELL;
        let mut out = trial::ground(game, self.world, spot, &self.rule.see, pixels.min(rough.ground), &self.pictures);
        out.extend(trial::sky(game, self.middle, day, &self.pictures));
        let mut whose = vec![(0, There::Whole); out.len()];
        for (g, cell) in &self.world.cells {
            let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
            if spot.gap(low, low.map(|v| v + CELL)) > end {
                continue;
            }
            for item in cell.items.iter().filter(|i| !self.without.contains(&i.id) && !self.within.contains(&i.id)) {
                let loose = self.loose.contains(&item.id);
                let path = &self.world.models[item.model];
                let t = item.at.translation;
                if let Some((size, file)) = self.world.trees.get(path) {
                    if spot.gap([t[0], t[1]], [t[0], t[1]]) < end {
                        let Some(picture) = self.pictures.get(game, file, room::Alpha::Cutout, 64) else { continue };
                        out.push(trial::crossed(&t, size.map(|s| s * item.at.scale), picture, day));
                        whose.push((item.id, There::Card));
                    }
                    continue;
                }
                let Some(s) = self.with.get(&item.id).or(self.sources[item.model].as_ref()) else { continue };
                let m = item.at.place(std::array::from_fn(|i| (s.low[i] + s.high[i]) / 2.0));
                let long = length(s.low, s.high) * item.at.scale;
                let far = (spot.gap([m[0], m[1]], [m[0], m[1]]) - long / 2.0).max(self.rule.near);
                let size = long * FOCAL / far;
                let within_reach = loose && spot.gap([m[0], m[1]], [m[0], m[1]]) < IN_REACH;
                if !within_reach && size < trial::LEAST || far > end + long {
                    continue;
                }
                let left = if !within_reach && s.is_card(size, far, rough) { None } else { Some(s.left(&self.rule, &item.at, spot, rough)) };
                let Some(left) = left.filter(|l| within_reach || !(BESIDE..end).contains(&far) || s.is_there(l)) else {
                    // Crossed, not turned to somebody: so it is the same in every piece.
                    out.push(trial::card(&item.at, s.low, s.high, s.portrait(game, path, &self.pictures, day), day));
                    whose.push((item.id, There::Card));
                    continue;
                };
                self.place(left, &item.at, rough, |far| far < end, &mut out);
                if within_reach && out.len() == whose.len() {
                    out.extend(self.at_least(s, &item.at));
                }
                whose.resize(out.len(), (item.id, There::Whole));
            }
        }
        for b in &self.blocks {
            self.place(b.left(&self.rule, &Transform::IDENTITY, spot, rough), &Transform::IDENTITY, rough, |far| far >= end && far < self.rule.see.blocks * CELL, &mut out);
        }
        whose.resize(out.len(), (0, There::Whole));
        (out, whose)
    }

    /// The largest part of a thing of which nothing else would be left, though somebody can stand before it.
    fn at_least(&self, s: &Source, at: &Transform) -> Option<Mesh> {
        let p = s.parts.iter().max_by(|a, b| area(&a.mesh).total_cmp(&area(&b.mesh)))?;
        let own = (1..8).map(|n| p.reduced(p.long / (1 << n) as f32, 1.0)).find(|m| !m.triangles.is_empty())?;
        let points = own.points.iter().map(|q| {
            let lit = trial::lit(&self.rule.see.day, &p.own, turn(&at.rotation, q.normal));
            Point { position: at.place(q.position), normal: [0.0; 3], uv: q.uv, color: std::array::from_fn(|i| q.color[i] * lit[i]) }
        });
        Some(Mesh { texture: own.texture, points: points.collect(), triangles: own.triangles.clone() })
    }

    /// What one can stand on and run into: the same triangles in every piece that has them.
    /// What carries and stops people. Rocks in the game are up to 60 units larger or smaller than what is solid of them, so here they are
    /// as solid as they are drawn.
    fn solids(&self, spot: &Spot, rough: Rough) -> Vec<Triangle> {
        let mut out = vec![];
        let gap = |t: &Triangle| {
            let b = |i: usize, f: fn(f32, f32) -> f32| f(f(t[0][i], t[1][i]), t[2][i]);
            spot.gap([b(0, f32::min), b(1, f32::min)], [b(0, f32::max), b(1, f32::max)])
        };
        for (g, cell) in &self.world.cells {
            let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
            let far = spot.gap(low, low.map(|v| v + CELL));
            // Things may reach out of the cell they are counted in.
            if far <= self.rule.reach + CELL {
                let near = |t: &Triangle| gap(t) <= self.rule.reach && self.depth(t) < 64.0;
                for item in cell.items.iter().filter(|i| !self.without.contains(&i.id) && !self.loose.contains(&i.id)) {
                    let Some(s) = &self.sources[item.model] else { continue };
                    let mut own = vec![];
                    if s.rock && !s.solid.is_empty() {
                        for (_, _, m) in s.left(&self.rule, &item.at, spot, rough) {
                            own.extend(m.triangles.iter().map(|t| t.map(|i| item.at.place(m.points[i as usize].position))));
                        }
                    }
                    if own.is_empty() {
                        own.extend(s.solid.iter().map(|t| t.map(|p| item.at.place(p))));
                    }
                    out.extend(own.into_iter().filter(near));
                }
                out.extend(cell.walls.iter().copied().filter(near));
            }
            let Some(h) = cell.land.as_ref().and_then(|l| l.heights.as_ref()).filter(|_| far <= GROUND_REACH) else { continue };
            let at = |i: usize, j: usize| [low[0] + i as f32 * 128.0, low[1] + j as f32 * 128.0, h[j * SIDE + i]];
            for (px, py) in (0..SIDE - 1).step_by(PATCH).flat_map(|y| (0..SIDE - 1).step_by(PATCH).map(move |x| (x, y))) {
                let (a, b) = (at(px, py), at(px + PATCH, py + PATCH));
                let far = spot.gap([a[0], a[1]], [b[0], b[1]]);
                let step = if far > GROUND_REACH { continue } else if far <= self.rule.reach / 2.0 { 1 } else if far <= self.rule.reach { 2 } else { 4 };
                for (i, j) in (py..py + PATCH).step_by(step).flat_map(|j| (px..px + PATCH).step_by(step).map(move |i| (i, j))) {
                    out.push([at(i, j), at(i + step, j), at(i + step, j + step)]);
                    out.push([at(i, j), at(i + step, j + step), at(i, j + step)]);
                }
            }
        }
        out
    }

    fn doors(&self, spot: &Spot, room: &mut Room) {
        for cell in self.world.cells.iter().filter(|(g, _)| spot.gap([g.0 as f32 * CELL, g.1 as f32 * CELL], [(g.0 + 1) as f32 * CELL, (g.1 + 1) as f32 * CELL]) < self.rule.reach).map(|c| c.1) {
            for d in &cell.doors {
                if spot.gap([d.at[0], d.at[1]], [d.at[0], d.at[1]]) > self.rule.reach {
                    continue;
                }
                let Some(way) = self.places.way(d.id) else { continue };
                let Some(to) = self.places.cell_of(way.door).filter(|c| c.interior) else { continue };
                let there = convert::centre(&self.places.placed(to.id));
                // The middle of its model: many doors turn about their edge.
                let own = d.item.map(|i| &cell.items[i]).and_then(|i| Some((i, self.sources[i.model].as_ref()?)));
                let at = own.map_or(d.at, |(i, s)| i.at.place(std::array::from_fn(|k| (s.low[k] + s.high[k]) / 2.0)));
                room.doors.push(Door { at, target: to.id, arrival: std::array::from_fn(|i| way.feet[i] - there[i]), yaw: convert::yaw(&way) });
            }
        }
    }
}

/// A piece while it is made: its pictures by their numbers in all of them, what is sent of it, and the lowest solid point.
struct Found {
    room: Room,
    used: Vec<usize>,
    sent: (u32, usize),
    rough: Rough,
    lowest: [f32; 3],
}

/// What is given up, one after the other, until a piece fits: leaves first, landmarks last.
const GIVE: [Rough; 13] = {
    let all = Rough { pixels: 0.0, close: CLOSE, worth: 0.0, plants: 1.0, cards: 1.0, thin: 1, near: 1.0, ground: MOST_GROUND };
    let far = Rough { close: 0.0, ..all };
    let few = Rough { thin: 2, ground: MOST_GROUND * 1.25, worth: 100.0, cards: 1.4, ..far };
    let bare = Rough { thin: 3, plants: 1.5, cards: 2.0, ground: MOST_GROUND * 1.5, ..few };
    let last = Rough { worth: 6000.0, thin: 4, plants: 2.0, cards: 4.0, ..bare };
    [
        all,
        far,
        Rough { thin: 2, worth: 50.0, ..far },
        few,
        Rough { worth: 200.0, ..few },
        Rough { worth: 300.0, ..bare },
        Rough { worth: 500.0, ..bare },
        Rough { worth: 900.0, cards: 2.5, ..bare },
        Rough { worth: 2000.0, cards: 3.0, ..bare },
        Rough { worth: 6000.0, cards: 3.0, ..bare },
        Rough { near: 1.3, ..last },
        Rough { near: 1.8, ..last },
        Rough { near: 3.0, worth: 20_000.0, ground: MOST_GROUND * 2.5, ..last },
    ]
};
/// The ground may be wrong by this many pixels, however little else is right, while there is room.
const MOST_GROUND: f32 = 12.0;

/// In what way a thing is in a piece: with its own parts, or as two crossed pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum There {
    Whole,
    Card,
}

/// How coarse a piece may be: the error in pixels, how far from the square small things are kept, and which walls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rough {
    pixels: f32,
    close: f32,
    /// Square pixels that a wall with its whole picture, or a long thin part, must show for each triangle it costs.
    worth: f32,
    /// How many times larger than `trial::PLANT` a plant must look to have leaves.
    plants: f32,
    /// The same for other things and `CARD`, but not for buildings: a card has no corners.
    cards: f32,
    /// Only one leaf in so many is there, but larger.
    thin: usize,
    /// How many times more than `NEAR` and `ROAD` say surfaces close by may be wrong.
    near: f32,
    /// The most pixels by which the ground may be wrong.
    ground: f32,
}

/// How the textures are seen from these places, all around. What hides nothing, leaves and fences, counts as far as it could be seen.
fn seen(room: &Room, eyes: &[[f32; 3]]) -> Vec<texture::Seen> {
    /// Pixels of the picture for one of those that `weigh` counts: 160 a side for a quarter of the way around.
    const PIXEL: f32 = (FOCAL / 80.0) * (FOCAL / 80.0);
    /// This much of what could be seen counts for places between these ones.
    const BETWEEN: f32 = 0.02;
    // Of each batch: its surface, and how long one whole texture is on it.
    let sizes: Vec<(f32, f32)> = room.batches.iter().map(|b| {
        let (mut surface, mut whole) = (0.0, 0.0);
        for t in room.vertices[b.first as usize..][..b.count as usize].as_chunks::<3>().0 {
            let [u, v]: [[f32; 3]; 2] = [1, 2].map(|k| std::array::from_fn(|i| t[k].position[i] - t[0].position[i]));
            surface += (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt() / 2.0;
            let [u, v]: [[f32; 2]; 2] = [1, 2].map(|k| std::array::from_fn(|i| t[k].uv[i] - t[0].uv[i]));
            whole += (u[0] * v[1] - u[1] * v[0]).abs() / 2.0;
        }
        (surface, (surface / whole.max(1e-6)).sqrt())
    }).collect();
    let weights: Vec<Vec<u32>> = eyes.par_iter().map(|&e| room::visible::weigh(room, e)).collect();
    let mut out = vec![texture::Seen::default(); room.textures.len()];
    for (eye, weights) in eyes.iter().zip(&weights) {
        for ((b, &(surface, long)), &n) in room.batches.iter().zip(&sizes).zip(weights) {
            let near = (0..3).map(|i| (b.min[i] - eye[i]).max(eye[i] - b.max[i]).max(0.0).powi(2)).sum::<f32>().sqrt().max(100.0);
            let middle = length(*eye, std::array::from_fn(|i| (b.min[i] + b.max[i]) / 2.0)).max(100.0);
            let far = (near * middle).sqrt();
            let could = surface / 2.0 * (FOCAL / far).powi(2);
            let hides = room.textures[b.texture as usize].alpha == room::Alpha::Opaque;
            let pixels = if hides { n as f32 * PIXEL } else if n > 0 { could } else { 0.0 };
            out[b.texture as usize].add(pixels + could * BETWEEN, long * FOCAL / far);
        }
    }
    out
}

/// What is sent in the heaviest view from these places: triangles, and the batches of that view.
fn heaviest(room: &Room, eyes: &[[f32; 3]]) -> (u32, usize) {
    eyes.iter().map(|&eye| most_sent(room, eye, [0.0; 3], WAYS)).max().unwrap_or_default()
}

pub const SECTOR: usize = 2048;
const HEADER: usize = 96;
const VERSION: u32 = 3;
const ENTRY: usize = 32;

/// What `LANDnn.DAT` says of all pieces, written once they are known.
pub struct Index {
    pub low: [f32; 2],
    pub side: f32,
    pub size: [u32; 2],
    pub reach: f32,
    pub start: ([f32; 3], f32),
    /// On people and things that move.
    pub light: room::Spot,
    /// Sector, bytes and origin of each square's piece, x first; bytes 0: none.
    pub pieces: Vec<(u32, u32, [f32; 3])>,
    /// The most that any piece has: bytes, batches, vertices, textures, changes of texture.
    pub most: [u32; 5],
    /// The sector of the next piece.
    pub next: u32,
}

/// What the index has to know of a piece, as `Index::most`.
pub struct Counts(pub [u32; 5]);

impl Counts {
    #[must_use]
    pub fn of(room: &Room, bytes: usize) -> Counts {
        let changes = (0..room.batches.len()).filter(|&i| i == 0 || room.batches[i].texture != room.batches[i - 1].texture).count();
        Counts([bytes, room.batches.len(), room.vertices.len(), room.textures.len(), changes].map(|v| v as u32))
    }
}

impl Index {
    pub fn sectors(count: usize) -> u32 {
        (HEADER + count * ENTRY).div_ceil(SECTOR) as u32
    }
    /// The next piece in the file.
    pub fn add(&mut self, square: usize, counts: &Counts, origin: [f32; 3]) {
        self.most.iter_mut().zip(counts.0).for_each(|(m, v)| *m = (*m).max(v));
        self.pieces[square] = (self.next, counts.0[0], origin);
        self.next += counts.0[0].div_ceil(SECTOR as u32);
    }
    pub fn write(&self) -> Vec<u8> {
        let mut w = b"LAND".to_vec();
        let u = |w: &mut Vec<u8>, v: &[u32]| w.extend(v.iter().flat_map(|v| v.to_le_bytes()));
        let f = |w: &mut Vec<u8>, v: &[f32]| w.extend(v.iter().flat_map(|v| v.to_le_bytes()));
        u(&mut w, &[VERSION, Index::sectors(self.pieces.len()) * SECTOR as u32, self.size[0], self.size[1]]);
        f(&mut w, &[self.low[0], self.low[1], self.side, self.reach]);
        f(&mut w, &self.start.0);
        f(&mut w, &[self.start.1]);
        u(&mut w, &self.most);
        w.resize(HEADER - 20, 0);
        w.extend(room::file::spot(&self.light));
        w.resize(HEADER, 0);
        for (sector, bytes, origin) in &self.pieces {
            u(&mut w, &[*sector, *bytes]);
            f(&mut w, origin);
            u(&mut w, &[0; 3]);
        }
        w.resize(Index::sectors(self.pieces.len()) as usize * SECTOR, 0);
        w
    }
}

/// Which land is cut into squares, and where to start.
#[derive(Debug, Clone)]
pub struct Cut {
    pub low: (i32, i32),
    pub high: (i32, i32),
    /// The squares' corners lie this much beside the cells' corners.
    pub shift: [f32; 2],
    pub side: f32,
    pub start: ([f32; 2], f32),
    /// Only this many squares, those nearest to the start; 0: all.
    pub only: usize,
}

impl Cut {
    pub fn across(&self) -> usize {
        self.size()[0] as usize
    }
    pub(crate) fn low(&self) -> [f32; 2] {
        // A square more on that side when they are moved, so that no land is lost.
        let low = [self.low.0 as f32 * CELL, self.low.1 as f32 * CELL];
        std::array::from_fn(|i| low[i] + self.shift[i] - if self.shift[i] > 0.0 { self.side } else { 0.0 })
    }
    fn size(&self) -> [u32; 2] {
        let (low, high) = (self.low(), [(self.high.0 + 1) as f32 * CELL, (self.high.1 + 1) as f32 * CELL]);
        std::array::from_fn(|i| ((high[i] - low[i]) / self.side).ceil() as u32)
    }
    #[must_use]
    pub fn spot(&self, i: usize) -> Spot {
        let (low, across) = (self.low(), self.size()[0]);
        let at = [low[0] + (i as u32 % across) as f32 * self.side, low[1] + (i as u32 / across) as f32 * self.side];
        Spot { low: at, high: at.map(|v| v + self.side) }
    }
    /// The square a place is in.
    #[must_use]
    pub fn square(&self, at: [f32; 2]) -> Option<usize> {
        let (low, size) = (self.low(), self.size());
        let at: [f32; 2] = std::array::from_fn(|i| ((at[i] - low[i]) / self.side).floor());
        (at[0] >= 0.0 && at[1] >= 0.0 && at[0] < size[0] as f32 && at[1] < size[1] as f32).then(|| at[1] as usize * size[0] as usize + at[0] as usize)
    }
    /// The squares where somebody can be, in the order in which they lie in the file: along a curve that keeps neighbours
    /// together on the disc. And where one stands at the start.
    pub fn plan(&self, land: &Land) -> Result<(Vec<usize>, [f32; 3]), Box<dyn Error>> {
        let size = self.size();
        let mut wanted: Vec<usize> = (0..(size[0] * size[1]) as usize).filter(|&i| land.reached(&self.spot(i))).collect();
        if self.only > 0 {
            let far = |i: usize| self.spot(i).gap(self.start.0, self.start.0);
            wanted.sort_by(|&a, &b| far(a).total_cmp(&far(b)).then(a.cmp(&b)));
            wanted.truncate(self.only);
        }
        wanted.sort_by_key(|&i| curve(i as u32 % size[0], i as u32 / size[0]));
        let [x, y] = self.start.0;
        let floors = land.world.cells.get(&grid_of(x, y)).map_or(&[][..], |c| &c.floors);
        let feet = floors.iter().copied().min_by(|a, b| (a[0] - x).hypot(a[1] - y).total_cmp(&(b[0] - x).hypot(b[1] - y))).ok_or("nobody can stand at the start")?;
        Ok((wanted, feet))
    }
    /// An index without pieces.
    #[must_use]
    pub fn index(&self, reach: f32, feet: [f32; 3], light: room::Spot) -> Index {
        let size = self.size();
        Index { low: self.low(), side: self.side, size, reach, start: (feet, self.start.1), light, pieces: vec![(0, 0, [0.0; 3]); (size[0] * size[1]) as usize], most: [0; 5], next: Index::sectors((size[0] * size[1]) as usize) }
    }
}

/// Makes all pieces and writes the file. `say` is told a line about each.
pub fn write(land: &Land, cut: &Cut, file: &std::path::Path, say: impl Fn(String) + Sync) -> Result<(), Box<dyn Error>> {
    use std::io::{Seek, SeekFrom, Write};
    let (wanted, feet) = cut.plan(land)?;
    let mut index = cut.index(land.rule.reach, feet, trial::on_people(&land.rule.see.day));
    let across = index.size[0];
    let mut out = std::fs::File::create(file)?;
    out.seek(SeekFrom::Start(u64::from(index.next) * SECTOR as u64))?;
    let (done, mut over) = (AtomicUsize::new(0), 0);
    // A few at a time, so that they do not all lie in memory.
    for some in wanted.chunks(16) {
        let made: Vec<(usize, Piece, Vec<u8>)> = some
            .par_iter()
            .map(|&i| {
                let p = land.piece(&cut.spot(i)).map_err(|e| format!("square {i}: {e}"))?;
                let data = p.room.write();
                say(format!(
                    "{},{},{:.2},{},{},{},{:.1},{},{},{},{},{}",
                    i as u32 % across, i as u32 / across, p.seconds, data.len() / 1024, p.room.triangles(), p.room.batches.len(), p.pixels, p.sent.0, p.sent.1, p.room.textures.len(), p.textures / 1024, p.room.collision.triangles.len()
                ));
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                eprint!("\r{n} of {} pieces", wanted.len());
                Ok((i, p, data))
            })
            .collect::<Result<_, String>>()?;
        for (i, p, data) in made {
            over += usize::from(p.sent.0 > land.rule.budget);
            index.add(i, &Counts::of(&p.room, data.len()), p.origin);
            out.write_all(&data)?;
            out.write_all(&vec![0; data.len().next_multiple_of(SECTOR) - data.len()])?;
        }
    }
    eprintln!();
    out.rewind()?;
    out.write_all(&index.write())?;
    println!("{} of {} squares of {}; {} MiB; at most {} KiB, {} batches, {} triangles, {} textures; {over} send more than {}", wanted.len(), index.pieces.len(), cut.side, index.next as usize * SECTOR / 1048576, index.most[0] / 1024, index.most[1], index.most[2] / 3, index.most[3], land.rule.budget);
    Ok(())
}

/// A picture from `eye` in the world as somebody sees it who has that piece.
pub fn look((room, origin): &(Room, [f32; 3]), eye: [f32; 3], yaw: f32, pitch: f32) -> Vec<u8> {
    preview::draw(room, &preview::Camera { eye: std::array::from_fn(|i| eye[i] - origin[i]), yaw, pitch }).0
}

pub fn look_through((room, origin): &(Room, [f32; 3]), eye: [f32; 3], yaw: f32, pitch: f32, lens: preview::Lens) -> Vec<u8> {
    preview::draw_through(room, &preview::Camera { eye: std::array::from_fn(|i| eye[i] - origin[i]), yaw, pitch }, lens)
}

/// Pictures in rows of `across`.
pub fn save(file: &std::path::Path, pictures: &[Vec<u8>], across: usize) -> Result<(), Box<dyn Error>> {
    let (w, h) = (preview::WIDTH, preview::HEIGHT);
    let down = pictures.len().div_ceil(across);
    let mut all = vec![0; w * across * h * down * 3];
    for (n, p) in pictures.iter().enumerate() {
        for y in 0..h {
            let at = ((n / across * h + y) * w * across + n % across * w) * 3;
            all[at..at + w * 3].copy_from_slice(&p[y * w * 3..][..w * 3]);
        }
    }
    let mut e = png::Encoder::new(std::fs::File::create(file)?, (w * across) as u32, (h * down) as u32);
    e.set_color(png::ColorType::Rgb);
    Ok(e.write_header()?.write_image_data(&all)?)
}

/// What changes when the piece of one side of a border takes the place of the other side's.
pub fn borders(land: &Pieces, picture: &std::path::Path, table: &std::path::Path) -> Result<(), Box<dyn Error>> {
    const LOOKS: usize = 8;
    const RINGS: [f32; 5] = [600.0, 1500.0, 4000.0, 10_000.0, f32::MAX];
    struct View {
        at: [f32; 3],
        yaw: f32,
        changed: f32,
        step: f32,
        rings: [f32; 5],
        pictures: [Vec<u8>; 2],
    }
    let plainly = |p: &[u8], q: &[u8]| p.iter().zip(q).map(|(p, q)| u32::from(p.abs_diff(*q))).sum::<u32>() > 60;
    let mut spots = vec![];
    for (&(x, y), a) in &land.all {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let Some(b) = land.all.get(&(x + dx, y + dy)) else { continue };
            for part in [0.25, 0.5, 0.75] {
                let p = [land.low[0] + (x as f32 + if dx == 1 { 1.0 } else { part }) * land.side, land.low[1] + (y as f32 + if dy == 1 { 1.0 } else { part }) * land.side];
                if let Some(z) = floor(a, p[0], p[1]) {
                    spots.push((a, b, [p[0], p[1], z + 114.0]));
                }
            }
        }
    }
    let mut views: Vec<View> = spots
        .par_iter()
        .flat_map_iter(|&(a, b, at)| {
            (0..LOOKS).map(move |i| {
                let yaw = i as f32 * std::f32::consts::TAU / LOOKS as f32;
                let draw = |(room, origin): &(Room, [f32; 3])| preview::draw_deep(room, &preview::Camera { eye: std::array::from_fn(|i| at[i] - origin[i]), yaw, pitch: 0.0 });
                let (one, other) = (draw(a), draw(b));
                let mut rings = [0.0; 5];
                let share = 100.0 / one.1.len() as f32;
                for (i, (p, q)) in one.0.chunks(3).zip(other.0.chunks(3)).enumerate() {
                    if plainly(p, q) {
                        let far = 1.0 / one.1[i].max(other.1[i]).max(1e-9);
                        rings[RINGS.iter().position(|r| far <= *r).unwrap_or(4)] += share;
                    }
                }
                let changed = rings.iter().sum();
                // The same measure for a step ahead within one piece: that much changes with every picture while one walks.
                let on = preview::draw(&a.0, &preview::Camera { eye: [at[0] - a.1[0] + 7.7 * yaw.cos(), at[1] - a.1[1] + 7.7 * yaw.sin(), at[2] - a.1[2]], yaw, pitch: 0.0 }).0;
                let step = share * one.0.chunks(3).zip(on.chunks(3)).filter(|(p, q)| plainly(p, q)).count() as f32;
                View { at, yaw, changed, step, rings, pictures: if changed > 12.0 { [one.0, other.0] } else { Default::default() } }
            })
        })
        .collect();
    views.sort_by(|a, b| b.changed.total_cmp(&a.changed));
    let at = |part: f32| views[((views.len() - 1) as f32 * (1.0 - part)) as usize].changed;
    let mean = |f: &dyn Fn(&View) -> f32| views.iter().map(f).sum::<f32>() / views.len() as f32;
    println!("{} views from {} places: dots that change plainly: median {:.1}%, mean {:.1}, 90% {:.1}, 95% {:.1}, most {:.1}", views.len(), spots.len(), at(0.5), mean(&|v| v.changed), at(0.9), at(0.95), at(1.0));
    println!("a step of 7.7 units within a piece: mean {:.1}%", mean(&|v| v.step));
    println!("of the mean, by distance to 600 / 1500 / 4000 / 10000 / beyond: {}", (0..5).map(|k| format!("{:.2}", mean(&|v| v.rings[k]))).collect::<Vec<_>>().join(" / "));
    let mut lines = vec!["x,y,z,degrees,changed,600,1500,4000,10000,beyond".to_string()];
    lines.extend(views.iter().map(|v| format!("{:.0},{:.0},{:.0},{:.0},{:.1},{}", v.at[0], v.at[1], v.at[2], v.yaw.to_degrees(), v.changed, v.rings.map(|r| format!("{r:.1}")).join(","))));
    std::fs::write(table, lines.join("\n"))?;
    let worst: Vec<Vec<u8>> = [0, views.len() / 50, views.len() / 20, views.len() / 10].iter().filter(|&&i| !views[i].pictures[0].is_empty()).flat_map(|&i| views[i].pictures.clone()).collect();
    if !worst.is_empty() {
        save(picture, &worst, 2)?;
    }
    Ok(())
}

pub type Shown = (Room, [f32; 3]);

/// Where somebody can walk over a border, both ways: the piece they come from, the next one, the eye on the border, the way.
pub(crate) fn crossings(land: &Pieces) -> Vec<(&Shown, &Shown, [f32; 3], [f32; 2])> {
    let mut spots = vec![];
    for (&(x, y), a) in &land.all {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let Some(b) = land.all.get(&(x + dx, y + dy)) else { continue };
            let p = [land.low[0] + (x as f32 + if dx == 1 { 1.0 } else { 0.5 }) * land.side, land.low[1] + (y as f32 + if dy == 1 { 1.0 } else { 0.5 }) * land.side];
            let way = [dx as f32, dy as f32];
            // Only where one can walk, not over a rock.
            let level = [-100.0f32, -50.0, 0.0, 50.0, 100.0].map(|far| floor(a, p[0] + way[0] * far, p[1] + way[1] * far).unwrap_or(f32::MAX));
            if level.windows(2).any(|w| (w[0] - w[1]).abs() > 40.0) {
                continue;
            }
            spots.extend(floor(a, p[0], p[1]).into_iter().flat_map(|z| [(a, b, way), (b, a, way.map(|v| -v))].map(|(from, to, way)| (from, to, [p[0], p[1], z + 114.0], way))));
        }
    }
    spots
}

/// Triangles and batches that the engine sends of a piece: `room_batches` in runtime/core/chain.cpp with the edges of `view_screen`, and
/// only what can be seen from there. `origin`: what the places of the batches are counted from.
pub fn sent(room: &Room, eye: [f32; 3], origin: [f32; 3], yaw: f32, pitch: f32) -> (u32, usize) {
    let set = room.visible.as_ref().and_then(|v| v.at(std::array::from_fn(|i| eye[i] + origin[i])));
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    let (ahead, right, up) = ([cy * cp, sy * cp, sp], [sy, -cy, 0.0], [-cy * sp, -sy * sp, cp]);
    // 75 degrees across. `FOCAL` is another number, for errors.
    const KX: f32 = 1.0 / 0.767_327;
    const KY: f32 = KX * 4.0 / 3.0;
    let (kx, ky) = (KX, KY);
    let planes: [[f32; 3]; 5] = std::array::from_fn(|p| std::array::from_fn(|i| ahead[i] + [0.0, kx, -kx, 0.0, 0.0][p] * right[i] + [0.0, 0.0, 0.0, ky, -ky][p] * up[i]));
    let shows = |b: &room::Batch| planes.iter().all(|n| (0..3).map(|k| n[k] * (if n[k] > 0.0 { b.max[k] } else { b.min[k] } - eye[k])).sum::<f32>() >= 0.0);
    let known = |i: usize| set.is_none_or(|s| s[i / 8] >> (i % 8) & 1 == 1);
    room.batches.iter().enumerate().filter(|(i, b)| known(*i) && shows(b)).fold((0, 0), |n, (_, b)| (n.0 + b.count / 3, n.1 + 1))
}

/// The most that is sent from one place, whichever way one looks: `ways` around, and up and down.
pub fn most_sent(room: &Room, eye: [f32; 3], origin: [f32; 3], ways: usize) -> (u32, usize) {
    let looks = (0..ways).flat_map(|w| PITCHES.map(|p| (w as f32 * std::f32::consts::TAU / ways as f32, p)));
    looks.map(|(yaw, pitch)| sent(room, eye, origin, yaw, pitch)).max().unwrap_or_default()
}
const PITCHES: [f32; 5] = [-0.8, -0.4, -0.15, 0.0, 0.25];

/// How many triangles the land alone sends: on the walks over its borders, all over its squares, and around `places`.
pub fn loads(land: &Pieces, places: &[[f32; 2]]) {
    let say = |name: &str, mut all: Vec<(u32, [f32; 2])>| {
        all.sort_by_key(|n| n.0);
        let Some(last) = all.last() else { return println!("{name}: nobody can stand there") };
        println!("{name}: {} places, median {}, 95 of 100 {}, at most {} at {:.0} {:.0}", all.len(), all[all.len() / 2].0, all[(all.len() - 1) * 95 / 100].0, last.0, last.1[0], last.1[1]);
    };
    let from = |piece: &Shown, at: [f32; 3], ways| (most_sent(&piece.0, std::array::from_fn(|i| at[i] - piece.1[i]), piece.1, ways).0, [at[0], at[1]]);
    let walks = crossings(land).par_iter().flat_map_iter(|&(a, b, at, way)| {
        [-40.0f32, 24.0, 100.0].map(|far| from(if far < 24.0 { a } else { b }, [at[0] + way[0] * far, at[1] + way[1] * far, at[2]], 64))
    }).collect();
    say("walks over borders", walks);
    let standing = |piece: &Shown, x: f32, y: f32| floor(piece, x, y).map(|z| from(piece, [x, y, z + 114.0], 48));
    const GRID: usize = 7;
    let all = land.all.par_iter().flat_map_iter(|(&(x, y), piece)| {
        (0..GRID * GRID).filter_map(move |k| standing(piece, land.low[0] + (x as f32 + (k % GRID) as f32 / 6.0) * land.side, land.low[1] + (y as f32 + (k / GRID) as f32 / 6.0) * land.side))
    }).collect();
    say("everywhere", all);
    for p in places {
        let near = (0..81).into_par_iter().filter_map(|k| {
            let at = [p[0] + (k % 9) as f32 * 150.0 - 600.0, p[1] + (k / 9) as f32 * 150.0 - 600.0];
            standing(land.at(at[0], at[1])?, at[0], at[1])
        }).collect();
        say(&format!("around {:.0} {:.0}", p[0], p[1]), near);
    }
}

/// How strongly the last shown picture lies over each of the first ones after an exchange: `FADE` in runtime/core/chain.h, in 128ths.
pub const FADE: [u8; 8] = [84, 77, 69, 60, 49, 37, 25, 12];

/// What somebody sees who walks over a border at 230 units a second while the pieces are exchanged: how many dots change plainly from
/// one picture to the next that would not on an ordinary step, without and with the last picture over the new ones.
/// With `chosen`, a file of fewer pieces with which rules were chosen, only the walks that are not in it count.
pub fn fades(land: &Pieces, picture: &std::path::Path, chosen: Option<&Pieces>) -> Result<(), Box<dyn Error>> {
    const STEP: f32 = 230.0 / 29.97;
    const BEFORE: usize = 2;
    let plainly = |p: &[u8], q: &[u8]| p.iter().zip(q).map(|(p, q)| u32::from(p.abs_diff(*q))).sum::<u32>() > 60;
    let mut spots = crossings(land);
    let known = |at: &[f32; 3], way: &[f32; 2]| chosen.is_some_and(|c| [-9.0, 9.0].iter().all(|far| c.at(at[0] + way[0] * far, at[1] + way[1] * far).is_some()));
    spots.retain(|(_, _, at, way)| !known(at, way));
    struct Walk {
        most: [f32; 2],
        spot: usize,
        aside: f32,
    }
    // The pictures of all walks would fill the PC's memory: they are made again for the few that are shown.
    let walk = |spot: usize, aside: f32| {
        let (from, to, at, way) = spots[spot];
        let yaw = way[1].atan2(way[0]) + aside;
        let see = |piece: &(Room, [f32; 3]), k: usize| {
            let far = 24.0 + (k as f32 - BEFORE as f32) * STEP;
            look(piece, [at[0] + way[0] * far, at[1] + way[1] * far, at[2]], yaw, 0.0)
        };
        let all = BEFORE + FADE.len() + 1;
        let new: Vec<Vec<u8>> = (0..all).map(|k| see(to, k)).collect();
        let bare: Vec<Vec<u8>> = (0..all).map(|k| if k < BEFORE { see(from, k) } else { new[k].clone() }).collect();
        let mut shown = bare[..BEFORE].to_vec();
        for k in BEFORE..all {
            let over = FADE.get(k - BEFORE).map_or(0, |f| i32::from(*f));
            let last = shown.last().unwrap();
            shown.push(bare[k].iter().zip(last).map(|(n, l)| (i32::from(*n) + (i32::from(*l) - i32::from(*n)) * over / 128) as u8).collect());
        }
        let beyond = |s: &[Vec<u8>]| {
            (BEFORE..all).map(|k| {
                let dots = s[k].chunks(3).zip(s[k - 1].chunks(3)).zip(new[k].chunks(3).zip(new[k - 1].chunks(3)));
                100.0 * dots.filter(|((p, q), (n, l))| plainly(p, q) && !plainly(n, l)).count() as f32 / (new[k].len() / 3) as f32
            }).fold(0.0, f32::max)
        };
        (Walk { most: [beyond(&bare), beyond(&shown)], spot, aside }, shown)
    };
    let mut walks: Vec<Walk> = (0..spots.len()).into_par_iter().flat_map_iter(|i| [-0.8f32, 0.0, 0.4, 1.6].map(|aside| walk(i, aside).0)).collect();
    for (i, name) in ["at once", "with the last picture over it"].into_iter().enumerate() {
        walks.sort_by(|a, b| b.most[i].total_cmp(&a.most[i]));
        let at = |part: f32| walks[((walks.len() - 1) as f32 * (1.0 - part)) as usize].most[i];
        println!("{} walks over {} borders, {name}: dots that change plainly and would not on a step: median {:.2}%, 90% {:.2}, 95% {:.2}, most {:.2}; at most 3% in {:.1}% of them", walks.len(), spots.len() / 2, at(0.5), at(0.9), at(0.95), at(1.0), 100.0 * walks.iter().filter(|w| w.most[i] <= 3.0).count() as f32 / walks.len() as f32);
    }
    // Two rows of four for each: the worst, one in twenty, one in two.
    let rows: Vec<Vec<u8>> = [0, walks.len() / 20, walks.len() / 2].iter().flat_map(|&i| walk(walks[i].spot, walks[i].aside).1.into_iter().skip(1).take(8)).collect();
    save(picture, &rows, 4)
}

/// The place of a square along Hilbert's curve.
pub fn curve(mut x: u32, mut y: u32) -> u32 {
    let (mut d, mut s) = (0, 1 << 15);
    while s > 0 {
        let (rx, ry) = (u32::from(x & s > 0), u32::from(y & s > 0));
        d = d << 2 | (3 * rx) ^ ry;
        if ry == 0 {
            if rx == 1 {
                (x, y) = ((s * 2 - 1).wrapping_sub(x & (s * 2 - 1)), (s * 2 - 1).wrapping_sub(y & (s * 2 - 1)));
            }
            (x, y) = (y, x);
        }
        s >>= 1;
    }
    d
}

/// A finished file.
pub struct Pieces {
    pub low: [f32; 2],
    pub side: f32,
    pub all: BTreeMap<(i32, i32), (Room, [f32; 3])>,
}

impl Pieces {
    pub fn read(file: &std::path::Path) -> Result<Pieces, Box<dyn Error>> {
        Pieces::of(&std::fs::read(file)?)
    }
    pub fn of(d: &[u8]) -> Result<Pieces, Box<dyn Error>> {
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        let f = |at: usize| f32::from_bits(u(at));
        if d.len() < HEADER || &d[..4] != b"LAND" {
            return Err("not a file of land".into());
        }
        if u(4) != VERSION {
            return Err(format!("a file of land of version {}, not {VERSION}", u(4)).into());
        }
        let across = u(12);
        let mut all = BTreeMap::new();
        for i in 0..across * u(16) {
            let e = HEADER + i as usize * ENTRY;
            let (at, bytes) = (u(e) as usize * SECTOR, u(e + 4) as usize);
            if bytes > 0 {
                let packed = u(e + 20) as usize;
                let piece = d.get(at..at + if packed > 0 { packed } else { bytes }).ok_or("a piece past the end")?;
                let piece = if packed > 0 { pack::unpack(piece)? } else { piece.to_vec() };
                all.insert(((i % across) as i32, (i / across) as i32), (Room::read(&piece)?, std::array::from_fn(|k| f(e + 8 + k * 4))));
            }
        }
        Ok(Pieces { low: [f(20), f(24)], side: f(28), all })
    }
    pub fn at(&self, x: f32, y: f32) -> Option<&(Room, [f32; 3])> {
        self.all.get(&(((x - self.low[0]) / self.side).floor() as i32, ((y - self.low[1]) / self.side).floor() as i32))
    }
}

/// How far above what carries somebody the drawn ground is, at places of the walking maps: at each the highest surface below
/// `HEAD` over the map, once of what is solid and once of what is drawn. None: there is nothing.
const HEAD: f32 = 60.0;
pub fn feet((room, origin): &Shown, places: &[[f32; 3]]) -> Vec<Option<f32>> {
    // For each place and triangle over it, the height there.
    let heights = |triangles: &mut dyn Iterator<Item = Triangle>, least: f32, each: &mut dyn FnMut(usize, f32)| {
        for t in triangles {
            let Some(n) = room::collision::normal(&t).filter(|n| n[2].abs() > least) else { continue };
            let (low, high) = bounds(t.iter()).expect("three corners");
            for (k, p) in places.iter().enumerate() {
                if p[0] < low[0] || p[0] > high[0] || p[1] < low[1] || p[1] > high[1] || low[2] > p[2] + HEAD {
                    continue;
                }
                let side = |i: usize| { let (a, b) = (t[i], t[(i + 1) % 3]); (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) };
                let s = [side(0), side(1), side(2)];
                let z = t[0][2] - (n[0] * (p[0] - t[0][0]) + n[1] * (p[1] - t[0][1])) / n[2];
                if z <= p[2] + HEAD && (s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)) {
                    each(k, z);
                }
            }
        }
    };
    let drawn = |whole: bool| {
        let batches = room.batches.iter().filter(move |b| (room.textures[b.texture as usize].alpha == room::Alpha::Opaque) == whole);
        batches.flat_map(|b| room.vertices[b.first as usize..(b.first + b.count) as usize].chunks_exact(3)).map(|v| std::array::from_fn(|i| std::array::from_fn(|k| v[i].position[k] + origin[k])))
    };
    let (mut solid, mut top) = (vec![f32::MIN; places.len()], vec![f32::MIN; places.len()]);
    heights(&mut room.collision.triangles.iter().copied(), 0.2, &mut |k, z| solid[k] = solid[k].max(z));
    heights(&mut drawn(true), 0.2, &mut |k, z| top[k] = top[k].max(z));
    // What has holes, such as a road, whose edges do, counts where it carries somebody; elsewhere it may be a leaf.
    heights(&mut drawn(false), 0.7, &mut |k, z| if z > top[k] && (z - solid[k]).abs() < (top[k] - solid[k]).abs() { top[k] = z });
    solid.into_iter().zip(top).map(|(s, d)| (s > f32::MIN && d > f32::MIN).then_some(d - s)).collect()
}

/// The same all over the land, for `places` of the walking maps in each one's own piece: how far off the ground is at 99 of 100, and where
/// it is more than 20. Also says how pieces do at the places that others are for, where people are seen from farther away.
pub fn standing(land: &Pieces, places: &[[f32; 3]]) -> (f32, Vec<(f32, [f32; 3])>) {
    let far = |x: i32, y: i32, p: &[f32; 3]| {
        let out = |k: usize, i: i32| { let low = land.low[k] + i as f32 * land.side; (low - p[k]).max(p[k] - low - land.side).max(0.0) };
        out(0, x).hypot(out(1, y))
    };
    let [own, _] = [("in their own piece", 0.0, 0.0), ("up to 500 beyond it", 0.1, 500.0)].map(|(name, least, most)| {
        let mut all: Vec<(f32, [f32; 3])> = land.all.par_iter().flat_map_iter(|(&(x, y), piece)| {
            let near: Vec<[f32; 3]> = places.iter().filter(|p| (least..=most).contains(&far(x, y, p))).copied().collect();
            feet(piece, &near).into_iter().zip(near).filter_map(|(d, p)| Some((d?, p))).collect::<Vec<_>>()
        }).collect();
        all.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        let at = |part: f32| all.get((all.len().saturating_sub(1) as f32 * part) as usize).map_or(0.0, |d| d.0.abs());
        let off: Vec<_> = all.iter().rev().take_while(|d| d.0.abs() > 20.0).copied().collect();
        println!("The drawn ground against what carries, {name}: {} places, half within {:.1}, 95 of 100 {:.1}, 99 {:.1}, {} more than 20", all.len(), at(0.5), at(0.95), at(0.99), off.len());
        (at(0.99), off)
    });
    own
}

/// Places of a walking map: the middle of each triangle, and halfway from there to its corners.
pub fn on_map(points: &[[f32; 3]], triangles: impl Iterator<Item = [u32; 3]>) -> Vec<[f32; 3]> {
    triangles.filter(|t| t[0] != t[1]).flat_map(|t| {
        let c = t.map(|i| points[i as usize]);
        let middle: [f32; 3] = std::array::from_fn(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
        [middle, c[0], c[1], c[2]].map(|c| std::array::from_fn(|k| (middle[k] + c[k]) / 2.0))
    }).collect()
}

/// The highest place at a point that one can stand on.
pub fn floor((room, _): &(Room, [f32; 3]), x: f32, y: f32) -> Option<f32> {
    let c = &room.collision;
    let mut best: Option<f32> = None;
    for t in &c.triangles {
        let side = |i: usize| { let (a, b) = (t[i], t[(i + 1) % 3]); (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) };
        let s = [side(0), side(1), side(2)];
        let Some(n) = room::collision::normal(t).filter(|n| n[2].abs() > 0.5) else { continue };
        if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) {
            let z = t[0][2] - (n[0] * (x - t[0][0]) + n[1] * (y - t[0][1])) / n[2];
            best = Some(best.map_or(z, |b| b.max(z)));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_another_version_is_refused() {
        let index = Index { low: [0.0; 2], side: 2048.0, size: [1, 1], reach: 0.0, start: ([0.0; 3], 0.0), light: room::Spot { color: [128; 3], flat: 255, towards: [0; 3] }, pieces: vec![(0, 0, [0.0; 3])], most: [0; 5], next: 1 };
        let mut file = index.write();
        assert!(Pieces::of(&file).is_ok());
        file[4] = 1;
        assert!(Pieces::of(&file).is_err_and(|e| e.to_string().contains("version 1")));
    }

    /// Drawn 5 above what carries, with a leaf over it, and 30 below that where there is a hole.
    #[test]
    fn the_drawn_ground_is_told_from_what_carries() {
        let flat = |low: f32, high: f32, z: f32, texture| {
            let corners = [[low, 0.0, z], [high, 0.0, z], [high, 100.0, z], [low, 100.0, z]];
            Mesh { texture, points: corners.map(|position| Point { position, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }).to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
        };
        let picture = |alpha| room::Image::from_fn(8, 8, |_, _| [90, 90, 90, 255]).index(alpha);
        let solid = [[[0.0, 0.0, 0.0], [200.0, 0.0, 0.0], [200.0, 100.0, 0.0]], [[0.0, 0.0, 0.0], [200.0, 100.0, 0.0], [0.0, 100.0, 0.0]]];
        let meshes = [flat(0.0, 100.0, 5.0, 0), flat(100.0, 200.0, -30.0, 0), flat(0.0, 200.0, 40.0, 1), flat(150.0, 200.0, 1.0, 1)];
        let room = Room::build([0.0; 3], 0.0, vec![picture(room::Alpha::Opaque), picture(room::Alpha::Cutout)], &meshes, Collision::build(&solid).unwrap());
        let found = feet(&(room, [0.0; 3]), &[[50.0, 30.0, 10.0], [120.0, 30.0, 10.0], [170.0, 30.0, 10.0], [500.0, 30.0, 10.0]]);
        assert_eq!(found, [Some(5.0), Some(-30.0), Some(1.0), None]);
    }

    #[test]
    fn what_is_hidden_is_not_seen() {
        // Two walls of the same size, one behind the other, and somebody before them.
        let wall = |x: f32, texture| {
            let corners = [[x, -200.0, 0.0], [x, 200.0, 0.0], [x, 200.0, 300.0], [x, -200.0, 300.0]];
            let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
            Mesh { texture, points: (0..4).map(|i| Point { position: corners[i], normal: [0.0; 3], uv: uv[i], color: [1.0; 3] }).collect(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
        };
        let boards = room::Image::from_fn(64, 64, |x, _| [if x % 2 == 0 { 40 } else { 160 }, 90, 90, 255]);
        let room = Room::build([0.0; 3], 0.0, vec![boards.index(room::Alpha::Opaque), boards.index(room::Alpha::Opaque)], &[wall(300.0, 0), wall(320.0, 1)], Collision::build(&[]).unwrap());
        let mut images = [boards.clone(), boards];
        let most = texture::cost(&images[0]) * 3 / 2;
        assert!(texture::squeeze_seen(&mut images, &seen(&room, &[[0.0, 0.0, 114.0]]), most));
        assert_eq!((images[0].width, images[1].width), (64, 32));
    }

    #[test]
    fn neighbours_on_the_curve_are_neighbours_on_the_map() {
        let mut all: Vec<(u32, u32)> = (0..64).map(|i| (i % 8, i / 8)).collect();
        all.sort_by_key(|p| curve(p.0, p.1));
        assert!(all.windows(2).all(|w| w[0].0.abs_diff(w[1].0) + w[0].1.abs_diff(w[1].1) == 1), "{all:?}");
    }

    /// A trunk of 300 units with 60 leaves of different sizes around its top.
    fn tree() -> Source {
        let part = |alpha, quads: &[([f32; 3], f32, f32)]| {
            let mut p = model::Part { texture: format!("{alpha:?}"), alpha, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: vec![], normals: vec![], uvs: vec![], colors: vec![], triangles: vec![] };
            for (at, wide, high) in quads {
                let n = p.positions.len() as u32;
                for (x, z) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
                    p.positions.push([at[0] + x * wide / 2.0, at[1] + x * wide / 5.0, at[2] + z * high]);
                    p.uvs.push([x, z]);
                }
                p.normals.extend([[0.0, 1.0, 0.0]; 4]);
                p.colors.extend([[1.0; 3]; 4]);
                p.triangles.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
            }
            p
        };
        let leaves: Vec<_> = (0..60).map(|i| {
            let a = i as f32 * 2.4;
            ([a.cos() * 80.0, a.sin() * 80.0, 220.0 + (i * 37 % 90) as f32], 20.0 + (i % 7) as f32 * 6.0, 20.0 + (i % 5) as f32 * 6.0)
        }).collect();
        let parts = vec![part(room::Alpha::Opaque, &[([0.0; 3], 30.0, 300.0)]), part(room::Alpha::Cutout, &leaves)];
        Source::of(model::Model { parts, ..Default::default() }, "\\trees\\tree", |_, alpha| Some(alpha as usize))
    }

    /// A frame of 122 units, 6 deep, with a pane just before its back, on a house of 1,500.
    /// A house, the frame of a window in it, and its pane.
    fn window() -> [model::Part; 3] {
        let part = |name: &str| model::Part { texture: name.into(), alpha: room::Alpha::Opaque, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: vec![], normals: vec![], uvs: vec![], colors: vec![], triangles: vec![] };
        let (mut house, mut frame, mut pane) = (part("house"), part("frame"), part("pane"));
        let quad = |p: &mut model::Part, c: [[f32; 3]; 4], normal: [f32; 3]| {
            let n = p.positions.len() as u32;
            p.positions.extend(c);
            p.normals.extend([normal; 4]);
            p.uvs.extend(c.map(|c| [c[0] / 122.0, c[2] / 122.0]));
            p.colors.extend([[1.0; 3]; 4]);
            p.triangles.extend([[n, n + 2, n + 1], [n, n + 3, n + 2]]);
        };
        // Seen from where y is smaller.
        let ring = |r: f32, y: f32| [[-r, y, 100.0 - r], [-r, y, 100.0 + r], [r, y, 100.0 + r], [r, y, 100.0 - r]];
        let (out, edge, back) = (ring(61.0, 0.0), ring(51.0, 0.0), ring(51.0, 6.0));
        for i in 0..4 {
            let k = (i + 1) % 4;
            quad(&mut frame, [out[i], out[k], edge[k], edge[i]], [0.0, -1.0, 0.0]);
            quad(&mut frame, [edge[i], edge[k], back[k], back[i]], [0.0, -1.0, 0.0]);
        }
        quad(&mut frame, back, [0.0, -1.0, 0.0]);
        quad(&mut house, [[-900.0, 8.0, 0.0], [-900.0, 8.0, 500.0], [600.0, 8.0, 500.0], [600.0, 8.0, 0.0]], [0.0, -1.0, 0.0]);
        quad(&mut pane, ring(50.0, 5.4), [0.0, -1.0, 0.0]);
        [house, frame, pane]
    }
    fn source(parts: &[model::Part]) -> Source {
        Source::of(model::Model { parts: parts.to_vec(), ..Default::default() }, "\\houses\\window", |file, _| ["house", "frame", "pane"].iter().position(|n| *n == file))
    }

    fn pane_stays(window: &Source) {
        let (rule, spot) = (Rule::new(20_000), Spot { low: [0.0; 2], high: [2048.0; 2] });
        // How far a mesh is behind the front of the frame, seen straight from the front.
        let behind = |m: &Mesh, x: f32, z: f32| -> Option<f32> {
            m.triangles.iter().filter_map(|t| {
                let p = t.map(|i| m.points[i as usize].position);
                let side = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
                let w = [side(p[1], p[2]), side(p[2], p[0]), side(p[0], p[1])];
                let sum: f32 = w.iter().sum();
                (sum.abs() > 1e-3 && w.iter().all(|v| v * sum >= 0.0)).then(|| (0..3).map(|i| w[i] * p[i][1]).sum::<f32>() / sum)
            }).reduce(f32::min)
        };
        let (mut seen, mut hidden) = (0, 0);
        for far in [0.0, 200.0, 600.0, 1000.0, 1500.0, 2000.0] {
            for step in 0..=STEPS {
                for give in GIVE {
                    let at = Transform { translation: [700.0, 2048.0 + far, 0.0], ..Transform::IDENTITY };
                    let left = window.left(&rule, &at, &spot, Rough { pixels: LEAST_PIXELS * (step as f32 / 2.0).exp2(), ..give });
                    let of = |texture: usize| left.iter().find(|l| l.2.texture == texture).map(|l| l.2.clone());
                    // Two triangles for 100 x 100 units: there is hardly anything better to do with them.
                    assert!(of(2).is_some(), "no pane, {far} away at {:.0} pixels", LEAST_PIXELS * (step as f32 / 2.0).exp2());
                    let (Some(pane), Some(frame)) = (of(2), of(1)) else { continue };
                    for (x, z) in (0..81).map(|i| ((i % 9 - 4) as f32 * 11.0, 100.0 + (i / 9 - 4) as f32 * 11.0)) {
                        let Some(p) = behind(&pane, x, z) else { continue };
                        seen += 1;
                        // So far before it that the console can tell, from there on.
                        hidden += usize::from(behind(&frame, x, z).is_some_and(|f| f <= p + far * far * DEPTH_STEP));
                    }
                }
            }
        }
        assert!(seen > 10_000 && hidden == 0, "{hidden} of {seen} places of the pane are behind the wall");
    }

    #[test]
    fn a_pane_stays_before_its_wall() {
        pane_stays(&source(&window()));
    }

    /// Whoever sees a floor from far away sees it at an angle: what lies on it is far enough before it when it is a little above it, and
    /// would float if it came as far forward as from a wall.
    #[test]
    fn what_lies_on_a_floor_does_not_float() {
        let flat = |name: &str, r: f32, z: f32| model::Part {
            texture: name.into(),
            alpha: room::Alpha::Opaque,
            whole: false,
            blends: false,
            own: model::Own::NONE,
            glow: None,
            elsewhere: false,
            positions: vec![[-r, -r, z], [r, -r, z], [r, r, z], [-r, r, z]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            colors: vec![[1.0; 3]; 4],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        let floor = source(&[flat("house", 900.0, 0.0), flat("pane", 300.0, 0.2)]);
        let (rule, spot) = (Rule::new(20_000), Spot { low: [0.0; 2], high: [2048.0; 2] });
        for far in [0.0, 600.0, 1500.0, 3000.0] {
            let at = Transform { translation: [700.0, 2048.0 + 900.0 + far, 0.0], ..Transform::IDENTITY };
            let left = floor.left(&rule, &at, &spot, Rough { pixels: LEAST_PIXELS, ..GIVE[0] });
            let high = |texture: usize| left.iter().find(|l| l.2.texture == texture).map(|l| l.2.points.iter().map(|p| p.position[2]).fold(f32::MIN, f32::max));
            let (Some(rug), Some(floor)) = (high(2), high(0)) else { panic!("something is missing, {far} away") };
            // From the height of a camera one depth is so much less for each unit above the floor.
            let needed = far * far * DEPTH_STEP * (EYES / far.max(EYES));
            assert!(rug - floor > needed && rug - floor < 6.0, "{far} away it is {} above the floor, and has to be {needed}", rug - floor);
        }
    }

    #[test]
    fn a_pane_that_is_a_thing_of_its_own_stays_too() {
        let [house, frame, pane] = window();
        // Half as large and turned, and placed so that it is where it was.
        let half = Transform { translation: [30.0, -4.0, 9.0], rotation: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], scale: 0.5 };
        let at = Transform { translation: [5000.0, -300.0, 80.0], rotation: [0.6, -0.8, 0.0, 0.8, 0.6, 0.0, 0.0, 0.0, 1.0], scale: 1.25 };
        let small = parts_at(&source(&[pane]), &half).collect::<Vec<_>>();
        let (wall, small) = (source(&[house, frame]), source(&small));
        let there = at.after(&half.inverse());
        let far = Transform { translation: [5000.0, 700.0, 80.0], ..there };
        assert_eq!(belongs(&[(at, Some(&wall)), (there, Some(&small)), (far, Some(&small)), (there, None)]), [None, Some(0), None, None]);
        // Of two that are nearly as large neither belongs to the other.
        let larger = Transform { scale: there.scale * 1.2, ..there };
        assert_eq!(belongs(&[(there, Some(&small)), (larger, Some(&small))]), [None, None]);
        let parts: Vec<_> = parts_at(&wall, &Transform::IDENTITY).chain(parts_at(&small, &at.inverse().after(&there))).collect();
        pane_stays(&source(&parts));
    }

    #[test]
    fn a_crown_is_whole_or_gone() {
        let (tree, rule, spot) = (tree(), Rule::new(20_000), Spot { low: [0.0; 2], high: [2048.0; 2] });
        assert_eq!(tree.parts.len(), 61);
        let whole: f32 = tree.parts.iter().filter(|p| p.crown.is_some()).map(|p| area(&p.mesh)).sum();
        let mut full = 0;
        for far in [0.0, 200.0, 600.0, 1000.0, 1500.0, 2500.0, 4000.0] {
            for step in 0..=STEPS {
                for give in GIVE {
                    let at = Transform { translation: [2048.0 + far, 700.0, 0.0], ..Transform::IDENTITY };
                    let rough = Rough { pixels: LEAST_PIXELS * (step as f32 / 2.0).exp2(), ..give };
                    let left = tree.left(&rule, &at, &spot, rough);
                    let leaves: Vec<_> = left.iter().filter(|l| l.2.texture == room::Alpha::Cutout as usize).map(|l| area(&l.2)).collect();
                    let away = left.iter().find(|l| l.0.crown.is_some()).map_or(far, |l| l.1);
                    let covers = leaves.iter().sum::<f32>() / whole;
                    // Near by they do not depend on how much room the piece has.
                    let thin = if away < BESIDE { THIN } else if away < 1400.0 { rough.thin.max(4) } else { rough.thin.max(5) };
                    assert!(leaves.is_empty() || leaves.len() == 60usize.div_ceil(thin), "{} of 60 leaves, {far} away at {:.0} pixels", leaves.len(), rough.pixels);
                    assert!(leaves.is_empty() || (0.8..1.25).contains(&covers), "they cover {covers:.2}, {far} away at {:.0} pixels, one in {}", rough.pixels, thin);
                    full += usize::from(!leaves.is_empty());
                }
            }
        }
        assert!(full > 100, "{full}");
    }

    /// Law 10.14: whoever stands on a border sees everything near as the same kind of thing with both pieces; what is a tree on one side and
    /// a card or nothing on the other looks small from there.
    #[test]
    fn what_changes_at_a_border_looks_small_from_there() {
        let (tree, rule) = (tree(), Rule::new(20_000));
        assert!(tree.plant);
        let sides = [Spot { low: [0.0; 2], high: [2048.0; 2] }, Spot { low: [2048.0, 0.0], high: [4096.0, 2048.0] }];
        let long = length(tree.low, tree.high);
        let mut changes = 0;
        for away in (0..240).map(|n| 2048.0 + n as f32 * 25.0) {
            for step in 0..=6 {
                let rough = Rough { pixels: LEAST_PIXELS * (step as f32 / 2.0).exp2(), ..GIVE[0] };
                let at = Transform { translation: [away, 700.0, 0.0], ..Transform::IDENTITY };
                let there = [0, 1].map(|side| {
                    let far = (sides[side].gap([away, 700.0], [away, 700.0]) - long / 2.0).max(rule.near);
                    let leaves = tree.left(&rule, &at, &sides[side], rough).iter().any(|l| l.0.crown.is_some());
                    !tree.is_card(long * FOCAL / far, far, rough) && leaves
                });
                let looks = long * FOCAL / (away - 2048.0 - long / 2.0).max(1.0);
                assert!(there[0] == there[1] || looks < 70.0, "whole {there:?}, though it looks {looks:.0} pixels large from the border");
                changes += usize::from(there[0] != there[1]);
            }
        }
        assert!(changes > 0, "the test never saw a change");
    }

    #[test]
    fn far_away_one_leaf_stands_for_more_but_never_for_all() {
        assert_eq!([8, 24, 60, 400].map(|leaves| thin(1000.0, leaves)), [2, 2, 4, 4]);
        assert_eq!([8, 24, 60, 400].map(|leaves| thin(3000.0, leaves)), [2, 2, 5, 8]);
    }

    /// Leaves with a front and a back stay, at half the price.
    #[test]
    fn a_leaf_with_two_sides_is_still_there() {
        let two = |far: f32| {
            let mut p = model::Part { texture: "blade".into(), alpha: room::Alpha::Cutout, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: vec![], normals: vec![], uvs: vec![], colors: vec![], triangles: vec![] };
            for i in 0..12 {
                let (n, a) = (p.positions.len() as u32, i as f32 * 0.5);
                p.positions.extend([[0.0, 0.0, 0.0], [a.cos() * 90.0, a.sin() * 90.0, 0.0], [a.cos() * 90.0, a.sin() * 90.0, 80.0], [0.0, 0.0, 80.0]]);
                p.normals.extend([[0.0, 1.0, 0.0]; 4]);
                p.uvs.extend([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
                p.colors.extend([[1.0; 3]; 4]);
                p.triangles.extend([[n, n + 1, n + 2], [n, n + 2, n + 3], [n + 2, n + 1, n], [n + 3, n + 2, n]]);
            }
            let yucca = Source::of(model::Model { parts: vec![p], ..Default::default() }, "\\trees\\yucca", |_, _| Some(0));
            let at = Transform { translation: [2048.0 + far, 700.0, 0.0], ..Transform::IDENTITY };
            yucca.left(&Rule::new(20_000), &at, &Spot { low: [0.0; 2], high: [2048.0; 2] }, Rough { pixels: LEAST_PIXELS, ..GIVE[0] }).iter().map(|l| l.2.triangles.len()).sum::<usize>()
        };
        assert_eq!([two(300.0), two(1000.0)], [24, 24], "twelve blades of two triangles");
    }

    /// A ruin of forty boards, none of which is large, is not left out board by board: there is nothing, and in the next piece a house.
    #[test]
    fn of_many_boards_something_is_left() {
        let mut p = model::Part { texture: "board".into(), alpha: room::Alpha::Opaque, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: vec![], normals: vec![], uvs: vec![], colors: vec![], triangles: vec![] };
        for i in 0..40 {
            let (n, x) = (p.positions.len() as u32, i as f32 * 20.0);
            p.positions.extend([[x, 0.0, 0.0], [x + 12.0, 0.0, 0.0], [x + 12.0, 0.0, 90.0], [x, 0.0, 90.0]]);
            p.normals.extend([[0.0, 1.0, 0.0]; 4]);
            p.uvs.extend([[0.0; 2]; 4]);
            p.colors.extend([[1.0; 3]; 4]);
            p.triangles.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
        }
        let ruin = Source::of(model::Model { parts: vec![p], ..Default::default() }, "\\ruins\\house", |_, _| Some(0));
        let (rule, spot) = (Rule::new(20_000), Spot { low: [0.0; 2], high: [2048.0; 2] });
        let left = |far: f32| ruin.left(&rule, &Transform { translation: [2048.0 + far, 700.0, 0.0], ..Transform::IDENTITY }, &spot, Rough { pixels: 32.0, ..GIVE[0] });
        assert!(ruin.is_there(&left(100.0)));
        assert!(left(3000.0).is_empty() && !ruin.is_there(&left(3000.0)), "a card must stand for it");
    }

    /// A utility pole with a thick trunk (largest area), a short thin drop wire, and a long thin span wire.
    fn utility_pole(path: &str) -> Source {
        let mut p = model::Part { texture: "pole".into(), alpha: room::Alpha::Opaque, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: vec![], normals: vec![], uvs: vec![], colors: vec![], triangles: vec![] };
        let mut prism = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, segs: usize| {
            let mut ring = |z: f32| {
                let n = p.positions.len() as u32;
                p.positions.extend([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]);
                p.normals.extend([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]);
                p.uvs.extend([[0.0, z / 100.0], [1.0, z / 100.0], [2.0, z / 100.0], [3.0, z / 100.0]]);
                p.colors.extend([[1.0; 3]; 4]);
                n
            };
            let mut prev = ring(z0);
            for s in 1..=segs {
                let cur = ring(z0 + (z1 - z0) * s as f32 / segs as f32);
                for i in 0..4u32 {
                    let k = (i + 1) % 4;
                    p.triangles.extend([[prev + i, prev + k, cur + k], [prev + i, cur + k, cur + i]]);
                }
                prev = cur;
            }
        };
        // Trunk: 20 x 20 x 700 (area ~ 56,000, largest part)
        prism(-10.0, 10.0, -10.0, 10.0, -168.0, 532.0, 1);
        // Drop wire: 2 x 2 x 180 (< 0.3 * 700, disconnected at x=40)
        prism(40.0, 42.0, -1.0, 1.0, 250.0, 430.0, 6);
        // Long thin span wire: 2 x 2 x 320 (> 0.3 * 700, disconnected at x=-40)
        prism(-42.0, -40.0, -1.0, 1.0, 160.0, 480.0, 6);
        Source::of(model::Model { parts: vec![p], ..Default::default() }, path, |_, _| Some(0))
    }

    #[test]
    fn utility_pole_wires_stay_with_their_pole() {
        let pole = utility_pole("ARCHITECTURE\\URBAN\\STREETDRESSING\\UtilityPoleWSingle01.NIF");
        assert_eq!(pole.parts.len(), 3);
        let (rule, at) = (Rule::new(20_000), Transform { translation: [4000.0, 700.0, 0.0], ..Transform::IDENTITY });
        let near_spot = Spot { low: [2048.0, 0.0], high: [4096.0, 2048.0] };
        let far_spot = Spot { low: [0.0, 0.0], high: [2048.0, 2048.0] };
        let trunk_long = pole.parts.iter().max_by(|a, b| a.area.total_cmp(&b.area)).unwrap().long;
        // In the near piece, trunk and both wires are present and full length.
        let near_left = pole.left(&rule, &at, &near_spot, Rough { pixels: LEAST_PIXELS, ..GIVE[0] });
        assert_eq!(near_left.len(), 3, "near piece should show trunk and both wires");
        // In the neighbouring piece at a coarser tier, the trunk survives, so both wires must survive at >= 90% length too.
        let far_rough = Rough { pixels: LEAST_PIXELS * 4.0, ..GIVE[12] };
        let far_left = pole.left(&rule, &at, &far_spot, far_rough);
        assert!(far_left.iter().any(|l| (l.0.long - trunk_long).abs() < 1.0), "trunk should survive in neighbour");
        assert_eq!(far_left.len(), 3, "neighbour kept {} of 3 pole parts (wires vanished)", far_left.len());
        for (part, _, mesh) in &far_left {
            let ext = extent(mesh).expect("non-empty pole part");
            assert!(ext.2 >= 0.9 * part.long, "pole part shortened from {:.1} to {:.1}", part.long, ext.2);
        }
        // Non-utilitypole* models keep the existing rule unchanged.
        assert!(["\\clutter\\spinningwindmill.nif", "\\nv_flagpole01.nif"].iter().all(|p| utility_pole(p).pole.is_some()), "wheels and flags go with their pole too");
        let house = utility_pole("\\houses\\yellowhouse01.nif");
        let house_far = house.left(&rule, &at, &far_spot, far_rough);
        assert!(house_far.len() < 3, "non-pole thin parts must not be forced on ({})", house_far.len());
    }

    /// The levels of the new map: a windmill of which only the tower was left stood in the town, and the measure of likeness did not see it.
    #[test]
    fn levels_of_a_pole_keep_what_hangs_on_it() {
        let left = |s: &Source, k: usize, error: f32| shared::cooked(s, k, error).iter().flatten().count();
        let (pole, house) = (utility_pole("\\clutter\\spinningwindmill.nif"), utility_pole("\\houses\\yellowhouse01.nif"));
        for (k, error) in [2.0, 6.0, 15.0, 40.0, 100.0].into_iter().enumerate() {
            assert!([0, 3].contains(&left(&pole, k, error)), "level {k}: {} of 3 parts", left(&pole, k, error));
        }
        assert_eq!([left(&pole, 0, 2.0), left(&pole, 4, 100.0)], [3, 3]);
        // What is no pole may lose a thin part, but not one that is longer than 0.3 of the whole and 12 dots.
        let long: Vec<f32> = house.parts.iter().zip(shared::cooked(&house, 4, 100.0)).filter(|p| p.1.is_some()).map(|p| p.0.long.round()).collect();
        assert_eq!(long, [700.0, 320.0]);
    }
}
