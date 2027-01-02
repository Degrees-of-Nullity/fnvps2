# The world outdoors

Can the open world run on a PS2? Measured on 2026-12-23 with `converter/crates/outdoors` on the author's PC, from the
records and models of the player's own copy. No console and no PCSX2 was involved: this file is about amounts, and
`cost-model.md` turns amounts into time. Tags: M measured here, D documented, A assumed.

**Answer: yes, with visible losses.** Memory, disc and textures fit. Triangles decide how it looks: near things keep
their shape, the middle distance becomes coarse, plants become cards, objects end at about a third of the original's
distance. Narrow canyons and dense spots miss the budget today and need work of their own.

## What is there (M)
Map of the main worldspace: 61 x 61 cells of 4,096 units (57 m); people can walk in 2,364 of the 3,721.

| | Cell: median / 95% / worst | 3 x 3 cells | 5 x 5 cells |
|---|---|---|---|
| Objects | 25 / 109 / 459 (-9,-7) | 298 / 807 / 1,682 (-9,-7) | 929 / 1,994 / 2,672 (7,16) |
| Triangles | 20,433 / 80,457 / 280,863 (5,-5) | 235,676 / 560,998 / 1,467,099 (-27,23) | 727,087 / 1.32 M / 2.67 M (-27,24) |
| Different models | 12 / 40 / 118 | 53 / 149 / 254 | 111 / 255 / 338 |
| Triangles of those | 13,458 / 46,871 / 122,840 | 76,953 / 193,599 / 346,609 | 164,775 / 341,038 / 471,683 |
| Textures | 12 / 35 / 94 | 35 / 93 / 167 | 76 / 146 / 206 |
| at 128, 8 bits, KiB | 204 / 570 / 1,455 | 555 / 1,488 / 2,584 | 1,179 / 2,311 / 3,193 |
| at 64, KiB | 60 / 168 / 437 | 166 / 443 / 774 | 353 / 690 / 956 |
| Collision triangles | 4,091 / 13,905 / 44,599 | 43,781 / 103,683 / 168,339 | 127,000 / 259,795 / 400,668 |
| Ground textures | 6 / 9 / 14 | 10 / 15 / 21 | 13 / 20 / 24 |

- **Instancing.** In 3 x 3 cells a model stands 4.3 times (median), 10 at 95%. 300 of 2,811 models make 84% of the
  objects and 71% of the triangles.
- **Ground.** 33 x 33 heights a cell: 2,048 triangles. A quadrant names up to 7 textures, but 45% of the squares show
  one, 27% two, 19% three, 8% more. With a point every 256 / 512 / 1,024 units the ground is wrong by at most 28 / 62 /
  116 units in the median piece, 100 / 208 / 408 at 95%.
- **What refuses to be reduced** is plants, made of many loose leaves, then cliffs. Three kinds of pine are 10% of all
  that is left at an error of 32 units.
- **21% of all triangles lie under the ground** (23% in the median cell, 60% at 95%): rocks are sunk into it.
- **Hills** hide much in the open and little where it is crowded: with them the median of the objects within 10 cells in
  view falls from 1,190 to 454, the 95% value only from 1,945 to 1,729 (from the middles of cells, by an earlier version
  of the tool; now hills always count).
- **The game's own distant meshes** exist for 466 of the models (median 90 triangles), as merged blocks of 4 x 4 cells,
  and for the ground at four levels with pictures of 256 x 256. All are used below.

## What fits
**The measure of quality** is the largest error of a surface on the screen, in pixels of 640. "Triangles sent" is the
heaviest of 8 ways to look, whole objects or pieces, before anything hides them.

24 places spread over the map where people can walk were converted into rooms, detail falling with distance (objects to
2 cells, the game's distant meshes to 8, ground to 10). 12 more in each city:

| Budget for the world | Error: median / 95% / worst | within 8 pixels | within 16 | within 32 |
|---|---|---|---|---|
| 12,000 triangles, open world | 19 / 71 / 71 | 25% | 45% | 66% |
| **16,000**, open world | **10 / 23 / 45** | 45% | 75% | 95% |
| 16,000, Freeside | 8 / 10 / 12 | 58% | 100% | 100% |
| 16,000, the Strip | 10 / 15 / 19 | 16% | 91% | 100% |

- 71 means that the search gave up. A second method, a calculation over 4,728 places, agrees in the middle:
  median 12 pixels at 16,000 with objects to 2 cells, 70% of the places within 16. At 95% it is far worse, 64 pixels,
  because it keeps thin parts and takes an object's nearest point for the whole of it. The truth for levels chosen while
  walking probably lies between the two (A).
- Whole batches add about a tenth: 13,300 sent for 12,000 asked, about 570 batches; 16,100 and 700 for 16,000.
- A quarter to a third of what is sent reaches the screen (M, 5 places x 8 ways). The rest is hidden, outside the picture,
  or smaller than a pixel. (Measured on the 24th: with batches cut by who sees them, visible sets save a third, `opening.md`.)
- **Textures on the GS** for all ways to look, at most 128 wide, 8 bits: 1,143 / 1,488 / 2,189 KiB, cities up to
  2,343. They fit in 2,750 without uploads while turning. Actors need the rest: at 4 bits everything is about half.

| Resource | Limit | Verdict |
|---|---|---|
| Triangles | 20,000 a frame, of which 16,000 for the world | the bottleneck |
| Everything in 5 x 5 cells as room files hold it (72 bytes a triangle, error 8) | 28 MB | no: 21 / 39 / 74 MiB |
| Shared models, three levels, 3 x 3 cells | 28 MB | yes: 2.4 / 6.0 / 10.8 MiB |
| Collision as it is, 48 bytes each, 3 x 3 cells | | too much: 2.0 / 4.7 / 7.7 MiB |
| Disc | 4,489 MiB for everything | **not with a copy for every cell**: that is about 2.9 GB, and speech, sound and interiors need more than the rest (`whole-game.md`). Stored once, all models at three levels are 157 MiB and all textures at 128 are 21 |

## Two designs
**A. Shared models near, baked cells far (recommended).** **B. Everything baked by cell**, as rooms are now, in three
versions for three distances.

| | A | B |
|---|---|---|
| Near, 3 x 3 cells, KiB (24 bytes a triangle, A) | 2,504 / 6,152 / 11,086 for three levels | 2,355 / 5,688 / 11,260 for **one** level, error 8 |
| Finest detail | error 2 | error 8, or about twice the memory |
| Choosing detail | an object at a time | a cell or a piece of it at a time: more triangles or visible jumps |
| Triangles under the ground | stay in memory; left out by a list a placement where it pays | gone |
| EE time | about 3,000 cycles a drawn object (A, `cost-model.md`): 55 / 162 / 315 objects, 0.6 / 1.6 / 3.2 ms | none |
| Light | sun and sky from normals on VU1, so the day can pass | fixed; the day only as a tint of the whole |
| Collision | shared by the model | every copy costs |
| New code in the runtime | instances, light on VU1, a store of models | streaming only |

At the same memory A keeps three levels where B keeps one, and it can show the time of day. B wins on EE time and at
places with few repeats. A third idea, drawing the original's 5 x 5 full cells, fails at once: 727,000 triangles.

### Design A in numbers
| Ring | Holds | Triangles in view | EE memory, KiB: median / 95% / worst |
|---|---|---|---|
| **Near**, 3 x 3 cells | models at errors of 2, 8 and 32 units, 32 bytes a placement; plants smaller than 160 pixels and objects below 48 are cards; ground every 128 to 1,024 units, chosen for each 1,024 square | 11,000 | 2,504 / 6,152 / 11,086, textures 555 / 1,488 / 2,584, ground 100 (A), collision 1,500 (goal) |
| **Middle**, to 4 cells | one baked pack a cell, no more than 8 pixels wrong from 1.5 cells away; ground every 512 to 4,096 with the game's distant pictures at 64 x 64 for 4 x 4 cells | 3,500 | 533 / 1,393 / 3,193 |
| **Far**, to 10 cells (40,960 units, 570 m) | the same from 5 cells away, made from the game's merged blocks | 1,500 | 753 / 2,055 / 4,727 |
| **Horizon** | the game's coarsest ground to 28 cells in the colour of the fog; a few landmarks as cards | few | small |
| Sum | | 16,000 | 5.8 / 12.4 / 22.6 MiB of about 28 |

The split of the triangles is a target, not a measurement. The sum of three worst cases is too high, because they lie
in different places. 95% leaves about 15 MB for actors, sound and code; the worst leaves about 5.

- **Ground in one pass.** Each square of 128 units shows the texture that covers most of it; vertex colours change its
  average into that of all textures there. Colour then runs on across the edge between two textures, only the grain
  changes. A second, blended pass over the nearest squares is an option.
- **Fog** starts at 4 cells and is full at 10. It hides where objects end. The GS does it for one more value a vertex;
  it costs setup time that `cost-model.md` does not know yet.
- **Depth.** The buffer has 16 bits. With the near plane at 16 units, one step at 10 cells is about 1,600 units: far hills
  would flicker through each other. So the rings are drawn far, middle, near, each with the depth cleared or with a part
  of the range of its own.
- **Light.** Sun and sky for each vertex on VU1, shade under roofs and in corners baked into the model's colours. No
  shadows cast. Lamps are few (302 in the whole map, at most 9 in a cell): the nearest one or two an object.
- **Collision.** Shared by the model and reduced harder (an error of 8 units removes only a tenth); plants get a
  cylinder. The ground's heights are used directly, without triangles.
- **Visible sets.** For each place of 1,024 units a bit for each object near by and each piece further away. Hills take
  most away in the open; in canyons and cities only the walls do, so the sets of `visible.rs` are needed there.

### Streaming
Running is 344 units/s (M, by NVForever in the original): **11.9 s a cell**, 16.8 s for a step across a corner.

The disc: 5.5 MB/s at its outer edge, about **2.1 MB/s at the inner edge**, 120 to 160 ms for a long seek and 35 to 40 for
one within about 29 MB. The numbers are PCSX2's own estimates; the inner speed is worked out from its rotation speeds
(A). A DVD is read from the inside, so the slow value counts.

One pack a cell, with its own copy of all models and textures: one seek, no search. What is already in memory is
skipped. Packs lie on the disc in the order of a curve that keeps neighbours together, cities at the outer edge.

**Withdrawn on 2026-12-23:** the disc has no room for the copies. Open: how few copies keep the seeks within the time allowed.
The 300 models that make 84% of the objects can stay in memory or be copied; the rest is stored once. The table below is for
full copies, so its times are the best case for seeks and the worst for bytes.

| Reading | 3 new cells: median / 95% / worst cell three times | 5 new cells |
|---|---|---|
| Amount | 1.9 / 6.0 / 14.6 MiB | 3.2 / 10.0 / 24.4 MiB |
| Time at the inner edge, with a long seek each | 1.4 / 3.5 / 7.8 s | 2.3 / 5.8 / 13.0 s |
| Allowed | 11.9 s | 16.8 s |

It fits while running, with more than half of the drive's time left for sound and speech at 95%; the middle and far packs
come on top, some 100 KiB a cell. If a pack is late, its middle version
stays: coarse, but no hole. Fast travel and loading a game read about 9 cells and the rings: 5 to 12 s, 27 at worst.

## How it looks
Looked at in `roomtool preview`, not on a console. One room each, made for 12,000 triangles a view, 24,000 to 42,000 all
around, 4 to 6 MB:

- **The town** (12 pixels): recognised at once. Houses, fences, the wagon, bushes and the hills behind are there. Roofs
  bend, ground comes through the road in places, distant hills are plain facets.
- **Open desert** (12 pixels): convincing; the original shows little more here than grass and shadow.
- **The Strip and Freeside**: walls and streets hold up, round shapes get corners, thin railings vanish.
- **A canyon** (cell -22,16; not within budget): walls of stretched, dark stone close by. This does not work yet.

Against the original: objects to 570 m instead of about 1,750 (its setting is 125,000 units), ground to 1,600 m with fog
instead of perhaps 3,500, no grass, no shadows, textures at most 128 wide, 640 x 448.

## What to give up first
The author chose on 2026-12-23 to build the town first and to look at an open-world game of the time before deciding
what to give up. San Andreas (`reference-loads.md`) suggests this order; it is one game, so more may change it:

1. **Clear air.** Its fog starts at 57 m, which is one of our cells, not four. Fog from 1 cell to 10 also hides changes of
   level and the edge between rings. Costs nothing in triangles. Try this first in step 2.
2. **Texture size**, before shape: 64 wide for most things.
3. **The shape of distant things**: a triangle of 2 pixels is normal there.
4. **Near shape last.** Its desert town sends 25,200 to 35,500 triangles with people and cars; ours is held to 16,000 for the
   world and 4,000 for actors. That number comes from our cost model, not from the hardware's reputation: 28,000 without a
   fight are expected to fit. Step 1 keeps 16,000; whether calm places may have more is asked again after step 1.

## First steps
| # | Step | Test |
|---|---|---|
| 1 | One cell pack and its reader: shared models at three levels, placements, ground. Drawn with instances and light on VU1 | the preview and PCSX2 agree; the town sends at most 16,000 triangles; `cost.py` says under 20 ms expected with the fight. **Drop A for B if 160 objects take more than 3 ms on the EE** |
| 2 | Rings: middle and far packs, fog, depth in slices, and a scripted walk over 10 cells in PCSX2 without a disc limit | no hole and no flicker in pictures every second; never more than 24 MB used; no change of level moves an edge by more than 16 pixels |
| 3 | Streaming from the image with a drive that is held to 2.1 MB/s and 160 ms a seek | the same walk at 344 units/s, also diagonally and turning back at each border: no frame late, near packs there before one is 1,024 units from their cell |

### Step 1, first question: is A cheap enough on the EE? Yes (2026-12-23)
Asked before anything else was built, because a no would have ended design A.

**What the town asks for** (`outdoors place -71496 2856`; one place, 8 ways to look, objects to 1 / 1.5 / 2 cells):

| Wrong by | Objects as meshes | Batches | Triangles with ground and cards |
|---|---|---|---|
| 8 pixels | 30-56 / 41-75 / 49-83 | 523-1,145 / 613-1,226 / 807-1,312 | 13,600-28,600 / 15,500-30,200 / 18,200-31,800 |
| 12 pixels | 35-56 / 47-70 / 52-75 | 434-777 / 479-833 / 584-883 | 10,500-18,500 / 11,200-19,100 / 13,200-20,400 |
| 16 pixels | 35-53 / 43-62 / 50-68 | 330-693 / 371-730 / 455-791 | 7,800-16,200 / 8,600-16,800 / 10,000-17,800 |

So objects are half of the 160 that were feared, but batches are many, and a batch cost the EE 661 cycles in PCSX2. Listed
one by one, 1,312 of them would have taken about 3 ms: the limit.

**What changed.** The batches of a model and its changes of texture are now a piece of DMA chain made once. An object
wholly inside the safe planes *calls* it; only one that reaches out of them has its batches listed and cut as before.

| EE cycles in PCSX2, which counts no cache misses | Listed | Called |
|---|---|---|
| 48 parts with 252 batches | 214,500 | 99,900: 2,080 a part, however many batches |
| Chain of the worst fight's frame | 970,600 | 855,800 (0.39 ms less); 783,100 since triangles are sorted before cutting |

160 objects are 1.1 ms by PCSX2's count and 0.8 / 1.6 / 3.3 ms by `cost.py`; the 83 of the town 0.4 / 0.8 / 1.7. **A stays**,
with two reservations: the high case for 160 is over 3 ms until a console has measured E60, and houses one stands beside
reach out of the safe planes, so their batches are still listed.

**A demand on the format:** positions are counted from the corner of their cell, and the camera with them. The proof that no
triangle is lost to rounding holds up to 18,000 units from the origin (`invariants.md`), and the town lies at -71,500.

**What this also shows:** 16,000 triangles are not reached at 12 pixels in 4 of the 8 ways with objects to 1.5 cells, when a
model has one level for all of it. The trial room does better because it chooses for each piece of a model.

**Strips are not the next step,** though an earlier version of this page said so. Measured on the models of the town
(`outdoors strips`), a strip sends 1.54 to 1.78 vertices for a triangle instead of 3, and up to 2.05: about 0.6 of 14.0 ms
expected for the trial room. Looking at triangles before cutting them was 5.9 ms of the same frame. That was made cheaper
instead (`view_side`); `cost.py` now gives 5.3 / 9.7 / 22.7 ms for that room.

## What would make it fail
1. **Triangles where it is tight.** A quarter of the sampled places is worse than 16 pixels at 16,000. If visible sets and
   joint reduction of cliffs do not bring 95% within 16, those cells need less in them, or a lower frame rate.
2. **Depth in 16 bits**, if slices cost more fill than the GS has left. A buffer of 24 bits takes over 500 KiB from the
   textures.
3. **Actors.** 4,000 triangles, 5 to 15 MB and the remaining GS memory are all they get. Up to 27 stand in one cell.
4. **The disc of a real console** being slower, or sound needing too many seeks. Then fewer, larger packs.
5. **Many thin parts** that change level at once and jump. Not visible in single pictures.

## Limits of these numbers
- Packed size is 24 bytes a triangle: 16 a vertex, 1.5 vertices a triangle in strips (A). Strips do not exist yet; the
  size of levels scales with it.
- Levels in the rooms were chosen for one place each. Real levels by distance need more triangles or more error;
  A: a fifth.
- Animated and skinned objects, water, grass, items switched on by quests and the DLC worldspaces are not counted.
- The sample is 24 places on the map and 12 in each city, one spot each. Its 95% is the third or second worst place. The
  calculation covers two places in each cell, but keeps thin parts longer than the conversion.
- Whether 12 pixels look good enough is a judgement from pictures on a PC.

**The land in pieces** (2026-12-24, `outdoors land`, `format/land.md`; the opening's town, cells -21 to -15 by -5 to 2). Squares of 2,048 units: 160 of 224 can be
walked in, 701 MiB, 18 to 25 s with 4 threads. One piece: 0.3 s to make (at most 0.9), 4.5 MiB (at most 5.2), 30,200 triangles, 18,800 in
its heaviest view. Of the first 12 around the start, squares of 1,024 units came out as large (4.9 MiB) and are four times as many; with 4,096 they were 7.3 MiB
and sent 37,700 triangles. Reading takes 2.6 s where the disc is slowest, 3.6 s while somebody speaks; a square is crossed in 8.9 s.

What changes when pieces are exchanged (`outdoors borders`, 876 places on the borders, 8 ways to look, dots that change by more than 20 of 255 on average):
median 3.1%, 95% of the views 10.3%, at most 21.6%; in the town alone 5.4, 13.7 and 21.6%. A single step ahead changes 16%. But a step moves things and an exchange changes
their shape: in about one view of ten in the town a house 500 to 1,500 units away visibly turns into a coarser or finer one. Keeping
small things near the border helped a little (from 6.3 to 6.1% in the mean); half the error for everything near helped more (5.6%), but the heaviest view of a piece then has 11% more triangles
in the median and 26,700 instead of 21,200 at most.

**The last picture over the new one** (`outdoors fades`; historical measurement — `lay_over` was later removed after law `10.18` showed the overlay darkened the picture and ghosted HUD toasts). For 8 pictures after an exchange the last shown picture was laid over the
new one with 84, 77, 69, 60, 49, 37, 25 and 12 of 128. Counted: dots that change by more than 60 in the sum of their three colours from one picture to the next, and
would not on the same step without an exchange; of each walk over a border its worst picture. Limit said before: 3% at 95% of the borders in the town.

| Walks | | median | 95% | most | within 3% |
|---|---|---|---|---|---|
| town, 432 over 54 borders | at once | 4.95 | 11.57 | 27.51 | 25.5% |
| | with the last picture | 1.13 | **2.69** | 10.05 | 96.8% |
| whole land, 1,944 over 243 borders | at once | 2.70 | 8.50 | 27.45 | 55.0% |
| | with the last picture | 0.73 | 2.46 | 11.89 | 97.1% |

The town's number is flattering: seven rows of weights and about as many rules for what a piece keeps were tried on these same walks. They gave
2.49 (but views of 28,903 triangles) to 4.61, most of them 3.05 to 3.44. The 1,512
walks outside the town were looked at only once, afterwards: 97% of them are within 3%. The worst are walks close past a wall or a post, which leaves a
shadow while one looks aside. Moving the grid by half a square in x, y or both changed nothing (13.5 to 13.6% by the older count). A flat picture in place of models with missing
parts was no better.

**What a piece keeps.** A part longer than 60 pixels, or than 0.3 of its model, is never left out, and walls of more than 60,000 square units keep the edges of their pictures while
they look larger than 250 pixels. Where the heaviest view would pass 25,000 triangles both give way step by step. In the town views have 22,600 triangles in the
mean and 24,982 at most, against 18,800 in the mean before. With the people 28,127 were drawn at most on the walk to the range: more than the 27,000
at which `cost-model.md` says to stop where there is a fight.

**Fewer triangles, and whole trees** (2026-12-24, later). Six people in a fight have 7,200, so the land may send 19,800. Now the crown of a tree is whole or gone, plants nearer
than 700 units are thinned alike in every piece, and where the heaviest view passes 19,100 thirteen things give way one after the other (`GIVE` in `outdoors/src/pieces.rs`).

| Triangles sent by the land (`outdoors loads`) | median | 95% | most |
|---|---|---|---|
| walks over borders, before | 16,263 | 20,926 | 23,542 |
| now | 14,946 | 17,192 | 18,854 |
| everywhere, 7,837 places, before | 15,767 | 20,863 | 25,149 |
| now | 14,672 | 17,579 | **19,769** |

Exchanges, with the last picture over them: in the town, where the rule was chosen, 95% are within 3.07% instead of 2.69; on the 1,512 walks outside, not used for choosing, **2.32%**.
The worst, 22.5%, has the camera inside a bush. The price: bushes have fewer and larger leaves, a far windmill is its tower without the wheel, far hills are coarser.

**Nothing near by comes out of nothing** (2026-12-28, law 10.14). `outdoors things` counts whole things in place of dots, at 78 borders of the town and of the way to both fights, a border and all around:

| Nearer than 2,000 units, dots | gone | leaves gone | a card on one side | all |
|---|---|---|---|---|
| before | 83 | 148 | 7,259 | **7,490** |
| now | 26 | 0 | 866 | **892** |

What was done: plants are cards below 64 pixels and not 160, other things below 48 and not 96. A crown has one leaf of 2, from 700 units on one of 4 and from 1,400 on one of 8, larger ones that cover as much, by the distance alone.
A thing of which less than 30% of the boards would be left is a card. Wheels and flags go with their pole. Yuccas have leaves for the first time. What pays: ground beyond 4,096 units may be twice as wrong (it was a third of all triangles),
and in the densest squares what is far is half a step coarser. Making the far land models coarser as well was tried and not kept: the sky line jumped more.

**The things of the story were the larger part of what was too much.** They come whole at any distance: up to 24,900 triangles for 51 crates, doors and bottles. The hunt in PCSX2 showed
35,288 triangles in one picture. A thing is now left out when it is farther than 100 times its size (8 pixels across): 12,100 at most, and **26,323** in a picture of the hunt with everything.
Seen from behind, with the player's own body, it is 28,301: still over the 27,000.
Some still have 900 to 1,500 triangles each, made of many small parts that cannot be reduced one by one.

**Rocks carry where they are drawn.** The game's rocks are up to 60 units larger or smaller than their collision, and drawn coarser here. People stood in them to the hips. Now the drawn
triangles of rocks and cliffs are the solid ones (`invariants.md` 10.8).

**Seen from the doctor's door,** against the one room made for that place: the same hills and sky line, and more in between (houses, wrecks, posts, fences). Nothing of the old one was
found missing. Far roofs are coarser.

To repeat: `outdoors --game <dir> --out build/outdoors <cells | views | heavy | buried | sample 24 | trial x y degrees
12000 file.room>`; `--world` and `--area` select another worldspace. The longest takes about a minute.

Sources: [PCSX2's drive timing](https://github.com/PCSX2/pcsx2/blob/master/pcsx2/CDVD/CDVD_internal.h); NVForever's
`docs/spec-notes/world.md` and `physics.md` for the formats, the running speed and the original's distances.

## What stops each of the 185 opening land squares (2026-12-30)

Measured from `LAND00.DAT` (exact `pieces.rs` 7x7 eye grid with `room.visible` and `*origin`, 32 yaw x 5 pitch ways),
calibrated against 6 full `Land::piece` runs (exact `diff = 0` triangles on all 6: squares `213`, `96`, `229`, `89`, `132`, `90`).
Limits in `outdoors/src/pieces.rs`: `BUDGET = 19,100` triangles (`MOST = 27,000 - 6 * 1,200 - 700`), `BYTE_LIMIT = 6,100,000 B`, `TEX_LIMIT = 1,536 KiB`.

- **Important:** `squeeze_seen` shrinks textures to `<= 1,536 KiB` *after* `fitted()` selects the pixel step, so textures never stop `fitted()`. The exact final `pixels` step (`4.0`, `5.7`, `8.0`, `11.3`, ...) and `GIVE` index are not stored in `LAND00.DAT` or cache parts (recomputing `Land::piece` for all 185 squares takes ~1.8 h at 6 threads, ~5.5 h at 2 threads).
- **Distribution of `max_sent` (185 squares):** min `6,722`, p25 `12,555`, median `15,036`, p75 `16,691`, p95 `18,008`, max `21,447` (`1` square over `19,100`: `sq=190`).
- **Count by `max_sent` threshold:** `>= 17,572` (`0.92 * 19,100`): `22`; `>= 17,000`: `36`; `>= 16,000`: `67`; `< 16,000`: `118`; `< 15,000`: `91`.
- **Count by stop reason** (`triangles`: `max_sent >= 17,000`; `bytes`: `raw_bytes >= 5.5 MB` or `tris >= 0.85 * most_tris`; `room_left`: neither): **`room_left = 139` (`75.1%`)**, `triangles = 35` (`18.9%`), `bytes = 10` (`5.4%`), `tri+bytes = 1` (`0.5%`).
- **Textures (`squeeze_seen` post-pass):** `tex_kib >= 1,500`: `57` (`30.8%`); `>= 1,450`: `64` (`34.6%`).
- **6 calibrated `Land::piece` pixel steps:** `213 -> 4.00` (`147.9 s`, `sent 11,371`), `96 -> 4.00` (`109.6 s`, `sent 14,781`), `229 -> 4.00` (`94.8 s`, `sent 9,619`), `89 -> 11.31` (`47.5 s`, `sent 17,920`), `132 -> 8.00` (`135.9 s`, `sent 17,426`), `90 -> 4.00*` (`139.8 s`, `sent 17,635`, `raw 5.99 MB`, `GIVE > 0` or byte cap).
- **Verdict:** **Yes — `139 / 185` (`75.1%`, well above the `1/3` = `62 / 185` bar) have headroom under both `19,100` triangles and `6.1 MB`.** Note that `57 / 185` (`30.8%`) are already texture-squeezed to `>= 1,500 KiB`, and lowering `LEAST_PIXELS` from `4.0` to `2.0` will spend the remaining triangle/byte room on the sparse/mid squares while leaving the `36` triangle-capped squares near `19,100`.

| sq | (gx,gy) | max_sent | tris / most | raw MB | tex KiB | pixels (if run) | stop |
|---:|:---:|---:|---:|---:|---:|---:|---|
| 7 | (7,0) | 9,217 | 44,609 / 63,437 | 4.38 | 887 | - | room_left |
| 8 | (8,0) | 12,384 | 51,949 / 57,305 | 5.34 | 1,100 | - | bytes |
| 9 | (9,0) | 14,991 | 51,445 / 59,171 | 5.43 | 1,247 | - | bytes |
| 10 | (10,0) | 16,663 | 43,443 / 62,627 | 5.06 | 1,534 | - | room_left |
| 11 | (11,0) | 16,304 | 47,836 / 65,364 | 5.21 | 1,525 | - | room_left |
| 12 | (12,0) | 16,827 | 47,028 / 69,502 | 4.99 | 1,533 | - | room_left |
| 13 | (13,0) | 13,412 | 49,545 / 71,123 | 5.02 | 1,524 | - | room_left |
| 21 | (7,1) | 12,062 | 51,681 / 59,176 | 5.07 | 960 | - | bytes |
| 22 | (8,1) | 12,363 | 51,296 / 56,611 | 5.62 | 1,339 | - | bytes |
| 23 | (9,1) | 15,381 | 42,651 / 58,215 | 5.19 | 1,421 | - | room_left |
| 24 | (10,1) | 15,762 | 41,556 / 62,667 | 4.99 | 1,534 | - | room_left |
| 25 | (11,1) | 15,310 | 38,518 / 66,956 | 4.59 | 1,535 | - | room_left |
| 26 | (12,1) | 14,345 | 48,201 / 67,944 | 5.13 | 1,531 | - | room_left |
| 27 | (13,1) | 13,187 | 43,373 / 71,756 | 4.68 | 1,535 | - | room_left |
| 35 | (7,2) | 12,379 | 51,908 / 59,593 | 5.16 | 1,009 | - | bytes |
| 36 | (8,2) | 11,893 | 50,565 / 55,626 | 5.65 | 1,307 | - | bytes |
| 37 | (9,2) | 13,918 | 43,075 / 54,315 | 5.39 | 1,445 | - | room_left |
| 38 | (10,2) | 13,099 | 48,285 / 62,873 | 5.15 | 1,320 | - | room_left |
| 39 | (11,2) | 13,344 | 50,948 / 62,065 | 5.58 | 1,515 | - | bytes |
| 40 | (12,2) | 10,454 | 43,422 / 67,868 | 4.75 | 1,424 | - | room_left |
| 41 | (13,2) | 15,272 | 43,097 / 71,413 | 4.59 | 1,454 | - | room_left |
| 48 | (6,3) | 13,359 | 37,466 / 69,077 | 3.69 | 854 | - | room_left |
| 49 | (7,3) | 15,785 | 40,652 / 59,223 | 4.58 | 1,010 | - | room_left |
| 50 | (8,3) | 12,874 | 48,487 / 55,301 | 5.41 | 1,183 | - | bytes |
| 51 | (9,3) | 13,357 | 50,174 / 61,401 | 5.24 | 1,281 | - | room_left |
| 52 | (10,3) | 13,461 | 51,028 / 65,251 | 5.18 | 1,337 | - | room_left |
| 53 | (11,3) | 12,442 | 41,611 / 67,962 | 4.61 | 1,404 | - | room_left |
| 54 | (12,3) | 12,826 | 37,277 / 70,503 | 4.07 | 1,256 | - | room_left |
| 55 | (13,3) | 13,309 | 38,483 / 71,935 | 3.97 | 1,142 | - | room_left |
| 61 | (5,4) | 8,893 | 35,134 / 71,849 | 3.36 | 866 | - | room_left |
| 62 | (6,4) | 16,104 | 44,582 / 65,759 | 4.43 | 1,001 | - | room_left |
| 63 | (7,4) | 16,954 | 47,648 / 61,016 | 5.04 | 1,180 | - | room_left |
| 64 | (8,4) | 16,793 | 52,112 / 61,639 | 5.32 | 1,202 | - | room_left |
| 65 | (9,4) | 15,140 | 48,459 / 64,700 | 5.05 | 1,326 | - | room_left |
| 66 | (10,4) | 12,168 | 38,111 / 69,479 | 4.12 | 1,199 | - | room_left |
| 67 | (11,4) | 14,049 | 37,287 / 72,616 | 3.78 | 1,060 | - | room_left |
| 68 | (12,4) | 11,963 | 34,020 / 71,512 | 3.51 | 938 | - | room_left |
| 69 | (13,4) | 13,446 | 40,143 / 71,592 | 3.74 | 833 | - | room_left |
| 74 | (4,5) | 15,984 | 45,483 / 68,292 | 4.21 | 935 | - | room_left |
| 75 | (5,5) | 15,518 | 42,959 / 68,334 | 4.20 | 1,038 | - | room_left |
| 76 | (6,5) | 14,660 | 40,138 / 67,066 | 4.31 | 1,166 | - | room_left |
| 77 | (7,5) | 12,334 | 42,988 / 65,638 | 4.78 | 1,340 | - | room_left |
| 78 | (8,5) | 12,268 | 45,351 / 65,769 | 4.91 | 1,359 | - | room_left |
| 79 | (9,5) | 12,096 | 45,778 / 66,639 | 4.81 | 1,288 | - | room_left |
| 80 | (10,5) | 11,516 | 39,906 / 71,482 | 4.18 | 1,219 | - | room_left |
| 81 | (11,5) | 14,762 | 39,602 / 70,333 | 3.92 | 964 | - | room_left |
| 82 | (12,5) | 14,093 | 37,726 / 67,072 | 3.75 | 752 | - | room_left |
| 83 | (13,5) | 15,681 | 43,381 / 69,514 | 3.92 | 773 | - | room_left |
| 87 | (3,6) | 14,898 | 34,576 / 69,203 | 3.55 | 911 | - | room_left |
| 88 | (4,6) | 16,919 | 32,918 / 67,434 | 3.74 | 1,080 | - | room_left |
| 89 | (5,6) | 17,920 | 33,425 / 68,278 | 3.92 | 1,253 | 11.31 | triangles |
| 90 | (6,6) | 17,635 | 63,137 / 66,730 | 5.99 | 1,534 | 4.00* | tri+bytes |
| 91 | (7,6) | 15,768 | 47,669 / 69,998 | 5.02 | 1,534 | - | room_left |
| 92 | (8,6) | 13,415 | 54,438 / 66,165 | 5.56 | 1,533 | - | bytes |
| 93 | (9,6) | 13,398 | 46,315 / 66,831 | 4.98 | 1,359 | - | room_left |
| 94 | (10,6) | 13,939 | 41,168 / 70,304 | 4.40 | 1,273 | - | room_left |
| 95 | (11,6) | 15,036 | 44,892 / 68,139 | 4.37 | 1,021 | - | room_left |
| 96 | (12,6) | 14,781 | 43,061 / 63,755 | 4.34 | 881 | 4.00 | room_left |
| 97 | (13,6) | 16,882 | 48,436 / 65,171 | 4.42 | 790 | - | room_left |
| 101 | (3,7) | 15,586 | 38,725 / 66,478 | 4.10 | 1,049 | - | room_left |
| 102 | (4,7) | 18,124 | 31,024 / 67,594 | 3.80 | 1,239 | - | triangles |
| 103 | (5,7) | 18,055 | 36,664 / 69,289 | 4.18 | 1,432 | - | triangles |
| 104 | (6,7) | 16,567 | 38,750 / 69,141 | 4.45 | 1,533 | - | room_left |
| 105 | (7,7) | 17,210 | 41,423 / 70,310 | 4.56 | 1,535 | - | triangles |
| 106 | (8,7) | 16,796 | 38,268 / 69,209 | 4.51 | 1,533 | - | room_left |
| 107 | (9,7) | 16,590 | 44,928 / 68,140 | 4.95 | 1,488 | - | room_left |
| 108 | (10,7) | 14,926 | 44,495 / 70,702 | 4.59 | 1,297 | - | room_left |
| 109 | (11,7) | 17,151 | 47,611 / 67,551 | 4.71 | 1,150 | - | triangles |
| 110 | (12,7) | 13,285 | 42,969 / 62,491 | 4.47 | 947 | - | room_left |
| 111 | (13,7) | 17,272 | 53,137 / 66,690 | 4.76 | 949 | - | triangles |
| 115 | (3,8) | 15,943 | 35,690 / 65,810 | 4.08 | 1,140 | - | room_left |
| 116 | (4,8) | 17,271 | 33,404 / 68,355 | 4.17 | 1,502 | - | triangles |
| 117 | (5,8) | 18,064 | 38,614 / 68,701 | 4.43 | 1,535 | - | triangles |
| 118 | (6,8) | 17,410 | 42,461 / 69,603 | 4.62 | 1,534 | - | triangles |
| 119 | (7,8) | 17,828 | 41,998 / 70,691 | 4.50 | 1,536 | - | triangles |
| 120 | (8,8) | 18,333 | 42,104 / 69,265 | 4.65 | 1,533 | - | triangles |
| 121 | (9,8) | 15,744 | 39,233 / 69,864 | 4.49 | 1,535 | - | room_left |
| 122 | (10,8) | 12,722 | 46,593 / 71,527 | 4.87 | 1,491 | - | room_left |
| 123 | (11,8) | 14,783 | 38,291 / 69,478 | 4.18 | 1,223 | - | room_left |
| 124 | (12,8) | 13,106 | 37,020 / 65,366 | 4.05 | 1,001 | - | room_left |
| 125 | (13,8) | 12,994 | 44,724 / 67,888 | 4.26 | 961 | - | room_left |
| 129 | (3,9) | 15,411 | 36,178 / 66,971 | 4.18 | 1,257 | - | room_left |
| 130 | (4,9) | 17,908 | 37,442 / 67,779 | 4.50 | 1,535 | - | triangles |
| 131 | (5,9) | 18,337 | 42,466 / 69,242 | 4.68 | 1,535 | - | triangles |
| 132 | (6,9) | 17,426 | 59,030 / 70,499 | 5.50 | 1,525 | 8.00 | triangles |
| 133 | (7,9) | 18,152 | 41,308 / 71,001 | 4.44 | 1,531 | - | triangles |
| 134 | (8,9) | 16,593 | 42,258 / 70,331 | 4.58 | 1,525 | - | room_left |
| 135 | (9,9) | 17,137 | 34,777 / 71,125 | 4.17 | 1,534 | - | triangles |
| 136 | (10,9) | 13,070 | 45,036 / 71,783 | 4.80 | 1,534 | - | room_left |
| 137 | (11,9) | 9,939 | 36,017 / 69,486 | 4.25 | 1,390 | - | room_left |
| 138 | (12,9) | 12,131 | 35,940 / 68,219 | 3.95 | 1,095 | - | room_left |
| 139 | (13,9) | 10,205 | 37,218 / 69,121 | 3.77 | 928 | - | room_left |
| 143 | (3,10) | 16,147 | 43,722 / 67,716 | 4.68 | 1,407 | - | room_left |
| 144 | (4,10) | 17,747 | 42,437 / 67,746 | 4.78 | 1,526 | - | triangles |
| 145 | (5,10) | 14,362 | 53,539 / 69,316 | 5.24 | 1,535 | - | room_left |
| 146 | (6,10) | 16,152 | 59,295 / 70,573 | 5.54 | 1,528 | - | bytes |
| 147 | (7,10) | 17,207 | 53,663 / 70,997 | 5.22 | 1,527 | - | triangles |
| 148 | (8,10) | 17,344 | 41,848 / 72,226 | 4.48 | 1,532 | - | triangles |
| 149 | (9,10) | 18,008 | 39,955 / 72,976 | 4.40 | 1,536 | - | triangles |
| 150 | (10,10) | 13,833 | 40,452 / 71,317 | 4.59 | 1,533 | - | room_left |
| 151 | (11,10) | 12,634 | 37,574 / 69,143 | 4.34 | 1,370 | - | room_left |
| 152 | (12,10) | 11,230 | 34,091 / 68,649 | 3.90 | 1,152 | - | room_left |
| 153 | (13,10) | 11,628 | 31,596 / 70,145 | 3.37 | 893 | - | room_left |
| 157 | (3,11) | 13,993 | 35,962 / 69,882 | 4.13 | 1,366 | - | room_left |
| 158 | (4,11) | 16,244 | 41,638 / 67,831 | 4.73 | 1,528 | - | room_left |
| 159 | (5,11) | 15,617 | 42,402 / 69,426 | 4.63 | 1,528 | - | room_left |
| 160 | (6,11) | 17,854 | 43,076 / 71,055 | 4.58 | 1,531 | - | triangles |
| 161 | (7,11) | 17,129 | 45,299 / 72,189 | 4.65 | 1,531 | - | triangles |
| 162 | (8,11) | 16,691 | 55,295 / 73,078 | 5.12 | 1,531 | - | room_left |
| 163 | (9,11) | 15,023 | 34,532 / 74,327 | 3.95 | 1,535 | - | room_left |
| 164 | (10,11) | 16,561 | 42,824 / 71,091 | 4.74 | 1,534 | - | room_left |
| 165 | (11,11) | 11,223 | 40,740 / 68,241 | 4.52 | 1,335 | - | room_left |
| 166 | (12,11) | 10,735 | 35,303 / 68,221 | 3.86 | 1,029 | - | room_left |
| 167 | (13,11) | 9,241 | 30,290 / 69,398 | 3.26 | 787 | - | room_left |
| 171 | (3,12) | 13,107 | 40,460 / 70,756 | 4.14 | 1,227 | - | room_left |
| 172 | (4,12) | 16,615 | 39,289 / 68,251 | 4.47 | 1,459 | - | room_left |
| 173 | (5,12) | 16,187 | 33,079 / 71,001 | 4.04 | 1,536 | - | room_left |
| 174 | (6,12) | 16,986 | 41,440 / 70,624 | 4.50 | 1,533 | - | room_left |
| 175 | (7,12) | 15,582 | 51,883 / 70,166 | 5.11 | 1,534 | - | room_left |
| 176 | (8,12) | 18,154 | 33,638 / 72,007 | 3.93 | 1,527 | - | triangles |
| 177 | (9,12) | 17,733 | 31,376 / 73,748 | 3.77 | 1,535 | - | triangles |
| 178 | (10,12) | 17,405 | 43,832 / 71,446 | 4.76 | 1,527 | - | triangles |
| 179 | (11,12) | 11,448 | 38,544 / 68,747 | 4.33 | 1,309 | - | room_left |
| 180 | (12,12) | 10,808 | 33,369 / 68,539 | 3.73 | 1,006 | - | room_left |
| 181 | (13,12) | 11,130 | 34,372 / 68,269 | 3.57 | 800 | - | room_left |
| 185 | (3,13) | 10,601 | 41,141 / 68,778 | 4.09 | 1,052 | - | room_left |
| 186 | (4,13) | 15,840 | 40,872 / 67,675 | 4.44 | 1,339 | - | room_left |
| 187 | (5,13) | 17,624 | 33,901 / 70,464 | 4.15 | 1,533 | - | triangles |
| 188 | (6,13) | 17,091 | 43,525 / 71,666 | 4.62 | 1,535 | - | triangles |
| 189 | (7,13) | 16,736 | 45,901 / 69,933 | 4.80 | 1,533 | - | room_left |
| 190 | (8,13) | 21,447 | 33,834 / 71,864 | 3.92 | 1,534 | - | triangles |
| 191 | (9,13) | 18,456 | 31,060 / 73,347 | 3.76 | 1,535 | - | triangles |
| 192 | (10,13) | 15,718 | 34,560 / 72,221 | 4.07 | 1,476 | - | room_left |
| 193 | (11,13) | 12,803 | 44,303 / 67,445 | 4.64 | 1,262 | - | room_left |
| 194 | (12,13) | 11,740 | 35,937 / 66,895 | 3.89 | 963 | - | room_left |
| 195 | (13,13) | 13,187 | 35,290 / 66,104 | 3.70 | 793 | - | room_left |
| 198 | (2,14) | 8,042 | 28,234 / 72,946 | 2.76 | 702 | - | room_left |
| 199 | (3,14) | 13,474 | 40,015 / 68,485 | 3.90 | 940 | - | room_left |
| 200 | (4,14) | 17,968 | 50,389 / 65,203 | 4.97 | 1,222 | - | triangles |
| 201 | (5,14) | 17,597 | 37,340 / 68,745 | 4.34 | 1,447 | - | triangles |
| 202 | (6,14) | 16,410 | 36,837 / 72,379 | 4.19 | 1,536 | - | room_left |
| 203 | (7,14) | 15,414 | 37,168 / 70,872 | 4.26 | 1,536 | - | room_left |
| 204 | (8,14) | 16,429 | 45,339 / 70,375 | 4.78 | 1,533 | - | room_left |
| 205 | (9,14) | 17,701 | 38,291 / 71,565 | 4.32 | 1,533 | - | triangles |
| 206 | (10,14) | 15,843 | 43,348 / 69,619 | 4.65 | 1,469 | - | room_left |
| 207 | (11,14) | 17,539 | 47,255 / 67,611 | 4.78 | 1,299 | - | triangles |
| 208 | (12,14) | 15,546 | 45,513 / 66,224 | 4.47 | 1,039 | - | room_left |
| 209 | (13,14) | 15,104 | 42,745 / 66,141 | 4.19 | 901 | - | room_left |
| 211 | (1,15) | 6,722 | 24,639 / 71,580 | 2.40 | 489 | - | room_left |
| 212 | (2,15) | 9,545 | 24,592 / 71,982 | 2.42 | 516 | - | room_left |
| 213 | (3,15) | 11,371 | 27,475 / 67,575 | 3.11 | 788 | 4.00 | room_left |
| 214 | (4,15) | 11,375 | 42,884 / 66,008 | 4.30 | 1,023 | - | room_left |
| 215 | (5,15) | 15,537 | 39,568 / 68,327 | 4.12 | 1,126 | - | room_left |
| 216 | (6,15) | 16,973 | 35,055 / 71,138 | 3.93 | 1,276 | - | room_left |
| 217 | (7,15) | 16,103 | 42,464 / 70,232 | 4.49 | 1,389 | - | room_left |
| 218 | (8,15) | 16,193 | 44,929 / 68,939 | 4.72 | 1,416 | - | room_left |
| 219 | (9,15) | 17,136 | 40,496 / 69,778 | 4.50 | 1,470 | - | triangles |
| 220 | (10,15) | 15,492 | 43,758 / 69,125 | 4.54 | 1,361 | - | room_left |
| 221 | (11,15) | 12,563 | 44,958 / 68,283 | 4.38 | 1,102 | - | room_left |
| 222 | (12,15) | 11,388 | 47,592 / 69,889 | 4.41 | 1,073 | - | room_left |
| 223 | (13,15) | 13,654 | 39,207 / 70,452 | 3.82 | 993 | - | room_left |
| 226 | (2,16) | 8,701 | 29,821 / 70,049 | 2.78 | 494 | - | room_left |
| 227 | (3,16) | 12,730 | 34,685 / 64,228 | 3.43 | 570 | - | room_left |
| 228 | (4,16) | 14,187 | 42,737 / 63,795 | 4.06 | 715 | - | room_left |
| 229 | (5,16) | 9,619 | 40,652 / 66,834 | 3.98 | 860 | 4.00 | room_left |
| 230 | (6,16) | 17,987 | 45,691 / 68,524 | 4.39 | 1,041 | - | triangles |
| 231 | (7,16) | 16,350 | 37,236 / 70,409 | 3.93 | 1,142 | - | room_left |
| 232 | (8,16) | 15,936 | 39,433 / 68,976 | 4.22 | 1,214 | - | room_left |
| 233 | (9,16) | 16,617 | 47,253 / 67,558 | 4.82 | 1,319 | - | room_left |
| 234 | (10,16) | 16,819 | 53,948 / 67,281 | 5.11 | 1,273 | - | room_left |
| 235 | (11,16) | 14,931 | 46,132 / 68,328 | 4.40 | 1,097 | - | room_left |
| 236 | (12,16) | 14,741 | 41,888 / 71,640 | 3.98 | 1,097 | - | room_left |
| 237 | (13,16) | 9,877 | 23,151 / 73,281 | 2.80 | 988 | - | room_left |
| 240 | (2,17) | 9,142 | 28,507 / 72,742 | 2.58 | 499 | - | room_left |
| 241 | (3,17) | 10,316 | 30,983 / 67,195 | 3.08 | 526 | - | room_left |
| 242 | (4,17) | 9,425 | 36,772 / 66,421 | 3.55 | 666 | - | room_left |
| 243 | (5,17) | 11,250 | 36,636 / 67,331 | 3.56 | 703 | - | room_left |
| 244 | (6,17) | 16,678 | 41,664 / 68,280 | 3.96 | 863 | - | room_left |
| 245 | (7,17) | 16,672 | 32,870 / 70,886 | 3.50 | 1,000 | - | room_left |
| 246 | (8,17) | 12,555 | 44,068 / 70,353 | 4.24 | 1,095 | - | room_left |
| 247 | (9,17) | 12,243 | 45,204 / 69,086 | 4.44 | 1,164 | - | room_left |
| 248 | (10,17) | 10,193 | 44,932 / 66,935 | 4.55 | 1,204 | - | room_left |
| 249 | (11,17) | 10,370 | 37,727 / 68,173 | 4.13 | 1,212 | - | room_left |
| 250 | (12,17) | 11,104 | 35,171 / 69,045 | 3.74 | 1,063 | - | room_left |
| 251 | (13,17) | 11,277 | 26,932 / 70,996 | 3.12 | 983 | - | room_left |

## The sky
`converter/crates/outdoors/src/sky.rs` bakes the atmosphere and cloud layers into `HALVES = 2` textures of `SIZE = (256, 128)` spanning `-6` to `90` degrees elevation (`LOW` to `HIGH`). Splitting the sky around the horizon keeps each texture within the PS2's 256-pixel width limit while providing 512 palette colours across the two halves. The first and last columns of each half duplicate the neighbour's edge to hide the vertical seam.

`dome` builds the mesh drawn around the eye at `FAR = 90_000.0` with `AROUND = 6` segments per half across five elevation rings (`[-6.0, 8.0, 28.0, 56.0, 90.0]`), omitting redundant degenerate triangles at the zenith ring for 84 triangles total across both halves. `picture` samples `meshes\sky\atmosphere.nif` via `weights` and `between`, then composites visible layers from `meshes\sky\clouds.nif` via `cloud`, applying `day.grade.of`. At runtime, `day_find_sky` (`runtime/core/daylight.cpp`) picks the sky texture for the current room, and `runtime/ee/renderer.cpp` places it on the stage.

To prevent pole pinching or pie-slice seams when looking straight up, `towards` computes every texel's view direction by inverting the barycentric coordinates of the exact `dome` triangles it will be drawn onto. For the unused half of the topmost row of texels, it extends the nearest triangle so bilinear filtering blends cleanly across the pole. Cloud rays are also rotated aside by `ASIDE = 0.0094` radians so rays do not slip between edges of the source mesh.

