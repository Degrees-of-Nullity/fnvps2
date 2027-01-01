# format

The files on the disc, one page for each kind. They are the border between the converter and the engine: the two share nothing else. Each file carries a version and is checked when it is read.

| Page | File on the disc | Written by |
|---|---|---|
| [room.md](room.md) | `ROOMnn.DAT`: a place indoors | `room` |
| [land.md](land.md) | `LAND00.DAT`: the ground outdoors | `outdoors` |
| [shapes.md](shapes.md) | `TERRAIN.DAT`: the land as it is drawn | `shapesfile` |
| [cast.md](cast.md) | `CASTnn.DAT`: who and what can be in a place | `story`, `fnvps2` |
| [actor.md](actor.md) | bodies, in `CASTnn.DAT` and `MEnn.DAT` | `actor` |
| [under.md](under.md) | `UNDER.DAT`: bodies without some of their clothes | `story`, `fnvps2` |
| [model.md](model.md) | `MODELS.DAT`, and the things of a room | `room` |
| [ways.md](ways.md) | where one can walk, in `CASTnn.DAT` | `ways` |
| [story.md](story.md) | `STORY.DAT`: quests, talk, belongings, scripts | `story`, `gamedata` |
| [aim.md](aim.md) | the table for aimed fire, behind the story | `story`, `fnvps2` |
| [speech.md](speech.md) | `SPEECH.DAT`: spoken lines | `speech` |
| [acts.md](acts.md) | what people do with their hands while they talk | `actor` |
| [sounds.md](sounds.md) | `SOUNDS.DAT`: sounds and music | `bank`, `roomtool` |
| [loads.md](loads.md) | `LOADS.DAT`: loading pages and the world map | `roomtool` |
| [film.md](film.md) | the opening film, behind the end of `LOADS.DAT` | `film` |
| [style.md](style.md) | `STYLE.DAT`: how the menus look | `roomtool`, `fnvps2` |
| [font.md](font.md) | letters | `room` |
| [titles.md](titles.md) | `TITLES.DAT`: the pictures behind the title | `roomtool`, `fnvps2` |
| [packed.md](packed.md) | how most of these are packed | `pack` |
| [save.md](save.md) | a saved game on a memory card | the engine |

The crates are in [`converter/crates`](../converter/crates). How large each file is on the disc of version 0.1.0 is in [docs/architecture.md](../docs/architecture.md#what-is-on-the-disc).
