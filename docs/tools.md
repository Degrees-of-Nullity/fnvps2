# The tools

Everything here runs from a terminal. There is no window for looking at models or the map yet, and no export for Blender except for heads. Both are planned for a later version.

Build them once:

    cargo build --release -p actor -p convert -p outdoors -p shapesfile -p roomtool -p headnet -p playcheck -p fnvps2

They are then in `target/release`. In the examples below `GAME` stands for the folder of your copy, the one with `FalloutNV.exe` in it, in quotation marks if it has spaces. It is only read. The examples are written for PowerShell on Windows and work in a shell on Linux as well. So that the tools are found by their names, say once where they are, in PowerShell:

    $env:PATH = "$PWD\target\release;$env:PATH"

or in a shell:

    PATH="$PWD/target/release:$PATH"

Most tools say what they can do when they are started without arguments. `fnvps2` opens its window or asks questions then, so use `fnvps2 --help`.

The disc is made from the base game alone. The tools here also read the add-ons that you have, except where a line says otherwise, so a person or a room can look different in them if an add-on changes it.

What these tools write is made from your game. Keep it in `build/`, which git ignores, and do not share it. Make the output folder first, because not every tool does it by itself.

## People and heads

`fnvactor` turns one person or animal into a body for the console and draws it:

    fnvactor --game GAME --list "doc"
    fnvactor --game GAME --actor 00104E84 --out build/person.actor --preview build/person.png

The first line finds the numbers of people whose name in the game's files has that text. The second takes about ten seconds and also prints what was made smaller: triangles, bones, how far the outline is from the game's. `--triangles`, `--bones` and `--sheet` change how much a body may have.

`headnet` is about the heads. All people in the game share one fine net of 2,294 triangles, so one good choice of its points fits every face. There are three such choices in `converter/crates/actor/src/heads`:

| File | Triangles | For |
|---|---|---|
| `talk.net` | 636 | whoever is talked to |
| `middle.net` | 404 | whoever is met |
| `far.net` | 190 | people outdoors, one of many |

`headnet` made them from the base game, and it makes them again:

    headnet --game GAME make far build/far.net

This took one and a half to two and a half minutes on a PC with 16 cores. It gives the files in the repository again, byte for byte: all three on that PC, and `far.net`, which was tried, on another one. To try another head, change the numbers in `converter/crates/headnet/src/choose.rs`, make the net, and put it in place of the old one. The nets hold numbers of points and nothing of anybody's shape.

It also writes heads as `.obj`, which Blender and other 3D programs open:

    headnet --game GAME head 00104E84 build/head.obj
    headnet --game GAME head 00104E84 build/head-636.obj converter/crates/actor/src/heads/talk.net
    headnet --game GAME head 00104E84 build/head-open.obj --mouth 1 --lids 1

The first is the head as the game has it, the second is made of the 636 triangles, the third has the mouth open and the eyes shut. Eyes, teeth and hair are things of their own and are not in the file. A changed `.obj` cannot be read back.

## Rooms

    fnvroom --game GAME
    fnvps2 list --game GAME "school"
    fnvroom --game GAME --cell 00103DF9 --out build/my.room
    roomtool info build/my.room
    roomtool preview build/my.room build/my.png 90 0

The first line lists rooms that are joined by doors, the second finds a room by a part of its name. The third converts it, the last draws it from where the player would come in, turned by 90 degrees. To walk around in it, put it on a disc:

    roomtool disc build/my.iso build/runtime/kiln.elf auto build/my.room

`roomtool test-room build/kilnlight.room` makes the workshop of the demo, which needs no game.

## The map

The land is on the disc twice. `LAND00.DAT` has what one stands on, `TERRAIN.DAT` has what one sees ([map.md](map.md)). `outdoors` makes the first kind and `shapesfile` the second.

One square of the land, drawn and solid, as a file of its own. This took two minutes:

    mkdir build/land
    outdoors --game GAME --out build/land --area "-18,0,-17,1" --only 1 land -71496 2856 90 LAND.dat
    outdoors --game GAME --out build/land look build/land/LAND.dat build/town.png "-71496,2856,90,0"

`--area` is in cells of 4,096 units: lowest x and y, highest x and y. The three numbers after `land` say where one begins and which way one looks. The name of the file is taken inside the folder of `--out`. `look` takes any number of places, each as x, y, direction and height of the look, and draws them side by side.

`look` on the `LAND00.DAT` of a finished disc shows nothing but sky, because on that disc the drawn land is in the other file.

What is in the other file, and whether the engine would take it:

    shapesfile show build/files/TERRAIN.DAT
    shapesfile check build/files/TERRAIN.DAT

`build/files` is a folder made with `fnvps2 opening build/my.iso --files build/files`.

To write such a file for a part of the map, here for the one place around the same spot:

    mkdir build/book
    shapesfile --game GAME --area "-18,0,-17,1" write build/book build/small.dat "-71496,2856" 300

This took 13 minutes for a single place on one PC and three and a half on another, nearly all of it for the coarser versions of the 1,721 models around it. More places in the same area add little to that.

How much of the map a disc has, as numbers and as the picture in the README:

    cargo run --release -p shapesfile --example covered -- GAME build/files 0.1.0 build/covered.svg

Other questions about the map, each a small program in `converter/crates/shapesfile/examples` that says at its beginning how it is used:

| Example | Answers |
|---|---|
| `feet` | does one stand on the ground that is drawn? |
| `pops` | what does the eye see change from one place to the next? With `holes`: from where the player can stand, where does one look through the land? |
| `eats` | what are the triangles spent on? |
| `parts` | what is a model made of? |
| `orders` | what does the order on the disc cost? |

`outdoors` has more commands of that kind: `cells`, `views`, `heavy`, `against`, `borders`.

## Playing on the PC

`playcheck` plays the files of a disc without an emulator, with the engine's own code and a list of errands:

    playcheck build/files tools/lesson.errands 6000

It prints how many errands were done and a digest of what the story came to. The number is the longest time in seconds of the game, not of the clock. The errands are explained in `runtime/play/bot.h`.

## Playing in PCSX2

These scripts start an emulator of their own with a profile in `build/`, so the settings, cards and saves of your own PCSX2 stay as they are. They run on Windows, and need a PCSX2 that was set up once: they read from `Documents/PCSX2` which BIOS it uses. If its folder is elsewhere, name it in the variable `PCSX2_USER_DATA`.

| Script | Does |
|---|---|
| `tools/pcsx2ctl.py` | starts PCSX2, presses keys, takes pictures |
| `tools/smoke.py` | walks about at random and looks whether the picture is steady |
| `tools/playthrough.py` | plays the errands of a disc and compares the end with `playcheck` |
| `tools/saves.py` | saves, breaks, and loads memory cards |
| `tools/errands.py` | gives a disc another list of errands |
| `tools/flash.py` | looks through a recorded film for single wrong pictures |

## Checks

`tools/check.py` runs all checks and prints a table ([quality.md](quality.md)). `tools/trace.py 24.6` says what hangs on law 24.6, and works the same for a wish, a file or a test. `tools/breaks.py` breaks the code on purpose to see whether a test notices. The commands are in [development.md](development.md).

## The download

`tools/package.py` puts together the zip for players. `tools/sync_nvforever.py` moves NVForever to a newer version if everything still works with it ([modules.md](modules.md)).
