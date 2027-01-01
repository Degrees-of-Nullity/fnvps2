# outdoors

The land outdoors. It makes `LAND00.DAT`, the ground that one stands on with its doors, light and sky, and it works out which things are seen from each spot and how finely they have to be drawn. `shapesfile` writes that second part into `TERRAIN.DAT`.

The program in it began as a way to measure what the outdoor world would cost a PS2, and still has those commands.

## Running it

    mkdir build/land
    cargo run --release -p outdoors -- --game GAME --out build/land --area "-18,0,-17,1" --only 1 land -71496 2856 90 LAND.dat

`GAME` is the folder of your copy, the one with `FalloutNV.exe` in it. It is only read. This makes one square of the land and took two minutes. What the numbers mean is in [docs/tools.md](../../../docs/tools.md#the-map).

## Tests

    cargo test --release -p outdoors

## Where to read on

- [docs/map.md](../../../docs/map.md): why the land is made like this
- [`src/pieces.rs`](src/pieces.rs): the ground in squares ([format/land.md](../../../format/land.md))
- [`src/pieces/shared.rs`](src/pieces/shared.rs): every shape once, and a list for each place
