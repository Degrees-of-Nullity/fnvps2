# room

The room files of the engine, and the work that makes a model small enough for the console: fewer triangles, small pictures with few colours, batches cut by who can see them, and the grid of what is solid.

It knows nothing of any game. `convert`, `outdoors` and the demo all use it.

## Tests

    cargo test --release -p room

## Where to read on

- [`src/mesh.rs`](src/mesh.rs): how triangles are taken away
- [`src/visible.rs`](src/visible.rs): what can be seen from where
- [`src/file.rs`](src/file.rs) and [format/room.md](../../../format/room.md): the file
- [format/model.md](../../../format/model.md) and [format/font.md](../../../format/font.md): two smaller files that are written here
