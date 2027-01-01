# pack

Packs files for the disc in blocks (LZ4), so that the console reads less and can begin anywhere in a file. The program in it is called `fnvpack`.

## Running it

    cargo run --release -p pack --bin fnvpack -- file my.dat my.packed
    cargo run --release -p pack --bin fnvpack -- back my.packed my.dat

## Tests

    cargo test --release -p pack

## Where to read on

- [`src/block.rs`](src/block.rs): one block, as small as the search finds it
- [format/packed.md](../../../format/packed.md): the file
- [docs/packing.md](../../../docs/packing.md): what was measured
