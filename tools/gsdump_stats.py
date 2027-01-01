#!/usr/bin/env python3
"""Count what a PCSX2 GS dump (.gs.zst) really draws, for each displayed frame.

Only numbers come out: nothing from the dump is kept. Needs Python 3.14 (compression.zstd).
  triangles  drawing kicks of triangle lists, strips and fans; 'seen' = area inside the scissor > 0
  drawn      of those, the ones that can touch a pixel centre (comparable with PCSX2's PRIM)
  fill       pixels inside the scissor before the depth test, in screens of 640x448
  upload     bytes sent to GS memory (textures and palettes)
"""
import math, struct, sys
from collections import Counter
from compression import zstd

NEED = {0: 1, 1: 2, 2: 2, 3: 3, 4: 3, 5: 3, 6: 2, 7: 9}


def area(points, box):
    x0, x1, y0, y1 = box
    for axis, limit, sign in ((0, x0, 1), (0, x1, -1), (1, y0, 1), (1, y1, -1)):
        out = []
        for i, p in enumerate(points):
            q = points[i - 1]; a, b = (q[axis] - limit) * sign, (p[axis] - limit) * sign
            if (a < 0) != (b < 0):
                t = a / (a - b); out.append((q[0] + (p[0] - q[0]) * t, q[1] + (p[1] - q[1]) * t))
            if b >= 0: out.append(p)
        points = out
        if not points: return 0.0
    return abs(sum(points[i - 1][0] * p[1] - p[0] * points[i - 1][1] for i, p in enumerate(points))) / 2


def covers(pts, box):
    """False for slivers whose bounds hold no pixel centre: PCSX2 leaves these out of its PRIM."""
    for axis in (0, 1):
        lo = max(min(p[axis] for p in pts), box[2 * axis]); hi = min(max(p[axis] for p in pts), box[2 * axis + 1])
        if math.ceil(lo) >= math.ceil(hi): return False
    return True


class GS:
    def __init__(s):
        s.prim = 0; s.queue = []; s.offset = [(0, 0)] * 2; s.box = [(0, 640, 0, 448)] * 2
        s.tags = {}; s.now = Counter(); s.frames = []; s.shown = None; s.unset = {"offset", "scissor"}

    def kick(s, x, y, draw):
        kind = s.prim & 7; q = s.queue; q.append((x / 16, y / 16))
        if len(q) < NEED[kind]: return
        if draw and kind != 7:
            c = s.prim >> 9 & 1; ox, oy = s.offset[c]; box = s.box[c]
            pts = [(a - ox, b - oy) for a, b in q[-NEED[kind]:]]
            blend = "blend" if s.prim & 64 else "solid"
            if kind in (3, 4, 5):
                a = area(pts, box); s.now["tri"] += 1; s.now["seen"] += a > 0; s.now["drawn"] += a > 0 and covers(pts, box); s.now["tri_" + blend] += 1; s.now["fill_" + blend] += a
            elif kind == 6:
                (xa, ya), (xb, yb) = pts
                w = min(max(xa, xb), box[1]) - max(min(xa, xb), box[0]); h = min(max(ya, yb), box[3]) - max(min(ya, yb), box[2])
                s.now["sprite"] += 1; s.now["fill_sprite"] += max(w, 0) * max(h, 0)
            else: s.now["line_point"] += 1
        if kind in (4,): del q[0]
        elif kind == 5: del q[1]
        elif kind == 2: del q[0]
        else: q.clear()

    def reg(s, r, v):
        if r == 0: s.prim = v & 0x7FF; s.queue.clear(); s.now["prim_set"] += 1
        elif r in (4, 5): s.kick(v & 0xFFFF, v >> 16 & 0xFFFF, True)
        elif r in (12, 13): s.kick(v & 0xFFFF, v >> 16 & 0xFFFF, False)
        elif r in (0x18, 0x19): s.offset[r & 1] = ((v & 0xFFFF) / 16, (v >> 32 & 0xFFFF) / 16); s.unset.discard("offset")
        elif r in (0x40, 0x41): s.box[r & 1] = (v & 0x7FF, (v >> 16 & 0x7FF) + 1, v >> 32 & 0x7FF, (v >> 48 & 0x7FF) + 1); s.unset.discard("scissor")
        elif r in (6, 7): s.now["tex0"] += 1

    def transfer(s, path, d):
        path = 0 if path == 3 else path
        tag = s.tags.pop(path, None); i = 0; n = len(d) & ~15
        while i < n:
            if tag is None:
                lo, regs = struct.unpack_from("<QQ", d, i); i += 16
                loops, flg, nreg = lo & 0x7FFF, lo >> 58 & 3, (lo >> 60) or 16
                if not loops: continue
                if flg == 0 and lo >> 46 & 1: s.reg(0, lo >> 47 & 0x7FF)
                ids = [regs >> 4 * k & 15 for k in range(nreg)]
                tag = [flg, ids, loops if flg >= 2 else loops * nreg, 0]
                if flg == 1: tag.append((loops * nreg + 1) // 2)
                continue
            flg, ids, left, at = tag[:4]
            if flg >= 2:
                take = min(left, (n - i) // 16); s.now["upload"] += take * 16; i += take * 16; left -= take
            elif flg == 1:
                pair = struct.unpack_from("<QQ", d, i); i += 16
                for v in pair:
                    if left: s.reg(ids[at % len(ids)], v) if ids[at % len(ids)] < 14 else None; at += 1; left -= 1
            else:
                a, b = struct.unpack_from("<QQ", d, i); i += 16; r = ids[at % len(ids)]; at += 1; left -= 1
                if r in (4, 5, 12, 13): s.kick(a & 0xFFFF, a >> 32 & 0xFFFF, r < 8 and not b >> 47 & 1)
                elif r == 14: s.reg(b & 0xFF, a)
                elif r in (0, 6, 7): s.reg(r, a)
            tag = [flg, ids, left, at] if left else None
        if tag: s.tags[path] = tag

    def end(s, regs):
        fb = struct.unpack_from("<Q", regs, 0x70)[0] & 0x1FF, struct.unpack_from("<Q", regs, 0x90)[0] & 0x1FF
        s.frames.append((fb, s.now)); s.now = Counter()


def read(path, gs=None):
    d = zstd.decompress(open(path, "rb").read()); fake, size = struct.unpack_from("<II", d)
    if fake != 0xFFFFFFFF: sys.exit("old dump format")
    state = struct.unpack_from("<II", d, 8)[1]; i = 8 + size + state + 8192; gs = gs or GS()
    while i < len(d):
        kind = d[i]; i += 1
        if kind == 0:
            p, n = d[i], struct.unpack_from("<I", d, i + 1)[0]; i += 5; gs.transfer(p, d[i:i + n]); i += n
        elif kind == 1: i += 1
        elif kind == 2: i += 4
        elif kind == 3: gs.end(d[i:i + 8192]); i += 8192
        else: sys.exit(f"unknown packet {kind}")
    return gs


def main():
    for path in sys.argv[1:]:
        gs = read(path); print(path.replace("\\", "/").rsplit("/", 1)[-1], "| never set:", ", ".join(gs.unset) or "nothing")
        for fb, c in gs.frames:
            f = lambda k: c[k] / (640 * 448)
            print(f"  fb {fb} tri {c['tri']:6} seen {c['seen']:6} drawn {c['drawn']:6} (blended {c['tri_blend']:5}) sprites {c['sprite']:5} | screens: solid {f('fill_solid'):.2f} blend {f('fill_blend'):.2f} sprite {f('fill_sprite'):.2f} | upload {c['upload']/1024:7.0f} KiB tex0 {c['tex0']:5}")


if __name__ == "__main__":
    main()
