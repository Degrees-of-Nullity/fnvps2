# What a frame costs on a real PS2

An estimate made without a console. `tools/cost.py` computes it; this file says where its numbers come from, how far
to trust them, and which limits follow. Every time is **low / expected / high**. High means that every unknown turns
out badly at once, which is unlikely, but nothing measured here excludes it.

## Result
| Our fight, ms | low | expected | high |
|---|---|---|---|
| Frame in a GS dump (18,006 triangles, 3 puffs), median simulation | 4.9 | 7.8 | 17.9 |
| Worst: 19,500 triangles, 800 batches, 50 sprites filling 3 screens, worst simulation | 7.2 | **11.9** | 28.1 |

The limit is 33.4 ms on NTSC (two fields of 1/59.94 s) and 40 on PAL. Missing it by a little costs a whole field: the
picture then stays for 50 ms (PAL 60). The worst fight now fits even if everything unknown is bad, with 5 ms to spare.
Before VU1's program was rewritten and the clear cut into columns it was 11.9 / 16.5 / 33.9.

**The bottleneck** in the expected case is the EE: 6.7 of the 11.9 ms, half of it simulation and half building the
chain. The GPU takes 5.3, and there the GS is the slowest stage (2.6 for the world, 1.7 for smoke, clear and display);
VU1 has fallen from 6.8 to 2.1. In the high case the GS decides, 14.9 of 28.1 ms, because of page changes.

    python tools/cost.py triangles=19500 tinted=5500 batches=800 sprites=50 blend_screens=3 sim_us=1700 figures=4 \
      parts=49 cut_batches=25 cut_triangles=35 culled=87 rects=69 textures=67 sprite_screens=0.8 screens=1.83

`tinted` is the triangles of figures and guns, estimated from their models. The dump is older than the clear in
columns; its one wide clear was replaced by 16 columns in the count.

## How the times add up
    EE   = simulation + chain building + FlushCache
    GPU  = max(DMA and VIF, VU1, GS world) + 0.3 x the second largest (high: 0.1) + waits
           + GS smoke + GS clear and display
    GS world = max(GIF transfer, setup, pixels + page changes)
    frame = EE + GPU          while there is time: then nothing overlaps, and what one presses is seen a picture earlier
    frame = max(EE, GPU)      as soon as that would take more than 0.9 of a picture's time: the next one is built while this one is drawn

- Since 2026-12-24 the renderer changes between the two by itself (laws 17.1 to 17.4 in `invariants.md`). The numbers below were made before and count the sum.
- Inside the GPU part the stages do overlap: the VIF fills one half of VU1 memory while VU1 works on the other, and
  the GS draws one batch while VU1 computes the next. Batches are uneven, so the stages wait for each other. Playing
  this queue batch by batch on the dump, with VU1's new times, gave the maximum plus 0.30 / 0.31 / 0.00 of the second
  stage. In the high case the GS is so slow that nothing else counts; we keep 0.1 there.
- The clear, smoke and the display need the GS while VU1 has almost nothing to do. They are added, not hidden.
- A change of texture (`FLUSH`) or matrix (`FLUSHE`, both [TEK]) lets VU1 run empty until the next batch is
  unpacked: 67 and 49 times in the dump, about 0.3 ms.

## Constants
D: published openly, see Sources. M: measured or counted here. A: assumed. Clocks: EE and VU1 294.912 MHz, bus and GS
half of that (D [TEK]). That all models run at these speeds is A. Figures from PCSX2 are what an emulator charges, not
measurements of a console; they are used as the low end only.

| Term | low / expected / high | Tag and reason |
|---|---|---|
| Simulation | PCSX2's time x 1 / 2 / 4 | A. PCSX2 has no cache misses; [SCEE] calls them the main slowdown of real games |
| Batch tested and visible | 250 / 400 / 700 EE cycles | A, from the code: up to 10 plane tests and 1.2 cache lines |
| Batch culled | 60 / 130 / 250 | A |
| Triangle looked at that need not be cut | 150 / 280 / 450 | A. 9 sums at 16 to 25 cycles, by how long a sum takes the FPU, 12 comparisons, 1.2 cache lines. Was 250 / 550 / 900 with 15 sums |
| Triangle cut | 775 / 1,600 / 3,200 | A. Goes through the 15 sums as well |
| Part, sprite, figure | 3,000, 1,200, 10,000 (x 0.5 to 2) | A |
| One cache line from memory | about 40 cycles, 8 at the least | D [TEK]. Inside the figures above |
| FlushCache | 3,000 / 9,000 / 20,000 | A. At most 128 lines (D [TEK]) written back, then read again |
| DMA and VIF, a vertex | 0.9 / 3 / 4.5 bus cycles | D low [PCSX2]: 16 bytes a cycle, 14 a vertex. A: one write to VU memory a cycle, three writes a vertex |
| VU1, a triangle, tint 1 1 1 (rooms, sprites) | 34 / 34 / 36 VU cycles | M, below, with the latencies of [TEK]; 28 before places were whole numbers, and still for what the EE makes itself |
| VU1, a triangle with a tint (parts of models) | 43 / 43 / 45 | M; 37 before |
| VU1, a triangle of a person | 40 / 40 / 42 | M, `docs/vu1.md`. `cost.py` still counts people as tinted, 37 |
| VU1, a batch | 30 / 30 / 45 | M |
| GIF | 1 / 1 / 1.2 GS cycles a quadword | D low [PCSX2]. Three quadwords a vertex |
| Triangle setup | 2 / 5 / 9 GS cycles | D low: 75 million triangles a second at most [SONY]. A: ours are textured and shaded. It never decides: the GIF needs 9 for our triangles |
| Pixels, textured | cells of 4 x 2 pixels, one a cycle | D [JB]. Cells **counted** in the dump (M), not pixels / 8 |
| Pixels, untextured | cells of 8 x 2, one a cycle | D [JB] |
| Blending and depth test | no extra cycles | D [TEK]. That bilinear filtering and 16-bit buffers cost nothing either is A |
| New page in the frame or depth buffer | 4 / 12 / 40 GS cycles | A. No open source gives a figure; [JB] guesses "dozens to hundreds". The middle is fitted, see below |
| The same, whole-screen shapes | 4 / 16 / 115, two a page | A. High: [JB] remembers 4 ms for a 640 x 512 sprite |
| New texture page | 0.1 / 0.3 / 0.6 a triangle, each as dear as a frame page | A |
| Upload | 1,180 / 900 / 600 MB/s | D low [PCSX2]; ours is 0 in a frame |

**Fill is not pixels / 8.** The average triangle of the fight covers about 30 pixels, which would be 4 cycles, but it
takes about 6 cells. And with 16-bit buffers a page is 64 x 64 pixels (D [PCSX2]); colour and depth share one page
buffer, so a shape wider than 32 pixels may reload on every pair of lines ([JB]). We count 0.6 to 1.0 page changes a
triangle.

## Checks
**VU1, counted twice.** The loops of `world.vsm` for what comes from a file are 34 and 43 instruction pairs a triangle without a
stall (`docs/vu1.md`): 850 cycles for a full batch of 24 triangles, 1,066 with a tint. `test_world_vsm.py` runs the program and
gets the same. `cost.py --check` counts the pairs again and fails when a loop changes length.

**Bytes a vertex.** A packet of n vertices from a file takes 14n bytes and at most 80 more: 1,088 bytes for 72 vertices, 15.1 a
vertex; for 30, which is usual outdoors, 16.5. Before it was 1,776 for 72, 24.7 a vertex. Sony measured 2.3 MB of geometry in
an average game [SCEE]. The GIF gets 217 quadwords a batch, one a bus cycle: 434 VU cycles, against 850 for computing the
next one. (This file said 868 before, which counted the two clocks twice; the tool had it right.) So sending never
holds VU1 up, but drawing does: the GS needs about 970 VU cycles a batch in the expected case.

**Measured games** (`--reference`; counts from `reference-loads.md` and [SCEE]). Only the GS part is compared, because
their VU1 programs and EE work are unknown. The last column is what their VU1 loop may cost at 1.2 vertices a triangle;
ours takes 11.8 a vertex, 14.8 with a tint.

| Load | Goal | GS, ms | Verdict | VU cycles a vertex |
|---|---|---|---|---|
| Average game, 52,000 triangles, 12.6 screens | 33.4 | 6.3 / 10.2 / 32.3 | fits | 158 |
| Fastest game, 125,000 triangles at 60 | 16.7 | 8.4 / 15.9 / 62.1 | fits | 33 |
| San Andreas, busiest street | 33.4 | 6.6 / 9.4 / 24.1 | fits | 294 |
| San Andreas, riot with smoke | 33.4 | 10.4 / 15.5 / 41.8 | fits | 439 |
| God of War II, busiest moment | 16.7 | 13.0 / 20.1 / 59.3 | only in the low case | 46 |

- The expected page cost of 12 was **chosen**: about the most that still lets the fastest game fit. That row is
  therefore no evidence, and its fill (12 screens) is an assumption; [SCEE] gives fill only as an average.
- The high case is too dear for games laid out as well as these. It stays because our triangles are not strips and
  their order is worse for the page buffer.
- That San Andreas aims at 30 frames a second is **assumed**. God of War was made for a constant 60 (source in `other-games.md`).
  God of War II misses 60 in the middle case: either the expected page cost is still too high, or the game drops
  frames there.
- **Counted since** (`other-games.md`, 2026-12-24), in 12 moments of God of War II and Jak 3: at 12 a page 4 of them fit
  1/60 s, at 8 all of them; at 40, with the high count of changes, none would reach 30. So 12 is careful enough and 40 too dear: about 20. The
  numbers here still use 40.

## Rooms
Dearest of 16 views from the entrance, nothing but the room, expected ms (high): Kilnlight 4.2 (9.9), 0002DEB3 6.4
(15.4), 0010143F 5.1 (10.2), 00101C32 5.5 (13.1), **0010E02A 11.1 (25.2)**, 001671F0 4.7 (10.3), 001716CA 7.5 (17.2).
The tool does not know the visibility sets, so the engine draws less than this. In 0010E02A 87 of 708 visible batches
reach outside the safe planes; testing all their triangles against all five planes costs about 4 ms of EE time. The
entrance need not be the dearest place in a room.

**Since then,** on the same day, two things were made cheaper. The batches of parts wholly on the screen are called, not listed
(E60), and a triangle is first sorted into safe, behind the eye, or to be cut (E62). The worst fight is now **6.8 / 11.1 / 26.7**
instead of 7.2 / 11.9 / 28.1. The times and shares above are from before.

## Limits
| Resource | Target | Do not cross | Why |
|---|---|---|---|
| Whole frame, expected case | 14 ms | 25 ms | the high case is 2.4 times the expected one, so at 14 even that fits; 25 leaves a quarter in reserve |
| Triangles sent | 20,000 | 27,000 | the fight with 20,000: 7.3 / 12.0 / 28.4 ms; with 27,000: 8.4 / 13.6 / 32.8 |
| Vertices sent | 60,000 | 81,000 | three a triangle. VU1 does 31,600 in 1 ms, so the triangles' other costs decide now |
| Visible batches | 850 | 1,200 | 400 EE cycles each: 1,200 are 1.6 ms |
| Batches that need cutting | 25 | 60 | 0.045 ms each |
| Smoke and other blended area | 3 screens (640 x 448) | 6 screens | 0.5 ms a screen expected, 1.5 high; at 6 the high case is 32.7, at 8 it is 35.8 |
| Shape wider than 32 pixels covering much of the screen | none | none | cut into columns 32 wide; costs nothing. The clear is; the red flash when hit (`show.cpp`) is not: up to 2.7 ms |
| Simulation, worst frame, in PCSX2 | 1.7 ms | 2.5 ms | up to four times that on a console |
| Moving parts | 50 | 100 | 3,000 EE cycles and an idle VU1 each |
| Texture changes | 70 | 200 | 200 cost about 0.6 ms |
| Uploads during a frame | 0 | 1 MiB | up to 1.2 ms on the road VU1's output also takes |

**Do 28,000 triangles fit?** In the expected case easily: 13.8 ms. In the high case they come to 33.42 against a limit
of 33.37, so they sit exactly on the edge: 8.6 / 13.8 / 33.4. The plan's 20,000 is safe in every case. 28,000 is a fair
budget for rooms without a fight; with one, stop at 27,000 until a console has been measured or the chain is sent in
pieces (then 6.8 / 10.4 / 27.3).

## The menus' look
The style file (`format/style.md`), counted on 2026-12-25; the times are this file's estimates, nothing here was measured on a console.

| | Cost |
|---|---|
| On the disc | 1,284 KiB, packed about 550 (FONT.DAT was 133) |
| Main memory | 1,154 KiB: 268 pictures of 3,840 bytes are 1,005 of them, the title's two 146. 926 were planned, for 193 things alone; attributes, skills and marks came to it, and then the title |
| Graphics memory while playing | 0 more: the pictures share one place in the sheet, which the letters left free |
| Graphics memory at the title | 146 KiB of what the room behind leaves; without that much there are words instead |
| Quads | walking 0 to 196, the fullest page below 1,200 (law 9.19); the title 37 |
| Sent for a picture of a thing | 3,840 bytes a frame |
| The worst fight with 196 quads instead of 69 | 7.5 / 11.7 / 27.5 ms instead of 7.4 / 11.6 / 27.3 |
| The same with a page of 1,200 quads over all of it | 7.8 / 12.7 / 29.6 ms; a page stops the fight, so this does not happen |

## What would buy the most time
Each alone, in the worst fight. They do not add up. Nothing here is needed for the present fight.

| # | Change | Saves, ms | Price |
|---|---|---|---|
| 1 | *Done.* EE and GPU side by side | 5.3 (3.4 to 12.7) | one more picture of delay, only while it is needed |
| 2 | Send the chain in pieces while it is built | 3.0 (1.5 to 5.3) | no delay; the chain is cut up |
| 3 | Strips, 1.2 to 1.5 vertices a triangle | 0.8 to 1.0 (up to 1.2) | new room format, converter and VU1 loop |
| 4 | *Done, in another way.* Cheaper test before cutting: only the planes the batch crosses would have helped little, as 9 of 10 such batches cross all five. Most of their triangles are wholly safe or wholly behind the eye | 0.5 in the fight; in PCSX2 a triangle takes 268 cycles instead of 620 | `view_side` |
| 5 | No clip test on VU1 for batches that lie wholly inside | 0.04 (0.01 to 0.14) | a third loop |

- 1 and 2 are upper bounds: DMA and EE share the memory bus. 2 assumes that a tenth of the chain is built before the
  GPU can start (A).
- 3 has shrunk from 3.9 ms, because VU1 is no longer the slowest stage. Most of what is left is EE time for fewer
  batches (290 to 350 instead of 800), and larger pieces of room are also culled less exactly. 5 is not worth its code.
- **Order to do them in:** 4 is done, and 1, because the land and the fights in it have grown: in PCSX2 the EE alone takes 14.6 ms of the 33.4 in the
  heaviest look, and a console may need twice as long. A shooter feels the delay, so 1 is used only while both together would take more than 0.9 of the time.
  2 would help pictures that are not ahead.

### Side by side, exactly
In `runtime/core/turns.h` and `renderer.cpp`: everything that is written anew for each picture exists twice; the start of a field shows a picture once it is drawn and
the last one was seen for two fields; the end of drawing is told by the graphics chip's interrupt. What changes the memory that a chain refers to waits first. **Memory:** 370 KiB
outdoors, up to 1.1 MiB in rooms with fewer and finer people. **Delay:** 33.4 ms more on NTSC, 40 on PAL, while it goes ahead.

### In pieces, exactly
`chain_build` stays free of hardware and calls a function given to it whenever a piece is complete, about eight times a
frame. That function ends the piece with an `end` tag, writes back the cache, and starts it if the channel is idle, or
else leaves it for the next call. `renderer_draw` sends what is left and then waits as now. No delay, no memory beyond
eight tags, nothing to change in `main.cpp` but the meaning of `build_us` and `draw_us`, which then overlap.

## What to measure on a console first
Ordered by how much the high total falls if the constant proves to be the expected one (`--sensitivity`).

| # | Measure | Falls by |
|---|---|---|
| 1 | Page changes: the same area as sprites 32, 64 and 512 wide, with and without depth, 16-bit buffers | 8.7 ms |
| 2 | The fight's simulation against PCSX2, same seed, with the EE's cache miss counters | 3.4 |
| 3 | `draw_us` of a real frame, then with every texture replaced by one of 8 x 8 | 1.6 |
| 4 | `build_us` with 0 and with 50 cut batches | 1.5 |

1 needs a few lines of test code. The others need only the timers of `report.h`, which has to reach the PC some other
way than PCSX2's port.

## Weakest assumptions
1. The cost of a page change. No open source gives it, the range is a factor of ten, and it decides the high case.
2. The factor between PCSX2 and a console for EE code. TyraX counted on a console that its EE waits for memory in about 10.4 of 13 ms, which would be
   a factor of 5; ours is assumed to be 2, at most 4. In our heaviest look outdoors 2.3 is the most that still gives 30 pictures (`other-engines.md`).
3. That 25 batches need cutting in the fight. It is the count at the room's entrance; the dump does not tell.
4. That smoke covers 3 screens at worst. The dump caught 3 puffs, not 50. A cloud in the player's face covers more.

## Sources
All read, all open to anyone.
- [TEK] ps2tek: clocks, cache, VU latencies, VIF codes, GS notes. https://psi-rockin.github.io/ps2tek/
- [JB] J. Lee, PS2 Graphics Synthesizer Fill Performance. https://jbit.net/PS2_Graphics_Synthesizer_Fill_Performance/
- [PCSX2] Source code: `Gif_Unit.h` (`Gif_Tag::setTag`), `Vif1_Dma.cpp`, `GS/GSLocalMemory.cpp` (page sizes).
  https://github.com/PCSX2/pcsx2
- [SONY] Press release of 2 March 1999 with the table of specifications, in Japanese.
  https://sonyinteractive.com/uploads/sites/5/2023/02/990302_4.pdf
- [SCEE] L. Lemarié, "Reaching for the Limits of PS2 Performance: How Far Have We Got?", 2003, slides of a talk: two
  years of performance analyser scans. https://retrocdn.net/images/8/81/HowFarHaveWeGot.pdf
