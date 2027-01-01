#!/usr/bin/env python3
"""The disc that measures a console by itself (runtime/bench), its results, and docs/experiments.md.

  bench.py data                        takes the demo room and models out of a disc made by roomtool
  (then: . tools/ps2env.sh && make -C runtime/bench)
  bench.py image [--mib 4470]          build/bench/bench.iso, for a DVD-R; smaller for a quick look
  bench.py run [name] [--elf]          PCSX2: waits for the results, a picture of every page, build/bench/<name>.txt
  bench.py read <file.txt>             checks what was typed from the screen and compares it with the registry
  bench.py compare <a.txt> <b.txt> ... the same numbers from several runs or consoles side by side
  bench.py value                       which constant of cost.py moves the worst fight, and by how much
  bench.py check                       tests of this file: check numbers, and constants put in come out again
  bench.py registry                    the predictions that cost.py gives now, against those in the registry
Typed lines look like the screen: `F01 28800 28812 29100 57`; also `ROM 0170ED20030227 31`. Order and empty lines
do not matter. Numbers from PCSX2 say nothing about a console: it charges no cache misses and no page changes.
"""
import re, shutil, struct, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "bench"
REGISTRY = ROOT / "docs" / "experiments.md"
SECTOR, FRONT = 2048, 8192  # FRONT: sectors before the padding, as in runtime/bench/disc.cpp
MOST = 9999999
WORST = dict(triangles=19500, tinted=5500, batches=800, sprites=50, blend_screens=3, sim_us=1700, figures=4, parts=49, cut_batches=25,
             cut_triangles=35, culled=87, rects=69, textures=67, sprite_screens=0.8, screens=1.83)  # docs/cost-model.md


# The frame of R03 and R06, counted by `cost.py --dump` in a GS dump of the scene page (PCSX2, 2026-12-23), with the
# counts of R21 and R24. No constant of cost.py was fitted to it, so it can test the model as a whole.
FRAME = dict(triangles=20272, vertices=61029, batches=882, tinted=5500, rects=127, textures=88, stamps=114286, pages=(8241, 12764, 17287),
             soft_stamps=52325, soft_pages=(3562, 5443, 7324), sprite_stamps=14936, wide_pages=(209, 209, 209),
             figures=4, parts=49, called=49, called_batches=263, sprites=28, culled=21, cut_batches=12, cut_triangles=38)


def cost():
    sys.path.insert(0, str(ROOT / "tools"))
    import cost as model
    return model


# ---- The lines on the screen ---------------------------------------------------------------------
def check(text):
    """ISO 7064, MOD 97-10, as page() in runtime/bench/screen.cpp."""
    r = 0
    for c in text.upper():
        v = int(c) if c.isdigit() else ord(c) - 55 if "A" <= c <= "Z" else 36
        r = (r * (10 if v < 10 else 100) + v) % 97
    return 98 - r * 100 % 97


def format_line(name, a, b, c): return f"{name} {a} {b} {c} {check(f'{name}{a:07}{b:07}{c:07}'):02}"


def parse(text):
    """Returns ({id: (min, median, max)}, {ROM, MODEL}, [complaints])."""
    lines, about, wrong = {}, {}, []
    for number, raw in enumerate(text.splitlines(), 1):
        w = raw.split("#")[0].upper().split()
        if not w: continue
        try:
            if w[0] in ("ROM", "MODEL"):
                if len(w) != 3 or check(w[0] + w[1]) != int(w[2]): raise ValueError
                about[w[0]] = w[1]
                continue
            if not re.fullmatch(r"[A-Z]\d\d", w[0]) or len(w) != 5: raise ValueError
            a, b, c = map(int, w[1:4])
            if max(a, b, c) > MOST or check(f"{w[0]}{a:07}{b:07}{c:07}") != int(w[4]): raise ValueError
            if w[0] in lines and lines[w[0]] != (a, b, c): raise ValueError
            lines[w[0]] = (a, b, c)
        except ValueError: wrong.append(f"line {number}: {raw.strip()!r} does not match its last number; look at the photo again")
    return lines, about, wrong


# ---- What the lines mean -------------------------------------------------------------------------
class Range:
    """min, median, max. Sums and quotients keep every value that the runs allow (interval arithmetic)."""
    def __init__(s, low, mid, high): s.v = (low, mid, high)
    def __sub__(s, o): o = as_range(o); return Range(s.v[0] - o.v[2], s.v[1] - o.v[1], s.v[2] - o.v[0])
    def __add__(s, o): o = as_range(o); return Range(*(a + b for a, b in zip(s.v, o.v)))
    def __truediv__(s, o):
        o = as_range(o)
        if o.v[0] <= 0 <= o.v[2]: raise ZeroDivisionError
        q = [a / b for a in (s.v[0], s.v[2]) for b in (o.v[0], o.v[2])]
        return Range(min(q), s.v[1] / o.v[1], max(q))
    def __mul__(s, k): k = float(k); return Range(*sorted((s.v[0] * k, s.v[1] * k, s.v[2] * k)))
    def over(s, k): return Range(*sorted(k / x for x in s.v))  # k / s


def as_range(x): return x if isinstance(x, Range) else Range(x, x, x)


BATCHES, HOPS, STRIP = 256, 2048, 8192  # as in runtime/bench
MIB = 1048576


def metrics(m, reference=None):
    """Every experiment's quantity from the measured lines; those whose lines are missing are left out.
    EE cycles are halved where the model counts in GS or bus cycles. `reference`: a PCSX2 run, for sim_factor."""
    out = {}
    def put(name, f):
        try: out[name] = as_range(f())
        except (KeyError, ZeroDivisionError): pass
    T = lambda k: Range(*m[k])
    gs = lambda a, b, n: (T(a) - T(b)) / (2 * n)  # GS cycles for each of n
    fact = lambda k, i: m[k][i]
    put("page", lambda: gs("P02", "P01", HOPS))
    put("page_down", lambda: gs("P03", "P01", HOPS))
    put("page_far", lambda: gs("P04", "P01", HOPS))
    put("page_texture", lambda: gs("P09", "P08", HOPS))
    put("page_wide", lambda: (T("F06") - T("F04")) / (2 * (8 * 224 - 56)))
    # Loads for each 64 pixels of a pair of lines: 0 when a shape 64 wide with depth stays in its page, up to 2.
    put("shared_buffer", lambda: (T("F13") - T("F12")) / ((T("P02") - T("P01")) / HOPS) / (8 * 224))
    put("texel_loads", lambda: (T("R03") - T("R04")) / fact("R20", 0) / ((T("P09") - T("P08")) / HOPS))
    put("sim_factor", lambda: Range(*(a / b for a, b in zip(m["R01"], reference["R01"]))))
    put("sim_us", lambda: T("R01") / 294.912)
    put("batch_seen", lambda: (T("C01") - T("C00")) / 1024)
    put("batch_culled", lambda: (T("C02") - T("C00")) / 1024)
    put("cut_test", lambda: ((T("C03") - T("C00")) - out["batch_seen"] * 32) / (32 * 24))
    put("cut_made", lambda: (T("C04") - T("C03")) / fact("C09", 1))
    put("part", lambda: ((T("C05") - T("C00")) - out["batch_seen"] * fact("C09", 0)) / 48)
    put("part_called", lambda: (T("C10") - T("C00")) / 48)
    put("unpack", lambda: T("L02") / 1024)
    put("unpack_mmi", lambda: T("L03") / T("L02"))
    put("sprite", lambda: (T("C06") - T("C00")) / 48)
    put("rect", lambda: (T("C07") - T("C00")) / 256)
    put("figure", lambda: (T("R08") - T("R07")) / (fact("R21", 2) / 12))
    put("flush_cache", lambda: T("M08"))
    put("cache_line", lambda: T("M01") / 4096)
    # 72 and 24 vertices: the difference is 48 vertices or 16 triangles, the rest belongs to the batch.
    slope = lambda a, b, k: (T(a) - T(b)) / (BATCHES * k)
    put("vif_vertex", lambda: slope("V05", "V06", 48) / 2)
    put("vif_batch", lambda: (T("V06") / BATCHES - slope("V05", "V06", 48) * 24) / 2)
    put("vu_white", lambda: slope("V01", "V02", 16))
    put("vu_tinted", lambda: slope("V03", "V04", 16))
    put("vu_batch", lambda: T("V02") / BATCHES - slope("V01", "V02", 16) * 8)
    put("wait_matrix", lambda: (T("V08") - T("V01")) / BATCHES)
    put("wait_texture", lambda: (T("V09") - T("V01")) / BATCHES)
    put("tag", lambda: gs("D02", "D01", 1024))
    put("gif_qword", lambda: (T("U01")) / (2 * 16384))
    put("upload_mb_s", lambda: T("U03").over(4 * 65536 * 294.912))
    put("setup", lambda: (T("T12") - T("N01")) / (2 * STRIP))
    put("setup_sprite", lambda: (T("T15") - T("N01")) / STRIP)
    put("fog", lambda: (T("T14") - T("T12")) / (2 * STRIP))
    put("gs_other", lambda: T("K01") / T("K02"))
    put("bilinear", lambda: (T("B02") - T("N01")) / (T("B01") - T("N01")))
    put("blend_depth", lambda: (T("B05") - T("N01")) / (T("B02") - T("N01")))
    put("cell_textured", lambda: (T("B01") - T("N01")) / (2 * 512 * 448 / 8))
    put("cell_flat", lambda: (T("F03") - T("N01")) / (2 * 512 * 448 / 16))
    put("ee_beside_dma", lambda: T("S02") / T("S04"))
    put("dma_beside_ee", lambda: T("S03") / T("S01"))
    put("ee_beside_frame", lambda: T("R12") / T("S04"))
    put("frame_gpu", lambda: T("R03") / 294912)
    put("frame_build", lambda: (T("R06") + T("R08")) / 294912)
    put("clocks", lambda: T("N00") / (5898240 if fact("N02", 0) else 4920115.2))
    # What docs/vu1.md assumes: the first pair that reads the new value, and waiting, from pairs that need each other.
    for name, k in (("vu_q", "A01"), ("vu_mac", "A02"), ("vu_clip", "A03")): put(name, lambda k=k: T(k))
    put("vu_vf", lambda: (T("A04") - T("A05")) / (128 * 64) + 1)
    put("vu_load", lambda: (T("A06") - T("A05")) / (64 * 64) + 1)
    put("vu_wrong", lambda: sum(m[k][0] for k in ("A11", "A12", "A13", "A14")))
    put("vu_rounding", lambda: sum(m[k][1] for k in ("A11", "A12", "A13")) / sum(m["A15"][:2]))
    chunk = 1024 * SECTOR  # bytes; in microseconds: MB/s
    put("disc_inner", lambda: T("W01").over(chunk))
    put("disc_middle", lambda: T("W02").over(chunk))
    put("disc_outer", lambda: T("W03").over(chunk))
    # The 16 sectors that come with a seek are 32 KiB; at the inner speed.
    seek = lambda k: (T(k) - T("W01") / 64) / 1000
    for name, k in (("seek_8", "W12"), ("seek_27", "W13"), ("seek_128", "W14"), ("seek_1024", "W15"), ("seek_full", "W16")): put(name, lambda k=k: seek(k))
    put("ee_beside_disc", lambda: T("W22") / T("W21"))
    put("two_streams", lambda: T("W23") / 1000)
    if any(m.get("W30", (0,))):
        for name in [n for n in out if n.startswith(("disc", "seek", "two_s", "ee_beside_disc"))]: del out[name]
    return out


# ---- The registry --------------------------------------------------------------------------------
def registry():
    """Rows of docs/experiments.md: {quantity: (number, low, expected, high)}; None where nothing is predicted."""
    rows = {}
    for line in REGISTRY.read_text("utf-8").splitlines():
        c = [x.strip() for x in line.strip().strip("|").split("|")]
        if len(c) < 6 or not re.fullmatch(r"E\d+", c[0]): continue
        name = re.search(r"`(\w+)`", c[1])[1]
        values = [None if x in ("", "-") else float(x.replace(",", "")) for x in c[3:6]]
        rows[name] = (c[0], *values)
    return rows


def predictions():
    """What cost.py says now, for every quantity that it has a constant for."""
    C = cost().C; out = {k: C[k] for k in C}
    out["page_texture"] = out["page_down"] = out["page_far"] = C["page"]
    fill = [72 * v * 2 for v in C["vif_vertex"]]
    out["wait_matrix"], out["wait_texture"] = tuple(fill), tuple(f + 3 * 72 * 2 for f in fill)
    out["tag"] = C["vif_batch"]
    out["frame_gpu"], out["frame_build"] = frame_time()
    return out


def number(x): return f"{x:,.0f}" if abs(x) >= 1000 else f"{x:.1f}" if abs(x) >= 100 else f"{x:.2f}" if abs(x) >= 10 else f"{x + 0.0:.3f}"


def frame_time(C=None):
    """(GPU, chain building) in ms of FRAME, with cost.py's constants or others: ({name: (low, expected, high)})."""
    model = cost(); old = dict(model.C)
    try: model.C.update(C or {}); rows = model.estimate(FRAME)
    finally: model.C.clear(); model.C.update(old)
    return tuple(rows["= GPU"]), tuple(rows["EE chain building"])


def family(rom):
    """Only what the ROM's version says for certain enough; the label on the console is better."""
    n = int(rom[:4]) if rom[:4].isdigit() else 0
    kind = "unknown" if not n else "large model (before SCPH-70000)" if n < 200 else "SCPH-70000 series" if n < 220 else "SCPH-75000 or later: its I/O processor is emulated"
    return kind + ", " + {"J": "Japan", "A": "America", "E": "Europe", "H": "Asia", "C": "China"}.get(rom[4:5], "region " + rom[4:5])


def report(lines, about, emulator, reference=None):
    print(f"ROM {about.get('ROM', 'unknown')}, model {about.get('MODEL', 'unknown')}: {family(about.get('ROM', ''))}" + ("" if not emulator else
          "\nThis ran in PCSX2. Its numbers are NOT evidence about a console: they only show that the program works."))
    if not emulator and "F03" in lines and lines["F03"][1] < 28672:  # 512 x 448 pixels, at most 16 a GS cycle
        print("WARNING: a picture was filled faster than any GS can. This was an emulator; do not use a line of it.")
    if reference and reference.get("Z02") != lines.get("Z02"):
        print("NOTE: build/bench/pcsx2.txt is from another build of the bench: no sim_factor. Make it again with `bench.py run`."); reference = None
    unsteady = [k for k, (a, b, c) in lines.items() if k[0] in "FPBTUKVDSMC" and k != "C09" and c - a > 0.1 * b]
    if unsteady: print("NOTE: more than 10% between the runs of", ", ".join(unsteady), "- see the maximum, and measure this console again.")
    rows, found, C = registry(), metrics(lines, reference), cost().C
    print(f"\n{'':4} {'quantity':<16}{'predicted low / expected / high':>34}{'measured min / median / max':>34}")
    new = []
    for name, (number_, *want) in rows.items():
        if name not in found:
            print(f"{number_:<4} {name:<16}{'':>34}{'not measured':>34}"); continue
        v = found[name].v
        if emulator: verdict = ""  # agreeing or not, PCSX2 decides nothing
        elif want[1] is None: verdict = "no prediction"
        else:
            known = [x for x in want if x is not None]
            low, high = (min(known), float("inf") if want[2] is None else max(known))
            verdict = "inside" if low <= v[1] <= high else "REFUTED: outside"
        show = lambda t: " / ".join("-" if x is None else number(x) for x in t)
        print(f"{number_:<4} {name:<16}{show(want):>34}{show(v):>34}  {verdict}")
        if name in C and not emulator: new.append((name, v))
    if new:
        print("\nFor cost.py, this console only; take the widest range over all consoles measured:")
        for name, v in new:
            t = tuple(reversed(v)) if name == "upload_mb_s" else v
            print(f'    "{name}": ({", ".join(f"{x:.4g}" for x in t)}),')
        # What was measured singly has to explain the whole frame, which was not used for any constant.
        gpu, build = frame_time({k: tuple(reversed(v)) if k == "upload_mb_s" else v for k, v in new})
        for what, name, want in (("GPU", "frame_gpu", gpu), ("chain", "frame_build", build)):
            if name in found:
                v = found[name].v[1]; good = min(want) <= v <= max(want)
                print(f"Whole frame, {what}: {v:.2f} ms measured, {' / '.join(number(x) for x in want)} from the constants just measured: " + ("the model holds" if good else "THE MODEL IS WRONG, not only a constant"))
    elif emulator: print("\nNo ranges for cost.py: this was the emulator.")
    if reference:
        for k in ("R20", "R21", "R22", "R23"):
            if k in lines and k in reference and lines[k] != reference[k]:
                print(f"NOTE: {k} differs from the emulator's {reference[k]}: the fight went another way, so R01 to R12 are about other work."); break
    if "Z01" in lines and lines["Z01"][2]: print("WARNING: a transfer did not finish within a second; do not trust this run.")
    if "W30" in lines and any(lines["W30"]): print("WARNING: read errors, retries or wrong sectors:", lines["W30"], "- the disc's times are not to be used.")
    if "W00" in lines and lines["W00"][2] != 1: print("No disc tests: disc type", lines["W00"][0], "is not our image, or it has no padding.")


def value():
    model = cost(); C = model.C; base = model.estimate(WORST)["TOTAL"]; rows = []
    def total(k, v):
        old = C[k]; C[k] = (v,) * 3; t = model.estimate(WORST)["TOTAL"]; C[k] = old; return t
    for k, v in list(C.items()):
        low, high = total(k, v[0]), total(k, v[2])
        rows.append((max(abs(a - b) for a, b in zip(high, low)), abs(high[1] - low[1]), base[2] - total(k, v[1])[2], k))
    # Not a constant but as uncertain: how often a triangle changes the page of the picture.
    n = WORST["triangles"]; area = WORST["screens"] * model.SCREEN; side = 1.6 * (area / n) ** 0.5
    counted = lambda k: {"stamps": n * model.expected_stamps(area / n, side, side), "pages": [n * k + area / 100] * 3}  # as estimate() does
    t = [model.estimate({**WORST, **counted(k)})["TOTAL"] for k in (0.3, 0.4, 0.8)]
    rows.append((max(abs(a - b) for a, b in zip(t[2], t[0])), abs(t[2][1] - t[0][1]), base[2] - t[1][2], "shared_buffer (pages a triangle)"))
    def critical(k, case):  # the value at which the fight no longer fits into two fields of NTSC
        rising = C[k][2] >= C[k][0]; a, b = C[k][0], C[k][2] * (30 if rising else 1 / 30)
        if total(k, b)[case] < 2000 / 59.94: return "-"
        for _ in range(50):
            mid = (a + b) / 2; a, b = (mid, b) if total(k, mid)[case] < 2000 / 59.94 else (a, mid)
        return number(b)
    print(f"worst fight {base[0]:.2f} / {base[1]:.2f} / {base[2]:.2f} ms\n{'':34}{'swing':>7}{'expected':>10}{'high falls':>12}{'too slow at':>14}{'others high':>13}")
    for r in sorted(rows, reverse=True): print(f"{r[3]:<34}{r[0]:7.2f}{r[1]:10.2f}{r[2]:12.2f}" + (f"{critical(r[3], 1):>14}{critical(r[3], 2):>13}" if r[3] in C and r[0] > 0.3 else ""))
    print("swing: most that the total changes between the constant's low and high, the others all low, all expected or all high;\n"
          "expected: the same with the others expected; high falls: how much the high total falls if the constant is the expected one;\n"
          "too slow at: the value at which the fight misses 33.4 ms, the others expected, or all high")


# ---- Making and running it -----------------------------------------------------------------------
def data():
    """The room and models of the demo, which code makes; nothing from a game."""
    OUT.mkdir(parents=True, exist_ok=True)
    def tool(name, package):
        built = next((p for p in (ROOT / f"target/release/{name}.exe", ROOT / f"target/release/{name}") if p.exists()), None)
        return [str(built)] if built else ["cargo", "run", "--release", "-j", "2", "-p", package, "--"]
    elf, disc = OUT / "any.elf", OUT / "kiln.iso"
    elf.write_bytes(b"\x7fELF" + bytes(60))  # roomtool wants an engine; only the files beside it matter
    subprocess.run([*tool("roomtool", "roomtool"), "disc", str(disc), str(elf), "auto"], cwd=ROOT, check=True)
    d = disc.read_bytes(); at = struct.unpack_from("<I", d, 16 * SECTOR + 158)[0] * SECTOR; found = {}
    while d[at]:
        name = d[at + 33:at + 33 + d[at + 32]].split(b";")[0].decode("latin-1")
        start, size = (struct.unpack_from("<I", d, at + k)[0] for k in (2, 10))
        found[name] = d[start * SECTOR:start * SECTOR + size]; at += d[at]
    (OUT / "kiln.packed").write_bytes(found["ROOM00.DAT"]); (OUT / "kiln.models").write_bytes(found["MODELS.DAT"])
    subprocess.run([*tool("fnvpack", "pack"), "back", str(OUT / "kiln.packed"), str(OUT / "kiln.room")], cwd=ROOT, check=True)
    make_answers()
    print(f"kiln.room {(OUT / 'kiln.room').stat().st_size:,}, packed {len(found['ROOM00.DAT']):,}, and kiln.models {len(found['MODELS.DAT']):,} bytes in {OUT}")


def make_answers():
    """Batches of every size with both kinds of tint, and what world.vsm must make of them, bit for bit, by the plain
    definition in test_world_vsm.py: quadwords n; 8 constants; n positions, uv, colours; n times ST, RGBAQ, XYZ2."""
    sys.path.insert(0, str(ROOT / "tools"))
    import random, test_world_vsm as vsm
    rnd = random.Random(1); out = []; count = 0
    pad = lambda v: [*v, *[0x7fc00000] * (4 - len(v))]  # a value that spoils what uses it
    for n in range(3, vsm.BATCH + 1, 3):
        for white in (True, False):
            constants, vertices, _ = vsm.make_batch(rnd, n, "white" if white else "tinted", rnd.random() < 0.25); count += 1; outside = []
            out += [n, 0, 0, 0]; out += [x for row in constants for x in pad(row)]
            for kind in range(3): out += [x for v in vertices for x in pad(v[kind])]
            for i, v in enumerate(vertices):
                st, colour, xyz, far = vsm.reference(constants, *v); outside.append(far)
                out += [*st, 0, *colour, *xyz, (i % 3 == 2 and any(outside[-3:])) | far << 1]
    (OUT / "answers.bin").write_bytes(struct.pack(f"<{len(out) + 4}I", count, 0, 0, 0, *(x & 0xffffffff for x in out)))


def image(mib=4470):
    """An ISO 9660 image as converter/crates/iso writes it, but streamed: with its padding it is too large for memory."""
    both = lambda n: struct.pack("<I", n) + struct.pack(">I", n)
    short = lambda n: struct.pack("<H", n) + struct.pack(">H", n)
    def entry(name, start, size, flags=0):
        length = (33 + len(name) + 1) & ~1
        return (bytes([length, 0]) + both(start) + both(size) + bytes([126, 1, 1, 0, 0, 0, 0, flags, 0, 0]) + short(1) + bytes([len(name)]) + name).ljust(length, b"\0")
    elf = (OUT / "bench.elf").read_bytes(); total = mib * 512
    config = b"BOOT2 = cdrom0:\\BNCH_000.01;1\r\nVER = 1.00\r\nVMODE = NTSC\r\n"
    if FRONT * 5 > total: sys.exit("too small for the disc tests: --mib 80 at least")
    if 272 * SECTOR + len(elf) > FRONT * SECTOR: sys.exit("the program is too large for the front of the disc")
    if total > 2295104: sys.exit("larger than a DVD-R: --mib 4482 at most")
    # On a DVD the console's own file search (CD_newmedia in ps2sdk's cdvdman.c, made after the original) reads the path
    # table from sector 257, whatever the volume descriptor says. Elsewhere, the disc does not boot. PCSX2 takes a root
    # directory of 2,048 bytes for a CD's; only the first sector of it is ever read.
    files = [(b"SYSTEM.CNF;1", 264, len(config)), (b"BNCH_000.01;1", 272, len(elf))]
    for i, start in enumerate(range(FRONT, total, 1 << 20)): files.append((b"PAD%d.BIN;1" % i, start, min(1 << 20, total - start) * SECTOR))
    root = entry(b"\0", 20, 2 * SECTOR, 2) + entry(b"\1", 20, 2 * SECTOR, 2) + b"".join(entry(*f) for f in sorted(files))
    v = bytearray(SECTOR); put = lambda at, b: v.__setitem__(slice(at, at + len(b)), b)
    put(0, b"\1CD001\1"); put(8, b"PLAYSTATION".ljust(32)); put(40, b"FNVPS2_BENCH".ljust(32)); put(80, both(total))
    put(120, short(1)); put(124, short(1)); put(128, short(SECTOR)); put(132, both(10)); put(140, struct.pack("<I", 257)); put(148, struct.pack(">I", 258))
    put(156, entry(b"\0", 20, 2 * SECTOR, 2)); put(190, b" " * 623); put(574, b"PLAYSTATION")
    for at, t in ((813, b"2026010100000000\0"), (830, b"2026010100000000\0"), (847, b"0000000000000000\0"), (864, b"0000000000000000\0")): put(at, t)
    v[881] = 1
    front = bytearray(FRONT * SECTOR); lay = lambda s, b: front.__setitem__(slice(s * SECTOR, s * SECTOR + len(b)), b)
    lay(16, v); lay(17, b"\xffCD001\1"); lay(257, b"\1\0" + struct.pack("<I", 20) + b"\1\0\0\0"); lay(258, b"\1\0" + struct.pack(">I", 20) + b"\0\1\0\0")
    lay(20, root); lay(264, config); lay(272, elf)
    path = OUT / "bench.iso"
    padded = path.exists() and path.stat().st_size == total * SECTOR
    if not padded and shutil.disk_usage(OUT).free < total * SECTOR + (1 << 30): sys.exit("not enough room on the disk")
    with open(path, "r+b" if padded else "wb") as f:
        f.write(front)
        if not padded:  # each sector begins with its own number, so that the program sees whether it got the right one
            for start in range(FRONT, total, 4096):
                n = min(4096, total - start); block = bytearray(n * SECTOR)
                for k in range(n): struct.pack_into("<I", block, k * SECTOR, start + k)
                f.write(block)
    print(f"{path}: {total * SECTOR:,} bytes" + (", padding kept" if padded else ""))


FIELDS = dict(magic=0, version=4, state=8, count=12, pages=16, hold=20, shown=24)


def run(name="pcsx2", elf=False):
    import pcsx2ctl as ctl
    if "pcsx2-qt" in subprocess.run(["tasklist"], capture_output=True, text=True, check=True).stdout.lower(): sys.exit("a PCSX2 is running; not started")
    target = OUT / ("bench.elf" if elf else "bench.iso"); program = (OUT / "bench.elf").read_bytes()
    with open(target, "rb") as f:
        if program not in f.read(FRONT * SECTOR): sys.exit(f"{target} holds another build than bench.elf; make the image again")
    base = next(int(l.split()[0], 16) & 0x1FFFFFFF for l in open(OUT / "bench.sym") if l.split()[-1] == "bench_results")
    def words(at, n):  # several reads in one message; the answer has one status for all
        raw = ctl.pine(2, struct.pack("<I", base + at) + b"".join(b"\x02" + struct.pack("<I", base + at + 4 * i) for i in range(1, n)))
        return raw
    get = lambda k: struct.unpack("<I", words(FIELDS[k], 1))[0]
    begun = time.time(); left = lambda: 95 - (time.time() - begun)
    ctl.start(str(target), "--turbo")
    try:
        state = None
        while left() > (25 if "--short" not in sys.argv else 70):
            time.sleep(1)
            try:
                if get("magic") == 0x48434E42 and get("state") == 1: state = 1; break
            except (OSError, SystemExit): continue
        if not state:
            count = get("count"); raw = words(68, count * 4) if count else b""
            sys.exit(f"not finished after {time.time() - begun:.0f} s; magic {get(chr(109)+chr(97)+chr(103)+chr(105)+chr(99)):x}, {count} lines, the last {raw[-16:-13].decode() if raw else 'none'}")
        print(f"measured after {time.time() - begun:.0f} s, PCSX2's start included")
        count, pages = get("count"), get("pages"); raw = words(28, 10 + 4 * count)
        texts = [raw[k:k + 20].split(b"\0")[0].decode("latin-1") or "UNKNOWN" for k in (0, 20)]
        lines = ["# PCSX2: not evidence about a console"] + [f"{k} {v} {check(k + v):02}" for k, v in zip(("ROM", "MODEL"), texts)]
        for i in range(count):
            a = 40 + 16 * i; lines.append(format_line(raw[a:a + 3].decode(), *struct.unpack_from("<3I", raw, a + 4)))
        (OUT / f"{name}.txt").write_text("\n".join(lines) + "\n")
        snaps = ctl.PROFILE / "PCSX2" / "snaps"
        for p in range(1, pages + 2):
            if left() < 6: print("no time for the pictures from page", p); break
            ctl.pine(6, struct.pack("<II", base + FIELDS["hold"], p))
            for _ in range(20):
                time.sleep(0.2)
                if get("shown") == p: break
            time.sleep(0.4); before = set(snaps.glob("*.png")); ctl.keys("F8:0.1")
            for _ in range(20):  # PCSX2 writes the file a while after the key
                time.sleep(0.25)
                try:
                    for s in set(snaps.glob("*.png")) - before: shutil.copy(s, OUT / f"{name}-page{p}.png"); before = None
                except OSError: continue
                if before is None: break
        if left() > 4:  # the last page draws R03 again and again: its counts give the model's prediction
            before = set(snaps.glob("*")); ctl.keys("F7:0.1 wait:1.5")
            for s in set(snaps.glob("*")) - before:
                if ".gs" in s.name: shutil.copy(s, OUT / f"{name}.gs.zst")
    finally: ctl.stop()
    lines, about, wrong = parse((OUT / f"{name}.txt").read_text())
    assert not wrong, wrong
    report(lines, about, True, reference=lines)


def read(path):
    text = Path(path).read_text("utf-8-sig"); lines, about, wrong = parse(text)
    print(*wrong, sep="\n") if wrong else print(f"all {len(lines)} lines match their check numbers")
    reference = OUT / "pcsx2.txt"
    report(lines, about, "# PCSX2" in text, parse(reference.read_text())[0] if reference.exists() else None)
    return 1 if wrong else 0


def compare(paths):
    runs = [parse(Path(p).read_text("utf-8-sig")) for p in paths]; far = 0
    for p, r in zip(paths, runs): print(f"{Path(p).stem}: {r[1].get('MODEL', '?')} {r[1].get('ROM', '?')}, {len(r[0])} lines, {len(r[2])} wrong")
    for k in dict.fromkeys(k for r in runs for k in r[0]):
        m = [r[0][k][1] if k in r[0] else None for r in runs]; known = [x for x in m if x is not None]
        spread = (max(known) - min(known)) / max(max(known), 1); far += spread > 0.02
        print(f"{k}  {'  '.join(f'{x:>8}' if x is not None else '       -' for x in m)}   {spread:6.1%}" + ("  <" if spread > 0.02 else ""))
    print(f"{far} medians differ by more than 2%")


def check_self():
    """Lines made from known constants, forwards and by cost.py where it has a formula, have to give them back."""
    C = {k: v[1] for k, v in cost().C.items()}; model = cost(); ms = lambda load, row: model.estimate(load)[row][1] * model.EE
    L = {"N01": 100, "P01": 20000, "F03": 100 + 2 * 14336, "C00": 5000, "C09": None}
    page = C["page"] * 2 * HOPS
    L.update(P02=L["P01"] + page, P08=30000, P09=30000 + page, F12=30000, F13=30000 + C["page"] * 2 * 8 * 224)
    L.update(C01=5000 + 1024 * C["batch_seen"], C02=5000 + 1024 * C["batch_culled"], C03=5000 + 32 * C["batch_seen"] + 768 * C["cut_test"])
    L.update(C04=L["C03"] + 768 * C["cut_made"], C05=5000 + 252 * C["batch_seen"] + 48 * C["part"], C10=5000 + 48 * C["part_called"], C06=5000 + 48 * C["sprite"], C07=5000 + 256 * C["rect"])
    for name, n, tinted, row in (("V01", 24, 0, "VU1"), ("V02", 8, 0, "VU1"), ("V03", 24, 24, "VU1"), ("V04", 8, 8, "VU1"), ("V05", 24, 0, "DMA and VIF"), ("V06", 8, 0, "DMA and VIF")):
        L[name] = ms(dict(triangles=n * BATCHES, tinted=tinted * BATCHES, batches=BATCHES), row)
    L.update(U01=2 * 16384 * C["gif_qword"], U03=4 * 65536 / C["upload_mb_s"] * 294.912, T12=100 + 2 * STRIP * C["setup"], T15=100 + STRIP * C["setup_sprite"])
    L.update(K02=1e6, K01=1e6 * C["gs_other"], M08=C["flush_cache"], R04=9e5, R03=9e5 + 20000 * C["texel_loads"] * 2 * C["page"], R01=2e5, W01=1024 * SECTOR / 2.1)
    lines = {k: (round(v),) * 3 for k, v in L.items() if v is not None}; lines.update(C09=(252, 768, 0), R20=(20000, 800, 0))
    found = metrics(lines, {"R01": (1e5,) * 3}); want = {**C, "page_texture": C["page"], "shared_buffer": 1, "disc_inner": 2.1}; n = 0
    for k, r in found.items():
        if k in want: n += 1; assert abs(r.v[1] - want[k]) <= 0.01 * want[k], (k, r.v[1], want[k])
    assert n >= 24, n
    assert {k for k in registry()} <= set(metrics({k: (9 + i, 9 + i, 9 + i) for i, k in enumerate(LINES)}, {"R01": (1, 1, 1)})), "a row of the registry has no formula"
    # Every wrong digit and every swap of unequal neighbours is found.
    tried = 0
    for text in (format_line("P02", 16384, 65536, 1234567), format_line("W23", 0, 7, 9999999)):
        for i in range(len(text)):
            for c in "0123456789":
                if text[i].isdigit() and c != text[i]: tried += 1; assert parse(text[:i] + c + text[i + 1:])[2], (text, i, c)
            if i + 1 < len(text) and text[i:i + 2].isdigit() and text[i] != text[i + 1]: tried += 1; assert parse(text[:i] + text[i + 1] + text[i] + text[i + 2:])[2]
        assert not parse(text)[2]
    print(f"ok: {n} constants come out as they went in; {tried} typing errors found")


LINES = "A01 A02 A03 A04 A05 A06 A11 A12 A13 A14 A15 N00 N01 N02 F03 F04 F06 F12 F13 P01 P02 P03 P04 P08 P09 B01 B02 B05 T12 T14 T15 U01 U03 K01 K02 V01 V02 V03 V04 V05 V06 V08 V09 D01 D02 S01 S02 S03 S04 M01 M08 C00 C01 C02 C03 C04 C05 C06 C07 C09 C10 R01 R03 R04 R05 R06 R07 R08 R12 R20 R21 L01 L02 L03 L04 W01 W02 W03 W12 W13 W14 W15 W16 W21 W22 W23".split()


def registry_check():
    now, rows, bad = predictions(), registry(), 0
    for name, (number_, *want) in rows.items():
        if name not in now or want[1] is None: continue
        same = all(abs(a - b) <= 0.005 * abs(b) for a, b in zip(want, now[name])); bad += not same
        print(f"{number_:<4} {name:<14} {want} " + ("as cost.py" if same else f"cost.py now has {now[name]}"))
    print("all predictions are cost.py's" if not bad else f"{bad} differ. The registry stays as it was written; cost.py has moved on.")


if __name__ == "__main__":
    a = sys.argv[1:]; what = a[0] if a else ""; rest = [x for x in a[1:] if not x.startswith("--")]
    if what == "data": data()
    elif what == "image": image(*[int(a[a.index("--mib") + 1])] if "--mib" in a else [])
    elif what == "run": run(*rest[:1], elf="--elf" in a)
    elif what == "read" and rest: sys.exit(read(rest[0]))
    elif what == "compare" and len(rest) > 1: compare(rest)
    elif what == "value": value()
    elif what == "check": check_self()
    elif what == "registry": registry_check()
    else: sys.exit(__doc__)
