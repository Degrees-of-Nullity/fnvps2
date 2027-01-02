#!/usr/bin/env python3
"""Looks at what will be read by everybody: the form of commit messages, and that nothing private is in them, in a pull request or in the files.

    python tools/check_messages.py FILE            the message that is about to be committed (tools/hooks/commit-msg)
    python tools/check_messages.py A..B            the messages of all commits of a range
    python tools/check_messages.py --pull-request  a title and a text, from the variables TITLE and BODY (.github/workflows/messages.yml)
    python tools/check_messages.py --files         every file that git tracks; only for private things

The form is that of conventionalcommits.org: `fix(converter): what is right now`. AGENTS.md says what is private.
"""
import os, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
TYPES = ("feat", "fix", "docs", "refactor", "perf", "test", "build", "ci", "chore", "style", "revert")
FIRST = re.compile(rf"(?:{'|'.join(TYPES)})(?:\([a-z0-9-]+\))?!?: \S")
BY_GIT = re.compile(r'Merge |Revert "|fixup! |squash! ')
LONGEST = 100
PRIVATE = {
    "a link to a talk with an assistant": r"(?:claude\.ai|chatgpt\.com|chat\.openai\.com|gemini\.google\.com|grok\.com|chat\.z\.ai)/(?:code/|chat|share|c/|app/|g/|s/)\S*|^Claude-Session:.*"
                                          r"|(?:jules|antigravity)\.google(?:\.com)?/(?!docs\b|blog\b)\w\S*",
    "somebody's mail address": r"\b[\w.+-]+@(?!(?:[\w-]+\.)*(?:example\.\w+|noreply\.github\.com)\b)[\w-]+(?:\.[\w-]+)*\.[a-z]{2,}\b",
    "a folder of somebody's PC": r"\b[a-z]:[\\/]+users[\\/]+\w+|(?<![\w.])/(?:home|Users)/\w+",
    "a key": r"\b(?:gh[pousr]_\w{20,}|github_pat_\w{20,}|sk-[\w-]{20,}|AKIA[A-Z0-9]{16})\b",
}
PRIVATE = {what: re.compile(form, re.I | re.M) for what, form in PRIVATE.items()}
NOBODY = re.compile(r"^no-?reply@", re.I)
NOT_OURS = ("tools/licences/",)  # texts of others, which have to stay as they are


def private(text):
    """What is private in a text, each with its line."""
    return [f"line {text.count(chr(10), 0, m.start()) + 1} holds {what}: {m[0][:60]}" for what, form in PRIVATE.items() for m in form.finditer(text) if not NOBODY.match(m[0])]


def form(first):
    """What is wrong with a first line, or nothing."""
    if BY_GIT.match(first): return []
    if not FIRST.match(first): return [f'"{first[:70]}" does not begin as `fix(converter): what is right now` does; the first word is one of {", ".join(TYPES)}']
    return [f"the first line has {len(first)} letters, {LONGEST} are enough"] * (len(first) > LONGEST)


def message(text):
    """What is wrong with a whole message, without the lines that git takes out again."""
    lines = [line for line in text.split("\n# ------------------------ >8 ------------------------")[0].splitlines() if not line.startswith("#")]
    while lines and not lines[0].strip(): lines.pop(0)
    if not lines: return []  # git itself refuses it
    return form(lines[0]) + ["the second line has to be empty"] * (len(lines) > 1 and bool(lines[1].strip())) + private("\n".join(lines))


def git(*words, root=ROOT):
    return subprocess.run(["git", *words], cwd=root, capture_output=True, check=True).stdout.decode("utf-8", "replace")


def files(root=ROOT):
    wrong = []
    for name in git("ls-files", "-z", root=root).split("\0"):
        if not name or name.startswith(NOT_OURS) or not (root / name).is_file(): continue
        data = (root / name).read_bytes()
        if b"\0" not in data[:8000]: wrong += [f"{name}, {w}" for w in private(data.decode("utf-8", "replace"))]
    return wrong


def main(words):
    if len(words) != 1: sys.exit(__doc__)
    if words[0] == "--files": wrong = files()
    elif words[0] == "--pull-request":
        title, body = os.environ["TITLE"], os.environ.get("BODY", "")
        wrong = [f"the title: {w}" for w in form(title) + private(title)] + [f"the text, {w}" for w in private(body)]
    elif ".." in words[0] and not pathlib.Path(words[0]).exists():
        each = [c.partition("\n") for c in git("log", "-z", "--format=%h%n%B", words[0]).split("\0") if c]
        wrong = [f"{h}: {w}" for h, _, text in each for w in message(text)]
    else: wrong = message(pathlib.Path(words[0]).read_text(encoding="utf-8"))
    for w in wrong: print(w, file=sys.stderr)
    if wrong: print("AGENTS.md and CONTRIBUTING.md say how it should be.", file=sys.stderr)
    return 1 if wrong else 0


if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
