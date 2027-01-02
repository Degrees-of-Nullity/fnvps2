# Shapes land file, version 1 (`TERRAIN.DAT`)

The whole outdoor world stored once per shape, texture, ground patch, solid grid, cell placement, and place list (`docs/map.md`, design C). Little-endian; every unit payload on the disc begins on a sector of 2,048 bytes. The first `index_bytes` sectors hold the header and directory tables and stay in memory.

All outdoor units live in one file, `TERRAIN.DAT`, so the ISO root stays within ~43 entries (`cast.md`, `ways.md`). Individual files stay below 4 GiB (`iso/src/lib.rs`). Offsets inside the index count from byte 0 of `TERRAIN.DAT`; offsets inside a unit payload count from byte 0 of that unpacked payload.

## Index header (128 bytes)

| Offset | Type | Field |
|---|---|---|
| 0 | char[4] | `SHAP` |
| 4 | u32 | version, 1 |
| 8 | u32 | `index_bytes`: bytes of the index including all directory tables, whole sectors (`2,048`), at most 4 MiB |
| 12 | f32 | `place_side`: side of a place square (at least `256.0`, normally `1,024.0`) |
| 16 | f32 | `cell_side`: side of a cell (at least `256.0`, normally `4,096.0`, integer multiple of `place_side`) |
| 20 | f32 | `reach`: solids reach this far beyond the active square (at least `256.0`, normally `1,536.0`, matching `land.md`) |
| 24 | 2 x i32 | `place_low[2]`: south-west place square coordinate |
| 32 | 2 x u32 | `place_across`, `place_down`: place grid size (`1` to `4,096`) |
| 40 | 2 x i32 | `cell_low[2]`: south-west cell coordinate |
| 48 | 2 x u32 | `cell_across`, `cell_down`: cell grid size (`1` to `256`) |
| 56 | u32 | `store_bytes`: RAM block pool size for units (at most `32 MiB`, normally `11 MiB` = `11,534,336`) |
| 60 | u32 | `max_unit_memory`: largest unit working buffer (unpacked bytes or LZ4 `room`), whole sectors, at most `store_bytes / 2` |
| 64, 68 | u32 | `unit_count`, `unit_offset` (table of `ShapesUnit`, 32 bytes each) |
| 72, 76 | u32 | `replica_count`, `replica_offset` (table of `ShapesReplica`, 8 bytes each) |
| 80, 84 | u32 | `model_count`, `model_offset` (table of `ShapesModel`, 32 bytes each) |
| 88, 92 | u32 | `list_blocks`, `list_offset` (table of `ShapesListBlock`, 16 bytes each) |
| 96 | u32 | `cell_offset`: `cell_across * cell_down` u32 unit IDs for `Cell` units (`0xffffffff`: empty cell) |
| 100 | u32 | `thing_count`: total placed things across all cells |
| 104 | 3 x f32 | `start[3]`: lowest reference point, matching `land.md` |
| 116 | f32 | `yaw`: default direction faced (`\|yaw\| < 100.0`) |
| 120 | 8 bytes | `light`: `RoomSpot`, light on people and moving things, as in `room.md` |

All table offsets are multiples of 4 (16 for unit and replica tables) and lie within `[128, index_bytes]`.

## Directory tables

### Unit entry (`ShapesUnit`, 32 bytes, `unit_offset`)

| Offset | Type | Field |
|---|---|---|
| 0 | u8 | `kind`: `0` Shape, `1` Card, `2` Texture, `3` Ground, `4` Solid, `5` Cell, `6` List, `7` Far |
| 1 | u8 | `level`: for Shape/Far `0` (finest) upward; for Texture `0..=3` (sides `16, 32, 64, 128`); else `0` |
| 2 | u16 | `flags`: bit 0 = `PACKED` (`packed.md`), bit 1 = `RESIDENT_BASE` (preferred base level); bits 2..15 zero |
| 4 | u32 | `key`: identity within `kind` (`(model << 8) \| shape` for Shape/Far; `model` for Card/Solid; `texture` for Texture; packed cell/patch/step/distant for Ground; packed cell for Cell; packed block for List) |
| 8 | u32 | `ram_bytes`: unpacked payload size in bytes |
| 12 | u32 | `room_bytes`: LZ4 in-place working buffer (multiple of 64 when `PACKED`, `>= ram_bytes`); 0 when uncompressed |
| 16 | u32 | `fallback_unit`: unit index of the coarser/base level of the same identity (self for the coarsest level), or `0xffffffff` for non-layered kinds |
| 20 | u32 | `first_replica`: first entry in the replica table |
| 24 | u32 | `replica_count`: number of disc copies of this unit (`>= 1`) |
| 28 | u32 | `crc32`: CRC-32 (same polynomial as `save.md`) over the `ram_bytes` unpacked payload |

Units are sorted by `(kind, key, level)`. Every `fallback_unit != 0xffffffff` points to a unit with the same `kind` (same `(model, shape)` for Shape/Far, same `texture` for Texture, same `(cell_x, cell_y)` for Ground) and a strictly coarser representation, terminating at self in at most 8 steps without cycles so every Shape, Far, Texture, and Ground unit has a guaranteed coarse fallback for `S3`.

### Replica entry (`ShapesReplica`, 8 bytes, `replica_offset`)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | `sector`: first 2,048-byte sector from start of `TERRAIN.DAT` (`>= index_bytes / 2048`) |
| 4 | u32 | `disc_bytes`: bytes on disc (`packed` size when `PACKED`, else equals `ram_bytes`) |

Multiple replicas store identical bytes (checked by `crc32`) in different `32 x 32` square regions so the drive can choose the replica closest to the current head position (M4 of `docs/map.md`).

### Model entry (`ShapesModel`, 32 bytes, `model_offset`)

| Offset | Type | Field |
|---|---|---|
| 0 | 3 x f32 | `low[3]`: minimum corner in model space |
| 12 | 3 x f32 | `high[3]`: maximum corner in model space |
| 24 | u16 | `shape_count`: number of shapes (`0` for card-only trees) |
| 26 | u8 | `flags`: bit 0 plant, bit 1 wall, bit 2 road, bit 3 has distant LOD; bits 4..7 zero |
| 27 | u8 | `has_solid`: `0` or `1` |
| 28 | u32 | `solid_unit`: unit index of `Solid` (`kind = 4`) when `has_solid == 1`, else `0xffffffff` |

### Place-list block entry (`ShapesListBlock`, 16 bytes, `list_offset`)

Place lists are grouped in `4 x 4` blocks of place squares (`bx = floor(qx / 4)`, `by = floor(qy / 4)`).

| Offset | Type | Field |
|---|---|---|
| 0 | 2 x i16 | `bx`, `by`: block coordinates |
| 4 | u32 | `unit_id`: unit index of `List` (`kind = 6`) |
| 8 | u16 | `present_mask`: bit `(qy mod 4) * 4 + (qx mod 4)` is 1 when that square has an entry in the payload |
| 10 | u16 | zero |
| 12 | u32 | zero |

## Unit payloads

When `PACKED` is set in `ShapesUnit::flags`, the bytes at `sector * 2048` begin with `PackedHeader` (`packed.md`), whose `size == ram_bytes`, `room == room_bytes`, and `packed == disc_bytes`. The unpacked bytes follow the payload format for `kind`. Every payload starts with a 4-byte magic and `u32 version = 1`, and is verified against `crc32` before entering state `there`.

### Kind 0 (Shape) and Kind 7 (Far): `SHPL`

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `SHPL` |
| 4 | u32 | version, 1 |
| 8 | u32 | `group_count`: `1` to `64` (one bit per group in a `u64` part mask) |
| 12 | u32 | `batch_count` |
| 16 | u32 | `corner_count` |
| 20 | u32 | `packet_offset`: multiple of 16, strictly after the group and batch tables |
| 24 | f32 | `error`: geometric error in world units (`>= 0`, finite) |
| 28 | u32 | zero |

- **Groups (`32` bytes each, at offset 32):** `first_batch` u32, `batch_count` u32 (at least 1; contiguous and partitioning `[0, batch_count)`), `min[3]` f32, `max[3]` f32.
- **Batches (`48` bytes each, after groups):** exact `RoomBatch` layout of `room.md`, except `texture` names a texture unit key and the `zero` word holds packed `own` flags (bit 0 unlit; bits 1 and 2 on how many surfaces it lies, as a sign on a wall and a note on that sign, 3 for more: for each it is drawn 2.5 steps of the depth nearer than it is; bits 8..15 red and 16..23 green of its hue times 64, together at most 192; all others 0). `count` is a multiple of 3, at most 72.
- **Packets (`packet_offset` onward):** exact layout of `core/packet.h` (`80 + P + 8n` rounded to 16 bytes; max 1,088 bytes for 72 corners). The 4 colour bytes per corner hold signed unit normal `nx, ny, nz` (`s8 * 127`) and brightness (`u8`, `128` = 1.0) so VU1 computes sun and sky light from normals. All control words are zero; the engine writes VIF/GS commands via `packet_ready`.

### Kind 1 (Card): `CARD`

| Offset | Type | Header (24 bytes) |
|---|---|---|
| 0 | char[4] | `CARD` |
| 4 | u32 | version, 1 |
| 8, 10 | u16 | `width`, `height` (powers of two, `8` to `256`, normally `64 x 64`) |
| 12 | f32 | `half_width` (`> 0`, finite) |
| 16 | f32 | `height_z` (`> 0`, finite) |
| 20 | u32 | zero |

Followed by a 16-entry CSM1 palette (`64` bytes, alpha `128` = opaque) and `width * height / 2` bytes of 4-bit pixel indices (low nibble first), padded to 16 bytes.

### Kind 2 (Texture): `STEX`

| Offset | Type | Header (16 bytes) |
|---|---|---|
| 0 | char[4] | `STEX` |
| 4 | u32 | version, 1 |
| 8, 10 | u16 | `width`, `height` (powers of two, `8` to `256`) |
| 12 | u8 | `bpp`: `4` (16 colours) or `8` (256 colours) |
| 13 | u8 | `kind`: `0` opaque, `1` cutout, `2` blended, `3` added |
| 14 | u16 | zero |

Followed by the CSM1 palette (`64` bytes for `bpp = 4`, `1,024` bytes for `bpp = 8`, alpha `128` = opaque) and `width * height * bpp / 8` pixel indices (for `bpp = 4`, low nibble holds the even pixel), padded to 16 bytes.

### Kind 3 (Ground): `GRND`

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `GRND` |
| 4 | u32 | version, 1 |
| 8, 10 | i16 | `cell_x`, `cell_y` |
| 12 | u8 | `patch`: `0..=15` (4 x 4 quadrant patch) or `16` (whole cell) |
| 13 | u8 | `step`: one of `1, 2, 4, 8, 16, 32` |
| 14 | u8 | `distant`: `0` textured, `1` distant vertex-coloured; its corner colours are means of the ground around each corner, not the colour at that point. It names no texture; its uv, once around in 16 squares from the cell's corner on, are those of the grain that the engine has for it (`terrain_grain`) |
| 15 | u8 | zero |
| 16 | u32 | `batch_count` |
| 20 | u32 | `corner_count` |
| 24 | u32 | `packet_offset`: multiple of 16, strictly after the batch table |
| 28 | u32 | zero |

Followed by `batch_count` `RoomBatch` entries (48 bytes each) and 16-byte-aligned packets in `core/packet.h` layout (colour holds brightness or tint). A future compact heights+normals+colours representation would raise `GRND` version to 2.

### Kind 4 (Solid): `SOLI`

| Offset | Type | Header (16 bytes) |
|---|---|---|
| 0 | char[4] | `SOLI` |
| 4 | u32 | version, 1 |
| 8 | u32 | `grid_bytes`: exact size of the collision grid that follows |
| 12 | u32 | zero |

Followed immediately by a `RoomGrid` (48 bytes) and its `starts`, `indices`, and `RoomSolid` (24 bytes each) tables, **identical in binary layout and quantization to `room.md`**.

**Parity requirement with `pieces`:** For every rock, cliff, building, prop, and ground cell, the converter must emit the exact same quantized `RoomSolid` corners, normals, step power of two, and rock-drawn-as-solid rule (law 10.8) as `LAND00.DAT`, so floors and walls behave identically and all 28 errand runs finish with the same digests on both kinds of land.

### Kind 5 (Cell): `CELL`

| Offset | Type | Header (24 bytes) |
|---|---|---|
| 0 | char[4] | `CELL` |
| 4 | u32 | version, 1 |
| 8, 10 | i16 | `cell_x`, `cell_y` |
| 12 | u32 | `thing_count` |
| 16 | u8 | `has_heights`: `0` or `1` |
| 17 | 3 x u8 | zero |
| 20 | u32 | `heights_offset`: multiple of 4 (`0` if `has_heights == 0`) |

- **Placed things (`32` bytes each, at offset 24):** `id` u32 (placed form number, for loose-thing removal in laws 15.1–15.3 and story toggles), `model_id` u32 (`< model_count`), `pos[3]` f32 (world coordinates), `scale` f32 (`> 0`, finite), `quat[4]` i16 (unit rotation quaternion × `32,767`).
- **Heights (when `has_heights == 1`):** `33 x 33` `i16` (`2,178` bytes, padded to 4 bytes), height in world units divided by `8.0`, matching `shared.rs`.

### Kind 6 (List): `LIST`

| Offset | Type | Header (16 bytes) |
|---|---|---|
| 0 | char[4] | `LIST` |
| 4 | u32 | version, 1 |
| 8 | u16 | `count`: number of present squares in this `4 x 4` block (`1` to `16`, equal to popcount of `ShapesListBlock::present_mask`) |
| 10 | u16 | zero |
| 12 | u32 | `offsets_end`: byte offset immediately after the `count + 1` u32 entry offsets |

Table of `count + 1` u32 offsets (`offsets[i] <= offsets[i+1] <= ram_bytes`, `offsets[0] == offsets_end`). Each square entry contains:

- `square_x` i16, `square_y` i16, `use_count` u16, `unit_ref_count` u16.
- `use_count` draw uses: `thing` u32 (global placed-thing index, avoiding the `u16` limit of the `shared.rs` prototype since the base game has 314,269 placed things), `shape` u8, `level` u8 (`0..=6`, or `255` for card), and `mask_bytes = ceil(group_count / 8)` bytes (little-endian `u64`, at most 8 bytes, bits outside `group_count` zero). The `thing`s of the uses of a square never fall (equal ones may follow each other), and each is larger than the ID of every unit of kind 3 that the square names: a console walks through the tables of two squares at once by these numbers, the ground by its units first.
- `unit_ref_count` strictly rising u32 unit IDs (`< unit_count`) required by this square — the exact set `Of(place)` that `Store.tla` keeps present before switching `list`.

## Refusal rules (`shapes_check` and `shapes_unit_check`)

Any reader must verify all rules below using 64-bit arithmetic for every offset + length calculation, returning a non-null error string and touching zero bytes outside its buffer on failure:

1. **Header:** `size >= 128`, magic `SHAP`, `version == 1`, `index_bytes` a multiple of `2,048`, `128 <= index_bytes <= size`, `index_bytes <= 4 MiB`.
2. **Grid & budget:** all floats finite (`v - v == 0.0f`); `place_side >= 256.0`, `cell_side >= 256.0`, `reach >= 256.0`, `|yaw| < 100.0`; `place_across, place_down` in `1..=4,096`; `cell_across, cell_down` in `1..=256`; `store_bytes <= 32 MiB`; `max_unit_memory` a multiple of `2,048`, `max_unit_memory > 0`, and `max_unit_memory <= store_bytes / 2`.
3. **Tables in bounds:** unit, replica, model, list-block, and cell tables align as required and stay completely inside `[128, index_bytes]`.
4. **Units:** `kind <= 7`; reserved `flags` bits zero; sorted by `(kind, key, level)`; `ram_bytes > 0` and `<= max_unit_memory`; if `PACKED`, `packed_check(head, disc_bytes)` passes (`packed.md`), `room_bytes % 64 == 0`, `ram_bytes <= room_bytes <= max_unit_memory`, and `packed_place(head) + disc_bytes <= room_bytes`; if uncompressed, `room_bytes == 0` and `disc_bytes == ram_bytes`; `replica_count >= 1` and `[first_replica, first_replica + replica_count)` inside `replica_count`.
5. **Fallback chains:** `fallback_unit == 0xffffffff` or `< unit_count` with matching `kind` and base identity (`(model, shape)` for Shape/Far, `texture` for Texture, `(cell_x, cell_y)` for Ground); following `fallback_unit` terminates at self in at most `8` steps (no cycles).
6. **Replicas:** `sector >= index_bytes / 2048` and `uint64(sector) * 2048 + disc_bytes <= file_size`.
7. **Models & cells:** `has_solid <= 1`; when `1`, `solid_unit < unit_count` and points to `kind == 4`; `low[k] <= high[k]` and finite; every non-empty `cell_offset[i]` points to `kind == 5`.
8. **List blocks:** `present_mask != 0`; `unit_id < unit_count` and points to `kind == 6`.
9. **Payloads on load (`shapes_unit_check`):** magic and `version == 1` match `ShapesUnit::kind`; `crc32` over `ram_bytes` matches `ShapesUnit::crc32`; `SHPL` has `1 <= group_count <= 64`, groups partition `[0, batch_count)`, and passes `batches_right` (`room.cpp`); `CARD` and `STEX` have power-of-two dimensions `8..=256`, valid `bpp` (`4` or `8`) and `kind <= 3`, exact byte length; `GRND` has `patch <= 16`, `step` in `{1, 2, 4, 8, 16, 32}`, `distant <= 1`, passes `batches_right`; `SOLI` passes the collision-grid checks of `room_check` (`cell > 0`, power-of-two `step`, monotone `starts`, all `indices < triangles`); `CELL` fits `thing_count` records and optional `33 x 33` heights inside `ram_bytes`, every `model_id < model_count`, `scale > 0` and finite; `LIST` has `count == popcount(present_mask)`, monotonic offsets `<= ram_bytes`, every `unit_id < unit_count` and strictly rising, the `thing`s of the uses of a square never falling and larger than each of its `unit_id`s of kind 3, and `group_mask` bits above `group_count` zero.

## Differences from the `shared.rs` M1 prototype

- `LIST` stores `u32 thing` instead of `u16` (the base game has 314,269 placed things).
- `CELL` stores `u32 id` per placed thing (32 bytes each instead of 28) for loose-thing removal and story state.
- `ShapesUnit` stores `crc32` and a replica table for M4 regional disc copies.
- `SOLI` explicitly requires bit-for-bit collision parity with `LAND00.DAT` (the walls and floors of the old land).
