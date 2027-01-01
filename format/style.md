# Style file, version 1 (`STYLE.DAT`)

What the interface looks like: letters, pieces of the frame, colours, pictures of things. Little-endian, offsets from the start of the file. Read by `runtime/core/style.h`,
written by `converter/crates/roomtool/src/style.rs`. `fnvps2` fills it from the player's own copy, `roomtool` with our own for Kilnlight; no page asks which it is.
(It is what `docs/interface.md` calls the skin. That word is taken here: `core/skin.h` bends the skin of people.)

| Offset | Type | Header (64 bytes) |
|---|---|---|
| 0 | char[4] | `STYL` |
| 4 | u32 | version, 1 |
| 8 | u32 x 2 | the letters, a whole font file (`font.md`): offset, on 16, and size. Its sheet is 512 x 256 and comes last |
| 16 | u32 | offset of two more palettes, on 16: 256 colours, the sheet's without dark edges, in the GS's order; then 16 for the pictures |
| 20 | u32 | offset of 21 colours |
| 24 | u32 | offset of 15 pieces |
| 28 | u32 | offset of the table of pictures |
| 32 | u32 | how many |
| 36 | u32 | offset of their texels, on 16: 3,840 bytes each |
| 40 | u32 | how many of these: things share them |
| 44 | u32 | offset of two names of the game, 64 bytes each with a 0 at the end: for the title, and a small line there |
| 48 | u32 | offset of the title's two pictures, or 0. A disc without them writes the names instead |
| 52 | u32 x 3 | the pages before the opening film: offset of their table (on 4, or 0 with none) and how many (0 to 4); then offset of optional short aimed-fire mode name (NUL-terminated ASCII, < 12 B, or 0 when absent, `#213.2`) |

Everything but the sheet and its palette lies before the sheet: once that is in the graphics memory, the engine gives the rest of the file back.

**The sheet.** The number of a texel's colour is two numbers in one: its upper half says how much the dark edge covers, its lower half how much the letter does, 0 to 15 each. The palette puts the
letter over its edge, black at 0.92, so letter and edge are one quad and take the colour of the quad. With the second palette there is no edge, for letters on a bright bar.
The last 128 x 64 texels are empty. They are one page of the graphics memory: the engine puts the picture of what is selected there, and both small palettes into the corner that it leaves free.

**Colours:** u32, red lowest, alpha at most 0x80, in the order of `StyleColor`.
**Pieces:** u16 x 4, x, y, width and height in the sheet, in the order of `StylePart`. The compass is 512 texels, once around from the north by the east. A fade is 16 texels long, stretched as wanted.

| Offset | Type | Picture (12 bytes), ascending |
|---|---|---|
| 0 | u32 | the form's number (as in `story.md`, `FORMS`), or 0xfffe0000 and the number of an attribute or a skill |
| 4 | u16 x 2 | width and height of the thing: what the texels are to be stretched to, in shape |
| 8 | u16 | which texels |
| 10 | u16 | zero |

Texels are 80 x 96 in 4 bits, the left one of two in the lower half: how much is covered. The border is empty.

**The title's pictures** are two textures as in `room.md` (u16 width and height, u32 kind 0, offsets of palette and texels, both on 16): what lies behind the title, 512 x 256, and the
name of the game, 256 x 64. While the title is shown the engine puts them into what the room behind leaves of the graphics memory, and does without them if that is too little.
They are no file of their own because the console finds no more names on a disc than there are.

**The pages before the film** are what the disc says after New game and before its opening film, and never before Continue or Load: at most four, each one large sentence and a small one
under it, in the middle of a black picture. They are the disc's as the two names are: the engine knows no game. `roomtool` writes none (Kilnlight's disc has nothing to say), `fnvps2` the three
of its table.

| Offset | Type | Page (12 bytes) |
|---|---|---|
| 0 | u32 | how long it stands, in tenths of a second, from 10 to 600. It comes and goes in a third of a second, inside that time |
| 4 | u32 | where its large sentence lies |
| 8 | u32 | where its small one lies under it; it may be empty, the large one may not |

A sentence is letters of the file, bytes 32 to 126, with a 0 at the end. The table lies behind the title's pictures (or where they would lie), its words behind the table, any optional aimed-fire
name after them, and the letters after that on 16: all of it before the sheet, with the rest that is kept. The engine checks every sentence and optional aimed-fire name before using it, and
refuses the file when a page has no time, when its words are not there or are no letters, or when a large sentence is empty. It breaks them in 544 pixels, from 48 to 592, and draws at most two
lines of the large one and four of the small one; it does not look whether more were needed, the tool that writes them does (`fnvps2`: `every_page_of_the_disc_fits_in_its_lines`).
