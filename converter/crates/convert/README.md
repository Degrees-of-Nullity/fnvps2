# convert

Turns one place indoors into a room file: what is drawn, what is solid, and the light. The program in it is called `fnvroom`.

It takes the cell of the game from `gamedata` and gives it to `room`, which cuts it down to what the console can draw and writes the file.

## Running it

    cargo run --release -p convert --bin fnvroom -- --game GAME --cell 00103DF9 --out build/my.room

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read. Without `--cell` it lists rooms that are joined by doors. More in [docs/tools.md](../../../docs/tools.md#rooms).

## Tests

    cargo test --release -p convert

Tests that need your copy of the game are marked `ignore` and do not run by themselves.

## Where to read on

- [`src/lib.rs`](src/lib.rs): the way through one room
- [`src/light.rs`](src/light.rs): how bright a surface is
- [format/room.md](../../../format/room.md): the file
