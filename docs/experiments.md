# Measuring a real console

No console has run this engine. `cost-model.md` and `outdoors.md` rest on assumed constants, and one session with a few
consoles may be all there is. This file fixes what is measured, how, and what would prove us wrong, **before** it happens.
`runtime/bench` is the program, `tools/bench.py` makes the disc and evaluates the results.

## Method
**An experiment** is a row of the registry: a quantity, its prediction, the lines on the screen it comes from, and the
conclusion that hangs on it. The hypothesis is always the same: *the median lies between low and high.* The predictions
are `cost.py`'s constants of 2026-12-23 (`bench.py registry` compares them) or numbers of `outdoors.md`. † marks ranges
made here, because the source gives one number or none; how is said below the table.

**Procedure.** Every test runs once to warm up, then 21 times (the drive: 5 to 8, the fight: 600 steps). Times are the EE's
cycle counter, from just before the DMA starts until the GS reports FINISH. Caches are emptied before, as
`renderer_draw` leaves them. A constant comes from the *difference* of two tests that differ in one thing: P01 and P02
draw the same 2,048 sprites, once in one page and once in two. So the cost of starting and noticing the end drops out.
What is timed on the EE and VU1 is the engine's own code, compiled with its flags.

**Statistics.** We report minimum, median and maximum and no mean: the errors are one-sided. If runs are independent,
the true median lies between minimum and maximum with probability 1 - 2 / 2^n: 94% for 5 runs, 99% for 8, all but certain
for 21. A difference or quotient gets the widest range that its parts allow (interval arithmetic), so its range is too wide
rather than too narrow. A few consoles are a few samples: the range for `cost.py` is the union over all of them,
and says nothing certain about models not measured.

**Outliers.** None is removed.
- *Interrupts* of the vertical blank would be counted, so they are off while a clock runs.
- *The television* reads the picture all the time and takes the GS's memory from the drawing. That is real and belongs in
  the time. Tests start at any moment of a field, so it shows as spread; E12 measures it by switching the output off.
- More than 10% between minimum and maximum of a GS or EE test: `bench.py` names it, and the console is measured again.
- *The drive* turns, so a seek ends anywhere in a turn. That spread is the result. A read that had to be repeated, or
  a sector that is not the one asked for (each carries its number), makes the disc's times of that run void.

**Refuted** is a prediction whose median lies outside its range. A *conclusion* falls only beyond "fails at". That is
the value at which the worst fight misses 33.4 ms, first with the other constants expected, then with all others high.
Between the two, the range is corrected and the conclusion stays.

**Order of events.** 1. Two runs on each console. If medians differ by more than 2% outside W, a third; all are kept.
2. Results are written into the last column. Predictions are not touched any more. 3. `cost.py` gets the new ranges.
4. Only then is E9 / E10 read: a whole frame, for which no constant was fitted, has to come out of the model with the measured
constants. If it does not, a formula is wrong and not a number, and the limits in `cost-model.md` are void.

## What PCSX2 can say
| It can support | It cannot support |
|---|---|
| The program runs to its end, twice with the same numbers, and draws what it should | Any time of the GS: it charges nothing for pixels and changes of page (P01 = P02). Nor of VU1, which it runs at once (9 cycles a triangle for 28) |
| The chain, the counts of triangles, batches and pages (E9's prediction is made from its GS dump) | Cache misses, FlushCache, the shared bus: it has none |
| The order of two versions of the same EE code, roughly | How long EE code takes. It is the *unit* of E2, nothing more |
| The disc boots and the right sectors arrive | The drive. Its times are PCSX2's own guesses, on which `outdoors.md` is built, so finding them again proves nothing |

**Seen before this table was written.** The program ran in PCSX2 first, so its numbers were known. No prediction was changed
for them. Without any cache miss, PCSX2 charges 661 EE cycles for a visible batch (expected here: 400), 188 for one left out (130), 621 for a triangle
tested (550), 1,998 for one cut (1,200) and 2,207 for a sprite (1,200). If its
count of instructions is about right, `cost.py` is too low there, and these five may be refuted upwards. With them the worst fight takes 13.1 ms instead of 11.9.

## Registry
**1. Decides the worst fight** (7.2 / 11.9 / 28.1 ms), by value of information. *Swing* is the most the total moves between
low and high, with the others all low, all expected or all high (`bench.py value`). These are all assumed constants above
0.5 ms.

| id | quantity | what, and the lines on the screen | low | expected | high | swing, ms | fails at | result |
|---|---|---|---|---|---|---|---|---|
| E1 | `page` | GS cycles for a change of page in the picture (P01, P02) | 4 | 12 | 40 | 11.06 | 125; 57 | |
| E2 | `sim_factor` | the fight's simulation, a step: console / PCSX2 (R01) | 1 | 2 | 4 | 5.10 | 14.6; 7.1 | |
| E3 | `texel_loads` | texture pages loaded for a triangle of R03 (R03, R04, P08, P09) | 0.1 | 0.3 | 0.6 | 2.66 | 13.7; 1.6 | |
| E4 | `page_texture` | GS cycles for a change of texture page; the model takes `page` (P08, P09) | 4 | 12 | 40 | 2.66 | as E1 | |
| E5 | `shared_buffer` † | loads for 64 pixels of a pair of lines when depth is on: 0 if picture and depth have a buffer each, 2 if they share one (F12, F13) | 0 | 1 | 2 | 2.64 |  | |
| E6 | `cut_test` | EE cycles for a triangle tested before cutting (C00, C03). Withdrawn: see E62 | 250 | 550 | 900 | 1.32 | 11,086; 3,481 | |
| E7 | `batch_seen` | EE cycles for a visible batch (C00, C01) | 250 | 400 | 700 | 1.22 | 8,302; 2,636 | |
| E8 | `part` | EE cycles for a part of a model, without its batches (C00, C05) | 1,500 | 3,000 | 6,000 | 0.75 | -; 37,600 | |

† 0, 1, 2 stand for `cost.py`'s 0.3, 0.4, 0.8 changes a triangle.
E3 is a lower bound if R03 is less than a tenth above R05: then VU1 and not the GS is the slowest stage.

**2. Tests of the whole model.** Counted in the frame that the last page shows; `FRAME` in `bench.py`.

| id | quantity | what, and the lines on the screen | low | expected | high | swing, ms |  | result |
|---|---|---|---|---|---|---|---|---|
| E9 | `frame_gpu` | ms from the start of the DMA to FINISH, a real frame of the fight (R03) | 3.35 | 4.28 | 12.23 | all |  | |
| E10 | `frame_build` | ms for building the same frame's chain, with the scene (R06, R08). Withdrawn: see E61 | 1.46 | 2.68 | 4.88 | all |  | |

**3. The other constants,** each below 0.5 ms.

| id | quantity | what, and the lines on the screen | low | expected | high | swing, ms |  | result |
|---|---|---|---|---|---|---|---|---|
| E11 | `sprite` | EE cycles for a sprite (C00, C06) | 600 | 1,200 | 2,400 | 0.31 |  | |
| E12 | `gs_other` | fill with the television reading the picture / without (K01, K02) | 1 | 1.05 | 1.15 | 0.30 |  | |
| E13 | `vif_vertex` | bus cycles for a vertex unpacked (V05, V06) | 1.5 | 3 | 4.5 | 0.30 |  | |
| E14 | `cut_made` | EE cycles for a triangle cut (C03, C04). Withdrawn: see E63 | 600 | 1,200 | 2,500 | 0.23 |  | |
| E15 | `figure` | EE cycles to pose and light a figure (R07, R08) | 5,000 | 10,000 | 20,000 | 0.20 |  | |
| E16 | `vu_white` | VU1 cycles for a triangle, white tint (V01, V02) | 28 | 28 | 30 | 0.10 |  | |
| E17 | `page_wide` | GS cycles for a change of page inside a shape 512 wide (F04, F06) | 4 | 16 | 115 | 0.08 |  | |
| E18 | `flush_cache` | EE cycles for FlushCache with all lines changed, and reading them again (M08) | 3,000 | 9,000 | 20,000 | 0.06 |  | |
| E19 | `batch_culled` | EE cycles for a batch left out (C00, C02) | 60 | 130 | 250 | 0.06 |  | |
| E20 | `vu_batch` | VU1 cycles for a batch besides its triangles (V01, V02) | 30 | 30 | 45 | 0.04 |  | |
| E21 | `vu_tinted` | VU1 cycles for a triangle, other tints (V03, V04) | 37 | 37 | 39 | 0.04 |  | |
| E22 | `rect` | EE cycles for a rectangle (C00, C07) | 40 | 80 | 160 | 0.03 |  | |
| E23 | `gif_qword` | GS cycles for a quadword (U01) | 1 | 1 | 1.2 | 0.01 |  | |
| E24 | `vif_batch` | bus cycles for a batch besides its vertices (V05, V06) | 4 | 8 | 16 | 0.00 |  | |
| E25 | `upload_mb_s` | MB/s of texture into the GS (U03) | 1,180 | 900 | 600 | 0.00 |  | |
| E26 | `setup` | GS cycles for a textured, shaded triangle without a pixel (T12, N01) | 2 | 5 | 9 | 0.00 |  | |
| E27 | `setup_sprite` | GS cycles for a sprite without a pixel (T15, N01) | 1 | 4 | 8 | 0.00 |  | |

**4. What the model takes for granted.** For a ratio "no effect" is predicted; 5% are allowed for measuring (†).

| id | quantity | what, and the lines on the screen | low | expected | high | swing, ms |  | result |
|---|---|---|---|---|---|---|---|---|
| E28 | `page_down` | as E1, to the page below (P01, P03) | 4 | 12 | 40 |  |  | |
| E29 | `page_far` | as E1, to a page elsewhere (P01, P04) | 4 | 12 | 40 |  |  | |
| E30 | `wait_matrix` | EE cycles that a new matrix lets VU1 wait (V01, V08) | 216 | 432 | 648 |  |  | |
| E31 | `wait_texture` | the same for a new texture (V01, V09) | 648 | 864 | 1,080 |  |  | |
| E32 | `cell_textured` | GS cycles for a textured cell of 4 x 2 (B01) | 1 | 1 | 1.05 |  |  | |
| E33 | `cell_flat` | the same untextured, 8 x 2 (F03) | 1 | 1 | 1.05 |  |  | |
| E34 | `bilinear` | fill with bilinear filter / without (B01, B02) | 1 | 1 | 1.05 |  |  | |
| E35 | `blend_depth` | fill with blending and depth test / without (B02, B05) | 1 | 1 | 1.05 |  |  | |
| E36 | `tag` † | bus cycles for a DMA tag; the model has it inside `vif_batch` (D01, D02) | 4 | 8 | 16 |  |  | |
| E37 | `clocks` | a field in EE cycles / what 294.912 MHz gives (N00) | 0.999 | 1 | 1.001 |  |  | |
| E38 | `cache_line` | EE cycles for a line from memory, in random order (M01) | 8 | 40 | - |  |  | |
| E39 | `ee_beside_dma` | reading memory while VIF1 takes all it can / alone; the model ignores the shared bus (S02, S04) | 1 | 1 | 1.05 |  |  | |
| E40 | `dma_beside_ee` | the DMA beside the reading EE / alone (S01, S03) | 1 | 1 | 1.05 |  |  | |
| E41 | `ee_beside_frame` | reading memory while a real frame is drawn / alone (R12, S04) | 1 | 1 | 1.05 |  |  | |
| E42 | `fog` | GS cycles that fog adds to a triangle; for outdoors.md, which has no number (T12, T14) | - | - | - |  |  | |

**5. What the test of VU1's program takes for granted (`vu1.md`).** Added on 2026-12-23, after the rest; nothing had run on a console. Low and high are
the values for which the program is still right, so outside them the program is wrong and not only slow.

| id | quantity | what, and the lines on the screen | low | expected | high |  | fails at | result |
|---|---|---|---|---|---|---|---|---|
| E53 | `vu_wrong` | words of 48 batches that `world.vsm` leaves in VU1's memory and that are not the PC's, beyond rounding (A11 to A14) | 0 | 0 | 0 |  | 1 | |
| E54 | `vu_q` | pairs from DIV until Q is new (A01) | 7 | 7 | 8 |  | 6; 9 | |
| E55 | `vu_mac` | pairs from SUB until FMAND sees its flags (A02) | 3 | 4 | 5 |  | 2; 6 | |
| E56 | `vu_clip` | pairs from CLIP until FCGET sees its flags (A03) | 1 | 4 | 6 |  | 7 | |
| E57 | `vu_vf` | cycles until a sum can be used by the next (A04, A05) | 1 | 4 | 7 |  | 8 | |
| E58 | `vu_load` | cycles until a loaded value can be used (A05, A06) | 1 | 4 | 4 |  | 5 | |
| E59 | `vu_rounding` | share of words that differ at all; a console's multiplier need not round as the model's (A11 to A15) | - | - | - |  |  | |

**6. Added for outdoors.** On 2026-12-23, after PCSX2 had given 2,080 for E60.

| id | quantity | what, and the lines on the screen | low | expected | high |  | fails at | result |
|---|---|---|---|---|---|---|---|---|
| E60 | `part_called` | EE cycles for a part or object wholly on the screen, however many batches it has (C00, C10) | 1,500 | 3,000 | 6,000 |  | 5,530: 160 objects take 3 ms | |
| E61 | `frame_build` | ms for building the frame of E9, with the scene (R06, R08); parts are called and triangles sorted | 1.17 | 2.11 | 3.90 |  |  | |
| E62 | `cut_test` | EE cycles for a triangle that is looked at and need not be cut (C00, C03) | 150 | 280 | 450 |  |  | |
| E63 | `cut_made` | EE cycles more for one that is cut (C03, C04) | 775 | 1,600 | 3,200 |  |  | |

**7. Added for packed files.** On 2026-12-24, after PCSX2 had given 4.8 for E64 and 1.00 for E65 (`packing.md`).

| id | quantity | what, and the lines on the screen | low | expected | high |  | fails at | result |
|---|---|---|---|---|---|---|---|---|
| E64 | `unpack` | EE cycles for a byte of Kilnlight's room, unpacked 8 bytes at a time (L02) | 5.2 | 6.2 | 8.5 |  | 11.6: more than half the time of reading it packed at 5.5 MB/s | |
| E65 | `unpack_mmi` | the same with runs of 64 bytes and more copied 16 at a time, as a share of E64 (L02, L03) | 0.93 | 1.00 | 1.10 |  | below 0.90 it would go into the engine | |

**A prediction is never rewritten.** When the program it is about changes, its row is withdrawn with its numbers, and a new
row gets a new number. E10, E6 and E14 were withdrawn on 2026-12-23, before any console had run: the engine calls the batches
of whole parts and sorts triangles before it cuts them. PCSX2's numbers for the new program (268 for E62, 2,422 for E63)
were known when E61 to E63 were written. E10 had been overwritten for an hour; it is as it was again.

E53 speaks for the inputs tried, on this console. If it is 0 and one of E54 to E58 is outside, the proof's rule was too strict; if
it is not 0 and all are inside, a rule is missing. A probe that reads neither the old nor the new value gives 99.

**6. The drive** (`outdoors.md`). Swing: of the 3.5 s for three new cells at 95% (6.0 MiB, three seeks); 11.9 s are allowed.

| id | quantity | what, and the lines on the screen | low | expected | high | swing of 3 cells at 95% | fails at | result |
|---|---|---|---|---|---|---|---|---|
| E43 | `disc_inner` | MB/s near the inner edge (W01) | 1.385 | 2.1 | 5.54 | 3.4 s | 1.60: the worst 5 cells late; 1.15: 95% uses over half the time | |
| E44 | `two_streams` | ms to read 1 MiB and then 64 KiB 1 GiB away (W23) | 440 | 845 | 1,470 |  | sound every second leaves too little | |
| E45 | `seek_1024` | ms, seek of 1 GiB (W15) | 120 | 160 | 333 | 0.6 s | - | |
| E46 | `seek_full` | ms, seek over the whole disc (W16) | 120 | 160 | 333 | 0.6 s |  | |
| E47 | `seek_128` | ms, seek of 128 MiB (W14) | 120 | 160 | 333 | 0.6 s |  | |
| E48 | `seek_27` | ms, seek of 27 MiB (W13) | 35 | 40 | 160 |  |  | |
| E49 | `seek_8` | ms, seek of 8 MiB (W12) | 35 | 40 | 160 |  |  | |
| E50 | `disc_outer` | MB/s near the outer edge (W03) | 2.77 | 5.5 | 5.54 |  |  | |
| E51 | `ee_beside_disc` | reading memory while the drive reads / alone (W21, W22) | 1 | 1 | 1.05 |  |  | |
| E52 | `disc_middle` | MB/s in the middle (W02) | - | - | - |  |  | |

† for all of table 6. `outdoors.md` gives 2.1 and 5.5 MB/s, seeks of 120 to 160 ms and 35 to 40 within 29 MB, and calculates with the slower ones.
Low and high for the speed: a DVD at 1x, and the outer speed everywhere if the drive keeps its data rate. Outer: 2x to 4x. A long seek's high is the
333 ms ps2tek gives for starting and seeking. A short one's high is a long one, if the border of 29 MB is wrong. E44 is two seeks and
the data at these speeds. E43 must also be slower than E50, or packs lie at the wrong edge.

## Without an experiment
| Assumption | Why |
|---|---|
| `uneven`, how much the stages wait for each other (0.46 ms) | cannot be separated on a console; it is part of E9 |
| `vu_strip` | the program does not exist |
| 25 batches cut, 3 screens of smoke, the simulation's 1.7 ms in the worst fight | amounts, not speeds: counted in PCSX2 or on the PC. R24 and R20 give them for one frame |
| Pages changed by a triangle, 0.6 to 1.0 | counted from a dump; E5 decides which count is right |
| Sound and speech in the time the drive has left | the mixer does not stream yet; E44 is the cost of one round |
| T1 of `proofs.md`: from the field interrupt to the exchange of pictures takes less than the blank, 1.4 ms | the bench has no loop like the engine's; the engine could time itself |
| T3 of `proofs.md`: a new `DISPFB` counts at once, not from the next field | the program cannot see it; a film of the screen could, with pictures exchanged in the middle of a field |
| A pressed disc | we can only burn. A DVD-R may read slower or with retries; for a disc a player burns that is the right case |
| Worn drives, heat, all other models | a few consoles do not tell |

## The session
Time for one console: about ten minutes. No controller, no memory card.

1. **Make it.** `python tools/bench.py data`, build `runtime/bench`, `python tools/bench.py image`. Burn `build/bench/bench.iso` (4.4 GB) to a
   DVD-R as an image, slowly, and verify it. Keep `build/bench/pcsx2.txt`: E2 needs this very build's numbers (line Z02).
2. **Start it.** The console must be able to boot burned discs. If it cannot, start `build/bench/bench.elf` by whatever starts
   homebrew there: everything but W is measured, for the program carries its data.
3. **Wait** until pages appear, under 3 minutes. If "MEASURING x" stays longer, photograph that: x is the group that hangs.
4. **Photograph every page,** and the model's name on the console's label. Pages change after 8 seconds and come round again; the last is a picture of the fight,
   which must look as in PCSX2.
5. **Once more** from a cold start.
6. **Type** the lines into a text file, one for each run, and `python tools/bench.py read file.txt`. The last two digits of a line reveal every single wrong
   digit and every swap of neighbours. `bench.py compare a.txt b.txt` puts runs side by side.
