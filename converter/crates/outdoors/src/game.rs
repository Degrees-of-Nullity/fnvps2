//! What is placed where in one worldspace.

use gamedata::{Land, Placed, Places, Transform, Triangle};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;

/// Side of a cell in units.
pub const CELL: f32 = 4096.0;

/// Side of a piece of the ground that one stands on, and how near to it somebody of the game must be able to walk for it to be on the disc.
pub const PIECE: f32 = 2048.0;
const NEAR: f32 = 512.0;
/// Side of a place with a list of its own of what is drawn.
pub const PLACE: f32 = 512.0;

pub type Grid = (i32, i32);

/// An object where it is placed. `model` counts in `World::models`.
#[derive(Debug, Clone)]
pub struct Item {
    /// The number of the placed thing.
    pub id: u32,
    pub model: usize,
    pub at: Transform,
    pub kind: [u8; 4],
}

/// A door that leads somewhere else; `item` counts in the items of its cell.
#[derive(Debug, Clone)]
pub struct Door {
    pub id: u32,
    pub at: [f32; 3],
    pub item: Option<usize>,
}

#[derive(Default)]
pub struct Cell {
    /// Its number, 0 where the world has none.
    pub id: u32,
    pub items: Vec<Item>,
    pub actors: usize,
    pub lamps: usize,
    pub land: Option<Land>,
    /// Middles of the triangles that the game's own people may walk on.
    pub floors: Vec<[f32; 3]>,
    pub doors: Vec<Door>,
    /// Walls that nobody sees.
    pub walls: Vec<Triangle>,
}

pub struct World {
    pub name: String,
    pub cells: BTreeMap<Grid, Cell>,
    /// Paths of the models, some of them several times. A tree is `trees\*.spt`.
    pub models: Vec<String>,
    /// How much light each has from elsewhere where it stands (`convert::model::Model::lit`).
    pub lit: Vec<Option<[f32; 3]>>,
    /// Size and picture of each tree's billboard, by the tree's path.
    pub trees: HashMap<String, ([f32; 2], String)>,
    /// Picture of each landscape texture; `None` is the default one.
    pub grounds: HashMap<Option<u32>, String>,
}

impl World {
    /// Height of the ground, if there is landscape.
    pub fn ground(&self, x: f32, y: f32) -> Option<f32> {
        let g = grid_of(x, y);
        self.cells.get(&g)?.land.as_ref()?.height(x - g.0 as f32 * CELL, y - g.1 as f32 * CELL)
    }

    /// Whether somebody can be in this square: there is floor for people in it or right beside it.
    pub fn reached(&self, low: [f32; 2], high: [f32; 2]) -> bool {
        let gap = |f: &[f32; 3]| { let [x, y] = [0, 1].map(|i| (low[i] - f[i]).max(f[i] - high[i]).max(0.0)); x.hypot(y) };
        let (a, b) = (grid_of(low[0] - NEAR, low[1] - NEAR), grid_of(high[0] + NEAR, high[1] + NEAR));
        (a.1..=b.1).flat_map(|y| (a.0..=b.0).map(move |x| (x, y))).filter_map(|g| self.cells.get(&g)).flat_map(|c| &c.floors).any(|f| gap(f) < NEAR)
    }

    /// Where one can stand in a cell. The game's own people keep to its walking maps; the player climbs beside them wherever the disc has ground, so
    /// there are some spots on that in every place.
    pub fn stands(&self, g: Grid) -> Vec<[f32; 3]> {
        let Some(cell) = self.cells.get(&g) else { return vec![] };
        cell.floors.iter().copied().chain(self.spots(g, 4).into_iter().map(|s| s.0)).collect()
    }

    /// On the ground of each place on a piece of the ground that the disc has: a spot at each of its `parts`, from its low border on; and whether the walking
    /// maps have a floor in that place.
    pub fn spots(&self, g: Grid, parts: u8) -> Vec<([f32; 3], bool)> {
        let Some(cell) = self.cells.get(&g) else { return vec![] };
        let place = |x: f32, y: f32| [x, y].map(|v| (v / PLACE).floor() as i32);
        let walked: BTreeSet<[i32; 2]> = cell.floors.iter().map(|f| place(f[0], f[1])).collect();
        let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
        let steps = |to: f32, by: f32| (0..(to / by) as i32).map(move |i| i as f32 * by);
        steps(CELL, PIECE).flat_map(|y| steps(CELL, PIECE).map(move |x| [low[0] + x, low[1] + y])).filter(|p| self.reached(*p, p.map(|v| v + PIECE)))
            .flat_map(|p| steps(PIECE, PLACE).flat_map(move |y| steps(PIECE, PLACE).map(move |x| [p[0] + x, p[1] + y])))
            .flat_map(|p| (0..parts).flat_map(move |y| (0..parts).map(move |x| [p[0] + f32::from(x) * PLACE / f32::from(parts), p[1] + f32::from(y) * PLACE / f32::from(parts)])))
            .filter_map(|p| Some(([p[0], p[1], self.ground(p[0], p[1])?], walked.contains(&place(p[0], p[1]))))).collect()
    }

    /// Everything placed in the cells from `low` to `high`, both included. What belongs to the
    /// whole worldspace is counted in the cell it stands in.
    pub fn read(places: &Places, name: &str, low: Grid, high: Grid) -> Result<World, Box<dyn Error>> {
        World::read_without(places, name, low, high, &BTreeSet::new())
    }

    /// The same without some of what is placed, because it has a model of its own.
    pub fn read_without(places: &Places, name: &str, low: Grid, high: Grid, without: &BTreeSet<u32>) -> Result<World, Box<dyn Error>> {
        let w = places.world(name).ok_or_else(|| format!("no worldspace {name}"))?;
        let inside = |g: Grid| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1);
        let squares: Vec<(Grid, u32)> = w.squares.iter().filter(|(g, _)| inside(**g)).map(|(g, c)| (*g, *c)).collect();
        let ours: BTreeSet<u32> = squares.iter().map(|(_, c)| *c).chain(w.always).collect();
        let mut placed: Vec<_> = ours.par_iter().flat_map_iter(|c| places.placed(*c)).filter(|p| !p.off && !p.imposter && !without.contains(&p.id)).collect();
        placed.sort_unstable_by_key(|p| p.id);
        placed.dedup_by_key(|p| p.id);
        let bases: BTreeSet<u32> = placed.iter().filter(|p| &p.kind == b"REFR" && p.drawn).filter_map(|p| p.base).collect();
        let bases: BTreeMap<u32, gamedata::Thing> = bases.into_par_iter().filter_map(|b| Some((b, places.thing(b)?))).collect();
        let look = |p: &Placed| Some((p.base.and_then(|b| bases.get(&b))?.model.clone()?, p.lit.map(|l| l.map(f32::to_bits))));
        let looks: Vec<_> = placed.iter().filter(|p| &p.kind == b"REFR" && p.drawn).filter_map(look).collect::<BTreeSet<_>>().into_iter().collect();
        let trees = bases.iter().filter_map(|(id, b)| Some((b.model.clone().filter(|m| m.ends_with(".spt"))?, places.billboard(*id)?))).collect();

        let mut cells: BTreeMap<Grid, Cell> = squares.par_iter().map(|(g, c)| (*g, Cell { id: *c, land: places.land(*c), ..Default::default() })).collect::<Vec<_>>().into_iter().collect();
        for p in &placed {
            let g = grid_of(p.at.translation[0], p.at.translation[1]);
            if !inside(g) {
                continue;
            }
            let cell = cells.entry(g).or_default();
            if &p.kind != b"REFR" {
                cell.actors += usize::from(matches!(&p.kind, b"ACHR" | b"ACRE"));
                continue;
            }
            if let Some(wall) = places.unseen_wall(p) {
                cell.walls.extend(wall.into_iter().map(|t| t.map(|c| p.at.place(c))));
            }
            if p.leads {
                cell.doors.push(Door { id: p.id, at: p.at.translation, item: None });
            }
            let Some(thing) = p.base.filter(|_| p.drawn).and_then(|b| bases.get(&b)) else { continue };
            cell.lamps += usize::from(&thing.kind == b"LIGH");
            if let Some(model) = look(p).and_then(|l| looks.binary_search(&l).ok()) {
                if let Some(d) = cell.doors.last_mut().filter(|_| p.leads) {
                    d.item = Some(cell.items.len());
                }
                cell.items.push(Item { id: p.id, model, at: p.at, kind: thing.kind });
            }
        }
        for [a, b, c] in places.walkable(&ours) {
            let p: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.0);
            if let Some(cell) = cells.get_mut(&grid_of(p[0], p[1])) {
                cell.floors.push(p);
                cell.floors.extend([a, b, c].map(|q| std::array::from_fn::<f32, 3, _>(|i| (p[i] + q[i]) / 2.0)));
            }
        }
        let used: BTreeSet<Option<u32>> = cells.values().filter_map(|c| c.land.as_ref()).flat_map(|l| l.layers.iter().map(|l| l.texture)).chain([None]).collect();
        let grounds = used.into_iter().map(|t| (t, places.ground_picture(t))).collect();
        let (models, lit) = looks.into_iter().map(|(path, lit)| (path, lit.map(|l| l.map(f32::from_bits)))).unzip();
        Ok(World { name: w.name, cells, models, lit, trees, grounds })
    }
}

pub fn grid_of(x: f32, y: f32) -> Grid {
    ((x / CELL).floor() as i32, (y / CELL).floor() as i32)
}
