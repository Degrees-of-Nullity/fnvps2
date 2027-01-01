# story

Story files: quests, talk, people, belongings and scripts, as the engine reads them. It has the records of the file, the small language that scripts are turned into, and the files that lie close to it, such as who and what can be in a room.

It does not know where a story comes from. `gamedata` fills one from the game, `kilnlight` fills one from nothing.

## Tests

    cargo test --release -p story

## Where to read on

- [`src/lib.rs`](src/lib.rs): the records. They must match `runtime/story/file.h`.
- [`src/code.rs`](src/code.rs): the language of scripts
- [`src/small.rs`](src/small.rs): a small story of our own that uses every rule once
- [format/story.md](../../../format/story.md): the file
