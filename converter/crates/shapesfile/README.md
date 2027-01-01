# shapesfile

Writes, checks and shows `TERRAIN.DAT`: the land as it is drawn, with every shape on the disc once and a list for each place of what is seen from there.

What `outdoors` found out is put into the file here, laid out so that the drive has little to seek. A finished file is read by the console's own reader, compiled for the PC, before it is used.

## Running it

    cargo run --release -p shapesfile -- show build/files/TERRAIN.DAT
    cargo run --release -p shapesfile -- check build/files/TERRAIN.DAT

`build/files` is a folder made with `fnvps2 opening build/my.iso --files build/files`.

## Tests

    cargo test --release -p shapesfile

## Where to read on

- [format/shapes.md](../../../format/shapes.md): the file, byte for byte
- [`src/layout.rs`](src/layout.rs): what lies where on the disc, and why
- [`examples/`](examples): small programs that each answer one question about the map, such as where one looks through the land. Each says at its beginning how it is used.
