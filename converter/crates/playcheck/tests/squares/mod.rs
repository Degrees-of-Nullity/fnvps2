//! The yard of Kilnlight cut into squares, as the land outdoors is.

use kilnlight::yard::{HALF_X, HALF_Y};
use outdoors::pieces::{Counts, Index, SECTOR};
use room::{Collision, Room};

const SIDE: f32 = 256.0;
const REACH: f32 = 256.0;

/// Squares of the yard. `whole`: each has everything solid; else only what its reach promises.
pub fn land(yard: &Room, whole: bool) -> Vec<u8> {
    let low = [-HALF_X - 32.0, -HALF_Y - 4.0];
    let size = [4, 3];
    let mut index = Index { low, side: SIDE, size, reach: REACH, start: ([0.0; 3], 0.0), light: room::Spot { color: [128, 120, 90], flat: 120, towards: [0, 0, 127] }, pieces: vec![(0, 0, [0.0; 3]); 12], most: [0; 5], next: Index::sectors(12) };
    let mut file = vec![0; index.next as usize * SECTOR];
    for i in 0..12 {
        let from: [f32; 2] = std::array::from_fn(|k| low[k] + SIDE * [i % 4, i / 4][k] as f32);
        let near = |t: &&[[f32; 3]; 3]| {
            whole || (0..2).all(|k| t.iter().map(|p| p[k]).fold(f32::MAX, f32::min) <= from[k] + SIDE + REACH && t.iter().map(|p| p[k]).fold(f32::MIN, f32::max) >= from[k] - REACH)
        };
        // The floor in small squares, so that a square of the land can lack a part of it.
        let mut solid: Vec<_> = yard.collision.triangles.clone();
        if !whole {
            solid.retain(|t| t.iter().any(|p| p[2] > 1.0));
            for (x, y) in (0..32).flat_map(|x| (0..24).map(move |y| (x as f32 * 32.0, y as f32 * 32.0))) {
                let at = |a: f32, b: f32| [low[0] + x + a, low[1] + y + b, 0.0];
                solid.push([at(0.0, 0.0), at(32.0, 0.0), at(32.0, 32.0)]);
                solid.push([at(0.0, 0.0), at(32.0, 32.0), at(0.0, 32.0)]);
            }
        }
        let mut piece = yard.clone();
        piece.collision = Collision::build(&solid.iter().filter(near).copied().collect::<Vec<_>>()).unwrap();
        let d = piece.write();
        index.add(i, &Counts::of(&piece, d.len()), [0.0; 3]);
        file.extend(&d);
        file.resize(file.len().next_multiple_of(SECTOR), 0);
    }
    let head = index.write();
    file[..head.len()].copy_from_slice(&head);
    file
}
