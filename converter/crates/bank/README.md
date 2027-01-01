# bank

Makes `SOUNDS.DAT`: which thing makes which sound, which recordings fit into the sound memory and how good they can be, what is heard by itself in a place, and the music.

## Tests

    cargo test --release -p bank

## Where to read on

- [`src/choose.rs`](src/choose.rs): what goes into the memory, and in which quality
- [`src/names.rs`](src/names.rs): who makes which sound
- [format/sounds.md](../../../format/sounds.md): the file
