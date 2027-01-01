# Licences

The code and the documents of this repository are under the GNU General Public License, version 3 or later: [LICENSE](../LICENSE). This page lists everything by others that is in the repository or in the download.

## The permission for ps2sdk

The engine is linked with ps2sdk, whose licence, the Academic Free License 2.0, does not go together with the GPL by itself. So there is an additional permission under section 7 of the GPL, version 3: the engine in `runtime/` may be linked with ps2sdk, and the result may be given out.

We can give it because the code there is our own. Many rules and numbers of the engine come from NVForever, which worked them out from the original game, and comments say where. The code that applies them was written for this project. Before 0.1.0 we compared the engine with NVForever's sources to make sure of that. About a dozen functions followed theirs too closely, and they were written again by AI models that were given a description of the rule and neither version of the code. Please keep it so: look up a rule in NVForever, describe it, and write the code from the description.

For all other code of this repository it is the GPL alone. The programs for the PC use NVForever's code, and the GPL allows that.

## In the repository

| What | By | Licence | Where |
|---|---|---|---|
| NVForever, as a submodule, unchanged | LootJunkieAzza and others | GPL-3.0-or-later | `third_party/NVForever` |
| IBM Plex Sans Condensed Medium, the letters of the menus | IBM | SIL Open Font License 1.1 | `assets/fonts`, with [its licence](../assets/fonts/OFL.txt) |
| short sounds for the tests | made for this project | GPL-3.0-or-later | [fixtures.txt](../tools/licences/fixtures.txt) |

The file readers for the game and the names of its records come from NVForever. No code from other projects that study the game is used here.

## In the program for the PC, `fnvps2.exe`

- parts of NVForever, under the GPL
- a decoder for the first film that is a port of two files of FFmpeg, GPL-3.0-or-later: [the notice](../tools/licences/ffmpeg.txt)
- packages from crates.io, named with their versions in [Cargo.lock](../Cargo.lock), and the standard library of Rust; those under the Mozilla Public License are given out unchanged

## In the engine, `kiln.elf`

- libraries of [ps2sdk](https://github.com/ps2dev/ps2sdk) and its modules sio2man and padman, Academic Free License 2.0
- the C library newlib: [its notices](../tools/licences/newlib.txt)
- the runtime libraries of GCC, GPL version 3 with the [GCC Runtime Library Exception](https://www.gnu.org/licenses/gcc-exception-3.1.html)

`tools/package.py` puts the full texts of all of these into the folder `licences` of the download.

## The game

Fallout: New Vegas belongs to its owners. Nothing of it is in this repository or in the download. A disc image that you make contains the game's data, and our licence covers only our code. So the image is for you alone, and so is the folder `fnvps2-cache`.
