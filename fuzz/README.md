# fuzz

Feeds damaged and made-up files to everything that reads one, and looks whether it crashes or reads outside its memory. What a run finds and is then corrected stays in [`kept`](kept) and is tried again each time.

    python fuzz/run.py 60 readers
    python fuzz/run.py again readers some-file

| Target | Is given |
|---|---|
| `readers` | files of the disc |
| `packed` | packed blocks |
| `save` | saved games |
| `hands` | presses of the buttons |
| `words` | the table of the words in the opening film |
| `packs` | packed files and disc images, to the code in Rust |
| `waves`, `sounds` | recordings, to the code in Rust |

The first five are the engine's C++ and need clang. Those in [`rust`](rust) need only cargo. `breaks.json` is a list of faults that are put in on purpose, to see whether they are found (`tools/breaks.py`).
