# Rules for AI agents

This file is for programs that write code here: Claude Code, Codex, Gemini and others. What people have to know is in [CONTRIBUTING.md](CONTRIBUTING.md), and all of it holds for agents too. Read it first, then [docs/architecture.md](docs/architecture.md).

## What stays on the PC of the one you work for

Everything in this repository can be read by everybody, for ever: GitHub keeps the old text of a pull request when it is changed. So none of this goes into a commit, its message, the name of a branch, a pull request, an issue, a log or a picture:

- **A link to your talk with them**, also one that only they can open. No `Claude-Session:` line, no address of a chat.
- Their name, their mail address, the names of their accounts and of the folders on their PC. Commits carry the name they chose and GitHub's `noreply` address.
- Keys, passwords, and what is in the settings of their programs.
- What they told you, their notes and their plans, unless they asked you to publish it.

Nothing of it goes into a question to a search engine or to another service either. If something got out all the same, say so at once. Do not hide it with a forced push.

## What needs a word from them

- Joining into `main`, a release, and any setting of the repository.
- A forced push, rewritten history, and deleting what you did not make.
- Downloading and installing programs.

Work on a branch and open a pull request.

## Commits

- The first line is that of [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): `fix(converter): keep the voices of mods`. See [CONTRIBUTING.md](CONTRIBUTING.md#commit-messages).
- One commit holds one change, with its test, and all tests pass with it.
- Name yourself as a co-author if your program does so. That line is welcome; the link to the talk is not.

`python tools/check.py guard` switches on a hook that looks at each message and each file for these things. GitHub looks once more. Do not go around it with `--no-verify`.

## What you say about your work

- Write only what you saw. "Tested" means that you ran it; say what you did not run.
- A test that never failed shows nothing: see it fail without your change.
- No code of NVForever goes into `runtime/`, also not in another language. Nothing from the game goes into the repository. [CONTRIBUTING.md](CONTRIBUTING.md#where-code-and-content-may-come-from) says why.
