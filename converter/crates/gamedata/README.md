# gamedata

Reads the player's own copy of the game and gives what is in it to the other crates, in types of our own. It never writes into the game's folder.

It is the only crate that knows [NVForever](https://github.com/Forever-Engine/NVForever). When something changes there, the change ends here, so nothing public in this crate may have a type of NVForever in it.

`Game::open` opens the files. Six views of it read more, each once: `Records` (everything by its number), `Places` (what stands where), `People` (who looks how), `Tales` (quests, talk and scripts), `Voices` (what is said) and `Sounds` (who makes which noise).

## Tests

    cargo test --release -p gamedata

Tests that need your copy of the game are marked `ignore` and do not run by themselves.

## Where to read on

- [`src/lib.rs`](src/lib.rs): the views, and how files are named
- [`src/story/`](src/story): from the game's quests and scripts to a story file ([format/story.md](../../../format/story.md))
- [docs/modules.md](../../../docs/modules.md): the rules about NVForever, and how to move to a newer version of it
