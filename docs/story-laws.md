# What must hang together in a story file

Asked by `ask <file>` (crate `storycheck`); what `story::check` asks (numbers in range) is not repeated. "Can" is taken in the player's favour: every number that is not
known counts as every number, every fight can be won, every skill can be learned. So what is said to be impossible is so, if the program is right about the engine.
Written down before the first run on converted files.

| | Law | From |
|---|---|---|
| A3 | A lock is 0, 25, 50, 75, 100 or 255 | Locks: "0, 25, 50, 75 or 100, ... or 255" |
| A4 | What is locked can be opened: by skill, with a key that one can get without having opened it, or by a script that can run | a player: no lock without a way |
| A5 | Every place whose room is on the disc can be reached | a player; `Place::room` |
| A6 | What a task points to can be there, in a place on the disc | a player: a mark leads to something; `Target` |
| A7 | A stage or goal that code names is in its quest | `file.h`, `Stage::number`, `Goal::number`; a call on another number does nothing |
| A8 | Every stage that does something can be reached | a player: a story's part is there to be played |
| A9 | A goal that can be shown can be done, or its quest can end | a player: a task has an end |
| A10 | A quest with goals that can run can be completed or failed | a player |
| A11 | Every line can be said by somebody, at some time | `Line`: "speaker"; a player: what was written can be heard |
| A13 | A script waits only for events that the engine tells to such an owner | `file.h`, `Event`; Notes on "what notices who is inside" |
| A14 | What is switched off in the beginning can be switched on | `PLACED_OFF`; a player |
| A15 | In a script that can run no `if` is always no | a player: a script does not wait for what cannot happen |
| A16 | What a script takes from the player (walking, looking; a picture faded for good) a script that can run gives back | a player; `Fade::lasts`: "until taken off" |

`ask <file> tools/ask-judged.txt` tells only what is not in that list of judged causes, and ends with 1 if there is any. A cause that got more alarms than it had is new.
Two things are told as notes, for a player may be meant to meet them (when the way is really shut it is A4):

| | Note |
|---|---|
| N1 | The two sides of a door have a lock each |
| N2 | A thing is locked with a key that nobody and nothing has, and opens in another way |

A1 (a door leads back), A2 (both sides of one lock are the same) and A12 (one of the choices can be spoken) are gone: they found nothing and cost lines.
A3, A4, A5 and A16 found nothing either and are a line each.

## Corrected once, after the first run

- **A8** a stage that no code in the file sets is a leftover of the original's: only those are asked that code sets which cannot run.
- **A11** only of topics that the player chooses, greetings among them, and what scripts have somebody say; not of the calls of a fight and of being noticed. What a script has somebody say to somebody else is no longer taken as said to the player.
- **A13** of a thing carried only when one can have it, and then for the player or for anybody.
- **A14** only of what other code in the file names, or what others hang on.
- **A15** only of questions to which the engine has one answer for everybody (`run.cpp`); a variable or a stage that is never reached is a consequence, and its cause is under A8 to A14.

## The search (`playcheck search`)

Its one law: from every moment at which a shown goal is not done, something that a player can do brings a new stage, goal or quest.
Corrected once: only what one can come to through open doors is tried; a moment is new only by what a story can see, so a death or a thing that is gone counts
only when a script names it or belongs to it; and moments with something never seen before are searched first.
