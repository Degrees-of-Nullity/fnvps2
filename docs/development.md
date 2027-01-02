# Building and checking

No game files, converted game data, disc images or console firmware belong in this repository.

How the parts fit together, and the words that these pages use, are in [architecture.md](architecture.md). The tools for looking at people, rooms and the map are in [tools.md](tools.md).

Many pages here are a diary of the work and stand as they were written. Letters like "Package L" are marks from the notes of those days, and `joined` was a branch; you need none of them to follow a page. "The trial file" was an early `TERRAIN.DAT`. Pictures, films and discs under `build/` are made on one's own PC and never committed. File names that end in `.rs` or `.md` and are not found here are mostly NVForever's.

## What you need

| | For | Notes |
|---|---|---|
| git | fetching NVForever | |
| [Rust](https://rustup.rs) | everything on the PC | the stable channel |
| a C++20 compiler | the tests and `fnvps2`, which run the engine's code on the PC | Windows: "Desktop development with C++" of the Visual Studio Build Tools, 2022 or 2026. Linux: `g++` |
| [ps2dev](https://github.com/ps2dev/ps2dev) v2.0.0 | the engine | |
| [MSYS2](https://www.msys2.org) | the engine, on Windows only | |
| Python 3.12 or newer | the tests and `tools/` | a few scripts need 3.14 and say so |
| [LLVM](https://releases.llvm.org) | `clang-tidy` and fuzzing | only for the full check |
| Java 17 or newer | the models in `proofs/tla` | only for the full check. TLC, Apalache and ESBMC are fetched by the scripts themselves |
| [PCSX2](https://pcsx2.net) | playing the disc, and the checks that play by themselves | |

On Windows, unpack ps2dev as a folder `ps2dev` at the top of a drive. The tools look on every drive for `ps2dev`, `msys64` and `PCSX2/pcsx2-qt.exe`. If yours are elsewhere, name them in the variables `PS2DEV`, `MSYS2` and `PCSX2_EXE`. Then put `make` and what its compiler needs into MSYS2 once, in the shell of MSYS2:

    pacman -S make mingw-w64-i686-mpc mingw-w64-i686-isl mingw-w64-i686-zstd mingw-w64-i686-libiconv mingw-w64-i686-libwinpthread

## The first build

In the folder of the repository:

    git submodule update --init --depth 1
    . tools/ps2env.sh && make -j4 -C runtime
    cargo run --release -p fnvps2 -- demo build/kilnlight.iso

1. The first line fetches NVForever. Nothing here builds without it. If you downloaded the source as a zip, this line does not work, because the zip has neither git nor NVForever. Take `nvforever-0.10.2-source.zip` from the page of the [release](https://github.com/Degrees-of-Nullity/fnvps2/releases) and unpack it into the folder `third_party`, so that there is a file `third_party/NVForever/Cargo.toml`.
2. The second makes the engine, `build/runtime/kiln.elf`. On Windows it is for the shell of MSYS2. If you only want to work on the PC program, you do not need ps2dev: leave this line out, take `kiln.elf` from the download of the release, and give its place with `--engine`. Otherwise the program says that the engine is missing.
3. The third makes the program for the PC, `target/release/fnvps2`, and with it the demo. It is for an ordinary terminal, as the first is, because the shell of MSYS2 does not find git and cargo by itself.

With your own copy of the game, `cargo run --release -p fnvps2 -- opening build/my.iso` then makes the disc of the opening.

## Kilnlight, the demo

An original pottery workshop, made by code, where walking clay figures attack in waves. In MSYS2, WSL or Linux with
ps2dev, build the engine as above; then, anywhere with Rust, the disc image:

    cargo run --release -p roomtool -- disc build/kilnlight.iso build/runtime/kiln.elf auto

Left stick or d-pad: move. Right stick: look. R1 or R2: fire. SQUARE: reload. SELECT: next room. START: time bars (upper: drawing,
lower: building, 10 pixels a millisecond; the white marks are 1/60 s and 1/30 s).

## Rooms and the opening

`fnvps2 opening <out.iso>` makes the disc of the game's opening: the story of the town where it begins, twelve places, who and what is in
them, and what they say. The first time it took **65 min** (16 cores, 31-12-2026; about 3 min cached; [the steps](#how-long-a-disc-takes)), more than half of it for the land outdoors: what can be
seen from where. What has not changed is taken from before. With `--details` it ends with a table of what each place takes of the
console's memory (always with `--files` or `--errands`). It writes no image when the engine would refuse a file. `--files <folder>` writes the disc's files there too.

Single rooms, step by step:

    cargo run --release -p convert --bin fnvroom -- --game "<install folder>" --cell <id> --out build/my.room
    cargo run --release -p roomtool -- disc build/my.iso build/runtime/kiln.elf auto build/my.room

Some interiors are joined by doors: the same program with `--game "<install folder>"` alone lists them, and with
`--cell <id> --rooms 8 --out build/set` it converts that room and those behind its doors into a folder. Put them all on one
disc, in the order of their names; CROSS opens the door ahead:

    cargo run --release -p roomtool -- disc build/set.iso build/runtime/kiln.elf auto build/set/*.room

The land outdoors is two files on the disc of the opening. `TERRAIN.DAT` is what is drawn of it, read while one walks (`format/shapes.md`, made by `converter/crates/shapesfile`). `LAND00.DAT` has the
ground that carries, the doors, the light on people and the sky, in pieces of which two are in memory (`format/land.md`). Alone, the second kind is still a land to walk on: roomtool puts it on a disc
beside the rooms, and then it is drawn from its pieces. This is the opening's town:

    cargo run --release -p outdoors -- --game "<install folder>" --out build/land --area -21,-15,-5,2 land -71496 2856 90 LAND.dat
    cargo run --release -p roomtool -- disc build/land.iso build/runtime/kiln.elf auto build/land/LAND.dat

The game folder is only read. The room and the image contain the game's data: they are for you alone,
do not share them.

## Survey

    cargo run --release -p survey -- --game "<install folder>"

Writes `cells.csv` and `problems.csv` in the folder `reports` (ignored by git). Add `--dlc`
for the add-ons.

What the numbers leave out:

- Triangles include the empty ones that join strips, so the real number can be half as large.
- Triangles are for a whole cell, before culling. The PS2 budget is a guess until measured.
- Actors, landscape and SpeedTree models are not counted.
- Objects in a worldspace's persistent cell are not assigned to their grid cell.
- Alternative states inside one mesh (such as damaged versions) may be counted together.
- Texture sizes assume 8-bit colour, at most 128 pixels a side, diffuse only, no mipmaps.

## Checks

They need Python 3.12 or newer. The first `check.py` puts pytest, hypothesis, ruff and ty into `build/tools` (from PyPI, `tools/requirements.txt`). It also needs clang-tidy:
[LLVM](https://releases.llvm.org) in its usual folder, or `CLANG` names its `bin`. A step whose program is missing counts as failed. The first run compiles all once more for clippy, in a folder of its own, and takes long. In a fresh clone `quick` tests no crate, for nothing has changed; `cargo test --release` tests all, and without `--release` it takes many times as long.

    python tools/check.py quick                                                 # before a commit; full: before a join (quality.md)
    python fuzz/run.py 600 hands                                                # ten minutes of one fuzz target; needs clang
    python tools/breaks.py fuzz/breaks.json                                     # breaks the engine on purpose; do the tests notice?
    cargo test --release
    python tools/test_world_vsm.py
    cargo run --release -p roomtool -- test-room build/kilnlight.room 9
    python tools/smoke.py build/kilnlight.iso build/kilnlight.room 20           # sticks at random: a steady picture, nobody leaves the room
    cargo run --release -p kilnlight -- build/tale.iso build/runtime/kiln.elf   # Kilnlight with its story; the disc above is its workshop alone
    python tools/playthrough.py build/tale.iso - 300                            # the errands of that story, with its fights
    python tools/pad_check.py build/tale.iso                                    # real keys: sticks, jump, book, pause
    cargo run --release -p speech -- --babble 8 --out build/babble.dat    # made-up speech; add it to a disc of two rooms or more
    python tools/speech_check.py build/my.iso

    python tools/tour.py build/set.iso build/set/*.room
    python tools/playthrough.py build/opening.iso <digest> 1500                 # the errands on that disc; the digest is what playcheck prints on the PC
    python tools/chance.py <disc folder> tools/town.errands <digest>             # long lists: is the console's digest one of those that the PC comes to?
    python tools/land_walk.py build/land.iso build/land/LAND.dat 45 1 --door    # over the land outdoors, from square to square

    python tools/trace.py                                                       # does every law, wish and test say what it has to? (a step of check.py)
    python tools/trace.py 24.6                                                  # what hangs on this law; the same with REQ-10, a file, a test, a commit
    python tools/trace.py page                                                  # the whole of it as a page to click through: build/trace/index.html

All that take an image run it in PCSX2 on Windows. Nothing has run on a console yet, so there are no speed
figures: PCSX2's are not reliable. What is planned next is in `roadmap.md`, what a frame should cost in
`cost-model.md`, what must always hold in `invariants.md`.

### What a new law, test, wish or fault has to say
`tools/trace.py` reads the links where they are written; there is no second list. `check.py quick` refuses a branch in which one of these is missing or names something that is not there.

| New | It says | Refused without it |
|---|---|---|
| law, a row of the Summary in `invariants.md` | its status, and in the same row ``Test: `name` `` for each test, list or program that asks for it, not for its neighbour | yes; a test that is `ignore`d does not count |
| | ``Not asked: ...`` before that, when the law says more than its tests ask | no program can know; the reader of the branch asks |
| | ``undone: why`` instead, while nothing asks for it | yes |
| test of a law | the law's number at the beginning of the comment right above it: `/// 24.6: what it asks` | no; it is then shown as a test without a law |
| wish, a row of `requirements.md` | the laws without which it is not fulfilled; or `none`, and then what shows it: a test, a tool, `By eye:`, `Owner:`, `Nothing yet:` | yes |
| | in **Design**, one or more backticked paths in `docs/` or `format/` (with optional `#heading` checked against the file) | yes; older wishes on `DESIGN_GRACE` may say `none` until filled |
| | in **Formal**, one or more backticked paths in `proofs/` (or `tools/test_world_vsm.py`), or `No model: <reason>` saying why | yes; older wishes on `FORMAL_GRACE` may say `none` until filled |
| fault, a row of `bugs.md` | ``Test: `name` ``, or `No test: why` | yes, by `check_bugs.py` |
| sentence that the Vietnamese page shows (`python tools/trace.py page vi`) | its line in `tools/trace.vi` (`python tools/trace.py vi` prints those that lack one) | no; that page shows the English one |

## The download

    python tools/package.py --source https://...

This puts together the zip for players in `build/release`, on Windows. The address is where the source of this version can be had, which the GPL asks for. `--ps2sdk <ps2dev>/ps2sdk` names the folder with the licence of ps2sdk if `PS2SDK` is not set, and `--trial` makes a package for trying out, without an address. It refuses an engine that is older than its sources, anything that is not committed, and anything that looks like game data or a private path.

## How long a disc takes

Without any kept file, on 31 December (no `--jobs`, an empty cache, looked at every 2 seconds) on a PC with 16 cores, 24 threads and 51 GB of free memory:

| Step | Time | Working set, most | Private memory, most |
|---|---|---|---|
| 1 to 2, the story and the rooms | 24 s | 1,053 MiB | 827 MiB |
| 3, the land | 29 min 30 s | 4,512 MiB | 4,557 MiB |
| 4, the land as one sees it | 9 min 33 s | 4,511 MiB | 7,841 MiB |
| 5, people, things and clothes | 23 min 20 s | 5,221 MiB | 5,516 MiB |
| 6 to 8, sounds, the film, the image | 2 min 24 s | 4,460 MiB | 4,587 MiB |
| all | **65.2 min** | **5,250 MiB** | **7,996 MiB** |

- The image was the same, byte for byte, as the one made on another PC (10 cores, 16 threads) from the same copy of the game.
- Again on 31 December, on the same PC with `--threads 12` and beside its tests: 97 min, 3,944 MiB working set and 5,628 MiB private at the most, 8.4 cores on average and never more than 12. This image, too, was the same as the one of the other PC.
- Step 4, and since a change after this measurement the people outdoors in step 5, take fewer threads when less memory is free: with 2,660 MiB free the program took 2,740 MiB at the most in step 5 instead of 5,185. Steps 3 and 6 do not: count on about 5.5 GB for the program alone.
- Step 3 alone with 8 threads, on the same PC while it did other work: 46 min, 3,679 MiB working set and 3,551 MiB private at the most. The memory grows by about 7 MiB with each piece of the land that is done, whatever the threads; we guess, and have not tried, that it is the simpler forms of the pieces, which are all kept.
- Cache kept: 1,121 MiB in 1,339 files. With it, the next image takes about three minutes.
- Not measured: a PC with 8 GB of memory, and one with fewer than ten cores. An earlier version took 1 h 20 min with `--jobs 6` on the PC with ten cores.

## The same disc from the same game

`fnvps2 opening` calls `open_base` (`converter/crates/gamedata/src/open.rs`), so it reads only the archives of the base game and ignores add-ons. With them, 15 pieces of the land came out different, because one picture is in a later archive too. Two PCs with the same copy of the game make the same image, byte for byte.

## The window that makes the disc
Players without a command line run the disc builder through a thin Win32 interface (`converter/crates/fnvps2/src/window_shown.rs`) that spawns this same binary with `fnvps2 opening` as a child process, so discs built from the window match command-line builds byte for byte. On Windows, `window_shown.rs` keeps the child inside a Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so stopping or closing the window terminates worker threads cleanly.

All non-GUI rules live in platform-independent modules tested on both Linux and Windows:

- `window.rs`: `command` builds the `opening --game ... [--threads N] <out>` invocation. `Heard` parses child stdout lines against the eight `SHARES` weights (`[(3, 1), (3, 1), (452, 1), (147, 1), (358, 2), (25, 1), (6, 1), (6, 1)]`, summing to 1,000 thousandths). `step` rejects out-of-range indices (`1 <= n <= of <= SHARES.len()`), `counted` bounds percentages to `<= 100`, lines after `Ready after ` no longer change progress, and `far` never decreases.
- `pc.rs`: `Pace` (`Gently`, `Fast`, `Threads(n)`) maps to `--threads` (`None` when using all cores). `Pc::now` and `Pc::warnings` check battery status and memory borders (`NEEDS = 6 GiB`, `ENOUGH = 5 GiB`), and `Busy::since` computes processor busy percent.
- `find.rs`, `output.rs`, `cache.rs`: game discovery (`installed`, `check`), keeping outputs outside the game folder (`outside_game`), checking free space and atomic writes (`prepare`, `room_for`, `write_planned`), and locking/reusing cached parts (`place`, `hold`, `Cache::open`) so stopping with one pace and resuming with another reuses the same cache.

