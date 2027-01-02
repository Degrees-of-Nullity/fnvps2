# The documents

Most of these pages were written by AI agents while they worked. Many are diaries: they say what was planned or measured on that day, and some of it has changed since. Where a page and the code disagree, believe the code.

## For players

- [guide.md](guide.md): the buttons and pages of the game
- [troubleshooting.md](troubleshooting.md): what to do when something does not work
- [release.md](release.md): what version 0.1.1 has, what is missing, and what was measured
- [features.md](features.md): 86 things that the game can do, and which of them are there

## For whoever wants to know how it works, or change it

- [architecture.md](architecture.md): how the parts fit together, what is on the disc, and the words that the other pages use. Start here.
- [development.md](development.md): what to install, how to build, how to check
- [tools.md](tools.md): looking at people, heads, rooms and the map, and playing without an emulator
- [modules.md](modules.md): which part may know which, and how NVForever is kept up to date
- [bugs.md](bugs.md): every fault that got in, and what found it
- [roadmap.md](roadmap.md): what comes next
- [licences.md](licences.md): what others made, and under which licence

The files on the disc are described in [`format`](../format). The parts of the converter are listed in [`converter`](../converter), those of the engine in [`runtime`](../runtime).

## Single subjects

- [map.md](map.md) and [outdoors.md](outdoors.md): the land outdoors, and how it comes from the disc while you walk
- [models.md](models.md): model, lighting, texture, and character-skin choices for 0.1.2 (laws `1.15` to `1.19`, `55.29` to `55.40`, `57.26` to `57.28`)
- [vu1.md](vu1.md) and [packing.md](packing.md): drawing triangles, and unpacking files
- [opening.md](opening.md), [town.md](town.md) and [belongings.md](belongings.md): the story, the town, taking and trading
- [fighters.md](fighters.md) and [hands.md](hands.md): how people fight, and the hands in first person
- [spec-notes/ragdoll.md](spec-notes/ragdoll.md): how far the joints of a falling body may bend
- [sound.md](sound.md), [saving.md](saving.md) and [interface.md](interface.md)
- [weapon-parts.md](weapon-parts.md): rules, reckoning order, save fit, hand safety, and memory budget for up to three weapon parts
- [challenges.md](challenges.md): rules, event buckets, combat notice throttle, deferred rewards, and save layout for challenges

## How it is checked

- [how-we-check.md](how-we-check.md): why there are specifications, tests, models and links between them, told with three examples. Start here if testing is new to you.
- [quality.md](quality.md): which checks there are, and when they run
- [invariants.md](invariants.md): what must always hold, each line with the test that asks for it
- [requirements.md](requirements.md): what was wished for
- [testing.md](testing.md) and [test-design.md](test-design.md): which ways of testing are worth their price here, and how the cases are chosen
- [proofs.md](proofs.md): the TLA+ models, and what they do not show
- [story-laws.md](story-laws.md) and [trial-run-laws.md](trial-run-laws.md): what must hold in the story's file, and what is watched while a game runs

## Measurements and studies

- [cost-model.md](cost-model.md) and [experiments.md](experiments.md): what a picture may cost on a real console, and how to measure it once somebody has one
- [reference-loads.md](reference-loads.md) and [other-games.md](other-games.md): what finished PS2 games draw, and how
- [other-engines.md](other-engines.md): why there is an engine of our own
- [whole-game.md](whole-game.md): what the rest of the game would take

## Diaries

[played.md](played.md), [played2.md](played2.md) and [seen.md](seen.md) stand as they were written in December 2026.
