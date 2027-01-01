# The program on VU1

`runtime/vu1/world.vsm` transforms, projects and tints up to 72 vertices (24 triangles) and hands them to the GS.
`tools/test_world_vsm.py` runs it in a model that counts cycles and stops at every hazard.

| Cycles | Before | White tint | Other tints | People |
|---|---|---|---|---|
| A triangle | 102 | 28 | 37 | 40 |
| A batch besides | 23 | 30 | 30 | 28 |
| A vertex in a full batch | 34.3 | **9.75** | **12.75** | **13.72** |
| A full batch | 2,471 | 702 | 918 | 988 |
| The smallest batch, 3 vertices | 125 | 58 | 67 | 68 |

The old and the new program give the same bits in everything that the GS reads. Words it ignores differ: the fourth of
the position at a triangle's first two corners, and the fourth of every texture quadword. With a white tint the old one
multiplied colours by 1.0 and the new one copies them. After any change to `world.vsm` run `python tools/vu1_breaks.py`: see *How we know*.

The rooms have a white tint, so they take the fast loop; lit parts of models take the other one. The figures come from
the model, not from a console.

**Whole numbers.** What comes from a file has its places and texture coordinates as whole numbers of 16 bits (`format/room.md`): 1,088 bytes for a full batch instead of 1,776. The VIF
makes them 32 bits wide and adds the batch's beginning to the places. `packed_start` at pair 166 multiplies the matrix by the step and takes the loop `packed`, 34 cycles for a triangle, or
`packed_tinted`, 43; that is 11.81 and 14.81 cycles a vertex in a full batch, against 9.75 and 12.75. The six cycles more are the six `itof0`; the upper half has no free slot here either.
The texture's *whole* stands where the other loops have their 1, because the GS only looks at S / Q. In 14,000 triangles, a heavy picture of the town, that is 84,000 cycles: 0.28 ms.
What the VIF takes for adding is not in it, and no console has measured that. The results of all programs begin at quadword 218, one later than before: a packed batch fills 218, and
the VIF may fill a buffer while the GIF still reads what lies behind it.

**People** have a loop of their own, `people`, and a start of their own, `people_start` at pair 98, where `MSCAL` in their packets begins (`PEOPLE_PROGRAM` in
`skin.h`; the test looks that they agree). It is the loop for tints with one instruction more a vertex: the tint times the w of the
position, which is how bright the EE found the point. The matrix never sees that w, because the transform adds its last column times
VF00's 1. For 1,200 triangles that is 3,600 cycles more, less 2 a batch: 0.012 ms.

## How we know
`tools/test_world_vsm.py` runs the program in a model of VU1 that counts cycles, on batches at random of every size, and compares each word with the plain definition, bit for bit.
`tools/vu1_breaks.py` asks whether that test is good enough: it breaks every instruction of all eight programs in up to four ways, one at a time. Each broken program runs beside the
right one with arithmetic that means nothing: a sum, a product, a quotient is then only a number that hangs on what goes in. If the graphics chip still gets the same words after as many
cycles, both compute the same expressions, whatever the numbers are, and the break is harmless. If not, the test has to notice it; else it has a hole, and the tool fails.
What cannot be seen in a picture stands with its reason in `tools/vu1_breaks.txt`, which the tool writes when nothing is open. Its first whole run (2026-12-30: 6,284 breaks, two and a half minutes) found
the test too weak in five ways, and the program right.

In the same way it asks how late results may be. Each rule was changed alone; the table says with how many cycles a program is still right.

| Rule | Number | rooms with floats, with and without haze | people | whole numbers | from |
|---|---|---|---|---|---|
| VF: an arithmetic result can be read; a reader waits | 4 | 1-7 | 1-12 | 1-4 | T; P `VUops.cpp` 331 |
| LOAD: the same for LQ | 4 | **1-4** | 1-12 | 1-5 | T; P 331, 2405 |
| ILW: an integer that was loaded; a reader waits | 4 | 1-12 | 1-12 | 1-12 | T; P 2479 |
| Q: a quotient; nobody waits | 7 | **7-8** | 3-8 | 7-12 | T; P 2321 |
| CLIP: its flags; nobody waits | 4 | 1-6 | 1-6 | 1-5 | T; P 331 |
| MAC: sign and zero flags; nobody waits | 4 | 3-5 | 1-12 | 3-5 | T; P 331 |

12 is the most that was tried. T is [ps2tek](https://psi-rockin.github.io/ps2tek/#vupipelining), P is [PCSX2](https://github.com/PCSX2/pcsx2/tree/b228a032bc421df62c2179eac2a9191d75e834aa/pcsx2)
at commit b228a03. No console has said so yet; the measuring disc asks for them (E53 to E59 in `experiments.md`). Taken for granted without a number: both halves of a pair read before either writes; the
accumulator and integers are there in the next cycle; one pair still runs after a branch and after the end.

Until 2026-12-30 the two oldest loops, 98 of 988 pairs, were also proved with Z3. It found no fault in the program. The first column of the table is the one it had found, number for number. What went
with it is the word *every*: two expressions that differ could give the same number by chance, one time in eight million for each number, and four batches have to agree.

## What limits it
VU1 starts one upper instruction (arithmetic) and one lower (loads, stores, division, integers) in each cycle.

| Slots for a triangle | Upper | Lower |
|---|---|---|
| Transform 4, clip 1, divide uv and position by w 2, to screen 1, to integer 1 | 3 x 9 | |
| Screen offset into ACC, once for all three | 1 | |
| Load position, uv, colour; store the three results | | 3 x 6 |
| Division | | 3 |
| Drop the triangle or not | | 3 |
| Two pointers, branch | | 3 |
| **White tint** | **28 of 28** | 27 of 28 |
| Colour to float, times tint, to integer | 3 x 3 | |
| **Other tints** | **37 of 37** | 27 of 37 |
| Tint times the point's light | 3 | |
| **People** | **40 of 40** | 27 of 40 |

Both loops are as short as these instructions allow: the upper half has no free slot. The divider is busy for 21 of 28
cycles and does not limit. To go lower, instructions have to disappear, and with a white tint from both halves.

## The schedule
A triangle takes 54 cycles from its first load to its last store, but a new one starts every 28. So each round finishes one
triangle and starts the next. For one triangle, in the loop for white tint (the second round begins at 28):

| Cycle | Vertex 0 | Vertex 1 | Vertex 2 |
|---|---|---|---|
| Load position | 0 | 2 | 15 |
| Transform | 4-7 | 16-19 | 22-25 |
| Start 1 / w | 11 | 23 | 31 |
| Position / w, uv / w | 26, 27 | 31, 37 | 39, 41 |
| Clip | 28 | 29 | 30 |
| To screen | 38 | 40 | 43 |
| To integer | 42 | 49 | 48 |
| Store uv, colour, position | 38, 49, 46 | 41, 44, 53 | 45, 50, 52 |

- **ACC** holds a half-finished transform or the screen offset, never both. Four stretches take turns: three transforms
  and one for all three "to screen".
- **Q** is not waited for. Each quotient is read between 8 cycles after its division and 6 after the next one.
- **Clip flags** are read once, at 36: 6 cycles after the last `clipw`, before those of the next triangle.
- **The first and the last triangle.** The code before the loop loads the constants and does the first half of the first
  triangle in the gaps. The last round does the first half of a triangle that is not there. It stores nothing of it, so no
  code is needed after the loop, and any multiple of 3 works.
- **White or not** is decided once a batch, from the MAC flags of tint - 1. Nothing sets those flags in the two pairs after
  it, so the answer is right whether they take 3, 4 or 5 cycles.

The order was found with a constraint solver (OR-tools CP-SAT) from the slots and distances above, with one cycle to spare
wherever a value changes without a wait. It proved 27 cycles the least before these loops. The distances are what the
test checks, so a change by hand is safe if the test passes.

## What comes next
**The GIF.** Three quadwords a vertex at 2 cycles each are 6 cycles a vertex, and the VIF writes three quadwords a vertex
into VU memory too. VU1's 9.75 is still the most, but no longer by far. A full batch is sent in 434 cycles and
the next one takes 702, so `XGKICK` waits only if the GS holds up the GIF.

**Other layouts, on paper.** Nothing of this is built. *r* is the vertices sent for a triangle, *u* the different vertices a
triangle needs in its batch. Neither has been measured on our rooms; seams in texture and colour raise both.

| Layout | Triangles in a buffer of 508 | Slots that decide | VU1 cycles a triangle | GIF cycles a triangle |
|---|---|---|---|---|
| List, now | 24 (28 fit) | upper 28 | 29.3 | 18 |
| Strips, r = 1.2 | 70 (84 vertices) | lower 11 a vertex | 13.6 | 7.2 |
| Strips, r = 1.5 | 56 (84 vertices) | lower 11 a vertex | 17.0 | 9 |
| Indexed list, u = 0.65 to 1 | 43 to 39 | lower 8 a corner, then upper 9.3 a vertex | 31 to 34 | 18 |
| Indexed strips, r = 1.2, u = 0.65 to 1 | 86 to 73 | lower 9.3 a corner, then upper 9.3 a vertex | 18 to 21 | 7.2 |

- **Strips** are worth it: half of VU1's time and of the GIF's, and half the bytes. A strip decides at every vertex
  whether to draw, not once in three, so the lower half becomes the limit: 7 for data and division, 3 for the
  decision, 1 for the loop. Where a new strip starts, two vertices must not draw. That bit has to come with
  the data or from repeated vertices, which count in *r*.
- **An index** does not pay here. Fetching an index, three loads and three stores for each corner cost as much as
  computing the vertex again. It would pay with dearer vertices, such as skinning on VU1.

**Smaller steps without a new layout,** which need changes on the EE as well:
- Batches that lie wholly inside the limits (`view_leaves` says so already) need no clip test: 25 cycles a triangle
  instead of 28, in a loop of their own. With strips it also frees the 3 lower slots of the decision: about 8.3 a vertex.
- A matrix scaled by 2047, with the same scale for the depth, makes "divide by w" and "to screen" one instruction: 34
  instead of 37 with a tint, at most one less without. The depths change a little, and the near plane of what is held.
- Larger batches gain little: 84 vertices instead of 72 save 0.06 cycles a vertex.

## Outdoors haze

Outdoors only, when the one switch `HAZE_ON` in `runtime/core/haze.h` is on (default), batches
farther than 2,048 units (about 28 m) use appended haze entries and loops in `world.vsm`; the old 280 pairs remain byte-for-byte
at `base`. Haze writes `XYZF2` tags with the PRIM fog bit and puts
`F = clamp(b + a*w, 0, 255)` in the fog byte; `a`/`b` live in constant 4.w/5.w, constant 6 is
`[255,0,16,0]` and qwords 500/501 hold the two blend tag constants. The depth scale/offset are
multiplied by 16 in VU setup so `XYZF2`'s 24-bit Z at bits 68..91 equals `XYZ2`'s numeric Z for
drawn corners; the ADC bit remains at bit 111. The loops add 12 cycles per triangle (white 40,
tinted 49, people 52, packed 46, packed_tinted 55) and a 12-cycle entry setup; a wholly-near
batch stays on the old loop with today's cycles. Additive batches use `FOGCOL=black`; other haze
geometry uses the colour of the hour's low sky from `day_haze_color()`. 14,000 hazed triangles cost at
most 0.593 ms more in the model. Note that `dvp-as` spells the move-to-integer instruction `mtir VI12,VF22w` rather than `vmtir.w VI12,VF22`.
