"""Tests that package.py refuses leaks of e-mail addresses, PC paths, and game content."""
import os
import subprocess
import sys

import pytest

import package


def clean_files():
    return {
        "fnvps2.exe": b"MZ" + b"\0" * 64,
        "kiln.elf": b"\x7fELF" + b"\0" * 64,
        "READ ME.txt": b"Plain guide.",
        "LICENSE.txt": b"GPL",
    }


def test_clean_bundle_passes():
    package.check(clean_files(), [r"D:\private\checkout"])


@pytest.mark.parametrize(("where", "blob", "expected"), [
    ("READ ME.txt", b"contact " + b"name" + b"@" + b"example.invalid", "e-mail"),
    ("fnvps2.exe", b"MZ" + ("a" + "@" + "b.co").encode("utf-16-le"), "e-mail"),
    ("READ ME.txt", r"D:\private\checkout".encode(), "folder of this PC"),
    ("fnvps2.exe", b"MZ" + r"d:/private/checkout".encode("utf-16-le"), "folder of this PC"),
    ("READ ME.txt", b"C:" + b"\\Users\\" + b"player\\file", "user folder path"),
    ("fnvps2.exe", b"MZ" + b"ROOM\x03\0\0\0", "a converted room"),
    ("fnvps2.exe", b"MZ" + b"LAND\x03\0\0\0", "a converted land file"),
    ("fnvps2.exe", b"MZ" + b"STRY\x10\0\0\0", "a story file"),
    ("fnvps2.exe", b"MZ" + b"CAST\x01\0\0\0", "a cast file"),
    ("fnvps2.exe", b"MZ" + b"MODL\x02\0\0\0", "a models file"),
    ("READ ME.txt", b"TES4" + b"\0" * 20 + b"HEDR", "a plugin"),
])
def test_leaks_are_refused(where, blob, expected):
    files = clean_files()
    files[where] = blob
    with pytest.raises(SystemExit, match=expected):
        package.check(files, [r"D:\private\checkout"])


def test_newer_versions_of_our_files_are_known_too():
    for name in (b"STRY\x11\0\0\0", b"CAST\x02\0\0\0", b"MODL\x03\0\0\0", b"FILM\x02\0\0\0"):
        with pytest.raises(SystemExit, match="in it"):
            package.check(clean_files() | {"kiln.elf": b"\x7fELF" + name}, [])


def test_the_engine_as_large_as_it_is_fits_and_one_with_a_room_does_not():
    package.check(clean_files() | {"kiln.elf": b"\x7fELF" + b"\0" * 1_200_000}, [])
    with pytest.raises(SystemExit, match="room built in"):
        package.check(clean_files() | {"kiln.elf": b"\x7fELF" + b"\0" * 2_200_000}, [])


def test_pages_become_plain_text():
    page = "# The kiln\n\nIt is **hot**, see [the wheel](guide.md#wheel).\nMind *it*.\n\n| Button | |\n|---|---|\n| R1 | fire |\n| left, right | turn it |\n\n- one\n  more\n- two\n"
    assert package.plain(page) == "THE KILN\n\nIt is hot, see the wheel. Mind it.\n\nR1           fire\nleft, right  turn it\n\n- one more\n- two\n"


def test_a_long_name_in_a_table_stands_on_a_line_of_its_own():
    page = "| What | |\n|---|---|\n| short | one |\n| a name that is much longer than thirty letters | words of a low-poly thing " + "and more " * 12 + "|\n"
    lines = package.plain(page).splitlines()
    assert lines[1] == "a name that is much longer than thirty letters" and lines[2].startswith(" " * 32 + "words of a low-poly")
    assert all(line.startswith(" " * 32) for line in lines[2:]) and max(map(len, lines)) <= 96


def test_players_are_told_no_numbers_for_who_works_on_it():
    page = "# x\n\n## What is not there or not right yet\n\nFor players; the rest is ours.\nSnow is missing.\n\nThe steps one by one are in [development.md](development.md), for who works on it.\n\n## Next\n"
    assert package.not_there(page).splitlines() == ["WHAT IS NOT THERE OR NOT RIGHT YET", "", "Snow is missing."]


def test_the_pages_for_players_are_there_and_hold_no_marks():
    docs = package.ROOT / "docs"
    guide = package.plain((docs / "guide.md").read_text(encoding="utf-8"))
    missing = package.not_there((docs / "release.md").read_text(encoding="utf-8"))
    for text in (guide, missing, package.READ_ME.format(version="1", source="")):
        assert len(text) > 1500 and max(map(len, text.splitlines())) <= 100
        assert not any(mark in text for mark in ("**", "`", "](", "|", ".md"))
    assert "CROSS" in guide and "Not there" in missing and "How long the first disc takes" in missing


def test_a_package_without_a_licence_is_refused(tmp_path):
    (tmp_path / "src").mkdir()
    bare = {"name": "kiln", "version": "1", "source": "crates", "manifest_path": str(tmp_path / "Cargo.toml"), "authors": ["A Potter <potter@example.invalid>"], "repository": "there"}
    with pytest.raises(SystemExit, match="no licence file"):
        package.notices([bare | {"license": "MIT"}])
    said = package.notices([bare | {"license": "GPL-3.0-or-later"}])
    assert "By A Potter, there" in said and "@" not in said
    assert "Konstantin Shishkov" in package.notices([bare | {"name": "infinitier_bik_decoder", "license": "GPL-3.0-or-later"}])


def test_third_party_licence_notice_is_allowed():
    files = clean_files()
    files["licences/newlib.txt"] = b"Copyright " + b"author" + b"@" + b"example.invalid"
    package.check(files, [r"D:\private\checkout"])


def test_an_engine_older_than_its_sources_is_refused(tmp_path):
    (tmp_path / "runtime/play").mkdir(parents=True)
    (tmp_path / "build/runtime").mkdir(parents=True)
    source, engine = tmp_path / "runtime/play/keeper.cpp", tmp_path / "build/runtime/kiln.elf"
    source.write_text("one")
    engine.write_bytes(b"\x7fELF")
    (engine.parent / "keeper.d").write_text("../build/runtime/keeper.o: play/keeper.cpp \\\n play/gone.h /elsewhere/kernel.h\n")
    os.utime(source, (1000, 1000))
    os.utime(engine, (2000, 2000))
    package.fresh(engine, tmp_path)
    os.utime(source, (3000, 3000))
    with pytest.raises(SystemExit, match="keeper.cpp is newer"):
        package.fresh(engine, tmp_path)
    os.utime(source, (1000, 1000))
    package.fresh(engine, tmp_path)
    # What no *.d names: the programs of the other processor, what joins them to the engine, and a list that is read as text.
    for name in ("iop/raw.c", "ee/modules.S", "story/functions.def"):
        other = tmp_path / "runtime" / name
        other.parent.mkdir(parents=True, exist_ok=True)
        other.write_text("one")
        (engine.parent / "keeper.d").write_text("../build/runtime/keeper.o: play/keeper.cpp story/functions.def\n")
        with pytest.raises(SystemExit, match="is newer"):
            package.fresh(engine, tmp_path)
        os.utime(other, (1000, 1000))
        package.fresh(engine, tmp_path)
    (engine.parent / "keeper.d").unlink()
    with pytest.raises(SystemExit, match="what the engine was made from"):
        package.fresh(engine, tmp_path)


def test_a_release_is_made_of_what_is_committed(tmp_path):
    git = lambda *a: subprocess.run(["git", "-C", str(tmp_path), "-c", "user.name=A Potter", "-c", "user.email=potter@example.invalid", *a], check=True, capture_output=True)
    git("init", "-q")
    (tmp_path / "bowl.txt").write_text("clay")
    git("add", "bowl.txt")
    git("commit", "-q", "-m", "a bowl")
    (tmp_path / "notes.txt").write_text("nobody asked for them")
    package.committed(tmp_path)
    (tmp_path / "bowl.txt").write_text("glazed")
    with pytest.raises(SystemExit, match="bowl.txt"):
        package.committed(tmp_path)


if __name__ == "__main__":
    sys.exit(pytest.main([__file__]))


def test_a_release_says_where_its_source_is():
    assert "https://example.invalid/pots" in package.whence("https://example.invalid/pots", False)
    assert "not to be given" in package.whence(None, True)
    for source in (None, "", "somewhere", "https://"):
        with pytest.raises(SystemExit, match="--source"): package.whence(source, False)
