# The whole game, not only its rooms

Until 2026-12-23 every budget here was about pictures. This page counts the rest of the base game, without add-ons unless
said, from the author's copy: `survey --whole`, `survey --rules`, and the conversion of all interiors. M measured, D documented, A assumed.

## Disc: 4,489 MiB, a DVD-R
| Part | As planned until now, MiB | As it has to be, MiB |
|---|---|---|
| Outdoors: models and textures | 2,900, a copy for every cell (M) | 178, stored once (M) |
| Outdoors: ground, middle and far packs, places, collision, visible sets | in the above | 450 (A) |
| Interiors | 1,647 (M, 367 rooms) | 580 to 690, packed (M on a sample, see below) |
| Speech, 52,936 files, 56.5 h | not counted | 1,221 / **1,772** / 2,442 at 11 / 16 / 22 kHz (M) |
| Music 6.75 h, radio 4.66 h, effects 5.87 h | not counted | 542 at 16 kHz (M) |
| One film, 290 s | not counted | 337 as it is (M); smaller if made again |
| People, creatures, their movements | not counted | not known; about 600 are left for them |

- As planned it does not fit, by more than 2,000 MiB. As it has to be, it does, if outdoor models are **shared** and rooms are **packed**.
- With the add-ons speech is 71 h, 2,228 MiB at 16 kHz: then some of it has to go down to 11 kHz.
- **The land as the opening has it does not go this far.** Each square of 2,048 units is a file with everything that is seen from it, about 2.5 MB packed: 160 squares
  are 0.4 GB (M), and the 2,364 cells of the main world where people can walk are some 9,000 squares, over 20 GB. The opening can afford it and looks better for it; the
  whole game needs the shared models of `outdoors.md`, way A.
- *Packed*: blocks of 64 KiB with zlib leave 42% at its fastest level and 35% at its usual one (17 rooms spread over
  the sizes). What the console can unpack in the time it has is not known yet; that decides the method.
- Speech is the largest part and nobody can make it smaller but by quality. All sound here has one channel.

## Memory card: 8 MB
The original's saved game is as large as the whole card: 8.05 MB after 61 hours, with 42,784 changed things (D, NVForever's
notes); 1.8 MB for a new game. So we need our own format, which holds only what differs from the disc. What must be kept, and how
many bytes a thing takes, is to be counted before anything is written.

## Rules: what the game does rather than shows
| | Whole game with add-ons | Opening town: first quests and the fight for the town | The same with free play and the main quest's start |
|---|---|---|---|
| Functions that scripts and conditions call | 390 | 108 | 132 |
| Scripts | 11,215 | 274 | 451 |
| Compiled code | 1,304 KiB | 27 KiB | 36 KiB |

The town is small enough to finish and uses a third of all functions, so what is built for it carries over.
Besides: 23,247 lines of dialogue with 59,664 conditions, 436 quests, 4,163 plans for what people do all day, 4,771
navigation meshes (20.8 MB), 314,269 things in their places, of which 15,372 are remembered for ever (base game).

## Interiors, all of them
Measured on 2026-12-23 with the converter of commit `83f5286`, the walk with the movement of `8edbebf`.

| | |
|---|---|
| Interiors | 373; converted 367; 6 did not finish in ten minutes |
| Size of a room | middle 3.8 MiB, largest 16.6 MiB; it has to fit in about 21 MiB with its people |
| Walks of 10 times 3,000 steps in every converted room | nobody fell out of any of them |
| Rooms with places where the floor ends without a wall | 20 of 367; one stops there |
| Rooms whose shapes were bent by more than 32 units to fit | 68: these need another way to save triangles |
| Rooms whose dearest view costs over 24,000 triangles | 75 (over 20,000: 210): 30 pictures a second are not sure there |
| Black rooms | 3 stores of goods nobody enters; two mines are nearly black |

## What of it exists
On 2026-12-23 nothing but drawing did. Since 2026-12-24 there is a first version of all of it, for the opening (`release.md`): quests and scripts, dialogue and speech, menus,
belongings, saving, what people do by themselves, sound and music from the disc, the land around the town.

**How much of the outdoors** (0.1.0, M): 2,499 squares of 512 units in which the game's own people can walk; hills beside them that only the player climbs do not count. That is 1.0 % of the 61 x 61 cells of the world's own map, and 1.9 % of what its authors drew
for people to walk on (NAVM), overlaps counted once and what lies off the map left out. By whole pieces of 2,048 units, 185 of them, it is 1.2 % of the map: a piece counts there although one can stand in a corner of it only.
Whether one can get to a square is not asked. For the next version, with the files of its disc in a folder:

    cargo run --release -p shapesfile --example covered -- <game> <folder> 0.2.0 docs/pictures/covered-0.2.0.svg

![The part of the outdoors that version 0.1.0 has](pictures/covered-0.1.0.svg)

**Things that a task needs** (law 21.20): the whole base game marks 252, of which 43 weigh something, 166 together; here they weigh nothing. The opening has seven. A script can mark a thing or free it again (`SetQuestObject`): that call is not
in the engine, for no script of the opening makes it. With it the mark has to be saved.
