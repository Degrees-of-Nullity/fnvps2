# How test cases are designed here

Written on 2026-12-24, 19:03, before any of it is built. `testing.md` asks which *ways of looking* earn their place; this page says how the *cases* are chosen, in the three languages of the project. Until now a case came from a law, from an old fault, or from a break
that nobody noticed. That is a good start, and it leaves holes that nobody sees.

## Decided on 24-12-2026
1. **TLA+ is checked with two programs: TLC and Apalache.** Which one for what stands below.
2. **MC/DC is asked of chosen functions**, named below, not of the whole engine.
3. **Every tool that is chosen runs on Windows and on Linux.** What runs on one of them only is not taken.
4. ESBMC is approved for its trial. Alloy is dropped: TLA+ gave the same six answers to its one question, and one language is easier to keep.

## What was measured first
Branch `quality`, before the last three parts were joined; the tests of `corecheck`, `storycheck` and `playcheck`, which use content of our own only.

| | Conditions seen both ways | |
|---|---|---|
| `core`: drawing, sound, readers of files | 95% | 3,876 outcomes |
| `play`: walking, fighting, menus | 88% | 5,892 |
| `story`: quests, talk, scripts | **67%** | 3,184 |
| `story/run.cpp`: the interpreter | **50%** | 1,494 |

**Of 168 functions of scripts that have code of their own, no test calls 118.** The lists of the opening do call many of them, but those need the player's own copy of the game and are run by hand before a disc is handed over.
Of the 35 scripts in Python, which say *ok* or *FAILED* about everything else, one has a test.

## One way of choosing for each kind of thing
| Kind of thing | Cases are chosen by | What says that the answer is right | Tool |
|---|---|---|---|
| Functions of scripts, 188 | **classes**: for each argument the right kind, a wrong kind, nothing, something that is not here; for numbers the **borders** below | wrong classes: nothing changes and the answer is 0, one law for all; right ones: a table, one line for each function | plain table; the wrong classes are made by a program from `functions.def` |
| The interpreter: 33 operations, with jumps and calls | **grammar**: programs by chance that `story::check` accepts, shrunk when they fail | NVForever's own interpreter (`fnv-script`), run on the same program | `proptest` |
| Numbers, everywhere | **borders**: 0, -0, 1, -1, one half, the last whole number a float knows (2^24) and one beyond, the ends of 32 bits, infinity, no number | the law of the place | `proptest`, always with these mixed in |
| What has states: talk, menus, doors and locks, a quest's stages, saving | **a small model**: every state, every change of state, and every pair of changes that can follow each other | the model, which is a page of Rust | `proptest-state-machine` |
| Rules with many conditions: who may save, who is noticed, a critical hit, what a seller takes, when a lock opens | **MC/DC**: each condition alone turns the result | the rule's sentence | table, made from the conditions |
| Settings that meet: picture rate, view, sneaking, a save in between, language of the pad | **pairs**: every two values of two settings meet once | relations between runs (`testing.md`, C) | a page of code; no tool |
| Files | what the format says must be refused, one case each; every byte damaged; the fuzzer | accepted means usable | there |
| Tools that judge | for each tool one input that is good, one that is bad, **one where a helper program fails** | the tool must say *FAILED*, never *ok* | `pytest`, `hypothesis` |

Each case names the law or the class that it stands for. A case that stands for nothing new is not written.

## C2, MC/DC, and what is asked for
Names differ from book to book: C1 is lines or branches, C2 branches, conditions or paths. What `llvm-cov` calls a branch is one *condition* seen true and seen false, so the table above is already more than "every if both ways".
MC/DC asks more: that each condition alone has turned its decision. **Measuring** it costs one more switch of the compiler (`-fcoverage-mcdc`). **Reaching** it is what is dear, and most of that would go into decisions that only draw or
only guard against files that the check has refused before.

Measured on 24-12 with the tests of branch `quality`, for the 1,188 decisions of two conditions and more:

| | Conditions both ways | MC/DC | Decisions shown wholly |
|---|---|---|---|
| all | 84.8% | 67.2% of 3,047 conditions | 612 of 1,188 |
| `core` | 94.8% | 85.9% | 255 of 350 |
| `play` | 87.6% | 64.5% | 249 of 539 |
| `story` | 67.5% | 45.9% | 108 of 299 |
| `story/run.cpp` | 49.7% | 26.3% | 23 of 115 |

So about a thousand conditions are missing for "MC/DC everywhere": that is the price, and why it is asked only of the functions below. A pair that two test programs show between them is not counted, so the true share is a little higher.

Chosen because they decide something that a player notices and have many conditions that no test turned alone (24-12, branch `quality`: shown, of all):

| In `story` | MC/DC | In `play` | MC/DC |
|---|---|---|---|
| `can_say`: whether a line may be said | 4 of 18 | `minds_lead`: what an enemy does next | 11 of 26 |
| `choose_package`: what somebody does now | 6 of 11 | `minds_struck`: who fights back | 6 of 15 |
| `fight`: who begins to fight whom | 0 of 6 | `think`: whether an enemy goes on | 5 of 11 |
| `events`: which script hears of something | 2 of 7 | `strike_hits`: what a hit does | 6 of 13 |
| `value`: skills, health, what one can carry | 4 of 9 | `goes_on`, `visit`: when a task is over | 2 of 11, 4 of 13 |
| `ordinary_use`, `trade`: locks, buying, selling | to be counted | `notices`: who is seen or heard | to be counted |

Two more have many conditions and are covered in another way: `Story::call` (11 of 126) by the table of functions, T2; `Checker::all`, which refuses bad files (65 of 102), by one bad file for each condition.

What came after 24-12 (aimed fire, limbs, wear, things put down, films, the loading page, bodies that fall), looked through on 27-12. Every new function with six conditions and more is in one of these rows; the numbers are of that day:

| | New functions | MC/DC |
|---|---|---|
| **Chosen**: a wrong answer looks like play, so nobody would see that it is one | `pick_best`, `lock_update` (whom the lock takes); `sever_hit`, `sever_chances`, `sever_from_limb_hit`, `sever_apply_aim_mask` (what comes off); `refused`, `plays`, `aiming_alive` (whether an aimed shot costs and goes); `limb_hurt`, `limb_part`, `hurt_limb`, `forget_limb`, `broken` (when a limb breaks, and whose is forgotten); `gives`, `give_dose`, `habits_go_on`, `aids_go_on`, `Story::has_room` (what medicine does); `lay`, `wear_out`, `armour_struck` (what lies about and wears out); `useless` (whether a fallen weapon is useless); `loads_choose`, `loc_matches` (which page is shown while the disc is read) | 247 of 318 |
| **Chosen**, chapter 28: when nobody may sleep or wait, and where an hour leads people | `busy` and `rest_refused` of `play/rest.cpp`, `an_hour` | to be counted: `where_there_is_no_rest` asks for one case of each answer, not for each condition of `busy` |
| **Checkers of files**: one bad file for each condition, and the message says which | `film_check_header`, `film_check_chunk`, `chunk_bytes_ok`, `film_audio_plan` (films); `loads_check_head`, `loads_check_block`, `loads_check_emblem` (the loading page); `aim_check` (aimed fire) | 207 of 212 |
| Not chosen: how a body falls and comes to rest. Laws over thousands of falls ask what must hold for every one (no limb in a wall, no knee the wrong way, an end); a single condition has no meaning of its own there | `ragdoll_start`, `ragdoll_valid_rest`, `ragdoll_step_limited`, `build_local_solids`, `valid_box`, `knees_ok`, `aabb_hits`, `local_covers`, `step_once`, `sweep_ball`, `stick_hit`, `solve_hinge`, `solve_hip_flex`, `collect_planes`, `local_ray_tri`, `map_humanoid_bones`, `reconstruct_ragdoll_pose`, `people_push_death`, `start_corpse_ragdoll` | 164 of 223 |
| Not chosen: they draw, frame a picture, write a page or make a sound; that is compared with pictures and by the squares and words of the menus | `framed_view`, `has_room`, `talk_camera`, `behind_camera`, `turn_of`, `draw_cards`, `draw_aim`, `loads_chain_build`, `working_rows`, `page_changed`, `money_text`, `menus_splint`, `for_given`, `fight_hint_shown`, `marks_find`, `hits_goal`, `vats_sounds`, `hints_step`, `sever_show`, `hits_walker`, `aiming_tell`, `film` | 179 of 263 |
| Not chosen: steps in a fixed order with an answer to each failure; the tests go through them with files that fail | `film_step_io`, `loads_run`, `aiming_step`, `sever_step`, `off_chair` | 34 of 52 |
| Not chosen: the memory card. The tests go through saves with every kind of card and file, whole, torn and changed (`keeping.rs`) | `holds_nothing`, `seen` | 13 of 17 |

| Asked for | Where |
|---|---|
| measured, printed by `check.py full`, never lower than last time | conditions and MC/DC, all of `core`, `story`, `play` |
| conditions: 85% | `story/run.cpp`, from 50% |
| every function of a script is called with every class of argument | `functions.def` |
| MC/DC: all, or a line that says why not | the functions chosen above |

No number for the whole engine is a goal. A high share says that lines were run, not that anybody looked at what came out: that is what breaking on purpose is for.

## TLC and Apalache
TLC visits every state of a small world, one by one. Apalache writes the same model as formulas and gives them to Z3. Tried on the store of map pieces (`Store.tla`, branch `map`; typed copy `proofs/tla/StoreAny.tla`), predictions written before:

| Question | TLC 1.7.4 | Apalache 0.63.0 |
|---|---|---|
| Safety, 4 blocks, one fixed arrangement of lists | 31 s, 2,155,776 states | 10 s, by an invariant that every step keeps |
| The same with **any** lists | not asked: one run for each arrangement | **14 s** |
| 6 blocks, any lists | | 126 s |
| 8 blocks, any lists | | **no answer in 500 s** (predicted: possible) |
| Each of five rules left out | found, 0 s each | found, 12 to 39 s each |
| Every run up to a length, 3 blocks | everything: 7 s | first 5 steps alone: 23 s |
| "At last" and "nobody waits for ever" (S4, `Returns`, `GoesOn`) | yes | its manual: fairness (`WF`, `SF`) and `ENABLED` are not supported and must be written by hand |

| Use | For |
|---|---|
| **TLC** | the first look at every model, shortest counterexamples, everything about "at last", and the whole of `Frame.tla`: some 25 variables, for which an invariant that every step keeps would be long work |
| **Apalache** | when TLC is content and the answer hangs on one arrangement or size that we picked: an invariant kept by every step, for any arrangement at that size |

What it asks for: types in comments, which TLC ignores; sizes as numbers in the module; `DOMAIN s` in place of `1..Len(s)`. Neither program says anything about sizes that were not asked. Runs of Java 25; the zip's SHA-256 is `5dcd53df…4c63e21d`.
Questions about structures ("is there any arrangement in which .."), for which Alloy had been meant, go to these two.

## Libraries and analyzers, by language
In the project's own folder `build/tools`, versions pinned; nothing is installed for the whole PC.

| | Rust, 44,000 lines | C++, 23,500 lines | Python, 4,500 lines |
|---|---|---|---|
| Analyzer | `clippy`, warnings as errors | `clang-tidy`, a short list of checks | `ruff`, `ty` |
| Tests with a law and shrinking | `proptest`, `proptest-state-machine` | **the same `proptest`**, through the Rust crates that drive the engine | `hypothesis`, with `pytest` |
| Fuzzer | **`libfuzzer-sys`**, with the ordinary compiler | libFuzzer of clang, as now, with ASan and UBSan | none: these scripts read our own files |
| Breaking on purpose | `cargo-mutants` | `tools/breaks.py`, with changes made by a program (T8) | `mutmut`, once there are tests (T1) |
| Coverage | `cargo-llvm-cov` | `llvm-cov`, conditions and MC/DC | `coverage` |
| Besides | | ESBMC on trial | `uv` puts it all in place |

VU1, 680 lines: the model of VU1, and every instruction broken once (Z3 went on 30-12-2026).

**Why a property library beside a fuzzer.** They look for different things. The fuzzer changes bytes and follows coverage: good for files, for long runs, for what nobody thought of. A property library makes *values* that make sense, runs in every `cargo test`, and shrinks what it finds.
Tried on `lock.cpp`, our C++, 24-12: four laws, 20,000 locks with up to 60 steps each in 0.2 s, no fault. Two faults put in on purpose were found and shrunk (a place that opens although it is 2% beside: a lock with one pin; no pins left but picking goes on).

**Tried for Rust, 24-12:**
- *Fuzzer.* The packer of the disc and the readers of WAV, OGG and MP3, on Windows with the ordinary compiler: 92,993 inputs in 21 s and 483,484 in 26 s, no fault; a check taken out on purpose was found in about a second. The same source on Ubuntu 24.04: 90,374 inputs in 11 s. OGG and MP3 had no recording to begin with, so little of them was reached.
- *cargo-mutants* on the writer of disc images: of the first 26 changes 23 were noticed by its tests, 1 ran too long, 2 did not compile, **none slipped through**. Its temporary folder must not lie inside the sources: it copies itself without end.

| Not taken | Why |
|---|---|
| FuzzTest, Google | its guide asks for "a Linux-based operating system" |
| Mull, breaking C++ on purpose | releases seen for Ubuntu and RHEL, none for Windows |
| Atheris, fuzzing Python | Linux and Mac |
| RapidCheck | would run on both and can shrink. But our C++ is asked from Rust, where `proptest` does the same; a second frame would double the work of describing a story or a fight |
| `cargo-fuzz` | its README says not Windows, its list of changes says "basic support"; `libfuzzer-sys` alone does what we need |
| `cargo-nextest` | only faster |

### Windows and Linux
| | Windows | Linux |
|---|---|---|
| The fuzzer for Rust; `proptest` on our C++ | run here | run on Ubuntu 24.04, same source, same result |
| TLC, Apalache, Z3, `clippy`, `ruff`, `ty`, `cargo-mutants` | run here | by their own pages, or because they are Java or Python; not run by us |
| `pytest`, `hypothesis`, `mutmut`, `cargo-llvm-cov` | by their own pages; not used yet | the same |
| clang's tools | run here | not run by us: the Ubuntu here has no clang |
| ESBMC 8.9 | run here, all six questions, 73 s | run here, all six |
| **Our own `tools/check.py`** | run here | `quick` runs here since 25-12; of `full` the steps with clang say *not run* |

First looks, 24-12, to see what an analyzer is worth here:
- `clang-tidy`: 504 warnings in 64 files, 390 of them of one harmless kind. No real fault in those looked at. One is worth a law: `nearest` in `ways.cpp` leaves its answer unset when a position is no number, so positions must be numbers. Six in `run.cpp` (`at`, `stats`, `damage`) have not been looked at.
- `ruff`: 117, among them **one real fault**: `check.py quick` asks git what has changed, does not look whether git failed, and then reports that nothing changed that has tests. That is *ok* for a check that did not run.
- `clippy`: 78 remarks in all the Rust code and no error, those looked at all of style: numbers that look like pi, long types, many arguments.
- `ty`: 143, mostly tuples of numbers in the cost model that it cannot follow. Not looked at one by one.

## Order, and when it is accepted
| # | | Accepted when |
|---|---|---|
| T1 | The tools that judge: `check.py`, `breaks.py`, `chance.py`, `playthrough.py`, `saves.py` | each has the three cases above; the fault of `check.py quick` has its line, a failing test, then its correction |
| T2 | Functions of scripts: the table, and the wrong classes made by a program | none of the 168 is left out; at least three breaks on purpose in ten functions drawn by a seed are all noticed |
| T3 | Programs by chance against NVForever's interpreter | 100,000 programs end alike, or each difference is explained; a planted fault in `OP_MOD` and one in a jump are found and shrunk to under ten operations |
| T4 | Enemies that shoot | `fire`, `might` and `meet_player` are run and their laws asked |
| T5 | Models for talk, doors and locks, saving | every pair of changes seen; one planted fault each found |
| T6 | MC/DC for the rules with many conditions; both numbers in `check.py full` | the table above |
| T7 | Analyzers for all three languages in `check.py quick` | they run in under a minute, and the list of what is switched off says why |
| T8 | Changes to C++ made by a program for `breaks.py`: a comparison turned, a condition dropped, one more or less; drawn by a seed in the functions chosen for MC/DC | 50 changes; each one that nobody notices gets a test or a line that says why it changes nothing |
| T9 | `check.py quick` and `full`, `fuzz/run.py` and `proofs/` run on Linux | the same steps say *ok* on an Ubuntu with clang |

Predicted: T2 finds 5 to 15 faults, most of them functions that do something to a form of the wrong kind; T3 finds 2 to 5; T5 one or two; T6 and T7 none. If T2 and T3 together find fewer than two, the interpreter was better than its coverage, and T5 is thought over before it is begun.

## Proof, fewer cases, less waiting, and nothing that breaks again
The question of 24 December: verification shows every case and a test only some, so where can it take the place of tests; how do few cases cover much; how does the waiting get shorter; what keeps a corrected fault from coming back.
Of the table above T2, T3 and T4 are done then.

**What the numbers say first.** Of the first 100 faults in `bugs.md` laws and tests found 18, TLA+ 2, Z3 none. All tests together (528, 24-12, 19:48) took 719 s: **558 s of building and 161 s of testing**, of which the five slowest programs took 109 s.
So fewer cases would hardly shorten the waiting; less building would. And nothing stops a join that nobody checked.

| Proof where it is worth more than a test | How | Accepted when |
|---|---|---|
| P1: rules with few inputs: who may save, whether a line may be said, when a lock opens | every input, counted out: that is a proof | the count of inputs stands in the test; the cases by hand for the same rule go |
| P2: readers of files and of saves: "accepted means that nothing outside is read" | ESBMC with the console's 32 bits, sizes bounded. The fuzzer on the PC has missed just this kind of fault | it finds the land index of almost 2^32 bytes when that is put back, within ten minutes; if not, it is not taken |
| P3: what runs side by side | TLA+, as now | |

| Few cases that cover much | |
|---|---|
| M1 | A table: which test notices which break on purpose (T8 makes the breaks). A test that notices nothing that no other one does, and stands for no law and no old fault, is joined to another or goes. The same lines run twice are no reason: that says nothing about what is noticed |
| M2 | Settings that meet (picture rate, view, sneaking, a save in between): pairs, as above, instead of all lists with all settings |

| Less waiting | |
|---|---|
| W1 | Building: a new copy of the project builds everything anew. Tried: a cache of compiled parts for all copies, and working in few copies that stay. Measured before and after |
| W2 | The five slowest test programs: looked at one by one for why |

| Nothing breaks again | Accepted when |
|---|---|
| R1: a join is refused unless `check.py full` held for exactly these sources | a join with a broken test is tried and refused |
| R2: each corrected fault in `bugs.md` names its test, or says why there is none; `check.py` looks whether that test exists. A quick count says that about half do | a name that is wrong is noticed |
| R3: what a played list ends in is kept and compared by a program, Kilnlight's in the project, those of a player's disc beside the disc. Until now that was done by hand | a change of one number in a fight is noticed, and the first picture that differs is named |
| R4: conditions, MC/DC, the size of the program and the heaviest pictures never get worse without a line that says why | |

**Before the release:** R1, R2, R3, T1, T7. **After it:** P1, P2, M1, M2, W1, W2, R4, T5, T6, T8, T9. Predicted: R2 finds one or two corrected faults that nothing watches; R3 would have shown no fault so far that was not seen by hand; P2 finds one fault or none; M1 lets 5 to 10 of a hundred tests go.

### What came out, 2026-12-24 and 25
On branch `guards`. The predictions above stay as they were written.

| | Predicted | Came out |
|---|---|---|
| R1 | | A join with something that was not checked is refused; two ways round it were found by its own test and closed (a merge that commits by itself, a branch that is only moved forward). An ordinary commit takes 50 ms longer |
| R2 | one or two corrected faults that nothing watches | **45 of 146 had none; 4 now have one.** Of 11 that were broken again on purpose, three were named for a test that does not notice. The other 41 say why: a console, the converted game, a tool that is gone |
| R3 | would have shown no fault that was not seen by hand | Kilnlight in 1.5 s, the 9 lists of a player's disc in a minute, each from the eyes and from behind and at two rates |
| T1 | | 66 tests, **12 failed at once**: `check.py`, `breaks.py`, `chance.py`, `playthrough.py` and `saves.py` each said *ok* to something that had not happened, or broke with a trace |
| T7 | none | `clang-tidy` 1, `nearest`; `clippy` none, two clumsy lines; `ruff` and `ty` none that `check.py` had not had before |
| P2 | one fault or none; the old one within ten minutes | the old one in **1 second**, and **2 new ones**: `speech_check` and a table of no sectors, a packed piece smaller than its head. Neither the fuzzer nor any test had met them: each needs two damages that fit each other |
| T9 | | `check.py quick` runs on Ubuntu 24.04; `clippy` and `clang-tidy` say *not run, because*. **One real fault**: `fnvps2` did not know the folder of the game when it was named by way of a folder that is missing |
| The Rust fuzzer | | Nothing in our readers, 8.5 million inputs for recordings. **One in the crate that reads MP3**, `symphonia`: a file with less sound than silence makes it go below 0; harmless in the converter as it is built. Three planted ones found, one of them only after recordings had got a target of their own. And one of the fuzzer itself: on Windows it lost the input that it had found |
| Apalache | | eight questions as in the table above, 55 s, now a step of `full` |
| `cargo-mutants` | | At first none of the 323 changes of `pack` that compile was noticed: it had **no test of its own**, only the engine asked it. With eight tests, 0.2 s, 367 of 390 are noticed, 8 run for ever, 6 do not compile; the 9 others change nothing and each says why. No fault in the packer |
| T6 | | Conditions seen both ways: `core` 94%, `play` 86%, `story` 86%, `run.cpp` 91%; MC/DC 86%, 66%, 68%, 78%. Counted three times with the same result, but only since the counts are atomic: before, tests that ran beside each other lost some. Of three tests that were switched off, two were noticed; what the third reaches, others reach as well. 11 of 1,119 functions never run, 22 of 1,053 on the first day. On 31 December (`6caf025e`): `core` 94.6%, `play` 86.9%, `story` 90.0%; MC/DC 88.1%, 70.9%, 75.7% |
| W1 | | A new copy builds all test programs in **851 s** with 3 jobs; a copy that stays, only what changed. Found on the way: `-p X` and `--workspace` took turns in compiling NVForever, some 8 minutes each time; gone. `sccache` 0.23.0: 721 s while it fills, **574 s** for the next copy: it knows the crates from outside, but not the 48 parts whose sources lie in the copy itself, NVForever's and ours. **Not taken**: a server and settings on every PC for a third of a build that is seldom needed. Few copies that stay |
| W2 | | `lz4` 42 s: a file was packed for each single damage, now for six: 17 s. `playing` 28 s: the camera was measured against every wall of the room, now only against near ones, with the same answer: 12 s. `saving` 14 s, `laws` 13 s, `bank` 8 s do what they say, a save in every single picture, thousands of ways by chance: left |

## T2 and T3: predictions and what came
Written on 2026-12-24 on branch `functions`, after reading `run.cpp`, `check.cpp` and `story.cpp` once and the head of NVForever's `vm.rs`, before any test was written or run and before NVForever's functions or its arithmetic were read. Not changed afterwards.

| | Predicted |
|---|---|
| T2, wrong classes | **12** faults by cause, 20 to 25 functions. Suspected by name: `ForceActiveQuest`, `AddNote`, `SetFactionRank` and `AddToFaction`, `RemoveFromFaction`, `SetEnemy` and `SetAlly`, `SetReputation` and its two, `AddScriptPackage`, `Look`, `PlaySound` and `PlaySound3D`, `PlayIdle`, `ShowRecipeMenu`: all take a form of any kind |
| ... numbers at the borders | `SetPos`, `SetAngle`, `MoveTo` and every value of an actor take infinity and what is no number into the save; `SetLevel` and `SetPlayerTagSkill` cut 300 down to 44; `RemoveItem` with the least number overflows |
| ... endless loops, writes outside | one: a list that contains itself, in `AddItem`. No write outside |
| ... answers | more than 40 functions answer 1 although they did nothing. Nobody notices in a game; one cause |
| T2, right classes | **8** functions that come out otherwise than in NVForever, not counting those that do nothing here; most of them about people (disposition, detection, sitting) and about how a call that has no effect answers |
| T2, functions that do nothing | 12 to 15 |
| T2, breaks on purpose | of 30 changes 26 noticed at the first try |
| T3 | **2** faults, one of them in the remainder; besides three kinds of differences that are none: single against double numbers, sums above 2^24, numbers beyond 32 bits |
| T3, planted faults | both found within a second, shrunk to under ten operations |

What came of T2, on the same day:

| | Came |
|---|---|
| Wrong classes | 4 faults by cause, in 27 functions: 17 took a form of any kind and kept it or asked the engine for it, 8 did to things what is only for people, `SetLevel` and `SexChange` on what does not stand in the world changed the player. Of 12,704 calls with something wrong 5,624 did or answered something, most of them only the answer 1. All suspected by name were among them |
| ... numbers at the borders | 908 of 5,100 calls. Infinity and what is no number came into the save through 13 functions; and `AddItem` below 0 took, `RemoveItem` gave |
| ... endless loops, writes outside | one, as predicted: a list that holds itself. A list in a list was also read past the end of the items |
| ... answers | every statement answered 1; one cause |
| Right classes | **28** of 168 functions, not 8. The rows were run once more against the code before the corrections, without looking at what statements answer: `SetObjectiveDisplayed`, `CompleteAllObjectives`, `GetIsID`, `SetFactionRank`, `GetBaseActorValue`, `SetActorValue`, `DamageActorValue`, `RestoreActorValue`, `GetHealthPercentage`, `ResetHealth`, `SetLevel`, `RewardXP`, `SetHardcore`, `AddItem`, `RemoveItem`, `GetOpenState`, `KillActor`, `ResurrectActor`, `SetUnconscious`, `SetEssential`, `GetShouldAttack`, `GetDetected`, `SetAlly`, `IsSneaking`, `IsCurrentFurnitureRef`, `SetGlobalTimeMultiplier`, `SetPlayerTeammate`, `AddItemHealthPercent`. Values of actors and what is done to people were worst, not disposition |
| Functions that do nothing | 23, with their reasons in `NOTHING` in `right.rs` |
| Breaks on purpose | 27 of 30 at the first try, all after two rows were made stricter |

What came of T3:

| | Came |
|---|---|
| Faults | **1**, not 2: the remainder of a division by nothing kept what is behind the point. 98,817 of 100,000 programs end in the same numbers; the interpreter was better than its functions |
| Differences that are none | the three kinds predicted, and no other: 51 programs because of single numbers, 457 because of whole ones above 2^24, 675 because of numbers beyond 32 bits (the weightiest one of a program is counted). In 53,833 programs nothing was rounded on the way, and all of them end alike |
| Planted faults | found in 16 ms and 1 ms, made small in 5 and 9 ms more to 7 operations each. `proptest` alone stopped at 14 and 11: it never puts a part in the place of the whole, so the test does that itself |
| Time | 4,000 programs 1.5 s, 100,000 with four threads 13 s |
