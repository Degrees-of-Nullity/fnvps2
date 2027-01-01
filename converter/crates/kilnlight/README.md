# kilnlight

Kilnlight, a small game of our own about a pottery, made by code from the first tile to the last word. The engine is tried and shown with it, and nothing of any other game is in it.

Most tests use its rooms, people and story, which is why they run without a copy of anything.

## Running it

    cargo run --release -p kilnlight -- build/tale.iso build/runtime/kiln.elf

`kiln.elf` is the engine ([runtime](../../../runtime)). This disc has the story. `fnvps2 demo` makes another, with the workshop and a fight alone.

## Tests

    cargo test --release -p kilnlight

## Where to read on

- [`src/tale.rs`](src/tale.rs): the story and where everything stands
- [`src/clay.rs`](src/clay.rs): the people and animals
- [`src/rats.rs`](src/rats.rs): the fight
