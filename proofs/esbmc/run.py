#!/usr/bin/env python3
"""Asks ESBMC whether what the engine takes from a file that it has accepted ever lies outside: for every file up to a size, with the console's 32 bits.

  python proofs/esbmc/run.py [part of a question's name]

A fuzzer on the PC cannot see what only 32 bits break, and seldom meets two damages that fit each other. A question is a small program in this folder: any bytes of any size, the
engine's own check, then laws about what follows. Each is asked a second time with a law at its end that is wrong: if that one is not found, no file was accepted and the first answer says nothing.
Loops are followed to their end, or it says so. Not asked: letters (no answer in five minutes: 224 of them in every size), rooms, bodies and the story, whose checks nobody has tried yet. Logs go to build/esbmc. ESBMC is taken from build/tools of this copy or the main one, or fetched from its release.
"""
import concurrent.futures, hashlib, io, os, pathlib, re, subprocess, sys, time, urllib.request, zipfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "build/esbmc"
VERSION = "9.0.3"
SYSTEM = "windows" if os.name == "nt" else "linux"
SHA256 = {"windows": "259aa5fdf73308c2cfc4ae3dd4fbeefd7df02338f322dee33e0c2160ad9591df", "linux": "66b45210e63d6c6543895e19d21d74dd0b158f4b70a305e015f668daed81dd41"}
URL = f"https://github.com/esbmc/esbmc/releases/download/v{VERSION}/esbmc-{SYSTEM}.zip"
FOLDER = f"build/tools/esbmc-{VERSION}-{SYSTEM}"
SECONDS = 300
# How often the loops go round, for each question; one round more than the sizes there allow.
ROUNDS = {
    "land": "land_check:0:6,land_check:1:6,land_check:2:6",
    "packed": "",
    "speech": "speech_check:0:7",
    "acts": "acts_check:0:4,acts_check:1:674,acts_check:2:4,acts_check:3:32",
    "sounds": "sounds_check:0:7,sounds_check:1:16",
    "ways": "ways_check:0:11,ways_check:1:5,ways_check:2:5,ways_check:3:4,ways_check:4:42",
    "under": "under_check:0:5",
    "aim": "29:42,2:18",
}

SOLVER = {"sounds": "z3", "ways": "z3"}  # the others go to Bitwuzla, which has no answer to these in five minutes


def tool():
    name = "esbmc.exe" if os.name == "nt" else "esbmc"
    if found := next((p for r in (ROOT, *ROOT.parents) for p in (r / FOLDER).rglob(name)), None): return found
    with urllib.request.urlopen(URL, timeout=60) as r: data = r.read()
    if hashlib.sha256(data).hexdigest() != SHA256[SYSTEM]: sys.exit(f"{URL} is not the file of release {VERSION}")
    zipfile.ZipFile(io.BytesIO(data)).extractall(ROOT / FOLDER)
    found = next((ROOT / FOLDER).rglob(name))
    found.chmod(0o755)
    return found


def ask(program, name, reached):
    """The answer: None when all laws hold, else the first that does not, or what went wrong."""
    unwind_flag = "--unwindset" if ROUNDS[name].split(",")[0].count(":") == 1 else "--unwindsetname"
    words = [program, HERE / f"{name}.cpp", "--std", "c++20", "--32", "--force-malloc-success", "--unwind", "5", *([unwind_flag, ROUNDS[name]] if ROUNDS[name] else []),
             *([f"--{SOLVER[name]}"] if name in SOLVER else []), *(f"-I{ROOT / 'runtime' / d}" for d in ("", "core", "story", "play")), f"-I{HERE / 'headers'}", *(["-DREACHED"] if reached else [])]
    # Microsoft's headers use C's word for bool, and need help with <math.h>.
    words += [f"-I{HERE / 'headers/windows'}", "-D_Bool=bool"] if os.name == "nt" else ["-I/usr/include/x86_64-linux-gnu"]
    log = OUT / f"{name}{'-reached' if reached else ''}.log"
    try: done = subprocess.run(words, cwd=ROOT, capture_output=True, text=True, errors="replace", timeout=SECONDS, check=False)
    except subprocess.TimeoutExpired: return f"no answer in {SECONDS} s"
    log.write_text(done.stdout + done.stderr, encoding="utf-8")
    text = done.stdout + done.stderr
    if "VERIFICATION SUCCESSFUL" in text: return None
    wrong = re.search(r"^  FAILED +\[(\S+?)\] +line +(\d+) +(.*)", text, re.M)
    return f"{wrong[3].strip()}, {wrong[1].split('.')[0]} line {wrong[2]}" if wrong else (re.findall(r".*rror.*", text) or ["it did not run through"])[0][:200]


def main(only=""):
    program = tool()
    OUT.mkdir(parents=True, exist_ok=True)
    names = [n for n in ROUNDS if only in n]
    if not names: sys.exit(__doc__)

    def one(name):
        began = time.time()
        wrong = ask(program, name, False)
        if not wrong and not (end := ask(program, name, True) or "").startswith("reached"): wrong = f"no file was accepted, so the answer says nothing ({end or 'nothing was wrong'})"
        return wrong, f"{'NO: ' + wrong if wrong else 'holds':8} {name}, {time.time() - began:.0f} s"
    with concurrent.futures.ThreadPoolExecutor(2) as pool: ends = list(pool.map(one, names))
    for _, line in ends: print(line)
    print(f"{len(names)} questions, {sum(bool(w) for w, _ in ends)} not as they should be")
    return not any(w for w, _ in ends)


if __name__ == "__main__": sys.exit(0 if main(*sys.argv[1:]) else 1)
