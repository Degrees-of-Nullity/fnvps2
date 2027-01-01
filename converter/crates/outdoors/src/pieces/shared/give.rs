//! What a file of shapes (`format/shapes.md`) takes from here, in plain numbers: what a place draws by the numbers of the placed things, the levels
//! of the shapes as they are drawn, patches of the ground, solids, cards and pictures. Nothing here knows how the file looks.

use super::*;
use crate::trial::{blend, distant, Shown};
use room::Image;
use std::ops::Range;

/// Bytes of pictures that one place may ask for, before their sides are made smaller.
pub const TEXTURES: usize = 1536 << 10;
/// Merged tiles have no number in the game. This and where they lie is theirs; the numbers of placed things begin with the number of their file,
/// of which there are few.
pub const TILES: u32 = 0xfe00_0000;

/// Asks for every picture once, in the order of their names. Else each has the number of the moment at which some thread asked for it first,
/// the batches of a level lie in the order of these numbers, and no two runs make the same parts.
pub(super) fn number(places: &Places, world: &World, pictures: &Pictures) {
    let of = |path: &str, lit| places.game.model(path).map(|m| model::read(&m).lit(lit).amid(trial::AMID).parts.into_iter().map(|p| (p.texture, p.alpha)).collect::<Vec<_>>()).unwrap_or_default();
    let own = world.models.par_iter().zip(&world.lit).filter(|m| !world.trees.contains_key(m.0)).flat_map_iter(|(p, &lit)| of(p, lit));
    let far = trial::block_files(world, &extent_of(world), 4.0).into_par_iter().flat_map_iter(|f| of(&f, None));
    let mut all: BTreeSet<(String, Alpha)> = own.chain(far).collect();
    all.extend(world.grounds.values().map(|f| (f.clone(), Alpha::Opaque)));
    for (file, alpha) in &all {
        pictures.get(places.game, file, *alpha, 128);
    }
}

fn extent_of(world: &World) -> Spot {
    let of = |f: fn(i32, i32) -> i32| (world.cells.keys().map(|g| g.0).reduce(f).unwrap_or(0) as f32 * CELL, world.cells.keys().map(|g| g.1).reduce(f).unwrap_or(0) as f32 * CELL);
    let (low, high) = (of(i32::min), of(i32::max));
    Spot { low: low.into(), high: high.into() }
}

/// A thing of a list: the number of the placed thing or tile, which of its shapes, how fine (255: its card), and which parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named {
    pub id: u32,
    pub shape: u8,
    pub level: u8,
    pub mask: u64,
}

/// What one place draws. It says nothing of numbers that only hold for one reading of the world, so it can be kept in a file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Listed {
    pub square: (i32, i32),
    /// As in `List`.
    pub heavy: [u32; 5],
    pub pixels: f32,
    /// How often its outer rings came nearer.
    pub pull: u8,
    pub uses: Vec<Named>,
    /// Cell, patch and step of the ground that is seen.
    pub ground: Vec<(Grid, u8, u8)>,
}

/// A level as it is drawn: its error, its parts with the batches of each and their box, and the batches.
pub struct Drawn {
    pub error: f32,
    pub parts: Vec<(Range<usize>, [f32; 3], [f32; 3])>,
    pub batches: Vec<(u32, model::Own, Vec<Point>)>,
    /// On how many surfaces each batch lies, one on the other, up to 3: it is drawn as many times some steps of the depth nearer than it is.
    pub lies: Vec<u8>,
}

pub struct About {
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// How many levels each shape has, to the coarsest in which there is something.
    pub shapes: Vec<u8>,
    pub plant: bool,
    pub wall: bool,
    pub road: bool,
    /// The game has a coarse model of it for far away; or it is a merged tile.
    pub far: bool,
    pub tile: bool,
    pub solid: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Stands {
    pub id: u32,
    pub model: u32,
    pub at: Transform,
}

/// What the ground of a cell near by looks like, at its points (33 x 33, from south to north and in each row from west to east) and in its squares.
pub struct Soil {
    /// Its pictures by their numbers, in rising order, and the mean of each.
    pub pictures: Vec<(u32, [f32; 3])>,
    /// What one sees at each point: the pictures' means as they are mixed there, the ground's own colour, and the light of the day. 1: all of it.
    pub colors: Vec<[f32; 3]>,
    /// For squares of 1, 2, 4 and 8 steps the picture that covers most of each, by its place in `pictures`.
    pub squares: [Vec<u8>; 4],
    /// Points where the quarters of the cell that meet there mix their pictures to another colour, and the largest such difference.
    pub seams: (usize, f32),
}

pub struct Given<'a> {
    pub(super) s: Shared<'a>,
    pub(super) game: &'a Game,
    pub(super) day: Day,
    /// Which tile a thing is, and where in `things` a number is.
    pub(super) tile_of: HashMap<u32, Grid>,
    pub(super) place_of: HashMap<u32, u32>,
    pub(super) distant: Pictures,
    /// What one sees at each point of the ground of a cell, by `Given::soil`.
    soils: std::sync::Mutex<HashMap<Grid, Option<Colors>>>,
}

type Colors = Arc<Vec<[f32; 3]>>;

/// How much brighter or darker than the finest one a patch of the ground may be. It is chosen by its height, and has the colours of its few corners: one
/// that lies in the sun once made a whole hillside bright.
const DIM: f32 = 8.0 / 255.0;

/// What the pictures of each quarter of a cell that has this point are together there.
fn quarters(mixes: &[Vec<([f32; 3], Vec<f32>)>], at: usize) -> Vec<[f32; 3]> {
    let (i, j) = (at % SIDE, at / SIDE);
    // One, two or four quarters have this point.
    let of = |v: usize| if v < 16 { 0..=0 } else if v == 16 { 0..=1 } else { 1..=1 };
    of(j).flat_map(|b| of(i).map(move |a| (a, b))).map(|(a, b)| std::array::from_fn(|c| mixes[2 * b + a].iter().map(|(m, w)| m[c] * w[(j - 16 * b) * 17 + i - 16 * a]).sum())).collect()
}

/// How many points it is from one to the next in the coarsest form that has this point as a corner, at most `most`.
fn lattice(i: usize, j: usize, most: usize) -> usize {
    1 << (i | j | most).trailing_zeros()
}

/// The mean of a field around a point, where what is `wide` points away does not count, and what is between the less the farther it is. When the corners
/// of squares with that side have such means, what is drawn between them is as bright as the field.
fn around(at: [i32; 2], wide: i32, of: impl Fn([i32; 2]) -> Option<[f32; 3]>) -> Option<[f32; 3]> {
    let (mut sum, mut all) = ([0.0; 3], 0.0);
    for (dx, dy) in (1 - wide..wide).flat_map(|y| (1 - wide..wide).map(move |x| (x, y))) {
        let Some(c) = of([at[0] + dx, at[1] + dy]) else { continue };
        let share = ((wide - dx.abs()) * (wide - dy.abs())) as f32;
        (0..3).for_each(|k| sum[k] += share * c[k]);
        all += share;
    }
    (all > 0.0).then(|| sum.map(|s| s / all))
}

/// The mean of what a patch shows with corners at every so manieth point.
fn bright(colors: &[[f32; 3]], patch: usize, step: usize) -> [f32; 3] {
    let at = |i: usize, j: usize| colors[(patch / 4 * PATCH + j) * SIDE + patch % 4 * PATCH + i];
    let (mut sum, n) = ([0.0; 3], PATCH / step);
    for (i, j) in (0..n).flat_map(|j| (0..n).map(move |i| (i * step, j * step))) {
        // Two triangles: the corners of the diagonal are in both.
        let (a, b, c, d) = (at(i, j), at(i + step, j), at(i + step, j + step), at(i, j + step));
        (0..3).for_each(|k| sum[k] += (2.0 * a[k] + b[k] + 2.0 * c[k] + d[k]) / 6.0);
    }
    sum.map(|s| s / (n * n) as f32)
}

/// Which steps of a patch are not as bright as the finest one.
fn dim(colors: &[[f32; 3]], patch: usize) -> [bool; 4] {
    let fine = bright(colors, patch, 1);
    std::array::from_fn(|k| bright(colors, patch, 1 << k).iter().zip(&fine).any(|(a, b)| (a - b).abs() > DIM))
}

/// The patches that a place names, and the one right under it. Nothing when it is among them already, or when there is no ground.
fn with_under(spot: &Spot, all: &[(Grid, u8, usize, f32)], named: &[(Grid, u8, u8)]) -> Option<Vec<(Grid, u8, u8)>> {
    let m = spot.middle().map(|v| (v / (CELL / 4.0)).floor() as i32);
    let under = |g: &(Grid, u8, usize, f32)| g.1 < 16 && m == [g.0.0 * 4 + i32::from(g.1 % 4), g.0.1 * 4 + i32::from(g.1 / 4)];
    let of = |g: &(Grid, u8, usize, f32)| (g.0, g.1, g.2 as u8);
    let seen: HashSet<_> = named.iter().copied().collect();
    all.iter().any(|g| under(g) && !seen.contains(&of(g))).then(|| all.iter().filter(|g| under(g) || seen.contains(&of(g))).map(of).collect())
}

impl<'a> Given<'a> {
    /// `area`: the cells for whose places there will be lists.
    pub fn new(places: &'a Places<'a>, world: &'a World, day: &Day, without: &HashSet<u32>, area: (Grid, Grid)) -> Given<'a> {
        Given::kept(places, world, day, (without, &HashSet::new()), area, false, &|_, _| ())
    }

    /// The same, also with the numbers of what can be taken: near by it is always listed. `keep`: what merged things were made of stays, for the law. `done`: how many models are made, of how many.
    pub fn kept(places: &'a Places<'a>, world: &'a World, day: &Day, (without, loose): (&HashSet<u32>, &HashSet<u32>), area: (Grid, Grid), keep: bool, done: &(dyn Fn(usize, usize) + Sync)) -> Given<'a> {
        let s = Shared::new(places, world, day, keep, without, loose, Some(area), done);
        let tile_of: HashMap<u32, Grid> = s.tiles.iter().map(|(g, i)| (*i, *g)).collect();
        let mut g = Given { s, game: places.game, day: day.clone(), tile_of, place_of: HashMap::new(), distant: Pictures::new(day), soils: Default::default() };
        let cells: Vec<Grid> = g.s.grounds.keys().copied().collect();
        g.s.dims = cells.into_par_iter().filter_map(|c| { let s = g.soil(c)?; Some((c, (0..16).map(|p| dim(&s, p)).collect())) }).collect::<Vec<_>>().into_iter().collect();
        g.place_of = (0..g.s.things.len() as u32).filter(|&i| g.s.things[i as usize].id != 0 || g.tile_of.contains_key(&i)).map(|i| (g.id_of(i), i)).collect();
        g
    }

    pub(super) fn id_of(&self, thing: u32) -> u32 {
        self.tile_of.get(&thing).map_or(self.s.things[thing as usize].id, |g| TILES | ((g.1 + 2048) as u32) << 12 | (g.0 + 2048) as u32)
    }

    /// What was found about the models, for the log.
    pub fn says(&self) -> Vec<String> {
        let s = &self.s;
        let of = |f: &dyn Fn(&Model) -> bool| s.models.iter().filter(|m| f(m)).count();
        let (mut cut, mut whole) = ([0; 6], [0; 6]);
        for l in s.models.iter().filter(|m| m.of.is_none()).flat_map(|m| &m.shapes).flat_map(|s| s.levels.iter().enumerate()) {
            for b in &l.1.batches {
                let to = if b.whole { &mut whole } else { &mut cut };
                to[l.0 * 2] += b.count / 3;
                to[l.0 * 2 + 1] += 1;
            }
        }
        let far = |n: [u32; 6]| n.chunks(2).map(|n| format!("{} triangles in {} batches", n[0], n[1])).collect::<Vec<_>>().join(", ");
        vec![
            format!("{} things lie on others, in {} shapes", s.things.iter().filter(|t| t.on.is_some()).count(), of(&|m| m.carried)),
            format!("no card stands for {} models of {}", of(&|m| !m.card && !m.carried && m.of.is_some() && !m.shapes.is_empty()), of(&|m| !m.carried && m.of.is_some() && !m.shapes.is_empty())),
            format!("merged things, by level: opaque {}; cut out {}", far(whole), far(cut)),
        ]
    }

    /// How many merged tiles there are that no place can ask for, because another one has their place.
    pub fn lost_tiles(&self) -> usize {
        self.s.things.iter().filter(|t| t.id == 0).count() - self.tile_of.len()
    }

    /// The list of a place that is seen from so many eyes; nothing where nobody can stand. `pull`: how often its outer rings come nearer, or as often as
    /// the budget asks for.
    pub fn list(&self, square: (i32, i32), eyes: usize, budget: f32, pull: Option<u8>) -> Option<Listed> {
        let spot = spot_of(square);
        let eyes = self.s.eyes(&spot, eyes);
        if eyes.is_empty() {
            return None;
        }
        let (l, _, ground, _) = self.s.list(&spot, &eyes, budget, pull);
        let uses = l.uses.iter().map(|u| Named { id: self.id_of(u.thing), shape: u.shape, level: u.level, mask: u.mask }).collect();
        Some(Listed { square, pull: l.pull, heavy: l.heavy, pixels: l.pixels, uses, ground: ground.iter().map(|&(g, p, step, _)| (g, p, step as u8)).collect() })
    }

    /// What has to be in memory for a list, by the rules of `Shared::units`; and the pictures that patches of the ground show but that rule forgets,
    /// each at its coarsest.
    pub fn units(&self, l: &Listed) -> Vec<Unit> {
        let spot = spot_of(l.square);
        let (may, masks) = self.named(l);
        let seen: HashSet<(Grid, u8, u8)> = l.ground.iter().copied().collect();
        let ground: Vec<_> = self.s.patches(&spot, GROUND_PIXELS).into_iter().filter(|g| seen.contains(&(g.0, g.1, g.2 as u8))).collect();
        assert_eq!(ground.len(), l.ground.len(), "the ground of {:?} is of another world", l.square);
        self.s.units(&spot, &may, &masks, &ground)
    }

    /// A place always names the ground right under it, also when a rock lies over it so that nobody sees it. How many did not.
    pub fn underfoot(&self, lists: &mut [Listed]) -> usize {
        lists.par_iter_mut().filter_map(|l| {
            let spot = spot_of(l.square);
            l.ground = with_under(&spot, &self.s.patches(&spot, GROUND_PIXELS), &l.ground)?;
            Some(())
        }).count()
    }

    /// The uses of a list as `Shared` has them, in their order, and their masks.
    pub(super) fn named(&self, l: &Listed) -> (Vec<May>, Vec<u64>) {
        let spot = spot_of(l.square);
        let mut may = self.s.may(&spot);
        may.retain({
            let mut left = l.uses.iter().peekable();
            move |m| left.next_if(|u| (u.id, u.shape) == (self.id_of(m.thing), m.shape)).is_some()
        });
        assert_eq!(may.len(), l.uses.len(), "the list of {:?} is of another world", l.square);
        may.iter_mut().zip(&l.uses).for_each(|(m, u)| m.level = u.level);
        let masks = l.uses.iter().map(|u| u.mask).collect();
        (may, masks)
    }

    /// How large the pictures of a patch of the ground are wanted from a place, by the rule of `Shared::units`.
    pub fn ground_side(&self, square: (i32, i32), g: Grid, patch: u8) -> u8 {
        let (low, wide) = if patch == 16 { ([0.0; 2], CELL) } else { ([f32::from(patch % 4), f32::from(patch / 4)].map(|v| v * CELL / 4.0), CELL / 4.0) };
        let low = [g.0 as f32 * CELL + low[0], g.1 as f32 * CELL + low[1]];
        side_of(256.0 * FOCAL / spot_of(square).gap(low, low.map(|v| v + wide)).max(100.0))
    }

    /// The things that stand in a cell, those that have a model.
    pub fn cell(&self, g: Grid) -> Vec<Stands> {
        self.s.cells.get(&g).into_iter().flat_map(|c| c.clone()).map(|i| self.stands(i as u32)).collect()
    }

    fn stands(&self, i: u32) -> Stands {
        let t = &self.s.things[i as usize];
        Stands { id: self.id_of(i), model: t.model, at: t.at }
    }

    pub fn thing(&self, id: u32) -> Option<Stands> {
        self.place_of.get(&id).map(|&i| self.stands(i))
    }

    pub fn models(&self) -> usize {
        self.s.models.len()
    }

    pub fn about(&self, m: usize) -> About {
        let o = &self.s.models[m];
        let tile = o.of.is_none() && !o.shapes.is_empty();
        About { low: o.low, high: o.high, shapes: o.shapes.iter().map(|s| s.coarsest() as u8 + 1).collect(), plant: o.plant, wall: o.wall, road: o.road, far: o.far, tile, solid: o.solid.0 > 0 }
    }

    pub fn level(&self, m: usize, shape: usize, level: usize) -> Drawn {
        let other = self.s.tight.read().unwrap();
        let l = other.get(&(m as u32, shape as u8, level as u8)).unwrap_or(&self.s.models[m].shapes[shape].levels[level]);
        Drawn {
            error: l.error,
            parts: l.groups.iter().map(|g| (g.0 as usize..(g.0 + g.1) as usize, g.2, g.3)).collect(),
            lies: l.batches.iter().map(|b| b.lies).collect(),
            batches: l.batches.iter().map(|b| (b.texture, b.own, l.corners[b.first as usize..(b.first + b.count) as usize].to_vec())).collect(),
        }
    }

    /// What the measurement (`map`) counts for a unit: bytes in memory, and packed.
    pub fn bytes(&self, u: Unit) -> (u32, u32) {
        self.s.bytes_of(u)
    }

    pub fn pictures(&self) -> usize {
        self.s.sizes.len()
    }
    /// A picture, and whether 16 colours do for it.
    pub fn picture(&self, n: usize) -> (Arc<Shown>, bool) {
        (self.s.pictures.at(n), self.s.sizes[n].few)
    }

    /// Where somebody stands who is shown in a place: the floor there that is nearest to its middle; and whether that is one from which one can look.
    pub fn feet(&self, square: (i32, i32)) -> Option<([f32; 3], bool)> {
        let m = [square.0, square.1].map(|v| (v as f32 + 0.5) * PLACE);
        let g = grid_of(m[0], m[1]);
        let here = |f: &&[f32; 3]| [f[0], f[1]].map(|v| (v / PLACE).floor() as i32) == [square.0, square.1];
        let off = |f: &[f32; 3]| (f[0] - m[0]).hypot(f[1] - m[1]);
        let good = self.s.floors.get(&g)?.iter().filter(here).min_by(|a, b| off(a).total_cmp(&off(b)));
        good.map(|f| (*f, true)).or_else(|| Some((stand::least_bad(self.s.world, &self.s.any.get(&g)?.iter().filter(here).copied().collect::<Vec<_>>())?, false)))
    }

    /// Parts that hang in the air in the levels that these lists name: their uses, those of them that stand on something in the whole model, how many
    /// different ones of these there are, and the worst: how far over the ground, which thing and which model.
    pub fn floating(&self, lists: &[Listed]) -> (usize, usize, usize, Vec<(f32, u32, String, usize)>) {
        let s = &self.s;
        let mut seen: HashMap<(u32, u8, u8), Vec<(f32, bool, [f32; 3])>> = HashMap::new();
        let mut uses: HashMap<(u32, u8, u8), usize> = HashMap::new();
        for l in lists {
            for m in self.named(l).0.iter().filter(|m| m.level != CARDS) { *uses.entry((m.thing, m.shape, m.level)).or_default() += 1 }
        }
        for &(thing, shape, level) in uses.keys() {
            let t = &s.things[thing as usize];
            let l = &s.models[t.model as usize].shapes[shape as usize].levels[level as usize];
            let high = l.loose.iter().filter_map(|&(p, lost)| { let q = t.at.place(p); Some((q[2] - s.world.ground(q[0], q[1])? - l.error * t.at.scale, lost, q)) }).filter(|h| h.0 > 0.0).collect();
            seen.insert((thing, shape, level), high);
        }
        let count = |f: fn(&(f32, bool, [f32; 3])) -> bool| uses.iter().map(|(k, n)| n * seen[k].iter().filter(|h| f(h)).count()).sum::<usize>();
        let mut worst: Vec<_> = seen.iter().filter_map(|(k, h)| {
            let t = &s.things[k.0 as usize];
            let (high, _, at) = h.iter().filter(|h| h.1).max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some((*high, t.id, format!("{} level {} at {:?}", s.path(t.model).map_or("merged", |p| p), k.2, at.map(f32::round)), uses[k]))
        }).collect();
        worst.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        (count(|_| true), count(|h| h.1), seen.values().flatten().filter(|h| h.1).count(), worst)
    }

    /// Whether nobody can stand in a place or so near to it that its list looks from there.
    pub fn nowhere(&self, square: (i32, i32)) -> bool {
        let spot = spot_of(square);
        let (low, high) = (grid_of(spot.low[0] - 100.0, spot.low[1] - 100.0), grid_of(spot.high[0] + 100.0, spot.high[1] + 100.0));
        !(low.1..=high.1).flat_map(|y| (low.0..=high.0).map(move |x| (x, y))).filter_map(|g| self.s.floors.get(&g)).flatten().any(|f| spot.gap([f[0], f[1]], [f[0], f[1]]) < 100.0)
    }

    /// Floors in all cells, and those of them on which somebody can stand.
    pub fn floors(&self) -> [usize; 2] {
        [self.s.any.values().map(Vec::len).sum(), self.s.floors.values().map(Vec::len).sum()]
    }

    /// What stops people of a model, in its own space.
    pub fn solid(&self, m: usize) -> Option<Collision> {
        let world = self.s.world;
        let own = self.s.models[m].of? as usize;
        let s = Source::new(self.game, world.models.get(own)?, world.lit[own], 128, &self.s.pictures)?;
        let rock = if s.rock && !s.solid.is_empty() { Collision::build(&self.s.models[own].rock()).ok().filter(|c| !c.triangles.is_empty()) } else { None };
        rock.or_else(|| Collision::build(&s.solid).ok()).filter(|c| !c.triangles.is_empty())
    }

    /// The picture of a card for a model or tree, 64 dots on each side.
    pub fn card(&self, m: usize) -> Option<Image> {
        let (world, model) = (self.s.world, &self.s.models[m]);
        if let Some((_, file)) = &model.tree {
            let p = Pictures::new(&self.day);
            let n = p.get(self.game, file, Alpha::Cutout, 64)?;
            return Some(p.at(n).image.clone());
        }
        let read = model::read(&self.game.model(world.models.get(m)?).ok()?).lit(world.lit[m]).amid(trial::AMID);
        Some(trial::portrait_even(self.game, &read, model.low, model.high, &self.day))
    }

    /// The colour of the ground from far away around a point, on the average of a square with sides of so many units.
    fn far_color(&self, x: f32, y: f32, wide: f32) -> Option<[f32; 3]> {
        let n = (wide / 128.0).max(1.0) as usize;
        let (mut sum, mut count) = ([0.0; 3], 0.0);
        for k in 0..n * n {
            let off = |k: usize| ((k as f32 + 0.5) / n as f32 - 0.5) * wide;
            let (x, y) = (x + off(k % n), y + off(k / n));
            let Some((t, low)) = distant(self.game, self.s.world, grid_of(x, y), &self.distant) else { continue };
            let p = self.distant.at(t);
            let (w, h) = (p.image.width as usize, p.image.height as usize);
            // Column 0 is in the east and row 0 in the south, as in `trial::ground`.
            let (u, v) = ((1.0 - (x - low.0 as f32 * CELL) / (4.0 * CELL)) * w as f32 - 0.5, (y - low.1 as f32 * CELL) / (4.0 * CELL) * h as f32 - 0.5);
            let (u, v) = (u.clamp(0.0, w as f32 - 1.0), v.clamp(0.0, h as f32 - 1.0));
            let (a, b) = (u as usize, v as usize);
            for (i, j, share) in [(0, 0, (1.0 - u.fract()) * (1.0 - v.fract())), (1, 0, u.fract() * (1.0 - v.fract())), (0, 1, (1.0 - u.fract()) * v.fract()), (1, 1, u.fract() * v.fract())] {
                let dot = p.image.rgba[(b + j).min(h - 1) * w + (a + i).min(w - 1)];
                (0..3).for_each(|c| sum[c] += share * f32::from(dot[c]) / 255.0);
            }
            count += 1.0;
        }
        (count > 0.0).then(|| sum.map(|s| s / count))
    }

    pub fn heights(&self, g: Grid) -> Option<&[f32]> {
        self.s.world.cells.get(&g)?.land.as_ref()?.heights.as_deref()
    }

    /// How many pixels a patch of the ground is wrong by, seen from a place, with these steps.
    pub fn ground_error(&self, square: (i32, i32), g: Grid, patch: u8, step: u8) -> f32 {
        let (low, wide) = ([f32::from(patch % 4), f32::from(patch / 4)].map(|v| v * CELL / 4.0), CELL / 4.0);
        let low = [g.0 as f32 * CELL + low[0], g.1 as f32 * CELL + low[1]];
        let far = spot_of(square).gap(low, low.map(|v| v + wide));
        self.s.grounds[&g].patches[usize::from(patch)][step.trailing_zeros() as usize] * FOCAL / far.max(1.0)
    }

    /// Its own colour at a point, and the light of the day there.
    fn own(&self, l: &gamedata::Land, at: usize) -> ([f32; 3], [f32; 3]) {
        let own = l.colors.as_ref().map_or([1.0; 3], |c| c[at].map(|v| f32::from(v) / 255.0));
        (own, trial::light(&self.day, l.normals.as_ref().map_or([0.0, 0.0, 1.0], |v| v[at].map(f32::from))))
    }

    /// What one sees at each point of the ground of a cell: the means of its pictures as they are mixed there, its own colour, and the light of the
    /// day. Nothing where a quarter has no picture.
    fn soil(&self, g: Grid) -> Option<Colors> {
        if let Some(known) = self.soils.lock().unwrap().get(&g) { return known.clone() }
        let made = self.soil_of(g).map(Arc::new);
        self.soils.lock().unwrap().insert(g, made.clone());
        made
    }

    fn soil_of(&self, g: Grid) -> Option<Vec<[f32; 3]>> {
        let l = self.s.world.cells.get(&g)?.land.as_ref()?;
        l.heights.as_ref()?;
        let mean = |n: usize| self.s.pictures.at(n).mean;
        let mixes: Vec<Vec<([f32; 3], Vec<f32>)>> = (0..4).map(|q| weights(l, q).into_iter().filter_map(|(t, w)| Some((mean(self.s.pictures.get(self.game, self.s.world.grounds.get(&t)?, Alpha::Opaque, 128)?), w))).collect()).collect();
        if mixes.iter().any(Vec::is_empty) { return None }
        Some((0..SIDE * SIDE).map(|at| {
            let all = quarters(&mixes, at);
            let (own, light) = self.own(l, at);
            std::array::from_fn(|c| all.iter().map(|v| v[c]).sum::<f32>() / all.len() as f32 * own[c] * light[c])
        }).collect())
    }

    /// The same at a point of the world. The points on a border are in both cells.
    fn soil_at(&self, at: [i32; 2]) -> Option<[f32; 3]> {
        const N: i32 = SIDE as i32 - 1;
        let [x, y] = at.map(|v| [(v.div_euclid(N), v.rem_euclid(N)), (v.div_euclid(N) - 1, N)]).map(|v| if v[0].1 == 0 { v.to_vec() } else { v[..1].to_vec() });
        y.iter().flat_map(|y| x.iter().map(move |x| (x, y))).find_map(|(x, y)| Some(self.soil((x.0, y.0))?[(y.1 * (N + 1) + x.1) as usize]))
    }

    /// The colours of a cell from far away at every so manieth point, each the mean around it that makes every coarser form as bright as the ground is
    /// from near by.
    /// 1: all of it.
    pub fn ground_far(&self, g: Grid, every: usize) -> Option<Vec<[f32; 3]>> {
        let l = self.s.world.cells.get(&g)?.land.as_ref()?;
        l.heights.as_ref()?;
        let points = (0..SIDE).step_by(every).flat_map(|j| (0..SIDE).step_by(every).map(move |i| (i, j)));
        Some(points.map(|(i, j)| {
            let wide = lattice(i, j, if every < PATCH { PATCH } else { SIDE - 1 }).max(every);
            let n = SIDE as i32 - 1;
            if let Some(c) = around([g.0 * n + i as i32, g.1 * n + j as i32], wide as i32, |p| self.soil_at(p)) { return c }
            let (own, light) = self.own(l, j * SIDE + i);
            let color = self.far_color(g.0 as f32 * CELL + i as f32 * 128.0, g.1 as f32 * CELL + j as f32 * 128.0, every as f32 * 128.0).unwrap_or(own);
            std::array::from_fn(|c| color[c] * light[c])
        }).collect())
    }

    /// The ground of a cell from near by. Nothing where there is none; an error when one of its pictures is missing.
    pub fn ground_near(&self, g: Grid) -> Option<Result<Soil, String>> {
        let l = self.s.world.cells.get(&g)?.land.as_ref()?;
        l.heights.as_ref()?;
        let shares: Vec<_> = (0..4).map(|q| weights(l, q)).collect();
        let mean = |n: usize| self.s.pictures.at(n).mean;
        let mut numbers = BTreeSet::new();
        let mut squares = vec![];
        for step in [1, 2, 4, 8] {
            for (i, j) in (0..SIDE - 1).step_by(step).flat_map(|j| (0..SIDE - 1).step_by(step).map(move |i| (i, j))) {
                let corners = [(i, j), (i + step, j), (i + step, j + step), (i, j + step)];
                let Some((n, _)) = blend(self.game, self.s.world, &shares, (0, 0), corners, 128, &self.s.pictures) else { return Some(Err(format!("a picture of the ground of {g:?} is missing"))) };
                numbers.insert(n as u32);
                squares.push((step, n as u32));
            }
        }
        let numbers: Vec<u32> = numbers.into_iter().collect();
        let of = |step: usize| squares.iter().filter(|s| s.0 == step).map(|s| numbers.iter().position(|n| *n == s.1).unwrap_or(0) as u8).collect::<Vec<_>>();
        let mixes: Vec<Vec<([f32; 3], Vec<f32>)>> = shares.iter().map(|q| q.iter().filter_map(|(t, w)| Some((mean(self.s.pictures.get(self.game, &self.s.world.grounds[t], Alpha::Opaque, 128)?), w.clone()))).collect()).collect();
        let mut seams = (0, 0.0f32);
        let colors = (0..SIDE * SIDE).map(|at| {
            let all = quarters(&mixes, at);
            let away = (0..3).map(|c| all.iter().map(|v| v[c]).fold(f32::MIN, f32::max) - all.iter().map(|v| v[c]).fold(f32::MAX, f32::min)).fold(0.0, f32::max);
            seams = (seams.0 + usize::from(away > 0.01), seams.1.max(away));
            let (own, light) = self.own(l, at);
            std::array::from_fn(|c| all.iter().map(|v| v[c]).sum::<f32>() / all.len() as f32 * own[c] * light[c])
        }).collect();
        Some(Ok(Soil { squares: [of(1), of(2), of(4), of(8)], pictures: numbers.iter().map(|&n| (n, mean(n as usize))).collect(), colors, seams }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hillside of which every eighth point lies in the sun: patches with a corner at every eighth point were bright all over.
    #[test]
    fn coarse_ground_is_as_bright_as_fine_ground() {
        let field = |x: i32, y: i32| if x.rem_euclid(8) == 0 && y.rem_euclid(8) == 0 { [0.6, 0.5, 0.3] } else { [0.2 + 0.001 * ((x * 7 + y * 13).rem_euclid(50)) as f32, 0.2, 0.1] };
        let points = |of: &dyn Fn(i32, i32) -> [f32; 3]| (0..SIDE * SIDE).map(|n| of((n % SIDE) as i32, (n / SIDE) as i32)).collect::<Vec<_>>();
        let plain = points(&field);
        assert_eq!(dim(&plain, 5), [false, false, true, true], "from near by such a step is not taken");
        assert_eq!(dim(&points(&|x, _| [0.3 + 0.01 * x as f32; 3]), 5), [false; 4]);
        // From far away the corners are means: over many patches all steps are alike.
        let far = points(&|x, y| around([x, y], lattice(x as usize, y as usize, PATCH).max(2) as i32, |p| Some(field(p[0], p[1]))).unwrap());
        assert_eq!(dim(&far, 5), [false; 4]);
        let mean = |c: &[[f32; 3]], step| (0..16).map(|p| bright(c, p, step)[0]).sum::<f32>() / 16.0;
        assert!(mean(&plain, 8) > 2.0 * mean(&plain, 1));
        assert!((mean(&far, 8) - mean(&plain, 1)).abs() < 0.01, "{} {}", mean(&far, 8), mean(&plain, 1));
        assert_eq!([lattice(0, 0, 8), lattice(8, 4, 8), lattice(6, 8, 8), lattice(3, 8, 8), lattice(16, 16, 32), lattice(32, 0, 32)], [8, 4, 2, 1, 16, 32]);
        assert_eq!(around([3, 3], 1, |p| Some([p[0] as f32; 3])), Some([3.0; 3]));
        assert_eq!(around([3, 3], 2, |_| None), None);
    }

    #[test]
    fn a_place_names_the_ground_under_it() {
        // The place (-1, 9) lies in the last patch from the west and the first from the south of the cell (-1, 1).
        let spot = spot_of((-1, 9));
        let all: Vec<_> = (0..16).map(|p| ((-1, 1), p, 1 << (p % 4), 0.0)).chain([((0, 1), 16, 32, 5000.0), ((1, 1), 0, 8, 5000.0)]).collect();
        let named = |p: &[usize]| p.iter().map(|&p| (all[p].0, all[p].1, all[p].2 as u8)).collect::<Vec<_>>();
        assert_eq!(with_under(&spot, &all, &named(&[0, 9, 16])), Some(named(&[0, 3, 9, 16])));
        assert_eq!(with_under(&spot, &all, &named(&[0, 3])), None, "it is there");
        assert_eq!(with_under(&spot, &all[16..], &named(&[16])), None, "there is no ground");
    }
}
