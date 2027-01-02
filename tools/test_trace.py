"""Tests for tools/trace.py: forward law checking, bogus references and reverse file lookup."""
import json, pathlib, re, sys

import pytest

TOOLS = pathlib.Path(__file__).resolve().parent
if str(TOOLS) not in sys.path: sys.path.insert(0, str(TOOLS))
import trace


def make_repo(tmp_path, invariants, rs_test="", extra_files=None, bugs=""):
    (tmp_path / "docs").mkdir(parents=True, exist_ok=True)
    (tmp_path / "tools").mkdir(parents=True, exist_ok=True)
    (tmp_path / "converter/crates/demo/tests").mkdir(parents=True, exist_ok=True)
    (tmp_path / "runtime/play").mkdir(parents=True, exist_ok=True)
    (tmp_path / "docs/invariants.md").write_text(invariants, encoding="utf-8")
    (tmp_path / "docs/bugs.md").write_text(bugs, encoding="utf-8")
    (tmp_path / "tools/check.py").write_text("", encoding="utf-8")
    if rs_test:
        (tmp_path / "converter/crates/demo/tests/sample.rs").write_text(rs_test, encoding="utf-8")
    for rel, content in (extra_files or {}).items():
        p = tmp_path / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content, encoding="utf-8")
    return tmp_path


BASE_RS = """
#[test]
fn real_test() {}

#[test]
fn second_test() {}

#[test]
#[ignore = "needs the game"]
fn skipped_test() {}
"""


def base_doc(rows, body=""):
    return (
        "# Laws\n\n"
        "## Summary\n"
        "| | Law | Status |\n"
        "|---|---|---|\n"
        + "\n".join(rows)
        + "\n\n## 1. First\n"
        + body
        + "\n"
    )


def test_good_laws_including_integer_and_assumed_and_undone(tmp_path):
    doc = base_doc([
        "| 1.1 | Holds by test | TESTED. Test: `real_test` |",
        "| 1.2 | Holds by proof | PROVED |",
        "| 1.3 | Assumed claim | ASSUMED |",
        "| 1.4 | Deferred claim | undone: needs game files |",
        "| 5 | Integer law | PROVED; TESTED. Test: `second_test` |",
        "| 1.5 | Measured list | MEASURED. Test: `tools/a.errands` |",
    ], "**1.2 Holds by proof.** Because every step preserves the invariant and stops strictly within the fixed bound.\n"
       "**1.3 Assumed.** The console's memory answers as the emulator's source describes it.\n")
    doc += "\n## 5. Rays\nBecause the walk checks every cell along the line in increasing order of distance.\n"
    repo = make_repo(tmp_path, doc, BASE_RS, {"tools/a.errands": "step\n"})
    bad, report, counts, _ = trace.check_all(repo)
    assert bad == []
    assert len(report) == 6
    assert counts["undone"] == 1
    assert counts["assumed"] == 1
    assert counts["proved"] == 1
    assert counts["proved+tested"] == 1


def test_typo_in_test_name_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | TESTED. Test: `real_test`, `second_tes` |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("there is no test second_tes" in e for e in bad)


def test_deleted_test_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | TESTED. Test: `gone_test` |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("there is no test gone_test" in e for e in bad)


def test_ignored_test_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | TESTED. Test: `skipped_test` |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("ignore" in e for e in bad)


def test_body_heading_without_summary_row_fails(tmp_path):
    doc = base_doc(
        ["| 1.1 | Claim | TESTED. Test: `real_test` |"],
        "**1.2 Missing row.** Explanation text.\n",
    )
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("law 1.2 has a body heading but no row in Summary" in e for e in bad)


def test_duplicate_summary_row_fails(tmp_path):
    doc = base_doc([
        "| 1.1 | Claim | TESTED. Test: `real_test` |",
        "| 1.1 | Duplicate | TESTED. Test: `real_test` |",
    ])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("duplicate Summary row for law 1.1" in e for e in bad)


def test_nonexistent_law_reference_in_code_or_docs_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | TESTED. Test: `real_test` |"])
    bad_a, bad_b = f"{99}.{3}", f"{1}.{9}"
    repo = make_repo(
        tmp_path,
        doc,
        BASE_RS,
        {"runtime/play/a.cpp": f"// breaks law {bad_a} and law {bad_b}\n"},
    )
    bad, *_ = trace.check_all(repo)
    assert any(f"law {bad_a}" in e for e in bad)
    assert any(f"law {bad_b}" in e for e in bad)


def test_proved_without_argument_or_file_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | PROVED |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("PROVED law lacks its argument or proof file" in e for e in bad)


def test_proved_with_existing_proof_file_passes(tmp_path):
    doc = base_doc(["| 1.1 | Claim | PROVED (`proofs/tla/x.tla`) |"])
    repo = make_repo(tmp_path, doc, BASE_RS, {"proofs/tla/x.tla": "---- MODULE x ----\n"})
    bad, *_ = trace.check_all(repo)
    assert bad == []


def test_measured_without_evidence_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | MEASURED for every disc |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("its row names no test" in e for e in bad)


def test_undone_without_reason_fails(tmp_path):
    doc = base_doc(["| 1.1 | Claim | undone |"])
    repo = make_repo(tmp_path, doc, BASE_RS)
    bad, *_ = trace.check_all(repo)
    assert any("without saying why" in e for e in bad)


def test_reverse_lookup_reports_laws_faults_functions_and_blind_spots(tmp_path, capsys):
    doc = base_doc(
        ["| 1.1 | Marks point right | TESTED. Test: `real_test` |"],
        "**1.1 Marks.** Lives in `runtime/play/signs.cpp`.\n",
    )
    bugs = "| What was wrong | Assumed | Found by | PCSX2 | State |\n|---|---|---|---|---|\n| Sign missed in signs.cpp | fine | test | | corrected. Test: `real_test` |\n"
    cpp = "int first_door(int x) {\n    if (x > 0) return x;\n    return 0;\n}\n"
    rs = "#[test]\nfn real_test() { let _ = first_door(1); }\n"
    repo = make_repo(tmp_path, doc, rs, {"runtime/play/signs.cpp": cpp}, bugs=bugs)
    ok = trace.reverse_lookup("runtime/play/signs.cpp", repo)
    assert ok
    out = capsys.readouterr().out
    assert "Laws naming this file (1): 1.1" in out
    assert "docs/bugs.md:3:" in out
    assert "first_door: called in converter/crates/demo/tests/sample.rs" in out
    assert "What trace.py cannot see:" in out
    assert "shim_laws.cpp" in out
    assert "if" not in out.split("Functions found")[1].split("Laws linked")[0]


def test_reverse_lookup_missing_file_fails(tmp_path, capsys):
    repo = make_repo(tmp_path, base_doc(["| 1.1 | Claim | ASSUMED |"]))
    assert not trace.reverse_lookup("runtime/play/nope.cpp", repo)
    assert "file not found" in capsys.readouterr().out


@pytest.mark.parametrize("spec, expected", [
    ("11.4 to 11.6", ["11.4", "11.5", "11.6"]),
    ("15.1, 15.2", ["15.1", "15.2"]),
    ("laws 19 and 20", ["19", "20"]),
])
def test_expand_laws(spec, expected):
    assert trace.expand_laws(spec) == expected


def test_requirements_validation_catches_bad_law_dup_and_missing_path(tmp_path, monkeypatch):
    monkeypatch.setattr(trace, "DESIGN_GRACE", frozenset(), raising=False)
    monkeypatch.setattr(trace, "FORMAL_GRACE", frozenset(), raising=False)
    doc = base_doc(["| 1.1 | Holds | TESTED. Test: `real_test` |"])
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | First wish. | 2026-12-24 | on disc | no | 1.1, 9.9 | `docs/design.md` | No model: unit tested directly | `tools/nope.errands` |\n"
        "| REQ-01 | Duplicate wish. | 2026-12-24 | on disc | no | none | `docs/design.md` | No model: unit tested directly | |\n"
        "| REQ-02 | Workflow wish. | 2026-12-25 | present | yes | none | `docs/design.md` | No model: unit tested directly | |\n"
        "| REQ-03 | Sharp things. | 2026-12-25 | present | no | none | `docs/design.md` | No model: checked visually | By eye: beside the original's picture |\n"
        "| REQ-04 | Shown by a test. | 2026-12-25 | present | no | none | `docs/design.md` | No model: unit tested directly | `real_test`. Nothing yet: . |\n"
        "| REQ-05 | Shown by nobody's test. | 2026-12-25 | present | no | none | `docs/design.md` | No model: unit tested directly | `reel_test` |\n"
    )
    repo = make_repo(tmp_path, doc, BASE_RS, {"docs/requirements.md": reqs, "docs/design.md": "# Design\n"})
    bad, *_ = trace.check_all(repo)
    assert any("nonexistent law 9.9" in e for e in bad)
    assert any("missing path tools/nope.errands" in e for e in bad)
    assert any("duplicate requirement REQ-01" in e for e in bad)
    assert any("REQ-02 has no law and nothing that shows it" in e for e in bad)
    assert not any("REQ-03" in e for e in bad)
    assert any('REQ-04: "Nothing yet:" does not say what' in e for e in bad)
    assert any("REQ-05: there is no test reel_test" in e for e in bad)
    assert len(bad) == 6


def test_graph_all_kinds_gaps_and_ambiguous_names(tmp_path, monkeypatch):
    monkeypatch.setattr(trace, "DESIGN_GRACE", frozenset({"REQ-02"}), raising=False)
    monkeypatch.setattr(trace, "FORMAL_GRACE", frozenset({"REQ-02"}), raising=False)
    doc = base_doc(
        [
            "| 1.1 | Claim one | TESTED. Test: `real_test` |",
            "| 1.2 | Deferred | undone: waiting on hardware |",
        ],
        "**1.1 Claim.** See `runtime/play/feature.cpp`, `format/demo.md`, NVForever (`game.rs:10`).\n"
        "**1.2 Deferred.** Unrelated trailing mention `second_test`.\n",
    )
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | Covered wish. | 2026-12-24 | on disc | no | 1.1 | `docs/design.md` | `proofs/tla/Demo.tla` | `proofs/tla/Demo.tla`, `tools/demo.errands` |\n"
        "| REQ-02 | Gap wish. | 2026-12-25 | open | no | none | none | none | |\n"
    )
    bugs = "| What | Assumed | Found by | PCSX2 | State |\n|---|---|---|---|---|\n| Bug in feature.cpp | fine | test | | corrected. Test: `real_test` |\n"
    rs_test = (
        "//! Header mentions law 1.1 only for single-test guard.\n"
        "extern \"C\" {\n    fn unique_helper() -> i32;\n}\n"
        "#[test]\nfn real_test() { let _ = unique_helper(); let _ = open(); let _ = same(); let _ = between(); let _ = right(); }\n"
        "#[test]\nfn orphan_test() { let _ = right(); }\n"
        "#[test]\n#[ignore = \"needs game\"]\nfn skipped_test() {}\n"
    )
    extra = {
        "docs/requirements.md": reqs,
        "docs/design.md": "# Design\nMentions law 1.1 and `format/demo.md`.\n",
        "format/demo.md": "# Demo Format\nDescribes law 1.1.\n",
        "proofs/tla/Demo.tla": "---- MODULE Demo ----\n\\* Checks law 1.1\n",
        "tools/demo.errands": "go\n",
        "runtime/play/feature.cpp": "int unique_helper() { return 1; }\nint open() { return 0; }\nint same() { return 0; }\nint between() { return 0; }\nint right() { return 0; }\n",
        "runtime/play/unused.cpp": "int never_called_anywhere() { return 2; }\n",
        "converter/crates/other/src/game.rs": "pub fn other_fn() {}\n",
    }
    films_dir = tmp_path / "ext_films"
    sub = films_dir / "2026-12-27_0100_abcdef1_demo"
    sub.mkdir(parents=True)
    (sub / "clip.mp4").write_bytes(b"mp4")
    (sub / "THONG-TIN.txt").write_text("Đĩa: demo.iso (SHA-256 ABCDEF0123456789)\n", encoding="utf-8")
    (films_dir / "MUC-LUC.md").write_text(
        "| Giờ có tệp | Bản mã | Phim | Tốc độ | Xem gì |\n|---|---|---|---|---|\n"
        "| 27-12, 01:00 | `abcdef1` | `clip.mp4` | thật | demo |\n",
        encoding="utf-8",
    )
    repo = make_repo(tmp_path / "repo", doc, rs_test, extra, bugs=bugs)
    monkeypatch.setenv("FNVPS2_FILMS", str(films_dir))

    graph = trace.build_graph(repo, include_git=False, include_local_films=True)
    kinds = {n["kind"] for n in graph["nodes"].values()}
    assert {"wish", "law", "model", "test", "errands", "fault", "source", "format", "doc", "film", "disc"} <= kinds

    # NVForever game.rs must NOT link to converter/crates/other/src/game.rs.
    assert not any(e["src"] == "law:1.1" and e["dst"].endswith("game.rs") for e in graph["edges"])
    # Trailing prose test must NOT attach to undone law 1.2.
    assert not any(e["src"] == "law:1.2" and e["dst"].endswith("::second_test") for e in graph["edges"])
    # Header law 1.1 must NOT bleed onto orphan_test in a multi-test file.
    assert not any(e["src"].endswith("::orphan_test") and e["dst"] == "law:1.1" for e in graph["edges"])
    # Ambiguous/shared single-word names must never produce sure='yes' edges.
    for bad_fn in ("calls:open", "calls:same", "calls:between", "calls:right"):
        assert not any(e["rel"] == bad_fn and e["sure"] == "yes" for e in graph["edges"])
    # Unique multi-word helper MUST link with sure='yes'.
    assert any(e["rel"] == "calls:unique_helper" and e["sure"] == "yes" for e in graph["edges"])

    gaps = trace.compute_gaps(graph)
    assert gaps["wishes_without_law"] == ["wish:REQ-02"]
    assert gaps["wishes_unaccepted"] == ["wish:REQ-01", "wish:REQ-02"]
    assert gaps["laws_without_test"] == ["law:1.2"]
    assert any(t.endswith("::orphan_test") for t in gaps["tests_without_law"])
    assert any(s.endswith("unused.cpp") for s in gaps["sources_unreached"])

    out_html = tmp_path / "out/index.html"
    assert trace.write_page(out_html, repo)
    html_text = out_html.read_text(encoding="utf-8")
    assert "http://" not in html_text and "https://" not in html_text


def test_reverse_lookup_supports_wish_law_and_model(tmp_path, capsys):
    doc = base_doc(["| 1.1 | Holds | TESTED. Test: `real_test` |"])
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | Sample wish. | 2026-12-24 | on disc | no | 1.1 | `docs/design.md` | `proofs/tla/Demo.tla` | `proofs/tla/Demo.tla` |\n"
    )
    repo = make_repo(tmp_path, doc, BASE_RS, {"docs/requirements.md": reqs, "docs/design.md": "# Design\n", "proofs/tla/Demo.tla": "---- MODULE Demo ----\n"})
    assert trace.reverse_lookup("REQ-01", repo)
    out = capsys.readouterr().out
    assert "WISH: wish:REQ-01" in out and "law:1.1" in out and "Demo.tla" in out and "design.md" in out
    assert trace.reverse_lookup("1.1", repo)
    out = capsys.readouterr().out
    assert "LAW: law:1.1" in out and "wish:REQ-01" in out
    assert trace.reverse_lookup("Demo.tla", repo)
    out = capsys.readouterr().out
    assert "MODEL: model:proofs/tla/Demo.tla" in out and "wish:REQ-01" in out


def calls(repo):
    return {(e["src"].rpartition("::")[2], e["dst"].partition(":")[2], e["sure"]) for e in trace.build_graph(repo, include_git=False, include_local_films=False)["edges"] if e["rel"].startswith("calls:")}


def test_a_call_is_only_sure_when_it_must_mean_that_function(tmp_path):
    rows = ["| 1.1 | Claim | TESTED. Test: `real_test` |"]
    crate = "converter/crates/"
    repo = make_repo(tmp_path, base_doc(rows), BASE_RS, {
        "tools/saves.py": "def no_card_there():\n    pass\ndef used_here():\n    pass\n",
        "tools/test_saves.py": "import saves\n\ndef test_py():\n    saves.used_here(); saves.unpack_it()\n",
        crate + "lz/src/one.rs": "pub fn unpack_it() {}\npub fn local_one() {}\npub fn pack_block() {}\npub fn far_call() {}\n",
        crate + "keep/src/own.rs": "pub fn local_one() {}\npub fn in_own_crate() {}\n",
        crate + "keep/src/lib.rs": 'pub use inner::pack as pack_block;\nextern "C" {\n    fn core_step();\n}\n',
        crate + "keep/tests/all.rs": "use lz::far_call;\n#[test]\nfn rust_test() { no_card_there(); local_one(); in_own_crate(); pack_block(); far_call(); core_step(); engine_only(); }\n",
        crate + "far/tests/all.rs": "#[test]\nfn strange_test() { far_call(); }\n",
        "runtime/play/a.cpp": "void core_step() {\n}\nvoid engine_only() {\n}\n",
    })
    got = calls(repo)
    one, own = crate + "lz/src/one.rs", crate + "keep/src/own.rs"
    assert got == {
        ("test_py", "tools/saves.py", "yes"),      # the script imports it; the Rust function of that name is another
        ("rust_test", own, "yes"),                 # local_one is this crate's own, and in_own_crate
        ("rust_test", one, "yes"),                 # far_call: the crate is named
        ("rust_test", one, "perhaps"),             # pack_block: here the name is an alias
        ("rust_test", "runtime/play/a.cpp", "yes"),      # core_step is declared as C's
        ("rust_test", "runtime/play/a.cpp", "perhaps"),  # engine_only is not
    }


def test_a_law_that_is_only_assumed_or_undone_is_a_gap(tmp_path):
    doc = base_doc([
        "| 1.1 | Shown | TESTED. Test: `real_test` |",
        "| 1.2 | Played | MEASURED. Test: `tools/a.errands` |",
        "| 1.3 | Taken on trust | ASSUMED: see `tools/a.errands` |",
        "| 1.4 | Not done, though a list names it | undone: nobody read the counts. Test: `tools/a.errands` |",
    ])
    graph = trace.build_graph(make_repo(tmp_path, doc, BASE_RS, {"tools/a.errands": "step\n"}), include_git=False, include_local_films=False)
    assert trace.compute_gaps(graph)["laws_without_test"] == ["law:1.3", "law:1.4"]


def test_only_the_laws_own_row_links_it(tmp_path):
    """One test in a paragraph on "1.1 to 1.3" was once counted for all three, and one that the prose of a law mentions for that law."""
    body = "**1.1 to 1.3** the guard: 1.1 `real_test`. And **1.4** `second_test`.\n"
    rows = ["| 1.1 | One | TESTED. Test: `real_test` |", "| 1.2 | Two | TESTED |", "| 1.3 | Three | undone: nobody asks |", "| 1.4 | Four | TESTED |"]
    bad, _, _, _ = trace.check_all(make_repo(tmp_path, base_doc(rows, body), BASE_RS))
    assert ["law 1.2" in bad[0], "law 1.4" in bad[1], len(bad)] == [True, True, 2] and all("its row names no test" in b for b in bad)


def test_a_law_says_what_its_tests_do_not_ask(tmp_path):
    rows = ["| 1.1 | A and B | TESTED. Not asked: B behind a door. Test: `real_test` |", "| 1.2 | C | TESTED. Not asked: . Test: `second_test` |"]
    repo = make_repo(tmp_path, base_doc(rows), BASE_RS)
    bad, _, _, _ = trace.check_all(repo)
    assert len(bad) == 1 and "law 1.2" in bad[0] and "Not asked" in bad[0]
    graph = trace.build_graph(repo, include_git=False, include_local_films=False)
    assert graph["nodes"]["law:1.1"]["meta"]["not_asked"] == "B behind a door"
    assert trace.compute_gaps(graph)["laws_in_part"] == ["law:1.1"]


def test_an_assumed_law_says_on_what_grounds(tmp_path):
    bad, _, _, _ = trace.check_all(make_repo(tmp_path, base_doc(["| 1.1 | Claim | ASSUMED |"]), BASE_RS))
    assert len(bad) == 1 and "law 1.1" in bad[0]


def test_a_test_says_its_laws_in_the_comment_above_it(tmp_path):
    rs = """
/// 1.1, 1.2: what is thrown lands. 1.3: and is heard; it takes 1.4 seconds.
#[test]
fn says_it() {}

/// 1.4
#[test]
fn says_only_the_number() {}
"""
    rows = [f"| 1.{i} | Claim | TESTED. Test: `says_it` |" for i in range(1, 5)]
    graph = trace.build_graph(make_repo(tmp_path, base_doc(rows), rs), include_git=False, include_local_films=False)
    said = {(e["src"].rpartition("::")[2], e["dst"]) for e in graph["edges"] if e["rel"] == "checks_law"}
    assert said == {("says_it", "law:1.1"), ("says_it", "law:1.2"), ("says_it", "law:1.3"), ("says_only_the_number", "law:1.4")}


def test_what_has_no_law_is_sorted_by_cause(tmp_path):
    test = "#[test]\nfn {}() {{}}\n"
    extra = {
        "converter/crates/playcheck/tests/a.rs": "/// 1.1\n" + test.format("asks_for_it") + test.format("a_door_opens") + test.format("damaged_files_are_refused") + test.format("was_a_fault"),
        "converter/crates/pack/src/lib.rs": "pub fn pack_it() {}\n" + test.format("packs"),
        "converter/crates/pack/src/main.rs": "fn main() {}\n",
        "tools/test_tool.py": "def test_tool():\n    pass\n",
        "runtime/play/door.cpp": "int door_now() { return 1; }\n",
        "runtime/play/twin.cpp": "int twin_now() { return 1; }\n",
        "runtime/play/twin.h": "// law 1.1\n",
        "runtime/ee/pad.cpp": "int pad_now() { return 1; }\n",
    }
    bugs = "| What | Assumed | Found by | PCSX2 | State |\n|---|---|---|---|---|\n| A fault | fine | test | | corrected. Test: `was_a_fault` |\n"
    graph = trace.build_graph(make_repo(tmp_path, base_doc(["| 1.1 | Claim | TESTED. Test: `asks_for_it` |"]), "", extra, bugs), include_git=False, include_local_films=False)
    why = trace.why_no_law(graph, trace.compute_gaps(graph))
    names = {cause: [i.rpartition("/")[2].rpartition("::")[2] for i in found] for kind in ("tests", "sources") for cause, found in ((f"{kind} {c}", v) for c, v in why[kind].items())}
    assert names == {
        "tests game": ["a_door_opens"], "tests damage": ["damaged_files_are_refused"], "tests fault": ["was_a_fault"], "tests convert": ["packs"], "tests tool": ["test_tool"],
        "sources game": ["door.cpp"], "sources beside": ["twin.cpp"], "sources console": ["pad.cpp"], "sources convert": ["lib.rs"], "sources tool": ["main.rs", "check.py"],
    }
    assert why["beside"]["converter/crates/playcheck/tests/a.rs"] == ["law:1.1"]  # what a_door_opens may have forgotten to say


def test_the_page_speaks_the_owners_words_and_no_old_translation(tmp_path, monkeypatch, capsys):
    reqs = (
        "# R\n\n## Playable\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | A wish. | d | on disc | no | 1.1, 1.2 | `docs/d.md` | No model: unit tested | By eye: a film |\n"
        "| REQ-02 | Another. | d | on disc | no | 1.1 | `docs/d.md` | No model: unit tested | |\n"
    )
    rows = ["| 1.1 | Claim one | TESTED. Test: `real_test` |", "| 1.2 | Claim two | TESTED. Test: `real_test` |"]
    marks = f"law 1.1 {trace._mark('Claim one')} | Câu một\nlaw 1.2 {trace._mark('An older claim')} | Câu cũ\n"
    repo = make_repo(tmp_path / "repo", base_doc(rows), BASE_RS, {"docs/requirements.md": reqs, "docs/d.md": "# D\n", "tools/trace.vi": marks})
    own = tmp_path / "own.md"
    own.write_text("## Chơi được gì\n| Mã | Muốn | Từ | Tình trạng | Bạn duyệt |\n|---|---|---|---|---|\n| REQ-01 | Điều một | d | có trên đĩa | được |\n| REQ-09 | Điều mới | d | chưa | |\n", encoding="utf-8")
    monkeypatch.setenv("FNVPS2_WISHES", str(own))
    assert trace.write_page(tmp_path / "page.html", repo, owners=True)
    said, page = capsys.readouterr().out, (tmp_path / "page.html").read_text(encoding="utf-8")
    assert "NOTE REQ-09" in said and "NOTE REQ-02" in said and "law 1.2, words REQ-01" in said
    data = json.loads(page.split('type="application/json">')[1].split("</script>")[0])
    wishes = {n["id"]: n["meta"] for n in data["nodes"] if n["kind"] == "wish"}
    assert (wishes["wish:REQ-01"]["vi"], wishes["wish:REQ-01"]["accepted"]) == ("Điều một", True) and data["vi"] == {"law 1.1": "Câu một"}
    assert data["gaps"]["wishes_unaccepted"] == ["wish:REQ-02"]


def test_the_page_for_everybody_is_english_and_says_nothing_of_the_owners_list(tmp_path, monkeypatch, capsys):
    reqs = (
        "# R\n\n## Playable\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | A wish. | d | on disc | no | 1.1 | `docs/d.md` | No model: unit tested | By eye: a film |\n"
    )
    marks = f"law 1.1 {trace._mark('Claim one')} | Câu một\n"
    repo = make_repo(tmp_path / "repo", base_doc(["| 1.1 | Claim one | TESTED. Test: `real_test` |"]), BASE_RS, {"docs/requirements.md": reqs, "docs/d.md": "# D\n", "tools/trace.vi": marks})
    own = tmp_path / "own.md"
    own.write_text("## Chơi được gì\n| Mã | Muốn | Từ | Tình trạng | Bạn duyệt |\n|---|---|---|---|---|\n| REQ-01 | Điều một | d | có trên đĩa | được |\n", encoding="utf-8")
    monkeypatch.setenv("FNVPS2_WISHES", str(own))
    assert trace.write_page(tmp_path / "page.html", repo)
    page = (tmp_path / "page.html").read_text(encoding="utf-8")
    assert not re.search("[à-ỹđĐÀ-Ỹ]", page), re.findall(".{30}[à-ỹđĐÀ-Ỹ].{30}", page)[:5]
    data = json.loads(page.split('type="application/json">')[1].split("</script>")[0])
    assert data["kinds"]["law"] == "Laws" and not data["vi"] and not data["ownList"] and "Claim one" in page and '<html lang="en">' in page


def test_a_wish_in_another_form_is_refused_and_not_passed_over():
    good = "| REQ-01 | A wish with a \\| in it. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | No model: a test is enough | `real_test` |\n"
    old = "| REQ-02 | Of the time before two columns came. | 2026-12-24 | present | no | 1.1 | `real_test` |\n"
    more = "| REQ-03 | One column too many. | 2026-12-24 | present | no | 1.1 | none | none | `real_test` | what is this |\n"
    unended = "  | REQ-04 | Without an end\n"
    wishes, bad = trace.parse_requirements(good + old + more + unended)
    assert list(wishes) == ["REQ-01"]
    assert [e.partition(", so")[0] for e in bad] == [
        "docs/requirements.md line 2: REQ-02 has 7 columns in place of 9",
        "docs/requirements.md line 3: REQ-03 has 10 columns in place of 9",
        "docs/requirements.md line 4: REQ-04 has 1 columns in place of 9",
    ]


def test_wish_refuses_missing_design_page_non_design_path_and_missing_heading(tmp_path, monkeypatch):
    monkeypatch.setattr(trace, "DESIGN_GRACE", frozenset(), raising=False)
    monkeypatch.setattr(trace, "FORMAL_GRACE", frozenset(), raising=False)
    doc = base_doc(["| 1.1 | Holds | TESTED. Test: `real_test` |"])
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | Valid page and heading. | 2026-12-24 | present | no | 1.1 | `docs/design.md#first-part`, `format/file.md` | No model: unit tested directly | |\n"
        "| REQ-02 | Missing page. | 2026-12-24 | present | no | 1.1 | `docs/missing.md` | No model: unit tested directly | |\n"
        "| REQ-03 | Missing heading. | 2026-12-24 | present | no | 1.1 | `docs/design.md#no-such-heading` | No model: unit tested directly | |\n"
        "| REQ-04 | Not a design path. | 2026-12-24 | present | no | 1.1 | `runtime/play/a.cpp` | No model: unit tested directly | |\n"
        "| REQ-05 | Prose without path. | 2026-12-24 | present | no | 1.1 | see notes | No model: unit tested directly | |\n"
    )
    extra = {
        "docs/requirements.md": reqs,
        "docs/design.md": "# Design\n\n## First part\nDetails.\n",
        "format/file.md": "# File format\n",
        "runtime/play/a.cpp": "int f() { return 0; }\n",
    }
    bad, *_ = trace.check_all(make_repo(tmp_path, doc, BASE_RS, extra))
    assert not any("REQ-01" in e for e in bad), bad
    assert any("REQ-02" in e and "docs/missing.md" in e for e in bad), bad
    assert any("REQ-03" in e and "no-such-heading" in e for e in bad), bad
    assert any("REQ-04" in e and "design" in e.lower() for e in bad), bad
    assert any("REQ-05" in e and "design" in e.lower() for e in bad), bad
    assert len(bad) == 4


def test_wish_refuses_missing_model_non_proof_path_and_empty_no_model_reason(tmp_path, monkeypatch):
    monkeypatch.setattr(trace, "DESIGN_GRACE", frozenset(), raising=False)
    monkeypatch.setattr(trace, "FORMAL_GRACE", frozenset(), raising=False)
    doc = base_doc(["| 1.1 | Holds | TESTED. Test: `real_test` |"])
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | Valid model. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | `proofs/tla/Demo.tla` | |\n"
        "| REQ-02 | Valid no-model reason. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | No model: pure stateless mapping checked by unit tests | |\n"
        "| REQ-03 | Missing model. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | `proofs/tla/Missing.tla` | |\n"
        "| REQ-04 | Non-proof path. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | `docs/design.md` | |\n"
        "| REQ-05 | Empty no-model reason. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | No model: . | |\n"
        "| REQ-06 | Plain text without No model. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | tested by hand | |\n"
    )
    extra = {
        "docs/requirements.md": reqs,
        "docs/design.md": "# Design\n",
        "proofs/tla/Demo.tla": "---- MODULE Demo ----\n",
    }
    bad, *_ = trace.check_all(make_repo(tmp_path, doc, BASE_RS, extra))
    assert not any("REQ-01" in e or "REQ-02" in e for e in bad), bad
    assert any("REQ-03" in e and "proofs/tla/Missing.tla" in e for e in bad), bad
    assert any("REQ-04" in e and "docs/design.md" in e for e in bad), bad
    assert any("REQ-05" in e and "No model:" in e for e in bad), bad
    assert any("REQ-06" in e and "formal" in e.lower() for e in bad), bad
    assert len(bad) == 4


def test_wish_grace_allows_listed_missing_and_refuses_new_or_stale(tmp_path, monkeypatch):
    monkeypatch.setattr(trace, "DESIGN_GRACE", frozenset({"REQ-01", "REQ-03"}), raising=False)
    monkeypatch.setattr(trace, "FORMAL_GRACE", frozenset({"REQ-01", "REQ-04"}), raising=False)
    doc = base_doc(["| 1.1 | Holds | TESTED. Test: `real_test` |"])
    reqs = (
        "# Requirements\n\n"
        "| ID | Requirement | Since | Status | Accepted | Laws | Design | Formal | Evidence |\n"
        "|---|---|---|---|---|---|---|---|---|\n"
        "| REQ-01 | Allowed to lack both. | 2026-12-24 | present | no | 1.1 | none | none | |\n"
        "| REQ-02 | New wish lacking both. | 2026-12-25 | present | no | 1.1 | none | none | |\n"
        "| REQ-03 | Filled design still in grace. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | No model: unit tested directly | |\n"
        "| REQ-04 | Filled formal still in grace. | 2026-12-24 | present | no | 1.1 | `docs/design.md` | `proofs/tla/Demo.tla` | |\n"
    )
    extra = {
        "docs/requirements.md": reqs,
        "docs/design.md": "# Design\n",
        "proofs/tla/Demo.tla": "---- MODULE Demo ----\n",
    }
    repo = make_repo(tmp_path, doc, BASE_RS, extra)
    bad, *_ = trace.check_all(repo)
    assert not any("REQ-01" in e for e in bad), bad
    assert any("REQ-02" in e and "no design" in e for e in bad), bad
    assert any("REQ-02" in e and "no formal" in e for e in bad), bad
    assert any("REQ-03" in e and "DESIGN_GRACE" in e for e in bad), bad
    assert any("REQ-04" in e and "FORMAL_GRACE" in e for e in bad), bad
    assert len(bad) == 4
    graph = trace.build_graph(repo, include_git=False, include_local_films=False)
    gaps = trace.compute_gaps(graph)
    assert gaps["wishes_without_design"] == ["wish:REQ-01", "wish:REQ-02"]
    assert gaps["wishes_without_formal"] == ["wish:REQ-01", "wish:REQ-02"]
    assert any(e["src"] == "wish:REQ-03" and e["dst"] == "doc:docs/design.md" and e["rel"] == "designed_by" for e in graph["edges"])
    assert any(e["src"] == "wish:REQ-04" and e["dst"] == "model:proofs/tla/Demo.tla" and e["rel"] == "verified_by" for e in graph["edges"])

