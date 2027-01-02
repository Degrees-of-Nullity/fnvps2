"""Tests of tools/check_messages.py. What is private here is put together from halves, or the check of the files would find it."""
import subprocess, sys
import pytest
import check_messages as c

TALK = "https://claude" + ".ai/code/session_0123456789"


@pytest.mark.parametrize("text", [
    "fix(converter): keep the voices of mods", "feat!: another kind of save", "docs: say how to build it\n\nBecause nobody could.\n\nCo-Authored-By: An AI <noreply" + "@anthropic.com>",
    "Merge pull request #7 from somewhere/else\n\nci: look at messages", 'Revert "fix: a thing"', "build(deps): newest libraries\n# a word of git's own\n", "\n\nfix: after empty lines",
    "fix: written by <26222301+somebody" + "@users.noreply.github.com>", "docs: the address in it is name" + "@example.org", ""])
def test_good_messages(text): assert c.message(text) == []


@pytest.mark.parametrize("text, word", [
    ("Two faults mended", "does not begin"), ("fixed: a thing", "does not begin"), ("fix a thing", "does not begin"), ("Fix: a thing", "does not begin"), ("fix:a thing", "does not begin"),
    ("fix(The Converter): a thing", "does not begin"), ("fix: " + "long " * 20, "letters"), ("fix: a thing\nand more", "second line")])
def test_wrong_form(text, word): assert [w for w in c.message(text) if word in w], text


@pytest.mark.parametrize("text, what", [
    (TALK, "talk"), ("Claude-" + "Session: 12", "talk"), ("see chatgpt" + ".com/share/abc", "talk"), ("by somebody.else" + "@gmail.com", "mail"),
    ("task [12](https://jules" + ".google.com/task/12)", "talk"), ("https://jules" + ".google.com/session/12", "talk"), ("https://antigravity" + ".google.com/remote/12", "talk"), ("https://antigravity" + ".google/r/12", "talk"),
    ("in C" + ":" + "\\Users\\somebody\\x", "folder"), ("in c" + ":/us" + "ers/somebody", "folder"), ("under /home" + "/somebody/work", "folder"), ("with ghp" + "_" + "a1" * 12, "key")])
def test_private_things(text, what):
    assert what in " ".join(c.message(f"fix: a thing\n\n{text}\n"))
    assert what in " ".join(c.private(f"one\ntwo\n{text}")) and "line 3" in c.private(f"one\ntwo\n{text}")[0]


def test_links_that_are_no_talk(): assert c.private("made with https://claude.com/claude-code, and https://docs.claude.com/home/users; see https://jules.google/docs/faq/ and https://antigravity.google/docs/remote-agents, or https://antigravity.google") == []


def test_a_pull_request_is_looked_at_as_a_whole(monkeypatch, capsys):
    monkeypatch.setenv("TITLE", "fix: a thing"), monkeypatch.setenv("BODY", "What and why.")
    assert c.main(["--pull-request"]) == 0
    monkeypatch.setenv("BODY", f"What and why.\n\n{TALK}")
    assert c.main(["--pull-request"]) == 1 and "the text, line 3" in capsys.readouterr().err
    monkeypatch.setenv("TITLE", "A thing"), monkeypatch.setenv("BODY", "")
    assert c.main(["--pull-request"]) == 1 and "the title" in capsys.readouterr().err


def test_commits_and_files_of_a_repository(tmp_path):
    def git(*words): return subprocess.run(["git", "-c", "user.name=n", "-c", "user.email=n" + "@example.org", "-c", "core.hooksPath=", *words], cwd=tmp_path, check=True, capture_output=True, text=True).stdout
    git("init", "-q", "-b", "main")
    for k, text in enumerate(["the first", "feat: the second", f"fix: the third\n\n{TALK}"]):
        (tmp_path / "a.txt").write_text(f"{k}\n"), git("add", "-A"), git("commit", "-q", "-m", text)
    for name in ("tools", "tools/licences"): (tmp_path / name).mkdir()
    (tmp_path / "tools/check_messages.py").write_bytes((c.ROOT / "tools/check_messages.py").read_bytes())
    def asked(word): return subprocess.run([sys.executable, "tools/check_messages.py", word], cwd=tmp_path, capture_output=True, text=True, check=False)
    assert asked("HEAD~2..HEAD~1").returncode == 0
    last = asked("HEAD~1..HEAD")
    assert last.returncode == 1 and "talk" in last.stderr
    assert asked("--files").returncode == 0
    (tmp_path / "tools/licences/x.txt").write_text("by one" + "@kernel.org\n"), (tmp_path / "b.md").write_text("one\n\u00e9 two" + "@kernel.org\n", encoding="utf-8"), (tmp_path / "c.bin").write_bytes(b"\0 x" + b"@kernel.org")
    assert asked("--files").returncode == 0, "not added yet"
    git("add", "-A")
    found = asked("--files")
    assert found.returncode == 1 and "b.md, line 2" in found.stderr and "x.txt" not in found.stderr and "c.bin" not in found.stderr


def test_the_hook_asks_it():
    hook = (c.ROOT / "tools/hooks/commit-msg").read_text(encoding="utf-8")
    assert 'tools/check_messages.py "$1"' in hook
