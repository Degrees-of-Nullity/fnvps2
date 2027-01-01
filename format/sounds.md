# Sounds file (`SOUNDS.DAT`), versions 1 and 2

Sound effects, packed as the SPU2 plays them. Version 1 holds the 14 sounds of our own that Kilnlight and the tests use; version 2
is made by `converter/crates/bank` for a disc of the game and says itself which form makes which sound. The engine takes either.

## Version 1 Little-endian. The engine copies the data once to SPU2 memory,
starting at byte 0x6000, and frees the file. Speech (`speech.md`) has 32 KiB for itself behind them, at 0x188000. Without the file the game is silent.

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `SNDS` |
| 4 | u32 | version, 1 |
| 8 | u32 | number of sounds, 14 |
| 12 | u32 | offset of the data from the start of the file, a multiple of 64 |
| 16 | u32 | bytes of data, a multiple of 64, at most 1.5 MiB |
| 20 | | zero |

| Offset | Type | Sound (16 bytes) |
|---|---|---|
| 0 | u32 | first byte, from the start of the data, a multiple of 16 |
| 4 | u32 | bytes, a multiple of 16 |
| 8 | u32 | samples a second, 4,000 to 48,000 |
| 12 | u32 | 1: goes on without end; only the last sound does |

The order is fixed: shot, reload, clay hit, figure shattering, enemy shot, pellet on a wall, being hurt, wave start,
beaten, four steps, fire. See `Sound` in `runtime/core/hear.h`. The reload must not last longer than `RELOAD_TIME`.
Every sound is recorded at about full scale; how loud each is played is in `runtime/core/hear.cpp`.

**Block (16 bytes, 28 samples):** the first byte is `shift | filter << 4` with shift 0 to 12 and filter 0 to 4. The second
is a mark. Then 28 signed 4-bit numbers, the low half of a byte first. With `n` such a number and `a`, `b` the last and
second to last sample, the sample is `(n << 12 >> shift) + ((a * k0 + b * k1 + 32) >> 6)`, kept within 16 bits.

| Filter | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| k0 | 0 | 60 | 115 | 98 | 122 |
| k1 | 0 | 0 | -52 | -55 | -60 |

| Mark | Sound that ends | Sound without end |
|---|---|---|
| first block | 0 | 6 |
| others | 0 | 2 |
| last block | 1 | 3 |

The first block of a sound without end uses filter 0, because the samples before it are others the second time round.
`sounds_check` refuses a file with any other marks, so the SPU2 cannot run past the end of a sound.

`cargo run --release -p roomtool --example sounds -- <folder>` writes the file, and every sound as a WAV to listen to.

## Version 2

Everything is counted in sectors of 2,048 bytes, because the recordings of a room are read when the player comes there. The first
`table` sectors stay in main memory. Read by `runtime/core/bank.cpp`, written by `converter/crates/bank/src/file.rs`.

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `SNDS` |
| 4 | u32 | version, 2 |
| 8 | u32 | number of tones, at most 1,024 |
| 12 | u32 | number of names, at most 65,536 |
| 16 | u32 | number of rooms; the land is the last one |
| 20 | u32 | sectors of all tables: header, tones, names, parts, music |
| 24 | u16 | number of spots where there is music |
| 26 | u16 | number of its sets |
| 28 | u32 | number of its tunes, less than 65,535; 0: no music |

A **tone** is a sound of the game, whatever its recordings:

| Offset | Type | Tone (16 bytes) |
|---|---|---|
| 0 | u16 | up to so many units away it is as loud as it gets |
| 2 | u16 | from here on it is not heard; more than the first |
| 4 | u8[5] | how loud at five places from the first distance to the second, evenly apart; 255 is full |
| 9 | u8 | weight, in sixteenths, not 0: whose voice is taken when all are in use |
| 10 | u8 | 1: the same everywhere, 2: no two times at quite the same pitch, 4: a loop, which no name may ask for |
| 11 | | zero |
| 12 | u16 | loudness, 0x4000 as recorded |
| 14 | u16 | pitch, 0x1000 as recorded; 0x400 to 0x4000 |

A **name** says that a form makes a sound when something happens. They are sorted by form, then by what happens:

| Offset | Type | Name (12 bytes) |
|---|---|---|
| 0 | u32 | the form's number in the game; 0 for steps and menus; from 0xff000000 on whoever has that body in the story, 0xff00ffff the player |
| 4 | u8 | what happens, `Cue` in `runtime/core/bank.h` |
| 5 | u8 | how often it is heard, percent |
| 6 | u16 | the tone; for `MADE_OF` the surface, 0 to 15 |
| 8 | u16 | thousandths of a second to wait |
| 10 | | zero |

Of several names for the same thing one is chosen, but for opening, closing and reloading all are played, each after its wait.

A **part** is what is read at once: number 0 is heard everywhere and stays, number `n + 1` comes with room `n`.

| Offset | Type | Part (32 bytes) |
|---|---|---|
| 0 | u32 | first sector |
| 4 | u32 | sectors from there to the data |
| 8 | u32 | recordings |
| 12 | u32 | bytes of the map of surfaces, 0 without one |
| 16 | u32 | bytes of data, a multiple of 64; those of part 0 and of any other are at most 1.5 MiB together |
| 20 | u32 | sources; 0 in part 0 |
| 24 | | zero |

It begins with its recordings, sorted by tone, each 16 bytes: u32 tone, u32 samples a second (4,000 to 48,000), u32 first byte in the
data, u32 bytes. Then come the map, a multiple of 4 bytes, and the sources, and at the next sector the data, in blocks as above. The marks are
those of version 1, for a recording that ends or for one without end, as its tone says. Part 0 goes to byte 0x6000 of the SPU2, the room's part right behind it.

**A source** is something that is heard by itself:

| Offset | Type | Source (20 bytes) |
|---|---|---|
| 0 | f32[3] | where it stands |
| 12 | u16 | tone |
| 14 | u8 | percent: its chance in every second, or with flag 2 in every ten. 0: it is a loop, and its tone says so too |
| 15 | u8 | 1: in all the air of the place, on both sides; 2: from far off, somewhere about the listener, one of all these at a time |
| 16 | u32 | its number in the story, which may take it away; 0: always there |

**The map** says what floors and walls are made of:

| Offset | Type | Map (48 bytes) |
|---|---|---|
| 0 | f32[3] | where the cubes begin |
| 12 | f32[2] | where the ground begins |
| 20 | u32 | number of cubes |
| 24 | u32[2] | squares of ground from west to east, and from south to north; 128 units each |
| 32 | u32 | the usual surface: of all that nothing here tells of |
| 36 | f32 | units along the edge of a cube |
| 40 | | zero |

A cube is a u32: `x << 22 | y << 12 | z << 5 | floor << 4 | surface`, sorted; `floor` is 1 for what one can stand on and 0 for walls. The
ground has 4 bits a square, the low half of a byte first. A cube is asked before the ground.

**Music.** Behind the parts stand the spots, the sets and the tunes; `runtime/core/music.h` says how they are used.

| Offset | Type | Spot (36 bytes): where there is music |
|---|---|---|
| 0 | f32[3] | around this point |
| 12 | f32 | so far; 0: in all of the place where no other spot reaches |
| 16 | f32[2] | how near, as a part of that, the second and the third layer begin; the second number is not above the first |
| 24 | u16 | the room it is in; the land is the last one |
| 26 | | zero |
| 28 | u16[2] | how many sets, of which one is chosen, and the first |
| 32 | u16[2] | the same for while there is a fight |

| Offset | Type | Set (8 bytes) |
|---|---|---|
| 0 | u16[3] | the tunes with one, two and three layers; 0xffff: as the one before, but never the first |
| 6 | u8 | tenths of a second from this music to another, not 0 |
| 7 | u8 | 1: the third is for a fight and the second is not used |

A tune is two u32: its first sector and how many. There lies a clip as in `speech.md`, its number the tune's, without values for the mouth. It has no end, so
its bytes are a multiple of 32,768 and at least 65,536, and its first block uses filter 0. The tunes lie at the end of the file and are never read whole.
