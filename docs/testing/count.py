"""Counts for docs/testing.md. faults.csv has one row for each line of docs/bugs.md, in its order.

python docs/testing/count.py            the tables
python docs/testing/count.py sample     the 30 lines that were sorted twice (seed 20261224)

aims.csv: which lines a technique could have shown, by our judgement. trial.csv: the old faults of the trial and the commit that corrected each.
"""
import csv
import random
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).parent
SEED = 20261224
DRAW = 20261225
STAYS = {7, 15, 19, 20, 23, 32, 43, 92}  # open, or a limit that stays: nothing to bring back
NOT_IN_GIT = {31, 55}  # corrected before anything was committed
FIELDS = ("kind", "where", "found", "cheapest", "sure")
KNOWN = {
    "kind": "picture rule content limit timing movement saving platform measuring none".split(),
    "where": "converter engine story tool design test".split(),
    "found": "law model reading eyes console play relation compare count random example break build known".split(),
    "cheapest": "random relation structure count watch play example picture eyes model console build reading none".split(),
    "sure": "high medium low".split(),
}


def read(name):
    with open(HERE / name, encoding="utf-8") as file:
        rows = {int(row["line"]): row for row in csv.DictReader(file)}
    for line, row in rows.items():
        for field in FIELDS:
            assert row[field] in KNOWN[field], (name, line, field, row[field])
    return rows


def cross(rows, down, across):
    table = Counter((row[down], row[across]) for row in rows)
    columns = [name for name in KNOWN[across] if any(table[key, name] for key in KNOWN[down])]
    print(f"\n{down} \\ {across}: " + " ".join(columns) + " | all")
    for key in sorted(KNOWN[down], key=lambda key: -sum(table[key, name] for name in columns)):
        cells = [table[key, name] for name in columns]
        if sum(cells):
            print(f"  {key:10}" + " ".join(f"{cell or '.':>{len(name)}}" for cell, name in zip(cells, columns)), "|", sum(cells))


def kappa(pairs):
    same = sum(a == b for a, b in pairs) / len(pairs)
    left, right = Counter(a for a, _ in pairs), Counter(b for _, b in pairs)
    chance = sum(left[key] * right[key] for key in left) / len(pairs) ** 2
    return same, (same - chance) / (1 - chance)


faults = read("faults.csv")
lines = [text for text in (HERE.parent / "bugs.md").read_text(encoding="utf-8").splitlines() if text.startswith("|")][2:]
# bugs.md grows; what is sorted here is its first 118 lines, as of 2026-12-24.
assert sorted(faults) == list(range(1, len(faults) + 1)) and len(lines) >= len(faults)
sample = random.Random(SEED).sample(range(1, len(faults) + 1), 30)

if sys.argv[1:] == ["sample"]:
    print(sample)
    sys.exit()

rows = list(faults.values())
print(len(rows), "lines")
cross(rows, "kind", "where")
cross(rows, "kind", "found")
cross(rows, "found", "cheapest")
cross(rows, "kind", "cheapest")
cross(rows, "cheapest", "sure")

ours = [row for row in rows if row["kind"] not in ("measuring", "none")]
print(f"\nin the game itself: {len(ours)}; in how we look: {sum(row['kind'] == 'measuring' for row in rows)}")
print("the way that found it was the cheapest:", sum(row["found"] == row["cheapest"] for row in rows), "of", len(rows))
cross(ours, "found", "cheapest")

again = read("again.csv")
assert sorted(again) == sorted(sample)
print("\nsorted twice, 30 lines: agreement, Cohen's kappa")
for field in FIELDS:
    pairs = [(faults[line][field], again[line][field]) for line in sample]
    print("  {:9} {:4.0%} {:5.2f}  ".format(field, *kappa(pairs)),
          " ".join(f"{line}:{a}/{b}" for line, (a, b) in zip(sample, pairs) if a != b))

trial = csv.DictReader(open(HERE / "trial.csv", encoding="utf-8"))
trial = [(int(row["line"]), row["chosen"], row["fixed"]) for row in trial]
pool = [line for line, row in faults.items() if row["kind"] not in ("measuring", "none") and line not in STAYS]
drawn = [line for line in random.Random(DRAW).sample(pool, len(pool)) if line not in NOT_IN_GIT][:12]
assert drawn == [line for line, chosen, _ in trial if chosen == "drawn"] and len({line for line, _, _ in trial}) == 24
for _, _, commit in trial:
    subprocess.run(["git", "-C", HERE, "cat-file", "-e", commit + "^{commit}"], check=True)

print(f"\ncould have shown, of all {len(rows)}; of the game's own {len(ours)}; of the trial's 24")
for row in csv.DictReader(open(HERE / "aims.csv", encoding="utf-8")):
    aimed = {int(line) for line in row["lines"].split()}
    own = sum(faults[line]["kind"] not in ("measuring", "none") for line in aimed)
    old = sorted(aimed & {line for line, _, _ in trial})
    print(f"  {row['technique']:58} {len(aimed):3} {own:3} {len(old):3}  ", *old)
print("\nthe trial:", len(pool), "to draw from; kinds", dict(Counter(faults[line]["kind"] for line, _, _ in trial)))
candidates = "structure search relations laws a pictures".split()
seen = {int(line) for row in csv.DictReader(open(HERE / "aims.csv", encoding="utf-8")) if row["technique"].split()[0] in candidates
        for line in row["lines"].split()}
print("aimed at by none of the six candidates:", *sorted({line for line, _, _ in trial} - seen))
