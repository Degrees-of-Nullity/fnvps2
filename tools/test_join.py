"""A join into `joined` is refused unless check.py held for exactly these sources: tools/hooks, tried in small projects made for it."""
import contextlib, io, pathlib, shutil, subprocess, tempfile, unittest

import check


class Join(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        """The project that each test has a copy of: `joined`, and `part` with one more file."""
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        cls.addClassCleanup(folder.cleanup)
        cls.made = made = cls()
        made.root = pathlib.Path(folder.name) / "main"
        made.root.mkdir()
        made.git("init", "-q", "-b", "joined")
        with open(made.root / ".git/config", "a") as f: f.write("[user]\nname = nobody\nemail = nobody@example.org\n[core]\nautocrlf = false\n")
        shutil.copytree(check.ROOT / "tools/hooks", made.root / "tools/hooks")
        (made.root / "engine").write_text("one\n")
        made.git("add", "-A")
        made.git("update-index", "--add", "--cacheinfo", f"160000,{'5' * 40},{check.SUBMODULE}")
        made.git("commit", "-q", "-m", "begin")
        made.nvforever("5" * 40)
        with contextlib.redirect_stdout(io.StringIO()): check.guard(made.root)
        made.git("switch", "-q", "-c", "part")
        made.write("part", "new\n")

    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.root = pathlib.Path(folder.name) / "main"
        shutil.copytree(self.made.root, self.root)

    def git(self, *words, fails=False, root=None):
        done = subprocess.run(["git", *words], cwd=root or self.root, check=False, capture_output=True, text=True)
        self.assertEqual(done.returncode != 0, fails, f"git {words}: {done.stdout}{done.stderr}")
        return done.stdout + done.stderr

    def write(self, name, text):
        (self.root / name).write_text(text)
        self.git("add", name)
        self.git("commit", "-q", "-m", name)

    def nvforever(self, at):
        (self.root / ".git/modules" / check.SUBMODULE).mkdir(parents=True, exist_ok=True)
        (self.root / ".git/modules" / check.SUBMODULE / "HEAD").write_text(at + "\n")

    def begin(self):
        """As joins are made: everything but the commit."""
        self.git("switch", "-q", "joined")
        self.write("engine", "two\n")
        self.git("merge", "-q", "--no-commit", "part")

    def test_a_join_that_nobody_checked_is_refused(self):
        self.begin()
        self.assertIn("REFUSED", self.git("commit", "-q", "-m", "join", fails=True))

    def test_a_join_that_was_checked_is_made(self):
        self.begin()
        self.assertIn("may be joined", check.held(check.sources(self.root), self.root))
        self.git("commit", "-q", "-m", "join")
        self.assertEqual(len(self.git("log", "-1", "--format=%P").split()), 2)

    def test_what_is_changed_after_the_check_is_refused(self):
        self.begin()
        check.held(check.sources(self.root), self.root)
        (self.root / "engine").write_text("three\n")
        self.git("add", "engine")
        self.assertIn("REFUSED", self.git("commit", "-q", "-m", "join", fails=True))

    def test_a_file_that_nobody_added_is_no_part_of_the_join(self):
        self.begin()
        (self.root / "helps").write_text("the tests only pass with this\n")
        check.held(check.sources(self.root), self.root)
        self.assertIn("REFUSED", self.git("commit", "-q", "-m", "join", fails=True))

    def test_a_merge_that_commits_by_itself_is_asked_too(self):
        self.git("switch", "-q", "joined")
        self.assertIn("REFUSED", self.git("merge", "-q", "part", fails=True))  # `joined` would only be moved forward

    def test_checked_in_one_copy_joined_in_another(self):
        copy = self.root.parent / "copy"
        self.git("worktree", "add", "-q", copy, "joined")
        self.git("merge", "-q", "part", fails=True, root=copy)
        self.assertIn("may be joined", check.held(check.sources(self.root), self.root))  # `part` holds all that `joined` does
        self.git("commit", "-q", "-m", "join", root=copy)

    def test_other_commits_are_asked_nothing(self):
        self.git("switch", "-q", "joined")
        self.write("engine", "two\n")
        self.git("switch", "-q", "part")
        self.git("merge", "-q", "--no-edit", "joined")

    def test_what_changed_while_it_ran_is_not_held(self):
        before = check.sources(self.root)
        (self.root / "engine").write_text("three\n")
        self.assertIn("no leave", check.held(before, self.root))
        self.assertFalse((self.root / ".git/checked").exists())

    def test_another_nvforever_is_not_held(self):
        self.nvforever("6" * 40)
        self.assertIn("no leave", check.held(check.sources(self.root), self.root))


if __name__ == "__main__":
    unittest.main()
