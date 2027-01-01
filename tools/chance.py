#!/usr/bin/env python3
"""What a list of errands comes to on the PC when chance falls otherwise, and whether a console's result is among it.

  chance.py <folder of a disc: files/ and playcheck.exe> <list.errands> [digest of the console, or -] [runs, 30] [behind]

Each run has another picture rate, from 29.5 on in steps of 0.025: that is enough for people to stroll elsewhere and for shots to fall otherwise. Prints how often each
digest came out, what it differs in from the most frequent one, and how often the player died. Fails if the console's is not among them, or if a run does not reach the end.
"""
import collections, concurrent.futures, pathlib, re, struct, subprocess, sys, tempfile

COUNTED = 1 | 2 | 4 | 8 | 32  # OFF, GONE, DEAD, LOCKED, BROKEN of story::PlacedState: what play_digest counts


def parts(state):
    """The digest, and what it counts: stages and flags of quests, goals, flags of what is placed."""
    at, out = 4, {}
    for part in ("quest", "goal", "placed"):
        count, each = struct.unpack_from("<2I", state, at); at += 8
        forms = struct.unpack_from(f"<{count}I", state, at); at += 4 * count
        for i, form in enumerate(forms):
            one = state[at + i * each:at + (i + 1) * each]
            word = struct.unpack_from("<H", one)[0] if each > 1 else one[0]
            out[part, form, i if part == "goal" else 0] = (one[0], struct.unpack_from("<H", one, 2)[0]) if part == "quest" else word if part == "goal" else word & COUNTED
        at += count * each
    return f"{struct.unpack_from('<I', state)[0]:08x}", out


def main(disc, errands, digest="-", runs="30", *more):
    disc = pathlib.Path(disc)
    with tempfile.TemporaryDirectory() as folder:
        def one(k):
            end = pathlib.Path(folder) / f"{k}.state"
            done = subprocess.run([disc / "playcheck.exe", disc / "files", errands, "3000", f"{29.5 + 0.025 * k:.3f}/s", end, *more], capture_output=True, check=False, text=True, errors="replace")
            died = re.search(r"errands.*, the player (\d+) times", done.stdout)
            if not end.exists(): return done.returncode or 1, None, (done.stderr or done.stdout).strip()[-200:]  # it broke, and came to nothing
            return done.returncode, parts(end.read_bytes()), int(died[1]) if died else 0
        with concurrent.futures.ThreadPoolExecutor(4) as pool: ends = list(pool.map(one, range(int(runs))))
    failed = [f"{sum(code != 0 for code, *_ in ends)} runs did not reach the end"] if any(code for code, *_ in ends) else []
    broken = [said for _, what, said in ends if not what]
    if broken: failed.append(f"{len(broken)} of them broke: {broken[0]}")
    ends = [e for e in ends if e[1]]
    if not ends:
        print("FAILED: " + "; ".join(failed))
        sys.exit(1)
    often = collections.Counter(d for _, (d, _), _ in ends).most_common()
    print(f"{len(ends)} runs: " + ", ".join(f"{d} {n} times" for d, n in often))
    usual = next(what for _, (d, what), _ in ends if d == often[0][0])
    for (part, form, _, a, b), n in collections.Counter((*k, usual[k], v) for _, (_, what), _ in ends for k, v in what.items() if v != usual[k]).most_common(20):
        print(f"  {part} {form:08x}: {b} instead of {a}, {n} times")
    deaths = [n for *_, n in ends]
    print(f"the player died {sum(deaths)} times, in {sum(n > 0 for n in deaths)} runs: {deaths}")
    if digest != "-" and digest not in dict(often): failed.append(f"{digest} is not among them")
    print("FAILED: " + "; ".join(failed) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    if len(sys.argv) < 3: sys.exit(__doc__)
    main(*sys.argv[1:])
