#!/usr/bin/env python3
"""Estimate the time one frame takes on a real PS2: low / expected / high for each part of the work.

The model and the source of every constant are in docs/cost-model.md. It is an estimate made without
a console: read the range, not the middle.

  python tools/cost.py --check                      hand-worked cases
  python tools/cost.py --dump build/cost/fight.gs.zst [name=value ...]
  python tools/cost.py --room FILE.room [--at x,y,z] [name=value ...]    the dearest of 16 directions
  python tools/cost.py triangles=19500 tinted=5500 batches=800 sprites=50 blend_screens=3 cut_batches=25
  python tools/cost.py --reference                  measured games, as a test of the model
  python tools/cost.py --sensitivity name=value ... which constant moves the total most
Names: see LOAD. --overlap: the EE builds the next frame while this one is drawn. --no-ee: GPU only.
Reading a dump needs Python 3.14.
"""
import importlib.util, math, pathlib, struct, sys

EE, GS = 294.912e3, 147.456e3  # cycles in a millisecond
SCREEN = 640 * 448             # pixels of a "screen", as in docs/reference-loads.md
WIDTH, HEIGHT = 512, 448       # ours
BATCH = 72
LIMITS = (("NTSC", 2000 / 59.94), ("PAL", 40.0))

# name: (low, expected, high). D documented, M measured here, A assumed; docs/cost-model.md says why.
C = {
    # EE, in EE cycles
    "sim_factor":   (1.0, 2.0, 4.0),        # A: console time / PCSX2 time (PCSX2 has no cache misses)
    "figure":       (5000, 10000, 20000),   # A: pose and light of one figure
    "batch_seen":   (250, 400, 700),        # A: both plane tests, about 1.2 cache lines, the DMA tag
    "batch_culled": (60, 130, 250),         # A
    "cut_test":     (150, 280, 450),        # A: 9 sums of 16 to 25 cycles, 12 comparisons, 1.2 cache lines. PCSX2, without misses: 268
    "cut_made":     (775, 1600, 3200),      # A: the 15 plane tests of the cutter, new corners, copies, packet
    "part":         (1500, 3000, 6000),     # A: matrix, planes, constants
    "part_called":  (1500, 3000, 6000),     # A: matrix and constants; its batches are in a chain made before. PCSX2, without misses: 2,080
    "sprite":       (600, 1200, 2400),      # A: sine, cosine, six vertices copied twice
    "rect":         (40, 80, 160),          # A
    "flush_cache":  (3000, 9000, 20000),    # A: at most 128 lines written back, then read again
    # transfer and VU1
    "vif_vertex":   (0.9, 3.0, 4.5),        # bus cycles. D low (PCSX2): 14 bytes at 16 a cycle; A: one write a cycle, also where the VIF adds
    "vif_batch":    (4, 8, 16),             # A: codes, tag, fetch
    "vu_white":     (34, 34, 36),           # M: EE cycles a triangle from a file, tint 1 1 1; high allows for waits the test tool lacks
    "vu_tinted":    (43, 43, 45),           # M: the same with a tint
    "vu_people":    (40, 40, 42),           # M: and with the light on each corner
    "vu_strip":     (11, 11, 12),           # A: a vertex of a strip, on paper in docs/vu1.md; 1.4 more with a tint
    "vu_batch":     (30, 30, 45),           # M
    "upload_mb_s":  (1180, 900, 600),       # D low (PCSX2): 16 bytes in 4 EE cycles; A
    # GIF and GS, in GS cycles
    "gif_qword":    (1, 1, 1.2),            # D low (PCSX2)
    "setup":        (2, 5, 9),              # D low (Sony, 1999): at most 75 million a second; A
    "setup_sprite": (1, 4, 8),              # A
    "page":         (4, 12, 40),            # A: a page of frame, depth or texture; the middle is fitted to the SCEE survey
    "page_wide":    (4, 16, 115),           # A; high: a homebrew author's memory of a whole-screen sprite, 4 ms
    "texel_loads":  (0.1, 0.3, 0.6),        # A: texture pages loaded for a triangle
    "gs_other":     (1.0, 1.05, 1.15),      # A: screen refresh, video output reads
    "uneven":       (1.3, 1.3, 1.1),        # M: the stages waiting for each other, played batch by batch on a dump
}
SOURCE_VU = "runtime/vu1/world.vsm"

LOAD = dict(
    triangles=0, vertices=None, batches=0, culled=0, cut_batches=0, cut_triangles=0,
    tinted=0, people=0, strips=0,                          # triangles with a tint, and those of people among them (a dump does not tell them apart); vertices a triangle if in strips
    called=0, called_batches=0,                            # of the parts and batches: those in chains made before
    figures=0, parts=0, sprites=0, rects=0, textures=8, sim_us=0,
    screens=0.0, blend_screens=0.0,                        # triangles; smoke and glow, drawn when VU1 has little to do
    sprite_screens=0.0, image_screens=0.0,                 # GS sprites without and with a texture: clears, effects
    upload_mib=0.0, strips_ok=1,                           # 0: large untextured shapes and sprites are not cut 32 wide
    stamps=None, pages=None, soft_stamps=0, soft_pages=(0, 0, 0), wide_pages=(0, 0, 0), sprite_stamps=0)  # counted


def expected_stamps(area, w, h, cw=4, ch=2):
    """Cells of cw x ch in which a convex shape holds a pixel centre, on average: the area of its sum
    with the box that spans the centres of one cell, in cells."""
    return (area + w * (ch - 1) + h * (cw - 1) + (cw - 1) * (ch - 1)) / (cw * ch)


def estimate(load, overlap=False, ee=True):
    L = {**LOAD, **load}
    tris, sprites = L["triangles"], L["sprites"]
    verts = L["vertices"] if L["vertices"] is not None else (L["strips"] or 3) * tris + 6 * sprites
    batches = L["batches"] or math.ceil(verts / BATCH)
    n_tris = tris + 2 * sprites
    stamps, pages = L["stamps"], L["pages"]
    if stamps is None:
        a = L["screens"] * SCREEN / tris if tris else 0; side = 1.6 * math.sqrt(a)
        stamps = tris * expected_stamps(a, side, side)
        pages = [tris * k + tris * a / 100 for k in (0.3, 0.4, 0.8)]
    # Wide shapes load a page every 64 pixels of a pair of lines, or every 32 when both halves of the
    # page buffer are in use; strips 32 wide only at every new page.
    soft, flat, image = (L[k] * SCREEN for k in ("blend_screens", "sprite_screens", "image_screens"))
    soft_stamps = L["soft_stamps"] + soft / 8 * 1.15
    soft_pages = [w + soft / k for w, k in zip(L["soft_pages"], (128, 96, 64))]
    flat_stamps = L["sprite_stamps"] + flat / 16 + image / 8
    wide = [w + (flat + image) / (2048 if L["strips_ok"] else k) for w, k in zip(L["wide_pages"], (128, 96, 64))]
    rows = {}
    for i in range(3):
        c = {k: v[i] for k, v in C.items()}
        r = {}
        r["EE simulation"] = L["sim_us"] / 1000 * c["sim_factor"]
        build = ((batches - L["called_batches"]) * c["batch_seen"] + L["culled"] * c["batch_culled"] + L["cut_batches"] * 24 * c["cut_test"]
                 + L["cut_triangles"] * c["cut_made"] + (L["parts"] - L["called"]) * c["part"] + L["called"] * c["part_called"] + L["figures"] * c["figure"]
                 + sprites * c["sprite"] + L["rects"] * c["rect"])
        r["EE chain building"] = build / EE
        r["EE FlushCache"] = c["flush_cache"] / EE
        r["DMA and VIF"] = (verts * c["vif_vertex"] + batches * c["vif_batch"]) / GS
        if L["strips"]:
            vu = (tris * c["vu_strip"] + L["tinted"] * 1.4) * L["strips"] + 2 * sprites * c["vu_white"]
        else: vu = verts / 3 * c["vu_white"] + L["tinted"] * (c["vu_tinted"] - c["vu_white"]) + L["people"] * (c["vu_people"] - c["vu_tinted"])
        r["VU1"] = (vu + batches * c["vu_batch"]) / EE
        r["GIF transfer"] = (verts * 3 + batches) * c["gif_qword"] / GS
        setup = tris * c["setup"] + 2 * sprites * c["setup"] + L["rects"] * c["setup_sprite"]
        r["GS setup"] = setup / GS
        r["GS pixels"] = stamps * c["gs_other"] / GS
        r["GS frame pages"] = pages[i] * c["page"] / GS
        r["GS texture pages"] = n_tris * c["texel_loads"] * c["page"] / GS
        r["GS smoke, glow"] = (soft_stamps * c["gs_other"] + soft_pages[i] * c["page"]) / GS
        r["GS clear, effects"] = (flat_stamps * c["gs_other"] + wide[i] * c["page_wide"]) / GS
        r["texture upload"] = L["upload_mib"] * 1.048576 / c["upload_mb_s"] * 1000
        # Every change of texture or matrix lets VU1 run empty until the next batch is unpacked.
        fill = BATCH * c["vif_vertex"] * 2
        bubbles = (L["textures"] * (fill + 3 * BATCH * 2) + L["parts"] * fill) / EE
        r["waits at changes"] = bubbles
        # In the GS, reading vertices and setup go on while pixels are drawn; loading a page stops them.
        # Uploads take the same road into the GS as what VU1 sends.
        gs = max(r["GIF transfer"] + r["texture upload"], r["GS setup"], r["GS pixels"] + r["GS frame pages"] + r["GS texture pages"])
        over = r["GS smoke, glow"] + r["GS clear, effects"]
        r["= GS"] = gs + over
        stages = (r["DMA and VIF"], r["VU1"], gs)
        gpu = max(stages) + (c["uneven"] - 1) * sorted(stages)[-2] + bubbles + over
        cpu = r["EE simulation"] + r["EE chain building"] + r["EE FlushCache"] if ee else 0.0
        r["= EE"], r["= GPU"] = cpu, gpu
        r["TOTAL"] = max(cpu, gpu) if overlap else cpu + gpu
        for k, v in r.items(): rows.setdefault(k, []).append(v)
    return rows


def show(title, load, overlap=False, ee=True):
    rows = estimate(load, overlap, ee)
    print(title)
    print(f"  {'ms':<20}{'low':>8}{'expected':>10}{'high':>8}")
    for k, v in rows.items():
        if not ee and k.startswith(("EE", "= EE")): continue
        print(f"  {k:<20}{v[0]:8.2f}{v[1]:10.2f}{v[2]:8.2f}")
    parts = {k: rows[k][1] for k in ("= EE", "DMA and VIF", "VU1", "= GS")}
    print("  bottleneck:", max(parts, key=lambda k: parts[k]).strip("= "), "in the middle case,",
          max(parts, key=lambda k: rows[k][2]).strip("= "), "in the high case")
    for name, limit in LIMITS:
        free = [limit - t for t in rows["TOTAL"]]
        word = "fits" if free[2] > 0 else "does not fit" if free[0] < 0 else "fits in the middle case, not in the high one" if free[1] > 0 else "misses in the middle case"
        print(f"  {name} {limit:.1f} ms: {word}; left {free[0]:.1f} / {free[1]:.1f} / {free[2]:.1f}")
    return rows


class Pages:
    """Walks shapes as the GS does (pairs of lines, left to right) and counts cells and page changes."""

    def __init__(s):
        s.page_h, s.depth = 64, True; s.now = [None, None]; s.n = {}

    def row(s, x0, x1, y, kind):  # pixels x0..x1 of the pair of lines y, y+1
        n = s.n
        for i, w in enumerate((64, 32 if s.depth else 64)):
            a, b, line = x0 // w, x1 // w, y // s.page_h
            changes = (s.now[i] != (a, line)) + (b - a)
            s.now[i] = (b, line)
            n[f"{kind}_page{i}"] = n.get(f"{kind}_page{i}", 0) + changes

    def shape(s, pts, box, textured, kind):
        x0b, x1b, y0b, y1b = box
        top = max(math.ceil(min(p[1] for p in pts)), y0b); end = min(math.ceil(max(p[1] for p in pts)), y1b)
        cell = 4 if textured else 8; edges = [(pts[i - 1], p) for i, p in enumerate(pts)]
        cells = pixels = 0; y = top
        while y < end:
            lo, hi, pair = 1e9, -1, y & ~1
            while y < end and y & ~1 == pair:
                xs = [a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) for a, b in edges if (a[1] <= y) != (b[1] <= y)]
                if xs:
                    l, h = max(math.ceil(min(xs)), x0b), min(math.ceil(max(xs)), x1b) - 1
                    if h >= l: lo, hi = min(lo, l), max(hi, h); pixels += h - l + 1
                y += 1
            if hi >= lo:
                cells += hi // cell - lo // cell + 1
                s.row(lo, hi, pair, kind)
        s.n[kind + "_cells"] = s.n.get(kind + "_cells", 0) + cells
        s.n[kind + "_pixels"] = s.n.get(kind + "_pixels", 0) + pixels
        s.n[kind + "_shapes"] = s.n.get(kind + "_shapes", 0) + (cells > 0)
        return cells

    def load(s):
        g = lambda k: s.n.get(k, 0)
        mid = lambda k: [g(k + "_page0"), (g(k + "_page0") + g(k + "_page1")) / 2, g(k + "_page1")]
        return dict(stamps=g("tri_cells"), pages=mid("tri"), soft_stamps=g("soft_cells"), soft_pages=mid("soft"),
                    sprite_stamps=g("flat_cells"), wide_pages=mid("flat"))


def from_dump(path):
    """Counts each frame of a GS dump through tools/gsdump_stats.py."""
    spec = importlib.util.spec_from_file_location("gsdump_stats", pathlib.Path(__file__).with_name("gsdump_stats.py"))
    argv, sys.argv = sys.argv, ["gsdump_stats"]
    try: stats = importlib.util.module_from_spec(spec); spec.loader.exec_module(stats)
    finally: sys.argv = argv
    frames = []

    class Counted(stats.GS):
        def __init__(s):
            super().__init__(); s.p = Pages(); s.zbuf, s.test = 0, 0; s.v = s.t = 0; s.batch = 0

        def kick(s, x, y, draw):
            kind = s.prim & 7; s.v += kind in (3, 4, 5)
            q = s.queue + [(x / 16, y / 16)]
            if draw and kind in (3, 4, 5, 6) and len(q) >= stats.NEED[kind]:
                c = s.prim >> 9 & 1; ox, oy = s.offset[c]; pts = [(a - ox, b - oy) for a, b in q[-stats.NEED[kind]:]]
                s.p.depth = bool(s.test >> 16 & 1) and (s.test >> 17 & 3 > 1 or not s.zbuf >> 32 & 1)
                if kind == 6:
                    (a, b), (e, f) = pts; pts = [(a, b), (e, b), (e, f), (a, f)]
                s.p.shape(pts, s.box[c], bool(s.prim & 16), "flat" if kind == 6 else "soft" if s.prim & 64 else "tri")
            super().kick(x, y, draw)

        def reg(s, r, v):
            if r == 0: s.batch += v & 7 in (3, 4, 5)
            elif r in (0x47, 0x48): s.test = v
            elif r in (0x4e, 0x4f): s.zbuf = v
            elif r in (0x4c, 0x4d): s.p.page_h = 64 if v >> 24 & 2 else 32
            super().reg(r, v)

        def end(s, regs):
            n = s.now
            if n["tri"]:
                d = dict(triangles=n["tri"], vertices=s.v, batches=s.batch, rects=n["sprite"], textures=n["tex0"], upload_mib=n["upload"] / 2**20)
                g = lambda k: s.p.n.get(k + "_pixels", 0) / SCREEN
                print(f"screens drawn: triangles {g('tri'):.2f}, blended {g('soft'):.2f}, sprites {g('flat'):.2f}; {s.p.n.get('tri_shapes', 0)} triangles touch a pixel")
                frames.append({**d, **s.p.load()})
            s.p.n = {}; s.v = s.batch = 0
            super().end(regs)

    stats.GS = Counted  # ty: ignore[missing-attribute]
    stats.read(path)
    return frames


def from_room(path, at=None):
    """The camera of runtime/core/view.cpp at one place, looking 16 ways; returns the dearest view."""
    d = pathlib.Path(path).read_bytes()
    magic, version, textures, count = struct.unpack_from("<4s3I", d); batch_at, = struct.unpack_from("<I", d, 24)
    if len(d) < 80 or version != 3 or batch_at + 48 * count > len(d): sys.exit("not a room file, or a damaged one")
    eye = at or [a + b for a, b in zip(struct.unpack_from("<3f", d, 32), (0, 0, 100))]
    batches = [struct.unpack_from("<3I8f4x", d, batch_at + 48 * i) for i in range(count)]
    f = WIDTH / 2 / 0.76732699; fy = f * (HEIGHT / 3) / (WIDTH / 4); dot = lambda a, b: sum(x * y for x, y in zip(a, b))
    best = None
    for turn in range(16):
        s, c = math.sin(turn * math.pi / 8), math.cos(turn * math.pi / 8)
        ahead, right, up = (c, s, 0), (s, -c, 0), (0, 0, 1)
        planes = lambda kx, ky, near: [(ahead, near)] + [([a + q * k for a, q in zip(ahead, axis)], 0) for axis, k in ((right, kx), (right, -kx), (up, ky), (up, -ky))]
        seen, guard = planes(f / 256, fy / 224, 6), planes(f / 2006, fy / 2006, 6.12)
        corner = lambda b, n, far: [b[8 + k] if (n[k] > 0) == far else b[4 + k] for k in range(3)]
        out = lambda b, ps, far: any(dot(n, corner(b, n, far)) - dot(n, eye) - near < 0 for n, near in ps)
        p, load = Pages(), dict(triangles=0, vertices=0, batches=0, culled=0, cut_batches=0, cut_triangles=0); used = None; load["textures"] = 0
        for b in batches:
            if out(b, seen, True): load["culled"] += 1; continue
            load["batches"] += 1; load["triangles"] += b[2] // 3; load["vertices"] += b[2]; load["textures"] += b[0] != used; used = b[0]
            cut = out(b, guard, False); load["cut_batches"] += cut
            begin = [(int(b[4 + k] / b[7]) + int(b[8 + k] / b[7])) >> 1 for k in range(3)]
            v = [[(o + x) * b[7] for o, x in zip(begin, struct.unpack_from("<3h", d, b[1] + 28 + 6 * k))] for k in range(b[2])]
            v = [(dot(right, q), dot(up, q), dot(ahead, q)) for q in ([x - y for x, y in zip(q, eye)] for q in v)]
            for i in range(0, b[2], 3):
                t = v[i:i + 3]; n = sum(q[2] < 6 for q in t)
                if n == 3: continue
                if n:  # cut at the near plane
                    load["cut_triangles"] += 1; o = []
                    for j, q in enumerate(t):
                        a = t[j - 1]
                        if (a[2] < 6) != (q[2] < 6): k = (6 - a[2]) / (q[2] - a[2]); o.append([x + (y - x) * k for x, y in zip(a, q)])
                        if q[2] >= 6: o.append(q)
                    t = o
                p.shape([(256 + q[0] * f / q[2], 224 - q[1] * fy / q[2]) for q in t], (0, WIDTH, 0, HEIGHT), True, "tri")
        for x in range(0, WIDTH, 32):  # the clear, as chain.cpp does it
            p.shape([(x, 0), (x + 32, 0), (x + 32, HEIGHT), (x, HEIGHT)], (0, WIDTH, 0, HEIGHT), False, "flat")
        load.update(p.load(), rects=WIDTH // 32)
        time = estimate(load)["TOTAL"][1]
        if best is None or time > best[0]: best = (time, load, turn)
    return best[1], best[2]


# Not ours, and drawn by other VU1 programs: strips need 1.1 to 1.3 vertices for a triangle. So only the
# GS side is tested, and the last column says how long a VU1 loop they could afford.
GAMES = [  # name, frame in ms it is known for, load
    ("SCEE survey, average game, 1/30 s", 33.4, dict(triangles=52000, screens=8, image_screens=4.6, upload_mib=1.43)),
    ("SCEE survey, fastest, 1/60 s", 16.7, dict(triangles=125000, screens=9, image_screens=3, upload_mib=0.5)),
    ("San Andreas, busiest street", 33.4, dict(triangles=27900, screens=7.8, image_screens=9.4, upload_mib=1.9)),
    ("San Andreas, riot with smoke", 33.4, dict(triangles=18700, screens=4.0, blend_screens=16.8, image_screens=9.4, upload_mib=1.5)),
    ("God of War II, busiest moment", 16.7, dict(triangles=88500, screens=14.9, image_screens=15.0, upload_mib=0.7)),
]


def reference():
    print(f"{'':36}goal ms   GS ms low/expected/high   verdict        VU1 cycles a vertex")
    for name, goal, load in GAMES:
        r = estimate({**load, "vertices": round(load["triangles"] * 1.2), "strips_ok": 1}, ee=False)["= GS"]
        word = "fits" if r[1] <= goal else "only if cheap" if r[0] <= goal else "MODEL WRONG"
        print(f"{name:36}{goal:6.1f}{'/'.join(f'{v:.1f}' for v in r):>25}      {word:<15}{goal * EE / load['triangles'] / 1.2:6.0f}")


def sensitivity(load, overlap):
    base = estimate(load, overlap)["TOTAL"]; rows = []
    for k, v in list(C.items()):
        C[k] = (v[0], v[2], v[1]); t = estimate(load, overlap)["TOTAL"]; one = t[1] - base[1]
        # v at its low value while all others are in the middle, and at its middle while all others are high
        C[k] = (v[0], v[0], v[1]); low = estimate(load, overlap)["TOTAL"][1]
        rows.append((base[2] - t[2], base[1] + one, low, k)); C[k] = v
    print(f"total {base[0]:.1f} / {base[1]:.1f} / {base[2]:.1f} ms\n  constant        alone low..high    the high total falls by, if it proves to be the middle value")
    for fall, hi, lo, k in sorted(rows, reverse=True)[:12]: print(f"  {k:<14}{lo:7.1f}..{hi:<7.1f}{fall:10.1f}")


def check():
    near = lambda a, b, e=0.005: abs(a - b) <= e * max(abs(b), 1e-9)
    # 1: one full batch: 24 x 34 + 30 = 846 cycles on VU1, 24 x 43 + 30 = 1,062 with a tint. 217
    # quadwords for the GIF, one a bus cycle: 434 cycles of VU1.
    r = estimate(dict(triangles=24, batches=1))
    assert near(r["VU1"][1], 846 / EE) and near(r["GIF transfer"][1], 217 / GS) and near(r["GIF transfer"][1], 434 / EE)
    assert near(estimate(dict(triangles=24, tinted=24, batches=1))["VU1"][1], 1062 / EE)
    # 2: 24,000 triangles in 1,000 batches: 846,000 cycles, 2.87 ms.
    r = estimate(dict(triangles=24000, batches=1000)); assert near(r["VU1"][1], 2.869)
    assert near(r["GS setup"][0], 48000 / GS)
    # 3: cells. A 512 x 448 untextured sprite: 64 x 224 cells; 8 page changes in each pair of lines.
    p = Pages(); p.shape([(0, 0), (512, 0), (512, 448), (0, 448)], (0, 512, 0, 448), False, "flat")
    assert p.n["flat_cells"] == 14336 and p.n["flat_page0"] == 8 * 224 and p.n["flat_page1"] == 16 * 224
    # 4: the same in strips 32 wide: 7 pages down each strip, a page is 64 high.
    p = Pages()
    for x in range(0, 512, 32): p.shape([(x, 0), (x + 32, 0), (x + 32, 448), (x, 448)], (0, 512, 0, 448), False, "flat")
    assert p.n["flat_cells"] == 14336 and p.n["flat_page1"] == 16 * 7
    # 5: a triangle of 8 x 8: lines of 8,7,..1 pixels; pairs touch 2,2,1,1 cells of 4 x 2.
    p = Pages(); assert p.shape([(0, 0), (8, 0), (0, 8)], (0, 512, 0, 448), True, "tri") == 6 and p.n["tri_pixels"] == 36
    # 6: the average-cells rule against counted ones, for random triangles.
    import random
    rnd = random.Random(1); counted = ruled = 0
    for _ in range(3000):
        a, b = rnd.uniform(20, 400), rnd.uniform(20, 400); t = [(a + rnd.uniform(-9, 9), b + rnd.uniform(-9, 9)) for _ in range(3)]
        xs, ys = [q[0] for q in t], [q[1] for q in t]
        area = abs((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])) / 2
        counted += Pages().shape(t, (0, 512, 0, 448), True, "tri"); ruled += expected_stamps(area, max(xs) - min(xs), max(ys) - min(ys))
    assert 0.85 < counted / ruled < 1.05, counted / ruled
    # 7: serial is the sum, overlapped the larger.
    q = dict(triangles=1000, batches=42, sim_us=5000); a, b = estimate(q), estimate(q, overlap=True)
    assert near(a["TOTAL"][1], a["= EE"][1] + a["= GPU"][1]) and near(b["TOTAL"][1], max(a["= EE"][1], a["= GPU"][1]))
    # 8: the constants of VU1 still belong to the program: a loop runs from its label past the branch's
    # delay slot; besides it a batch takes what comes before the first loop and the three pairs of the end.
    code = [l.split(";")[0] for l in (pathlib.Path(__file__).parent.parent / SOURCE_VU).read_text().splitlines()]
    code = [l.strip() for l in code if l.strip() and not l.strip().startswith(".")]
    code = code[code.index("World_CodeStart:") + 1:]
    for name, key in (("packed", "vu_white"), ("packed_tinted", "vu_tinted"), ("people", "vu_people")):
        at = code.index(name + ":"); n = next(i for i, l in enumerate(code) if l.endswith("VI07," + name)) + 1 - at
        assert n == C[key][1], f"world.vsm changed: {n} pairs in {name}; run test_world_vsm.py and update the constants"
    assert code.index("white:") + 3 == C["vu_batch"][1], "world.vsm changed before its loops"
    print(f"ok: 8 cases; counted / ruled cells {counted / ruled:.2f}")


def main(args):
    flags = {a for a in args if a.startswith("--")}; extra = dict(a.split("=", 1) for a in args if "=" in a)
    bad = set(extra) - set(LOAD)
    if bad: sys.exit("unknown: " + ", ".join(bad))
    extra = {k: float(v) for k, v in extra.items()}; value = lambda f: args[args.index(f) + 1]
    overlap, ee = "--overlap" in flags, "--no-ee" not in flags
    if "--check" in flags: return check()
    if "--reference" in flags: return reference()
    if "--dump" in flags:
        for i, load in enumerate(from_dump(value("--dump"))):
            load.update(extra); counted(load); show(f"frame {i + 1}", load, overlap, ee)
    elif "--room" in flags:
        load, turn = from_room(value("--room"), [float(x) for x in value("--at").split(",")] if "--at" in flags else None)
        load.update(extra); counted(load); show(f"dearest view, {turn * 22.5:.0f} degrees", load, overlap, ee)
    elif "--sensitivity" in flags: sensitivity(extra, overlap)
    elif extra: show("given numbers", extra, overlap, ee)
    else: print(__doc__)


def counted(load):
    f = lambda v: "/".join(f"{x:.0f}" for x in v) if isinstance(v, list) else f"{v:.2f}".rstrip("0").rstrip(".") if isinstance(v, float) else v
    print("counted:", ", ".join(f"{k} {f(v)}" for k, v in load.items() if v))


if __name__ == "__main__": main(sys.argv[1:])
