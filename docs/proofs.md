# The frame protocol, model checked

A TLA+ model of how a frame gets from the main processor to the screen, checked with TLC. **Nothing here is a proof.** TLC
visited every state of a finite model; what that says about the code depends on the assumptions and the link below.

    python proofs/tla/run.py              every model there is, the deeper runs aside: 141 runs on 1 January 2027, two threads
    python proofs/tla/run.py --show W-2   a counterexample, step by step
    python proofs/tla/run.py --deep       longer queues, more pieces

`proofs/tla/Frame.tla` is the module of the frame. A `.cfg` stands for each of three ways to run the main processor, and `run.py`
changes lines in it. It fetches TLC (release 1.8.0 of tlaplus/tlaplus) into `build/tools` and compares its SHA-256.

## Result
- **It found a fault, now corrected** (A-2). `renderer_start` showed `frame_address[0]`, and `back` starts at 0, so the first
  frame was cleared and drawn in the picture on the screen: one torn picture each time the program started. The trace has 8
  states: build, flush, start, and the GS clears what is being shown. Now the other picture is shown first (A-1).
- **It found a wait that held by luck of time only** (H-2): a chain could begin while the last words of a texture were on
  their way. `begin()` now waits with `FLUSHA`, which costs nothing when nothing is on its way (H-3).
- For the code as it is every property below holds in the model (A-1, A-4, H-3).
- Both plans of cost-model.md hold too: the chain in pieces (B) and two frames side by side (C), with a change of room while
  the GPU draws. Each wait they need is listed below, with a run that fails without it.
- Two assumptions about time and display carry the result, and the code does not check them: T1 and T3 below.

## The machine, for who does not know it
Six units work at once and share memory without locks.

| Unit | Does | Waits for |
|---|---|---|
| EE, the main processor | writes a *chain*: a list of commands and references to vertices | what the code tells it to |
| DMA channel | reads the chain from memory, not from the EE's cache, into a FIFO | room in the FIFO |
| VIF1 | takes the commands in order: unpacks a *batch* of vertices, starts VU1, passes registers to the GS | VU1 before a start (`MSCAL`) or `FLUSHE`; VU1 and its output before `FLUSH` |
| VU1 | turns a batch into triangles in its own memory, then sends them (`XGKICK`) | the send before |
| GIF and GS | pass on one packet at a time; draw in that order; raise FINISH when told | |
| Screen | reads one of two pictures 50 or 60 times a second, and interrupts the EE when a field ends | |

VU1's memory has two buffers, each an input and an output. While VU1 works on one, the VIF fills the input of the other and
the GIF may still read its output. A picture is *torn* when it is changed while it is shown, or exchanged in the middle.

## What is checked
| Property | Says |
|---|---|
| `NoOverlap` | nothing is written while another unit reads or writes it, or may still read it: chain, room, VU1's inputs, outputs and constants, textures, both pictures |
| `Coherent`, `StartedOnce` | the DMA reads what was written for this frame, written back from the cache; a running channel is not started |
| `RightInput`, `RightOutput` | VU1 gets the batch and the constants that stand before its start in the chain; the GIF sends that batch |
| `InOrder`, `RightRegisters` | the GS draws in the chain's order, each batch with its texture, into the right picture |
| `FlipInBlank`, `Whole` | pictures are exchanged only between two fields, and the one shown is complete |
| `OneAfterAnother` | the pictures shown are frames 0, 1, 2 .. with none left out |
| `GoesOn` | there is always another flip. With the line above: every frame built is shown |

*Fairness*, for `GoesOn` only: each unit goes on when it can (weak), and each chain ends (strong, on `DmaFinish`).

## Runs that hold
| | EE | States | |
|---|---|---|---|
| A-1, A-4 | waits for its frame, as now | 122,127; 96,462 | safety, then `GoesOn` |
| A-3 | the same | 122,127 | as it was before the correction, from the second picture on |
| B-1, B-2 | sends pieces while it builds | 780,082; 326,471 | three pieces; two pieces without rooms for `GoesOn` |
| C-1, C-2 | builds n+1 while n is drawn | 553,757; 414,737 | |
| H-3 | waits | 122,591 | A-1 without assumption T2, with `FLUSHA` in `begin()`, as now |

## What each plan needs
Each line was left out alone; all others stayed. So no line can go, and together they suffice, in the model.

**In pieces** (B)

| Needed | Without it |
|---|---|
| Write back the cache before each start | P-1: the DMA reads a piece that only the cache holds |
| Start only when the channel is idle | P-2: the second piece is started while the first is read |
| Each piece has its own `end` tag before it is started | P-3: the DMA runs on into the piece being built |
| After the build, send what still waits | P-4: the EE waits for a FINISH that was never sent |
| FINISH in the last piece only | P-5: the flag is up after the first piece, while more is still drawn into the picture |
| Wait for the DMA (P-7) and for FINISH (P-6), clear old signals (P-8), as now | as W-11, W-2, W-3 |

**Side by side** (C)

| Needed | Without it |
|---|---|
| Write back the cache before the start | S-1 |
| Wait for the DMA and then FINISH of frame n before showing it | S-2: a room is loaded although the DMA has not read the `end` tag. S-3: the picture is shown while it is drawn |
| Wait only if something is being drawn (`drawing`) | S-4: the first frame waits for ever |
| Clear old signals, then wait for a field | S-7: exchanged in the middle of a field |
| `renderer_idle()` before a room is loaded | S-5: the chain and packets are overwritten while the DMA reads them |
| ... and it shows the last picture | S-6: the first frame of the new room is drawn into the picture on the screen |

The start of n+1 comes after the flip by construction; no second set of anything is needed but the two chains and pictures that exist.

## Mistakes in the code as it is
Shortest counterexamples; TLC searches breadth first with one thread here.

| | Mistake | Found by | States in the trace | What happens |
|---|---|---|---|---|
| W-1 | `FlushCache` forgotten | `Coherent` | 4 | the DMA starts on a chain that only the cache holds |
| W-2 | only `dma_channel_wait`, no `draw_wait_finish` | `NoOverlap` | 17 | the DMA has delivered everything, two fields pass, and the picture is shown while the GS still clears it |
| W-3 | `PollSema` forgotten | `FlipInBlank` | 24 | the frame took longer than two fields, so an old signal lets the EE exchange the pictures in the middle of one |
| W-4 | `back ^= 1` forgotten | `NoOverlap` | 31 | the second frame is cleared in the picture just shown |
| W-5 | no `FLUSH` before registers | `InOrder` | 25 | a new texture reaches the GS while VU1 still computes the batch before it |
| W-6 | no `FLUSHE` before constants | `NoOverlap` | 25 | the next matrix is written while VU1 reads the last one |
| W-7 | `OFFSET` counts the input but not the output | `NoOverlap` | 24 | the second batch is unpacked over what VU1 is writing |
| W-8 | `UNPACK` without the TOPS bit | `NoOverlap` | 24 | the second batch is unpacked over the first, which VU1 is reading |
| W-9 | `XGKICK` moved before the last store | `NoOverlap` | 23 | the GIF reads an output that VU1 is still writing |
| W-10 | `draw_wait_finish` called twice | `GoesOn` | 22 or 23, then a loop | the second call waits for ever; fields come and go |
| W-11 | no `dma_channel_wait` | `NoOverlap` | 24 | FINISH came, two fields pass, a room is loaded, and the DMA has still not read the `end` tag |

W-11, S-2 and P-7 need a DMA that leaves one tag unread for two fields. On a console that will hardly happen; the call costs
nothing and makes the argument independent of it.

## Assumed about the machine
Read in public sources only: [TEK] ps2tek, [PCSX2] its source at b228a03, [SDK] ps2sdk's source at eea1c68. An emulator's source shows what
runs games, not what the hardware guarantees. No console has run this code.

| Fact | Source |
|---|---|
| The DMA does not see the EE's cache; `FlushCache(0)` writes all of it back | [TEK] "Cache Coherency"; [SDK] `kernel.h` |
| A channel's busy bit falls when the `end` tag has been read. Up to 16 quadwords may still lie in the VIF's FIFO | [SDK] `dma.c`; [TEK] DMA tags; [PCSX2] `Vif.h`, FQC |
| `MSCAL`, `FLUSHE`, `FLUSH`, `FLUSHA`, `DIRECT` wait as in the table above | [TEK] "VIF Commands"; [PCSX2] `Vif_Codes.cpp` |
| `MSCAL` gives VU1 the buffer just filled and turns to the other | [TEK] DBF; [PCSX2] `vuExecMicro` |
| `XGKICK` sends while VU1 goes on; a second one waits for the first | [TEK] "XGKICK Pipeline" |
| One path to the GS at a time; VU1's goes first, then the VIF's, then uploads | [TEK] "Graphics Interface" |
| FINISH is a flag that stays until cleared, and `graph_set_mode` clears it at the start | [SDK] `draw.c`, `graph_mode.c` |
| FINISH is raised only after all before it has been *drawn* | no source says it so plainly. [PCSX2] `Gif_Unit.h` raises it when no path is busy; ps2sdk's own programs rely on it |

**About time.** The model has no clock. Three things had to be assumed; each run drops one:
- **T1** (H-1): from the interrupt to the new `DISPFB` takes less than the blank, which is 22 lines or 1.4 ms on NTSC and 26 on PAL
  ([TEK] timers). Only interrupts can come between, and it is little code; nobody measured it. Without T1: a torn picture.
- **T2** (H-2), needed no more, for the plans neither if they keep `begin()`: what an upload leaves in the GIF's FIFO, at most 16 quadwords ([TEK]), is gone before the first chain. `send` waits only for
  the DMA, and `FLUSH`, which stood in `begin()`, does not wait for uploads. Building the packets of a whole room lies in between, so it held by a wide
  margin, but by time alone. B and C were run with T2, not with `FLUSHA`.
- **T3** (H-4, H-5, H-6): a new `DISPFB` counts at once. No public source for this was found. If it counted from the next field on, the EE would
  draw into a picture still shown, in all three variants. A console decides it: exchange pictures in the middle of a field and look.

## Model and code
By hand, not generated. The actions are in `Frame.tla` in this order.

| Action | Code |
|---|---|
| `Top` | `main.cpp`, the loop: `load` or `renderer_draw` |
| `LoadEnds` | `main.cpp` `load`: `region_reset`, `disc_read_room` |
| `UploadEnds` | `renderer.cpp` `renderer_load`: `upload_textures`, `build_packets`, new `chains`, `shown_at = fields` |
| `BuildEnds` | `chain.cpp` `chain_build` (B: a piece of it) |
| `Flush`, `Flushed` | `renderer_draw`: `FlushCache(0)`, `dma_channel_send_chain` |
| `WaitDma`, `WaitFinish` | `renderer_draw`: `dma_channel_wait`, `draw_wait_finish` |
| `Drain`, `WaitField`, `Flip` | `renderer_draw`: `PollSema`; the `WaitSema` loop; `graph_set_framebuffer_filtered` to `back ^= 1` |
| `Rest`; `StartBeside` | not written yet: cost-model.md, "In pieces"; "Side by side" |
| `DmaBegin`, `DmaConstants`, `DmaRegister`, `DmaBatch`, `DmaFinish`, `DmaEnd` | `chain.cpp`: `begin`; `constants`; `use_texture` and `mode`; `Writer::ref` and `Cutter::flush`; `finish`; `Writer::end` |
| `VifDirect` | `chain.cpp` `Writer::registers`: `FLUSH`, `DIRECT` |
| `VifConstants` | `chain.cpp` `constants`: `FLUSHE`, `UNPACK` to 0-7 |
| `VifUnpacked`, `VifMscal` | `chain.cpp` `vertices`: `UNPACK` with `FROM_TOP`, `MSCAL`; `program_build`: `BASE` 8, `OFFSET` 508. `MSCNT` is not used |
| `VuComputed`, `VuKick` | `world.vsm`: `xtop` to the last store; `xgkick`, then the end |
| `Path1..`, `Path3..`, `GsDraws` | hardware |
| `FieldEnds`, `FieldBegins` | `renderer.cpp` `on_field`; hardware |

**Not in the model:** time in cycles, so also the distances inside `world.vsm` (`tools/test_world_vsm.py` checks those); sizes and addresses (invariants.md 2);
the upload of VU1's program at the start; `stop()`; sound, which shares no memory with the above. It has its own small protocol, the flag `sending` in
`sound.cpp`, which was read but not modelled.

## How far small numbers carry
- **Frames: any number.** They are counted modulo 4 (C: 5). `Window` says that no unit ever holds a number as old as the one that would be
  confused with a new one. A number grows old one frame at a time, so it would have to break `Window` first.
- **Chains: any length and order.** The model chooses the next command when the DMA reads it, without limit. Nothing the EE does depends
  on the choice, so this is the same as choosing while building. The order is only bound to `begin` first, `finish` last, and constants and a
  register before a batch.
- **Vertices, matrices, textures: one token each.** No unit decides by their value when to go on. Versions of constants and registers are one bit, enough because
  only the last one can be mistaken for the next.
- **States that differ in names only** (frame numbers, the two pictures, the two buffers, the bits) are visited once, by TLC's `VIEW`. D-1 visits them
  all and agrees. `GoesOn` is checked without `VIEW`.
- **Queues: only checked up to a bound.** The table uses one command in the VIF's FIFO and two packets waiting in the GS (`GoesOn` and B-1: one).
  The hardware holds more of small commands. `--deep` goes to three and three (D-4). We know no reason why more should matter, and have no argument that it does not.
- **Pieces: only checked up to a bound,** three (D-7: four). The plan has about eight.

| Deeper runs, all hold | States |
|---|---|
| D-1: A-1 without `VIEW` | 2,723,651 |
| D-2: `EachIsShown`, frame by frame: each frame built is shown; no rooms | 482,348 |
| D-3, D-5: two commands in the FIFO; waits, side by side | 303,749; 1,377,605 |
| D-4: three commands in the FIFO, three packets in the GS | 1,512,383 |
| D-6, D-7: pieces with two packets in the GS; four pieces, no rooms | 2,137,059; 841,189 |
| D-8: `FLUSHE` in place of `FLUSH` before registers | 122,127 |

D-8 says that the weaker wait was not refuted: VU1's output goes to the GIF before the VIF's registers do. That leans on the GIF's order alone; it is no advice to
change the code. Every action occurs in the runs that hold, but for the mistakes and the other variants' own steps (seen with TLC's `-coverage`).

## Aimed fire
`proofs/tla/Aim.tla`, `run.py --only V-`, a minute and a half. The states of the mode that L2 opens (`runtime/play/aiming.cpp`), with whatever else can happen between two
pictures: enemies die or step behind something, the weapon cannot shoot or is another one, agility falls, a box opens, the player dies and is put back.
Written after the design and before most of the code; two holes that a reader had found in the design show as short counterexamples (V-2, V-4), and V-6 nobody had seen.

| Property | Says |
|---|---|
| `Somebody` | while one chooses somebody who can be hit is chosen, and the weapon is the one that L2 was pressed with, with rounds for a shot |
| `MayLeave`, `Ends` | there is always a button that leaves; drawing, looking and playing end by themselves |
| `Alone`, `GivenBack` | no box and no death beside the mode; half speed and less damage exactly while it plays |
| `Enough`, `Paid` | points and rounds are never below 0, and points are spent for shots that leave, once for a burst |
| `ForSomething`, `Own` | nothing plays for nothing, no shot at nobody, none with another weapon, none left out without a word |
| `Stands` | while one chooses nothing else changes |

| | Rule left out | What breaks |
|---|---|---|
| V-1 | none; 113,308 states. V-12 with larger numbers: 262,796 | nothing |
| V-2 | looks again before it opens | `Somebody`: the only enemy stepped away while the weapon was drawn |
| V-3 | drawing has an end | `Ends` |
| V-4 | a shot waits for so long only | `Ends`: it waits for a shot that cannot leave, and all buttons are off |
| V-5 | who is gone is left out | `ForSomething` |
| V-6 | points are asked again | `Enough`: what lent agility runs out while the queue plays, and the shot is paid with points that are not there |
| V-7 | rounds are counted by what one takes | `Enough` |
| V-8 | nothing queued, nothing plays | `ForSomething` |
| V-9 | another weapon ends it | `Own` |
| V-10 | a box ends it | `Alone` |
| V-11 | all is given back | `GivenBack` |
| V-13 | a shut line is waited for so long only | `Ends`: whoever stepped behind something does not come out again |
| V-14 | what does not leave is told | `ForSomething`: "go" is pressed, no shot leaves, and not a word |
| V-15 | what flies is waited for so long only | `Ends`: a mine that was thrown lies there, and nobody comes near it |
| V-16 | a hit is shown for so long only | `Ends`: the picture of a hit stays for ever |
| V-17 | nothing leaves while a hit is shown | `ForSomething`: the next shot leaves while the last one is still shown |

Each rule has a test of its name on the real code (`playcheck/tests/aimed.rs`). **Not in the model:** lines and chances, seconds, who is a friend. The state "looks" is the engine's
own: it looks at one enemy in each picture. The way up to who is to be struck is `able` that is not there yet; how far it is and who stands in it is not in the model. The picture in which the mode opens is not over then, and a script in the rest of it may still do anything.

## What is put down
`proofs/tla/Drop.tla`, `run.py --only T-`, a quarter of a minute. The piles on the ground (`runtime/story/laid.cpp`), with going away and coming back, a clock, saving and loading; written before the code.
`Total`: of everything there is as much as in the beginning, but for what the rules say is gone. `InTime`: what is near never goes, and what goes was away for the whole time without a break. `ForWant`: a pile goes for want of a place only if the rule says that one.

| | Rule left out | What breaks |
|---|---|---|
| T-1 | none; 318,314 states | nothing |
| T-2 | what is put down leaves the bag | `Total` |
| T-3 | what is taken leaves its place | `Total` |
| T-4 | only who is away counts | `InTime`: it vanishes before one's eyes |
| T-5 | coming back starts it anew | `InTime`: many short ways make one long one |
| T-6 | what is elsewhere goes first | `ForWant` |
| T-7 | the places are in the save | `Total`: put down after saving, and died: it is there twice |

**Not in the model:** where a pile lies, how worn it is, two piles of one kind made one.

## Sleeping and waiting
`proofs/tla/Rest.tla`, `run.py --only R-`, a minute. Who moves the time (play, a rest, a script that sets the hour, loading) and who waits for it (the goods at midnight, the plan of an
hour, an effect in seconds, a timer that counts play alone); written before the code (`runtime/story/hours.cpp`).
`Midnight`, `Effect`, `Days`: between two whole things everybody has had exactly the time that has gone by. `Timer`, `Still`: what counts play has not moved in a rest. `EveryHour`: no hour of
a rest without its plan. `Plan`: the plan is that of the hour, unless a script has set the clock since. `AsLong`, `Ends`: a rest is as long as was asked, and has an end. `NoEnemy`: no hour begins beside one.

| | Rule left out | What breaks |
|---|---|---|
| R-1 | none; 657,637 states | nothing |
| R-2 | the world stands still | `Still` |
| R-3 | hours one by one | `EveryHour`: the plans between are left out |
| R-4 | that, and every midnight counts | `Midnight`: two are one. With single hours alone it holds, for no hour has two |
| R-5 | effects go on | `Effect` |
| R-6 | timers stand still | `Timer` |
| R-7 | plans after the clock | `Plan`: that of the hour before |
| R-8 | it counts hours | `AsLong`: waiting for a time of day, while a script sets the clock back |
| R-9 | asked at every hour | `NoEnemy` |
| R-10 | an hour is whole | `Effect`: stopped or saved in the middle |

**Not in the model:** minutes, where people are, healing, death.

## What left and right bring
`proofs/tla/Quick.tla`, `run.py --only Q-`, a quarter of a minute. The places for weapons that the player chooses in the bag (law 24.16), with weapons found, lost, broken and mended; written before the code (`runtime/play/quick.cpp`).
`Once`: no weapon has two places. `Round`: right and then left is the same again. `All`: every place that can be used is reached. `Dead`: a press does nothing only when no place can be used.
`Mine`: only the player changes a place. `Only`: a press never gives what has no place, is gone or is broken. `Back`: from any other weapon the first press goes back to where one was.

| | Rule left out | What breaks |
|---|---|---|
| Q-1 | none; 288,232 states | nothing |
| Q-2 | a new place empties the old one | `Once` |
| Q-3 | what is sold keeps its place | `Mine` |
| Q-4 | what is gone is passed over | `Only` |
| Q-5 | the place used last is known | `Back` |

The same rules, for five places and weapons with any number, were checked with Apalache by an invariant that carries itself on (30 December 2026, by hand). `the_places_go_as_in_the_model` (`playcheck/tests/menus/quick.rs`) walks the
engine's functions beside a copy of these rules by chance. **Not in the model:** saving, which only has to bring back the same bytes.

## Opening film
`proofs/tla/Film.tla`, `run.py --only FM-`, a few seconds. Models disc-fill / decoder-drain ring slots, two-press skip (`24.13`), fatal read failure (`24.12`), and early caller exit (`LeaveEarly`, added after `V-FILM` #1 found `intro.cpp` waiting on `film_memory_free` without transitioning to `FILM_DRAINING`).

| | Rule left out / variant | What breaks |
|---|---|---|
| FM-1 | none (`Slots = 2`, 654 states) | nothing |
| FM-2 | none (`Slots = 3`, 2,052 states) | nothing |
| FM-3 | `leaves without draining` | `NoStandstill` (liveness; deadlocks with `CHECK_DEADLOCK TRUE`) |
| FM-4 | `free while reading` | `NoWriteToFreed` |
| FM-5 | `free while queued` | `NoWriteToFreed` |
| FM-6 | `skip on first press` | `TwoPressSkip` |
| FM-7 | `fail keeps playing` | `NoStandstill` |
| FM-8 | `decode never ends` | `NoStandstill` (liveness; deadlocks with `CHECK_DEADLOCK TRUE`) |
| FM-9 | `draining ignores queued` | `NoStandstill` and `QueueAlwaysDrained` (liveness; deadlocks with `CHECK_DEADLOCK TRUE`) |

## Memory-card saving
`proofs/tla/Keeper.tla`, `run.py --only K-`, three seconds. Models one save or format job of `runtime/play/keeper.cpp` on a single card slot with two save places, card removal or swap at any step (tracked by a card generation counter), confirmation before overwriting (`shows`, `agrees`, `agreed`), the raw-card emptiness check before formatting, mid-write failure, and read-back verification (`PROVES`).

`NeverOverwritesNewestGood`: writing to a formatted card never targets its newest `GOOD` slot (laws 12.5, 12.6). `CrashLeavesGoodSave`: a failed write on the same card leaves the previously newest `GOOD` save intact. `NeverFormatsNonEmpty`: formatting never runs on a card with anything on it (laws 12.20, 12.21). `OnlyReplacesShown`: with confirmation on, `WRITES` only replaces the exact shown slot on the same card (laws 12.30, 12.31). `ProvedMatchesWritten`: `DONE` is never reported unless the written save matches on read-back.

| | Rule left out | What breaks |
|---|---|---|
| K-1 | none; 1,147 states | nothing |
| K-2 | save picks the other slot (`overwrite newest`) | `NeverOverwritesNewestGood` (286 states, 7 steps) |
| K-3 | raw card emptiness check (`skip raw check`) | `NeverFormatsNonEmpty` (86 states, 5 steps) |
| K-4 | unchanged-card check (`skip still check`) | `OnlyReplacesShown` (797 states, 12 steps) |
| K-5 | player confirmation (`skip seen check`) | `OnlyReplacesShown` (276 states, 7 steps) |
| K-6 | read-back match (`accept bad prove`) | `ProvedMatchesWritten` (436 states, 9 steps) |

**Not in the model:** two-slot dual-card iteration (`STILL` retry on card 1 does not reset `k.looked`), `UINT32_MAX` serial wrap, LZ4 payload contents, `LOAD`/`LIST` jobs, and more than one physical card swap per job.

## Ragdoll corpse and slot pools
`proofs/tla/Ragdoll.tla`, `run.py --only RG-`, seven seconds. Models three corpses sharing the falling ragdoll pool (`RAGDOLL_SLOTS = 2`), raw corpse data pool (`CORPSE_DATA_SLOTS = 3`), and packed resting pose cache (`RestSlots = 2`; 8 in code so the full-cache path is reached) in `runtime/play/people.cpp` (laws 19.32, 19.35).

`SlotsBijection`: `ragUsed` matches `FALLING` corpses one-to-one. `DataBijection`: `dataUsed` matches corpses holding a `dataSlot` one-to-one. `RestBijection`: `restUsed` matches `REST` corpses holding a `restSlot` one-to-one. `BlendHasData`: `BLEND_D1` always holds a valid `dataSlot` and no other slot. `RestHasPose`: `REST` always holds exactly one of `restSlot` or `dataSlot`. `D1HoldsNothing`: `NONE` and `D1` hold no slot in any pool.

| | Rule left out | What breaks |
|---|---|---|
| RG-1 | none; 126,545 states | nothing |
| RG-2 | unloaded ground calls `finish_ragdoll_slot` then overwrites `REST` (`unloaded calls finish`) | `RestBijection` (350 states, 4 steps) |
| RG-3 | falling back to `D1` keeps `dataSlot` (`keep data on d1`) | `D1HoldsNothing` (43 states, 3 steps) |
| RG-4 | evicting a corpse skips releasing slots (`skip release on evict`) | `SlotsBijection` (43 states, 3 steps) |
| RG-5 | caching a resting pose keeps `dataSlot` (`keep data after cache`) | `RestHasPose` (348 states, 4 steps) |
| RG-6 | loading a save leaves `rest_used` set (`keep rest on load`) | `RestBijection` (1,496 states, 5 steps) |

**Not in the model:** Verlet point positions, collision sweeps, resting-pose quantization (`pack_rest_pose`), the exact 8-slot `REST_POSE_SLOTS` size, and starvation of `CORPSE_DATA_SLOTS = 3` when all 8 resting slots fill up (noted separately on #14).

## Stripped-body cache
`proofs/tla/Under.tla`, `run.py --only U-`, three seconds. Models `Cap = 2` (6 in code), three actors (where entry 1 fails to fit and entries 2 and 3 fit), the eviction cooldown (`rest`), equipping looted clothes (`LooksAndStrip`), and room leave/load (`runtime/play/under.cpp`, `runtime/ee/game.cpp:dress()`, chapter 58).

`CacheBounded`: at most `Cap` cached entries. `UnfitDoesNotBlockFit`: an unfit cached entry never sorts ahead of and blocks a needed fitting entry. `CooldownRespected`: a full cache does not evict while `rest > 0` without a new strip. `WearsSynced`: equipping looted clothes keeps `wears` in sync with `stripped` after `dress()`. `CleanAfterLeave`: leaving a room clears the cache and cooldown.

| | Rule left out | What breaks |
|---|---|---|
| U-1 | none; 295 states | nothing |
| U-2 | failed entry sorts with loaded ones (`unfit stays first`) | `UnfitDoesNotBlockFit` (35 states, 4 steps) |
| U-3 | evicts during cooldown (`ignore cooldown`) | `CooldownRespected` (80 states, 5 steps) |
| U-4 | `looks_new()` skips `under_turn()` (`skip turn on looks`) | `WearsSynced` (3 states, 2 steps) |
| U-5 | leaving a room keeps cache (`keep cache on leave`) | `CleanAfterLeave` (3 states, 2 steps) |

**Not in the model:** exact 6-slot cache size, actor distances, bone compatibility (`under_alike`), and `UNDER.DAT` bounds (checked separately by `proofs/esbmc/under.cpp`).

## Hold-L1 target lock
`proofs/tla/LockOn.tla`, `run.py --only L-7` to `L-21` (and `lockon_live.cfg` for liveness). Models `runtime/play/lock_on.cpp` (law 24.6) with two body slots and three NPC form IDs recycled across slots. `L-7` checks 48,756 states in eight seconds with no violation; `L-9` through `L-21` each drop one rule (`slot only`, `auto relock`, `no vats drop`, `no page drop`, `no load drop`, `lock friend`, `keep after release`, `keep after sight lost`, `rearm in place`, `flick grabs free aim`, `reload drops`, `vats loses target`).

**Not in the model:** lazy raycasting in `mark_best_seen()` (which only checks the single `pick_best()` winner before `lock_update()` runs; noted separately on #14), multi-part vs single-point sight checks, and continuous shoulder-offset geometry.

## Related work
The nearest is the work on DMA races in programs for the Cell processor, whose cores also move data between main memory and small private ones, with
double buffering. Donaldson, Kroening and Rümmer turn a C program into one with assertions about the memory flow controller, find races with bounded model
checking and exclude them with k-induction [1]; with Haller they extend this from races between transfers to races with ordinary accesses [2]. Their input
is the program itself, ours a model by hand; they look at one program and its transfers, we at a pipeline of units that wait for each other, and at the picture on the screen.
Haglund and Guanciale prove in HOL4 when a DMA controller stays inside its memory regions, for any driver that keeps certain conditions, with a USB controller
as the example [3]. That is isolation, for all sizes; it does not address when a transfer may meet other accesses to the same data. GPUVerify shows the absence of races *inside* GPU
programs [4]; we take the VU1 program as one step and look at what surrounds it. TLA+ has a long record with cache coherence, at Intel and for the Xbox 360
among others [5]. We found no published model of a graphics pipeline from chain to flip, after a few searches only, so that is no claim to be first.

1. A. Donaldson, D. Kroening, P. Rümmer, *Automatic Analysis of DMA Races Using Model Checking and k-Induction*, author's version. https://www.doc.ic.ac.uk/~afd/papers/2011/FMSD.pdf
2. A. Donaldson, L. Haller, D. Kroening, *Strengthening Induction-Based Race Checking with Lightweight Static Analysis*. https://www.doc.ic.ac.uk/~afd/papers/2011/VMCAI.pdf
3. J. Haglund, R. Guanciale, *Formally Verified Isolation of DMA*, FMCAD 2022. https://doi.org/10.34727/2022/isbn.978-3-85448-053-2_18
4. A. Betts and others, *GPUVerify: A Verifier for GPU Kernels*, OOPSLA 2012. https://www.doc.ic.ac.uk/~afd/papers/2012/OOPSLA.pdf
5. L. Lamport, *Industrial Use of TLA+*. https://lamport.azurewebsites.net/tla/industrial-use.html

Of 1 to 4 the abstracts and introductions were read, not the whole papers.

Machine: [TEK] https://psi-rockin.github.io/ps2tek/ , [PCSX2] https://github.com/PCSX2/pcsx2 , [SDK] https://github.com/ps2dev/ps2sdk
