# Land file, version 3

The land outdoors, cut into squares. Each square has a *piece*: a room file (`room.md`) with everything that is seen from
inside the square, less exact the farther away it is, and with the solids around it. Little-endian; every piece begins on a sector
of 2,048 bytes. The first sectors hold the index and stay in memory.

| Offset | Type | Index (96 bytes) |
|---|---|---|
| 0 | 4 bytes | `LAND` |
| 4 | u32 | version, 3 |
| 8 | u32 | bytes of the index with its table, whole sectors |
| 12, 16 | u32 | squares from west to east, and from south to north |
| 20 | 2 x f32 | the south-western corner of the first square |
| 28 | f32 | side of a square |
| 32 | f32 | reach: the solids of things are in a piece when they are this near to its square; the ground goes farther |
| 36 | 3 x f32 | where the player's feet start |
| 48 | f32 | direction faced |
| 52 | 5 x u32 | the most that any piece has: bytes, batches, corners, textures, changes of texture (see `room_load`) |
| 72 | u32 | memory that any piece needs while it is unpacked, whole sectors; 0: its bytes, up to whole sectors |
| 76 | 8 bytes | the light on people and things that move, as one place of the table in `room.md` |
| 84 | | zero |

**Then for each square, x first (32 bytes):** first sector of the piece, counted from the start of the file, u32; its bytes u32,
0 when nobody can stand in the square; the origin of its picture 3 x f32; *packed* and *room* u32; zero.

**A piece may be packed** by itself, as `packed.md` says: then *packed* is how many bytes of it are in the file, *room* the memory it is unpacked in,
and its bytes are those of the room file. The header of the packed piece must say the same. *packed* 0: it lies in the file as it is.
The disc of the opening has all of them packed; `fnvpack land <from> <to>` does it to a file.

What differs from other rooms:

- The boxes of the batches and the places of the corners are counted from the piece's origin, which is in the middle of
  its square. Numbers stay small, and so exact, however far the square is from the world's origin. Solids, doors and
  the start are in the world's coordinates, as people and things are.
- The start is the lowest solid point of the piece. It is not a place to stand at; who falls far below it is lost.
- Rocks are as solid as they are drawn, not as the game's own collision says; everything else has the game's.
- The table of what is visible has 10 x 10 places in one layer that is good for any height: 8 x 8 on the square, 256 units a side, and one row beyond each border.
  It is in the world's coordinates, and it is asked for the place of the camera. What none of its places sees is not in the piece.

`outdoors --game <dir> --area <cells> land <x> <y> <degrees> <file>` writes it.
