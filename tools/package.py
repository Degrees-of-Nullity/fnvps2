#!/usr/bin/env python3
"""Makes build/release/fnvps2-<version>.zip for players: the tool, the engine, licences and a READ ME.

    python tools/package.py --source <address> [--engine kiln.elf] [--ps2sdk folder]
    python tools/package.py --trial ...            the same without an address, not to be given to anyone

Build the engine first (docs/development.md): one that is older than its sources is refused, and for a release
whatever is not committed. Nothing is published. The run fails if a file that is not expected, something of the
game, or a path of this PC would be in the zip.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "release"
TARGET = "x86_64-pc-windows-msvc"
DATE = (2026, 1, 1, 0, 0, 0)  # the same files give the same zip

READ_ME = """FNVPS2 {version}

Makes a disc image for the PlayStation 2 out of your own copy of Fallout: New Vegas for PC:
the opening of the game, from waking up at the doctor's to the end of the fight for the town,
on either side of it. It also makes a small demo of our own that needs no game.

It has been tried in the emulator PCSX2 only, never on a real console.

WHAT YOU NEED
- Your own copy of Fallout: New Vegas for PC, in English, French, German, Italian or Spanish.
  It has been tried with an English one from Steam only. Add-ons do no harm; they are not used.
- Windows 10 or 11, 64 bits, 16 GB of memory, and 4 GB of room on one drive. Making the disc takes
  up to about 5.5 GB of memory for itself. 8 GB in all may be enough if everything else is closed,
  but nobody has tried.
- PCSX2 (https://pcsx2.net; version 2.8 was used here) with the BIOS of your own console.

HOW TO MAKE THE GAME
1. Unpack all files of the download into one new folder, such as FNVPS2 at the top of a drive.
   Not into the game's folder, and do not start the program from inside the packed file.
2. Double-click fnvps2.exe. Windows may warn you that it does not know the program,
   because it is not signed. Click "More info", then "Run anyway".
3. A window opens. If it does not find your game by itself, choose the file FalloutNV.exe in the
   game's folder. In Steam: right-click the game, Manage, Browse local files.
4. "How hard may the PC work?" The work makes the PC warm, as a game does. "Gently" uses half of
   the processor and is right for most people. "Let me choose" gives you a slider.
   A notebook should be plugged in and stand where air reaches it from below.
5. "Make the disc", and wait. The first time it works for one to two hours, longer on an old PC,
   and says how far it is. The PC does not go to sleep by itself meanwhile, but closing the lid of
   a notebook stops the work. You can press "Stop" or close the window at any time: the next time
   it goes on from there, also with another choice in step 4.
6. When it says that your disc is ready, "Show the file" leads to it: a file that ends in .iso.
If you prefer a terminal, open one in this folder and type .\\fnvps2 (it asks the same questions
there) or .\\fnvps2 --help.

HOW TO PLAY IT IN PCSX2
1. Settings, BIOS: your console's. Settings, Controllers: a gamepad or keys. Settings, Memory
   Cards: a card in slot 1; PCSX2 has usually put one there already.
2. System, Start File: the disc image.
3. A new card is empty: the first time you save (START, Save) the game asks whether to format it.
   Choose Yes, the second line. That is asked once.
Save on the card, and not only with PCSX2's own save states: those may not work after an update.
The buttons are in HOW TO PLAY.txt. What is missing or not right yet is in NOT THERE YET.txt.

WHEN SOMETHING GOES WRONG
The program says in words what is wrong and what helps. Beyond that:
- "Missing" or "damaged" files of the game: in Steam, right-click the game, Properties, Installed
  Files, Verify integrity. In GOG Galaxy: Manage installation, Verify / Repair.
- With a mod manager or a mod list, give the folder with FalloutNV.exe in it. Mods that the manager
  keeps elsewhere are not used. Changed pictures or models inside the game's own Data folder are;
  if anything looks wrong or does not fit, try with a game that has no mods.
- A virus scanner may hold up an unknown program, or block it. Nothing in here goes to the internet.
- The image shows as about 4 GB, but takes about 0.7 GB on NTFS. Copied to another drive it
  can really take 4 GB. For the small kind, open a command window in this folder and type:
      .\\fnvps2 opening my.iso --inner-dvd

GOOD TO KNOW
- None of the game is in this download. The game's folder is only read, never changed.
- A disc image made from your game contains the game's data, and so does the folder fnvps2-cache
  beside it. They are for your personal use only. Do not share them. The demo contains nothing of
  the game.
- You can delete fnvps2-cache (about 1.2 GB) when you have your image. The next image then takes
  as long as the first one.
- To remove everything, delete this folder and what you made. Nothing is installed anywhere.
- A game saved with this version may not go on in a later one.
- For the command line: .\\fnvps2 --help

LICENCE
Free software, GPL-3.0-or-later, without any warranty: see LICENSE.txt, and the folder licences
for the work of others. {source}
Not affiliated with or endorsed by Bethesda Softworks, ZeniMax Media, Obsidian Entertainment,
Rockstar Games, Microsoft or Sony.
"""

ENGINE_NOTICE = """The engine, kiln.elf, is linked with:

- libraries and the modules sio2man and padman of ps2sdk, https://github.com/ps2dev/ps2sdk,
  Copyright 2001-2004, ps2dev, http://www.ps2dev.org. Licensed under the Academic Free License
  version 2.0: see ps2sdk.txt. The source is at that address. That the engine may be linked with
  it and given out is an additional permission under section 7 of the GPL, for what is our own in
  the engine: the README of the source code says it in full.
- the C library newlib: see newlib.txt.
- the runtime libraries of GCC, under the GPL version 3 (see LICENSE.txt) with the GCC Runtime
  Library Exception, https://www.gnu.org/licenses/gcc-exception-3.1.html.
"""

FONT_NOTICE = """The letters of the menus are made from the font IBM Plex Sans Condensed Medium,
https://github.com/IBM/plex, which is inside fnvps2.exe unchanged. Its licence:

"""


def plain(markdown, width=96):
    """A page of docs/ as a text for Notepad: no marks, tables as names with their words behind."""
    out, held = [], []

    def flush():
        if held: out.append(textwrap.fill(" ".join(held), width, subsequent_indent="  " if held[0].startswith("- ") else "", break_on_hyphens=False))
        held.clear()

    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", markdown).replace("**", "").replace("`", "")
    text = re.sub(r"(?<![*\w])\*(\S[^*\n]*)\*", r"\1", text)
    for name, there in {"release.md": "NOT THERE YET.txt", "guide.md": "HOW TO PLAY.txt"}.items(): text = text.replace(name, there)
    table = []
    for line in [*text.splitlines(), ""]:
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.startswith("|") else None
        if cells and not set("".join(cells)) <= set("-: "): table.append(cells)
        if cells: continue
        if table:
            first = min(max(len(r[0]) for r in table[1:]), 30)
            for name, *words in table[1:]:
                if len(name) > first: out.append(name)
                out.append(textwrap.fill(f"{name if len(name) <= first else '':<{first}}  {' '.join(words)}", width, subsequent_indent=" " * (first + 2)))
            table = []
        if not line.strip() or line.startswith(("#", "- ")): flush()
        if line.startswith("#"): out.append(line.lstrip("# ").upper())
        elif line.strip(): held.append(line.strip())
        elif out and out[-1]: out.append("")
    flush()
    return "\n".join(out).strip() + "\n"


def not_there(release):
    """The part of docs/release.md that is for players."""
    title = "## What is not there or not right yet"
    if title not in release: fail(f"docs/release.md has no part {title!r} any more")
    part = release[release.index(title):].split("\nThe steps one by one are in", 1)[0]  # the rest is for who works on it
    end = part.find("\n## ", 5)
    return plain(re.sub(r"\nFor players[.;][^\n]*\n", "\n", part if end < 0 else part[:end]))


def fail(why):
    sys.exit(f"package.py: {why}")


def output(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def build(cargo_home, sysroot):
    # No runtime library to install first, and no folder names of this PC in the program.
    flags = ["-Ctarget-feature=+crt-static", "-Cstrip=symbols", "-Clink-arg=/PDBALTPATH:%_PDB%"]
    flags += [f"--remap-path-prefix={a}={b}" for a, b in [(ROOT, "fnv-ps2"), (cargo_home, "cargo"), (sysroot, "rust")]]
    target = Path(os.environ.get("CARGO_TARGET_DIR", "build/target-fnvps2"))
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags), CARGO_TARGET_DIR=str(target))
    subprocess.run(["cargo", "build", "--release", "-p", "fnvps2", "--target", TARGET], cwd=ROOT, env=env, check=True)
    return ROOT / target / TARGET / "release" / "fnvps2.exe"


def linked():
    """The packages that end up in the program, each once."""
    meta = json.loads(output("cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo, seen = [i for i, p in packages.items() if p["name"] == "fnvps2"], set()
    while todo:
        i = todo.pop()
        if i not in seen:
            seen.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))


def notices(packages):
    own = [p for p in packages if p["source"] is None]
    if any(not p["license"].startswith("GPL-3.0") for p in own):
        fail("a package of this project or NVForever has another licence than the GPL")
    text = ["fnvps2.exe is linked with these packages. Their source is at https://crates.io.\n",
            "Parts named fnv-* are from NVForever, https://github.com/LootJunkieAzza/NVForever, GPL-3.0-or-later (LICENSE.txt).\n"]
    for p in (p for p in packages if p["source"]):
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[sc]e|copying|copyright|notice|unlicense)", f.name))
        text.append(f"\n{'=' * 78}\n{p['name']} {p['version']}\nLicence: {p['license']}\n")
        text += [f"\n--- {f.name}\n{f.read_text(encoding='utf-8', errors='replace').strip()}\n" for f in files]
        if p["name"] == "meshopt":
            # The library inside has its notice at the end of its header; the package has none.
            header = (folder / "vendor/src/meshoptimizer.h").read_text(encoding="utf-8")
            text.append("\n--- meshoptimizer, https://github.com/zeux/meshoptimizer\n" + header[header.rindex("/**"):].strip() + "\n")
        elif p["name"] == "qrcodegen" or p["license"] == "MPL-2.0" and not files:
            # The notice stands at the head of the source, and nowhere else; the MPL itself is with us.
            notice = re.match(r"/\*.*?\*/|(//[^\n]*\n)+", (folder / "src/lib.rs").read_text(encoding="utf-8"), re.S)
            if not notice or not re.search("Permission is hereby granted|Mozilla Public", notice[0]): fail(f"the source of {p['name']} does not begin with its licence any more")
            text.append(f"\n--- src/lib.rs\n{notice[0].strip()}\n" + ("(see mozilla.txt)\n" if "Mozilla" in notice[0] else ""))
        elif not files and p["license"] == "GPL-3.0-or-later":
            text.append(f"\n--- By {', '.join(re.sub(r' *<[^>]*>', '', a) for a in p['authors'])}, {p['repository']}: the same licence as this program's, in LICENSE.txt\n")
            if p["name"] == "infinitier_bik_decoder": text.append("\n" + (ROOT / "tools/licences/ffmpeg.txt").read_text(encoding="utf-8").strip() + "\n")
        elif not files:
            fail(f"{p['name']} {p['version']} has no licence file; add its notice here by hand")
    return "".join(text)


def check(files, private):
    """Nothing of the game, by name or content, no e-mail address in our own files, and no folder of this PC."""
    expected = {"fnvps2.exe", "kiln.elf", "READ ME.txt", "HOW TO PLAY.txt", "NOT THERE YET.txt", "LICENSE.txt"}
    third_party = {"licences/newlib.txt", "licences/rust-packages.txt", "licences/rust-library.html"}
    email = re.compile(rb"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
    email16 = re.compile(rb"(?:[A-Za-z0-9._%+-]\0)+@\0(?:[A-Za-z0-9.-]\0)+\.\0(?:[A-Za-z]\0){2,}")
    user_dir = re.compile(rb"[A-Za-z]:(?:\\+|/)Users(?:\\+|/)[^\\/\s\0\"']+", re.I)
    user_dir16 = re.compile(rb"[A-Za-z]\0:\0(?:\\\0+|/\0)U\0s\0e\0r\0s\0(?:\\\0+|/\0)(?:[^\\/\s\0\"']\0)+", re.I)
    for name, data in files.items():
        if name not in expected and not re.fullmatch(r"licences/[\w-]+\.(txt|html)", name):
            fail(f"{name} is not expected in the zip")
        start = {b"TES4": "a plugin", b"BSA\0": "an archive", b"DDS ": "a texture", b"ROOM": "a converted room", b"FNVPS2R1": "a kept room", b"OggS": "a sound", b"RIFF": "a sound"}
        for magic, what in start.items():
            if data.startswith(magic):
                fail(f"{name} is {what}")
        # A whole header, since the program itself knows the first words of each.
        inside = {
            "a model": rb"(Gamebryo|NetImmerse) File Format, Version [\d.]+\n....[\0\1]",
            "a texture": rb"DDS \x7c\0\0\0",
            "a plugin": rb"TES4.{20}HEDR",
            "an archive": rb"BSA\0\x68\0\0\0",
            "a converted room": rb"ROOM[\x01-\x03]\0\0\0",
            "a converted land file": rb"LAND[\x01-\x03]\0\0\0",
            "a story file": rb"STRY[\x01-\x7f]\0\0\0",
            "a cast file": rb"CAST[\x01-\x7f]\0\0\0",
            "a models file": rb"MODL[\x01-\x7f]\0\0\0",
            "a film": rb"(?:FILM|BIK[a-k])[\x01-\x7f]\0\0\0",
            "a disc image": rb"\x01CD001\x01\0(?!\0{8})",
        }
        for what, pattern in inside.items():
            if re.search(pattern, data, re.S):
                fail(f"{name} has {what} in it")
        if name not in third_party and (email.search(data) or email16.search(data)):
            fail(f"{name} has an e-mail address in it")
        if user_dir.search(data) or user_dir16.search(data):
            fail(f"{name} has a user folder path in it")
        for path in private:
            forms = {path, path.replace("\\", "/"), path.replace("\\", "\\\\")}
            if any(f.lower().encode(c) in data.lower() for f in forms for c in ("utf-8", "utf-16-le")):
                fail(f"{name} has the name of a folder of this PC in it")
    if not files["kiln.elf"].startswith(b"\x7fELF"): fail("kiln.elf is not the engine")
    # 1,100,700 bytes on 27-12-2026.
    if len(files["kiln.elf"]) > 3 << 19: fail("kiln.elf is far larger than the engine: is a room built in?")
    if not files["fnvps2.exe"].startswith(b"MZ") or len(files["fnvps2.exe"]) > 25 << 20: # 22,812,672 bytes on 31-12-2026
        fail("fnvps2.exe is not a program, or far too large")


def try_out(archive):
    """What a player would do: unpack it somewhere and make the demo."""
    with tempfile.TemporaryDirectory() as folder:
        with zipfile.ZipFile(archive) as z:
            z.extractall(folder)
        subprocess.run([Path(folder) / "fnvps2.exe", "demo", "demo.iso"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        if b"contains no data from Fallout" not in (Path(folder) / "demo.iso").read_bytes():
            fail("the demo made by the packed program lacks its text")


def fresh(engine, root=ROOT):
    """Fails if something that the engine is made from has changed since: the demo of an old one still works, and the player's own disc does not."""
    made = [word.rstrip(":") for d in engine.parent.glob("*.d") for word in d.read_text(encoding="utf-8").replace("\\\n", " ").split()]
    if not made: fail(f"beside {engine} is nothing that says what the engine was made from (*.d): build it here, see docs/development.md")
    runtime = root / "runtime"
    sources = {runtime / w for w in made if w.endswith((".cpp", ".h", ".def"))} | {runtime / "Makefile", *runtime.glob("vu1/*.vsm"), *runtime.glob("iop/*.c"), *runtime.glob("ee/*.S")}
    for f in sorted(f for f in sources if f.is_relative_to(runtime) and f.is_file()):
        if f.stat().st_mtime > engine.stat().st_mtime: fail(f"{f.relative_to(root).as_posix()} is newer than the engine: build it first, see docs/development.md")


def committed(root=ROOT):
    """Fails if a file differs from the commit: the source that the READ ME names would be another one."""
    changed = subprocess.run(["git", "-C", str(root), "status", "--porcelain", "--untracked-files=no", "--ignore-submodules=all"], check=True, capture_output=True, text=True, encoding="utf-8").stdout
    if changed: fail("a release is made of what is committed, and these files have changes:\n" + changed.rstrip())


def whence(source, trial):
    """What the READ ME says of the source code. Who gives out the program owes it."""
    if trial and not source: return "This is a trial package, not to be given to anyone: it does not say where its source code is."
    if not re.fullmatch(r"https://[^\s/]+/\S+", source or ""): fail("name the place of the source of this version with --source https://..., or make a package for trying out with --trial")
    return f"The source code: {source}"


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--engine", type=Path, default=ROOT / "build/runtime/kiln.elf")
    a.add_argument("--ps2sdk", type=Path, default=os.environ.get("PS2SDK"), help="for its licence (default: PS2SDK)")
    a.add_argument("--source", help="where the source of this version can be had; the GPL asks for it")
    a.add_argument("--trial", action="store_true", help="a package for trying out")
    a = a.parse_args()
    place = whence(a.source, a.trial)
    if not a.engine.is_file():
        fail(f"no engine at {a.engine}: build it first, see docs/development.md")
    fresh(a.engine)
    if not a.trial: committed()
    if not a.ps2sdk or not (a.ps2sdk / "LICENSE").is_file():
        fail("the licence of ps2sdk was not found: name its folder with --ps2sdk")
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    sysroot = Path(output("rustc", "--print", "sysroot").strip())
    exe = build(cargo_home, sysroot)
    packages = linked()
    version = next(p["version"] for p in packages if p["name"] == "fnvps2")
    text = lambda s: s.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8")
    read = lambda p: text(Path(p).read_text(encoding="utf-8", errors="replace"))
    files = {
        "fnvps2.exe": exe.read_bytes(),
        "kiln.elf": a.engine.read_bytes(),
        "READ ME.txt": text(READ_ME.format(version=version, source=place)),
        "HOW TO PLAY.txt": text(plain((ROOT / "docs/guide.md").read_text(encoding="utf-8"))),
        "NOT THERE YET.txt": text(not_there((ROOT / "docs/release.md").read_text(encoding="utf-8"))),
        "LICENSE.txt": read(ROOT / "LICENSE"),
        "licences/engine.txt": text(ENGINE_NOTICE),
        "licences/ps2sdk.txt": read(a.ps2sdk / "LICENSE"),
        "licences/newlib.txt": read(ROOT / "tools/licences/newlib.txt"),
        "licences/mozilla.txt": read(ROOT / "tools/licences/mozilla.txt"),
        "licences/font.txt": text(FONT_NOTICE) + read(ROOT / "assets/fonts/OFL.txt"),
        "licences/rust-packages.txt": text(notices(packages)),
        "licences/rust-library.html": (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_bytes(),
    }
    check(files, [str(p) for p in (Path.home(), ROOT, cargo_home, sysroot)])
    OUT.mkdir(parents=True, exist_ok=True)
    archive = OUT / f"fnvps2-{version}{'-trial' if a.trial else ''}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            info = zipfile.ZipInfo(f"{name}", DATE)
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, data)
    try_out(archive)
    print(f"{archive.relative_to(ROOT)}: {archive.stat().st_size / 2**20:.1f} MB, SHA-256 {hashlib.sha256(archive.read_bytes()).hexdigest()}")
    for name, data in files.items():
        print(f"  {len(data):>9}  {name}")


if __name__ == "__main__":
    main()
