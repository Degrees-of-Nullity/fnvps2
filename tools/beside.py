"""NVForever's own walkthroughs of the opening, played by NVForever and by our engine, side by side.

  beside.py [threads=4] [game=<folder>]

Compared are what a step asks for, the player's fame, and at the end all quests of the scope down to the last variable. The folder of the game:
as `sample.py` knows it, or FNVPS2_GAME. Ends with 1 if anything differs, with 2 if a program or the game is missing. NVForever's part needs
its program: `cargo build --release -p fnvtool` in third_party/NVForever, with CARGO_TARGET_DIR=build/target-nvf (or NVF_TOOL names it)."""
import concurrent.futures, os, pathlib, shutil, subprocess, sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sample

ROOT = pathlib.Path(__file__).resolve().parent.parent
NVF = ROOT / "third_party/NVForever"
STEPS = NVF / "crates/fnv-game/walkthrough"
OUT = ROOT / "build/beside"
OURS = ["intro", "ghost-town-gunfight", "run-goodsprings-run", "run-goodsprings-run-ringo-dead", "fail-run-goodsprings-run"]
EXE = ".exe" if os.name == "nt" else ""


def program(name, *places):
    for p in places:
        if p and pathlib.Path(p).is_file():
            return str(p)
    return shutil.which(name)


def one(steps, fnvtool, storytool, game):
    trace = OUT / f"{steps.name.split('.')[0]}.trace.json"
    with open(trace, "wb") as f:
        made = subprocess.run([fnvtool, "script", "run", "--schema", str(NVF / "schemas/fnv"), "--actions", str(steps), str(game / "Data"), "FalloutNV.esm"],
                              stdout=f, stderr=subprocess.PIPE, timeout=300, check=False)
    if made.returncode:
        return steps, 1, "NVForever: " + made.stderr.decode(errors="replace")[-300:]
    got = subprocess.run([storytool, "compare", str(game), str(steps), str(trace)], capture_output=True, timeout=300, check=False)
    return steps, got.returncode, (got.stdout + got.stderr).decode(errors="replace")


def main(words):
    options = dict(w.split("=", 1) for w in words if "=" in w)
    game = sample.find_game(options.get("game"))
    target = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "build/target"))
    fnvtool = program("fnvtool", os.environ.get("NVF_TOOL"), ROOT / f"build/target-nvf/release/fnvtool{EXE}")
    storytool = program("storytool", target / f"release/storytool{EXE}")
    for there, what in ((game, "the game (game=, FNVPS2_GAME)"), (fnvtool, "fnvtool (NVF_TOOL)"), (storytool, "storytool")):
        if not there:
            print(f"missing: {what}")
            return 2
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run([sys.executable, str(ROOT / "tools/lesson_steps.py"), str(STEPS / "intro.actions.json"), str(OUT)], check=True, stdout=subprocess.DEVNULL)
    lists = [STEPS / f"{n}.actions.json" for n in OURS] + [OUT / "made.actions.json", OUT / "alone.actions.json"]
    wrong = 0
    with concurrent.futures.ThreadPoolExecutor(int(options.get("threads", 4))) as pool:
        for steps, code, log in pool.map(lambda s: one(s, fnvtool, storytool, pathlib.Path(game)), lists):
            name = steps.name.split(".")[0]
            (OUT / f"{name}.txt").write_text(log, encoding="utf-8")
            wrong += code != 0
            told = [l for l in log.splitlines() if l.startswith(("step", "end ", "fame", "at the end")) or " observations " in l or (code and l.startswith("NVF"))]
            print(f"{'same' if code == 0 else 'DIFFERS'}: {name}\n  " + "\n  ".join(l[:200] for l in told[:12]))
    print(f"{len(lists) - wrong} of {len(lists)} walkthroughs the same; logs: build/beside")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
