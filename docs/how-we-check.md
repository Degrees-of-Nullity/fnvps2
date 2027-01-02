# How we check

This page is for readers who do not test software for a living. It follows one button, one mistake and one hard part of the game, to show why the repository has so many files that are not the game. It is an illustration. The full list of checks is in [quality.md](quality.md).

## One button: hold L1 to lock on

The wish was: hold L1 and the aim stays on a target, and the target is always an enemy. It is number REQ-10 in the [list of wishes](requirements.md).

**The specification is the promise, written down before the work starts.** A wish leaves questions open. What if the enemy dies while you hold the button? What if somebody friendly walks past, or you load a saved game with L1 still held? The answers are law 24.6 in the [list of laws](invariants.md), which points to the rules at the top of [`LockOn.tla`](../proofs/tla/LockOn.tla). One of them says that after loading a game you have to press L1 again.

**Testing is trying whether the promise is kept.** A test is a small program that uses the real code and complains when the answer is wrong. The test `lock_law_fuzz_and_mutants` presses buttons by chance for 20,000 steps, with friends and enemies coming and going, and asks after each step whether the rules still hold. Play by chance, and reading the rules beside the code, showed that the game broke the rule about loading: with L1 held, it locked on without a new press. That was corrected and has a test of its own, `lock_held_through_load_requires_fresh_press`.

**Formal verification is going through every possibility, in a small copy of the problem.** A test tries some cases. `LockOn.tla` describes a tiny world with two places for people to stand and three people who can fill them, and a program called TLC visits every situation that this world can get into: 48,756 of them. In none does the lock hold a friend. To see that TLC would notice, 12 rules are broken on purpose, one at a time, and it finds each one. The small copy is not the game's code, so the tests are still needed.

**Traceability is the string that ties these together.** The wish names the law, the law names its tests and its model, and the code names the law. This command pulls on the string and prints everything that hangs on it:

    python tools/trace.py 24.6

The same program is part of the checks. It refuses a law that says it is tested when no such test exists.

The string also shows what is missing. Law 24.6 has a note that one half sentence of it is not tested, and the author has not signed REQ-10 off yet.

## One mistake: the sky

The sky is a dome made of triangles with pictures on it. Its test asked whether the dome is closed and whether each half has its picture once. Both were true, so the test passed.

Then the author looked straight up in the game and saw a circle put together from twelve slices, with the clouds cut where the slices met. The pictures were bent on their way onto the triangles, by more than four degrees at the worst place. No test was wrong. Nobody had written down that the sky must look whole from below, so nobody asked. A promise that is not written down is not checked by anybody, however many tests there are.

Now it is written down as law 10.50, and `the_sky_is_whole_right_up_to_the_top` compares the direction in which each piece of cloud is seen with the direction in which it should be. It failed on the old sky and passes on the new one. The mistake is in the [list of faults](bugs.md), like every other, with what found it.

## One hard part: loading the land while you walk

The console has 32 MB of memory and the land does not fit, so it is read from the disc while you walk. Law 57.9 says how late that may be: whoever runs is more than one place (about seven metres) ahead of the finished picture for at most 0.02 % of the time, and never waits longer than 4 seconds.

Each way of checking asks a different question about this part.

| Way | What it asks | File or command | What it found here |
|---|---|---|---|
| Specification: the promise in writing | How late is too late? | law 57.9 in [invariants.md](invariants.md); [map.md](map.md) | Because there was a number, a change that made people wait up to 58 seconds was noticed and corrected. |
| Static analysis: a program reads the code without running it | Does a line do something other than it seems to say? | clang-tidy, in `python tools/check.py full only=clang-tidy` | Nothing is on record for this part. Elsewhere it found an answer that was never filled in. |
| TLA+: every order of events in a small copy | Can a piece of memory be reused while it is still being drawn? Does whoever stands still get the sharp version in the end? Does reading ahead ever take away what is needed now? Does whoever turns round get what is before them? | `Store.tla`, in `python proofs/tla/run.py --only M-` | No order breaks a promise, in 16,470 situations on 3 places (`M-1`) and 128,200 situations on 5 places with reading ahead, finishing a table and looking ahead (`M-9`). Eleven rules were left out in turn (`M-2` to `M-7` and `M-10` to `M-14`) and each was needed (`M-8` leaves out no rule: it takes the spare block away). `StoreAny.tla` (`proofs/tla/any.py`) checks arbitrary lists and ahead sets at size 4. It missed a real fault, because the code builds a list in slices and the model builds it in one step. |
| ESBMC: every possible content of a small file, by calculation instead of trying | Can a damaged file make the game read outside its memory? | [`land.cpp`](../proofs/esbmc/land.cpp), in `python proofs/esbmc/run.py` | A piece that claimed to be smaller than its own header was accepted, and the game would have waited for it for ever. This covers the file with the sky and with what you walk on, `LAND00.DAT`. There is none for `TERRAIN.DAT`, which has what you see. |
| Tests, with ASan and UBSan: two watchers inside the program that report wrong use of memory and arithmetic that C++ does not define | Does a walk over a small made-up land show only what has arrived? | [`walk.rs`](../converter/crates/shapesfile/tests/walk.rs), in `python tools/check.py full only=ASan` | UBSan: the reader counted on from an address that was not there. It did no harm, and is corrected. |
| Fuzzing: damaged files by the thousand, made by chance | Does any of them crash the reader? | [`readers.cpp`](../fuzz/readers.cpp), in `python fuzz/run.py` | After 85 seconds, a piece of land larger than the memory kept for it. Again this is for `LAND00.DAT`. `TERRAIN.DAT` is not fuzzed; [`reader.rs`](../converter/crates/shapesfile/tests/reader.rs) damages it field by field instead. |
| Simulation: the game's own loading code, with a made-up drive and a made-up walker | How often is the land late in many hours of running? | `somebody_who_runs_sees_where_they_are`, in [`shapeland.rs`](../converter/crates/corecheck/tests/shapeland.rs) | With speech and music read beside the land, a slow drive made people wait up to 10.3 seconds. Reading speech in larger parts brought that to 7.7, on the land as it was that afternoon. |
| Playing the real disc in PCSX2, a PlayStation 2 emulator | Does it work when everything runs together? | [`playthrough.py`](../tools/playthrough.py) | Nothing came late. But one route had been called good although 17 of its 70 pictures had no ground. Somebody saw that by looking at the pictures, and now the game counts it. |

### What is not good enough

With the slow drive that we assume (160 thousandths of a second for a long jump of the reading head), the longest wait is 5.2 seconds on the land of version 0.1.0. The promise is 4. In 154 hours of simulated running, with somebody talking all the time, there were eight waits of more than 4 seconds. With a drive as fast as the one in PCSX2 the longest wait was 1.5 seconds. Nobody has measured a real console yet, so we do not know which of the two is closer.

Two more gaps belong here. The simulation needs land converted from the player's own copy of the game, so the everyday checks leave it out and it is run by hand. And the simulation that also reads speech and music, from which these numbers come, is still a rough trial: only the one for the land alone is among the tests so far.

## Not everything gets all of this

Most parts of the game have a few of these checks, and none has to have all. A model in TLA+ is worth its price where several things happen at once, such as loading, saving and the lock. Fuzzing suits whatever reads a file. Whether a face looks right is decided by looking at it. What was considered and turned down, and why, is in [testing.md](testing.md).
