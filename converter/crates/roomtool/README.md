# roomtool

Makes disc images, draws rooms on the PC about as the console would, and makes what is our own in the demo: the workshop, its figures, its sounds and its letters. It is also where the files that every disc needs are written, such as the style of the menus and the icon of a save.

## Running it

    cargo run --release -p roomtool -- test-room build/kilnlight.room
    cargo run --release -p roomtool -- preview build/kilnlight.room build/kilnlight.png

This needs no game. Without arguments it lists all commands.

## Tests

    cargo test --release -p roomtool

## Where to read on

- [`src/disc.rs`](src/disc.rs): the files of a disc
- [`src/pottery.rs`](src/pottery.rs): a whole room made by code
- [format/style.md](../../../format/style.md), [format/titles.md](../../../format/titles.md), [format/loads.md](../../../format/loads.md): files that are written here
