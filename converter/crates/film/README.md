# film

Turns the opening film of the player's copy into one that the console's own decoder can play: MPEG-2 pictures, and sound for its sound chip. The encoder is written here, in Rust, so no other program is needed.

## Running it

    cargo run --release -p film -- bik GAME/Data/Video/FNVIntro.bik build/intro.film

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read.

## Tests

    cargo test --release -p film

## Where to read on

- [`src/mpeg2.rs`](src/mpeg2.rs): the encoder
- [`src/container.rs`](src/container.rs) and [format/film.md](../../../format/film.md): the file
- [`src/words.rs`](src/words.rs): how the subtitles find their time
