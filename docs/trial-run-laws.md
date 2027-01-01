# Trial: laws watched while a game runs, and relations between two runs

Written before the first run (24th of December). "Player" as a source: a rule that anybody who plays would sign. Seconds are those of the world:
they stand still while a page of the player's own does (`menus_hold`).

## D. Asked once a step

| | Law | Where it comes from |
|---|---|---|
| D1 | What the player may not do (each bit of `held_controls`) is given back: never is something taken for 20 s in which nobody speaks, no page is open, no eyes are led and no picture is covered | `docs/opening.md`, Progress 09:15: "a player who can be frozen for good", a fault; `invariants.md` 13.6 "the script that will give the walking back" |
| D2 | Who talks with the player speaks, offers a choice or ends: no talk is without all three for 3 s; and who talks is there, alive, and within 600 units | `play/menu.h`, TALK; Player |
| D3 | Who is on the way (`Walker::GOES`) and is not waiting for ground gets somewhere or gives up: not 30 s with one plan within 50 units | `play/people.h`, `stuck`; `invariants.md` 4.3 "Who follows the ways arrives" |
| D4 | A picture that is covered (9 parts of 10, one colour) is free again within 20 s | Player; `story/file.h`, Fade: "over some seconds or until taken off" |
| D5 | Who died is back within 2.6 s | `invariants.md` 11.7 |
| D6 | What is counted stays in its limits: health at most the most, rounds at most what the weapon holds, hour 0 to 24, belongings at least 1 of each | `play/battle.h`, `story/story.h`; Player |
| D7 | What only grows does not fall: the stage of a quest, a goal that is done, experience, the clock; but by death or loading | `story/story.h`: "the highest one done"; Player |
| D8 | A line said in passing ends: none is spoken for more than its own seconds and 1 | `story/story.h`, Speech::left |
| D9 | Nobody jumps before the player's eyes: who is in the picture and within 1,500 units, before and after, moves less than 60 units in a step | Player |
| D10 | Who falls lands: nobody is off the ground for 5 s | `invariants.md` 10.5 "waits, and does not fall"; Player |
| D11 | What counts seconds down comes to its end: reloading, the next shot, the blow of anybody, within 15 s | `play/battle.h`: "seconds until" |
| D12 | Who fights strikes, moves or gives up: not 60 s with one enemy without a blow, within 50 units. Who runs away may stand in a corner for as long as they see the player; they keep nobody from saving (12.28) | `invariants.md` 11.6; Player |
| D13 | No list is full and no script calls on nobody (`lost`, `faults` stay) | `play/play.h` "lost: left out because a list was full"; `story.h` "faults" |
| D14 | What is shown at the edge goes again within 15 s | `play/menu.h`, MenuNote "something short at the edge" |

**Corrected once, after the first run:** D1 is not asked after a list has put the player past a door (`put`: the script at the door gives fighting and sneaking back).
D9 left out sitting down and getting up, which moved everybody by up to 70 units at once; since that is corrected it asks for them too. It asks for 40 units instead of 60.
D2 takes a talk that waits after its line (`speaking` 2) for silence, unless a page of the story is open: a break on purpose had shown that it did not.
C1 leaves out moments in which the book may not be opened, and when scripts of triggers ran last; C6 does not stand still before an answer.

An alarm is told once for each law and form in a run.

## C. Between two runs: "must not matter to the story"

Without chance (both begin in the same moment; the whole state of the story is compared, byte by byte):

| | Relation | Where it comes from |
|---|---|---|
| C1 | Opening the pause, the book, and closing them again changes nothing but what is known to be looked at | `play/menu.h`, menus_hold: "the world stands still" |
| C2 | A moment loaded twice in a row is the same as loaded once, and so is what 10 s without a hand on the controller make of it | `invariants.md` 12.2, 12.3 |
| C3 | Where one looks (eyes or behind; to another side) while one stands for 20 s changes nothing in the story | `play/behind.h`: "The game does the same in both views"; 19.7 |

With chance (the digest of the end; it counts only if it is not among those that 30 runs of the list itself come to, and the thing that differs never differs in those):

| | Relation | Where it comes from |
|---|---|---|
| C4 | 25 pictures a second, from behind and saved every 90 pictures, all together | order of the trial; 11.9, 12.2 |
| C5 | A pause and an opened book every 10 s of the way | as C1 |
| C6 | 20 s of standing between any two errands | Player: nobody is told to hurry |
| C7 | A disc that takes 8 or 150 pictures for a piece of the land instead of 45 | `invariants.md` 8.1, 10.5 |
| C8 | Things to take in the opposite order (`take.errands`, the last ones; Kilnlight has none such) | Player |
