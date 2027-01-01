"""A join into a branch `dev/...` or `release/...` is refused unless check.py held for exactly these sources: tools/hooks, tried in small projects made for it."""
import contextlib, io, pathlib, shutil, subprocess, tempfile, unittest

import check


class Join(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        """The project that each test has a copy of: `dev/0.2`, `release/0.1` at the same place, and `part` with one more file."""
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        cls.addClassCleanup(folder.cleanup)
        cls.made = made = cls()
        made.root = pathlib.Path(folder.name) / "main"
        made.root.mkdir()
        made.git("init", "-q", "-b", "dev/0.2")
        with open(made.root / ".git/config", "a") as f: f.write("[user]\nname = nobody\nemail = nobody@example.org\n[core]\nautocrlf = false\n")
        shutil.copytree(check.ROOT / "tools/hooks", made.root / "tools/hooks")
        (made.root / "engine").write_text("one\n")
        made.git("add", "-A")
        made.git("update-index", "--add", "--cacheinfo", f"160000,{'5' * 40},{check.SUBMODULE}")
        made.git("commit", "-q", "-m", "begin")
        made.git("branch", "release/0.1")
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
        self.git("switch", "-q", "dev/0.2")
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
        self.git("switch", "-q", "dev/0.2")
        self.assertIn("REFUSED", self.git("merge", "-q", "part", fails=True))  # `dev/0.2` would only be moved forward

    def test_a_release_is_asked_as_well(self):
        self.git("switch", "-q", "release/0.1")
        self.assertIn("REFUSED", self.git("merge", "-q", "part", fails=True))
        self.git("merge", "--abort")
        self.git("merge", "-q", "--no-commit", "part")
        self.assertIn("REFUSED", self.git("commit", "-q", "-m", "join", fails=True))
        self.assertIn("may be joined", check.held(check.sources(self.root), self.root))
        self.git("commit", "-q", "-m", "join")

    def test_checked_in_one_copy_joined_in_another(self):
        copy = self.root.parent / "copy"
        self.git("worktree", "add", "-q", copy, "dev/0.2")
        self.git("merge", "-q", "part", fails=True, root=copy)
        self.assertIn("may be joined", check.held(check.sources(self.root), self.root))  # `part` holds all that `dev/0.2` does
        self.git("commit", "-q", "-m", "join", root=copy)

    def test_other_commits_are_asked_nothing(self):
        self.git("switch", "-q", "dev/0.2")
        self.write("engine", "two\n")
        self.git("switch", "-q", "part")
        self.git("merge", "-q", "--no-edit", "dev/0.2")

    def looks(self, says):
        """The project gets a check of its own, and has it in its next commit."""
        (self.root / "tools/check.py").write_text(f"import os, sys\n{says}\n")
        (self.root / "engine").write_text("looked at\n")
        self.git("add", "-A", "tools", "engine")

    def test_a_commit_that_the_quick_look_refuses_is_not_made(self):
        self.looks("print('the look says no', sys.argv[1:]); sys.exit(1)")
        self.assertIn("the look says no ['commit']", self.git("commit", "-q", "-m", "engine", fails=True))

    def test_a_commit_that_the_quick_look_lets_through_is_made(self):
        self.looks("sys.exit(0)")
        self.git("commit", "-q", "-m", "engine")

    def test_the_look_does_not_work_on_the_repository_that_asked(self):
        """What git tells its hooks would lead every git that a test calls into this repository."""
        self.looks("told = [k for k in os.environ if k in ('GIT_DIR', 'GIT_INDEX_FILE', 'GIT_WORK_TREE', 'GIT_PREFIX')]; print('told', told); sys.exit(bool(told))")
        self.git("commit", "-q", "-m", "engine")
        copy = self.root.parent / "copy"
        self.git("worktree", "add", "-q", copy, "-b", "other")
        (copy / "engine").write_text("four\n")
        self.git("add", "engine", root=copy)
        self.git("commit", "-q", "-m", "engine", root=copy)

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
