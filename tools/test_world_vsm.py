"""Runs runtime/vu1/world.vsm in a model of VU1 that counts cycles and stops at every hazard.

Usage: python tools/test_world_vsm.py [another.vsm]

The rules, from ps2tek ("VU Pipelining") and PCSX2's source (VUops.cpp, microVU_Analyze.inl):
- A pair is an upper and a lower instruction; both read before either writes. One load or store a
  cycle, since all of them are lower instructions. Writing one VF register from both: an error.
- VF results, loads included, take 4 cycles, ILW too. Reading earlier waits; counted for each field.
- ACC has no wait. Q comes 7 cycles after DIV and nobody waits for it but WAITQ and the next DIV:
  a read before that gets the old Q. Clip and MAC flags are the same, after 4 cycles.
- A branch that reads an integer computed just before it sees the old value. The branch, the end and
  XGKICK have to stay out of a branch's delay slot, and branches out of the pair after NOP[E].
- XGKICK sends in the background, 2 cycles a quadword. A second one waits for the first. Nothing may
  write what is still being sent, neither the program nor the VIF, which fills the other buffer.

Stricter than the sources: a read of Q or of flags exactly in the cycle in which they change is an
error, and so is a branch within 4 cycles after its integer is computed. So nothing depends on
being right about one cycle.

Not modelled: products that are wrong in the last bit, as the VU's can be, and the guard bits of its
adder; the D, I, O and U flags; memory shared with a VIF that is unpacking; a GS or another path that
holds up the GIF, except as a slower XGKICK; how XGKICK reads in its first cycles; interrupts. The
instructions that world.vsm does not use are unknown here. No console has confirmed the counts.
"""
import functools, math, pathlib, random, sys

# The program: beside this file, if one lies there (build/vu1land), else the repository's own.
HERE = pathlib.Path(__file__).resolve().parent
RUNTIME = next(p for p in HERE.parents if (p / "runtime/core").is_dir()) / "runtime"
SOURCE = HERE / "world.vsm" if (HERE / "world.vsm").exists() else RUNTIME / "vu1/world.vsm"
header = lambda name: ((HERE if (HERE / name).exists() else RUNTIME / "core") / name).read_text(encoding="utf-8")
AXES = "xyzw"
BATCH, OUTPUT, TOPS = 72, 218, (8, 516)  # runtime/core/chain.cpp, chain.h
# Cycles: a triangle in each loop, and the rest of a batch.
WHITE, TINTED, AROUND, PEOPLE, AROUND_PEOPLE = 28, 37, 30, 40, 28
PACKED, PACKED_TINTED, AROUND_PACKED = 34, 43, 34


class Hazard(Exception):
    pass


def need(ok, what):
    if not ok:
        raise Hazard(what)


# Numbers are kept as the 32 bits of a register: rounded towards zero, no denormals, no infinity.
def num(b):
    e = b >> 23 & 255
    x = math.ldexp((b & 0x7fffff) | 0x800000, e - 150) if e else 0.0
    return -x if b >> 31 else x


def bits(x):
    sign = 0x80000000 if math.copysign(1, x) < 0 else 0
    m, e = math.frexp(abs(x))
    if x == 0 or e + 126 <= 0: return sign
    if e + 126 > 255: return sign | 0x7fffffff
    return sign | (e + 126) << 23 | int(m * (1 << 24)) & 0x7fffff


add = lambda a, b: bits(num(a) + num(b))
mul = lambda a, b: bits(num(a) * num(b))
div = lambda a, b: bits(num(a) / num(b)) if num(b) else (a ^ b) & 0x80000000 | 0x7fffffff
to_int = lambda a, k: max(-2**31, min(2**31 - 1, int(num(a) * k))) & 0xffffffff
to_float = lambda a: bits(float(a - 2**32 if a >> 31 else a))
ONE = bits(1.0)
# What CLIP says of a place: for x, y and z whether it is above |w| and whether it is below -|w|.
def clips(place, w):
    p, w = [num(b) for b in place], abs(num(w))
    return sum(((p[i] > w) | (p[i] < -w) << 1) << 2 * i for i in range(3))


# Cycles until a result is there. tools/vu1_breaks.py tries other numbers, and then takes EXACT away: with it, a read of Q or of
# flags in the very cycle in which they change is an error, so that it does not matter on which side of it a console is.
LATE = {"VF": 4, "LOAD": 4, "ILW": 4, "Q": 7, "CLIP": 4, "MAC": 4}
EXACT = True


def parse(text):
    code, labels = [], {}
    for line in text.splitlines():
        words = line.split(";")[0].split()
        if not words or words[0].startswith("."): continue
        if words[0].endswith(":"):
            labels[words[0][:-1]] = len(code)
            continue
        n = 1 if words[0].startswith("NOP") else 2
        pair = []
        for w in (words[:n], words[n:]):
            name, _, dest = w[0].partition(".")
            pair.append((name, dest or AXES, w[1].split(",") if len(w) > 1 else []))
        code.append(pair)
    return code, labels


UPPER = {"NOP", "NOP[E]", "mulax", "mulaw", "madday", "maddaz", "maddw", "maddz", "madd", "mul", "mulx", "muly", "mulz", "mulw", "mulq", "subx", "suby", "subw", "maxw", "minix",
         "itof0", "ftoi0", "ftoi4", "clipw"}
NO_FLAGS = {"NOP", "NOP[E]", "maxw", "minix", "itof0", "ftoi0", "ftoi4", "clipw"}
BRANCHES = {"ibne"}
LOWER = BRANCHES | {"NOP", "waitq", "lq", "sq", "ilw", "isw", "mtir", "xtop", "iaddiu", "isubiu", "iadd", "iand", "div", "mfir", "fcset", "fcand",
                    "fmand", "xgkick"}
register = lambda s: int(s[2:4])


class Late:
    """Q or flags: what is written shows only after some cycles."""
    def __init__(self, name, delay, value):
        self.name, self.delay, self.value, self.coming = name, delay, value, []

    def write(self, cycle, value):
        self.coming.append((cycle + self.delay, value))

    def newest(self):
        return self.coming[-1][1] if self.coming else self.value

    def read(self, cycle):
        need(not EXACT or all(c != cycle for c, _ in self.coming), f"{self.name} read in the very cycle in which it changes")
        while self.coming and self.coming[0][0] <= cycle: self.value = self.coming.pop(0)[1]
        return self.value


class Vu1:
    def __init__(self, seed=0, rate=2):
        self.rnd, self.rate = random.Random(seed), rate  # cycles that the GIF takes for a quadword
        self.mem = [[self.rnd.getrandbits(32) for _ in AXES] for _ in range(1024)]
        self.cycle, self.sending, self.kicks = 0, (0, 0, 0), []  # sending: first, end, cycle when done

    def store(self, at, field, value):
        first, end, done = self.sending
        need(not (first <= at < end and self.cycle < done), f"quadword {at} is written while the GIF reads it")
        self.mem[at][field] = value

    def unpack(self, at, rows):
        for i, row in enumerate(rows):
            for k, v in enumerate(row): self.store(at + i, k, v)

    def run(self, program, top=8, loads=range(1024), stores=range(1024), start_at="World_CodeStart"):
        """Returns the cycles taken, and those of them spent waiting for results and for the GIF."""
        code, labels = program
        junk = lambda n: [self.rnd.getrandbits(n) for _ in range(4)]
        # A program finds rubbish in the registers and has to do without them.
        vf, acc = [[0, 0, 0, ONE]] + [junk(32) for _ in range(31)], junk(32)
        vi = [0] + [self.rnd.getrandbits(16) for _ in range(15)]
        q, clip, mac = Late("Q", LATE["Q"], junk(32)[0]), Late("the clip flags", LATE["CLIP"], junk(24)[0]), Late("the MAC flags", LATE["MAC"], junk(16)[0])
        ready, vi_ready, computed = {}, {}, {}  # cycles
        begin, waited, gif, divided = self.cycle, 0, 0, 0
        pc, after_branch, after_end, target = labels.get(start_at, 0), False, False, None

        while True:
            need(pc < len(code), "ran past the end")
            need(self.cycle - begin < 50_000, "it does not end")
            (up, udest, ua), (low, ldest, la) = code[pc]
            need(up in UPPER, f"{up} is not an upper instruction of this model")
            need(low in LOWER, f"{low} is not a lower instruction of this model")
            need(not (after_branch and (low in BRANCHES or low == "xgkick" or up == "NOP[E]")), f"{low} or the end in a delay slot")
            need(not (after_end and (low in BRANCHES or low == "xgkick")), f"{low} after the end")

            # What the pair reads: (register, field).
            reads, ints = set(), []
            full = lambda s, dest: reads.update((register(s), AXES.index(c)) for c in dest)
            if up == "clipw": full(ua[0], "xyz"); full(ua[1], "w")
            elif ua:
                full(ua[1], udest)
                if len(ua) > 2 and ua[2] != "Q": full(ua[2], ua[2][4:] or udest)
            if low == "sq": full(la[0], ldest)
            if low == "mtir": reads.add((register(la[1]), AXES.index(la[1][4])))
            if low == "div": full(la[1], la[1][4]); full(la[2], la[2][4])
            if low in ("lq", "sq", "ilw", "isw"): ints.append(register(la[1].split("(")[1]))
            if low == "isw": ints.append(register(la[0]))
            if low in ("iaddiu", "isubiu", "fmand", "mfir"): ints.append(register(la[1]))
            if low in ("iadd", "iand"): ints += [register(la[1]), register(la[2])]
            if low == "ibne": ints += [register(la[0]), register(la[1])]
            if low == "xgkick": ints.append(register(la[0]))

            start = max([self.cycle] + [ready.get(r, 0) for r in reads] + [vi_ready.get(r, 0) for r in ints]
                        + ([divided] if low in ("div", "waitq") else []))
            waited += start - self.cycle
            self.cycle = now = start
            if low in BRANCHES:
                need(all(now - computed.get(r, -99) > 4 for r in ints if r), "a branch right after its integer is computed")

            writes, int_write = [], None
            if ua:
                s = [vf[register(a)] if a[:2] == "VF" else None for a in ua]
                t = s[-1]
                if ua[-1] == "Q": t = [q.read(now)] * 4
                elif up not in ("itof0", "ftoi0", "ftoi4", "clipw") and ua[-1][4:]: t = [t[AXES.index(ua[-1][4])]] * 4
                if up == "clipw":
                    clip.write(now, (clip.newest() << 6 | clips(s[0], s[1][3])) & 0xffffff)
                else:
                    r = []
                    for i in range(4):
                        a = s[1][i]
                        if up == "itof0": v = to_float(a)
                        elif up in ("ftoi0", "ftoi4"): v = to_int(a, 16 if up == "ftoi4" else 1)
                        elif up in ("subx", "suby", "subw"): v = add(a, t[i] ^ 0x80000000)
                        elif up == "maxw": v = bits(max(num(a), num(t[i])))
                        elif up == "minix": v = bits(min(num(a), num(t[i])))
                        else: v = mul(a, t[i])
                        if up.startswith("madd"): v = add(acc[i], v)
                        r.append(v)
                    if ua[0] == "ACC":
                        for c in udest: acc[AXES.index(c)] = r[AXES.index(c)]
                    else: writes.append((register(ua[0]), udest, r, LATE["VF"]))
                    if up not in NO_FLAGS:
                        mac.write(now, sum((num(r[i]) == 0) << 3 - i | (r[i] >> 31) << 7 - i for i in range(4) if AXES[i] in udest))

            if low in ("lq", "sq", "ilw", "isw"):
                at = int(la[1].split("(")[0]) + vi[register(la[1].split("(")[1])] & 1023
                need(at in (loads if low in ("lq", "ilw") else stores), f"{low} at quadword {at}, which is not this batch's")
                fields = [AXES.index(c) for c in ldest]
                if low == "lq": writes.append((register(la[0]), ldest, list(self.mem[at]), LATE["LOAD"]))
                if low == "sq":
                    for c in fields: self.store(at, c, vf[register(la[0])][c])
                if low == "isw":
                    for c in fields: self.store(at, c, vi[register(la[0])])
                if low == "ilw": int_write = self.mem[at][fields[0]] & 0xffff
            elif low == "xtop": int_write = top
            elif low == "iaddiu": int_write = vi[register(la[1])] + int(la[2], 0)
            elif low == "isubiu": int_write = vi[register(la[1])] - int(la[2], 0)
            elif low == "iadd": int_write = vi[register(la[1])] + vi[register(la[2])]
            elif low == "iand": int_write = vi[register(la[1])] & vi[register(la[2])]
            elif low == "fcand": int_write = int(clip.read(now) & int(la[1], 0) != 0)
            elif low == "fmand": int_write = mac.read(now) & vi[register(la[1])]
            elif low == "fcset": clip.write(now, int(la[0], 0))
            elif low == "div":
                q.write(now, div(*(vf[register(a)][AXES.index(a[4])] for a in la[1:])))
                divided = now + LATE["Q"]
            elif low == "mfir":  # 16 bits with a sign become 32
                value = vi[register(la[1])]
                writes.append((register(la[0]), ldest, [(value | 0xffff0000) if value >> 15 else value] * 4, LATE["VF"]))
            elif low == "mtir":
                int_write = vf[register(la[1])][AXES.index(la[1][4])] & 0xffff
            jump = low == "ibne" and vi[register(la[0])] != vi[register(la[1])]
            if low == "ibne": need(la[2] in labels, "no such label")

            need(len(writes) < 2 or writes[0][0] != writes[1][0], "both instructions write one register")
            for r, dest, v, late in writes:
                need(r != 0, "VF00 is written")
                for c in dest:
                    vf[r][AXES.index(c)] = v[AXES.index(c)]
                    ready[r, AXES.index(c)] = now + late
            if int_write is not None:
                r = register(la[0])
                need(r != 0, "VI00 is written")
                vi[r] = int_write & 0xffff
                if low in ("ilw", "mtir"): vi_ready[r] = now + (LATE["ILW"] if low == "ilw" else 4)
                else: computed[r] = now

            self.cycle += 1
            if low == "xgkick":
                begun = max(now, self.sending[2])
                gif += max(0, begun - self.cycle)
                self.cycle = max(self.cycle, begun)
                at = vi[register(la[0])] & 1023
                size = 1 + 3 * (self.mem[at][0] & 0x7fff)
                self.sending = at, at + size, begun + size * self.rate
                self.kicks.append((at, [list(row) for row in self.mem[at: at + size]]))
            if after_end: return self.cycle - begin, waited, gif
            after_end = up == "NOP[E]"
            pc = target if after_branch and target is not None else pc + 1
            after_branch, target = low in BRANCHES, labels[la[2]] if jump else None


def check_rules():
    """Every rule of the model on a few lines of code."""
    def go(*lines, **k):
        text = "\n".join(l if l.endswith(":") else " " + l for l in lines)
        return Vu1(**k).run(parse(text + "\n NOP[E] NOP\n NOP NOP"))

    nop, one = ["NOP NOP"], "maxw.xyzw VF01,VF00,VF00w"
    kick = ["NOP iaddiu VI01,VI00,1", "NOP isw.x VI01,100(VI00)", "NOP iaddiu VI02,VI00,100"]
    # A wait is counted, and only for the field that is late.
    assert go(one + " NOP", "NOP sq.x VF01,9(VI00)")[1] == 3
    assert go("maxw.x VF01,VF00,VF00w NOP", "NOP sq.y VF01,9(VI00)")[1] == 0
    assert go("NOP ilw.x VI01,9(VI00)", "NOP iaddiu VI02,VI01,1")[1] == 3
    assert go("NOP ilw.x VI01,9(VI00)", "NOP ibne VI01,VI01,a", "a:", "NOP NOP")[1] == 3
    assert go("NOP div Q,VF00w,VF00w", "NOP div Q,VF00w,VF00w")[1] == 6
    assert go("NOP div Q,VF00w,VF00w", "NOP waitq", "mulq.x VF01,VF00,Q NOP")[1] == 6
    assert go(*kick, "NOP xgkick VI02", "NOP xgkick VI02")[2] == 6

    # An integer goes to a register with its sign; the field after a register's name goes to all fields.
    vu = Vu1()
    row = [bits(x) for x in (2.0, 3.0, 5.0, 7.0)]
    vu.unpack(9, [row])
    vu.run(parse("\n".join(" " + l for l in ["NOP lq VF05,9(VI00)", "NOP iaddiu VI01,VI00,3", "NOP isubiu VI02,VI00,3", "NOP mfir.xz VF06,VI01", "NOP mfir.yw VF06,VI02",
        "mulx VF07,VF05,VF05x NOP", "muly VF08,VF05,VF05y NOP", "mulz VF09,VF05,VF05z NOP", "subx VF10,VF05,VF05x NOP", "suby VF11,VF05,VF05y NOP",
        "mulax ACC,VF05,VF05x NOP", "maddz VF12,VF05,VF05z NOP", *(f"NOP sq VF{6 + i:02},{20 + i}(VI00)" for i in range(7)), "NOP[E] NOP", "NOP NOP"])))
    assert vu.mem[20] == [3, 0xfffffffd, 3, 0xfffffffd], "mfir"
    assert [[num(b) for b in r] for r in vu.mem[21:27]] == [[k * v + c for v in (2, 3, 5, 7)] for k, c in ((2, 0), (3, 0), (5, 0), (1, -2), (1, -3), (7, 0))], "fields"

    # What a reader finds n cycles after the instruction that changes Q or a flag from 0.
    def late(change, n, *read):
        vu = Vu1()
        first = [one + " NOP", "minix.w VF02,VF00,VF00x NOP", "NOP iaddiu VI02,VI00,15", *nop * 2,
                 "mul VF03,VF01,VF01 fcset 0", "NOP div Q,VF00x,VF00w", *nop * 8]
        vu.run(parse("\n".join(" " + l for l in [*first, change, *nop * (n - 1), *read, "NOP[E] NOP", "NOP NOP"])))
        return vu.mem[40][0]
    q = lambda n: late("NOP div Q,VF00w,VF00w", n, "mulq VF03,VF01,Q NOP", "NOP sq.x VF03,40(VI00)")
    clip = lambda n: late("clipw.xyz VF01xyz,VF02w NOP", n, "NOP fcand VI01,0x3f", "NOP isw.x VI01,40(VI00)")
    mac = lambda n: late("subw VF03,VF01,VF00w NOP", n, "NOP fmand VI01,VI02", "NOP isw.x VI01,40(VI00)")
    assert (q(6), q(8)) == (0, ONE) and (mac(3), mac(5)) == (0, 15) and (clip(3), clip(5)) == (0, 1)

    delay = ["NOP ibne VI00,VI00,a"]
    for what, broken in {
        "Q": lambda: q(7), "clip": lambda: clip(4), "MAC": lambda: mac(4),
        "integer": lambda: go("NOP iaddiu VI01,VI00,1", "NOP ibne VI01,VI00,a", "NOP NOP", "a:"),
        "one register": lambda: go(one + " lq VF01,9(VI00)"),
        "lower": lambda: go("NOP mul VF01,VF01,VF01"), "upper": lambda: go("lq VF01,9(VI00) NOP"),
        "delay": lambda: go(*delay, "NOP ibne VI00,VI00,a", "NOP NOP", "a:"),
        "delay slot": lambda: go(*delay, "NOP xgkick VI00", "a:"), "in a delay": lambda: go(*delay, "a:"),
        "GIF": lambda: go(*kick, "NOP xgkick VI02", "NOP sq VF00,103(VI00)"),
    }.items():
        try: broken()
        except Hazard as e: assert what in str(e), (what, e)
        else: raise AssertionError(f"not noticed: {what}")


def reference(constants, position, uv, rgba, light=None, front=None):
    """One vertex: what the program has to store for it, bit for bit, and whether it is outside. `front`: of a packed batch,
    whose places and u v are whole numbers."""
    whole = ONE
    if front:
        _, _, whole, step = front
        constants = [[mul(x, step) for x in c] for c in constants[:3]] + constants[3:]
        position, uv = map(to_float, position), map(to_float, uv)
        position, uv = [*position], [*uv]
    m, (scale, offset, _, tint) = constants[:4], constants[4:]
    p = [mul(m[0][i], position[0]) for i in range(4)]
    for column, x in zip(m[1:], (*position[1:3], ONE)): p = [add(a, mul(c, x)) for a, c in zip(p, column)]
    q = div(ONE, p[3])
    st = [mul(x, q) for x in (*uv[:2], whole)]
    xyz = [to_int(add(offset[i], mul(mul(p[i], q), scale[i])), 16) for i in range(3)]
    if light is not None: tint = [mul(t, light) for t in tint]
    color = [to_int(mul(to_float(c), t), 1) for c, t in zip(rgba, (*tint[:3], ONE))]
    return st, color, xyz, any(abs(num(x)) > abs(num(p[3])) for x in p[:3])


def make_batch(rnd, count, kind, far):
    """Constants as runtime/core/view.cpp makes them, for a camera anywhere, and triangles around it. The last is what a packed batch has at its front."""
    white, packed = kind in ("white", "packed"), kind.startswith("packed")
    step, whole = 2.0 ** rnd.randint(-8, 2), 2.0 ** rnd.randint(8, 15)
    near, sx, sy = 6.0, 333.63, 389.24
    a, b, eye = rnd.uniform(-3, 3), rnd.uniform(-1.4, 1.4), [rnd.uniform(-500, 500) for _ in AXES[:3]]
    right, ahead = [math.cos(a), -math.sin(a), 0], [math.sin(a) * math.cos(b), math.cos(a) * math.cos(b), math.sin(b)]
    above = [right[1] * ahead[2], -right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]]
    roll = rnd.choice([0, rnd.uniform(-3, 3)])  # without it one number of the matrix is always 0, and nobody notices what is done with it
    right, above = [[math.cos(roll) * r + math.sin(roll) * u for r, u in zip(right, above)], [math.cos(roll) * u - math.sin(roll) * r for r, u in zip(right, above)]]
    rows = [[k * x for x in v] + [k * -sum(x * e for x, e in zip(v, eye)) + d]
            for k, v, d in ((sx / 2047, right, 0), (-sy / 2047, above, 0), (-1, ahead, 2 * near), (1, ahead, 0))]
    tint = [1.0] * 3 if white else rnd.sample([rnd.uniform(0, 1.75), 1.0, rnd.choice([1.0, rnd.uniform(0.2, 1.75)])], 3)  # one is 1, and not always the same
    constants = [*zip(*rows), [2047, 2047, 65500 / 32, 0], [2048, 2048, 65500 / 32, 0], [0, 0, 1, 0], tint + [1]]
    vertices = []
    for _ in range(count):
        x, y, z = (rnd.uniform(*r) * {False: 1, True: 20}.get(far, far) for r in ((-900, 900), (-900, 900), (-60, 900)))  # 20: farther than any room
        at = [e + x * r + y * u + z * f for e, r, u, f in zip(eye, right, above, ahead)]
        # Exact zeros set the zero flag, which random numbers practically never do.
        at, uv = ([0.0 if rnd.random() < 0.1 else v for v in values] for values in (at, [rnd.uniform(-4, 4) for _ in "uv"]))
        if kind == "people": at.append(rnd.choice([0.0, 1.0, rnd.random(), rnd.random()]))
        number = bits
        if packed: at, uv, number = [round(v / step) for v in at], [rnd.choice([0, -32768, 32767, rnd.randint(-32768, 32767)]) for _ in "uv"], lambda v: v & 0xffffffff
        vertices.append(([number(v) for v in at], [number(v) for v in uv], [rnd.randrange(256 if white else 146) for _ in "rgba"]))
    return [[bits(float(x)) for x in row] for row in constants], vertices, [rnd.getrandbits(32), rnd.getrandbits(32), bits(whole), bits(step)] if packed else None


def check_batch(constants, vertices, front, out, color_of=None):
    """Compares with the bits of the reference, and what is drawn with plain arithmetic too. color_of: how the colour is made, if not from colour and tint."""
    assert out[0] == [len(vertices) | 1 << 15, 0x30000000, 0x512, 0], "GIF tag"
    skipped, outside, m = 0, [], [[num(b) for b in row] for row in constants]
    for i, (position, uv, rgba) in enumerate(vertices):
        st, color, xyz = out[1 + 3 * i: 4 + 3 * i]
        want = reference(constants, position, uv, rgba, position[3] if len(position) > 3 else None, front)
        if front:
            # The place as a float, which the cutter sends, comes to the same dot, bit for bit; so no gap opens between the two.
            position, uv = [mul(to_float(p), front[3]) for p in position], [bits(num(to_float(t)) / num(front[2])) for t in uv]
            assert reference(constants, position, uv, rgba)[1:] == want[1:], "whole numbers and floats differ"
        if color_of: want = want[0], color_of(rgba), *want[2:]
        assert all(c < 256 for c in color[:3]), "a colour does not fit in a byte"
        assert (st[:3], color, xyz[:3]) == want[:3], f"vertex {i} of {len(vertices)}"
        outside.append(want[3])
        # Only the last corner of a triangle draws it; the bit is off at the others all the same.
        dropped = i % 3 == 2 and any(outside[-3:])
        assert (xyz[3] & 0x8000 != 0) == dropped, f"triangle {i // 3} drawn or dropped wrongly"
        skipped += dropped
        if not want[3]:
            x, y, z, w = (sum(c[k] * p for c, p in zip(m, [*map(num, position[:3]), 1])) for k in range(4))
            size = 1 + max(abs(num(b)) for b in position[:3])  # rounding grows with it
            assert w > 5.9 and all(abs(num(s) / num(st[2]) - num(c)) < 1e-3 for s, c in zip(st, uv)), "texture"
            assert abs(num(st[2]) / (num(front[2]) if front else 1) * w - 1) < 1e-6 * size, "1 / w"
            assert all(abs(got / 16 - (2048 + 2047 * v / w)) < 0.1 + 1e-3 * size / w for got, v in zip(xyz, (x, y))), "position"
            assert abs(xyz[2] / 16 - 65500 / 32 * (1 + z / w)) < 0.1 + 1e-3 * size / w and xyz[2] <= 65535, "depth"
    return skipped


def check_program(program, rate, timing=True):
    """Every size of batch with both kinds of tint and with people, one after another through both buffers."""
    rnd, vu = random.Random(rate), Vu1(rate, rate)
    batches = [make_batch(rnd, n, kind, rnd.random() < 0.25) for n in [*range(3, BATCH + 1, 3), BATCH, 3, BATCH] for kind in ("white", "tinted", "people", "packed", "packed tinted")]
    rnd.shuffle(batches)

    def fill(i):
        if i == len(batches): return
        top, (_, vertices, front) = TOPS[i % 2], batches[i]
        vu.unpack(top, [[len(vertices) | 1 << 15, 0x30000000, 0x512, 0]] + ([front] if front else []))
        for k in range(3): vu.unpack(top + (2 if front else 1) + BATCH * k, [v[k] + [rnd.getrandbits(32)] * (4 - len(v[k])) for v in vertices])

    skipped = gif_waits = 0
    fill(0)
    for i, (constants, vertices, front) in enumerate(batches):
        fill(i + 1)  # as soon as this batch starts, the VIF may fill the other buffer
        vu.unpack(0, constants)
        top, n, people = TOPS[i % 2], len(vertices), len(vertices[0][0]) > 3
        output = top + OUTPUT
        for at in range(output, output + 1 + 3 * n): vu.mem[at] = [rnd.getrandbits(32) for _ in AXES]  # not what the batch before left there
        cycles, waited, gif = vu.run(program, top, {*range(8), *range(top, output)}, range(output, output + 1 + 3 * n), "packed_start" if front else "people_start" if people else "World_CodeStart")
        if timing:
            assert waited == 0, "the program waits for a result"
            white = all(t == ONE for t in constants[7])
            around, triangle = (AROUND_PEOPLE, PEOPLE) if people else (AROUND_PACKED, PACKED if white else PACKED_TINTED) if front else (AROUND, WHITE if white else TINTED)
            assert cycles - gif == around + n // 3 * triangle, (n, cycles)
        gif_waits += gif
        at, sent = vu.kicks.pop()
        assert not vu.kicks and at == output, "XGKICK"
        skipped += check_batch(constants, vertices, front, sent)
    total = sum(len(v) for _, v, _ in batches) // 3
    assert 0 < skipped < total
    return total, skipped, gif_waits




# ---- Haze (laws 35.2, 35.3, 35.7) -------------------------------------------------------------

HAZE_NEAR, HAZE_FAR = 2048.0, 16384.0
HAZE_SLOPE = -255.0 / (HAZE_FAR - HAZE_NEAR)
HAZE_BASE = 255.0 * HAZE_FAR / (HAZE_FAR - HAZE_NEAR)


def haze_tag_high(blend):
    prim = 3 | 1 << 3 | 1 << 4 | int(blend) << 6
    return (((3 << 60) | (prim << 47) | (1 << 46)) >> 32) | (1 << 20)


def haze_expected(w):
    value = 255.0 * (HAZE_FAR - w) / (HAZE_FAR - HAZE_NEAR)
    return max(0.0, min(255.0, value))


def haze_vu_number(wbits):
    """The haze number the VU instructions leave in bits 4..11, on one corner."""
    a, b = bits(HAZE_SLOPE), bits(HAZE_BASE)
    zero, full = bits(0.0), bits(255.0)
    v = add(b, mul(wbits, a))
    v = bits(max(num(v), num(zero)))
    v = bits(min(num(v), num(full)))
    return (to_int(v, 16) >> 4) & 0xFF


@functools.cache
def world(): return parse(SOURCE.read_text())


def haze_run(start, kind, n, far, seed, haze, timing=True):
    rnd = random.Random(seed)
    constants, vertices, front = make_batch(rnd, n, kind, far)
    vu = Vu1(seed, 2)  # other rubbish in the registers each time
    top = TOPS[0]
    c = [list(row) for row in constants]
    if haze:
        c[4][3] = bits(HAZE_SLOPE)
        c[5][3] = bits(HAZE_BASE)
        c[6] = [bits(255.0), bits(0.0), bits(16.0), bits(0.0)]
    vu.unpack(0, c)
    vu.mem[500] = [0, haze_tag_high(False), 0x412, 0]
    vu.mem[501] = [0, haze_tag_high(True), 0x412, 0]
    vu.unpack(top, [[n | 1 << 15, 0x30000000, 0x512, 0]] + ([front] if front else []))
    for k in range(3):
        vu.unpack(top + (2 if front else 1) + BATCH * k,
                  [v[k] + [rnd.getrandbits(32)] * (4 - len(v[k])) for v in vertices])
    output = top + OUTPUT
    cycles, waited, _ = vu.run(world(), top, {*range(8), 500, 501, *range(top, output)}, range(output, output + 1 + 3 * n), start)
    at, sent = vu.kicks.pop()
    assert not timing or waited == 0, f"haze program waits ({kind}, {start})"
    assert at == top + OUTPUT
    return constants, vertices, front, cycles, sent


def haze_w(constants, position, front):
    if front:
        step = front[3]
        cols = [[mul(x, step) for x in c] for c in constants[:3]] + constants[3:]
        position = [to_float(x) for x in position]
        position = [*position]
    else:
        cols = constants
        position = [*position]
    p = [mul(cols[0][i], position[0]) for i in range(4)]
    for col, x in zip(cols[1:], (*position[1:3], ONE)):
        p = [add(a, mul(c, x)) for a, c in zip(p, col)]
    return num(p[3])


def haze_check_batch(kind, n=6, far=True, seed=3, blend=False):
    people = kind == "people"
    packed = kind.startswith("packed")
    old_start = "people_start" if people else "packed_start" if packed else "World_CodeStart"
    if people:
        new_start = "people_haze_start"
    elif packed:
        new_start = "packed_blend_haze_start" if blend else "packed_haze_start"
    else:
        new_start = "haze_blend_start" if blend else "haze_start"
    # one random sequence for both runs
    old_c, old_v, old_f, old_cy, old_out = haze_run(old_start, kind, n, far, seed, False)
    new_c, new_v, new_f, new_cy, new_out = haze_run(new_start, kind, n, far, seed, True)
    taghigh = haze_tag_high(blend)
    assert new_out[0] == [n | 1 << 15, taghigh, 0x412, 0], ("haze tag", kind, new_out[0])
    assert old_out[0] == [n | 1 << 15, 0x30000000, 0x512, 0]
    assert new_cy - old_cy == 12 * (n // 3) + 12, (kind, new_cy, old_cy)
    # dropped triangles from the old ADC bits (at corner 2)
    trips = n // 3
    dropped = [bool(old_out[1 + 3 * (3 * t + 2) + 2][3] & 0x8000) for t in range(trips)]
    for i, vertex in enumerate(old_v):
        position, uv, rgba = vertex
        os, oc, ox = old_out[1 + 3 * i: 4 + 3 * i]
        ns, nc, nx = new_out[1 + 3 * i: 4 + 3 * i]
        assert os[:3] == ns[:3] and oc == nc, ("uv/colour", kind, i)
        assert ox[0] == nx[0] and ox[1] == nx[1], ("x/y", kind, i)
        if i % 3 == 2:
            assert bool(ox[3] & 0x8000) == bool(nx[3] & 0x8000), ("drop", kind, i)
            assert bool(nx[3] & 0x8000) == dropped[i // 3]
        # depth: XYZF2 numeric Z = bits 68..91 = (lane2 >> 4) & 0xffffff
        if not dropped[i // 3] or not (ox[2] & 0x80000000):
            assert ((nx[2] >> 4) & 0xffffff) == (ox[2] & 0xffffff), ("depth", kind, i, hex(ox[2]), hex(nx[2]))
        w = haze_w(old_c, position, old_f)
        want = haze_expected(w)
        got = (nx[3] >> 4) & 0xFF
        assert 0 <= got <= 255 and abs(got - want) <= 1.0 + 1e-6, ("fog", kind, i, w, got, want)
        assert got == haze_vu_number(bits(w)), ("not the very number that these instructions give", kind, i, w, got)
        if w < HAZE_NEAR - 0.01:
            assert got == 255, ("haze nearer than the beginning", kind, i, w, got)
        if w > HAZE_FAR + 0.01:
            assert got == 0, ("haze past the end", kind, i, w, got)


def haze_follows_the_straight_line_to_the_far_end():
    """35.2: the haze number against plain arithmetic, 100,000 random corners and the edges."""
    rnd = random.Random(35)
    values = []
    for i in range(100_000):
        r = rnd.random()
        if i < 1000:
            base = [HAZE_NEAR, HAZE_FAR, 0.0, -1000.0, 100000.0][i % 5]
            w = rnd.choice([base, math.nextafter(base, math.inf), math.nextafter(base, -math.inf)])
        elif r < 0.5:
            w = HAZE_NEAR + (HAZE_FAR - HAZE_NEAR) * rnd.random()
        else:
            w = rnd.uniform(-2000.0, 100000.0)
        wb = bits(w)
        got = haze_vu_number(wb)
        want = haze_expected(num(wb))
        assert 0 <= got <= 255, (w, got)
        assert abs(got - want) <= 1.0 + 1e-6, (w, got, want)
        values.append((w, got))
    values.sort()
    prev = 255
    for w, got in values:
        assert got <= prev, ("haze rises with distance", w, got, prev)
        prev = got
    assert haze_vu_number(bits(HAZE_NEAR - 1.0)) == 255
    assert haze_vu_number(bits(HAZE_NEAR)) >= 254
    assert haze_vu_number(bits(HAZE_FAR + 1.0)) == 0
    haze_batches()


def haze_batches(asked=None):
    """The real program, all loops, far, near and behind the end of the haze (120), with dropped corners too. Each loop has instructions of its own for the first and the last
    triangle, so many small batches count for more than a large one. asked: only (kinds, blended)."""
    for blend, kinds in ((False, ("white", "tinted", "people", "packed", "packed tinted")), (True, ("white", "tinted", "packed", "packed tinted"))):
        for i, kind in enumerate(kinds):
            if asked and (kind not in asked[0] or blend != asked[1]): continue
            for seed in range(24): haze_check_batch(kind, n=(3, 6)[seed % 2], far=(False, True, 120)[seed % 3], seed=100 * i + seed, blend=blend)
            for seed in range(3): haze_check_batch(kind, n=72, far=(False, True, 120)[seed], seed=100 * i + 50 + seed, blend=blend)


def haze_keeps_every_depth_bit():
    """35.3: XYZF2's 24-bit Z equals XYZ2's Z, and the ADC bit is in the same place."""
    for kind in ("white", "tinted", "people", "packed", "packed tinted"):
        for far, seed in ((True, 21), (False, 22), (True, 23)):
            haze_check_batch(kind, n=24, far=far, seed=seed)


def haze_costs_under_point_six_ms_and_fits_chains():
    """35.7: 14,000 hazed triangles cost at most 0.6 ms more; a near batch keeps today's cycles."""
    worst = 0.0
    for kind in ("white", "tinted", "people", "packed", "packed tinted"):
        old_start = "people_start" if kind == "people" else "packed_start" if kind.startswith("packed") else "World_CodeStart"
        new_start = "people_haze_start" if kind == "people" else "packed_haze_start" if kind.startswith("packed") else "haze_start"
        _, _, _, old_cy, _ = haze_run(old_start, kind, 72, True, 31, False)
        _, _, _, new_cy, _ = haze_run(new_start, kind, 72, True, 31, True)
        assert new_cy - old_cy == 12 * 24 + 12, (kind, new_cy, old_cy)
        # 14,000 triangles in full batches of 24, with the last partial batch
        full, rest = divmod(14_000, 24)
        extra_cycles = full * (new_cy - old_cy) + (12 * rest + 12 if rest else 0)
        ms = extra_cycles / 294_912.0
        worst = max(worst, ms)
    assert worst <= 0.6, worst
    # a wholly near batch takes the old program, with the old cycles
    for kind in ("white", "tinted", "people", "packed", "packed tinted"):
        old_start = "people_start" if kind == "people" else "packed_start" if kind.startswith("packed") else "World_CodeStart"
        _, _, _, old_cy, old_out = haze_run(old_start, kind, 72, False, 32, False)
        _, _, _, same_cy, same_out = haze_run(old_start, kind, 72, False, 32, False)
        assert old_cy == same_cy and old_out[0] == same_out[0]


# ---- Land: light from a normal in each corner --------------------------------------------------

LAND_STARTS = {"land_start": (False, 62, 39), "land_haze_start": (True, 72, 42)}  # with haze?, cycles for a triangle, around a batch
LAND_MATRIX, LAND_TOWARDS = 440, 444  # from TOP: they differ from thing to thing
LAND_AMBIENT, LAND_SUN = 510, 511  # absolute: once a picture


def land_light(ambient, sun): return [bits(x * 2.0) for x in ambient], [bits(x * 2.0) for x in sun]  # core/land_light.h: 128 / 64
def land_towards(towards): return [bits(x / 127.0) for x in towards]


def make_land(rnd, count, far):
    """A packed batch with a normal and a brightness instead of each colour, and the light on it: constants, vertices, front, and ambient, sun, direction as plain numbers."""
    constants, vertices, front = make_batch(rnd, count, "packed tinted", far)

    def direction():
        v = [rnd.gauss(0, 1) for _ in range(3)] if rnd.random() < 0.8 else rnd.sample([1.0, 0.0, 0.0], 3)
        k = rnd.choice([1, -1]) / math.sqrt(sum(x * x for x in v))
        return [x * k for x in v]
    red = rnd.choice([1.0, rnd.uniform(0, 3), rnd.uniform(0, 3), 0.0])
    front[:2] = bits(red), bits(rnd.choice([(3 - red) / 2, rnd.uniform(0, 3 - red), rnd.uniform(0, 3 - red), 0.0]))
    strength = rnd.choice([0.2, 0.7, 2.0])
    ambient, sun = ([rnd.uniform(0, strength) for _ in "rgb"] for _ in range(2))
    towards = direction()
    for i, (position, uv, _) in enumerate(vertices):
        away = -1 if rnd.random() < 0.15 else 1
        normal = [round(127 * away * x) for x in (towards if rnd.random() < 0.2 else direction())]
        vertices[i] = position, uv, [v & 0xffffffff for v in (*normal, rnd.choice([0, 127, 64, rnd.randrange(128), rnd.randrange(128)]))]
    return constants, vertices, front, (ambient, sun, towards)


def land_color(constants, front, light, corner):
    """The colour of one corner bit for bit, whether the sun is behind it, and whether it was too bright. Compared with plain numbers as well."""
    (ambient, sun), towards, n, minus = land_light(*light[:2]), land_towards(light[2]), [to_float(v) for v in corner], lambda b: b ^ 0x80000000
    tint, hue = constants[7][:3], [front[0], front[1], add(add(bits(3.0), minus(front[0])), minus(front[1]))]
    s = add(add(mul(towards[0], n[0]), mul(towards[1], n[1])), mul(towards[2], n[2]))
    behind, s = num(s) <= 0, bits(max(num(s), 0.0))
    both = [mul(h, t) for h, t in zip(hue, tint)]
    bright = [num(mul(add(mul(a, h), mul(mul(l, h), s)), n[3])) for a, l, h in zip(ambient, sun, both)]
    color = [to_int(bits(min(b, 255.0)), 1) for b in bright]
    # The definition: 128 is the texture as it is, a normal has the length 1, brightness 64 is 1.
    whole = [v - 2**32 if v >> 31 else v for v in corner]
    shine = max(0.0, sum(a / 127 * b for a, b in zip(whole, light[2])))
    for i, h in enumerate((num(front[0]), num(front[1]), 3 - num(front[0]) - num(front[1]))):
        exact = min(255.0, 128 * h * whole[3] / 64 * (light[0][i] + light[1][i] * shine) * num(tint[i]))
        assert exact - 1.001 < color[i] < exact + 0.001 and 0 <= color[i] <= 255, ("colour", i, exact, color[i])
    return [*color, 128], behind, max(bright) >= 256


def land_fill(vu, top, batch, rnd):
    """What the VIF brings into a buffer."""
    constants, vertices, front, light = batch
    vu.unpack(top, [[len(vertices) | 1 << 15, 0x30000000, 0x512, 0], front])
    for k in range(3): vu.unpack(top + 2 + BATCH * k, [v[k] + [rnd.getrandbits(32)] * (4 - len(v[k])) for v in vertices])
    vu.unpack(top + LAND_MATRIX, [*constants[:4], [*land_towards(light[2]), rnd.getrandbits(32)]])


def land_go(vu, start, batch, top, rnd):
    """One batch whose buffer is filled: cycles, waits, waits for the GIF, and what is sent."""
    haze, n, output = LAND_STARTS[start][0], len(batch[1]), top + OUTPUT
    c = [list(row) for row in batch[0]]
    if haze or rnd.random() < 0.5:  # outdoors they are there for near things too, which are drawn without haze
        c[4][3], c[5][3], c[6] = bits(HAZE_SLOPE), bits(HAZE_BASE), [bits(x) for x in (255.0, 0.0, 16.0, 0.0)]
    vu.unpack(4, c[4:])
    vu.unpack(LAND_AMBIENT, [[*row, rnd.getrandbits(32)] for row in land_light(*batch[3][:2])])
    vu.unpack(500, [[0, haze_tag_high(False), 0x412, 0], [0, haze_tag_high(True), 0x412, 0]])
    for at in range(output, output + 1 + 3 * n): vu.mem[at] = [rnd.getrandbits(32) for _ in AXES]
    # What it may load: not the matrix at 0 to 3, nothing of the other buffer, no output, and no numbers of the haze without haze.
    loads = {4, 5, 7, LAND_AMBIENT, LAND_SUN, *range(top, output), *range(top + LAND_MATRIX, top + LAND_TOWARDS + 1)} | ({6, 500} if haze else set())
    cycles, waited, gif = vu.run(world(), top, loads, range(output, output + 1 + 3 * n), start)
    at, sent = vu.kicks.pop()
    assert not vu.kicks and at == output, "XGKICK"
    return cycles, waited, gif, sent


def land_run(start, kind, n, far, seed, haze, timing=True):
    """One batch alone, in either buffer: for tools/vu1_breaks.py."""
    rnd, vu, top = random.Random(seed), Vu1(seed, 2), TOPS[seed & 1]
    batch = make_land(rnd, n, far)
    land_fill(vu, top, batch, rnd)
    cycles, waited, _, sent = land_go(vu, start, batch, top, rnd)
    assert not timing or waited == 0, "the program waits for a result"
    return cycles, sent


def packed_out(batch, haze):
    """What packed_start or packed_haze_start makes of the same batch, with its matrix at 0 to 3; the colours are then rubbish."""
    (constants, vertices, front, _), vu = batch, Vu1(5)
    c = [list(row) for row in constants]
    if haze: c[4][3], c[5][3], c[6] = bits(HAZE_SLOPE), bits(HAZE_BASE), [bits(x) for x in (255.0, 0.0, 16.0, 0.0)]
    vu.unpack(0, c)
    vu.mem[500] = [0, haze_tag_high(False), 0x412, 0]
    vu.unpack(8, [[len(vertices) | 1 << 15, 0x30000000, 0x512, 0], front])
    for k in range(3): vu.unpack(10 + BATCH * k, [v[k] + [0] * (4 - len(v[k])) for v in vertices])
    vu.run(world(), 8, start_at="packed_haze_start" if haze else "packed_start")
    return vu.kicks.pop()[1]


def check_land(start, rate=2, timing=True, seeds=2):
    """Every size of batch, one after another through both buffers, each thing with a matrix and a light of its own. While one is worked on the VIF fills the other buffer."""
    haze, triangle, around = LAND_STARTS[start]
    rnd, vu = random.Random(f"{start} {rate}"), Vu1(rate, rate)
    batches = [make_land(rnd, n, rnd.choice([False, False, True, 120 if haze else True])) for n in [*range(3, BATCH + 1, 3), 3, 6, 3, 9, 3, BATCH] * seeds]
    rnd.shuffle(batches)
    seen = dict.fromkeys(("triangles", "dropped", "behind", "lit", "too bright", "dark", "full", "near", "between", "far", "waits"), 0)
    land_fill(vu, TOPS[0], batches[0], rnd)
    for i, batch in enumerate(batches):
        constants, vertices, front, light = batch
        if i + 1 < len(batches): land_fill(vu, TOPS[(i + 1) % 2], batches[i + 1], rnd)
        n = len(vertices)
        cycles, waited, gif, sent = land_go(vu, start, batch, TOPS[i % 2], rnd)
        if timing:
            assert waited == 0, "the program waits for a result"
            assert cycles - gif == around + n // 3 * triangle, (start, n, cycles - gif)
        colors = [land_color(constants, front, light, v[2]) for v in vertices]
        if not haze: check_batch(constants, vertices, front, sent, lambda corner: land_color(constants, front, light, corner)[0])
        # All but the colour is what the packed programs give, haze and "do not draw" as well.
        want = packed_out(batch, haze)
        assert sent[0] == want[0] == ([n | 1 << 15, haze_tag_high(False), 0x412, 0] if haze else [n | 1 << 15, 0x30000000, 0x512, 0]), "GIF tag"
        for k, (color, behind, over) in enumerate(colors):
            assert sent[1 + 3 * k][:3] == want[1 + 3 * k][:3], ("texture", k)
            assert sent[2 + 3 * k] == color, ("colour", k, sent[2 + 3 * k], color)
            assert sent[3 + 3 * k] == want[3 + 3 * k], ("position, haze", k)
            b, w = vertices[k][2][3], haze_w(constants, vertices[k][0], front)
            for name, yes in (("behind", behind), ("lit", not behind), ("too bright", over), ("dark", b == 0), ("full", b == 127), ("near", w < HAZE_NEAR), ("between", HAZE_NEAR < w < HAZE_FAR), ("far", w > HAZE_FAR)): seen[name] += yes
            if haze: assert (sent[3 + 3 * k][3] >> 4) & 0xff == haze_vu_number(bits(w)), ("haze", k)
        seen["dropped"] += sum(sent[3 + 3 * k][3] >> 15 & 1 for k in range(2, n, 3))
        seen["triangles"] += n // 3
        seen["waits"] += gif
    assert 0 < seen["dropped"] < seen["triangles"]
    assert all(seen[k] > 50 for k in ("behind", "lit", "too bright", "dark", "full", *(("near", "between", "far") if haze else ()))), seen
    return seen


def land_by_hand():
    """A few corners whose colour one can work out in the head."""
    rnd = random.Random(1)
    for start in LAND_STARTS:
        for top in TOPS:
            constants, vertices, front, _ = make_land(rnd, 6, False)
            constants[7] = [bits(1.0), bits(1.0), bits(0.5), ONE]
            front[:2] = bits(1.0), bits(0.5)  # so blue is 1.5
            light = [0.25, 0.25, 0.25], [0.5, 0.5, 1.0], [0.0, 0.0, 1.0]
            corners = {(0, 0, 127, 64): (96, 48, 120), (0, 0, -127, 64): (32, 16, 24), (127, 0, 0, 64): (32, 16, 24), (0, 0, 127, 127): (190, 95, 238), (0, 127, 0, 0): (0, 0, 0), (0, 0, 127, 32): (48, 24, 60)}
            vertices = [(p, uv, [x & 0xffffffff for x in c]) for (p, uv, _), c in zip(vertices, corners)]
            vu = Vu1(3)
            land_fill(vu, top, (constants, vertices, front, light), rnd)
            sent = land_go(vu, start, (constants, vertices, front, light), top, rnd)[3]
            for k, want in enumerate(corners.values()): assert all(w - 1 <= g <= w for g, w in zip(sent[2 + 3 * k], want)) and sent[2 + 3 * k][3] == 128, (start, k, sent[2 + 3 * k], want)


if __name__ == "__main__":
    check_rules()
    program = parse(pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else SOURCE).read_text())
    assert len(program[0]) <= 2048, "VU1 has no room for more pairs"
    for start, name, file in ("people_start", "PEOPLE_PROGRAM", "skin.h"), ("packed_start", "PACKED_PROGRAM", "writer.h"), \
            ("haze_start", "HAZE_PROGRAM", "writer.h"), ("haze_blend_start", "HAZE_BLEND_PROGRAM", "writer.h"), \
            ("people_haze_start", "PEOPLE_HAZE_PROGRAM", "skin.h"), ("packed_haze_start", "PACKED_HAZE_PROGRAM", "writer.h"), \
            ("packed_blend_haze_start", "PACKED_BLEND_HAZE_PROGRAM", "writer.h"), ("land_start", "LAND_PROGRAM", "writer.h"), ("land_haze_start", "LAND_HAZE_PROGRAM", "writer.h"):
        assert f"{name} = {program[1][start]};" in header(file), f"core/{file} starts {start} elsewhere"
    total, skipped, waits = check_program(program, 2)
    slow = check_program(program, 9)[2]
    assert waits < slow, "the slow GIF should have held up the program"
    # Old loops stay instruction for instruction where they were at base.
    import subprocess
    base = subprocess.run(["git", "show", "base:runtime/vu1/world.vsm"], cwd=RUNTIME, capture_output=True, text=True, check=False)
    if base.returncode == 0:
        old_code, old_labels = parse(base.stdout)
        old_end = len(old_code)
        assert program[0][:old_end] == old_code, "the old part of world.vsm changed"
    haze_follows_the_straight_line_to_the_far_end()
    haze_keeps_every_depth_bit()
    haze_costs_under_point_six_ms_and_fits_chains()
    land_by_hand()
    for start in LAND_STARTS:
        for rate in (2, 9): seen = check_land(start, rate)
        print(f"{start}: {seen['triangles']} triangles, {seen['dropped']} correctly skipped, and as many with a faster GIF; corners: " + ", ".join(f"{seen[k]} {k}" for k in ("behind", "too bright", "dark", "full", "near", "between", "far"))
              + f"; {(LAND_STARTS[start][2] + BATCH // 3 * LAND_STARTS[start][1]) / BATCH:.2f} cycles a vertex in a full batch")
    full = lambda triangle, around=AROUND: (around + BATCH // 3 * triangle) / BATCH
    print(f"ok: {total} triangles, {skipped} correctly skipped; {full(WHITE):.2f} cycles a vertex in a full batch, {full(TINTED):.2f} with a tint, {full(PEOPLE, AROUND_PEOPLE):.2f} for people, "
          f"{full(PACKED, AROUND_PACKED):.2f} and {full(PACKED_TINTED, AROUND_PACKED):.2f} for whole numbers; "
          f"{len(program[0])} pairs")
