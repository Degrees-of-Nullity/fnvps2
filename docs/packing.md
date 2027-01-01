# Packing with LZ4, and what 128-bit instructions do for it

The disc needs packing (`whole-game.md`: the rooms alone would take most of a DVD) and loading gets shorter with it. LZ4 is made for unpacking
fast: a block is a row of *sequences*, each some letters as they are and then a copy of something that came before. The question asked: is the EE's
SIMD, the 128-bit MMI instructions, of use there?

## Written before anything was measured (2026-12-24, 01:55)
**What is compared.** Three ways to copy, in one unpacker, over the same blocks of 64 KiB: *bytes*; *wide*, 8 bytes at a time with the unaligned
loads and stores that every MIPS has; *MMI*, wide, and 16 bytes at a time with `lq`, `qfsrv` and `sq` where a run is long enough to pay for the start.

**On what.** All rooms, people and the story of the opening's disc (99 MiB), and Kilnlight's room.

**With what.** PCSX2 counts instructions, each with a fixed price, and knows no cache. A console has 8 KiB of cache and waits about 40 cycles for a
line. So: PCSX2's time, plus 40 cycles for every line that a model of the cache (two ways, 64 bytes, on the PC, fed with the unpacker's own
addresses) says is missing. That is an estimate, and the bench disc gets the same test for the day a console runs it.

| | Predicted |
|---|---|
| Size left, best parse, blocks of 64 KiB | 45 to 50% (zlib: 35 to 42%) |
| Bytes a sequence makes, middle | 10 to 20; fewer than a fifth of all bytes in runs of 32 and more |
| *Bytes*, MB a second, PCSX2 / estimate for a console | 40 / 30 |
| *Wide* | 100 / 60 |
| *MMI* | 5 to 10% faster than *wide* in PCSX2; under 5% in the estimate, because waiting for memory is the same |
| A room of 8 MB from the disc at 5.5 MB/s | 1.5 s now, 0.75 s packed, unpacked while the rest is read |

**What is decided by it.**
- Rooms are packed if unpacking takes less than half of the time that reading the packed file takes, in the estimate.
- *MMI* goes into the engine only if it saves at least 10% of *wide*'s time in the estimate. Otherwise *wide* stays: the same code runs on the PC,
  where it is tested, and nothing is in it that only an emulator has checked.
- While walking outdoors, a piece is unpacked in slices; a slice may take 1 ms a picture. Not more, whatever comes out.

**What must hold whatever is faster.** A damaged block does no harm: nothing is read or written outside, and the answer is "no" unless exactly the
expected bytes came out. Tested with every block of the disc, with blocks made at random, and with damaged ones.

## Measured (2026-12-24, 02:25)
`fnvpack <folder>` for sizes and misses; `runtime/bench/pack.cpp`, lines L01 to L04, for times, in PCSX2, on the beginnings (4 MiB) of a room, of the people of the
town, on the story and on Kilnlight's room. All three ways made the same bytes every time.

| | Predicted | Measured |
|---|---|---|
| Size left, blocks of 64 KiB | 45 to 50% | rooms 45.0%, people 57.1%, story 50.7%; speech 96%: it stays as it is |
| The same, the whole file in one block | - | **43.4%**, 56.6%, 49.3% |
| Bytes a sequence makes | 10 to 20 | rooms 17, people 21, story 13 |
| Bytes in runs of 64 and more, where MMI can help | under a fifth | rooms 3%, people 19%, story 8% |
| *Bytes* in PCSX2 | 40 MB/s | 25 to 28; story 23 |
| *Wide* | 100 | **55 to 65**; story 47. Expected too much: a sequence takes some 45 instructions, and 17 bytes do not pay for them quickly |
| *MMI* | 5 to 10% faster | between 0 and 5% slower, people 30% slower; with other code around it, which the compiler arranges anew each time, the same within 1% |
| Lines missing in the cache | - | 36 for each KiB of a room: 1.4 cycles a byte |
| *Wide*, estimate for a console | 60 | **44** for rooms (5.3 + 1.4 cycles a byte), 51 for people |

**Decided by the rules above.**
- **Files are packed.** Unpacking takes 29% of the time that reading the packed file takes at the outer edge of the disc, 11% at the inner one.
- **No MMI.** Its strength is long runs from aligned places; LZ4 gives it short ones from anywhere. What did help on this processor is its 64-bit side: one
  load brings the token, up to 5 letters and the distance (3 to 4%), and the compiler had to be kept from storing every word twice (6%).
- **One block for the whole file**, not many: smaller, simpler, and the unpacker can stop after any sequence and go on in the next picture. A slice of 1 ms makes
  some 44 KB; a piece of land of 5.4 MiB takes 2 to 3 s of pictures.

**Where SIMD does pay on this machine** is where the same is done to many equal things that lie in order: VU1 turns and lights the triangles (`vu1.md`), and
bending the skin of people is what is left on the EE for VU0 or MMI.

**Not tried:** unpacking inside the scratchpad, 16 KiB that never miss. Blocks have to be small for it (48% for 16 KiB instead of 43%), and it would save about 1 of 6.7
cycles a byte. **Not known:** any time on a console; the bench disc measures it when one is there.

## The pieces of the land
**Written before anything was measured (2026-12-24, 04:05).** Each piece is packed by itself, read to the end of its place and unpacked while it comes, at most
2 ms a picture. It stays if the time from asking for a piece until it can be drawn falls by a quarter or more, and no picture is late for it.

| | Predicted |
|---|---|
| `LAND00.DAT` | 677 MiB now; 45% of that, 305 MiB. Places of vertices are floats, which pack worse than pictures |
| From asking until it can be drawn, now | 0.85 s to read 4.3 MiB at 5.5 MB/s, 18 pictures to make packets: 1.5 s |
| The same, packed, 64 KiB a picture | read in 0.4 s, but 70 pictures to unpack: 2.3 s, and the packets: 2.9 s. **Slower** |
| The same with all that fits in 2 ms by PCSX2's count, 128 KiB | 35 pictures, 1.2 s, and the packets: 1.8 s. Still slower |
| At the inner edge of the disc, 2.1 MB/s | now 2.8 s; packed 2.9 s, or 1.8 s with 128 KiB |
| Reads given up that become unnecessary | none: the piece is there later |

So the rule is expected to say no at the outer edge. What could turn it: a disc slower than thought, because speech is read in between.

**Measured (04:07 to 04:50)** in PCSX2, times by its own clock. The walk (`tools/walk.errands`): 5 pieces could be drawn in each run; the hunt: 24 and 26.

| | Predicted | Measured |
|---|---|---|
| `LAND00.DAT` | 305 MiB | 677 MiB, packed **314** |
| Read, a piece | 0.85 s | **2.44 s**: PCSX2's drive gives 1.8 MB/s here, not 5.5. Packed 1.34 to 1.6 |
| Until it can be drawn, as it was | 1.5 s | **2.72**; on the hunt, with speech, 2.98, at most 5.66 |
| Packed, 64 KiB a picture (1.8 ms at most) | 2.9 | 2.75: nothing won |
| Packed, 128 KiB (3.2 ms at most) | 1.8 | 1.65, but over the 2 ms |
| Packed, by the clock: slices of 16 KiB until 1.6 ms have gone | - | 1.96; on the hunt 2.01. Longest share 2.1 ms |
| The same until 1.4 ms | - | 2.15; hunt 2.19. Longest 1.9: within the limit, but on the walk only 21% are won |
| Slices of 8 KiB until 1.7 ms: **this is in the engine** | - | **1.94**; hunt 1.99, at most 2.21. Longest 1.9 ms |
| Reads given up on the hunt | no change | 5 of 31, now 4 of 31 |
| Farthest from the drawn square on the hunt | - | 377 units, now 170 |
| Late pictures | 0 | 0 |

**Decided: the pieces are packed.** The time falls by 29% on the walk and by 33% on the hunt. The guess was wrong in one number, the speed of the drive, and with it in the answer.
A console's drive is as fast as said there at the outer edge, perhaps: then this gains nothing in time, only the 363 MiB.
What a console needs for the unpacking is known from a model only (44 KB/ms, against 55 to 65 in PCSX2): then a piece takes about 0.5 s longer.
