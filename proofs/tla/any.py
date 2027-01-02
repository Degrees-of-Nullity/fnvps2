"""Checks the store of map pieces for any lists with Apalache (docs/test-design.md): what TLC (run.py) asks for one arrangement of lists.

    python proofs/tla/any.py [part of a row's name]

`Ind` holds at the start and every step keeps it, and S1, S2, S3 and S5 follow from it: so they hold for ever, for all lists at this size. With one rule left out a step must break it.
Two at a time, each with one thread. Logs go to build/tla. Takes Apalache from build/tools of this copy or the main one, or fetches the release.
"""
import concurrent.futures, hashlib, io, pathlib, re, subprocess, sys, time, urllib.request, zipfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "build/tla"
VERSION = "0.63.0"
URL = f"https://github.com/apalache-mc/apalache/releases/download/v{VERSION}/apalache-{VERSION}.zip"
ZIP_SHA256 = "5dcd53dfe118fa5b1433ae74c6b350937c88a01aa2aa4c4cc0f052fe4c63e21d"
JAR = f"build/tools/apalache-{VERSION}/apalache-{VERSION}/lib/apalache.jar"
RUNS = [("it holds at the start", "AnyAll", "Init", "Ind", 0, True), ("every step keeps it", "AnyAll", "IndInit", "Ind", 1, True), ("the laws follow from it", "AnyAll", "IndInit", "Wanted", 0, True),
        *((f"without: {rule}", f"Out{i}", "IndInit", "Ind", 1, False) for i, rule in enumerate(("a block waits for its pictures", "only what is whole is drawn", "the list waits for its shapes",
                                                                                          "the last level stays", "a failed read gives its block back",
                                                                                          "ahead waits for current", "ahead never evicts list")))]


def tool():
    if found := next((r / JAR for r in (ROOT, *ROOT.parents) if (r / JAR).exists()), None): return found
    with urllib.request.urlopen(URL, timeout=60) as r: data = r.read()
    if hashlib.sha256(data).hexdigest() != ZIP_SHA256: sys.exit(f"{URL} is not the file of release {VERSION}")
    zipfile.ZipFile(io.BytesIO(data)).extractall((ROOT / JAR).parents[2])
    return ROOT / JAR


def ask(jar, i, run):
    name, lists, start, law, steps, holds = run
    own = OUT / f"any-{i}"
    own.mkdir(parents=True, exist_ok=True)
    began = time.time()
    done = subprocess.run(["java", "-Xmx3g", "-XX:+UseSerialGC", f"-Djava.io.tmpdir={own}", "-jar", jar, "check", f"--out-dir={own}", f"--cinit={lists}", f"--init={start}", f"--inv={law}", f"--length={steps}",
                           "--no-deadlock=true", HERE / "StoreAny.tla"], cwd=own, capture_output=True, text=True, errors="replace", check=False)
    (OUT / f"any-{i}.log").write_text(done.stdout + done.stderr, encoding="utf-8")
    # 12: it found a way to break the law. Anything else is a fault of the model or of the program.
    said = {0: True, 12: False}.get(done.returncode) if re.search(r"The outcome is: (NoError|Error)", done.stdout) else None
    word = {True: "holds", False: "broken", None: f"it did not run through, {done.returncode}"}[said]
    return said == holds, f"{'yes' if said == holds else 'NO: ':4} {word:7} {time.time() - began:4.0f} s  {name}"


def main(only=""):
    jar, runs, began = tool(), [r for r in RUNS if only in r[0]], time.time()
    if not runs: sys.exit(__doc__)
    with concurrent.futures.ThreadPoolExecutor(2) as pool: ends = list(pool.map(lambda r: ask(jar, *r), enumerate(runs)))
    for _, line in ends: print(line)
    print(f"{len(runs)} questions, {sum(not good for good, _ in ends)} not as expected, {time.time() - began:.0f} s")
    return all(good for good, _ in ends)


if __name__ == "__main__": sys.exit(0 if main(*sys.argv[1:]) else 1)
