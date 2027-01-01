# Bodies of those who lost what they wore, version 1 (`UNDER.DAT`)

Whoever is robbed of a coat, a hat or glasses is drawn without it (`docs/invariants.md`, chapter 58). For each way to lack something there is a whole
actor file (`actor.md`), made as the dressed one is and on exactly its bones, with its movements. Little-endian. Written by
`converter/crates/story/src/under.rs`, read by `runtime/play/under.h`. A disc without this file draws everybody dressed.

| Offset | Type | Table (4,096 bytes, whatever is in it) |
|---|---|---|
| 0 | char[4] | `UNDR` |
| 4 | u32 | version, 1 |
| 8 | u32 | bytes of the file |
| 12 | u32 | number of bodies, at most 204 |
| 16 | 20 bytes each | the bodies |

| Offset | Type | One body |
|---|---|---|
| 0 | u16 | place: the number of the cast (`CASTnn.DAT`) whose body it stands in for |
| 2 | u16 | that body's number in the cast |
| 4 | u16[3] | what is not worn any more, as forms of the story file: from the chest, on the head, before the face. 0: nothing is missing there. Never all three 0 |
| 10 | u16 | 0 |
| 12 | u32 | first sector of its actor file, from the start of this file |
| 16 | u32 | bytes of it |

One coat, one hat and one pair of glasses are looked at, the first that somebody wears of each. A way is left out when the story does not give the thing
to everybody who has this body, for then nobody can lose it. Children and creatures have none.
