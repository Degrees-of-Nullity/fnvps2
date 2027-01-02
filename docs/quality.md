# From a wish to a disc: what is written first, and what is run after

Written on 2026-12-24, before the missing parts were built. Until then the project had 504 tests, most of them with inputs by chance, one TLA+ model and one Z3
check, and **no** fuzzer, **no** sanitizer, **no** measure of what the tests reach, and no command that runs everything. The Z3 check was broken for ten hours
before anyone ran it.

## What each wish leaves behind
Quality goes before quantity: a version waits for its parts, and a part waits for its papers. That holds for what the game does, and as much for how fast, how large, how smooth and how safe it is.

| Step | What is left behind | Where |
|---|---|---|
| The wish: what somebody wants | one sentence with a number, such as REQ-10 | [requirements.md](requirements.md) |
| The specification: when the wish is fulfilled | laws: numbered sentences that must always hold, such as 24.6, each with the figure that decides | [invariants.md](invariants.md) |
| The design | what was chosen, what was turned down and why, what it costs in time and memory | the page of its subject in `docs/`; a file's form in `format/` |
| Formal verification | a model or a proof; or one sentence that says why a test is the better tool here | [proofs](../proofs), [testing.md](testing.md) |
| The code | the number of the law in a comment, at the place that keeps it | `runtime/`, `converter/` |
| The tests | each seen to fail without the change | named in the row of the law |
| The acceptance | `yes`, from the owner alone, who has seen or played it | [requirements.md](requirements.md) |

[how-we-check.md](how-we-check.md) follows one wish through all of this. `python tools/trace.py <number>` prints all that hangs on a wish or a law, and the checks refuse a name, path, heading or number that leads nowhere. They also ask each wish for its design page and its model or proof (or a non-empty `No model:` reason), refusing any new wish that leaves either out.

On 2 January 2027, of the 48 wishes in the list, 16 had no law, 14 had no design page and 33 had no formal verification or reason for none. They came before these rules; older wishes without a design or formal entry sit on shrinking lists in `tools/trace.py` (`DESIGN_GRACE`, `FORMAL_GRACE`) and get theirs when their part is worked on next.

## Before the code: the design is written so that it can be wrong
| The question is | Written as | Looked at with |
|---|---|---|
| in what order things happen: several units, a disc, memory that is used again | a TLA+ model with what must never happen; **then** the code, action by action | TLC, all states of a small world; each wait left out once |
| arithmetic, bits, a program for VU1 | the plain definition | all inputs if they can be counted; else by chance against the definition, and every instruction broken once (`vu1.md`) |
| what the original's rules give | the rule's name in NVForever | the same 10,000 cases through theirs and ours |
| a file | `format/*.md`, with what a reader must refuse | a `*_check` function, tests that damage every byte, the fuzzer |
| how long, how large, how alike | a table of predictions with the number that decides | a measurement; the prediction is never rewritten |

Each gives a numbered law in `invariants.md`, marked *undone* until its test exists. The failing test is committed before the code. A model is made only where a wrong
design would cost more than the model: the frame's way to the screen (done), and next **the store of shared shapes** (`outdoors.md`), which reads, throws away and draws at the
same time.

## After the code: one command
`python tools/check.py quick|full|disc`. It prints a line for each step: *ok*, *FAILED* or *not run, because*. Not run counts as failed. No step is ever left out silently.

| Step | quick, before a commit | full, before a join | disc, before it is handed over |
|---|---|---|---|
| borders of modules, warnings | x | x | x |
| the tools that judge, tested; each corrected fault has its test (`bugs.md`); each law names what shows it, each wish its laws or what else shows it (`tools/trace.py`; what a new one has to say: `development.md`) | x | x | x |
| `ruff` and `ty` for Python, `clippy` for Rust, `clang-tidy` for C++ | clang-tidy: what a change can reach | all | all |
| tests of what changed / all tests | changed | all | all |
| the C++ tests again under sanitizers: memory (ASan), undefined behaviour and alignment (UBSan) | | x | x |
| fuzzing, a minute for each target, from the kept inputs | | x | x |
| the readers in Rust, fuzzed; every small change of the packer noticed (`tools/mutants.py`) | | x | x |
| conditions that the tests show, never fewer than were kept in `tools/reached.txt` | | x | x |
| what follows from an accepted file, with 32 bits: ESBMC; the store of map pieces, any lists: Apalache | | x | x |
| VU1's program: ordinary test / that every break of it was noticed, for just this program (`tools/vu1_breaks.py`) | ordinary | both | both |
| the frame model, TLC | | x | x |
| the engine for the console, no warnings | | x | x |
| Kilnlight's errands on the PC, and that they go as they were kept | | x | x |
| the lists of a player's disc, that they go as they were kept beside it | | | x |
| all lists on the PC, long ones many times (`chance.py`), and with a save every 60 pictures; in PCSX2; saves; sound | | | x |

## Before a join
[A workflow](../.github/workflows/check.yml) runs the tests of each change on GitHub, and the full check is run by hand on a PC that has the game. Into `main` a change comes by a pull request, merged by rebase: [CONTRIBUTING.md](../CONTRIBUTING.md#how-a-change-gets-into-main).

The rest of this part is for branches in which several changes are joined on one's own PC before that. A hook keeps them in order: `dev/...` (the next version) and `release/...` (what is given out).

`python tools/check.py guard`, once, switches on `tools/hooks` for all copies (they share one git folder); again after a new branch of those was made. From then on git refuses a join into one of them unless `check.py full` held for exactly these sources.

**At each commit** the same hook asks `python tools/check.py commit`, on every branch: the borders of the modules, the tests of the scripts, whether each corrected fault and each law names its test, ruff and ty. It takes about 20 seconds and is exactly what the workflow asks on GitHub beside `cargo test`, so that the two cannot drift apart. A commit that it finds fault with is not made. It looks at the files as they lie there, not only at what was added. A Python test that is meant to be red first is committed with `xfail(strict=True)`; the tests in Rust are not run here.

Then it asks `tools/check_messages.py` about the message: its form (Conventional Commits), and that no mail address, no folder of a PC, no key and no link to a talk with an AI assistant is in it. The same is asked of all files, and on GitHub ([messages.yml](../.github/workflows/messages.yml)) of each commit, the title and the text of a pull request. It came after six pull requests had gone out with such a link in their text. The link opened nothing for others, but it had no business there.
When every step held, `full` (and `disc`) writes a file named after the tree, git's own hash of all files, into `checked` in the shared git folder; the hook looks for the file of what is about to be committed. So:

1. `git merge --no-commit <branch>`, in whichever copy; 2. `python tools/check.py full`; 3. `git commit`. A branch that holds all of the one it is joined into may be checked by itself and then joined anywhere: its tree is the same.

| | |
|---|---|
| Not written | with `only=`, with less than 60 s for each target, when a file changed while the steps ran, when NVForever is at another commit than the sources ask for |
| Refused as well | when a file was there that is not in the commit: the tests may have needed it |
| Asked | both ways of merging. `guard` also sets `--no-ff` for the branches that are there, because git asks nobody when a branch is only moved forward |
| Not asked for `full` | other branches; commits on those that join nothing |
| Not seen | `git commit --no-verify`, `git branch -f`; changes inside `third_party/NVForever` that are not committed there |

## What a played list comes to is kept
`tools/ends.py` plays each list from the eyes and from behind, at 25 and at 29.97 pictures a second, and compares with a file: the end, and before it one hexadecimal digit for each picture, made from the player, the fight and the whole
story. The digit of a picture hangs on all pictures before it. When something differs it says the run, the first picture, its second, the errand that was done last, and both ends.

- Kilnlight's file is `tools/kilnlight.ends`. That of a player's disc is `lists.ends` in the folder of the disc, and is never put into the project.
- If it should be so: the same command with `why="…"`. The line stands in the file with its date, above those of before.
- The engine must do the same twice. Another compiler or PC may round otherwise: the file says where it was made, and elsewhere only the ends are compared.

## What the four analyzers are asked
Few rules, each of which points at code that does something else than it says. All of them are errors. What is off is written down where it is switched off, with how often it spoke: `ruff.toml`, `ty.toml`, `.clang-tidy`, `clippy` in `tools/check.py`.
The versions of `ruff` and `ty` are in `tools/requirements.txt`; `clippy` comes with Rust, `clang-tidy` with clang.

## What is fuzzed
The engine's own C++, built for the PC. Inputs that once found something are kept in the repository; none of them holds anything of the game: they start from Kilnlight's files.

| Target | Why |
|---|---|
| a save from the memory card | the only bytes that really come from outside, and a player can lose hours by them |
| packed files, whole and in parts | everything on the disc passes through |
| each file reader: accepted means it can be used for some steps | a scratch on a disc must end in a message, not in a crash |
| **the player's hands**: bytes become sticks and buttons in Kilnlight, the laws are asked after every step | what nobody would think of pressing |

Besides, in Rust (`fuzz/rust`, libFuzzer through `libfuzzer-sys`, needs only cargo): `packs` (what the packer packs comes back), `waves` (the reader of recordings), `sounds`. `cargo-fuzz` does not run on Windows, so `fuzz/run.py` gives the compiler what it would give.

## What the console's 32 bits break: ESBMC
`proofs/esbmc`: *whatever a file holds, up to a size: once its check has accepted it, nothing that the engine takes from it lies outside.* Eight questions: land, packed, speech, sounds, ways, acts, under, aim. Each is asked again with a wrong law at its end, to show that some file is accepted at all.
A new `*_check` gets its question here when it is written. If there is no answer in five minutes, take fewer bytes or leave it, and say so in `run.py`: so it went with the letters.

## Conditions that the tests show
`check.py full` compiles the engine's C++ once more so that it counts, runs `corecheck`, `storycheck`, `playcheck`, `outdoors` and `actor` (faces and heads are tried there, on the engine's own code), and compares with `tools/reached.txt`: how many conditions were seen both ways, and how many decide by themselves at least once (MC/DC), for `core`, `story`, `play`
and `story/run.cpp`. A share that is lower than what is kept fails. `check.py unrun` writes the file anew and lists the functions that no test enters: for the commit that adds or takes away, with the reason in its message. The number says what is *reached*, not that a law is asked there: a law can be lost and the
number stays, if another test goes the same way. For that there are the breaks on purpose. What only two test programs show between them is not counted.

## Changes of the packer: cargo-mutants
`tools/mutants.py` changes `iso` and `pack` in some 450 small ways and runs their tests each time. It takes long, so it is run by hand after a change of the two; `full` only looks whether `tools/mutants.txt` is about these very sources. A change that nobody has to notice has its reason there.

## On Linux
`tools/check.py quick` runs there with the same steps. A step whose program does not exist there says *not run, because*, and on Windows the same is *FAILED*. What must be exactly alike, the ends of played lists, is only compared where it was made.

## What is not taken, and why
- *proptest*: the tests by chance print their seed; what is missing is making a failure small, and the fuzzer does that.
- *A tool that changes the C++ by itself*: breaking on purpose stays, with one tool for all (`tools/breaks.py`) instead of one script for each helper.
- *Lean, Kani, Miri*: no question so far that they would answer and a test does not.

## Accepted when
| | |
|---|---|
| Q1 | `check.py full` ends in one table within 15 minutes on 10 threads, and says *FAILED* for a step whose program is missing |
| Q2 | the C++ tests pass under both sanitizers |
| Q3 | every target ran for ten minutes once; each fault found has its line in `bugs.md` before it is corrected |
| Q4 | five memory faults and two broken laws, planted one at a time, are each found within two minutes |
| Q5 | a list of the engine's functions that no test ever runs |

Predicted: ASan finds 0 to 2 real faults, UBSan 3 or more, the player's hands at least one broken law, the readers none.

### What came out, 2026-12-24
The predictions above stay as they were written.

| Predicted | Came out |
|---|---|
| ASan: 0 to 2 real faults | **1**: an unpacked piece of land may be longer than its memory. Not in the tests: the fuzzer of the file readers met it after 85 seconds |
| UBSan: 3 or more | **2** in `bugs.md`, at 5 places that were seen: floats become whole numbers before anybody looks at them, twice in `core` and three times in `story` (`to_whole` now also serves the places beside them) |
| the player's hands: at least one broken law | **one, and only by its wording** (11.4): who throws rounds away in the book has fewer than are in the weapon, until the book is closed. Blind mutation did not come upon it in ten minutes; a seed that throws things away did in a second. It was written because a break on purpose had gone unnoticed. Two more complaints were the target's own: who lets go on a steep heap slides off it, and a door on its way is shut in a save |
| the readers: none | **2** of the three faults: the land's index and the numbers of scripts |

Of the engine's 1,053 functions (`runtime/core`, `story`, `play`), the tests never run **22** (`python tools/check.py unrun`). One only runs in the compiler; what matters among the others: enemies
who shoot (`minds.cpp` `fire`, `might`; `strike.cpp` `meet_player`), ranks in factions and what follows from them (`run.cpp` `rank_in`, `set_rank`, `likes`), values that
scripts change (`run.cpp` `changed`), the visible sets of a room (`visible.h` `seen_batch`), a refused read (`reads.cpp`), and making VU1's program ready (`chain.cpp`). `runtime/ee` is
only built for the console and is not counted.

Seven breaks on purpose (`fuzz/breaks.json`) are each found within 82 seconds. Two of them taught something. The one of law 11.4 went unnoticed by the fuzzer and by the tests, until a seed
threw rounds away. An index that points *far* behind its table (half a megabyte) stayed unseen for two minutes: ASan only sees what lies near a block or in no block at all.

**Again on the parts put together** (24-12, 18:55 to 19:27): ten breaks, those seven and three old faults put back. Nine are found, the slowest after 144 seconds with building. The tenth is not: a land index that asks for almost 2^32 bytes. The PC has the
memory and 64-bit sizes, so nothing goes wrong there; only the console would fail. No test noticed it either, though the fault had been corrected with one; `an_index_with_any_numbers` now asks that no accepted index wants more than 32 MB, and notices this
break and two like it. **A fuzzer on the PC says nothing about what only 32 bits or 32 MB break: that has to be a law.** Then ten minutes for each target without a new
fault: save 425,361 inputs, packed 2,353,633, readers 87,649, hands 19,587.
