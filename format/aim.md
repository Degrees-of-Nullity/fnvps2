# Table for aimed fire and limbs, version 2

What the engine must know of weapons and bodies before the player can aim at a part of somebody, and before a limb can be hurt (`runtime/play/aimed.h`). It lies in `STORY.DAT` right
behind the story, which says its own size (`story.md`), at a multiple of 16, because the root of a disc is full. A disc without it has no aimed fire, no
limb breaks there, and it is otherwise the same: a save knows only the story. Little-endian. Written by `story::aim`.

| Offset | Type | Header (112 bytes) |
|---|---|---|
| 0 | char[4] | `AIMD` |
| 4 | u32 | version, 2; an older table is refused, and the disc is made anew |
| 8 | u32 | bytes of the table |
| 12, 16, 20 | u32 | number of weapons, of parts, of bodies; at most 4,096 each |
| 24 | f32 | units: nobody farther away is chosen |
| 28 | f32 | percent: no chance is higher |
| 32 | f32 | times every chance |
| 36 | f32 | times the cone of a shot |
| 40 | f32 | percent more for a critical hit |
| 44 | f32 | 0 to 1: the part of a hit on the player that counts while the shots leave |
| 48 | f32 | the part of all action points that comes back in a second |
| 52, 56 | f32 | of a blow: times its usual reach; units at most |
| 60 | u32 | how the shots are seen: 0 from the eyes, with the lens when they hit; 1 from behind the player when they leave and from beside them when they hit, where there is room and a free line. The fight is the same |
| 64, 68 | f32 | more spread with one broken arm, for a weapon of one hand and of two |
| 72, 76 | f32 | the same with both |
| 80 | f32 | the same with a broken head |
| 84, 88 | f32 | the part of the speed that is left with one broken leg, with both |
| 92 | f32 | the part of a limb's harm that the player feels |
| 96 | f32 | the part of a fall's harm that goes into a leg |
| 100 | f32 | seconds until a broken trunk makes somebody stagger again |
| 104 | f32[2] | 0 |

Then, without gaps:
- **Weapons,** 16 bytes: u32 its number in the game; f32 what a shot costs in action points; u16 how much of its harm a limb feels, in hundredths; of its special blow u16 times
  the damage in hundredths, 0: it has none, u16 its points in tenths, u8 the skill that it asks for, u8 1: it does more than hurt. In rising order of the numbers. What is not there cannot be aimed with.
- **Parts,** 24 bytes: char[16] name with a zero at its end; u8 chance in percent before everything else; u8 size in hundredths of a trunk's; u8 the actor value of its
  condition, 0: none; u8 what a hit there counts, in hundredths; u8 the percent of all
  health that breaks it, 1 to 100; u8 `sever_flags` (1 severable, 2 explodable, 4 absolute; 0..=7); u8 `explode_pct` (0..=100); u8 0.
- **Bodies,** 48 bytes: u32 the number that the body's file has at its offset 80 (`actor.md`); u16 its first part; u8 how many, 1 to 8; u8 how many bones the body has; u8[40]
  for each bone the part, counted from the body's first, that its skin belongs to; 255: to none. In rising order of the numbers. Bodies may share parts.

The engine refuses a table that is cut short, out of order or points outside, with a reason; then the disc does not start. A body in the story that is not in the table, or
has another number of bones there, cannot be aimed at.

**From the game:** the settings of its own mode; for a weapon its own cost, else that of its kind; the parts from its body data, where a bone belongs to the
part whose bone it hangs under. A part without a name is called `Body`; one whose bone was given up when the body was made (`actor.md`) is left
out, and its skin belongs to the next part above or to the trunk: on the disc of the opening that is one part of the two robots on a wheel, and the head and the legs of one
insect, whose creature has the parts of a person. The table is made with the disc; for a disc made before, `cargo run --release --example aims -p fnvps2`. **In Kilnlight:** `kilnlight::aim`.
