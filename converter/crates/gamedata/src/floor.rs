//! The walking maps (NAVM): where the game's own people may walk, as its authors drew it.

use crate::Places;
use fnv_nav::record::{link_kind, tri_flags, NavMeshRecord};
use std::collections::{BTreeMap, BTreeSet};

/// The floor of some cells, all their maps in one. In the coordinates of the room or of the world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Floor {
    pub points: Vec<[f32; 3]>,
    pub triangles: Vec<Tile>,
    /// A door, and the triangle in front of it. Only doors that lead to another cell have one.
    pub doors: Vec<(u32, u32)>,
    /// Edges over which one can only jump down: triangle, edge, and the triangle below.
    pub drops: Vec<(u32, u8, u32)>,
}

/// Its corners are anticlockwise seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub corners: [u32; 3],
    /// The triangle behind the edges from corner 0 to 1, 1 to 2, 2 to 0. One of another map has corners of its own along that edge.
    pub beside: [Option<u32>; 3],
    pub water: bool,
    /// The authors would like people to walk here.
    pub preferred: bool,
}

impl Places<'_> {
    /// The walking maps of several places. A place is the cells of a room, or of a rectangle of a world. Reads the whole game's once.
    #[must_use]
    pub fn floors(&self, places: &[BTreeSet<u32>]) -> Vec<Floor> {
        let all = fnv_nav::load::NavRecords::read(&self.order).navmeshes;
        let of = |cells: &BTreeSet<u32>| join(all.values().filter(|m| m.cell.is_some_and(|c| cells.contains(&c)) && !m.initially_disabled()));
        places.iter().map(of).collect()
    }
}

fn join<'a>(maps: impl Iterator<Item = &'a NavMeshRecord>) -> Floor {
    let maps: Vec<_> = maps.collect();
    let mut first = BTreeMap::new();
    let (mut points, mut triangles) = (0, 0);
    for m in &maps {
        first.insert(m.form_id, (triangles as u32, m.triangles.len() as u32));
        triangles += m.triangles.len();
    }
    let mut f = Floor::default();
    for m in &maps {
        let start = first[&m.form_id].0;
        for (i, t) in m.triangles.iter().enumerate() {
            let mut tile = Tile { corners: t.v.map(|v| points + u32::from(v)), beside: [None; 3], water: t.has(tri_flags::WATER), preferred: t.has(tri_flags::PREFERRED) };
            // A damaged triangle keeps its number and joins nothing.
            if t.v.iter().any(|&v| usize::from(v) >= m.vertices.len()) || t.has(tri_flags::DELETED) {
                tile.corners = [points; 3];
                f.triangles.push(tile);
                continue;
            }
            for e in 0..3 {
                let Ok(to) = usize::try_from(t.edges[e]) else { continue };
                if !t.edge_is_link(e) {
                    tile.beside[e] = (to < m.triangles.len()).then_some(start + to as u32);
                    continue;
                }
                let Some(link) = m.edge_links.get(to) else { continue };
                let Some(there) = link.navmesh.and_then(|n| first.get(&n)).filter(|n| u32::from(link.triangle) < n.1).map(|n| n.0 + u32::from(link.triangle)) else { continue };
                match link.kind {
                    link_kind::PORTAL | link_kind::ENABLE_DISABLE_PORTAL => tile.beside[e] = Some(there),
                    link_kind::LEDGE_DOWN => f.drops.push((start + i as u32, e as u8, there)),
                    _ => {}
                }
            }
            f.triangles.push(tile);
        }
        f.points.extend(&m.vertices);
        f.doors.extend(m.door_links.iter().filter(|d| usize::from(d.triangle) < m.triangles.len()).map(|d| (d.door, start + u32::from(d.triangle))));
        points += m.vertices.len() as u32;
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_nav::record::{EdgeLink, Triangle};

    #[test]
    fn two_maps_become_one() {
        let map = |form_id: u32, x: f32, edges: [i16; 3], flags: u16, to: u32| NavMeshRecord {
            form_id,
            vertices: vec![[x, 0.0, 0.0], [x + 10.0, 0.0, 0.0], [x, 10.0, 0.0]],
            triangles: vec![Triangle { v: [0, 1, 2], edges, flags, cover: 0 }],
            edge_links: vec![EdgeLink { kind: link_kind::PORTAL, navmesh: Some(to), triangle: 0 }],
            ..Default::default()
        };
        let (a, b) = (map(7, 0.0, [-1, 0, -1], tri_flags::EDGE_LINK_0 << 1 | tri_flags::WATER, 9), map(9, 10.0, [-1, -1, 0], tri_flags::EDGE_LINK_0 << 2, 7));
        let f = join([&a, &b].into_iter());
        assert_eq!((f.points.len(), f.triangles[1].corners), (6, [3, 4, 5]));
        assert_eq!((f.triangles[0].beside, f.triangles[1].beside), ([None, Some(1), None], [None, None, Some(0)]));
        assert!(f.triangles[0].water && !f.triangles[1].water);
        // Without the other one the edge is the end of the world.
        assert_eq!(join([&a].into_iter()).triangles[0].beside, [None; 3]);
    }
}
