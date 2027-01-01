# Loading page file, versions 1 and 2 (`LOADS.DAT`)

The pages shown while `load()` reads a place, load a saved game, start a new game, or recover from death.
One file on the disc (the root directory holds 43 names). Little-endian, offsets from the start of the file or block as noted.
Written by `converter/crates/roomtool/src/loads.rs`, populated from the player's own copy by `converter/crates/gamedata/src/story/loads.rs`
(or with a plain procedural page for *Kilnlight*), and validated before use (`docs/invariants.md` 25.3 to 25.5, 30.1).

No game text or picture is stored in the repository; everything from the original comes from the player's own copy at conversion time.

## Layout

1. **Head** at sector 0 (`head_bytes <= 2,048`, kept in RAM while playing).
2. **Picture blocks**, one per unique picture, each starting on a `2,048`-byte sector boundary.
3. **Optional emblem block** (4-bit turning mark), starting on a `2,048`-byte sector boundary, or absent (`emblem_bytes == 0`).
4. **Optional opening film tail** (laws `24.12`–`24.14`), starting on a `2,048`-byte sector boundary after the last `LPAG`/`LEMB` block, or absent (`film_sector == 0`, always `0` when an errands list is on the disc per `24.13`). Because the disc root has no room for a third new file alongside `LOADS.DAT` and VATS, the opening film sits behind `LOADS.DAT`'s loading pages.
5. **Optional world map block** (`WMAP` v1, version 2 only, law `30.1`), starting on a `2,048`-byte sector boundary after the last `LPAG`/`LEMB`/film block, or absent (`map_sector == 0`). Version 1 keeps bytes `72..80` at zero.

Sector size is `2,048` bytes. Total size for the opening disc without film (34 unique pictures) is about `4.32 MiB`; head in RAM is `656` bytes (`<= 2,048` bytes).

## Head (<= 2,048 bytes, kept in RAM)

| Offset | Type | Field |
|---|---|---|
| 0 | char[4] | `LOAD` |
| 4 | u32 | version, `1` (no map tail) or `2` (optional `WMAP` tail at `72..80`) |
| 8 | u32 | `head_bytes`: header + tables, `80 <= head_bytes <= 2,048` |
| 12 | u32 | `file_sectors`: total sectors in `LOADS.DAT` (including optional film tail) |
| 16 | u16 | `pic_count`: unique picture blocks (`>= 1` and `<= 255`) |
| 18 | u16 | `generic_count`: records at index `0..generic_count` that may show anywhere |
| 20 | u16 | `rec_count`: total records (`>= generic_count`, `>= 1`) |
| 22 | u16 | `loc_count`: location entries for place-specific records |
| 24 | u16 | `tip_x`, `tip_y`, `tip_w`, `tip_h`: tip box scaled to `640x448` (`LSCT` in `loading-screens.md` §4: `105, 47, 425, 187`) |
| 32 | u32 | `tip_color`: RGBA (`red` lowest, alpha at most `0x80`) |
| 36 | u8 | `tip_align`: `1` left, `2` centre, `4` right |
| 37 | u8 | `tip_font`: `0` small, `1` large (`format/font.md`) |
| 38 | u8 | `max_lines`: maximum wrapped lines allowed inside the tip band |
| 39 | u8 | `flags`: reserved, `0` |
| 40 | u16 | `pic_off`: offset to picture table (4-byte aligned, `>= 80`) |
| 42 | u16 | `rec_off`: offset to record table (2-byte aligned) |
| 44 | u16 | `loc_off`: offset to location table (4-byte aligned) |
| 46 | u16 | `zero0`: `0` |
| 48 | u32 | `emblem_sector`: start sector of optional emblem block, or `0` |
| 52 | u32 | `emblem_bytes`: byte length of emblem block, or `0` (must be `0` iff `emblem_sector == 0`) |
| 56 | u32 | `film_sector`: start sector of optional opening film tail (`>= 1`, after last `LPAG`/`LEMB` block, non-overlapping), or `0` |
| 60 | u32 | `film_bytes`: logical byte length of film tail (`0` iff `film_sector == 0`; `film_sector + ceil(film_bytes / 2048) <= file_sectors`) |
| 64 | u32 | `film_kind`: `0` none, `1` MPEG-2 I-frame + sound, `2` still cuts + sound (`0` iff `film_sector == 0`) |
| 68 | u32 | `film_reserved`: `0` |
| 72 | u32 | `map_sector`: start sector of optional `WMAP` v1 block (v2 only; must be `0` in v1), or `0` |
| 76 | u32 | `map_bytes`: logical byte length of `WMAP` block (`0` iff `map_sector == 0`; `<= 24,576`) |

### Picture table (`pic_count` entries, 8 bytes each, at `pic_off`)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | `sector`: start sector in `LOADS.DAT` (`>= 1`) |
| 4 | u32 | `bytes`: total bytes of the block (`>= 32`), rounded up to sectors for layout |

Every block must satisfy `sector >= 1`, `sector + ceil(bytes / 2048) <= file_sectors`, and blocks must not overlap the head or each other.

### Record table (`rec_count` entries, 2 bytes each, at `rec_off`)

| Offset | Type | Field |
|---|---|---|
| 0 | u8 | `pic`: index into picture table (`< pic_count`) |
| 1 | u8 | `tip`: index of this record's tip inside that picture block (`< block.tip_count`) |

Records `0..generic_count` have no location and can be shown anywhere. Records `generic_count..rec_count` belong to places named in the location table.
Keeping only `[pic, tip]` in the head lets all 208 base-game records sit well inside 2 KiB of RAM (even before exclusions).

### Location table (`loc_count` entries, 12 bytes each, at `loc_off`)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | `id`: interior cell form ID (`kind == 0`) or worldspace form ID (`kind == 1`) |
| 4 | i16 | `x`: grid X (`0` when `kind == 0`) |
| 6 | i16 | `y`: grid Y (`0` when `kind == 0`) |
| 8 | u16 | `rec`: record index (`generic_count <= rec < rec_count`) |
| 10 | u8 | `kind`: `0` direct cell/worldspace, `1` indirect grid square (reach `GRID_REACH = 2`) |
| 11 | u8 | `zero`: `0` |

## Picture block (sector-aligned, ~133 KiB each)

One seek reads the whole page: texts, 8-bit indexed `512x256` image, and 256-entry palette.

| Offset | Type | Block header (32 bytes) |
|---|---|---|
| 0 | char[4] | `LPAG` |
| 4 | u16 | `tip_count`: tips stored in this block (`>= 1`) |
| 6 | u16 | `width`: `512` |
| 8 | u16 | `height`: `256` |
| 10 | u16 | `zero0`: `0` |
| 12 | u32 | `tips_off`: offset to tip text bytes (from start of block) |
| 16 | u32 | `palette_off`: offset to palette (16-byte aligned, `1,024` bytes) |
| 20 | u32 | `pixels_off`: offset to pixels (16-byte aligned, `512 * 256 = 131,072` bytes) |
| 24 | u32 | `bytes`: total logical bytes of the block (matches picture table entry) |
| 28 | u32 | `crc32`: CRC-32 (IEEE) over bytes `0..28` and `32..bytes` (header field `crc32` zeroed) |

### Tip entries (`tip_count` entries, 12 bytes each, at offset 32)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | `form_id`: source `LSCR` form ID (or `0xFFFF0000 + i` for *Kilnlight*) |
| 4 | u32 | `offset`: byte offset from `tips_off` |
| 8 | u16 | `length`: length in bytes (Windows-1252, no NUL; a NUL terminator follows at `tips_off + offset + length`) |
| 10 | u16 | `lines`: wrapped line count under the head's font and `tip_w` (`1 <= lines <= max_lines`) |

### Tip texts, palette, and pixels

- Tip texts sit at `tips_off`, each followed by a `0x00` byte, padded to 16 bytes.
- Palette sits at `palette_off`: `256` entries of RGBA (`4` bytes each, alpha `0x80` opaque) in PS2 GS CSM1 order (entries `8..15` and `16..23` of each block of 32 swapped).
- Pixels sit at `pixels_off`: `512 * 256` 8-bit palette indices, row-major top to bottom.

On the console, a page is read into the temporary region after `region_reset()`, uploaded into VRAM once the old place is no longer needed (`lay_out()`), and the region is reset again before reading the room.

## Optional emblem block (sector-aligned, 4-bit)

Two block magics are supported at `emblem_sector` (`HEAD_SIZE` stays `80` bytes; film fields `+56..+72` are unchanged):

### Plain single mark (`LEMB`, *Kilnlight* and fallback — no ball, no bars)

| Offset | Type | Field |
|---|---|---|
| 0 | char[4] | `LEMB` |
| 4 | u16 | `width`, `height`: power-of-two sides, each `16..=256` (e.g. `64x64` packed with two 4-bit texels per byte) |
| 8 | u32 | `bytes`: total logical bytes (`16 + width * height / 2`) |
| 12 | u32 | `crc32`: CRC-32 (IEEE) with `crc32` zeroed |
| 16 | u8[] | 4-bit coverage values, left texel in the low nibble |

### Multi-piece original emblem (`LEM2`, read from the player's install)

Read from `meshes\interface\circular loading\loading01.nif` and `textures\interface\loading\load_roulette_{wheel,ball,bars}.dds` (`loading-screens.md` §4). All coordinates are normalised by the wheel ring diameter (`0.172 H`, centred at `(0.5 W, 0.794 H)`, screen Y down). The engine draws a ball or bars **only** when `LEM2` provides them.

| Offset | Type | Field |
|---|---|---|
| 0 | char[4] | `LEM2` |
| 4 | u8 | `tex_count`: deduplicated 4-bit textures (`1..=4`) |
| 5 | u8 | `piece_count`: quads drawn in order (`1..=8`) |
| 6 | u16 | `period_ms`: loop duration in milliseconds (`100..=60000`, `5333` for base game) |
| 8 | u32 | `bytes`: total logical bytes of the block |
| 12 | u32 | `crc32`: CRC-32 (IEEE) with `crc32` zeroed |

Followed by `tex_count` texture entries (8 bytes each, at offset 16):

| Offset | Type | Field |
|---|---|---|
| 0 | u16 | `width`, `height`: power-of-two sides (`16..=256`) |
| 4 | u32 | `data_off`: 4-byte aligned offset from start of `LEM2` block (`data_off + width * height / 2 <= bytes`) |

Followed by `piece_count` piece entries (16 bytes each, at offset `16 + tex_count * 8`):

| Offset | Type | Field |
|---|---|---|
| 0 | u8 | `tex`: texture index (`< tex_count`) |
| 1 | i8 | `spin`: revolutions per `period_ms` (`-8..=8`: `0` stationary bars, `+1` clockwise wheel, `-2` anticlockwise ball) |
| 2 | i16 | `angle_q`: rest angle clockwise (`angle_q * pi / 32768`) |
| 4 | i16 | `cx_q`, `cy_q`: piece centre offset from wheel centre in units of `wheel_diam / 256` |
| 8 | i16 | `px_q`, `py_q`: rotation pivot offset from wheel centre in units of `wheel_diam / 256` |
| 12 | u16 | `sw_q`, `sh_q`: piece width and height in units of `wheel_diam / 256` (`> 0`) |

## Optional opening film tail (sector-aligned, opaque to loading pages)

When `film_sector != 0`, the bytes at `[film_sector, film_sector + ceil(film_bytes / 2048))` hold the self-describing opening film payload (its own magic, version, duration, audio/index header, and CRC-32 for `film_kind` `1` or `2`). The loading-page reader treats those bytes as opaque and checks only alignment, non-overlap, `film_sector` after the last `LPAG`/`LEMB` block, and `<= file_sectors` (`25.3`). When an errands list is on the disc, `film_sector` is `0` (`24.13`).

## Selection and fallback

- Selection uses its own counter (`counter: u32`, `last_rec: Option<u16>`), never touching the play RNG or digest (`25.1`).
- Matching place-specific records are chosen on even steps (`counter & 1 == 0`) and generic records on odd steps, matching NVForever's `loadscreen::choose`. When a pick would match `last_rec` and another candidate exists in the pool, the next entry in the pool is chosen (`25.5`).
- If `LOADS.DAT` is missing, has a bad head, fails bounds/alignment checks, or a selected block fails reading or CRC/bounds checks, the engine falls back to the previous wait behaviour without stopping (`25.3`).

## Optional world map block (`WMAP` v1, version 2 only)

Total logical size is at most `24,576` bytes (`12` sectors), loaded on demand into `region_top_take()` only while the Map tab is open (`0` B permanent RAM outdoors while closed). Header (`64` bytes):

| Offset | Type | Field |
|---|---|---|
| 0 | char[4] | `WMAP` |
| 4 | u16 | `version`: `1` |
| 6 | u16 | `flags`: `0` |
| 8 | u32 | `world_form`: exterior worldspace FormID |
| 12 | f32 x 4 | `min_x`, `min_y`, `max_x`, `max_y`: cropped image world bounds (`min < max`) |
| 28 | u16 x 2 | `width`, `height`: `0 x 0` (vector-only) or power-of-two `<= 256 x 128` |
| 32 | u16 | `marker_count`: `<= 186` |
| 34 | u16 | `names_bytes`: `<= 2,048` |
| 36 | u32 | `palette_off`: 16-byte aligned; `64` B (16 RGBA entries, linear `0..15`, alpha `<= 0x80`; engine swizzles `8..15` -> `16..23` for GS CSM1) when `width > 0` |
| 40 | u32 | `pixels_off`: 16-byte aligned; `width * height / 2` B 4-bit indexed (low nibble = left pixel) |
| 44 | u32 | `markers_off`: 4-byte aligned; `marker_count * 16` B |
| 48 | u32 | `names_off`: offset to NUL-terminated marker names |
| 52 | u32 | `bytes`: total logical bytes (`<= 24,576`) |
| 56 | u32 | `crc32`: IEEE CRC-32 with bytes `56..60` zeroed |
| 60 | u32 | `zero0`: `0` |

Each marker entry (`16` bytes) holds `u32 id`, `f32 x`, `f32 y`, `u16 name_off` (`< names_bytes`, NUL-terminated), `u8 kind` (`0..15`), `u8 flags` (bit 0: visible, bit 1: starts discovered). Missing or invalid `WMAP` falls back to vector-only mode without stopping.
