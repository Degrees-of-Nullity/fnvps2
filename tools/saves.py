#!/usr/bin/env python3
"""Saves in PCSX2: on cards that memcard.py makes and reads, so that what the engine says is compared with what is there. Also: a game goes on from
its save after the console was off, and comes to the same end as on the PC without a save.

  saves.py <image.iso> <playcheck.exe> <folder with the files of that disc> [case ...]     Kilnlight's disc: all cases but the last two
  saves.py <image.iso> <playcheck.exe> <folder> opening outdoors                           the disc of tools/opening.errands
"""
import re, struct, subprocess, sys, time, zlib
from pathlib import Path

import errands, memcard, smoke

OUT = smoke.ROOT / "build/saves"
CARDS = smoke.ctlmod.PROFILE / "PCSX2/memcards"
VERSION = int(re.search(r"SAVE_VERSION = (\d+)", (smoke.ROOT / "runtime/play/save.h").read_text(encoding="utf8"))[1])
NEWS = ("nothing looking saving loading formatting ready listed saved loaded no_card other_card not_formatted empty full no_save failed gone no_format damaged other_version").split()  # CardNews, runtime/play/keeper.h
# The tale (kilnlight's tale.rs), where nobody talks between the two parts.
FIRST = ["use a", "answer 2b", "answer 2a", "stage 1e 10", "go 19", "use 16"]
REST = ["use 15", "use 16", "stage 1e 30", "use a", "wait 40"]
AGAIN = ["save"] * 25
SAVED_AFTER = 4   # errands of the opening: before the attributes are chosen
SAVED_OUTSIDE = 15 # errands of the walk: on the road through the town, where the land comes in pieces


def card(n, *room, content=None):
    path = CARDS / f"Mcd00{n}.ps2"
    path.parent.mkdir(parents=True, exist_ok=True)
    for last in [False] * 40 + [True]:
        try: path.write_bytes(content or memcard.empty(*room)); break
        except PermissionError: # Windows lets go of it some time after the emulator has ended
            if last: raise
            time.sleep(0.25)
    return path


def play(tools, name, what, *settings, seconds=150):
    """Does these errands. What the engine reported at the end."""
    (OUT / f"{name}.txt").write_text("\n".join(what))
    image = OUT / f"{name}.iso"
    errands.put(tools[1], tools[0], OUT / f"{name}.txt", image)
    smoke.ctl("start", smoke.as_dvd(image), *settings)
    try:
        smoke.wait_start()
        time.sleep(1)
        smoke.write(bot=1)
        start = time.time()
        while time.time() - start < seconds:
            time.sleep(0.2)
            r = {n: smoke.value(n, w) for n, w in zip(smoke.NAMES, smoke.ctlmod.peek(smoke.base, len(smoke.NAMES)))}
            if r["stopped"] or r["errand"] == r["errands"]: break
        time.sleep(0.5)
        r = {n: smoke.value(n, w) for n, w in zip(smoke.NAMES, smoke.ctlmod.peek(smoke.base, len(smoke.NAMES)))}
        print("   ", smoke.ctl("snap").strip())
    finally: smoke.ctl("stop")
    r["said"] = NEWS[r["card"]]
    print(f"{name}: {r['errand']} of {r['errands']} errands, said {r['said']}; saved {r['saves']} times, loaded {r['loads']} times; "
          f"{r['save_bytes']} bytes put together in {r['save_us']} us; late {r['late']}, longest {r['longest']}, {r['free_kib']} KiB free, {time.time() - start:.0f} s", flush=True)
    image.unlink()
    return r


def on_the_pc(tools, what):
    (OUT / "plain.txt").write_text("\n".join(what))
    done = subprocess.run([tools[1], tools[2], OUT / "plain.txt", "2400"], capture_output=True, text=True, check=False)
    digest = re.search(r"digest ([0-9a-f]{8})", done.stdout)
    if done.returncode or not digest: sys.exit(f"FAILED: on the PC the errands did not reach their end: {(done.stdout + done.stderr).strip()[-300:]}")
    return int(digest[1], 16)


def twice(tools, name, first, rest, seconds=150):
    """Saves after the first part, plays on for a moment, saves again; after a new start it loads and does the rest."""
    c = card(1)
    a = play(tools, name + "1", first + ["save", *rest[:1], "save"], seconds=seconds)
    good, files, wrong = there(c)
    b = play(tools, name + "2", ["load"] + rest[1:], seconds=seconds)
    digest = on_the_pc(tools, first + rest)
    print(f"    the PC came to {digest:08x} without a save, the console to {b['digest']:08x} with one")
    return a["saves"] == 2 and sorted(good) == [1, 2] and not wrong and len(files) == 4 and b["loads"] == 1 and b["said"] == "loaded" and b["digest"] == digest


def there(path):
    """The good saves of a card by number, all its files, and what is wrong with it."""
    c = memcard.Card(path)
    files, wrong = dict(c.files()), list(c.wrong)
    free, lost = c.room()
    if lost: wrong.append(f"{len(lost)} clusters belong to nothing")
    good = {}
    for name, d in files.items():
        if not re.fullmatch(r"KILN[0-9A-F]{8}/save[01]", name): continue
        magic, version, total, size, serial = struct.unpack_from("<4s4I", d)
        if (magic, version) == (b"SAVE", VERSION) and size == len(d) and total == zlib.crc32(d[12:]): good[serial] = d
        else: wrong.append(f"{name} is not good")
    print(f"    on the card: { {n: len(d) for n, d in files.items()} }, good saves {sorted(good)}, {free} KiB free{', WRONG: ' + '; '.join(wrong) if wrong else ''}")
    return good, files, wrong


def tale(tools):
    return twice(tools, "tale", FIRST, REST)


def listed(tools, name, after):
    lines = [l.split("#")[0].strip() for l in open(smoke.ROOT / f"tools/{name}.errands", encoding="utf8")]
    lines = [l for l in lines if l]
    return twice(tools, name, lines[:after], lines[after:], seconds=600)


def opening(tools): return listed(tools, "opening", SAVED_AFTER)
def outdoors(tools): return listed(tools, "walk", SAVED_OUTSIDE)


def no_card(tools):
    r = play(tools, "no_card", ["save"], "Slot1_Enable=false", "Slot2_Enable=false")
    return r["said"] == "no_card" and r["saves"] == 0


RAW = b"\xff" * 8650752  # as PCSX2 makes it


def untouched(tools, name, content, said):
    """Asked to save there, the engine says this, and not one byte of the card has changed."""
    for n in (1, 2): card(n, content=content)
    r = play(tools, name, ["save"])
    return r["said"] == said and r["saves"] == 0 and all((CARDS / f"Mcd00{n}.ps2").read_bytes() == content for n in (1, 2))


def raw(tools): return untouched(tools, "raw", RAW, "empty")


def somethings(tools):
    """Not formatted any more, for its first page is lost: but there are files on it."""
    twice_there = CARDS / "Mcd001.ps2"
    card(1)
    r = play(tools, "somethings1", ["save"], "Slot2_Enable=false")
    lost = b"\xff" * 528 + twice_there.read_bytes()[528:]
    return r["said"] == "saved" and untouched(tools, "somethings2", lost, "not_formatted")


def first_playstation(tools): return untouched(tools, "first_playstation", bytes(131072), "other_card")


def new(tools, name="new", content=RAW):
    """Formatted after a yes, and what the driver has written is a sound card with the save on it; the next start finds it."""
    c = card(1, content=content)
    r = play(tools, name, ["save new"], "Slot2_Enable=false")
    good, files, wrong = there(c)
    after = play(tools, name + "2", ["load"], "Slot2_Enable=false")
    return r["said"] == "saved" and sorted(good) == [1] and len(files) == 3 and not wrong and after["said"] == "loaded"


def half_formatted(tools):
    """The console went off before the last page was written."""
    return new(tools, "half_formatted", b"\xff" * 528 + memcard.empty()[528:])


def full(tools, room=20, said="full"):
    c = card(1, room)
    before = c.read_bytes()
    r = play(tools, f"room{room}", ["save"], "Slot2_Enable=false")
    return r["said"] == said and (c.read_bytes() == before) == (said == "full")


# A folder with its four files takes 4 KiB, the figure and its name 52 and 1, a save of the first moment 1: runtime/play/keeper.cpp counts the same.
def one_kib_less(tools): return full(tools, 57)
def just_enough(tools): return full(tools, 58, "saved")


def second_slot(tools):
    c = card(2)
    r = play(tools, "second_slot", ["save"], "Slot1_Enable=false")
    return r["said"] == "saved" and sorted(there(c)[0]) == [1]


def nothing_there(tools):
    card(1)
    r = play(tools, "nothing_there", ["load"], "Slot2_Enable=false")
    return r["said"] == "no_save"


def again(tools):
    c = card(1)
    r = play(tools, "again", AGAIN)
    good, files, wrong = there(c)
    return r["saves"] == len(AGAIN) and sorted(good) == [len(AGAIN) - 1, len(AGAIN)] and not wrong


CASES = [tale, no_card, raw, new, half_formatted, somethings, first_playstation, full, one_kib_less, just_enough, second_slot, nothing_there, again]
NAMED = [opening, outdoors]

def main(words):
    if len(words) < 3: sys.exit(__doc__)
    tools, wanted = [str(Path(a).resolve()) for a in words[:3]], words[3:]
    if unknown := set(wanted) - {c.__name__ for c in CASES + NAMED}: sys.exit(f"there is no case {', '.join(sorted(unknown))}")
    OUT.mkdir(parents=True, exist_ok=True)
    failed = [c.__name__ for c in CASES + NAMED if (c.__name__ in wanted if wanted else c in CASES) and not c(tools)]
    print("FAILED: " + ", ".join(failed) if failed else "ok")
    return not failed


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
