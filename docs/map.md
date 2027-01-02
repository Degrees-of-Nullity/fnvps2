# The whole map on one disc: the design, before any of it is built

Written on 2026-12-24, 15:50, after the opening was made with *pieces* (way B of `outdoors.md`): each square of 2,048 units is a file with everything that is seen from it.

## What is wrong with pieces
| | Pieces, measured | Allowed |
|---|---|---|
| Disc, whole map | 160 squares take 424 MiB, so 9,000 take over 20 GiB | about 900 MiB: the rest of 4,489 is spoken for (`whole-game.md`) |
| Memory | two pieces of up to 6.1 MB at once, nearly all of it the same things twice; 673 KiB are free in the town | 2 MiB free |
| Hour of the day | the light is painted on: one hour | day and night |

A thing seen from 30 squares is stored 30 times and lies in memory twice. The map itself is small: about 12 km2, 2,811 shapes, and 300 of them make 84% of what stands in it.

## What the pieces taught, and must not be lost
1. Leaving out what cannot be seen from a place, batch by batch, was worth more than anything else: unlike the game in the large 0.209 -> 0.149.
2. What makes the picture better now is triangles, not textures; what limits triangles is memory, not drawing.
3. Levels chosen for all things together, for the place where one stands, beat a rule for each thing alone.

## Design C: shapes once, and for each place a list of what to draw
| On the disc | Holds | Expected, whole map |
|---|---|---|
| Shapes | each model once, in 3 or 4 levels, cut into parts of up to 4 batches; corners of 14 bytes with a normal instead of a colour; textures once, with 16 colours where that is enough | 180 MiB (178 measured for three levels and textures) |
| Ground | each cell once, in levels | 60 MiB |
| Far | what is farther than 3 cells, merged for 2 x 2 cells and more | 250 MiB |
| Places | for each square of 512 or 1,024 units: *thing, level, which parts*; made on the PC with everything in view at once, so points 1 and 3 stay | 40 to 100 MiB |
| Solids | by shape; the ground's heights as they are | 40 MiB |

In memory lies a **store**: shapes that the present place, and those that can be reached within some seconds, name. Nothing is there twice. When a finer level is late, the coarse one is drawn: never a hole.
The light comes from normals on VU1 (the loop for people does it already, 40 cycles a triangle, not 34), so the sun can move.

**What is old and what is new in this.** Shapes once and a list of places: San Andreas does it, and the first Jak draws scenery so (`other-games.md`). What is seen from where, prepared on the PC: Jak too. A list for each place that also names
the *level* and the *parts*, chosen with a price for a triangle over the whole view, is what this century adds: the PC that makes the disc has a thousand times the console's time.

## Other ways, on paper
| | Disc | Memory | Looks | |
|---|---|---|---|---|
| B, pieces, larger squares | 4 times the side: 16 times fewer files, each only 2 to 3 times as large: 3 GiB | worse | worse near by | no |
| B with parts shared between neighbours on the disc | perhaps 2 GiB | as now | as now | no |
| **C** | 0.6 GiB | less | to be measured | try |
| C for the land, pieces for the opening's town | 1 GiB | as now in the town | as now in the town | if C fails only on looks |
| Smaller map, or loading screens between parts | fits | fits | as now | only if C fails on the disc's speed |

## Asked before a line of the engine is written
All on the PC, from the player's own copy, with the painter and the comparison that `outdoors against` has.

| # | Question | Predicted | C is given up, or changed, if | Came out (24 December 2026) |
|---|---|---|---|---|
| M1 | Disc: size of all five kinds, whole map | 600 MiB | over 900 | **370 MiB** in 2,364 cells: shapes 150, ground 138, lists 29, far 26, textures 13; two extra bytes a ground corner and 1,500 bytes a card's picture are assumed |
| M2 | Memory of the store at every place where one can walk, shapes within 5 seconds included | 5 / 10 / 16 MiB: median, 95%, worst | 95% above 11 MiB (two pieces take 12.6) | **7.6 / 9.7 / 12.6 MiB**; worst in the town, at -72192 4608; 5 eyes a square, so something seen may be missing |
| M3 | Likeness of the town at both sets of places, same triangles, against pieces with packed corners (0.223 / 0.107 and 0.231 / 0.104) | at most a tenth worse: near things finer, things seen once coarser | more than a tenth worse, with 11 MiB | **No.** Set B, run once: 0.2389 / 0.1238 against 0.2220 / 0.0953 of pieces: 8% worse dot by dot, 30% in the large, and with 22% more triangles than pieces send. Set A, on which the rule was tuned: 0.2279 / 0.1206 against 0.2110 / 0.0942, 18% more. With nearly the same triangles (set A, looser cap): 0.2458 / 0.1359 |
| M4 | Disc: walks at running speed over the whole map, straight and turning, with music and speech being read; 2.1 MB/s, 40 ms for a near seek, 160 for a far one | the level wanted is late for more than 1 s in 1% of the steps; the coarse one never | the coarse one is ever late, after shapes in frequent company are stored together, up to 900 MiB | **Yes, but only laid out with care.** 400 fresh walks, regions of 32 x 32 squares with copies, 900 MiB, store of 11 MiB: something always there, the wanted one 0.55% (straight on 1.45%); 0.8 / 1.2 / 2.0% with 10 / 9 / 8 MiB. Everything once, 371 MiB: something missing in 1.3%, late in 30% |
| M5 | EE: things and parts in the heaviest list | 160 things, 1.6 ms expected | over 3 ms | 42 / 91 / **206 things**, 0.8 / 1.2 / **2.3 ms**; 300 cycles a further part are assumed. But the caps on near errors break the budget of 19,100 triangles: 95% 19,674, worst 47,437 at 13824 14848 |

### Again, 30 December 2026
The pieces have changed since (what is seen from 8 x 8 places of a square, other rules for detail), so M3 is measured against the pieces of today; the predictions above stay as they were. The machine's limit is now the budget itself:
no look over 19,100 triangles, instead of "as many as the pieces send". Dot by dot / in the large, smaller is more alike:

| | Set A (tuned on) | Set B | Triangles over the eight heaviest looks, A and B |
|---|---|---|---|
| Pieces of today | 0.2143 / 0.0890 | 0.2340 / 0.1031 | 105,522 and 93,258 |
| Design C as it was on the 24th | 0.2232 / 0.1102 | 0.2308 / 0.1106 | 137,122 and 130,031 |
| Design C now | 0.2081 / 0.0887 | **0.2182 / 0.0936** | 126,652 and 127,723 |

**M3: yes**, at set B 7% and 9% nearer to the game than the pieces, with a third more triangles, all within the budget. What it took: places of 512 units instead of 1,024 (12% to 18% fewer triangles for the same likeness), parts of 2 batches instead
of 4, and the ground at most 6 pixels wrong instead of 12. Finer ground than that takes more triangles from the houses than it gives back.

What did not help, and is not in the code: nine levels a shape instead of six; choosing levels by how unlike the drawn shape is from eight sides at five sizes instead of by the error in units (0.2066 against 0.2034 at the same budget); no cards for
small things; counting what a level leaves out as wrong for its share of the surface. Every shape at its finest, whatever it costs, is the bound: 0.1796 / 0.0656 with 730,000 triangles.

**The measure is blind to landmarks.** With 0.0976 in the large, better than the pieces, the windmill of the town was only a pole and all utility poles had lost their arms: thin things against the sky are few dots. The rule of the pieces for
poles is now in the levels too (`levels_of_a_pole_keep_what_hangs_on_it`), and whoever changes the levels looks at the pictures, not only at the number.

M4 takes music before shapes when less than 1.6 s of it is left; `reads.h` of today takes it last, after 0.4 s of quiet. When people speak is made up. The layout was chosen on 200 walks and measured on 400 others.
The store models (`Store.tla`, rows M-1 to M-14 of `proofs/tla/run.py`, and `StoreAny.tla`) are summarised below.

M4 counts most: nobody can tell from the outside, and it is what a console may still refute.

### What changes, fades

Somebody who walked through the trial saw the land change a little at every border of a place: a table says for each thing which of its shapes is drawn, so all of
them change in one picture. San Andreas lets the fine shape fade in over the coarse one, which stays beneath it, and only then takes that away; so does this now.
The table of the new place is compared with the one that is drawn, batch by batch: what is in both stays; what comes, and copies of what goes, are marked. What comes
is mixed in with one alpha for all of it (`PRMODE` and `FIX`, so that no packet of the store is written); then what goes vanishes in the same way. What
goes is drawn 1 % of its distance farther away, because both have almost the same shape. It costs the pictures of both in graphics memory, and the units
of the place before stay in the store as long. If one runs on and the next table is ready, the fade goes three times as fast.

First all of the new came, and then all of the old went, in 30 pictures: in the middle the heaviest look was the triangles of both, 21,500 where the heavier of the
two alone has 14,800 (28,100 at most, over the budget of 19,100), and in one of the played stories 46,617 with everybody in it. Now there are seven turns of five pictures: when a turn
has come, what it stands for goes. Things that are merged from afar have the turn of their cell, all others one by their number; only the ground waits for
the end, because the edges of new and old ground do not meet. That takes 40 pictures and costs 17,000 instead of 19,700 in the middle, and 22,800
instead of 27,200 at most (150 pairs of neighbours; one place alone 14,700 and 18,900).

### The whole map and the console, 30 and 31 December 2026

**M1 again, with the lists of 512 units and parts of two batches:** 123,571 places in 8,785 cells take **442 MiB**: shapes 159.6, ground 137.6, lists 89.2, far 26.1, textures 14.8, cells 6.6, solids 5.6, cards 2.5. With the ground
as heights, normals and colours, from which the console makes its patches, 18.4 instead of 137.6. On the disc things lie more than once, in the order of the squares where one walks: about 1,425 MiB (estimated from the part round the town).

**M2 and M5 again**, over the whole map (middle, 95 %, worst): a place alone needs 2.65 / 3.52 / 5.58 MiB; 46 / 107 / 290 things, 902 / 1,082 / 2,148 batches, 18,575 / 19,466 / 43,367 triangles, 0.87 / 1.38 / 3.04 ms of the EE by count.

**M4 again:** of three rules for what is read next, the one that both reads soon what is near and lifts what one walks towards is late in 0.336 % of the time; the first alone 0.443 %, the second alone 13.18 %.

**The store is 7 MiB** (`ROAM_STORE`): 256 walks of three minutes are more than a place behind in 0.004 % of the time, and wait 2.6 s at most; with 6 MiB one waits up to 15.5 s, with 8 or 10 it is never more than a place, and just as often late (33 %). With `TRIAL8`, whose heaviest nine places need 7,411 KiB, 7 MiB are too little: 0.032 % and 5.2 s, so law 57.9 does not hold there. **Now it is 6 MiB:** `TRIAL9` leaves out what no eye of a place sees, its heaviest nine places need 5,663 KiB (6,309 since places share what lies between them, 57.16 below: more than the store, so the last of the nine wait), and 512 walks are never more than a place behind and wait 1.7 s at most. At three times the speed of the player (690 units a second, a slow car) that is no longer so: 11 % of the time, up to 13 s; a ride needs coarse levels first, and what lies ahead before what lies beside.

**What the store may not do is break up** (31 December): it held what was needed and had 2 MiB that could go, and the list of the next place still found no stretch of its 140 KiB between small things that stay. Whoever ran stood before the old picture for up
to 58 s. Two places at the end are now only for lists, and what is small keeps to the first two fifths as long as it can (57.18). With the parts 40, 45, 50 and 60 in a hundred, 128 walks over two states of the town were too far behind 0.004, 0.052, 0.025 and (64
walks) 0.109 % of the time at worst for the later one, and 0.002, 0.007 and 0.072 % for the earlier.

**What a place has** is not only what its five eyes see: what the places on both sides of it have it has too, as far as its triangles allow (57.16). This makes the town's lists 2.83 MiB instead of 2.62 when all are unpacked, and nine places at most 6,309 KiB
instead of 6,255. The five eyes stand on the floors of the walking maps, or on the ground where there are none. The player climbs the rocks over both, so up to three more eyes stand on top of what can be climbed (57.19): without them one looked
through the land from 96 of 2,739 places (more than 5 % of the dots under the horizon; now nowhere more than 3.1 %). Nine places need at most 6,420 KiB with them. The step of a patch of the ground is chosen by its height and, near by, by its light (57.17).

**On the console** (PCSX2; a store of 7 MiB): both sides of the fight on 2,956 places round the town (`TRIAL7`), 53 and 34 errands, 10,176 and 5,580 pictures outdoors, and the whole lesson on 3,843 places (`TRIAL8`), 69 errands and 24,350 pictures: played to
the end by the bot, none late, none with more than 30 ms of work once one has arrived (before all that the land does in a picture had one limit, some took 40); nothing left out; music and speech never waited for too long, for all four kinds of reading
stand in one queue (`reads.h`). The lesson had been called played before, on `TRIAL7`: that file ends before the third well, and 17 of 70 looks had no ground (law 57.11 came of it). The lesson and the other side end in the same state as before; the
straight way did not on its last run (who fell in the fight differs; the fight was 3,400 pictures shorter), which is put down to chance and not proved.

**It does not look right yet.** A film of the same walk on both lands (31 December) shows what no number had said: a house without its front wall, planks of the roof round a door, holes at the foot of a wall, a wagon without wheels, a tower without its
lower part. All of it is in the file, not in the reading. Until each level of each shape is held against the game's own mesh at the size where it is used, nothing here counts as good.

**Why it still looks unlike San Andreas** (`shapesfile`, example `changes`, `TRIAL8`, 7,313 steps from a place to the next): in each step of 512 units 48 of the 220 things that stay in sight change their level, 24 of them nearer than 2,048 units, 13 of these by what
can be more than 4 dots. Six levels with half the error each give about that many by themselves. Fading hides the jump, not the change. San Andreas has one fine model near by and one coarse one far away. What that would cost here, triangles of all that stands
all around a place (half of the places / one in twenty / the most; today 32,172 / 40,083 / 48,138):

| One level for all that is nearer than | by | Triangles | Changes in a step |
|---|---|---|---|
| 2,048 units | the finest that any place asks for | 40,049 / 71,402 / 96,753 | |
| 2,048 | at most 8 units wrong | 31,534 / 56,856 / 79,584 | 36, none of them near |
| 2,048 | at most 16 units wrong | 24,836 / 42,734 / 61,177 | 31, none near |
| 3,072 | at most 16 units wrong | 27,073 / 55,283 / 76,339 | 27, none near |

So the third row is within reach, and what it lacks can be bought back far away, where two levels do as well as five. The levels' errors in the file are not to be trusted yet (a house without its front wall counts as at most 16 units wrong): first the law that holds
each level against the game's mesh, then this.

**The memory for the list of what is drawn:** two lists of some 190,000 words each were set aside, because each kind of thing had room for the most of its own. The longest that was ever built has 32,000. All that no file bounds is paid from one purse
now (`OPEN_WORDS`, law 57.10). Before it 1,965 KiB were free outdoors, where 2,600 are asked; with it 2,583 with `TRIAL7`, and 2,458 with `TRIAL8`, whose index is 114 KiB longer: the index has to be read in pages (0.2.0).

**Who eats the triangles:** rocks 44 %, trees 14, what is merged from afar 11, houses 10, near ground 9, fences 4, roads 1.8. A sixth of all lay under the ground. What no place can see of it is cut from what is merged; what stands singly keeps it,
for a shape of its own for each rock would take 220 MiB of the disc. Parts of one batch, put together by where they are seen from, save more: 4,500 triangles and 258 batches a place, with the same likeness.

**Landmarks again:** by daylight a water tank hung in the air. A level kept each part by its own size, the tank but not its legs. Parts in the air are counted now: 2,147 of all shapes and levels, 12,904 before.

**What changes before one's eyes** (1 January): the saloon lost its letters at 1,536 units. They are two triangles each and hung before a wall that had gone back 175 units in its coarser level, so they counted as in the air and went (57.20). What the law asks of a level is not what one sees change: the cheapest level of a large building or rock that keeps it changed up to several thousand dots of the picture. Such levels have more triangles now (57.22), and where a place has room they end where the exchange changes 400 dots at most (57.21). In a first version everything else paid for that in places that were full. It was dropped: a wooden frame beside the main road lost its posts, and the saloon's front became coarser in the street.

### How it gets onto the disc, 31 December 2026

`fnvps2 opening` makes both. The old land is still made whole, piece by piece, for much hangs on it: the pictures behind the title, the checks, the marks of what can be taken. What goes onto the disc of it is its **frame** (`LAND00.DAT`): the sky, what one
walks on and runs into, doors, light and ways, but nothing that is drawn. What is drawn is `TERRAIN.DAT` (`format/shapes.md`), made for the same squares. Without that file the engine draws the old land, as it always did.

The file is called `TERRAIN.DAT` because of the disc: its list of files is sorted by name, and what starts it, `SYSTEM.CNF`, has to stand in the first sector of that list. One more name in front of it, such as `SHAPES.DAT`, and it does not (law 57.13).

What the story draws by itself is left out of the file, or it would stand there twice. What can be taken stays in it, and each thing knows its number: once taken, it is not drawn again (law 57.12).

What a place needs of the memory is counted as the engine takes it, before a disc is written (`playcheck::memory_terrain`): index, lists, store and the two buffers for reading, beside two pieces of the frame.

## The store, as a model before it is code
One thread asks, the drive reads, the unpacker writes, two pictures are on their way to the graphics chip, and all use the same memory. This is where a design goes wrong without anyone seeing it, so it is a
TLA+ model first (`proofs/tla/Store.tla`). The base check (`M-1` to `M-8`) uses a small world of 3 shapes of 2 levels, 3 blocks of memory, 3 places and 2 pictures (16,470 situations in `M-1`). A second, directional check (`M-9` to `M-14`) uses 5 places of 1 shape, 2 blocks and 1 picture (128,200 situations in `M-9`) so two steps ahead differs from two steps back and `Of(place) U Ahead` stays strictly smaller than all places; it adds two-step `Ahead`, the `finishing` table hold (way 5, with release when a table cannot finish), and the `aim` hold (way 6, with release on turning round or standing still). `StoreAny.tla` checks arbitrary lists and `Ahead` sets at size 4 with Apalache. What must hold:
- **S1** no block is written while a picture that is still being drawn refers to it;
- **S2** nothing is drawn that has not come whole;
- **S3** for everything on the present list some level is there;
- **S4** whoever stands still sees the wanted levels at last, whatever was asked before;
- **S5** a block is never lost: free, being read, there, or waiting for a picture to end.

Eleven rules are left out one by one (`M-2` to `M-7`, `M-10` to `M-14`; `M-8` removes the spare block rather than a rule), and TLC has to show what breaks. What these small sizes do not show: building a place table in 150-item slices across several frames while new units arrive, variable unit sizes and fragmentation of the 6 MiB pool between small shapes and 140 KiB place lists (law 57.18), and forward sector order on the disc or sharing the drive queue with speech and music (law 57.9). Then the code, its functions named after the model's actions, and a test on the PC that replays walks of both.

## The rest of the game: what holds it back, and what would help
| Limit | Today | Helps, in this order |
|---|---|---|
| Memory, 32 MiB | 673 KiB free in the town | the store (M2); textures of 16 colours, half of 1.0 to 1.5 MiB a piece, error 3 of 255; a sheet of who uses how much, printed by each build |
| EE | up to 19.2 of 33 ms, and PCSX2 knows no cache: a console may take twice that for some of it | measure misses with the cache model of `packing.md` on the five dearest functions; bend skins on VU0 (10 cycles a point, not 35 to 80) |
| VU1 and GS | about 14 to 18 thousand triangles of 27 allowed | nothing now |
| Disc | 597 of 4,489 MiB | design C |
| What nobody knows | every speed on a console | the bench disc, once somebody has a console |

So: memory first, then the EE, and nothing for the graphics chip until a console says otherwise.
