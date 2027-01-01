# speech

Packs spoken lines into `SPEECH.DAT`, in the format that the sound chip of the PS2 plays by itself. It also reads MP3, Ogg Vorbis and WAV, which `bank` uses for sounds and music.

## Running it

    cargo run --release -p speech -- --babble 8 --out build/babble.dat

This needs no game. Without arguments it lists what else it can do.

## Tests

    cargo test --release -p speech

## Where to read on

- [`src/clip.rs`](src/clip.rs) and [format/speech.md](../../../format/speech.md): the file
- [`src/babble.rs`](src/babble.rs): made-up speech for tests, in a language that does not exist
- [docs/sound.md](../../../docs/sound.md)
