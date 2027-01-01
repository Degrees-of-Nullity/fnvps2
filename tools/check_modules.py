#!/usr/bin/env python3
"""Checks the rules marked (C) in docs/modules.md and prints what breaks them. `cargo test` runs it.

  check_modules.py [folder of the project]

It reads line by line: a type of NVForever on a later line of a public function's head is not seen.
"""
import re, sys
from pathlib import Path

ADAPTER = "gamedata"
# What a PC and a console both have. A header that is missing here is added on purpose, not by accident.
STANDARD = set("""algorithm array atomic bit cmath concepts cstddef cstdint cstdio cstdlib cstring functional initializer_list iterator limits
memory new numeric optional span string_view tuple type_traits utility assert.h float.h limits.h math.h stdarg.h stddef.h stdint.h stdio.h
stdlib.h string.h""".split())
# Of the core, `story` may know how rooms, ways and fights work, but not how anything is drawn or heard.
FOR_STORY = {"combat.h", "door.h", "nav.h", "player.h", "ray.h", "room.h"}


def rust(root):
    """Rule 2: one crate knows NVForever, and shows none of its types."""
    crates = root / "converter/crates"
    for f in [root / "Cargo.toml", *sorted(crates.glob("*/Cargo.toml"))]:
        if f.parent.name == ADAPTER:
            continue
        for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            if re.search(r"NVForever|^\s*[\"']?fnv-|package\s*=\s*[\"']fnv-", line):
                yield f, n, f"only {ADAPTER} may depend on NVForever"
    for f in sorted(crates.rglob("*.rs")):
        text = re.sub(r"//.*", "", f.read_text(encoding="utf-8"))
        ours = f.relative_to(crates).parts[0] != ADAPTER
        # Types that this file has from NVForever, by the names they have here.
        names = {w for use in re.findall(r"\buse\s+(fnv_[^;]+);", text) for w in re.findall(r"\b[A-Z]\w*\b(?!\s+as\b)", use)}
        for n, line in enumerate(text.splitlines(), 1):
            if ours and re.search(r"\bfnv_\w+::|\b(use|crate)\s+fnv_|third_party", line):
                yield f, n, f"only {ADAPTER} may use NVForever"
            if not ours and re.match(r"\s*pub\s", line) and (re.search(r"\bfnv_\w+", line) or names & set(re.findall(r"\w+", line))):
                yield f, n, "a type of NVForever must not be seen from outside"


def cpp(root):
    """Rules 4 and 5: what `core`, `story` and `play` include."""
    runtime = root / "runtime"
    own = {part: {h.relative_to(runtime / part).as_posix() for end in ("*.h", "*.def") for h in (runtime / part).rglob(end)} for part in ("core", "story", "play")}
    for part, also in (("core", set()), ("story", FOR_STORY), ("play", own["core"] | own["story"])):
        allowed = own[part] | also
        for f in sorted(p for p in (runtime / part).rglob("*") if p.suffix in (".h", ".cpp", ".c", ".inl")):
            for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
                m = re.match(r"\s*#\s*(?:include|import)\s*(.*)", line)
                if not m:
                    continue
                name = re.match(r"<([^>]+)>|\"([^\"]+)\"", m[1])
                if not name or (name[1] and name[1] not in STANDARD):
                    yield f, n, f"{part} knows no console: {m[1]} is no header that a PC has too"
                elif name[2] and name[2].removeprefix("../core/" if part == "story" else "./") not in allowed:
                    yield f, n, f"{part} may not include {name[2]}"


def names(root):
    """The objects of the console lie in one folder: runtime/Makefile stops at two files of the same name, but nothing on the PC does."""
    seen = {}
    for part in ("ee", "core", "story", "play"):
        for f in sorted((root / "runtime" / part).glob("*.cpp")):
            if f.name in seen:
                yield f, 1, f"{seen[f.name]} has a file of the same name"
            seen[f.name] = part


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)
    if not (root / "converter/crates" / ADAPTER / "Cargo.toml").is_file() or not (root / "runtime/core").is_dir():
        sys.exit(f"{root}: no {ADAPTER} or no runtime/core here, so nothing can be checked")
    found = [f"{f.relative_to(root).as_posix()}:{n}: {what}" for f, n, what in (*rust(root), *cpp(root), *names(root))]
    print("\n".join(found) or "the modules keep to their rules")
    return bool(found)


if __name__ == "__main__":
    sys.exit(main())
