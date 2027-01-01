#!/usr/bin/env python3
"""What played lists come to is kept in a file, and compared: a game that goes otherwise than before is noticed, and where it begins to.

  ends.py <file.ends> <playcheck> <folder of a disc> [list.errands ...]                    compares; without a list the disc's own
  ends.py <file.ends> <playcheck> <folder of a disc> [list.errands ...] why="<a line>"     keeps what comes out now, and says in the file why it is another one

Each list is played from the eyes and from behind, at 25 and at 29.97 pictures a second. The engine does the same each time with the same numbers, so everything counts: the
end, and a digit for each picture before it (playcheck's `Signs`). Kilnlight's file is tools/kilnlight.ends; that of a player's disc is <folder>/lists.ends, and stays beside the disc.
Another compiler or PC may round otherwise; the file says where it was made, and elsewhere only the ends are compared.
"""
import concurrent.futures, pathlib, platform, re, subprocess, sys, tempfile, time

RATES = "25", "29.97"
HERE = f"{platform.system()} {platform.machine()}"


def played(playcheck, folder, errands, rate, view):
    """The run as lines: the end, then a line for each second of an errand."""
    with tempfile.TemporaryDirectory() as own:
        trace = pathlib.Path(own) / "a.trace"
        done = subprocess.run([pathlib.Path(playcheck).resolve(), folder, *([errands] if errands else []), "4000", f"{rate}/s", trace, *view], capture_output=True, check=False, text=True, encoding="utf-8", errors="replace")
        end = next((l for l in done.stdout.splitlines() if re.match(r"\d+ of \d+ errands", l)), None)
        if not end or not trace.exists(): raise RuntimeError(f"playcheck broke, with {done.returncode}: {(done.stderr or done.stdout).strip()[-300:]}")
        return [f"end {end}", *trace.read_text().splitlines()], done.returncode == 0


def read(path):
    """What was kept: the lines that say why, where it was made, and each run by its name."""
    why, where, runs, now = [], "", {}, None
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("why "): why.append(line)
        elif line.startswith("on "): where = line[3:]
        elif line.startswith("run "): now = runs.setdefault(line[4:], [])
        elif line and now is not None: now.append(line)
    return why, where, runs


def difference(kept, came, rate, all_of=True):
    """Where a run begins to be another one than the one that was kept, or None."""
    ends = f"it was \"{kept[0][4:]}\", and is \"{came[0][4:]}\"" if kept[0] != came[0] else f"the end is the same: {came[0][4:]}"
    if not all_of: return ends if kept[0] != came[0] else None
    picture = 0
    for old, new in zip(kept[1:], came[1:]):
        (second, errand, signs), (second2, errand2, signs2) = old.split(), new.split()
        if old != new:
            alike = next((i for i, (a, b) in enumerate(zip(signs, signs2)) if a != b), min(len(signs), len(signs2))) if (second, errand) == (second2, errand2) else 0
            return f"from picture {picture + alike} on ({(picture + alike) / float(rate):.1f} s, after errand {errand}); {ends}"
        picture += len(signs)
    return f"from picture {picture} on, where one of them ends; {ends}" if len(kept) != len(came) or kept[0] != came[0] else None


def main(words):
    why = next((w[4:].strip() for w in words if w.startswith("why=")), None)
    words = [w for w in words if not w.startswith("why=")]
    if len(words) < 3 or why == "": sys.exit(__doc__)
    path, (playcheck, folder, *lists) = pathlib.Path(words[0]), words[1:]
    runs = {f"{pathlib.Path(l).stem if l else 'own'}, {view or 'eyes'}, {rate}": (l, rate, [view] if view else []) for l in lists or [None] for view in ("", "behind") for rate in RATES}
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        came = {name: pool.submit(played, playcheck, folder, *run) for name, run in runs.items()}
    try: came = {name: one.result() for name, one in came.items()}
    except (RuntimeError, OSError) as e:
        print(f"FAILED: {e}")
        return False
    if stuck := [f"{name}: {lines[0][4:]}" for name, (lines, good) in came.items() if not good]:
        print("FAILED: a list does not reach its end: " + "; ".join(stuck))
        return False
    before, where, kept = read(path) if path.exists() else ([], "", {})
    if why:
        # Runs of lists that were not played now stay as they were.
        kept |= {name: lines for name, (lines, _) in came.items()}
        text = [*before, f"why {time.strftime('%Y-%m-%d')}: {why}", f"on {HERE}", *(l for name in sorted(kept) for l in (f"run {name}", *kept[name]))]
        path.write_text("\n".join(text) + "\n", encoding="utf-8", newline="\n")
        print(f"kept: {len(came)} runs")
        return True
    if not kept: sys.exit(f"FAILED: nothing is kept in {path} yet: with why=\"..\" it is")
    failed = [f"{name}: nothing is kept of it" for name in came if name not in kept]
    if not lists: failed += [f"{name}: it was not played" for name in kept if name not in came]
    failed += [f"{name}: {what}" for name, (lines, _) in came.items() if name in kept and (what := difference(kept[name], lines, runs[name][1], where == HERE))]
    for f in failed: print("DIFFERS " + f)
    print(f"FAILED: {len(failed)} of {len(came)} runs. If it should be so: why=\"..\"" if failed else f"ok: {len(came)} runs as before" + ("" if where == HERE else f", only their ends; it was kept on {where}"))
    return not failed


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
