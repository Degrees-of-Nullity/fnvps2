#!/usr/bin/env python3
"""Boots a disc of joined rooms in PCSX2 (Windows) and goes through doors, looking around in every room.

  tour.py <image.iso> <file.room ...: the rooms on the disc, in order> [--walk 6]

Checks that every door leads to the room it names, that a room always leaves the same memory free, and prints the greatest
load seen. PCSX2's speed says nothing about a console's.
"""
import glob, struct, sys, time

import smoke
from smoke import ctl, read, write


def doors(path):
    d = open(path, "rb").read()
    own, count, at = struct.unpack_from("<3I", d, 60)
    return own, [struct.unpack_from("<I", d, at + i * 32 + 12)[0] for i in range(count)]


def main(image, *files, seconds=6.0):
    files = [f for name in files for f in (sorted(glob.glob(name)) or [name])]  # PowerShell hands a star on as it is
    rooms = [doors(f) for f in files]
    ids = [r[0] for r in rooms]
    failed, seen, free = [], {}, {}
    ctl("start", smoke.as_dvd(image))
    try:
        smoke.wait_start()
        time.sleep(1)
        for _ in range(3 * len(rooms)):
            here = read("room")
            most = seen.setdefault(here, {"visits": 0, "triangles": 0, "late": 0, "build_us": 0, "clip_lost": 0})
            most["visits"] += 1
            if free.setdefault(here, read("free_kib")) != read("free_kib"): failed.append(f"room {here} leaves {read('free_kib')} KiB, before {free[here]}")
            most["free_kib"] = free[here]
            if most["visits"] == 1:
                print(ctl("snap").strip())
                write(drive=1, turn=1.0, ahead=0.6)
                until = time.time() + seconds
                while time.time() < until:
                    for n in ("triangles", "build_us", "clip_lost"): most[n] = max(most[n], read(n))
                    time.sleep(0.05)
                most["late"] = read("late")
                write(drive=0)
            open_ = [i for i, t in enumerate(rooms[here][1]) if t in ids]
            if not open_: break
            # The least visited room next.
            go = min(open_, key=lambda i: seen.get(ids.index(rooms[here][1][i]), {"visits": 0})["visits"])
            write(open=go + 1)
            until = time.time() + 15
            while read("open") and time.time() < until: time.sleep(0.05)
            time.sleep(0.3)
            if read("magic") != 0x4E4C494B: sys.exit("the engine stopped with a message")
            if read("room") != ids.index(rooms[here][1][go]): failed.append(f"door {go} of room {here} led to room {read('room')}")
            if len(seen) == len(rooms) and all(s["visits"] > 1 for s in seen.values()): break
    finally: ctl("stop")
    for r, s in sorted(seen.items()): print(f"room {r} {ids[r]:08X}: {s}")
    if len(seen) < len(rooms): failed.append(f"only {len(seen)} of {len(rooms)} rooms reached")
    print("FAILED: " + "; ".join(failed) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main(*sys.argv[1:])
