#!/usr/bin/env python3
"""Builds the fuzz targets and runs them (docs/quality.md): inputs by chance, led by what they reach, under ASan and UBSan.

  python fuzz/run.py [seconds for each, 60] [target ...]     targets: save packed readers hands words, and in Rust: packs waves sounds
  python fuzz/run.py again <target> <input file>             one input, with everything that it says

Every run begins with fuzz/kept/<target> (what once found something, in the repository), the seeds, and what earlier runs collected in
build/fuzz. An input that finds something is written to build/fuzz/found; when it is understood it goes to fuzz/kept. Two run at a time.
The first four are the engine's C++ and need a clang with its runtimes for this PC: LLVM's own release for Windows has them. CLANG names its folder if it is not in a usual one.
The three in Rust (fuzz/rust) need only cargo.
"""
import concurrent.futures, os, pathlib, re, shutil, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "build/fuzz"
CRATES = ROOT / "converter/crates"
TARGETS = {"save": 512, "packed": 4096, "readers": 200, "hands": 1401, "words": 4096}  # and the longest input
RUST = {"packs": 4200, "waves": 300, "sounds": 20000}
EXE, HOST = (".exe", "x86_64-pc-windows-msvc") if os.name == "nt" else ("", "x86_64-unknown-linux-gnu")
# What cargo-fuzz would tell the compiler; that one does not run on Windows.
COVER = "-Cpasses=sancov-module", "-Cllvm-args=-sanitizer-coverage-level=4", "-Cllvm-args=-sanitizer-coverage-inline-8bit-counters", "-Cllvm-args=-sanitizer-coverage-pc-table", "-Cllvm-args=-sanitizer-coverage-trace-compares"
THREADS = 4
SANITIZE = ["-fsanitize=fuzzer,address,undefined", "-fno-sanitize=vptr", "-fno-sanitize-recover=all"]
FLAGS = ["-std=c++20", "-O2", "-g", "-fno-omit-frame-pointer", "-Wall", "-Wextra", "-D_CRT_SECURE_NO_WARNINGS",
         "-D_DISABLE_VECTOR_ANNOTATION", "-D_DISABLE_STRING_ANNOTATION", "-D_DISABLE_OPTIONAL_ANNOTATION"]  # libFuzzer's library was made without them
LAWFUL = "BROKEN LAW: |panicked at |AddressSanitizer: |runtime error: |libFuzzer: "


def tool(name):
    """The path of clang++ or of a tool beside it, or None."""
    for folder in (os.environ.get("CLANG"), ROOT / "build/tools/llvm/bin", "C:/Program Files/LLVM/bin"):
        if folder and (pathlib.Path(folder) / (name + EXE)).exists(): return pathlib.Path(folder) / (name + EXE)
    found = shutil.which(name)
    return pathlib.Path(found) if found else None


def environment(**more):
    clang = tool("clang++")
    if not clang: sys.exit("no clang: put LLVM's release for this PC into build/tools/llvm, or name its bin folder in CLANG")
    # The runtime of ASan is a library that must be found when a program starts.
    runtimes = subprocess.run([clang, "-print-runtime-dir"], capture_output=True, text=True, check=True).stdout.strip()
    folders = [runtimes, *map(str, clang.parent.parent.glob("lib/clang/*/lib/windows"))]
    return dict(os.environ, PATH=os.pathsep.join([*folders, str(clang.parent), os.environ["PATH"]]), FUZZ_FILES=str(OUT / "files"),
                ASAN_OPTIONS="detect_stack_use_after_return=0:allocator_may_return_null=1", UBSAN_OPTIONS="print_stacktrace=1", **more)


def run(command, **how):
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", check=False, **how)
    if done.returncode: sys.exit(f"FAILED: {' '.join(map(str, command))[:300]}\n{(done.stdout + done.stderr)[-6000:]}")
    return done.stdout


def fresh(out, listed):
    """Whether `out` is newer than all that its list of dependencies names."""
    if not out.exists() or not listed.exists(): return False
    names = listed.read_text().replace("\\\n", " ").split(": ", 1)[1]
    return all(os.path.exists(n) and os.path.getmtime(n) <= out.stat().st_mtime for n in (m.replace("\\ ", " ") for m in re.findall(r"(?:\\ |\S)+", names)))


def build(targets, env):
    """Compiles the engine once, and each target. Returns the folder with the programs."""
    flags, folder = SANITIZE, OUT / "asan"
    folder.mkdir(parents=True, exist_ok=True)
    clang = tool("clang++")
    said = " ".join([str(clang), *FLAGS, *flags])
    with_flags = folder / "flags"
    if not with_flags.exists() or with_flags.read_text() != said:
        for old in folder.glob("*.o"): old.unlink()
        with_flags.write_text(said)
    engine = [p for part in ("core", "story", "play") for p in sorted((ROOT / "runtime" / part).glob("*.cpp"))]
    engine += [CRATES / "playcheck/src/shim_play.cpp", CRATES / "playcheck/src/shim.cpp"]
    includes = [f"-I{ROOT / 'runtime' / part}" for part in ("core", "story", "play")] + [f"-I{CRATES / 'playcheck/src'}"]

    def compile(source):
        out = folder / f"{source.parent.name}_{source.stem}.o"
        if not fresh(out, out.with_suffix(".d")):
            run([clang, *FLAGS, *flags, *includes, "-MMD", "-c", source, "-o", out], env=env)
        return out

    with concurrent.futures.ThreadPoolExecutor(THREADS) as pool:
        objects = list(pool.map(compile, engine + [ROOT / "fuzz" / f"{t}.cpp" for t in targets]))
        def link(at):
            target, own = targets[at], objects[len(engine) + at]
            program = folder / f"{target}{EXE}"
            parts = [*objects[:len(engine)], own]
            if not program.exists() or any(p.stat().st_mtime > program.stat().st_mtime for p in parts): run([clang, "-g", *flags, *parts, "-o", program], env=env)
        list(pool.map(link, range(len(targets))))
    return folder


def build_rust():
    """The targets in Rust. Returns the folder with the programs."""
    target = OUT / "rust"
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_ENCODED_RUSTFLAGS="\x1f".join(COVER))
    run(["cargo", "build", "--release", "--locked", "-q", f"-j{min(THREADS, 3)}", "--target", HOST, "--manifest-path", ROOT / "fuzz/rust/Cargo.toml"], env=env, cwd=ROOT)
    for name in RUST: (OUT / "seeds" / name).mkdir(parents=True, exist_ok=True)
    for kind, name in ((0, "tone.oga"), (1, "tone.mpga")): (OUT / "seeds/sounds" / name).write_bytes(bytes([kind]) + (CRATES / "speech/tests" / name).read_bytes())
    wave = b"RIFF\x34\0\0\0WAVEfmt \x10\0\0\0\1\0\1\0\x44\xac\0\0\x88\x58\1\0\2\0\x10\0data\x10\0\0\0" + bytes(range(16))
    (OUT / "seeds/waves/a").write_bytes(wave)
    both = lambda n: n.to_bytes(4, "little") + n.to_bytes(4, "big")
    record = b"\x28\0" + both(18) + both(5) + bytes(7) + b"\0\0\0\1\0\0\1\5A.B;1\0\0"
    (OUT / "seeds/packs/disc").write_bytes(b"\2" + record.ljust(2048, b"\0") + b"hello")
    text = b"what is said twice is said twice, is said twice, " * 9 + bytes(100)
    (OUT / "seeds/packs/packs").write_bytes(b"\3" + text)
    (OUT / "seeds/packs/unpacks").write_bytes(b"\0\x15\0" + b"\x42abcd\4\0\x32xyz\1\0\x50hello")
    return target / HOST / "release"


def seeds(env):
    """Kilnlight's files, and what the player of code does with them. Made again when anything that makes them has changed."""
    files, ways = OUT / "files", OUT / "seeds"
    cargo = dict(env, CARGO_TARGET_DIR=os.environ.get("CARGO_TARGET_DIR", str(ROOT / "build/target")))
    run(["cargo", "run", "--release", "-q", f"-j{THREADS}", "-p", "playcheck", "--example", "seeds", files], cwd=ROOT, env=cargo)
    for target in TARGETS: (ways / target).mkdir(parents=True, exist_ok=True)
    for old in (ways / "hands").iterdir(): old.unlink()
    run([OUT / f"asan/hands{EXE}"], env=dict(env, SEEDS=str(ways / "hands")), cwd=ROOT)
    for kind in range(16):
        for how in (0, 0x7f, 0xff): (ways / "readers" / f"{kind}_{how}").write_bytes(bytes([kind, how]))
    (ways / "save/whole").write_bytes(b"\0")
    import struct, zlib
    entry = struct.pack("<II", 100, 900) + b"made-up words\0".ljust(256, b"\0")
    body = b"FWRD" + struct.pack("<IIII", 1, 1, 32 + 264, zlib.crc32(entry)) + bytes(12) + entry
    (ways / "words/table").write_bytes(body.ljust(2048, b"\0"))
    text = b"what is said twice is said twice, is said twice, " * 9 + bytes(100)
    (ways / "packed/packs").write_bytes(b"\6\0\0\7\0\41" + text)
    (ways / "packed/unpacks").write_bytes(b"\7\x15\0\7\0\41" + b"\x42abcd\4\0\x32xyz\1\0\x50hello")


def one(target, seconds, folder, env):
    """Runs a target. Its line for the table: whether it held, and what was found."""
    kept, corpus, found = ROOT / "fuzz/kept" / target, OUT / "corpus" / target, OUT / "found"
    for f in (kept, corpus, found): f.mkdir(parents=True, exist_ok=True)
    began = time.time()
    log = OUT / f"{target}.log"
    with open(log, "w") as to:
        code = subprocess.run([folder / f"{target}{EXE}", corpus, kept, OUT / "seeds" / target, f"-max_total_time={seconds}", f"-max_len={(TARGETS | RUST)[target]}", "-timeout=25", "-rss_limit_mb=3000",
                               "-len_control=0", "-use_value_profile=1", "-print_final_stats=1", f"-artifact_prefix={found}{os.sep}{target}-"], stdout=to, stderr=to, env=env, cwd=ROOT, check=False).returncode
    text = log.read_text(errors="replace")
    runs = re.search(r"number_of_executed_units: (\d+)", text)
    reach = re.findall(r"cov: (\d+)", text)
    said = next((l.strip() for l in text.splitlines() if re.search(LAWFUL, l)), f"ended with {code}") if code else "held"
    where = re.search(r"Test unit written to (\S+)", text)
    return code == 0, f"{target}: {said}; {runs[1] if runs else '?'} inputs, {reach[-1] if reach else '?'} places reached, {time.time() - began:.0f} s" + (f"; {where[1]}" if where else "")


def fuzz(seconds, targets):
    env, where = dict(os.environ), {}
    if engine := [t for t in targets if t in TARGETS]:
        env = environment()
        where |= dict.fromkeys(engine, build(sorted({*engine, "hands"}), env))
        seeds(env)
    if rust := [t for t in targets if t in RUST]: where |= dict.fromkeys(rust, build_rust())
    good = True
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for held, line in pool.map(lambda t: one(t, seconds, where[t], env), targets):
            good = good and held
            print(line, flush=True)
    return good


def main(words):
    if words[:1] == ["again"]:
        env = environment() if words[1] in TARGETS else dict(os.environ)
        folder = build([words[1]], env) if words[1] in TARGETS else build_rust()
        return subprocess.run([folder / f"{words[1]}{EXE}", words[2]], env=env, cwd=ROOT, check=False).returncode == 0
    seconds = int(words.pop(0)) if words and words[0].isdigit() else 60
    if [w for w in words if w not in TARGETS and w not in RUST]: sys.exit(__doc__)
    return fuzz(seconds, words or [*TARGETS, *RUST])


if __name__ == "__main__": sys.exit(0 if main(sys.argv[1:]) else 1)
