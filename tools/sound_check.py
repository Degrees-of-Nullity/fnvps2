#!/usr/bin/env python3
"""Plays the errands of a disc in PCSX2 and looks into its SPU2 every few seconds: is there what the engine wants to be heard?

  sound_check.py <image.iso> [seconds, 700] [seconds between two looks, 3]

A look is a saved state of PCSX2, in which the engine's memory and the SPU2's are of the same moment. Checked in each:
- the recordings of the disc's SOUNDS.DAT (version 2) that belong there lie in the SPU2, byte for byte;
- each voice that the engine takes for sounding has the address, the pitch and the loudness in the SPU2 that the last order gave it;
- that address is the beginning of a recording, and what the voice reads next lies in the same one, or it is over.
It needs Python 3.14 (Zstandard in zip files).
"""
import struct, sys, time, zipfile
from collections import Counter

import smoke
from pcsx2ctl import PROFILE, pine

SECTOR, SHOTS, FIRST = 2048, 16, 0x6000
# Behind the SPU2's memory in a state of PCSX2 (found in v2.8.2 with a voice whose order was known): where the first voice of core 1 keeps its address,
# from one voice to the next, and from there to its pitch, its loudness left and right, and its envelope.
VOICE_AT, NEXT_VOICE, PITCH, LEFT_LOUD, RIGHT_LOUD, ENVELOPE = 0x2204, 264, -8, -0x58, -0x4c, -0x10
VOICE, LEFT, START = 68, 52, 1768 # in Mixer (runtime/core/hear.h): one voice, its seconds left, and the voices that wait for their order
LOOPS, LOOP, LOOP_START = 5, 72, 72 * 5 + 24 # in Around (runtime/core/around.h): voices behind those, bytes of each, and those that wait
image = sys.argv[1]
seconds, between = float((sys.argv[2:] + ["700"])[0]), float((sys.argv[3:] + ["3"])[0])


def file_on(disc, name):
    """A file of an ISO image."""
    with open(disc, "rb") as f:
        f.seek(16 * SECTOR); root = f.read(SECTOR)[156:190]
        at, size = struct.unpack_from("<I", root, 2)[0], struct.unpack_from("<I", root, 10)[0]
        f.seek(at * SECTOR); records = f.read(size)
        i = records.find(bytes([len(name) + 2]) + name + b";1") - 32
        if i < 0: sys.exit(f"no {name.decode()} on this disc")
        f.seek(struct.unpack_from("<I", records, i + 2)[0] * SECTOR)
        return f.read(struct.unpack_from("<I", records, i + 10)[0])


def parts(d):
    """Of each part: its data, and its recordings: where each begins and how long it is."""
    _, version, tones, names, rooms, *_ = struct.unpack_from("<8I", d)
    if version != 2: sys.exit("not a version 2 file")
    out = []
    for n in range(rooms + 1):
        first, data, takes, _, size = struct.unpack_from("<5I", d, 32 + 16 * tones + 12 * names + 32 * n)
        out.append((d[(first + data) * SECTOR:][:size], {(at := struct.unpack_from("<2I", d, first * SECTOR + 16 * i + 8))[0]: at[1] for i in range(takes)}))
    return out


def look(slot, states):
    """The engine's memory and the SPU2's block of a new saved state."""
    old = {p: p.stat().st_mtime for p in states.glob("*.p2s")}
    pine(9, bytes([slot]))
    end = time.time() + 20
    while time.time() < end:
        time.sleep(0.2)
        for p in states.glob("*.p2s"):
            if old.get(p) == p.stat().st_mtime: continue
            try:
                with zipfile.ZipFile(p) as z:
                    names = {n.lower(): n for n in z.namelist()}
                    return z.read(names["eememory.bin"]), z.read(names["spu2.bin"])
            except (zipfile.BadZipFile, KeyError, PermissionError, EOFError, OSError): pass # still being written
    sys.exit("no saved state")


def main():
    bank = parts(file_on(image, b"SOUNDS.DAT"))
    order_at, mixer_at = smoke.symbol_address(image, "sound_order"), smoke.symbol_address(image, "sound_mixer")
    around_at = smoke.symbol_address(image, "sound_around")
    where = {"everywhere": 0, "a room's": 0}
    counts, failed, voices_seen, shift = Counter(), Counter(), Counter(), None
    smoke.ctl("start", smoke.as_dvd(image))
    try:
        smoke.wait_start(); time.sleep(1.5); smoke.write(bot=1)
        states, end = PROFILE / "PCSX2" / "sstates", time.time() + seconds
        while time.time() < end:
            time.sleep(between)
            if smoke.read("stopped") or smoke.read("errand") == smoke.read("errands"): break
            room = smoke.read("room")
            memory, spu = look(1, states)
            if smoke.read("room") != room: continue
            # While a room is read there are no pictures, and the engine counts the time of its voices only afterwards.
            loading = smoke.read("frames") == struct.unpack_from("<I", memory, smoke.base + 4 * smoke.NAMES.index("frames"))[0]
            counts["while a room was read"] += loading
            counts["looks"] += 1
            if shift is None:
                shift = spu.find(bank[0][0][:4096]) - FIRST # where the SPU2's memory begins
                if shift < 0: sys.exit("the recordings for everywhere are not in the SPU2")
            ram = spu[shift:shift + (2 << 20)]
            voices = spu[shift + (2 << 20):]
            behind = FIRST + len(bank[0][0])
            if ram[FIRST:behind] != bank[0][0]: failed["the recordings for everywhere are not whole"] += 1
            if ram[behind:behind + len(bank[room + 1][0])] != bank[room + 1][0]: failed["the room's recordings are not whole"] += 1
            begins = {FIRST + b: n for b, n in bank[0][1].items()} | {behind + b: n for b, n in bank[room + 1][1].items()}
            left_s = [struct.unpack_from("<f", memory, mixer_at + VOICE * i + LEFT)[0] for i in range(SHOTS)]
            sounding = [s > 0 for s in left_s]
            start = struct.unpack_from("<I", memory, mixer_at + START)[0] | struct.unpack_from("<I", memory, around_at + LOOP_START)[0]
            loops = [struct.unpack_from("<I", memory, around_at + LOOP * i)[0] != 0 for i in range(LOOPS)]
            sounding, left_s = sounding + loops, left_s + [9.0 if on else 0.0 for on in loops]
            for i in range(SHOTS + LOOPS):
                left, right, pitch, _, address = struct.unpack_from("<4HI", memory, order_at + 8 + 12 * i)
                if not sounding[i] or start >> i & 1 or not address: continue # waits for its order
                counts["voices"] += 1
                voices_seen[address] += 1
                counts["loops"] += i >= SHOTS
                v = VOICE_AT + NEXT_VOICE * i
                there, reads = (2 * a for a in struct.unpack_from("<2I", voices, v))
                r = [struct.unpack_from("<H", voices, v + k)[0] for k in (LEFT_LOUD, RIGHT_LOUD, PITCH)]
                if there != address: failed["another address"] += 1
                if address not in begins: failed["not where a recording begins"] += 1
                # The engine lets 0.05 s pass after the end, and an order takes a moment.
                elif struct.unpack_from("<I", voices, v + ENVELOPE)[0] == 0:
                    counts["over"] += 1
                    if left_s[i] > 0.15 and not loading:
                        failed["silent before its end"] += 1
                        print(f"  voice {i} is silent, and the engine gives it {left_s[i]:.2f} s more; it is at {there:#x}, {begins[address]} bytes")
                elif not address <= reads <= address + begins[address]: failed["reads another recording"] += 1
                else: counts["at work"] += 1
                if r[2] != pitch: failed["another pitch"] += 1
                if (r[0], r[1]) != (left, right): failed["another loudness"] += 1
                where["everywhere" if address < behind else "a room's"] += 1
            print(f"errand {smoke.read('errand')}, room {room}: {sum(sounding[:SHOTS])} voices, {sum(loops)} loops", flush=True)
    finally: smoke.ctl("stop")
    print(f"{counts['looks']} looks ({counts['while a room was read']} while a room was read), {counts['voices']} voices ({counts['at work']} at work, {counts['over']} just over; {counts['loops']} loops) with {len(voices_seen)} recordings in them, {where}")
    if counts["looks"] < 5 or counts["voices"] < 5: failed["too little seen"] += 1
    print("FAILED: " + ", ".join(f"{k} ({n} times)" for k, n in failed.items()) if (failed := +failed) else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
