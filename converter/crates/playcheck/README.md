# playcheck

Plays the whole game on the PC, without an emulator. It compiles the engine (`runtime/core`, `story` and `play`) and gives it the files of a disc and somebody to press the buttons: a list of errands, a random player, or a test.

It draws nothing. What it knows is where everybody is, what the story came to, and whether a law was broken on the way.

## Running it

    cargo run --release -p playcheck --bin playcheck -- build/files tools/lesson.errands 6000

`build/files` is a folder made with `fnvps2 opening build/my.iso --files build/files`.

## Tests

    cargo test --release -p playcheck

This is the longest of the test suites. One part of it runs with, for instance, `--test blast`.

Tests that need your copy of the game are marked `ignore` and do not run by themselves.

## Where to read on

- [`src/playing.rs`](src/playing.rs): the game behind a few functions
- [`tests/`](tests): fights, menus, saving, walking and everything else that one can do
- `runtime/play/bot.h`: how a list of errands is written
- [docs/trial-run-laws.md](../../../docs/trial-run-laws.md): what is watched in every step
