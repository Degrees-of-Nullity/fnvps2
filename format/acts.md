# Acts, version 1 (behind the last clip in `SPEECH.DAT`)

What people do with their upper bodies while they talk: one small table for a whole disc, which stays in memory.
It begins at the sector where the last clip ends, for the disc's list of files is full. Little-endian. Read by
`runtime/core/acts.h`, written by `converter/crates/actor/src/gesture.rs`. A speech file without it is good: then people keep their hands still.

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `ACTS` |
| 4 | u32 | version, 1 |
| 8 | u32 | number of acts, at most 254 |
| 12 | u32 | number of lines: the clips of `SPEECH.DAT` |
| 16 | u32 | bones of a pose, 14 |
| 20 | u32 x 2 | offset of the turns, of the lines |
| 28 | u32 | zero |

| Table | One entry |
|---|---|
| row, 32 bytes, from offset 32 | u8 x 32: acts from 1, each as often as the game would take it; 0: none. 21 rows: for each of who is talked to (the player, somebody else; the third for who sits) the 7 moods: neutral, anger, disgust, fear, sadness, happiness, surprise |
| act, 16 bytes, after the rows | u32 its first pose, u16 poses, u8 1: it stays until the line ends, u8 1: of somebody who sits, f32 poses a second (about 8), u32 zero |
| turn, 6 bytes | for each pose, and in it each bone, s16 x 3: x, y, z of a quaternion times 32,767, whose w is not below zero |
| line, 2 bytes | for each clip, by its number: u8 the act that the line names, or 0; u8 its mood |

**The bones**, in this order: spine, spine 1, spine 2, neck, neck 1, head, and for the left and then the right side clavicle, upper arm, forearm, hand.
An actor file says which of its bones each is (`name`). Each turn is in the bone that carries it; that of the spine is in
the bone below it as that is when somebody stands idle, or sits as in the act; so an act leaves hips and legs where the animation has them.

**Why one file, and not a piece of every line.** In the opening 32 of 1,267 responses name an act, 17 different ones. For the others the game takes one from a
short list by mood. So few acts are shared by all lines: as poses in each line's own record they would be 40 times as much on the disc, and every
line would begin later.
