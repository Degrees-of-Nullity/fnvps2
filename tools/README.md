# tools

Python scripts for building the download, checking the code and playing the game in PCSX2, and the lists that they use. They need Python 3.12 or newer. Each says at its beginning what it does and how it is called.

| For | Scripts |
|---|---|
| All checks at once | `check.py`. It calls most of the others |
| The documents | `check_bugs.py`, `trace.py`: does every fault, law and wish name what shows it? |
| The borders between the parts | `check_modules.py` |
| Commit messages, and that nothing private goes out | `check_messages.py` |
| Breaking code on purpose | `breaks.py`, `mutants.py`, `vu1_breaks.py`: does a test notice? |
| Playing in PCSX2 | `pcsx2ctl.py` starts it and presses keys; `playthrough.py`, `smoke.py`, `saves.py`, `tour.py`, `pad_check.py` and others use it |
| Cards and discs | `memcard.py`, `errands.py` |
| Sound and pictures | `sound_check.py`, `speech_check.py`, `flash.py`, `gsdump_stats.py` |
| What a picture costs | `cost.py`, `bench.py` |
| NVForever | `sync_nvforever.py` moves to a newer version, `sample.py` shows what changed by it, `beside.py` plays the same story on both |
| Giving it out | `package.py` makes the zip for players |

Files that end in `.errands` are lists for the player of code: what to do, one errand after another. How they are written is in `runtime/play/bot.h`.

The programs for looking at people, rooms and the map are in Rust. They and the scripts for PCSX2 are explained in [docs/tools.md](../docs/tools.md), and the checks in [docs/quality.md](../docs/quality.md).

    python tools/check.py quick
