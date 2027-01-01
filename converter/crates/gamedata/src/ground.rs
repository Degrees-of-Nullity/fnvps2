//! Outdoors: worldspaces, their landscape, where one can walk, and trees seen from afar.

use crate::{Places, Triangle};
use fnv_world::land::{land_texture, load_land, LandParts, DEFAULT_DIFFUSE};
use fnv_world::placed::tree_billboard;
use std::collections::{BTreeMap, BTreeSet};

/// Points along a side of a cell's landscape, and units between them.
pub const SIDE: usize = 33;
pub const DISTANCE: f32 = 128.0;
/// Fails to compile when NVForever counts differently.
const _: () = assert!(SIDE == fnv_world::land::SIDE && DISTANCE == fnv_world::land::SPACING);

#[derive(Debug, Clone)]
pub struct World {
    pub name: String,
    /// The cell of every square.
    pub squares: BTreeMap<(i32, i32), u32>,
    /// The cell of what is always there, wherever it stands.
    pub always: Option<u32>,
}

/// The ground of a cell: `SIDE` x `SIDE` points, from west to east and row by row from south to north.
#[derive(Debug, Clone, Default)]
pub struct Land {
    pub heights: Option<Vec<f32>>,
    pub normals: Option<Vec<[i8; 3]>>,
    pub colors: Option<Vec<[u8; 3]>>,
    pub layers: Vec<Layer>,
}

/// One texture on a quarter of a cell.
#[derive(Debug, Clone)]
pub struct Layer {
    /// South-west, south-east, north-west, north-east.
    pub quadrant: u8,
    /// `None` is the default one.
    pub texture: Option<u32>,
    /// Those with higher numbers lie over the others.
    pub layer: i16,
    /// Covers the whole quarter.
    pub base: bool,
    /// Points of the quarter's 17 x 17, and how much of what lies below it hides there.
    pub alpha: Vec<(u16, f32)>,
}

impl Land {
    /// At a place in the cell, counted from its south-west corner.
    pub fn height(&self, x: f32, y: f32) -> Option<f32> {
        Some(fnv_world::grass::height_at(self.heights.as_ref()?, x, y))
    }
}

impl Places<'_> {
    pub fn worlds(&self) -> Vec<World> {
        self.index.worldspaces.values().map(world).collect()
    }

    /// By editor name.
    pub fn world(&self, name: &str) -> Option<World> {
        self.index.world_by_name(name).map(world)
    }

    pub fn land(&self, cell: u32) -> Option<Land> {
        let l = load_land(&self.order, &self.game.records, self.index.cells.get(&cell)?.land?, LandParts::ALL)?;
        let layers = l.layers.into_iter().map(|l| Layer { quadrant: l.quadrant, texture: l.texture, layer: l.layer, base: l.base, alpha: l.alpha }).collect();
        Some(Land { heights: l.heights, normals: l.normals, colors: l.colors, layers })
    }

    /// The picture of a landscape texture.
    pub fn ground_picture(&self, texture: Option<u32>) -> String {
        let own = texture.and_then(|t| land_texture(&self.order, &self.game.records, t)).and_then(|t| t.diffuse);
        fnv_vfs::texture_path(own.as_deref().unwrap_or(DEFAULT_DIFFUSE))
    }

    /// Width, height and picture of what stands for a tree from afar.
    pub fn billboard(&self, tree: u32) -> Option<([f32; 2], String)> {
        tree_billboard(&self.order, &self.game.records, tree)
    }

    /// The triangles that the game's own people may walk on in these cells.
    pub fn walkable(&self, cells: &BTreeSet<u32>) -> Vec<Triangle> {
        let all = fnv_nav::load::NavRecords::read(&self.order).navmeshes;
        let ours = all.values().filter(|m| m.cell.is_some_and(|c| cells.contains(&c)));
        ours.flat_map(|m| {
            let corner = |i: u16| m.vertices.get(usize::from(i)).copied();
            m.triangles.iter().filter_map(move |t| Some([corner(t.v[0])?, corner(t.v[1])?, corner(t.v[2])?]))
        })
        .collect()
    }
}

fn world(w: &fnv_world::index::Worldspace) -> World {
    World { name: w.edid.clone().unwrap_or_default(), squares: w.grid.iter().map(|(g, c)| (*g, *c)).collect(), always: w.persistent_cell }
}
