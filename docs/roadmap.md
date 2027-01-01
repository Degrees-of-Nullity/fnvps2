# Roadmap

What comes after version 0.1.0, in the order in which it is worked on. This page was written on 1 January 2027. There are no dates in it: none of the work below has been tried yet, so nobody knows how long it takes.

## Where it stands

Version 0.1.0 plays the opening, from waking up at the doctor's to the end of the fight for the town, on either side. What it has and lacks is in [release.md](release.md). It covers about 1 % of the outdoor map ([whole-game.md](whole-game.md)).

We compared 85 features with NVForever, which plays the same game on a PC. 32 of them are there, 19 are there in part, and 34 are missing. [features.md](features.md) has the whole list.

Nothing here has run on a console yet. Every number about speed is a guess until somebody tries.

## Version 0.1.1

Early repairs, hoped for within days of 0.1.0. There is nothing new to play in it.

- Far places. What lies 14 to 114 metres away changes its shape too often while you walk. The land is made again so that it does so less often, and the share of the picture that changes at a step says whether that worked. Then the haze is looked at again.
- The models. Each is laid beside that of the original, and the worst are mended first. The rocks come before everything else, because many of them look like potatoes.
- Faults that players tell us about.

## Version 0.2.0

One large version. It is split only if the plan below breaks.

- New places: the road south, the next town on it, the prison, and the outpost in the south-west.
- The features that can be tried in those places, close to what NVForever has.
- People, clothes and far views that look better than now.
- Running as fast as in the original: 344 units a second. In 0.1.0 it is 230.

After each step there is a disc to play, though it is not released.

| | Step | Why here | Done when |
|---|---|---|---|
| 0 | The checks stand before every join of code again | they were off in the last days before 0.1.0, and everything below relies on them | a change that is broken on purpose is refused |
| 1 | Running at the pace of the original | the land is read from the disc while you run, and may come too late; if this fails, the rest has to change | in each new place the land is more than one piece behind for at most 0.02 % of the time, and never for more than 4 seconds |
| 2 | Room in memory: people share their movements and are loaded by distance, and the story is split by region | the new places have up to 156 kinds of bodies, and 0.1.0 holds 36 | one can walk through all of them with 2,600 KiB free |
| 3 | Features that can be tried in the first town | they need no new place, so they can be played early | each has its rule and its test, and works on a disc |
| 4 | People and clothes: clothes as things of their own, in layers, and heads made with our own tool | it needs the memory from step 2 | somebody looks and finds them clearly better |
| 5 | Far views, and a tool that lays our picture beside NVForever's | it uses what step 1 leaves over | the same |
| 6 | The new places, and companions | they use everything above | a robot and a person both play them to the end, and no picture comes late |
| 7 | The whole disc is checked and released | | two conversions from nothing give the same disc |

### The features of step 3

- Hunger, thirst, sleep, radiation and poison; drinking from taps and puddles
- Things that belong to somebody, stealing, being seen at it, picking pockets, and pages for karma and reputation
- Skill books, the perks of levels 4 to 8 that are missing, scopes, repairs for money, and recordings that can be heard
- The radio, the lamp of the book, the whole day and night, remembered places, enemies and goods that grow with your level, and people and things that come back

Step 6 adds travelling between places already found, companions, enemies who follow through doors, and swimming where the water is deep enough. Disguises come with it if they turn out to be easy.

### What is known to be difficult

- At the full pace, a trial on a PC found the land in time in two of the five places, and only if the drive is as fast as in PCSX2. With the slower drive that we assume for a console it was late in all five. This was measured before the land was last corrected, and has to be measured again. If it stays so, we first read more cleverly, then make the heaviest places lighter, and only then think about the pace or the detail.
- In the first town the far view already uses all the triangles that a picture can have. Outside it, half are free.
- A game saved with 0.1.0 will probably not go on in 0.2.0.

### Left for later

The card game and the machines of the casinos, weather, challenges, and parts that are fitted to weapons.

## After that

More of the base game, place by place, and the add-ons last. By our count all of it fits on a DVD with two layers. Whether PCSX2 reads an image of more than 4.7 GB has not been tried.

A try on a real console can come at any time, and would be worth more than most of the above. If you have one, please tell us what happens.

## Rules

- What a step has to reach is written down before the work begins. A result counts once somebody other than its author has run it again.
- Every fault gets a line in [bugs.md](bugs.md), also those that we have not corrected.
- A way of checking stays only while it finds faults, or allows a change that nobody would dare without it.
- The project makes a game. Measurements and models are there to help with that.
