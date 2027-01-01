# storytool

Makes the story file of the opening alone, in some seconds and without a whole disc, and compares how a story goes on our engine with how it goes on NVForever's.

## Running it

    cargo run --release -p storytool -- make GAME build/opening.story

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read. Without arguments it says how to compare.

## Tests

It has none of its own. What it makes is checked by the engine's reader each time, and the rules are tested in [storycheck](../storycheck).

## Where to read on

- [`src/replay.rs`](src/replay.rs): the same steps on both, and what is seen after each
- [docs/opening.md](../../../docs/opening.md): what was found that way
