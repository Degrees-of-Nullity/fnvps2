# fnvps2

The program that players get. It finds the game, asks a few questions in a window or a terminal, runs all the other crates one after another, and writes the disc image.

`src/opening.rs` has the eight steps that make the disc of the opening. What takes long is kept in a folder beside the image, so a run that was stopped goes on where it was.

## Running it

    cargo run --release -p fnvps2 -- --help
    cargo run --release -p fnvps2 -- demo build/kilnlight.iso
    cargo run --release -p fnvps2 -- opening build/my.iso

The demo needs no game. The last line takes one to two hours the first time. Started without arguments, the program asks what to do.

## Tests

    cargo test --release -p fnvps2

## Where to read on

- [`src/opening.rs`](src/opening.rs): the steps
- [`src/cache.rs`](src/cache.rs): what is kept, and when it is made again
- [`src/window.rs`](src/window.rs): the window
- [docs/architecture.md](../../../docs/architecture.md): which crate does which step
