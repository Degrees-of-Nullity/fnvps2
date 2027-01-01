# corecheck

Tests of `runtime/core`, the part of the engine that also compiles on the PC: drawing lists, movement, collision, reading files, unpacking. It has no program of its own.

## Tests

    cargo test --release -p corecheck

## Where to read on

- [`tests/`](tests): by subject
- [`src/lib.rs`](src/lib.rs): how the C++ is called from Rust
- [`runtime/core`](../../../runtime/core): the code that is tested
