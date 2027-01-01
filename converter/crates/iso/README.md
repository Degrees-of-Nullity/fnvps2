# iso

Writes the disc image: a minimal ISO 9660 file system with one folder, as a PS2 reads it. It uses no other crate.

## Tests

    cargo test --release -p iso

## Where to read on

- [`src/lib.rs`](src/lib.rs): all of it
- [`examples/swap.rs`](examples/swap.rs): puts another file in place of one on a finished image
- [`../roomtool/src/disc.rs`](../roomtool/src/disc.rs): which files go onto our discs
