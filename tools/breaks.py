#!/usr/bin/env python3
"""Breaks the code on purpose, one place at a time, and says whether a command notices: a test that has never failed has shown nothing.

  breaks.py <list.json> [only=<part of a name>] [<command ...>]

The list: [["name", "file", "old text", "new text"] or ["name", "file", "old text", "new text", "a command of its own"], ...]. The old text must stand in the file exactly
once. The command runs in the project's folder and must end well before anything is broken. The file is put back after each, also when this is stopped with Ctrl-C;
nothing else may work in this copy meanwhile. Ends well when every break was noticed.
"""
import json, pathlib, re, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[1]
TOLD = re.compile(r"BROKEN LAW|panicked at |AddressSanitizer: |runtime error: |^test .*FAILED|\berror\b|FAILED", re.M)
UNBUILT = re.compile(r": (?:fatal )?error(?: [A-Z]+\d+)?: |FAILED: cargo|could not compile")
ASKED = re.compile(r"only=(?:clippy|clang-tidy)")  # they speak with the compiler's words, and are the ones that were asked


def run(command):
    began = time.time()
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, errors="replace", shell=True, check=False)
    text = done.stdout + done.stderr
    said = next((l.strip() for l in text.splitlines() if TOLD.search(l)), "") if done.returncode else ""
    if done.returncode and UNBUILT.search(text) and not ASKED.search(command): said = "DOES NOT BUILD: " + said  # the compiler noticed, not a test
    return done.returncode != 0, said[:220], time.time() - began


def main(words):
    if not words: sys.exit(__doc__)
    places = [(*b, None)[:5] for b in json.loads(pathlib.Path(words[0]).read_text(encoding="utf-8"))]
    only = words[1][5:] if words[1:2] and words[1].startswith("only=") else ""
    usual = " ".join(words[2 if only else 1:])
    places = [p for p in places if only in p[0]]
    if not places: sys.exit("no break has that in its name, or the list is empty")
    if not usual and not all(p[4] for p in places): sys.exit("a break without a command of its own, and none for all")
    for command in dict.fromkeys(p[4] or usual for p in places):
        print(f"first with nothing broken: {command}", flush=True)
        fails, said, _ = run(command)
        if fails: sys.exit(f"it fails already, with nothing broken: {command}\n{said}")
    missed = 0
    for name, file, old, new, own in places:
        path = ROOT / file
        whole = path.read_bytes()
        if whole.count(old.encode()) != 1:
            print(f"??           {name}: its old text stands there {whole.count(old.encode())} times", flush=True)
            missed += 1
            continue
        try:
            path.write_bytes(whole.replace(old.encode(), new.encode()))
            noticed, said, seconds = run(own or usual)
        finally:
            path.write_bytes(whole)
        noticed = noticed and not said.startswith("DOES NOT BUILD")
        missed += not noticed
        print(f"{'noticed    ' if noticed else 'NOT NOTICED'}  {name}, {seconds:.0f} s | {said}", flush=True)
    print(f"{len(places)} breaks, {missed} not noticed")
    return missed == 0


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
