#!/usr/bin/env python3
"""Breaks VU1's program in every instruction, one at a time, and looks whether tools/test_world_vsm.py notices; then asks how late results may be.

  vu1_breaks.py [threads=10] [part=1]   minutes; what comes out is kept in tools/vu1_breaks.txt, which belongs into the commit. part=20: one break in twenty, nothing kept
                                        A break that nobody notices needs a line there, "...  because ...", as in tools/mutants.txt.
                                        only=land: only the programs whose names begin so, nothing kept
  vu1_breaks.py seen                    only whether that is about the program and the test as they are: a step of `check.py full`

Each broken program first runs beside the right one with arithmetic that means nothing: add, multiply, divide and convert only give a number that hangs on
what goes in. If the graphics chip gets the same words even so, after as many cycles, both compute the same expressions, whatever the numbers are: the
break is harmless. If not, the test has to notice it, or it has a hole."""
import concurrent.futures, copy, functools, hashlib, pathlib, random, sys, time

import test_world_vsm as vu

STARTS = {  # where VU1 is started: the kinds of batches that go there, and whether with haze
    "World_CodeStart": (("white", "tinted"), False), "people_start": (("people",), False), "packed_start": (("packed", "packed tinted"), False),
    "haze_start": (("white", "tinted"), True), "haze_blend_start": (("white", "tinted"), True), "people_haze_start": (("people",), True),
    "packed_haze_start": (("packed", "packed tinted"), True), "packed_blend_haze_start": (("packed", "packed tinted"), True),
    **{start: (("land",), haze) for start, (haze, _, _) in vu.LAND_STARTS.items()}}
RIGHT = vu.world()
KEPT = pathlib.Path(__file__).with_suffix(".txt")
WAYS = "left out", "after the next", "another operand", "another field"


def start_of(at): return max((s for s in STARTS if RIGHT[1][s] <= at), key=RIGHT[1].get)


# ---- one break ----

def other(word, rnd):
    """Another operand of the same kind, or None."""
    if word[:2] in ("VF", "VI"):
        field = word[4:]
        if len(field) == 1 and rnd.random() < 0.5: return word[:4] + rnd.choice([c for c in vu.AXES if c != field])
        return word[:2] + f"{rnd.choice([r for r in range(1, 32 if word[1] == 'F' else 16) if r != vu.register(word)]):02}" + field
    if "(" in word: return f"{max(0, int(word.split('(')[0]) + rnd.choice([-1, 1]))}({word.split('(')[1]}"
    if word[0].isdigit(): return str(int(word, 0) ^ 1 << rnd.randrange(max(1, int(word, 0).bit_length())))
    return None


def broken(at, half, way):
    """The program with this one change, or None where it cannot be made."""
    rnd, code = random.Random(f"{at} {half} {way}"), copy.deepcopy(RIGHT[0])
    name, dest, words = code[at][half]
    if way == "left out": code[at][half] = ("NOP", vu.AXES, [])
    elif way == "after the next":
        if at + 1 == len(code) or "NOP[E]" in (name, code[at + 1][half][0]): return None
        code[at][half], code[at + 1][half] = code[at + 1][half], code[at][half]
    elif way == "another operand":
        i = rnd.randrange(len(words)) if words else 0
        if not words or (new := other(words[i], rnd)) is None: return None
        words[i] = new
    else:
        if name in ("NOP", "clipw") or not words or half and name not in ("lq", "sq", "ilw", "isw"): return None
        c = rnd.choice(vu.AXES)
        code[at][half] = (name, dest.replace(c, "") if c in dest and len(dest) > 1 else "".join(a for a in vu.AXES if a in dest or a == c) if c not in dest else vu.AXES, words)
    return None if code == RIGHT[0] else (code, RIGHT[1])


# ---- does anybody notice? ----

def noticed(program, at):
    vu.world = lambda: program
    try:
        if at < RIGHT[1]["World_OldEnd"]: vu.check_program(program, 2)
        elif start_of(at) in vu.LAND_STARTS: vu.check_land(start_of(at))
        else: vu.haze_batches((STARTS[start_of(at)][0], "blend" in start_of(at)))
    except Exception: return True  # noqa: BLE001, whatever stops the test is noticed
    finally: vu.world = lambda: RIGHT
    return False


def scramble(name, a, b=0): return hash((name, a, b)) >> 5 & 0xffffffff


NOTHING = {  # arithmetic that means nothing, but for x - x = 0, by which the program knows a white tint, and that whole numbers are below 2^23, so that as a float each is 0
    "add": lambda a, b: 0 if a == b ^ 0x80000000 else scramble(1, a, b), "mul": lambda a, b: scramble(2, a, b), "div": lambda a, b: scramble(3, a, b),
    "to_int": lambda a, k: scramble(4, a, k) & 0x7fffff, "to_float": lambda a: scramble(5, a),
    "clips": lambda place, w: sum((scramble(6 + i, place[i // 2], w) % 24 == 0) << i for i in range(6))}  # seldom, so that some triangles are drawn


def gets(program, start, late=None):
    """What the graphics chip gets and uses, and after how many cycles, from batches of three sizes, with arithmetic that means nothing. None: the program does what is not allowed."""
    kinds, haze = STARTS[start]
    kept = {n: getattr(vu, n) for n in (*NOTHING, "world", "EXACT")}, dict(vu.LATE)
    for n, f in NOTHING.items(): setattr(vu, n, f)
    vu.world, out = (lambda: program), []
    if late is not None: vu.EXACT = False; vu.LATE.update(late)
    try:
        for kind in kinds:
            for n, seed in ((3, 1), (6, 2), (72, 3), (72, 4)):
                cycles, sent = (vu.land_run if kind == "land" else vu.haze_run)(start, kind, n, bool(seed & 1), seed, haze, timing=False)[-2:]
                for i, row in enumerate(sent[1:]):  # not used: the fourth word of a texture place; of a corner's all but "do not draw", at the last one, and the haze
                    unused = i % 3 == 0, i % 3 == 2
                    out.append((*row[:3], 0 if unused[0] else row[3] & ((0x8000 if i % 9 == 8 else 0) | (0xff0 if haze else 0)) if unused[1] else row[3]))
                out.append((*sent[0], 0 if late is not None else cycles))
    except Exception: return None  # noqa: BLE001
    finally:
        for n, f in kept[0].items(): setattr(vu, n, f)
        vu.LATE.update(kept[1])
    return out


def ask(what):
    program = broken(*what)
    if program is None: return what, "cannot be made"
    start = start_of(what[0])
    if gets(program, start) == right(start): return what, "harmless"
    return what, "noticed" if noticed(program, what[0]) else "a hole"


@functools.cache
def right(start, late=False): return gets(RIGHT, start, {} if late else None)


def range_of(start, rule):
    """The numbers of cycles around the rule's own with which the program still gives the same."""
    ends = []
    for step in (-1, 1):
        n = vu.LATE[rule]
        while 1 <= n + step <= 12 and gets(RIGHT, start, {rule: n + step}) == right(start, True): n += step
        ends.append(n)
    return "{} {}-{}".format(rule, *ends)


def plain(what):
    """A break in words, without its place, which moves with every line above it."""
    (name, dest, words), new = RIGHT[0][what[0]][what[1]], broken(*what)[0][what[0]][what[1]]
    return f"{name}.{dest} {','.join(words)}: {what[2]}" + (f", {new[0]}.{new[1]} {','.join(new[2])}" if what[2].startswith("another") else "")


def number():
    """One for the program without its remarks, for the test and for this tool."""
    text = repr(RIGHT) + "".join(pathlib.Path(f).read_text(encoding="utf-8") for f in (vu.__file__, __file__))
    return hashlib.sha256(text.encode()).hexdigest()[:16]


def main(words):
    before = KEPT.read_text(encoding="utf-8").splitlines() if KEPT.exists() else []
    if "seen" in words:
        good = f"sources {number()}" in before
        print("ok: just this program and this test were looked at" if good else "FAILED: world.vsm or its test is not as it was looked at: python tools/vu1_breaks.py, and its tools/vu1_breaks.txt into the commit")
        return good
    options = dict(w.split("=") for w in words)
    threads, part, only, began = int(options.get("threads", 10)), int(options.get("part", 1)), options.get("only", ""), time.time()
    all_ = [(at, half, way) for at, pair in enumerate(RIGHT[0]) for half in (0, 1) if not pair[half][0].startswith("NOP") and start_of(at).startswith(only) for way in WAYS]
    random.Random(1).shuffle(all_)
    why, count, holes, said = dict(l.split("  because ", 1) for l in before if "  because " in l), {}, {}, []
    say = lambda line: (said.append(line), print(line, flush=True))
    with concurrent.futures.ProcessPoolExecutor(threads) as pool:
        scans = {start: [pool.submit(range_of, start, rule) for rule in vu.LATE] for start in STARTS if start.startswith(only)}
        for what, end in pool.map(ask, all_[::part], chunksize=4):
            if end == "a hole":
                holes.setdefault(plain(what), []).append(f"{start_of(what[0])} {what[0]}")
                if plain(what) in why: end = "excused"
            count[what[2], end] = count.get((what[2], end), 0) + 1
        for start, rules in scans.items(): say(f"{start:24} " + "  ".join(r.result() for r in rules))
    for way in WAYS: say(f"{way:16} " + ", ".join(f"{count.get((way, e), 0)} {e}" for e in ("noticed", "harmless", "excused", "a hole")))
    for text, places in sorted(holes.items()):
        if text in why: said.append(f"{text}  because {why[text]}")
        else: print(f"A HOLE  {text}  at {', '.join(places)}")
    good = all(text in why for text in holes)
    if part == 1 and not only and good:
        KEPT.write_text("\n".join(["# tools/vu1_breaks.py: the cycles until a result is there with which each program is still right, and what became of each break", f"sources {number()}", *said, ""]), encoding="utf-8", newline="\n")
    print(f"{'ok' if good else 'FAILED'}: {sum(count.values())} breaks, {time.time() - began:.0f} s")
    return good


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
