# The opening, playable

Scope (2026-12-23): the whole opening of the game as gameplay, from the doctor's house and the making of
the character to going outside, exploring, fighting and talking; first and third person; pictures and sound small enough for a
PS2 and still good to look at; and a project made of modules that can follow the updates of others.

**What is ours and what is not.** The engine, its menus, its letters and the game on the repository's own disc (*Kilnlight*)
are original. Nothing of the original game is drawn, written or recorded again here. Its opening appears only when the converter reads the
player's own copy on the player's own PC. So every part below is general, and is shown first with content of our own.

## Facts (measured 2026-12-23)
- The five quests of the opening have 302 pieces of script; they call **108 functions** and test 10 kinds of condition.
- NVForever plays the opening without pictures: 166 steps, 92 observations. That is the answer sheet for ours.
- The town outdoors, as one room made for one place, runs in PCSX2 at 30 pictures a second with 7,700 to 13,100 triangles.
- All 12 interiors of the town are converted; nobody falls out of them.

## Parts
| # | Part | Accepted when |
|---|---|---|
| 1 | **Modules** (`modules.md`): one crate reads the game through NVForever; a command follows its updates | only that crate names `third_party`; rooms and people come out byte for byte as before; the newest NVForever is taken over, or refused with the reason and the old one restored |
| 2 | **Drawing**: people with skins, things that move, letters and pictures of menus | laws for them pass on the PC (no triangle lost, chain fits its memory); four people in the doctor's house at 30 pictures a second in PCSX2 |
| 3 | **Speech**: read from the disc while playing | a line plays to its end without a gap while a room is being read; the driver's own position proves it |
| 4 | **Story**: quests, scripts, talk, belongings, in a file of our own | the 166 steps give the same 92 observations as NVForever, on the PC; a small story of our own runs as an ordinary test |
| 5 | **The doctor's house** | a scripted player goes from waking up to the door in PCSX2, with the same state at the end as on the PC |
| 6 | **Outdoors**: the town in pieces, read while walking; doors both ways | a scripted walk around the town: no hole, at most 1 picture in 100 late |
| 7 | **Fight** with the game's own numbers, against its creatures | the hunting lesson can be won by a scripted player in PCSX2 |
| 8 | **Third person** | decided by the trial below; the camera never looks through a wall (law); the figure walks, runs, aims |
| 9 | **Saving** | what is loaded equals what was saved, for random states (law); works on PCSX2's memory card |
| 10 | **Packing**: LZ4 unpacked by the EE, with and without its 128-bit instructions; speech; textures | unpacked bytes equal on random blocks; times of both ways; what each costs on the disc |

1 to 4 first, side by side; 5 joins them. 6 to 10 after that, in the order of what the player misses most.

## How the parts meet
```
ee/main.cpp: STORY.DAT on the disc? --> ee/game.cpp      the console: controller, disc, sound, drawing
                                            |
                                        play/play.*      no console: one step for every picture; joins the rest
       story/*  the rules     play/menu.*  all that lies flat over the picture     play/people.*  who walks where
       core/*   walking, rays, skins, letters                       play/pack.*    who and what comes with a room
```
- A place of the story (`Place`) says which room file it is on the disc. A room comes with its cast (`format/cast.md`).
- **Outdoors is one place** for loading: one cast for the whole land in reach, and `LANDnn.DAT` instead of `ROOMnn.DAT`, an index and the
  pieces. Only the piece changes while one walks. Everything outdoors counts in the coordinates of the game's world.
- `play` is what the tests on the PC run too: a scripted player presses buttons there and in PCSX2, and both must end in the same state.
- Everything that the story wants (`Wanted`) goes to the menus first, then to people, sound and disc.

## First and third person: the trial (written before measuring)
The author's note of 23:20: both in one game of this kind is hard for a PS2. Only one of them is drawn at a time, so third person costs what
it adds: the camera stands further back and sees more, a whole body stands in the middle of the picture, its movements need memory, and
rooms built for eyes inside a head leave no space for a camera behind it.

| Way | |
|---|---|
| A | first person only |
| B | both, everywhere; the camera close behind the shoulder, pulled in where a wall is |
| C | both; where the camera would have to come closer than an arm's length, the view changes to first person by itself |

**Scenes:** the doctor's house (narrow), the saloon with everybody in it, the town from its middle, a fight outdoors with four others. In each the
same walk by a scripted player, once for each way.
**Measured:** triangles and points drawn, bytes of the chain, time of EE and VU1 and late pictures in PCSX2, free memory, share of the pictures
in which the camera had to come closer than 60 units, and whether it ever stood in or behind a wall.
**Rule:** B, if in all four scenes at most 1 picture in 100 is late, 1 MiB of memory stays free, and the camera is squeezed in fewer than 1
picture in 10. C, if only the last fails. Otherwise A, which is also what is built if the trial cannot be finished: rooms, talk and
weapons of the game were made for it. PCSX2's times are no promise for a console; the counts are the same on both.

### What came out (24th, in PCSX2, one run for each way)
60 errands in 7 minutes of play: the opening up to the saloon, then a walk to 6 places in the house, 7 in the saloon, 5 in the town and 5 with
the four around; at each the player turned once around. **The stand-in for the fight:** there is no fight on this branch, so four of the town's people and
animals who walk about were put near the player again whenever they were more than 500 units away. They neither shoot nor are hit. Average / most:

| Scene | Way | Pictures | Triangles | Points sent | Chain, KiB | EE, ms | VU1 and GS, ms | Late | Free, MiB | Had to be nearer than 60, % | Was nearer, % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| the doctor's house | A | 3,842 | 9,094 / 21,084 | 27,282 / 63,252 | 32 / 78 | 5.3 / 11.2 | 0.31 / 0.70 | 0 | 11.0 |  |  |
|  | B | 3,841 | 11,875 / 26,396 | 35,624 / 79,188 | 34 / 75 | 6.1 / 12.1 | 0.41 / 0.88 | 0 | 11.0 | 2.0 | 4.1 |
|  | C | 3,842 | 11,883 / 26,396 | 35,650 / 79,188 | 33 / 75 | 6.1 / 12.1 | 0.41 / 0.88 | 0 | 11.0 | 2.0 | 0.0 |
| the saloon | A | 1,535 | 7,383 / 30,279 | 22,150 / 90,837 | 35 / 76 | 5.3 / 10.4 | 0.26 / 0.99 | 0 | 13.8 |  |  |
|  | B | 1,534 | 10,425 / 34,794 | 31,275 / 104,382 | 38 / 74 | 6.5 / 12.3 | 0.36 / 1.14 | 0 | 13.8 | 5.6 | 7.9 |
|  | C | 1,531 | 10,378 / 35,106 | 31,134 / 105,318 | 38 / 73 | 6.5 / 12.5 | 0.36 / 1.15 | 0 | 13.8 | 5.6 | 0.0 |
| the town | A | 3,246 | 14,775 / 38,077 | 44,324 / 114,231 | 26 / 55 | 5.5 / 9.1 | 0.49 / 1.25 | 0 | 9.6 |  |  |
|  | B | 3,243 | 17,394 / 39,798 | 52,182 / 119,394 | 29 / 56 | 6.7 / 11.0 | 0.59 / 1.31 | 0 | 9.6 | 1.5 | 1.6 |
|  | C | 3,243 | 17,371 / 39,750 | 52,114 / 119,250 | 29 / 56 | 6.7 / 11.0 | 0.59 / 1.31 | 0 | 9.6 | 1.4 | 0.0 |
| four people around the player, outdoors | A | 1,594 | 11,670 / 32,783 | 35,011 / 98,349 | 30 / 65 | 7.0 / 11.9 | 0.40 / 1.08 | 0 | 9.6 |  |  |
|  | B | 1,546 | 13,284 / 28,380 | 39,853 / 85,140 | 30 / 58 | 8.0 / 12.1 | 0.46 / 0.94 | 0 | 9.6 | 1.7 | 2.1 |
|  | C | 1,529 | 13,278 / 28,630 | 39,835 / 85,890 | 31 / 58 | 8.1 / 11.8 | 0.46 / 0.95 | 0 | 9.6 | 1.2 | 0.0 |

EE: moving, story and building the chain, without choosing what is shown (`show_us`). Points are three for each triangle, as only lists of triangles are
sent. "Was nearer" also counts the second in which the camera goes slowly out again. The camera never stood in or behind a wall: 0 of 10,054
pictures of B on the PC had something between head and camera, and law 5.2 holds for random rooms. What the story came to is the same in all three ways, on both
machines (`db54d8e6`; for `tools/opening.errands` `a1ea3e36`). After these runs two
faults of the camera were corrected (`bugs.md`, the last two); the counts of the same walks on the PC did not change by one picture. The code of the
trial is in the commit "The trial of the views".

**Decision: B**, by the rule: no picture late, 9.6 MiB free, and the camera squeezed in 5.6% of the pictures at worst (the saloon). C differs from B only
in that 5.6%, and its view jumps there; it is out. What B costs: 0.8 to 1.2 ms of the EE and 1,600 to 3,000 triangles, 1,200 of them
the body, the rest what the camera sees more of. The game begins in first person; R2 or the options change the view.

**Hands in first person: the first way, not kept.** Since the 28th the game's own arms for first person are shown (`hands.md`). What was tried before: the same body, aiming, turned about its eyes with the look and its head shrunk to the neck, costs a few lines,
but nothing of it is seen: in the game's pose for others to look at, the hands are 53 to 61 degrees below the line of sight (22 units down, 13 to 17
ahead) and the picture ends at 30. Moved up and ahead until they show, the stump of the neck would be before the eyes.

*Not shown by this:* a real fight (shots, blood, weapons in hands), a console's times, and narrower rooms than these.

## The look (24th, 05:20)
The game changes the colours of a finished picture: saturation, a tint, brightness, contrast (NVForever's `world.md`, section 6). Without that our rooms
were blue and the desert was grey. The console has no time to change a finished picture, but the change is linear: a colour becomes *by* times it, less
a little. A picture is texture times light, so *by* is taken apart: textures get its rows made to sum to one, light gets the rest (`gamedata/src/shade.rs`). That is exact where one of
the two is grey, and it costs the console nothing. People, things and the player's body get the colours of the place that they are in; the
player has one body, in those of outdoors.

**Outdoors** ambient light, sun, sky and clouds are those of the weather that the land begins with, at half past three: the story sets its clock to 8 in
the morning, and a quarter of an hour with the doctor is that long. The hour stays; the light is in the corners' colours. The sky is
the game's dome and clouds, painted once on two pictures of 256 x 128 around everything: 84 triangles, 130 KiB.

| | before | now | the game, at noon |
|---|---|---|---|
| saturation of the ground in the town, four directions | 0.17 to 0.29 | 0.50 to 0.61 | 0.53 (NVForever's measurement of a frame) |
| the same of the doctor's house, three pictures | 0.13 to 0.23 | 0.29 to 0.36 | not known |

**Leaves** were nearly black: the smaller versions of a picture in the game's files have the black under clear texels mixed in (a bush of 59 was 37). We make
them smaller ourselves now, clear texels without a say in the colour, and so that as much of the leaf is there as before.

| Still to do | Accepted when |
|---|---|
| things far away with fewer triangles | no picture of the three lists of errands, from the eyes and from behind, has more than 27,000 |
| a sign without its pole, dashed cables | the cause is known for each, and gone or said here why not |

**Which pictures stay sharp** (24th, 06:20). The 1,536 KiB for a piece's textures used to be shared by halving the largest one again and again. Now each piece is drawn from
49 places of its square, all around, and what is halved first is what loses the least by it: how many pixels show a texture, how finely, and how much of it is fine detail. The town is
less unlike the game by 0.395 -> 0.365 dot by dot and 0.225 -> 0.213 in the large (`outdoors against`, without the sky), for nothing on the console.

**Which triangles are worth it** (24th, 06:30, written before the change). Of the triangles in a piece of the town 24 to 29% are never seen from any of 400 places all over its
square, and two thirds of them fill 1% of what is seen: undersides, back sides, the insides of houses, things behind houses. Until now the same error in pixels was allowed for all of them, and what
did not fit was given up by a list of 13 rules. Plan: a square is looked at from all over it, with everything that hides something; how many pixels each part fills says how much it matters; with one
price for a triangle, in pixels, every part is shown in the way for which *what is wrong + what it costs* is the least, and the price is the lowest one with which the heaviest look fits. The 13 rules go.

Accepted when, against the disc before: the town is at least a tenth less unlike the game in the large, at the 8 places used so far and at 8 others that were not used to choose anything; exchanges of
pieces stay below 3% of dots at 95% of the walks (`outdoors fades`); the heaviest look of every square stays within 20,000 triangles; as many trips over the land arrive as before; and in the 64
pictures nothing is missing that one would look for (poles, signs, roofs).

**Result: not kept** (06:40). Unlike the game in the large: 0.2087 before and 0.2042 after at the 8 places used so far, 0.1943 and 0.1856 at the 8 others: 2 and 4% instead of 10. Seven settings of it came to
0.204 to 0.224 and 0.179 to 0.200. And barrels, motorcycles, the beams of poles and a far house were gone from the pictures: what is seen well from a few places only is worth little on the average of a
square. The 13 rules stay. (The disc before had 0.2274 at the first 8 places; the pictures halved by what is seen had already brought that down.)

**Who sees which triangles** (24th, 06:50, written before the change). From a place of 256 units in the town 5,400 to 7,000 triangles are seen in the heaviest look, and 18,000 are sent. Rooms have a table of
the batches that can be seen from each place; the pieces of the land have none. With their batches as they are it would save 16% in the heaviest look and 20% on average, because the triangles of one batch are
neighbours that different places see. Plan: a batch is cut by what it costs, *(triangles + 5) times the places that see it, each times the chance to be in the look*; the table has 10 x 10 places, one row
beyond each border; what no place sees is left out of the file. The engine reads such tables already; it only has to ask for the place of the camera, not of the feet.

Predicted: with the same triangles the heaviest look sends 0.55 of today's, the average look 0.5. Accepted when: the heaviest sends at most 0.65; at places chosen by chance, at the height of the eyes and of
the camera behind, at most 0.05% of the dots on average and 1% in the worst look show something else than without the table; the lists of errands come to the same ends in PCSX2, no picture more is late.
Then the pieces get finer until the heaviest look is where it was or a piece has 6.3 MB, and the town has to be a tenth less unlike the game in the large, at both sets of places; if it is not, the detail stays
and the console has less to do.

**Result: kept** (07:10; `room/src/cut.rs`, `outdoors/src/sight.rs`). The 14 pieces of the town:

| | Before | With tables |
|---|---|---|
| unlike the game in the large, 8 places used so far | 0.2087 | **0.1490** |
| the same at 8 other places | 0.1943 | **0.1371** |
| unlike it dot by dot, at both | 0.366, 0.367 | 0.319, 0.323 |
| triangles in a piece | 24,000 to 27,000 | 26,000 to 34,000 |
| triangles sent in the heaviest look | up to 19,000 | 10,700 to 14,800 |
| batches in a piece | up to 1,280 | up to 3,430 |

Not half as many triangles are sent as without the table, as predicted, but 0.66 in the heaviest look and 0.63 on average: 0.55 and 0.50 were too bold. What stops the detail now is the memory of a piece, not the
triangles. At 14,000 places chosen by chance 0.002% of the dots on average show something else than without the table (allowed: 0.05), more than 1% of a look at 2 of them, 1.5% at the worst (allowed: 1 at none, so
this is **not quite met**: small far things that come into sight over a ridge). `outdoors sights <file>` measures that again. The first try looked from the height of the eyes only, and the camera behind saw holes over
fences and roofs; that was found by asking at places chosen by chance, not by looking at pictures.

**What would make the town more like the game** (24th, 11:15). `outdoors against` took one nearest texel a dot for both pictures, which counts a sharp picture as wrong. Now the game's is taken at its best
(16 samples a dot) and ours as the GS takes texels. Then the 14 pieces of the town were made again with one thing changed each; dot by dot, in the large, at the 8 places used so far:

| | Dot by dot | In the large |
|---|---|---|
| as it is | 0.243 | 0.133 |
| textures with smaller versions for what is far, a third more memory for them | 0.236 | 0.133 |
| twice the memory for textures, taken from the triangles | 0.265 | 0.164 |
| 1.6 times the memory for triangles, no more of them sent (at the 8 other places 0.249 -> 0.224, 0.125 -> 0.098) | **0.214** | **0.100** |

So triangles are what is missing, not textures: smaller versions are left out. Memory for them can only come from smaller triangles.

**Packed corners** (24th, 11:15, written before the change). A corner takes 24 bytes in a file and in the packet that VU1 gets. It becomes 14: three whole numbers of 16 bits for the place, two for the
picture, four bytes of colour; each batch says where its numbers begin and how large a step is. A batch lies in the file as the packet it will be, so rooms do not keep their corners twice. VU1 turns
the numbers into floats: 6 more instructions for a triangle, 34 cycles instead of 28.

Predicted: a piece holds 1.5 times the triangles, a room takes 0.6 of its memory; a look of 27,000 triangles costs VU1 0.6 ms more and the bus a third less. Accepted when: the town is at most 0.220 dot by dot
and 0.105 in the large unlike the game (0.230 and 0.103 at the other places); no gap opens between batches (the painter finds no dot of the background where the unpacked file has none, in 100 rooms by
chance and in the 12 places of the disc); no more than 1,100 batches in the heaviest look; pieces come from the disc at most a tenth later; every list of errands comes to the same digest on the PC and in PCSX2,
no picture late.

Result (24th, 13:45): a triangle outdoors takes 55 bytes in its file instead of 83, or 77 without the corners that nothing used; a solid 24 instead of 48. In 100 rooms by chance the memory is 0.41 of what it was
(reckoned from the files, the packets that were kept beside them included), solids still at 48 there. The 14 pieces around the town, all against the same state of `look`:

| | Before | Packed | Packed, better first guesses |
|---|---|---|---|
| Unlike the game, first places: dot by dot, in the large, colours | 0.245, 0.132, 6.8 | 0.223, 0.107, 6.4 | **0.211, 0.094, 6.1** |
| The other places | 0.250, 0.124, 6.8 | 0.231, 0.104, 6.4 | **0.222, 0.095, 6.3** |
| Triangles in a piece, mean | 27,400 | 38,700 | 43,400 |
| Largest piece, MiB | 5.1 | 5.1 | 5.5, reckoned |
| Triangles and batches in the heaviest look | 13,348 and 836 | 18,278 and 1,074 | 18,021 and 1,054 |

The guesses: how many triangles stay after what cannot be seen is cut, and how large the solids are, were guessed so high that most pieces counted as full after the first round, a megabyte below their 6.3 MB.
The last column was made with files of the old layout by a mistake in building the tool: the detail is what the rule chose, the rounding is not in it. The final commit has made the town since: the row of 18:45 below.

Met: the likeness (with the note above), the batches. In PCSX2 (first column against second) a walk on the packed land had no picture late, reading a piece took 1.74 s instead of 1.61 (8% more), checking and
making it ready 5.7 ms instead of 6.5, and 17,955 KiB stayed free instead of 17,721. **Not met as written:** the gaps. In 1,600 looks into 100 rooms 1,758 dots of 367 million became background and 1,502 stopped being
it. Background dots with picture all around them are 1,150 instead of 1,113; moving the eye by 0.02 gives 1,108 to 1,157. So it is no more than the rooms' own seams, but it is not none: where parts of the game only touch,
no corner is shared, and one room (001551BE) got worse, 71 to 108. With one step for all batches of a room there would be 1,037; not done. **Not tried:** the 12 places of the disc, the opening's lists of errands.

## The rest of a fight, and what the character's numbers do (24th, 13:35)

What a player of the opening still misses in it, by the table that the roadmap had on 24 December 2026. Rules come from NVForever's notes and are compared with its code; settings come from the player's copy.

| Part | Accepted when |
|---|---|
| Sneaking (L3) | how well somebody is noticed is within 0.01 of NVForever's value in 10,000 cases; an enemy is reached from behind and struck from hiding, upright they notice; at most 0.3 ms a step and 16 KiB beside clips |
| Blocking (L1 with hands or what strikes) | what a blow loses equals NVForever's in 10,000 cases; the same fight costs less health with the guard up |
| Throwing, blasts, mines | nothing that flies passes a wall in 10,000 throws; a wall between saves; damage equals NVForever's; at most 300 triangles and 20 KiB |
| What the numbers do | a table of all that can be chosen in the opening; nothing is promised that changes nothing; a perk every second level |
| Reputation | equal to NVForever's in 10,000 sequences of deeds |
| All | every list of `tools/*.errands` still goes to its end, with the same digest on the PC and in PCSX2 |

Not in it: damage to limbs, wear of weapons, companions, day and night.

## Decisions
- **Scripts are compiled on the PC** into a small language of our own. The engine knows no format of the game, a function that we
  lack is named in the report of the conversion instead of failing in play, and the same file runs in the tests.
- **Outdoors in pieces of half a cell**, each a room with detail falling with distance, two in memory, the next one read ahead.
  Simpler than design A of `outdoors.md`: no new drawing code. The disc cannot hold the whole map that way unpacked;
  packed it may (part 10 decides).
  The rule first written here was "dropped for design A if changing pieces is seen". It was seen, and the rule is **changed**, not met: the
  pieces stay for the opening, and an exchange has to pass a limit instead. Said before measuring: at most 3% of the dots change plainly beyond
  what a step changes, at 95% of the borders in the town. With the last picture laid over the new ones it is 2.7% (`outdoors.md`). In a row of
  pictures an exchange can still be found by who looks for it: something large and near leaves a shadow for a few pictures.
- **Speech has the disc first**, rooms are read in short pieces between.
- **The menus are our own**, in the look of Kilnlight. Names and descriptions come from the player's copy.

## Not in this round
The film before the opening, trading, crafting, locks, companions, the radio, the day passing outdoors.

## Progress
| Time | What |
|---|---|
| 23rd, 22:10 | asked for; plan written after a look at the scripts and at the outdoor scene in PCSX2 |
| 22:55 | all converted interiors walked through: nobody falls out of any (367 rooms) |
| 23:07 | part 4: the rules of play run on the PC with a small story of our own; 1.35 million damaged files played, no reading outside; scripts that call each other in circles are cut off |
| 23:15 | part 3 (speech) in `format/speech.md`, `invariants.md` 8 and `tools/speech_check.py`: lines are heard whole in PCSX2 while rooms of 6 to 14 MiB are read |
| 23:30 | speech and drawing merged; 202 tests pass on the merged tree, the engine builds for the PS2 |
| 23:39 | part 4: the opening converted from the player's copy in 2 s (380 KiB) and played on our engine by the 166 steps: 92 of 92 observations as in NVForever, no fault; stages, lines, answers, messages, gifts in the same order. Different: six creatures killed while switched off die without a word in ours. Not compared with the original game itself |
| 23:50 | part 1: `modules` merged, NVForever moved from `80e5141` to `5b7358c` by the new command; all tests pass, the 92 observations stay the same. Without the game on the machine a change of meaning would pass unseen |
| 24th, 00:00 | frame of the joining part (`runtime/play`), `format/cast.md`; next: menus, the disc of the opening and the outdoor pieces side by side |
| 00:26 | part 5: the parts joined (`runtime/play/play.h`). A player of code (`bot.h`) uses only sticks and buttons and goes through a small game of our own, *Kilnlight* (`crates/kilnlight`): the hall and the yard, Ansa and her cat, a gate, coal, the cold kiln. 13 errands in 21 s, on the PC and in PCSX2 (`tools/playthrough.py`); what the story came to is the same on both, digest `b98dd5f8`. No fault, no list full. 24 players who press anything for 4,000 pictures each leave no room and break no law. 210 tests pass |
| 00:40 | menus merged (laws 9.1 to 9.5), people and the player sit and lie where the game puts them. The same player of code goes through the doctor's house with the player's own files on the PC: name, looks, attributes, couch, skills, traits, goodbye, 11 errands (`tools/opening.errands`) in 168 s of play, every stage from 90 of the first quest to 200 of the second in order, no fault. Then out of the door and through the town, until a fence: outdoors nobody knows a way yet |
| 00:43 | **part 5 accepted**: the same 11 errands in PCSX2 with the same digest as on the PC, `8477387b`; 29.96 pictures a second, no list full, 12.1 MiB of memory free. Nobody has listened to the sound yet |
| 01:05 | the waking scene is seen from the player's eyes: lying, sitting up, standing up, as the packages that the scripts give the player have it (`story::Sight`, story file version 3). Times as in the game's own clips: up at 56.9 s, on one's feet and free at 68.0 s. Kilnlight's player nods off over the wheel for the test. Same digest on both, 29.97 pictures a second |
| 02:20 | part 6: the pieces joined into the game. A player of code goes from the bed through the doctor's house, out, through the town into the saloon and on to the range: 26 errands (`tools/walk.errands`), digest `5d3ac2f2` on the PC and in PCSX2; outdoors 0 of 2,992 pictures late, 3 exchanges, nobody fell, no step taken back, 52 lines whole, 7,985 KiB of memory free. The doctor's house alone still ends in `8477387b` on both. Run faster than life; the rate, 29.97, is counted in the console's own fields. The walk goes straight from thing to thing: nobody outdoors knows a way yet |
| 01:30 | people and the player of code go by the game's own walking maps (`format/ways.md`), outdoors too, and open doors within a room. Of all trips from where people stand and doors arrive to every goal, seat and door: indoors 493 of 528 (before: 388), over the land 1,564 of 1,564 (912). The errands go on out of the house, over the land and into the saloon: 13 in 202 s of play. A short list of the same is played in PCSX2 with the PC's digest |
| 01:40 | heads near by. What lies within a unit of the skin (all brows, 97 to 100% of short beards, 75 to 100% of short hair) is painted on the head's picture together with the light and the small slopes; skin, eyes, hair and the rest give up triangles each by themselves; both halves of a face lose the same ones; eyes and mouth count for more, in triangles and in texels. Measured on six people of the town as 1 - SSIM of the brightness, against the same tool with its limits lifted, mean of three views at 24 units (0 is the same): before 0.51 with 1,200 triangles and 0.43 with 1,800; now 0.48 with 700, 0.41 with 1,200, 0.36 with 1,800. Places with up to five people take 1,800, and a sheet of 256 x 256 where 250 KiB stay for things |
| 02:01 | **out of the door, through the town, into the saloon**: 13 errands in PCSX2 and on the PC with the same digest `e321658a` (it no longer counts where people walk by themselves); 29.93 pictures a second outside of the two loads, 0 lost, 0 faults. The loads take 6.0 and 4.3 s. A step as long as a load, suspected from reading the code, does not exist: 5 fields at most |
| 02:25 | part 7, the fight, on its branch: numbers in the story file (version 4), rules equal to `fnv-combat` in 10,000 cases, the player's weapon, who fights whom, hits and death to be seen, the player's own death. The hunting lesson is won by the player of code (`tools/hunt.errands`, 46 errands, seven of them set the player down somewhere) on the PC and in PCSX2 with the same digest, `4ac12fa2`; 29.97 pictures a second in the lesson; longest step of the fight's code there 4.1 ms. Kilnlight's yard has three rats: 20 errands, `970f05fd` on both |
| 02:27 | part 10: files are packed with LZ4 and unpacked while they come from the disc (`packing.md`): a room is 43% of its size, the opening's disc 82 MB instead of 117, the two loads on the way to the saloon take 3.2 and 2.2 s instead of 6.0 and 4.3. The 128-bit instructions gain nothing here and stay out; the 64-bit ones do. Same digest as before. The outdoor pieces are still to be packed |
| 02:40 | part 8, the trial above: both views, everywhere (B). The camera behind goes through nothing solid (laws 5.1 to 5.3); the player has a body of their own, in 8 looks of about 180 KB, with the last of the 12 actors kept for it; R2 or the options change the view, and doors do not. The 13 errands in PCSX2 seen from behind: the PC's digest `a1ea3e36`, no picture late, 29.99 a second; with the 10.8 s in which two rooms are read, 28.44. 271 tests pass |
| 03:04 | parts 7 and 8 joined. A shot begins at the head in both views and goes to what lies under the cross (law 11.10, 11,205 walls and 129 rats); seen from behind the body holds the weapon and falls. The hunting lesson in PCSX2, each with the PC's digest: from the eyes `bfe35589`, 29.94 pictures a second, 13.3 ms at most; from behind `ce287f05`, 29.96, 19.0 ms at most, none late. The two differ in one deer or neighbour that a stray shot killed. Four of the seven times that the player was set down are walks now. Up to 54,449 triangles in a picture: twice the limit, to be brought down by the land in pieces. Seen in the pictures: near the first well the body stands in the drawn ground to the hips |
| 05:43 | the fight, second round. The hunting lesson on foot, nobody is set down any more: 46 of 46 on the PC at 25, 28, 29.97, 30 and 50 pictures a second and in PCSX2, from the eyes and from behind, with the PC's digest (`bfe35589`; from behind also `ce287f05`: whether 0010B3DE survives a fight among others is chance). A weapon's worst step 0.9 ms from the eyes instead of 4.0, from behind 1.3 to 1.6. Weapons keep their rounds, closed doors stop looks and animals, the dead lie on their slope, hints about what is not there stay away (laws 11.11 to 11.14). People, weapons and sparks of a fight are at most 5,110 triangles from the eyes and 6,307 from behind, in Kilnlight's yard 1,150 and 2,106. 293 tests pass |
| 04:50 | the land in pieces joined with the fight, both views and packed files. All three lists of errands in PCSX2 with the PC's digests: opening `dcde1671`, walk `2f67deaf`, hunt `bfe35589`, the opening and the hunt from behind the same as from the eyes; no picture late, nobody falls, no piece late. Pieces are packed: 314 MiB, drawn 2.0 s after they are asked for, before 2.7 to 3.0 (`packing.md`). People stand on the drawn ground (law 10.8); 26,323 triangles at most in the hunt, 28,301 from behind |
| 04:36 | **part 9 accepted**: saving on both memory cards with the buttons (`saving.md`, laws 12.1 to 12.11). The opening was played once for each of the 2,719 pictures at which one can save, with one save there: all come to the end. In PCSX2 it is saved twice after the fourth errand, the console started anew, loaded and played to the end: the PC's digest `dcde1671`; the small game the same, and on cards that are missing, unformatted, full to the last KiB or in the second slot. A save has 1 to 3 KB, no picture is late |
| 06:50 | light with a direction on people (law 1.10), on branch `light`. A file of a person says where each point faces; the EE finds how bright each is, 0.09 ms for 1,200 triangles, counted; VU1 has a third loop, 3 cycles a triangle more. Rooms bring a table of their light at places 80 units apart, made by the same sum as their walls; the land has that of its day. For people a third of the strong light comes from all sides and all is up to 1.35 times: without that dark clothes were darker than before. The clothes of the doctor stand out from what is behind them in the pictures looked at. **Sleeves:** skin under cloth is 1,555 of 60,325 triangles of skin in the 38 people of the opening, 22 of whom show skin besides the face; it was where straps and gloves lie close on an arm that skin came through, and there it is gone. In PCSX2 the three lists give the PC's digests `dcde1671`, `bfe35589`, `2f67deaf`, no picture late. A person takes 2.1 KB more on average, the player at most 5.3 |
| 07:10 | the look of the outdoors, second round: the game's own colours and sky, sharp pictures where they are seen, tables of what is visible from where (above). At 8 places that nothing was chosen by, the town is unlike the game in the large by 0.137, before 0.194. Dot by dot it is 0.32, before 0.37: near by one still sees that it is made of few triangles |
| 08:55 | everything so far on one disc, played in PCSX2, each list with the PC's digest: opening `d87ccea5`, walk from behind `db0d048f`, the second lesson `86ee24c7` (69 errands), the hunt from behind `c99c62ff`; 29.97 pictures a second, none late, outdoors at most 19,789 triangles and 12.0 ms of work. The opening and a moment outdoors saved, the console started anew, loaded, played to the end |
| 09:15 | **the fight for the town** (`tools/town.errands`, 96 errands): the second lesson, the doctor's treatment, talking the town into helping, and six attackers with their neighbours in the street, 22 minutes of play. To the end on the PC at 25, 27, 28, 28.5, 30 and 50 pictures a second and from behind. It showed four faults that no shorter list had shown (`bugs.md`): a door that lets one in and not out, a quest without its stages, somebody sent to talk who follows for good, and a player who can be frozen for good. All corrected, each with a test or a law (13.5 to 13.7) |
| 09:30 | sound joined: doors, steps, weapons, creatures and menus are heard, from the player's copy (`sound.md`, laws 14.1 to 14.6). 272 sounds in 613 recordings; in the hunt 0 of them without a voice, speech 9 dB above the rest in 149 of 154 seconds; 370 KiB of main memory outdoors. Nobody has listened yet |
| 10:05 | taking and trading joined (`belongings.md`, laws 15.1 to 15.3 and 16.1 to 16.6): 650 of the 660 things that lie about can be taken, before 152; two people sell, from chests that are filled again twice a week, at NVForever's prices. Walk 26, take 36 and trade 22 errands in PCSX2 on that branch, none late. Sound and trading met for the first time here: a trade made no noise, which the test of the sounds noticed. The land is 2.2 MiB from full |
| 10:50 | life in people (`invariants.md` 14, `format/acts.md`), on branch `life`: mouths follow the sound, eyes close, heads turn to whom they talk with or who comes near, hands make the game's movements. All 61 bodies with a face (29 people) open the mouth by 1.7 to 2.0 units and shut the eyes; the 13 without are animals and robots. Opening and hunting lesson in PCSX2 with the PC's digests as before (`d87ccea5`, `c99c62ff`), 29.97 pictures a second, none late. In PCSX2, which has no cache misses: who talks 0.10 ms, at most 0.13; others 0.02, at most 0.06. The acts take 234.5 KB that stay in memory |
| 11:05 | a picture is made while the last one is drawn, as soon as both together would take more than 0.9 of a picture's time (laws 17.1 to 17.4, `runtime/core/turns.h`): the EE may then take up to 31 ms instead of what drawing leaves of 33. In PCSX2, which draws too fast to need it, it was forced: the walk with 6,338 of 6,390 pictures made so has the PC's digest, none late, none changed before it was drawn; with one set of packets for two pictures, on purpose, 990 of 1,534 were. What one presses is seen a picture later while it goes ahead. The count of the console's memory was compared with what is free: it is right, and its limit was 1.7 MiB too low |
| 11:45 | what lies on a surface stays before it (law 1.11): panes of the doctor's house and wheels of windmills are there again. 34 things of the town became part of what they lie on; the likeness of the town stays as it was |
| 12:00 | life in people, notes, terminals and locks (laws 19 and 20 in `invariants.md`) joined; 15 notes in the book, both terminals, locks with a key or a pin. Digests change with it; see the next disc |
| 12:15 | music joined (laws 14.12 to 14.17): 59 clips for 19 spots, 75.6 MiB on the disc, read behind speech and the land; in the walk and the hunt no line held up and no picture late |
| 12:20 | light of a surface's own: lamps and beams that shine only at night are dark at the hour of the land, dust and flashes that only an animation shows are gone, and panes, bulbs, signs and screens shine. Nothing more to draw. 501 tests |
| 12:45 | the player jumps with TRIANGLE, as high as in the game (law 3.6), and comes out of hollows that kept people for ever before. `tools/pad_check.py` presses real keys: sticks, jump, book and pause do what they should |
| 13:08 | the next disc, 597 MB, with all that was joined since 11:45. All eight lists go to the end on the PC: opening `4d0b33ad`, walk `b3a2579f`, locks `edd9ac5a`, hunt `8a24bdd0`, take `417679ef`, trade `6ddd3315`, lesson `9d12be35`, town `4ae9090e`. Unlike the game by 0.232 dot by dot and 0.112 in the large (0.235 and 0.120 before) |
| 13:25 | the GS dithers (law 1.13): the light from the doctor's window no longer falls apart into pink and green. The same digests with the new engine. 508 tests |
| 14:05 | the newest disc in PCSX2: opening, walk, locks, hunt, take and trade with the PC's digests; the second lesson and the town with other ones, which the PC comes to as well in 1 of 30 runs (`tools/chance.py`): a creature strolled another way. All errands done, no picture late, no line lost. Saves of the opening and outdoors are read back, sounds are heard |
| 14:40 | sneaking, on branch `fight` (laws 3.7, 11.15 to 11.17). The value of being noticed is NVForever's within 0.00011 in 10,000 cases. In Kilnlight a rat with its back turned is struck from hiding, upright it turns at 600 units: `1add194e` on the PC and in PCSX2. `tools/sneak.errands` (44 errands, `59ee8d82`): one shot at the animals after the second well hits from hiding; played from behind, the first shot misses and none does. By day whoever looks one's way sees a crouching beginner from 1,500 units, so only backs can be crept up on. Digests of the other lists stay, but for the lessons and the town from behind (`dcb4b20e`, `7cac6e45`): there one wild creature by the way, 0017390A, lives. That is chance, not sneaking: the disc before comes to both, too, in 1 or 2 of 30 runs. **The body from behind:** two clips of the player's own game, 15.4 KiB in the one body that can crouch. Bending the walk by our own code costs no bytes, but legs of few triangles fold badly at the knee, and the file would need names for six more bones. Engine 12.4 KiB larger. Time: in Kilnlight in PCSX2 a look at somebody takes at most 0.04 ms and 0.14 with its rays; in the town at most three fall into one step (counted on the PC). In one of three runs a single look took 3.2 ms, not explained. Not measured in the town itself, and `tools/sneak.errands` was not played in PCSX2 |
| 15:05 | a pause. The town from behind in PCSX2: 96 of 96, none late, `a6d3f3de`, the PC's most frequent end. Three parts lie on their branches, tested by their makers only and not joined: packed corners (`packed`), what the character's numbers do (`trade`), sneaking (`fight`). Found on the way, and wrong on the disc of 14:03: no trait does anything, the usual healing item heals 132 instead of 30, agility changes nothing |
| 18:45 | the three parts joined on branch `joined` (story file 10, save 5; 527 tests) and everything converted anew: 114 minutes with four threads, 634 MB. All eight lists and `sneak.errands` go to the end on the PC from the eyes and from behind: opening `1751bc38`, hunt `47a2d16a`, walk `b88ba56e`, take `db219a24`, trade `07e595a2`, locks `56df8399`, sneak `6352899c`, lesson `df7de8fb`, town `f41bebac`, from behind `a0d86aef`. In 30 runs each both ends of the town come up, and a hit from hiding falls in 7 runs of sneaking from the eyes and 11 from behind: whether there is one is chance, not the view. In the town's last fight the player of code dies 27 times in 30 runs (19 from behind), before 3 (5). Unlike the game, the same tool and places: 0.200 dot by dot and 0.077 in the large, before 0.232 and 0.112; at the other places 0.219 and 0.091, before 0.241 and 0.113. Two pieces with their packets leave 4,426 KiB of the console's memory, before 750. Both proofs pass |
| 20:07 | **the joined parts handed over** as `build/opening.iso`, the disc of 14:03 kept beside it. `check.py full`: everything held (528 tests, 308 under sanitizers, 2,315 s with 4 threads). All nine lists on the PC, from the eyes and from behind. In PCSX2: opening `1751bc38` and lesson `df7de8fb` as on the PC; the town 96 of 96, `a0d86aef`, which 8 of 30 runs on the PC come to as well; 29.97 pictures a second, none late; saves, and 178 voices in the SPU2 where they belong. The lists for sneaking and hunting were played there with the disc of 18:16, whose files are the same. Not in it: the ten faults of 19:10 (`bugs.md`), which are being corrected |
| 21:20 | blocking and throwing, on branch `fight` with `joined` merged into it (laws 11.21 to 11.32; story file 11, save 6): a guard with L1, grenades, mines and what sticks, blasts that walls and doors shield from, others who guard themselves and throw what is in their hand. All lists to the end on the PC with the digests of `joined`, but for the town from the eyes, which comes to its other known end (`2a46e8c2`); new is `tools/blast.errands`, `bfa93efa` and from behind `9817348c`. The player dies 20 times in 30 runs of the town, 19 before. 20.3 KiB more program and memory for both. Not tried on PCSX2 yet, and what bursts is silent until the sounds are converted anew |
