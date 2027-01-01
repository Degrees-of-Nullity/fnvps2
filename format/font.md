# Font file, version 1 (in `STYLE.DAT`)

The letters of the menus in two sizes, in one texture. It is the last part of a style file (`style.md`). Little-endian, offsets from the start of this part. Read by
`runtime/core/text.h`, written by `converter/crates/room/src/font.rs`.

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `FONT` |
| 4 | u32 | version, 1 |
| 8 | u32 | number of sizes, at least 2: small, then large |
| 12 | u32 | offset of the size table |
| 16 | 16 bytes | texture, as in `room.md`: at most 512 x 256, kind 2 (blended) |

The palette is grey: 128 leaves the colour that a quad is given, 0 makes it black, which is the edge of a letter. Its alpha, 0 to 128, says how much of the texel is covered.

| Offset | Type | Size (16 bytes) |
|---|---|---|
| 0 | u32 | lines from one line of text to the next |
| 4 | u32 | from the top of a line down to where the letters stand |
| 8 | u32 | offset of its 224 characters |
| 12 | u32 | zero |

**Character (8 bytes),** for the bytes 32 to 255 of Windows-1252 in order. A byte that has no character shows a question mark.

| Offset | Type | |
|---|---|---|
| 0 | u16 | left edge in the texture |
| 2 | u8 x 3 | upper edge, width, height; width and height 0: nothing to draw |
| 5 | s8 x 2 | from the pen to its left edge, and from the top of the line down to its upper edge |
| 7 | u8 | how far the pen moves on |

**Across, one texel is one dot of the picture**, which has 512 where the menus count 640 pixels: the letters in the texture are drawn
0.8 as wide as they look. The engine puts each on a whole dot, so none is blurred. An empty texel lies around each.

The repository's font is IBM Plex Sans Condensed Medium (`assets/fonts`), Copyright 2017 IBM Corp., SIL Open Font License 1.1, from
https://github.com/IBM/plex, unchanged. "Plex" is a reserved name: do not call a changed font, or this file, by it.
