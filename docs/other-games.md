# What finished PS2 games teach us

`reference-loads.md` says how much other games draw. This file asks **how**, and only where an answer would change a
decision of ours. Questions and guesses were written on 2026-12-24 before anything below was counted; guesses are not
changed afterwards.

**What may be taken:** ideas, ways to lay out data, numbers. Never code, not even one routine of a VU program written
again line by line: a decompiled game still belongs to its makers, whatever licence stands beside it. Who reads such a
source writes notes here in own words; who writes our code reads only the notes. No picture, dump or piece of these games
belongs in this repository.

## Questions
All are counted from frames recorded on 2026-12-23 (7 of God of War II, 15 and more of San Andreas, 5 of Gun, 2 of Shadow
of the Colossus) and from the memory in their save states. Nothing here is a speed: an emulator does not know a console's.

| # | Counted | Decision that hangs on it | Guess |
|---|---|---|---|
| Q1 | Corners sent for a triangle; bytes sent for a corner | Rooms and land in strips (row 3 of "What would buy the most time") | God of War II needs 1.5 corners a triangle or fewer; we send 3. Everybody sends three quadwords a corner, as we do |
| Q2 | Page changes in the order in which the game draws | The price of a page change, our weakest assumption (4 / 12 / 40) | God of War II changes at most 0.5 pages a triangle; with counted pages it fits 1/60 s in the expected case |
| Q3 | Sizes, kinds and number of textures; what is sent in a frame | Textures of 4 bits; sending textures while drawing (ours: nothing) | More than half of all texels have 4 bits; God of War II sends each texture once a frame |
| Q4 | Triangles drawn again in the same place | A second layer for light or shine | At least a quarter of God of War II's triangles are second layers |
| Q5 | What goes to VU1 for a person: finished places, or bones and shares | Bending skins on the EE or on VU1 | Bones and shares go to VU1, at most two bones a corner |
| Q6 | Triangles that cover two pixels or fewer | Coarser shapes for far things | God of War II wastes few near by: a quarter or less |

What would show that a guess is wrong stands in it. If Q2 comes out wrong, the price of a page is too high in our model and has
to come down to what lets this game fit, because it ran on consoles.

## Results
Counted on 2026-12-24 from one whole picture of each recording. Jak 3 (11 pictures: 6 of its opening films, 5 in play) was
recorded that morning, after the others had been counted, so there is no guess for it. No speed was measured: what follows
is what the games send, never how long a console takes for it.

| Guess | Came out |
|---|---|
| Q1 | Half wrong. God of War II sends 1.66 to 1.83 corners a triangle, not 1.5 or fewer. Three quadwords a corner is right, for all five games |
| Q2 | Wrong. 0.70 to 1.02 page changes a triangle, and at our expected price only 1 of its 7 moments fits 1/60 s. So the price has to come down, as written above |
| Q3 | Wrong for God of War II (32% of its texels have 4 bits), right for Shadow of the Colossus (88%) and San Andreas (59%). Sent once a picture: right, 16 or 17 different ones in 17 or 18 pieces |
| Q4 | Wrong. 3 to 6% are drawn again in the same place. Its look comes from textures and colours, not from layers |
| Q5 | Right. Bones and shares go to VU1; of 58,884 lit corners a quarter hangs on two bones, the rest on one |
| Q6 | Wrong. 48% are outside the picture, hit no pixel or cover two at most. Ours: 56%. Waste like this is normal |

| One picture | God of War II (7) | Jak 3 (11) | Colossus (2) | Gun (5) | San Andreas (10) | ours, an old fight |
|---|---|---|---|---|---|---|
| Triangles, thousands | 78 - 87 | 47 - 108 | 20 - 50 | 6 - 24 | 12 - 34 | 18 |
| Corners a triangle | 1.7 - 1.8 | 1.3 - 1.5 | 1.7 - 2.0 | 2.0 - 2.4 | 2.1 - 3.4 | 3.0 |
| Page changes a triangle, lowest count | 0.7 - 1.0 | 0.4 - 2.2 | 1.2 - 2.3 | 1.6 - 7.7 | 0.9 - 2.1 | 0.6 |
| Outside, no pixel, two at most | 48% | 55% | 61% | 39% | 61% | 56% |
| Textures; changes of texture | 88 - 103; 121 - 143 | 137 - 255; 562 - 2,728 | 108 - 142; 1,383 - 1,621 | 32 - 98; 51 - 316 | 116 - 349; 236 - 915 | 11; 67 |
| Texels with 4 bits | 32% | 4% | 88% | 33% | 59% | 0 |
| Sent while drawing, MiB | 0.7 | 2.0 - 2.8 | 1.3 - 1.7 | 0.4 - 1.3 | 0.8 - 2.5 | 0 |
| Bits of colour, drawn / shown | 32 / 24 | 32 / 32 | 32 / 24 | 32 / 16 | 32 / 16 | 16 / 16 |

**What a person costs** (triangles and 8-bit textures; the San Andreas rows were read from the model headers on the disc, read only, numbers only, not from frames):

| | triangles | pictures (8 bits) |
|---|---|---|
| Jak 3, films | 11,300 and 2,600 blended for each of two people in full view; a small animal alone 9,500 and 8,500 | |
| Jak 3, in play | 4,800 and 1,800 for the hero with the animal on the shoulder | |
| God of War II, in play | 6,600 for the hero, 2,500 or more for each of four soldiers | |
| San Andreas, in the street (265 models) | 844 to 2,048, half above 1,079 (quarters 1,011 and 1,202) | one of 128 x 256 for 235 of 265 |
| San Andreas, hero in first clothes | 2,332 (head 756, trunk and arms 646, trousers 428, hands 300, shoes 202) | 128 x 128 face, 256 x 256 trunk, 128 x 256 legs, 64 x 64 shoes |
| Ours | 630 outdoors, 1,030 for who has something to say there; 1,620 alone in a room; 1,400 for the player | 128 x 128 for most; 256 x 256 alone in a room |

**What goes to VU1**, followed through the whole drawing list in one save state each. God of War II: 16 to 19 bytes a corner (place 4 x 16
bits, texture 2 x 16, colour 4 x 8, a normal of 3 x 8 only where light needs it), about 35 bytes a triangle with
everything. Colossus: 20 bytes a corner. Jak 3: about 1.6 MB for all shapes of a picture of 68,000 to 108,000 triangles. Ours:
24 bytes a corner, 72 a triangle. Of the 4.3 MB that God of War II sends in a picture its EE writes only 51 KB; the rest is called where it lies.
VU1's program is exchanged 82 times a picture (Jak 3: 142 times, 270 KB): a program for each kind of thing.

## The price of a page change
The most that one may cost, in GS cycles, if the game keeps its rate (our tool's prices for the rest):

| | lowest count of changes | middle | highest |
|---|---|---|---|
| God of War II, 7 moments, 60 a second | 12.9 - 18.9 | 8.1 - 12.3 | 5.0 - 7.8 |
| Jak 3 in play, 5 moments, 60 a second | 15.5 - 22.9 | 9.5 - 14.6 | 5.2 - 8.8 |
| God of War II, 30 a second | 39.0 - 52.1 | 25.9 - 35.1 | 17.8 - 24.2 |
| Jak 3 in play, 30 a second | 43.9 - 59.9 | 28.5 - 40.2 | 18.7 - 27.3 |

- God of War was made for a constant 60, and the first Jak counted 60 pictures a second (sources below); in the emulator both games
  start a new picture in every field. How well they keep that on a console was not found in any source.
- **Our 40 is too high.** With it, God of War II would show about 16 pictures a second in ordinary play. With the highest
  count, which our high case uses, even 20 makes 4 of the 12 moments miss 30.
- Our 12 is not too low: with the middle count 4 of the 12 moments fit 1/60 s at 12, and all 12 at 8.
- One film scene of Jak 3 full of dust would not reach 30 even at 10 a change. It proves nothing, since nobody knows
  whether it does.

With 20 in place of 40 our worst fight takes 24.0 ms in the high case, and 27.1 with 35,000 triangles (31.1 with 45,000). So the GS
would bear about 35,000. The limit itself stays where it is until batches and the EE's work have been looked at too.

## What we take from it
In this order. Memory was counted on three of the 185 pieces of our own land: the middle one by size (4.8 MiB), the largest (6.0) and one
between them (5.4).

| | Gains | Costs, or has to be looked at first |
|---|---|---|
| 1. Textures of 4 bits where 16 colours are enough | A piece's textures fall from 1.0 - 1.5 MiB to about half. The error is 2.5 to 3.1 of 255; halving their size instead, for the same memory, gives 6.1 to 7.1 | A kind for each texture in the file, 16 colours instead of 256 for it. Pictures of the town against the game's, before and after |
| 2. Corners of 16 bytes | 14 to 17% of a piece in memory. Nothing on the disc: packing finds it already | About 6 cycles a triangle more on VU1 (28 now), its loop scheduled again. Places in steps of 1/16 unit, larger steps for 3 to 6% of the batches |
| 3. Solids of 24 bytes a triangle, not 48 | 0.4 - 0.8 MiB a piece | Where things stand changes a little, so every digest has to be made again |
| 1 to 3 together | **41 to 44% of a piece**: two in memory take 7 MiB, not 12; 23 to 33% on the disc | |
| 4. The high price of a page change 20, not 40 | About 35,000 triangles where we stop at 27,000 | Batches and the EE's work; at last a console |
| 5. A finer version of whoever is talking: 3,600 triangles, not 1,800 | The face half as unlike the full one, see below | About 1 ms (0.7 EE, 0.2 VU1) and 250 KB for the one person, by the numbers in `format/actor.md`. More than 1,000 points: in two parts through the scratchpad |
| 6. A picture drawn with 32 bits of colour, as in all five | No bands in fog, smoke and dark corners. For our old fight 0.05 / 0.16 / 0.5 ms on the GS | 448 KiB of the GS's 4 MB, as much again if the depth has to follow; there is room after 1. One pair of pictures decides |
| 7. A piece's textures are kept in memory after they have been sent to the GS | 1.0 - 1.5 MiB a piece, half of it after 1 | Turning back to the piece before needs them again |

**Faces.** The game's own people have 8,000 to 10,600 triangles, so finished PS2 games show heroes about as fine as they are, one or two at a
time. Three people of the town, each made with more and more triangles and compared at a talk's distance (24 units, three views, 1 - SSIM of the
brightness, 0 is the same) with all of theirs; the texture is the same 256 x 256 in all, so only the shape counts, and the numbers are lower than those in
`opening.md`:

| Triangles | 1,200 | 1,800 | 2,400 | 3,600 | 5,000 | 7,000 |
|---|---|---|---|---|---|---|
| Unlike the full person | 0.38 | 0.30 | 0.24 | 0.15 | 0.07 | 0.02 |

Seen side by side, nose, mouth, ears and the outline of the hair are still cut roughly at 1,800; at 3,600 one has to look for differences. The tool stops at
1,000 points today; for this it was lifted in a copy.

**Left alone.** Strips for the land: cut into our batches they come to 2.2 to 2.3 corners a triangle and save 0.3 to 0.5 MiB a
piece (`outdoors.md` says about 0.6 of 14 ms). Second layers: they do not make these games' look. Sending textures while drawing: ours fit.
Bending far people's skins on VU1: only when the EE turns out to be what holds us up.

**Ideas in what the notes in the first Jak's source explain** (not Jak 3's, which is what was measured), for when they are needed: scenery as one shape with many places, each at one of up to
four levels by its distance; light by the hour as eight ready sets of colours, of which only a small table is mixed, and only when it
changes; what can be seen from where, prepared for each place; one program on VU1 for near shapes that have to be cut
and a quicker one for all others; solids kept small and unpacked once a step around whoever moves; textures written so
that they go up as 32 bits, the quickest kind.

## Second round: farther into three games
Written on 2026-12-24 before any of it was counted. Saves from later in Gun, Jak 3 and God of War II were found, so that their open land
can be seen and not only their first minutes. In each game at least five views in play, looking around from places that are chosen for being
wide or crowded, before their numbers are known.

| # | Counted | Decision that hangs on it | Guess |
|---|---|---|---|
| R1 | Triangles in a view of open land and of a town, in Gun and Jak 3 | Our 16,000 for land and 27,000 for all | Gun 15,000 to 35,000, no more in the town than outside; Jak 3's desert 50,000 to 90,000 |
| R2 | The most a page change may cost, middle count, at 60 a second (Jak 3, God of War II) | 20 for the high case, 12 for the expected one | No moment needs less than 8; fewer than half fit at 12 |
| R3 | Triangles of one person in a street of Gun | 1,200 for a person of ours | 1,000 to 1,500 |
| R4 | Share of texels with 4 bits in open land | Textures of 4 bits for our land | Gun more than half, Jak 3 under a tenth |

## What this does not tell
- No game was played for long. Jak 3's open desert, the place most like ours, was seen only in films.
- God of War II has a fixed camera and Jak 3 levels made for this machine; we have a free camera and land made for a PC.
- No decompiled source of God of War II that a person could read was found: only a viewer for its files and a translation of the
  first game by machine. Of Jak's sources only the explanations in ten files of the first
  game were read, not the code, and nothing of Jak 3's. No source of San Andreas, Gun or Shadow of the Colossus was read.
- Gun's drawing list was not found in its save state.

## Sources
- God of War, a constant 60 and how the team worked: [report of the talk at GDC 2006](https://www.gamedeveloper.com/design/gdc-i-god-of-war-i-how-the-left-and-right-brain-learned-to-love-one-another),
  [notes of a listener](https://snarfed.org/gdc_2006)
- Jak and Daxter: [postmortem by one of its makers](https://www.gamedeveloper.com/design/postmortem-naughty-dog-s-i-jak-and-daxter-the-precursor-legacy-i-);
  OpenGOAL's [basics of drawing](https://opengoal.dev/docs/porting-info/drawable_and_tfrag/basics) and [graphics](https://opengoal.dev/docs/porting-info/graphics)
- [Files of God of War, a viewer](https://github.com/mogaika/god_of_war_browser)
