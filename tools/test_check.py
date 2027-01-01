"""What check.py and the other tools say when something is wrong with the checks themselves: python tools/test_check.py"""
import pathlib, struct, subprocess, sys, tempfile, threading, time, unittest
from unittest import mock

import pytest
from hypothesis import given, settings, strategies as st

import check, check_bugs

ordinary = subprocess.run


def git(code, *files):
    """subprocess.run with a git that answers this; all else as it is."""
    def run(words, **more):
        if words[0] != "git": return ordinary(words, **more)
        done = subprocess.CompletedProcess(words, code, "\n".join(files) if words[1] == "diff" else "", "fatal: what git says")
        if code and more.get("check"): raise subprocess.CalledProcessError(code, words, done.stdout, done.stderr)
        return done
    return mock.patch.object(check.subprocess, "run", run)


class Changed(unittest.TestCase):
    def test_a_change_in_the_engine_asks_for_its_tests(self):
        with git(0, "runtime/core/land.cpp"): self.assertLessEqual({"corecheck", "storycheck", "playcheck", "outdoors"}, set(check.changed()))

    def test_no_change_asks_for_nothing(self):
        with git(0): self.assertEqual(check.changed(), [])

    def test_a_git_that_fails_is_not_no_change(self):
        with git(128), self.assertRaises(subprocess.CalledProcessError): check.changed()


def said_of(state, **more):
    """What check_bugs.py finds wrong with one row that ends so."""
    known = {"tests": {"it_holds": {check.ROOT / "a/one.rs"}, "twice": {check.ROOT / "a/one.rs", check.ROOT / "b/two.rs"}}, "asked": {"by_hand"}, "run": "proofs/x.py"} | more
    return check_bugs.check(f"| It broke | nothing | luck | | {state} |", **known)[0]


class Bugs(unittest.TestCase):
    def test_good_rows(self):
        for state in ("corrected. Test: `it_holds`", "corrected: so. Test: `two::twice`, `it_holds`", "corrected. Test: `proofs/x.py`", "corrected. No test: only a console shows it", "open: nobody knows"):
            self.assertEqual(said_of(state), [], state)

    def test_what_is_wrong_is_said(self):
        for state, word in (("corrected, test", "nor why"), ("corrected. Test: `it_hold`", "there is no test it_hold"), ("corrected. Test: `twice`", "2 files"), ("corrected. Test: `by_hand`", "ignore"),
                            ("corrected. Test: `proofs/y.py`", "does not run"), ("corrected. No test: ", "nor why"), ("corrected. No test: so", "does not say why"), ("corrected. Test: it_holds", "backquotes")):
            self.assertEqual(len(said := said_of(state)), 1, state)
            self.assertIn(word, said[0])

    def test_one_that_is_asked_for_counts_if_the_check_of_a_disc_asks_for_its_file(self):
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder); (root / "converter/crates/a/tests").mkdir(parents=True); (root / "tools").mkdir()
            for name in ("land", "town"): (root / f"converter/crates/a/tests/{name}.rs").write_text(f"#[test]\n#[ignore = \"needs a disc\"]\nfn of_{name}() {{}}\n")
            self.assertEqual(check_bugs.there(root)[1], {"of_land", "of_town"})
            for words, left in (('["--test", "land"], asked=["--ignored"]', "of_town"), ('asked=["--ignored", "of_town"]', "of_land")):
                (root / "tools/check.py").write_text(words)
                self.assertEqual(check_bugs.there(root)[1], {left})

    def test_a_table_that_nobody_understands_is_wrong(self): self.assertTrue(check_bugs.check("# Faults", {}, set(), "")[0])


# --- steps ---

@pytest.fixture
def log(tmp_path, monkeypatch):
    monkeypatch.setattr(check, "OUT", tmp_path)
    monkeypatch.setattr(check, "ROOT", tmp_path)
    with open(tmp_path / "log", "w", encoding="utf-8") as f: yield f


def says(text, code=0): return [sys.executable, "-c", f"import sys; print({text!r}); sys.exit({code})"]


def test_a_program_that_ends_well_says_nothing(log): assert check.command(log, says("fine")) is None


@pytest.mark.parametrize("words, wrong, told", [
    (says("one\ntest it ... FAILED\nthree", 101), None, "test it ... FAILED"),
    (says("the last word", 1), None, "the last word"),
    (says("", 3), None, "ended with 3"),
    (says("a\nwarning: unused\nb"), "^warning: ", "warning: unused"),  # it ended well, and yet
])
def test_a_program_that_does_not(log, words, wrong, told): assert check.command(log, words, wrong=wrong) == told


def test_a_program_that_is_not_there(log):
    with pytest.raises(check.Missing): check.command(log, ["there-is-no-such-program"])


def ends(work):
    def raises(e): raise e
    return {"well": lambda log: None, "ill": lambda log: "it broke", "nothing to work on": lambda log: raises(check.NotRun("no disc")), "no program": lambda log: raises(check.Missing("no java")),
            "a fault of ours": lambda log: raises(KeyError("x")), "it leaves": lambda log: raises(SystemExit("no clang"))}[work]


@pytest.mark.parametrize("work, said", [("well", "ok"), ("ill", "FAILED"), ("nothing to work on", "NOT RUN"), ("no program", "FAILED"), ("a fault of ours", "FAILED"), ("it leaves", "FAILED")])
def test_what_a_step_says(log, capsys, monkeypatch, work, said):
    monkeypatch.setattr(check, "steps", lambda *a: [check.Step("this", 1, ends(work)), check.Step("that", 1, ends("well"), ["this"])])
    monkeypatch.setattr(threading, "excepthook", lambda *a: None)
    waits = threading.Thread(target=lambda: result.append(check.main(["quick"])), daemon=True)
    result = []
    waits.start()
    waits.join(5)
    assert result == [said == "ok"], "it said the other thing, or waits for ever"
    out = capsys.readouterr().out
    assert f"| this | {said:7} |" in out and ("everything held" in out) == (said == "ok")


def test_no_step_at_all_is_not_well(log, monkeypatch):
    monkeypatch.setattr(check, "steps", lambda *a: [check.Step("this", 1, ends("well"))])
    with pytest.raises(SystemExit): check.main(["quick", "only=that"])


@settings(max_examples=25, deadline=None)
@given(st.integers(1, 4), st.lists(st.tuples(st.integers(1, 4), st.integers(0, 6)), max_size=7))
def test_steps_beside_each_other_keep_to_the_threads_and_to_their_order(threads, made):
    """Whatever they need: all are done, never more at once than there are threads, and none before the one that it waits for."""
    busy, most, over, guard = [0], [0], [], threading.Lock()
    todo = []
    for i, (needs, after) in enumerate(made):
        needs = min(needs, threads)
        def work(log, i=i, needs=needs):
            with guard:
                busy[0] += needs
                most[0] = max(most[0], busy[0])
                assert all(a in over for a in todo[i].after if a != "left out")
            time.sleep(0.002)
            with guard:
                busy[0] -= needs
                over.append(f"s{i}")
        todo.append(check.Step(f"s{i}", needs, work, [f"s{after}"] if after < i else ["left out"]))
    with mock.patch.object(check, "print", lambda *a, **k: None, create=True), mock.patch.object(check, "open", lambda *a, **k: mock.MagicMock(), create=True), mock.patch.object(check.time, "sleep", lambda s, sleep=time.sleep: sleep(0.001)):
        check.all_of(todo, threads)
    assert [s.said for s in todo] == ["ok"] * len(todo) and most[0] <= threads


# --- the conditions that the tests show ---

KEPT = {("story", "branches"): [90, 100], ("play", "mcdc"): [1, 3]}


def test_steps_that_want_the_python_tools_at_once_make_them_once(log, tmp_path, monkeypatch):
    """A new copy has none: five steps begin together and each of them asks."""
    (tmp_path / "tools").mkdir()
    (tmp_path / "tools/requirements.in").write_text("pytest==9.0.0\n", encoding="utf-8")
    own = tmp_path / "build/tools" / ("py" if check.os.name == "nt" else "py-linux")
    inside = own / ("Scripts/python.exe" if check.os.name == "nt" else "bin/python")
    begun, together = [], threading.Barrier(5)

    def makes(log, words, **more):
        begun.append(words)
        time.sleep(0.05)
        if "venv" in words:
            inside.parent.mkdir(parents=True)  # as the real one: somebody else's files in the way are a failure
            inside.touch()
        else: (own / "Lib/site-packages/pytest-9.0.0.dist-info").mkdir(parents=True)

    monkeypatch.setattr(check, "command", makes)
    monkeypatch.setattr(check.shutil, "which", lambda name: None)

    def asks(_):
        together.wait(10)
        return check.tools_python(log)

    with check.concurrent.futures.ThreadPoolExecutor(5) as pool: given = list(pool.map(asks, range(5)))
    assert given == [inside] * 5
    assert len(begun) == 2, "made more than once"


@pytest.mark.parametrize("came, said", [
    (KEPT, []),
    ({("story", "branches"): [181, 200], ("play", "mcdc"): [2, 6]}, []),  # more code with as many shown for its size
    ({("story", "branches"): [90, 101], ("play", "mcdc"): [2, 3]}, ["story, conditions both ways: 89.11% and was 90.00%"]),
    ({("story", "branches"): [90, 100]}, ["play, MC/DC: 0.00% and was 33.33%"]),
])
def test_the_tests_never_show_less_than_before(came, said): assert check.lower(KEPT, came) == said


def test_what_was_kept_is_read(log):
    (check.ROOT / "tools").mkdir()
    (check.ROOT / check.REACHED).write_text("# what this is\nplay mcdc 1 3\nstory branches 90 100\n")
    assert check.read_reached() == KEPT


# --- what single steps make of what their programs say ---

def test_tests_that_did_not_run_are_no_tests_that_held(log, monkeypatch):
    step = check.Step("", 1, None)
    said = lambda text, code=0: monkeypatch.setattr(check.shutil, "which", lambda w: w) or monkeypatch.setattr(check.subprocess, "run", lambda words, **more: subprocess.CompletedProcess(words, code, text))
    said("test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured\ntest result: ok. 4 passed; 0 failed; 0 ignored\n")
    assert check.tests(log, step, "all", 1) is None and step.detail == "7 passed, 0 failed, 1 left out by themselves"
    log.seek(0); log.truncate()
    said("test a ... FAILED\ntest result: FAILED. 3 passed; 1 failed; 0 ignored\n", 101)
    assert "test a ... FAILED" in check.tests(log, step, "all", 1)
    log.seek(0); log.truncate()
    said("Finished\n")
    assert check.tests(log, step, "all", 1), "none was run"


def test_a_target_that_was_not_fuzzed_did_not_hold(log, monkeypatch):
    step, targets = check.Step("", 1, None), list(check.fuzz.TARGETS)
    monkeypatch.setattr(check.fuzz, "tool", lambda name: "clang")
    def ran(lines, code=None): monkeypatch.setattr(check, "command", lambda log, words, **k: print("\n".join(lines), file=log) or code); log.seek(0); log.truncate(); return check.fuzzing(log, step, 60, check.fuzz.TARGETS)
    held = [f"{t}: held; 1,234 inputs in 60 s" for t in targets]
    assert ran(held) is None
    assert "nothing said" in (ran(held[1:]) or "") and targets[0] in ran(held[1:])
    assert ran([f"{targets[0]}: BROKEN LAW", *held[1:]], "BROKEN LAW") == f"{targets[0]}: BROKEN LAW"


def test_a_list_that_does_not_reach_its_end_is_named(log, tmp_path, monkeypatch):
    (tmp_path / "tools").mkdir()
    for n in ("town", "walk"): (tmp_path / f"tools/{n}.errands").write_text("go 1")
    step = check.Step("", 2, None)
    def run(words, **more):
        bad = pathlib.Path(words[2]).stem == "walk" and "behind" in words
        return subprocess.CompletedProcess(words, int(bad), f"{3 - bad} of 3 errands, digest 0\n", "")
    monkeypatch.setattr(check.subprocess, "run", run)
    assert check.saved_all_the_way(log, step, tmp_path) == "walk behind: ended with 1, 2 of 3 errands, digest 0"
    monkeypatch.setattr(check.subprocess, "run", lambda words, **more: subprocess.CompletedProcess(words, 0, "3 of 3 errands\n", ""))
    assert check.saved_all_the_way(log, step, tmp_path) is None and step.detail == "4 runs"


HEAD, ROOM = "room doors  cells doubtful traps falls  edge\n", "   0     1    913        0     0     0     0\n"
PIT = "     no way back from [{}, {}, 8468], 1 cells; one gets there from [-72485, 5330, 8557]\n"


@pytest.mark.parametrize(("said", "code", "wrong"), [
    (HEAD + ROOM, 0, None),
    (HEAD + ROOM + PIT.format(*check.PITS[0]), 0, None),
    (HEAD + ROOM + PIT.format(12, -34), 0, "no way back from (12, -34)"),
    (HEAD + ROOM + PIT.format(check.PITS[0][0] + 300, check.PITS[0][1]), 0, f"no way back from {(check.PITS[0][0] + 300, check.PITS[0][1])}"),
    (HEAD + ROOM + "     falls out of the world near [1, 2, 3]\n", 0, "1 places from which one falls out of the world"),
    (HEAD, 0, "the search did not end"),
    (HEAD + ROOM, 1, "the search did not end"),
])
def test_a_place_without_a_way_back_is_named(log, tmp_path, monkeypatch, said, code, wrong):
    monkeypatch.setattr(check.subprocess, "run", lambda words, **more: subprocess.CompletedProcess(words, code, said, ""))
    step = check.Step("", 4, None)
    assert check.no_traps(log, step, tmp_path) == wrong
    if not wrong: assert step.detail.startswith("913 places in 1, ")


def test_several_steps_can_be_asked_for():
    names = lambda only: [s.name for s in check.chosen([check.Step(n, 1, None) for n in ("clippy", "ruff and ty", "clang-tidy")], only)]
    assert names("") == ["clippy", "ruff and ty", "clang-tidy"]
    assert names("ruff|cl") == ["clippy", "ruff and ty", "clang-tidy"] and names("tidy|ruff") == ["ruff and ty", "clang-tidy"] and names("that") == []


def test_the_laws_of_a_disc_get_the_whole_path_of_its_land(log, tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(check, "OUT", tmp_path)
    (tmp_path / "disc/files").mkdir(parents=True)
    for name in ("disc.iso", "disc/playcheck.exe"): (tmp_path / name).touch()
    law = next(s for s in check.steps("disc", 4, 60, ("disc.iso", "disc")) if s.name.startswith("the laws of the new land"))
    (tmp_path / "places.txt").touch()
    asked = {}
    monkeypatch.setattr(check, "tests", lambda log, step, crates, threads, env, *_, **__: asked.update(env))
    law.work(log)
    assert pathlib.Path(asked["SHAPES"]) == tmp_path / "disc/files/TERRAIN.DAT", "from another folder one finds it too"


@pytest.mark.parametrize(("spots", "wrong", "kept"), [
    ([(-600, 100, 7, 1), (-1100, 100, 7, 1)], None, "-600.0 100.0 7.0\n"),  # one is drawn, the other lies beside it
    ([(-600, 100, 7, 1), (-600, 101, 9, 1), (5000, 5000, 0, 0)], None, "-600.0 100.0 7.0\n"),  # one for each place, and what is indoors is not asked
    ([(-600, 100, 7, 1), (-1600, 100, 8, 1)], "nothing is drawn at 1 places where one can stand, as at (-1600.0, 100.0, 8.0)", "-600.0 100.0 7.0\n"),
    ([(5000, 5000, 0, 0)], "the player came to no place outdoors", None),
])
def test_a_place_where_nothing_is_drawn_is_named(log, tmp_path, spots, wrong, kept):
    (tmp_path / "files").mkdir()
    (tmp_path / "files/ROOM00.DAT").write_bytes(b"")
    (tmp_path / "files/TERRAIN.DAT").write_bytes(bytes(88) + struct.pack("<2I", 1, 96) + struct.pack("<2hIHHI", -1, 0, 5, 1 << 2, 0, 0))
    (tmp_path / "spots.txt").write_text("".join(f"{x} {y} {z} {room}\n" for x, y, z, room in spots))
    assert list(check.drawn_places(tmp_path / "files/TERRAIN.DAT")) == [(-2, 0)]
    places = tmp_path / "places.txt"
    assert check.all_drawn(log, check.Step("", 1, None), tmp_path, tmp_path / "spots.txt", places) == wrong
    assert (places.read_text() if places.exists() else None) == kept


@pytest.mark.parametrize(("said", "code", "wrong"), [
    ("2 places. More\n4.90 -2 0 -600 100 7\n0.00 9 9 5000 5000 8\n", 0, None),
    ("2 places. More\n5.10 -2 0 -600 100 7\n0.00 9 9 5000 5000 8\n", 0, "one looks through the land in 1 places, most of all, 5.1 %, from (-600, 100, 7)"),
    ("0 places. More\n", 0, "the look from everywhere did not end"),
    ("2 places. More\n4.90 -2 0 -600 100 7\n", 1, "the look from everywhere did not end"),
])
def test_a_place_from_where_one_looks_through_the_land_is_named(log, tmp_path, monkeypatch, said, code, wrong):
    monkeypatch.setattr(check.subprocess, "run", lambda words, **more: subprocess.CompletedProcess(words, code, said, ""))
    (tmp_path / "files").mkdir()
    (tmp_path / "files/ROOM00.DAT").write_bytes(b"")
    (tmp_path / "spots.txt").write_text("-600 100 7 1\n5 5 5 0\n")
    step = check.Step("", 4, None)
    assert check.no_holes(log, step, tmp_path, tmp_path / "spots.txt", tmp_path / "outside.txt") == wrong
    assert (tmp_path / "outside.txt").read_text() == "-600 100 7\n", "what is indoors is not asked"
    if not wrong: assert step.detail.startswith("2 places, at most 4.9 %")


def test_drive_paths_are_rejected_outside_docs_and_allowed(log, tmp_path, monkeypatch):
    files = {
        "docs/note.md": "X:/allowed/in/docs\n",
        "tools/found.py": "C:\\allowed\\file\n",
        "src/ok.rs": "see https://example.com/a and http://example.com/b\n",
        "src/bad.rs": 'let p = "X:/private/game";\n',
        "src/win.py": 'p = "C:\\\\Temp"\n',
    }
    for rel, body in files.items():
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding="utf-8")
    monkeypatch.setattr(check, "git", lambda *words, **more: "\n".join(files))
    step = check.Step("", 1, None)
    said = check.drive_letters(log, step, tmp_path)
    assert said == "2 drive path(s): src/bad.rs:1: X:/"
    (tmp_path / "src/bad.rs").write_text("clean\n", encoding="utf-8")
    (tmp_path / "src/win.py").write_text("clean\n", encoding="utf-8")
    assert check.drive_letters(log, step, tmp_path) is None


@pytest.mark.parametrize("where", [r"build\target-counts\x\release\deps\pool-ed35.exe", r"build\target-counts\x\release\build\corecheck\ed35\out\pool.exe"])
def test_the_programs_are_where_cargo_says(where):
    text = f"   Compiling corecheck v0.1.0\n     Running unittests src\\lib.rs ({where})\nrunning 3 tests\n     Running tests\\pool.rs ({where})\n"
    assert check.programs_of(text) == [check.ROOT / where] * 2


if __name__ == "__main__": sys.exit(pytest.main([__file__]))
