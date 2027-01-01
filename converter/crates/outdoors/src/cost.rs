//! What one model costs at several levels of detail.

use crate::game::World;
use convert::{model, texture};
use gamedata::Game;
use rayon::prelude::*;
use room::{Mesh, Point};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Errors, in units, at which every model is reduced. The first leaves it whole.
pub const ERRORS: [f32; 11] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0];
/// From this level on a model may also be reduced as a whole, without regard for its pieces and the
/// edges of its pictures, when that leaves less.
const COARSE: usize = 4;

#[derive(Debug, Clone, Default)]
pub struct Cost {
    /// Triangles at each of `ERRORS`.
    pub triangles: [u32; ERRORS.len()],
    /// Points, shared where position, normal and picture agree.
    pub points: [u32; ERRORS.len()],
    /// Triangles when the model may be reduced as a whole.
    pub coarse: [u32; ERRORS.len()],
    /// Half the sides of its bounds.
    pub half: [f32; 3],
    /// Trees, bushes and the like, which a picture on a card stands for sooner than for a wall.
    pub plant: bool,
    /// Triangles of the game's own `_lod.nif` beside the model.
    pub own_lod: Option<u32>,
    pub collision: u32,
    /// Collision triangles that remain at an error of 8 units.
    pub solid: u32,
    /// Of the smallest ball around the middle of its bounds, and that middle.
    pub radius: f32,
    pub middle: [f32; 3],
    pub textures: BTreeSet<String>,
}

/// Parts of the paths of plants.
const PLANTS: [&str; 10] = ["\\trees\\", "\\plants\\", "bush", "yucca", "cactus", "plant0", "shrub", "grass", "agave", "maize"];

pub fn is_plant(path: &str) -> bool {
    PLANTS.iter().any(|w| path.contains(w))
}

pub struct Costs {
    /// As `World::models`; `None` for a file that cannot be read or shows nothing.
    pub models: Vec<Option<Cost>>,
    /// Width and height of every picture used.
    pub sizes: HashMap<String, (u32, u32)>,
    pub failed: usize,
}

pub fn measure(game: &Game, world: &World) -> Costs {
    let read = |p: &str| game.model(p).ok().map(|m| model::read(&m));
    let models: Vec<Option<Cost>> = world
        .models
        .par_iter()
        .map(|p| {
            if let Some((size, picture)) = world.trees.get(p) {
                // Two crossed cards, which is how it would be drawn.
                let radius = size[0].hypot(size[1]) / 2.0;
                return Some(Cost { triangles: [4; ERRORS.len()], coarse: [4; ERRORS.len()], points: [8; ERRORS.len()], half: [size[0] / 2.0, size[0] / 2.0, size[1] / 2.0], plant: true, radius, middle: [0.0, 0.0, size[1] / 2.0], textures: [picture.clone()].into(), ..Default::default() });
            }
            let mut c = cost(&read(p)?);
            c.plant = is_plant(p);
            c.own_lod = p.strip_suffix(".nif").and_then(|s| read(&format!("{s}_lod.nif"))).map(|m| m.parts.iter().map(|p| p.triangles.len() as u32).sum());
            Some(c)
        })
        .collect();
    let failed = models.iter().filter(|m| m.is_none()).count();
    let pictures: BTreeSet<&String> = models.iter().flatten().flat_map(|m| &m.textures).chain(world.grounds.values()).collect();
    let sizes = pictures
        .into_par_iter()
        .filter_map(|p| Some((p.clone(), game.picture_size(texture::file(p))?)))
        .collect();
    Costs { models, sizes, failed }
}

/// The parts of a model, one mesh a texture, unlit and with their normals.
pub fn meshes(m: &model::Model) -> Vec<(String, Mesh)> {
    let mut by_texture: BTreeMap<&str, Mesh> = BTreeMap::new();
    for p in &m.parts {
        let mesh = by_texture.entry(&p.texture).or_default();
        let first = mesh.points.len() as u32;
        mesh.points.extend((0..p.positions.len()).map(|i| Point { position: p.positions[i], normal: p.normals[i], uv: p.uvs[i], color: p.colors[i] }));
        mesh.triangles.extend(p.triangles.iter().map(|t| t.map(|i| i + first)));
    }
    by_texture.into_iter().map(|(t, m)| (t.to_string(), m)).collect()
}

fn cost(m: &model::Model) -> Cost {
    let mut c = Cost { collision: m.collision.len() as u32, textures: m.parts.iter().map(|p| p.texture.clone()).collect(), ..Default::default() };
    let pieces: Vec<Mesh> = meshes(m).iter().flat_map(|(_, m)| m.weld().pieces()).collect();
    for (i, &e) in ERRORS.iter().enumerate() {
        for p in &pieces {
            let r = if e == 0.0 { p.clone() } else { p.simplify_piece(e, &[]) };
            c.triangles[i] += r.triangles.len() as u32;
            let mut used: Vec<u32> = r.triangles.concat();
            used.sort_unstable();
            used.dedup();
            c.points[i] += used.len() as u32;
        }
        c.coarse[i] = c.triangles[i];
        if i >= COARSE {
            let whole: u32 = meshes(m).iter().map(|(_, m)| sloppy(m, e)).sum();
            c.coarse[i] = whole.min(c.triangles[i]);
        }
    }
    let points: Vec<Point> = m.collision.iter().flatten().map(|p| Point { position: *p, normal: [0.0; 3], uv: [0.0; 2], color: [0.0; 3] }).collect();
    let triangles = (0..points.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
    c.solid = Mesh { texture: 0, points, triangles }.weld().pieces().iter().map(|p| p.simplify_piece(8.0, &[]).triangles.len() as u32).sum();
    let all = || m.parts.iter().flat_map(|p| &p.positions);
    if all().next().is_some() {
        let bound = |i: usize, f: fn(f32, f32) -> f32| all().map(|p| p[i]).reduce(f).unwrap_or(0.0);
        let (low, high): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| bound(i, f32::min)), std::array::from_fn(|i| bound(i, f32::max)));
        c.middle = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
        c.half = std::array::from_fn(|i| (high[i] - low[i]) / 2.0);
        c.radius = (0..3).map(|i| (high[i] - low[i]).powi(2)).sum::<f32>().sqrt() / 2.0;
    }
    c
}

fn sloppy(m: &Mesh, error: f32) -> u32 {
    let floats: Vec<[f32; 3]> = m.points.iter().map(|p| p.position).collect();
    let Ok(adapter) = meshopt::VertexDataAdapter::new(meshopt::typed_to_bytes(&floats), 12, 0) else { return 0 };
    let size = (0..3).map(|i| floats.iter().map(|p| p[i]).fold(f32::MIN, f32::max) - floats.iter().map(|p| p[i]).fold(f32::MAX, f32::min)).fold(1e-3, f32::max);
    // This one takes its error as a share of the mesh's size.
    meshopt::simplify_sloppy(m.triangles.as_flattened(), &adapter, 0, error / size, None).len() as u32 / 3
}

/// Bytes of a texture with one byte a texel and its palette, no side longer than `side`.
pub fn texture_bytes((w, h): (u32, u32), side: u32) -> u64 {
    let down = (w.max(h).max(1)).div_ceil(side).next_power_of_two();
    u64::from((w / down).max(8) * (h / down).max(8)) + 1024
}
