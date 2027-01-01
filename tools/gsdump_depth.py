#!/usr/bin/env python3
"""How a game spends its triangles over distance: from PCSX2 GS dumps (.gs.zst), one frame each. Python 3.14.

  gsdump_depth.py <dump ...>                 all dumps together, and each in one line
  gsdump_depth.py --unit 57.3 <dump ...>     divides distances, if w is not in metres

The distance is w = 1 / Q of textured triangles, along the view and not from the eye. It is in the game's own units.
Triangles with Q = 1 at all corners carry no distance (flat pictures, or drawn without perspective): they get a row of
their own. Triangles drawn again for a second layer count twice, as the GS has to draw them twice. Only numbers come out.
"""
import math, statistics, struct, sys
from collections import Counter
import gsdump_stats as base

FLAT = -1.0  # no distance
EDGES = [0, 5, 10, 25, 50, 100, 200, 400, 800, 1600, math.inf]


class Depth(base.GS):
    def __init__(s):
        super().__init__(); s.q = 1.0; s.f = 0; s.line = []; s.found = []; s.tex = [0, 0]

    def kick(s, x, y, draw):
        kind = s.prim & 7
        if kind in (3, 4, 5):
            v = s.line; v.append((x / 16, y / 16, s.q, s.f))
            if len(v) >= 3:
                if draw and s.prim & 16 and not s.prim & 256:  # textured, with Q and not UV
                    c = s.prim >> 9 & 1; ox, oy = s.offset[c]; pts = [(a - ox, b - oy) for a, b, *_ in v[-3:]]; q = [p[2] for p in v[-3:]]
                    if all(1e-6 < k < 1e4 for k in q):
                        s.found.append((3 / sum(q) if any(k != 1 for k in q) else FLAT, base.area(pts, s.box[c]), sum(p[3] for p in v[-3:]) / 3 if s.prim & 32 else None, s.tex[c], bool(s.prim & 64)))
                if kind == 3: v.clear()
                elif kind == 4: del v[0]
                else: del v[1]
        super().kick(x, y, draw)

    def reg(s, r, v):
        if r == 0: s.line.clear()
        elif r == 1: s.q = struct.unpack("<f", struct.pack("<I", v >> 32))[0]
        elif r in (6, 7): s.tex[r & 1] = v & 0x3FFFFFFFF  # address, width, format, size
        elif r in (4, 12): s.f = v >> 56
        super().reg(r, v)

    def transfer(s, path, d):
        # As in the base class, but ST carries Q and XYZF the fog in a packed quadword.
        path = 0 if path == 3 else path
        tag = s.tags.pop(path, None); i = 0; n = len(d) & ~15
        while i < n:
            if tag is None:
                lo, regs = struct.unpack_from("<QQ", d, i); i += 16
                loops, flg, nreg = lo & 0x7FFF, lo >> 58 & 3, (lo >> 60) or 16
                if not loops: continue
                if flg == 0 and lo >> 46 & 1: s.reg(0, lo >> 47 & 0x7FF)
                tag = [flg, [regs >> 4 * k & 15 for k in range(nreg)], loops if flg >= 2 else loops * nreg, 0]
                continue
            flg, ids, left, at = tag
            if flg >= 2: take = min(left, (n - i) // 16); s.now["upload"] += take * 16; i += take * 16; left -= take
            elif flg == 1:
                for v in struct.unpack_from("<QQ", d, i):
                    if left:
                        if ids[at % len(ids)] < 14: s.reg(ids[at % len(ids)], v)
                        at += 1; left -= 1
                i += 16
            else:
                a, b = struct.unpack_from("<QQ", d, i); i += 16; r = ids[at % len(ids)]; at += 1; left -= 1
                if r == 2: s.q = struct.unpack("<f", struct.pack("<I", b & 0xFFFFFFFF))[0]
                elif r in (4, 5, 12, 13):
                    if r in (4, 12): s.f = b >> 36 & 0xFF
                    s.kick(a & 0xFFFF, a >> 32 & 0xFFFF, r < 8 and not b >> 47 & 1)
                elif r == 14: s.reg(b & 0xFF, a)
                elif r in (0, 6, 7): s.reg(r, a)
            tag = [flg, ids, left, at] if left else None
        if tag: s.tags[path] = tag


def table(found, frames, unit):
    print(f"{'distance':>12} {'triangles':>10} {'share':>6} {'on screen':>10} {'pixels each: 25% / 50% / 75%':>30} {'fill':>6} {'fog 255..0':>11} {'blended':>8}")
    for a, b in [(None, None), *zip(EDGES, EDGES[1:])]:
        t = [x for x in found if (x[0] == FLAT if a is None else x[0] != FLAT and a <= x[0] / unit < b)]
        if not t: continue
        on = sorted(x[1] for x in t if x[1] > 0); fog = [x[2] for x in t if x[2] is not None]
        quart = " / ".join(f"{on[int(len(on) * k)]:.0f}" for k in (.25, .5, .75)) if on else "-"
        print(f"{'none (Q = 1)' if a is None else f'{a:5.0f} -{b:5.0f}'} {len(t) / frames:10.0f} {len(t) / len(found):6.1%} {len(on) / frames:10.0f} {quart:>30} {sum(on) / frames / 286720:6.2f} {statistics.median(fog) if fog else math.nan:11.0f} {sum(x[4] for x in t) / len(t):8.0%}")


def main():
    a = sys.argv[1:]; unit = 1.0
    if a and a[0] == "--unit": unit = float(a[1]); a = a[2:]
    if not a: sys.exit(__doc__)
    every, frames = [], 0
    for path in a:
        gs = base.read(path, Depth()); full = [c for _, c in gs.frames if c["tri"]]; n = len(full) or 1  # a dump also holds empty frames
        frames += n; every += gs.found
        d = sorted(x[0] / unit for x in gs.found if x[1] > 0 and x[0] != FLAT); tri = sum(c["tri"] for c in full) / n
        size = Counter((1 << (x[3] >> 26 & 15), 1 << (x[3] >> 30 & 15)) for x in gs.found)
        print(f"{path.replace(chr(92), '/').rsplit('/', 1)[-1][-26:]:26} triangles {tri:6.0f}, with a distance {sum(x[0] != FLAT for x in gs.found) / n:6.0f}; textures {len({x[3] for x in gs.found}):4}, "
              f"mostly {size.most_common(1)[0][0] if size else '-'}; half nearer than {d[len(d) // 2] if d else 0:4.0f}, 95% than {d[int(len(d) * .95)] if d else 0:4.0f}, all than {d[-1] if d else 0:4.0f}")
    print(f"{frames} pictures"); table(every, frames, unit)
    fog = [(x[0] / unit, x[2]) for x in every if x[0] != FLAT and x[2] is not None and 20 < x[2] < 235]
    if len(fog) > 50:  # a straight line through the values between the ends
        mx, my = (statistics.fmean(k) for k in zip(*fog)); slope = sum((a - mx) * (b - my) for a, b in fog) / sum((a - mx) ** 2 for a, _ in fog)
        off = sorted(abs(my + slope * (a - mx) - b) for a, b in fog)[int(len(fog) * .95)]
        print(f"fog: starts at {mx + (255 - my) / slope:.0f}, full at {mx - my / slope:.0f}; 95% of the values within {off:.0f} of that line")


if __name__ == "__main__":
    main()
