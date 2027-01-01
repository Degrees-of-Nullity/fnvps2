# survey

Counts what the game's files would cost a PS2: triangles and pictures for each place, and how much speech, music and film there is. It was the first program of the project, and answers how large the rest of the game is.

It prints and writes names from the game's files, so its reports stay on your PC.

## Running it

    cargo run --release -p survey -- --game GAME

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read.

## Tests

    cargo test --release -p survey

## Where to read on

- [`src/budget.rs`](src/budget.rs): the limits that it counts against. They were guesses, made before anything was drawn.
- [docs/whole-game.md](../../../docs/whole-game.md): what came of it
