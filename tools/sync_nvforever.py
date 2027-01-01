#!/usr/bin/env python3
"""Moves third_party/NVForever to its newest version, or to the commit named, if all still works with that.

  sync_nvforever.py [commit] [--accept]

Fetches it, builds, runs all tests and converts the sample (tools/sample.py). If something fails, the old commit is put
back and the reason printed. If results differ from before, that is said and the old commit is put back too, unless
--accept takes them: then they are what the sample compares with from now on. Otherwise the new commit stays in the
submodule, to be committed. A commit that is not here yet must be written in full: GitHub gives no other by name.
"""
import argparse, os, subprocess, sys

import sample

ROOT = sample.ROOT
SUB = ROOT / "third_party/NVForever"
LOCK = ROOT / "Cargo.lock"  # names what NVForever needs from others, so cargo may change it


class Failed(Exception):
    """Says why the new version is not taken over."""


def git(*args):
    r = subprocess.run(["git", "-C", str(SUB), *args], capture_output=True, check=False, text=True, encoding="utf-8", errors="replace")
    if r.returncode:
        raise Failed(f"git {' '.join(args)}\n{r.stderr.strip()}")
    return r.stdout.strip()


def here(commit):
    """The full name of a commit that need not be fetched."""
    try:
        return commit and git("rev-parse", "--verify", "-q", commit + "^{commit}")
    except Failed:
        return None


def fetch(commit):
    print("fetching ...", flush=True)
    git("fetch", "-q", "--depth", "1", "origin", commit)
    return git("rev-parse", "FETCH_HEAD")


def brief(text, most=30):
    """The errors of cargo without what it says in between."""
    lines = [l for l in text.splitlines() if l.strip()]
    start = next((i for i, l in enumerate(lines) if l.startswith("error") or "panicked at" in l or "FAILED" in l), max(0, len(lines) - most))
    more = len(lines) - start - most
    return "\n".join(lines[start:start + most] + ([f"... and {more} more lines"] if more > 0 else []))


def cargo(what, *args):
    print(f"{what} ...", flush=True)
    r = subprocess.run(["cargo", *args, "--release", f"-j{sample.THREADS}", "--workspace"], cwd=ROOT, check=False, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                       errors="replace", env={**os.environ, "RAYON_NUM_THREADS": sample.THREADS, "RUST_TEST_THREADS": sample.THREADS, "CARGO_TERM_COLOR": "never"})
    if r.returncode:
        raise Failed(f"{what} failed\n{brief(r.stdout)}")
    return r.stdout


def try_it(accept):
    """Raises Failed with the reason; gives what changed."""
    cargo("building", "build", "-q")
    tests = cargo("testing", "test")
    passed = sum(int(l.split("ok. ")[1].split()[0]) for l in tests.splitlines() if l.startswith("test result: ok."))
    said = [f"{passed} tests passed"]
    game = sample.find_game()
    old = sample.known().get("results")
    if not game or not old:
        return said + ["the sample was not compared: " + ("no results of before (tools/sample.py writes them)" if game else "no game was named")]
    print("converting the sample ...", flush=True)
    results, seconds = sample.convert(game)
    different = list(sample.differences(old, results))
    if not different:
        return said + [f"all {len(results)} results of the sample are as before"]
    if not accept:
        raise Failed("results of the sample differ (--accept takes them; build/sample has both):\n" + "\n".join(different))
    sample.write(game, results, seconds)
    return said + ["taken over although they differ:", *different]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("commit", nargs="?")
    p.add_argument("--accept", action="store_true")
    a = p.parse_args()
    # In a folder without a repository of its own, git would speak of ours.
    if not (SUB / ".git").exists():
        sys.exit(f"{SUB} is not there: git submodule update --init")
    if SUB.resolve() != ROOT.resolve() / "third_party/NVForever":
        sys.exit(f"{SUB} belongs to another copy, {SUB.resolve()}; run it there")
    try:
        if git("status", "--porcelain"):
            sys.exit(f"{SUB} has changes of its own; nothing was done")
        old = git("rev-parse", "HEAD")
        new = here(a.commit) or fetch(a.commit or "HEAD")
        if new == old:
            print(f"already at {old[:9]}, nothing to do")
            return 0
        print(f"{old[:9]} -> {new[:9]} of {git('show', '-s', '--format=%cs', new)}")
        lock = LOCK.read_bytes()
    except Failed as e:
        sys.exit(str(e))
    done = False
    try:
        git("checkout", "-q", "--detach", new)
        changes = git("diff", "--shortstat", old, new)
        said = try_it(a.accept)
        done = True
    except (Failed, KeyboardInterrupt, SystemExit) as e:
        reason = str(e) or "stopped"
    finally:
        if not done:
            git("checkout", "-q", "--detach", old)
            LOCK.write_bytes(lock)
    if not done:
        print(f"\nNot taken over, {old[:9]} is back. The reason:\n{reason}")
        return 1
    print(f"\nTaken over: {new}\n{changes}")
    print("\n".join(said))
    print("To keep it: git add third_party/NVForever Cargo.lock && git commit")
    return 0


if __name__ == "__main__":
    sys.exit(main())
