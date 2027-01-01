#!/usr/bin/env python3
"""Somebody with a controller, in PCSX2: keys are pressed, and the engine says what came of it. The player of code (runtime/play/bot.h) wishes behind the
place where the controller is read, so it cannot notice a stick that is upside down.

  pad_check.py <image.iso, Kilnlight's>
"""
import math, re, sys, time

import smoke
from playthrough import PAGES

PADS = dict(re.findall(r"(?m)^(\w+) = Keyboard/(\w+)$", (smoke.ctlmod.PROFILE / "PCSX2/inis/PCSX2.ini").read_text("utf-8").split("[Pad1]")[1].split("\n[")[0]))


def press(button, seconds=0.12):
    smoke.ctl("keys", "+".join(PADS[b] for b in button.split("+")) + f":{seconds}")


def held(button, seconds):
    """Where the player was before, and all that was seen while it was held."""
    before = smoke.read()
    press(button, seconds)
    return before, smoke.read()


def page(): return PAGES[smoke.read("shows")]


def main(image):
    failed = []
    def check(what, good, seen):
        print(f"  {'ok    ' if good else 'FAILED'} {what}: {seen}")
        if not good: failed.append(what)
    smoke.ctl("start", smoke.as_dvd(image))
    try:
        smoke.wait_start()
        for _ in range(10): # until the title has gone and the player is let go
            time.sleep(1.5)
            a, b = held("LUp", 0.3)
            if a["x"] != b["x"] and page() == "walking": break
            press("Cross")
        check("CROSS begins the game", a["x"] != b["x"], page())
        start = smoke.read()
        for button, ahead, right in (("LUp", 1, 0), ("LDown", -1, 0), ("LRight", 0, 1), ("LLeft", 0, -1)):
            went = aside = 0
            for x, y in ((0, 0), (160, 0), (0, 160), (160, 160)): # something may stand in the way
                if went > 60: break
                smoke.write(at_x=start["x"] + x, at_y=start["y"] + y, at_z=start["z"], at_yaw=start["yaw"], at_pitch=0.0, place=1)
                time.sleep(0.2)
                a, b = held(button, 0.7)
                x, y, c, s = b["x"] - a["x"], b["y"] - a["y"], math.cos(a["yaw"]), math.sin(a["yaw"])
                went, aside = (c * x + s * y) * ahead + (s * x - c * y) * right, (c * x + s * y) * right + (s * x - c * y) * ahead
            check(button, went > 60 and abs(aside) < went / 2, f"{went:.0f} units that way, {aside:.0f} aside")
        for button, of, sign in (("RRight", "yaw", -1), ("RLeft", "yaw", 1), ("RUp", "pitch", 1), ("RDown", "pitch", -1)):
            a, b = held(button, 0.3)
            by = math.remainder(b[of] - a[of], 2 * math.pi) * sign
            check(button, 0.1 < by < 1.5, f"{of} changed by {by * sign:+.2f}")
        ground, top, since = smoke.read("z"), -1e9, time.time()
        press("Triangle")
        while time.time() - since < 2.5: top = max(top, smoke.read("z"))
        check("TRIANGLE jumps", 40 < top - ground < 62 and abs(smoke.read("z") - ground) < 1, f"{top - ground:.0f} high")
        for button, to in (("Select", "book"), ("Start", "pause")):
            press(button); time.sleep(0.4); there = page()
            press("Circle"); time.sleep(0.4)
            check(button, (there, page()) == (to, "walking"), f"{there}, then {page()}")
    finally:
        smoke.ctl("stop")
    print("FAILED: " + ", ".join(failed) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    if len(sys.argv) != 2: sys.exit(__doc__)
    main(sys.argv[1])
