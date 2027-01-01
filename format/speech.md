# Speech file, version 1 (`SPEECH.DAT`)

All spoken lines of a disc, one after the other, packed as the SPU2 plays them. Little-endian. Everything is counted in
sectors of 2,048 bytes, because the lines are read one by one while the game goes on.

| Offset | Type | Header |
|---|---|---|
| 0 | char[4] | `SPCH` |
| 4 | u32 | version, 1 |
| 8 | u32 | number of clips, N |
| 12 | u32 | sectors of this header with its table; the first clip begins there |
| 16 | u32[N + 1] | first sector of each clip, from the start of the file; the last number is the end of the last clip. What is behind it is `acts.md`, or nothing |

A clip's number is its place in the table. The engine keeps the table: 4 bytes a clip, 240 KiB if one disc held the whole game.
Everything else about a clip stands at its own beginning, so nothing more has to be kept or looked for.

| Offset | Type | Clip |
|---|---|---|
| 0 | u32 | its number; another one means that the wrong place was read |
| 4 | u32 | samples |
| 8 | u32 | bytes of sound, a multiple of 16 |
| 12 | u16 | samples a second, 4,000 to 32,000 |
| 14 | u16 | M, values for the mouth, at most 2,032 (67 s) |
| 16 | u8[M] | how far the mouth is open, 30 values a second: 0 shut, 255 wide |
| 16 + M, up to a multiple of 16 | | the sound, in blocks as in `sounds.md`; zeros up to the next sector |

The mark of the last block is 1 and all others are 0. The engine sets every mark itself when it puts the sound into the SPU2.
What the last block has left over after the last sample is silent.

**Where the mouth comes from.** From the `.lip` file beside the recording: 60,600 of the game's 61,109 recordings have one and
NVForever reads them all. It gives the strength of 16 mouth shapes 30 times a second; we add them up, each times how far that shape opens
the mouth (our own estimate, `OPEN` in `game.rs`). For the other 509 the loudness of the sound takes its place. Loudness is the
worse guide: on 50 lines the two agree with a correlation of 0.47 at best, since loudness cannot tell an "ee" from an "ah".

**Which rate.** Measured on 50 recordings, taken evenly from the whole game (`speech --game <dir> --measure 50`), in decibels of signal over error:

| Samples a second | 11,025 | 16,000 | 22,050 |
|---|---|---|---|
| packing alone | 27.6 | 29.9 | 31.7 |
| the worst of the 50 | 19.9 | 20.2 | 20.0 |
| every 20 ms where somebody speaks, against the recording at its own rate | 20.7 | 24.2 | 29.4 |
| bytes a second | 6,300 | 9,143 | 12,600 |
| the whole game (70.5 hours), MiB | 1,526 | 2,214 | 3,051 |

**16,000 is the default.** 11,025 cuts off everything above 5,500 Hz, where "s" and "f" are. A disc with the opening alone can
afford 22,050 without a thought; the file says the rate for each clip and the engine takes any. Keeping the 4, 8 or 32 best ways of
packing from block to block instead of one gains 0.25 to 0.35 dB, which nobody hears, so the packer of the effects is used.

`speech --game <dir> --quest <editor id> --out <file>` packs the lines of a quest and lists them in `<file>.txt`;
`speech --babble <count> --out <file>` makes up lines of our own.
