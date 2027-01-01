//! What of the old land stays beside the new one.

use super::*;

/// The land of `data` as the new land's frame: of what is drawn only the sky, and all the rest of every piece as it was. The table of what can
/// be taken goes with its triangles: the new land leaves out each thing by its number (docs/invariants.md, 57.12).
///
/// # Errors
/// When `data` is no land.
pub fn frame(data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let land = Pieces::of(data)?;
    let (word, real) = (|at: usize| u32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes")), |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes")));
    let size = [word(12), word(16)];
    let count = (size[0] * size[1]) as usize;
    let light = room::Spot { color: [data[76], data[77], data[78]], flat: data[79], towards: [data[80] as i8, data[81] as i8, data[82] as i8] };
    let mut index = Index { low: land.low, side: land.side, size, reach: real(32), start: ([real(36), real(40), real(44)], real(48)), light, pieces: vec![(0, 0, [0.0; 3]); count], most: [0; 5], next: Index::sectors(count) };
    let mut out = vec![0; index.next as usize * SECTOR];
    let made: Vec<_> = land.all.par_iter().map(|(&(x, y), (piece, origin))| {
        let mut room = piece.clone();
        let sky = |b: &room::Batch| (0..3).any(|i| b.max[i] - b.min[i] >= crate::sky::FAR / 4.0);
        let kept: Vec<&room::Batch> = piece.batches[..piece.opaque as usize].iter().filter(|b| sky(b)).collect();
        let pictures: BTreeSet<u32> = kept.iter().map(|b| b.texture).collect();
        room.textures = pictures.iter().map(|&t| piece.textures[t as usize].clone()).collect();
        (room.vertices, room.batches) = (vec![], vec![]);
        for b in kept {
            let texture = pictures.iter().position(|&t| t == b.texture).expect("listed") as u32;
            room.batches.push(room::Batch { texture, first: room.vertices.len() as u32, ..b.clone() });
            room.vertices.extend_from_slice(&piece.vertices[b.first as usize..(b.first + b.count) as usize]);
        }
        (room.opaque, room.loose, room.visible) = (room.batches.len() as u32, vec![], None);
        let bytes = room.write();
        ((y as u32 * size[0] + x as u32) as usize, Counts::of(&room, bytes.len()), *origin, bytes)
    }).collect();
    for (i, counts, origin, bytes) in made {
        index.add(i, &counts, origin);
        out.extend(bytes);
        out.resize(index.next as usize * SECTOR, 0);
    }
    let head = index.write();
    out[..head.len()].copy_from_slice(&head);
    Ok(out)
}
