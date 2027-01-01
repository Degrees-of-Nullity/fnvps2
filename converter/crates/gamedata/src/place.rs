//! What stands where: cells, what is placed in them, doors and lamps.

use crate::solid::{self, Triangle};
use crate::{Game, Transform};
use fnv_esm::LoadOrder;
use fnv_world::fields::{formid_of, global, vec3, winner, Fields};
use fnv_world::lighting::{cell_lighting, light_data, light_flags, placed_light_radius, ref_xrds};
use fnv_world::placed::base_object;
use fnv_world::transform::ref_rotation;
use fnv_world::WorldIndex;
use rayon::prelude::*;
use std::collections::HashMap;
use std::error::Error;
use std::sync::Mutex;

/// Where everything is. Takes about a second to make.
pub struct Places<'a> {
    pub game: &'a Game,
    pub(crate) order: LoadOrder<'a>,
    pub(crate) index: WorldIndex,
    /// What gives how much light, of what was asked for.
    pub(crate) given: Mutex<HashMap<u32, Option<[f32; 3]>>>,
}

#[derive(Debug, Clone)]
pub struct Cell {
    pub id: u32,
    pub editor_name: Option<String>,
    /// As the player sees it.
    pub name: Option<String>,
    pub interior: bool,
    /// Editor name of its worldspace, and its square there.
    pub world: Option<String>,
    pub grid: Option<(i32, i32)>,
}

/// Something placed in a cell.
#[derive(Debug, Clone)]
pub struct Placed {
    pub id: u32,
    /// The type of its record: `REFR` for things, `ACHR` for people, `ACRE` for creatures; shots and the like have others.
    pub kind: [u8; 4],
    /// What it is one of.
    pub base: Option<u32>,
    pub at: Transform,
    /// Not there until something turns it on.
    pub off: bool,
    /// A door that leads to another cell.
    pub leads: bool,
    /// Drawn as its base is; otherwise it only marks a space.
    pub drawn: bool,
    /// Drawn from far away in some regions, not with its cell.
    pub imposter: bool,
    /// What it has its own light from, if from elsewhere, gives this much at [`crate::HOUR`]: another lamp, or the sun of a region, whose
    /// weather may be one that shines only at night.
    pub lit: Option<[f32; 3]>,
}

/// What placed things are one of.
#[derive(Debug, Clone)]
pub struct Thing {
    /// The type of its record: `STAT`, `DOOR`, `LIGH` and so on.
    pub kind: [u8; 4],
    /// How it looks lying in the world. A tree's ends in `.spt` and is no mesh. `None` when there is nothing to see,
    /// or only a mark for the editor.
    pub model: Option<String>,
}

/// Where a door leads.
#[derive(Debug, Clone, Copy)]
pub struct Way {
    /// The door on the other side.
    pub door: u32,
    /// Where one's feet arrive there, and how one is turned: angles about x, y and z, clockwise.
    pub feet: [f32; 3],
    pub turn: [f32; 3],
}

#[derive(Debug, Clone, Copy)]
pub struct Lamp {
    pub radius: f32,
    pub color: [f32; 3],
}

/// The light of a whole cell, colours as stored.
#[derive(Debug, Clone, Copy, Default)]
pub struct CellLight {
    pub ambient: [u8; 3],
    pub directional: [u8; 3],
    pub directional_fade: f32,
    /// The way it shines, in degrees: about z, and up from the horizon.
    pub azimuth: i32,
    pub pitch: i32,
    pub fog: [u8; 3],
}

/// What the game's invisible walls are made from: a marker without a model, whose size and kind stand on the placed
/// reference (XPRM, half sizes; NVForever's physics.md, 4.1). There are 3,438 in the base game.
const UNSEEN_WALL: u32 = 0x21;

impl Game {
    pub fn places(&self) -> Result<Places<'_>, Box<dyn Error>> {
        let order = LoadOrder::new(&self.plugins)?;
        let index = WorldIndex::build(&order, &self.records);
        Ok(Places { game: self, order, index, given: Mutex::default() })
    }
}

impl Places<'_> {
    pub(crate) fn fields(&self, id: u32) -> Option<(usize, Fields<'_>)> {
        let (plugin, record) = winner(&self.order, id)?;
        Some((plugin, Fields::new(record, plugin, &self.game.records).ok()?))
    }

    /// All cells in the order of their numbers.
    pub fn cells(&self) -> Vec<Cell> {
        let mut ids: Vec<u32> = self.index.cells.keys().copied().collect();
        ids.sort_unstable();
        ids.into_iter().filter_map(|id| self.cell(id)).collect()
    }

    pub fn cell(&self, id: u32) -> Option<Cell> {
        let c = self.index.cells.get(&id)?;
        let world = c.world.and_then(|w| self.index.worldspaces.get(&w)).and_then(|w| w.edid.clone());
        Some(Cell { id, editor_name: c.edid.clone(), name: c.name.clone(), interior: c.is_interior(), world, grid: c.grid })
    }

    /// By editor name or hexadecimal number.
    pub fn cell_named(&self, name: &str) -> Option<Cell> {
        let by_id = || u32::from_str_radix(name.trim_start_matches("0x"), 16).ok();
        self.cell(self.index.cell_by_name(name).map(|c| c.form_id).or_else(by_id)?)
    }

    /// The cell that something placed stands in.
    pub fn cell_of(&self, placed: u32) -> Option<Cell> {
        self.cell(self.index.refs.get(&placed)?.cell)
    }

    /// Everything in a cell, in the order of the game's files, without what was deleted.
    pub fn placed(&self, cell: u32) -> Vec<Placed> {
        let ids = self.index.cells.get(&cell).map_or(&[][..], |c| &c.refs);
        ids.par_iter()
            .filter_map(|&id| self.index.placement(&self.order, &self.game.records, id))
            .filter(|p| !p.deleted())
            .map(|p| Placed {
                id: p.form_id,
                kind: p.sig,
                base: p.base,
                at: Transform { translation: p.position, rotation: ref_rotation(p.rotation), scale: p.scale },
                off: p.initially_disabled(),
                leads: p.teleport,
                drawn: p.draws_base_model(),
                imposter: p.imposter,
                lit: p.emittance.and_then(|from| self.given(from)),
            })
            .collect()
    }

    /// What stands on these squares of land and belongs to none of them, as the game always needs it.
    pub fn always(&self, cells: &[u32]) -> Vec<Placed> {
        const SQUARE: f32 = 4096.0;
        let mut out = vec![];
        for w in self.index.worldspaces.values() {
            let Some(always) = w.persistent_cell.filter(|c| !cells.contains(c) && w.grid.values().any(|s| cells.contains(s))) else { continue };
            let square = |p: &Placed| w.grid.get(&((p.at.translation[0] / SQUARE).floor() as i32, (p.at.translation[1] / SQUARE).floor() as i32));
            out.extend(self.placed(always).into_iter().filter(|p| square(p).is_some_and(|c| cells.contains(c))));
        }
        out
    }

    /// The doors of a cell that lead to others. Quicker than [`Self::placed`].
    pub fn ways(&self, cell: u32) -> Vec<Way> {
        self.index.cells.get(&cell).map_or(vec![], |c| c.refs.iter().filter_map(|&r| self.way(r)).collect())
    }

    /// Where something stands and how it is turned, unless it only marks a space.
    pub(crate) fn drawn(&self, placed: u32) -> Option<Transform> {
        let p = self.index.placement(&self.order, &self.game.records, placed).filter(|p| p.draws_base_model())?;
        Some(Transform { translation: p.position, rotation: ref_rotation(p.rotation), scale: p.scale })
    }

    pub fn way(&self, door: u32) -> Option<Way> {
        let (plugin, f) = self.fields(door)?;
        let v = f.get(b"XTEL")?;
        let at = v.get("pos_rot")?;
        Some(Way { door: global(&self.order, plugin, formid_of(v.get("door")?)?)?, feet: vec3(at.get("position")?)?, turn: vec3(at.get("rotation_radians")?)? })
    }

    pub fn thing(&self, base: u32) -> Option<Thing> {
        let b = base_object(&self.order, &self.game.records, base)?;
        let model = b.world_model_path().or_else(|| b.model_path()).filter(|m| !m.is_empty() && !m.starts_with("meshes\\marker"));
        Some(Thing { kind: b.sig, model })
    }

    /// How many rounds a weapon holds.
    pub(crate) fn rounds(&self, weapon: u32) -> u16 {
        let last = self.order.index.get(&weapon).and_then(|d| d.last());
        let subs = last.and_then(|d| self.order.records[d.plugin as usize][d.ordinal as usize].subrecords().ok()).unwrap_or_default();
        // Worth, condition, weight and damage come first: 14 bytes.
        subs.iter().find(|s| &s.sig == b"DATA").and_then(|s| s.data.get(14)).map_or(0, |r| (*r).into())
    }

    /// The lamp that something placed is, unless it is off, dark at this hour, or takes light away.
    pub fn lamp(&self, p: &Placed) -> Option<Lamp> {
        let base = p.base?;
        let l = light_data(&self.order, &self.game.records, base).filter(|l| l.flags & (light_flags::NEGATIVE | light_flags::OFF_BY_DEFAULT) == 0)?;
        let mut color = l.color.map(|c| f32::from(c) / 255.0);
        if l.color == [0; 3] {
            // Some records leave the colour to the light in their model.
            color = self.game.model(&base_object(&self.order, &self.game.records, base)?.model_path()?).ok()?.lamp?;
        }
        let given = p.lit.unwrap_or([1.0; 3]);
        let color = std::array::from_fn(|i| color[i] * l.fade * given[i]);
        (color != [0.0; 3]).then(|| Lamp { radius: placed_light_radius(l.radius, ref_xrds(&self.order, &self.game.records, p.id)), color })
    }

    pub fn light(&self, cell: u32) -> CellLight {
        let Some(l) = cell_lighting(&self.order, &self.game.records, cell) else { return CellLight::default() };
        CellLight { ambient: l.ambient, directional: l.directional, directional_fade: l.directional_fade, azimuth: l.directional_rotation_xy, pitch: l.directional_rotation_z, fog: l.fog_color }
    }

    /// If this is one of the game's invisible walls: its triangles in its own frame, none when its record does not say
    /// how large it is.
    pub fn unseen_wall(&self, p: &Placed) -> Option<Vec<Triangle>> {
        let shape = || {
            let v = self.fields(p.id)?.1.get(b"XPRM")?;
            let round = v.get("type").is_some_and(|t| t.as_str() == Some("Sphere") || t.as_u64() == Some(2));
            Some(solid::unseen(vec3(v.get("bounds")?)?, round))
        };
        (p.base == Some(UNSEEN_WALL)).then(|| shape().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_placed_turns_clockwise_about_z() {
        let at = Transform { translation: [5.0, 0.0, 0.0], rotation: ref_rotation([0.0, 0.0, std::f32::consts::FRAC_PI_2]), scale: 2.0 };
        let p = at.place([0.0, 1.0, 0.0]);
        assert!((p[0] - 7.0).abs() < 1e-5 && p[1].abs() < 1e-5, "{p:?}");
    }
}
