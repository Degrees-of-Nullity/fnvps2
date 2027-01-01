# storycheck

Runs the engine's rules of play, the C++ in `runtime/story`, on the PC. Most of this crate is tests: quests, talk, trade, locks, time and scripts, each asked for what it has to do.

It also has `ask`, which looks at a story file and says what can never happen in it, for instance a stage that nothing leads to.

## Running it

    cargo run --release -p storycheck --bin ask -- build/opening.story tools/ask-judged.txt

The story file is one that `storytool` makes. The list names what was looked at and found to be right; what is not in it is told, and then the program ends with 1.

## Tests

    cargo test --release -p storycheck

## Where to read on

- [`tests/`](tests): the rules, by subject
- [docs/story-laws.md](../../../docs/story-laws.md): what `ask` asks
- [`runtime/story`](../../../runtime/story): the code that is tested
