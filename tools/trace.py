#!/usr/bin/env python3
"""Traceability checker, bidirectional lookup, and a page of all of it that needs no network.

  python tools/trace.py                    check laws, requirements, and law refs (check.py quick)
  python tools/trace.py <anything>         show bidirectional links for any artifact
  python tools/trace.py laws               the same, and what shows each law
  python tools/trace.py page [out.html]    write the page (default build/trace/index.html)
  python tools/trace.py page vi [out.html] the same in Vietnamese, with the list of wishes and the films that lie beside the repository, if any do
  python tools/trace.py vi                 sentences of the page that tools/trace.vi does not have in Vietnamese

Artifact kinds: wish (REQ-), law, model (TLA+/ESBMC), test, errands, fault (docs/bugs.md),
source, format, doc, commit, plus local films and discs from build/films/MUC-LUC.md (page/lookup only).
"""
import collections, datetime, hashlib, json, os, pathlib, re, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parents[1]
TOOLS = pathlib.Path(__file__).resolve().parent
if str(TOOLS) not in sys.path: sys.path.insert(0, str(TOOLS))
import check_bugs

SCAN_DIRS = ("converter/crates", "runtime", "tools", "docs", "format", "proofs")
SCAN_SUFFIXES = {".rs", ".cpp", ".c", ".h", ".def", ".py", ".md", ".vsm", ".tla", ".errands", ".toml"}
SOURCE_SUFFIXES = {".rs", ".cpp", ".c", ".h", ".def", ".py", ".vsm"}
SKIP_PARTS = {"target", "build", "__pycache__", ".git", "third_party"}
PROGRAM_EXT = (".py", ".errands", ".tla")

SUMMARY_ROW = re.compile(r"^\|\s*(\d+(?:\.\d+)?)\s*\|\s*(.*?)\s*(?<!\\)\|\s*(.*?)\s*\|$")
REQ_ROW = re.compile(r"\|\s*(REQ-\w+)")
SECTION_HEAD = re.compile(r"^##\s+(\d+)\.\s")
BODY_HEAD = re.compile(r"^\*\*((?:[Ll]aws?\s+)?\d+(?:\.\d+)?(?:\s*(?:to|,|and)\s*\d+(?:\.\d+)?)*)\b([^*]*)\*\*(.*)$")
LAW_REF = re.compile(r"\b[Ll]aws?\s+(\d+(?:\.\d+)?(?!,\d{3}\b)(?:(?:\s+to\s+|\s+and\s+|,\s+(?:and\s+)?)\d+(?:\.\d+)?(?!,\d{3}\b))*)")
REQ_WORDS = re.compile(r"\b(By eye|Owner|Nothing yet):\s*(.*?)(?=\.\s+(?:By eye|Owner|Nothing yet):|$)")
REQ_REF = re.compile(r"\b(REQ-\d+)\b")
INLINE_HEAD = re.compile(r"(?<=\s)\*\*(\d+\.\d+(?:(?:\s+to\s+|\s+and\s+|,\s+)\d+\.\d+)*)\*\*")
SAID_LAW = re.compile(r"(?:^|[.;]\s+)(\d+\.\d+(?:(?:\s*,\s*|\s+and\s+|\s+to\s+)\d+\.\d+)*)(?=[:,;.(]|\s|$)")
NOT_ASKED = re.compile(r"\bNot asked:\s*(.*?)\.?\s*(?=\bTest:|$)")
TEST_CLAUSE = re.compile(r"\bTest:\s*([^\n|;]+)")
COUNTER_ROW = re.compile(r"^\|\s*(\d+(?:\.\d+)?)\s*\|")
PROOF_PATH = re.compile(r"(?:^proofs/|\.tla$|^tools/test_world_vsm\.py$)")
DESIGN_PATH = re.compile(r"^(?:docs|format)/")
NO_MODEL_RE = re.compile(r"^No model:\s*(.*)$", re.I)

# Existing wishes allowed to say `none` in Design or Formal until their design/proof is written.
# These sets may only get shorter; a new wish gets no grace, and a wish that is filled must be removed.
DESIGN_GRACE = frozenset({
    "REQ-08", "REQ-10", "REQ-11", "REQ-12", "REQ-13", "REQ-18",
    "REQ-43", "REQ-44", "REQ-46", "REQ-58", "REQ-59", "REQ-66", "REQ-67", "REQ-95",
})
FORMAL_GRACE = frozenset({
    "REQ-01", "REQ-02", "REQ-03", "REQ-04", "REQ-05", "REQ-07", "REQ-08", "REQ-09",
    "REQ-13", "REQ-15", "REQ-20", "REQ-21", "REQ-22", "REQ-33", "REQ-34",
    "REQ-40", "REQ-41", "REQ-42", "REQ-43", "REQ-44", "REQ-45", "REQ-46",
    "REQ-50", "REQ-51", "REQ-52", "REQ-53", "REQ-54", "REQ-55",
    "REQ-58", "REQ-63", "REQ-66", "REQ-67", "REQ-95",
})
REPO_PATH_RE = re.compile(r"(?<![/\w.-])((?:converter/crates|runtime|tools|docs|format|proofs)/[A-Za-z0-9_./-]+\.[A-Za-z0-9]+)(?![\w.-])")
BASE_FILE_RE = re.compile(r"(?<![/\w.-])([A-Za-z0-9_.-]+\.(?:rs|cpp|c|h|def|py|md|vsm|tla|errands))(?![\w.-])")
CALL_TOKEN_RE = re.compile(r"\b([A-Za-z_]\w*)\s*\(")
GENERIC_BASENAMES = {
    "game.rs", "lib.rs", "main.rs", "mod.rs", "make.rs", "code.rs", "file.rs", "open.rs",
    "model.rs", "world.rs", "sound.rs", "voice.rs", "light.rs", "face.rs", "room.rs",
    "pack.rs", "lock.rs", "wear.rs", "laid.rs", "find.rs", "args.rs", "land.rs", "save.rs",
    "aim.rs", "film.rs", "cast.rs", "head.rs", "body.rs", "item.rs", "npc.rs", "map.rs",
    "dialogue.rs", "combat.rs", "condition.rs", "revision.rs", "awareness.rs", "dismember.rs",
    "projectile.rs", "provocation.rs", "combat_group.rs", "quest_targets.rs", "activate.rs",
    "run.py", "run.cpp", "any.py", "spec.py", "check.py", "test.rs", "util.rs", "utils.rs",
    "common.h", "types.h", "math.h", "any.h", "play.h", "menu.h", "aim.md", "save.md",
    "story.md", "land.md", "room.md", "cast.md", "film.md", "actor.md", "model.md",
    "sounds.md", "speech.md", "ways.md", "loads.md", "packed.md", "acts.md", "font.md",
    "style.md", "testing.md", "quality.md", "bugs.md", "release.md", "guide.md",
}
EDGE_PRIORITY = {
    "specified_by": 1, "designed_by": 1, "evidenced_by": 1, "tested_by": 1, "ignored_test": 1,
    "verified_by": 1, "caught_by": 1, "recorded_at": 1, "recorded_on": 1, "built_from": 1,
    "checks_law": 2, "covers_file": 2,
    "names": 3, "mentions_law": 3, "mentions_wish": 3, "mentions_file": 3, "related_law": 3,
    "changed": 4,
}

CPP_FN = re.compile(r"^(?:(?:static|inline|constexpr|virtual|extern)\s+)*(?:[\w:*&<>]+\s+)+([A-Za-z_]\w*)\s*\([^;{}]*\)\s*(?:const\s*)?(?:noexcept\s*)?(?:\{|$)", re.M)
RUST_FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|unsafe\s+|const\s+)?fn\s+([A-Za-z_]\w*)\s*[<(]", re.M)
PY_FN = re.compile(r"^\s*def\s+([A-Za-z_]\w*)\s*\(", re.M)
FN_DEF_RS = re.compile(r"(#\[test\](?:\s*(?:#\[[^\]]*\]|//[^\n]*))*)\s*(?:pub\s+)?fn\s+(\w+)")
FN_DEF_PY = re.compile(r"^\s*def\s+(test_\w+)\s*\(", re.M)

SKIP_NAMES = {
    "if", "for", "while", "switch", "catch", "return", "else", "sizeof", "alignof",
    "static_assert", "decltype", "main", "new", "from", "into", "drop", "clone",
    "fmt", "eq", "ne", "cmp", "len", "get", "set", "add", "sub", "mul", "div", "min",
    "max", "abs", "pow", "sin", "cos", "tan", "dot", "run", "test", "init",
}
AMBIGUOUS_NAMES = {
    "open", "same", "between", "step", "read", "write", "load", "save", "draw", "tick",
    "move", "find", "next", "done", "free", "push", "pop", "copy", "kind", "size",
    "name", "text", "line", "wait", "stop", "play", "show", "hide", "kill", "hurt",
    "hits", "take", "give", "make", "pick", "put", "clear", "reset", "check", "close",
    "start", "begin", "count", "index", "empty", "valid", "match", "parse", "build",
    "apply", "scale", "clamp", "blend", "cross", "angle", "point", "shape", "bound",
    "table", "field", "value", "store", "cache", "state", "frame", "first", "other",
    "total", "limit", "merge", "split", "strip", "enter", "leave", "speak", "reply",
    "clean", "flush", "bytes", "words", "chars", "lines", "items", "nodes", "edges",
    "paths", "files", "parts", "rooms", "faces", "hands", "limbs", "doors", "walls",
    "sides", "turns", "steps", "marks", "hints", "pages", "lists", "packs", "banks",
    "loops", "waves", "films", "color", "layer", "label", "world", "model", "focus",
    "score", "depth", "width", "round", "power", "queue", "stack", "owner", "level",
    "ready", "alive", "pause", "sleep", "spawn", "pitch", "sweep", "shift", "track",
    "watch", "guard", "equip", "craft", "trade", "drink", "shoot", "throw", "block",
    "dodge", "chase", "stand", "climb", "fall", "jump", "walk", "turn", "look",
    "hear", "feel", "talk", "call", "send", "recv", "poll", "seek", "tell", "sync",
    "lock", "pack", "hash", "sign", "rank", "sort", "swap", "trim", "join", "wrap",
    "fill", "zero", "unit", "norm", "dist", "area", "clip", "mask", "emit", "dump",
    "diff", "info", "warn", "fail", "pass", "skip", "head", "tail", "body", "root",
    "base", "ring", "slot", "pool", "node", "edge", "cell", "grid", "zone", "room",
    "view", "zoom", "fade", "glow", "tint", "blur", "spot", "beam", "floor", "ceil",
    "trunc", "lerp", "slerp", "fract", "crouch", "finish", "handle", "update", "render",
    "create", "delete", "remove", "insert", "append", "format", "encode", "decode",
    "select", "choose", "change", "active", "exists", "status", "result", "reason",
    "offset", "length", "height", "radius", "margin", "shadow", "header", "footer",
    "default", "verify", "report", "print", "error", "debug", "trace", "slice",
    "press", "button", "switch", "action", "event", "group", "place", "thing",
    "actor", "player", "enemy", "target", "weapon", "armor", "sound", "music",
    "speech", "voice", "light", "image", "sheet", "batch", "chain", "packet",
}

KIND_LABELS_VI = {
    "wish": "Yêu cầu",
    "law": "Luật",
    "model": "Mô hình",
    "test": "Kiểm thử",
    "errands": "Danh sách tự chơi",
    "fault": "Lỗi",
    "source": "Tệp mã nguồn",
    "format": "Định dạng",
    "doc": "Trang thiết kế",
    "commit": "Bản mã",
    "film": "Phim (cục bộ)",
    "disc": "Đĩa (cục bộ)",
}
KIND_LABELS = {
    "wish": "Wishes", "law": "Laws", "model": "Models", "test": "Tests", "errands": "Lists of errands", "fault": "Faults",
    "source": "Source files", "format": "Formats", "doc": "Documents", "commit": "Commits", "film": "Films (local)", "disc": "Discs (local)",
}


def expand_laws(spec):
    """Expands '11.4 to 11.9', '15.1, 15.2' or '19 and 20' into individual law numbers."""
    out = []
    for part in re.split(r",\s+(?:and\s+)?|\s+\band\b\s+", spec):
        part = re.sub(r"^[Ll]aws?\s+", "", part.strip()).strip()
        if not part: continue
        if m := re.fullmatch(r"(\d+(?:\.\d+)?)\s+to\s+(\d+(?:\.\d+)?)", part):
            a, b = m[1], m[2]
            if "." in a and "." in b and a.split(".")[0] == b.split(".")[0]:
                major, lo, hi = a.split(".")[0], int(a.split(".")[1]), int(b.split(".")[1])
                if 0 <= hi - lo <= 100: out += [f"{major}.{i}" for i in range(lo, hi + 1)]
                else: out += [a, b]
            elif "." not in a and "." not in b and 0 <= int(b) - int(a) <= 100:
                out += [str(i) for i in range(int(a), int(b) + 1)]
            else:
                out += [a, b]
        else:
            out.append(part)
    return out


def parse_invariants(text):
    """Returns (summary, bodies, sections, bad_structure, counterexamples)."""
    lines = text.splitlines()
    summary, bodies, sections, bad, counters = {}, collections.defaultdict(list), set(), [], []
    mode = "intro"
    current = []
    for lineno, line in enumerate(lines, 1):
        if line.startswith("## Summary"):
            mode = "summary"
            continue
        if line.startswith("## Counterexamples"):
            mode = "counter"
            current = []
            continue
        if line.startswith("## Worth doing"):
            mode = "after"
            current = []
            continue
        if m := SECTION_HEAD.match(line):
            mode = "body"
            sections.add(m[1])
            current = [m[1]]
            continue
        if mode == "summary":
            if line.startswith("## "):
                mode = "body"
                current = []
                continue
            if m := SUMMARY_ROW.match(line):
                num, claim, status = m[1], m[2].strip().replace("\\|", "|"), m[3].strip()
                if num in summary: bad.append(f"docs/invariants.md line {lineno}: duplicate Summary row for law {num}")
                else: summary[num] = {"claim": claim, "status": status, "line": lineno}
            continue
        if mode == "counter":
            if (m := COUNTER_ROW.match(line)) and m[1] != "Law": counters.append((lineno, m[1]))
            continue
        if mode != "body": continue
        if line.startswith("### "):
            current = []
            continue
        if m := BODY_HEAD.match(line):
            spec = m[1]
            # Avoid matching bold prose that starts with a bare number like '**400 pictures**'.
            if "." in spec or re.match(r"^[Ll]aws?\s+", spec):
                nums = expand_laws(spec)
                for n in nums:
                    if n not in summary:
                        bad.append(f"docs/invariants.md line {lineno}: law {n} has a body heading but no row in Summary")
                current = nums
                line = (m[2] + " " + m[3]).strip()
        # A paragraph may go on with the next law: "... **23.7** `a_hidden_part_shows_nothing`".
        at = 0
        for m in INLINE_HEAD.finditer(line):
            nums = expand_laws(m[1])
            if not all(n in summary for n in nums): continue
            for n in current: bodies[n].append(line[at:m.start()])
            current, at = nums, m.end()
        for n in current: bodies[n].append(line[at:])
    body_text = {k: "\n".join(v).strip() for k, v in bodies.items()}
    return summary, body_text, sections, bad, counters


def _md_headings(path, cache):
    """GitHub-style heading slugs of a Markdown file (cached per path)."""
    if path not in cache:
        text = re.sub(r"```.*?```", "", path.read_text(encoding="utf-8", errors="replace"), flags=re.S)
        found = re.findall(r"^#+ (.+)$", text, re.M)
        cache[path] = {re.sub(r"[^\w\- ]", "", re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", h)).strip().lower().replace(" ", "-") for h in found}
    return cache[path]


def parse_requirements(text):
    """Returns (reqs_dict, bad_list) parsed from docs/requirements.md."""
    reqs, bad, section = {}, [], ""
    for lineno, line in enumerate(text.splitlines(), 1):
        if line.startswith("## "): section = line[3:].strip()
        if m := REQ_ROW.match(line.strip()):
            cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip())[1:-1]]
            if len(cells) != 9:  # whoever adds a wish in an older form has to hear of it
                bad.append(f"docs/requirements.md line {lineno}: {m[1]} has {len(cells)} columns in place of 9, so nobody would ask for it")
                continue
            rid, title, since, status, accepted_raw, laws_raw, design_raw, formal_raw, ev_raw = cells
            if rid in reqs:
                bad.append(f"docs/requirements.md line {lineno}: duplicate requirement {rid}")
                continue
            laws = []
            if laws_raw.lower() not in ("", "none", "-"):
                for tok in re.split(r"[,;\s]+", laws_raw.replace("`", "")):
                    if re.fullmatch(r"\d+(?:\.\d+)?", tok):
                        laws.append(tok)
                    elif tok:
                        bad.append(f"docs/requirements.md line {lineno}: invalid law token '{tok}' in {rid}")
            design = [] if design_raw.lower() in ("", "none", "-") else [tok.strip() for tok in re.findall(r"`([^`]+)`", design_raw) if tok.strip()]
            no_model = (nm[1].strip(" .") if (nm := NO_MODEL_RE.match(formal_raw)) else "")
            formal_models = [] if (formal_raw.lower() in ("", "none", "-") or nm) else [tok.strip() for tok in re.findall(r"`([^`]+)`", formal_raw) if tok.strip()]
            evidence = [tok.strip() for tok in re.findall(r"`([^`]+)`", ev_raw) if tok.strip()]
            accepted = accepted_raw.lower() in ("yes", "approved", "done", "được")
            reqs[rid] = {
                "title": title,
                "since": since,
                "status": status,
                "accepted": accepted,
                "accepted_raw": accepted_raw,
                "laws": laws,
                "design": design,
                "design_raw": design_raw,
                "formal_models": formal_models,
                "formal_raw": formal_raw,
                "no_model": no_model,
                "evidence": evidence,
                "words": [(k, w.strip(" .")) for k, w in REQ_WORDS.findall(ev_raw)],
                "section": section,
                "line": lineno,
            }
    return reqs, bad


def check_requirements(root, summary):
    """Validates docs/requirements.md if present."""
    req_path = root / "docs/requirements.md"
    if not req_path.is_file():
        return {}, []
    reqs, bad = parse_requirements(req_path.read_text(encoding="utf-8"))
    if not reqs:
        bad.append("docs/requirements.md: no REQ rows understood")
    tests, asked = check_bugs.there(root)
    heading_cache = {}
    for rid, r in reqs.items():
        for law in r["laws"]:
            if law not in summary:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} references nonexistent law {law}")
        design_none = r["design_raw"].lower() in ("", "none", "-")
        if design_none:
            if rid not in DESIGN_GRACE:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} has no design")
        else:
            if rid in DESIGN_GRACE:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} has a design; remove it from DESIGN_GRACE in tools/trace.py")
            if not r["design"]:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} design must name a path in docs/ or format/ in backquotes")
            for tok in r["design"]:
                file_part, sep, anchor = tok.partition("#")
                if not DESIGN_PATH.match(file_part):
                    bad.append(f"docs/requirements.md line {r['line']}: {rid} design path {tok} is not under docs/ or format/")
                elif not (root / file_part).is_file():
                    bad.append(f"docs/requirements.md line {r['line']}: {rid} references missing design path {file_part}")
                elif sep and (not anchor or anchor not in _md_headings(root / file_part, heading_cache)):
                    bad.append(f"docs/requirements.md line {r['line']}: {rid} references missing heading #{anchor} in {file_part}")
        formal_none = r["formal_raw"].lower() in ("", "none", "-")
        if formal_none:
            if rid not in FORMAL_GRACE:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} has no formal verification or \"No model:\" reason")
        else:
            if rid in FORMAL_GRACE:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} has formal verification; remove it from FORMAL_GRACE in tools/trace.py")
            if NO_MODEL_RE.match(r["formal_raw"]):
                if len(r["no_model"]) < 5:
                    bad.append(f"docs/requirements.md line {r['line']}: {rid}: \"No model:\" does not say why")
            elif r["formal_models"]:
                for tok in r["formal_models"]:
                    if not PROOF_PATH.search(tok):
                        bad.append(f"docs/requirements.md line {r['line']}: {rid} formal path {tok} is not a model or proof")
                    elif not (root / tok).is_file():
                        bad.append(f"docs/requirements.md line {r['line']}: {rid} references missing model or proof {tok}")
            else:
                bad.append(f"docs/requirements.md line {r['line']}: {rid} formal column must name a model or proof in backquotes, or start with \"No model:\"")
        for ev in r["evidence"]:
            if "/" in ev and not (root / ev).exists():
                bad.append(f"docs/requirements.md line {r['line']}: {rid} references missing path {ev}")
            elif "/" not in ev and (wrong := check_bugs.wrong_name(ev, tests, asked, "")):
                bad.append(f"docs/requirements.md line {r['line']}: {rid}: {wrong}")
        if not r["laws"] and not r["evidence"] and not r["words"]:
            bad.append(f"docs/requirements.md line {r['line']}: {rid} has no law and nothing that shows it")
        for kind, words in r["words"]:
            if len(words) < 5: bad.append(f"docs/requirements.md line {r['line']}: {rid}: \"{kind}:\" does not say what")
    return reqs, bad


def _path_ok(root, token):
    if "/" not in token: return False
    return (token.endswith(PROGRAM_EXT) or token.startswith(("proofs/", "fuzz/"))) and (root / token).is_file()


def _body_prose_len(body):
    stripped = TEST_CLAUSE.sub("", body)
    stripped = re.sub(r"\s+", " ", stripped).strip()
    return len(stripped)


def check_law(num, row, body, root, tests, asked, check_py):
    """Returns (errors, kind, evidence_list)."""
    status, line = row["status"], row["line"]
    combined = status + "\n" + body
    is_undone = bool(re.search(r"\bundone\b", status, re.I))
    is_proved = bool(re.search(r"\bPROVED\b", status))
    is_tested = bool(re.search(r"\bTESTED\b", status))
    is_measured = bool(re.search(r"\bMEASURED\b", status))
    is_assumed = bool(re.search(r"\bASSUMED\b", status))
    errors, evidence = [], []

    # Only the law's own row links it. A test that its prose names may be another law's: 11.22 to 11.25 were once held by the test of 11.21.
    clauses = TEST_CLAUSE.findall(status)
    if clauses:
        for clause in clauses:
            tokens = re.findall(r"`([^`]+)`", clause)
            if not tokens:
                errors.append(f"law {num} (line {line}): no name in backquotes after \"Test:\"")
            for tok in tokens:
                if "/" in tok:
                    if _path_ok(root, tok): evidence.append(tok)
                    else: errors.append(f"law {num} (line {line}): missing program or list {tok}")
                elif wrong := check_bugs.wrong_name(tok, tests, asked, check_py):
                    errors.append(f"law {num} (line {line}): {wrong}")
                else:
                    evidence.append(tok)

    if (m := NOT_ASKED.search(status)) and len(m[1]) < 5:
        errors.append(f"law {num} (line {line}): \"Not asked:\" does not say what")

    proofs = [tok for tok in re.findall(r"`([^`]+)`", combined) if PROOF_PATH.search(tok) and (root / tok).is_file()]
    if "`static_assert`" in combined: proofs.append("static_assert")
    proof_ok = bool(proofs) or _body_prose_len(body) >= 40

    if is_undone:
        m = re.search(r"\bundone\b(.*)", status, re.I)
        why = re.sub(r"^[\s:;,\-–]+", "", m[1] if m else "").strip()
        if len(why) < 5:
            errors.append(f"law {num} (line {line}): marked undone without saying why")
        # For undone laws, keep only explicit Test: clauses so unrelated trailing prose does not bleed in.
        explicit = evidence if clauses else []
        return errors, "undone", explicit or [f"undone: {why[:60]}"]

    if not (is_proved or is_tested or is_measured or is_assumed):
        errors.append(f"law {num} (line {line}): status has no keyword (PROVED/TESTED/MEASURED/ASSUMED/undone): {status}")
        return errors, "unknown", []

    if is_assumed and not (evidence or proof_ok):
        errors.append(f"law {num} (line {line}): ASSUMED, and nothing says on what grounds")

    if is_proved and not proof_ok:
        errors.append(f"law {num} (line {line}): PROVED law lacks its argument or proof file")

    if (is_tested or is_measured) and not evidence and not errors:
        errors.append(f"law {num} (line {line}): TESTED or MEASURED, and its row names no test, program or list (\"Test: `name`\")")

    if is_proved and evidence: kind = "proved+tested"
    elif is_proved: kind = "proved"
    elif is_measured and not is_tested: kind = "measured"
    elif is_tested: kind = "tested"
    else: kind = "assumed"
    shown = ([*proofs, "body argument"] if is_proved and not proofs and proof_ok else proofs) + evidence
    return errors, kind, shown


def scan_law_refs(root, summary, sections):
    """Scans code and docs for law references that are not defined in Summary or section headings."""
    bad, count = [], 0
    for d in SCAN_DIRS:
        base = root / d
        if not base.exists(): continue
        for path in sorted(base.rglob("*")):
            if not path.is_file() or path.suffix not in SCAN_SUFFIXES: continue
            if any(p in SKIP_PARTS for p in path.relative_to(root).parts): continue
            rel = path.relative_to(root).as_posix()
            text = path.read_text(encoding="utf-8", errors="replace")
            for lineno, line in enumerate(text.splitlines(), 1):
                for m in LAW_REF.finditer(line):
                    for tok in expand_laws(m[1]):
                        count += 1
                        if tok not in summary and tok not in sections:
                            bad.append(f"{rel}:{lineno}: references nonexistent law {tok}")
    return bad, count


def check_all(root=ROOT):
    inv_path = root / "docs/invariants.md"
    summary, bodies, sections, bad, counters = parse_invariants(inv_path.read_text(encoding="utf-8"))
    if not summary:
        bad.append("docs/invariants.md: no Summary rows understood")
    tests, asked = check_bugs.there(root)
    check_py = (root / "tools/check.py").read_text(encoding="utf-8") if (root / "tools/check.py").exists() else ""
    report, counts = [], collections.Counter()
    for num, row in summary.items():
        errs, kind, shown = check_law(num, row, bodies.get(num, ""), root, tests, asked, check_py)
        bad += errs
        counts[kind] += 1
        report.append((num, kind, shown))
    for lineno, num in counters:
        if num not in summary:
            bad.append(f"docs/invariants.md line {lineno}: Counterexamples references nonexistent law {num}")
    _, req_bad = check_requirements(root, summary)
    bad += req_bad
    ref_bad, ref_count = scan_law_refs(root, summary, sections)
    bad += ref_bad
    return bad, report, counts, ref_count


RUST_ALIAS = re.compile(r"\bas\s+([A-Za-z_]\w*)\s*[;,}]")
RUST_FOREIGN = re.compile(r'^[ \t]*(?:unsafe\s+)?extern\s+"C"\s*\{.*?^[ \t]*\}|^[ \t]*raw!\s*\{.*?^[ \t]*\}', re.S | re.M)


def _extract_functions(path):
    """Returns (kept_names, skipped_names) defined in path."""
    text = path.read_text(encoding="utf-8", errors="replace")
    if path.suffix in (".cpp", ".c", ".h"):
        raw = CPP_FN.findall(text)
    elif path.suffix == ".rs":
        raw = RUST_FN.findall(RUST_FOREIGN.sub("", text))  # what C is asked for is defined there, not here
    elif path.suffix == ".py":
        raw = PY_FN.findall(text)
    else:
        return [], []
    kept, skipped, seen = [], [], set()
    for name in raw:
        if name in seen: continue
        seen.add(name)
        if name in SKIP_NAMES or len(name) < 4: skipped.append(name)
        else: kept.append(name)
    return kept, skipped


def _is_unique_basename(root, rel):
    base = pathlib.PurePosixPath(rel).name
    matches = 0
    for d in ("converter/crates", "runtime", "tools"):
        folder = root / d
        if not folder.exists(): continue
        for p in folder.rglob(base):
            if any(part in SKIP_PARTS for part in p.relative_to(root).parts): continue
            matches += 1
            if matches > 1: return False
    return matches == 1


def _test_files(root):
    files = []
    crates = root / "converter/crates"
    if crates.exists():
        for p in sorted(crates.rglob("*.rs")):
            if "target" in p.parts: continue
            if "tests" in p.parts or "#[test]" in p.read_text(encoding="utf-8", errors="replace"):
                files.append(p)
    tools = root / "tools"
    if tools.exists():
        files += sorted(tools.glob("test_*.py"))
    return files


def _strip_comments_for_calls(text, suffix):
    if suffix == ".py":
        return re.sub(r"#.*", "", text)
    return re.sub(r"//.*", "", text)


def _said_above(lines, at):
    """The law numbers that the comment right above a test begins with, as in "/// 24.6: ..."."""
    out = []
    while at > 0 and lines[at - 1].strip().startswith(("//", "#")):
        at -= 1
        if m := re.match(r"\s*(?://[/!]?|#)\s?(.*)", lines[at]):
            for s in SAID_LAW.finditer(m[1]): out += expand_laws(re.sub(r"\s*,\s*", ", ", s[1]))
    return out


class _Callers:
    """Whose function a test means when it calls one by name: a name alone is no proof."""

    def __init__(self, root):
        self.root, self.known = root, {}
        crates = root / "converter/crates"
        self.renamed = {a for f in crates.rglob("*.rs") if "target" not in f.parts for a in RUST_ALIAS.findall(f.read_text(encoding="utf-8", errors="replace"))} if crates.is_dir() else set()

    def _look(self, rel):
        """(where each name is defined, names of C functions, text) of the file's whole crate, or of the script."""
        parts = rel.split("/")
        crate = "/".join(parts[:3]) if rel.startswith("converter/crates/") else None
        key = crate or rel
        if key in self.known: return self.known[key]
        files = sorted((self.root / crate).rglob("*.rs")) if crate else [self.root / rel]
        made, c_names, text = collections.defaultdict(set), set(), []
        for f in files:
            if "target" in f.parts: continue
            raw = _strip_comments_for_calls(f.read_text(encoding="utf-8", errors="replace"), f.suffix)
            text.append(raw)
            c_names |= set(re.findall(r"\bfn\s+(\w+)", "\n".join(RUST_FOREIGN.findall(raw))))
            raw = RUST_FOREIGN.sub("", raw)
            for fn in (RUST_FN if f.suffix == ".rs" else PY_FN).findall(raw):
                made[fn].add(f.relative_to(self.root).as_posix())
        self.known[key] = (made, c_names, "\n".join(text))
        return self.known[key]

    def means(self, caller, fn, source):
        """"yes", "perhaps", or None if the test cannot mean this file's function."""
        a, b = pathlib.PurePosixPath(caller).suffix, pathlib.PurePosixPath(source).suffix
        if (a == ".py") != (b == ".py"): return None
        made, c_names, text = self._look(caller)
        if fn in made: return "yes" if source in made[fn] and (caller == source or caller not in made[fn]) and len(made[fn]) == 1 else None
        if a == ".py": return "yes" if re.search(rf"\b(?:import|from)\b.*\b{re.escape(pathlib.PurePosixPath(source).stem)}\b", text) else None
        if b != ".rs": return "yes" if fn in c_names else "perhaps"
        if fn in self.renamed: return "perhaps"
        crate = source.split("/")[2].replace("-", "_")
        if caller.split("/")[2] == source.split("/")[2]: return "yes"
        if not re.search(rf"\b{crate}::", text): return None
        return "yes"


def _mark(text):
    """A few letters that change with the text, so that a translation of an older one is not shown."""
    return hashlib.sha1(text.encode("utf-8")).hexdigest()[:6]


def to_translate(graph, gaps):
    """What the page says of its own in Vietnamese: {"law 9.23": sentence, "lacks 9.35": what is not asked, "words REQ-03": what else shows it}."""
    nodes, out = graph["nodes"], {}
    wanted = {e["dst"] for e in graph["edges"] if e["rel"] == "specified_by"} | set(gaps["laws_without_test"]) | set(gaps["laws_in_part"])
    for law in sorted(wanted, key=_law_order):
        n = nodes[law]
        out[f"law {law[4:]}"] = n["title"]
        lacks = n["meta"]["not_asked"] or (n["meta"]["status"] if law in gaps["laws_without_test"] else "")
        if lacks: out[f"lacks {law[4:]}"] = lacks
    for nid, n in sorted(nodes.items()):
        if n["kind"] == "wish" and n["meta"]["words"]: out[f"words {nid[5:]}"] = " ".join(f"{k}: {w}." for k, w in n["meta"]["words"])
    return out


def translated(root, english):
    """tools/trace.vi: `law 9.23 1a2b3c | sentence`. Returns ({key: Vietnamese}, [keys that have none, or one of an older sentence])."""
    path, have = root / "tools/trace.vi", {}
    for line in path.read_text(encoding="utf-8").splitlines() if path.is_file() else ():
        if m := re.match(r"(\w+ \S+) (\w{6}) \| (.+)", line): have[m[1]] = (m[2], m[3].strip())
    good = {k: have[k][1] for k, text in english.items() if k in have and have[k][0] == _mark(text)}
    return good, [k for k in english if k not in good]


def _local_wishes(root):
    """A list of wishes beside the repository, if there is one: {REQ: (wish, state, accepted, heading)}. Only for the page in Vietnamese."""
    env = os.environ.get("FNVPS2_WISHES")
    for path in [pathlib.Path(env)] if env else [d / "reports/yeu-cau.md" for d in [root, *list(root.parents)[:4]]]:
        if not path.is_file(): continue
        out, section = {}, ""
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith("## "): section = line[3:].strip()
            cols = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cols) == 5 and re.fullmatch(r"REQ-\d+", cols[0]): out[cols[0]] = (cols[1], cols[3], cols[4], section)
        return out
    return {}


def _find_films_dir(root):
    """Looks for a local build/films/MUC-LUC.md outside the repo without hardcoding any drive letter."""
    env = os.environ.get("FNVPS2_FILMS")
    if env:
        p = pathlib.Path(env)
        if (p / "MUC-LUC.md").is_file(): return p
    for cand in (
        root / "build/films",
        root.parent / "films",
        *(par / "build/films" for par in list(root.parents)[:4]),
    ):
        if (cand / "MUC-LUC.md").is_file(): return cand
    return None


def _parse_local_films(films_dir):
    """Parses MUC-LUC.md and folder THONG-TIN.txt for local HTML/CLI only. Returns (films, discs)."""
    if not films_dir or not (films_dir / "MUC-LUC.md").is_file():
        return [], []
    # Map short commit prefix or content hint to subfolder THONG-TIN.txt.
    folders: list[dict] = []
    for sub in sorted(films_dir.iterdir()):
        if not sub.is_dir(): continue
        info_path = sub / "THONG-TIN.txt"
        info = info_path.read_text(encoding="utf-8", errors="replace") if info_path.is_file() else ""
        clips = sorted(p.name for p in sub.glob("*.mp4"))
        folders.append({"dir": sub.name, "info": info, "clips": clips})

    films, disc_map = [], {}
    disc_re = re.compile(r"(?:Đĩa|Dia)\s*:\s*([^\n(]+?)(?:\s*\(([^)]*)\))?(?:\n|$)")
    sha_re = re.compile(r"SHA-256\s+([0-9A-Fa-f]{12,64})")
    cur_date, cur_commit = "", ""
    for line in (films_dir / "MUC-LUC.md").read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.startswith("|") or line.startswith("|---") or "Giờ có tệp" in line:
            continue
        cols = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cols) < 5: continue
        when, commit_col, names_col, speed, note = cols[:5]
        if when: cur_date = when
        if commit_col:
            m = re.search(r"`([0-9a-f]{6,40})`", commit_col)
            cur_commit = m[1] if m else ""
        names = re.findall(r"`([^`]+\.mp4)`", names_col)
        for nm in names:
            folder = next((f for f in folders if nm in f["clips"] and (not cur_commit or cur_commit[:7] in f["dir"])), None)
            if folder is None:
                folder = next((f for f in folders if nm in f["clips"]), None)
            disc_sha = ""
            if folder and folder["info"]:
                if dm := disc_re.search(folder["info"]):
                    dpath = dm[1].strip()
                    dmeta = dm[2].strip() if dm[2] else ""
                    sm = sha_re.search(dmeta) or sha_re.search(folder["info"])
                    sha = sm[1].upper() if sm else ""
                    dkey = sha[:12] if sha else pathlib.PurePosixPath(dpath.replace("\\", "/")).name
                    disc_sha = dkey
                    if dkey not in disc_map:
                        disc_map[dkey] = {
                            "key": dkey,
                            "path": dpath,
                            "sha": sha,
                            "meta": dmeta,
                            "commit": cur_commit,
                        }
            films.append({
                "key": f"{folder['dir']}/{nm}" if folder else nm,
                "name": nm,
                "folder": folder["dir"] if folder else "",
                "when": cur_date,
                "commit": cur_commit,
                "speed": speed.replace("*", ""),
                "note": note,
                "disc": disc_sha,
            })
    return films, list(disc_map.values())


def _read_git_commits(root):
    """Reads commit log (sha, short, date, subject, body, files) from git if available."""
    try:
        out = subprocess.run(
            ["git", "log", "--format=%x1e%H%x1f%h%x1f%ad%x1f%s%x1f%b%x1d", "--date=short", "--name-only"],
            cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace", check=True,
        ).stdout
    except Exception:
        return []
    commits = []
    for rec in out.split("\x1e"):
        if not rec.strip(): continue
        head, _, tail = rec.partition("\x1d")
        parts = head.split("\x1f")
        if len(parts) < 5: continue
        sha, short, date, subject, body = (p.strip() for p in parts[:5])
        files = [ln.strip() for ln in tail.splitlines() if ln.strip()]
        commits.append({"sha": sha, "short": short, "date": date, "subject": subject, "body": body, "files": files})
    return commits


def _is_source_file(rel, p):
    if p.suffix not in SOURCE_SUFFIXES: return False
    if rel.startswith("proofs/"): return False
    if rel.startswith("tools/test_"): return False
    if rel.startswith("converter/crates/") and "/tests/" in rel: return False
    if rel.startswith(("runtime/", "converter/crates/", "tools/")): return True
    return False


def build_graph(root=ROOT, include_git=True, include_local_films=True):
    """Builds the full bidirectional artifact graph directly from existing repo files."""
    root = pathlib.Path(root).resolve()
    nodes = {}
    edges = []
    pair_best = {}

    def add_node(nid, kind, title, **meta):
        if nid not in nodes:
            nodes[nid] = {"id": nid, "kind": kind, "title": title, "meta": meta}
        return nid

    def add_edge(src, dst, rel, sure="yes"):
        if src == dst or src not in nodes or dst not in nodes: return
        # Keep at most one edge per (src, dst, sure), preferring stronger relation kinds.
        pri = EDGE_PRIORITY.get(rel, 2 if rel.startswith("calls:") else 3)
        key = (src, dst, sure)
        prev = pair_best.get(key)
        if prev is not None:
            prev_pri, idx = prev
            if pri < prev_pri:
                edges[idx] = {"src": src, "dst": dst, "rel": rel, "sure": sure}
                pair_best[key] = (pri, idx)
            return
        pair_best[key] = (pri, len(edges))
        edges.append({"src": src, "dst": dst, "rel": rel, "sure": sure})

    inv_path = root / "docs/invariants.md"
    summary, bodies, sections, _, _ = parse_invariants(inv_path.read_text(encoding="utf-8")) if inv_path.is_file() else ({}, {}, set(), [], [])
    tests_map, asked_set = check_bugs.there(root)
    check_py = (root / "tools/check.py").read_text(encoding="utf-8") if (root / "tools/check.py").is_file() else ""

    # 1. Requirements (wishes)
    req_path = root / "docs/requirements.md"
    reqs = parse_requirements(req_path.read_text(encoding="utf-8"))[0] if req_path.is_file() else {}
    for rid, r in reqs.items():
        add_node(f"wish:{rid}", "wish", r["title"],
                 since=r["since"], status=r["status"], accepted=r["accepted"],
                 accepted_raw=r["accepted_raw"], design=r["design"], formal_models=r["formal_models"],
                 no_model=r["no_model"], words=r["words"], section=r["section"], path="docs/requirements.md", line=r["line"])

    # 2. Laws
    law_kinds = {}
    for num, row in summary.items():
        body = bodies.get(num, "")
        _, kind, shown = check_law(num, row, body, root, tests_map, asked_set, check_py)
        law_kinds[num] = kind
        add_node(f"law:{num}", "law", row["claim"],
                 status=row["status"], law_kind=kind, path="docs/invariants.md", line=row["line"],
                 not_asked=m[1] if (m := NOT_ASKED.search(row["status"])) else "",
                 evidence=shown)

    # 3. Models (TLA+, ESBMC)
    proofs_dir = root / "proofs"
    if proofs_dir.is_dir():
        for p in sorted(proofs_dir.rglob("*")):
            if not p.is_file(): continue
            rel = p.relative_to(root).as_posix()
            if "/headers/" in rel or any(part in SKIP_PARTS for part in p.relative_to(root).parts): continue
            if p.suffix not in (".tla", ".cpp", ".py"): continue
            if rel.startswith("proofs/tla/"): mtype = "TLA+"
            elif rel.startswith("proofs/esbmc/"): mtype = "ESBMC"
            else: continue
            add_node(f"model:{rel}", "model", p.name, model_kind=mtype, path=rel)

    # 4. Errands lists
    tools_dir = root / "tools"
    if tools_dir.is_dir():
        for p in sorted(tools_dir.glob("*.errands")):
            rel = p.relative_to(root).as_posix()
            steps = len([ln for ln in p.read_text(encoding="utf-8", errors="replace").splitlines() if ln.strip() and not ln.strip().startswith("#")])
            add_node(f"errands:{rel}", "errands", p.name, path=rel, lines=steps)

    # 5. Format specs
    fmt_dir = root / "format"
    if fmt_dir.is_dir():
        for p in sorted(fmt_dir.glob("*.md")):
            rel = p.relative_to(root).as_posix()
            add_node(f"format:{rel}", "format", p.name, path=rel)

    # 6. Design pages
    docs_dir = root / "docs"
    if docs_dir.is_dir():
        for p in sorted(docs_dir.rglob("*.md")):
            if any(part in SKIP_PARTS for part in p.relative_to(root).parts): continue
            rel = p.relative_to(root).as_posix()
            if rel in ("docs/invariants.md", "docs/bugs.md", "docs/requirements.md"): continue
            first_h = ""
            for ln in p.read_text(encoding="utf-8", errors="replace").splitlines()[:10]:
                if ln.startswith("# "):
                    first_h = ln[2:].strip()
                    break
            add_node(f"doc:{rel}", "doc", first_h or p.name, path=rel)

    # 7. Source files
    source_paths = []
    source_fn_defs = collections.defaultdict(list)
    for d in ("converter/crates", "runtime", "tools"):
        base = root / d
        if not base.is_dir(): continue
        for p in sorted(base.rglob("*")):
            if not p.is_file(): continue
            if any(part in SKIP_PARTS for part in p.relative_to(root).parts): continue
            rel = p.relative_to(root).as_posix()
            if not _is_source_file(rel, p): continue
            source_paths.append((rel, p))
            add_node(f"source:{rel}", "source", rel, path=rel)
            if p.suffix in (".rs", ".cpp", ".c", ".h", ".py"):
                kept, _ = _extract_functions(p)
                for fn in kept:
                    source_fn_defs[fn].append(rel)

    # 8. Tests (active and #[ignore])
    test_files = _test_files(root)
    test_name_to_ids = collections.defaultdict(list)
    test_file_to_ids = collections.defaultdict(list)
    test_texts = {}
    for tf in test_files:
        trel = tf.relative_to(root).as_posix()
        raw = tf.read_text(encoding="utf-8", errors="replace")
        test_texts[trel] = raw
        if tf.suffix == ".rs":
            for attrs, name in FN_DEF_RS.findall(raw):
                ignored = "#[ignore" in attrs
                nid = f"test:{trel}::{name}"
                add_node(nid, "test", name, path=trel, ignored=ignored)
                test_name_to_ids[name].append(nid)
                test_file_to_ids[trel].append(nid)
        elif tf.suffix == ".py":
            for name in FN_DEF_PY.findall(raw):
                nid = f"test:{trel}::{name}"
                add_node(nid, "test", name, path=trel, ignored=False)
                test_name_to_ids[name].append(nid)
                test_file_to_ids[trel].append(nid)

    # 9. Faults (docs/bugs.md)
    bugs_path = root / "docs/bugs.md"
    fault_rows = []
    if bugs_path.is_file():
        for lineno, what, state in check_bugs.rows(bugs_path.read_text(encoding="utf-8")):
            fid = f"fault:docs/bugs.md:{lineno}"
            status = "open" if "open" in state.lower()[:20] else ("corrected" if "corrected" in state.lower() else "other")
            add_node(fid, "fault", what[:120], path="docs/bugs.md", line=lineno, state=state[:240], status=status)
            fault_rows.append((fid, what, state))

    # Helper: resolve a repo path token to its canonical node ID.
    def path_node(rel):
        rel = rel.replace("\\", "/")
        for prefix in ("model", "errands", "format", "doc", "source"):
            nid = f"{prefix}:{rel}"
            if nid in nodes: return nid
        return None

    # Build unique basename index for non-generic files (never collide with common NVForever names).
    base_to_nodes = collections.defaultdict(list)
    for nid, n in nodes.items():
        if n["kind"] in ("source", "format", "doc", "model", "errands"):
            nm = pathlib.PurePosixPath(n["meta"]["path"]).name
            if nm.lower() not in GENERIC_BASENAMES:
                base_to_nodes[nm].append(nid)
    unique_bases = {b: ids[0] for b, ids in base_to_nodes.items() if len(ids) == 1}

    def scan_text_links(src_id, text, rel_law="mentions_law", rel_path="mentions_file"):
        for line in text.splitlines():
            for m in LAW_REF.finditer(line):
                for tok in expand_laws(m[1]):
                    if f"law:{tok}" in nodes:
                        add_edge(src_id, f"law:{tok}", rel_law)
            for m in REQ_REF.finditer(line):
                if f"wish:{m[1]}" in nodes:
                    add_edge(src_id, f"wish:{m[1]}", "mentions_wish")
            for m in REPO_PATH_RE.finditer(line):
                dst = path_node(m[1])
                if dst: add_edge(src_id, dst, rel_path)
            # Skip bare filename lookup on lines citing NVForever to avoid matching its filenames.
            if "nvforever" in line.lower():
                continue
            for m in BASE_FILE_RE.finditer(line):
                dst = unique_bases.get(m[1])
                if dst: add_edge(src_id, dst, rel_path)

    # Links: wish -> law, design, formal model, evidence
    for rid, r in reqs.items():
        wid = f"wish:{rid}"
        for law in r["laws"]:
            add_edge(wid, f"law:{law}", "specified_by")
        for des in r["design"]:
            dst = path_node(des.partition("#")[0])
            if dst:
                add_edge(wid, dst, "designed_by")
        for mod in r["formal_models"]:
            dst = path_node(mod)
            if dst:
                add_edge(wid, dst, "verified_by")
        for ev in r["evidence"]:
            dst = path_node(ev)
            if dst:
                add_edge(wid, dst, "evidenced_by")
            elif ev in test_name_to_ids:
                for tid in test_name_to_ids[ev]:
                    add_edge(wid, tid, "evidenced_by")

    # Links: law -> test / model / errands / source / format / doc
    for num, row in summary.items():
        lid = f"law:{num}"
        body = bodies.get(num, "")
        combined = row["claim"] + "\n" + row["status"] + "\n" + body
        shown = nodes[lid]["meta"]["evidence"]
        for tok in shown:
            if tok.startswith("undone:") or tok in ("body argument", "static_assert"): continue
            if "/" in tok:
                dst = path_node(tok)
                if dst: add_edge(lid, dst, "verified_by")
            else:
                _, _, own = tok.rpartition("::")
                for tid in test_name_to_ids.get(own, ()):
                    rel = "ignored_test" if nodes[tid]["meta"]["ignored"] else "tested_by"
                    add_edge(lid, tid, rel)
        # Also mark any #[ignore] test backticked in the law text explicitly as ignored_test.
        for tok in re.findall(r"`([^`]+)`", combined):
            _, _, own = tok.rpartition("::")
            for tid in test_name_to_ids.get(own, ()):
                if nodes[tid]["meta"]["ignored"]:
                    add_edge(lid, tid, "ignored_test")
        for line in combined.splitlines():
            for m in REPO_PATH_RE.finditer(line):
                dst = path_node(m[1])
                if dst: add_edge(lid, dst, "names")
            if "nvforever" in line.lower():
                continue
            for m in BASE_FILE_RE.finditer(line):
                dst = unique_bases.get(m[1])
                if dst and nodes[dst]["kind"] in ("source", "format", "model", "errands", "doc"):
                    add_edge(lid, dst, "names")
        for m in LAW_REF.finditer(body):
            for other in expand_laws(m[1]):
                if other != num and f"law:{other}" in nodes:
                    add_edge(lid, f"law:{other}", "related_law")

    # Links: models, formats, docs, sources -> laws, wishes, files
    for nid, n in list(nodes.items()):
        if n["kind"] not in ("model", "format", "doc", "source"): continue
        p = root / n["meta"]["path"]
        text = p.read_text(encoding="utf-8", errors="replace")
        scan_text_links(nid, text)

    # Links: faults -> tests, laws, files
    for fid, what, state in fault_rows:
        both = what + " " + state
        scan_text_links(fid, both)
        if m := re.search(r"\bTest:\s*(.*)$", state):
            for tok in re.findall(r"`([^`]+)`", m[1]):
                _, _, own = tok.rpartition("::")
                for tid in test_name_to_ids.get(own, ()):
                    add_edge(fid, tid, "caught_by")

    # Links: test files -> laws (local comments, or header for single-test files) and source files (via calls).
    # Determine ambiguous function names dynamically: defined in >= 2 source files or known generic.
    fn_to_sources = {}
    ambiguous_fns = set()
    for fn, srcs in source_fn_defs.items():
        if fn in SKIP_NAMES or len(fn) < 5: continue
        if fn.lower() in AMBIGUOUS_NAMES: continue
        if len(srcs) > 1:
            if len(srcs) > 3: continue
            ambiguous_fns.add(fn)
        fn_to_sources[fn] = srcs

    callers = _Callers(root)
    test_file_fn_count = collections.Counter()
    for trel, raw in test_texts.items():
        code = _strip_comments_for_calls(raw, pathlib.PurePosixPath(trel).suffix)
        called = {fn for fn in CALL_TOKEN_RE.findall(code) if fn in fn_to_sources}
        for f in called:
            test_file_fn_count[f] += 1

    for trel, raw in test_texts.items():
        tids = test_file_to_ids.get(trel, [])
        if not tids: continue
        lines = raw.splitlines()
        header = "\n".join(lines[:20])
        header_laws = {tok for m in LAW_REF.finditer(header) for tok in expand_laws(m[1]) if f"law:{tok}" in nodes} if len(tids) == 1 else set()
        header_paths = {dst for m in REPO_PATH_RE.finditer(header) if (dst := path_node(m[1]))} if len(tids) == 1 else set()
        def_positions = []
        if trel.endswith(".rs"):
            for m in FN_DEF_RS.finditer(raw):
                ln = raw.count("\n", 0, m.start())
                def_positions.append((ln, f"test:{trel}::{m[2]}"))
        else:
            for m in FN_DEF_PY.finditer(raw):
                ln = raw.count("\n", 0, m.start())
                def_positions.append((ln, f"test:{trel}::{m[1]}"))
        for idx, (start_ln, tid) in enumerate(def_positions):
            if tid not in nodes: continue
            end_ln = def_positions[idx + 1][0] if idx + 1 < len(def_positions) else len(lines)
            lo = max((def_positions[idx - 1][0] + 1) if idx > 0 else 0, start_ln - 3)
            chunk = "\n".join(lines[lo:end_ln])
            own_test_name = tid.rpartition("::")[2]
            for law in [*header_laws, *_said_above(lines, start_ln)]:
                add_edge(tid, f"law:{law}", "checks_law")
            for m in LAW_REF.finditer(chunk):
                for tok in expand_laws(m[1]):
                    if f"law:{tok}" in nodes:
                        add_edge(tid, f"law:{tok}", "checks_law")
            for dst in header_paths:
                add_edge(tid, dst, "covers_file")
            # Direct function calls inside this test body -> source file(s).
            code = _strip_comments_for_calls(chunk, pathlib.PurePosixPath(trel).suffix)
            for fn in {tok for tok in CALL_TOKEN_RE.findall(code) if tok in fn_to_sources}:
                # Skip a test function matching its own definition header inside src/*.rs.
                if fn == own_test_name and trel in fn_to_sources[fn]: continue
                # Skip ultra-broad helpers shared across many test files instead of flooding 'perhaps'.
                if test_file_fn_count[fn] >= 12: continue
                srcs = fn_to_sources[fn]
                # Single-word names without '_' collide across crates/helpers: mark 'perhaps', never 'yes'.
                meant = {srel: m for srel in srcs if (m := callers.means(trel, fn, srel))}
                for srel, m in meant.items():
                    add_edge(tid, f"source:{srel}", f"calls:{fn}", sure="yes" if m == "yes" and len(meant) == 1 and "_" in fn else "perhaps")

    # 10. Git commits
    commits = _read_git_commits(root) if include_git else []
    commit_by_short = {}
    for c in commits:
        cid = f"commit:{c['short']}"
        add_node(cid, "commit", c["subject"], sha=c["sha"], short=c["short"], date=c["date"])
        commit_by_short[c["short"]] = cid
        msg = c["subject"] + "\n" + c["body"]
        for m in LAW_REF.finditer(msg):
            for tok in expand_laws(m[1]):
                if f"law:{tok}" in nodes:
                    add_edge(cid, f"law:{tok}", "mentions_law")
        for m in REQ_REF.finditer(msg):
            if f"wish:{m[1]}" in nodes:
                add_edge(cid, f"wish:{m[1]}", "mentions_wish")
        for f in c["files"]:
            dst = path_node(f)
            if dst: add_edge(cid, dst, "changed")

    # 11. Local films & discs (never committed; attached when MUC-LUC.md exists)
    films_dir = _find_films_dir(root) if include_local_films else None
    films, discs = _parse_local_films(films_dir)
    for d in discs:
        did = f"disc:{d['key']}"
        add_node(did, "disc", d["key"], sha=d["sha"], path=d["path"], meta_text=d["meta"])
        if d["commit"]:
            matched = next((cid for sh, cid in commit_by_short.items() if sh.startswith(d["commit"][:6]) or d["commit"].startswith(sh[:6])), None)
            if matched: add_edge(did, matched, "built_from")
    for fl in films:
        fid = f"film:{fl['key']}"
        add_node(fid, "film", fl["name"], folder=fl["folder"], when=fl["when"], speed=fl["speed"], note=fl["note"])
        if fl["commit"]:
            matched = next((cid for sh, cid in commit_by_short.items() if sh.startswith(fl["commit"][:6]) or fl["commit"].startswith(sh[:6])), None)
            if matched: add_edge(fid, matched, "recorded_at")
        if fl["disc"] and f"disc:{fl['disc']}" in nodes:
            add_edge(fid, f"disc:{fl['disc']}", "recorded_on")

    return {"nodes": nodes, "edges": edges, "films_dir": str(films_dir) if films_dir else "", "ambiguous_fns": sorted(ambiguous_fns)}


def compute_gaps(graph):
    """Computes the five required gap lists using confirmed ('yes') edges only."""
    nodes, edges = graph["nodes"], graph["edges"]
    adj = collections.defaultdict(list)
    shown_by = collections.defaultdict(list)
    for e in edges:
        if e["sure"] != "yes": continue
        if nodes[e["dst"]]["kind"] in ("test", "errands", "source", "model"): shown_by[e["src"]].append(e["rel"])
        # Ignore commit 'changed' edges for reachability from laws.
        adj[e["src"]].append((e["dst"], e["rel"]))
        adj[e["dst"]].append((e["src"], e["rel"]))

    wishes_without_law = []
    wishes_without_design = []
    wishes_without_formal = []
    wishes_lacking = []
    wishes_unaccepted = []
    laws_without_test = []
    laws_in_part = []
    tests_without_law = []

    for nid, n in sorted(nodes.items()):
        if n["kind"] == "wish":
            if not any(nodes[dst]["kind"] == "law" for dst, _ in adj[nid]):
                wishes_without_law.append(nid)
            if not n["meta"].get("design"):
                wishes_without_design.append(nid)
            if not n["meta"].get("formal_models") and not n["meta"].get("no_model"):
                wishes_without_formal.append(nid)
            if any(kind == "Nothing yet" for kind, _ in n["meta"].get("words", ())) or not any(e[0] for e in adj[nid]):
                wishes_lacking.append(nid)
            if not n["meta"].get("accepted"):
                wishes_unaccepted.append(nid)
        elif n["kind"] == "law":
            # A list that an undone or assumed law names shows nothing of it.
            shows = any(rel in ("tested_by", "verified_by") for rel in shown_by[nid])
            if n["meta"].get("law_kind") in ("undone", "assumed") or not shows:
                laws_without_test.append(nid)
            elif n["meta"].get("not_asked"):
                laws_in_part.append(nid)
        elif n["kind"] == "test" and not n["meta"].get("ignored"):
            if not any(nodes[dst]["kind"] in ("law", "wish") and rel != "ignored_test" for dst, rel in adj[nid]):
                tests_without_law.append(nid)

    # Source files reachable from any law through non-commit confirmed edges (<= 2 hops).
    reached_sources = set()
    law_ids = [nid for nid, n in nodes.items() if n["kind"] == "law"]
    allowed_kinds = {"law", "test", "model", "fault", "format", "source", "doc", "errands"}
    for lid in law_ids:
        frontier = {lid}
        seen = {lid}
        for _ in range(2):
            nxt = set()
            for u in frontier:
                for v, rel in adj[u]:
                    if rel in ("changed", "ignored_test", "related_law"): continue
                    if nodes[v]["kind"] not in allowed_kinds: continue
                    if nodes[v]["kind"] == "source":
                        reached_sources.add(v)
                    if v not in seen:
                        seen.add(v)
                        nxt.add(v)
            frontier = nxt
    sources_unreached = sorted(
        nid for nid, n in nodes.items() if n["kind"] == "source" and nid not in reached_sources
    )

    return {
        "wishes_lacking": wishes_lacking,
        "wishes_without_law": wishes_without_law,
        "wishes_without_design": wishes_without_design,
        "wishes_without_formal": wishes_without_formal,
        "laws_without_test": laws_without_test,
        "laws_in_part": laws_in_part,
        "tests_without_law": tests_without_law,
        "sources_unreached": sources_unreached,
        "wishes_unaccepted": wishes_unaccepted,
    }


# Why something has no law, by where it lies and what it is called; the first that fits. What the game does stands first: that is where a law may be missing.
TEST_CAUSES = ("game", "damage", "fault", "convert", "tool")
SOURCE_CAUSES = ("game", "beside", "console", "convert", "tool")
OF_TOOLS = re.compile(r"^(?:tools/|runtime/bench/|converter/crates/(?:kilnlight|roomtool|storytool|survey|playcheck|corecheck|storycheck)/)|/(?:main|build)\.rs$|/examples/")
OF_DAMAGE = re.compile(r"damage|refused|harm|each_fault|_checked$|headers_that_lie|is_named$")


def why_no_law(graph, gaps):
    """The tests and the source files without a law, by cause: {"tests": {cause: [...]}, "sources": {cause: [...]}}, what matters first."""
    nodes, by = graph["nodes"], collections.defaultdict(collections.Counter)
    beside = collections.defaultdict(set)  # laws that other tests of the same file ask for
    for e in graph["edges"]:
        by[e["rel"]][e["dst"]] += 1
        for t, law in ((e["src"], e["dst"]), (e["dst"], e["src"])):
            if e["rel"] in ("checks_law", "tested_by") and nodes[t]["kind"] == "test" and nodes[law]["kind"] == "law":
                beside[nodes[t]["meta"]["path"]].add(law)
    tests, sources = {c: [] for c in TEST_CAUSES}, {c: [] for c in SOURCE_CAUSES}
    for t in gaps["tests_without_law"]:
        path = nodes[t]["meta"]["path"]
        if path.startswith("tools/") or re.match(r"converter/crates/(?:kilnlight|roomtool|storytool|survey)/", path): cause = "tool"
        elif by["caught_by"][t]: cause = "fault"
        elif OF_DAMAGE.search(nodes[t]["title"]): cause = "damage"
        elif re.match(r"converter/crates/(?:playcheck|corecheck|storycheck)/tests/", path): cause = "game"
        else: cause = "convert"
        tests[cause].append(t)
    lacking = set(gaps["sources_unreached"])
    for f in gaps["sources_unreached"]:
        path = nodes[f]["meta"]["path"]
        twins = [f"source:{path.rpartition('.')[0]}{end}" for end in (".cpp", ".c", ".h")]
        if OF_TOOLS.search(path): cause = "tool"
        elif path.startswith(("runtime/ee/", "runtime/iop/")): cause = "console"
        elif not path.startswith("runtime/"): cause = "convert"
        else: cause = "beside" if any(t in nodes and t != f and t not in lacking for t in twins) else "game"
        sources[cause].append(f)
    for files in sources.values(): files.sort(key=lambda f: (-by["changed"][f], f))
    return {"tests": tests, "sources": sources, "beside": {p: sorted(laws, key=_law_order) for p, laws in beside.items()}, "changed": by["changed"]}


def _law_order(nid):
    return [int(x) for x in nid.rpartition(":")[2].split(".")]


def _resolve_query(query, graph):
    """Finds matching node IDs for any user query (ID, path, name, SHA prefix, line ref)."""
    nodes = graph["nodes"]
    q = query.strip().replace("\\", "/")
    ql = q.lower()
    if q in nodes: return [q]
    # Direct prefixed/common forms.
    if re.fullmatch(r"req-\d+", ql):
        nid = f"wish:{q.upper()}"
        if nid in nodes: return [nid]
    if m := re.fullmatch(r"(?:law[:\s]+)?(\d+(?:\.\d+)?)", ql):
        nid = f"law:{m[1]}"
        if nid in nodes: return [nid]
    if m := re.fullmatch(r"(?:fault:|docs/)?bugs(?:\.md)?:(\d+)", ql):
        nid = f"fault:docs/bugs.md:{m[1]}"
        if nid in nodes: return [nid]
    for kind in ("source", "format", "doc", "model", "errands"):
        if f"{kind}:{q}" in nodes: return [f"{kind}:{q}"]
    # Commit SHA prefix.
    if re.fullmatch(r"[0-9a-f]{6,40}", ql):
        hits = [nid for nid, n in nodes.items() if n["kind"] == "commit" and n["meta"]["sha"].startswith(ql)]
        if hits: return hits
    # Exact basename or test function name.
    exact = []
    for nid, n in nodes.items():
        if n["kind"] == "test" and n["title"] == q: exact.append(nid)
        elif n["kind"] in ("source", "format", "doc", "model", "errands", "film"):
            if pathlib.PurePosixPath(n["meta"].get("path", n["title"])).name == q or n["title"] == q:
                exact.append(nid)
        elif n["kind"] == "disc" and n["meta"]["sha"].lower().startswith(ql):
            exact.append(nid)
    if exact: return sorted(exact)
    # Fallback substring match (capped).
    sub = [nid for nid, n in nodes.items() if ql in nid.lower() or ql in n["title"].lower()]
    return sorted(sub)[:15]


def _print_node_links(nid, graph):
    nodes, edges = graph["nodes"], graph["edges"]
    n = nodes[nid]
    print(f"{n['kind'].upper()}: {nid} — {n['title']}")
    if n["meta"]:
        info = ", ".join(f"{k}={v}" for k, v in n["meta"].items() if v not in ("", None, []) and k != "evidence")
        if info: print(f"  Info: {info}")
    out_sure, in_sure = collections.defaultdict(list), collections.defaultdict(list)
    out_maybe, in_maybe = collections.defaultdict(list), collections.defaultdict(list)
    for e in edges:
        if e["src"] == nid:
            (out_sure if e["sure"] == "yes" else out_maybe)[nodes[e["dst"]]["kind"]].append((e["dst"], e["rel"]))
        elif e["dst"] == nid:
            (in_sure if e["sure"] == "yes" else in_maybe)[nodes[e["src"]]["kind"]].append((e["src"], e["rel"]))
    def dump(label, bucket):
        if not bucket: return
        print(f"  {label}:")
        for kind in sorted(bucket):
            vals = bucket[kind]
            shown = ", ".join(f"{tid} ({rel})" for tid, rel in vals[:20])
            more = f" (+{len(vals) - 20} more)" if len(vals) > 20 else ""
            print(f"    [{kind}] {len(vals)}: {shown}{more}")
    dump("Links out", out_sure)
    dump("Links in", in_sure)
    dump("Perhaps (out)", out_maybe)
    dump("Perhaps (in)", in_maybe)
    if not (out_sure or in_sure or out_maybe or in_maybe):
        print("  Links: none")


def reverse_lookup(target_arg, root=ROOT):
    root_res = pathlib.Path(root).resolve()
    path = pathlib.Path(target_arg)
    if not path.is_absolute(): path = root_res / path
    # Keep classic detailed file lookup for source files (and missing file errors when given a path with /).
    if path.is_file():
        path = path.resolve()
        try:
            rel = path.relative_to(root_res).as_posix()
        except ValueError:
            print(f"WRONG: file is outside repository root: {target_arg}")
            return False
        if path.suffix in SOURCE_SUFFIXES and not rel.startswith("proofs/"):
            return _reverse_lookup_file(rel, path, root_res)
        graph = build_graph(root_res)
        hits = _resolve_query(rel, graph)
        if not hits:
            print(f"WRONG: artifact not indexed: {rel}")
            return False
        for nid in hits: _print_node_links(nid, graph)
        return True

    # Non-file query: try graph lookup across all artifact kinds.
    graph = build_graph(root_res)
    hits = _resolve_query(target_arg, graph)
    if not hits:
        print(f"WRONG: file not found: {target_arg}")
        return False
    for nid in hits: _print_node_links(nid, graph)
    print("What trace.py cannot see:")
    print("  - wrappers, shims or renamed calls (for example core_*, law_*, play_* or shim_laws.cpp)")
    print("  - indirect calls through function pointers, tables, macros, templates or cross-crate FFI")
    print("  - short, overloaded or shared names (marked 'perhaps' or skipped)")
    print("  - whether a matching test actually asserts the law or fault")
    return True


def _reverse_lookup_file(rel, path, root_res):
    base = pathlib.PurePosixPath(rel).name
    unique = _is_unique_basename(root_res, rel)
    needles = [rel, base] if unique else [rel]
    needle_re = re.compile(r"(?<![/\w.-])(?:" + "|".join(re.escape(n) for n in needles) + r")(?![\w.-])")

    summary, bodies, _, _, _ = parse_invariants((root_res / "docs/invariants.md").read_text(encoding="utf-8"))
    tests, asked = check_bugs.there(root_res)
    check_py = (root_res / "tools/check.py").read_text(encoding="utf-8") if (root_res / "tools/check.py").exists() else ""

    laws_naming = []
    test_to_laws = collections.defaultdict(list)
    for num, row in summary.items():
        body = bodies.get(num, "")
        _, kind, shown = check_law(num, row, body, root_res, tests, asked, check_py)
        if needle_re.search(row["claim"] + "\n" + row["status"] + "\n" + body):
            laws_naming.append(num)
        if kind != "undone":
            for s in shown:
                _, _, own = s.rpartition("::")
                test_to_laws[own].append(num)

    bugs_path = root_res / "docs/bugs.md"
    faults_naming = []
    test_to_faults = collections.defaultdict(list)
    if bugs_path.exists():
        for lineno, what, state in check_bugs.rows(bugs_path.read_text(encoding="utf-8")):
            if needle_re.search(what + " " + state):
                faults_naming.append((lineno, what[:90]))
            if m := re.search(r"\bTest:\s*(.*)$", state):
                for tok in re.findall(r"`([^`]+)`", m[1]):
                    _, _, own = tok.rpartition("::")
                    test_to_faults[own].append((lineno, what[:70]))

    funcs, skipped = _extract_functions(path)
    fn_hits = collections.defaultdict(list)
    fn_mentions = collections.defaultdict(list)
    matched_tests = set()
    if funcs:
        alt = "|".join(re.escape(f) for f in funcs)
        call_re = re.compile(r"\b(" + alt + r")\s*\(")
        word_re = re.compile(r"\b(" + alt + r")\b")
        for tf in _test_files(root_res):
            raw = tf.read_text(encoding="utf-8", errors="replace")
            code = _strip_comments_for_calls(raw, tf.suffix)
            called = sorted(set(call_re.findall(code)))
            mentioned = sorted(set(word_re.findall(code)) - set(called))
            if not called and not mentioned: continue
            trel = tf.relative_to(root_res).as_posix()
            tdefs = [n for _, n in FN_DEF_RS.findall(raw)] if tf.suffix == ".rs" else FN_DEF_PY.findall(raw)
            for name in called:
                fn_hits[name].append(trel)
            for name in mentioned:
                fn_mentions[name].append(trel)
            if called:
                matched_tests.update(tdefs)

    # Wishes naming this file directly or via a linked law.
    req_path = root_res / "docs/requirements.md"
    wishes_hit = set()
    if req_path.is_file():
        reqs = parse_requirements(req_path.read_text(encoding="utf-8"))[0]
        law_set = set(laws_naming) | {l for t in matched_tests for l in test_to_laws.get(t, ())}
        for rid, r in reqs.items():
            if rel in r["evidence"] or law_set.intersection(r["laws"]):
                wishes_hit.add(rid)

    print(f"File: {rel}" + ("" if unique else f" (basename '{base}' is not unique; matched full path only)"))
    print(f"Wishes reaching this file ({len(wishes_hit)}): {', '.join(sorted(wishes_hit)) if wishes_hit else 'none'}")
    print(f"Laws naming this file ({len(laws_naming)}): {', '.join(laws_naming) if laws_naming else 'none'}")
    print(f"Faults naming this file ({len(faults_naming)}):")
    for lineno, what in faults_naming: print(f"  docs/bugs.md:{lineno}: {what}")
    if not faults_naming: print("  none")

    print(f"Functions found ({len(funcs)}):")
    if not funcs: print("  none")
    for fn in funcs:
        hits = fn_hits.get(fn, [])
        mentions = fn_mentions.get(fn, [])
        tag = " [perhaps: shared name]" if fn.lower() in AMBIGUOUS_NAMES or len(fn) < 5 else ""
        if hits:
            print(f"  {fn}: called in {', '.join(hits)}{tag}")
        elif mentions:
            more = f" (+{len(mentions) - 4} more)" if len(mentions) > 4 else ""
            print(f"  {fn}: mentioned (not called) in {', '.join(mentions[:4])}{more}{tag}")
        else:
            print(f"  {fn}: no direct reference in test files{tag}")

    linked_laws = sorted({l for t in matched_tests for l in test_to_laws.get(t, ())})
    linked_faults = sorted({(ln, w) for t in matched_tests for ln, w in test_to_faults.get(t, ())})
    print(f"Laws linked to those test files ({len(linked_laws)}): {', '.join(linked_laws) if linked_laws else 'none'}")
    print(f"Faults linked to those test files ({len(linked_faults)}):")
    for ln, w in linked_faults[:20]: print(f"  docs/bugs.md:{ln}: {w}")
    if len(linked_faults) > 20: print(f"  ... and {len(linked_faults) - 20} more")
    if not linked_faults: print("  none")

    if skipped:
        print(f"Skipped short or control names: {', '.join(skipped)}")

    print("What trace.py cannot see:")
    print("  - wrappers, shims or renamed calls (for example core_*, law_*, play_* or shim_laws.cpp)")
    print("  - indirect calls through function pointers, tables, macros, templates or cross-crate FFI")
    print("  - short, overloaded or inlined names, and callers that reach the file without naming a function")
    print("  - console-only code in runtime/ee/ and checks run only in PCSX2 or by hand")
    print("  - #[ignore] tests (excluded from active coverage)")
    print("  - whether a matching test actually asserts the law or fault")
    return True


def _git_head_short(root):
    try:
        return subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=root, capture_output=True, text=True, check=True).stdout.strip()
    except Exception:
        return "unknown"


def numbers(graph):
    """One way to count: links between things; which commit changed which file is counted by itself."""
    edges = graph["edges"]
    changed = sum(e["rel"] == "changed" for e in edges)
    sure = sum(e["sure"] == "yes" for e in edges) - changed
    return f"{len(graph['nodes'])} things | {sure} sure links | {len(edges) - sure - changed} perhaps | {changed} times a commit changed a file"


def print_strangers(own, graph):
    """Wishes that stand in one of the two lists only."""
    here = {nid[5:] for nid, n in graph["nodes"].items() if n["kind"] == "wish"}
    for rid in sorted(set(own) - here): print(f"NOTE {rid} is in the list beside the repository and has no row in docs/requirements.md")
    for rid in sorted(here - set(own)): print(f"NOTE {rid} has a row in docs/requirements.md and is not in the list beside the repository")


def in_english(page):
    """The template with the words of trace.en in place of the author's."""
    for line in (TOOLS / "trace.en").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"): continue
        theirs, _, ours = (line + " ").partition(" = ")
        if theirs not in page: raise ValueError(f"trace.html does not say: {theirs}")
        if any((theirs.count(q) - ours.count(q)) % 2 for q in "'`"): raise ValueError(f"a quotation mark too many or too few ends a string of the page: {ours}")
        page = page.replace(theirs, ours[:-1])
    return page


def write_page(out_path=None, root=ROOT, owners=False):
    """Writes one page with everything in it: in English, or in Vietnamese with the list and the films that lie beside the repository."""
    root = pathlib.Path(root).resolve()
    out = pathlib.Path(out_path) if out_path else root / "build/trace/index.html"
    if not out.is_absolute(): out = root / out
    out.parent.mkdir(parents=True, exist_ok=True)

    began = time.monotonic()
    graph = build_graph(root, include_local_films=owners)
    head = _git_head_short(root)
    stamp = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")

    own = _local_wishes(root) if owners else {}
    for nid, n in graph["nodes"].items():
        n["meta"].pop("evidence", None)
        if n["kind"] == "wish" and nid[5:] in own:
            wish, state, word, section = own[nid[5:]]
            n["meta"].update(vi=wish, vi_state=state, accept_word=word, section_vi=section, accepted=word.lower().startswith("được"))
    gaps = compute_gaps(graph)
    vietnamese, english = translated(root, to_translate(graph, gaps)) if owners else ({}, [])
    id_list = sorted(graph["nodes"])
    id_idx = {nid: i for i, nid in enumerate(id_list)}
    payload = {
        "head": head, "stamp": stamp, "films": bool(graph["films_dir"]), "ownList": bool(own), "kinds": KIND_LABELS_VI if owners else KIND_LABELS, "vi": vietnamese,
        "nodes": [graph["nodes"][nid] for nid in id_list],
        "edges": [[id_idx[e["src"]], id_idx[e["dst"]], e["rel"], int(e["sure"] == "yes")] for e in graph["edges"]],
        "gaps": gaps, "why": why_no_law(graph, gaps),
    }
    data_json = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    page_html = (TOOLS / "trace.html").read_text(encoding="utf-8")
    page_html = (page_html if owners else in_english(page_html)).replace("/*DATA*/", data_json)
    out.write_text(page_html, encoding="utf-8")
    elapsed = time.monotonic() - began
    print(f"Wrote {out} ({out.stat().st_size:,} B) | films={'yes' if graph['films_dir'] else 'no'} | own list={'yes' if own else 'no'} | {elapsed:.2f} s")
    print(f"  {numbers(graph)}")
    for k, v in gaps.items(): print(f"  gap {k}: {len(v)}")
    if english: print(f"  in English still: {', '.join(english)} (python tools/trace.py vi)")
    if own: print_strangers(own, graph)
    return True


def main(args=None):
    args = sys.argv[1:] if args is None else args
    if args and args[0] == "page":
        owners, rest = args[1:2] == ["vi"], [a for a in args[1:] if a != "vi"]
        if len(rest) > 1:
            print(__doc__.strip())
            return False
        return write_page(rest[0] if rest else None, ROOT, owners)
    if args == ["vi"]:
        graph = build_graph(ROOT, include_git=False, include_local_films=False)
        text = to_translate(graph, compute_gaps(graph))
        for k in translated(ROOT, text)[1]: print(f"{k} {_mark(text[k])} | {text[k]}")
        return True
    if len(args) == 1 and args != ["laws"]:
        return reverse_lookup(args[0], ROOT)
    if args and args != ["laws"]:
        print(__doc__.strip())
        return False
    began = time.monotonic()
    bad, report, counts, ref_count = check_all(ROOT)
    for num, kind, shown in report if args else ():
        print(f"  {num:6} {kind:14} {', '.join(shown)}")
    for err in bad:
        print(f"WRONG {err}")
    elapsed = time.monotonic() - began
    active = counts["tested"] + counts["measured"] + counts["proved+tested"]
    print(f"{len(report)} laws | {active} with test/program | {counts['proved']} proved only | {counts['assumed']} assumed | {counts['undone']} undone | {ref_count} law refs | {elapsed:.2f} s")
    req_path = ROOT / "docs/requirements.md"
    if req_path.is_file():
        reqs = parse_requirements(req_path.read_text(encoding="utf-8"))[0]
        no_law = sum(not r["laws"] for r in reqs.values())
        no_design = sum(not r["design"] for r in reqs.values())
        no_formal = sum(not r["formal_models"] and not r["no_model"] for r in reqs.values())
        print(f"{len(reqs)} wishes | {no_law} without law | {no_design} without design | {no_formal} without formal")
    return not bad


if __name__ == "__main__": sys.exit(0 if main() else 1)
