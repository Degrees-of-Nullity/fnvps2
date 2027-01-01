#!/usr/bin/env python3
"""Converts a fixed sample from the player's own copy of the game, to see whether a change of ours or of NVForever changes a result.

  sample.py [--game <folder>]    the first time: writes the SHA-256 of every result to build/sample.json; later: compares
                                 with it and lists what differs (exit code 1)
  sample.py --new                takes the results of now as the ones to compare with

The folder is remembered in build/sample.json; the variable FNVPS2_GAME names it too. Without the game there is nothing
to compare, which is no fault. The results stay in build/sample/now, those of the run before in build/sample/before.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KNOWN = ROOT / "build/sample.json"
OUT, BEFORE = ROOT / "build/sample/now", ROOT / "build/sample/before"
THREADS = os.environ.get("FNVPS2_THREADS", "4")
CELLS = ["00103DF9", "00106185", "001057F1", "00108F39", "00153159"]
PEOPLE = ["DocMitchell", "GSSunnySmiles", "GSEasyPete", "NVCrGecko"]


def commands():
    """Name, program and arguments. What a program prints is a result too: it tells what was found and left out."""
    for c in CELLS:
        yield c, "fnvroom", ["--cell", c, "--out", OUT / f"{c}.room"]
    yield "rooms", "fnvroom", []
    yield "outdoors", "outdoors", ["--out", OUT, "trial", "-71496", "2856", "0", "12000", "outdoors.room"]
    yield "costs", "outdoors", ["--out", OUT / "costs", "--area", "-19,-1,-16,2", "cells"]
    yield "people", "fnvactor", ["--out", OUT / "people", *(a for p in PEOPLE for a in ("--actor", p))]
    yield "survey", "survey", ["--out", OUT / "survey"]
    yield "rules", "survey", ["--out", OUT / "survey", "--rules", "VCG,VMS16,@GS"]


def target():
    return Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))


def build():
    """The error text, or nothing."""
    r = subprocess.run(["cargo", "build", "--release", "-q", f"-j{THREADS}", "-p", "convert", "-p", "outdoors", "-p", "actor", "-p", "survey"], cwd=ROOT, capture_output=True, check=False, text=True, encoding="utf-8", errors="replace")
    return r.stderr if r.returncode else ""


def convert(game):
    """SHA-256 and size of every result, and the seconds that each command took."""
    if OUT.exists():
        shutil.rmtree(BEFORE, ignore_errors=True)
        OUT.rename(BEFORE)
    OUT.mkdir(parents=True)
    seconds = {}
    for name, program, args in commands():
        start = time.time()
        r = subprocess.run([target() / "release" / program, "--game", game, *args], cwd=ROOT, capture_output=True, check=False, env={**os.environ, "RAYON_NUM_THREADS": THREADS})
        seconds[name] = round(time.time() - start, 1)
        if r.returncode:
            sys.exit(f"{program} {' '.join(map(str, args))}\n{r.stderr.decode(errors='replace')}")
        said = r.stdout.decode(errors="replace").replace("\r", "").replace(str(OUT), ".")
        (OUT / f"{name}.txt").write_text(re.sub(r", [\d.]+ s$", "", said, flags=re.M), encoding="utf-8")
    files = sorted(f for f in OUT.rglob("*") if f.is_file())
    return {f.relative_to(OUT).as_posix(): [hashlib.sha256(f.read_bytes()).hexdigest(), f.stat().st_size] for f in files}, seconds


def differences(old, new):
    for name in sorted(old.keys() | new.keys()):
        if name not in new:
            yield f"{name}: gone"
        elif name not in old:
            yield f"{name}: new"
        elif old[name] != new[name]:
            yield f"{name}: differs, {old[name][1]} bytes before, {new[name][1]} now"


def known():
    return json.loads(KNOWN.read_text(encoding="utf-8")) if KNOWN.exists() else {}


def write(game, results, seconds):
    KNOWN.write_text(json.dumps({"game": str(game), "seconds": seconds, "results": results}, indent=1), encoding="utf-8")


def find_game(given=None):
    game = given or os.environ.get("FNVPS2_GAME") or known().get("game")
    if game and not (Path(game) / "Data/FalloutNV.esm").is_file():
        sys.exit(f"{game} is not a folder of the game")
    return game


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--game")
    p.add_argument("--new", action="store_true")
    a = p.parse_args()
    game = find_game(a.game)
    if not game:
        print("no game was named (--game or FNVPS2_GAME), so there is nothing to compare")
        return 0
    if fault := build():
        sys.exit(fault)
    results, seconds = convert(game)
    print(f"{len(results)} results in {sum(seconds.values()):.0f} s: " + ", ".join(f"{n} {s}" for n, s in seconds.items()))
    old = known()
    if a.new or not old:
        write(game, results, seconds)
        print(f"written to {KNOWN.relative_to(ROOT)}, to be compared with from now on")
        return 0
    different = list(differences(old["results"], results))
    print("\n".join(different) or f"all as before (then {sum(old['seconds'].values()):.0f} s)")
    return bool(different)


if __name__ == "__main__":
    sys.exit(main())
