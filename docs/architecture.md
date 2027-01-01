# How the parts fit together

There are two programs. `fnvps2` runs on the PC, reads the player's copy of the game and writes a disc image. `kiln.elf` is the engine on that disc and runs on the PlayStation 2. They share nothing but the files on the disc, and each kind of file is described in [`format`](../format).

```mermaid
flowchart LR
    game[("your copy of the game")] --> nv["NVForever's file readers"]
    nv --> gd["gamedata"]
    gd --> conv["convert, outdoors, shapesfile,<br>actor, story, speech, bank, film"]
    conv --> files["files of the disc"]
    files --> check["the engine's own readers,<br>run on the PC"]
    check --> iso["iso: the disc image"]
    iso --> elf["kiln.elf on the PS2"]
```

This page explains the way from left to right, then what the engine does with it, then the words that the other pages use. The rules about which part may know which other part are in [modules.md](modules.md).

## Making a disc

`fnvps2 opening my.iso` works in eight steps, all of them in `converter/crates/fnvps2/src/opening.rs`.

| Step | What happens | Crates that do it | Files on the disc |
|---|---|---|---|
| 1 | Picks the quests, talks, people and things of the opening and turns their scripts into small programs | `gamedata`, `story` | `STORY.DAT` |
| 2 | Turns rooms into triangles, small pictures, light and walls | `convert`, `room` | `ROOM00.DAT` and on |
| 3 | Cuts the land into squares: the ground that carries, the light on people, the sky | `outdoors` | `LAND00.DAT` |
| 4 | Works out what can be seen from each spot outdoors, and at which level of detail | `shapesfile`, `outdoors` | `TERRAIN.DAT` |
| 5 | Makes people, animals and things, and the player in everything there is to wear | `actor`, and `story` for the last | `CAST00.DAT` and on, `ME00.DAT` and on, `UNDER.DAT` |
| 6 | Packs voices, sounds and music | `speech`, `bank` | `SPEECH.DAT`, `SOUNDS.DAT` |
| 7 | Converts the first film | `film` | behind the end of `LOADS.DAT` |
| 8 | Lays all of it out on a disc | `iso`, `roomtool` | the image |

Between steps 6 and 7 come the smaller files: the look of the menus (`STYLE.DAT`), the loading pages and the world map (`LOADS.DAT`), and the pictures behind the title (`TITLES.DAT`).

Before the image is written, the engine's own readers look at the files. They are the same C++ that runs on the console, compiled for the PC. If one of them refuses a file, there is no image.

What takes long is kept in the folder `fnvps2-cache` beside the image. Each result there has a key made of the game's files, the options, the source code of the crates that made it, all libraries in their versions, and the compiler (`converter/crates/fnvps2/build.rs`). There are three such keys for the code: one for rooms and the ground, one for the land as it is drawn, and one for all the rest. A change in `actor` therefore makes the people again, which takes about half an hour, and leaves the land alone.

Only the crate `gamedata` knows NVForever, and `room`, `pack`, `iso`, `story` and `ways` know nothing about any game. That is how `kilnlight` can make a whole small game out of code with the same tools.

## What is on the disc

Sizes are those of the disc of version 0.1.0, unpacked.

| File | Holds | Size | Described in |
|---|---|---|---|
| `KILN_000.01` | the engine, `kiln.elf` | 1.3 MB | |
| `DISC.DAT` | the list of rooms, and whether to show 50 or 60 pictures a second | small | `converter/crates/roomtool/src/disc.rs` |
| `STORY.DAT` | quests, talks, items, scripts, and the table for aimed fire | 0.5 MB | [story.md](../format/story.md), [aim.md](../format/aim.md) |
| `ROOMnn.DAT` | a place indoors: what is drawn and what is solid | 1.5 to 6 MB | [room.md](../format/room.md) |
| `CASTnn.DAT` | who and what is in that place, and where one can walk | 0.8 to 8 MB | [cast.md](../format/cast.md), [actor.md](../format/actor.md), [ways.md](../format/ways.md) |
| `LAND00.DAT` | outdoors: the ground one stands on, doors, light, sky | 98 MB | [land.md](../format/land.md) |
| `TERRAIN.DAT` | outdoors: everything that is drawn | 41 MB | [shapes.md](../format/shapes.md) |
| `MEnn.DAT` | the player's body in every outfit there is to find, a file for each race and sex | 12 MB each | [actor.md](../format/actor.md) |
| `UNDER.DAT` | people who lost a coat, a hat or glasses | 15 MB | [under.md](../format/under.md) |
| `SPEECH.DAT` | all spoken lines, and what people do with their hands meanwhile | 58 MB | [speech.md](../format/speech.md), [acts.md](../format/acts.md) |
| `SOUNDS.DAT` | sounds and music | 86 MB | [sounds.md](../format/sounds.md) |
| `LOADS.DAT` | loading pages, the world map, the first film | 260 MB | [loads.md](../format/loads.md), [film.md](../format/film.md) |
| `STYLE.DAT` | letters, frames, colours and icons of the menus | 1.3 MB | [style.md](../format/style.md), [font.md](../format/font.md) |
| `TITLES.DAT` | pictures behind the title | 2.5 MB | [titles.md](../format/titles.md) |
| `MODELS.DAT` | the clay figures of the demo | small | [model.md](../format/model.md) |

Most of them are packed in blocks ([packed.md](../format/packed.md)). `fnvps2 opening my.iso --files some-folder` also writes them into a folder, unpacked, which is what the tools for looking at them want ([tools.md](tools.md)).

## The engine

| Folder | Holds | Knows the console |
|---|---|---|
| `runtime/core` | drawing lists, bodies and movement, collision, reading and checking files | no |
| `runtime/story` | the rules: quests, talk, items, trade, locks, time | no |
| `runtime/play` | the game: joins people, fights, menus and saves with the story | no |
| `runtime/ee` | disc, controller, memory card, sound, graphics | yes, the main processor |
| `runtime/vu1` | the program that turns and lights triangles | yes, the vector unit |
| `runtime/iop` | the sound driver | yes, the I/O processor |
| `runtime/bench` | a separate disc that measures a real console | yes |

A disc with a story runs the loop in `runtime/ee/game.cpp`, once for each picture:

1. The controller is read (`pad.cpp`).
2. `play::play_step` moves everything on by one step: the player, people, shots, the story. The story decides what should happen, for instance that a line is spoken, and `play` does it.
3. Outdoors, `shapeland_turn` and `pieces_turn` ask for the parts of the land that will be needed next.
4. The sounds of the moment are given to the sound processor.
5. `play::play_show` writes what is to be seen into a list, and `renderer_draw` turns that into commands for the graphics hardware.

The disc is read a little at a time beside all this, so walking on the land needs no loading page. Doors do, because a room replaces everything in memory.

The rules of play, the walking and the fights are plain C++ without any console in them. So the tests run them on the PC, and `playcheck` plays the whole opening there without an emulator: the shooting lesson takes eight seconds on the author's PC. The same list of errands is then played in PCSX2, and both must come to the same story.

## Where to start for a change

| To change | Look at |
|---|---|
| how people look | `converter/crates/actor`, heads in `actor/src/net.rs` and `headnet` |
| what is seen outdoors, and how fine | `converter/crates/outdoors/src/pieces`, `converter/crates/shapesfile`; [map.md](map.md) |
| how rooms look | `converter/crates/convert` |
| a button, a menu, a page | `runtime/play/menu*.cpp`; the words are there too |
| fighting | `runtime/play/fight.cpp`, `battle.h`; [fighters.md](fighters.md) |
| what a quest or script does | `converter/crates/gamedata/src/story`, `runtime/story`; [story.md](../format/story.md) |
| what is drawn and how | `runtime/ee/renderer.cpp`, `runtime/vu1/world.vsm`; [vu1.md](vu1.md) |
| which part of the game is on the disc | `Scope::opening()` in `converter/crates/gamedata/src/story/mod.rs` |
| the window of the PC program | `converter/crates/fnvps2/src/window.rs` |

## Words used in these pages

The documents were written during the work and use some words in a way of their own.

| Word | Means |
|---|---|
| actor | a body with bones and movements, of a person or an animal |
| bank | the sounds that are in the sound chip's memory at the moment |
| batch | up to 72 corners, 24 triangles, that go to the vector unit in one go |
| book | on the disc, the player's journal with its pages; in `shapesfile`, a folder that keeps what each place draws |
| cast | who and what is in a room besides the room itself |
| digest | a short number for everything that the story came to; two games with the same digest went the same way |
| dot | a pixel |
| errands | a list of orders for the player of code, such as "go there" or "say this": `tools/*.errands` |
| Kilnlight | the demo, a small game of our own in a pottery workshop. Its content is made by code, and it needs no copy of anything |
| late | a picture that took longer than a thirtieth of a second |
| law | a sentence that must always hold, with a number and a test: [invariants.md](invariants.md) |
| level | one of several versions of the same shape, from fine to coarse |
| look | a view in one direction from one spot |
| net | the triangles of a head that is drawn once and fits everybody |
| owner, author, user | the person who began the project and plays its discs |
| picture | one frame on the screen; in other places a texture |
| piece | a square of 2,048 units of the land in `LAND00.DAT` |
| place | a square of 512 units of the land with its own list of what to draw, in `TERRAIN.DAT`; also any room of the game |
| player of code, bot | the part of the engine that plays by itself in tests: `runtime/play/bot.h` |
| REQ | a wish of the owner, numbered: [requirements.md](requirements.md) |
| solids | what one bumps into or stands on |
| store | the memory for the parts of the land that are near |
| unit | the game's measure of length, about 1.4 cm |
