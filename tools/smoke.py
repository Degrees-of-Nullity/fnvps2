#!/usr/bin/env python3
"""Boots a disc image in PCSX2 (Windows, through pcsx2ctl.py), walks about and checks the engine.

  smoke.py <image.iso> <file.room, the first on the disc> [seconds, 20] [fight]

Checks: it boots, keeps 30 (PAL: 25) pictures a second, the first view agrees with the PC preview, and a
scripted walk never leaves the room. With `fight` the engine plays itself instead, unharmed, and has to win: only on a disc of rooms without a story, which has the old arena. PCSX2's speed says nothing about a console's.
"""
import atexit, random, shutil, struct, subprocess, sys, time
from pathlib import Path

import pcsx2ctl as ctlmod

ROOT = Path(__file__).resolve().parent.parent
CTL = [sys.executable, str(ROOT / "tools/pcsx2ctl.py")]
FIELDS = ("magic frames late triangles batches clipped clip_lost move_us build_us draw_us worst_us x:f y:f z:f yaw:f pitch:f "
          "grounded room rooms free_kib texture_kib pal health:f rounds standing broken wave shots hits sprites actors quads "
          "bot safe drive ahead:f right:f turn:f up:f place at_x:f at_y:f at_z:f at_yaw:f at_pitch:f next_room open people page "
          "errand errands stopped shows aim place_id digest here missing lost faults show_us load_us longest ways ways_most "
          "quests_at goals_at placed_at card saves loads save_bytes save_us fields loose_us ahead_count torn dress_us watch ahead_always style_kib title_logo heavy chain_words cut_words stripped bare land_kib").split()
NAMES = [f.split(":")[0] for f in FIELDS]


def ctl(*a):
    return subprocess.run([*CTL, *a], capture_output=True, text=True, check=True).stdout


def symbol_address(image, name="report"):
    """From the symbols kept beside the very engine that is on this disc; with those of another build one reads junk."""
    data = open(image, "rb").read()
    for elf in ROOT.glob("build/*/kiln.elf"):
        if elf.read_bytes() in data:
            return next(int(l.split()[0], 16) & 0x1FFFFFFF for l in open(elf.with_suffix(".sym")) if l.split()[-1] == name)
    sys.exit(f"{image}: no kiln.elf under build/ is the engine on this disc; make the disc again")


base = symbol_address(sys.argv[1])


def read(name=None):
    if name: return value(name, ctlmod.peek(base + 4 * NAMES.index(name), 1)[0])
    names = NAMES[:NAMES.index("bot")]
    return {n: value(n, w) for n, w in zip(names, ctlmod.peek(base, len(names)))}


def value(name, word):
    return struct.unpack("<f", struct.pack("<I", word))[0] if FIELDS[NAMES.index(name)].endswith(":f") else word


def write(**kw):
    for n, v in kw.items():
        raw = struct.pack("<f" if FIELDS[NAMES.index(n)].endswith(":f") else "<I", v)
        ctlmod.pine(6, struct.pack("<I", base + 4 * NAMES.index(n)) + raw)


def as_dvd(image):
    """A copy that PCSX2 takes for a DVD, as it will be on a console: from 452,850 sectors on. CDs start more easily."""
    copy = ROOT / "build/as-dvd.iso"
    for last in [False] * 240 + [True]:
        try: shutil.copyfile(image, copy); break
        except PermissionError: # Windows lets go of it some time after the emulator has ended
            if last: raise
            time.sleep(0.25)
    with open(copy, "r+b") as f: f.truncate(max(copy.stat().st_size, 460000 * 2048))
    atexit.register(let_go, copy)
    return str(copy)


def let_go(copy):
    """At the end of every tool that made it: the copy of nearly a gigabyte goes, as soon as Windows lets go of it."""
    for _ in range(240):
        try: return copy.unlink(missing_ok=True)
        except PermissionError: time.sleep(0.25)
    print(f"left behind: {copy}")


def wait_start():
    for _ in range(240):
        time.sleep(0.5)
        try: m = read("magic")
        except (OSError, SystemExit): continue
        if m == 0x4E4C494B: return
        if m == 0x4C494146: sys.exit("the engine stopped with a message; see the window")
    sys.exit("it did not start within two minutes")


def main(image, room, seconds="20", what="walk"):
    data = open(room, "rb").read()
    batches, at = struct.unpack_from("<I", data, 12)[0], struct.unpack_from("<I", data, 24)[0]
    boxes = [struct.unpack_from("<3f4x3f", data, at + i * 48 + 16) for i in range(batches)]
    low, high = [min(b[i] for b in boxes) for i in range(3)], [max(b[i + 3] for b in boxes) for i in range(3)]
    failed, fight = [], what == "fight"
    if fight and b"STORY.DAT" in open(image, "rb").read(1 << 20): sys.exit("this disc has a story and no arena: use playthrough.py")
    ctl("start", as_dvd(image))
    try:
        wait_start()
        time.sleep(1); print("start ", read())
        if b"STORY.DAT" in open(image, "rb").read(1 << 20) and read("shows") == 1 and read("style_kib") > 0 and read("title_logo") != 1:
            failed.append("title_logo is not shown on the title screen")
        print(ctl("snap").strip())
        t, f, l = time.time(), read("frames"), read("late")
        rng, most, snap = random.Random(1), {}, 3.0
        write(**({"safe": 1, "bot": 1} if fight else {"drive": 1}))
        while time.time() - t < float(seconds):
            if not fight: write(ahead=rng.choice([1.0, 1.0, 1.0, -0.5]), right=rng.choice([0.0, 0.0, 1.0, -1.0]), turn=rng.uniform(-0.7, 0.7))
            for _ in range(5):
                time.sleep(0.12); r = read()
                for n in ("triangles", "sprites", "move_us", "build_us", "draw_us"): most[n] = max(most.get(n, 0), r[n])
                if not all(low[i] - 1 <= r["xyz"[i]] <= high[i] + 1 for i in range(3)): failed.append(f"outside: {r}")
                if r["clip_lost"]: failed.append("cut triangles were lost")
            if fight and time.time() - t > snap: print(ctl("snap").strip()); snap += 3.0
        rate = (read("frames") - f) / (time.time() - t); want = 25 if read("pal") else 29.97
        end = read(); write(drive=0, bot=0); print("end   ", end)
        print(f"{rate:.2f} pictures a second (should be {want}), {end['late'] - l} late, at most {most}")
        if abs(rate - want) > 0.8: failed.append("not a steady picture rate")
        if fight and end["broken"] < 4: failed.append("the engine did not beat the first wave")
        print(ctl("snap").strip())
    finally: ctl("stop")
    print("FAILED: " + "; ".join(sorted(set(failed))[:5]) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main(*sys.argv[1:])
