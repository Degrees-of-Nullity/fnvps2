#!/usr/bin/env python3
"""Looks whether each corrected fault in docs/bugs.md is still watched: python tools/check_bugs.py

The last column of a row that is not open ends with "Test: `name`, .." or with "No test: " and why. A name is
  a test in Rust or Python that runs by itself (one marked `ignore` does not, unless tools/check.py asks for it or for its file); `file::name` when several files have one of that name;
  or a program that tools/check.py runs, by its path.
"""
import collections, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ASKS = re.compile(r'\["--test", "(\w+)"\], asked=\["--ignored"\]|asked=\["--ignored", "(\w+)"\]')
RUST = re.compile(r"#\[test\]((?:\s*(?:#\[.*\]|//.*))*)\s*(?:pub )?fn (\w+)")


def there(root):
    """Each test's name, with the files that have one, and the names of those that only run when they are asked for."""
    tests, asked = collections.defaultdict(set), set()
    check = root / "tools/check.py"
    of_a_disc = {n for names in ASKS.findall(check.read_text(encoding="utf-8")) for n in names} if check.exists() else set()
    for file in sorted((root / "converter/crates").rglob("*.rs")):
        if "target" in file.parts: continue
        for marks, name in RUST.findall(file.read_text(encoding="utf-8")):
            if "#[ignore" in marks and not {file.stem, name} & of_a_disc: asked.add(name)
            else: tests[name].add(file)
    for file in sorted((root / "tools").glob("test_*.py")):
        for name in re.findall(r"^\s*def (test_\w+)", file.read_text(encoding="utf-8"), re.M): tests[name].add(file)
    return tests, asked


def rows(text):
    """(line, what was wrong, state) of each fault."""
    for number, line in enumerate(text.splitlines(), 1):
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line)[1:-1]]
        if len(cells) == 5 and cells[0] != "What was wrong" and not cells[0].startswith("---"): yield number, cells[0], cells[4]


def wrong_name(name, tests, asked, run):
    """What is wrong with the name of a test, or None."""
    if "/" in name: return None if name in run else f"tools/check.py does not run {name}"
    place, _, own = name.rpartition("::")
    if own in asked and own not in tests: return f"{own} is marked `ignore`, so nothing runs it"
    files = [f for f in tests.get(own, ()) if not place or place == f.stem or place in f.parts]
    if not files: return f"there is no test {name}"
    if len(files) > 1: return f"{len(files)} files have a test {name}: say which, as `file::{own}`"
    return None


def check(text, tests, asked, run):
    """(what is wrong, how many corrected faults have a test, how many say why not, how many are open)"""
    bad, counts = [], collections.Counter()
    for number, what, state in rows(text):
        found = re.search(r"\b(No test|Test): (.*)$", state)
        if state.startswith("open"): counts["open"] += 1; continue
        if not found: bad.append(f"line {number}: no test is named, nor why there is none: {what[:80]}"); continue
        counts[found[1]] += 1
        if found[1] == "No test":
            if len(found[2]) < 10: bad.append(f"line {number}: it does not say why there is no test")
            continue
        names = re.findall(r"`([^`]+)`", found[2])
        if not names: bad.append(f"line {number}: no name in backquotes after \"Test:\"")
        bad += [f"line {number}: {w}" for n in names if (w := wrong_name(n, tests, asked, run))]
    if not counts and not bad: bad.append("no row was understood")
    return bad, counts["Test"], counts["No test"], counts["open"]


def main():
    bad, tested, untested, still = check((ROOT / "docs/bugs.md").read_text(encoding="utf-8"), *there(ROOT), (ROOT / "tools/check.py").read_text(encoding="utf-8"))
    for b in bad: print(f"WRONG docs/bugs.md, {b}")
    print(f"{tested} corrected faults with a test, {untested} without one and why, {still} open")
    return not bad


if __name__ == "__main__": sys.exit(0 if main() else 1)
