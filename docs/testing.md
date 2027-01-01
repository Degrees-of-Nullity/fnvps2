# Which ways of testing earn their place here

Written on 2026-12-24, before anything of it was tried. A tool is kept because it found something at a price worth paying. Part 1 counts our own faults, part 2 says what others
measured, part 3 sorts the candidates, part 4 is the trial with its predictions. Data and counting: `docs/testing/` (`python docs/testing/count.py`).

## What is different about testing a game
For somebody who comes from formal methods. The numbers are ours (118 faults, 95 of them in the game itself) unless a source is named.

1. **Often nobody can write down what is right.** 25 of our 95 faults are pictures: a moustache on the lower lip, a tree that loses its leaves at a border. 20 of those 25 were found by
   looking. There is no formula for "looks like a face". What replaces it is a *comparison*: with the original's model, with the same place seen otherwise, with the run before.
2. **The program is the smaller part.** The other part is data: rooms, doors, walking maps, thousands of small scripts, made by people and changed by our converter. 32 of the 95 faults were
   made by the converter. A proof about the engine says nothing about a door whose inner side stays locked.
3. **What hurts most is liveness, not safety.** A crash is seen at once. The bad fault is that nothing more can happen: somebody waits for a walk that never ends, the player's hands are held by a
   script that no longer runs. Players call it a *soft lock*. 15 of our 95 are of this kind. In logic: from every state that can be reached, the end can still be reached (AG EF end); and what is taken
   from the player is given back (AG (held -> AF free)).
4. **Time is an input.** The same buttons at 25 and at 30 pictures a second are two different games: other places, other meetings, another order. Four of our faults show only at some
   picture rates, one of them only at 25. Add chance, and one run says little; "the same deeds, the same end" is itself a claim that has to be tested.
5. **The state is large, but it can be copied.** Here the whole story is one block of memory without pointers, small enough for a memory card. So one can go back to any moment and try
   something else, thousands of times, with the real code instead of a model of it. Few programs offer that. It makes searching states cheap where translating scripts into a model is dear.
6. **The player does what the test does not.** A test that sets people down where the story wants them passes, while in the real game they never get there. NVForever saw this: all its scripted
   walkthroughs passed while players got stuck, because the scripts stood in for exactly the parts that break [N1]. We had the same: a valley closed the way, and the test had been set down behind it.
7. **"Right" has a width.** A picture may be a little wrong if nobody sees it, a step may take 1 ms more. A limit too narrow cries wolf, one too wide sleeps. Two of our numbers slept: they said "no change"
   while a windmill lost its tower.
8. **The watchers are wrong too.** 22 of 118 lines are faults of our own tools, tests, counts or explanations. Any new tool adds to that column, and its price has to include it.
9. **Tests of the usual kind still carry most of it.** A large studio that changed from testing by hand to 23,000 automatic tests (70% on single game objects, 23% units, 5% whole scenes) kept 17 full-time testers in place of 50 [S1].
   It kept them for looking, for exploring and for whether it is any fun.

In short: safety of the engine is the part that formal methods know best and the part that hurts least here. Structure of the data, liveness of the story, and relations between two runs are where the same way of
thinking pays, mostly with the real code in the place of the model.

## 1. Our own faults
All 118 lines of `bugs.md` as of 2026-12-24, sorted in `testing/faults.csv` before the papers were evaluated. (I had seen the first slides of one of them.)

| Kind | Lines | Converter | Engine | Story | Design | Tool, test | Found most often by |
|---|---|---|---|---|---|---|---|
| picture: it looks wrong | 25 | 19 | 6 | | | | looking (20) |
| measuring: our tool, test, count or explanation | 22 | | | | 2 | 20 | two runs or two results side by side (10) |
| rule: the game does something else than it should | 19 | | 10 | 9 | | | ordinary tests (4), looking, playing (3 each) |
| movement: floors, walls, ways | 14 | 2 | 9 | | 3 | | playing everything (5), inputs by chance (3) |
| limit: memory, range, time | 10 | 3 | 6 | | 1 | | counting (3) |
| content: lost or misread by the converter | 9 | 8 | 1 | | | | looking, playing (3 each) |
| saving | 8 | | 3 | 5 | | | the same game with and without a save (3) |
| timing between units | 6 | | 6 | | | | TLA+ (2) |
| platform: what the console or a disc demands | 4 | | 1 | | | 3 | reading sources (2) |
| no fault after all | 1 | | | 1 | | | |

**The cheapest way that could have found it**, by judgement, and how sure:

| | Lines | Sure: high, medium, low |
|---|---|---|
| inputs by chance against a plain rule | 21 | 12, 9, 0 |
| a relation between two runs: other picture rate, a save in between, clean against kept, PC against console | 21 | 16, 5, 0 |
| somebody looks | 14 | 13, 1, 0 |
| counting or asking the converted files | 11 | 10, 1, 0 |
| the player of code plays or walks everything | 9 | 8, 1, 0 |
| one ordinary example | 9 | 9, 0, 0 |
| pictures compared by a program | 8 | 2, 5, 1 |
| a question about how the files' things hang together | 6 | 6, 0, 0 |
| build and run everything after each change | 5 | 4, 1, 0 |
| a law watched while a game runs | 4 | 2, 2, 0 |
| the emulator | 4 | 3, 1, 0 |
| reading | 3 | 2, 1, 0 |
| a model of what happens in which order | 2 | 1, 1, 0 |

For 58 of 118 the way that found it was already the cheapest. The gap is in one place: of the 28 faults found by looking, 15 could have been found by something that runs by itself, 7 of them by comparing
pictures. Of the 11 of the game's own that came up by playing, 4 were questions to a file that take a second.

**Sorted twice.** 30 lines drawn with seed 20261224, sorted again (`again.csv`): the same kind 97% (kappa 0.96), place and finder 100%, cheapest way 93% (0.92), sureness 90% (0.75). *Do not trust this much:* the same reader
did it minutes later and still knew the first answers, so it shows few slips, not that somebody else would agree. "Cheapest" is a guess about a past that did not happen, and it favours ways that we already have.

**What the list cannot show.** Faults that nobody has found. Ways of looking that nobody tried: no fuzzer, no sanitizer, no search for dead ends had run when it was written, so their columns are empty for that reason alone.
How long each find took: nobody wrote it down. How much a fault would have hurt. Faults corrected within a minute, though each should have its line. And the finders are not equal: looking was done for hours, TLA+ once.

**One way measured well already: breaking on purpose.** Nine rounds in `invariants.md` give both numbers: of 339 breaks 87 were noticed by no test at first (some others did not build). Most got a test, and real faults of the unbroken
code came out of it: four in the notes on saving alone, though only lines 51 and 64 name breaking as their finder. No other way of ours has so clear a yield. It stays, and the trial uses it as a measure.

## 2. What others have measured
Read in the original unless marked. *Who*: I independent, A the authors of the method, V somebody who sells or runs the thing. † a number not seen in the original.

| Source | What was measured, on what | Number | Who | For us |
|---|---|---|---|---|
| [N1] NVForever, issue 2365, read as a page; 28 entries of it were hidden | quests played by a player of code with real walking and fighting, against its own scripted walkthroughs, which stand in for walking and activating | 221 walkthroughs in 31.6 h of game time: **19 findings stopped a quest, 0 soft locks** by its watchdog; the scripted ones all pass on the same commit, but for the totals of coverage. 39 runs ended early | V | the player must walk himself: we do that. Four of its five patterns of blocked quests cannot be seen by scripts. A watchdog's laws are listed there; noise used up its slots before the real case came |
| [S1] Masella, *Sea of Thieves*, slides | a studio before and after automatic tests | 23,000 tests; 50 to 17 testers; two weeks to 1.5 days to check a build; at most 214 open bugs, against nearly 3,000 in an older game | V, two different games, no control | keep whole-scene tests few (20 s against 0.1 s each); quarantine what fails by turns |
| [F1] Hasegawa, Yokogawa: scripts of *Final Fantasy XV* turned into models for NuSMV | 8 scripts of production, one law: AG (event mode -> AF not event mode) | **2 of 8 had a real fault**, both confirmed by designers, 10 and 17 s; the largest (430 nodes) not done in 3 h; 30 kinds of nodes needed a meaning written by hand | A, one of them at the studio | the best evidence for temporal logic in a real game, and the law is our line 101. The price is the translation |
| [L1] Lester: CBMC on text adventures of 1980 | solving the games from their code | small ones in seconds, one 23 moves deep in several hours, after much rewriting; the interpreted scripts were the hardest part | A | do not translate our script interpreter; run it |
| [M1] Mawhorter, Smith: soft locks in *Super Metroid* by CTL. **Abstract only** | a part of one level, changed on purpose | finds hidden soft locks; no number in the abstract | A | right question, no evidence on price |
| [T1] Cirstea and others: traces against TLA+ | several distributed programs | "in all cases" quickly a trace that did not fit; the causes: shortcuts, too strict a model, other size of steps | A | needs a model at the level of the code |
| [T2] Howard and others: the same in a product (CCF) | consensus and consistency in C++ | **6 faults** before they could do harm, found by model, simulation and traces together; traces took some two engineer-months for the first model, one engineer-week for the second | A | pays when the model is written together with the code |
| [T3] Davis and others, MongoDB | the same on an old server; and tests generated from a model | traces **given up after 10 weeks**; generated: 4 weeks, 4,913 tests, all branches of 1,000 lines | A, and they report the failure | with a small model, make tests from it instead of checking traces |
| [A1] Macedo, Cunha: Alloy and TLA+ | one model of hotel keys | a counterexample in under 1 s against 415 s in TLC, at 4 keys; only bounded traces | A, one example, old versions | Alloy is strong where there are many possible *structures*. We have one |
| [G1] Lu and others: Go-Explore with walking maps | bots in 3D levels | all of 1.5 x 1.5 km in 10 h on one machine; found the **2 faults that were planted**, and places off the map | A, the studio | the walking map says where one *should* be: whoever is elsewhere is a finding |
| [V1] Varvaressos and others. **Abstract only** | temporal laws watched in 6 real games | works, with real faults from their lists; no number in the abstract | A | the main loop is the one place to watch from |
| [P1] Donaldson and others: GLFuzz | pictures of programs that should draw the same | more than 60 faults in 17 drivers; but of 975 pairs of pictures that a threshold called different **407 (42%) looked the same** to people | A | relations find faults without knowing the right picture; the threshold makes the false alarms |
| [P2] Macklon and others: pictures of 2D games | 24 planted faults | object by object 100% right, whole pictures 44.6% | A, one small game made for it | compare thing by thing, not the whole screen |
| [H1] Habib, Pradel: three static checkers | 594 real old faults in Java | **27 found (4.5%)**; most of the missed ones belong to the field of the program | I | expect nothing for a door or a face |
| [R1] Ravi, Coblenz: tests by chance in 40 Python projects | faults planted by mutation | one such test finds some 50 times as many as one ordinary test; 76% within 20 inputs | I | agrees with our 21 lines; also: few inputs, more laws |
| [E1] Li and others: ESBMC 7.6 | its own sets of small C++ programs | 78 to 97% judged right by set | A | see bounded checking below |
| [Q1] Mu and others: quests played by a language model | three small games | completes most; **no fault, old or new, was counted** | A | nothing yet |
| [W1] Zheng and others: Wuji† | 1,349 old faults studied, bots trained on two commercial games | 3 new faults | A | dear for three; seen in summaries only |
| [B1] Butt and others: kinds of faults, with a survey of players | 436 sources | "player is stuck": met by 41.6% (70) of those asked, covered by 4 of 78 papers | I | our third point, from outside: research looks elsewhere |
| [B2, B3] Politowski and others | 1,035 problems of finished projects; 166 papers and 12 developers | 4% (50) are about testing; all 12 test by hand, none with scripts | I, very few asked | games are tested by hand; there is no better practice that we missed |

**What this adds up to.** (a) Nearly every number comes from the authors of the method, on examples of their choice or on planted faults. Only H1, R1 and the surveys are by others, and I found none that compares techniques on real old faults of a game.
So nobody can tell us what works here; we have to measure it. (b) Where temporal logic found real faults in games, the law was one line and the world was small. (c) Whoever translated a program into
a model paid with weeks; whoever ran the program itself paid with days. (d) Comparing pictures by a threshold gives two false alarms for three true ones. The last sources (P1, L1 on price, Q1) changed nothing in the plan, so I stopped.

**How NVForever tests itself** (read in its repository, not run): a lab that compares its answers with recordings of the original, layer by layer (`parity-lab`), with a chi-square test for what chance decides and a measure of
likeness for pictures; 224 files of walkthroughs and quest data; short scripted runs; long runs for crashes and memory; tests by chance in Rust. Two things to take over: *a skipped test can be made to count as failed*, and *holdouts*: the report says that a case fails,
but not how, so nobody can correct towards the test.

**ESBMC and CBMC with C++20.** ESBMC (8.9 is the newest) reads C++ through Clang and offers a build for Windows; its list of gaps in C++17, 20 and 23 is still open, and `concept` was refused until May 2026. CBMC's own pages
promise only the subset of C++ used in embedded programs, without full templates. Our `runtime/core` includes no more of the library than `string.h`, `math.h`, `stdint.h` and, once each, `memory` and `initializer_list`, so ESBMC has a fair chance. Nobody has tried it here.
Kani's guide lists Linux and macOS, not Windows.

Sources: [N1] https://github.com/Forever-Engine/NVForever/issues/2365 , [S1] GDC 2019, slides with notes, [F1] https://arxiv.org/abs/2103.11618 , [L1] https://arxiv.org/abs/2012.15365 ,
[M1] https://doi.org/10.1145/3472538.3472542 , [T1] https://arxiv.org/abs/2404.16075 , [T2] https://arxiv.org/abs/2406.17455 , [T3] https://arxiv.org/abs/2006.00915 , [A1] https://arxiv.org/abs/1603.03599 ,
[G1] https://arxiv.org/abs/2209.00570 , [V1] https://doi.org/10.1145/2700529 , [P1] https://www.doc.ic.ac.uk/~afd/papers/2017/OOPSLA.pdf , [P2] https://arxiv.org/abs/2208.02335 ,
[H1] https://software-lab.org/publications/ase2018_static_bug_detectors_study.pdf , [R1] https://doi.org/10.1145/3764068 , [E1] https://arxiv.org/abs/2406.17862 and https://github.com/esbmc/esbmc/issues/4377 , [Q1] https://arxiv.org/abs/2611.41413 ,
[W1] ASE 2019, [B1] https://arxiv.org/abs/2311.16645 , [B2] https://arxiv.org/abs/2103.06431 , [B3] https://arxiv.org/abs/2202.12777 . Croteam's bot: https://gamesbeat.com/the-talos-principle-underwent-15000-hours-of-playtesting-but-not-by-humans-interview/2 (the whole game in 30 minutes, some
15,000 hours in all, by its maker; no number of faults). Not read: the whole papers of M1, V1 and W1, and Kuhn and others on how many settings must meet for a fault.

## 3. The candidates
*Aims*: lines of `bugs.md` that it could have shown, by judgement (`aims.csv`), and how many of those are in the game itself; one line may stand with several. *Set up* is a limit for a helper, not an estimate; for comparison, the order for the
fuzzer, the sanitizers and `check.py` together had 2.5 hours. Everything named runs on Windows without WSL, but for Kani.

| | Technique or tool | Aims, own | Set up; a run; upkeep | What we have already | Verdict, and what would end it |
|---|---|---|---|---|---|
| **A** | questions to the story's file: doors and both sides, keys, stages, who is named and who exists. Plain program; **Alloy** beside it | 5, 5 | 2.5 h; seconds; a law for each new table | `story::check`: numbers in range, a few links | **trial.** Ends if it finds nothing new in today's files. Alloy ends if the plain program says the same in less time |
| **B** | search through the story's states with the engine's own code: from a kept state try everything, keep new states, look for some from which nothing leads on | 5, 5 | 3 h; 30 min; small | `playcheck tries`: one step from one state, some 1,000 things | **trial.** Ends if states differ so much that nothing repeats, or if two steps show no more than one |
| **C** | relations between two runs: picture rate, a save anywhere, the view, and now in pairs; the whole moved to another place; who is asked first | 21, 10 | 1.5 h; 30 min; small | saves at every moment, rates, both views. **It found 10 lines**: 6 by saves, 4 by rates; the view alone found none | **stays**; the trial is of the new relations. Those end that find nothing |
| **D** | laws watched while any game runs: what is taken from the player is given back, a talk has a line, a choice or an exit, who wants to go gets nearer, limits | 9, 9 | 1.5 h; costs nothing beside other runs; false alarms | the player of code gives up after 90 s | **trial.** Ends above one false alarm in an hour of play |
| **E** | a bot that explores rooms and land: whatever it reaches off the walking map, or cannot leave | 9, 9 | 2.5 h; 30 min; small | trips between places on the map, walks through all rooms | **trial.** Ends if all it finds are harmless ledges |
| **F** | pictures, thing by thing, ours against the original's model, by a program | 8, 8 | 2.5 h; 30 min; a limit for each kind | `outdoors against`, looked at by eye; `compare` for models | **trial.** Ends above two false alarms for each real fault |
| | sanitizers and fuzzing | 7, 7 | being built | | part of the ground that all others stand on; not in this trial |
| | breaking on purpose | tests, not faults | minutes for each break | nine rounds and more | stays |
| | **traces against TLA+** | 7, 7 | days, by T2 and T3 | the frame model | **not now.** Two of the seven the model found by itself. The emulator draws at once, so its traces cannot show the others' order. Comes back with the model for the store of shared shapes: then *tests made from the model* (T3) first |
| | bounded checking (**ESBMC**, CBMC) of small functions | 7, 7 | 1 day or more, unsure | tests by chance; Z3 for VU1 | **not now.** Tests by chance or writing the law down found 6 of the seven. Comes back if the fuzzer or a break shows a fault of arithmetic that tests by chance missed for a day |
| | Kani | 1, 1 | its guide lists no Windows | | **out** |
| | static analysis: `cl /analyze`, clang-tidy | 0, 0 | an hour | all warnings are errors | **out** as a candidate. One look, by whoever has the compiler open, is no loss; H1 says expect nothing |
| | pairs of options (PICT) | 0, 0 | an hour | few options | **out**: no fault of ours is known to need two settings at once. C goes through its few pairs without a tool |
| | statistics for chance | 4, 0 | done | `tools/chance.py` | keep. All four lines are about our own numbers. A real test (chi-square, as NVForever does) when rates of hits or loot are compared |
| | making a failing run small | 0, 0 | 1 h | | **not now**: no line says that a long run was the trouble. B gives short ways by itself, the fuzzer shrinks its own |

**About Alloy, since it was the example.** The analyzer looks for a structure that satisfies some rules, among all small ones. Our story is *one* structure, large and known; on it a law is not solved but evaluated, and a page of plain code does that for every entry of the file. Alloy
can help one step earlier: do the rules of our *format* allow a world in which somebody is locked in? So it gets one question, doors, keys and scripts that unlock, and one hour.

**Why B is not a model checker on a translation.** F1 and L1 both name the translation of scripts as the dear part, and it would be a second meaning of the scripts that can be wrong. Our state is one block, so an explicit search can use
the engine itself. What is lost: time and places are too many to count as different states. So B needs an *abstraction* (stages, variables, belongings, doors, who lives) and then says only "nothing led on from here in the tries we made", never "nothing can".

## 4. The trial
Nothing of it has been run. The predictions are not changed afterwards.

**Old faults.** 24, in `testing/trial.csv` with the commit that corrected each: 12 drawn with seed 20261225 from the 87 lines that are faults of the game or its disc and not still open, 12 chosen by hand so that every kind but *platform* is there. Lines 31 and 55 were drawn and passed over: no commit
holds them. Each is brought back as a small change to *today's* code or converter, not by checking out an old state. It counts once the test written for it fails; then that test is taken away. Six more copies have no fault, only a harmless change.

**New faults.** Each candidate also gets today's unchanged code, the opening's files and Kilnlight: at most 30 minutes of machine and 30 minutes to look at alarms. This half decides more than the first.

| | Written from | Limit | Old: can at most, predicted | New, predicted | False alarms, predicted |
|---|---|---|---|---|---|
| A, plain | `format/story.md`; what records are called in the original's data | 1.5 h | 2, **2** | **4** (1 to 10) | 10 |
| A, Alloy | the same, doors and keys only | 1 h | 1, **1** | **0** in files, at most 1 hole in the format | 2 |
| B | "the end can still be reached"; "what is taken is given back" | 3 h | 4, **3** | **2** (0 to 4) | 8 |
| C | "how fast, when saved, from where seen, does not matter to the story" | 1.5 h | 6, **5** | **2** (0 to 4) | 3 |
| D | the controls' and talk's rules in `opening.md`; the limits in `invariants.md` | 1.5 h | 5, **3** | **2** (0 to 5) | 6 |
| E | `format/ways.md`, `format/room.md`: a person's size, step and jump | 2.5 h | 5, **4** | **4** (1 to 10) | 15 |
| F | the original's own models; a limit set on Kilnlight only | 2.5 h | 4, **3** | **5** (2 to 10) | 10 |

"At most" is `aims.csv` against the 24. A find outside of it is welcome and shows that the judgement was poor. Six of the 24 (1, 8, 64, 72, 79, 93) are aimed at by none of the six; predicted: these are missed, and two or three more. D is the cheapest for each new fault,
B the dearest. Together the limits come to 13.5 hours, without bringing back the faults and judging alarms.

**Order.** D first, since B, C and E run games in which D's laws can watch. Then C, A, E, B, F. After each the decision is written down before the next begins.

**Trap 1: whoever knows the fault writes the law that finds it.** I have read them all, so I write none.
- Laws are written by a helper who gets the format, the rules of the game and the headers of the code, but not `bugs.md`, `testing/`, the tests, or the notes on counterexamples, and who is told that there is a trial, not which faults.
- The two laws named above for B and D are not our invention: F1 and N1 have "given back", M1 has "can still be reached". But I picked them knowing line 101, so finding 101 by them counts as tainted.
- Every law names the sentence that it comes from. `git blame` tells when that sentence was written. If that is after the correction of a fault (as with "both have one lock" in `story.md`), the law is *tainted* for that fault: the find is counted in a column of its own and decides nothing.
- Laws and limits are committed before the first fault is brought back, and not touched afterwards. A law changed later counts for new faults only.
- Whoever runs them gets 30 copies with numbers for names, faulty and harmless mixed, and says for each: alarm or not, and where.
- *What stays open:* all helpers may have met such faults elsewhere; and a law like "both sides of a door agree" is obvious to whoever has ever made a game. That is no taint, it is what experience is for, but it makes old faults look easier than new ones.

**Trap 2: old faults flatter.** They are those that we could find with the ways we had. So a tool is judged by *new* faults for each hour; old ones serve to see whether it works at all, and what kind it is blind to.

**What is written down, for each candidate:** hours to set up, minutes of the machine, minutes to judge alarms; alarms real, false, undecided; which of the 24; what the ground (all tests, sanitizers, fuzzer) finds of them without it, since only what it adds counts.
A new find is real if it can be shown in a running game or in a file, and somebody other than its finder agrees from that alone; then it gets its line in `bugs.md`. The same cause twice is one fault.

**What decides.**

| | |
|---|---|
| Kept, in `check.py full` | at least one new real fault that the ground does not show, **and**, after its law was corrected once, no more than two false alarms for each real fault (the predictions above are for the first run), **and** a run of 5 minutes or less |
| Kept, run by hand before a disc is handed over | the same, but the run is longer |
| Put away, with a note why | no new fault, whatever it did with old ones; or nobody could judge its alarms in 30 minutes |
| Alloy besides | only if it says something that the plain program did not |
| The whole trial was wrong | if the blind copies without a fault give as many alarms as those with one; or if B to F together find no new fault: then the money is in looking at pictures and playing, and the plan is written anew |

**What 24 faults can say.** Little. If a tool finds 3 of 4, the true share may lie anywhere between 19% and 99% (exact interval, 95%). So no percentages will be reported, only counts and the list, and none of it holds for other games. Two numbers are
worth more than the rest: what was found that nobody knew, and what it cost.

## 5. What was decided on this plan, before anything of it ran (24-12, 16:30)
The trial is done, smaller, and new faults come first. The rest of part 4 holds, its predictions too.

| Changed | Why |
|---|---|
| Each candidate runs on **today's code first**; the old faults come after that | new faults decide; a tool that finds none is put away whatever it does with old ones, and then need not be tried on them |
| Old faults: only the **12 drawn by seed**, mixed with 3 harmless copies, instead of 24 and 6 | those chosen by hand say nothing about a share, and each costs time to bring back |
| Round one: **D, C, A with Alloy's one question, B** (limits: 8.5 hours). E and F are decided on after it | D to B look where faults hurt most, at what blocks a game; the bot and the pictures have the dearest alarms (predicted: 25 of 44) |
| It begins when `check.py`, the fuzzer and the sanitizers are joined | only what a tool adds to them counts |

"At most" and "predicted" for old faults were counted for 24. For the 12 the same table is made from `aims.csv` by `count.py` before the first run, by share and not by a new guess.

**The table for the 12** (24-12, 18:15, still before anything ran). At most, by `aims.csv`: C 2 (62, 69), D 3 (47, 69, 73), E 3 (16, 45, 113), F 2 (12, 104), **A and B none**; three (1, 72, 79) are aimed at by nobody. Predicted: C 1, D 2.
So old faults say nothing at all about A and B, and only four of the twelve are within reach of round one. Bringing back twelve for that is work for show. Instead:
- Round one runs on today's code only. Whoever finds something new there gets the old faults of its row afterwards, mixed with as many harmless copies.
- For A and B, and for whoever finds nothing, I plant three faults of the kind it is meant for, one at a time, in a copy, after the laws are committed. The helper is told that there may be some, not how many or which. If a tool finds neither new nor planted
  faults, it is blind; if it finds the planted ones only, today's files are good in that respect, and it is kept only if it costs less than a minute.

**Bounded checking comes back** (24-12, 18:40). Part 3 put it away unless the fuzzer showed "a fault of arithmetic that tests by chance missed". That has happened: `land_check` let a piece be longer than the memory for it, and near 2^32 that memory was rounded to 0; the tests of damaged
files had been there all day and compared with the wrong field. So ESBMC goes into round two, with one question that no fuzzer can answer: *whatever a file of up to so many bytes holds, once its check has accepted it, nothing that the engine derives from it lies outside.* For `land_check`, `packed_check`, `ways_check` and `font_check`;
limit 1.5 hours, on Windows without WSL. Predicted: it reads the code of two of the four without changes; it finds the old fault of `land_check` when that is put back, within ten minutes; it finds one new fault. It ends if it reads none of them unchanged, or if the bound that can be paid is smaller than the smallest file.

**Alloy ends here, by the owner's decision** (24-12, 19:10): one language for models is worth more than a second one that is a little better at one question. Tried before it was carried out: the question "can the player be locked in for good?" was asked again in TLA+ (`proofs/tla/LockedIn.tla`; `Init` chooses the world, so TLC goes
through all of them).

| Same PC, the same rules | Alloy 6 | TLC |
|---|---|---|
| the answers to the six questions | | the same six |
| scripts that lock, with the key beside them: never | 14.8 s; runs of 8 steps, up to 3 scripts | 14.5 s; runs of any length, 2 scripts |
| our doors without scripts, 4 places: never | no end in 60 s (4 keys) | 8.2 s (1 key) |
| counterexamples | | 1.5 to 2.4 s, 1 to 3 steps |

The worlds are not quite the same size, so the times say only that TLC is quick enough. What it costs: a structure has to be chosen by hand so that there are not too many, as here a door with two sides and one lock instead of two doors that are linked. What both say of us: law 13.5 is needed, and a script that locks a door behind the player has to
leave a way out; that is a question to the story's file, for part A.

## 6. What round one came to (24-12, 19:10)
Two helpers who did not know our list of faults, each in a copy without tests; their laws were committed before the first run. What stands under *real* I have repeated myself for D and C (hanging people, the crash) and read in the engine for A (`end_speech`, `ordinary_use`, `PlayerInRegion`, `look_for`); the smaller ones are their judgement.

| Way | Machine | Alarms after one correction | Real, by cause | Planted faults seen | Decision |
|---|---|---|---|---|---|
| A, questions to the story's file | 4 s | 421 in 79 groups; half of them real | **11** | 1 of 3 | **kept**: `ask`, after every conversion, against a list of what has been judged |
| D, laws watched while the lists run | 11 s for all lists | 18 on the game, all real, of one cause; 5 false on Kilnlight and in the fuzzer | **2**, the small one (sitting down in one step) before the correction only | | **kept**: `playcheck watch`, laws D1, D2, D3, D8, D10, D11, D14 |
| C, two runs compared | 10 min | 11, of them 10 false | **1**, a crash, by saving often | | only `saves/60` for every list; the rest goes |
| B, searching the story's states with the engine | 24 min | 1,592 dead ends and hangs | **0** | | gone |

- **Two planted faults went by, and why:** a door whose two sides have a lock each is allowed by our own law 13.5 ("unless the game's files give each its own"), and a key that nobody has does no harm where the lock can be picked. Both are worth being told, not worth an alarm: `ask` shall list them.
- **What found things:** questions that are cheap to put to *everything*. What looked cleverest, B, found nothing in 386,412 tries.
- **What cost:** judging. Of 421 alarms 204 were no fault of ours; without a list of what has been judged the tool would not be used twice.
- Of B's order it was not kept that its law be written before its first run; its result being nothing, that changes nothing.

## 7. Full-bag PCSX2 measurement (`#248`, 2026-12-30)
Measured at `1.0x` on a trial disc with all `207` weapons, clothes, and aid items from the opening file (`held=217`) during the behind-view town fight (`n=2,688` vs `n=2,698` regular bag `held=19`):
- `move_us` med / p99 / max: `3,640 / 6,158 / 7,655` vs `2,184 / 4,581 / 10,097`; `work` med / p99 / max: `10,536 / 13,074 / 14,620` vs `8,837 / 11,241 / 16,797`; `late=0`, `longest=2`, `min_free_kib=2,662 KiB` in both segments.
- Save size: `5,326 B` (regular `2,523 B`), well under `1 MiB`, reloading `207/207` items intact.
- Interactive (`held=217` vs `15`): d-pad weapon cycle `141 us` vs `14 us`; d-pad `Up` heal `3 us`; book open `690 us` vs `449 us`; bag tab turn `mean/max = 1,827 / 2,847 us` vs `524 / 619 us`.
- `menus_cure` (`n=94`): `mean=1,093 us / max=2,088 us` (above the `300 us` bar). Since 24.17 `draw_health` does not ask it any more: it shows what the player chose; only the player of code still calls `menus_cure`.
- Re-measured after caching + miss fast-path (`#249.2`, `n=180`, real `50%` HP `damage=100`, `207/207` items): `cure_all` dropped to `mean=307 us / max=815 us` (`-72%` mean / `-61%` max), split into `cure_hit` (`158/180`) `238 / 247 us` and `cure_miss` (`22/180`) `803 / 815 us`. Behind-view town fight (`err=89`, `n=2,681`): `late=0`, `longest=2`, `work` med/p99/max `10,481 / 12,900 / 14,175 us`, `min_free_kib=2,658 KiB`. Accepted as-is for `0.1.0` (`#253`); 32-bit word hash + single formula deferred to `0.2.0`.

