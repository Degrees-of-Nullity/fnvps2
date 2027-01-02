# Helping

Playing it and telling us what went wrong is the most useful thing you can do.

## Reporting a fault

Open an issue. The form asks for the version, what you did and what you saw. A screenshot helps, and so does the place: what you were standing next to, or which quest was on. Look into [docs/release.md](docs/release.md#what-is-not-there-or-not-right-yet) first; many things are known to be missing.

Please never attach the disc image, files of the game, or a BIOS, and do not ask for them here.

If you have run it on a real console, tell us in any case. Nobody has done that yet.

## Changing the code

Open an issue before you begin something large, so that two people do not do the same work.

1. Build it: [docs/development.md](docs/development.md). How the parts fit together: [docs/architecture.md](docs/architecture.md).
2. Write the test that fails without your change, then the change. Tests must not need the game. If one does, mark it `#[ignore]` and read its folder from the variable `FNVPS2_GAME`.
3. A fault gets a row in [docs/bugs.md](docs/bugs.md) that says how it was found and which test would see it come back.
4. `python tools/check.py guard`, once, lets git look at each of your commits before it is made (about 20 seconds). Run `python tools/check.py quick`, and for larger changes `python tools/check.py full`.

## Commit messages

The first line has the form of [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/): what kind of change it is, the part it is in if that helps, and what is right now.

```
fix(converter): keep the voices of mods

Loose sounds did not count for what is kept between two runs, so a disc
was made with the old voices.
```

The kinds are `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style` and `revert`. An `!` before the colon says that old saves or old discs no longer fit. One commit holds one change, and all tests pass with it. The title of a pull request has the same form. The first commit, 0.1.0, is older than this rule.

Nothing private belongs into a message, a pull request or a file: no mail address but GitHub's `noreply` one, no folder of your PC, no link to a talk with an AI assistant. The hook of step 4 and GitHub look for both. If you work with an AI agent, it finds its rules in [AGENTS.md](AGENTS.md).

## How a change gets into `main`

Nobody pushes to `main`, not even the author of the project. Each change has a branch of its own, named after its kind and what it is about (`fix/voices-of-mods`), and a pull request against `main`. It is merged when

- the three checks on GitHub have passed: the tests of the PC program, the build of the engine, and the words of the commits;
- somebody who did not write it has read it. That may be an AI agent, and the pull request says so then;
- `python tools/check.py full` has passed on a PC that has the game (the author runs it if you cannot), if the change can alter what is on a disc;
- it stands on the newest `main`.

It is merged by rebase, so the history is one line, and each commit in it is one that somebody wrote to be read. Put them in order before you open the pull request: one change for each, in the order in which one understands them, and no "wip", no "correct the last commit" and no merges. What has to be mended afterwards gets a commit of its own. If that would leave a mess, a new branch and a new pull request take the place of the old ones.

The text of a pull request says what is different for a player or a developer, how it was tried, and what was not tried.

## Rules that are easy to miss

- No code from NVForever goes into `runtime/`, also not translated into C++, because the engine is linked with ps2sdk: see [licences.md](docs/licences.md). Rules and numbers may come from there. `converter/crates/gamedata` may use its code.
- `runtime/core`, `runtime/story` and `runtime/play` must not know the console, so that they can be tested on the PC. Only `converter/crates/gamedata` may use NVForever. `tools/check_modules.py` looks after both.
- Nothing is changed inside `third_party`.
- A new kind of file on the disc, or a change to one, is described in `format/`, and its reader must refuse a damaged file.

## Where code and content may come from

- Nothing from the game may be in the repository: no model, picture, sound, text or line of dialogue, and nothing converted from them. Name people and quests by their numbers, or in a tool by the ids that the game's files give them.
- No code or documents from Sony's own development kit, and none from leaks.
- Code of others only if its licence goes together with GPL-3.0-or-later. Add it to [docs/licences.md](docs/licences.md).

Your change will be under the licence of the project, GPL-3.0-or-later.
