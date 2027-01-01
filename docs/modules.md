# Modules

Design goal (2026-12-23): parts that can be replaced, and code of others as git submodules that can follow their
updates. `tools/check_modules.py` checks the rules marked (C); `cargo test` runs it (it needs Python).

```
the player's copy --> gamedata --> convert, actor, outdoors, story, speech, bank --> files --> engine
                       |                                                      (format/*.md)
                third_party/NVForever
```

## Rules
1. **Code of others lives in `third_party/`** as a submodule, pinned to a commit, and is never changed there.
2. (C) **One crate knows it.** Only `converter/crates/gamedata` depends on `third_party/NVForever`, and none of its public
   items has a type from there. It gives the others types of our own. When NVForever changes, only `gamedata` changes.
   NVForever is taken as right about how the original behaves (decided on 2026-12-24). Where it turns out wrong, the correction is ours, in `gamedata` or
   in the engine, with a test that says why we differ, so that a newer NVForever does not bring the fault back.
3. **The files are the border between converter and engine.** Each is described in `format/`, carries a version, and is checked
   when it is read. The engine knows neither the game nor NVForever.
4. (C) **`runtime/core`, `runtime/story` and `runtime/play` know no console.** They are compiled for the PC too, where they are
   tested. They include only standard headers and each other's. `runtime/ee` is the only place with PS2 headers (and `runtime/bench`, the
   disc that measures a console), `runtime/iop` and `runtime/vu1` the only code for the other processors.
   No two `.cpp` of `ee`, `core`, `story` and `play` have the same name: the console's objects lie in one folder.
5. (C) **`story` does not know drawing or sound.** It says what should happen (a line is spoken, a menu opens) and is told
   what did. `play` joins it with rooms, people and menus, and `ee` with the console. Which headers of `core` it may use is a list in `tools/check_modules.py`.
6. Content of our own (`roomtool`) uses the same files, so each part can be tested without the game.

## gamedata
`Game::open` opens the files: `bytes`, `picture`, `model`, `skeleton`, `motion`. Some views of it are made once and kept,
because making one takes up to some seconds: `places()` what stands where, `people()` who looks how, `records()` everything by
number and scripts, `sounds()` who makes which noise. A new part of the game gets a module by subject there (`src/lib.rs` lists them), with what its callers need and no more.

- It reads, the callers decide: how a shape blends is read there, that a room file cannot show it is decided in `convert`.
- Where something of NVForever is kept inside one of our types (keys of an animation, looks of a person), the field is private.
- `gamedata::VERSION` changes with every change of the reading; `fnvps2` makes the rooms it kept again then. A crate of
  NVForever that `gamedata` begins to use belongs into the list in its `build.rs`.
- Names that come from NVForever as text (parts of a body, fields of a record) are not checked by the compiler; the sample does.

## Following NVForever
`python tools/sync_nvforever.py [commit]` fetches the newest version (or that commit) into the submodule, builds, runs all tests,
and converts a fixed sample from the player's copy (`tools/sample.py`) if there is one. If anything fails or a result differs, the
old commit is put back and the reason printed; `--accept` takes the new results. Otherwise the new pin is left to be committed.
The results of before must be from our present code: after a change of the converter run `tools/sample.py --new` first, or that
change is taken for NVForever's.
Not from a working copy whose `third_party/NVForever` is a link to another's; it says so.

Tried on 2026-12-23: `80e5141` to `5b7358c` needed nothing, but touched no crate that we use. Against versions 4, 10 and 16 days
older, 1, 6 and 6 names did not fit, all in `gamedata`. A renamed function and a silently changed order of corners were both refused.
