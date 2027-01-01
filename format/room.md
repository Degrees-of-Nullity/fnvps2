# Room file, version 3

Little-endian. Offsets are from the start of the file. z is up; one unit is about 1.4 cm.

| Offset | Type | Header field (96 bytes) |
|---|---|---|
| 0 | 4 bytes | `ROOM` |
| 4 | u32 | version, 3 |
| 8, 12, 16 | u32 | number of textures, batches, corners of triangles |
| 20, 24, 28 | u32 | offset of the texture and batch tables, and of the packets |
| 32 | 3 x f32 | where the player's feet start |
| 44 | f32 | direction faced: radians, anticlockwise from +x |
| 48 | u32 | offset of the collision grid |
| 52 | u32 | number of opaque batches; the ones after them are blended, and last come those that add |
| 56 | 3 x u8 | background colour |
| 59 | | zero |
| 60 | u32 | the room's own number, which doors elsewhere name; 0: none |
| 64, 68 | u32 | number of doors, offset of the door table |
| 72 | u32 | offset of the visibility table; 0: none, everything may be seen from everywhere |
| 76 | u32 | offset of the light on people; 0: none, textures as they are |
| 80 | u32 | offset of the table of loose things; 0: there are none. Then zero |

**Texture (16 bytes):** width u16, height u16 (powers of two, 8 to 256), kind u32 (0 opaque; 1 cutout, draw only texels whose
alpha is at least half; 2 blended; 3 added: what is behind it plus colour times alpha), palette offset u32, index offset u32. The palette is 256 RGBA
entries in the order the GS reads (CSM1), alpha 128 = opaque. Both offsets are multiples of 16.

**Batch (48 bytes):** texture u32, offset of its packet u32, number of corners u32 (a multiple of 3, at most
72), *whole* f32, then the bounding box: minimum x y z f32, *step* f32, maximum x y z f32, *layer*. Batches with the same
texture are together. The order is opaque and cutout, then blended, then added; the last two leave the
depth as it is.

**Packets** hold the corners, 14 bytes each; every three are a triangle. They are the last in the file, in the order of the batches, each on a multiple
of 16 and none in another; no table reaches into them, because the engine writes there. For *n* corners, with P = 6 n rounded up to a multiple of 4:

| Offset | Type | Packet (80 + P + 8 n bytes, up to a multiple of 16: 1,088 for 72 corners) |
|---|---|---|
| 28 | 3 x s16 a corner | places, in steps from the beginning |
| 36 + P | 2 x s16 a corner | texture coordinates, *whole* of them for a picture |
| 40 + P + 4 n | 4 x u8 a corner | colour; 128 leaves the texture unchanged |

- **All other bytes are zero.** The engine writes its orders for the VIF and the GS there when the file has come (`packet_ready` in `core/writer.h`), so
  no file can give an order. `core/packet.h` has the layout.
- **Layer** is u32: 2 times the number of surfaces that lie under all of the batch, 0 to 3, as 1 for a picture on a wall and 2 for a sign on that. The
  engine draws it 2.5 steps of the depth nearer for each, only what is whole and only indoors. It is set when a disc is made (`fnvps2/src/hung.rs`).
- **Step and whole** are powers of two, from 2^-16 to 2^20. The box lies on whole steps, at most 2^23 of them from zero and at most 65,534 wide. The
  *beginning* is not in the file: it is half the sum of the box's minimum and maximum, in steps, rounded down.
- **A place** is (beginning + s16) x step: exactly, in an f32 too. The converter takes the finest step from 1/256 with which a batch fits. A corner that several
  batches have is rounded to the coarsest step among them, so it is the same number in all of them.
- **Texture coordinates** are moved by whole pictures, a triangle at a time, so that the numbers stay small.

**Door (32 bytes):** middle of the door 3 x f32, number of the room behind it u32, then where one's feet
arrive there 3 x f32 and the direction faced f32. The room behind it need not be on the disc.

**Visibility (48 bytes, on a multiple of 16):** lowest corner 3 x f32, size of a place 3 x f32 (256 x 256 x 128 in rooms), number of places
across, down and up 3 x u32, number of sets u32, then the offsets of two tables u32. A place is where one's feet are.

- Places: for each, x first and z last, the u16 number of its set, or 65535 where nobody can stand.
- Sets: the u32 offset of each set, and one more for the end of the last. A set has one bit a batch, the lowest first,
  and is packed: a zero byte is followed by the number of zero bytes it stands for; other bytes stand for themselves.

**Loose things** are parts of the picture that can be taken out of it. The table is the number of things and the number of runs, both u32, then

- for each thing (8 bytes), by number: the number of what is placed there u32, its first run and how many it has, both u16, at least one;
- for each run (4 bytes): batch u16, first triangle in the batch u8, number of triangles u8. A thing has at most one in a batch.

All triangles of a thing are in its runs, and nothing else is. Whoever takes it sets the alpha of their corners to 0 (`core/loose.h`). Loose things are not solid.
**Light on people (48 bytes, on a multiple of 16):** the first place 3 x f32, how far apart places are 3 x f32 (at least 1), number of
places across, down and up 3 x u32 (1 to 256), offset of the places u32, zero. A place is where a chest is, 60 above the feet. The engine
mixes the eight around somebody, and outside takes the nearest.

- Place (8 bytes), x first and z last: colour 3 x u8, 128 leaves a texture as it is; flat u8, 255 is all; towards the light 3 x s8, a unit
  vector times 127; zero. What faces along n gets colour x (flat + (1 - flat) x max(0, n . towards)), up to 1.75 of a texture.
- The converter puts places over all floors, 80 apart or more, at most 24 x 24 x 6. The light has no shadows, so it is known everywhere in
  the air: several storeys are layers of places, and a place without a floor needs no rule of its own.

**Collision grid (48 bytes):** origin x y f32, cell side f32, cells across and down u32, number of
triangles u32, then the offsets of three tables u32, lowest z of all solids f32, step f32; the rest is zero.

- Starts: for each cell, row by row, u32 position of its first index; one more entry for the end.
- Indices: u16 triangle numbers. A triangle is in every cell that its bounds touch.
- Triangles (24 bytes): three corners x y z, each u16, in steps from the origin and the lowest z; then the unit normal times 32,767, 3 x s16, of the
  triangle with these corners. Both sides are solid. The step is a power of two, the finest from 1/256 with which 65,535 of them reach over all solids; a corner
  is at most half of it from where the game has it, and corners in one place stay in one.
