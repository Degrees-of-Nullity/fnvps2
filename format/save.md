# Save, version 10

Written by the engine to a memory card (`runtime/play/save.cpp`, `runtime/ee/card.cpp`); little-endian. `tools/memcard.py` reads the image of
a card and `tools/saves.py` checks what is on it, without the engine's code.

Each game has a folder of its own, `KILN` and the CRC-32 of its `STORY.DAT` in eight hexadecimal digits. In it:

| File | |
|---|---|
| `save0`, `save1` | the last two saves; which is the newer one says its number |
| `icon.icn`, `icon.sys` | what the console's own list of the card shows; `icon.sys` is written last, so if it is there, both are |

| Offset | Type | Header (128 bytes) |
|---|---|---|
| 0 | char[4] | `SAVE` |
| 4 | u32 | version, 10: since then with what is worn and what was put down (`State::worn_now`, `State::laid_now`) |
| 8 | u32 | CRC-32 (that of zip) of everything from offset 12 to the end |
| 12 | u32 | bytes of the save. The file may be longer: what is behind belongs to an older save |
| 16 | u32 | number: one more than the newest save on the card, or than the last one that this game wrote or read anywhere |
| 20 | u32 | CRC-32 of `STORY.DAT` |
| 24 | u32 | bytes of the state |
| 28 | f32 x 3 | the player's feet |
| 40 | f32 x 2 | where the player looks: yaw, pitch |
| 48 | u8 x 4 | options: speed of turning, up and down exchanged, subtitles; the weapon is in the hand |
| 52 | u8 x 2 | options: how loud sounds are, and music, 0 to 10, plus 1; 0 in saves from before there was a choice, which means the usual 5 |
| 54 | u8 x 6 | options and what is learned: 1 or 2 for the pad's shaking on or off; the end was seen; 1 or 2 for hints; the hints that are learned, a bit each; 1 or 2 for the lock; the level of difficulty plus 1. 0 everywhere means the usual, as in saves from before |
| 60 | u8 | options: 1 or 2 for outdoor day and night on or off; 0 means on, as in saves from before |
| 61 | 3 bytes | zero |
| 64 | char[32] | the player's name, zeros behind it; without one if it is that long |
| 96 | u32 | seconds played |
| 100 | u16 | the place: its number in `STORY.DAT`, 0 or a square of land outdoors |
| 102 | u16 | level |
| 104 | u16 x 5 | the weapons that left and right bring, by their numbers in `STORY.DAT`; 0: the place is empty |
| 114 | u16 | what up takes; 0: nothing is chosen |
| 116 | u8 x 2 | the place that was used last, 0 to 4; what the player was told of this: 1 in the bag of weapons, 2 of what one takes, 4 and 8 the same while the bag was open, 16 when hurt |
| 118 | 10 bytes | zero |

What stands from 64 to 103 is there to be shown before a save is chosen; loading takes that from the state. From 104 on all is 0 in saves from before one could choose, which means that nothing is chosen; what cannot be (a thing of another kind, one twice) is left out when it is read.

**Which release wrote which version.** A release gets its row here before it is given out; a test looks for it.

| Version | Release |
|---|---|
| 10 | 0.1.0 |
| 10 | 0.1.1 |

Two numbers of the state hold what is too little for the hour and the days as floats (`State::hour_low`, `days_low`). In saves from trial discs before the release they are 0, which is a good value for them, so the version
stayed 10 and those saves go on.

In every version the magic, the version, the sum, the bytes and the number stay at 0 to 19, and what is shown of a save at 64 to 103. So a save can be told whole, and named,
by an engine that cannot read its state: it says that the save is from another version, does not call it damaged, and replaces it only after the damaged ones and only when
the player has seen it. The folder's name comes from `STORY.DAT`: a later release whose story is different has to look for the other folders that begin with `KILN` itself.

**The state** follows as one block of LZ4 (`packed.md` says how such a block looks). Unpacked, and combined by exclusive or with the state of a new game,
it is the memory of `story::Story`: `State` and the arrays behind it, as `runtime/story/story.h` declares them. An engine whose structures are
different cannot read it: so whoever changes them raises the version.

The state of the small game has 17,640 bytes. 576 of them are for what works in the player: 48 times 12; 148 for what is worn: 18 times 8, and how many; 260 for what was put down: 16 times 16, and how many.

## `ICON.DAT`
On every disc with a story, packed as in `packed.md`: `icon.sys` at 0 (964 bytes), the figure from 1,024 to the end. Both are laid out as the
console wants them; `converter/crates/roomtool/src/icon.rs` names its sources.
