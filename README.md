# FNVPS2

The opening of Fallout: New Vegas on a PlayStation 2. You give the program your own PC copy of the game, and it makes a disc image for you.

This is an unofficial fan project. It is not affiliated with or endorsed by Bethesda, ZeniMax, Obsidian, Rockstar Games, Microsoft or Sony. No model, picture, sound or line of text from the game is in this repository or in the download. The disc image you make is full of them, so keep it to yourself.

It has only been tried in the emulator PCSX2. Nobody has run it on a real console yet, so nobody knows how fast it is there.

Download: [releases](https://github.com/Degrees-of-Nullity/fnvps2/releases). Trailer, and clips of how it looks: [the page of the project](https://degrees-of-nullity.github.io/fnvps2/).

## This was made with AI

Most of the code was written by AI agents (Claude, Gemini and GLM), and so were most of the documents. One person directed them and tried the results.

I could not have made this in nine days without AI. AI "learned" from people who made things by themselves, without their consent. If you still make things by yourself: respect, and thank you.

## What you can play

Version 0.1.0 goes from waking up at the doctor's house to the end of the fight for the town, and you can take either side. You can make your character, talk, trade, loot, pick locks, sneak, shoot, throw dynamite, and save to a memory card.

| | |
|---|---|
| ![The road into the town, with a wrecked truck and houses that fade into the haze](https://degrees-of-nullity.github.io/fnvps2/town.jpg) | ![A long shed behind a broken fence, cattle next to it, hills in the haze](https://degrees-of-nullity.github.io/fnvps2/farm.jpg) |
| ![The red schoolhouse behind a wire fence, mountains in the haze behind it](https://degrees-of-nullity.github.io/fnvps2/school.jpg) | ![A dry trail between rocks, with a windmill at its end](https://degrees-of-nullity.github.io/fnvps2/trail.jpg) |

Screenshots made from the player's own copy, in PCSX2. What they show belongs to Bethesda Softworks / ZeniMax Media.

It covers about 1% of the outdoor map. The prison and the road north are not in it. The full list of what is missing or different is in [docs/release.md](docs/release.md#what-is-not-there-or-not-right-yet).

![The part of the outdoor map that version 0.1.0 has, against all of it](docs/pictures/covered-0.1.0.svg)

## What you need

- Fallout: New Vegas for PC. The program only reads its folder. It can be in English, French, German, Italian or Spanish; only an English one from Steam has been tried.
- Windows 10 or 11, 64-bit, with 16 GB of memory and 4 GB of free disk space. 8 GB may be enough if everything else is closed, but nobody has tried.
- PCSX2 (2.8 is the version that was used), and the BIOS of your own console.
- One to two hours for the first disc on a PC with ten cores or more. With 16 cores it took 111 minutes while the PC was busy with other work as well; a slower PC needs longer. You can stop it and go on later. After that, a new disc takes a few minutes.

## Making the disc

1. Unpack the zip into a new folder, not into the game's.
2. Start `fnvps2.exe`. Windows may warn you that it does not know the program, because it is not signed. Click "More info", then "Run anyway".
3. Check that it found your game, choose how hard your PC may work, and press the button.
4. In PCSX2, choose System, Start File, and pick the image.

The first time you save, the game asks to format the memory card. Say yes. All buttons are in [docs/guide.md](docs/guide.md).

If you prefer a terminal, run `.\fnvps2 --help`. `.\fnvps2 demo kilnlight.iso` makes a small game of our own, set in a pottery workshop, which needs no copy of anything.

## When something breaks

[docs/troubleshooting.md](docs/troubleshooting.md) has the messages and problems that we know of. If yours is not there, [open an issue](https://github.com/Degrees-of-Nullity/fnvps2/issues). Do not attach the disc image or any file of the game.

## What is in this repository

| Folder | |
|---|---|
| [`converter`](converter) | The PC program, in Rust. It reads the game and writes files that a PS2 can use. |
| [`runtime`](runtime) | The PS2 engine, in C++ and VU1 assembly, written for this project. |
| [`format`](format) | What is in each kind of file on the disc. |
| [`tools`](tools) | Scripts that build the download, play the game by themselves in PCSX2 and check the results. |
| [`proofs`](proofs), [`fuzz`](fuzz) | TLA+ models, and tests that feed the engine damaged files. |
| [`docs`](docs) | The documents. [docs/README.md](docs/README.md) says which ones to read first. |

Each of these folders, and each part of the converter, has a page of its own that says what it does and how to run it.

Every rule that the game follows is written down with a number in [docs/invariants.md](docs/invariants.md), next to the test that asks for it or a note that nothing asks for it yet. Many of these rules come from NVForever, so they also show where we follow it. `python tools/trace.py page` turns them into a page that you can click through, from a wish to its rules, tests and faults. If testing is new to you, [docs/how-we-check.md](docs/how-we-check.md) explains with three examples why all this is here.

If you want to know how it works, start with [docs/architecture.md](docs/architecture.md). The tools for looking at people, rooms and the map are in [docs/tools.md](docs/tools.md). If you want to help, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Building it

You need git, [Rust](https://rustup.rs), a C++20 compiler and [ps2dev](https://github.com/ps2dev/ps2dev) v2.0.0, on Windows also [MSYS2](https://www.msys2.org).

    git submodule update --init --depth 1
    . tools/ps2env.sh && make -C runtime
    cargo run --release -p fnvps2 -- demo build/kilnlight.iso

On Windows, run the second line in the shell of MSYS2 and the other two in an ordinary terminal. Without ps2dev you can leave the second line out, take `kiln.elf` from the download of the release, and name it with `--engine`. The setup of ps2dev and MSYS2, and what to do if you downloaded the source as a zip, is in [docs/development.md](docs/development.md).

## Thanks

- Obsidian and Bethesda, for the game.
- LootJunkieAzza and [NVForever](https://github.com/LootJunkieAzza/NVForever), who worked out how it runs. The converter reads the game through their code.
- [ps2dev](https://github.com/ps2dev/ps2dev), for 25 years of free tools for a console discontinued almost 14 years ago.
- [PCSX2](https://pcsx2.net), in which everything here was tried.
- The team behind GTA: San Andreas, for inspiring me to work with the PS2.

None of them made this, asked for this or endorse this.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

As an additional permission under section 7 of the GNU General Public License, version 3, the engine in `runtime/` may be linked with ps2sdk, and the result may be given out. The engine contains no code of NVForever, only rules and numbers that NVForever worked out.

The licences of the font and of everything the programs are linked with are in [docs/licences.md](docs/licences.md).
