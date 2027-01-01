#!/usr/bin/env python3
"""Changes the packer of the disc (crates `iso` and `pack`) in hundreds of small ways, one at a time, and looks whether its tests notice: cargo-mutants.

  mutants.py [threads=4]     takes minutes; the answer is kept in tools/mutants.txt, which belongs into the commit
  mutants.py seen            only whether that answer is about the sources as they are: a step of `check.py full`

It works on a copy of the two crates in build/mutants, never on the sources. cargo-mutants is taken from build/tools/cargo of this copy or the main one, or compiled into it, always the version below.
Of the changes that nobody notices each has a line in tools/mutants.txt that says why; one more than those fails.
"""
import hashlib, os, pathlib, re, shutil, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[1]
KEPT = ROOT / "tools/mutants.txt"
WORK = ROOT / "build/mutants/work"
VERSION = "27.1.0"
CRATES = "iso", "pack"
LEFT = "crates/pack/src/main.rs", "crates/pack/src/cache.rs"  # they only write a table for docs/packing.md; nothing on a disc comes from them
WORKSPACE = '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n[workspace.package]\nversion = "0.0.1"\nedition = "2021"\nlicense = "GPL-3.0-or-later"\npublish = false\n'


def sources():
    """The files of the two crates, and one number for all of them. Not the examples, small tools that make no disc for anybody, nor what is written about them."""
    files = sorted(p for c in CRATES for p in (ROOT / "converter/crates" / c).rglob("*") if p.is_file() and p.suffix != ".md" and "examples" not in p.relative_to(ROOT).parts)
    sum_ = hashlib.sha256()
    for p in files: sum_.update(p.relative_to(ROOT).as_posix().encode() + b"\0" + p.read_bytes().replace(b"\r\n", b"\n") + b"\0")
    return files, sum_.hexdigest()[:16]


def tool():
    name = "cargo-mutants" + (".exe" if os.name == "nt" else "")
    right = lambda p: p.exists() and VERSION in subprocess.run([p, "mutants", "--version"], capture_output=True, text=True, check=False).stdout
    if found := next((p for r in (ROOT, *ROOT.parents) if right(p := r / "build/tools/cargo/bin" / name)), None): return found
    subprocess.run(["cargo", "install", "--quiet", "--locked", "--root", ROOT / "build/tools/cargo", "cargo-mutants", "--version", VERSION], check=True)
    return ROOT / "build/tools/cargo/bin" / name


def plain(line):
    """A change without its place, which moves with every line above it."""
    return re.sub(r":\d+:\d+: ", ": ", line.strip().replace("\\", "/"))


def judge(missed, kept):
    """What is wrong: changes that nobody noticed and that no line excuses."""
    return [m for m in missed if plain(m) not in kept]


def read(path):
    """(number of the sources, {change: why nobody has to notice it})"""
    lines = path.read_text(encoding="utf-8").splitlines() if path.exists() else []
    number = next((l.split()[1] for l in lines if l.startswith("sources ")), "")
    return number, dict(l.split("  because ", 1) for l in lines if "  because " in l)


def main(words):
    threads = next((int(w[8:]) for w in words if w.startswith("threads=")), 2)
    files, number = sources()
    before, kept = read(KEPT)
    if "seen" in words:
        print(f"ok: these sources were looked at ({number})" if before == number else "FAILED: the crates iso and pack are not as they were looked at: python tools/mutants.py, and its tools/mutants.txt into the commit")
        return before == number
    program, began = tool(), time.time()
    shutil.rmtree(WORK, ignore_errors=True)
    for p in files:
        to = WORK / p.relative_to(ROOT / "converter")
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, to)
    (WORK / "Cargo.toml").write_text(WORKSPACE)
    shutil.copyfile(ROOT / "Cargo.lock", WORK / "Cargo.lock")
    # With a folder for all that is built, those that run beside each other would test each other's programs.
    env = {k: v for k, v in os.environ.items() if k != "CARGO_TARGET_DIR"}
    done = subprocess.run([program, "mutants", f"-j{threads}", "--colors", "never", "-o", WORK.parent, *(w for f in LEFT for w in ("--exclude", f))], cwd=WORK, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", check=False)
    out = {n: (WORK.parent / "mutants.out" / f"{n}.txt").read_text(encoding="utf-8").splitlines() if (WORK.parent / "mutants.out" / f"{n}.txt").exists() else [] for n in ("caught", "missed", "timeout", "unviable")}
    # 0: all noticed, 2: some not, 3: some ran for ever. Anything else: it could not work.
    if done.returncode not in (0, 2, 3) or not out["caught"]:
        print(f"FAILED: cargo-mutants ended with {done.returncode}: {(done.stderr or done.stdout).strip()[-400:]}")
        return False
    wrong = judge(out["missed"], kept)
    for w in wrong: print(f"NOT NOTICED {w}")
    print(f"{'FAILED' if wrong else 'ok'}: {sum(map(len, out.values()))} changes, {len(out['caught'])} noticed, {len(out['timeout'])} ran for ever, {len(out['unviable'])} do not compile, "
          f"{len(out['missed'])} not noticed, {len(wrong)} of them without a reason; {time.time() - began:.0f} s")
    if not wrong:
        text = KEPT.read_text(encoding="utf-8").splitlines() if KEPT.exists() else ["# tools/mutants.py: the sources of the packer that were looked at, and why some changes need not be noticed."]
        text = [l for l in text if not l.startswith("sources ")]
        KEPT.write_text("\n".join([text[0], f"sources {number}", *text[1:]]) + "\n", encoding="utf-8", newline="\n")
    return not wrong


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
