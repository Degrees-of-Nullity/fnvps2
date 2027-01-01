# The town: what can be done in it, and what comes of it

Everything in the 12 rooms of the opening's disc was tried once on the PC: every door, chest, thing to take, plant, machine, seat, bed and person.
For each one the game goes back to the same moment, the player is set down beside it, looks at it, presses CROSS and plays on for some seconds; with
people every answer of every talk is chosen. What the story told in that time says what came of it. Form numbers and counts only.

    playcheck tries build/opening tools/hunt.errands 11 details     (after the doctor's goodbye)
    playcheck tries build/opening tools/hunt.errands 46 details     (after the hunting lesson)

The number says how many errands are done first; `details` adds a line for each thing, and a form number instead tries that one alone. Two to four
seconds each. "Do what they should" means: what the game's data asks of a thing of its kind happened, or its script did something, or it has none for
a hand. It does not mean that all of it looks or sounds as in the original.

## After the doctor's goodbye
After 11 errands: 1031 things.

| Kind | There | Do what they should | Do not | Of all, functions they call in vain | Faults | Hang |
|---|---|---|---|---|---|---|
| beds | 14 | 14 |  |  | 0 | 0 |
| containers | 142 | 138 | locked 4 | GetContainerInventoryCount 1, GetReputationThreshold 2 | 0 | 0 |
| doors to elsewhere | 34 | 28 | locked 6 | ForceWeather 1, GetReputationThreshold 1, Ignored 1, PlayMusic 1 | 0 | 0 |
| doors within | 10 | 10 |  |  | 0 | 0 |
| machines and plants | 67 | 55 | cannot be looked at 2, has no shape 5, its script does nothing 5 |  | 0 | 0 |
| people | 38 | 37 | has nothing to say 1 | GetReputationThreshold 5, ShowCaravanMenu 1 | 0 | 0 |
| people behind a speaker | 1 | 0 | cannot be looked at 1 |  | 0 | 0 |
| places to stand at | 1 | 0 | has no shape 1 |  | 0 | 0 |
| seats | 65 | 63 | has no shape 2 |  | 0 | 0 |
| terminals | 2 | 0 | has no script 2 |  | 0 | 0 |
| the dead | 4 | 4 |  |  | 0 | 0 |
| things to take | 653 | 643 | cannot be looked at 4, is part of the room 6 |  | 0 | 0 |

8 people offer 70 answers, all chosen in 21 talks.

## After the hunting lesson
After 46 errands: 1052 things.

| Kind | There | Do what they should | Do not | Of all, functions they call in vain | Faults | Hang |
|---|---|---|---|---|---|---|
| beds | 14 | 14 |  |  | 0 | 0 |
| containers | 142 | 138 | locked 4 | GetContainerInventoryCount 1, GetReputationThreshold 2 | 0 | 0 |
| doors to elsewhere | 34 | 28 | locked 6 | GetReputationThreshold 1 | 0 | 0 |
| doors within | 10 | 10 |  |  | 0 | 0 |
| machines and plants | 69 | 57 | cannot be looked at 1, has no shape 5, its script does nothing 6 |  | 0 | 0 |
| people | 41 | 40 | cannot be looked at 1 | GetReputationThreshold 5, ShowCaravanMenu 1 | 0 | 0 |
| people behind a speaker | 1 | 0 | cannot be looked at 1 |  | 0 | 0 |
| places to stand at | 1 | 0 | has no shape 1 |  | 0 | 0 |
| seats | 65 | 62 | has no shape 2, one sits on it 1 |  | 0 | 0 |
| terminals | 2 | 0 | has no script 2 |  | 0 | 0 |
| the dead | 13 | 13 |  |  | 0 | 0 |
| things to take | 660 | 650 | cannot be looked at 4, is part of the room 6 |  | 0 | 0 |

6 people offer 60 answers, all chosen in 17 talks.

Nothing made a fault, hung the story, or began a talk that could not be left.

## What does not work, and why
| What | How many | Why |
|---|---|---|
| "is part of the room" | 6 | 505 before they could be taken out of the picture. Five are not found in it, one has a model with nothing to show: `docs/belongings.md` |
| "locked" | 6 doors, 4 chests | right as it is: no picking of locks yet |
| "cannot be looked at" | 7 | the list is of the first run, which had 12: the cross never named it from any side tried. 00157CB8 to BA, 00165496 to 98 and 00171B3E lie together in one square; the others are 0010AB82, 0010B681, 0016B5E8, 0014E8B8 and, at first, 00109087. For most nobody has looked why |
| "has no shape" | 5 machines, 2 seats, 1 place | markers without a model: nothing to look at |
| "its script does nothing" | 5 or 6 machines | 00107D73, 0014E8BB, 0016CC1B, 0016CC3C and 0016CC51 pass the use on to themselves, and here nothing comes of that. The sixth, the camp fire 000CDB95, is right: its script refuses while the second lesson has not come to it |
| terminals | 2 | 0010872F and 0011A30A: no page for terminals |
| somebody behind a speaker | 1 | 0014E8B8 |

Functions that the scripts of these things call and the engine does not have: `ShowCaravanMenu` (1), `GetReputationThreshold` (8),
`GetContainerInventoryCount` (1), `ForceWeather` (1), `PlayMusic` (1).

## The second lesson
`tools/lesson.errands` goes from the doctor's bed to the last stage of the quest 0015D912, with sticks and buttons only: two plants, the talk, the recipes
page at the camp fire, the powder, and the talk in the saloon. 69 errands, about 1,000 s of play.

- One digest, `86ee24c7`, at 16 lengths of a picture from 24 to 60 a second, and seen from behind. The same in PCSX2 on 2026-12-24:
  69 errands, 0 faults, no list full, no picture late. `playthrough.py` still said "too few pictures", 29.28 a second instead of 29.9, while tests and another
  emulator ran beside it; the longest picture took 11.9 of 16.7 ms. Not repeated on a quiet PC.
- A save at every 20th picture and a game for each, 1,246 of them: all come to the end. 73 come to another digest: a bird that has not flown away, or the
  settler at the third well, who lives after some loads and dies after others.
- The scripts give what NVForever's give: its own 92 observations, and 110 in each of two lists of ours (`tools/lesson_steps.py`): with the powder made
  instead of given and every plant used twice, and the same after the teacher's dog has died. 28 of the 110 are in steps of our own. NVForever has no page to make things
  on, so there the three things are taken and given by the list. No choice of another answer in the second lesson was compared.

## The fight for the town, from both sides
The other side of the fight is the quest 0015EC5B: the player does what the leader of the six asks, and the town is the enemy. `tools/raid.errands` plays it
with sticks and buttons only, from the doctor's bed to the end of the attack: 95 errands. Of the three things that the leader takes besides, the goods of the store are in it
(speech from 25); the doctor refuses this player, whose medicine is below 25, as the rules say; the gate of the pen is given by no script of the game, in NVForever neither.

| 2026-12-25, files of story version 13 | Dead | Ends at |
|---|---|---|
| on the PC, 30 pictures a second, from the eyes (digest 2816e064, the same when repeated) | 27 | **stage 110, failed** |
| on the PC, from behind (b1214318, the same when repeated) | 25 | stage 100, won |
| in PCSX2, from the eyes (5d9b189f) | not counted | stage 100, won |

**Why it can fail:** script 00105D4D fails the quest when one of the six begins a fight with the player. In the run that failed the player hit one of them once, by mistake. Each person takes two hits
from friends in a lifetime, and stray hits by its own side had used them up. NVForever counts for each pair, lets hits run out, and an ally in a fight never turns. To be corrected with the
way the six fight (`fighters.md`).

In PCSX2, 25 minutes at 96% of a console's pace: 95 of 95 errands, 43,854 pictures, 29.97 a second, none late, 4,382 KiB free outdoors, 281 lines spoken and none lost.

`python tools/beside.py` plays NVForever's own walkthroughs of the opening on its engine and on ours, seven in 21 s, and compares what each step asks for, the fame with
both sides, and at the end every quest of the scope down to the last variable (2026-12-24):

| Walkthrough | Asked for | At the end |
|---|---|---|
| the lessons, and two lists of ours | 92, 110, 110 the same | 173 each the same |
| with the town | 33 the same | 66 the same |
| with the six, all their wishes done | 28 the same | 65 the same |
| with the six, the man in hiding killed before the talk | 11 the same | 46 the same |
| with the six, their leader killed | 11 the same | 49 the same |

Nothing differs, and all but the lessons take the same number of pictures on both. The tool had to learn three things first, and each looked like a fault of the engine until
then: skills and completed quests that a walkthrough begins with, and to end a talk without a word. Left out of the comparison: where the player stands (nobody
walks in a walkthrough), the rest of a picture on a clock, and quests of other places. Broken on purpose, it notices a great deed that counts too little and a stage that does not
fail its quest; four other breaks it does not see, because nothing in these scripts comes that way: the engine's own tests see them, two of the four only since then. It says nothing about walking, fighting, or whether a player finds the way: that is what the
errands are for.

## What the numbers of the character do
All that one can choose in the opening, and what it changes here. "As NVForever": the same number in 10,000 random cases (`gamedata`, tests). Written before the change, then corrected by it.

| Attribute | Changes here | Missing |
|---|---|---|
| strength | blows, how still a heavy weapon is held, blades and clubs: as NVForever; asked by 3 conditions; how much one can carry and still run (law 21.21) | |
| perception | energy weapons, explosives, locks: as NVForever; 9 conditions | the compass, how early one is noticed |
| endurance | health, bare hands, survival: as NVForever; 2 conditions | resistance to poison and radiation: there is neither |
| charisma | prices, speech: as NVForever; 2 conditions | how well companions fight: there are none |
| intelligence | points of a new level, medicine, repair, science: as NVForever; 5 conditions | |
| agility | **new:** how fast one loads, draws and puts away: as NVForever; guns, sneaking; 5 conditions | action points are counted, and nothing uses them |
| luck | critical hits, a little of every skill: as NVForever; 1 condition | gambling: there is none |

| Skill | Changes here | Asked by conditions |
|---|---|---|
| barter | prices, as NVForever | 4 |
| energy weapons, guns, blades and clubs, bare hands | damage and spread, as NVForever | 1, 2, 0, 0 |
| explosives | only talks | 3 |
| lockpicking | which locks, and how wide the place is, as NVForever | 0 |
| medicine | **new:** what medicine heals, as NVForever | 7 |
| repair | only talks and what can be made: nothing wears out | 5 |
| science | terminals | 5 |
| sneaking | how near one comes before anyone notices (law 11.15); talks | 3 |
| speech | talks | 11 |
| survival | **new:** what food heals, as NVForever; what can be made at the camp fire | 4 |
| number 33 | nobody uses it: **no longer offered** | 0 |

Traits, by number. None did anything before.

| Trait | Now | Missing |
|---|---|---|
| 00135EC4 | one perception less | what glasses give back (not coded; `Story::use_of` still reports `ALL` because only the `-1` effect is stored) |
| 00135EC5 | blows: damage, and that of critical ones | |
| 00135EC6 | one agility more, and limbs take more harm (`POINT_LIMB`) | |
| 00135EC7, 00135EC8 | rate, spread, action-point cost (`POINT_AIMED_COST`), and hit chance (`POINT_AIMED`) of guns and energy weapons | |
| 00135F05 | threshold and resistance of the armour less, and ten action points more (when aimed fire is present) | |
| 00137AFE | five points more or less of ten skills | |
| 00137B02 | more critical hits, and weapons wear out sooner (`POINT_ITEM_DMG`) | |
| 00164ED1 | thrown speed/reach (`POINT_THROW`), rate, and action-point cost | |
| 000ED568 | three places in the opening story ask for it | what is outside the opening |

Every page on which one chooses says of each attribute and skill, in our words, what it does here, before the game's own text; of a trait it says when nothing or only a part of it works. So nothing
had to be hidden except number 33. What lasts for minutes (chems and drinks that
lend strength or health) works since 25 December: laws 21.12 to 21.19.

**What goes where.** `story/file.h`: two tables at the end, `DOSES` (what an aid heals, each part with its condition) and `ODDS` (what a perk does at one point of the rules), file version 9. `story/story.cpp`,
`run.cpp`: `heals`, `odds`, the points of a level. `play/fight.*`: `Hit::odds` and one argument each for the cone and the chance. `play/weapon.cpp`: seven places. Memory: 12 bytes for each entry, under 2 KiB; no time worth measuring. The state is as before, so `SAVE_VERSION`
stays; a save belongs to one story file and is refused with another.

**What came of it** (2026-12-24, story file version 9 on the finished files of `next4b`). Everything goes to its end at 25, 30 and 50 pictures a second: opening `1751bc38`, hunt `47a2d16a`, lesson `df7de8fb`,
walk `b88ba56e`, take `db219a24`, trade `07e595a2`, locks `56df8399`, town `a0d86aef` at 25 and `f41bebac` at 30 and 50. All are new numbers and the same ends: a digest counts places and belongings by their row in the
table of forms, and four rows came in between (three perks that only conditions name, and a list). With those four taken off again every list has its old digest.

The town's last fight has become harder: the player of code dies three times in it at 30 and 50 pictures a second, where it never died before. That is the healing item, which gives 30 and not 132; with
the old number, for a try, nobody dies. Memory: 4,464 bytes of code and 1,696 of the story file.

**Why it is harder, tried one by one** (24-12, 19:25, the joined parts, 30 runs of the town from the eyes, one thing changed at a time). The count to compare with, 3 deaths, was of a disc from before the healing was put right.

| Changed | Deaths | Runs with a death |
|---|---|---|
| nothing | 27 | 9 |
| the old amount of healing, 132 instead of 30 | **0** | 0 |
| who hears something begins to fight at once, as before | 31 | 9 |
| the same, and who only suspects something too | 61 | 23 |
| nobody notices from farther than before | 34 | 10 |
| nobody hears the player's shots | 30 | 9 |

So it is the healing alone, and that is NVForever's (law 21.2). Nothing is softened. The player of code stands in the open and heals late; whether the fight is too hard for a person is seen by playing.

## A perk at a new level (24-12, 20:50, before its code)
Whoever plays the opening to its end has 257 points of experience and so level 2: exactly one perk to choose, out of eleven. So these eleven have to do what they say, more than the 78 others of the game.
The rule is NVForever's (`levelup.rs`, `perks.rs`): a perk at every second level; offered are those that are no trait, not hidden, of a least level that one has, whose requirements one meets, and of which there is a rank to come; of several ranks only the highest counts.

| Accepted when | |
|---|---|
| Offered | the same as by NVForever for 1,000 players by chance, levels 1 to 8, with the player's own game |
| The eleven of level 2 | at least nine do all they say; the others say on the page that they do not |
| Against whom | sex, kind of creature: a hit is NVForever's, 10,000 cases |
| Choosing | in the journal, after the points; can be put off; `tools/town.errands` ends with it, from both views, with a save in between |
| Memory | the story's file grows by at most 40 KiB |

On the disc are the perks of the levels up to 8. Not offered as NVForever does: those that one cannot take yet are left out, where NVForever shows them faint. On a television a short list is worth more.

Predicted: the page itself is easy; the quests behind two of the eleven bring one surprise (a function that we do not have); nothing in the digests of the other lists changes but what the longer list of perks itself makes.

**What came of it (25-12, 00:35).** Offered: the same as by NVForever for 1,000 players by chance, and what each perk makes of a number too. Of the eleven, ten do all they say,
0014609C since 25-12: what is thrown flies faster (point 59 of the rules, law 21.5). 0010F09E changed nothing then, and its page said so; since what one reads and injects works over time (law 21.12) it does what it says. `tools/town.errands` ends with choosing 00044CB1: from the eyes and
from behind it comes to the same (98 errands, digest dc71de6b, 257 points of experience), and with a save every 97 pictures it gets there too, with 262: who was shot at by several gives
points only to who did enough of it, and that changes with who shoots first. The surprise was another than predicted: whichever rank of a perk is named, they are counted from the first.
