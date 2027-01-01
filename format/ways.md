# Walking map, version 1

Where one can walk in a room or on a piece of land, as triangles that know their neighbours. It lies at the end of the room's cast file
(`cast.md`, `ways_offset`), because the root of a disc holds only about 43 files. Little-endian; offsets count from the start of the map and lie on
16 bytes. Written by `converter/crates/ways`, read by `runtime/core/ways.h`.

| Offset | Type | Header (64 bytes) |
|---|---|---|
| 0 | char[4] | `WAYS` |
| 4 | u32 | version, 1 |
| 8 | u32 | bytes of the map |
| 12, 16 | u32 | number of points (below 65,535), of triangles (below 65,534) |
| 20 | u32 | number of areas |
| 24, 28 | u32 | offsets of the points and the triangles |
| 32 | f32[2] | corner of the squares with the lowest x and y |
| 40 | f32 | side of a square, at least 1 |
| 44, 48 | u32 | squares along x and along y, 1 to 4,096 |
| 52, 56 | u32 | offsets of the squares' starts and of their list |
| 60 | u32 | zero |

- **Points:** three f32 each, in the coordinates of the room; outdoors, of the world.
- **Triangles,** 16 bytes: three u16 points, anticlockwise seen from above; three u16 triangles behind the edges 0-1, 1-2 and 2-0, 0xffff: nothing;
  u16 area; u16 bits. Bits 0 to 2: that corner lies on the rim of the map, so a body keeps away from it. Bits 3 to 5: the triangle behind that edge has
  corners of its own there, so only the common part of both edges leads through.
- **Areas:** triangles with the same number hang together, others do not.
- **Squares:** row by row from the lowest y, `across * down + 1` u32: where each one's triangles start in the list of u16, which names every triangle
  that reaches into the square.

Neighbours know each other: when A names B, B names A. The engine refuses a map in which they do not, and any number that points outside.

**From the game** (`gamedata::Floor`): all maps of the place's cells that are not switched off at the start, joined by their own links to each other.
Points nearer than 2 units become one. The game also says which triangles lie in water, which ones people prefer, where doors are and where one may jump
down; `Floor` has all that, the file does not: no place of the opening needs it yet.

**Without a drawn map** (Kilnlight): the squares that `nav_build` finds by walking through the room; those of one height become rectangles, and each of these a
fan of triangles around its middle (`ways::Squares::map`).

| Opening | Triangles | Map | Memory of the search |
|---|---|---|---|
| eleven rooms | 22 to 273 | 1 to 10 KiB | up to 4 KiB |
| the land, 7 x 8 cells | 13,952 | 494 KiB | 178 KiB |

Leaving out what cannot be reached from the town would save 1 % of the land's.
