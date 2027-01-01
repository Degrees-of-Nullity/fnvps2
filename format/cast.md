# Cast file, version 1 (`CASTnn.DAT`)

Who and what can be in room `nn` besides the room itself: people, creatures, and things that are picked up, switched on and off or
moved. Read together with `ROOMnn.DAT` (outdoors there is none: the land's pieces are in `LAND00.DAT`), so that a room is two reads one after the other and no search. Little-endian; offsets count from
the start of the file and lie on 16 bytes. The structs are those of `runtime/play/pack.h`.

| Offset | Type | Header (32 bytes) |
|---|---|---|
| 0 | char[4] | `CAST` |
| 4 | u32 | version, 1 |
| 8 | u32 | bytes of the file |
| 12, 16 | u32 | number of bodies (at most 256), offset of their table |
| 20, 24 | u32 | offset and bytes of a models file (`model.md`); 0: there are no things |
| 28 | u32 | offset of a walking map (`ways.md`), which says its own size; 0: none, and people go straight on |

A body, 16 bytes: its number (`Person::body` in the story file), offset and bytes of an actor file (`actor.md`), zero.

**Who belongs in it:** everybody who stands in the room at the start, and everybody whom a script or a package can bring there.
Somebody else who comes nevertheless is not seen; the engine counts that. The same body in several casts is stored in each.

**Things:** the story's `Placed::model` is a part of the models file of the cast of the room it stands in. What has a part here is not in
the room's own mesh, neither its triangles nor, when it can be taken or switched off, its collision:

- things to take that have a use: weapons, ammunition, clothes, food and medicine, keys, notes, money. Clutter without a use stays part of the room;
- doors within a room (those that lead nowhere else);
- whatever is switched off at the start, follows something that is switched, or is moved, switched or taken away by a script;
- whatever a script gives another picture (`SwapTexture`): it has a part for each of its pictures, one after the other, its own first.

The first parts of every models file are the weapons that have a model, in the same order everywhere (`Weapon::part` in the story file): anybody may
hold any of them in any room. Barrels lie along x with the sights up y, clubs and blades along y. After them come the parts that are worn on hands, a right one and a left
one for each weapon that is gloves (`model.md`). Nodes that the game's file switches off by itself are in none of these parts, nor is the lit lamp of a mine; and
where a surface is there twice, once for each side, only the outer one is.

A part is the model in its own space: around its own origin, not turned, with the scale of what is placed already applied. The engine turns it by
`Placed::turn` (angles as the game stores them, in the order of `gamedata::turn`) and puts it at `Placed::at`. So two placed things of one kind and one
scale share a part; with another scale they do not. A door within a room is opened by turning it about its own z axis.

`fnvps2 opening` puts a person's pictures on one texture (256 x 128, for crowds 128 x 128) and those of the things on a few of 128 x 128, so
that a cast fits in the 400 KiB of graphics memory that a room leaves. More than 40 bodies are refused.

At most 64 of them are drawn at once, the nearest ones. Both files together must leave the engine 4 MiB of its 32.

**The player's own body** is not in any cast but in a file of its own, `MEnn.DAT`, a plain actor file (`actor.md`). nn is twice the place of the player's race
among those that can be chosen, plus 1 for a woman. The engine reads it when a room comes or the look changes and keeps one. Without the file there is no view from behind.
