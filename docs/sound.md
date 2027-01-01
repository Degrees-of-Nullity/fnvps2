# Sound

What is heard besides speech, where it comes from, and what it costs. The file is described in `format/sounds.md`, speech
in `format/speech.md`. Kilnlight and the tests keep the 14 sounds that `roomtool` makes; everything here is about a disc of the
game's opening, whose recordings are read from the player's copy when the disc is made.

## Plan

**Counted first.** The forms of the opening's disc name 261 sounds (not music, room tones or placed loops) in 631 files, 653
seconds. The effects' part of the SPU2, 1.5 MiB, holds 125 seconds at 22,050 samples a second. Two recordings of each, none
longer than 3 seconds, would be 366 seconds. So not everything fits, and most is needed in one place only.

**One file, `SOUNDS.DAT` version 2** (the disc has no space for the name of another):

| Part | Read | Where it stays |
|---|---|---|
| How each sound is to be heard: loudness, distances, curve, pitch | at the start | main memory, 16 bytes each, about 4 KiB |
| Which form makes which sound when: opened, taken, shot, stepped on ... | at the start | main memory, 12 bytes each, about 20 KiB |
| Bank 0, heard everywhere: menus, items, weapons, what shots hit, steps, doors that lead away, scripts | at the start | SPU2, at most 900 KiB |
| One bank for each room and the land: creatures, containers, doors and switches that are there | with the room | SPU2, what is left: 636 KiB, of which loops get at most 200 |
| What the floors and walls of a place are made of | with the room | main memory, 1 to 5 KiB indoors, 302 for the land |
| What is heard by itself in a place, and where | with the room | main memory, 20 bytes each, 16 KiB for the land |
| Music (step 3): which, and where | at the start | main memory, 1.7 KiB |
| Music itself, at the end of the file | while it plays | SPU2, 64 KiB behind speech; main memory, 136 KiB (`MUSIC_SLOTS = 4`) |

The music's ring and that of speech end below 0x1a0000. The story file and the room files do not change.

**What decides when something does not fit.** Silence at the ends is cut, long tails fade out. Dull recordings get a lower rate.
Every sound gets one recording before any gets a second.

**What will be measured**

- For each kind, how many forms name a sound and how many are heard, and why not the others.
- SPU2 and main memory of every bank.
- In PCSX2 with `tools/walk.errands` and `tools/hunt.errands`: every line whole, no picture late, the reading times of the
  land's pieces, the same digests as on the PC, and the time a room takes to load.
- From the orders to the SPU2, played on the PC with the disc's own banks: how loud speech, effects, loops and music are, and
  that nothing is clipped.

## Step 1: the game's own effects

Counted on the disc of 2026-12-24 with the second lesson, what can be made, and the fight for the town (branch `look` at 2f720d0).

Made by `converter/crates/bank`; `gamedata/src/sound.rs` reads the records. What happens in play is told by `runtime/play/noises.cpp` and by
those who do it (`happens`), which form makes which sound stands in the file, and `runtime/core/bank.cpp` brings the two together.

**What fits.** 272 sounds in 613 recordings are named by 483 forms. Every sound has at least one recording on the disc; none is left out for its size.

| Bank | Sounds | Recordings | Seconds | KiB | At 8,000 / 11,025 / 16,000 / 22,050 a second |
|---|---|---|---|---|---|
| everywhere | 176 | 232 | 140 | 900 | 46 / 73 / 95 / 1 |
| eleven rooms, each | 2 to 16 | 2 to 34 | 1 to 19 | 16 to 234 | nearly all at 22,050 |
| the land | 85 | 101 | 69 | 436 | 51 / 6 / 34 / 0 |

That was before step 2, which counted what loops need and gave the rest back; its own table is below.

Beside them 23 KiB of tables stay in main memory, and for the land 302 KiB that say what the ground and the walls are made of: the
largest single cost.

**What is heard, kind by kind.** Forms of the disc; how many of them name a sound in the game's data; for how many it is on the disc.

| Kind | Forms | Name a sound | Heard | Why not |
|---|---|---|---|---|
| asked for by a script | 3 | 3 | 3 | |
| taken, and the same dropped | 358 | 358 | 358 | |
| eaten, taken in | 102 | 102 | 102 | |
| containers opened, and the same closed | 66 | 34 | 34 | |
| other things used | 88 | 19 | 19 | |
| doors opened | 16 | 16 | 15 | 00154774 stands nowhere on the disc |
| doors closed | 16 | 14 | 13 | the same |
| weapons that shoot: fired, by others, empty, loaded | 14 | 10 | 10 | |
| blows | 9 | 6 | 6 | |
| weapons drawn, and the same put away | 23 | 22 | 22 | |
| what weapons hit | 23 | 17 | 17 | |
| creatures: steps | 13 | 10 | 10 | |
| creatures: by themselves / notice | 13 | 5 / 2 | 5 / 2 | |
| creatures: attack | 13 | 10 | 10 | |
| creatures: hurt / die | 13 | 8 / 8 | 8 / 8 | |
| creatures: what they hit | 13 | 8 | 8 | |
| menus | 8 | 8 | 8 | |
| steps of people, by surface | 15 | 15 | 14 | the folder of 000AA1C4 has no recording |

Not converted: what is heard when a person is hurt or dies (their lines are the story's), falls from a height, casings, and one recording
for the shots of others, which would cost as much again: they are heard with those of the one who fires, at the distances of their own.

**Measured on the PC** (`playcheck hear <folder> [errands] [out.wav]`): the engine's own mixer decides, a model of the SPU2 plays the disc's banks, and speech is
mixed in as the console does.

| | Walk | Hunt | Town, to the end of the fight |
|---|---|---|---|
| Digest | `cd16e7f2` | `1688e109` | `d4f8d091` |
| Voices at once, of 16 | 4 | 12 | 12 |
| Sounds without a voice | 0 | 0 | 0 |
| Highest sample, of full scale | 0.57 | 0.68 | 0.81 |
| Samples clipped | 0 | 0 | 0 |
| Speech while somebody talks | -24 dB | -24 dB | -24 dB |
| Everything else in the same seconds, in the middle / loudest tenth | silent / -50 dB | silent / -47 dB | silent / -48 dB |
| Seconds with speech in which it is 9 dB above everything else | 115 of 116 | 149 of 154 | 230 of 236 |

Steps lie near -48 dB, menus between -40 and -48, a shot of one's own near -22.
In the seconds with less than 9 dB a line is
faint (-41 dB) while somebody walks, or guns are fired while somebody talks.

The sounds do not change what happens: before `look` was joined the digests were those of the engine without them, `2f67deaf` and `bfe35589`; after it the
second lesson came to the `86ee24c7` of `town.md`; with the later commits of `look` it is `f7f7afbc`.

**Measured in PCSX2** (`tools/playthrough.py`; "without" is the same disc whose engine finds no `SOUNDS.DAT`, so it says no line either):

| | Walk | Walk, without | Hunt | Hunt, without |
|---|---|---|---|---|
| The PC's digest | yes | yes | yes | yes |
| Lines spoken; held, lost or failed | 52; 0 | - | 84; 0 | - |
| Pictures late | 0 | 0 | 0 | 0 |
| A piece of the land after it was asked for, s, on average / at most | 2.96 / 3.05 | 2.96 / 3.05 | 3.04 / 5.39 | 2.94 / 3.45 |
| Loads, s | 6.2, 2.9, 6.1 | 5.6, 2.7, 5.5 | | |

The effects read nothing from the disc while one walks: outdoors all of them come with the land, once. The one slow piece of the hunt (4.4 s for its read, the same in
every run) is read while somebody speaks. Runs without sounds have no speech, so they do not tell the two apart.

**Main memory outdoors:** 304 KiB less are free than without sounds (the map and the list of recordings); with tables, buffers and code about 370 KiB. While the bank is read
64 KiB more are borrowed.

**In the SPU2** (`tools/sound_check.py`, the hunt, a look every few seconds): in 127 looks the
recordings of the disc's file lay there byte for byte. 180 times a voice was in use, with 38 different recordings: each had the address, pitch and loudness of the last order, 145 were playing
inside of their recording and 35 had just come to its end. None was silent too early.

**Ten moments that somebody should listen to.** Seconds from the start of the errands, as `playcheck hear` counts them; with a file name ending in `.wav` it writes
what is heard. In PCSX2 the same comes some seconds later, by what the rooms take to load.

| List | Second | What is to be judged |
|---|---|---|
| walk | 27 | clicks of the menus against a line |
| walk | 159 | two things taken while somebody talks |
| walk | 171 | a door that leads out, heard to its end behind the change of rooms, and a second one 125 units away |
| walk | 172 to 200 | steps from one surface to the next, and whether they are too quiet (-48 dB) |
| walk | 200 | the saloon's door and the sound that a script asks for there |
| hunt | 239 to 241 | shots of one's own while somebody talks: the line is 6 to 15 dB below them |
| hunt | 312 | the sound that a script asks for |
| hunt | 348 and 386 | loading, in its parts: do they fit the hands? |
| hunt | 350 to 352 | shot, hit and death close together |
| hunt | 422 to 435 | a pack that comes from far away to 270 units: twelve voices, attacks, bites, shots of two people |

## Step 2: what is heard by itself

Counted on the same disc. `converter/crates/bank/src/around.rs` lists what there is, `runtime/core/around.cpp` decides what of it has a voice.

**What there is.** Three kinds, all from the game's own records:

- *The air of a place*: a room's own tone, or the wind of the land's region at half past three in the afternoon, the only hour the disc has. Two
  voices play it half a round apart, one on each side.
- *Loops that stand somewhere*: lamps, machines, flies. Three voices: one for each sound, at the loudest place that has it.
- *Now and then*: what creaks, rustles or calls with a chance that the game gives, from where it stands, or from far off in the region. They use the
  effects' voices, at most four at once.

| | There are | On the disc | Why not |
|---|---|---|---|
| the air, of 12 places | 12 | 12 | |
| loops that stand somewhere | 94 | 92 | one is not there at the start; one in place 6 is not on the disc, and why was not looked into |
| now and then, where something stands | 871 | 794 | 30: the game does not say when; 2 are not there at the start; 45: no space or no recording, 35 of them on the land |
| now and then, from far off, rooms | 114 | 114 | |
| now and then, from far off, the land | 67 | 1 | no space: they come last, after everything that stands somewhere |

A loop longer than 8 seconds is cut to that, and its end is faded into its beginning. Fires that a model brings with it
as an add-on were looked for, and none was found.

**What loops need.** All loops of a place get the highest rate with which they take at most 200 KiB together. Eleven rooms need 17 to 179 KiB, at 16,000 a
second. The land needs 162 KiB, at 8,000 a second: 36 seconds in eight loops, and at 11,025 they would be over 200. Everything that is left goes to
the other sounds, and what is heard now and then gets a better rate only from what those leave.

| Bank | Recordings | Seconds | KiB | At 8,000 / 11,025 / 16,000 / 22,050 a second, without loops |
|---|---|---|---|---|
| eleven rooms, each | 15 to 56 | 39 to 79 | 258 to 617 | 2 to 8 / 0 or 1 / 0 to 4 / 5 to 41 |
| the land | 107 | 120 | 636 | 47 / 23 / 21 / 0 |

Half of what the land has is still dull. That is no longer the loops alone: 82 further recordings of its sounds have no space at all.

**Measured on the PC**, with the disc's banks as in step 1:

| | Walk | Hunt | Town, to the end of the fight |
|---|---|---|---|
| Digest, the same as without loops | `cd16e7f2` | `1688e109` | `d4f8d091` |
| Voices of effects at once, of 16 | 11 | 14 | 14 |
| Sounds without a voice | 0 | 0 | 1 |
| Highest sample, of full scale; clipped | 0.58; 0 | 0.67; 0 | 0.81; 0 |
| Loops while somebody talks, in the middle / loudest tenth | -52 / -49 dB | -52 / -49 dB | -52 / -49 dB |
| Seconds with speech in which it is 9 dB above the loops | 111 of 116 | 149 of 154 | 231 of 236 |

The five seconds in each are the ends of lines and pauses in them, where speech itself is only at -39 to -45 dB. While a line is spoken
all loops are at half their loudness.

| Loops alone, all seconds | In the middle | Quietest tenth | Loudest tenth |
|---|---|---|---|
| the first room (0) | -51 dB | -53 | -46 |
| the saloon (6) | -50 dB | -53 | -49 |
| room 8 | -51 dB | -53 | -48 |
| the land, walk / with the fight | -51 / -53 dB | -54 / -53 | -49 / -50 |

**Measured in PCSX2**, on the disc of step 1 with the new engine and the new `SOUNDS.DAT`:

| | Walk | Hunt |
|---|---|---|
| The PC's digest | yes | yes |
| Lines spoken; held, lost or failed | 52; 0 | 84; 0 |
| Pictures late | 0 | 0 |
| A piece of the land after it was asked for, s, on average / at most | 2.96 / 3.05 | 3.04 / 5.39 |
| Loads, s | 6.2, 3.1, 6.1 | 6.2, 3.1, 6.1 |

The pieces take as long as in step 1. The 5.39 s are there without any effects too: a line and a piece want the disc at once.
Outdoors 2,038 KiB of main memory stay free. A place's lists and map take up to 318 KiB, 14 more than in step 1; with tables, buffers and code
all sound takes about 390 KiB, by reckoning from step 1.

`tools/sound_check.py`, the hunt: in 131 looks a voice was in use 671 times, 413 of them loops, with 71 recordings. Each had the address, pitch and loudness
of the last order, and read inside of its own recording.

**Six moments more to listen to**, seconds as above:

| List | Second | What is to be judged |
|---|---|---|
| walk | 1 to 25 | the first room, before anybody speaks much: does one hear it come round every eight seconds? |
| walk | 28 | the same under the end of a line |
| walk | 171 | the change from the room's air to the wind |
| walk | 172 to 200 | the wind at 8,000 a second: too dull? |
| walk | 200 to 210 | the loops of the saloon, that change sides while one turns |
| hunt | 435 onwards | the land after the fight: is it too empty without the calls from far off? |

## Step 3: music

**What plays by itself.** Counted from the player's own copy, by day, as step 2 has it always half past three. The places name music with markers: a
point, a radius and a controller, which has a list of sets for calm and one for a fight. A set is one piece in one to three layers that are equally long;
one hears more of them the nearer one is to the marker. Every place names some; the saloon has a controller of its own that names only fights.

| Place | Controller | Radius | Calm: sets / files | Fight: sets = files |
|---|---|---|---|---|
| room 0 | A | 2,500 | 1 / 3 | 2 |
| rooms 1 to 5 | B | 5,000 | 1 / 1 | 4 |
| room 6, the saloon | C | 5,000 | none | 8 |
| room 7 | D | 5,000 | 8 / 24 | none, the third layer |
| room 8 | E | 5,000 | 2 / 4 | 3 |
| room 9 | F | 5,000 | 5 / 6 | 4 |
| room 10 | G | 5,000 | 5 / 5 | 4 |
| the land: the town | H | 14,000 | 1 / 3 | 2 |
| the land: the graveyard | I | 3,000 | 1 / 2 | 4 |
| the land, two places | J | 5,000 and 3,000 | 4 / 12 | 5 |
| the land | G | 3,000 | 5 / 5 | 4 |
| the land, two places | B | 2,500 and 4,000 | 1 / 1 | 4 |
| the land everywhere else | the region's own | | none | 8 |

Together 64 files, all MP3 with 48,000 samples a second in stereo:

| Kind | Seconds each | Comes round on the disc after |
|---|---|---|
| for a place, 1 to 3 layers | 121.6 to 132.6 | 105.1 to 117.1 |
| for a dungeon, 3 layers | 119.8 to 134.0 | 107.5 to 119.5 |
| old pieces, 1 layer | 168.6 to 244.9 | 152.9 to 229.4 |
| for a fight, 1 layer | 34.6 to 67.2 | the same |

**What it costs.** One voice plays one layer, so layers are mixed when the disc is made: one clip for each number of layers that can be heard, 59 clips, 5,777 seconds.

| | On the disc | Read each second | 64 KiB of the SPU2 last |
|---|---|---|---|
| mono, 16,000 a second | 50 MiB | 8.9 KiB | 7.2 s |
| **mono, 24,000** | **75.6 MiB** | **13.4 KiB** | **4.8 s** |
| stereo, 24,000 | 151 MiB | 26.8 KiB | 2.4 s |
| stereo, 48,000 | 302 MiB | 53.6 KiB | 1.2 s |

The first row but one is chosen. A piece of the land takes 3.0 s and up to 5.4, in which nothing else may be read. Stereo has less than that in store, so music would go out at every
border, or need more of the SPU2, which has none left. Mono at 24,000 lasts, with four staging pieces in main memory (`MUSIC_SLOTS = 4`, 136 KiB beside the 64 KiB SPU2 ring),
up to 14.3 s. The disc grows from 518 to 597 MiB, which still fits on a CD.

**How it is played** (`runtime/core/music.h`, `reads.h`, `stream.h`). The one queue for the disc serves speech, then files, then music, and music only after 0.4 s in which nobody else
wanted anything. One read is 34 KiB (32 KiB of sound plus its sector edge), once in 2.4 s, requested into the four-slot ring as soon as one slot is free (`~11.65` to `14.34` s ahead).
While a place is being changed (`here.place < 0`), no new music read is asked and any unstarted queued read is dropped; an already in-flight read finishes cleanly. With less than 1.6 s
left the music goes down to nothing in one second, waits, and comes back from where it stopped when 3 s are there; underflows while already fading out for a door or tune switch are
counted separately in `Music::fade_starvings`. `flow.music_least_us` records the least music ahead while it is audible and playing.
The same way it goes for a door, and for another piece in the time that the records give. While somebody speaks it is at a fifth (-14 dB), and needs three seconds to come back,
so it does not swell between two lines. A fight is when somebody within 2,000 units strikes or shoots, and three seconds more.

**Measured on the PC**, with the disc's own banks and the engine's own orders:

| | Walk | Hunt | Town |
|---|---|---|---|
| Digest, the same as without music | `1bc0b828` | `4647ebe3` | `7ac6aa6d` |
| Highest sample, of full scale; clipped | 0.58; 0 | 0.67; 0 | 0.72; 0 |
| Speech, in the middle | -24 dB | -24 dB | -24 dB |
| Music while somebody talks, in the middle / loudest tenth | -48 / -42 dB | -49 / -42 dB | -52 / -43 dB |
| Seconds of speech that are 9 dB above the music | 97 of 103 | 127 of 138 | 179 of 190 |

A second of speech is now counted without what lies between lines; step 2 counted that too, so its numbers are a little different. Not reached is it in 6, 11 and 11 seconds. In two of them,
23 and 91, a quiet line is 7 and 6 dB above. In the others the line pauses or is not to be heard where the player stands (-45 dB and less), or, in one, is far off.

| Music alone, all seconds | In the middle | Loudest tenth |
|---|---|---|
| the first room, three layers | -45 dB | -35 |
| the town: one layer / two / three | -57 / -46 / -42 dB | -47 / -36 / -32 |
| the saloon | none; what is on its way out of it for 1 to 2 s | |
| a fight in the town, four pieces | -39 to -32 dB | -34 to -28 |

**Measured in PCSX2**, every picture made ahead, on the newest converted files with this `SOUNDS.DAT` and engine:

| | Walk | Hunt |
|---|---|---|
| The PC's digest | yes | yes |
| Lines spoken; held, lost or failed | 52; 0 | 84; 0 |
| Pictures late; changed before they were drawn | 0; 0 | 0; 0 |
| A piece of the land, s, on average / at most | 2.99 / 3.05 | 3.07 / 5.36 |
| the same without music | 2.96 / 3.05 | 3.04 / 5.36 |
| Loads, s | 6.3, 3.2, 6.2 | 6.3, 3.2, 6.2 |
| Reads of music; too late and faded; failed | 95; 1; 0 | 186; 1; 0 |

**Main memory.** All sound with speech takes 463 KiB: 102 KiB of code, buffers and state, 32 of tables, 4 for the bank that stays, 6 for the list of lines, and 318 for the
land's lists and map, by far the most. Of that music has 34 KiB of buffer, 2 of state, 2 of tables and 4 of code. 876 KiB stay free on the land.
Since 1 January speech is read 32 KiB at a time instead of 16, which takes 16 KiB more (law 8.4).

**What is left out.** The layer for when somebody is on alert (between calm and fight), the lists for enemies' places, single phrases of the desert, beginnings and ends of fights, music
that a script asks for (the one at the doctor's door), all of the night, and the radio. One piece fades out before the next comes in; the game lets them overlap.

**Moments to listen to**, seconds as above:

| List | Second | What is to be judged |
|---|---|---|
| walk | 1 to 25 | three layers in the first room: too loud, too dull at 24,000 in mono? |
| walk | 28 to 60 | it stays low between the lines: right, or does it seem to be gone? |
| walk | 171 to 180 | from the room to the town: one piece goes, another comes |
| hunt | 230 to 245 | the first fight: how soon the other piece is there |
| hunt | 372 to 425 | the fight with the animals; is -39 dB enough beside the shots? |
| town | 972 to 1,175 | in and out of the saloon and the shop |
