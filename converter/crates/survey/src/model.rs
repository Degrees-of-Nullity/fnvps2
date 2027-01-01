//! What one mesh file costs: visible triangles and diffuse textures.

use gamedata::Model;
use std::collections::BTreeSet;

#[derive(Debug, Default, Clone)]
pub struct ModelCost {
    /// With those that only join strips.
    pub triangles: u64,
    pub textures: BTreeSet<String>,
}

impl ModelCost {
    pub fn new(m: &Model) -> ModelCost {
        ModelCost {
            triangles: m.shapes.iter().map(|s| s.counted as u64).sum(),
            textures: m.shapes.iter().filter_map(|s| s.material.texture.clone()).collect(),
        }
    }
}
