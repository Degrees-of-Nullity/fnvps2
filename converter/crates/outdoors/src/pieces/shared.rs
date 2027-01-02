//! Design C of `docs/map.md`: every shape once in a few levels, and for each place a list of which things to draw, how fine, and which parts
//! of them. Here it is made on the PC and measured; the engine knows nothing of it.

use super::*;
use crate::game::Grid;
use crate::land::{ground, weights, Ground};
use room::{packet, Alpha, Vertex};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::RwLock;

pub mod between;
pub mod calm;
pub mod compare;
pub mod far;
mod frame;
mod front;
pub mod give;
pub mod edge;
mod hold;
pub mod law;
mod stand;
pub mod tight;

/// From how far away the levels of a thing are used, in units: distance alone says which. What is nearer than the first border is one ring and never
/// changes. Each level is as coarse as the law lets it be from where its ring begins (`law`).
const RINGS: [f32; 3] = [0.0, 1536.0, 3072.0];
/// The same for merged things.
const FAR_RINGS: [f32; 3] = [THINGS * CELL, 3.0 * CELL, 5.0 * CELL];
/// So many finer errors are tried for one that has fewer triangles all the same.
const FINER: usize = 4;
/// More triangles than this no shape gets, whatever the law says: a third of a whole look. Of all models around the town that is one field of maize.
const DEAR: usize = 6000;
/// Nor these for whoever stands before it. The largest house needs 6,442 to keep its windows.
const DEAREST: usize = 6500;
/// Where no mesh keeps within the law: a coarser one is taken for the least bad if it lacks no more than this many times as much.
const NEARLY: f32 = 1.15;
/// A level that saves too little is left out.
const SAVES: f32 = 0.75;
/// So many times farther than the last ring begins the level with the fewest triangles, where that ring has a finer one.
const LAST: f32 = 1.5;
/// Where a look is over its budget the borders of the rings, all but the first, come nearer by a tenth as often as it takes, up to `FAR_PULLS` times;
/// after that the first one does, but never nearer than `FIRST`: nothing nearer than that ever changes.
const PULLS: u8 = 16;
const FAR_PULLS: u8 = 12;
const PULL: f32 = 0.9;
const FIRST: f32 = 1024.0;
/// What can be taken is there for whoever is nearer than this, for a place looks from a few points only, and a player finds others.
const TAKEN: f32 = 1024.0;
/// Before the first one does a look may be so many times over the budget.
const MORE: f32 = 1.15;
/// Errors for plants, and for models that nobody will see from near by, and up to how many dots on the screen others are tried.
const LEVELS: [f32; 6] = [2.0, 6.0, 15.0, 40.0, 100.0, 300.0];
const TRIED: f32 = 40.0;
/// How wrong what lies on another thing is in each ring. It has a level for each of its wall, laid on the very mesh that the wall has there.
const CARRIED: [f32; 3] = [2.0, 15.0, 40.0];
/// What lies on a surface stands so far before it, from wherever one sees it. The console cannot tell so little apart from far away: it is told how many
/// surfaces are below it (up to `LAYERS`), and draws it as many times some steps of its depth nearer.
const LIES: f32 = 0.5;
const LAYERS: u8 = 3;
/// A wall that is no farther before a pane than twice its error and this was around the pane.
const SKIN: f32 = 24.0;
/// What would stand farther than this from what it lies on (more than in the game) is not in that level: a stain that is missing far away is not seen, one
/// in the air is.
const AFLOAT: f32 = 8.0;
const AJAR: f32 = 24.0;
/// A model that fills more than this of its card, or lies flat (it is lower than this against the shorter of its sides), is an upright board as
/// a card. It keeps a shape, down to levels of about so many triangles. A bush may fill its card: few triangles would show less of it.
const FULL: f32 = 0.65;
const FLAT: f32 = 0.25;
const LUMPS: [usize; 2] = [24, 8];
/// Parts with one picture are a row, as letters or pickets, if they are at least so many. They are there all together or not at all while the
/// row is longer than `SEEN` and each of them than this, in pixels.
const ROW: usize = 3;
const TINY: f32 = 6.0;
/// Of merged things a part is there that is so many times longer than the error: a tower on a ridge is seen from far away, and nothing else says
/// that it is one, for its tile is weighed as a whole.
const TOWER: f32 = 2.0;
/// And one that looks at least so long in pixels where its ring begins is there however wrong its tile may be: a landmark does not come out of nothing.
const LANDMARK: f32 = 12.0;
/// A part that looks at least so large in pixels in both directions from where its level begins is in it: a window does not go. It fills this much of
/// its box.
const WINDOW: f32 = 12.0;
/// A level may be drawn from nearer than where its ring begins (`PULL`): the windows are there from this part of that distance on.
const NEARER: f32 = 2.0 / 3.0;
const FILLS: f32 = 0.25;
/// What is long enough to be there but so thin that nothing is left of it, as a stalk or a rail, is made finer until it is there, from this
/// length on, in pixels.
const THIN_ONES: f32 = 12.0;
/// Nobody sees that something hangs in the air by less than this, in pixels.
const HELD: f32 = 5.0;
/// The error on the screen for which a level is made: it says from how far away that level is looked at.
const TYPICAL: f32 = 16.0;
/// Batches in a part, the least that a list can leave out.
const GROUP: usize = 2;
/// Larger models are divided into shapes of about this size.
const SHAPE: f32 = 1200.0;
/// How wrong the ground may be, in pixels. Finer than this its own likeness goes down again (docs/map.md).
const GROUND_PIXELS: f32 = 6.0;
/// Side of a place, and of the cells that are merged from far away.
pub use crate::game::PLACE;
const TILE: i32 = 1;
/// Things are drawn in the tiles nearer than this, in cells; what is farther is merged, up to `BLOCKS`. Beyond `ALL` only what the game shows
/// from afar too, or what is large.
const THINGS: f32 = 1.5;
const ALL: f32 = 1.5;
const LARGE: f32 = 60.0;
const BLOCKS: f32 = 8.0;
const GROUND: f32 = 10.0;
const LOOKS: usize = 16;
/// Dots from the middle to the edge of a picture that `visible::weigh` looks at: half its side, for 45 degrees.
const WEIGHED: f32 = 80.0;
/// Half a view of 75 degrees.
const HALF: f32 = 0.6545;
/// Rocks are as solid as their coarsest level that is no more wrong than this, in units.
const ROCKS: f32 = 6.0;

struct Batch {
    texture: u32,
    own: model::Own,
    first: u32,
    count: u32,
    /// How long one whole picture is on it.
    wide: f32,
    whole: bool,
    lies: u8,
}

pub struct Level {
    error: f32,
    make: Option<Make>,
    /// The ring where it begins, and how near the law lets it come at most, in the model's own units.
    from: f32,
    least: f32,
    corners: Vec<Point>,
    batches: Vec<Batch>,
    /// First batch, how many, and their box.
    groups: Vec<(u32, u32, [f32; 3], [f32; 3])>,
    ram: u32,
    disc: u32,
    /// Where the parts end below that hang in the air without the ground, and whether they do not in the whole model.
    loose: Vec<([f32; 3], bool)>,
}

struct Shape {
    levels: Vec<Level>,
    /// Which parts of its source are in it; of what lies on a wall, counted without the wall, and the shape of the wall on which it is.
    parts: Vec<u32>,
    wall: usize,
    low: [f32; 3],
    high: [f32; 3],
}

impl Shape {
    /// The coarsest level in which there is something: it is drawn for one that is late, and is in the file with every other. What lies on a wall can have
    /// empty ones after it, where nothing of it has a place on the wall as that is there; no list names those, and the file cannot hold them.
    fn coarsest(&self) -> usize {
        self.levels.iter().rposition(|l| !l.groups.is_empty()).unwrap_or(0)
    }
}

/// A model of the game, or the merged things of a tile.
struct Model {
    shapes: Vec<Shape>,
    low: [f32; 3],
    high: [f32; 3],
    plant: bool,
    wall: bool,
    road: bool,
    rock: bool,
    far: bool,
    /// Only ever a card, with this picture.
    tree: Option<([f32; 2], String)>,
    solid: (u32, u32, u32),
    source: Option<Source>,
    /// A card may stand for it.
    card: bool,
    /// The model of the game that it has its solids of; of merged ones none.
    of: Option<u32>,
    /// It lies on another thing: its levels are those of what it lies on, one for each.
    carried: bool,
    /// What a merged tile and what lies on others were made of, for the law.
    whole: Option<Arc<Vec<(Mesh, model::Own)>>>,
}

impl Model {
    /// A rock as solid as it is drawn (law 10.8).
    fn rock(&self) -> Vec<Triangle> {
        let levels = self.shapes.iter().filter_map(|s| s.levels.iter().rev().find(|l| l.error <= ROCKS).or(s.levels.first()));
        levels.flat_map(|l| l.corners.as_chunks::<3>().0).map(|t| t.each_ref().map(|p| p.position)).collect()
    }

    fn none() -> Model {
        Model { shapes: vec![], low: [0.0; 3], high: [0.0; 3], plant: false, wall: false, road: false, rock: false, far: false, tree: None, solid: (0, 0, 0), source: None, card: false, of: None, carried: false, whole: None }
    }
}

struct Thing {
    model: u32,
    /// The number of the placed thing.
    id: u32,
    at: Transform,
    low: [f32; 3],
    high: [f32; 3],
    /// What it lies on; and whether another one has its shape together with its own.
    on: Option<u32>,
    within: bool,
}

/// What can lie in the store by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Unit {
    Shape(u16, u8, u8),
    Card(u16),
    /// Picture and side.
    Texture(u16, u8),
    /// Cell, patch (16: all of it), step, and whether with the picture for far away.
    Ground(i8, i8, u8, u8, bool),
    Solid(u16),
    /// Where the things of a cell stand, and its heights.
    Cell(i8, i8),
    List(i16, i16),
}

#[derive(Clone, Copy)]
struct Use {
    thing: u32,
    shape: u8,
    /// `CARDS`: a card.
    level: u8,
    mask: u64,
}
const CARDS: u8 = 255;

/// What is drawn for one place.
#[derive(Default)]
pub struct List {
    pub square: (i32, i32),
    /// The error on the screen, in pixels, on the average of the dots that things fill.
    pub pixels: f32,
    pub units: Vec<Unit>,
    uses: Vec<Use>,
    /// The heaviest look: triangles, things with a place of their own (not ground, cards and what is merged), parts, batches, and batches of
    /// what is close by.
    pub heavy: [u32; 5],
    /// The same if all of it were sent.
    pub all: [u32; 2],
    /// How often the outer rings came nearer.
    pub pull: u8,
}

pub struct Shared<'a> {
    world: &'a World,
    models: Vec<Model>,
    things: Vec<Thing>,
    cells: HashMap<Grid, std::ops::Range<usize>>,
    /// Tiles of merged things: the model.
    tiles: HashMap<Grid, u32>,
    grounds: BTreeMap<Grid, Ground>,
    /// Which steps of its patches are not as bright from near by as the finest one.
    dims: HashMap<Grid, Vec<[bool; 4]>>,
    pictures: Pictures,
    /// Of each picture its sides, whether 16 colours do, and its bytes in memory and on the disc for the sides 16 to 128.
    sizes: Vec<Sizes>,
    ground_pictures: HashMap<Option<u32>, u16>,
    /// Levels with other groups than here, once `Given::tighten` has made them.
    tight: RwLock<HashMap<tight::Key, Level>>,
    /// Where one can stand and look, of each cell.
    floors: stand::Floors,
    /// What the player climbs there, so much higher that one sees farther.
    climbed: stand::Floors,
    /// The floors, also those where something stops one.
    any: stand::Floors,
    /// The numbers of what can be taken. Close by it is listed whether an eye sees it or not (`TAKEN`).
    loose: HashSet<u32>,
}

#[derive(Default, Clone)]
pub struct Sizes {
    pub few: bool,
    pub ram: [u32; 4],
    pub disc: [u32; 4],
}

fn morton(v: [u32; 3]) -> u32 {
    (0..10).fold(0, |m, b| m | (0..3).fold(0, |n, i| n | (v[i] >> b & 1) << (b * 3 + i as u32)))
}

/// The bytes of batches as they lie in memory, tables included, and packed. The four bytes of colour hold the normal and how bright the corner is.
fn bytes(corners: &[Point], batches: &[(usize, usize)]) -> (u32, u32) {
    let all: Vec<Vertex> = corners.iter().map(|p| {
        let [x, y, z] = p.normal.map(|n| (n * 127.0) as i8 as u8);
        Vertex { position: p.position, uv: p.uv, color: [x, y, z, (p.color.iter().sum::<f32>() / 3.0 * 128.0).clamp(0.0, 255.0) as u8] }
    }).collect();
    let packed = packet::pack(&batches.iter().map(|b| &all[b.0..b.0 + b.1]).collect::<Vec<_>>());
    let (mut table, packets) = packet::write(&packed.iter().map(|p| (0, p)).collect::<Vec<_>>(), 0);
    table.extend(packets);
    (table.len() as u32, pack::whole(&table).len() as u32)
}

/// A mesh, whether its picture has no holes, and on how many surfaces it lies.
type Coat = (Arc<Mesh>, model::Own, bool, u8);

fn level(meshes: &[Coat], error: f32) -> Option<Level> {
    let (low, high) = bounds(meshes.iter().flat_map(|m| m.0.points.iter().map(|p| &p.position)))?;
    let mut kinds: BTreeMap<(usize, [u32; 5], u8), Vec<(u64, [Point; 3])>> = BTreeMap::new();
    let mut facts = HashMap::new();
    for (m, own, whole, lies) in meshes {
        let key = (m.texture, [own.unlit as u32, own.shine[0].to_bits(), own.shine[1].to_bits(), own.shine[2].to_bits(), own.gain.to_bits()], *lies);
        facts.insert(key, (*own, *whole));
        kinds.entry(key).or_default().extend(m.triangles.iter().map(|t| {
            let t = t.map(|i| m.points[i as usize]);
            let at = std::array::from_fn(|i| ((t.iter().map(|p| p.position[i]).sum::<f32>() / 3.0 - low[i]) / (high[i] - low[i]).max(1e-6) * 1023.0) as u32);
            // Which way it looks counts more than where it is within an eighth of the model: who sees one side of a wall does not see the other.
            let e = |k: usize, i: usize| t[k].position[i] - t[0].position[i];
            let n: [f32; 3] = std::array::from_fn(|i| { let (a, b) = ((i + 1) % 3, (i + 2) % 3); e(1, a) * e(2, b) - e(1, b) * e(2, a) });
            let axis = (0..3).max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs())).unwrap_or(0);
            let side = axis as u64 * 2 + u64::from(n[axis] < 0.0);
            let at = u64::from(morton(at));
            let coarse = 27;
            (at >> coarse << (coarse + 3) | side << coarse | at & ((1 << coarse) - 1), t)
        }));
    }
    let kinds = kinds.into_iter().map(|(key, mut t)| {
        t.sort_by_key(|t| t.0);
        (Kind { texture: key.0 as u32, own: facts[&key].0, whole: facts[&key].1, lies: key.2 }, t.into_iter().map(|t| t.1).collect())
    }).collect();
    grouped(error, kinds, GROUP)
}

/// What all triangles of a batch have in common.
#[derive(Clone, Copy, PartialEq)]
struct Kind {
    texture: u32,
    own: model::Own,
    whole: bool,
    lies: u8,
}

/// A level of these triangles in this order: batches, and groups of so many batches, more only where there would be more than a list has bits for.
fn grouped(error: f32, kinds: Vec<(Kind, Vec<[Point; 3]>)>, batches: usize) -> Option<Level> {
    let mut l = Level { error, make: None, from: 0.0, least: 0.0, corners: vec![], batches: vec![], groups: vec![], ram: 0, disc: 0, loose: vec![] };
    for (kind, t) in kinds {
        for some in t.chunks(room::file::BATCH_VERTICES / 3) {
            let (mut surface, mut whole) = (0.0, 0.0);
            for t in some {
                let [u, v]: [[f32; 3]; 2] = [1, 2].map(|k| std::array::from_fn(|i| t[k].position[i] - t[0].position[i]));
                surface += (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt();
                let [u, v]: [[f32; 2]; 2] = [1, 2].map(|k| std::array::from_fn(|i| t[k].uv[i] - t[0].uv[i]));
                whole += (u[0] * v[1] - u[1] * v[0]).abs();
            }
            l.batches.push(Batch { texture: kind.texture, own: kind.own, first: l.corners.len() as u32, count: some.len() as u32 * 3, wide: (surface / whole.max(1e-6)).sqrt(), whole: kind.whole, lies: kind.lies });
            l.corners.extend(some.iter().flatten());
        }
    }
    let most = batches.max(l.batches.len().div_ceil(64));
    for (i, some) in l.batches.chunks(most).enumerate() {
        let of = some[0].first as usize..(some[some.len() - 1].first + some[some.len() - 1].count) as usize;
        let (low, high) = bounds(l.corners[of].iter().map(|p| &p.position))?;
        l.groups.push(((i * most) as u32, some.len() as u32, low, high));
    }
    (l.ram, l.disc) = bytes(&l.corners, &l.batches.iter().map(|b| (b.first as usize, b.count as usize)).collect::<Vec<_>>());
    Some(l)
}

/// How a level is made.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Make {
    /// How wrong, in units.
    error: f32,
    /// How much the pictures of walls count, and those of the rest (`Part::level`).
    walls: f32,
    rest: f32,
    /// One leaf of so many stays, larger.
    thin: usize,
    /// A part is there that is so many times longer than the error.
    least: f32,
    /// From how far away one sees it.
    from: f32,
    /// How far what lies on a surface stands before it.
    gap: f32,
    /// What is no higher over the ground than this stands on it.
    hold: f32,
    /// Of what lies on a wall: the first parts are the wall, which is made so.
    wall: Option<(usize, Wall)>,
    /// It is a tile of merged things: what is wrong with one of them does not count for much in the whole.
    merged: bool,
}

/// What a wall is made with, as in `Make`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wall {
    error: f32,
    walls: f32,
    rest: f32,
    least: f32,
    from: f32,
}

impl Wall {
    const NONE: Wall = Wall { error: 2.0, walls: WHOLE, rest: 1.0, least: 2.0, from: law::NEAREST };
}

impl Make {
    /// For an error alone: it says from how far away the level is looked at.
    fn of(k: usize, error: f32) -> Make {
        let from = error * FOCAL / TYPICAL;
        Make { error, walls: if k < 3 { WHOLE } else if k == 3 { PAINT } else { 1.0 }, rest: 1.0, thin: [2, 2, 2, 3, 4, 4][k], least: if k < 2 { 2.0 } else { 4.0 }, from, gap: LIES, hold: error, wall: None, merged: false }
    }
}

/// Whether most of a mesh shows only a line of its picture.
fn striped(m: &Mesh) -> bool {
    let (mut all, mut lines) = (0.0, 0.0);
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| m.points[i as usize]);
        let [u, v]: [[f32; 3]; 2] = [&b, &c].map(|p| std::array::from_fn(|i| p.position[i] - a.position[i]));
        let size = (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt();
        let [u, v] = [b.uv, c.uv].map(|p| [p[0] - a.uv[0], p[1] - a.uv[1]]);
        let long = [u, v, [u[0] - v[0], u[1] - v[1]]].map(|e| e[0].hypot(e[1])).into_iter().fold(0.0, f32::max);
        all += size;
        if (u[0] * v[1] - u[1] * v[0]).abs() <= 0.02 * long * long { lines += size }
    }
    lines > 0.5 * all
}

/// Whether something that is so wide looks as large as a window from so far away.
fn is_window(wide: f32, far: f32) -> bool {
    wide * FOCAL / nearest(far) >= WINDOW
}

/// The nearest from which a level that begins there may be drawn, for what is as large as a window.
fn nearest(far: f32) -> f32 {
    if far > FIRST { (far * NEARER).max(FIRST) } else { far }
}

/// Both sides of what a part shows: those of the smallest upright box around it, without the shortest. Nothing for what fills little of that, as a wire
/// or a brace.
fn sides(m: &Mesh, area: f32) -> [f32; 2] {
    let mut best = (f32::MAX, [0.0; 2]);
    let (low, high) = m.points.iter().fold((f32::MAX, f32::MIN), |z, p| (z.0.min(p.position[2]), z.1.max(p.position[2])));
    for k in 0..18 {
        let (s, c) = (k as f32 * 5.0f32.to_radians()).sin_cos();
        let of = m.points.iter().map(|p| [p.position[0] * c + p.position[1] * s, p.position[1] * c - p.position[0] * s]).fold([[f32::MAX, f32::MIN]; 2], |b, p| std::array::from_fn(|i| [b[i][0].min(p[i]), b[i][1].max(p[i])]));
        let [u, v] = of.map(|b| b[1] - b[0]);
        if (u + 1.0) * (v + 1.0) < best.0 { best = ((u + 1.0) * (v + 1.0), [u, v]) }
    }
    let mut all = [best.1[0], best.1[1], high - low];
    all.sort_by(|a, b| b.total_cmp(a));
    if area >= FILLS * all[0] * all[1] { [all[0], all[1]] } else { [0.0; 2] }
}

/// How far a surface has to be before another one so that both are told apart from so far away: see `DEPTH_STEP`.
fn apart(away: f32) -> f32 {
    (away + BETWEEN_EYES).powi(2) * DEPTH_STEP * 1.5 + 0.3
}

/// On how many surfaces each part lies, one on the other: a note on a poster on a wall lies on two.
fn layers(s: &Source) -> Vec<u8> {
    let on: Vec<Vec<usize>> = s.rests.iter().enumerate().map(|(i, r)| {
        let lies = |j: &usize| s.rests[*j].is_some() && rest::share(&s.parts[i].mesh, &[&s.parts[*j].mesh]) >= rest::SHARE;
        r.iter().flat_map(|r| &r.by).map(|b| b.0).filter(lies).collect()
    }).collect();
    let mut out: Vec<u8> = s.rests.iter().map(|r| r.is_some().into()).collect();
    for _ in 1..LAYERS {
        out = on.iter().zip(&out).map(|(on, own)| on.iter().map(|&j| (out[j] + 1).min(LAYERS)).fold(*own, u8::max)).collect();
    }
    out
}

/// The parts of a model with this error, as `Source::left` has them for one distance.
pub(super) fn cooked(s: &Source, k: usize, error: f32) -> Vec<Option<Arc<Mesh>>> {
    held(s, &Make::of(k, error), None, &front::Known::new(s)).meshes
}

/// The same for a make. `over`: nothing has to hold up what is on the ground; without it only what has something under it in the model is held.
#[cfg(test)]
fn before(s: &Source, make: &Make, over: Option<hold::Over>) -> Vec<Option<Arc<Mesh>>> {
    held(s, make, over, &front::Known::new(s)).meshes
}

/// The coarsest form of a part, from this one on, that is about as large as the part: of a pane more than one of its triangles.
fn large(p: &Part, mut key: (i32, i32)) -> ((i32, i32), Arc<Mesh>) {
    let whole = sides(&p.mesh, f32::MAX);
    let flat = rest::facing(&p.mesh).is_some();
    loop {
        let (k, own) = p.level_kept(key);
        let now = sides(&own, f32::MAX);
        if k.0 <= -14 || (0..2).all(|i| now[i] >= 0.8 * whole[i]) && (!flat || area(&own) >= 0.7 * p.area) { return (k, own) }
        key = (k.0 - 1, k.1);
    }
}

fn held(s: &Source, make: &Make, over: Option<hold::Over>, known: &front::Known) -> front::Held {
    let &Make { thin, from: far, gap, hold, .. } = make;
    let half = |e: f32| (e.max(0.01).log2() * 2.0).floor() as i32;
    let (mut levels, mut out): (Vec<_>, Vec<Option<Arc<Mesh>>>) = s.parts.par_iter().enumerate().map(|(n, p)| {
        if front::copy_of(p).is_some() { return (None, None) }
        let Wall { error, walls, rest, least, from: far } = make.wall.filter(|w| n < w.0).map_or(Wall { error: make.error, walls: make.walls, rest: make.rest, least: make.least, from: far }, |w| w.1);
        let long = p.crown.map_or(p.long, |c| c.2);
        let missed = long > MISSED * length(s.low, s.high) || p.crown.is_some() && long * FOCAL / far > SEEN || make.merged && long * FOCAL / far >= LANDMARK;
        let picture = if p.wall { walls } else { rest };
        let level = (half(if p.crown.is_some() { error.min(p.long) } else { error }), picture as i32);
        let (mut level, mut own) = (level, p.level(level));
        // The legs of a tower are its picture. When the reduction leaves only a line of it they are gone, and the tank is in the air.
        if make.merged && p.crown.is_none() && striped(&own) && !striped(&p.mesh) {
            level.1 = WHOLE as i32;
            own = p.level(level);
        }
        // One of all the leaves of a plant, where every one is there: as coarse as it may be, but there.
        let leaf = p.crown.is_some() && thin == 1;
        if leaf && own.triangles.is_empty() { (level, own) = p.level_kept(level) }
        if own.triangles.is_empty() && p.crown.is_none() && (missed || long >= error * least) && long * FOCAL / far >= THIN_ONES {
            (level, own) = p.level_kept(level);
        }
        let shows = p.crown.is_none() && p.area / 4.0 * (FOCAL / far).powi(2) >= SHOWS * own.triangles.len() as f32;
        let window = !make.merged && (is_window(known.wide[n], far) || known.reads(n, far));
        if window && (own.triangles.is_empty() || area(&own) < 0.7 * p.area) {
            (level, own) = large(p, level);
        }
        let kept = missed || long >= error * least || shows || window || leaf;
        if !kept || own.triangles.is_empty() || p.crown.is_some_and(|c| c.3 % thin != 0) {
            return (None, None);
        }
        if p.crown.is_some() {
            let more = (thin as f32).sqrt();
            Arc::make_mut(&mut own).points.iter_mut().for_each(|q| q.position = std::array::from_fn(|i| p.middle[i] + (q.position[i] - p.middle[i]) * more));
        }
        (Some(level), Some(own))
    }).unzip();
    let error = make.error;
    // As long as the trunk of a pole is there, so is all that hangs on it.
    if s.pole.is_some_and(|t| levels[t].is_some()) {
        for (n, p) in s.parts.iter().enumerate().filter(|p| Some(p.0) != s.pole && !p.1.mesh.triangles.is_empty()) {
            let (level, own) = p.level_kept(levels[n].unwrap_or((half(error), 1)));
            (levels[n], out[n]) = (Some(level), Some(own));
        }
    }
    // Letters and pickets: each alone is small, and one after the other they would be gone.
    let mut rows: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    s.parts.iter().enumerate().filter(|p| p.1.crown.is_none() && !p.1.mesh.triangles.is_empty() && front::copy_of(p.1).is_none()).for_each(|(n, p)| rows.entry(p.mesh.texture).or_default().push(n));
    for row in rows.into_values().filter(|r| r.len() >= ROW) {
        let sum = |all: bool| row.iter().filter(|&&n| all || levels[n].is_some()).map(|&n| s.parts[n].area).sum::<f32>();
        let Some((low, high)) = bounds(row.iter().flat_map(|&n| s.parts[n].mesh.points.iter().map(|p| &p.position))) else { continue };
        if sum(false) > 0.5 * sum(true) || length(low, high) * FOCAL / far < SEEN {
            continue;
        }
        for &n in row.iter().filter(|&&n| s.parts[n].long * FOCAL / far >= TINY) {
            if levels[n].is_none() {
                let (level, own) = s.parts[n].level_kept((half(error), 1));
                (levels[n], out[n]) = (Some(level), Some(own));
            }
        }
    }
    hold::Stands::new(s).up(s, (error, hold, far), (over, &|n| !make.merged && is_window(known.wide[n], far)), (half(error), 1), &mut levels, &mut out);
    // A painted window that its wall does not show any more is laid on it.
    for (n, wall) in s.parts.iter().enumerate().filter_map(|(n, p)| Some((n, front::copy_of(p)?))) {
        let far = make.wall.filter(|w| n < w.0).map_or(far, |w| w.1.from);
        if is_window(known.wide[n], far) && levels[wall].is_some_and(|key| !front::shows_at(s, known, n, wall, key)) {
            let (level, own) = large(&s.parts[n], (half(error), WHOLE as i32));
            (levels[n], out[n]) = (Some(level), Some(own));
        }
    }
    let wrong = make.wall.map_or(error, |w| w.1.error.max(error));
    let mut afloat = vec![false; out.len()];
    let near = (gap, 2.0 * wrong + SKIN);
    let (mut ways, mut more, lies) = loop {
        let (ways, more) = front::forward(s, &known.fronts, near, &levels);
        let mut lies: BTreeMap<usize, Arc<Mesh>> = BTreeMap::new();
        // The console draws those of merged tiles where they are.
        if make.merged { break (ways, more, lies) }
        let off = front::off(s, known, &ways, &levels);
        let mut of: Vec<usize> = (0..off.len()).filter(|&n| levels[n].is_some() && known.fronts[n].is_some()).collect();
        of.sort_by(|&a, &b| s.parts[b].area.total_cmp(&s.parts[a].area).then(a.cmp(&b)));
        let mut gone = vec![];
        for n in of {
            let front = known.fronts[n].as_ref().expect("filtered");
            // Too far from its wall as it is, or what it lies on is not where it was: it is laid on that anew.
            if off[n] <= AFLOAT && !front.lies_on(|m| lies.contains_key(&m)) { continue }
            let now = |m: usize| lies.get(&m).map(|l| (l.clone(), 0.0)).or_else(|| Some((s.parts[m].level(levels[m]?), ways[m].map_or(0.0, |w| w.1))));
            // A window stays longer than a stain, for it is missed.
            let far = make.wall.filter(|w| n < w.0).map_or(far, |w| w.1.from);
            let most = if is_window(known.wide[n], far) && !known.stain[n] { AJAR } else { AFLOAT };
            match out[n].as_ref().and_then(|own| front::laid(front, own, near, &now)).filter(|l| l.1 <= most) {
                Some(l) => { lies.insert(n, Arc::new(l.0)); }
                // What one reads stays where the game has it: that its wall has gone back is seen less than that it says nothing any more.
                None if known.reads(n, far) => { lies.insert(n, Arc::new(s.parts[n].mesh.clone())); }
                None => gone.push(n),
            }
        }
        if gone.is_empty() { break (ways, more, lies) }
        // What lies on one of these may have lost its place too.
        for n in gone { (levels[n], out[n], afloat[n]) = (None, None, true) }
    };
    for (n, m) in lies { (out[n], ways[n]) = (Some(m), None) }
    for (own, way) in out.iter_mut().zip(ways) {
        let (Some(own), Some((up, way))) = (own, way) else { continue };
        Arc::make_mut(own).points.iter_mut().for_each(|q| (0..3).for_each(|i| q.position[i] += up[i] * way));
    }
    // What lies on something round is laid anew where that is so much coarser that it would stand in the air.
    for (n, skin) in known.skins.iter().enumerate().filter_map(|(n, k)| Some((n, k.as_ref()?))).filter(|_| !make.merged) {
        let Some(own) = out[n].as_ref().filter(|own| skin.off(own, near.1, &out) > front::LOOSE) else { continue };
        // As it is, or of twice as many triangles, which bend with the rock.
        let finer = levels[n].map(|key| s.parts[n].level((key.0 - 2, key.1)));
        match skin.laid(own, near, &out).or_else(|| skin.laid(&*finer?, near, &out)) {
            Some(m) => { (out[n], more[n]) = (Some(Arc::new(m)), 1); }
            None => (levels[n], out[n], afloat[n]) = (None, None, true),
        }
    }
    front::Held { meshes: out, more, levels, afloat }
}

/// A wall with what lies on it, in the space of the first of these; their parts come after those of the wall. Gives how many are the wall's.
fn joined(wall: Source, on: Source) -> (Source, usize) {
    let n = wall.parts.len();
    let mut parts = wall.parts;
    // The copy of a window names its wall by number.
    parts.extend(on.parts.into_iter().map(|p| if front::copy_of(&p).is_some() { Part { leaves: p.leaves + n, ..p } } else { p }));
    let none = Mesh::default();
    let rests = rest::rests(&parts.iter().map(|p| if p.crown.is_some() { &none } else { &p.mesh }).collect::<Vec<_>>());
    let (low, high) = bounds([wall.low, wall.high, on.low, on.high].iter()).unwrap_or_default();
    (Source { area: wall.area + on.area, parts, pole: None, rests, over: Mutex::default(), solid: vec![], low, high, plant: false, road: false, rock: false, model: model::Model::default(), portrait: OnceLock::new() }, n)
}

/// Where each level of a wall begins and how it is made; `scale`: how much larger it is.
fn made(s: &Shape, scale: f32) -> Vec<(f32, Wall)> {
    s.levels.iter().map(|l| {
        let of = l.make.unwrap_or(Make { from: l.from, ..Make::of(LEVELS.len() - 1, l.error) });
        (l.from, Wall { error: of.error * scale, walls: of.walls, rest: of.rest, least: of.least, from: of.from * scale })
    }).collect()
}

/// On which part of the wall something lies, be it on something else that does.
fn under(s: &Source, wall: usize, part: usize) -> usize {
    let mut n = part;
    for _ in 0..16 {
        match s.rests[n].as_ref().and_then(|r| r.by.first()).filter(|_| n >= wall) {
            Some(b) => n = b.0,
            None => break,
        }
    }
    n
}

/// Those of what lies on the wall that lie on one shape of it, which is made so in each of its levels. A level can be empty: nothing of it has a place on
/// the wall as that has it.
fn carried(s: &Source, lies: &[u8], wall: usize, shape: usize, its: &[usize], made: &[(f32, Wall)], pictures: &Pictures) -> Option<Shape> {
    let mut levels = vec![];
    let known = front::Known::new(s).with(s, pictures);
    for &(from, of_wall) in made {
        let ring = RINGS.iter().rposition(|r| *r <= from).unwrap_or(0).min(CARRIED.len() - 1);
        let error = CARRIED[ring];
        let of = held(s, &Make { wall: Some((wall, of_wall)), hold: of_wall.error.max(error), ..Make::of(ring + 1, error) }, None, &known);
        let meshes: Vec<_> = its.iter().filter_map(|&n| Some((of[n].clone()?, s.parts[n].own, pictures.at(s.parts[n].mesh.texture).alpha == Alpha::Opaque, (lies[n] + of.more[n]).min(LAYERS)))).collect();
        levels.push(Level { from, ..level(&meshes, error).or_else(|| grouped(error, vec![], GROUP))? });
    }
    let (low, high) = bounds(levels.iter().flat_map(|l| l.corners.iter().map(|p| &p.position)))?;
    Some(Shape { levels, parts: its.iter().map(|&n| (n - wall) as u32).collect(), wall: shape, low, high })
}

/// What decides how coarse a level may be: a court, from how far away each is seen, and the game's own meshes where the source has others.
#[derive(Clone, Copy)]
struct Want<'a> {
    court: Option<&'a law::Court<'a>>,
    rings: &'a [f32],
    whole: Option<&'a [Mesh]>,
}

/// `grid`: the side of the squares into which it is divided. `lump`: no card will stand for it, so it needs a level with few triangles.
fn shapes(s: &Source, want: Want, grid: Option<f32>, lump: bool, over: Option<hold::Over>, pictures: &Pictures) -> Vec<Shape> {
    divided(s, want, |p| grid.map_or([0; 2], |g| [0, 1].map(|i| (p.middle[i] / g).floor() as i32)), lump, over, pictures).into_iter().map(|s| s.1).collect()
}

type Cooked = Rc<front::Held>;

/// What is no thicker than this and as wide and high as that is a door, a board or a sign.
const BOARD: (f32, f32) = (8.0, 40.0);

/// How wrong a flat thing may be close by: a quarter of its thickness. It stands before a wall, a door 1 or 2 units before the dark plate behind it, and
/// if its leaf sinks into the plane of that, one sees the plate through it.
fn flat(s: &Source) -> f32 {
    let Some((low, high)) = bounds(s.parts.iter().flat_map(|p| &p.mesh.points).map(|p| &p.position)) else { return f32::MAX };
    let mut sides: [f32; 3] = std::array::from_fn(|k| high[k] - low[k]);
    sides.sort_by(f32::total_cmp);
    if sides[0] <= BOARD.0 && sides[1] >= BOARD.1 { (sides[0] / 4.0).max(0.5) } else { f32::MAX }
}

/// The makes that are tried for a ring, from the finest: those in a row are as wrong as each other, and the first of them that will do is taken that has the
/// fewest triangles.
fn makes(s: &Source, rings: &[f32], j: usize) -> Vec<Vec<Make>> {
    let from = rings[j].max(law::NEAREST);
    let merged = rings[0] > 0.0;
    // The console draws those of merged tiles where they are: who stands before it at the end of the ring has to see both.
    let gap = if merged { apart((0.9 * rings.get(j + 1).copied().unwrap_or(rings[j] * 1.6 + THINGS * CELL) - BETWEEN_EYES).max(from)) } else { LIES };
    let hold = HELD * from / FOCAL;
    if s.plant {
        let of = |k: usize| Make { from, gap, hold: hold.min(LEVELS[k]), ..Make::of(k, LEVELS[k]) };
        // Who stands before it sees every leaf, and in its own size.
        if rings[j] == 0.0 { return (0..LEVELS.len()).map(|k| vec![Make { thin: 1, ..of(k) }]).collect() }
        // With all of its leaves first, for each that is left out makes the others larger.
        return (0..3).map(|k| Make { thin: 1, ..of(k) }).chain((0..LEVELS.len()).map(of)).map(|m| vec![m]).collect();
    }
    let (cap, slope) = if s.road { ROAD } else { NEAR };
    let most = (TRIED * from / FOCAL).max(cap).min(cap + slope * rings[j]);
    let most = if rings[j] == 0.0 && !s.road { most.min(flat(s)) } else { most };
    let first = Make { error: 0.01, walls: WHOLE, rest: WHOLE, thin: 1, least: 1.0, from, gap, hold, wall: None, merged };
    let errors = (-2..24).map(|k| (k as f32 / 2.0).exp2()).filter(|&e| e <= most);
    let of = |error: f32| {
        let leasts: &[f32] = if merged { &[TOWER, 1.0] } else { &[4.0, 2.0, 1.0] };
        leasts.iter().flat_map(|&least| [(1.0, 1.0), (PAINT, 1.0), (WHOLE, 1.0), (WHOLE, WHOLE)].map(|(walls, rest)| Make { error, walls, rest, least, hold: hold.min(error), ..first })).collect()
    };
    std::iter::once(vec![first]).chain(errors.map(of)).collect()
}

/// So many dots of the picture are worth a triangle of a level: of what people have built, and of a rock. There are 360 of one cliff alone.
const DOTS: [f32; 2] = [3.0, 10.0];

/// Where the level with the fewest triangles changes more than `UNSEEN` dots of the picture, the one that costs least if so many dots cost as much as a
/// triangle (`DOTS`). The law does not see that a front has lost its letters or a roof its edge, and whoever comes nearer sees it change.
/// `least`: that level and its triangles. `most`: as many triangles are too many. `dots`: how many a level changes, `keeps`: whether it keeps the law.
fn worth(each: f32, all: &[Vec<Make>], least: (usize, Make), most: usize, triangles: &dyn Fn(&Make) -> usize, dots: &dyn Fn(&Make) -> f32, keeps: &dyn Fn(&Make) -> bool) -> (usize, Make) {
    let price = |n: usize, dots: f32| n as f32 + dots.max(law::UNSEEN) / each;
    let now = dots(&least.1);
    if now <= law::UNSEEN { return least }
    let mut best = (price(least.0, now), least);
    let mut of: Vec<(usize, Make)> = all.iter().flatten().map(|m| (triangles(m), *m)).filter(|m| m.0 > least.0 && m.0 < most).collect();
    of.sort_by_key(|m| m.0);
    of.dedup_by_key(|m| m.0);
    for m in of {
        if price(m.0, 0.0) >= best.0 { break }
        let price = price(m.0, dots(&m.1));
        if price < best.0 && keeps(&m.1) { best = (price, m) }
    }
    best.1
}

/// `part`: to which part of it something goes that has its middle there.
fn divided(s: &Source, want: Want, part: impl Fn(&Part) -> [i32; 2], lump: bool, over: Option<hold::Over>, pictures: &Pictures) -> Vec<([i32; 2], Shape)> {
    let opaque = |t: usize| pictures.at(t).alpha == Alpha::Opaque;
    let mut of: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
    for (n, p) in s.parts.iter().enumerate() {
        // A copy of a window goes with its wall.
        of.entry(part(front::copy_of(p).map_or(p, |w| &s.parts[w]))).or_default().push(n);
    }
    let stands = hold::Stands::new(s);
    let about = front::Known::new(s).with(s, pictures);
    let merged = want.rings.first().is_some_and(|r| *r > 0.0);
    let lies = if merged { vec![0; s.parts.len()] } else { layers(s) };
    let gap = |away: f32| if merged { apart(away) } else { LIES };
    // What was made already, for the other shapes.
    let made: RefCell<Vec<(Make, Cooked)>> = RefCell::default();
    let cook = |m: &Make| -> Cooked {
        if let Some(c) = made.borrow().iter().find(|c| c.0 == *m) { return c.1.clone() }
        let c = Rc::new(held(s, m, over, &about));
        made.borrow_mut().push((*m, c.clone()));
        c
    };
    of.into_iter().filter_map(|(at, parts)| {
        let mut levels: Vec<Level> = vec![];
        let meshes_of = |cooked: &front::Held| parts.iter().filter_map(|&n| Some((cooked[n].clone()?, s.parts[n].own, opaque(s.parts[n].mesh.texture), if merged { 0 } else { (lies[n] + cooked.more[n]).min(LAYERS) }))).collect::<Vec<_>>();
        let triangles = |cooked: &[Option<Arc<Mesh>>]| parts.iter().filter_map(|&n| cooked[n].as_ref()).map(|m| m.triangles.len()).sum::<usize>();
        let finish = |m: &Make, from: f32, least: f32| {
            let c = cook(m);
            Some(Level { make: Some(*m), from, least, loose: stands.loose(s, m.hold, &c, &parts), ..level(&meshes_of(&c), m.error)? })
        };
        let trial = want.court.and_then(|c| c.trial(parts.iter().map(|&n| (want.whole.map_or(&s.parts[n].mesh, |w| &w[n]), s.parts[n].own)), s.plant));
        for (j, &from) in want.rings.iter().enumerate() {
            let last = levels.last().map(|l| l.corners.len() / 3);
            let Some(trial) = &trial else {
                // Nobody judges it: by the error alone.
                let k = ((j + 1) * LEVELS.len() / want.rings.len()).min(LEVELS.len() - 1);
                for k in if j == 0 { 0..k } else { k..k + 1 } {
                    let m = Make::of(k, LEVELS[k]);
                    let m = Make { gap: gap(m.from), merged, ..m };
                    let n = triangles(&cook(&m));
                    if n > 0 && levels.last().is_none_or(|l| (n as f32) < (l.corners.len() / 3) as f32 * SAVES) { levels.extend(finish(&m, if j == 0 { 0.0 } else { from }, 0.0)) }
                }
                continue;
            };
            let all = makes(s, want.rings, j);
            // Not from one distance alone: what is thin is there from one and not from the next.
            let seen = trial.looks(&if j == 0 && from == 0.0 { [law::NEAREST, 300.0, 900.0] } else { [from, from * 1.25, from * 1.6] });
            // The finest is for who stands before it: nothing better comes when one walks nearer. A rock and a road may be flatter.
            let strict = j == 0 && from == 0.0 && !s.plant && !s.rock && !s.road;
            let dear = if strict { DEAREST } else { DEAR };
            let close = |c: &front::Held| if strict { trial.close(&seen, 300.0, &meshes_of(c)) } else { [0.0; 2] };
            let good = |of: &[Make]| {
                let mut of: Vec<_> = of.iter().map(|m| { let c = cook(m); (triangles(&c), *m, c) }).collect();
                of.sort_by_key(|m| m.0);
                of.dedup_by_key(|m| m.0);
                of.into_iter().find(|(_, _, c)| trial.passes(&seen, &meshes_of(c), law::Which::Law)).map(|m| (m.0, m.1))
            };
            // The coarsest that will do; what is finer than one that will do does too, nearly always.
            let (mut low, mut high, mut best) = (0, all.len(), None);
            while low < high {
                let half = (low + high) / 2;
                match good(&all[half]) {
                    Some(m) => (best, low) = (Some(m), half + 1),
                    None => high = half,
                }
            }
            // A finer one may still have fewer triangles, for it needs fewer of the small parts.
            if low > 1 {
                let near: Vec<Make> = all[(low - 1).saturating_sub(FINER)..low - 1].iter().flatten().copied().collect();
                best = good(&near).filter(|n| best.is_none_or(|b| n.0 < b.0)).or(best);
            }
            // Whoever stands before it sees more than the law asks. What fails there takes the next finer make that does not, and at last the game's own triangles.
            if strict && best.is_some_and(|b| close(&cook(&b.1)).iter().any(|v| *v > 1.0)) {
                let clear = |of: &[Make]| {
                    let mut of: Vec<_> = of.iter().map(|m| (triangles(&cook(m)), *m)).collect();
                    of.sort_by_key(|m| m.0);
                    of.dedup_by_key(|m| m.0);
                    of.into_iter().find(|m| { let c = cook(&m.1); close(&c).iter().all(|v| *v <= 1.0) && trial.passes(&seen, &meshes_of(&c), law::Which::Law) })
                };
                let all: Vec<&Vec<Make>> = all.iter().filter(|g| g[0].error <= best.map_or(f32::MAX, |b| b.1.error)).collect();
                best = (0..all.len()).rev().find_map(|k| Some((k, clear(all[k])?))).map(|(k, b)| {
                    // As above: a finer one may need fewer of the small parts.
                    let near: Vec<Make> = all[k.saturating_sub(2)..k].iter().flat_map(|g| g.iter().copied()).collect();
                    clear(&near).filter(|n| n.0 < b.0).unwrap_or(b)
                });
            }
            // Where none will do, not even the finest: the one with the fewest triangles that lacks hardly more than that one of what it lacks, and
            // keeps the law in the rest. Where that is dearer than one thing may be: of the others the one that is nearly as good as the best.
            let (n, m) = best.filter(|b| b.0 <= dear).unwrap_or_else(|| {
                let mut of: Vec<_> = all.iter().flatten().map(|m| (triangles(&cook(m)), *m)).collect();
                of.sort_by_key(|m| m.0);
                of.dedup_by_key(|m| m.0);
                of.truncate(of.iter().filter(|m| m.0 <= dear).count().max(1));
                let each = |m: &Make| { let c = cook(m); let ([a, b, d, g], [e, f]) = (trial.each(&seen, &meshes_of(&c)), close(&c)); [a, b, d, g, e, f] };
                let may = each(&all[0][0]).map(|v| (v * NEARLY).max(1.0));
                let mut worst = vec![];
                for m in &of {
                    let e = each(&m.1);
                    if e.iter().zip(&may).all(|(e, may)| e <= may) { return *m }
                    worst.push(e.into_iter().fold(0.0, f32::max));
                }
                let least = worst.iter().copied().fold(f32::MAX, f32::min);
                of[worst.iter().position(|o| *o <= least * NEARLY).unwrap_or(0)]
            });
            let (few, plain) = (n, m);
            let (n, m) = if from == 0.0 || merged || s.plant || s.road { (n, m) } else { worth(DOTS[usize::from(s.rock)], &all, (n, m), last.map_or(dear, |l| (l as f32 * SAVES) as usize), &|m| triangles(&cook(m)), &|m| trial.changed(&seen, from, &meshes_of(&cook(m))), &|m| trial.passes(&seen, &meshes_of(&cook(m)), law::Which::Law)) };
            if n == 0 || last.is_some_and(|l| n as f32 >= l as f32 * SAVES) { continue }
            let least = |m: &Make, from: f32| if j == 0 { 0.0 } else { trial.least(from, &meshes_of(&cook(m))).max(if merged { 0.0 } else { (front::gone(s, &about, &parts, &cook(m)) * FOCAL / WINDOW).min(from) }) };
            levels.extend(finish(&m, from, least(&m, from)));
            // A place that is full can only become lighter by what is coarse: the last one of all stays as light as the law allows.
            if j + 1 == want.rings.len() && (few as f32) < n as f32 * SAVES { levels.extend(finish(&plain, from * LAST, least(&plain, from * LAST))) }
        }
        // Ever coarser ones, made when one is asked for.
        let more: RefCell<Vec<(f32, Cooked)>> = RefCell::default();
        let count = |l: &Level| l.corners.len() / 3;
        // From where a card would stand for it if it had one.
        let small = (length(s.low, s.high) * FOCAL / CARD).max(want.rings.get(1).copied().unwrap_or(0.0));
        if lump { levels.retain(|l| l.from <= small) }
        for most in if lump { LUMPS } else { [usize::MAX; 2] } {
            let Some((last, many)) = levels.last().map(|l| (l.error, count(l))).filter(|l| l.1 > most) else { continue };
            // The finest that is coarse enough: first how far it takes, then between the last two.
            let (mut best, mut low, mut high) = (None, last, None);
            for _ in 0..12 {
                let error = high.map_or(low * 1.5, |h: f32| (low * h).sqrt());
                if error > length(s.low, s.high) { break }
                let known = more.borrow().iter().find(|m| m.0 == error).map(|m| m.1.clone());
                let known = known.unwrap_or_else(|| { let c = Rc::new(held(s, &Make { from: small, gap: gap(small), merged, ..Make::of(LEVELS.len() - 1, error) }, over, &about)); more.borrow_mut().push((error, c.clone())); c });
                let meshes = meshes_of(&known);
                let level = |meshes: &_, error: f32| level(meshes, error).map(|l| Level { from: small, least: small, loose: stands.loose(s, error, &known, &parts), ..l });
                match meshes.iter().map(|m| m.0.triangles.len()).sum::<usize>() {
                    0 => high = Some(error),
                    n if n <= most => { best = level(&meshes, error); high = Some(error); if n > most / 2 { break } }
                    _ => { if high.is_none() { best = level(&meshes, error); } low = error }
                }
            }
            if let Some(b) = best.filter(|b| (count(b) as f32) < many as f32 * SAVES) {
                levels.truncate(LEVELS.len() - 1);
                levels.push(b);
            }
        }
        if let Some(l) = levels.first_mut() { (l.from, l.least) = (0.0, 0.0) }
        let (low, high) = bounds(levels.iter().flat_map(|l| l.corners.iter().map(|p| &p.position)))?;
        Some((at, Shape { levels, parts: parts.iter().map(|&n| n as u32).collect(), wall: 0, low, high }))
    }).take(255).collect()
}

fn box_at(at: &Transform, low: [f32; 3], high: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let corners: [[f32; 3]; 8] = std::array::from_fn(|c| at.place(std::array::from_fn(|i| if c >> i & 1 == 0 { low[i] } else { high[i] })));
    bounds(corners.iter()).unwrap_or_default()
}

/// In which of `LOOKS` looks around a box is in view.
fn looks(eye: &[f32; 3], low: &[f32; 3], high: &[f32; 3], ways: &[[[f32; 2]; 2]; LOOKS]) -> u16 {
    ways.iter().enumerate().fold(0, |m, (w, sides)| {
        let inside = sides.iter().all(|n| (0..2).map(|k| n[k] * (if n[k] > 0.0 { high[k] } else { low[k] } - eye[k])).sum::<f32>() >= 0.0);
        m | u16::from(inside) << w
    })
}

fn ways() -> [[[f32; 2]; 2]; LOOKS] {
    std::array::from_fn(|w| {
        let yaw = w as f32 * std::f32::consts::TAU / LOOKS as f32;
        [(yaw - HALF).sin_cos(), (yaw + HALF).sin_cos()].map(|(s, c)| [s, c]).into_iter().enumerate().map(|(i, [s, c])| if i == 0 { [-s, c] } else { [s, -c] }).collect::<Vec<_>>().try_into().unwrap()
    })
}

/// One thing that may be drawn for a place.
struct May {
    thing: u32,
    model: u32,
    shape: u8,
    near: f32,
    scale: f32,
    card: bool,
    seen: Vec<u16>,
    part: f32,
    /// Dots of the pictures all around that show it, on the average of the eyes.
    dots: f32,
    level: u8,
}

/// The room in which it is found out what hides what: which batch is of which candidate (or patch of the ground), and which group.
struct Stage {
    room: Room,
    of: Vec<(u32, u8)>,
}

/// A group that is drawn: whose it is, its box, its triangles and batches.
type Piece = (u32, [f32; 3], [f32; 3], u32, u32);

/// A stage, how often its batches are seen, the groups of which something is, those as pieces, and each look of each eye as in `List::heavy`.
struct Scene {
    stage: Stage,
    seen: Vec<u32>,
    masks: Vec<u64>,
    parts: Vec<Piece>,
    sums: Vec<[u32; 5]>,
}

impl Stage {
    /// How many dots of the pictures all around an eye show each batch. `visible::weigh` counts one for all of a batch with holes or that shines
    /// through, however large it is; here it counts for a quarter of its surface, as in `Source::left`. Else a sign or a fence is worth nothing.
    fn weigh(&self, eye: [f32; 3]) -> Vec<u32> {
        let mut seen = room::visible::weigh(&self.room, eye);
        for (n, b) in seen.iter_mut().zip(&self.room.batches).filter(|b| *b.0 > 0 && b.1.texture == 1) {
            let area: f32 = self.room.vertices[b.first as usize..(b.first + b.count) as usize].as_chunks::<3>().0.iter().map(|t| {
                let [u, v]: [[f32; 3]; 2] = [1, 2].map(|k| std::array::from_fn(|i| t[k].position[i] - t[0].position[i]));
                (0..3).map(|i| (u[i] * v[(i + 1) % 3] - u[(i + 1) % 3] * v[i]).powi(2)).sum::<f32>().sqrt() / 2.0
            }).sum();
            let far = (0..3).map(|i| ((b.min[i] + b.max[i]) / 2.0 - eye[i]).powi(2)).sum::<f32>().sqrt();
            *n = (*n).max((area / 4.0 * (WEIGHED / far.max(100.0)).powi(2)) as u32);
        }
        seen
    }
}

/// Whether a card may stand for a model: not for one that fills it, nor for one that is flat.
fn stands(s: &Source, portrait: &room::Image) -> bool {
    let there = portrait.rgba.iter().filter(|p| p[3] > 0).count() as f32 / portrait.rgba.len().max(1) as f32;
    let size: [f32; 3] = std::array::from_fn(|i| s.high[i] - s.low[i]);
    (s.plant || there <= FULL) && size[2] >= FLAT * size[0].min(size[1])
}

/// What lies on another thing, as a sign on its wall, stays before it however coarse that is, as in `Land::new`: all that lies on one thing
/// becomes the shape of the first of these, made together with the wall.
fn carry(world: &World, sources: &[Option<Source>], models: &mut Vec<Model>, things: &mut [Thing], pictures: &Pictures, loose: &HashSet<u32>) {
    let to = belongs(&things.iter().map(|t| (t.at, sources[t.model as usize].as_ref())).collect::<Vec<_>>());
    // What can be taken cannot be one with something else.
    let to: Vec<Option<usize>> = to.into_iter().zip(things.iter()).map(|(to, t)| to.filter(|_| !loose.contains(&t.id))).collect();
    let mut on: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in (0..things.len()).filter(|&i| to[i].is_some()) {
        let mut j = i;
        while let Some(k) = to[j] {
            j = k; // always larger, so this ends
        }
        on.entry(j).or_default().push(i);
    }
    let made: Vec<(usize, Vec<usize>, Model)> = on.into_par_iter().filter_map(|(j, on)| {
        let from = things[on[0]].at.inverse();
        let source = |i: usize| sources[things[i].model as usize].as_ref();
        let at = |i: usize| Some(parts_at(source(i)?, &from.after(&things[i].at)).collect::<Vec<_>>());
        let of = |parts: Vec<model::Part>, i: usize| {
            // They have their pictures already, by the numbers of the parts that were made of them.
            Source::of(model::Model { parts, ..Default::default() }, &world.models[things[i].model as usize], |file, alpha| pictures.known(file, alpha))
        };
        let mut under_it = of(at(j)?, j);
        front::copy_windows(&mut under_it);
        let (s, wall) = joined(under_it, of(on.iter().filter_map(|&i| at(i)).flatten().collect(), on[0]));
        let first = things[on[0]].model;
        let m = &models[things[j].model as usize];
        // Each with the shape of the wall on which it lies: one end of a house may be drawn coarser than the other.
        let mut of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for n in wall..s.parts.len() {
            let at = things[j].at.inverse().place(things[on[0]].at.place(s.parts[under(&s, wall, n)].middle));
            let far = |b: &Shape| (0..3).map(|i| (b.low[i] - at[i]).max(at[i] - b.high[i]).max(0.0).powi(2)).sum::<f32>();
            let shape = m.shapes.iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map_or(0, |s| s.0);
            of.entry(shape).or_default().push(n);
        }
        let scale = things[j].at.scale / things[on[0]].at.scale.max(1e-3);
        let lies = layers(&s);
        let shapes: Vec<Shape> = of.iter().filter_map(|(&k, its)| carried(&s, &lies, wall, k, its, &m.shapes.get(k).map_or(vec![(0.0, Wall::NONE)], |w| made(w, scale)), pictures)).collect();
        let (low, high) = bounds(shapes.iter().flat_map(|s| [&s.low, &s.high]))?;
        let whole = s.parts[wall..].iter().map(|p| (p.mesh.clone(), p.own)).collect();
        Some((j, on, Model { whole: Some(Arc::new(whole)), low, high, shapes, of: Some(first), carried: true, solid: models[first as usize].solid, ..Model::none() }))
    }).collect();
    for (j, on, m) in made {
        on.iter().for_each(|&i| (things[i].on, things[i].within) = (Some(j as u32), i != on[0]));
        let t = &mut things[on[0]];
        (t.low, t.high) = box_at(&t.at, m.low, m.high);
        t.model = models.len() as u32;
        models.push(m);
    }
}

impl Source {
    /// Gives back the memory of what was reduced and measured on the way. Asked again it would all come out the same.
    fn forget(&self) {
        self.parts.iter().for_each(|p| drop(std::mem::take(&mut *p.levels.lock().unwrap())));
        drop(std::mem::take(&mut *self.over.lock().unwrap()));
    }
}

/// All cells of a world.
fn all_of(world: &World) -> (Grid, Grid) {
    world.cells.keys().fold(((i32::MAX, i32::MAX), (i32::MIN, i32::MIN)), |(l, h), g| ((l.0.min(g.0), l.1.min(g.1)), (h.0.max(g.0), h.1.max(g.1))))
}

impl<'a> Shared<'a> {
    /// `keep`: the sources stay, for pictures.
    /// `area`: the cells for whose places there will be lists. A model that stands nowhere near them is not judged, which takes long.
    pub fn new(places: &'a Places<'a>, world: &'a World, day: &Day, keep: bool, without: &HashSet<u32>, loose: &HashSet<u32>, area: Option<(Grid, Grid)>, done: &(dyn Fn(usize, usize) + Sync)) -> Shared<'a> {
        let game = places.game;
        let pictures = Pictures::new(day);
        give::number(places, world, &pictures);
        let mut sources: Vec<Option<Source>> = world.models.par_iter().zip(&world.lit).map(|(path, &lit)| if world.trees.contains_key(path) { None } else { Source::new(game, path, lit, 128, &pictures) }).collect();
        far::mark(game, &mut sources, &pictures);
        sources.par_iter_mut().flatten().for_each(|s| front::copy_windows(s));
        // How high the ground is about where the things of a model stand, in its own space.
        let mut grounds: Vec<Vec<f32>> = vec![vec![]; world.models.len()];
        for i in world.cells.values().flat_map(|c| &c.items) {
            let t = i.at.translation;
            grounds[i.model].extend(world.ground(t[0], t[1]).map(|g| (g - t[2]) / i.at.scale));
        }
        let grounds: Vec<Option<f32>> = grounds.into_iter().map(|mut g| { g.sort_by(f32::total_cmp); g.get(g.len() / 2).copied() }).collect();
        let near = |g: &Grid| area.is_some_and(|(low, high)| (low.0 - 2..=high.0 + 2).contains(&g.0) && (low.1 - 2..=high.1 + 2).contains(&g.1));
        let judged: HashSet<usize> = world.cells.iter().filter(|c| near(c.0)).flat_map(|c| &c.1.items).map(|i| i.model).collect();
        let court = law::Court::new(&pictures, day);
        let ready = std::sync::atomic::AtomicUsize::new(0);
        let made: Vec<Option<Model>> = world.models.par_iter().zip(&sources).enumerate().map(|(i, (path, s))| {
            done(ready.fetch_add(1, std::sync::atomic::Ordering::Relaxed), world.models.len());
            let none = Model { of: Some(i as u32), ..Model::none() };
            if let Some((size, picture)) = world.trees.get(path) {
                let r = size[0] / 2.0;
                return Some(Model { low: [-r, -r, 0.0], high: [r, r, size[1]], plant: true, tree: Some((*size, picture.clone())), card: true, ..none });
            }
            let s = s.as_ref()?;
            let card = stands(s, &trial::portrait_even(game, &s.model, s.low, s.high, day));
            let over = |p: &[f32; 3]| grounds[i].map(|g| p[2] - g);
            let shapes = shapes(s, Want { court: judged.contains(&i).then_some(&court), rings: &RINGS, whole: None }, (length(s.low, s.high) > 2.0 * SHAPE).then_some(SHAPE), !card, Some(&over), &pictures);
            s.forget();
            let c = Collision::build(&s.solid).ok()?;
            let raw: Vec<u8> = c.triangles.iter().flatten().flatten().enumerate().flat_map(|(k, v)| (((v - c.origin[k % 3]) / c.step) as u16).to_le_bytes()).chain(c.indices.iter().flat_map(|i| i.to_le_bytes())).collect();
            let solid = (c.triangles.len() as u32, (c.triangles.len() * 24 + c.indices.len() * 2 + c.starts.len() * 4) as u32, pack::whole(&raw).len() as u32);
            let far = path.strip_suffix(".nif").is_some_and(|p| game.model(&format!("{p}_lod.nif")).is_ok());
            Some(Model { shapes, low: s.low, high: s.high, plant: s.plant, wall: s.parts.iter().any(|p| p.wall), road: s.road, rock: s.rock, far, solid, card, ..none })
        }).collect();
        let (low, high) = (world.cells.keys().fold((i32::MAX, i32::MAX), |l, g| (l.0.min(g.0), l.1.min(g.1))), world.cells.keys().fold((i32::MIN, i32::MIN), |h, g| (h.0.max(g.0), h.1.max(g.1))));
        let all = Spot { low: [low.0 as f32 * CELL, low.1 as f32 * CELL], high: [high.0 as f32 * CELL, high.1 as f32 * CELL] };
        let (of, mut merged): (Vec<Grid>, Vec<Source>) = trial::block_files(world, &all, 4.0).par_iter().filter_map(|f| Some((trial::block_of(f)?, Source::new(game, f, None, 256, &pictures)?))).unzip();
        let mut whole: Vec<Vec<Mesh>> = merged.iter().map(|s| s.parts.iter().map(|p| p.mesh.clone()).collect()).collect();
        far::holes(game, &mut whole, &pictures);
        far::cut(game, &mut merged, &pictures, &day.grade.texture());
        // The other side of a board is gone, for both are drawn anyway: nobody misses it.
        merged.iter().zip(&mut whole).flat_map(|(s, w)| s.parts.iter().zip(w)).filter(|p| p.0.mesh.triangles.is_empty()).for_each(|p| *p.1 = Mesh::default());
        let dark = far::dark(game, &merged, &pictures);
        assert!(dark.is_empty(), "{} opaque pieces far away show what is clear in their picture: {:?}", dark.len(), dark.first());
        // One shape a tile, which is a cell.
        let whose = edge::Whose::new(game, world);
        let far: Vec<(Grid, Model)> = merged.par_iter().zip(&of).zip(&whole).flat_map_iter(|((s, of), whole)| {
            let tile = |p: &Part| bounds(p.mesh.points.iter().map(|q| &q.position)).map_or([of.0, of.1], |(low, high)| edge::tile(&whose, *of, &low, &high, &p.middle).into());
            let made = divided(s, Want { court: area.map(|_| &court), rings: &FAR_RINGS, whole: Some(whole) }, tile, false, Some(&|p: &[f32; 3]| Some(p[2] - world.ground(p[0], p[1])?)), &pictures);
            s.forget();
            made.into_iter().map(|(at, sh)| ((at[0], at[1]), Model { whole: keep.then(|| Arc::new(sh.parts.iter().map(|&n| (whole[n as usize].clone(), s.parts[n as usize].own)).collect())), low: sh.low, high: sh.high, shapes: vec![sh], wall: true, far: true, ..Model::none() }))
        }).collect();
        drop((merged, whole));
        let mut models: Vec<Model> = made.into_iter().map(|m| m.unwrap_or_else(Model::none)).collect();
        // As `Given::solid` has it.
        let solids: Vec<Vec<Triangle>> = sources.par_iter().zip(&models).map(|(s, m)| {
            let Some(s) = s else { return vec![] };
            let drawn = if s.rock && !s.solid.is_empty() { m.rock() } else { vec![] };
            if drawn.is_empty() { s.solid.clone() } else { drawn }
        }).collect();
        let [floors, climbed, any] = stand::floors(world, |m| &solids[m], |m| sources[m].as_ref().is_some_and(|s| s.rock), |i| !without.contains(&i.id));
        let mut things = vec![];
        let mut cells = HashMap::new();
        for (g, c) in &world.cells {
            let from = things.len();
            for i in c.items.iter().filter(|i| !without.contains(&i.id)) {
                let m = &models[i.model];
                if m.shapes.is_empty() && m.tree.is_none() {
                    continue;
                }
                let (low, high) = box_at(&i.at, m.low, m.high);
                things.push(Thing { model: i.model as u32, id: i.id, at: i.at, low, high, on: None, within: false });
            }
            cells.insert(*g, from..things.len());
        }
        carry(world, &sources, &mut models, &mut things, &pictures, loose);
        if keep {
            models.iter_mut().zip(sources).for_each(|(m, s)| m.source = s);
        }
        let mut tiles = HashMap::new();
        for (g, m) in far {
            tiles.insert(g, things.len() as u32);
            things.push(Thing { model: models.len() as u32, id: 0, at: Transform::IDENTITY, low: m.low, high: m.high, on: None, within: false });
            models.push(m);
        }
        let grounds = world.cells.par_iter().filter_map(|(g, c)| Some((*g, ground(c.land.as_ref()?)?))).collect::<Vec<_>>().into_iter().collect();
        let ground_pictures = world.grounds.iter().filter_map(|(t, f)| Some((*t, pictures.get(game, f, Alpha::Opaque, 128)? as u16))).collect();
        let count = pictures.count_all();
        let sizes = (0..count).into_par_iter().map(|t| sizes(&pictures.at(t))).collect();
        Shared { world, models, things, cells, tiles, grounds, dims: HashMap::new(), pictures, sizes, ground_pictures, tight: RwLock::default(), floors, climbed, any, loose: loose.clone() }
    }

    /// The game's file of a model.
    pub(super) fn path(&self, model: u32) -> Option<&String> {
        self.world.models.get(self.models[model as usize].of? as usize)
    }

    /// Where one can stand in a square and a little beyond it: a few places far from each other, and up to half as many more on the rocks there.
    fn eyes(&self, spot: &Spot, most: usize) -> Vec<[f32; 3]> {
        let (low, high) = (grid_of(spot.low[0] - 100.0, spot.low[1] - 100.0), grid_of(spot.high[0] + 100.0, spot.high[1] + 100.0));
        let near = |f: &&[f32; 3]| spot.gap([f[0], f[1]], [f[0], f[1]]) < 100.0;
        let cells = || (low.1..=high.1).flat_map(|y| (low.0..=high.0).map(move |x| (x, y)));
        let mut floors: Vec<[f32; 3]> = cells().filter_map(|g| self.floors.get(&g)).flatten().filter(near).copied().collect();
        if floors.is_empty() {
            floors.extend(stand::least_bad(self.world, &cells().filter_map(|g| self.any.get(&g)).flatten().filter(near).copied().collect::<Vec<_>>()));
        }
        let mut climbed: Vec<[f32; 3]> = cells().filter_map(|g| self.climbed.get(&g)).flatten().filter(near).copied().collect();
        // The first eye is on the last of them: on the highest.
        climbed.sort_by(|a, b| a[2].total_cmp(&b[2]));
        let apart = |of: &[[f32; 3]], most: usize| {
            let mut out: Vec<[f32; 3]> = vec![];
            let mut far = vec![f32::MAX; of.len()];
            while out.len() < most {
                let Some((i, d)) = far.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { break };
                if *d < 60.0 {
                    break;
                }
                let p = of[i];
                of.iter().zip(&mut far).for_each(|(f, d)| *d = d.min(length(*f, p)));
                // From behind and above every second time, as the camera behind the player.
                out.push([p[0], p[1], p[2] + if out.len() % 2 == 0 { 114.0 } else { 185.0 }]);
            }
            out
        };
        [apart(&floors, most), apart(&climbed, most.div_ceil(2))].concat()
    }

    fn may(&self, spot: &Spot) -> Vec<May> {
        let here = grid_of(spot.low[0], spot.low[1]);
        let n = 5;
        let mut out = vec![];
        for g in (here.1 - n..=here.1 + n).flat_map(|y| (here.0 - n..=here.0 + n).map(move |x| (x, y))) {
            let tile = [g.0.div_euclid(TILE), g.1.div_euclid(TILE)].map(|v| (v * TILE) as f32 * CELL);
            let Some(of) = self.cells.get(&g).filter(|_| spot.gap(tile, tile.map(|v| v + TILE as f32 * CELL)) < THINGS * CELL) else { continue };
            for i in of.clone().filter(|&i| !self.things[i].within) {
                let t = &self.things[i];
                let m = &self.models[t.model as usize];
                let near = spot.gap([t.low[0], t.low[1]], [t.high[0], t.high[1]]);
                let size = length(m.low, m.high) * t.at.scale * FOCAL / near.max(300.0);
                // (What can be taken also where it is only a few dots.)
                if !(near < TAKEN && self.loose.contains(&t.id)) && (size < trial::LEAST || near > ALL * CELL && size < LARGE && !m.far) {
                    continue;
                }
                let card = m.tree.is_some() || m.card && near >= RINGS[1] && size < if m.plant { trial::PLANT } else { CARD } && !(near > ALL * CELL);
                let one = |shape: u8, near: f32| May { thing: i as u32, model: t.model, shape, near, scale: t.at.scale.max(0.01), card, seen: vec![], part: 1.0, dots: 100.0, level: 0 };
                if card || m.shapes.len() == 1 {
                    out.push(one(0, near));
                } else {
                    out.extend(m.shapes.iter().enumerate().map(|(k, s)| {
                        let (low, high) = box_at(&t.at, s.low, s.high);
                        one(k as u8, spot.gap([low[0], low[1]], [high[0], high[1]]))
                    }));
                }
            }
        }
        let t = (here.0.div_euclid(TILE), here.1.div_euclid(TILE));
        for g in (t.1 - 10..=t.1 + 10).flat_map(|y| (t.0 - 10..=t.0 + 10).map(move |x| (x, y))) {
            let low = [g.0, g.1].map(|v| (v * TILE) as f32 * CELL);
            let near = spot.gap(low, low.map(|v| v + TILE as f32 * CELL));
            let Some(&i) = self.tiles.get(&g).filter(|_| (THINGS * CELL..BLOCKS * CELL).contains(&near)) else { continue };
            out.push(May { thing: i, model: self.things[i as usize].model, shape: 0, near, scale: 1.0, card: false, seen: vec![], part: 1.0, dots: 100.0, level: 0 });
        }
        out
    }

    /// Whether all of it is listed, seen or not.
    fn always(&self, m: &May) -> bool {
        m.near < TAKEN && self.loose.contains(&self.things[m.thing as usize].id)
    }

    /// How wrong a level is on the screen, in pixels.
    fn wrong(&self, m: &May, level: u8) -> f32 {
        if level == CARDS { 0.0 } else { self.models[m.model as usize].shapes[m.shape as usize].levels[level as usize].error * m.scale * FOCAL / m.near.max(200.0) }
    }

    /// The level for how far away it is: the last whose ring has begun. `pull`: how often the outer rings have come nearer.
    fn level_of(&self, m: &May, pull: u8) -> u8 {
        if m.card {
            return CARDS;
        }
        let model = &self.models[m.model as usize];
        let levels = &model.shapes[m.shape as usize].levels;
        if model.carried {
            return levels.iter().rposition(|l| m.near >= l.from).unwrap_or(0) as u8;
        }
        let first = RINGS.get(1).copied().unwrap_or(0.0);
        let (far, near) = (pull.min(FAR_PULLS), pull.saturating_sub(FAR_PULLS));
        let now = (first * PULL.powi(near.into())).max(FIRST.min(first));
        let border = |l: &Level| if l.from <= first { l.from.min(now) } else { now + (l.from - first) * PULL.powi(far.into()) };
        // A thing that is larger than its model is seen as if it were nearer.
        levels.iter().rposition(|l| m.near >= border(l) && m.near / m.scale >= if l.from <= first && near == 0 || pull == 0 { l.from } else { l.least }).unwrap_or(0) as u8
    }

    /// What lies on another thing was laid on each of its levels, so it has always the same as that.
    fn follow(&self, may: &mut [May]) {
        for i in 0..may.len() {
            let t = &self.things[may[i].thing as usize];
            let Some(on) = t.on.filter(|_| self.models[t.model as usize].carried) else { continue };
            let shape = &self.models[t.model as usize].shapes[may[i].shape as usize];
            let its = may.iter().filter(|c| c.thing == on && c.level != CARDS && usize::from(c.shape) == shape.wall).map(|c| c.level).max();
            if let Some(level) = its { may[i].level = level.min(shape.levels.len() as u8 - 1) }
        }
    }

    fn triangles(&self, m: &May, level: u8) -> f32 {
        if level == CARDS { 4.0 } else { self.models[m.model as usize].shapes[m.shape as usize].levels[level as usize].corners.len() as f32 / 3.0 }
    }

    /// The ground as `trial::ground` chooses it: cell, patch (16: the whole cell), step.
    fn patches(&self, spot: &Spot, pixels: f32) -> Vec<(Grid, u8, usize, f32)> {
        let here = grid_of(spot.low[0], spot.low[1]);
        let n = GROUND as i32 + 1;
        let mut out = vec![];
        for g in (here.1 - n..=here.1 + n).flat_map(|y| (here.0 - n..=here.0 + n).map(move |x| (x, y))) {
            let Some(e) = self.grounds.get(&g) else { continue };
            let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
            let far = spot.gap(low, low.map(|v| v + CELL));
            if far >= GROUND * CELL {
                continue;
            }
            if let Some(k) = [1, 0].into_iter().find(|&k| far > CELL && e.whole[k] <= ground_error(pixels, far)) {
                out.push((g, 16, [16, 32][k], far));
                continue;
            }
            let dims = self.dims.get(&g);
            for (p, e) in e.patches.iter().enumerate() {
                let low = [low[0] + (p % 4) as f32 * CELL / 4.0, low[1] + (p / 4) as f32 * CELL / 4.0];
                let far = spot.gap(low, low.map(|v| v + CELL / 4.0));
                // From far away each corner has the mean around it, so all steps are as bright.
                let dim = dims.filter(|_| far <= CELL).map_or([false; 4], |d| d[p]);
                let k = (0..4).rev().find(|&k| e[k] <= ground_error(pixels, far) && !dim[k]).unwrap_or(0);
                out.push((g, p as u8, 1 << k, far));
            }
        }
        out
    }

    fn corners_of(&self, g: Grid, patch: u8, step: usize) -> Vec<[[f32; 3]; 3]> {
        let Some(h) = self.world.cells.get(&g).and_then(|c| c.land.as_ref()?.heights.as_ref()) else { return vec![] };
        let (px, py, n) = if patch == 16 { (0, 0, SIDE - 1) } else { (patch as usize % 4 * PATCH, patch as usize / 4 * PATCH, PATCH) };
        let at = |i: usize, j: usize| [g.0 as f32 * CELL + i as f32 * 128.0, g.1 as f32 * CELL + j as f32 * 128.0, h[j * SIDE + i]];
        (py..py + n).step_by(step).flat_map(|j| (px..px + n).step_by(step).map(move |i| (i, j))).flat_map(|(i, j)| [[at(i, j), at(i + step, j), at(i + step, j + step)], [at(i, j), at(i + step, j + step), at(i, j + step)]]).collect()
    }

    /// `tight`: with the groups of `Given::tighten`.
    fn stage(&self, may: &[May], ground: &[(Grid, u8, usize, f32)], tight: bool) -> Stage {
        let other = self.tight.read().unwrap();
        let blank = |alpha| Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha };
        let mut room = Room { id: 0, doors: vec![], visible: None, light: None, spawn: [0.0; 3], yaw: 0.0, background: [0; 3], collision: Collision::build(&[]).expect("nothing"), opaque: 0, textures: vec![blank(Alpha::Opaque), blank(Alpha::Cutout)], batches: vec![], vertices: vec![], loose: vec![] };
        let mut of = vec![];
        let mut add = |texture: u32, corners: &mut dyn Iterator<Item = [f32; 3]>, who: (u32, u8)| {
            let first = room.vertices.len();
            room.vertices.extend(corners.map(|position| Vertex { position, uv: [0.0; 2], color: [128; 4] }));
            let Some((min, max)) = bounds(room.vertices[first..].iter().map(|v| &v.position)) else { return };
            room.batches.push(room::Batch { texture, first: first as u32, count: (room.vertices.len() - first) as u32, min, max });
            of.push(who);
        };
        for (n, m) in may.iter().enumerate() {
            let t = &self.things[m.thing as usize];
            if m.level == CARDS {
                let c = trial::card(&t.at, self.models[m.model as usize].low, self.models[m.model as usize].high, 0, &Day::default());
                add(1, &mut c.triangles.iter().flatten().map(|&i| c.points[i as usize].position), (n as u32, 0));
                continue;
            }
            let l = other.get(&(m.model, m.shape, m.level)).filter(|_| tight).unwrap_or(&self.models[m.model as usize].shapes[m.shape as usize].levels[m.level as usize]);
            for (k, g) in l.groups.iter().enumerate() {
                for b in &l.batches[g.0 as usize..(g.0 + g.1) as usize] {
                    add(u32::from(!b.whole), &mut l.corners[b.first as usize..(b.first + b.count) as usize].iter().map(|p| t.at.place(p.position)), (n as u32, k as u8));
                }
            }
        }
        for (n, &(g, p, step, _)) in ground.iter().enumerate() {
            add(0, &mut self.corners_of(g, p, step).into_iter().flatten(), ((may.len() + n) as u32, 0));
        }
        Stage { room, of }
    }

    /// The groups that are drawn, with their boxes: whose, triangles and batches.
    fn parts(&self, stage: &Stage, may: &[May], masks: &[u64]) -> Vec<Piece> {
        let mut parts: Vec<Piece> = vec![];
        let mut last = None;
        for (b, o) in stage.room.batches.iter().zip(&stage.of).filter(|b| masks[b.1 .0 as usize] >> b.1 .1 & 1 == 1) {
            if last != Some(*o) {
                parts.push((o.0, b.min, b.max, 0, 0));
                last = Some(*o);
            }
            let p = parts.last_mut().expect("just made");
            for i in 0..3 {
                p.1[i] = p.1[i].min(b.min[i]);
                p.2[i] = p.2[i].max(b.max[i]);
            }
            p.3 += b.count / 3;
            p.4 += if (o.0 as usize) < may.len() { 1 } else { (b.count / 72).max(1) };
        }
        parts
    }

    /// What each look of each eye draws, as in `List::heavy`.
    fn sums(&self, parts: &[Piece], may: &[May], eyes: &[[f32; 3]], ways: &[[[f32; 2]; 2]; LOOKS]) -> Vec<[u32; 5]> {
        let mut sums = vec![[0u32; 5]; eyes.len() * LOOKS];
        let mut whose = vec![u32::MAX; eyes.len() * LOOKS];
        for (who, low, high, triangles, batches) in parts {
            for (k, e) in eyes.iter().enumerate() {
                let near = (0..2).map(|i| (low[i] - e[i]).max(e[i] - high[i]).max(0.0).powi(2)).sum::<f32>().sqrt() < 200.0;
                let m = looks(e, low, high, ways);
                for w in (0..LOOKS).filter(|w| m >> w & 1 == 1) {
                    let s = &mut sums[k * LOOKS + w];
                    s[0] += triangles;
                    s[1] += u32::from(std::mem::replace(&mut whose[k * LOOKS + w], *who) != *who && may.get(*who as usize).is_some_and(|m| !m.card && self.things[m.thing as usize].id != 0));
                    s[2] += 1;
                    s[3] += batches;
                    s[4] += if near { *batches } else { 0 };
                }
            }
        }
        sums
    }

    /// What is drawn with the levels that all have now.
    fn scene(&self, may: &[May], ground: &[(Grid, u8, usize, f32)], eyes: &[[f32; 3]], ways: &[[[f32; 2]; 2]; LOOKS]) -> Scene {
        let stage = self.stage(may, ground, false);
        let mut seen = vec![0u32; stage.of.len()];
        for e in eyes {
            seen.iter_mut().zip(stage.weigh(*e)).for_each(|(s, n)| *s += n);
        }
        let mut masks = vec![0u64; may.len() + ground.len()];
        stage.of.iter().zip(&seen).filter(|s| *s.1 > 0 || may.get(s.0 .0 as usize).is_some_and(|m| self.always(m))).for_each(|(o, _)| masks[o.0 as usize] |= 1 << o.1);
        let parts = self.parts(&stage, may, &masks);
        let sums = self.sums(&parts, may, eyes, ways);
        Scene { stage, seen, masks, parts, sums }
    }

    /// The list of a place. `pull`: how often the outer rings have come nearer; without it as often as it takes until the heaviest look sends at most
    /// `budget` triangles.
    fn list(&self, spot: &Spot, eyes: &[[f32; 3]], budget: f32, pull: Option<u8>) -> (List, Vec<May>, Vec<(Grid, u8, usize, f32)>, Stage) {
        let ways = ways();
        let mut may = self.may(spot);
        for m in &mut may {
            let t = &self.things[m.thing as usize];
            let (low, high) = if m.card { (t.low, t.high) } else { let s = &self.models[m.model as usize].shapes[m.shape as usize]; box_at(&t.at, s.low, s.high) };
            m.seen = eyes.iter().map(|e| looks(e, &low, &high, &ways)).collect();
        }
        let ground = self.patches(spot, GROUND_PIXELS);
        let mut now = pull.unwrap_or(0);
        let may_be = |pull: u8| if pull < FAR_PULLS { budget } else { budget * MORE };
        loop {
            may.iter_mut().for_each(|m| m.level = self.level_of(m, now));
            self.follow(&mut may);
            let Scene { stage, seen, masks, parts, sums } = self.scene(&may, &ground, eyes, &ways);
            let heavy = sums.iter().max().copied().unwrap_or_default();
            // How much of each is seen, and how much of the view it fills.
            let mut all = vec![0u32; may.len()];
            stage.room.batches.iter().zip(&stage.of).filter(|o| (o.1 .0 as usize) < may.len()).for_each(|(b, o)| all[o.0 as usize] += b.count / 3);
            let mut found = vec![0u32; may.len()];
            parts.iter().filter(|p| (p.0 as usize) < may.len()).for_each(|p| found[p.0 as usize] += p.3);
            may.iter_mut().zip(all.iter().zip(&found)).for_each(|(m, (a, f))| (m.part, m.dots) = (*f as f32 / (*a).max(1) as f32, 0.0));
            let count = may.len();
            stage.of.iter().zip(&seen).filter(|o| (o.0 .0 as usize) < count).for_each(|(o, n)| may[o.0 as usize].dots += *n as f32 / eyes.len().max(1) as f32);
            if pull.is_some() || heavy[0] as f32 <= may_be(now) || now == PULLS {
                let mut l = List { pull: now, square: ((spot.low[0] / PLACE).round() as i32, (spot.low[1] / PLACE).round() as i32), pixels: { let (n, d) = may.iter().filter(|m| m.part > 0.0 && !m.card).fold((0.0, 0.0), |s, m| (s.0 + m.dots * self.wrong(m, m.level), s.1 + m.dots)); n / f32::max(d, 1.0) }, heavy, all: [parts.iter().map(|p| p.3).sum(), parts.len() as u32], ..Default::default() };
                l.uses = may.iter().zip(&masks).filter(|m| *m.1 != 0).map(|(m, &mask)| Use { thing: m.thing, shape: m.shape, level: m.level, mask }).collect();
                let left: Vec<_> = ground.iter().zip(&masks[may.len()..]).filter(|g| *g.1 != 0).map(|g| *g.0).collect();
                l.units = self.units(spot, &may, &masks, &left);
                return (l, may, left, stage);
            }
            // The first pull with which it would be enough, by what is seen of each now.
            let total = |pull: u8| {
                let mut sums = vec![0f32; eyes.len() * LOOKS];
                may.iter().filter(|m| m.part > 0.0).for_each(|m| {
                    let n = self.triangles(m, self.level_of(m, pull)) * m.part;
                    m.seen.iter().enumerate().for_each(|(k, s)| (0..LOOKS).filter(|w| s >> w & 1 == 1).for_each(|w| sums[k * LOOKS + w] += n));
                });
                sums
            };
            let before = total(now);
            now = (now + 1..PULLS).find(|&p| total(p).iter().zip(&before).zip(&sums).all(|((a, b), s)| s[0] as f32 + a - b <= may_be(p))).unwrap_or(PULLS);
        }
    }

    fn units(&self, spot: &Spot, may: &[May], masks: &[u64], ground: &[(Grid, u8, usize, f32)]) -> Vec<Unit> {
        let mut out = BTreeSet::new();
        let other = self.tight.read().unwrap();
        // How many dots one whole picture is wide where it is nearest.
        let mut wide: HashMap<u16, f32> = HashMap::new();
        let mut wants = |t: u16, w: f32| { let e = wide.entry(t).or_default(); *e = e.max(w) };
        for (m, &mask) in may.iter().zip(masks).filter(|m| *m.1 != 0) {
            if m.level == CARDS {
                out.insert(Unit::Card(m.model as u16));
                continue;
            }
            out.insert(Unit::Shape(m.model as u16, m.shape, m.level));
            let l = other.get(&(m.model, m.shape, m.level)).unwrap_or(&self.models[m.model as usize].shapes[m.shape as usize].levels[m.level as usize]);
            for g in l.groups.iter().enumerate().filter(|g| mask >> g.0 & 1 == 1).map(|g| g.1) {
                for b in &l.batches[g.0 as usize..(g.0 + g.1) as usize] {
                    wants(b.texture as u16, b.wide * m.scale * FOCAL / m.near.max(100.0));
                }
            }
        }
        for &(g, p, step, far) in ground {
            let distant = far > CELL;
            out.insert(Unit::Ground(g.0 as i8, g.1 as i8, p, step as u8, distant));
            if !distant {
                for t in self.world.cells[&g].land.iter().flat_map(|l| &l.layers).filter(|l| p == 16 || l.quadrant == (p % 4 / 2) + (p / 4 / 2) * 2).filter_map(|l| self.ground_pictures.get(&l.texture)) {
                    wants(*t, 256.0 * FOCAL / far.max(100.0));
                }
            }
        }
        // All of them smaller until they fit into the graphics memory.
        let mut less = 1.0;
        loop {
            let sides: Vec<Unit> = wide.iter().map(|(&t, &w)| Unit::Texture(t, side_of(w * less))).collect();
            if sides.iter().map(|&u| self.bytes_of(u).0 as usize).sum::<usize>() <= give::TEXTURES || less < 0.05 {
                out.extend(sides);
                break;
            }
            less *= 0.8;
        }
        let here = grid_of(spot.low[0], spot.low[1]);
        for g in (-1..=1).flat_map(|y| (-1..=1).map(move |x| (here.0 + x, here.1 + y))).filter(|g| self.cells.contains_key(g)) {
            let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
            if spot.gap(low, low.map(|v| v + CELL)) < 1536.0 {
                out.insert(Unit::Cell(g.0 as i8, g.1 as i8));
            }
            let near = self.cells[&g].clone().map(|i| &self.things[i]).filter(|t| self.models[t.model as usize].solid.0 > 0 && spot.gap([t.low[0], t.low[1]], [t.high[0], t.high[1]]) < 1536.0);
            out.extend(near.map(|t| Unit::Solid(t.model as u16)));
        }
        out.insert(Unit::List((spot.low[0] / PLACE).round() as i16, (spot.low[1] / PLACE).round() as i16));
        out.into_iter().collect()
    }

    /// Bytes in memory and packed on the disc. Those of the ground and the lists come from `Book`.
    fn bytes_of(&self, u: Unit) -> (u32, u32) {
        match u {
            Unit::Shape(m, s, l) => { let l = &self.models[m as usize].shapes[s as usize].levels[l as usize]; (l.ram, l.disc) }
            // Four triangles, and 64 x 64 dots in 16 colours; what these pack to is a guess.
            Unit::Card(_) => (packet::size(12) as u32 + packet::BATCH as u32 + 2048 + 64, 1500),
            Unit::Texture(t, side) => { let k = side as usize; (self.sizes[t as usize].ram[k], self.sizes[t as usize].disc[k]) }
            Unit::Solid(m) => { let s = self.models[m as usize].solid; (s.1, s.2) }
            _ => (0, 0),
        }
    }

    /// The real bytes of a patch of the ground. A corner needs two bytes more than others: its normal, and a colour that is not grey.
    fn ground_bytes(&self, u: Unit) -> (u32, u32) {
        let Unit::Ground(x, y, patch, step, distant) = u else { return (0, 0) };
        let g = (i32::from(x), i32::from(y));
        let Some(l) = self.world.cells.get(&g).and_then(|c| c.land.as_ref()) else { return (0, 0) };
        let mut kinds: BTreeMap<Option<u32>, Vec<Point>> = BTreeMap::new();
        let shares: Vec<_> = if distant { vec![] } else { (0..4).map(|q| weights(l, q)).collect() };
        for pair in self.corners_of(g, patch, step as usize).chunks(2) {
            let low = pair[0][0];
            let at = [0, 1].map(|i| ((low[i] - [x, y][i] as f32 * CELL) / 128.0) as usize);
            let texture = if distant { None } else {
                let q = &shares[at[1] / 16 * 2 + at[0] / 16];
                let k = at[1] % 16 * 17 + at[0] % 16;
                q.iter().max_by(|a, b| a.1[k].total_cmp(&b.1[k])).and_then(|t| t.0)
            };
            kinds.entry(texture).or_default().extend(pair.iter().flatten().map(|p| {
                let at = [0, 1].map(|i| ((p[i] - [x, y][i] as f32 * CELL) / 128.0) as usize);
                let n = at[1] * SIDE + at[0];
                Point { position: *p, normal: l.normals.as_ref().map_or([0.0, 0.0, 1.0], |v| v[n].map(f32::from)), uv: [p[0] / 256.0, p[1] / 256.0].map(|v| v % 64.0), color: l.colors.as_ref().map_or([1.0; 3], |c| c[n].map(|v| f32::from(v) / 255.0)) }
            }));
        }
        let (mut corners, mut batches) = (vec![], vec![]);
        for some in kinds.values().flat_map(|k| k.chunks(room::file::BATCH_VERTICES)) {
            batches.push((corners.len(), some.len()));
            corners.extend_from_slice(some);
        }
        let more = corners.len() as u32 * 2;
        let (ram, disc) = bytes(&corners, &batches);
        (ram + more, disc + more / 2)
    }
}

/// 0 to 3 for the sides 16 to 128: at least three quarters of a texel a dot.
fn side_of(wide: f32) -> u8 {
    (0..3).find(|&k| (16 << k) as f32 >= wide * 0.75).unwrap_or(3)
}

fn sizes(p: &trial::Shown) -> Sizes {
    let few = |i: &room::Image| {
        let (a, b) = (i.index_to(p.alpha, 16), i);
        let seen = a.indices.iter().zip(&b.rgba).filter(|t| t.1[3] >= 128).map(|(&k, t)| (0..3).map(|c| u32::from(a.palette[k as usize][c].abs_diff(t[c]))).sum::<u32>()).sum::<u32>();
        (seen as f32 / (a.indices.len().max(1) * 3) as f32, a)
    };
    let four = p.alpha <= Alpha::Cutout && few(&p.image).0 <= 4.0;
    let mut s = Sizes { few: four, ..Default::default() };
    for k in 0..4 {
        let i = texture::even(&texture::smaller(p.image.clone(), 16 << k));
        let (mut data, colours) = if four {
            let a = few(&i).1;
            (a.indices.chunks(2).map(|c| c[0] | c.get(1).unwrap_or(&0) << 4).collect::<Vec<u8>>(), a.palette[..16].to_vec())
        } else {
            let a = i.index(p.alpha);
            (a.indices, a.palette)
        };
        data.extend(colours.iter().flatten());
        s.ram[k] = data.len() as u32;
        s.disc[k] = pack::whole(&data).len() as u32;
    }
    s
}

/// The gap that somebody runs through in five seconds, 344 units each.
const REACHED: f32 = 5.0 * 344.0;

fn spot_of((x, y): (i32, i32)) -> Spot {
    let low = [x as f32 * PLACE, y as f32 * PLACE];
    Spot { low, high: low.map(|v| v + PLACE) }
}

/// The squares that can be reached from one in five seconds, itself included.
pub fn around(s: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    let n = (REACHED / PLACE) as i32 + 1;
    let gap = |d: i32| ((d.abs() - 1).max(0) as f32) * PLACE;
    (-n..=n).flat_map(move |y| (-n..=n).map(move |x| (x, y))).filter(move |d| gap(d.0).hypot(gap(d.1)) <= REACHED).map(move |d| (s.0 + d.0, s.1 + d.1))
}

fn three(name: &str, mut v: Vec<(f64, (i32, i32))>) {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(last) = v.last() else { return };
    let at = |p: usize| v[(v.len() - 1) * p / 100].0;
    println!("{name:<52} {:>9.2} {:>9.2} {:>9.2}  at {:.0} {:.0}", at(50), at(95), last.0, (last.1 .0 as f32 + 0.5) * PLACE, (last.1 .1 as f32 + 0.5) * PLACE);
}

const KINDS: [&str; 8] = ["shapes", "cards", "textures", "ground", "solids", "cells", "lists", "far"];

/// M1, M2 and M5 of docs/map.md. `each`: only every so-manieth square. `file`: the book, for the walks.
pub fn map(places: &Places, name: &str, (low, high): (Grid, Grid), budget: f32, each: usize, file: &Path) -> Result<(), Box<dyn Error>> {
    let begun = Instant::now();
    let more = GROUND as i32 + 1;
    let world = World::read(places, name, (low.0 - more, low.1 - more), (high.0 + more, high.1 + more))?;
    let day = Day::default();
    let s = Shared::new(places, &world, &day, false, &HashSet::new(), &HashSet::new(), Some((low, high)), &|_, _| ());
    eprintln!("{:.0} s: {} models, {} things, {} tiles, {} pictures", begun.elapsed().as_secs_f32(), s.models.len(), s.things.len(), s.tiles.len(), s.sizes.len());
    // Where somebody can be.
    let mut squares = BTreeSet::new();
    for c in world.cells.iter().filter(|(g, _)| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1)).map(|c| c.1) {
        squares.extend(c.floors.iter().map(|f| ((f[0] / PLACE).floor() as i32, (f[1] / PLACE).floor() as i32)));
    }
    let squares: Vec<_> = squares.into_iter().step_by(each).collect();
    let done = AtomicUsize::new(0);
    let lists: Vec<List> = squares.par_iter().map(|&q| {
        let spot = spot_of(q);
        let eyes = s.eyes(&spot, 5);
        let l = s.list(&spot, &eyes, budget, None).0;
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        if n % 500 == 0 { eprintln!("{:.0} s: {n} of {}", begun.elapsed().as_secs_f32(), squares.len()) }
        l
    }).collect();
    println!("{} squares of {PLACE} in {} cells", lists.len(), lists.iter().map(|l| (l.square.0.div_euclid(4), l.square.1.div_euclid(4))).collect::<BTreeSet<_>>().len());

    let base = |u: Unit| match u {
        Unit::Shape(m, k, _) => Unit::Shape(m, k, s.models[m as usize].shapes[k as usize].coarsest() as u8),
        Unit::Texture(t, _) => Unit::Texture(t, 0),
        Unit::Ground(x, y, _, _, _) => Unit::Ground(x, y, 16, 32, true),
        other => other,
    };
    let used: BTreeSet<Unit> = lists.iter().flat_map(|l| l.units.iter().flat_map(|&u| [u, base(u)])).collect();
    let used: Vec<Unit> = used.into_iter().collect();
    // The lists: thing, level and parts; they are packed for 4 x 4 squares together.
    let written = |l: &List| -> Vec<u8> {
        let mut w = vec![];
        for u in &l.uses {
            w.extend((u.thing as u16).to_le_bytes());
            w.push(u.level | u.shape << 3);
            if u.level != CARDS {
                let t = &s.things[u.thing as usize];
                let n = s.models[t.model as usize].shapes[u.shape as usize].levels[u.level as usize].groups.len();
                w.extend(&u.mask.to_le_bytes()[..n.div_ceil(8)]);
            }
        }
        for u in &l.units {
            match *u {
                Unit::Ground(x, y, p, step, d) => w.extend([x as u8, y as u8, p, step | u8::from(d) << 7]),
                Unit::Texture(t, side) => w.extend((t | u16::from(side) << 14).to_le_bytes()),
                _ => {}
            }
        }
        w
    };
    let mut blocks: BTreeMap<(i32, i32), Vec<&List>> = BTreeMap::new();
    lists.iter().for_each(|l| blocks.entry((l.square.0.div_euclid(4), l.square.1.div_euclid(4))).or_default().push(l));
    let of_lists: HashMap<(i16, i16), (u32, u32)> = blocks.values().collect::<Vec<_>>().into_par_iter().flat_map_iter(|some| {
        let all: Vec<Vec<u8>> = some.iter().map(|l| written(l)).collect();
        let packed = pack::whole(&all.concat()).len();
        some.iter().zip(all).map(|(l, w)| ((l.square.0 as i16, l.square.1 as i16), (w.len() as u32, (packed / some.len()) as u32))).collect::<Vec<_>>()
    }).collect();
    let bytes: Vec<(u32, u32)> = used.par_iter().map(|&u| match u {
        Unit::Ground(..) => s.ground_bytes(u),
        Unit::List(x, y) => of_lists[&(x, y)],
        Unit::Cell(x, y) => {
            let g = (i32::from(x), i32::from(y));
            let mut w: Vec<u8> = vec![];
            for t in &s.things[s.cells[&g].clone()] {
                w.extend(t.model.to_le_bytes());
                w.extend(t.at.translation.iter().chain(&[t.at.scale]).flat_map(|v| v.to_le_bytes()));
                w.extend(gamedata::to_quat(&t.at.rotation).iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()));
            }
            w.extend(world.cells[&g].land.iter().flat_map(|l| l.heights.iter().flatten()).flat_map(|h| ((h / 8.0) as i16).to_le_bytes()));
            (w.len() as u32, pack::whole(&w).len() as u32)
        }
        _ => s.bytes_of(u),
    }).collect();
    let far = |m: u16| m as usize >= world.models.len();
    let kind = |u: Unit| match u { Unit::Shape(m, ..) => if far(m) { 7 } else { 0 }, Unit::Card(_) => 1, Unit::Texture(..) => 2, Unit::Ground(..) => 3, Unit::Solid(_) => 4, Unit::Cell(..) => 5, Unit::List(..) => 6 };
    println!("\nM1, disc, MiB: packed (as it is in memory), and how many");
    let mut whole = 0.0;
    for k in 0..8 {
        let of = |f: fn(&(u32, u32)) -> u32| used.iter().zip(&bytes).filter(|u| kind(*u.0) == k).map(|u| f64::from(f(u.1))).sum::<f64>() / 1048576.0;
        let n = used.iter().filter(|u| kind(**u) == k).count();
        whole += of(|b| b.1);
        println!("  {:<10} {:>8.1} ({:.1}) {n}", KINDS[k], of(|b| b.1), of(|b| b.0));
    }
    println!("  together   {whole:>8.1}");
    let levels: Vec<usize> = s.models[..world.models.len()].iter().flat_map(|m| m.shapes.iter().map(|s| s.levels.len())).collect();
    let all: f64 = s.models[..world.models.len()].iter().flat_map(|m| m.shapes.iter().flat_map(|s| s.levels.iter().map(|l| f64::from(l.disc)))).sum();
    println!("  all levels of all shapes, used or not: {:.1}; {} shapes, {:.2} levels each; {} of {} pictures with 16 colours", all / 1048576.0, levels.len(), levels.iter().sum::<usize>() as f32 / levels.len().max(1) as f32, s.sizes.iter().filter(|s| s.few).count(), s.sizes.len());
    // The ground as numbers that the console would make packets of.
    let plain: usize = world.cells.par_iter().filter_map(|(_, c)| c.land.as_ref()).filter_map(|l| {
        let h = l.heights.as_ref()?;
        let mut w: Vec<u8> = vec![];
        let steps: Vec<i16> = h.iter().map(|h| (h / 8.0) as i16).collect();
        let less = |i: usize| steps[i] - if i % SIDE > 0 { steps[i - 1] } else if i > 0 { steps[i - SIDE] } else { 0 };
        w.extend((0..steps.len()).map(|i| less(i) as u8));
        w.extend((0..steps.len()).map(|i| (less(i) >> 8) as u8));
        w.extend(l.normals.iter().flatten().flat_map(|n| [n[0], n[1]].map(|v| (f32::from(v) * 127.0) as i8 as u8)));
        w.extend(l.colors.iter().flatten().flat_map(|c| [c[0] & 0xf8 | c[1] >> 5, c[1] << 3 & 0xe0 | c[2] >> 3]));
        for q in 0..4 {
            let shares = weights(l, q);
            w.extend((0..256).map(|i| { let k = i / 16 * 17 + i % 16; (0..shares.len()).max_by(|&a, &b| shares[a].1[k].total_cmp(&shares[b].1[k])).unwrap_or(0) as u8 }));
        }
        Some(pack::whole(&w).len())
    }).sum();
    println!("  the ground of all {} cells as heights, normals and colours instead: {:.1}", world.cells.len(), plain as f64 / 1048576.0);

    let at: HashMap<Unit, u32> = used.iter().enumerate().map(|(i, &u)| (u, i as u32)).collect();
    let by: HashMap<(i32, i32), &List> = lists.iter().map(|l| (l.square, l)).collect();
    println!("\nin a place: median, 95%, worst");
    let show = |name: &str, f: &dyn Fn(&List) -> f64| three(name, lists.iter().map(|l| (f(l), l.square)).collect());
    show("wrong by so many pixels", &|l| f64::from(l.pixels));
    show("M5: heaviest look: triangles", &|l| f64::from(l.heavy[0]));
    show("  things", &|l| f64::from(l.heavy[1]));
    show("  parts", &|l| f64::from(l.heavy[2]));
    show("  batches", &|l| f64::from(l.heavy[3]));
    show("  batches of parts nearer than 200", &|l| f64::from(l.heavy[4]));
    show("  EE, ms by PCSX2's count (see docs)", &|l| ee(l));
    show("triangles of the whole list", &|l| f64::from(l.all[0]));
    let mib = |units: &mut dyn Iterator<Item = Unit>, k: usize| units.filter(|u| k == 9 || kind(*u) == k).map(|u| f64::from(bytes[at[&u] as usize].0)).sum::<f64>() / 1048576.0;
    show("M2: MiB for this place alone", &|l| mib(&mut l.units.iter().copied(), 9));
    if each == 1 {
        let near: Vec<((i32, i32), BTreeSet<Unit>, f64, f64)> = lists.par_iter().map(|l| {
            let there: Vec<&&List> = around(l.square).filter_map(|q| by.get(&q)).collect();
            let units: BTreeSet<Unit> = there.iter().flat_map(|l| l.units.iter().copied()).collect();
            // Only the parts that some list names.
            let mut named: HashMap<(u32, u8, u8), u64> = HashMap::new();
            there.iter().flat_map(|l| &l.uses).filter(|u| u.level != CARDS).for_each(|u| *named.entry((s.things[u.thing as usize].model, u.shape, u.level)).or_default() |= u.mask);
            let less: f64 = named.iter().map(|(&(m, k, l), mask)| {
                let l = &s.models[m as usize].shapes[k as usize].levels[l as usize];
                let not: u32 = l.groups.iter().enumerate().filter(|g| mask >> g.0 & 1 == 0).flat_map(|(_, g)| &l.batches[g.0 as usize..(g.0 + g.1) as usize]).map(|b| packet::size(b.count as usize) as u32 + packet::BATCH as u32).sum();
                f64::from(not)
            }).sum::<f64>() / 1048576.0;
            // Only the finest of the levels that somebody wants.
            let coarser: f64 = units.iter().zip(units.iter().skip(1)).filter(|(a, b)| matches!((a, b), (Unit::Shape(m, k, _), Unit::Shape(n, j, _)) if m == n && k == j) || matches!((a, b), (Unit::Texture(t, _), Unit::Texture(o, _)) if t == o)).map(|(a, b)| f64::from(bytes[at[if matches!(a, Unit::Shape(..)) { b } else { a }] as usize].0)).sum::<f64>() / 1048576.0;
            (l.square, units, less, coarser)
        }).collect();
        println!("\nM2: MiB of the store with what can be reached in 5 s: median, 95%, worst");
        let show = |name: &str, f: &dyn Fn(&((i32, i32), BTreeSet<Unit>, f64, f64)) -> f64| three(name, near.iter().map(|n| (f(n), n.0)).collect());
        show("everything", &|n| mib(&mut n.1.iter().copied(), 9));
        for (k, name) in KINDS.iter().enumerate() {
            show(&format!("  {name}"), &|n| mib(&mut n.1.iter().copied(), k));
        }
        show("everything, only the parts that are named", &|n| mib(&mut n.1.iter().copied(), 9) - n.2);
        show("  and only the finest wanted level of each", &|n| mib(&mut n.1.iter().copied(), 9) - n.2 - n.3);
        let mut worst: Vec<_> = near.iter().map(|n| (mib(&mut n.1.iter().copied(), 9), (n.0 .0.div_euclid(4), n.0 .1.div_euclid(4)))).collect();
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("over 11 MiB: {} of {}", worst.iter().filter(|w| w.0 > 11.0).count(), worst.len());
        let mut cells = vec![];
        worst.iter().for_each(|w| if !cells.contains(&w.1) && cells.len() < 12 { cells.push(w.1) });
        println!("heaviest cells {cells:?}");
    }
    // The book.
    let mut w: Vec<u8> = vec![];
    let mut put = |v: u32| w.extend(v.to_le_bytes());
    put(used.len() as u32);
    for (&u, b) in used.iter().zip(&bytes) {
        [kind(u) as u32, b.0, b.1, at[&base(u)]].into_iter().for_each(&mut put);
    }
    put(lists.len() as u32);
    for l in &lists {
        [l.square.0 as u32, l.square.1 as u32, l.units.len() as u32].into_iter().for_each(&mut put);
        l.units.iter().for_each(|u| put(at[u]));
    }
    std::fs::write(file, w)?;
    Ok(())
}

/// Milliseconds that calling the things of a list costs the EE by PCSX2's count: 2,080 cycles a thing (outdoors.md), 300 for each further part and for
/// ground, cards and merged things, which need no matrix (assumed: a call and the test of a box), and 661 for each batch of what is so near that
/// its batches are listed one by one.
fn ee(l: &List) -> f64 {
    let [_, things, parts, _, listed] = l.heavy.map(f64::from);
    (things * 2080.0 + (parts - things) * 300.0 + listed * 661.0) / 294_912.0
}

/// M3 of docs/map.md: at each of these places the list of its square as a room, against the game's own models like a piece. `budget`: triangles in
/// the heaviest look of the whole square; 0: as many as the piece there sends from the very place.
pub fn town(places: &Places, world: &World, day: &Day, without: &HashSet<u32>, land: &Pieces, at: &[[f32; 2]], budget: f32, picture: &Path) -> Result<(), Box<dyn Error>> {
    let game = places.game;
    let begun = Instant::now();
    let s = Shared::new(places, world, day, true, without, &HashSet::new(), Some(all_of(world)), &|_, _| ());
    eprintln!("{:.0} s: the shapes", begun.elapsed().as_secs_f32());
    let mut out = Pieces { low: [0.0; 2], side: PLACE, all: BTreeMap::new() };
    let made = at.par_iter().map(|&[x, y]| {
        let piece = land.at(x, y).ok_or("no piece there")?;
        let eye = [x, y, floor(piece, x, y).ok_or("no floor there")? + 114.0];
        let bare = crate::against::without_sky(Room { visible: None, ..piece.0.clone() });
        // Leaving out the sky moves the batches; so what is seen is asked before, and the sky's own triangles are taken off.
        let sky = piece.0.triangles() - bare.triangles();
        let wanted = most_sent(&piece.0, std::array::from_fn(|i| eye[i] - piece.1[i]), piece.1, 32).0;
        let q = [x, y].map(|v| (v / PLACE).floor() as i32);
        let spot = spot_of((q[0], q[1]));
        let mut eyes = s.eyes(&spot, 40);
        eyes.push(eye);
        let mut ask = if budget > 0.0 { budget } else { wanted as f32 * 1.3 };
        for round in 0..6 {
            let (list, may, ground, _) = s.list(&spot, &eyes, ask, None);
            let room = s.room(game, &spot, &eyes, &list, &may, &ground, day, &piece.0, convert::ROOM_TEXTURES);
            let (sent, batches) = most_sent(&room, eye, [0.0; 3], 32);
            let last = budget > 0.0 || round == 5 || (0.96..1.01).contains(&(sent as f32 / wanted as f32));
            if last {
                let said = format!("{x:8.0} {y:8.0}: sends {sent} in {batches} batches, the piece {wanted} with up to {sky} of the sky; wrong by {:.1} pixels, {} triangles and {} things in the list; pulled {} times", list.pixels, list.all[0], list.uses.len(), list.pull);
                return Ok((said, (q[0], q[1]), room));
            }
            ask *= wanted as f32 * 0.985 / sent as f32;
        }
        Err("no list")
    }).collect::<Result<Vec<_>, &str>>()?;
    for (said, q, room) in made {
        println!("{said}");
        out.all.insert(q, (room, [0.0; 3]));
    }
    eprintln!("{:.0} s: the lists", begun.elapsed().as_secs_f32());
    crate::against::against(game, world, day, &out, at, picture, picture.parent())?;
    eprintln!("{:.0} s: the pictures", begun.elapsed().as_secs_f32());
    Ok(())
}

/// A trial of the new land with the engine of today: the lists of the squares within so many units of a place as pieces of a land file, each a room by itself.
/// What is solid, the sky, the doors and the lowest place are those of the piece of `old` there. It shows how the land looks and what drawing it costs; not
/// what the disc and the store do, for nothing is shared between these pieces.
#[allow(clippy::too_many_arguments)]
pub fn press(places: &Places, world: &World, day: &Day, without: &HashSet<u32>, old: &Path, near: [f32; 2], within: f32, budget: f32, textures: usize, file: &Path) -> Result<(), Box<dyn Error>> {
    let begun = Instant::now();
    let s = Shared::new(places, world, day, true, without, &HashSet::new(), Some(all_of(world)), &|_, _| ());
    let head = std::fs::read(old)?;
    let land = Pieces::of(&head)?;
    let word = |at: usize| f32::from_le_bytes(head[at..at + 4].try_into().expect("four bytes"));
    let more = (land.side / PLACE) as u32;
    let size = [12, 16].map(|at| word(at).to_bits() * more);
    let count = (size[0] * size[1]) as usize;
    let floors = world.cells.get(&grid_of(near[0], near[1])).map_or(&[][..], |c| &c.floors);
    let off = |f: &[f32; 3]| (f[0] - near[0]).hypot(f[1] - near[1]);
    let feet = floors.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b))).ok_or("nobody can stand at the start")?;
    let mut index = Index { low: land.low, side: PLACE, size, reach: word(32), start: (feet, 0.0), light: trial::on_people(day), pieces: vec![(0, 0, [0.0; 3]); count], most: [0; 5], next: Index::sectors(count) };
    let made: Vec<(usize, Room, [f32; 3], String)> = (0..count).into_par_iter().filter_map(|i| {
        let low = [0, 1].map(|k| land.low[k] + if k == 0 { i as u32 % size[0] } else { i as u32 / size[0] } as f32 * PLACE);
        let spot = Spot { low, high: low.map(|v| v + PLACE) };
        let middle = spot.middle();
        let (piece, from) = land.at(middle[0], middle[1]).filter(|_| (middle[0] - near[0]).hypot(middle[1] - near[1]) < within)?;
        let eyes = s.eyes(&spot, 40);
        if eyes.is_empty() {
            return None;
        }
        let far = |b: &&room::Batch| (0..3).any(|i| b.max[i] - b.min[i] >= crate::sky::FAR / 4.0);
        let sky: BTreeSet<u32> = piece.batches.iter().filter(far).map(|b| b.texture).collect();
        let theirs: usize = sky.iter().map(|&t| &piece.textures[t as usize]).map(|t| room::gsmem::texture(t.width, t.height)).sum();
        let (list, may, ground, _) = s.list(&spot, &eyes, budget, None);
        let mut room = s.room(places.game, &spot, &eyes, &list, &may, &ground, day, piece, textures - theirs);
        // The sky is the last of what covers all behind it, so that little of it is drawn.
        let (first, mut at) = (room.textures.len() as u32, room.opaque as usize);
        room.textures.extend(sky.iter().map(|&t| piece.textures[t as usize].clone()));
        for b in piece.batches.iter().filter(far) {
            let texture = first + sky.iter().position(|&t| t == b.texture).expect("listed") as u32;
            let [min, max] = [b.min, b.max].map(|v| std::array::from_fn(|k| v[k] + from[k]));
            room.batches.insert(at, room::Batch { texture, first: room.vertices.len() as u32, min, max, ..b.clone() });
            room.vertices.extend(piece.vertices[b.first as usize..(b.first + b.count) as usize].iter().map(|v| Vertex { position: std::array::from_fn(|k| v.position[k] + from[k]), ..v.clone() }));
            at += 1;
        }
        room.opaque = at as u32;
        room.vertices = room.batches.iter_mut().fold(vec![], |mut all, b| {
            let from = std::mem::replace(&mut b.first, all.len() as u32) as usize;
            all.extend_from_slice(&room.vertices[from..from + b.count as usize]);
            all
        });
        (room.id, room.doors, room.light) = (piece.id, piece.doors.clone(), piece.light.clone());
        let origin = [middle[0], middle[1], (piece.spawn[2] / 64.0).round() * 64.0];
        for k in 0..3 {
            room.batches.iter_mut().for_each(|b| (b.min[k], b.max[k]) = (b.min[k] - origin[k], b.max[k] - origin[k]));
            room.vertices.iter_mut().for_each(|v| v.position[k] -= origin[k]);
        }
        let most = eyes.iter().map(|&e| most_sent(&room, std::array::from_fn(|k| e[k] - origin[k]), origin, LOOKS)).max().unwrap_or_default();
        let said = format!("{:8.0} {:8.0}: {} triangles in {} batches, sends {} in {}; wrong by {:.1} pixels; {} textures", middle[0], middle[1], room.triangles(), room.batches.len(), most.0, most.1, list.pixels, room.textures.len());
        Some((i, room, origin, said))
    }).collect();
    eprintln!("{:.0} s: {} squares", begun.elapsed().as_secs_f32(), made.len());
    let mut data = vec![0; index.next as usize * SECTOR];
    for (i, room, origin, said) in made {
        let bytes = room.write();
        println!("{said}; {} KiB", bytes.len() / 1024);
        index.add(i, &Counts::of(&room, bytes.len()), origin);
        data.extend(bytes);
        data.resize(index.next as usize * SECTOR, 0);
    }
    let head = index.write();
    data[..head.len()].copy_from_slice(&head);
    println!("at most {} KiB, {} batches, {} corners, {} textures, {} changes; {} MiB", index.most[0] / 1024, index.most[1], index.most[2], index.most[3], index.most[4], data.len() >> 20);
    Ok(std::fs::write(file, data)?)
}

pub use frame::frame;

impl Shared<'_> {
    /// A list as a room: what VU1 would make of it by this day's light.
    #[allow(clippy::too_many_arguments)]
    fn room(&self, game: &Game, spot: &Spot, eyes: &[[f32; 3]], list: &List, may: &[May], ground: &[(Grid, u8, usize, f32)], day: &Day, piece: &Room, textures: usize) -> Room {
        type Bound = ([f32; 3], [f32; 3]);
        let mut all: Vec<(usize, Bound, Vec<Vertex>)> = vec![];
        let put = |p: &Point, light: [f32; 3]| Vertex { position: p.position, uv: p.uv, color: { let c: [f32; 3] = std::array::from_fn(|i| p.color[i] * light[i] * 128.0); [c[0] as u8, c[1] as u8, c[2] as u8, 128] } };
        let flat = |m: &Mesh| -> Vec<Vertex> { m.triangles.iter().flatten().map(|&i| put(&m.points[i as usize], [1.0; 3])).collect() };
        for u in &list.uses {
            let t = &self.things[u.thing as usize];
            let m = &self.models[t.model as usize];
            if u.level == CARDS {
                let card = match &m.tree {
                    Some((size, file)) => { let Some(p) = self.pictures.get(game, file, Alpha::Cutout, 64) else { continue }; trial::crossed(&t.at.translation, size.map(|s| s * t.at.scale), p, day) }
                    None => { let s = m.source.as_ref().expect("kept"); trial::card(&t.at, m.low, m.high, s.portrait(game, &self.world.models[t.model as usize], &self.pictures, day), day) }
                };
                all.push((card.texture, (t.low, t.high), flat(&card)));
                continue;
            }
            let l = &m.shapes[u.shape as usize].levels[u.level as usize];
            for g in l.groups.iter().enumerate().filter(|g| u.mask >> g.0 & 1 == 1).map(|g| g.1) {
                let bound = box_at(&t.at, g.2, g.3);
                for b in &l.batches[g.0 as usize..(g.0 + g.1) as usize] {
                    // The hue is the batch's, how bright the corner's: there is one byte beside the normal.
                    let of = &l.corners[b.first as usize..(b.first + b.count) as usize];
                    let hue: [f32; 3] = std::array::from_fn(|i| of.iter().map(|p| p.color[i]).sum::<f32>());
                    let mean = (hue.iter().sum::<f32>() / 3.0).max(1e-6);
                    let corners = of.iter().map(|p| {
                        let grey = p.color.iter().sum::<f32>() / 3.0;
                        put(&Point { position: t.at.place(p.position), color: hue.map(|h| h / mean * grey), ..*p }, trial::lit(day, &b.own, turn(&t.at.rotation, p.normal)))
                    });
                    all.push((b.texture as usize, bound, corners.collect()));
                }
            }
        }
        // The ground of the patches that are seen.
        let see = Options { day: day.clone(), ..Default::default() };
        let seen: HashSet<(Grid, u8)> = ground.iter().map(|g| (g.0, g.1)).collect();
        for m in trial::ground(game, self.world, spot, &see, GROUND_PIXELS, &self.pictures) {
            let mut of: BTreeMap<(Grid, u8), Vec<Vertex>> = BTreeMap::new();
            for t in &m.triangles {
                let p = t.map(|i| m.points[i as usize]);
                let c: [f32; 2] = std::array::from_fn(|i| p.iter().map(|p| p.position[i]).sum::<f32>() / 3.0);
                let g = grid_of(c[0], c[1]);
                let k = [c[0] - g.0 as f32 * CELL, c[1] - g.1 as f32 * CELL].map(|v| (v / CELL * 4.0) as u8);
                let k = (g, k[1] * 4 + k[0]);
                if seen.contains(&k) || seen.contains(&(g, 16)) {
                    of.entry(k).or_default().extend(p.iter().map(|p| put(p, [1.0; 3])));
                }
            }
            for v in of.values().flat_map(|v| v.chunks(room::file::BATCH_VERTICES)) {
                all.push((m.texture, bounds(v.iter().map(|v| &v.position)).expect("corners"), v.to_vec()));
            }
        }
        let _ = may;
        let used: Vec<usize> = all.iter().map(|a| a.0).collect::<BTreeSet<_>>().into_iter().collect();
        all.sort_by_key(|a| (self.pictures.at(a.0).alpha.max(Alpha::Cutout), a.0));
        let mut room = Room { id: 0, doors: vec![], visible: None, light: None, spawn: piece.spawn, yaw: 0.0, background: piece.background, collision: piece.collision.clone(), opaque: 0, textures: vec![], batches: vec![], vertices: vec![], loose: vec![] };
        for (t, (min, max), v) in all {
            let texture = used.binary_search(&t).expect("used") as u32;
            for v in v.chunks(room::file::BATCH_VERTICES) {
                room.batches.push(room::Batch { texture, first: room.vertices.len() as u32, count: v.len() as u32, min, max });
                room.vertices.extend(v);
            }
            if self.pictures.at(t).alpha <= Alpha::Cutout {
                room.opaque = room.batches.len() as u32;
            }
        }
        room.textures = used.iter().map(|&u| Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha: self.pictures.at(u).alpha }).collect();
        let mut images: Vec<room::Image> = used.iter().map(|&u| self.pictures.at(u).image.clone()).collect();
        texture::squeeze_seen(&mut images, &super::seen(&room, eyes), textures);
        room.textures = images.iter().zip(&used).map(|(i, &u)| i.index_to(self.pictures.at(u).alpha, if self.sizes.get(u).is_none_or(|s| s.few) { 16 } else { 256 })).collect();
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use room::Image;

    fn part(texture: &str, corners: &[[f32; 3]], triangles: Vec<[u32; 3]>) -> model::Part {
        model::Part { texture: texture.into(), alpha: Alpha::Opaque, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: corners.to_vec(), normals: vec![[0.0, -1.0, 0.0]; corners.len()], uvs: corners.iter().map(|c| [c[0] / 100.0, c[2] / 100.0]).collect(), colors: vec![[1.0; 3]; corners.len()], triangles }
    }

    /// A board that is seen from where y is smaller.
    fn board(texture: &str, x: f32, y: f32, z: f32, size: [f32; 2]) -> model::Part {
        part(texture, &[[x, y, z], [x + size[0], y, z], [x + size[0], y, z + size[1]], [x, y, z + size[1]]], vec![[0, 1, 2], [0, 2, 3]])
    }

    pub(super) fn pictures() -> Pictures {
        let p = Pictures::default();
        // A wall, and in the corner of its picture the dark window.
        p.add("house", Image::from_fn(64, 64, |x, y| if x >= 50 && y >= 50 { [20, 20, 30, 255] } else { [150, 140, 120, 255] }), Alpha::Opaque);
        for name in ["wall", "sign"] {
            p.add(name, Image::from_fn(8, 8, |_, _| [90, 90, 90, 255]), Alpha::Opaque);
        }
        p
    }

    pub(super) fn source(parts: Vec<model::Part>, p: &Pictures) -> Source {
        Source::of(model::Model { parts, ..Default::default() }, "house.nif", |file, alpha| p.known(file, alpha))
    }

    #[test]
    fn letters_are_there_together_or_not_at_all() {
        let p = pictures();
        let wall = || board("wall", 0.0, 0.0, 0.0, [2000.0, 600.0]);
        let letters = |n: usize, high: f32| (0..n).map(move |i| board("sign", 200.0 + i as f32 * 120.0, -2.0, 400.0, [high * 0.75, high]));
        let there = |s: &Source, error: f32| cooked(s, 4, error).iter().skip(1).filter(|m| m.is_some()).count();
        let sign = source([wall()].into_iter().chain(letters(6, 80.0)).collect(), &p);
        assert_eq!([2.0, 40.0, 100.0].map(|e| there(&sign, e)), [6; 3]);
        assert_eq!(there(&sign, 300.0), 0, "the whole row is shorter than 60 dots");
        let two = source([wall()].into_iter().chain(letters(2, 50.0)).collect(), &p);
        assert_eq!(there(&two, 100.0), 0, "two are no row");
        let small = source([wall()].into_iter().chain(letters(6, 20.0)).collect(), &p);
        assert_eq!(there(&small, 100.0), 0, "nobody could read them");
    }

    /// A rail as thin as this has nothing left when it may be wrong by more than that.
    #[test]
    fn what_is_thin_does_not_vanish_while_it_is_long_enough() {
        let p = pictures();
        let rail = |long: f32| {
            let c = |k: usize| [if k & 1 == 0 { 0.0 } else { long }, if k & 2 == 0 { 0.0 } else { 3.0 }, if k & 4 == 0 { 0.0 } else { 3.0 }];
            let sides = [[0, 1, 5, 4], [3, 2, 6, 7], [1, 3, 7, 5], [2, 0, 4, 6], [4, 5, 7, 6], [2, 3, 1, 0]];
            part("sign", &(0..8).map(c).collect::<Vec<_>>(), sides.iter().flat_map(|s| [[s[0], s[1], s[2]], [s[0], s[2], s[3]]]).collect())
        };
        let s = source(vec![board("wall", 0.0, 50.0, 0.0, [2000.0, 600.0]), rail(1000.0), rail(20.0)], &p);
        let gone: Vec<f32> = [15.0, 40.0, 60.0, 90.0].into_iter().filter(|e| s.parts[1].level(((f32::log2(*e) * 2.0).floor() as i32, 1)).triangles.is_empty()).collect();
        assert!(!gone.is_empty(), "it never vanishes, so this shows nothing");
        for error in gone {
            let there = cooked(&s, 3, error);
            assert!(there[1].is_some(), "a long rail at {error}");
            assert!(there[2].is_none(), "a short one at {error}");
        }
    }

    /// A box from `low` to `high`.
    pub(super) fn block(low: [f32; 3], high: [f32; 3]) -> model::Part {
        let c = |k: usize| std::array::from_fn(|i| if k >> i & 1 == 0 { low[i] } else { high[i] });
        let sides = [[0, 1, 5, 4], [3, 2, 6, 7], [1, 3, 7, 5], [2, 0, 4, 6], [4, 5, 7, 6], [2, 3, 1, 0]];
        part("sign", &(0..8).map(c).collect::<Vec<_>>(), sides.iter().flat_map(|s| [[s[0], s[1], s[2]], [s[0], s[2], s[3]]]).collect())
    }

    #[test]
    fn a_tank_does_not_float_when_its_legs_are_too_thin_to_be_kept() {
        let p = pictures();
        // As in a tile of merged things: a long piece of land with it.
        let land = || board("wall", 0.0, 5000.0, 0.0, [20_000.0, 300.0]);
        let tank = || block([0.0, 0.0, 450.0], [400.0, 400.0, 850.0]);
        let legs = |thick: f32| [[0.0, 0.0], [390.0, 0.0], [390.0, 390.0], [0.0, 390.0]].map(|c: [f32; 2]| block([c[0], c[1], 0.0], [c[0] + thick, c[1] + thick, 451.0]));
        let over = |p: &[f32; 3]| Some(p[2]);
        let left = |s: &Source, error: f32, over: Option<hold::Over>| before(s, &Make { least: TOWER, hold: HELD * error / TYPICAL, ..Make::of(5, error) }, over).iter().skip(1).map(|m| m.as_ref().map_or(0, |m| m.triangles.len())).collect::<Vec<_>>();
        let whole = source([land(), tank()].into_iter().chain(legs(10.0)).collect(), &p);
        for error in [100.0, 180.0, 250.0, 400.0, 700.0] {
            for over in [None, Some(&over as hold::Over)] {
                let there = left(&whole, error, over);
                assert!(there[0] == 0 || there[1..].iter().all(|&n| n > 0), "a tank in the air at {error}: {there:?}");
            }
        }
        assert!(left(&whole, 250.0, None)[0] > 0, "the tank is large enough to be seen");
        // Legs of many pieces would cost more than the tank.
        let braces = (0..45).map(|k| block([2.0, 2.0, 10.0 * k as f32], [9.0, 9.0, 10.0 * k as f32 + 11.0]));
        let dear = source([land(), tank()].into_iter().chain(braces).collect(), &p);
        let of = |merged: bool| before(&dear, &Make { least: TOWER, merged, ..Make::of(5, 250.0) }, None).iter().skip(1).map(|m| m.as_ref().map_or(0, |m| m.triangles.len())).collect::<Vec<_>>();
        assert!(of(true).iter().all(|&n| n == 0), "never the half: {:?}", of(true));
        // But by itself it is as large as a window and stays, on all legs that are higher than what nobody sees.
        let there = of(false);
        assert!(there[0] > 0 && (0..45).filter(|k| 10 * k > 250).all(|k| there[1 + k] > 0), "{there:?}");
        // A porch: a large roof of few triangles is worth its posts.
        let roof = |long: f32| part("sign", &[[0.0, 0.0, 70.0], [long, 0.0, 70.0], [long, 90.0, 70.0], [0.0, 90.0, 70.0]], vec![[0, 1, 2], [0, 2, 3]]);
        let porch = |long: f32| source([land(), roof(long)].into_iter().chain((0..5).map(|k| block([k as f32 * (long - 5.0) / 4.0, 0.0, 0.0], [k as f32 * (long - 5.0) / 4.0 + 5.0, 5.0, 71.0]))).collect(), &p);
        for (long, all) in [(1000.0, true), (25.0, false)] {
            let there = left(&porch(long), 40.0, None);
            assert_eq!(there.iter().sum::<usize>(), if all { 12 } else { 0 }, "a roof of {long}: {there:?}");
        }
        // On a hill of its own it stands without legs.
        let hill = |p: &[f32; 3]| Some(p[2] - 400.0);
        assert!(left(&dear, 250.0, Some(&hill))[0] > 0);
        // What hangs on nothing in the whole model is left as it is.
        let bare = source(vec![land(), tank()], &p);
        assert!(left(&bare, 250.0, Some(&over))[0] > 0);
    }

    /// The legs of a water tower are six sides with a picture of beams. Reduced, all of their corners showed one line of it: the tank was in the air.
    #[test]
    fn the_legs_of_a_far_tower_keep_their_picture() {
        let p = pictures();
        let ring = |k: usize, z: f32, r: f32| { let (s, c) = (k as f32 * std::f32::consts::TAU / 6.0).sin_cos(); [r * s, r * c, z] };
        // Two storeys with the same picture, and between them a belt on which it is turned.
        let storeys = [(0.0, 460.0, 610.0, 401.0), (610.0, 401.0, 630.0, 399.0), (630.0, 399.0, 1240.0, 340.0)];
        let corners: Vec<[f32; 3]> = storeys.into_iter().flat_map(|(z, r, to, over)| (0..6).flat_map(move |k| [ring(k, z, r), ring(k + 1, z, r), ring(k, to, over), ring(k + 1, to, over)])).collect();
        let sides = (0..18).flat_map(|k| [[0, 1, 3], [0, 3, 2]].map(|t| t.map(|i| k * 4 + i))).collect();
        let uvs = (0..18).flat_map(|k| if k / 6 == 1 { [[0.32, 0.69], [0.32, 0.63], [0.32, 0.69], [0.32, 0.63]] } else { [[0.31, 0.75], [0.34, 0.75], [0.31, 0.69], [0.34, 0.69]] }).collect();
        let legs = model::Part { uvs, ..part("wall", &corners, sides) };
        let s = source(vec![board("wall", 0.0, 5000.0, 0.0, [20_000.0, 300.0]), legs], &p);
        let made = before(&s, &Make { walls: 1.0, least: TOWER, from: 6144.0, merged: true, ..Make::of(5, 512.0) }, None)[1].clone().unwrap();
        // (These come out right without the rule too; those of the game did not.)
        let mut line = s.parts[1].mesh.clone();
        assert!(!striped(&line));
        line.points.iter_mut().for_each(|p| p.uv[0] = p.uv[1] / 2.0);
        assert!(striped(&line));
        assert!(!striped(&made));
        // From twice as far away the tile may be more wrong than a mast is long, and it is there all the same.
        let s = source(vec![board("wall", 0.0, 5000.0, 0.0, [20_000.0, 300.0]), block([0.0; 3], [20.0, 20.0, 700.0])], &p);
        let there = |merged: bool, from: f32| before(&s, &Make { walls: 1.0, least: TOWER, from, merged, ..Make::of(5, 1448.0) }, None)[1].is_some();
        assert_eq!([there(false, 12_288.0), there(true, 12_288.0), there(true, 700.0 * FOCAL / LANDMARK + 100.0)], [false, true, false]);
    }

    #[test]
    fn a_sign_and_a_note_on_it_say_on_how_many_surfaces_they_lie() {
        let p = pictures();
        let on = vec![board("sign", 500.0, -0.1, 100.0, [200.0, 300.0]), board("sign", 550.0, -0.2, 150.0, [100.0, 150.0]), board("sign", 900.0, -0.1, 150.0, [50.0, 150.0])];
        let (s, n) = joined(source(vec![board("wall", 0.0, 0.0, 0.0, [2000.0, 600.0])], &p), source(on, &p));
        assert_eq!(n, 1);
        let wall = |error: f32| Wall { error, walls: 1.0, rest: 1.0, least: 4.0, from: 1536.0 };
        assert_eq!(layers(&s), [0, 1, 2, 1]);
        let shape = carried(&s, &layers(&s), n, 0, &[1, 2, 3], &[(0.0, wall(8.0)), (1536.0, wall(64.0)), (1700.0, wall(100.0)), (3072.0, wall(200.0)), (5000.0, wall(3000.0))], &p).unwrap();
        assert_eq!((shape.parts[0], under(&s, n, 1), under(&s, n, 2)), (0, 0, 0));
        assert_eq!(shape.levels.iter().map(|l| l.from).collect::<Vec<_>>(), [0.0, 1536.0, 1700.0, 3072.0, 5000.0], "one for each of the wall");
        for l in shape.levels.iter().filter(|l| !l.batches.is_empty()) {
            // They have one picture, and yet the note has a batch of its own.
            assert_eq!(l.batches.iter().map(|b| (b.lies, b.count)).collect::<Vec<_>>(), [(1, 12), (2, 6)], "the wall is not in it");
            for b in &l.batches {
                let before = l.corners[b.first as usize..(b.first + b.count) as usize].iter().map(|c| -c.position[1]);
                assert!(before.clone().all(|h| (h - LIES * f32::from(b.lies)).abs() < 1e-3), "{:?} before the wall in layer {}", before.collect::<Vec<_>>(), b.lies);
            }
        }
        // Without a wall nothing lies on anything.
        assert_eq!(layers(&source(vec![board("wall", 0.0, 0.0, 0.0, [2000.0, 600.0]), board("wall", 0.0, 500.0, 0.0, [2000.0, 600.0])], &p)), [0, 0]);
    }

    /// A wall with a hole and a niche behind it, the pane in the niche, and a note on the pane. A coarser wall goes straight across.
    #[test]
    fn a_pane_in_a_hole_is_seen_when_the_wall_closes_it() {
        let p = pictures();
        let (low, high) = ([900.0, 200.0], [1100.0, 350.0]);
        let ring = |l: [f32; 2], h: [f32; 2], y: f32| [[l[0], y, l[1]], [h[0], y, l[1]], [h[0], y, h[1]], [l[0], y, h[1]]];
        let at: Vec<[f32; 3]> = [ring([0.0; 2], [2000.0, 600.0], 0.0), ring(low, high, 0.0), ring(low, high, 12.0)].concat();
        let strip = |a: u32, b: u32| (0..4u32).flat_map(move |i| { let k = (i + 1) % 4; [[a + i, a + k, b + k], [a + i, b + k, b + i]] });
        let wall = || part("wall", &at, strip(0, 4).chain(strip(4, 8)).collect());
        let pane = board("sign", low[0], 11.0, low[1], [200.0, 150.0]);
        let s = source(vec![wall(), pane, board("sign", 950.0, 10.9, 250.0, [100.0, 50.0])], &p);
        let known = front::Known::new(&s);
        let blind = front::Known { fronts: vec![None, None, None], ..front::Known::new(&s) };
        assert_eq!((s.rests[1].is_some(), s.rests[2].is_some(), layers(&s)), (false, true, vec![0, 0, 1]), "it lies on nothing: there is a hole behind it");
        let (mut closed, mut open) = (0, 0);
        for error in (0..18).map(|k| (k as f32 / 2.0).exp2()) {
            let make = Make { from: 400.0, ..Make::of(5, error) };
            let hidden = |h: &front::Held| front::covered(&known.fronts, h, 2.0 * error + SKIN).into_iter().map(|c| c.unwrap_or(0.0)).fold(0.0, f32::max);
            let (without, with) = (held(&s, &make, None, &blind), held(&s, &make, None, &known));
            assert!(with[1].is_some(), "as large as a window at {error}");
            assert_eq!(hidden(&with), 0.0, "at {error}");
            if hidden(&without) > 0.0 { closed += 1 } else { open += 1 }
            // It lies on the wall when it had to come out of it, and the note on both.
            if hidden(&without) > 0.0 { assert_eq!(with.more, [0, 1, 1], "at {error}") }
            if error < 1.0 { assert_eq!((&with.more[..], with[1].as_ref().unwrap().points[0].position[1]), (&[0, 0, 0][..], 11.0), "nothing has to move") }
        }
        assert!(closed > 2 && open > 2, "the test shows nothing: {closed} {open}");
    }

    /// A stain on a wall with a roof far before it. The coarser the wall is, the more of it comes before the stain, or goes from behind it.
    #[test]
    fn no_stain_stands_in_the_air() {
        let p = pictures();
        // Hills of 60 on a wall, and the stain on the flat place between them; the roof is 400 before it, beside it.
        let (wide, high) = (24usize, 12usize);
        let hill = |i: usize, k: usize| if (i / 2 + k / 2) % 2 == 0 || (8..=14).contains(&i) && (4..=8).contains(&k) { 0.0 } else { -60.0 };
        let at: Vec<[f32; 3]> = (0..=wide).flat_map(|i| (0..=high).map(move |k| [i as f32 * 50.0, hill(i, k), k as f32 * 50.0])).collect();
        let of = (0..wide).flat_map(|i| (0..high).flat_map(move |k| { let n = |a: usize, b: usize| ((i + a) * (high + 1) + k + b) as u32; [[n(0, 0), n(1, 0), n(1, 1)], [n(0, 0), n(1, 1), n(0, 1)]] })).collect();
        let roof = board("wall", 0.0, -400.0, 500.0, [1200.0, 100.0]);
        let s = source(vec![part("wall", &at, of), roof, board("sign", 450.0, -0.1, 230.0, [200.0, 140.0])], &p);
        let mut known = front::Known::new(&s);
        known.stain[2] = true;
        let (mut there, mut gone) = (0, 0);
        for error in [0.5, 4.0, 16.0, 64.0, 128.0, 256.0, 512.0] {
            let h = held(&s, &Make { from: 1536.0, least: 0.0, ..Make::of(5, error) }, None, &known);
            let Some(m) = &h[2] else { assert!(h.afloat[2] && front::gone(&s, &known, &[2], &h) == 0.0, "{error}: nobody misses it"); gone += 1; continue };
            there += 1;
            // Measured by itself: how far behind its middle and near its corners the wall is.
            let depth = |m: &Mesh, x: f32, z: f32| -> Vec<f32> {
                m.triangles.iter().filter_map(|t| {
                    let q = t.map(|i| m.points[i as usize].position);
                    let w = [0, 1, 2].map(|i| { let (a, b) = (q[(i + 1) % 3], q[(i + 2) % 3]); (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]) });
                    let sum: f32 = w.iter().sum();
                    (sum.abs() > 1e-3 && w.iter().all(|v| v * sum >= 0.0)).then(|| (0..3).map(|i| w[i] / sum * q[i][1]).sum::<f32>())
                }).collect()
            };
            let far: Vec<f32> = [[550.0, 300.0], [470.0, 250.0], [630.0, 250.0], [470.0, 350.0], [630.0, 350.0]].iter().map(|&[x, z]| {
                let wall = depth(h[0].as_ref().unwrap(), x, z).into_iter().fold(f32::MAX, f32::min);
                wall - depth(m, x, z)[0]
            }).collect();
            assert!(far.iter().all(|f| *f > 0.0) && far.iter().filter(|f| **f <= AFLOAT + 1.0).count() >= 3, "at {error} it is before the wall by {far:?}");
            let (off, hidden) = (front::stands(&known, &h)[2].unwrap(), front::covered(&known.fronts, &h, 2.0 * error + SKIN)[2].unwrap());
            assert!(off <= AFLOAT && hidden == 0.0, "at {error} it is before the wall by {off} and hidden to {hidden}");
        }
        assert!(there >= 2 && gone >= 1, "the test shows nothing: {there} {gone}");
    }

    /// Law 57.20: letters are two triangles and say what a house is. When the wall behind them had become so coarse that it was not behind them any more,
    /// they went, as a stain does; now they stay where the game has them.
    #[test]
    fn letters_stay_when_their_wall_goes_back() {
        let p = pictures();
        let stripes = |c: u8| Image::from_fn(32, 32, |x, _| if x / 4 % 2 == 0 { [c, c, c, 255] } else { [0; 4] });
        p.add("letters", stripes(20), Alpha::Cutout);
        p.add("dirt", stripes(80), Alpha::Cutout);
        let (wide, high) = (24usize, 12usize);
        let hill = |i: usize, k: usize| if (i / 2 + k / 2) % 2 == 0 || (8..=14).contains(&i) && (4..=8).contains(&k) { 0.0 } else { -60.0 };
        let at: Vec<[f32; 3]> = (0..=wide).flat_map(|i| (0..=high).map(move |k| [i as f32 * 50.0, hill(i, k), k as f32 * 50.0])).collect();
        let of: Vec<[u32; 3]> = (0..wide).flat_map(|i| (0..high).flat_map(move |k| { let n = |a: usize, b: usize| ((i + a) * (high + 1) + k + b) as u32; [[n(0, 0), n(1, 0), n(1, 1)], [n(0, 0), n(1, 1), n(0, 1)]] })).collect();
        let there = |picture: &str, from: f32| {
            let sign = model::Part { alpha: Alpha::Cutout, ..board(picture, 420.0, -0.1, 220.0, [260.0, 160.0]) };
            let s = source(vec![part("wall", &at, of.clone()), sign], &p);
            let known = front::Known::new(&s).with(&s, &p);
            [0.5, 4.0, 16.0, 64.0, 128.0, 256.0, 512.0].map(|error| {
                let h = held(&s, &Make { from, least: 0.0, ..Make::of(5, error) }, None, &known);
                h[1].as_ref().map(|m| m.points.iter().zip(&s.parts[1].mesh.points).map(|(a, b)| length(a.position, b.position)).fold(0.0, f32::max))
            })
        };
        let dirt = there("dirt", 1536.0);
        assert!(dirt[0].is_some() && dirt.iter().any(|d| d.is_none()), "the test shows nothing: {dirt:?}");
        let letters = there("letters", 1536.0);
        assert!(letters.iter().all(|d| d.is_some_and(|d| d < 2.0 * 60.0)), "{letters:?}");
        assert!(there("letters", 6000.0).iter().any(|d| d.is_none()), "nobody can read them from there");
    }

    /// Law 57.22: the level with the fewest triangles that keeps the law, but not when a few more would leave half as much to see when it comes.
    #[test]
    fn a_level_has_the_triangles_that_one_sees() {
        let of = |error: f32| Make::of(5, error);
        let all: Vec<Vec<Make>> = [1.0, 2.0, 4.0, 8.0, 16.0].map(|e| vec![of(e)]).to_vec();
        // By its error: triangles, and dots that it changes. That of 1,500 would be the cheapest and breaks the law.
        let table = |last: f32, m: &Make| match m.error as u32 { 1 => (6000, 0.0), 2 => (2700, 1300.0), 4 => (1900, 2400.0), 8 => (1500, 1000.0), _ => (1400, last) };
        let take = |most: usize, last: f32| worth(3.0, &all, (1400, of(16.0)), most, &|m| table(last, m).0, &|m| table(last, m).1, &|m| m.error != 8.0).0;
        assert_eq!(take(5000, 6400.0), 1900, "500 triangles for 4,000 dots, but not 800 more for 1,100");
        assert_eq!(take(5000, law::UNSEEN), 1400, "nobody sees it");
        assert_eq!(take(1800, 6400.0), 1400, "it would save too little");
    }

    /// Law 57.22: a large rock has more triangles from afar than the law asks for, and behind that level still the lightest that keeps it: a place that is
    /// full has nothing else to become lighter by.
    #[test]
    fn behind_the_level_that_looks_right_is_the_lightest() {
        let p = pictures();
        p.add("stone", Image::from_fn(8, 8, |x, y| { let v = 70 + ((x * 3 + y * 5) % 7) as u8 * 6; [v, v, v, 255] }), Alpha::Opaque);
        let n = 28usize;
        let at: Vec<[f32; 3]> = (0..=n).flat_map(|i| (0..=n).map(move |k| {
            let [x, y] = [i, k].map(|v| v as f32 / n as f32 * 2.0 - 1.0);
            let lumps = (x * 9.0).sin() * (y * 7.0).cos() * 0.3 + (x * 4.0 + y * 5.0).sin() * 0.25;
            [x * 900.0, y * 900.0, ((1.0 - x * x) * (1.0 - y * y) * (1.0 + lumps) * 1100.0).max(0.0)]
        })).collect();
        let of = (0..n).flat_map(|i| (0..n).flat_map(move |k| { let c = |a: usize, b: usize| ((i + a) * (n + 1) + k + b) as u32; [[c(0, 0), c(1, 0), c(1, 1)], [c(0, 0), c(1, 1), c(0, 1)]] })).collect();
        let s = Source { rock: true, ..source(vec![part("stone", &at, of)], &p) };
        let day = Day::default();
        let court = law::Court::new(&p, &day);
        let made = shapes(&s, Want { court: Some(&court), rings: &RINGS, whole: None }, None, false, None, &p);
        let levels: Vec<(f32, usize)> = made[0].levels.iter().map(|l| (l.from, l.corners.len() / 3)).collect();
        let [.., right, light] = &levels[..] else { panic!("{levels:?}") };
        assert!(right.0 == RINGS[2] && light.0 == RINGS[2] * LAST && (light.1 as f32) < right.1 as f32 * SAVES, "{levels:?}");
    }

    /// A bush of 56 leaves that stand out from its middle, each a strip of four squares.
    fn bush(p: &Pictures) -> Source {
        p.add("leaf", Image::from_fn(16, 16, |x, y| [70, 110, 40, if (x + y / 4) % 5 == 0 { 0 } else { 255 }]), Alpha::Cutout);
        let (mut at, mut of) = (vec![], vec![]);
        for i in 0..56u32 {
            let (turn, up) = (i as f32 * 2.4, 0.25 + (i * 13 % 11) as f32 * 0.1);
            let (out, side, long) = ([turn.cos(), turn.sin()], [-turn.sin() * 4.0, turn.cos() * 4.0], 45.0 + (i * 7 % 5) as f32 * 5.0);
            for k in 0..=4u32 {
                let far = 6.0 + long * k as f32 / 4.0;
                for s in [-1.0, 1.0] { at.push([out[0] * far * up.cos() + side[0] * s, out[1] * far * up.cos() + side[1] * s, 4.0 + far * up.sin() - (k * k) as f32 * 0.6]) }
                if k > 0 { let n = i * 10 + k * 2; of.extend([[n - 2, n - 1, n + 1], [n - 2, n + 1, n]]) }
            }
        }
        let leaves = model::Part { alpha: Alpha::Cutout, uvs: at.iter().enumerate().map(|(n, _)| [(n % 2) as f32, (n % 10 / 2) as f32 / 4.0]).collect(), ..part("leaf", &at, of) };
        let s = Source::of(model::Model { parts: vec![leaves], ..Default::default() }, "\\plants\\bush", |file, alpha| p.known(file, alpha));
        assert!(s.plant && s.parts.len() == 56 && s.parts.iter().all(|q| q.crown.is_some()));
        s
    }

    /// Law 57.28: a bush once had 14 of its 56 leaves, each twice as long, where the player stood before it.
    #[test]
    fn near_by_a_plant_has_every_leaf_in_its_own_size() {
        let p = pictures();
        let s = bush(&p);
        let day = Day::default();
        let court = law::Court::new(&p, &day);
        let made = shapes(&s, Want { court: Some(&court), rings: &RINGS, whole: None }, None, false, None, &p);
        let first = made[0].levels[0].make.unwrap();
        let kept = held(&s, &first, None, &front::Known::new(&s));
        for (n, (q, own)) in s.parts.iter().zip(kept.iter()).enumerate() {
            let own = own.as_ref().unwrap_or_else(|| panic!("leaf {n} is gone"));
            let size = |m: &Mesh| { let (a, b) = bounds(m.points.iter().map(|q| &q.position)).unwrap(); length(a, b) };
            assert!((0.8..1.1).contains(&(size(own) / size(&q.mesh))), "leaf {n}: {} for {}", size(own), size(&q.mesh));
        }
    }

    /// Law 57.28: what stands beside where the game has anything counts too.
    #[test]
    fn a_plant_that_is_too_large_breaks_the_law() {
        let p = pictures();
        let s = bush(&p);
        let day = Day::default();
        let court = law::Court::new(&p, &day);
        let trial = court.trial(s.parts.iter().map(|q| (&q.mesh, q.own)), true).unwrap();
        let of = |times: f32| s.parts.iter().map(|q| {
            let mut m = q.mesh.clone();
            m.points.iter_mut().for_each(|a| a.position = std::array::from_fn(|i| q.middle[i] + (a.position[i] - q.middle[i]) * times));
            (Arc::new(m), q.own, false, 0)
        }).collect::<Vec<_>>();
        for far in [law::NEAREST, 300.0, 900.0] {
            let looks = trial.looks(&[far]);
            assert!(trial.passes(&looks, &of(1.0), law::Which::Law), "the game's own, from {far}");
            assert!(!trial.passes(&looks, &of(2.0), law::Which::Law), "twice as long, from {far}");
        }
    }

    /// Sand on a round rock faces every way. Where the rock was made of a few triangles it once stood 100 units above it, and one saw the sky between them.
    #[test]
    fn sand_on_a_rock_does_not_stand_in_the_air() {
        let p = pictures();
        p.add("sand", Image::from_fn(8, 8, |x, y| [170, 150, 90, if (x + y) % 3 == 0 { 0 } else { 255 }]), Alpha::Cutout);
        let dome = |n: usize, wide: f32, over: f32| -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
            let at = (0..=n).flat_map(|i| (0..=n).map(move |k| {
                let [x, y] = [i, k].map(|v| (v as f32 / n as f32 * 2.0 - 1.0) * wide);
                [x, y, (1.0e6 - x * x - y * y).max(0.0).sqrt() + over + 12.0 * (x * 0.021).sin() * (y * 0.017).cos()]
            })).collect();
            let of = (0..n as u32).flat_map(|i| (0..n as u32).flat_map(move |k| { let c = |a: u32, b: u32| (i + a) * (n as u32 + 1) + k + b; [[c(0, 0), c(1, 0), c(1, 1)], [c(0, 0), c(1, 1), c(0, 1)]] })).collect();
            (at, of)
        };
        let ((rock, a), (sand, b)) = (dome(40, 690.0, 0.0), dome(24, 480.0, 2.0));
        let mut s = source(vec![part("wall", &rock, a), model::Part { alpha: Alpha::Cutout, normals: sand.iter().map(|q| { let n = q.iter().map(|v| v * v).sum::<f32>().sqrt(); q.map(|v| v / n) }).collect(), ..part("sand", &sand, b) }], &p);
        assert!(front::Known::new(&s).with(&s, &p).skins[1].is_none(), "only of rocks");
        s.rock = true;
        let known = front::Known::new(&s).with(&s, &p);
        assert!(known.fronts[1].is_none() && known.skins[1].is_some() && known.skins[0].is_none());
        let skin = known.skins[1].as_ref().unwrap();
        let (mut stood, mut there) = (0, 0);
        for error in [2.0, 8.0, 32.0, 64.0, 128.0, 256.0, 700.0] {
            let h = held(&s, &Make { from: 3072.0, ..Make::of(3, error) }, None, &known);
            stood += usize::from(h.more[1] == 1 || h.afloat[1]);
            let Some(own) = &h[1] else { assert!(h.afloat[1], "{error}"); continue };
            there += 1;
            assert!(skin.off(own, 2.0 * error + SKIN, &h.meshes) <= front::LOOSE, "{error}: {}", skin.off(own, 2.0 * error + SKIN, &h.meshes));
        }
        assert!(stood >= 2 && there >= 4, "the test shows nothing: {stood} {there}");
    }

    /// A wall of many corners with a window that is another piece of the same picture.
    #[test]
    fn a_window_that_is_painted_on_the_wall_keeps_its_place() {
        let p = pictures();
        // Squares of 100, a little uneven; those of the window have their own place in the picture.
        let (wide, high) = (20usize, 8usize);
        let is = |i: usize, k: usize| (8..10).contains(&i) && (3..5).contains(&k);
        let (mut at, mut uv, mut of) = (vec![], vec![], vec![]);
        for i in 0..wide {
            for k in 0..high {
                let n = at.len() as u32;
                for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                    let (x, z) = ((i + a) as f32, (k + b) as f32);
                    at.push([x * 100.0, ((i + a) * 7 % 5 + (k + b) * 3 % 4) as f32 * 1.5, z * 100.0]);
                    uv.push(if is(i, k) { [0.8 + (x - 8.0) * 0.1, 0.8 + (z - 3.0) * 0.1] } else { [x * 0.03, z * 0.03] });
                }
                of.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
            }
        }
        let house = |texture: &str| source(vec![model::Part { uvs: uv.clone(), ..part(texture, &at, of.clone()) }], &p);
        let mut s = house("house");
        front::copy_windows(&mut s);
        let known = front::Known::new(&s).with(&s, &p);
        assert!(s.parts.len() == 2 && s.parts[0].wall && front::copy_of(&s.parts[1]) == Some(0) && (known.wide[1] - 200.0).abs() < 1.0);
        assert_eq!(layers(&s), [0, 1]);
        // Of one colour with the wall it is no window but a board, or a stone: whatever the wall shows there, it is the same.
        let mut plain = house("wall");
        front::copy_windows(&mut plain);
        let about = front::Known::new(&plain).with(&plain, &p);
        for error in [0.5, 32.0, 128.0] {
            assert!(held(&plain, &Make { from: 1536.0, ..Make::of(5, error) }, None, &about)[1].is_none(), "{error}");
        }
        // A second surface of the wall that slides before it hides it, though the window itself is still there; one behind it does not.
        let pane = &s.parts[1].mesh;
        let up = rest::facing(pane).unwrap();
        let beside = |way: f32| {
            let (mut m, n) = (pane.clone(), pane.points.len() as u32);
            m.points.extend(pane.points.iter().map(|q| Point { position: std::array::from_fn(|i| q.position[i] + up[i] * way), uv: [0.1, 0.1], ..*q }));
            m.triangles.extend(pane.triangles.iter().map(|t| t.map(|i| i + n)));
            m
        };
        assert_eq!([1.0, -1.0, SKIN + 10.0].map(|way| front::shows(&beside(way), pane, pane, SKIN, None)), [false, true, true]);
        assert!(front::shows(&beside(1.0), &beside(1.0), pane, SKIN, None), "nobody sees it in the game either");
        // A porch that is 100 before it in the game too says nothing about it, though the search goes farther than that.
        let with = |m: &Mesh, way: f32| { let (mut m, b, n) = (m.clone(), beside(way), m.points.len() as u32); m.triangles.extend(b.triangles.iter().map(|t| t.map(|i| i + n))); m.points.extend(b.points); m };
        assert_eq!([1.0, -1.0].map(|way| front::shows(&with(&beside(way), 100.0), &with(pane, 100.0), pane, 200.0, None)), [false, true]);
        // How much of the window shows the wall, at the places where it is.
        let lost = |m: &Mesh| (0..400).filter(|n| {
            let (x, z) = (805.0 + (n % 20) as f32 * 10.0, 305.0 + (n / 20) as f32 * 10.0);
            !m.triangles.iter().any(|t| {
                let q = t.map(|i| m.points[i as usize]);
                let w = [0, 1, 2].map(|i| { let (a, b) = (q[(i + 1) % 3].position, q[(i + 2) % 3].position); (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]) });
                let sum: f32 = w.iter().sum();
                sum.abs() > 1e-3 && w.iter().all(|v| v * sum >= 0.0) && (0..3).map(|i| w[i] / sum * q[i].uv[0]).sum::<f32>() > 0.7
            })
        }).count() as f32 / 400.0;
        let far = |k: f32| 200.0 * FOCAL / WINDOW / NEARER * k;
        let at = |from: f32, error: f32| held(&s, &Make { from, ..Make::of(5, error) }, None, &known);
        let errors = [0.5, 8.0, 32.0, 64.0, 128.0, 256.0];
        // Either the wall shows it, or its copy lies 0.5 before the wall, or the wall is so far off that no copy can lie on it.
        let mut there = vec![];
        for (error, h) in errors.map(|e| (e, at(far(0.9), e))) {
            let wall = h[0].as_ref().unwrap();
            let shown = front::shows(wall, &s.parts[0].mesh, &s.parts[1].mesh, 2.0 * error + SKIN, known.small.get(&s.parts[0].mesh.texture));
            assert!(h[1].is_none() == (shown || h.afloat[1]), "{error}");
            there.push((shown, h.afloat[1]));
            match &h[1] {
                None if h.afloat[1] => {}
                None => assert!(lost(wall) < 0.2, "{error}: {}", lost(wall)),
                Some(m) => assert!(lost(m) < 0.05 && m.triangles.len() < 9 && front::covered(&known.fronts, &h, 2.0 * error + SKIN)[1].unwrap() < 0.02 && front::stands(&known, &h)[1].unwrap() <= AJAR, "{error}"),
            }
        }
        assert!(there[0] == (true, false) && there.iter().filter(|t| **t == (false, false)).count() >= 2, "the test shows nothing: {there:?}");
        assert!(at(far(1.1), 256.0)[1].is_none(), "nobody sees it from there");
    }

    /// A grey pane and brown bricks are nearer to each other than what the law calls another colour. So the wall once counted as showing the pane where it
    /// showed bricks, and half of the window was wall however near one came.
    #[test]
    fn a_grey_pane_is_not_a_brown_brick() {
        let p = pictures();
        p.add("bricks", Image::from_fn(64, 64, |x, y| if x >= 48 && y >= 48 { [64, 71, 69, 255] } else if x < 16 { [104, 88, 73, 255] } else { [110, 85, 70, 255] }), Alpha::Opaque);
        let at = |u: f32| source(vec![model::Part { uvs: [[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]].map(|c| [u + c[0], u + c[1]]).to_vec(), ..board("bricks", 0.0, 0.0, 0.0, [60.0, 100.0]) }], &p);
        let (pane, bricks, others) = (at(0.85), at(0.4), at(0.05));
        let small = law::Small::new(&p.at(pane.parts[0].mesh.texture));
        let shows = |wall: &Source, window: &Source| front::shows(&wall.parts[0].mesh, &window.parts[0].mesh, &window.parts[0].mesh, SKIN, Some(&small));
        assert!(shows(&pane, &pane) && !shows(&bricks, &pane) && !shows(&pane, &bricks), "half a window");
        assert!(shows(&others, &bricks), "bricks are bricks");
        // Stone that lies 0.3 before slats: nobody sees the slats in the game, so nothing of them is missing.
        let hidden = { let (mut m, b) = (pane.parts[0].mesh.clone(), &bricks.parts[0].mesh); let n = m.points.len() as u32; m.points.extend(b.points.iter().map(|q| Point { position: [q.position[0], q.position[1] - 0.3, q.position[2]], ..*q })); m.triangles.extend(b.triangles.iter().map(|t| t.map(|i| i + n))); m };
        assert!(front::shows(&hidden, &hidden, &pane.parts[0].mesh, SKIN, Some(&small)), "nobody sees it");
        assert!(!front::shows(&bricks.parts[0].mesh, &pane.parts[0].mesh, &pane.parts[0].mesh, SKIN, Some(&small)));
    }

    /// What lies on a wall comes after the parts of that, and so does the wall of its windows.
    #[test]
    fn a_window_of_what_lies_on_a_wall_names_its_own() {
        let p = pictures();
        let s = |x: f32| {
            let of = |x: f32, u: f32, w: f32| model::Part { uvs: [[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]].map(|c| [u + c[0], u + c[1]]).to_vec(), ..board("house", x, 0.0, 0.0, [w, 200.0]) };
            let (a, b) = (of(x, 0.1, 300.0), of(x + 300.0, 0.85, 100.0));
            let a = model::Part { positions: [a.positions, b.positions].concat(), normals: [a.normals, b.normals].concat(), uvs: [a.uvs, b.uvs].concat(), colors: [a.colors, b.colors].concat(), triangles: a.triangles.iter().copied().chain(b.triangles.iter().map(|t| t.map(|i| i + 4))).collect(), ..a };
            let mut s = source(vec![a], &p);
            front::copy_windows(&mut s);
            s
        };
        let (wall, on) = (s(0.0), s(1000.0));
        let (many, copies) = (wall.parts.len(), on.parts.iter().filter_map(front::copy_of).collect::<Vec<_>>());
        assert!(!copies.is_empty(), "the test shows nothing");
        let (all, n) = joined(wall, on);
        assert_eq!((n, all.parts[n..].iter().filter_map(front::copy_of).collect::<Vec<_>>()), (many, copies.iter().map(|c| c + many).collect()));
    }

    /// A pane 12 behind the hole of a wall of many corners. What covers it, or leaves it out, is seen at once by whoever stands there, and the finest level
    /// is one where it is not so.
    #[test]
    fn the_finest_level_shows_a_pane_behind_its_hole() {
        let p = pictures();
        p.add("bricks", Image::from_fn(8, 8, |_, _| [110, 85, 70, 255]), Alpha::Opaque);
        p.add("pane", Image::from_fn(8, 8, |_, _| [64, 71, 69, 255]), Alpha::Opaque);
        let wall = |holed: bool| {
            let (wide, high) = (24u32, 14u32);
            let at: Vec<[f32; 3]> = (0..=wide).flat_map(|i| (0..=high).map(move |k| [i as f32 * 25.0, ((i * 7 % 5 + k * 3 % 4) as f32) * 1.2, k as f32 * 25.0])).collect();
            let of = (0..wide).flat_map(|i| (0..high).map(move |k| (i, k))).filter(|&(i, k)| !holed || !((10..13).contains(&i) && (5..9).contains(&k)))
                .flat_map(|(i, k)| { let c = |a: u32, b: u32| (i + a) * (high + 1) + k + b; [[c(0, 0), c(1, 0), c(1, 1)], [c(0, 0), c(1, 1), c(0, 1)]] }).collect();
            part("bricks", &at, of)
        };
        let house = |holed: bool, pane: Option<&str>| source(std::iter::once(wall(holed)).chain(pane.map(|t| board(t, 245.0, 18.0, 120.0, [85.0, 110.0]))).collect(), &p);
        let day = Day::default();
        let court = law::Court::new(&p, &day);
        let s = house(true, Some("pane"));
        let trial = court.trial(s.parts.iter().map(|q| (&q.mesh, q.own)), false).unwrap();
        let looks = trial.looks(&[300.0]);
        let whole = |s: &Source| s.parts.iter().map(|q| (Arc::new(q.mesh.clone()), q.own, true, 0)).collect::<Vec<_>>();
        assert_eq!(trial.close(&looks, 300.0, &whole(&s)), [0.0; 2]);
        let [covered, open, other] = [house(false, Some("pane")), house(true, None), house(true, Some("bricks"))].map(|s| trial.close(&looks, 300.0, &whole(&s)));
        assert!(covered[0] > 1.0 && open[0] > 1.0 && other[0] < 0.1 && other[1] > 1.0, "{covered:?} {open:?} {other:?}");
        let known = front::Known::new(&s).with(&s, &p);
        let of = |m: &Make| { let h = held(&s, m, None, &known); trial.close(&looks, 300.0, &h.iter().zip(&s.parts).filter_map(|(m, q)| Some((m.clone()?, q.own, true, 0))).collect::<Vec<_>>()) };
        let made = shapes(&s, Want { court: Some(&court), rings: &RINGS, whole: None }, None, false, None, &p);
        let first = &made[0].levels[0];
        assert!(of(&first.make.unwrap()).iter().all(|v| *v <= 1.0) && first.corners.len() / 3 < s.parts.iter().map(|q| q.mesh.triangles.len()).sum::<usize>(), "{:?}", of(&first.make.unwrap()));
    }

    /// The pane and the sides of the hole in which it is are one piece of the wall, and more of its triangles face aside than ahead.
    #[test]
    fn a_pane_with_the_sides_of_its_hole_is_a_window() {
        let p = pictures();
        let (x, z, deep) = ([400.0, 564.0], [95.0, 202.0], 9.0);
        let rim = [[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]];
        let mut at: Vec<[f32; 3]> = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 0.0, 300.0], [0.0, 0.0, 300.0]];
        at.extend(rim.map(|[x, z]| [x, deep, z]));
        at.extend(rim.map(|[x, z]| [x, 0.0, z]));
        at.extend(rim.map(|[x, z]| [x, 0.0, z]));
        let uvs = at.iter().enumerate().map(|(n, q)| if n < 4 || n >= 12 { [q[0] * 0.0003, q[2] * 0.0003] } else { [0.8 + (q[0] - x[0]) * 0.001, 0.8 + (q[2] - z[0]) * 0.001 + if n < 8 { 0.0 } else { 0.01 }] }).collect();
        let sides = (0..4u32).flat_map(|k| { let next = (k + 1) % 4; [[4 + k, 8 + k, 8 + next], [4 + k, 8 + next, 4 + next]] });
        let around = (0..4u32).flat_map(|k| { let next = (k + 1) % 4; [[k, next, 12 + next], [k, 12 + next, 12 + k]] });
        let of: Vec<[u32; 3]> = [[4, 5, 6], [4, 6, 7]].into_iter().chain(sides).chain(around).collect();
        let mut s = source(vec![model::Part { uvs, ..part("house", &at, of) }], &p);
        front::copy_windows(&mut s);
        let known = front::Known::new(&s).with(&s, &p);
        assert_eq!(s.parts.iter().map(|p| (front::copy_of(p), p.mesh.triangles.len())).collect::<Vec<_>>(), [(None, 18), (Some(0), 2)]);
        assert!((known.wide[1] - 107.0).abs() < 1.0, "{}", known.wide[1]);
    }

    /// The leaf of a door has panels that are less deep than its rim, and a dark plate stands 1 behind its front. The leaf once sank into the plate.
    #[test]
    fn a_door_does_not_sink_into_what_is_behind_it() {
        let p = pictures();
        let (wide, high) = (9usize, 15usize);
        let at: Vec<[f32; 3]> = (0..wide).flat_map(|i| (0..high).map(move |k| [i as f32 * 10.0, if i % 4 == 0 || k % 7 == 0 { 0.0 } else { 2.0 }, k as f32 * 10.0])).chain([[0.0, 6.0, 0.0], [80.0, 6.0, 0.0], [80.0, 6.0, 140.0], [0.0, 6.0, 140.0]]).collect();
        let n = |i: usize, k: usize| (i * high + k) as u32;
        let b = (wide * high) as u32;
        let mut of: Vec<[u32; 3]> = (0..wide - 1).flat_map(|i| (0..high - 1).flat_map(move |k| [[n(i, k), n(i + 1, k), n(i + 1, k + 1)], [n(i, k), n(i + 1, k + 1), n(i, k + 1)]])).collect();
        of.extend([[b, b + 2, b + 1], [b, b + 3, b + 2], [n(0, 0), b, b + 1], [n(0, 0), b + 1, n(wide - 1, 0)]]);
        let door = source(vec![part("wall", &at, of)], &p);
        assert!((flat(&door) - 1.5).abs() < 0.01, "{}", flat(&door));
        let most = |s: &Source, j: usize| makes(s, &RINGS, j).iter().flatten().map(|m| m.error).fold(0.0, f32::max);
        assert!(most(&door, 0) <= 1.5 && most(&door, 1) > 10.0, "{} {}", most(&door, 0), most(&door, 1));
        // What is as thick as a cupboard may be as wrong as before, and so may a small plate.
        assert!(most(&source(vec![block([0.0; 3], [80.0, 30.0, 140.0])], &p), 0) > 5.0 && most(&source(vec![block([0.0; 3], [30.0, 6.0, 30.0])], &p), 0) > 5.0);
        let known = front::Known::new(&door);
        for m in makes(&door, &RINGS, 0).iter().flatten() {
            let deepest = held(&door, m, None, &known)[0].as_ref().unwrap().points.iter().map(|q| q.position[1]).filter(|y| *y < 5.0).fold(0.0, f32::max);
            assert!(deepest <= 2.0 + 1.5, "{} at {}", deepest, m.error);
        }
    }

    /// What looks as large as a window from where the level begins is in it, however large the house, and all of it; a wire as long is not held by this.
    #[test]
    fn no_window_goes_while_it_is_seen() {
        let p = pictures();
        let brace = part("sign", &[[300.0, -300.0, 0.0], [303.0, -300.0, 0.0], [403.0, -300.0, 100.0], [400.0, -300.0, 100.0]], vec![[0, 1, 2], [0, 2, 3]]);
        let s = source(vec![block([0.0; 3], [4000.0, 1000.0, 800.0]), board("wall", 500.0, -300.0, 200.0, [80.0, 60.0]), brace], &p);
        let edge = 60.0 * FOCAL / WINDOW / NEARER;
        let there = |from: f32| before(&s, &Make { from, ..Make::of(5, 300.0) }, None)[1..].iter().map(|m| m.as_ref().map_or(0, |m| m.triangles.len())).collect::<Vec<_>>();
        assert_eq!([there(edge * 0.98), there(edge * 1.02)], [vec![2, 0], vec![0, 0]]);
        // Turned by any angle it is as large, and what is left of it is not half of it.
        let (a, b) = (30.0f32.to_radians().sin_cos(), [500.0, -300.0]);
        let of = |u: f32, z: f32| [b[0] + a.1 * u, b[1] + a.0 * u, z];
        let turned = source(vec![block([0.0; 3], [4000.0, 1000.0, 800.0]), part("wall", &[of(0.0, 200.0), of(80.0, 200.0), of(80.0, 260.0), of(0.0, 260.0)], vec![[0, 1, 2], [0, 2, 3]])], &p);
        let [u, v] = sides(&turned.parts[1].mesh, turned.parts[1].area);
        assert!((u - 80.0).abs() < 1.0 && (v - 60.0).abs() < 1.0, "{u} {v}");
    }

    /// A house may be made with an error of 60 units close by, where the law finds nothing wrong with it. Its windows once stood 200 units before it then,
    /// and later, laid on the coarsest form in that ring, before the finer one that is drawn there.
    #[test]
    fn what_lies_on_a_wall_has_a_level_for_each_of_the_wall() {
        let level = |from: f32, error: f32, make: Option<Make>| Level { error, make, from, ..grouped(error, vec![], GROUP).unwrap() };
        let first = Make { walls: 3.0, from: law::NEAREST, ..Make::of(0, 4.0) };
        let s = Shape { levels: vec![level(0.0, 4.0, Some(first)), level(1536.0, 40.0, Some(Make { from: 1536.0, ..Make::of(3, 40.0) })), level(2500.0, 700.0, None)], parts: vec![], wall: 0, low: [0.0; 3], high: [0.0; 3] };
        let of = made(&s, 2.0);
        assert_eq!(of.iter().map(|w| (w.0, w.1.error, w.1.from)).collect::<Vec<_>>(), [(0.0, 8.0, 2.0 * law::NEAREST), (1536.0, 80.0, 3072.0), (2500.0, 1400.0, 5000.0)]);
        assert_eq!((of[0].1.walls, of[2].1.walls), (3.0, Make::of(LEVELS.len() - 1, 700.0).walls));
        // The hill of `no_stain_stands_in_the_air`: laid on each form of its wall, it is as near to that as may be or not there.
        let p = pictures();
        let at: Vec<[f32; 3]> = (0..=20).flat_map(|i| (0..=10).map(move |k| [i as f32 * 60.0, if (i / 2 + k / 2) % 2 == 0 { 0.0 } else { -50.0 }, k as f32 * 60.0])).collect();
        let faces = (0..20u32).flat_map(|i| (0..10u32).flat_map(move |k| { let n = |a: u32, b: u32| (i + a) * 11 + k + b; [[n(0, 0), n(1, 0), n(1, 1)], [n(0, 0), n(1, 1), n(0, 1)]] })).collect();
        let (s, n) = joined(source(vec![part("wall", &at, faces)], &p), source(vec![board("sign", 485.0, -0.1, 245.0, [50.0, 50.0])], &p));
        let walls: Vec<(f32, Wall)> = [4.0, 40.0, 90.0, 300.0].iter().enumerate().map(|(k, &error)| (1000.0 * k as f32, Wall { error, walls: 1.0, rest: 1.0, least: 4.0, from: 1536.0 })).collect();
        let shape = carried(&s, &layers(&s), n, 0, &[1], &walls, &p).unwrap();
        assert_eq!(shape.levels.len(), walls.len());
        let known = front::Known::new(&s);
        for (l, w) in shape.levels.iter().zip(&walls) {
            let mut h = held(&s, &Make { wall: Some((n, w.1)), ..Make::of(1, 2.0) }, None, &known);
            h.meshes[1] = (!l.corners.is_empty()).then(|| Arc::new(Mesh { texture: s.parts[1].mesh.texture, triangles: (0..l.corners.len() as u32 / 3).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect(), points: l.corners.clone() }));
            assert!(front::stands(&known, &h)[1].is_none_or(|off| off <= AJAR), "{:?} before the wall made with {}", front::stands(&known, &h), w.1.error);
        }
    }

    /// A stain that has no place on the coarsest wall: its level there is empty. The writer once took that for the one that stands for all, and a whole land
    /// ended in "a level has triangles".
    #[test]
    fn an_empty_level_stands_for_no_other() {
        let p = pictures();
        let mesh = source(vec![board("sign", 0.0, 0.0, 0.0, [50.0, 50.0])], &p).parts[0].mesh.clone();
        let full = |from: f32| Level { from, ..level(&[(Arc::new(mesh.clone()), model::Own::NONE, true, 0)], 1.0).unwrap() };
        let empty = |from: f32| Level { from, ..grouped(1.0, vec![], GROUP).unwrap() };
        let shape = |levels: Vec<Level>| Shape { levels, parts: vec![0], wall: 0, low: [0.0; 3], high: [50.0; 3] };
        let shapes = vec![shape(vec![full(0.0), full(1536.0), empty(3072.0)]), shape(vec![full(0.0), empty(1536.0), full(3072.0)]), shape(vec![full(0.0), empty(1536.0), empty(3072.0)])];
        assert_eq!(shapes.iter().map(Shape::coarsest).collect::<Vec<_>>(), [1, 2, 0]);
        let models = [Model { shapes, ..Model::none() }];
        let all = tight::wanted(&models, [(0u32, 0u8, 0u8), (0, 1, 0), (0, 2, 0)].iter());
        assert_eq!(all.iter().copied().collect::<Vec<_>>(), [(0, 0, 0), (0, 0, 1), (0, 1, 0), (0, 1, 2), (0, 2, 0)]);
        assert!(all.iter().all(|k| !models[0].shapes[k.1 as usize].levels[k.2 as usize].groups.is_empty()));
    }

    /// A box behind a wall: no eye sees it, and somebody who goes around the wall can take it.
    #[test]
    fn what_can_be_taken_is_listed_behind_a_wall() {
        let p = pictures();
        let want = Want { court: None, rings: &RINGS, whole: None };
        let model = |s: Source, i: u32| Model { low: s.low, high: s.high, shapes: shapes(&s, want, None, false, None, &p), of: Some(i), ..Model::none() };
        let models = |side: f32| vec![model(source(vec![block([-900.0, 0.0, -500.0], [900.0, 20.0, 900.0])], &p), 0), model(source(vec![block([0.0; 3], [side; 3])], &p), 1)];
        let world = World { name: String::new(), cells: BTreeMap::new(), models: vec!["wall.nif".into(), "box.nif".into()], lit: vec![], trees: HashMap::new(), grounds: HashMap::new() };
        let of = |loose: &[u32], far: f32, side: f32| {
            let models = models(side);
            let thing = |m: usize, id: u32, at: [f32; 3]| { let at = Transform { translation: at, ..Transform::IDENTITY }; let (low, high) = box_at(&at, models[m].low, models[m].high); Thing { model: m as u32, id, at, low, high, on: None, within: false } };
            let things = vec![thing(0, 7, [1024.0, 900.0, 0.0]), thing(1, 8, [1024.0, 900.0 + far, 60.0]), thing(1, 9, [1100.0, 700.0, 60.0])];
            let s = Shared { world: &world, models, things, cells: HashMap::from([((0, 0), 0..3)]), tiles: HashMap::new(), grounds: BTreeMap::new(), dims: HashMap::new(), pictures: pictures(), sizes: vec![Sizes::default(); 3], ground_pictures: HashMap::new(), tight: RwLock::default(), floors: BTreeMap::from([((0, 0), vec![[1024.0, 384.0, 0.0]])]), climbed: BTreeMap::new(), any: BTreeMap::new(), loose: loose.iter().copied().collect() };
            let spot = Spot { low: [768.0, 256.0], high: [1280.0, 512.0] };
            let l = s.list(&spot, &s.eyes(&spot, 5), 19_100.0, None).0;
            l.uses.iter().map(|u| (s.things[u.thing as usize].id, u.mask)).collect::<Vec<_>>()
        };
        let ids = |l: Vec<(u32, u64)>| l.into_iter().map(|u| u.0).collect::<Vec<_>>();
        assert_eq!(ids(of(&[], 100.0, 20.0)), [7, 9]);
        let all = of(&[8], 100.0, 20.0);
        assert_eq!(all[1], (8, all[2].1), "all of it, as of the one before the wall: {all:?}");
        assert_eq!(ids(of(&[8], 1400.0, 20.0)), [7, 9], "from far away nobody can take it");
        // So small that it would be left out for that alone, from 988 away.
        let side = 0.8 * trial::LEAST * 988.0 / FOCAL / 3.0f32.sqrt();
        assert_eq!([ids(of(&[], 600.0, side)), ids(of(&[8], 600.0, side))], [vec![7, 9], vec![7, 8, 9]], "however small it is");
    }

    /// Law 57.19.
    #[test]
    fn some_eyes_are_on_what_the_player_climbs() {
        let world = World { name: String::new(), cells: BTreeMap::new(), models: vec![], lit: vec![], trees: HashMap::new(), grounds: HashMap::new() };
        let of = |f: &[[f32; 3]]| BTreeMap::from([((0, 0), f.to_vec())]);
        let eyes = |floors: &[[f32; 3]], climbed: &[[f32; 3]], any: &[[f32; 3]], most: usize| {
            let s = Shared { world: &world, models: vec![], things: vec![], cells: HashMap::new(), tiles: HashMap::new(), grounds: BTreeMap::new(), dims: HashMap::new(), pictures: pictures(), sizes: vec![], ground_pictures: HashMap::new(), tight: RwLock::default(), floors: of(floors), climbed: of(climbed), any: of(any), loose: HashSet::new() };
            s.eyes(&Spot { low: [512.0, 512.0], high: [1024.0, 1024.0] }, most)
        };
        let (floor, rock) = ([[600.0, 600.0, 0.0], [900.0, 600.0, 0.0], [600.0, 900.0, 0.0]], [[640.0, 640.0, 500.0], [768.0, 640.0, 700.0], [896.0, 640.0, 500.0]]);
        let high = |e: &[[f32; 3]]| [e.len(), e.iter().filter(|e| e[2] > 600.0).count()];
        assert_eq!([high(&eyes(&floor, &[], &[], 5)), high(&eyes(&floor, &rock, &[], 5)), high(&eyes(&floor, &rock, &[], 2))], [[3, 0], [6, 3], [3, 1]], "as many on the floors as without rocks");
        assert_eq!(eyes(&floor, &rock, &[], 2)[2], [768.0, 640.0, 814.0], "the first is on the highest");
        assert_eq!(eyes(&[], &[], &[floor[0], rock[0]], 5), [[640.0, 640.0, 614.0]], "where something is in the way everywhere, from the highest");
    }

    #[test]
    fn no_card_stands_for_what_fills_it_or_lies_flat() {
        let filled = |share: f32| Image::from_fn(64, 64, |x, y| [90, 90, 90, if ((y * 64 + x) as f32) < share * 4096.0 { 255 } else { 0 }]);
        let p = pictures();
        let of = |x: f32, y: f32, z: f32, plant: bool| Source { plant, ..source(vec![board("wall", 0.0, 0.0, 0.0, [x, z]), board("wall", 0.0, y, 0.0, [x, z])], &p) };
        assert!(stands(&of(100.0, 100.0, 100.0, false), &filled(0.64)));
        assert!(!stands(&of(100.0, 100.0, 100.0, false), &filled(0.66)), "a crate");
        assert!(stands(&of(100.0, 100.0, 100.0, true), &filled(0.66)), "a bush");
        assert!(!stands(&of(500.0, 400.0, 90.0, false), &filled(0.3)), "a piece of a road");
        assert!(stands(&of(1000.0, 20.0, 90.0, false), &filled(0.3)), "a fence");
    }

    #[test]
    fn a_rock_without_a_card_becomes_a_lump() {
        // A ball of 24 x 12 squares with bumps.
        const N: usize = 24;
        let at = |i: usize, j: usize| {
            let (a, b) = (i as f32 / N as f32 * std::f32::consts::TAU, j as f32 / 12.0 * std::f32::consts::PI);
            let r = 2000.0 * (1.0 + 0.1 * (3.0 * a).sin() * (5.0 * b).sin());
            [r * a.cos() * b.sin(), r * a.sin() * b.sin(), r * b.cos()]
        };
        let corners: Vec<[f32; 3]> = (0..=12).flat_map(|j| (0..N).map(move |i| at(i, j))).collect();
        let n = |i: usize, j: usize| (j * N + i % N) as u32;
        let triangles = (0..12).flat_map(|j| (0..N).flat_map(move |i| [[n(i, j), n(i + 1, j + 1), n(i + 1, j)], [n(i, j), n(i, j + 1), n(i + 1, j + 1)]])).collect();
        let p = pictures();
        let rock = source(vec![part("wall", &corners, triangles)], &p);
        let counts = |lump: bool| shapes(&rock, Want { court: None, rings: &[0.0, 200.0], whole: None }, None, lump, None, &p)[0].levels.iter().map(|l| l.corners.len() / 3).collect::<Vec<_>>();
        let (with, without) = (counts(true), counts(false));
        assert!(*without.last().unwrap() > LUMPS[0], "{without:?}");
        assert_eq!(with[..without.len()], without[..]);
        let lumps = &with[without.len()..];
        assert!(lumps.first().is_some_and(|n| (9..=LUMPS[0]).contains(n)) && lumps.iter().skip(1).all(|n| (4..=LUMPS[1]).contains(n)), "{with:?}");
    }
}
