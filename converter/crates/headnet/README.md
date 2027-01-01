# headnet

Finds the small heads that `actor` uses. All people in the game share one fine net of 1,211 points, so one good choice of points fits every face. This program looks for that choice over many people at once.

The three results lie in [`../actor/src/heads`](../actor/src/heads). They hold numbers of points and nothing of anybody's shape.

## Running it

    cargo run --release -p headnet -- --game GAME make far build/far.net
    cargo run --release -p headnet -- --game GAME head 00104E84 build/head.obj

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read. The first line takes some minutes and the whole processor.

## Tests

    cargo test --release -p headnet

Tests that need your copy of the game are marked `ignore` and do not run by themselves.

## Where to read on

- [`src/choose.rs`](src/choose.rs): what was asked of each of the three heads. Change the numbers here to try another one.
- [`src/search.rs`](src/search.rs): how the choice is made
- [docs/tools.md](../../../docs/tools.md#people-and-heads): looking at the heads in Blender
