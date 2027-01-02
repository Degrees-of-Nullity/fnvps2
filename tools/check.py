#!/usr/bin/env python3
"""Checks everything, and says in one table what held, what failed and what did not run: docs/quality.md.

  check.py commit                          what takes seconds: the hook asks it at each commit, and GitHub at each push
  check.py quick                           before a commit: what the changes since the last commit can have touched
  check.py full                            before a join
  check.py disc <image.iso> <folder>       before a disc is handed over; the folder has its files/ and playcheck.exe
  check.py unrun                           which functions of the engine no test ever runs; keeps in tools/reached.txt how many conditions the tests show
  check.py guard                           once, and after a new branch of those: from then on a join into `dev/...` or `release/...` is refused in every copy unless `full` held for exactly those sources, and any commit if `commit` finds something

  more: threads=10 (4 without it), fuzz=60 (seconds for each target), only=<part of a step's name, or several with | between them>

A step whose program is missing has failed; one that has nothing to work on did not run, says why, and counts as failed too. Logs: build/check. Ends well only when every step held.
"""
import concurrent.futures, json, os, pathlib, re, shutil, struct, subprocess, sys, tempfile, threading, time

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "fuzz"))
import run as fuzz
from found import found

OUT = ROOT / "build/check"
HOST = "x86_64-pc-windows-msvc"
EXE = ".exe" if os.name == "nt" else ""
ENGINE_TESTS = ["corecheck", "storycheck", "playcheck", "outdoors", "actor", "shapesfile"]  # they run the engine's C++
BASH = found("MSYS2", "msys64") / "usr/bin/bash.exe"


class NotRun(Exception):
    """What a step works on is not there. A program that is not there is a step that failed."""


class Missing(Exception):
    pass


# Linux has only what somebody put there; the PC that hands a disc over has all of it.
ABSENT = Missing if os.name == "nt" else NotRun


def need(there, what, error=ABSENT):
    if not there: raise error(what)
    return there


class Step:
    """`work(log)` returns None or what is wrong; `threads`: how many it keeps busy; `after`: names of steps that must be over."""
    def __init__(self, name, threads, work, after=()):
        self.name, self.threads, self.work, self.after = name, threads, work, after
        self.said, self.detail, self.seconds = None, "", 0.0

    def go(self):
        began = time.time()
        path = OUT / (re.sub(r"\W+", "-", self.name) + ".log")
        with open(path, "w", encoding="utf-8", errors="replace") as log:
            try:
                wrong = self.work(log)
                self.said, self.detail = ("FAILED", wrong) if wrong else ("ok", self.detail)
            except NotRun as e: self.said, self.detail = "NOT RUN", f"because {e}"
            except Missing as e: self.said, self.detail = "FAILED", str(e)
            except (Exception, SystemExit) as e: self.said, self.detail = "FAILED", f"{type(e).__name__}: {e}"
        self.seconds = time.time() - began
        if self.said == "FAILED": self.detail += f"  ({path.relative_to(ROOT)})"
        print(f"{self.said:8} {self.name}, {self.seconds:.0f} s", flush=True)


def command(log, words, env=None, wrong=None):
    """Runs a program. None, or what it said when it did not end well (or said `wrong`)."""
    words = [str(w) for w in words]
    if not shutil.which(words[0]) and not pathlib.Path(words[0]).exists(): raise Missing(f"{words[0]} is not there")
    log.write(f"$ {' '.join(words)}\n")
    log.flush()
    done = subprocess.run(words, cwd=ROOT, env=env, check=False, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    log.write(done.stdout)
    lines = done.stdout.splitlines()
    said = [l.strip() for l in lines if re.search(wrong, l)] if wrong else []
    if not done.returncode and not said: return None
    telling = said or [l.strip() for l in lines if re.search(r"^test .*FAILED|panicked at|BROKEN LAW|Sanitizer: |runtime error: |^error|WRONG|FAILED|NO: ", l)]
    return (telling or [l for l in lines if l.strip()] or [f"ended with {done.returncode}"])[0 if telling else -1][:200]


def cargo_folder(): return pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "build/target"))


def git(*words, root=ROOT, env=None, **more):
    link = root / ".git"
    # A copy that git for Windows made names its folder as Windows does; WSL has the same disk under /mnt.
    if os.name != "nt" and link.is_file() and (m := re.match(r"gitdir: (\w):/(.*)", link.read_text())):
        env = dict(env or os.environ, GIT_DIR=f"/mnt/{m[1].lower()}/{m[2]}", GIT_WORK_TREE=str(root), GIT_OPTIONAL_LOCKS="0")
    return subprocess.run(["git", *words], cwd=root, env=env, capture_output=True, text=True, encoding="utf-8", check=True, **more).stdout.strip()


SUBMODULE = "third_party/NVForever"


def sources(root=ROOT):
    """What a commit of all files as they lie here would hold, as git names it (a tree); also of those that nobody has added yet. The real index is only read."""
    with tempfile.TemporaryDirectory() as folder:
        index = pathlib.Path(folder) / "index"
        shutil.copyfile(git("rev-parse", "--path-format=absolute", "--git-path", "index", root=root), index)
        env = dict(os.environ, GIT_INDEX_FILE=str(index))
        git("add", "-A", "--", ".", f":(exclude){SUBMODULE}", root=root, env=env)  # that one is a link in some copies, which git cannot look into
        return git("write-tree", root=root, env=env)


def held(before, root=ROOT):
    """Writes down for tools/hooks that everything held for these sources, or says why not."""
    if sources(root) != before: return "files were changed while the steps ran, so this is no leave to join"
    common = pathlib.Path(git("rev-parse", "--path-format=absolute", "--git-common-dir", root=root))
    asked, head = git("rev-parse", f"{before}:{SUBMODULE}", root=root), common / "modules" / SUBMODULE / "HEAD"
    if not head.exists() or head.read_text().strip() != asked: return f"{SUBMODULE} is not at {asked[:9]}, which the sources ask for, so this is no leave to join"
    (common / "checked").mkdir(exist_ok=True)
    (common / "checked" / before).write_text(f"{time.strftime('%Y-%m-%d %H:%M')} {root}\n", encoding="utf-8")
    return f"these sources may be joined: {before[:9]}"


def guard(root=ROOT):
    git("config", "core.hooksPath", "tools/hooks", root=root)
    branches = git("for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads/dev", "refs/heads/release", root=root).split()
    for branch in branches: git("config", f"branch.{branch}.mergeOptions", "--no-ff", root=root)  # git asks no hook when a branch is only moved forward
    print(f"a join into {', '.join(branches) or 'dev/... or release/...'} now needs `check.py full`, and every commit asks `check.py commit`; off again: git config --unset core.hooksPath")
    return True


def changed():
    """The crates that the changes since the last commit can have touched."""
    files = changed_files()
    known = json.loads(subprocess.run(["cargo", "metadata", "--format-version=1", "--no-deps"], cwd=ROOT, capture_output=True, text=True, check=True).stdout)["packages"]
    touched = set()
    for f in files:
        if m := re.match(r"converter/crates/([^/]+)/", f): touched.add(m[1])
        elif re.match(r"runtime/(core|story|play)/", f): touched.update(ENGINE_TESTS)
        elif f.startswith("Cargo") or f.startswith("assets/"): touched.update(p["name"] for p in known)
    needs = {p["name"]: {d["name"] for d in p["dependencies"]} for p in known}
    while more := {n for n, d in needs.items() if d & touched} - touched: touched |= more
    return sorted(touched & set(needs))


def compiled_twice(log):
    """A crate tested by itself must get its dependencies with the same features as in `--workspace`, or NVForever is compiled once more, for minutes. None, or who does not.
    Our own `gamedata` may be there twice: the land and the rooms have it without the story, and that is looked at in a step of its own."""
    def tree(*which):
        said = subprocess.run(["cargo", "tree", *which, "-e", "normal,build,dev", "--prefix", "none", "-f", "{p} [{f}]"], cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout
        return {l.removesuffix(" (*)") for l in said.splitlines()}
    ours = sorted(p.name for p in (ROOT / "converter/crates").iterdir() if (p / "Cargo.toml").exists())
    with concurrent.futures.ThreadPoolExecutor(3) as pool: every, *single = pool.map(lambda p: tree("-p", p) if p else tree("--workspace"), [None, *ours])
    other = {p: sorted({l.split()[0] for l in one - every} - {"gamedata"}) for p, one in zip(ours, single) if any(l.startswith("gamedata ") for l in one)}
    print(other, file=log)
    if not other: return "no crate was found"
    return "; ".join(f"{p} has {', '.join(names)} with other features" for p, names in other.items() if names) or None


def tests(log, step, packages, threads, env=None, more=(), wrong=None, asked=()):
    if not packages:
        step.detail = "nothing changed that has tests"
        return None
    which = ["--workspace"] if packages == "all" else [w for p in packages for w in ("-p", p)]
    said = command(log, ["cargo", "test", "--release", f"-j{threads}", *which, *more, "--", f"--test-threads={threads}", *asked], env, wrong)
    text = pathlib.Path(log.name).read_text(encoding="utf-8", errors="replace") if not log.flush() else ""
    count = [sum(int(n) for n in re.findall(rf"(\d+) {what}", "\n".join(re.findall(r"^test result: .*", text, re.M)))) for what in ("passed", "failed", "ignored")]
    step.detail = "{} passed, {} failed, {} left out by themselves".format(*count)
    places = sorted(set(re.findall(r"runtime[\\/](\S+?): runtime error", text)))
    if not said and not count[0] and packages in ("all", ENGINE_TESTS): said = "no test ran"
    return f"{step.detail}: {said}" + (f"; places: {', '.join(places)}" if places else "") if said else None


def sanitized(log, step, threads):
    """The Rust tests of the engine, whose C++ is compiled by clang with ASan and UBSan. Rust's own memory is watched too, as it comes from the same heap."""
    need(fuzz.tool("clang-cl"), "there is no clang-cl (fuzz/run.py says where it is looked for)")
    env = fuzz.environment()
    folder = next((f for f in env["PATH"].split(os.pathsep) if os.path.exists(os.path.join(f, "clang_rt.asan_dynamic-x86_64.lib"))), None)
    need(folder, "clang has no ASan for this PC")
    folder = folder.replace("\\", "/")
    name = HOST.replace("-", "_")
    env |= {"CARGO_TARGET_DIR": str(ROOT / "build/target-asan"), f"CXX_{name}": str(fuzz.tool("clang-cl")),
            f"CXXFLAGS_{name}": "-fsanitize=address,undefined -fno-sanitize=vptr -Oy- -Z7 -w "
                                 # Visual Studio's own library for this is there for 32 bits only.
                                 "-D_DISABLE_VECTOR_ANNOTATION -D_DISABLE_STRING_ANNOTATION -D_DISABLE_OPTIONAL_ANNOTATION",
            "CARGO_ENCODED_RUSTFLAGS": "\x1f".join([f"-Clink-arg={folder}/clang_rt.asan_dynamic-x86_64.lib", f"-Clink-arg=/wholearchive:{folder}/clang_rt.asan_dynamic_runtime_thunk-x86_64.lib"])}
    return tests(log, step, ENGINE_TESTS, threads, env, ["--target", HOST, "--no-fail-fast"], wrong="runtime error: ")  # UBSan goes on after it has found something


MAKING = threading.Lock()


def tools_python(log):
    """The Python that has the tools of tools/requirements.txt in just these versions, from this copy or the main one; the first run makes it.
    Steps that run beside each other ask at once: one makes it, and the others wait and find it."""
    with MAKING: return python_found_or_made(log)


def python_found_or_made(log):
    wanted = re.findall(r"^([\w-]+)==([\w.]+)", (ROOT / "tools/requirements.in").read_text(encoding="utf-8"), re.M)
    name, inside = ("py", "Scripts/python.exe") if os.name == "nt" else ("py-linux", "bin/python")
    has = lambda folder: (folder / inside).exists() and all(any(folder.glob(f"[Ll]ib/**/{n}-{v}.dist-info")) for n, v in wanted)
    found = next((r / "build/tools" / name for r in (ROOT, *ROOT.parents) if has(r / "build/tools" / name)), None)
    if found: return found / inside
    own, uv = ROOT / "build/tools" / name, shutil.which("uv")  # an Ubuntu has no venv of its own, but may have uv
    asks = ["install", "--quiet", "--require-hashes", "--only-binary", ":all:", "-r", "tools/requirements.txt"]
    made = [[uv, "venv", "--quiet", "--clear", own], [uv, "pip", *asks, "--python", own / inside]] if uv else [[sys.executable, "-m", "venv", own], [own / inside, "-m", "pip", *asks]]
    for words in made:
        if wrong := command(log, words): raise Missing(f"the tools for Python could not be put into build/tools: {wrong}")
    return own / inside


def python_looks(log):
    folder = tools_python(log).parent
    return command(log, [folder / "ruff", "check", "--no-cache", "--output-format", "concise", "tools", "fuzz", "proofs"]) or command(log, [folder / "ty", "check", "--output-format", "concise"])


def clippy(log, step):
    """Only what may be a fault. Off: `style` and `complexity`, how one likes to write; 24 remarks on 24-12-2026, no fault among them;
    `unnecessary_to_owned`: both its corrections do not compile; `approx_constant`: 3.14 is meant where it stands, a bit less than half a turn."""
    if subprocess.run(["cargo", "clippy", "--version"], check=False, capture_output=True).returncode: raise NotRun("this cargo has no clippy")
    # A folder of its own, so that it does not wait for the tests to be compiled.
    return command(log, ["cargo", "clippy", "--workspace", "--all-targets", f"-j{step.threads}", "--target-dir", ROOT / "build/target-clippy", "--message-format", "short",
                         "--", "-D", "warnings", "-A", "clippy::style", "-A", "clippy::complexity", "-A", "clippy::approx_constant", "-A", "clippy::unnecessary_to_owned"], wrong=r": error: |: warning: ")


def tlc(log, step):
    need(shutil.which("java"), "there is no java")
    folder = "build/tools/tla-" + re.search(r'^TLC_VERSION = "(.+?)"', (ROOT / "proofs/tla/run.py").read_text("utf-8"), re.M)[1]
    own = ROOT / folder
    if not own.exists():  # the same file from the main copy, so that nothing is fetched twice
        other = next((r / folder for r in ROOT.parents if (r / folder).exists()), None)
        if other: shutil.copytree(other, own)
    return command(log, [sys.executable, "proofs/tla/run.py"])


def console(log, threads, folder="runtime"):
    need(BASH.exists(), f"{BASH} is not there (MSYS2 names its folder)")
    drive = "/" + str(ROOT).replace("\\", "/").replace(":", "", 1)
    drive = drive[:2].lower() + drive[2:]
    return command(log, [BASH, "-c", f"export PATH=/usr/bin:$PATH && cd '{drive}' && . tools/ps2env.sh && make -j{threads} -C {folder}"], wrong=r"\bwarning: ")


def bench(log):
    """The disc that measures a real console. It is built so seldom that nobody would notice when it no longer compiles."""
    return command(log, [sys.executable, "tools/bench.py", "data"]) or console(log, 2, "runtime/bench")


def kilnlight(log):
    folder = ROOT / "build/check/kilnlight"
    folder.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(cargo_folder()))
    return (command(log, ["cargo", "build", "--release", "-j2", "-p", "kilnlight", "-p", "playcheck"], env)
            or command(log, [cargo_folder() / f"release/kilnlight{EXE}", "files", folder])
            or command(log, [cargo_folder() / f"release/playcheck{EXE}", folder])
            or command(log, [cargo_folder() / f"release/playcheck{EXE}", folder, "saves/90"])
            or command(log, [sys.executable, "tools/ends.py", "tools/kilnlight.ends", cargo_folder() / f"release/playcheck{EXE}", folder]))


# The two true pits of the opening's land (docs/bugs.md); any other is new.
PITS = ((-72459, 5375), (-76604, 15651))


def no_traps(log, step, folder):
    """9.40 for the whole disc. Everywhere that the player came to is kept for `all_drawn`."""
    said = subprocess.run([folder / "playcheck.exe", "traps", folder / "files", "all", "40000", "0", OUT / "spots.txt"], capture_output=True, text=True, encoding="utf-8", check=False)
    log.write(said.stdout + said.stderr)
    found = [tuple(int(v) for v in m) for m in re.findall(r"no way back from \[(-?\d+), (-?\d+),", said.stdout)]
    new = [at for at in found if not any(abs(at[0] - x) + abs(at[1] - y) < 200 for x, y in PITS)]
    falls = said.stdout.count("falls out of the world")
    rows = re.findall(r"^ *\d+ +\d+ +(\d+) ", said.stdout, re.M)
    step.detail = f"{sum(map(int, rows))} places in {len(rows)}, {len(found) - len(new)} known pits"
    if said.returncode or not rows: return "the search did not end"
    return "; ".join([*(f"no way back from {at}" for at in new[:5]), *([f"{falls} places from which one falls out of the world"] if falls else [])]) or None


def drawn_places(land):
    """The places of TERRAIN.DAT that have a list of what is drawn there (format/shapes.md)."""
    data = land.read_bytes()
    blocks, at = struct.unpack_from("<2I", data, 88)
    for bx, by, _, mask in (struct.unpack_from("<2hIH", data, at + 16 * i) for i in range(blocks)):
        yield from ((bx * 4 + k % 4, by * 4 + k // 4) for k in range(16) if mask >> k & 1)


def all_drawn(log, step, folder, spots, places):
    """57.11 for this disc: wherever outdoors the player can get to, the place or one beside it is drawn. Writes to `places` one spot in each that is."""
    drawn, outdoors, there = set(drawn_places(folder / "files/TERRAIN.DAT")), len(list((folder / "files").glob("ROOM*.DAT"))), {}
    for x, y, z, room in (map(float, line.split()) for line in spots.read_text(encoding="utf-8").splitlines()):
        if room == outdoors: there.setdefault((int(x // 512), int(y // 512)), (x, y, z))
    if not there: return "the player came to no place outdoors"
    beside = lambda p: any((p[0] + a, p[1] + b) in drawn for a in (-1, 0, 1) for b in (-1, 0, 1))
    bare = sorted(p for p in there if not beside(p))
    for p in bare: log.write(f"nothing is drawn at {p}, where one can stand on {there[p]}\n")
    seen = [there[p] for p in sorted(there) if p in drawn]
    places.write_text("".join(f"{x} {y} {z}\n" for x, y, z in seen), encoding="utf-8")
    step.detail = f"{len(there)} places, {len(there) - len(seen)} of them beside the last that are drawn; nobody gets to {len(drawn) - len(seen)} that are drawn"
    return f"nothing is drawn at {len(bare)} places where one can stand, as at {there[bare[0]]}" if bare else None


HOLES = 5.0  # of a hundred dots below the lowest ground


def no_holes(log, step, folder, spots, outside):
    """57.19 for this disc: from wherever outdoors the player can get to, on top of rocks too, something is seen below the lowest ground. `outside`: gets the spots outdoors."""
    outdoors = len(list((folder / "files").glob("ROOM*.DAT")))
    there = [line.rsplit(None, 1) for line in spots.read_text(encoding="utf-8").splitlines()]
    outside.write_text("".join(f"{at}\n" for at, room in there if int(float(room)) == outdoors), encoding="utf-8")
    words = ["cargo", "run", "--release", f"-j{step.threads}", "-q", "-p", "shapesfile", "--example", "pops", "--", str(folder / "files/TERRAIN.DAT"), "holes", str(outside), "4"]
    out = subprocess.run(words, cwd=ROOT, env=dict(os.environ, CARGO_TARGET_DIR=str(cargo_folder()), RAYON_NUM_THREADS=str(step.threads)), capture_output=True, check=False, text=True, encoding="utf-8", errors="replace")
    log.write(out.stdout + out.stderr)
    seen = [(float(n[0]), n[3:]) for n in map(str.split, out.stdout.splitlines()[1:]) if len(n) == 6]
    if out.returncode or not seen: return "the look from everywhere did not end"
    through = [s for s in seen if s[0] > HOLES]
    step.detail = f"{len(seen)} places, at most {seen[0][0]} % of what is below the land is nothing; more than 1 % in {sum(s[0] > 1 for s in seen)}"
    return f"one looks through the land in {len(through)} places, most of all, {through[0][0]} %, from ({', '.join(through[0][1])})" if through else None


def saved_all_the_way(log, step, folder):
    """Every list from the eyes and from behind, saved and gone on with from there every 60 pictures: each must reach its end."""
    runs = [(e, v) for e in sorted((ROOT / "tools").glob("*.errands")) for v in ([], ["behind"])]
    def one(run): return subprocess.run([folder / "playcheck.exe", folder / "files", run[0], "4000", "30/s", "saves/60", *run[1]], capture_output=True, check=False, text=True, encoding="utf-8", errors="replace")
    with concurrent.futures.ThreadPoolExecutor(step.threads) as pool: ends = list(pool.map(one, runs))
    bad = []
    for (list_, view), end in zip(runs, ends):
        last = next((l for l in end.stdout.splitlines() if re.match(r"\d+ of \d+ errands", l)), "")
        log.write(f"{list_.stem} {' '.join(view)}: ended with {end.returncode}, {last or end.stdout[-200:] + end.stderr[-200:]}\n")
        if end.returncode: bad.append(f"{list_.stem} {' '.join(view)}: ended with {end.returncode}, {last}")
    step.detail = f"{len(runs)} runs"
    return "; ".join(bad) or None


def changed_files():
    """What git sees of changes since the last commit. The submodule is a link in some copies, which git cannot look into."""
    return sorted({*git("diff", "--name-only", "--ignore-submodules", "HEAD").splitlines(), *git("ls-files", "--others", "--exclude-standard").splitlines()})


ENGINE = "core", "story", "play"  # what is compiled for the PC too


def reached_by(files):
    """The sources of the engine that a change of these files, headers among them, can have touched."""
    every = {p.name: p for d in ENGINE for p in (ROOT / "runtime" / d).glob("*.*") if p.suffix in (".cpp", ".h", ".def")}  # no name is there twice
    includes = {n: set(re.findall(r'^\s*#include "(?:.*/)?([\w.]+)"', p.read_text(encoding="utf-8"), re.M)) for n, p in every.items()}
    touched = {pathlib.PurePath(f).name for f in files if re.match(rf"runtime/({'|'.join(ENGINE)})/", f)} & set(every)
    if ".clang-tidy" in files: touched = set(every)
    while more := {n for n, i in includes.items() if i & touched} - touched: touched |= more
    return sorted(every[n] for n in touched if n.endswith(".cpp"))


def tidy(log, step, files):
    """clang-tidy, a file for each thread; the longest first, so that no thread has one left at the end."""
    step.detail = f"{len(files)} files"
    if not files: return None
    program = need(fuzz.tool("clang-tidy"), "there is no clang-tidy (fuzz/run.py says where it is looked for)")
    one = lambda f: subprocess.run([program, "--quiet", f, "--", "-std=c++20", *(f"-I{ROOT / 'runtime' / d}" for d in ENGINE)], cwd=ROOT, check=False, capture_output=True, text=True, encoding="utf-8", errors="replace")
    with concurrent.futures.ThreadPoolExecutor(step.threads) as pool: ends = list(pool.map(one, sorted(files, key=lambda f: -f.stat().st_size)))
    wrong = sorted({l for e in ends for l in e.stdout.splitlines() if re.search(r": (error|warning): ", l)})
    for e in ends: log.write(e.stdout + (e.stderr if e.returncode else ""))
    if wrong or any(e.returncode for e in ends): return f"{len(wrong)} remarks: " + (os.path.relpath(wrong[0], ROOT) if wrong else "it did not run through")[:250]


def fuzzing(log, step, seconds, targets):
    if targets == fuzz.TARGETS: need(fuzz.tool("clang++"), "there is no clang (fuzz/run.py says where it is looked for)")
    said = command(log, [sys.executable, "fuzz/run.py", seconds, *targets])
    log.flush()
    lines = [l for l in pathlib.Path(log.name).read_text(encoding="utf-8", errors="replace").splitlines() if re.match(rf"({'|'.join(targets)}): ", l)]
    bad = [l for l in lines if ": held;" not in l] + [f"{t}: nothing said" for t in targets if not any(l.startswith(t + ": ") for l in lines)]
    step.detail = f"{len(lines)} targets, " + ", ".join(re.sub(r": held; (\d+) inputs.*", r" \1", l) for l in lines if ": held;" in l) + " inputs"
    return "; ".join(bad) or said


DRIVE_PATH = re.compile(r"(?<![A-Za-z])[A-Za-z]:(?:/|\\)")
DRIVE_ALLOWED = (
    "converter/crates/fnvps2/src/args.rs",
    "converter/crates/fnvps2/src/find.rs",
    "converter/crates/fnvps2/src/make.rs",
    "converter/crates/fnvps2/src/output.rs",
    "converter/crates/roomtool/src/trial.rs",
    "fuzz/run.py",
    "tools/found.py",
    "tools/test_check.py",
    "tools/test_package.py",
)


def drive_letters(log, step, root=ROOT):
    """Fails if any tracked file outside docs/ and DRIVE_ALLOWED holds a Windows drive letter followed by a slash."""
    files = git("ls-files", root=root).splitlines()
    hits = []
    for rel in files:
        if rel.startswith("docs/") or rel in DRIVE_ALLOWED:
            continue
        path = root / rel
        if not path.is_file():
            continue
        raw = path.read_bytes()
        if b"\0" in raw:
            continue
        for no, line in enumerate(raw.decode("utf-8", errors="ignore").splitlines(), 1):
            if m := DRIVE_PATH.search(line):
                hits.append(f"{rel}:{no}: {m.group(0)}")
                log.write(f"{rel}:{no}: {line.strip()[:160]}\n")
    step.detail = f"{len(files)} files"
    return f"{len(hits)} drive path(s): {hits[0]}" if hits else None


def chosen(all_, only):
    return [s for s in all_ if any(part in s.name for part in only.split("|"))]


def steps(what, threads, seconds, place):
    def step(name, busy, work, after=()):
        s = Step(name, min(busy, threads), None, after)
        s.work = lambda log: work(log, s)
        return s
    python = sys.executable
    out = [step("borders of the modules", 1, lambda log, s: command(log, [python, "tools/check_modules.py"])),
           step("no drive paths in tracked files", 1, drive_letters),
           step("nothing private in tracked files", 1, lambda log, s: command(log, [python, "tools/check_messages.py", "--files"])),
           *(step(f"the checks themselves: test_{t}.py", 1, lambda log, s, t=t: command(log, [tools_python(log), "-m", "pytest", "-q", "-p", "no:cacheprovider", f"tools/test_{t}.py"])) for t in ("check", "docs", "join", "judges", "messages", "package")),
           step("each corrected fault has its test", 1, lambda log, s: command(log, [python, "tools/check_bugs.py"])),
           step("each law and each wish names what shows it", 1, lambda log, s: command(log, [tools_python(log), "-m", "pytest", "-q", "-p", "no:cacheprovider", "tools/test_trace.py"]) or command(log, [python, "tools/trace.py"])),
           step("ruff and ty", 1, lambda log, s: python_looks(log)),
           step("clippy", 2, clippy),
           step("clang-tidy", threads if what == "quick" else 2, lambda log, s: tidy(log, s, reached_by(changed_files() if what == "quick" else [".clang-tidy"]))),
           step("nothing is compiled twice", 1, lambda log, s: compiled_twice(log)),
           step("the land is made without the story", 2, lambda log, s: command(log, ["cargo", "check", "--release", "-j2", "-p", "outdoors"]))]
    if what == "quick":
        out.append(step("tests of what changed, no warnings", threads, lambda log, s: tests(log, s, changed(), threads, wrong=r"^warning: |: warning")))
    else:
        out.append(step("all tests, no warnings", min(4, threads), lambda log, s: tests(log, s, "all", min(4, threads), wrong=r"^warning: |: warning")))
    out.append(step("VU1's program: ordinary test", 1, lambda log, s: command(log, [python, "tools/test_world_vsm.py"])))
    if what == "quick": return out
    out += [
        step("the engine for the console, no warnings", 2, lambda log, s: console(log, 2)),
        step("the disc that measures a console, no warnings", 2, lambda log, s: bench(log), ["all tests, no warnings"]),
        step("Kilnlight's errands on the PC", 1, lambda log, s: kilnlight(log), ["all tests, no warnings"]),
        step("100,000 programs by chance against NVForever's interpreter", min(4, threads), lambda log, s: tests(log, s, ["gamedata"], min(4, threads), dict(os.environ, PROGRAMS="100000"), ["--test", "programs"]), ["all tests, no warnings"]),
        step("the C++ tests under ASan and UBSan", min(4, threads), lambda log, s: sanitized(log, s, min(4, threads))),
        step("conditions that the tests show, no fewer than before", min(4, threads), reached, ["all tests, no warnings"]),
        step(f"fuzzing, {seconds} s for each target", 2, lambda log, s: fuzzing(log, s, seconds, fuzz.TARGETS), ["all tests, no warnings"]),
        step("every change of the packer was noticed", 1, lambda log, s: command(log, [python, "tools/mutants.py", "seen"])),
        step(f"fuzzing the readers in Rust, {seconds} s for each", 2, lambda log, s: fuzzing(log, s, seconds, fuzz.RUST)),
        step("every break of VU1's program was noticed", 1, lambda log, s: command(log, [python, "tools/vu1_breaks.py", "seen"])),
        step("the frame model: TLC", 2, tlc),
        step("what is taken from an accepted file, with 32 bits: ESBMC", 2, lambda log, s: command(log, [python, "proofs/esbmc/run.py"])),
        step("the store of map pieces for any lists: Apalache", 2, lambda log, s: need(shutil.which("java"), "there is no java") and command(log, [python, "proofs/tla/any.py"])),
    ]
    if what == "full": return out
    image, folder = (pathlib.Path(p).resolve() for p in place)  # a test has another folder to start from
    ready = lambda: need(image.exists() and (folder / "files").is_dir() and (folder / "playcheck.exe").exists(), f"{image}, {folder}/files or {folder}/playcheck.exe is not there", NotRun)
    for errands in sorted((ROOT / "tools").glob("*.errands")):
        out.append(step(f"{errands.stem}: many times on the PC", 4, lambda log, s, e=errands: ready() and command(log, [python, "tools/chance.py", folder, e])))
    out.append(step("all lists, saved every 60 pictures", 3, lambda log, s: ready() and saved_all_the_way(log, s, folder)))
    out.append(step("from wherever the player can get to they come to a door again", 4, lambda log, s: ready() and no_traps(log, s, folder)))
    walked, spots, places = out[-1].name, OUT / "spots.txt", OUT / "places.txt"
    for old in (spots, places): old.unlink(missing_ok=True)
    out.append(step("wherever the player can get to outdoors, something is drawn", 1, lambda log, s: need(spots.exists(), "the places without a way back were not looked for", NotRun) and all_drawn(log, s, folder, spots, places), [walked]))
    land, drawn = folder / "files/TERRAIN.DAT", out[-1].name
    out.append(step("the laws of the new land, on this disc's own", 4, lambda log, s: ready() and need(places.exists(), "nobody knows where one can stand", NotRun) and tests(
        log, s, ["corecheck"], 4, dict(os.environ, SHAPES=str(land), SPOTS=str(places)), ["--test", "shapeland"], asked=["--ignored"]), [drawn]))
    out.append(step("from wherever the player can get to outdoors, nobody looks through the land", 4, lambda log, s: need(spots.exists(), "the places without a way back were not looked for", NotRun) and no_holes(log, s, folder, spots, OUT / "outside.txt"), [drawn]))
    game = lambda: need("FNVPS2_GAME" in os.environ, "FNVPS2_GAME names no folder of the game", NotRun)
    out.append(step("nobody undresses a child, of all that the game knows", 2, lambda log, s: game() and tests(log, s, ["gamedata"], 2, more=["--lib"], asked=["--ignored", "nobody_undresses_a_child_or_a_creature"])))
    kept = folder / "lists.ends"
    kept_ready = lambda: ready() and need(kept.exists(), f"{kept} is not there: tools/ends.py makes it", NotRun)
    out.append(step("all lists, as they were the last time", 3, lambda log, s: kept_ready() and command(log, [python, "tools/ends.py", kept, folder / "playcheck.exe", folder / "files", *sorted((ROOT / "tools").glob("*.errands"))])))
    out.append(step("NVForever's walkthroughs, the same in our engine", 2, lambda log, s: game() and command(log, [python, "tools/beside.py", "threads=2"])))
    # One emulator at a time; each of these takes minutes.
    last = ()
    for name, words in (("PCSX2: the disc's errands", ["tools/playthrough.py", image, "-", "1500", "--turbo"]), ("PCSX2: saves", ["tools/saves.py", image, folder / "playcheck.exe", folder / "files"]), ("PCSX2: sound", ["tools/sound_check.py", image])):
        out.append(step(name, 2, lambda log, s, w=words: ready() and command(log, [python, *w]), last))
        last = (name,)
    return out


def all_of(todo, threads):
    """Runs steps beside each other while there are threads for them."""
    waiting, busy, free = list(todo), [], threads
    names = {s.name for s in todo}
    while waiting or busy:
        for s, t in busy[:]:
            if not t.is_alive():
                busy.remove((s, t))
                free += s.threads
        over = {s.name for s in todo if s.said}
        for s in waiting[:]:
            if s.threads <= free and all(a in over or a not in names for a in s.after):
                waiting.remove(s)
                free -= s.threads
                t = threading.Thread(target=s.go)
                t.start()
                busy.append((s, t))
        time.sleep(0.1)


REACHED = "tools/reached.txt"
SAVES = "one_save_at_any_moment_leads_to_the_same_end"  # plays the same list a thousand times: not counted, for it takes as long as all others and shows no condition that they do not
KINDS = {"branches": "conditions both ways", "mcdc": "MC/DC"}


def programs_of(text):
    """The programs of the tests, from what cargo says. Where it puts them differs from one version to the next, so the whole path is taken."""
    return [ROOT / m for m in re.findall(r"^\s*Running .*\((.+?\.exe)\)\s*$", text, re.M)]


def counted(log, threads):
    """Compiles the engine once more so that it counts, and runs its tests. What a test said when it failed; the programs, and what they counted."""
    clang = need(fuzz.tool("clang-cl"), "there is no clang-cl")
    folder = OUT / "counts"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    env = fuzz.environment()
    library = next((pathlib.Path(f) / "clang_rt.profile-x86_64.lib" for f in env["PATH"].split(os.pathsep) if (pathlib.Path(f) / "clang_rt.profile-x86_64.lib").exists()), None)
    need(library, "clang has no library for counting on this PC")
    name = HOST.replace("-", "_")
    target = ROOT / "build/target-counts"
    # Atomic: tests run beside each other, and a count that is lost can make a condition look as if it was never shown.
    env |= {"CARGO_TARGET_DIR": str(target), f"CXX_{name}": str(clang), f"CXXFLAGS_{name}": "-fprofile-instr-generate -fcoverage-mapping -fcoverage-mcdc -Wno-error /clang:-fprofile-update=atomic",
            "CARGO_ENCODED_RUSTFLAGS": f"-Clink-arg={library.as_posix()}", "LLVM_PROFILE_FILE": str(folder / "%m-%p.profraw")}
    wrong = command(log, ["cargo", "test", "--release", f"-j{threads}", *(w for p in ENGINE_TESTS for w in ("-p", p)), "--target", HOST, "--", f"--test-threads={threads}", "--skip", SAVES], env)
    log.flush()
    subprocess.run([fuzz.tool("llvm-profdata"), "merge", "-sparse", *folder.glob("*.profraw"), "-o", folder / "all.profdata"], check=True)
    text = pathlib.Path(log.name).read_text(encoding="utf-8", errors="replace")
    return wrong, programs_of(text), folder / "all.profdata"


def exported(programs, counts, *how):
    said = subprocess.run([fuzz.tool("llvm-cov"), "export", *how, programs[0], *(w for p in programs[1:] for w in ("-object", p)), f"-instr-profile={counts}"], capture_output=True, check=False, text=True, encoding="utf-8")
    return json.loads(said.stdout)["data"][0] if not said.returncode else None  # none: it has nothing of the engine


def ours(file):
    m = re.search(r"runtime/((core|story|play)/.*)", os.path.normpath(file).replace("\\", "/"))
    return m and (m[1], m[2])


def shares(programs, counts):
    """(part of the engine, kind) -> how many conditions the tests show, and of how many. What only two programs show between them is not counted."""
    out = {}
    for f in exported([p for p in programs if exported([p], counts, "-summary-only")], counts, "-summary-only")["files"]:
        if not (where := ours(f["filename"])): continue
        for part in (where[1], where[0]) if where[0] == "story/run.cpp" else (where[1],):
            for kind in KINDS:
                now = out.setdefault((part, kind), [0, 0])
                now[0] += f["summary"][kind]["covered"]
                now[1] += f["summary"][kind]["count"]
    return out


def lower(kept, came):
    """What the tests show less of than was kept, by share; a part that is gone counts too."""
    share = lambda n: n[0] / max(n[1], 1)
    return [f"{part}, {KINDS[kind]}: {100 * share(came.get((part, kind), [0, 1])):.2f}% and was {100 * share(n):.2f}%" for (part, kind), n in kept.items() if share(came.get((part, kind), [0, 1])) < share(n) - 1e-9]


def read_reached():
    rows = [l.split() for l in (ROOT / REACHED).read_text(encoding="utf-8").splitlines() if l and l[0] != "#"]
    return {(part, kind): [int(n), int(of)] for part, kind, n, of in rows}


def reached(log, step):
    """The conditions that the tests show are never fewer than the last time."""
    wrong, programs, counts = counted(log, step.threads)
    if wrong: return wrong
    came, kept = shares(programs, counts), read_reached()
    print(came, file=log)
    step.detail = "; ".join(f"{part} " + ", ".join(f"{100 * n / of:.1f}% {KINDS[k]}" for (p, k), (n, of) in came.items() if p == part) for part in ENGINE)
    return "; ".join(lower(kept, came)) or None


def unrun(threads):
    """Lists the functions that no test ever enters, and keeps in tools/reached.txt how many conditions the tests show now."""
    with open(OUT / "unrun.log", "w", encoding="utf-8") as log: wrong, programs, counts = counted(log, threads)
    if wrong: print(f"a test failed, so more may be missing than is so: {wrong}")
    runs = {}
    for program in programs:
        for f in (exported([program], counts) or {"functions": []})["functions"]:
            if where := ours(f["filenames"][0]):
                key = where[0], f["regions"][0][0]
                runs[key] = max(runs.get(key, 0), f["count"])
    never = sorted(k for k, n in runs.items() if not n)
    for file, line in never: print(f"{file}:{line}  {(ROOT / 'runtime' / file).read_text(encoding='utf-8').splitlines()[line - 1].strip()[:110]}")
    print(f"{len(never)} of {len(runs)} functions of the engine are never run by {', '.join(ENGINE_TESTS)}")
    if wrong: return False
    came = shares(programs, counts)
    for l in lower(read_reached(), came) if (ROOT / REACHED).exists() else []: print(f"LESS THAN BEFORE: {l}")
    text = ["# What the tests of the engine show of its conditions: part, kind, shown, of all. `check.py full` fails when a share is lower; `check.py unrun` writes this file.", *(f"{p} {k} {n} {of}" for (p, k), (n, of) in sorted(came.items()))]
    (ROOT / REACHED).write_text("\n".join(text) + "\n", encoding="utf-8", newline="\n")
    print("\n".join(text[1:]))
    return True


LOOKS = "test_|modules|drive paths|private|has its test|names what shows|ruff"  # the steps of `commit`


def main(words):
    options = dict(w.split("=", 1) for w in words if "=" in w)
    words = [w for w in words if "=" not in w]
    if not words or words[0] not in ("commit", "quick", "full", "disc", "unrun", "guard") or len(words) != (3 if words[0] == "disc" else 1) or set(options) - {"threads", "fuzz", "only"}: sys.exit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    threads = int(options.get("threads", 4))
    if words[0] == "unrun": return unrun(threads)
    if words[0] == "guard": return guard()
    fuzz_seconds = int(options.get("fuzz", 60))
    if words[0] == "commit": words, options = ["full"], {"only": LOOKS, **options}
    whole = words[0] in ("full", "disc") and "only" not in options and fuzz_seconds >= 60
    before = sources() if whole else None
    began = time.time()
    todo = chosen(steps(words[0], threads, fuzz_seconds, words[1:]), options.get("only", ""))
    if not todo: sys.exit(f"no step has \"{options['only']}\" in its name")
    all_of(todo, threads)
    wide = max(len(s.name) for s in todo)
    print(f"\ncheck.py {' '.join(words)}, {threads} threads, {time.time() - began:.0f} s" + (f"; only the steps with \"{options['only']}\" in their name" if "only" in options else ""))
    for s in todo: print(f"| {s.name:{wide}} | {s.said:7} | {s.seconds:5.0f} s | {s.detail}")
    bad = [s for s in todo if s.said != "ok"]
    print("everything held" if not bad else f"{len(bad)} of {len(todo)} steps did not hold")
    if whole and not bad: print(held(before))
    return not bad


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
