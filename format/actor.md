# Actor file, version 3 (`*.actor`)

One person or creature: a skin over moving bones, its textures and a few animations. Little-endian, offsets from the
start of the file, every table on 16 bytes. x is ahead, y left, z up; the origin is between the feet; units are the
game's. Texture records are those of `room.md`, with sides from 8 to 256 and alpha opaque or cutout; there are at most 8.
Read by `runtime/core/skin.h`, written by `converter/crates/actor`.

| Offset | Type | Header (96 bytes) |
|---|---|---|
| 0 | char[4] | `ACTR` |
| 4 | u32 | version, 3 |
| 8 | u32 x 8 | number of textures, batches, corners, points, weights, runs, bones, animations |
| 40 | u32 x 8 | offset of the texture, batch, corner, index, weight, run, bone and animation tables |
| 72 | f32 | reach: no point is ever farther from the origin, in any pose of the animations |
| 76 | f32 | height, standing |
| 80 | u32 | form the actor was made from |
| 84 | u32 | offset of the table of normals |
| 88 | u32 | offset of the table of the face |
| 92 | u16 x 2 | entries of it that go with the mouth, and after them those that go with the eyes |

**Points and corners.** A point is a place on the skin (at most 1,000: they fit the scratchpad); a corner is a point as
one triangle sees it. Three corners are a triangle.

| Table | One entry |
|---|---|
| batch, 16 bytes | u32 texture, first corner, number of corners, zero. As in a room: 72 corners, fewer only in a texture's last. Bit `0x20` (`ACTOR_BATCH_UNLIT`) marks a self-lit batch drawn without directional shade or place/night tint; bit `0x40` (`ACTOR_BATCH_HAIR`) marks player hair hidden under a hair-covering hat |
| corner, 12 bytes | f32 x 2 uv; u8 x 4 colour |
| index, 2 bytes | u16 for each corner: its point |
| run, 4 bytes | u8 bone, u8 second bone or 255, u16 number of points: points in order that hang on the same bones |
| weight, 16 bytes | f32 x 4: x, y, z in the bone, times w, the bone's share. One for a point on one bone, where w is 1; two after each other for a point on two |
| normal, 4 bytes | s8 x 3 for each point: where the skin faces, times 127, in the first bone of its run; u8 `unlit` (1: full brightness in `actor_light`, 0: lit) |
| face, 8 bytes | u16 point, each once and in rising order for the mouth and again for the eyes; s16 x 3: how far it goes when the mouth is wide open, or the eyes are shut, times 4,096, in the head's own space |

The light is not in the colours: the engine finds it for each point from its normal (`actor_light`) and VU1 multiplies the colour with it
and with the light's own colour, up to 1.75. So colours stay at or below 145; most are 128. A head's picture has its small slopes, which
no point has. A point has one normal, turned by one bone, also where two hold it: bright and dark change a little early at a joint. Where two sides of
a cloth meet back to back there are two points. Version 1 had the light from above in the colours and no normals.

**The face.** The game has shapes of every head in `.tri` files; the widest opening of the mouth and both lids are in the table, as far as this person's own face moves
with them. The engine takes as much of them as the line is loud and adds it to the points (`actor_face`): for a mouth that is shut nothing is touched, and
nothing but these points ever is. Skin on lips that touch, and on lids, is kept when triangles are given up, and lips that lie on each other are two
points, or no mouth would open. Teeth and tongue are in the file since version 3, for what is seen between the lips.

Skin that is under cloth, at most 3 units along its normal in three moments of every animation, is not in the file: it would come through
where cloth lost triangles. It goes on under a hem for half a unit, and for as much more
as the cloth is above it.

**One closed skin.** The game's people are thin layers over each other, and with the triangles that a console can draw each layer falls to pieces. So everybody gets new
surfaces, the player too (`actor/src/wrap.rs`); only animals, and arms before the own eyes, keep what they have:

1. Cells of 0.75 units through which something goes that is worn, or bare skin but the head's; not where a ragged hem is cut out of its picture. From outside
   comes a ball of 1.35 units; where it does not get to is the body. Gaps that are narrower close. Below the hips it only goes round in each layer of cells, so a skirt is full.
   Between two legs smaller balls count, too, and where the cloth of one faces the cloth of the other there is space between them even if it is less than a cell wide.
   That is so only where one sees through from ahead to behind, and not in the slit of a ragged skirt. The air from outside does not come up into a trunk that is open below.
   What is thinner than 1.8 units goes, but for hands and hats. A hat is filled from its top to its rim. Of what went so, all that is more than 1.5 units from the skin is
   taken together: if that is at least 150 square units, as a cloak, it stays as it is in the game, one side of it, with a triangle for each 20 square units, at most 120.
2. Arms and legs are of one piece with the trunk, so nothing opens at a joint. What is worn on the head is a piece of its own; it and the trunk reach 2.25 units into each other.
3. This is reduced to what the head leaves, to the same error everywhere. To be elsewhere in a pose of an animation counts twice as much as to be elsewhere at rest, and to face
   another way hardly: else an armpit is a few large triangles from the chest to the arm. Hands count 2 times larger than they are, feet 1.5, upper arms 1.4, forearms 1.15, a hat 2 times.
   Below 800 triangles the head gets 40 of 100 and 70 for lids and mouth, not 55: the rest goes to hands, feet and outline.
4. Only then each triangle is given to the part that it comes off with, by what the game has nearest to its middle, and a part is one piece. Each cut gets two flat ends around its rim, one
   that stays and one that goes along. They are drawn when something has come off, and are not counted as triangles of the body; they are about 50.
5. Each part is a strip round its length in the picture, a foot by itself, what is near the neck from ahead and from behind, and what faces down under a skirt from below. A texel shows what
   lies outermost on the full skin there: the game's texture, its colours, and its small light as for faces, all against their surroundings 1.2 times as strong. Under a skirt the game has
   nothing, and there it is the cloth near by, 0.4 times as bright. Two arms or legs share a picture if they look alike, and not if a twentieth of them is far apart: a band, a torn sleeve.
   Strips are turned so that all get the most texels.

`beside`, an example of the crate `actor`, draws people beside the game's at 100, 300 and 800 units and says how unlike they are.

**The player's own body** is looked at from everywhere, on the page of looks and from behind. In `MEnn.DAT`, version 1 of the `WARD` container packs the bare body (`id = 0`) and each reachable body armour (`id =` form ID), each as a complete `ACTR` v3 entry aligned to 2,048-byte disc sectors:

| Offset | Type | Header (16 bytes) + `count` entries (12 bytes each, within sector 0) |
|---|---|---|
| 0 | char[4] | `WARD` |
| 4 | u32 | version, 1 |
| 8 | u32 | `count` (1 to 169) |
| 12 | u32 | zero |
| 16 + 12i | u32 x 3 | armour form ID (`0` for bare), sector offset (>= 1), byte length of the `ACTR` v3 entry |

An entry may have the player's arms for the own eyes behind the body (`docs/hands.md`): a second `ACTR` v3 at a multiple of 16 bytes, then as the last 16 bytes `HAND`, u32
version 1, u32 offset of the arms, u32 their bytes. They stand in the space of the eyes, with one animation whose seconds are the poses: the ten kinds of
weapon in the hand, then pistol, rifle and repeater through the sights. An entry without these last bytes is a body alone.

The console reads only sector 0 and the single entry matching what is worn (`id = 0` as fallback), keeping memory use equal to one `ACTR` file. Plain `ACTR` v3 files (e.g. Kilnlight) stay accepted.

Behind the `WARD` v1 body entries, `MEnn.DAT` may carry an optional `HATS` v1 section for reachable player hats, glasses and masks (`<= 150` triangles each, built in `Bip01 Head` local space). Each item is a 1-part, 1-texture (`32x32`, `2.00 KiB` GS VRAM) `MODL` v2 aligned to 2,048-byte sectors: group `0` (hat) uses rows `0..16` and palette indices `0..127`; group `1` (face accessory) uses rows `16..32` and palette indices `128..255`, so wearing both merges cleanly into one `32x32` texture via `hats_combine()`. The final 2,048-byte sector holds `"HATS"`, version `1`, `count`, zero, `count` 16-byte entries `(id, sector, bytes, group, flags, zero)` (`flags`: `1` hides hair, `2` also occupies face), and a matching 16-byte trailer `("HATS", 1, dir_sector, count)` at bytes `2032..2048`.

For all eight looks each part has at least so many
triangles, and is so near to the game's model as it stands, in units (`fnvactor --look`, test `every_look_of_the_player_is_whole`):

| Part | Triangles, at least | The game's surface from ours, at most | Ours from the game's, at most | Holes | Before 2026-12-25 | 0.1.0 | One skin, 2027-01-02 |
|---|---|---|---|---|---|---|---|
| hair | | 3.5 | 1.5 | 3 | | 0 to 126 triangles; 2.2, 1.0, 0 | the same |
| feet | 60 | 1.5 | 1.5 | 0 | 0 to 3 triangles; 18.4, 0.6, no holes | 83 to 115; 0.8, 0.6, 0 | 93 to 112; 1.2, 1.0, 0 |
| legs | 90 | 6.5 | 2.0 | 0 | 15 to 26; 10.3, 6.5, 2 | 147 to 228; 1.9, 1.9, 0 | 188 to 229; 5.9, 1.3, 0 |
| hands | 80 | 2.0 | 2.0 | 0 | 37 to 58; 5.4, 2.2, 1 | 127 to 271; 1.9, 1.3, 0 | 157 to 195; 1.5, 1.0, 0 |
| head | 404 | 2.0 | 1.5 | 0 | 521 to 705 with the hair; 4.5, 0.8, 0 | 458 to 460; 1.7, 1.0, 0 | the same |
| arms, with what is worn on one | 120 | 5.5 | 2.5 | 0 | 28 to 400; 9.2, 6.5, 4 | 134 to 198; 2.0, 1.7, 0 | 187 to 237; 5.1, 2.0, 0 |
| trunk | 85 | 7.5 | 3.8 | 0 | 26 to 208; 9.2, 5.4, 6 | 87 to 333; 1.9, 1.9, 23 (two looks have any) | 152 to 192; 7.1, 3.5, 0 |

A part is what hangs most on its bones; hair is told apart by its group. A hole is an edge with a triangle on one side only whose middle is more than
2.0 from every such edge of the game's model. Hair is strips over a skull that is painted with it: a hole there shows the skull, and hair with 0
triangles is only painted. The triangles together stay at most 1,400 without the ends of what can come off, and the file at most 230,000 bytes.

Until 0.1.0 it was 1,200 triangles, and 240 of them for the face. That is less than the smallest drawn net has (404), so the face was thinned out like
any other surface: no number of this table saw it, but the eyes looked shut and there was a shadow like a moustache. With 1,400 the face is a net, and
arms, legs and trunk keep what they had.

One skin does not go into an armpit, between thighs or under a chest, and that is how far the game's surface is from it there. What one sees of the player, in all that can be worn,
is asked from four sides by `nothing_large_is_lost_of_anybody`.

Four limits were moved after the first measurement: triangles of the trunk from 100 to 90 (its distances from 2.5 to 2.2 and 2.0 in return) and of the legs
from 100 to 90 (that of the trunk to 85 when the points of the face were no longer counted to it), the arms from 2.5 to 2.6, and holes from 1.5 to 2.0, because ours go straight across the round end of a sleeve (1.5 to 1.7 there).

The cause of the old numbers, before 2026-12-25: the head kept 55 of 100 triangles, as for somebody who is looked at while he talks, and a device on the arm, 3,000
triangles with little surface, kept most of the rest. Until 0.1.0 the head then kept 33 of 100 for the player (his mouth and lids never move), a thing that touches
no other part gives up its triangles by itself, by its share of the surface, and legs and feet count larger than they are and hands smaller. Where the head meets
the neck the body keeps the head's points, or there is a gap that no number above sees: both rims stay near the game's. For the room, he sits, lies and crouches with 4 poses a second in place of 5: about 8 KiB less.

| Offset | Type | Bone (32 bytes), at most 40 |
|---|---|---|
| 0 | u32 | its parent, which comes earlier; 0xffffffff: the actor itself |
| 4 | u32 | role: 0 none, 1 the head, 2 where a weapon is held, 3 the neck, which takes a share when the head turns |
| 8 | f32 x 3 | place in its parent, where an animation does not move it |
| 20 | f32 | size: no point that hangs on it is farther from its origin; 0: none hangs on it |
| 24 | s8 x 3 | where ahead is for it, times 127, when the body stands straight; zero: not known, and then the head turns to nobody |
| 27 | u8 | its number among the bones of `acts.md`, from 1; 0: none |
| 28 | s8 x 3 | where up is for it, as above |
| 31 | | zero |

| Offset | Type | Animation (48 bytes) |
|---|---|---|
| 0 | u32 | role: 0 idle, 1 walk, 2 run, 3 aim, 4 sit, 5 lie, 6 strike, 7 be hit; 8 crouch, 9 go crouched: only of the player; 10 to 19 with a weapon out, one for each kind from `WEAPON_HANDS` to `WEAPON_MINE` of `runtime/story/file.h`: people have these ten and no 3, others one for all, 3 |
| 4 | u32 | number of poses |
| 8 | u32 | 1: after the last pose comes the first again; 0: the last pose stays |
| 12 | f32 | poses a second, about 15; 5 for sit, lie and crouch, 10 for strike and be hit |
| 16 | f32 x 2 | how far one round carries the actor, ahead and left; the poses themselves stay in place |
| 24 | f32 | what 1 means in the table of places |
| 28 | u32 | number of bones whose place changes |
| 32 | u32 x 3 | offset of the turns, of the places, and of the list of those bones (u8) |
| 44 | u32 | offset of the boxes; 0: there are none |

A turn is s16 x 4, a quaternion x y z w times 32,767, for each pose and in it each bone. A place is s16 x 3 for each pose
and in it each bone of the list. A box is s16 x 6 for each pose: the low corner and the high one of all that the skin takes up, and a little more. Bones only turn and move: scale is in the points.

**Sit and lie** are the game's own loops on a chair and in a bed; only people have them. Without one the engine shows idle. The origin is
that of standing: on the floor below the hips, ahead is where one looks. The height of the seat is in the poses. Where an actor's origin
belongs is in the story file, `Placed::half` and `yaw` of the furniture, with `count` 1 to sit and 2 to lie. A seat or bed of another height
than the usual one, such as a bar stool, has that place raised or lowered instead.

## Who moves the points

For 6 actors of 1,200 triangles. An actor has 600 to 880 points and 3,600 corners in 50 to 55 batches. The EE's
instructions are counted in the compiled `skin.o` and turned into cycles by hand, with 40 for a missed cache line; VU1's
are those of `docs/cost-model.md`, 37 cycles a triangle with a tint. For (b) there is no program, so its loop is a guess:
twice as long. **None of this is measured on a console.**

| | EE | VU1 | together | memory for each actor |
|---|---|---|---|---|
| (a) EE moves the points, VU1 draws as always | 2.9 ms | 0.9 ms | 3.8 ms | 118 KB of packets for two frames, 46 KB that never change |
| (b) VU1 moves every corner, bones sent with each batch | 0.5 ms | 2.0 ms | 2.5 ms | about 90 KB that never change, bones for each batch |
| (c) stiff parts, as in `pose.cpp` | 1.2 ms | 0.9 ms and 120 waits | over 2.1 ms | 120 parts, where the cost model allows 100 |

(a) is chosen, though it is not the fastest:

- Triangles that cross the near plane are dropped whole by VU1. With the points in the room's space on the EE, the code
  that cuts the room's can cut an actor's too, and shots can be tested against the skin that is seen. With (b) the EE
  would have to move the points of near actors as well.
- It needs no new VU1 program. The present one is scheduled by hand to the cycle, and another needs its own tests.
- All of it runs and is tested on the PC.
- The points can go to VU0 later without a change to this file: about 10 instead of 35 to 80 cycles each,
  which saves about 0.5 ms for six actors (a guess).

Against it: the EE is the slowest unit already (`cost-model.md`). If it stays so after EE and GPU work side by side, (b)
is worth writing for actors that are not near; it needs the corners' bones and places in place of the index table.

(c) opens gaps at the joints of anything that is not a machine.

**The light** came later (`actor_light`): 21 instructions a point, about 31 cycles with their waits, counted in the compiled `skin.o`, and 45 a run.
For 1,200 triangles, 711 points in 55 runs, that is 25,000 cycles or 0.085 ms, with the lines it misses 0.09; not measured on a console. VU1 takes 3 cycles more
a triangle. The file grows by 4 bytes a point.

**The whole frame**, by `tools/cost.py` with 20,000 triangles of room, the worst simulation and smoke, and (a) added:

| | expected | high |
|---|---|---|
| the room alone | 11.4 ms | 27.3 ms |
| with 6 actors | 15.5 ms | about 37 ms |

So 6 actors fit 33 ms in the expected case and miss it if every unknown is bad. Their 7,200 triangles and the room's make
27,200, just over the 27,000 that the cost model says not to cross.

Where the EE's time goes, for one actor (thousands of cycles): pose of 40 bones out of two animations 24; points 31 (28
instructions for one bone, 69 for two) and reading them 9; corners 36 (10 instructions) and writing them 40. The points
must be written to the scratchpad for this.
