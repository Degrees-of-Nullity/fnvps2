# converter

The PC side of the project, in Rust. It reads the player's own copy of the game and writes the files of a PS2 disc. None of it runs on the console.

    cargo run --release -p fnvps2 -- --help

Each folder in [`crates`](crates) is one part with a README of its own. In the order in which the game goes through them:

| Crate | Does |
|---|---|
| [gamedata](crates/gamedata) | reads the game. The only crate that knows NVForever |
| [convert](crates/convert) | a place indoors becomes a room file |
| [room](crates/room) | makes models and pictures small enough, and writes room files |
| [outdoors](crates/outdoors) | the land: the ground, and what is seen from where |
| [shapesfile](crates/shapesfile) | the land as it is drawn, as a file |
| [actor](crates/actor) | people, animals and machines |
| [headnet](crates/headnet) | finds the small heads that `actor` uses |
| [story](crates/story) | the files of quests, talk and scripts |
| [speech](crates/speech) | spoken lines |
| [bank](crates/bank) | sounds and music |
| [film](crates/film) | the opening film |
| [ways](crates/ways) | where people can walk |
| [pack](crates/pack) | packs the files |
| [iso](crates/iso) | writes the disc image |
| [fnvps2](crates/fnvps2) | runs all of the above: the program that players get |

And these are for checking, measuring, and for the demo:

| Crate | Does |
|---|---|
| [kilnlight](crates/kilnlight) | a small game of our own, made by code |
| [roomtool](crates/roomtool) | disc images, pictures of rooms, and the files of the demo |
| [corecheck](crates/corecheck) | tests of `runtime/core` |
| [storycheck](crates/storycheck) | tests of `runtime/story` |
| [playcheck](crates/playcheck) | plays the whole game on the PC |
| [storytool](crates/storytool) | compares a story with how it goes on NVForever |
| [survey](crates/survey) | counts what the game would cost a PS2 |

How they fit together is in [docs/architecture.md](../docs/architecture.md), which may know which in [docs/modules.md](../docs/modules.md), and what to install in [docs/development.md](../docs/development.md).
