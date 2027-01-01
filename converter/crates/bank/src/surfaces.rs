//! What the floors and walls of a place are made of: for steps, and for what is hit.

use crate::Place;
use gamedata::{floor_name, material, Places, Sounds, Triangle};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Deref;
use std::sync::LazyLock;

/// What can be told apart: how it sounds under feet, and the material of what is hit. At most 16. The first is bare ground.
pub struct Surfaces(LazyLock<Vec<(&'static str, u8)>>);
pub static SURFACES: Surfaces = Surfaces(LazyLock::new(|| {
    let mut all = vec![];
    for code in std::iter::once(None).chain((0..32).map(Some)) {
        let one = (floor_name(code), material(code));
        if !all.contains(&one) {
            all.push(one);
        }
    }
    assert!(all.len() <= 16, "more surfaces than the file can tell apart");
    all
}));
impl Deref for Surfaces {
    type Target = [(&'static str, u8)];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The number of a surface, by the code in the game's files.
#[must_use]
pub fn surface(code: Option<u32>) -> u8 {
    let one = (floor_name(code), material(code));
    SURFACES.iter().position(|s| *s == one).expect("every code has one") as u8
}

pub(crate) fn area(t: &Triangle) -> f32 {
    let n = normal(t);
    n.iter().map(|v| v * v).sum::<f32>().sqrt() / 2.0
}
fn normal([a, b, c]: &Triangle) -> [f32; 3] {
    let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

/// Units along an edge of a cube, indoors and outdoors, and along a square of open ground.
const CUBE: [f32; 2] = [64.0, 128.0];
const SQUARE: f32 = 128.0;
/// Cubes along x, y and z.
const MOST: [f32; 3] = [1024.0, 1024.0, 128.0];

/// Cubes of space with floors or walls in them, and squares of open ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    origin: [f32; 3],
    cube: f32,
    /// What walls are, and indoors floors too, where no cube says anything.
    usual: u8,
    /// Sorted: x << 22 | y << 12 | z << 5 | floor << 4 | surface.
    cubes: Vec<u32>,
    ground: Option<Ground>,
}
#[derive(Debug, Clone, PartialEq)]
struct Ground {
    origin: [f32; 2],
    wide: usize,
    squares: Vec<u8>,
}

impl Map {
    /// `without`: what can move and is asked by itself.
    pub fn of(sounds: &Sounds, there: &Places, place: &Place, without: &BTreeSet<u32>) -> Result<Map, String> {
        let mut models: HashMap<String, Vec<(Triangle, Option<u32>)>> = HashMap::new();
        let mut all = vec![];
        for cell in &place.cells {
            for p in there.placed(*cell).iter().filter(|p| p.drawn && !p.imposter && !without.contains(&p.id)) {
                let Some(model) = p.base.and_then(|b| there.thing(b)).filter(|t| matches!(&t.kind, b"STAT" | b"SCOL" | b"MSTT" | b"ACTI" | b"DOOR" | b"CONT" | b"FURN" | b"TREE")).and_then(|t| t.model) else { continue };
                let made = models.entry(model).or_insert_with_key(|m| there.game.model(m).map_or(vec![], |m| m.made_of()));
                all.extend(made.iter().map(|(t, code)| (t.map(|c| p.at.place(c)), surface(*code))));
            }
        }
        let ground = place.outdoors.then(|| Ground::of(sounds, there, &place.cells)).flatten();
        Map::build(&all, ground)
    }

    fn build(all: &[(Triangle, u8)], ground: Option<Ground>) -> Result<Map, String> {
        let cube = CUBE[usize::from(ground.is_some())];
        let corners = || all.iter().flat_map(|t| t.0);
        let low: [f32; 3] = std::array::from_fn(|i| corners().map(|c| c[i]).fold(f32::MAX, f32::min));
        let origin = if all.is_empty() { [0.0; 3] } else { low.map(|v| (v / cube).floor() * cube) };
        // How much of each surface is in a cube, floors apart from walls.
        let mut parts: BTreeMap<u32, [u32; 16]> = BTreeMap::new();
        let mut usual = [0.0f32; 16];
        for (t, s) in all {
            usual[usize::from(*s)] += area(t);
            let n = normal(t);
            let floor = n[2] > 0.6 * n.iter().map(|v| v * v).sum::<f32>().sqrt();
            // Points on it, not further apart than half a cube.
            let long = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
            let steps = (long(t[0], t[1]).max(long(t[1], t[2])).max(long(t[2], t[0])) / (cube / 2.0)).ceil().clamp(1.0, 2000.0) as usize;
            let mut last = None;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                    let at: [f32; 3] = std::array::from_fn(|k| (t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v - origin[k]) / cube);
                    if (0..3).any(|k| at[k] < 0.0 || at[k] >= MOST[k]) {
                        continue; // so far off that nobody gets there
                    }
                    let key = (at[0] as u32) << 17 | (at[1] as u32) << 7 | at[2] as u32;
                    if last != Some(key) {
                        parts.entry(key << 1 | u32::from(floor)).or_default()[usize::from(*s)] += 1;
                        last = Some(key);
                    }
                }
            }
        }
        let usual = (0..16).max_by(|a, b| usual[*a].total_cmp(&usual[*b])).unwrap_or(0) as u32;
        let most = |p: &[u32; 16]| (0..16).rev().max_by_key(|i| p[*i]).unwrap_or(0) as u32;
        // Outdoors a floor that is not told would be the open ground.
        let told = |c: &u32| c & 15 != usual || (ground.is_some() && c & 16 != 0);
        let cubes = parts.iter().map(|(k, p)| k << 4 | most(p)).filter(told).collect();
        Ok(Map { origin, cube, usual: usual as u8, cubes, ground })
    }

    /// 48 bytes, the cubes, the squares; a multiple of 16.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let none = Ground { origin: [0.0; 2], wide: 0, squares: vec![] };
        let g = self.ground.as_ref().unwrap_or(&none);
        let high = g.squares.len().checked_div(g.wide).unwrap_or(0);
        let mut out: Vec<u8> = self.origin.iter().chain(&g.origin).flat_map(|v| v.to_le_bytes()).collect();
        for v in [self.cubes.len() as u32, g.wide as u32, high as u32, u32::from(self.usual), self.cube.to_bits(), 0, 0].iter().chain(&self.cubes) {
            out.extend(v.to_le_bytes());
        }
        out.extend(g.squares.chunks(2).map(|c| c[0] | c.get(1).unwrap_or(&0) << 4));
        out.resize(out.len().next_multiple_of(16), 0);
        out
    }
}

impl Ground {
    /// Each square is what covers its middle.
    fn of(sounds: &Sounds, there: &Places, cells: &[u32]) -> Option<Ground> {
        const PER_CELL: usize = gamedata::SIDE - 1;
        let grid: Vec<(u32, (i32, i32))> = cells.iter().filter_map(|c| Some((*c, there.cell(*c)?.grid?))).collect();
        let low = (grid.iter().map(|g| g.1 .0).min()?, grid.iter().map(|g| g.1 .1).min()?);
        let (wide, high) = (PER_CELL * (grid.iter().map(|g| g.1 .0).max()? - low.0 + 1) as usize, PER_CELL * (grid.iter().map(|g| g.1 .1).max()? - low.1 + 1) as usize);
        let mut squares = vec![0; wide * high];
        let mut known: HashMap<u32, u8> = HashMap::new();
        for (cell, (x, y)) in grid {
            let Some(land) = there.land(cell) else { continue };
            // The quarters' 17 x 17 points; over what lies below goes what covers at least half of it.
            let mut quarters = [[0u8; 17 * 17]; 4];
            let mut layers: Vec<_> = land.layers.iter().collect();
            layers.sort_by_key(|l| (!l.base, l.layer));
            for l in layers {
                let s = l.texture.map_or(0, |t| *known.entry(t).or_insert_with(|| surface(sounds.ground(t))));
                let q = &mut quarters[usize::from(l.quadrant & 3)];
                if l.base {
                    q.fill(s);
                } else {
                    l.alpha.iter().filter(|a| a.1 >= 0.5).for_each(|a| if let Some(p) = q.get_mut(usize::from(a.0)) { *p = s });
                }
            }
            for j in 0..PER_CELL {
                for i in 0..PER_CELL {
                    let to = ((y - low.1) as usize * PER_CELL + j) * wide + (x - low.0) as usize * PER_CELL + i;
                    squares[to] = quarters[j / 16 * 2 + i / 16][j % 16 * 17 + i % 16];
                }
            }
        }
        let origin = [low.0 as f32, low.1 as f32].map(|v| v * PER_CELL as f32 * SQUARE);
        Some(Ground { origin, wide, squares })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_a_surface() {
        assert_eq!(surface(None), 0);
        assert_eq!(SURFACES[usize::from(surface(Some(9)))].0, "Wood");
        assert_eq!(surface(Some(9)), surface(Some(73)), "stairs of wood");
        assert!((0..256).all(|c| usize::from(surface(Some(c))) < SURFACES.len()));
    }

    #[test]
    fn a_floor_and_a_wall_of_two_kinds() {
        let floor = [[0.0, 0.0, 10.0], [600.0, 0.0, 10.0], [0.0, 600.0, 10.0]];
        let wall = [[0.0, 0.0, 10.0], [200.0, 0.0, 10.0], [0.0, 0.0, 200.0]];
        let m = Map::build(&[(floor, 3), (wall, 5)], None).unwrap();
        assert_eq!((m.usual, m.origin), (3, [0.0; 3]));
        assert!(!m.cubes.is_empty() && m.cubes.iter().all(|c| c & 31 == 5), "only walls differ from the usual");
        assert!(m.cubes.is_sorted());
        let open = Ground { origin: [0.0; 2], wide: 2, squares: vec![1, 2, 3] };
        let m = Map::build(&[(floor, 3), (wall, 3)], Some(Ground { squares: vec![1, 2, 3, 4], ..open })).unwrap();
        assert_eq!((m.usual, m.cube), (3, 128.0));
        assert!(m.cubes.contains(&(1 << 4 | 3)), "outdoors every floor is told");
        assert!(m.cubes.iter().all(|c| c & 16 != 0));
        let b = m.bytes();
        assert_eq!(b.len() % 16, 0);
        assert_eq!(b[48 + 4 * m.cubes.len()..][..2], [0x21, 0x43]);
    }
}
