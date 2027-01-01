# Models file, version 2 (`MODELS.DAT`)

Moving things: parts that are drawn whole, each with its own place and turn. Little-endian, offsets from the start of
the file. Texture, batches and packets are those of `room.md`, and the packets are the last in the file here too; the corners are in the part's own space, x ahead
and z up, with the joint at the origin. Colours hold the light from above only, and stay at or below 145, because the
engine multiplies them by up to 1.75 for the light at the place.

| Offset | Type | Header (64 bytes) |
|---|---|---|
| 0 | char[4] | `MODL` |
| 4 | u32 | version, 2 |
| 8 | u32 x 4 | number of textures, parts, batches, corners |
| 24 | u32 x 4 | offset of the texture, part and batch tables, and of the packets |
| 40 | u8 x 4, 6 times | what is worn on hands, in place of a part: that part, the part on the right hand, the one on the left hand (0: none), zero. Four zeros: no entry |

| Offset | Type | Part (16 bytes) |
|---|---|---|
| 0 | u32 | first batch |
| 4 | u32 | number of batches |
| 8 | f32 | greatest distance of a vertex from the origin |
| 12 | u32 | the part that is shown in place of this one from far away; it is no larger and has none itself; 0: none |

**The engine's own file** is `MODELS.DAT`. Its order of parts and textures is fixed: see `Part` and `TEXTURE_*` in `runtime/core/model.h`. Every part's batches are
opaque. The last two textures are for smoke and light: white, with their shape in the alpha.

**What is worn on hands.** Gloves have three parts: the pair as it lies on the ground, which the story file names (`Weapon::part`), and one for each hand. Those two have
their origin in the bone of the hand (`Bip01 R Hand`, `Bip01 L Hand`; 14 and 10 as `ActorBone::name`), not where weapons hang, and are stiff: the fingers in them are closed. The
engine draws them in place of the first while somebody holds the weapon, seen from outside and before the own eyes; there, both belong to `Scene`: `held` and `other`.

**Things that come with a room** (a door, a bottle, a tool) are a second file of the same kind, with any number of parts and textures, opaque, cutout or
mixed with what is behind them. Batches of the last kind are the last of their part: the engine draws them after everything solid, as a pane. The engine places up to 64 of its parts at a time. A frame's axes must not be longer than one, so scale belongs into the vertices.
