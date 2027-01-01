# actor

Turns one person, animal or machine into a body for the console: fewer triangles and bones, one picture, a small head, clothes, and the movements. The program in it is called `fnvactor`, and it also draws what it made.

The heads of people come from the three nets in [`src/heads`](src/heads), which `headnet` makes.

## Running it

    cargo run --release -p actor --bin fnvactor -- --game GAME --list "doc"
    cargo run --release -p actor --bin fnvactor -- --game GAME --actor 00104E84 --out build/person.actor --preview build/person.png

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read. The first line finds people by a part of their name, the second makes one and draws it.

## Tests

    cargo test --release -p actor

Tests that need your copy of the game are marked `ignore` and do not run by themselves.

## Where to read on

- [`src/make.rs`](src/make.rs): how a body is put together
- [`src/reduce.rs`](src/reduce.rs): what is taken away
- [`src/judge.rs`](src/judge.rs): how the result is held against the game's model
- [format/actor.md](../../../format/actor.md): the file
