"""Whoever opens a folder finds a page that says what it is, and no link between the pages leads nowhere."""
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES = ROOT / "converter" / "crates"
PARTS = ("converter", "docs", "format", "fuzz", "proofs", "runtime", "tools")


def tracked(*what):
    """Also what is new and not ignored, so that the page is asked for before the commit."""
    out = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "--", *what], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True).stdout
    return [f for f in out.splitlines() if (ROOT / f).exists()]


def crates():
    return sorted(Path(f).parent.name for f in tracked("converter/crates/*/Cargo.toml"))


def links(text):
    """The links of a page to files, without those in examples of code."""
    text = re.sub(r"```.*?```|`[^`\n]*`(?!\]\()", "", text, flags=re.S)
    return [m for m in re.findall(r"\]\(([^)\s]+)\)", text) if not re.match(r"[a-z]+:|#", m)]


def within(text):
    """The places in the page itself that its links go to."""
    return re.findall(r"\]\(#([^)\s]+)\)", re.sub(r"```.*?```|`[^`\n]*`(?!\]\()", "", text, flags=re.S))


def headings(text):
    """As GitHub names them."""
    found = re.findall(r"^#+ (.+)$", re.sub(r"```.*?```", "", text, flags=re.S), re.M)
    return {re.sub(r"[^\w\- ]", "", re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", h)).strip().lower().replace(" ", "-") for h in found}


BAR = re.compile(r"(?<!\\)\|")
RULE = re.compile(r"\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*")
ITEM = re.compile(r"\s*([-*+]|\d+[.)])\s")
TAG = re.compile(r"""(?<!\\)</?([a-z][a-z0-9-]*)(\s+[a-z_:][\w.:-]*(\s*=\s*("[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*\s*/?>""", re.I)
# What GitHub lets through; any other word between < and > is taken for a tag and is gone.
TAGS = set("""a abbr b bdo blockquote br caption cite code dd del details dfn div dl dt em figcaption figure h1 h2 h3 h4 h5 h6 hr i img ins kbd li mark ol p
picture pre q rp rt ruby s samp small source span strike strong sub summary sup table tbody td tfoot th thead time tr tt ul var wbr""".split())


def cells(row):
    """How many GitHub makes of it: each | parts two, in code as well, unless a backslash stands before it."""
    return len(BAR.split(re.sub(r"^\||(?<!\\)\|$", "", row.strip())))


def without_blocks_of_code(lines):
    """The lines, those in blocks of code made empty; and the number of a fence that is never closed."""
    out, fence, began, listed, before = [], "", 0, False, ""
    for number, line in enumerate(lines, 1):
        mark = re.match(r"\s*(`{3,}(?=[^`]*$)|~{3,})(.*)", line)
        if fence:
            if mark and mark[1].startswith(fence) and not mark[2].strip():
                fence = ""
            line = ""
        elif mark:
            fence, began, line = mark[1], number, ""
        elif line.startswith("    ") and not before and not listed:
            out.append("")
            continue
        elif line.strip():
            listed = bool(ITEM.match(line)) or listed and not line.startswith("#") and (bool(before) or line.startswith(" "))
        out.append(line)
        before = line.strip()
    return out, began if fence else 0


def text_of(piece):
    """Without the code between backquotes and without comments; the line ends stay."""
    return re.sub(r"<!--.*?-->|(?<![`\\])(`+)(?!`)(.+?)(?<!`)\1(?!`)", lambda m: "'" + "\n" * m[0].count("\n"), piece, flags=re.S)


def not_shown(page):
    """(line, what) of each place that GitHub shows otherwise than it is written. Only what is certain: no rules of style."""
    lines, open_fence = without_blocks_of_code(page.split("\n"))
    lines = re.sub(r"^ {0,3}<!--.*?-->", lambda m: "\n" * m[0].count("\n"), "\n".join(lines), flags=re.S | re.M).split("\n")
    bad = [(open_fence, "a block of code that is never closed: the rest of the page is code")] if open_fence else []
    pieces, width, new, counted = [], 0, True, False
    for number, line in enumerate(lines, 1):
        below = lines[number] if number < len(lines) else ""
        if not line.strip():
            width, new = 0, True
            continue
        if not width and "|" in line and "|" in below and RULE.fullmatch(below):
            width = cells(below)
        if width:
            if cells(line) != width:
                bad.append((number, f"{cells(line)} cells in a table of {width}: a | in code is written \\|, and a blank line ends a table"))
            pieces += [(number, c) for c in (BAR.split(line) if cells(line) == width else [line])]
            new = True
            continue
        if re.match(r" {0,3}\|", line):
            bad.append((number, "a row outside any table: a blank line or a sentence has cut it off, or the table has no head"))
        if re.match(r" {0,3}##+\w", line):
            bad.append((number, "a heading without a space after its #"))
        item = ITEM.match(line)
        if item and not new and item[1][0].isdigit() and item[1][:-1] != "1" and not counted:
            item = None  # a number at the start of a line within a sentence begins no list, unless it is 1
        if item:
            counted = item[1][0].isdigit()
        if new or item or line.startswith("#"):
            pieces.append((number, line))
        else:
            pieces[-1] = (pieces[-1][0], pieces[-1][1] + "\n" + line)
        new = line.startswith("#")
    for number, piece in pieces:
        text = text_of(piece)
        found = [(m.start(), f"{m[0]} is taken for a tag and not shown: put it in backquotes") for m in TAG.finditer(text) if m[1].lower() not in TAGS]
        found += [(m.start(), "a backquote without its other one") for m in re.finditer(r"(?<!\\)`+", text)]
        found += [(m.start(), f"the stars of {m[0]} are not shown: put it in backquotes") for m in re.finditer(r"\b\w+\*\w[^*\s]*\*\w+", text)]
        bad += [(number + text[:at].count("\n"), what) for at, what in found]
    return sorted(bad)


def test_every_part_and_every_crate_says_what_it_is():
    assert len(crates()) > 20
    without = [p for p in PARTS if not (ROOT / p / "README.md").exists()] + [c for c in crates() if not (CRATES / c / "README.md").exists()]
    assert not without, f"no README.md in {without}"


def test_the_list_of_crates_has_them_all():
    page = (ROOT / "converter" / "README.md").read_text(encoding="utf-8")
    named = re.findall(r"^\| \[(\w+)\]\(crates/(\w+)\) \|", page, re.M)
    assert all(a == b for a, b in named)
    assert sorted(a for a, _ in named) == crates()


def test_the_list_of_formats_has_them_all():
    page = (ROOT / "format" / "README.md").read_text(encoding="utf-8")
    assert sorted(re.findall(r"^\| \[([\w.]+)\]\(\1\) \|", page, re.M)) == sorted(Path(f).name for f in tracked("format/*.md") if not f.endswith("README.md"))


def test_no_link_leads_nowhere():
    bad = []
    for page in tracked("*.md"):
        if page.startswith(("third_party/", ".archive/")):
            continue
        for link in links((ROOT / page).read_text(encoding="utf-8")):
            to, _, place = link.partition("#")
            goal = (ROOT / page).parent / to
            if not goal.exists():
                bad.append(f"{page}: {link}")
            elif place and goal.suffix == ".md" and place not in headings(goal.read_text(encoding="utf-8")):
                bad.append(f"{page}: {link}: no such heading")
    assert not bad, "\n".join(bad)


def test_every_page_is_shown_as_it_is_written():
    pages = [p for p in tracked("*.md") if not p.startswith("third_party/")]
    assert len(pages) > 50
    bad = [f"{page}:{number}: {what}" for page in pages for number, what in not_shown((ROOT / page).read_text(encoding="utf-8"))]
    assert not bad, f"{len(bad)} places:\n" + "\n".join(bad)


def test_no_link_within_a_page_leads_nowhere():
    bad = []
    for page in tracked("*.md"):
        if not page.startswith("third_party/"):
            text = (ROOT / page).read_text(encoding="utf-8")
            bad += [f"{page}: #{place}: no such heading" for place in within(text) if place not in headings(text)]
    assert not bad, "\n".join(bad)


def test_what_is_looked_for_is_seen():
    assert links("[a](b.md) `[c](d.md)` [`e`](f.md#g) [h](https://i.j)\n```\n[k](l.md)\n```") == ["b.md", "f.md#g"]
    assert headings("# What is on the disc\n## People, and `heads`\n") == {"what-is-on-the-disc", "people-and-heads"}


def test_what_is_not_shown_is_seen():
    """Each kind of fault in a page of its own, and the line it is found in."""
    table = "| a | b |\n|---|---|\n| c | d |\n"
    for page, number, what in (
        (table + "\n| e | f |\n", 5, "outside any table"),
        (table + "\nThese two are newer:\n\n| e | f |\n", 7, "outside any table"),
        ("| a | b |\n| c | d |\n", 1, "outside any table"),
        (table + "| e |\n", 4, "1 cells in a table of 2"),
        (table + "| `e || f` | g |\n", 4, "4 cells in a table of 2"),
        (table + "A sentence right below.\n", 4, "1 cells in a table of 2"),
        ("- x\n\n    | a | b |\n    |---|---|\n    | c |\n", 5, "1 cells in a table of 2"),
        ("| a | b | c |\n|---|---|\n| d | e |\n", 1, "3 cells in a table of 2"),
        ("a `b`\nand <install folder>\n", 2, "<install folder> is taken for a tag"),
        (table + "| <id> | `<id>` |\n", 4, "<id> is taken for a tag"),
        ("one\n```\ntwo\n", 2, "never closed"),
        ("one `two\nthree\n\n`four`\n", 1, "without its other one"),
        ("- one `two\n- three` four\n", 1, "without its other one"),
        ("| a | b |\n|---|---|\n| `c | d` |\n", 3, "without its other one"),
        ("one\n\n##Two\n", 3, "without a space"),
        ("one is 2*3*4\n", 1, "the stars of 2*3*4"),
    ):
        found = not_shown(page)
        assert found and found[0][0] == number and what in found[0][1], (page, found)
    assert not not_shown(table + "| `e \\|\\| f` | `<id>`, 2 * 3 * 4 |\n\nA *word*, a **word**, `a\nb`, ``c ` d``, <br> and \\<id>; x < y > z.\n\n    cat <file> | sort\n    | a row in code |\n\n```\n| e |\n##f `\n```\n")
    assert not not_shown("- one\n\n    | a | b |\n    |---|---|\n    | c | d |\n\n  more `of` it\n<!-- | no row | <of> `any -->\n#213 is a number\n")
    assert not not_shown("- it is `max(5,\n  0) - 1` and ends with `<!-- x: <sha> -->`, which\n  says <!-- <nothing> --> more\n")
    assert within("[a](#b) `[c](#d)` [e](f.md#g)") == ["b"]
