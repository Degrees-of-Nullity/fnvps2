//! Folders and a file of land for tests; the folders are taken away afterwards.

use room::Room;
use std::path::{Path, PathBuf};

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("fnvps2-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    pub fn path(&self, inside: impl AsRef<Path>) -> PathBuf {
        self.0.join(inside)
    }
}

/// A made-up game with nothing in it but whole files; none of the game's data.
pub fn game(at: &Path) {
    let data = at.join("Data");
    std::fs::create_dir_all(&data).unwrap();
    let record = |kind: &[u8; 4], size: u32, rest: usize| [&kind[..], &size.to_le_bytes(), &vec![0; rest]].concat();
    std::fs::write(data.join("FalloutNV.esm"), [record(b"TES4", 3, 16 + 3), record(b"GRUP", 24 + 5, 16 + 5), record(b"GRUP", 24, 16)].concat()).unwrap();
    // One folder "a" with one file of 6 bytes, whose name is "b".
    let list: Vec<u8> = [104, 36, 3, 1, 1, 2, 2, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    let folder = [&[0; 8][..], &1u32.to_le_bytes(), &0u32.to_le_bytes(), b"\x02a\0"].concat();
    let file = [&[0; 8][..], &(6u32 | 1 << 30).to_le_bytes(), &(36 + 19 + 16 + 2u32).to_le_bytes(), b"b\0", b"kiln!!"].concat();
    let archive = [&b"BSA\0"[..], &list, &folder, &file].concat();
    for n in ["Meshes", "Misc", "Sound", "Textures", "Textures2", "Voices1"] {
        std::fs::write(data.join(format!("Fallout - {n}.bsa")), &archive).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The squares of a cell: its side is that of a piece.
pub const SQUARE: f32 = 2048.0;

/// A file of land as `fnvps2 opening` lays it out (`format/land.md`): 3 x 2 cells of the world from (3, -2), four squares in each, and a
/// piece in the squares 1, 8 and 23 only, each of the room given for it, in that order. The units of a piece begin in the middle of its
/// square (`land_origin`), so that a room laid out about its spawn, which may lie behind its origin, stays in the square. The same file
/// with every piece packed, as `fnvpack land` leaves it, is the second.
pub fn land_file(rooms: &[Room; 3]) -> (Vec<u8>, Vec<u8>) {
    use outdoors::pieces::{Counts, Cut, SECTOR};
    use room::Spot;
    const CUT: [usize; 3] = [1, 8, 23];
    let cut = Cut { low: (3, -2), high: (5, -1), shift: [0.0; 2], side: SQUARE, start: ([7000.0, -3000.0], 0.0), only: 0 };
    let mut index = cut.index(256.0, [0.0; 3], Spot { color: [128; 3], flat: 255, towards: [0, 0, 127] });
    let mut pieces = vec![];
    for (square, room) in CUT.into_iter().zip(rooms) {
        let written = room.write();
        index.add(square, &Counts::of(room, written.len()), land_origin(square));
        pieces.push(written);
    }
    let mut land = index.write();
    for written in pieces {
        land.extend(written);
        land.resize(land.len().next_multiple_of(SECTOR), 0);
    }
    let packed = pack::pack_land(&land, pack::whole).expect("a file of land");
    (land, packed)
}

/// Where the units of the piece of `square` begin in the units of the world, in a file of `land_file`: the middle of the square. The land
/// is six squares across, and its first cell begins at (3, -2) cells of 4,096.
#[must_use]
pub fn land_origin(square: usize) -> [f32; 3] {
    [3.0 * 4096.0 + (square % 6) as f32 * SQUARE + SQUARE / 2.0, -2.0 * 4096.0 + (square / 6) as f32 * SQUARE + SQUARE / 2.0, 0.0]
}
