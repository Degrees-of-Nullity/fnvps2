"""The tools that judge, asked with something good, something bad, and a helper program that fails: they must say so, and never "ok"."""
import json, pathlib, re, struct, subprocess, sys, time, types, zlib
from unittest import mock

import pytest
from hypothesis import given, strategies as st

import breaks, chance, check, ends, memcard, mutants, vu1_breaks

PYTHON = f'"{sys.executable}"'


# --- breaks.py ---

@pytest.fixture
def place(tmp_path, monkeypatch):
    """A folder with one file to break, and a command that notices when "good" is gone from it."""
    monkeypatch.setattr(breaks, "ROOT", tmp_path)
    (tmp_path / "code").write_bytes(b"good\r\nold\n")
    (tmp_path / "look.py").write_text("import sys\nif 'good' not in open('code').read(): sys.exit('test it ... FAILED')\n")

    def run(places, *words, command=f"{PYTHON} look.py"):
        (tmp_path / "list.json").write_text(json.dumps(places))
        return breaks.main([str(tmp_path / "list.json"), *words, command])
    yield run
    assert (tmp_path / "code").read_bytes() == b"good\r\nold\n", "the file is not as it was"


def test_a_break_that_is_noticed(place, capsys):
    assert place([["one", "code", "good", "bad"]])
    assert "1 breaks, 0 not noticed" in capsys.readouterr().out


@pytest.mark.parametrize("one, said", [
    (["slips through", "code", "old", "new"], "NOT NOTICED"),
    (["its place is gone", "code", "elsewhere", "x"], "0 times"),
    (["two places", "code", "o", "x"], "3 times"),
    (["does not build", "code", "good", "bad", f"{PYTHON} -c \"import sys; sys.exit('good' not in open('code').read() and 'a.cpp(3): error C2065: what')\""], "DOES NOT BUILD"),
])
def test_a_break_that_no_test_notices(place, capsys, one, said):
    assert not place([one])
    assert said in capsys.readouterr().out


def test_an_analyzer_that_was_asked_has_noticed(place, capsys):
    """clang-tidy and clippy write their remarks as the compiler writes its errors."""
    said = "import sys; sys.exit('good' not in open('code').read() and 'a.cpp:3:1: error: a garbage value')"
    assert place([["one", "code", "good", "bad", f"{PYTHON} -c \"{said}\" only=clang-tidy"]])
    assert "a garbage value" in capsys.readouterr().out


def test_a_command_that_fails_already_is_no_judge(place):
    with pytest.raises(SystemExit, match="fails already"): place([["one", "code", "good", "bad"]], command="there-is-no-such-program")


def test_no_break_at_all_is_not_well(place):
    with pytest.raises(SystemExit): place([["one", "code", "good", "bad"]], "only=two")


def test_what_it_is_at_is_known_while_it_works(tmp_path):
    """Its output goes to a file here, and the first command takes a while: a list may take hours."""
    (tmp_path / "list.json").write_text(json.dumps([["one", "tools/breaks.py", "Breaks the code on purpose", "x"]]))
    with open(tmp_path / "said", "w") as said:
        it = subprocess.Popen([sys.executable, check.ROOT / "tools/breaks.py", tmp_path / "list.json", f"{PYTHON} -c \"import time; time.sleep(3); raise SystemExit(1)\""], stdout=said, stderr=said)
        try:
            for _ in range(290): # a busy PC is slow to start a program; the command itself takes three seconds from then on
                time.sleep(0.1)
                if (tmp_path / "said").stat().st_size: break
            assert (tmp_path / "said").stat().st_size and it.poll() is None
        finally: it.wait()


# --- chance.py ---

def end_of(digest, quests=(), goals=(), placed=()):
    """What `playcheck <folder> <list> .. end.state` writes: [(form, flags, stage)], [(form, state)], [(form, flags, place)]."""
    out = struct.pack("<I", digest)
    for rows, one in ((quests, lambda r: struct.pack("<BxH", *r)), (goals, lambda r: bytes(r)), (placed, lambda r: struct.pack("<2H", *r))):
        out += struct.pack("<2I", len(rows), len(one(rows[0][1:])) if rows else 4) + b"".join(struct.pack("<I", r[0]) for r in rows) + b"".join(one(r[1:]) for r in rows)
    return out


FORMS = st.integers(0, 2**32 - 1)


@given(st.integers(0, 2**32 - 1), st.lists(st.tuples(FORMS, st.integers(0, 255), st.integers(0, 65535)), unique_by=lambda r: r[0]), st.lists(st.tuples(FORMS, st.integers(0, 255))),
       st.lists(st.tuples(FORMS, st.integers(0, 65535), st.integers(0, 65535)), unique_by=lambda r: r[0]))
def test_the_end_of_a_game_is_read_as_it_was_written(digest, quests, goals, placed):
    said, what = chance.parts(end_of(digest, quests, goals, placed))
    assert said == f"{digest:08x}"
    assert what == {("quest", f, 0): (a, b) for f, a, b in quests} | {("goal", f, i): v for i, (f, v) in enumerate(goals)} | {("placed", f, 0): a & chance.COUNTED for f, a, _ in placed}


def many_times(monkeypatch, capsys, one, *words):
    """chance.py with a playcheck that does `one(k)`: its exit code, what it writes, how often the player died."""
    def run(words, **more):
        k = round((float(words[4][:-2]) - 29.5) / 0.025)
        code, state, died = one(k)
        if state: pathlib.Path(words[5]).write_bytes(state)
        return subprocess.CompletedProcess(words, code, f"5 of 5 errands, digest 0, 0 dead, the player {died} times\n" if state else "", "" if state else "it broke")
    monkeypatch.setattr(chance.subprocess, "run", run)
    with pytest.raises(SystemExit) as end: chance.main("disc", "x.errands", *words)
    said = capsys.readouterr().out
    assert ("FAILED" in said) == bool(end.value.code) != said.endswith("ok\n")
    return said


def test_a_digest_that_chance_brings(monkeypatch, capsys):
    said = many_times(monkeypatch, capsys, lambda k: (0, end_of(7 + (k % 5 == 0), [(0x1234, 1, 10 + 10 * (k % 5 == 0))]), k % 2), "00000008", "10")
    assert "00000007 8 times, 00000008 2 times" in said and "quest 00001234: (1, 20) instead of (1, 10), 2 times" in said and "died 5 times, in 5 runs" in said and said.endswith("ok\n")


def test_a_digest_that_chance_does_not_bring(monkeypatch, capsys):
    assert "00000009 is not among them" in many_times(monkeypatch, capsys, lambda k: (0, end_of(7), 0), "00000009", "4")


def test_a_run_that_stands_still(monkeypatch, capsys):
    assert "1 runs did not reach the end" in many_times(monkeypatch, capsys, lambda k: (int(k == 2), end_of(7), 0), "00000007", "4")


@pytest.mark.parametrize("broken", [[1], [0, 1, 2, 3]])
def test_a_playcheck_that_breaks_is_told_by_its_run(monkeypatch, capsys, broken):
    said = many_times(monkeypatch, capsys, lambda k: (3, None, 0) if k in broken else (0, end_of(7), 0), "00000007", "4")
    assert f"{len(broken)} runs did not reach the end" in said and "it broke" in said


# --- ends.py ---

@pytest.fixture
def lists(tmp_path, monkeypatch, capsys):
    """ends.py with a playcheck that writes these lines for every run, or breaks with None: whether it was content, and what it said."""
    def run(lines, *words, end="3 of 3 errands, digest 7, 0 dead", code=0):
        def play(words, **more):
            if lines: pathlib.Path(words[-2 if words[-1] == "behind" else -1]).write_text("\n".join(lines))
            return subprocess.CompletedProcess(words, code, f"{end}\n" if lines else "", "" if lines else "it broke")
        monkeypatch.setattr(ends.subprocess, "run", play)
        good = ends.main([str(tmp_path / "a.ends"), "playcheck", "disc", *words])
        return good, capsys.readouterr().out
    return run


GAME = ["0 0 aaaa", "1 0 bb", "1 1 cc", "2 2 dddd"]


def test_a_game_as_before(lists):
    assert lists(GAME, "why=new")[0]
    assert lists(GAME) == (True, "ok: 4 runs as before\n")


@pytest.mark.parametrize("now, said", [
    (["0 0 aaaa", "1 0 bb", "1 1 c0", "2 2 0000"], "from picture 7 on (0.3 s, after errand 1)"),
    (["0 0 aaaa", "1 0 b", "1 1 ccc", "2 2 dddd"], "from picture 5 on"),
    (["0 0 aaaa", "1 0 bbcc", "2 2 dddd"], "from picture 6 on"),
    (GAME[:-1], "from picture 8 on, where one of them ends"),
])
def test_the_first_picture_that_is_another_one(lists, now, said):
    lists(GAME, "why=new")
    good, out = lists(now)
    assert not good and said in out and "FAILED: 4 of 4" in out


def test_another_end(lists):
    lists(GAME, "why=new")
    good, out = lists(GAME, end="3 of 3 errands, digest 8, 0 dead")
    assert not good and "digest 7" in out and "digest 8" in out


def test_on_another_pc_only_the_end_counts(lists, monkeypatch):
    lists(GAME, "why=new")
    monkeypatch.setattr(ends, "HERE", "elsewhere")
    assert lists(["0 0 0000"])[0]
    assert not lists(GAME, end="3 of 3 errands, digest 8, 0 dead")[0]


def test_what_is_kept_says_why(lists, tmp_path):
    with pytest.raises(SystemExit): lists(GAME)  # nothing kept yet
    with pytest.raises(SystemExit): lists(GAME, "why=")
    lists(GAME, "why=first"), lists(GAME[:2], "why=second")
    assert [l.split(": ")[1] for l in (tmp_path / "a.ends").read_text().splitlines() if l.startswith("why ")] == ["first", "second"]
    assert not lists(GAME)[0] and lists(GAME[:2])[0]


def test_a_list_that_stands_still_is_never_kept(lists, tmp_path):
    good, out = lists(GAME, "why=new", code=1, end="2 of 3 errands, the next one FAILED, digest 7, 0 dead")
    assert not good and "2 of 3" in out and not (tmp_path / "a.ends").exists()


def test_a_playcheck_that_breaks_has_no_end(lists):
    good, out = lists(None, "why=new")
    assert not good and "FAILED: playcheck broke" in out and "it broke" in out


# --- mutants.py ---

@pytest.fixture
def changes(tmp_path, monkeypatch, capsys):
    """mutants.py with a cargo-mutants that ends so and writes these lists; the packer is a file."""
    source = tmp_path / "converter/crates/pack/src/lib.rs"
    source.parent.mkdir(parents=True)
    (tmp_path / "tools").mkdir()
    (tmp_path / "Cargo.lock").write_text("")
    source.write_text("one")
    how: list[dict] = []
    for name, value in dict(ROOT=tmp_path, KEPT=tmp_path / "tools/mutants.txt", WORK=tmp_path / "work/copy", tool=lambda: "cargo-mutants").items(): monkeypatch.setattr(mutants, name, value)

    def run(code, *words, **lists):
        def work(words, **more):
            out = tmp_path / "work/mutants.out"
            out.mkdir(exist_ok=True)
            for name in ("caught", "missed"): (out / f"{name}.txt").write_text("\n".join(lists.get(name, [])))
            return subprocess.CompletedProcess(words, code, "", "what it says")
        monkeypatch.setattr(mutants.subprocess, "run", lambda words, **more: how.append(more) or work(words))
        good = mutants.main(list(words))
        return good, capsys.readouterr().out
    for name, value in (("source", source), ("how", how)): monkeypatch.setattr(run, name, value, raising=False)
    return run


def test_the_packer_was_looked_at_as_it_is(changes):
    assert not changes(0, "seen")[0]
    assert changes(0, caught=["crates/pack/src/lib.rs:3:1: replace a with b"])[0]
    assert changes(0, "seen")[0]
    changes.source.write_text("two")
    assert not changes(0, "seen")[0]


def test_a_change_that_nobody_notices_needs_a_reason(changes, tmp_path):
    lists = dict(caught=["x"], missed=["crates\\pack\\src\\lib.rs:3:1: replace a with b"])
    good, out = changes(2, **lists)
    assert not good and "NOT NOTICED" in out and not (tmp_path / "tools/mutants.txt").exists()
    (tmp_path / "tools/mutants.txt").write_text("# about\ncrates/pack/src/lib.rs: replace a with b  because it is only faster\n")
    assert changes(2, **lists)[0] and changes(2, "seen")[0]
    assert "because it is only faster" in (tmp_path / "tools/mutants.txt").read_text()


def test_those_that_run_beside_each_other_share_no_folder(changes, monkeypatch):
    """With CARGO_TARGET_DIR they tested each other's programs, and 15 changes of `iso` that are noticed seemed not to be."""
    monkeypatch.setenv("CARGO_TARGET_DIR", "one for all")
    changes(0, caught=["x"])
    assert "CARGO_TARGET_DIR" not in changes.how[-1]["env"] and "PATH" in changes.how[-1]["env"]


@pytest.mark.parametrize("code, caught", [(1, ["x"]), (4, []), (0, [])])
def test_a_cargo_mutants_that_breaks_has_noticed_nothing(changes, code, caught):
    good, out = changes(code, caught=caught)
    assert not good and "FAILED" in out


# --- the console, for those that drive one ---

class Console:
    """Stands for PCSX2 with a disc of ours: memory, and a clock that only moves when somebody waits."""
    REPORT, FLOW, PIECES, STATE, SHAPES = 0x1000, 0x4000, 0x5000, 0x6000, 0x7000

    def __init__(self, smoke, **end):
        self.smoke, self.now, self.words, self.log = smoke, 0.0, {}, []
        self.end = dict(errands=3, digest=0xABCD, free_kib=900) | end
        for name, v in dict(magic=0x4E4C494B, errands=self.end["errands"], free_kib=self.end["free_kib"], quests_at=self.STATE, goals_at=self.STATE + 0x100, placed_at=self.STATE + 0x200).items(): self.put(name, v)

    def put(self, name, v): self.words[self.REPORT + 4 * self.smoke.NAMES.index(name)] = v

    def sleep(self, seconds):
        self.now += seconds
        self.put("fields", int(self.now * 59.94 * self.end.get("pace", 1.0)))
        self.put("frames", int(self.now * 59.94 * self.end.get("pace", 1.0) / self.end.get("each", 2)))
        done = min(int(self.now / 5), self.end.get("done", self.end["errands"]))
        self.put("errand", done)
        for n, v in self.end.items():
            if n in self.smoke.NAMES and n != "errands": self.put(n, v)

    def peek(self, at, n): return [self.words.get(at + 4 * i, 0) for i in range(n)]
    def pine(self, what, data): self.words[struct.unpack_from("<I", data)[0]] = struct.unpack_from("<I", data, 4)[0]
    def ctl(self, *words): self.log.append(words[0]); return ""


def tool(monkeypatch, tmp_path, name, **end):
    """One of the tools for PCSX2, with that console in place of PCSX2."""
    engine = tmp_path / "kiln.elf"
    engine.write_bytes(b"\x7fELF this very engine")
    engine.with_suffix(".sym").write_text(f"{Console.REPORT | 0x80000000:08x} D report\n{Console.FLOW:08x} D flow\n{Console.PIECES:08x} D pieces\n")
    image = tmp_path / "disc.iso"
    image.write_bytes(b"before" + engine.read_bytes() + b"behind")
    for m in ("smoke", name): monkeypatch.delitem(sys.modules, m, raising=False)
    monkeypatch.setattr(sys, "argv", ["tool", str(image)])
    monkeypatch.setattr(pathlib.Path, "glob", lambda self, what: [engine])
    module = __import__(name)
    smoke = sys.modules["smoke"]
    monkeypatch.undo()
    monkeypatch.setattr(smoke, "symbol_address", lambda image, name="report": dict(report=Console.REPORT, flow=Console.FLOW, pieces=Console.PIECES, shapeland=Console.SHAPES)[name])
    console = Console(smoke, **end)
    monkeypatch.setattr(smoke, "ctl", console.ctl)
    monkeypatch.setattr(smoke, "as_dvd", str)
    monkeypatch.setattr(smoke, "ctlmod", types.SimpleNamespace(peek=console.peek, pine=console.pine))
    clock = types.SimpleNamespace(time=lambda: console.now, sleep=console.sleep)
    monkeypatch.setattr(smoke, "time", clock)
    monkeypatch.setattr(module, "time", clock)
    return module, console


# --- playthrough.py ---

def play(monkeypatch, tmp_path, capsys, *words, **end):
    module, console = tool(monkeypatch, tmp_path, "playthrough", **end)
    for at, word in end.get("memory", {}).items(): console.words[at] = word
    with pytest.raises(SystemExit) as code: module.main("disc.iso", *words)
    said = capsys.readouterr().out
    assert ("FAILED" in said) == bool(code.value.code) != said.endswith("ok\n")
    assert console.log[0] == "start" and console.log[-1] == "stop"
    return said


def test_a_disc_played_to_its_end(monkeypatch, tmp_path, capsys): assert "3 of 3 errands, digest 0000abcd" in play(monkeypatch, tmp_path, capsys, "0000abcd")


@pytest.mark.parametrize("why, end", [
    ("an errand could not be done", dict(done=2, stopped=1)),
    ("an errand could not be done", dict(done=2)),
    ("the PC came to 0000abcd", dict(digest=0xABCE)),
    ("room 0 was too slow", dict(each=3)),
    ("full lists or faults", dict(lost=1)),
    ("fields", dict(longest=7)),
    ("a piece of the land was missing", dict(memory={Console.PIECES + 4 * 15: 1})),
    ("speech did not come through", dict(memory={Console.FLOW + 4 * 10: 1})),
    ("music could not be read", dict(memory={Console.FLOW + 4 * 30: 1})),
    ("something of the new land was missing", dict(memory={Console.SHAPES + 4 * 4: 1})),
    ("stood up to 2 places outside", dict(memory={Console.SHAPES + 4 * 36: 2})),
    ("no errands", dict(errands=0)),
])
def test_a_disc_that_does_not_do_what_it_should(monkeypatch, tmp_path, capsys, why, end): assert why in play(monkeypatch, tmp_path, capsys, "0000abcd", "60", **end)


def test_what_came_out_otherwise_is_named(monkeypatch, tmp_path, capsys):
    (tmp_path / "end.state").write_bytes(end_of(0xABCE, [(0x111, 1, 10)], [(0x111, 1)], [(0x222, 4, 7)]))
    memory = {Console.STATE: 1 | 20 << 16, Console.STATE + 0x100: 1, Console.STATE + 0x200: 4 | 7 << 16}
    said = play(monkeypatch, tmp_path, capsys, str(tmp_path / "end.state"), memory=memory)
    assert "quest 00000111: here (1, 20), on the PC (1, 10)" in said and said.count("on the PC") == 1


def test_an_emulator_that_does_not_start(monkeypatch, tmp_path, capsys):
    module, console = tool(monkeypatch, tmp_path, "playthrough")
    console.words[Console.REPORT] = 0
    with pytest.raises(SystemExit) as code: module.main("disc.iso")
    assert code.value.code == "it did not start within two minutes" and console.log[-1] == "stop"


def test_a_disc_with_another_engine_is_not_read(monkeypatch, tmp_path):
    (tmp_path / "other.iso").write_bytes(b"another engine")
    module, _ = tool(monkeypatch, tmp_path, "playthrough")
    monkeypatch.undo()
    with pytest.raises(SystemExit, match="no kiln.elf"): sys.modules["smoke"].symbol_address(tmp_path / "other.iso")


# --- saves.py ---

def a_save(serial, version, data=b"where everybody is", magic=b"SAVE"):
    rest = struct.pack("<2I", 20 + len(data), serial) + data
    return struct.pack("<4s2I", magic, version, zlib.crc32(rest)) + rest


@pytest.fixture
def saver(monkeypatch, tmp_path):
    """saves.py with a card that holds `files`, a console that does what `ends` says, and a playcheck that comes to a digest."""
    module, console = tool(monkeypatch, tmp_path, "saves")
    it = types.SimpleNamespace(module=module, files={}, lost=[], ends=[], pc=(0, "9 of 9 errands, digest 0000abcd, 0 dead"), version=module.VERSION)
    monkeypatch.setattr(module, "OUT", tmp_path)
    monkeypatch.setattr(module, "CARDS", tmp_path)
    monkeypatch.setattr(module.memcard, "Card", lambda path: types.SimpleNamespace(files=lambda: it.files.items(), wrong=[], room=lambda: (100, it.lost)))
    monkeypatch.setattr(module, "play", lambda tools, name, what, *more, seconds=0: it.ends.pop(0))
    monkeypatch.setattr(module.subprocess, "run", lambda words, **more: subprocess.CompletedProcess(words, *it.pc, ""))
    return it


def saved(it, first=1): return {"KILN0000ABCD/save0": a_save(first, it.version), "KILN0000ABCD/save1": a_save(first + 1, it.version), "KILN0000ABCD/icon.sys": b"", "KILN0000ABCD/jar.ico": b""}


ENDS = dict(saves=2, loads=0, said="saved", digest=1), dict(saves=0, loads=1, said="loaded", digest=0xABCD)


def test_a_game_that_goes_on_from_its_save(saver):
    saver.files, saver.ends = saved(saver), list(ENDS)
    assert saver.module.tale(["disc", "playcheck", "files"])


@pytest.mark.parametrize("what", ["another end", "saved once", "a damaged save", "another version", "clusters of nobody", "not loaded", "playcheck stopped", "playcheck broke"])
def test_a_game_that_does_not(saver, what):
    saver.files, saver.ends = saved(saver), [dict(e) for e in ENDS]
    name = "KILN0000ABCD/save1"
    if what == "another end": saver.ends[1]["digest"] = 0xABCE
    elif what == "saved once": saver.ends[0]["saves"] = 1
    elif what == "a damaged save": saver.files[name] = saver.files[name][:-1] + b"?"
    elif what == "another version": saver.files[name] = a_save(2, saver.version - 1)
    elif what == "clusters of nobody": saver.lost = [77]
    elif what == "not loaded": saver.ends[1].update(loads=0, said="failed")
    elif what == "playcheck stopped": saver.pc = 1, "4 of 9 errands, the next one FAILED, digest 0000abcd, 0 dead"  # the same number by chance says nothing
    elif what == "playcheck broke": saver.pc = 101, "thread 'main' panicked"
    try: good = saver.module.tale(["disc", "playcheck", "files"])
    except SystemExit as end: good = not end.code
    assert not good


def test_cases_are_told_by_name(saver, capsys):
    m = saver.module
    with mock.patch.object(m, "CASES", [m.no_card, m.nothing_there]):
        saver.ends = [dict(said="no_card", saves=0), dict(said="no_save")]
        assert m.main(["disc", "playcheck", "files"]) and capsys.readouterr().out.endswith("ok\n")
        saver.ends = [dict(said="no_card", saves=0), dict(said="loaded")]
        assert not m.main(["disc", "playcheck", "files"]) and "FAILED: nothing_there" in capsys.readouterr().out
        with pytest.raises(SystemExit, match="nothing_her"): m.main(["disc", "playcheck", "files", "nothing_her"])


def test_a_card_is_made_and_read(tmp_path):
    (tmp_path / "card").write_bytes(raw := memcard.empty())
    card = memcard.Card(tmp_path / "card")
    assert dict(card.files()) == {} and card.room() == (memcard.LAST - 1, []) and card.wrong == []
    (tmp_path / "card").write_bytes(raw[:3] + b"?" + raw[4:])
    assert memcard.Card(tmp_path / "card").formatted is False
    at = memcard.FIRST_FAT * 2 * 528 + 5
    (tmp_path / "card").write_bytes(raw[:at] + bytes([raw[at] ^ 4]) + raw[at + 1:])
    assert memcard.Card(tmp_path / "card").wrong


# --- names that stand in two places ---

def struct_of(file, name):
    """[(is a float, name)] of a struct of the engine; an array counts for each of its places."""
    body = re.sub(r"//.*", "", re.search(rf"^struct {name} \{{(.*?)^\}}", (check.ROOT / file).read_text(encoding="utf-8"), re.S | re.M)[1])
    return [(kind == "float", n + i) for kind, names in re.findall(r"\b(u32|float) ([^;]+);", body) for word in names.split(",") for n, size in [re.match(r"\s*(\w+)(?:\[(\d)\])?", word).groups()] for i in (map(str, range(int(size))) if size else [""])]


def test_the_names_of_the_report_are_the_engines():
    fields = re.search(r"^FIELDS = \((.*?)\)\.split", (check.ROOT / "tools/smoke.py").read_text(encoding="utf-8"), re.S | re.M)[1]
    tool = [(f.endswith(":f"), f.split(":")[0]) for f in "".join(re.findall(r'"(.*?)"', fields)).split()]
    ours = dict(feet0="x", feet1="y", feet2="z", at0="at_x", at1="at_y", at2="at_z")
    assert tool == [(real, ours.get(n, n)) for real, n in struct_of("runtime/ee/report.h", "Report")]


@pytest.mark.parametrize("file, name", [("tools/land_walk.py", "NAMES"), ("tools/playthrough.py", "LAND")])
def test_the_names_of_the_land_are_the_engines(file, name):
    words = re.search(rf'^{name} = \(?"(.*?)"\)?\.split', (check.ROOT / file).read_text(encoding="utf-8"), re.M)[1].split()
    engine = struct_of("runtime/ee/pieces.h", "Pieces")
    assert [w.split(":")[0] for w in words] == [n for _, n in engine][:len(words)]
    assert name == "LAND" or [w.endswith(":f") for w in words] == [real for real, _ in engine][:len(words)]


def test_the_news_of_the_cards_are_the_engines(saver):
    said = re.search(r"enum class CardNews : uint8_t \{(.*?)\}", (check.ROOT / "runtime/play/keeper.h").read_text(encoding="utf-8"), re.S)[1]
    assert [w.lower() for w in re.findall(r"\w+", re.sub(r"//.*", "", said))] == saver.module.NEWS


def test_working_copies_do_not_share_an_emulator():
    import socket
    import pcsx2ctl
    first = pcsx2ctl.free_port("a copy")
    with socket.socket() as other:
        other.bind(("127.0.0.1", first))
        other.listen()
        assert pcsx2ctl.free_port("a copy") != first


# --- vu1_breaks.py ---

def test_a_break_of_vu1s_program_is_noticed_harmless_or_a_hole(monkeypatch):
    right, _ = vu1_breaks.RIGHT
    divides = next(i for i, pair in enumerate(right) if pair[1][0] == "div")
    assert vu1_breaks.ask((divides, 1, "left out"))[1] == "noticed"
    monkeypatch.setattr(vu1_breaks, "noticed", lambda program, at: False)  # a test that is blind
    assert vu1_breaks.ask((divides, 1, "left out"))[1] == "a hole"
    assert vu1_breaks.ask((1, 0, "after the next"))[1] == "harmless"


def test_vu1s_program_was_looked_at_as_it_is(tmp_path, monkeypatch):
    monkeypatch.setattr(vu1_breaks, "KEPT", tmp_path / "kept.txt")
    assert not vu1_breaks.main(["seen"])
    vu1_breaks.KEPT.write_text(f"# about\nsources {vu1_breaks.number()}\n")
    assert vu1_breaks.main(["seen"])
    monkeypatch.setattr(vu1_breaks, "RIGHT", (vu1_breaks.RIGHT[0][:-1], vu1_breaks.RIGHT[1]))
    assert not vu1_breaks.main(["seen"])
