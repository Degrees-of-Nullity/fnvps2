# Pictures for the title, version 2 (`TITLES.DAT`)

What lies behind the title of the game: pictures of the player's own world, which the converter draws on the PC while it makes the disc
(`converter/crates/roomtool/src/titles.rs`, from the views of `converter/crates/fnvps2/src/titles.rs`). None of them is in the engine or in the tool.
A save shows the picture of the place where it was made.
Little-endian, never packed. The console's parser is `runtime/core/title_pic.h` (`title_pic_check_header`, `title_pic_check_data`, `title_pic_for_place`).

Each picture is of the kind `STYLE.DAT` has for the title (`style.md`): 512 x 256 texels of one byte and 256 colours. The file is made of sectors
of 2,048 bytes, and every offset in it is a number of sectors from the start of the file.

| Offset | Type | Sector 0 |
|---|---|---|
| 0 | char[4] | `TITL` |
| 4 | u32 | version, 2 |
| 8 | u32 | how many pictures, 0 to 32 |
| 12 | u32 | how many of them, from the first, are for the title by chance, 0 to as many as there are. The others are for saves only |
| 16 | u32 x 2 | for each of 32 pictures: the sector where it begins, and the CRC-32 of its first 132,096 bytes (the sum of a ZIP file, `runtime/core/crc.h`). The first as many as there are pictures are used; the rest is zero |
| 272 | u16 | how many places of saves, 0 to 443 |
| 274 | u16 | zero |
| 276 | u16, u8, u8 | for each place: its number as a save has it (`save.md`, at 100: its number among the places of `STORY.DAT`), the picture that belongs to the place, and zero. By number, rising, none twice. The first as many as there are places are used |
| to 2,048 | | zero |

The first picture begins at sector 1, the second at 66, and so on. **A picture is 65 sectors**, 133,120 bytes:

| Offset | Type | Picture |
|---|---|---|
| 0 | RGBA x 256 | the colours, in the order in which the palettes of the rooms lie on the disc (`room.md`: the order the GS reads). A is 0x80 |
| 1,024 | u8 x 512 x 256 | the texels, row by row from the top, left to right: which colour. Zero is the colour 0 |
| 132,096 | | zero, 1,024 bytes |

A file with no picture is one sector long; a file with n pictures is `1 + 65 n` sectors long, and nothing follows.

**The places** are filled in by the converter. A room has the picture that was drawn in it (the first, when there are several); a square of land
outdoors has the outdoor picture whose eye is nearest to the middle of the square. A room without a picture is not in the table. When there are
more than 443 places, those nearest to the eye of their picture stay. A place that is not in the table, and a save whose place is 0, have no picture.

A picture that could not be drawn is not in the file (laws 50.3): the player is told in one line which and why, and the disc is made all the same.
So a file may hold fewer pictures than the game has views, and may hold none. Where the disc's list of files has no room for `TITLES.DAT`, the disc
is made without it.

**What may be counted on.** `title_pic_check_header` looks at sector 0 before anything is used, as the other files do, and says in one message
what is wrong (not `TITL`; not version 2; more than 32 pictures, or more by chance than there are; something else than zero where zero belongs;
a picture that is not whole inside the file; two pictures over each other; a place that names no picture, or that is not by number, rising, none
twice). Then there are no pictures, and nothing stops. `header.entries[n].first_sector` says where picture n lies, once the file was taken; `title_pic_for_place` says
which picture a place has. `title_pic_check_data` says when a picture is not what its CRC says, so that a file that was damaged on the way is left
out as well.
