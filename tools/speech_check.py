#!/usr/bin/env python3
"""Speaks lines in PCSX2 while rooms are read from the same disc, and checks the voice by the driver's own position.

  speech_check.py <image.iso>        made by `roomtool disc ... <2 to 4 rooms> <speech.dat>`; takes about a minute

Checks for every line: it starts within a third of a second, is never held, ends when its last sample is over, and
the voice keeps its pace. PCSX2 takes 0.1 s for a far seek and reads at the speed of a DVD drive only while its
"fast disc" option is off, so that is looked at first.
"""
import re, struct, sys, time

import smoke
from pcsx2ctl import OWN, peek, pine

NAMES = ("clips lines active orders at sent heard bytes rate held lost failed least_us begin_us last_us read_us wait_us uneven errors "
         "file_kib file_us beside_kib beside_us say here hush beside").split()
image = sys.argv[1]
base = smoke.symbol_address(image, "flow")
failed = []


def flow():
    return dict(zip(NAMES, peek(base, len(NAMES))))


def ask(**kw):
    for n, v in kw.items():
        pine(6, struct.pack("<II", base + 4 * NAMES.index(n), v))


def until(what, seconds=40):
    end = time.time() + seconds
    while time.time() < end:
        f = flow()
        if what(f): return f
        time.sleep(0.02)
    sys.exit(f"waited too long: {flow()}")


def spoken(clip, meanwhile=lambda: None):
    """Speaks a clip, does something else, and waits for its end. Looks at the voice all the while."""
    old = flow()
    ask(say=clip + 1)
    until(lambda f: f["lines"] > old["lines"] and f["begin_us"] and f["heard"])
    meanwhile()
    seen = []
    until(lambda f: seen.append((f["heard"], f["sent"], f["at"])) or not f["active"])
    f = flow()
    seconds = f["bytes"] / 16 * 28 / f["rate"]
    problems = [w for w, bad in {
        "late": f["begin_us"] > 333333, "held": f["held"] != old["held"], "lost": f["lost"] != old["lost"], "not read": f["failed"] != old["failed"],
        "wrong length": not -0.005 < f["last_us"] / 1e6 - seconds < 0.12, "uneven": f["uneven"] > 64,
        "ran ahead of what was there": any(h > s for h, s, _ in seen), "went back": any(a[0] > b[0] for a, b in zip(seen, seen[1:])),
        "position": any((at - h) % 32768 > 32 for h, _, at in seen[:-1] if h),
    }.items() if bad]
    print(f"  clip {clip}: {seconds:.2f} s, began after {f['begin_us'] / 1e3:.0f} ms, over after {f['last_us'] / 1e6:.2f} s, slowest read {f['read_us'] / 1e3:.0f} ms, "
          f"longest between orders {f['wait_us'] / 1e3:.0f} ms, least ahead {f['least_us'] / 1e3:.0f} ms, off its pace by {f['uneven']} bytes, looked at {len(seen)} times"
          + (f"  FAILED: {', '.join(problems)}" if problems else ""))
    failed.extend(problems)
    return f


def change_room():
    old = flow()["file_us"]
    smoke.write(next_room=1)
    f = until(lambda f: f["file_us"] != old)
    while smoke.read("next_room"): time.sleep(0.02)
    return f


def main():
    fast = re.search(r"(?m)^fastCDVD = (\w+)", (OWN / "inis" / "PCSX2.ini").read_text("utf-8-sig"))[1]
    if fast != "false": sys.exit("PCSX2's fast disc option is on")
    smoke.ctl("start", smoke.as_dvd(image))
    try:
        smoke.wait_start(); time.sleep(1)
        f = flow(); clips, rooms = f["clips"], smoke.read("rooms")
        if not clips: sys.exit("no speech on this disc")
        longest = clips - 1
        print(f"{clips} clips, {rooms} rooms")
        print("nothing else is read"); spoken(0)
        print("each room alone, then with a line that began before")
        for _ in range(rooms):
            f = change_room(); print(f"  room {smoke.read('room')}: {f['file_kib']} KiB in {f['file_us'] / 1e6:.2f} s")
        for _ in range(rooms):
            f = spoken(5 % clips, change_room); print(f"  room {smoke.read('room')}: {f['file_kib']} KiB in {f['file_us'] / 1e6:.2f} s")
        for text, line in (("a room read while the game goes on, alone", False), ("the same, with a line that begins meanwhile", True)):
            print(text); ask(beside_us=0, beside=2); time.sleep(0.3)
            start = smoke.read("frames"), time.time()
            if line: spoken(longest)
            f = until(lambda f: f["beside_us"])
            print(f"  {f['beside_kib']} KiB in {f['beside_us'] / 1e6:.2f} s, {(smoke.read('frames') - start[0]) / (time.time() - start[1]):.1f} pictures a second")
        print("stopped and replaced")
        for i in range(12):
            ask(say=1 + i % clips); time.sleep(0.05 * (i % 5))
            if i % 3 == 0: ask(hush=1)
        spoken(longest // 2)
        print("errors of the disc:", flow()["errors"])
    finally: smoke.ctl("stop")
    print("FAILED: " + ", ".join(sorted(set(failed))) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
