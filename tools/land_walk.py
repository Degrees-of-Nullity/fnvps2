#!/usr/bin/env python3
"""Walks about on the land in PCSX2 (Windows) and counts what must not happen.

  land_walk.py <image.iso with a LAND00.DAT> <file of the land> [seconds, 45] [way: a number for another one] [--turbo] [--door]

The player walks from square to square, chosen by chance, and around what is in the way. Checks: nobody falls, no read fails, no step is taken
back, at most 1 picture in 100 is late, and the memory stays the same. `--door`: through the rooms of the disc and back at the end, with the times.
With speech on the disc somebody talks all the time, and no line may break.
PCSX2's speed, and its drive, say nothing about a console's.
"""
import math, random, struct, sys, time

FLAGS = [a for a in sys.argv[1:] if a.startswith("--")]
sys.argv = [a for a in sys.argv if not a.startswith("--")]
import smoke
from smoke import ctl, ctlmod, read, write

SAY = 23  # in struct Flow
NAMES = ("outdoors now other state exchanges reads failed left kept read_us most_read_us unpack_us check_us build_us exchange_us fallen beyond:f most_beyond:f").split()


AT = 0  # where the engine keeps its numbers about the land


def pieces():
    words = ctlmod.peek(AT, len(NAMES))
    return {n.split(":")[0]: struct.unpack("<f", struct.pack("<I", w))[0] if n.endswith(":f") else w for n, w in zip(NAMES, words)}


def main(image, land, seconds="45", way="1"):
    global AT
    AT, flow = smoke.symbol_address(image, "pieces"), smoke.symbol_address(image, "flow")
    head = open(land, "rb").read(96 + 256 * 256 * 32)
    across, down = struct.unpack_from("<2I", head, 12)
    low, side = struct.unpack_from("<2f", head, 20), struct.unpack_from("<f", head, 28)[0]
    there = {(i % across, i // across) for i in range(across * down) if struct.unpack_from("<I", head, 84 + i * 32)[0]}
    square = lambda x, y: (int((x - low[0]) // side), int((y - low[1]) // side))
    rng, failed, squares, gone = random.Random(int(way)), [], set(), 0.0
    ctl("start", smoke.as_dvd(image), *[f for f in FLAGS if f == "--turbo"])
    try:
        smoke.wait_start()
        time.sleep(0.5)
        first = read()
        print("free", first["free_kib"], "KiB, textures", first["texture_kib"], "KiB")
        write(drive=1, ahead=1.0)
        start, goal, last, slow, aside, most = time.time(), None, first["xyz"] if "xyz" in first else None, 0, 0, {}
        frames, turn_since = first["frames"], 0
        clips = ctlmod.peek(flow, 1)[0]
        while time.time() - start < float(seconds):
            if clips and not ctlmod.peek(flow + 8, 1)[0]: ctlmod.pine(6, struct.pack("<2I", flow + 4 * SAY, 1 + rng.randrange(clips)))
            r = read()
            x, y = r["x"], r["y"]
            here = square(x, y)
            squares.add(here)
            for n in ("triangles", "batches", "build_us", "draw_us", "move_us", "clip_lost"): most[n] = max(most.get(n, 0), r[n])
            if last:
                step = math.hypot(x - last[0], y - last[1])
                gone += step
                slow = slow + 1 if step < 0.25 * 230 * (r["frames"] - last[2]) / 30 else 0
            last = (x, y, r["frames"])
            if goal is None or here == square(*goal) or r["frames"] > turn_since + 1200:
                near = [s for s in there if 0 < max(abs(s[0] - here[0]), abs(s[1] - here[1])) <= 2] or [here]
                goal = [low[k] + (rng.choice(near)[k] + rng.uniform(0.2, 0.8)) * side for k in range(2)]
                turn_since = r["frames"]
            if slow > 6 and r["frames"] > aside: aside, around, slow = r["frames"] + rng.randint(30, 90), rng.choice([-1.6, 1.6, 2.6]), 0
            wish = math.atan2(goal[1] - y, goal[0] - x) + (around if r["frames"] < aside else 0)
            off = (wish - r["yaw"] + math.pi) % (2 * math.pi) - math.pi
            write(turn=max(-1.0, min(1.0, -2.0 * off)))
            time.sleep(0.05)
        write(turn=0.0, ahead=0.0)
        end, p = read(), pieces()
        lines, _, *heard = ctlmod.peek(flow + 4, 11)
        count = end["frames"] - frames
        print(ctl("snap").strip())
        print(f"{count} pictures, {end['late'] - first['late']} late, the longest took {read('longest')} fields; {gone:.0f} units through {len(squares)} squares")
        print("land ", p)
        print("most ", most)
        if clips:
            held, lost, broken = heard[6:9]
            print(f"{lines} lines spoken, {held} held, {lost} lost, {broken} failed")
            if held or lost or broken or not lines: failed.append("speech did not come through")
        if end["late"] - first["late"] > count / 100: failed.append("more than 1 picture in 100 was late")
        if p["fallen"]: failed.append("the player fell out of the land")
        if p["failed"]: failed.append("reads failed")
        if p["kept"]: failed.append("a step was taken back")
        if most["clip_lost"]: failed.append("cut triangles were lost")
        if p["exchanges"] == 0: failed.append("no piece was exchanged")
        if "--door" in FLAGS:
            times = []
            while not times or (read("room") != first["room"] and len(times) < 40):
                write(next_room=1)
                until = time.time() + 20
                while read("next_room") and time.time() < until: time.sleep(0.05)
                times.append(read("load_us") / 1000)
            print("rooms: " + " ".join(f"{t:.0f}" for t in times[:-1]) + f" ms; back outdoors {times[-1]:.0f} ms, free {read('free_kib')} KiB")
            if len(times) > 1 and times[-1] > max(times[:-1]) and times[-1] > 3000: failed.append("coming back took longer than a room")
            time.sleep(0.5)
            after = read()
            if math.hypot(after["x"] - end["x"], after["y"] - end["y"]) > 60: failed.append("the player came back elsewhere")
            if after["free_kib"] != first["free_kib"]: failed.append("the memory is not the same after a room")
        if read("magic") != 0x4E4C494B: failed.append("the engine stopped with a message")
    finally: ctl("stop")
    print("FAILED: " + "; ".join(failed) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main(*sys.argv[1:])
