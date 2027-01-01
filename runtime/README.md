# runtime

The engine that runs on the PlayStation 2, in C++ with one program in the assembly of its vector unit. It was written for this project. It reads only the files described in [`format`](../format), never the game's own. Many of its rules and numbers were looked up in NVForever, but it contains no code from there: see [licences.md](../docs/licences.md).

| Folder | Holds | On the PC too |
|---|---|---|
| [`core`](core) | drawing lists, bodies and movement, collision, reading and checking files | yes |
| [`story`](story) | the rules: quests, talk, items, trade, locks, time | yes |
| [`play`](play) | the game: people, fights, menus and saves, joined with the story | yes |
| [`ee`](ee) | everything that touches the console: disc, controller, memory card, sound, graphics | no |
| [`vu1`](vu1) | the program that turns, lights and clips triangles | no |
| [`iop`](iop) | the sound driver, for the console's second processor | no |
| [`bench`](bench) | a disc of its own that measures a real console | no |

The first three are compiled for the PC as well, and that is where they are tested: by [corecheck](../converter/crates/corecheck), [storycheck](../converter/crates/storycheck) and [playcheck](../converter/crates/playcheck).

## Building it

You need ps2dev. [docs/development.md](../docs/development.md) says how to set it up.

    . tools/ps2env.sh && make -C runtime

This makes `build/runtime/kiln.elf`, and `kiln.sym` with its symbols.

## Where to begin

- `ee/main.cpp` starts everything, `ee/game.cpp` has the loop of a disc with a story.
- `play/play.h` is the whole game behind a few functions, and `play_step` moves it on by one picture.
- `story/story.h` is what the rest may ask of the story.
- `vu1/world.vsm` is explained in [docs/vu1.md](../docs/vu1.md).
- [docs/architecture.md](../docs/architecture.md#the-engine) goes through one picture from the controller to the screen.

What must always hold is in [docs/invariants.md](../docs/invariants.md).
